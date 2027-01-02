//! Campaigns: the step files in `campaign` folders, and a bot that plays them one after the other.
//!
//! The name of a file says when it is played and by whom: `<index>_<campaign>_<who>_<name>.json`. At each index a character
//! plays the file for its profession and its side, or else the one for all. An index without a file for it is skipped.
// RecordedBots.au3, region Campaign

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use gw_api::consumables::Need;
use gw_api::faction::points;
use gw_api::orders::call_all_back;
use gw_core::{
    Command, Difficulty, Error, HeroId, Instance, MapId, Member, Profession, Result, Session,
};
use gw_engine::Looter;
use gw_engine::cinematics::wait_loaded;

use crate::check::read_file;
use crate::classes::Classes;
use crate::clearing::Cleaner;
use crate::format::{
    ActionKind, Bot, Content, Extra, Faction, FirstPart, Mode, Origin, Play, StepPlay, Team,
    Written,
};
use crate::mistake::Mistake;
use crate::play::party::PartyPlan;
use crate::play::stage::Supplies;
use crate::play::step::{ATTEMPTS, Played, StepPlayer, is_end};
use crate::play::{JsonBot, READ_LIMIT, read};
use crate::progress::{self, Progress, ProgressFile};
use crate::setup::{Choices, KEPT_FREE_IN_CAMPAIGNS};

/// A step file, with what its name says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepFile {
    pub path: PathBuf,
    /// Its place in the campaign. Files for different characters can have the same.
    pub index: u32,
    /// `None`: all.
    pub profession: Option<Profession>,
    /// `None`: both.
    pub side: Option<Faction>,
    pub name: String,
}

/// All steps of one campaign, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Campaign {
    pub name: String,
    /// Never empty.
    pub steps: Vec<StepFile>,
}

/// Who plays, and how. The name of the character is only used for its progress.
#[derive(Clone, Debug)]
pub struct CampaignChoices {
    /// Steps have no teams of their own, and are always played in normal mode.
    pub user: Choices,
    /// As the game has it.
    pub character: String,
    pub side: Option<Faction>,
    /// The campaign is stopped after this index.
    pub last: Option<u32>,
    /// What is played after the first part, if the campaign has two.
    pub then: Then,
    pub progress: ProgressFile,
    /// The time to be noted for a step that is done: `2026-12-23 20:15`.
    pub local_time: fn() -> String,
}

/// What the user wants after the first part of a campaign.
#[derive(Clone, Debug)]
pub struct Then {
    /// Other campaigns, in this order.
    pub stories: Vec<Story>,
    /// The campaign itself goes on after them. Otherwise it stops.
    pub rest: bool,
}

/// Another campaign that the character plays before it goes on with its own.
#[derive(Clone, Debug)]
pub struct Story {
    pub campaign: Campaign,
    pub side: Option<Faction>,
    /// `None`: as in the campaign around it.
    pub classes: Option<Arc<Classes>>,
}

impl Default for Then {
    fn default() -> Self {
        Self {
            stories: Vec::new(),
            rest: true,
        }
    }
}

impl StepFile {
    /// The campaign and the step. `None` if the name does not begin with an index and a campaign.
    // ActionRecorder.au3: ActionRecordingParseCampaignFileName
    pub fn parse(path: &Path) -> Option<(String, Self)> {
        let file_name = path.file_name()?.to_str()?;
        let is_json = path.extension()?.eq_ignore_ascii_case("json");
        let base = &file_name[..file_name.len().checked_sub(5).filter(|_| is_json)?];
        let parts: Vec<&str> = base.split('_').collect();
        let [index, campaign, rest @ ..] = &parts[..] else {
            return None;
        };
        if campaign.is_empty() || !index.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let index = index.parse().ok()?;
        let who = rest.first().and_then(|who| who_is(who));
        // Otherwise it belongs to the name already
        let name = if who.is_some() { &rest[1..] } else { rest };
        let name: Vec<&str> = name
            .iter()
            .copied()
            .filter(|part| !part.is_empty())
            .collect();
        let (profession, side) = who.unwrap_or_default();
        let step = Self {
            path: path.to_owned(),
            index,
            profession,
            side,
            name: match name.is_empty() {
                true => format!("Step {index}"),
                false => name.join(" "),
            },
        };
        Some((campaign_name(campaign), step))
    }

    /// Index and name.
    // RecordedBots.au3: CampaignStepLabel
    pub fn label(&self) -> String {
        format!("{:04} · {}", self.index, self.name)
    }
}

// ActionRecorder.au3: ActionRecordingCampaignName
fn campaign_name(text: &str) -> String {
    let names = [
        ("Prophecies", ["Prophecies", "Proph", "Prophecy"]),
        ("Factions", ["Factions", "Fact", "Faction"]),
        ("Nightfall", ["Nightfall", "NF", "NF"]),
        ("EotN", ["EotN", "Eye", "GWEN"]),
    ];
    let is_named = |names: &[&str; 3]| names.iter().any(|name| name.eq_ignore_ascii_case(text));
    let known = names.iter().find(|(_, names)| is_named(names));
    known.map_or(text, |(name, _)| name).to_owned()
}

