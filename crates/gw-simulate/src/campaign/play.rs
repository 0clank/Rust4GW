//! The bot for the campaign plays its steps in the simulated game, one after the other.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use gw_api::travel::Districts;
use gw_core::{
    AgentId, Bot, Build, Completion, Control, Difficulty, Event, Factions, Gold, MapId, Member,
    Profession, QuestId, Session,
};
use gw_data::maps;
use gw_json::classes::Classes;
use gw_json::format::Faction;
use gw_json::teams::Teams;
use gw_json::{Campaign, CampaignBot, CampaignChoices, Choices, ProgressFile, StepFile};
use gw_record::world;
use gw_sim::{Entry, Happened, Scenario, Sheet, Sim, World};
use serde_json::{Value, json};

use super::super::{
    Answer, COMMANDS_TAKE, PING_VARIES, SHOWS_READY_AFTER, SLEEPS_LONGER, map_name, missions,
};
use super::fighters::is_mercenary;
use super::story::{Heroes, Story, day, quest};
use super::{Atlas, FromAfar, from_afar, priests};

/// Where the steps are.
const STEPS: &str = "bots/campaign";
const WHO: &str = "Somebody New";
/// Whoever is so near to a dead player has to do with it.
const FIGHT: f32 = 2_000.0;
/// How much of what the bot said is told for a step that failed.
const LAST_WORDS: usize = 6;

pub struct Options {
    campaign: String,
    pub(super) profession: Profession,
    side: Faction,
    /// Begins with this step, as if everything before it were done.
    from: u32,
    /// Ends after this step.
    last: Option<u32>,
    seed: u64,
    /// A line of JSON for each step.
    json: bool,
    /// Tells everything that the bot says.
    talks: bool,
    /// The user's own teams. Mercenary heroes are only in there.
    pub(super) teams: Teams,
    classes: Classes,
}

impl Options {
    pub fn read(mut arguments: impl Iterator<Item = String>) -> Option<Self> {
        let mut options = Self {
            campaign: arguments.next()?,
            profession: Profession::Warrior,
            side: Faction::Kurzick,
            from: 0,
            last: None,
            seed: 0,
            json: false,
            talks: false,
            teams: Teams::default(),
            classes: Classes::default(),
        };
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--json" => options.json = true,
                "--talks" => options.talks = true,
                "--profession" => options.profession = Profession::from_name(&arguments.next()?)?,
                "--side" => {
                    let side = arguments.next()?.to_lowercase();
                    options.side = match side.as_str() {
                        "kurzick" => Faction::Kurzick,
                        "luxon" => Faction::Luxon,
                        _ => return None,
                    };
                }
                "--from" => options.from = arguments.next()?.parse().ok()?,
                "--last" => options.last = Some(arguments.next()?.parse().ok()?),
                "--seed" => options.seed = arguments.next()?.parse().ok()?,
                "--teams" => {
                    let text = std::fs::read_to_string(arguments.next()?).ok()?;
                    options.teams = Teams::read(&text).ok()?;
                }
                "--side-quests" => options.classes.side_quests = true,
                "--no-quick-heroes" => options.classes.quick_heroes = false,
                _ => return None,
            }
        }
        Some(options)
    }
}

/// What a step was like.
struct Played {
    step: StepFile,
    /// In the game.
    time: Duration,
    here: MapId,
    level: u8,
    gold: Gold,
    skills: usize,
    deaths: usize,
    wipes: usize,
    error: Option<String>,
    /// The last that the bot said.
    said: Vec<String>,
}

fn open(atlas: &Mutex<Atlas>) -> MutexGuard<'_, Atlas> {
    // It only reads, so nothing is half done after an error in another thread
    atlas.lock().unwrap_or_else(|error| error.into_inner())
}

fn steps_of(home: &Path, campaign: &str) -> Answer<Campaign> {
    let folder = home.join(STEPS);
    let files = std::fs::read_dir(&folder).map_err(|it| format!("{STEPS}: {it}"))?;
    let files: Vec<PathBuf> = files.filter_map(|it| Some(it.ok()?.path())).collect();
    let mut all = Campaign::all_of(files).into_iter();
    let found = all.find(|it| it.name.eq_ignore_ascii_case(campaign));
    found.ok_or_else(|| format!("there are no steps for {campaign:?}"))
}

/// The quests of a step.
#[derive(Default)]
struct Quests {
    takes: BTreeSet<QuestId>,
    /// It has a part of them done.
    does: BTreeSet<QuestId>,
    /// It asks for their reward.
    ends: BTreeSet<QuestId>,
}

