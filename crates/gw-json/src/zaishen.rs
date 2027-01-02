//! Plays what the Zaishen want today: takes the quests from their signs, lets other bots play them, and hands them in.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use gw_api::inventory::bags;
use gw_api::npc::{NpcFilter, wait_for_dialog};
use gw_api::quests::{QuestStep, find_quest, quest_of};
use gw_api::travel::travel_to;
use gw_core::{Answer, BagIndex, Error, Instance, MapId, ModelId, QuestId, Result, Session};
use gw_data::outposts::{self, Outpost};
use gw_data::zaishen::{self, ZaishenKind, ZaishenQuest};
use gw_engine::{Ended, Sweep, Talk, Talked};

use crate::campaign::{Tries, play_with_tries, watch_dialogs};
use crate::format::{
    Action, ActionKind, Bot, BountyBot, Content, Mode, PartySetup, Play, Team, Zaishen,
};
use crate::play::stage::{Stage, Supplies};
use crate::play::step::ATTEMPTS;
use crate::play::talk::{find_named, named_in_sight};
use crate::play::{JsonBot, map_name};
use crate::setup::{Choices, ScriptPlayer, Setup};
use crate::{File, Mistake, read_file};

/// Gives the rewards, in both towns.
// https://wiki.guildwars.com/wiki/Zaishen_Challenge_Quest
const COLLECTOR: &str = "Zehnchu";
/// So many quests of a kind can be in the log. Then the sign has no more.
// The same page
const MOST_IN_LOG: usize = 3;

/// The NPC that is the sign for a kind of quest.
// The same page
fn sign_of(kind: ZaishenKind) -> &'static str {
    match kind {
        ZaishenKind::Mission => "Zaishen Mission",
        ZaishenKind::Bounty => "Zaishen Bounty",
        ZaishenKind::Vanquish => "Zaishen Vanquish",
    }
}

/// For somebody who stands where the player arrives.
const SIGHT_LIMIT: Duration = Duration::from_secs(5);
/// For walking through a town until somebody is found.
const SEARCH_LIMIT: Duration = Duration::from_secs(10 * 60);
const DIALOG_LIMIT: Duration = Duration::from_secs(4);
/// The log shows a moment after a mission that its quest is done.
const LOG_LIMIT: Duration = Duration::from_secs(10);

/// Most that go on a vanquish. An outpost for fewer counts as further away: a quarter of a map for each who stays at home.
// bots/titles/title_tour.py chooses its outposts in the same way
const FULL_PARTY: usize = 8;
const MISSING_MEMBER: f32 = 0.25;

/// Plays the quests of the day with other bots.
pub struct ZaishenBot {
    zaishen: Zaishen,
    /// The towns with the signs, the first one first.
    towns: Vec<MapId>,
    setup: Setup,
    choices: Choices,
    /// By their names, which are those of the quests.
    missions: BTreeMap<String, File>,
    /// Clears the area in which the player is.
    vanquish: Bot,
    /// Kill bosses. Several can be for the same one.
    bounties: Vec<(BountyBot, File)>,
    /// The time when the file was read, which is just before the run.
    read_at: SystemTime,
}

impl ZaishenBot {
    /// Fails with what is wrong in the file, or in the one that clears an area. Of a mission whose file has mistakes it is as if
    /// there was no bot.
    pub fn new(file: &File, choices: Choices) -> std::result::Result<Self, Vec<Mistake>> {
        let bot = file.bot(choices.variant.as_deref())?;
        let (Play::Zaishen(zaishen), Some(start)) = (&bot.play, bot.start) else {
            return Err(vec![file.mistake("zaishen", "is missing")]);
        };
        let folder = file.path.parent().unwrap_or(Path::new(""));
        let vanquish = read_file(&folder.join(&zaishen.vanquish), file.read_at)?;
        let not_built = vanquish.not_built_yet();
        if !not_built.is_empty() {
            return Err(not_built);
        }
        let clears = vanquish.bot(None)?;
        if clears.start.is_some() || !matches!(clears.play, Play::Actions(_)) {
            let reason = "has to be a bot with actions that starts \"here\"";
            return Err(vec![file.mistake("zaishen.vanquish", reason)]);
        }
        let bounties = zaishen.bounties.iter().filter_map(|bounty| {
            let file = read_file(&folder.join(&bounty.bot), file.read_at).ok()?;
            Some((bounty.clone(), file))
        });
        let towns = [Some(start), zaishen.other_town];
        Ok(Self {
            zaishen: zaishen.clone(),
            towns: towns.into_iter().flatten().collect(),
            setup: Setup::new(bot, choices.clone()),
            // Each bot is played as it is, in the mode of the user
            choices: Choices {
                variant: None,
                ..choices
            },
            missions: missions_in(&folder.join(&zaishen.missions), file.read_at),
            vanquish: clears.clone(),
            bounties: bounties.collect(),
            read_at: file.read_at,
        })
    }