/// Profession and side: `All`, `Warrior`, `Kurzick`, `Warrior-Kurzick`.
// ActionRecorder.au3: ActionRecordingParseCampaignSlot
fn who_is(text: &str) -> Option<(Option<Profession>, Option<Faction>)> {
    let (mut profession, mut side) = (None, None);
    for part in text.split('-') {
        let is = |name: &str| part.eq_ignore_ascii_case(name);
        if is("All") || is("Any") || is("Generic") {
            continue;
        }
        if let Some(found) = Profession::from_name(part) {
            profession = Some(found);
        } else if is("Kurzick") {
            side = Some(Faction::Kurzick);
        } else if is("Luxon") {
            side = Some(Faction::Luxon);
        } else {
            return None;
        }
    }
    Some((profession, side))
}

impl Campaign {
    /// The campaigns that these files belong to, by name. Files with other names are left out.
    // RecordedBots.au3: CampaignReadSteps
    pub fn all_of(paths: impl IntoIterator<Item = PathBuf>) -> Vec<Self> {
        let mut campaigns: Vec<Self> = Vec::new();
        for (name, step) in paths.into_iter().filter_map(|path| StepFile::parse(&path)) {
            match campaigns.iter_mut().find(|one| one.name == name) {
                Some(campaign) => campaign.steps.push(step),
                None => campaigns.push(Self {
                    name,
                    steps: vec![step],
                }),
            }
        }
        for campaign in &mut campaigns {
            let order = |step: &StepFile| (step.index, step.path.clone());
            campaign.steps.sort_by_key(order);
        }
        campaigns.sort_by(|a, b| a.name.cmp(&b.name));
        campaigns
    }

    /// The steps that such a character plays.
    // RecordedBots.au3: CampaignStepRecording
    pub fn steps_for(&self, profession: Profession, side: Option<Faction>) -> Vec<&StepFile> {
        let mut chosen = Vec::new();
        for same_index in self.steps.chunk_by(|a, b| a.index == b.index) {
            let fits = same_index.iter().filter(|step| {
                step.profession.is_none_or(|one| one == profession)
                    && (step.side.is_none() || step.side == side)
            });
            let score = |step: &&StepFile| {
                2 * u8::from(step.profession.is_some()) + u8::from(step.side.is_some())
            };
            // The first one if two fit as well
            let best = fits.rev().max_by_key(score);
            chosen.extend(best);
        }
        chosen
    }

    /// The first part of the story, and the index of the step that ends it. `None` if it is not divided.
    pub fn first_part(&self, now: SystemTime) -> Option<(u32, FirstPart)> {
        self.steps.iter().find_map(|step| {
            // Mistakes are reported for the steps that are played
            match read_file(&step.path, now).ok()?.content {
                Content::Step(crate::format::Step {
                    play: StepPlay::FirstPart(part),
                    ..
                }) => Some((step.index, part)),
                _ => None,
            }
        })
    }

    /// The character has played it to its end.
    pub fn is_complete(&self, progress: &Progress) -> bool {
        let last = self.steps.last().map(|step| step.index);
        let mut last = self.steps.iter().filter(|step| Some(step.index) == last);
        progress.start() == 0 && last.any(|step| progress.is_done(&step.path))
    }
}

// BotsHub.au3: FillFarmMap, for CampaignFarm
const FREE_SLOTS: usize = 5;

/// A run that gives less than ten foes do has gone wrong.
// https://wiki.guildwars.com/wiki/Blessing_of_the_Kurzicks: 10 for each in normal mode
const LEAST_POINTS: u32 = 100;

/// The towns from which ships go to the other continents. A character gets to the first of them in its own campaign.
// https://wiki.guildwars.com/wiki/Campaign_travel
// GWA2_ID_Maps.au3: ID_LIONS_ARCH, ID_KAINENG_CENTER, ID_KAMADAN
const HARBORS: [MapId; 3] = [MapId(55), MapId(194), MapId(449)];

/// What is in a step file, ready to be played.
struct Loaded {
    note: Option<String>,
    only_with: Option<Extra>,
    can_fail: bool,
    level: u8,
    only_for: Option<Origin>,
    gives_heroes: Vec<&'static gw_data::Hero>,
    play: LoadedPlay,
}

enum LoadedPlay {
    Written(Written),
    Ways(Vec<Written>),
    FirstPart(FirstPart),
    Bot(Box<JsonBot>),
    Points(Box<JsonBot>, u32),
    ByHand(Vec<String>),
    /// One for each profession that has such a step.
    AsSecondClass(Vec<(Profession, Written)>),
    /// Another campaign, which ends where this one goes on.
    OfCampaign(Box<CampaignBot>),
}

/// Plays a campaign from the step to go on with to its end.
pub struct CampaignBot {
    campaign: Campaign,
    /// One for each step of the campaign. `None` before the one to go on with.
    contents: Vec<Option<Loaded>>,
    choices: CampaignChoices,
    party: PartyPlan,
    start: u32,
    role: Role,
    /// With the index of its last step.
    first_part: Option<(u32, FirstPart)>,
    /// The other campaigns that come after it, without those that the character has played.
    stories: Vec<CampaignBot>,
}

/// As what a campaign is played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Main,
    /// Between the two parts of another one.
    Story,
    /// Some of its steps are a step of another one, whose story does not need them.
    Part,
}

impl CampaignBot {
    /// Fails with every mistake in the files that are left to play.
    pub fn new(
        campaign: Campaign,
        choices: CampaignChoices,
        now: SystemTime,
    ) -> std::result::Result<Self, Vec<Mistake>> {
        Self::load(campaign, choices, now, Role::Main)
    }