impl Quests {
    fn of(step: &Path) -> Answer<Self> {
        let text = std::fs::read_to_string(step).map_err(|it| it.to_string())?;
        let value = serde_json::from_str(&text).map_err(|it| it.to_string())?;
        let mut found = Self::default();
        found.look(&value);
        Ok(found)
    }

    fn look(&mut self, value: &Value) {
        match value {
            Value::Array(all) => all.iter().for_each(|it| self.look(it)),
            Value::Object(all) => {
                for (key, value) in all {
                    let those = match key.as_str() {
                        "take" => &mut self.takes,
                        "quest" | "marker" | "go_on" => &mut self.does,
                        "reward" => &mut self.ends,
                        _ => {
                            self.look(value);
                            continue;
                        }
                    };
                    those.extend(value.as_str().and_then(|it| quest(it).ok()));
                }
            }
            _ => {}
        }
    }
}

/// The outposts that a step begins in, or opens.
fn outposts_of(step: &Path) -> Answer<Vec<MapId>> {
    let text = std::fs::read_to_string(step).map_err(|it| it.to_string())?;
    let value: Value = serde_json::from_str(&text).map_err(|it| it.to_string())?;
    let names = ["start", "opens"].map(|key| value[key].as_str());
    let names = names.into_iter().flatten();
    let mut all: Vec<_> = names.filter_map(|it| maps::by_name(it, day())).collect();
    if let (Some(bot), None) = (value["bot"].as_str(), value["start"].as_str()) {
        all.extend(outposts_of(&step.with_file_name(bot))?);
    }
    Ok(all)
}

fn start(atlas: &Arc<Mutex<Atlas>>, options: &Options) -> Answer<Sim> {
    let mut all = open(atlas);
    let home = all.loader.home;
    let story = all.story.clone();
    let (first, at) = story.start()?;
    let missions = missions::all(home, false)?;
    let mission = |map: MapId| missions.iter().find(|it| it.map() == map);
    let leads = |map: MapId| match story.mission_of(map) {
        other if other != map => vec![other],
        _ => mission(map)
            .map(|it| it.told.leads_to)
            .into_iter()
            .collect(),
    };
    let known = story.all_from(first, leads);
    let mut stubs = Vec::new();
    for id in &known {
        let entry = if *id == first { at } else { all.arrives(*id)? };
        let begins = mission(*id).map(|it| it.start().0);
        let to = Some(story.mission_of(*id)).filter(|to| mission(*to).is_some());
        stubs.extend(from_afar(*id, entry, begins, to));
    }
    let begins = stubs.iter().position(|it| it.id == first);
    let begins = stubs.remove(begins.ok_or("the story begins nowhere")?);

    let profession = options.profession;
    let sheet = Sheet {
        hero: None,
        level: 1,
        is_lifted: false,
        primary: Some(profession),
        secondary: None,
        ranks: Vec::new(),
        skills: [None; 8],
        worn: Vec::new(),
    };
    let player = all.loader.fighter(&sheet)?;
    let player = player.professions(profession, None).points(0);
    let skills = story.first_skills(home, profession)?;
    let mut people = story.people(home)?;
    let tasks = story.tasks(
        &mut people,
        options.side.into(),
        &all.heroes.clone(),
        |known| all.for_quest(known),
    )?;
    // The account has them from other characters
    let classes = &options.classes;
    let in_teams = options.teams.all().iter().flat_map(|team| team.plans().0);
    let in_teams: Vec<Build> = in_teams.filter_map(|plan| plan.build).collect();
    let owners = classes.builds_of_heroes().chain(&in_teams);
    let owners = owners.map(|build| all.loader.owner_of(build));
    let owners = owners.collect::<Answer<Vec<_>>>()?;
    let blessings = priests::blessings(&all.loader.basics);
    drop(all);

    let mut scenario = Scenario::new(begins.map);
    for (effect, stay) in blessings {
        scenario = scenario.food_gives(effect, stay);
    }
    scenario = owners.into_iter().fold(scenario, Scenario::knows_skills_of);
    for FromAfar {
        id,
        is_outpost,
        map,
    } in stubs
    {
        scenario = scenario.map(map);
        if is_outpost {
            scenario = scenario.locked(id);
        }
    }
    scenario = tasks.into_iter().fold(scenario, Scenario::quest);
    let (reads, grows) = (atlas.clone(), atlas.clone());
    let sim = scenario
        .player(player)
        .skill_book(skills, 0, 0)
        .gold(Gold {
            carried: 0,
            stored: story.gold(),
        })
        .factions(Factions {
            kurzick_max: MOST_POINTS,
            luxon_max: MOST_POINTS,
            ..Factions::default()
        })
        .party_keeps_ids()
        .commands_take(COMMANDS_TAKE.0, COMMANDS_TAKE.1)
        .sleeps_longer(SLEEPS_LONGER)
        .ping_varies(PING_VARIES)
        .shows_ready_after(SHOWS_READY_AFTER)
        .reads_maps(move |id, instance| open(&reads).read(id, instance))
        .grows(move |sheet| {
            let mut atlas = open(&grows);
            let fighter = atlas.loader.fighter(sheet);
            fighter.map_err(|why| atlas.problems.push(why)).ok()
        })
        .seed(options.seed)
        .start();
    let quest = story.first_quest(profession)?;
    let experience = story.experience();
    sim.world(|world| {
        world.change_map(first);
        world.gain_experience(experience);
        if let Some(quest) = quest {
            world.begin_quest(quest);
        }
    });
    Ok(sim)
}