    fn supplies(&self) -> Supplies {
        Supplies {
            looter: self.setup.looter(),
            consumables: self.setup.consumables(),
            skill_rules: self.setup.skill_rules.clone(),
            known_foes: self.setup.known_foes.clone(),
        }
    }
}

/// The bots of missions in a folder and in those inside of it, by their names.
fn missions_in(folder: &Path, now: SystemTime) -> BTreeMap<String, File> {
    let paths_in = |folder: &Path| -> Vec<PathBuf> {
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        entries.map(|entry| entry.path()).collect()
    };
    let mut paths = paths_in(folder);
    let inside: Vec<_> = paths.iter().flat_map(|path| paths_in(path)).collect();
    paths.extend(inside);
    paths.retain(|path| path.extension().is_some_and(|ending| ending == "json"));
    let read = |path: PathBuf| {
        let file = read_file(&path, now).ok()?;
        let name = match &file.content {
            Content::Bot(bot) if bot.story.is_some() => bot.name.clone(),
            _ => return None,
        };
        Some((name, file))
    };
    paths.into_iter().filter_map(read).collect()
}

impl gw_core::Bot for ZaishenBot {
    fn run(&self, session: &Session) -> Result<()> {
        Run::new(self, session).play()
    }
}

/// What became of a quest in this run.
enum Outcome {
    HandedIn,
    /// There is nothing to do for the bot, for this reason. Trying again would change nothing.
    LeftOut(String),
    Failed(Error),
}

/// What plays a quest.
enum Player {
    Json(Box<JsonBot>),
    /// A bot file that names a script.
    Script {
        file: PathBuf,
        choices: Box<Choices>,
        by: ScriptPlayer,
    },
}

/// What plays a quest for this character, or why nothing can.
type Found = std::result::Result<Player, String>;

impl From<JsonBot> for Player {
    fn from(bot: JsonBot) -> Self {
        Self::Json(Box::new(bot))
    }
}

/// One quest of the day.
struct Task {
    quest: &'static ZaishenQuest,
    /// Nothing if it is left out, or if the user has played it.
    bot: Option<Player>,
    /// Its bot got to the end in this run.
    is_played: bool,
    /// Nothing as long as something is left to do.
    outcome: Option<Outcome>,
}

impl Task {
    fn is_open(&self) -> bool {
        self.outcome.is_none()
    }
}

struct Run<'a> {
    bot: &'a ZaishenBot,
    session: &'a Session<'a>,
    began: Duration,
    stage: Stage<'a>,
    tasks: Vec<Task>,
}

impl<'a> Run<'a> {
    fn new(bot: &'a ZaishenBot, session: &'a Session<'a>) -> Self {
        let outpost = bot.setup.start.unwrap_or(MapId(0));
        Self {
            bot,
            session,
            began: session.now(),
            stage: Stage::new(session, bot.setup.districts, outpost, bot.supplies()),
            tasks: Vec::new(),
        }
    }

    fn now(&self) -> SystemTime {
        self.bot.read_at + self.session.now().saturating_sub(self.began)
    }

    fn play(&mut self) -> Result<()> {
        self.stage.loaded_map()?;
        watch_dialogs(self.session)?;
        for kind in &self.bot.zaishen.quests {
            let Some(quest) = zaishen::at(*kind, self.now()) else {
                continue;
            };
            self.session.info(format!("Today: {}", name_of(quest)));
            let task = self.task_for(quest)?;
            self.tasks.push(task);
        }
        // First what is in the log: the player may be in the middle of it
        self.play_what_is_taken()?;
        self.visit_town()?;
        self.play_what_is_taken()?;
        self.visit_town()?;
        self.end()
    }