    fn load(
        campaign: Campaign,
        choices: CampaignChoices,
        now: SystemTime,
        role: Role,
    ) -> std::result::Result<Self, Vec<Mistake>> {
        let progress = read_progress(&campaign, &choices).map_err(|problem| vec![problem])?;
        let start = progress.start();
        let mut mistakes = Vec::new();
        let mut contents = Vec::new();
        for step in &campaign.steps {
            let is_left = step.index >= start && choices.last.is_none_or(|last| step.index <= last);
            if !is_left {
                contents.push(None);
                continue;
            }
            match load(&campaign, step, &choices, now, role) {
                Ok(content) => contents.push(Some(content)),
                Err(found) => mistakes.extend(found),
            }
        }
        let first_part = campaign.first_part(now);
        let mut stories = Vec::new();
        let chosen = choices.then.stories.iter().filter(|_| first_part.is_some());
        for story in chosen {
            match load_story(story, &choices, now) {
                Ok(story) => stories.extend(story),
                Err(found) => mistakes.extend(found),
            }
        }
        if !mistakes.is_empty() {
            return Err(mistakes);
        }
        let party = PartyPlan::of_user(choices.user.teams.clone())
            .with_followers(choices.user.followers.clone())
            .with_henchmen(true)
            .with_classes(choices.user.classes.clone());
        Ok(Self {
            campaign,
            contents,
            choices,
            party,
            start,
            role,
            first_part,
            stories,
        })
    }

    /// The steps from this index on for this character, with what is in their files.
    fn left_for(&self, profession: Profession, start: u32) -> Vec<(&StepFile, &Loaded)> {
        let chosen = self.campaign.steps_for(profession, self.choices.side);
        let all = self.campaign.steps.iter().zip(&self.contents);
        all.filter(|(step, _)| step.index >= start && chosen.contains(step))
            .filter_map(|(step, content)| Some((step, content.as_ref()?)))
            .collect()
    }

    /// The index after this one, or 0 if it was the last.
    fn next_index(&self, index: u32) -> u32 {
        let mut later = self.campaign.steps.iter().map(|step| step.index);
        later.find(|later| *later > index).unwrap_or(0)
    }

    /// The step after this one, for this character. `None` if it was the last.
    fn next_for(&self, profession: Profession, index: u32) -> Option<&StepFile> {
        let chosen = self.campaign.steps_for(profession, self.choices.side);
        chosen.into_iter().find(|step| step.index > index)
    }

    fn note(&self, session: &Session, values: &[(&str, &str)]) {
        let CampaignChoices {
            character,
            progress,
            ..
        } = &self.choices;
        if let Err(error) = progress.set(character, &self.campaign.name, values) {
            session.warn(format!("The progress could not be saved: {error}"));
        }
    }
}

fn mistake(path: &Path, place: &str, reason: String) -> Vec<Mistake> {
    vec![Mistake {
        file: path.to_owned(),
        line: None,
        place: place.into(),
        reason,
    }]
}

/// What the steps at this index are for each profession.
fn load_classes(
    campaign: &Campaign,
    index: u32,
    now: SystemTime,
) -> std::result::Result<Vec<(Profession, Written)>, Vec<Mistake>> {
    let mut all = Vec::new();
    for step in campaign.steps.iter().filter(|step| step.index == index) {
        let content = read_file(&step.path, now)?.content;
        if let (Some(profession), Content::Step(step)) = (step.profession, content)
            && let StepPlay::Written(written) = step.play
        {
            // Nobody gives the quests to who has done them by hand
            let optional = true;
            all.push((
                profession,
                Written {
                    optional,
                    ..written
                },
            ));
        }
    }
    Ok(all)
}

/// The bot of this file for a campaign. Its path begins in the folder of the step.
fn load_bot(
    step: &Path,
    name: &Path,
    choices: &Choices,
    now: SystemTime,
    change: impl FnOnce(&mut Bot),
) -> std::result::Result<Box<JsonBot>, Vec<Mistake>> {
    let folder = step.parent().unwrap_or(Path::new(""));
    let mut file = read_file(&folder.join(name), now)?;
    if let Content::Bot(bot) = &mut file.content {
        change(bot);
    }
    let choices = Choices {
        mode: Difficulty::Normal,
        variant: None,
        henchmen: true,
        ..choices.clone()
    };
    JsonBot::new(&file, choices).map(Box::new)
}

/// Makes a bot for a vanquish one that only collects points, for a character that may not have hard mode yet.
fn collects_points(bot: &mut Bot) {
    bot.mode = Mode::User;
    bot.party.team = Team::User;
    // The points would be handed in, and gold would come out of the storage chest
    (bot.faction, bot.gold) = (None, None);
    if let Play::Actions(actions) = &mut bot.play {
        actions.retain(|action| !matches!(action.kind, ActionKind::CheckVanquished));
    }
}

/// A campaign between the two parts of another one. `None` if the character has played it.
fn load_story(
    story: &Story,
    choices: &CampaignChoices,
    now: SystemTime,
) -> std::result::Result<Option<CampaignBot>, Vec<Mistake>> {
    let progress = read_progress(&story.campaign, choices).map_err(|problem| vec![problem])?;
    if story.campaign.is_complete(&progress) {
        return Ok(None);
    }
    let classes = story.classes.clone().or(choices.user.classes.clone());
    let choices = CampaignChoices {
        user: Choices {
            classes,
            ..choices.user.clone()
        },
        side: story.side,
        last: None,
        then: Then::default(),
        ..choices.clone()
    };
    CampaignBot::load(story.campaign.clone(), choices, now, Role::Story).map(Some)
}