/// Plays the steps and prints one line about each. The answer is the last line.
pub fn run(home: &Path, options: &Options) -> Answer<String> {
    let began = Instant::now();
    let (all, problems) = play(home, options, |played| {
        println!("{}", told(played, options.json));
    })?;
    let time: Duration = all.iter().map(|it| it.time).sum();
    let failed = all.iter().filter(|it| it.error.is_some()).count();
    if options.json {
        return Ok(json!({
            "type": "end",
            "seconds": time.as_secs(),
            "failed": failed,
            "problems": problems,
        })
        .to_string());
    }
    let mut out = String::new();
    for problem in &problems {
        let _ = writeln!(out, "Not read: {problem}");
    }
    let _ = write!(
        out,
        "{} steps in {} of the game, {failed} failed. It took {:.0} s",
        all.len(),
        clock(time),
        began.elapsed().as_secs_f32(),
    );
    Ok(out)
}

/// All steps that were played, and what could not be read for them.
fn play(
    home: &Path,
    options: &Options,
    tell: impl Fn(&Played),
) -> Answer<(Vec<Played>, Vec<String>)> {
    // The maps are read as long as the program runs
    let home: &'static Path = Box::leak(home.to_owned().into_boxed_path());
    let story = Arc::new(Story::read(home, &options.campaign)?);
    let atlas = Arc::new(Mutex::new(Atlas::new(home, story, options)?));
    let sim = start(&atlas, options)?;

    let mut choices = Choices::new(Districts::Europe, Difficulty::Normal);
    let problems = choices.read_skill_rules(&home.join("skills"));
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    choices.known_foes = Arc::new(world::places_of_foes(home)?);
    choices.classes = Some(Arc::new(options.classes.clone()));
    choices.teams = options.teams.clone();
    let campaign = steps_of(home, &options.campaign)?;
    let steps = campaign.steps_for(options.profession, Some(options.side));
    let steps: Vec<StepFile> = steps.into_iter().cloned().collect();
    // Each game has a file of its own, also those of one program
    static GAMES: AtomicUsize = AtomicUsize::new(0);
    let game = GAMES.fetch_add(1, Ordering::Relaxed);
    let folder = format!("rust4gw-campaign-{}-{game}", std::process::id());
    let folder = std::env::temp_dir().join(folder);
    let player = Player {
        home,
        sim: &sim,
        options,
        choices,
        progress: ProgressFile::new(folder.join("progress.txt")),
        heroes: open(&atlas).heroes.clone(),
    };
    let level_up = |step: u32| {
        let wanted = open(&atlas).story.experience_at(step);
        sim.world(|world| world.gain_experience(wanted.saturating_sub(world.experience())));
    };
    let mut all = Vec::new();
    for step in steps {
        if step.index < options.from {
            level_up(step.index);
            player.skip(&step)?;
            // The steps that are asked for are about somebody who has skills and gear
            if has_action(&step.path, &["learn", "craft"])? {
                player.play(&step)?;
            }
            continue;
        }
        if options.last.is_some_and(|last| step.index > last) {
            break;
        }
        if all.is_empty() && options.from > 0 {
            level_up(step.index);
            let open = outposts_of(&step.path)?;
            let Quests { takes, does, ends } = Quests::of(&step.path)?;
            sim.world(|world| {
                // What is done for these was in the steps before
                for quest in &(&ends - &takes) - &does {
                    world.end_parts(quest);
                }
                for outpost in open {
                    world.mark_done(Completion::Unlocked, outpost);
                }
            });
        }
        if let Some(played) = player.play(&step)? {
            tell(&played);
            if played.error.is_some() {
                player.skip(&step)?;
            }
            all.push(played);
        }
    }
    let _ = std::fs::remove_dir_all(folder);
    let problems = open(&atlas).problems.clone();
    Ok((all, problems))
}