    fn task_for(&self, quest: &'static ZaishenQuest) -> Result<Task> {
        let bot = self.bot_for(quest)?;
        let mut task = Task {
            quest,
            bot: None,
            is_played: false,
            outcome: None,
        };
        match bot {
            Ok(bot) => task.bot = Some(bot),
            // The user has played it by hand
            Err(_) if self.in_log(quest)? == Some(true) => {}
            Err(why) => {
                self.session.warn(format!("{}: {why}", name_of(quest)));
                task.outcome = Some(Outcome::LeftOut(why));
            }
        }
        Ok(task)
    }

    fn bot_for(&self, quest: &ZaishenQuest) -> Result<Found> {
        if quest.id.is_none() {
            return Ok(Err("its number in the game is not known".into()));
        }
        match quest.kind {
            ZaishenKind::Mission => self.mission(quest),
            ZaishenKind::Bounty => self.bounty(quest),
            ZaishenKind::Vanquish => self.vanquish(quest),
        }
    }

    fn mission(&self, quest: &ZaishenQuest) -> Result<Found> {
        let file = self.bot.missions.get(quest.name);
        let bot = file.and_then(|file| JsonBot::new(file, self.bot.choices.clone()).ok());
        let Some(bot) = bot else {
            return Ok(Err("no bot plays this mission yet".into()));
        };
        if let Some(start) = bot.start()
            && self.stage.has_unlocked(start)? == Some(false)
        {
            let why = "this character cannot travel to its outpost yet";
            return Ok(Err(why.into()));
        }
        Ok(Ok(bot.into()))
    }

    fn bounty(&self, quest: &ZaishenQuest) -> Result<Found> {
        if quest.map.is_some() {
            return self.in_area(quest, "", |outpost| {
                let hunt = hunt_for(&self.bot.vanquish, quest);
                with_way(&self.bot.vanquish, hunt, quest.map.zip(outpost), Mode::User)
            });
        }
        let mut why =
            "no bot goes to this boss yet, who is in a dungeon or an elite area".to_owned();
        for (bounty, file) in &self.bot.bounties {
            if bounty.name != quest.name {
                continue;
            }
            match self.bounty_by(bounty, file)? {
                Ok(bot) => return Ok(Ok(bot)),
                Err(reason) => why = reason,
            }
        }
        Ok(Err(why))
    }

    /// With a bot for this boss, if the character can play it.
    fn bounty_by(&self, bounty: &BountyBot, file: &File) -> Result<Found> {
        let choices = Choices {
            variant: bounty.variant.clone(),
            ..self.bot.choices.clone()
        };
        let Ok(bot) = file.bot(bounty.variant.as_deref()) else {
            return Ok(Err("its bot cannot be played".into()));
        };
        if let Some(scroll) = bounty.scroll
            && let Some(why) = self.why_no_scroll(scroll)?
        {
            return Ok(Err(why));
        }
        if let Some(start) = bot.start
            && self.stage.has_unlocked(start)? == Some(false)
        {
            let why = format!("this character cannot travel to {} yet", map_name(start));
            return Ok(Err(why));
        }
        // The quest would stay in the log if the character cannot play the bot
        match Setup::new(bot, choices.clone()).check(self.session) {
            Err(Error::Refused(why)) => return Ok(Err(why)),
            result => result?,
        }
        if !matches!(bot.play, Play::Script(_)) {
            let bot = JsonBot::new(file, choices).map(Player::from);
            return Ok(bot.map_err(|_| "its bot cannot be played".into()));
        }
        Ok(match choices.scripts.clone() {
            Some(by) => Ok(Player::Script {
                file: file.path.clone(),
                choices: Box::new(choices),
                by,
            }),
            None => {
                Err("its bot is written in Python, and the program for that is not there".into())
            }
        })
    }

