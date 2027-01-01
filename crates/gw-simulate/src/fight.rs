//! Plays one fight of a recording again: the same party against the same foes, from where they stood, with one thing changed. So it can
//! be said what would have saved somebody who died in it.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use gw_api::travel::Districts;
use gw_core::{Bot as _, Control, Difficulty, MapId, Position, Session};
use gw_engine::pathing::WalkMap;
use gw_engine::tactics::RuleBook;
use gw_json::{Choices, File, JsonBot, read_text};
use gw_record::deaths::Fight;
use gw_record::world::{self, SeenBuild, Skill};
use gw_sim::{Happened, World};

use super::{Answer, BOT, Loader, Party, Place, Table, all_at_once, walkable};

/// A fight is given up after twice the time that it took, and this.
const MORE_TIME: Duration = Duration::from_secs(120);
/// So often it is looked whether all foes are dead.
const LOOK: Duration = Duration::from_millis(500);
/// Heroes who stand apart have so much room between them and the others. Most skills for an area reach 156 to 312.
const APART: f32 = 700.0;
/// How far from the foes a party stands that fights them: a little less than most skills reach.
const FIGHTS_FROM: f32 = 1_100.0;
/// A skill is only worth trying with at least this rank.
const GOOD_RANK: u32 = 8;
/// Of the builds that were recorded most.
const BUILDS: usize = 10;
/// How often each change is played: all of them, and then the best.
const FIRST: u64 = 4;
const THEN: u64 = 30;
const BEST: usize = 10;
/// So many of them are told.
const TOLD: usize = 4;
/// Of a t-test: 19 of 20 changes that make no difference are below it.
const SURELY: f32 = 1.68;

/// What is different from the recorded party.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Change {
    Nothing,
    /// Two groups of heroes stand apart from each other and from the player.
    Apart,
    /// Somebody has another skill at this place of the bar, which begins with 0.
    Skill {
        member: usize,
        slot: usize,
        skill: u32,
    },
    /// Somebody has one of the builds of [`Again::builds`] instead.
    Build {
        member: usize,
        build: usize,
    },
}

/// What came of one run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outcome {
    /// Of the party. Somebody who is revived can die again.
    pub deaths: u32,
    /// Nobody was left.
    pub is_wiped: bool,
    /// How bad it was: the part of the party that died, and for one that was wiped 1 and the part of the foes that was left.
    pub harm: f32,
}

/// All runs of one change.
#[derive(Clone, Debug, PartialEq)]
pub struct Tried {
    pub change: Change,
    pub runs: Vec<Outcome>,
}

impl Tried {
    /// On average.
    pub fn deaths(&self) -> f32 {
        self.mean(|run| run.deaths as f32)
    }

    pub fn survived(&self) -> usize {
        self.runs.iter().filter(|run| !run.is_wiped).count()
    }

    fn harm(&self) -> f32 {
        self.mean(|run| run.harm)
    }

    fn mean(&self, of: impl Fn(&Outcome) -> f32) -> f32 {
        self.runs.iter().map(of).sum::<f32>() / self.runs.len().max(1) as f32
    }

    /// Welch's t-test. Otherwise chance would find something in every fight.
    fn is_surely_better_than(&self, other: &Self) -> bool {
        let error = |all: &Self| {
            let mean = all.harm();
            let free = all.runs.len().saturating_sub(1).max(1);
            all.mean(|run| (run.harm - mean).powi(2)) / free as f32
        };
        let less = other.harm() - self.harm();
        let error = (error(self) + error(other)).sqrt();
        less > 0.0 && less > SURELY * error
    }
}

/// How far a search is.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// Runs that were played, of so many.
    Played(usize, usize),
    /// The fight as it was.
    AsItWas(Tried),
}