/// How far the quests came.
fn tell_quests(log: &[Entry], began: Duration) {
    use Happened::{QuestDone, QuestFailed, QuestGoesOn};
    for Entry { at, what } in log {
        if matches!(what, QuestDone(_) | QuestFailed(_) | QuestGoesOn(..)) {
            println!("      {} {what:?}", clock(at.saturating_sub(began)));
        }
    }
}

fn clock(time: Duration) -> String {
    let seconds = time.as_secs();
    format!(
        "{}:{:02}:{:02}",
        seconds / 3_600,
        seconds / 60 % 60,
        seconds % 60
    )
}

/// Whether a step has an action of one of these kinds.
fn has_action(step: &Path, kinds: &[&str]) -> Answer<bool> {
    let text = std::fs::read_to_string(step).map_err(|it| it.to_string())?;
    let file: Value = serde_json::from_str(&text).map_err(|it| it.to_string())?;
    let mut actions = file["actions"].as_array().into_iter().flatten();
    Ok(actions.any(|it| it["do"].as_str().is_some_and(|kind| kinds.contains(&kind))))
}

/// The heroes that a step gives, and the level that it needs.
fn heroes_of(step: &Path, all: &Heroes) -> Answer<(Vec<String>, u8)> {
    let text = std::fs::read_to_string(step).map_err(|it| it.to_string())?;
    let file: Value = serde_json::from_str(&text).map_err(|it| it.to_string())?;
    let names = file["gives_heroes"].as_array().into_iter().flatten();
    let names = names.filter_map(|it| it.as_str().map(str::to_owned));
    let names: Vec<_> = match file["only_with"].as_str() {
        // Those of the account join all at once
        Some("mercenaries") => {
            let all = all.iter().filter(|(_, (hero, _))| is_mercenary(*hero));
            all.map(|(name, _)| name.clone()).collect()
        }
        _ => names.collect(),
    };
    let level = file["level"].as_u64().and_then(|it| it.try_into().ok());
    Ok((names, level.unwrap_or(0)))
}

/// So many faction points of each side an account can have at first.
// https://wiki.guildwars.com/wiki/Faction
const MOST_POINTS: u32 = 10_000;

/// One step takes no longer. That for 10,000 faction points is the longest.
const LONGEST_STEP: Duration = Duration::from_secs(8 * 3_600);

struct Player<'a> {
    home: &'a Path,
    sim: &'a Sim,
    options: &'a Options,
    choices: Choices,
    progress: ProgressFile,
    heroes: Arc<Heroes>,
}