    fn why_no_scroll(&self, scroll: ModelId) -> Result<Option<String>> {
        if !self.bot.zaishen.scrolls {
            let why =
                "the way in uses up a Passage Scroll, which this variant of the bot does not do";
            return Ok(Some(why.into()));
        }
        // Elsewhere the storage chest cannot be seen. Its bot looks again
        if self.stage.loaded_map()?.instance != Instance::Outpost {
            return Ok(None);
        }
        let places = BagIndex::carried().chain(BagIndex::storage());
        let bags = bags(self.session, places)?;
        let mut items = bags.iter().flat_map(|bag| &bag.items);
        let has_one = items.any(|(_, item)| item.model == scroll);
        let why = "the way in uses up a Passage Scroll, and there is none in the bags or in the storage chest";
        Ok((!has_one).then(|| why.into()))
    }

    fn vanquish(&self, quest: &ZaishenQuest) -> Result<Found> {
        self.in_area(quest, " in hard mode", |outpost| {
            let clears = &self.bot.vanquish;
            match (quest.map.zip(outpost), &clears.play) {
                (Some(way), Play::Actions(actions)) => {
                    with_way(clears, actions.clone(), Some(way), Mode::Hard)
                }
                _ => clears.clone(),
            }
        })
    }

    /// What plays a quest in an area outside of the towns. `bot` makes it for the outpost from where it goes there, or for somebody who is
    /// there already. `how` is what the user has to mind who goes there alone.
    fn in_area(
        &self,
        quest: &ZaishenQuest,
        how: &str,
        bot: impl Fn(Option<MapId>) -> Bot,
    ) -> Result<Found> {
        let bot = |outpost| {
            let bot = JsonBot::of(&bot(outpost), self.bot.choices.clone());
            bot.map(Player::from)
                .ok_or_else(|| "no bot plays in an area".to_owned())
        };
        let around = quest.map.map(outposts::around).unwrap_or_default();
        if around.is_empty() {
            let is_there = self.is_at(quest.map, quest.kind == ZaishenKind::Vanquish)?;
            if is_there && self.in_log(quest)? == Some(false) {
                return Ok(bot(None));
            }
            let area = quest.map.map(map_name).unwrap_or_default();
            return Ok(Err(format!(
                "the bot knows no way to {area}. Take the quest and go there yourself{how}, and then start this bot again: \
                 it does the rest"
            )));
        }
        let mut open = Vec::new();
        for (exits, outpost) in around {
            if self.stage.has_unlocked(outpost.id)? != Some(false) {
                open.push((exits, outpost));
            }
        }
        let cost = |(exits, outpost): &(usize, &Outpost)| {
            let missing = FULL_PARTY.saturating_sub(outpost.party.unwrap_or(FULL_PARTY));
            *exits as f32 + missing as f32 * MISSING_MEMBER
        };
        open.sort_by(|a, b| cost(a).total_cmp(&cost(b)));
        let Some((_, outpost)) = open.first() else {
            let why = "this character cannot travel to any outpost from which a way leads there";
            return Ok(Err(why.into()));
        };
        Ok(bot(Some(outpost.id)))
    }

    fn is_at(&self, area: Option<MapId>, in_hard_mode: bool) -> Result<bool> {
        let map = self.stage.loaded_map()?;
        if Some(map.id) != area || map.instance != Instance::Explorable {
            return Ok(false);
        }
        let party = (self.stage).read("reading the party", || self.session.party())?;
        Ok(party.hard_mode || !in_hard_mode)
    }

    /// Whether this quest is in the log, and done there.
    fn in_log(&self, quest: &ZaishenQuest) -> Result<Option<bool>> {
        let Some(id) = quest.id else { return Ok(None) };
        Ok(find_quest(self.session, id)?.map(|quest| quest.has_reward()))
    }

    fn play_what_is_taken(&mut self) -> Result<()> {
        for index in 0..self.tasks.len() {
            let task = &self.tasks[index];
            let Some(bot) = task.bot.as_ref().filter(|_| task.is_open()) else {
                continue;
            };
            if task.is_played || self.in_log(task.quest)? != Some(false) {
                continue;
            }
            let name = name_of(task.quest);
            self.session.info(format!("Playing {name}"));
            let result = match bot {
                Player::Json(bot) => {
                    let tries = Tries {
                        most: ATTEMPTS,
                        within: Duration::MAX,
                    };
                    play_with_tries(self.session, bot, tries, || Ok(()))
                }
                // Only once: a dungeon takes an hour. The next run of this bot goes on with it
                Player::Script { file, choices, by } => by.play(file, choices, self.session),
            };
            self.stage.forget_map();
            match result {
                Ok(()) => {
                    self.wait_until_done(task.quest)?;
                    self.tasks[index].is_played = true;
                }
                Err(error) => self.fail(index, error)?,
            }
        }
        Ok(())
    }