/// A fight that can be played.
pub struct Again<'a> {
    loader: Loader<'a>,
    place: Place,
    table: Table,
    /// As recorded, the player first.
    party: Vec<SeenBuild>,
    /// Of heroes in other recordings, which nobody of the party has.
    builds: Vec<SeenBuild>,
    /// Skills that somebody of these or those has.
    pool: BTreeSet<u32>,
    together: File,
    /// Without it nobody knows where there is room to stand apart.
    apart: Option<File>,
    rules: Option<Arc<RuleBook>>,
    known_foes: Arc<BTreeMap<MapId, Vec<Position>>>,
    longest: Duration,
}

impl<'a> Again<'a> {
    /// `party` is that of the same recording: [`world::team`].
    pub fn new(home: &'a Path, party: Vec<SeenBuild>, fight: &Fight) -> Answer<Self> {
        let id = MapId(fight.map);
        let database = world::keep_open(home)?;
        let mut loader = Loader::new(home)?;
        loader.is_hard = fight.hard_mode;
        // Only what the party had on in this fight
        loader.used.retain(|effect| fight.effects.contains(effect));
        let player = fight.party.iter().find(|it| it.number == 0);
        let player = player.ok_or("nobody knows where the player stood")?;
        let mut place = loader.map(id, Some(player.at))?;
        let ground = world::ground(home, id.0, loader.is_mission)?
            .ok_or("the ground of this map is not known")?;
        // Nobody comes back at a shrine, and nobody else is there
        place.shrines.clear();
        place.allies.clear();
        place.bells.clear();
        place.mission = None;
        let models: BTreeSet<u32> = fight.foes.iter().map(|foe| foe.model).collect();
        let camps = loader.camps(id, &models)?;
        let foes = fight.foes.iter().map(|foe| {
            let level = (foe.level, fight.hard_mode);
            let at = position(foe.at);
            let made = loader.foe(id, foe.model, level, at)?;
            let made = made.plane(foe.plane).in_group(foe.group);
            let made = match camps.get(&foe.model) {
                Some(camp) => made.camp(camp.number, camp.fights.iter().copied()),
                None => made,
            };
            // Those who came to the fight later do so again
            let way: Vec<_> = foe.way.iter().copied().map(position).collect();
            let made = match way.is_empty() {
                true => made,
                false => made.patrols(foe.speed, way),
            };
            Ok(made.begins_in_sight())
        });
        place.foes = foes.collect::<Answer<Vec<_>>>()?;
        let known_foes: Vec<_> = fight.foes.iter().map(|foe| position(foe.at)).collect();
        if party.first().is_none_or(|it| it.is_hero) {
            return Err("nobody knows what the player played".into());
        }
        let table = Table::of(&loader)?;
        let builds = world::builds(home)?.into_iter();
        let builds = builds
            .filter(|it| it.is_hero && it.skills.iter().any(|id| *id != 0))
            .filter(|it| !party.iter().any(|own| is_same(&own.skills, &it.skills)))
            .take(BUILDS);
        let builds: Vec<_> = builds.collect();
        let bars = party.iter().chain(&builds).flat_map(|it| &it.skills);
        let pool: BTreeSet<u32> = bars.copied().filter(|id| *id != 0).collect();
        loader.learn(&pool.iter().copied().collect::<Vec<_>>())?;
        drop(database);
        let auto = std::fs::read_to_string(home.join(BOT)).map_err(|it| it.to_string())?;
        let together = bot(&auto, &[])?;
        let heroes = party.len().saturating_sub(1);
        let apart = stands(
            &WalkMap::new(&walkable(&ground)),
            position(player.at),
            &known_foes,
        );
        let apart = apart.filter(|_| heroes >= 2).map(|[left, right]| {
            let half = heroes.div_ceil(2);
            let (one, other): (Vec<_>, Vec<_>) = (1..=heroes).partition(|hero| *hero <= half);
            bot(&auto, &[(left, one), (right, other)])
        });
        let mode = mode_of(fight.hard_mode);
        let mut choices = Choices::new(Districts::Europe, mode);
        let problems = choices.read_skill_rules(&home.join("skills"));
        if !problems.is_empty() {
            return Err(problems.join("\n"));
        }
        Ok(Self {
            loader,
            place,
            table,
            party,
            builds,
            pool,
            together,
            apart: apart.transpose()?,
            rules: choices.skill_rules,
            known_foes: Arc::new([(id, known_foes)].into()),
            longest: Duration::from_millis(2 * (fight.to - fight.from)) + MORE_TIME,
        })
    }