impl Player<'_> {
    /// As if the character had done a step.
    fn skip(&self, step: &StepFile) -> Answer<()> {
        let quests = Quests::of(&step.path)?;
        let open = outposts_of(&step.path)?;
        let second = match has_action(&step.path, &["second_profession"])? {
            true => Classes::default().second_for(self.options.profession),
            false => None,
        };
        let (names, needs_level) = heroes_of(&step.path, &self.heroes)?;
        let heroes = names.iter().filter_map(|name| self.heroes.get(name));
        self.sim.world(|world| {
            for quest in quests.ends {
                world.do_quest(quest);
            }
            for quest in quests.takes {
                world.begin_quest(quest);
            }
            if let Some(second) = second {
                world.choose_second_profession(second);
            }
            let level = world.player().map_or(0, |it| it.level);
            for (hero, is) in heroes.filter(|_| level >= needs_level) {
                world.gain_hero(*hero, is.clone());
            }
            for outpost in open {
                world.mark_done(Completion::Unlocked, outpost);
            }
        });
        Ok(())
    }

    /// `None` if there was nothing to do.
    fn play(&self, step: &StepFile) -> Answer<Option<Played>> {
        let campaign = steps_of(self.home, &self.options.campaign)?;
        let (name, index) = (&self.options.campaign, step.index);
        let noted = self.progress.clear(WHO, name);
        noted.map_err(|it| it.to_string())?;
        let noted = self.progress.resume_from(WHO, name, index);
        noted.map_err(|it| it.to_string())?;
        let choices = CampaignChoices {
            user: self.choices.clone(),
            character: WHO.to_owned(),
            side: Some(self.options.side),
            last: Some(index),
            progress: self.progress.clone(),
            local_time: || "2027-01-01 12:00".to_owned(),
        };
        let bot = CampaignBot::new(campaign, choices, day()).map_err(|it| format!("{it:?}"))?;
        let sim = self.sim;
        let began = sim.world(|world| {
            world.take_log();
            world.now()
        });
        let control = Control::new();
        let stop = control.clone();
        sim.world(|world| world.after(LONGEST_STEP, move |_| stop.stop()));
        let said = RefCell::new(Vec::new());
        let session = Session::new(sim, control, 1, |event| {
            if let Event::Message { text, .. } = event {
                if self.options.talks {
                    let now = sim.world(|world| world.now()).saturating_sub(began);
                    println!("    {} {text}", clock(now));
                    if text.starts_with("The player is dead") {
                        self.tell_who_fights();
                    }
                }
                said.borrow_mut().push(text);
            }
        });
        let result = bot.run(&session);
        if self.options.talks && result.is_err() {
            self.tell_who_fights();
        }
        let here = session.map().map(|it| it.id).unwrap_or(MapId(0));
        let me = session.player().ok();
        let level = me.as_ref().map_or(0, |it| it.level);
        let me = me.map_or(AgentId(0), |it| it.id);
        let gold = session.gold().unwrap_or_default();
        let build = session.build(Member::Player).ok();
        let bar = build.map_or(0, |it| it.skills.iter().flatten().count());
        drop(session);
        let log = sim.world(World::take_log);
        if self.options.talks {
            tell_quests(&log, began);
        }
        let count = |what: Happened| log.iter().filter(|it| it.what == what).count();
        let (deaths, wipes) = (count(Happened::Died(me)), count(Happened::Defeated));
        let said = said.into_inner();
        // The story goes on without some steps
        let failed = format!("Step {} failed: ", step.label());
        let gone_on = said.iter().find_map(|it| it.strip_prefix(&failed));
        let error = result.err().map(|it| it.to_string());
        let last = said.len().saturating_sub(LAST_WORDS);
        Ok(Some(Played {
            step: step.clone(),
            time: sim.world(|world| world.now()).saturating_sub(began),
            here,
            level,
            gold,
            skills: bar,
            deaths,
            wipes,
            error: error.or(gone_on.map(str::to_owned)),
            said: said[last..].to_vec(),
        }))
    }

    /// Who fights where the player has died, for finding out why.
    fn tell_who_fights(&self) {
        let (at, all) = self.sim.world(|world| {
            let at = world.player().map(|it| it.position).unwrap_or_default();
            (at, world.fighting_near(at, FIGHT))
        });
        println!("      at {:.0}, {:.0}", at.x, at.y);
        for (who, _, agent, _) in all {
            let (model, level) = (agent.model.0, agent.level);
            let health = agent.health * 100.0;
            println!("      {who:?}: model {model}, level {level}, {health:.0} % health");
        }
    }
}