    /// If the log does not show it, the collector still may take it, so this is only told.
    fn wait_until_done(&self, quest: &ZaishenQuest) -> Result<()> {
        let is_done = || Ok(self.in_log(quest)? == Some(true));
        let look_again = Duration::from_millis(500);
        match (self.session).wait_until("the quest log", LOG_LIMIT, look_again, is_done) {
            Err(Error::Timeout { .. }) => {
                let name = name_of(quest);
                self.session
                    .warn(format!("The quest log does not show {name} as done"));
                Ok(())
            }
            result => result,
        }
    }

    /// The other quest goes on without this one, except if the user or the game ended it.
    fn fail(&mut self, index: usize, error: Error) -> Result<()> {
        if ends_all(&error) {
            return Err(error);
        }
        let task = &mut self.tasks[index];
        let name = name_of(task.quest);
        self.session.warn(format!("{name} failed: {error}"));
        task.outcome = Some(Outcome::Failed(error));
        Ok(())
    }

    /// Hands in what is done, and takes what is not in the log yet. What does not work in the first town is tried in the other
    /// one.
    fn visit_town(&mut self) -> Result<()> {
        let mut last = None;
        for index in 0..self.bot.towns.len() {
            let town = self.bot.towns[index];
            if self.errands()?.is_empty() {
                return Ok(());
            }
            let name = map_name(town);
            if self.stage.has_unlocked(town)? == Some(false) {
                let why = format!("this character cannot travel to {name} yet");
                last.get_or_insert(Error::Refused(why));
                continue;
            }
            if let Err(error) = self.run_errands(town) {
                if ends_all(&error) {
                    return Err(error);
                }
                self.session.warn(format!("In {name}: {error}"));
                last = Some(error);
            }
        }
        for index in self.errands()? {
            let error = last.clone();
            let unknown = || Error::Failed("nobody in the towns had anything to do with it".into());
            self.fail(index, error.unwrap_or_else(unknown))?;
        }
        Ok(())
    }

    /// The quests that need somebody in a town now.
    fn errands(&self) -> Result<Vec<usize>> {
        let mut found = Vec::new();
        for (index, task) in self.tasks.iter().enumerate() {
            if task.is_open() && (task.is_played || self.in_log(task.quest)? != Some(false)) {
                found.push(index);
            }
        }
        Ok(found)
    }

    /// Everything that there is to do in this town. Goes on after an error, and gives the last one.
    fn run_errands(&mut self, town: MapId) -> Result<()> {
        // A reward needs room. This can lead to another town
        self.bot.setup.make_room(self.session)?;
        travel_to(self.session, town, self.bot.setup.districts)?;
        self.stage.forget_map();
        let mut result = Ok(());
        for index in self.errands()? {
            let task = &self.tasks[index];
            let errand = match task.is_played || self.in_log(task.quest)?.is_some() {
                true => self.hand_in(index),
                false => self.take(index),
            };
            match errand {
                Err(error) if ends_all(&error) => return Err(error),
                Err(error) => result = Err(error),
                Ok(()) => {}
            }
        }
        result
    }