    /// The bars of the party, the player first.
    pub fn party(&self) -> &[SeenBuild] {
        &self.party
    }

    /// Those that somebody of the party can have instead of the own one.
    pub fn builds(&self) -> &[SeenBuild] {
        &self.builds
    }

    /// What somebody can take: the skills of its two professions that the party of any recording has used.
    pub fn skills_for(&self, member: usize) -> Vec<u32> {
        let Some(build) = self.party.get(member) else {
            return Vec::new();
        };
        let skills = self.pool.iter().filter(|id| !build.skills.contains(id));
        let skills = skills.filter(|id| {
            let skill = self.loader.skills.get(id);
            skill.is_some_and(|skill| can_have(build, skill))
        });
        skills.copied().collect()
    }

    /// All that are worth trying.
    pub fn changes(&self) -> Vec<Change> {
        let mut all = Vec::new();
        if self.apart.is_some() {
            all.push(Change::Apart);
        }
        for (member, build) in self.party.iter().enumerate() {
            if let Some(slot) = self.least_used(build) {
                let skills = self.skills_for(member).into_iter();
                // Another elite skill would need the place of the first one
                let is_usual = |id: &u32| self.loader.skills.get(id).is_some_and(|it| !it.elite);
                all.extend(skills.filter(is_usual).map(|skill| Change::Skill {
                    member,
                    slot,
                    skill,
                }));
            }
            if build.is_hero {
                all.extend((0..self.builds.len()).map(|build| Change::Build { member, build }));
            }
        }
        all
    }

    /// The place of the skill that somebody would miss least. One that brings back the dead is worth more than one fight shows.
    fn least_used(&self, build: &SeenBuild) -> Option<usize> {
        let slots = build.skills.iter().enumerate();
        let slots = slots.filter(|(_, id)| {
            let skill = self.loader.skills.get(id);
            let mut does = skill.into_iter().flat_map(|it| &it.does);
            **id == 0 || skill.is_some_and(|it| !it.elite) && !does.any(|it| it.what == "resurrect")
        });
        let uses = |id: &u32| build.used.get(id).copied().unwrap_or(0);
        let least = slots.min_by_key(|(_, id)| uses(id));
        least.map(|(slot, _)| slot)
    }

    /// Plays each change with each of these numbers for the dice. Those that were not played because of `is_stopped` are missing.
    pub fn play(
        &mut self,
        changes: &[Change],
        seeds: Range<u64>,
        has_played: &(dyn Fn() + Sync),
        is_stopped: &(dyn Fn() -> bool + Sync),
    ) -> Answer<Vec<Tried>> {
        let parties = changes.iter().map(|change| self.with(change));
        let parties = parties.collect::<Answer<Vec<_>>>()?;
        let all = (0..changes.len()).flat_map(|at| seeds.clone().map(move |seed| (at, seed)));
        let all: Vec<_> = all.collect();
        let played = all_at_once(&all, |(at, seed)| {
            if is_stopped() {
                return Ok(None);
            }
            let bot = match (&changes[*at], &self.apart) {
                (Change::Apart, Some(apart)) => apart,
                _ => &self.together,
            };
            let outcome = self.once(bot, &parties[*at], *seed).map(Some);
            has_played();
            outcome
        });
        let mut tried: Vec<_> = changes
            .iter()
            .map(|change| Tried {
                change: change.clone(),
                runs: Vec::new(),
            })
            .collect();
        for ((at, _), outcome) in all.iter().zip(played) {
            let outcome = outcome.ok_or("a run stopped with an error in the program")??;
            tried[*at].runs.extend(outcome);
        }
        Ok(tried)
    }