/// The campaign of this name in the folder of a step.
fn load_other(
    path: &Path,
    name: String,
    last: u32,
    choices: &CampaignChoices,
    now: SystemTime,
    role: Role,
) -> std::result::Result<CampaignBot, Vec<Mistake>> {
    let wrong = |reason: String| mistake(path, "of_campaign", reason);
    // This one is played inside of another already, and could be its own
    if role == Role::Part {
        return Err(wrong(
            "is in a campaign that is part of another one itself".into(),
        ));
    }
    let folder = path.parent().unwrap_or(Path::new(""));
    let files = std::fs::read_dir(folder).map_err(|error| wrong(error.to_string()))?;
    let files = files.filter_map(|file| Some(file.ok()?.path()));
    let campaign = Campaign::all_of(files)
        .into_iter()
        .find(|campaign| campaign.name == name)
        .ok_or_else(|| wrong(format!("there is no campaign {name:?}")))?;
    let choices = CampaignChoices {
        side: None,
        last: Some(last),
        then: Then::default(),
        ..choices.clone()
    };
    CampaignBot::load(campaign, choices, now, Role::Part)
}

fn load(
    campaign: &Campaign,
    step: &StepFile,
    campaign_choices: &CampaignChoices,
    now: SystemTime,
    role: Role,
) -> std::result::Result<Loaded, Vec<Mistake>> {
    let (path, choices) = (&step.path, &campaign_choices.user);
    let Content::Step(step) = read_file(path, now)?.content else {
        return Err(mistake(path, "format", "is not a campaign step".into()));
    };
    let play = match step.play {
        StepPlay::Written(written) => LoadedPlay::Written(written),
        StepPlay::Ways(ways) => LoadedPlay::Ways(ways),
        StepPlay::FirstPart(part) => LoadedPlay::FirstPart(part),
        StepPlay::ByHand(quests) => LoadedPlay::ByHand(quests),
        StepPlay::AsSecondClass(index) => {
            let classes = load_classes(campaign, index, now)?;
            if classes.is_empty() {
                let reason = format!("there is no step {index} for a profession");
                return Err(mistake(path, "as_second_class", reason));
            }
            LoadedPlay::AsSecondClass(classes)
        }
        StepPlay::OfCampaign { name, last } => {
            let other = load_other(path, name, last, campaign_choices, now, role)?;
            LoadedPlay::OfCampaign(Box::new(other))
        }
        StepPlay::Bot { bot, start } => {
            let begins = |bot: &mut Bot| bot.start = start.or(bot.start);
            LoadedPlay::Bot(load_bot(path, &bot, choices, now, begins)?)
        }
        StepPlay::Points { bot, points } => {
            let bot = load_bot(path, &bot, choices, now, collects_points)?;
            LoadedPlay::Points(bot, points)
        }
    };
    Ok(Loaded {
        note: step.note,
        only_with: step.only_with,
        can_fail: step.can_fail,
        level: step.level,
        only_for: step.only_for,
        gives_heroes: step.gives_heroes,
        play,
    })
}

fn play_bot(player: &mut StepPlayer, bot: &JsonBot) -> Result<()> {
    let session = player.session();
    play_with_tries(session, bot, MISSION_TRIES, || before_bot(player, bot))
}

/// The bot can travel to its outpost then.
fn before_bot(player: &mut StepPlayer, bot: &JsonBot) -> Result<()> {
    let there = bot.start().map_or(Ok(()), |start| player.unlock(start));
    player.forget_map();
    there
}

/// Nobody is there to press start again. In the simulation, a spellcaster of level 8 with henchmen won 39% of 54 attempts at Zen Daijun, and a
/// party with mercenary heroes lost 6 of 8 at Raisu Palace, most of them in the first minutes. Other missions take long to fail, and then
/// two hours are enough.
const MISSION_TRIES: Tries = Tries {
    most: 20,
    within: Duration::from_secs(2 * 60 * 60),
};

/// How often something is tried.
pub(crate) struct Tries {
    pub most: u32,
    /// After this time no other one begins.
    pub within: Duration,
}

/// Plays a bot until it is done, and leaves the player where it ends. `before` comes before each try.
pub(crate) fn play_with_tries(
    session: &Session,
    bot: &JsonBot,
    tries: Tries,
    mut before: impl FnMut() -> Result<()>,
) -> Result<()> {
    let Tries { most, within } = tries;
    let began = session.now();
    let mut attempt = 1;
    loop {
        let error = match before().and_then(|()| bot.play_through(session, attempt > 1)) {
            Ok(()) => return Ok(()),
            Err(error @ (Error::Stopped | Error::GameClosed | Error::Refused(_))) => {
                return Err(error);
            }
            Err(error) => error,
        };
        if attempt >= most || session.now().saturating_sub(began) > within {
            return Err(error);
        }
        attempt += 1;
        session.warn(format!(
            "{error}. Starting the step over ({attempt}/{most})"
        ));
        if wait_loaded(session)?.instance == Instance::Explorable {
            call_all_back(session)?;
        }
    }
}