    fn take(&mut self, index: usize) -> Result<()> {
        let session = self.session;
        let planned = self.tasks[index].quest;
        let sign = self.find(sign_of(planned.kind))?;
        let quest = match self.offered_by(sign)? {
            // It cannot be read, so it is what it should be today
            None => planned,
            Some(offered) if planned.id.is_some_and(|id| offered.contains(&id)) => planned,
            Some(offered) => {
                // The log can be empty for a moment after a map has loaded
                if self.in_log(planned)?.is_some() {
                    return Ok(());
                }
                let mut known = offered.iter().filter_map(|id| zaishen::by_id(*id));
                let Some(other) = known.find(|other| other.kind == planned.kind) else {
                    let why = self.why_nothing(planned.kind, &offered)?;
                    session.info(format!("{}: {why}", name_of(planned)));
                    self.tasks[index].outcome = Some(Outcome::LeftOut(why));
                    return Ok(());
                };
                let (sign, other_name) = (sign_of(planned.kind), name_of(other));
                session.warn(format!("The sign \"{sign}\" has {other_name} today"));
                self.tasks[index] = self.task_for(other)?;
                if !self.tasks[index].is_open() {
                    return Ok(());
                }
                other
            }
        };
        self.say(sign, quest, QuestStep::Take)?;
        session.info(format!("{} is taken", name_of(quest)));
        Ok(())
    }

    /// Why the sign has nothing for this character.
    fn why_nothing(&self, kind: ZaishenKind, offered: &[QuestId]) -> Result<String> {
        if let Some(id) = offered.first() {
            return Ok(format!(
                "the sign has a quest that the bot does not know, number {}",
                id.0
            ));
        }
        let log = self.session.quests()?;
        let of_kind = log.iter().filter_map(|id| zaishen::by_id(*id));
        let names: Vec<_> = (of_kind.filter(|quest| quest.kind == kind))
            .map(|quest| quest.name)
            .collect();
        Ok(if names.len() >= MOST_IN_LOG {
            format!(
                "the log is full of quests from the sign \"{}\", and there are no more until one is finished or abandoned: {}",
                sign_of(kind),
                names.join(", ")
            )
        } else {
            "the sign has no quest for this character any more, so it was probably done today already".into()
        })
    }

    fn hand_in(&mut self, index: usize) -> Result<()> {
        let quest = self.tasks[index].quest;
        let collector = self.find(COLLECTOR)?;
        self.say(collector, quest, QuestStep::TakeReward)?;
        self.session
            .info(format!("{} is handed in", name_of(quest)));
        self.tasks[index].outcome = Some(Outcome::HandedIn);
        Ok(())
    }

    /// Takes a quest from somebody, or its reward.
    fn say(&mut self, npc: NpcFilter, quest: &ZaishenQuest, step: QuestStep) -> Result<()> {
        let session = self.session;
        let in_vain = || {
            let what = match step {
                QuestStep::TakeReward => "the reward was not given for",
                _ => "the sign did not give",
            };
            Error::Failed(format!("{what} {}", name_of(quest)))
        };
        let id = quest.id.ok_or_else(in_vain)?;
        let answers = [Answer::Id(step.answer(id))];
        let talk = Talk {
            npc,
            answers: &answers,
            expect: None,
            find_limit: SIGHT_LIMIT,
        };
        let walker = self.stage.walker()?;
        let mut talked = walker.talk(session, &talk)?;
        if talked == Talked::InVain {
            talked = walker.look_for_quest(session, &talk)?;
        }
        let is_there = find_quest(session, id)?.is_some();
        match talked {
            Talked::Done if is_there == (step == QuestStep::Take) => Ok(()),
            Talked::MapChanged => Err(Error::Failed("the player left the town".into())),
            Talked::Done | Talked::InVain => Err(in_vain()),
        }
    }

    /// Opens the dialog of a sign and reads the quests in it. `None` if it cannot be read.
    fn offered_by(&mut self, sign: NpcFilter) -> Result<Option<Vec<QuestId>>> {
        let session = self.session;
        let talk = Talk {
            npc: sign,
            answers: &[],
            expect: None,
            find_limit: SIGHT_LIMIT,
        };
        if self.stage.walker()?.talk(session, &talk)? != Talked::Done {
            return Ok(None);
        }
        let window = wait_for_dialog(session, DIALOG_LIMIT)?;
        Ok(window.map(|window| {
            let offers = window.offers.iter();
            let quests = offers.filter_map(|offer| quest_of(offer.id));
            let is_new = |step| !matches!(step, QuestStep::AskForReward | QuestStep::TakeReward);
            quests
                .filter(|(_, step)| is_new(*step))
                .map(|(quest, _)| quest)
                .collect()
        }))
    }