    /// The party with this change.
    fn with(&mut self, change: &Change) -> Answer<Party> {
        let mut builds = self.party.clone();
        match change {
            Change::Nothing | Change::Apart => {}
            Change::Skill {
                member,
                slot,
                skill,
            } => {
                let build = builds.get_mut(*member).ok_or("there is no such member")?;
                let place = build.skills.get_mut(*slot).ok_or("there is no such slot")?;
                *place = *skill;
                // One that nobody has used would count as switched off
                build.used.insert(*skill, u32::MAX);
            }
            Change::Build { member, build } => {
                let build = self.builds.get(*build).ok_or("there is no such build")?;
                *builds.get_mut(*member).ok_or("there is no such member")? = build.clone();
            }
        }
        self.loader.party_of(&builds, usize::MAX)
    }

    fn once(&self, file: &File, party: &Party, seed: u64) -> Answer<Outcome> {
        let is_hard = self.loader.is_hard;
        let mut choices = Choices::new(Districts::Europe, mode_of(is_hard));
        choices.skill_rules = self.rules.clone();
        choices.known_foes = self.known_foes.clone();
        let bot = JsonBot::on_its_map(file, choices).map_err(|it| format!("{it:?}"))?;
        let scenario = self
            .table
            .scenario(std::slice::from_ref(&self.place), party, is_hard);
        let sim = scenario.seed(seed).start();
        let longest = self.longest;
        sim.world(|world| world.after(longest, |world| world.close_client()));
        sim.world(|world| world.after(LOOK, ends_with_the_foes));
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        // It always ends with an error: the map is left, or the game is closed
        let _ = bot.run(&session);
        let size = 1 + party.1.len() as u32;
        let log = sim.log();
        let of_party = |id: &gw_core::AgentId| id.0 <= size;
        let died = log
            .iter()
            .filter(|entry| matches!(&entry.what, Happened::Died(id) if of_party(id)));
        let deaths = died.count() as u32;
        let is_wiped = log.iter().any(|it| matches!(it.what, Happened::Defeated));
        let foes = self.place.foes.len().max(1) as f32;
        let harm = match is_wiped {
            true => 1.0 + sim.world(|world| living(world)) as f32 / foes,
            false => deaths.min(size) as f32 / size as f32,
        };
        Ok(Outcome {
            deaths,
            is_wiped,
            harm,
        })
    }

    /// Tries all changes, and then the best of them more often. Those that are surely better than the fight as it was come out, the best
    /// first, and only if nobody has stopped it.
    pub fn search(
        &mut self,
        tell: &(dyn Fn(News) + Sync),
        is_stopped: &(dyn Fn() -> bool + Sync),
    ) -> Answer<Vec<Tried>> {
        let changes = self.changes();
        let first = changes.len() * FIRST as usize;
        let of = THEN as usize + first + BEST.min(changes.len()) * THEN as usize;
        let done = AtomicUsize::new(0);
        let has_played = || tell(News::Played(done.fetch_add(1, Ordering::Relaxed) + 1, of));
        let as_it_was = self.play(&[Change::Nothing], 0..THEN, &has_played, is_stopped)?;
        let as_it_was = as_it_was
            .into_iter()
            .next()
            .ok_or("the fight was not played")?;
        if is_stopped() {
            return Ok(Vec::new());
        }
        tell(News::AsItWas(as_it_was.clone()));
        let mut tried = self.play(&changes, 0..FIRST, &has_played, is_stopped)?;
        tried.sort_by(|a, b| a.harm().total_cmp(&b.harm()));
        let best: Vec<_> = tried.into_iter().take(BEST).map(|it| it.change).collect();
        // Other dice, or those that were only lucky would stay so
        let mut best = self.play(&best, FIRST..FIRST + THEN, &has_played, is_stopped)?;
        if is_stopped() {
            return Ok(Vec::new());
        }
        best.retain(|it| it.is_surely_better_than(&as_it_was));
        best.sort_by(|a, b| a.harm().total_cmp(&b.harm()));
        // The same skill or build only once, for whom it helps most
        let mut seen = BTreeSet::new();
        best.retain(|it| match it.change {
            Change::Skill { skill, .. } => seen.insert((0, skill)),
            Change::Build { build, .. } => seen.insert((1, build as u32)),
            _ => true,
        });
        best.truncate(TOLD);
        Ok(best)
    }
}