/// One line about a step, for a person or as JSON.
fn told(played: &Played, is_json: bool) -> String {
    let Played { step, .. } = played;
    if is_json {
        return json!({
            "type": "step",
            "index": step.index,
            "name": step.name,
            "seconds": played.time.as_secs(),
            "map": map_name(played.here),
            "level": played.level,
            "gold": played.gold.carried,
            "stored": played.gold.stored,
            "skills": played.skills,
            "deaths": played.deaths,
            "defeats": played.wipes,
            "error": played.error,
            "said": played.said,
        })
        .to_string();
    }
    let error = played.error.as_ref();
    let error = error.map(|it| format!("\n  FAILED: {it}\n    {}", played.said.join("\n    ")));
    format!(
        "{:04} {}: {} in {}, level {}, {} skills, {} gold and {} in the chest, {} dead, {} defeats{}",
        step.index,
        step.name,
        clock(played.time),
        map_name(played.here),
        played.level,
        played.skills,
        played.gold.carried,
        played.gold.stored,
        played.deaths,
        played.wipes,
        error.unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use gw_api::npc::{NpcFilter, talk};
    use gw_core::{Command, DialogId, Game, HeroId, Position};

    use super::*;

    fn home() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn options(words: &str) -> Options {
        Options::read(words.split(' ').map(str::to_owned)).unwrap()
    }

    /// A mistake in a name would only be noticed when the party gets there, and some stories take hours.
    #[test]
    fn everybody_and_every_map_of_a_story_is_known_on_both_sides() {
        let home: &'static Path = Box::leak(home().into_boxed_path());
        for side in ["kurzick", "luxon"] {
            let story = Arc::new(Story::read(home, "Factions").unwrap());
            let options = options(&format!("Factions --side {side}"));
            let atlas = Atlas::new(home, story, &options).unwrap();
            let atlas = Arc::new(Mutex::new(atlas));
            assert_eq!(start(&atlas, &options).err(), None);
            assert_eq!(open(&atlas).problems, [""; 0]);
        }
    }

    /// What can go wrong between the data, the bot and the simulated game: people who stand elsewhere, quests that nobody gives, crafters
    /// without wares, and exits that lead nowhere.
    #[test]
    fn a_new_warrior_gets_a_party_and_armor() {
        let options = options("Factions --last 25 --seed 1");
        let (all, problems) = play(&home(), &options, |_| {}).unwrap();
        assert_eq!(problems, [""; 0]);
        let errors: Vec<_> = all.iter().filter_map(|it| it.error.as_ref()).collect();
        assert_eq!(errors, [""; 0]);
        let steps: Vec<u32> = all.iter().map(|it| it.step.index).collect();
        assert_eq!(steps, [10, 20, 25]);
        // Armor costs gold, which comes from the storage chest
        assert!(all[1].gold.stored == all[0].gold.stored);
        assert!(all[2].gold.stored < all[1].gold.stored);
    }

    /// What is made for one class is of no use for another one, and takes other materials.
    #[test]
    fn a_crafter_shows_each_class_its_own_armor() {
        let options = options("Factions --last 25 --seed 1 --profession Necromancer");
        let (all, _) = play(&home(), &options, |_| {}).unwrap();
        let said = all[2].said.join("\n");
        assert!(said.contains("Crafted 5 pieces"), "{said}");
    }

    /// Two of the eight are in the team, as a mesmer and as a necromancer.
    /// https://wiki.guildwars.com/wiki/Mercenary_Hero: they have level 20, and neither skills nor weapons at first.
    #[test]
    fn the_mercenaries_of_the_team_join_in_kaineng_center() {
        let home: &'static Path = Box::leak(home().into_boxed_path());
        let teams = Teams::read(
            r#"{"team_4": {
                "hero_1": "Mercenary Hero 1", "load_hero_1_build": true, "hero_1_build": "OQhCAswDNIHM9MdDBc6FoIA",
                "hero_2": "Mercenary Hero 4", "load_hero_2_build": true, "hero_2_build": "OAljUwGpZS8Y7Y1YVVUBKgbh4B",
                "hero_3": "Koss"
            }}"#,
        );
        let options = Options {
            teams: teams.unwrap(),
            ..options("Factions")
        };
        let story = Arc::new(Story::read(home, &options.campaign).unwrap());
        let atlas = Atlas::new(home, story, &options).unwrap();
        let atlas = Arc::new(Mutex::new(atlas));
        let sim = start(&atlas, &options).unwrap();
        let kaineng = maps::by_name("KAINENG_CENTER_DEFAULT", day()).unwrap();
        {
            let session = Session::new(&sim, Control::new(), 1, |_| {});
            let loads = Duration::from_secs(20);
            session.sleep(loads).unwrap();
            sim.world(|world| world.change_map_to(kaineng, Position::new(1_300.0, -4_900.0)));
            session.sleep(loads).unwrap();
            assert_eq!(open(&atlas).problems, [""; 0]);
            assert_eq!(session.own_heroes().unwrap(), []);
            let hayate = NpcFilter {
                at: Some(Position::new(1_462.0, -5_085.0)),
                model: None,
            };
            let lets_them = gw_core::Answer::Id(DialogId(0x80_0004));
            talk(&session, &hayate, &[lets_them]).unwrap();
            assert_eq!(session.own_heroes().unwrap(), [HeroId(28), HeroId(31)]);
            session.send(Command::AddHero(HeroId(28))).unwrap();
            session.sleep(Duration::from_secs(5)).unwrap();
        }
        let joined = sim.party().unwrap().heroes;
        let mesmer = sim.agent(joined[0].agent.unwrap()).unwrap().unwrap();
        assert_eq!(
            (mesmer.level, mesmer.primary),
            (20, Some(Profession::Mesmer))
        );
    }
}