fn read_progress(
    campaign: &Campaign,
    choices: &CampaignChoices,
) -> std::result::Result<Progress, Mistake> {
    let progress = choices.progress.read(&choices.character, &campaign.name);
    progress.map_err(|error| Mistake {
        file: choices.progress.path().to_owned(),
        line: None,
        place: String::new(),
        reason: format!("cannot be read: {error}"),
    })
}

impl CampaignBot {
    fn play_written(
        &self,
        player: &mut StepPlayer,
        step: &StepFile,
        written: &Written,
    ) -> Result<Played> {
        let count = written.actions.len();
        // Read now, as a step can end where the next one goes on
        let progress = read_progress(&self.campaign, &self.choices);
        let from = progress
            .ok()
            .and_then(|progress| progress.checkpoint(&step.path, count));
        let session = player.session();
        let save = |reached| {
            let text = progress::checkpoint_text(&step.path, reached, count);
            self.note(session, &[(progress::CHECKPOINT, &text)]);
        };
        player.play(written, from, &save)
    }

    /// The quests of the headmaster whose profession comes second.
    fn play_as_second_class(
        &self,
        player: &mut StepPlayer,
        step: &StepFile,
        classes: &[(Profession, Written)],
        profession: Profession,
    ) -> Result<Played> {
        let session = player.session();
        let build = read(session, "reading the professions", READ_LIMIT, || {
            session.build(Member::Player)
        })?;
        if let Some(second) = build.secondary {
            let why = format!("the character has the second profession {}", second.name());
            return Ok(Played::LeftOut(why));
        }
        let plans = self.choices.user.classes.clone().unwrap_or_default();
        let second = plans.second_for(profession);
        match classes.iter().find(|(class, _)| Some(*class) == second) {
            Some((class, written)) => {
                session.info(format!("These are the ones for {}", class.name()));
                self.play_written(player, step, written)
            }
            None => Ok(Played::LeftOut(
                "there are none for the second profession".into(),
            )),
        }
    }

    /// What the user is told when the story comes to something that no bot plays.
    fn your_turn(&self, profession: Profession, step: &StepFile, quests: &[String]) -> Error {
        let then = match self.next_for(profession, step.index) {
            Some(next) => format!(
                "Do them yourself and press start again: the campaign goes on with step {}",
                next.label()
            ),
            None => "They are the last ones of the campaign".into(),
        };
        let quests = quests.join(", ");
        Error::Refused(format!("no bot plays these yet: {quests}. {then}"))
    }

    /// Plays all steps from this index on.
    fn play_steps(
        &self,
        player: &mut StepPlayer,
        profession: Profession,
        start: u32,
    ) -> Result<Ending> {
        let session = player.session();
        let mut stories: Vec<Waiting> = self.stories.iter().map(Waiting::new).collect();
        for (step, content) in self.left_for(profession, start) {
            if self.is_behind_the_first_part(step.index) {
                self.play_stories(player, profession, &mut stories)?;
                if stories.is_empty() && !self.choices.then.rest {
                    return Ok(Ending::FirstPart);
                }
            }
            if let Some(why) = self.needless(player, content)? {
                session.info(format!("Step {} is left out: {why}", step.label()));
                self.note(
                    session,
                    &[
                        (progress::CHECKPOINT, ""),
                        (progress::START, &self.next_index(step.index).to_string()),
                    ],
                );
                continue;
            }
            session.info(format!("Step {}", step.label()));
            if let Some(note) = &content.note {
                session.info(note);
            }
            let played = match &content.play {
                LoadedPlay::Written(written) => self.play_story(player, step, written),
                LoadedPlay::Ways(ways) => match way_from_here(player, ways)? {
                    Some(way) => self.play_story(player, step, way),
                    None => Err(Error::Failed(format!(
                        "the character has never been in {}",
                        ways.iter()
                            .map(|way| crate::play::map_name(way.start))
                            .collect::<Vec<_>>()
                            .join(" or ")
                    ))),
                },
                LoadedPlay::FirstPart(part) => {
                    session.info(format!("The first part is complete: {}", part.name));
                    Ok(Played::Done)
                }
                LoadedPlay::Bot(bot) => {
                    let result = play_bot(player, bot);
                    result.map(|()| Played::Done)
                }
                LoadedPlay::Points(bot, points) => self.collect_points(player, bot, *points),
                LoadedPlay::AsSecondClass(classes) => {
                    self.play_as_second_class(player, step, classes, profession)
                }
                LoadedPlay::OfCampaign(other) => other.play_as_part(player, profession),
                LoadedPlay::ByHand(quests) => {
                    let next = self.next_index(step.index).to_string();
                    self.note(session, &[(progress::START, &next)]);
                    return Err(self.your_turn(profession, step, quests));
                }
            };
            let played = match played {
                Err(error) if content.can_fail && !is_end(&error) => {
                    session.warn(format!("Step {} failed: {error}", step.label()));
                    Ok(Played::LeftOut("the story goes on without it".into()))
                }
                played => played,
            };
            // If it fails, the step to go on with stays this one
            let played = played.map_err(|error| match error {
                Error::Stopped | Error::GameClosed => error,
                Error::Refused(why) => {
                    Error::Refused(format!("step {} failed: {why}", step.label()))
                }
                error => Error::Failed(format!("step {} failed: {error}", step.label())),
            })?;
            let next = self.next_index(step.index).to_string();
            let mut values = vec![(progress::CHECKPOINT, ""), (progress::START, &next)];
            let (key, time) = (progress::key_of(&step.path), (self.choices.local_time)());
            match played {
                Played::Done => values.insert(1, (&key, &time)),
                Played::LeftOut(why) => {
                    session.info(format!("Step {} is left out: {why}", step.label()));
                }
            }
            self.note(session, &values);
        }
        for story in stories.iter().filter(|story| story.is_told) {
            session.warn(format!(
                "{} was not played: the level of the character is too low",
                story.bot.campaign.name
            ));
        }
        Ok(Ending::Whole)
    }