fn position((x, y): (i32, i32)) -> Position {
    Position::new(x as f32, y as f32)
}

fn mode_of(is_hard: bool) -> Difficulty {
    if is_hard {
        Difficulty::Hard
    } else {
        Difficulty::Normal
    }
}

fn is_same(one: &[u32], other: &[u32]) -> bool {
    one.iter().collect::<BTreeSet<_>>() == other.iter().collect::<BTreeSet<_>>()
}

fn can_have(build: &SeenBuild, skill: &Skill) -> bool {
    let professions = [build.profession.as_deref(), build.secondary.as_deref()];
    let is_own = skill.list == "common" || professions.contains(&Some(skill.list.as_str()));
    let rank = skill.attribute.as_deref().map(|name| build.ranks.get(name));
    // Titles are no ranks of the build, and only the player has skills for them
    let is_good = match rank {
        Some(rank) => rank.is_some_and(|rank| *rank >= GOOD_RANK) || skill.pve_only,
        None => true,
    };
    is_own && is_good && skill.kind.is_none() && !(skill.pve_only && build.is_hero)
}

/// The bot that clears a map, after sending heroes to these places.
fn bot(auto: &str, flags: &[(Position, Vec<usize>)]) -> Answer<File> {
    let mut bot: serde_json::Value = serde_json::from_str(auto).map_err(|it| it.to_string())?;
    if let Some(actions) = bot["actions"].as_array_mut() {
        let flags = flags.iter().rev().map(|(at, heroes)| {
            let at = [at.x.round() as i32, at.y.round() as i32];
            serde_json::json!({"do": "flag", "at": at, "heroes": heroes})
        });
        for flag in flags {
            actions.insert(0, flag);
        }
    }
    let read = read_text(&bot.to_string(), Path::new(BOT), SystemTime::now());
    read.map_err(|mistakes| format!("{mistakes:?}"))
}

/// Two places from which heroes reach the first foes, apart from each other and from the way of the player.
fn stands(map: &WalkMap, player: Position, foes: &[Position]) -> Option<[Position; 2]> {
    let near = foes
        .iter()
        .min_by(|a, b| player.distance_to(**a).total_cmp(&player.distance_to(**b)))?;
    let way = player.distance_to(*near).max(1.0);
    let ahead = ((near.x - player.x) / way, (near.y - player.y) / way);
    let to = (way - FIGHTS_FROM).max(0.0);
    let middle = Position::new(player.x + ahead.0 * to, player.y + ahead.1 * to);
    let beside = |side: f32| {
        // As far as there is ground
        let parts = [1.0, 0.75, 0.5].into_iter();
        let mut places = parts.map(|part| {
            let away = APART * part * side;
            Position::new(middle.x - ahead.1 * away, middle.y + ahead.0 * away)
        });
        places.find_map(|at| {
            map.nearest_walkable(at, None, 1)
                .map(|cell| map.center(cell))
        })
    };
    Some([beside(1.0)?, beside(-1.0)?])
}

fn living(world: &World) -> usize {
    let foes = world.foes();
    foes.iter().filter(|foe| !foe.is_dead()).count()
}