    /// Somebody in this town. Nobody has written down yet where they stand, so the player walks through it if they are not in
    /// sight.
    fn find(&mut self, name: &str) -> Result<NpcFilter> {
        let session = self.session;
        match find_named(session, name, None, SIGHT_LIMIT) {
            Err(Error::Timeout { .. }) => {}
            result => return result,
        }
        session.info(format!("{name} is not in sight: looking through the town"));
        // A walker remembers what it has seen, but not who was there
        self.stage.forget_map();
        let sweep = Sweep {
            timeout: SEARCH_LIMIT,
            ..Sweep::EXPLORE
        };
        let is_in_sight = || matches!(named_in_sight(session, name, None), Ok(Some(_)));
        let walker = self.stage.walker()?;
        let between = &mut || Ok(());
        let ended = walker.sweep_until(session, &sweep, &[], between, Some(&is_in_sight))?;
        if ended == Ended::MapChanged {
            return Err(Error::Failed("the player left the town".into()));
        }
        let found = named_in_sight(session, name, None)?;
        found.ok_or_else(|| Error::Failed(format!("{name} is not in this town")))
    }

    fn end(&self) -> Result<()> {
        let mut failed = Vec::new();
        let mut left_out = Vec::new();
        let mut is_final = true;
        for task in &self.tasks {
            let name = name_of(task.quest);
            match &task.outcome {
                Some(Outcome::HandedIn) => {}
                Some(Outcome::LeftOut(why)) => left_out.push(format!("{name}: {why}")),
                Some(Outcome::Failed(error)) => {
                    is_final &= matches!(error, Error::Refused(_));
                    failed.push(format!("{name}: {error}"));
                }
                None => {
                    is_final = false;
                    failed.push(format!("{name} was not finished"));
                }
            }
        }
        if !failed.is_empty() {
            let why = failed.join("; ");
            return Err(match is_final {
                true => Error::Refused(why),
                false => Error::Failed(why),
            });
        }
        if left_out.len() < self.tasks.len() {
            return Ok(());
        }
        // Repeating the bot ends here
        Err(Error::Refused(format!(
            "there is nothing to do. {}. The next quests come in {}",
            left_out.join(". "),
            in_words(zaishen::next_change(self.now()))
        )))
    }
}

/// Kills the boss of a bounty, and fights as the bot that clears an area.
fn hunt_for(clears: &Bot, quest: &ZaishenQuest) -> Vec<Action> {
    let hunt = quest.id.map(|id| Action {
        note: None,
        optional: false,
        here: None,
        marker: None,
        fight: clears.fight,
        kind: ActionKind::Hunt {
            quest: id,
            boss: Some(quest.name.to_owned()),
            at: quest.places.clone(),
        },
    });
    hunt.into_iter().collect()
}

/// A bot that does this in an area, and first goes there from an outpost. Without these two maps, it begins where the player is. Everything
/// else is as in the bot that clears an area.
fn with_way(
    clears: &Bot,
    mut actions: Vec<Action>,
    way: Option<(MapId, MapId)>,
    mode: Mode,
) -> Bot {
    let Some((area, outpost)) = way else {
        return Bot {
            play: Play::Actions(actions),
            ..clears.clone()
        };
    };
    if let Some(first) = actions.first_mut() {
        // A run that was stopped in there goes on
        first.here = Some(area);
    }
    let way = Action {
        note: None,
        optional: false,
        here: None,
        fight: clears.fight,
        marker: None,
        kind: ActionKind::WalkTo { map: area },
    };
    actions.insert(0, way);
    Bot {
        start: Some(outpost),
        mode,
        party: PartySetup {
            team: Team::User,
            ..PartySetup::default()
        },
        play: Play::Actions(actions),
        ..clears.clone()
    }
}

/// Such as `the Zaishen mission Zen Daijun`.
fn name_of(quest: &ZaishenQuest) -> String {
    format!("the Zaishen {} {}", quest.kind.name(), quest.name)
}

fn ends_all(error: &Error) -> bool {
    matches!(
        error,
        Error::Stopped | Error::Interrupted | Error::GameClosed
    )
}

fn in_words(time: Duration) -> String {
    let minutes = time.as_secs().div_ceil(60);
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}