    fn is_behind_the_first_part(&self, index: u32) -> bool {
        let first_part = self.first_part.as_ref();
        first_part.is_some_and(|(end, _)| index > *end)
    }

    /// Plays the other campaigns that the user has chosen. Those for which the level of the character is too low stay in the list,
    /// and so do all of them as long as it is in the middle of a step.
    fn play_stories(
        &self,
        player: &mut StepPlayer,
        profession: Profession,
        stories: &mut Vec<Waiting>,
    ) -> Result<()> {
        let session = player.session();
        let progress = read_progress(&self.campaign, &self.choices);
        if progress.is_ok_and(|progress| progress.is_inside_a_step()) {
            return Ok(());
        }
        for mut story in std::mem::take(stories) {
            let (bot, name) = (story.bot, &story.bot.campaign.name);
            let start = bot.start_now(player)?;
            let first = bot.left_for(profession, start);
            let needed = first.first().map_or(0, |(_, content)| content.level);
            let level = || session.player().map(|player| player.level);
            if needed > 0 && read(session, "reading the level", READ_LIMIT, level)? < needed {
                if !story.is_told {
                    session.info(format!(
                        "{name} begins at level {needed}. Until then {} goes on",
                        self.campaign.name
                    ));
                    story.is_told = true;
                }
                stories.push(story);
                continue;
            }
            session.info(format!("Now comes the campaign {name}"));
            bot.play_as_story(session, profession)
                .map_err(|error| match error {
                    Error::Stopped | Error::GameClosed => error,
                    Error::Refused(why) => Error::Refused(format!("{name}, {why}")),
                    error => Error::Failed(format!("{name}, {error}")),
                })?;
            session.info(format!("The campaign {name} is complete"));
            player.forget_map();
        }
        Ok(())
    }

    /// The step to go on with. A character of another campaign cannot play the first part.
    fn start_now(&self, player: &StepPlayer) -> Result<u32> {
        // It may have been played as a part since it was loaded
        let progress = read_progress(&self.campaign, &self.choices);
        let start = progress.map_or(self.start, |progress| progress.start());
        Ok(match &self.first_part {
            Some((_, part)) if start < part.guests_begin && self.is_guest(player)? => {
                part.guests_begin
            }
            _ => start,
        })
    }