/// The bot would look for more foes on the whole map.
fn ends_with_the_foes(world: &mut World) {
    if living(world) == 0 {
        return world.close_client();
    }
    world.after(LOOK, ends_with_the_foes);
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::path::PathBuf;

    use gw_core::{Edge, Trapezoid, Walkable};
    use gw_data::skills::by_name;
    use gw_record::deaths::{FoeInFight, Member};

    use super::*;

    const ELITE: &str = "Energy Surge";
    const MISTRUST: &str = "Mistrust";
    const REVIVE: &str = "Flesh of My Flesh";

    fn home() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn id(name: &str) -> u32 {
        by_name(name).next().unwrap().0
    }

    fn mesmer(is_hero: bool, skills: &[(&str, u32)]) -> SeenBuild {
        SeenBuild {
            is_hero,
            profession: Some("mesmer".into()),
            secondary: Some("ritualist".into()),
            skills: skills.iter().map(|(name, _)| id(name)).collect(),
            used: skills
                .iter()
                .map(|(name, times)| (id(name), *times))
                .collect(),
            fight_seconds: 60.0,
            ranks: [
                ("Domination Magic".to_owned(), 14),
                ("Restoration Magic".to_owned(), 3),
            ]
            .into(),
            max_health: Some(500),
            ..SeenBuild::default()
        }
    }

    /// The player with heroes against Jade Brotherhood Mages of Wajjun Bazaar, at a place of a real recording.
    fn again(home: &Path, foes: u32) -> Again<'_> {
        const MAGE: &str = "Jade Brotherhood Mage";
        let kinds = world::kinds(home).unwrap().into_iter();
        let mage = kinds
            .filter(|it| it.name.as_deref() == Some(MAGE))
            .max_by_key(|it| it.stats.len())
            .unwrap();
        let foe = |number: u32| FoeInFight {
            agent: 100 + number,
            model: mage.model,
            level: 26,
            profession: Some("elementalist".into()),
            name: Some(MAGE.into()),
            at: (-4_400 - 60 * number as i32, 16_500),
            plane: 0,
            way: Vec::new(),
            speed: 0.0,
            joined: 10_000,
            died: None,
            group: 1,
        };
        let member = |number: usize| Member {
            agent: 1 + number as u32,
            number,
            hero: (number > 0).then(|| format!("Hero {number}")),
            at: (-2_663, 16_531),
            plane: 0,
        };
        let fight = Fight {
            map: 239,
            hard_mode: true,
            from: 10_000,
            to: 40_000,
            party: (0..3).map(member).collect(),
            foes: (0..foes).map(foe).collect(),
            effects: BTreeSet::new(),
            hits: Vec::new(),
            deaths: Vec::new(),
        };
        let bar = [(ELITE, 9), (MISTRUST, 7), (REVIVE, 0), ("Shatter Hex", 2)];
        let party = vec![
            mesmer(false, &bar[..2]),
            mesmer(true, &bar),
            mesmer(true, &bar),
        ];
        Again::new(home, party, &fight).unwrap()
    }

    #[test]
    fn only_changes_that_somebody_can_make_are_tried() {
        let home = home();
        let again = again(&home, 3);
        let changes = again.changes();
        assert!(changes.contains(&Change::Apart));
        let mut skills = 0;
        for change in &changes {
            let Change::Skill {
                member,
                slot,
                skill,
            } = change
            else {
                continue;
            };
            skills += 1;
            let known = &again.loader.skills[skill];
            // The skill that was used least and does not bring back the dead
            assert_eq!(*slot, if *member == 0 { 1 } else { 3 }, "{}", known.name);
            assert!(!known.elite, "{}", known.name);
            assert!(!known.pve_only || *member == 0, "{}", known.name);
            assert!(
                ["mesmer", "ritualist", "common"].contains(&known.list.as_str()),
                "{}",
                known.name
            );
            // 3 is too low a rank
            assert_ne!(
                known.attribute.as_deref(),
                Some("Restoration Magic"),
                "{}",
                known.name
            );
            assert!(
                !again.party[*member].skills.contains(skill),
                "{}",
                known.name
            );
        }
        assert!(skills > 0);
        assert!(
            changes
                .iter()
                .all(|it| !matches!(it, Change::Build { member: 0, .. }))
        );
    }

    #[test]
    fn a_fight_is_played_with_the_change_and_the_same_dice_give_the_same_end() {
        let home = home();
        let mut again = again(&home, 1);
        let change = Change::Skill {
            member: 1,
            slot: 0,
            skill: 0,
        };
        let both = [Change::Nothing, change];
        let played = again.play(&both, 0..3, &|| (), &|| false).unwrap();
        assert_eq!(played[0].change, Change::Nothing);
        assert_eq!((played[0].runs.len(), played[1].runs.len()), (3, 3));
        // Three against one: of 200 such fights they won 172
        assert!(played[0].survived() > 0);
        assert_eq!(again.play(&both, 0..3, &|| (), &|| false).unwrap(), played);
        // Nobody can stand against so many
        let mut many = self::again(&home, 12);
        let [lost] = many
            .play(&[Change::Nothing], 0..2, &|| (), &|| false)
            .unwrap()
            .try_into()
            .unwrap();
        assert_eq!((lost.survived(), lost.deaths() >= 3.0), (0, true));
    }

    #[test]
    fn whoever_stops_it_gets_no_changes() {
        let home = home();
        let mut again = again(&home, 1);
        let played = again
            .play(&[Change::Nothing], 0..5, &|| (), &|| true)
            .unwrap();
        assert_eq!(played[0].runs, []);
        assert_eq!(again.search(&|_| (), &|| true).unwrap(), []);
    }

    fn tried(harms: &[f32]) -> Tried {
        let run = |harm: &f32| Outcome {
            deaths: (harm * 8.0) as u32,
            is_wiped: *harm > 1.0,
            harm: *harm,
        };
        Tried {
            change: Change::Nothing,
            runs: harms.iter().map(run).collect(),
        }
    }

    #[test]
    fn a_change_is_only_better_if_chance_does_not_explain_it() {
        let bad = tried(&[1.5, 1.2, 0.5, 1.8, 1.4, 1.6]);
        // 0.2 on average instead of 1.33
        assert!(tried(&[0.1, 0.3, 0.2, 0.0, 0.4, 0.2]).is_surely_better_than(&bad));
        // 1.22 on average, with the same spread
        assert!(!tried(&[1.4, 1.1, 0.4, 1.7, 1.3, 1.4]).is_surely_better_than(&bad));
        assert!(!bad.is_surely_better_than(&bad));
    }

    #[test]
    fn heroes_stand_apart_on_both_sides_where_there_is_ground() {
        let floor = |height: f32| Walkable {
            trapezoids: vec![Trapezoid {
                plane: 0,
                top: Edge {
                    y: height,
                    left: 0.0,
                    right: 6_000.0,
                },
                bottom: Edge {
                    y: -height,
                    left: 0.0,
                    right: 6_000.0,
                },
            }],
            links: Vec::new(),
            exits: Some(Vec::new()),
            complete: true,
        };
        let player = Position::new(500.0, 0.0);
        let foes = [Position::new(5_500.0, 0.0), Position::new(4_000.0, 0.0)];
        let near = |[one, other]: [Position; 2], x: f32, y: f32| {
            // A square of the ground is 100 wide at most
            one.distance_to(Position::new(x, y)) < 100.0
                && other.distance_to(Position::new(x, -y)) < 100.0
        };
        // 1,100 before the nearest foe
        let wide = stands(&WalkMap::new(&floor(2_000.0)), player, &foes).unwrap();
        assert!(near(wide, 2_900.0, 700.0), "{wide:?}");
        let narrow = stands(&WalkMap::new(&floor(420.0)), player, &foes).unwrap();
        assert!(near(narrow, 2_900.0, 370.0), "{narrow:?}");
        assert!(narrow.iter().all(|at| at.y.abs() < 420.0), "{narrow:?}");
        assert_eq!(stands(&WalkMap::new(&floor(100.0)), player, &foes), None);
    }
}