    /// The character was made in another campaign.
    fn is_guest(&self, player: &StepPlayer) -> Result<bool> {
        let Some((_, part)) = &self.first_part else {
            return Ok(false);
        };
        if player.has_unlocked(part.home)? != Some(false) {
            return Ok(false);
        }
        // A new character has not been at home yet, but nowhere else either
        for harbor in HARBORS {
            if player.has_unlocked(harbor)? == Some(true) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Plays the bot until the character has enough points, and no further. A run that was lost has given some too.
    fn collect_points(
        &self,
        player: &mut StepPlayer,
        bot: &JsonBot,
        wanted: u32,
    ) -> Result<Played> {
        let session = player.session();
        let Some(side) = self.choices.side else {
            return Err(Error::Refused(
                "the side of the character is not chosen".into(),
            ));
        };
        let mut fruitless = 0;
        let mut has = points(session, side.into())?.0;
        while has < wanted {
            session.info(format!("{has} of {wanted} faction points"));
            let is_enough = || Ok(points(session, side.into())?.0 >= wanted);
            let result = before_bot(player, bot).and_then(|()| bot.play_until(session, &is_enough));
            if let Err(error @ (Error::Stopped | Error::GameClosed | Error::Refused(_))) = result {
                return Err(error);
            }
            if let Err(error) = &result {
                session.warn(error.to_string());
            }
            let now = points(session, side.into())?.0;
            if now < has + LEAST_POINTS {
                fruitless += 1;
                if fruitless == ATTEMPTS {
                    let why = result
                        .err()
                        .map_or_else(String::new, |error| format!(": {error}"));
                    return Err(Error::Failed(format!(
                        "{now} of {wanted} faction points, and hardly more come in. The blessing costs up to 150 gold{why}"
                    )));
                }
            }
            has = now;
        }
        Ok(Played::Done)
    }

    /// Why the step is not for this character. `None` if it is.
    fn needless(&self, player: &StepPlayer, step: &Loaded) -> Result<Option<String>> {
        let session = player.session();
        if let Some(origin) = step.only_for {
            let why = match (origin, self.is_guest(player)?) {
                (Origin::Native, true) => Some("it is for characters of this campaign"),
                (Origin::Guest, false) => Some("it is for characters of other campaigns"),
                _ => None,
            };
            if let Some(why) = why {
                return Ok(Some(why.into()));
            }
        }
        let classes = self.choices.user.classes.as_deref();
        let is_wanted = |extra| classes.is_some_and(|classes| classes.wants(extra));
        if let Some(extra) = step.only_with.filter(|extra| !is_wanted(*extra)) {
            let what = match extra {
                Extra::SideQuests => "side quests",
                Extra::Mercenaries => "mercenary heroes",
                Extra::QuickHeroes => "heroes that the story does not need",
            };
            return Ok(Some(format!("{what} are switched off")));
        }
        if !step.gives_heroes.is_empty() {
            let own = own_heroes(session)?.unwrap_or_default();
            if step.gives_heroes.iter().all(|hero| own.contains(&hero.id)) {
                return Ok(Some("the character has its heroes already".into()));
            }
        }
        let level = || session.player().map(|player| player.level);
        if step.level > 0 && read(session, "reading the level", READ_LIMIT, level)? < step.level {
            return Ok(Some(format!("it is for level {} and higher", step.level)));
        }
        Ok(None)
    }

    /// One of its own steps. As a part of another campaign, a quest that the character does not get ends it.
    fn play_story(
        &self,
        player: &mut StepPlayer,
        step: &StepFile,
        written: &Written,
    ) -> Result<Played> {
        if self.role != Role::Part {
            return self.play_written(player, step, written);
        }
        if player.has_unlocked(written.start)? == Some(false) {
            // It is the way for those who begin elsewhere
            if written.optional {
                let name = crate::play::map_name(written.start);
                return Ok(Played::LeftOut(format!("{name} is not unlocked")));
            }
            return Err(Error::Failed("its outpost is not unlocked".into()));
        }
        let mut written = written.clone();
        if let Some(first) = written.actions.first_mut()
            && matches!(first.kind, ActionKind::Talk { .. })
        {
            first.optional = false;
            written.optional = true;
        }
        let played = self.play_written(player, step, &written)?;
        if let (Played::LeftOut(why), Some(opens)) = (&played, written.opens)
            && player.has_unlocked(opens)? != Some(true)
        {
            return Err(Error::Failed(why.clone()));
        }
        Ok(played)
    }

    /// As a step of another campaign, whose story does not need it. What fails here is tried again the next time.
    fn play_as_part(&self, player: &mut StepPlayer, profession: Profession) -> Result<Played> {
        let session = player.session();
        // An earlier step may have played some of it
        let progress = read_progress(&self.campaign, &self.choices);
        let start = progress.map_or(self.start, |progress| progress.start());
        match self.play_steps(player, profession, start) {
            Ok(_) => Ok(Played::Done),
            Err(error @ (Error::Stopped | Error::GameClosed)) => Err(error),
            Err(error) => {
                session.warn(format!("{}: {error}", self.campaign.name));
                Ok(Played::LeftOut("the story goes on without it".into()))
            }
        }
    }

    /// Between the two parts of another campaign. That one goes on only when this one is complete.
    fn play_as_story(&self, session: &Session, profession: Profession) -> Result<()> {
        self.note_profession(session, profession);
        let mut player = self.player(session);
        let start = self.start_now(&player)?;
        self.play_steps(&mut player, profession, start)?;
        self.note(session, &[(progress::START, "0")]);
        Ok(())
    }

    fn note_profession(&self, session: &Session, profession: Profession) {
        let number = (profession as u32).to_string();
        self.note(session, &[(progress::PROFESSION, &number)]);
    }

    fn player<'a>(&self, session: &'a Session<'a>) -> StepPlayer<'a> {
        let user = &self.choices.user;
        let mut consumables = user.allowed.consumables();
        // CampaignStory.au3: CampaignStoryEnterMap
        if user.allowed.summoning_stone {
            consumables = consumables.summoning_stone(Need::Allowed);
        }
        let supplies = Supplies {
            looter: Looter::new(user.loot.clone()).keep_free(KEPT_FREE_IN_CAMPAIGNS),
            consumables,
            skill_rules: user.skill_rules.clone(),
            known_foes: user.known_foes.clone(),
        };
        StepPlayer::new(session, user.districts, self.party.clone(), supplies)
    }
}

/// How the steps of a campaign ended that did not fail.
enum Ending {
    Whole,
    /// Nothing is chosen that comes after it.
    FirstPart,
}

/// Another campaign that the user has chosen and that is not played yet.
struct Waiting<'a> {
    bot: &'a CampaignBot,
    /// The user knows what it waits for.
    is_told: bool,
}

impl<'a> Waiting<'a> {
    fn new(bot: &'a CampaignBot) -> Self {
        Self {
            bot,
            is_told: false,
        }
    }
}

/// The first of these ways that begins where the character has been. If the game does not say, the first of all.
fn way_from_here<'a>(player: &StepPlayer, ways: &'a [Written]) -> Result<Option<&'a Written>> {
    for way in ways {
        if player.has_unlocked(way.start)? != Some(false) {
            return Ok(Some(way));
        }
    }
    Ok(None)
}

impl gw_core::Bot for CampaignBot {
    // RecordedBots.au3: CampaignPlay
    fn run(&self, session: &Session) -> Result<()> {
        if let Some(last) = self.choices.last.filter(|last| *last < self.start) {
            return Err(Error::Refused(format!(
                "the step to stop after, {last}, comes before the one to go on with, {}",
                self.start
            )));
        }
        let profession = profession(session)?;
        self.note_profession(session, profession);
        // A step can go on without room, only nothing is picked up then
        let free = Cleaner::new(&self.choices.user).clear(session, FREE_SLOTS)?;
        if free < FREE_SLOTS {
            session.warn(format!("Only {free} inventory slots are free"));
        }

        watch_dialogs(session)?;
        self.choices.user.general.apply(session)?;
        let mut player = self.player(session);
        let start = self.start_now(&player)?;
        if start > self.start {
            session.info(format!(
                "The character is of another campaign and begins with step {start}"
            ));
        }
        if let Ending::FirstPart = self.play_steps(&mut player, profession, start)? {
            session.info("The campaign stops here, because its rest is not chosen");
            return Ok(());
        }
        // Also when there was nothing for this character in the last steps
        let next = self.choices.last.map_or(0, |last| self.next_index(last));
        self.note(session, &[(progress::START, &next.to_string())]);
        session.info(match self.choices.last.filter(|_| next != 0) {
            Some(last) => {
                format!("Stopped after step {last}: the campaign goes on with step {next}")
            }
            None => format!("The campaign {} is complete", self.campaign.name),
        });
        Ok(())
    }
}

/// Without it dialogs are still sent, but a wrong one cannot be replaced.
// CampaignStory.au3: CampaignStoryPlayFile
pub(crate) fn watch_dialogs(session: &Session) -> Result<()> {
    match session.send(Command::WatchDialogs) {
        Err(error @ (Error::Stopped | Error::GameClosed)) => Err(error),
        Err(error) => {
            session.warn(format!(
                "What NPCs offer cannot be read, so wrong dialogs cannot be replaced: {error}"
            ));
            Ok(())
        }
        Ok(()) => Ok(()),
    }
}

/// `None` if the game does not say.
pub(crate) fn own_heroes(session: &Session) -> Result<Option<Vec<HeroId>>> {
    match session.own_heroes() {
        Ok(heroes) => Ok(Some(heroes).filter(|all| !all.is_empty())),
        Err(error @ (Error::Stopped | Error::GameClosed)) => Err(error),
        Err(_) => Ok(None),
    }
}

fn profession(session: &Session) -> Result<Profession> {
    let mut found = None;
    let limit = Duration::from_secs(90);
    session.wait_until(
        "reading the profession",
        limit,
        Duration::from_millis(250),
        || {
            found = session.player()?.primary;
            Ok(found.is_some())
        },
    )?;
    found.ok_or_else(|| Error::Unreadable("the profession of the character".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(name: &str) -> Option<(String, StepFile)> {
        StepFile::parse(Path::new(name))
    }

    #[test]
    fn a_file_name_says_when_and_for_whom_a_step_is() {
        // campaign/README.md and the names in RecordedBots.au3
        let (warrior, luxon) = (Some(Profession::Warrior), Some(Faction::Luxon));
        for (name, campaign, index, profession, side, step) in [
            (
                "0001_Prophecies_All_Leaving Ascalon.json",
                "Prophecies",
                1,
                None,
                None,
                "Leaving Ascalon",
            ),
            (
                "0002_proph_Warrior_Warrior Test.JSON",
                "Prophecies",
                2,
                warrior,
                None,
                "Warrior Test",
            ),
            (
                "40_FACT_luxon-warrior_A_B.json",
                "Factions",
                40,
                warrior,
                luxon,
                "A B",
            ),
            (
                "0007_NF_The Way_All.json",
                "Nightfall",
                7,
                None,
                None,
                "The Way All",
            ),
            ("0009_gwen.json", "EotN", 9, None, None, "Step 9"),
            ("0003_My own_All.json", "My own", 3, None, None, "Step 3"),
        ] {
            let expected = StepFile {
                path: name.into(),
                index,
                profession,
                side,
                name: step.into(),
            };
            assert_eq!(parse(name), Some((campaign.into(), expected)), "{name}");
        }
        for name in [
            "README.md",
            "one_EotN_All_x.json",
            "0001.json",
            "0001__All.json",
            "é.json",
        ] {
            assert_eq!(parse(name), None, "{name}");
        }
    }

    #[test]
    fn each_character_plays_the_file_made_for_it() {
        let names = [
            "0003_X_All_Last.json",
            "0001_X_All_For all.json",
            "0001_X_Kurzick_Side.json",
            "0001_X_Monk_Class.json",
            "0001_X_Monk-Luxon_Both.json",
            "0002_X_Dervish_Only.json",
            "0001_Y_All_Other.json",
        ];
        let campaigns = Campaign::all_of(names.map(PathBuf::from));
        assert_eq!(campaigns.len(), 2);
        let played = |profession, side| -> Vec<&str> {
            let steps = campaigns[0].steps_for(profession, side);
            steps.iter().map(|step| step.name.as_str()).collect()
        };
        let (luxon, kurzick) = (Some(Faction::Luxon), Some(Faction::Kurzick));
        assert_eq!(played(Profession::Monk, luxon), ["Both", "Last"]);
        assert_eq!(played(Profession::Monk, kurzick), ["Class", "Last"]);
        assert_eq!(played(Profession::Warrior, kurzick), ["Side", "Last"]);
        assert_eq!(played(Profession::Warrior, luxon), ["For all", "Last"]);
        assert_eq!(
            played(Profession::Dervish, None),
            ["For all", "Only", "Last"]
        );
    }
}
