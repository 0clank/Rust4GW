//! What the window knows and what can be done in it. No GPUI in here: `view` only shows this and passes on what is pressed.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_channel::Receiver;
use gw_core::{ClientId, ClientInfo, Command, Control, Error, Event, Level, Result, SkillId};
use gw_json::setup::LOOT_FILE;
use gw_json::teams::Teams;
use gw_json::{
    Allowed, Campaign, Choices, GeneralOptions, ItemChoices, Progress, ProgressFile, Story, Then,
    template,
};
use gw_record::route::OWN_BOTS;

use crate::bots::{BotFile, BotState, Found};
use crate::builds::{self, Builds};
use crate::landscape::Landscape;
use crate::log::{Kind, Log};
use crate::lookout::{MapNews, Pictures, Seen as MapSeen};
use crate::loot_tree::{LootEditor, Names};
use crate::player::Player;
use crate::runlog;
use crate::settings::{
    self, CampaignSettings, DistrictChoice, GameChoice, Growing, LoginChoice, ModeChoice, Settings,
    Side,
};
use crate::stats::{Gains, Stats};
use crate::steps::{Plan, Route, Walk};
use crate::together::TeamJob;
use crate::whispers::Seen;
use crate::wiki::{Fetch, Skills};
use crate::worker::{CampaignJob, Job, Message, News, SharedClients, Workers};

mod by_hand;
mod options;
mod presets;
mod recordings;
mod reset;
mod teams;

pub use by_hand::{Question, Stage};
pub use presets::Ask;
pub use recordings::{Column, Ground, RecordingNews};
pub use teams::{MemberRow, Place};

/// What the window is made from.
pub struct Parts {
    /// The folder that has `bots` and `conf` in it.
    pub home: PathBuf,
    pub simulated: SharedClients,
    pub real: SharedClients,
    pub player: Player,
    /// For the pictures and descriptions of skills.
    pub fetch: Arc<Fetch>,
}

pub struct Hub {
    parts: Parts,
    workers: Workers,
    settings: Settings,
    clients: Vec<Client>,
    client: Option<ClientId>,
    /// `None` until they were looked for.
    clients_found: Option<Result<()>>,
    is_looking: bool,
    bots: Found,
    bot: Option<PathBuf>,
    is_reading: bool,
    skills: Skills,
    /// The client whose items are being looked at.
    looks_at_items: Option<ClientId>,
    team_page: teams::Page,
    /// The options of the selected bot are being changed, and not the shared ones.
    changes_own: bool,
    preset_page: presets::Page,
    by_hand: by_hand::Page,
    recordings: recordings::Page,
    /// The loot settings that are chosen, once their page was opened.
    loot: LootEditor,
    settings_problem: Option<String>,
    /// Of the selected character in the selected campaign.
    progress: Progress,
    progress_problem: Option<String>,
    /// Clear was pressed once.
    asks_to_clear: bool,
    asks_to_reset: bool,
    /// The program of the game that is just starting.
    starts_game: Option<PathBuf>,
    /// The games started from here that are still open.
    started: Vec<(PathBuf, ClientId)>,
    start_problem: Option<String>,
    /// The bot whose route was drawn last, and the ground for it.
    drawn: Option<(PathBuf, Option<Arc<Landscape>>)>,
}

/// A step of the selected campaign, as shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepRow {
    pub index: u32,
    pub label: String,
    pub is_done: bool,
    /// The campaign goes on here.
    pub is_next: bool,
    /// The campaign stops after it.
    pub is_last: bool,
    /// The part of the campaign that begins with it, for one that has two.
    pub part: Option<String>,
}

/// Another campaign that can be played after the first part of the selected one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoryRow {
    pub name: String,
    /// As the game calls it.
    pub label: &'static str,
    pub is_chosen: bool,
    /// The selected character has played it to its end.
    pub is_complete: bool,
}

/// The campaigns by the names of their steps, in the order in which they help the most: the first two give heroes.
const STORIES: [(&str, &str); 4] = [
    ("EotN", "Eye of the North"),
    ("Nightfall", "Nightfall"),
    ("Factions", "Factions"),
    ("Prophecies", "Prophecies"),
];

/// A game client in the list.
pub struct Client {
    pub id: ClientId,
    pub character: Option<String>,
    pub log: Log,
    run: Option<Run>,
    /// The steps of the run, or of the last one.
    played: Option<Played>,
    /// How the last run ended.
    last: Option<(String, Result<()>)>,
    is_closed: bool,
    drawing: Drawing,
    pub map: ClientMap,
    /// Time of the run at the last news of it, and when that came.
    time: Option<(Duration, Instant)>,
    /// Of each character that played here.
    stats: Vec<(Option<String>, Stats)>,
}

/// Whether a client shows its game. Followers that are hidden are not known here: their job takes care of itself.
#[derive(Clone, Copy)]
struct Drawing {
    is_wanted: bool,
    /// What the client was told last.
    told: bool,
    /// It is just being told.
    is_sending: bool,
}

impl Drawing {
    const SHOWN: Self = Self {
        is_wanted: true,
        told: true,
        is_sending: false,
    };
}

/// What the map of a client shows: that of the run, or of the last one.
#[derive(Default)]
pub struct ClientMap {
    pub ground: Option<Arc<Landscape>>,
    pub seen: Option<MapSeen>,
    pub problem: Option<String>,
}

/// How far a bot came.
struct Played {
    path: PathBuf,
    variant: Option<String>,
    walk: Walk,
}

struct Run {
    bot: String,
    path: PathBuf,
    variant: Option<String>,
    /// Counted from 1, for runs that follow each other.
    number: u32,
    /// The user wants no other run after it.
    is_last: bool,
    control: Control,
    began: bool,
    /// The bot noticed that the user plays.
    waits: bool,
    /// The first one seen while it runs. The one in the list can be from long before.
    character: Option<String>,
    /// It was stopped because the user went to another character.
    lost_character: bool,
    /// It follows the character on this client, and plays no bot.
    leader: Option<ClientId>,
    /// The user's own teams can be in it.
    uses_teams: bool,
    /// It is no bot.
    is_team_job: bool,
}

/// Whether a game was started from here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameState {
    /// Or started in another way, which is not known here.
    Closed,
    Starting,
    Open,
}

/// What to play on a client.
struct Next {
    /// With the variant.
    bot: String,
    path: PathBuf,
    variant: Option<String>,
    number: u32,
    /// The user plays already.
    is_taken_over: bool,
    /// Instead of the bot.
    team: Option<TeamJob>,
}

/// The state of a client, as shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// Nothing was played on it yet.
    Free,
    Starting,
    Running,
    /// The user took over, but the bot still finishes something.
    TakingOver,
    /// The bot waits for the user.
    YourTurn,
    Stopping,
    Finished,
    Stopped,
    Failed,
    Closed,
}

impl Status {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Free => "Ready",
            Self::Starting => "Starting",
            Self::Running => "Running",
            Self::TakingOver => "Taking over",
            Self::YourTurn => "Your turn",
            Self::Stopping => "Stopping",
            Self::Finished => "Finished",
            Self::Stopped => "Stopped",
            Self::Failed => "Failed",
            Self::Closed => "Closed",
        }
    }
}

/// The side for which a campaign is played. `None` if it has no steps for one side.
fn side_of(campaign: &Campaign, settings: &CampaignSettings) -> Option<Side> {
    let has_sides = campaign.steps.iter().any(|step| step.side.is_some());
    has_sides.then(|| settings.side.unwrap_or_default())
}

/// The plans for a new character are for what it can learn in Cantha.
fn growing_of(campaign: &Campaign, settings: &CampaignSettings) -> Option<Growing> {
    (campaign.name == "Factions").then_some(settings.growing)
}

impl Client {
    fn new(info: ClientInfo) -> Self {
        Self {
            id: info.id,
            character: info.character,
            log: Log::default(),
            run: None,
            played: None,
            last: None,
            is_closed: false,
            drawing: Drawing::SHOWN,
            map: ClientMap::default(),
            time: None,
            stats: Vec::new(),
        }
    }

    /// What the runs of this character on this client have brought so far.
    pub fn stats(&self) -> Option<&Stats> {
        let mut stats = self.stats.iter();
        let (_, stats) = stats.find(|(character, _)| *character == self.character)?;
        Some(stats).filter(|stats| !stats.is_empty())
    }

    /// Of the character that played the run.
    fn count_run(&mut self, run: &Run, at: Duration, result: &Result<()>, gains: Option<Gains>) {
        let character = run.character.as_ref().or(self.character.as_ref()).cloned();
        let place = self.stats.iter().position(|(name, _)| *name == character);
        let place = place.unwrap_or_else(|| {
            self.stats.push((character, Stats::default()));
            self.stats.len() - 1
        });
        let stats = &mut self.stats[place].1;
        // BotsHub.au3: $PAUSE counts as no run, but what was found is counted
        let is_run = match result {
            Ok(()) => true,
            Err(Error::Stopped | Error::GameClosed | Error::Refused(_)) => false,
            Err(_) => !run.lost_character,
        };
        if run.began && is_run && !run.is_team_job {
            stats.add_run(result.is_ok(), at);
        }
        if let Some(gains) = gains.filter(|_| !run.lost_character) {
            stats.add_gains(&gains);
        }
    }

    pub fn name(&self) -> String {
        match &self.character {
            Some(character) => character.clone(),
            None => format!("Client {}, no character", self.id.0),
        }
    }

    pub fn status(&self) -> Status {
        let Some(run) = &self.run else {
            return match &self.last {
                _ if self.is_closed => Status::Closed,
                None => Status::Free,
                Some((_, Ok(()))) => Status::Finished,
                Some((_, Err(Error::Stopped))) => Status::Stopped,
                Some((_, Err(_))) => Status::Failed,
            };
        };
        if run.control.is_stopped() {
            Status::Stopping
        } else if !run.began {
            Status::Starting
        } else if !run.control.is_taken_over() {
            Status::Running
        } else if run.waits {
            Status::YourTurn
        } else {
            Status::TakingOver
        }
    }

    /// The bot that plays, or played last, with the number of its run.
    pub fn played_bot(&self) -> String {
        match (&self.run, &self.last) {
            (Some(run), _) if run.number > 1 => format!("{}, run {}", run.bot, run.number),
            (Some(run), _) => run.bot.clone(),
            (None, Some((bot, _))) => bot.clone(),
            (None, None) => String::new(),
        }
    }

    /// One line that explains the status.
    pub fn details(&self) -> String {
        if let Some(run) = &self.run {
            let step = match self.step() {
                Some((number, total, name)) => format!(", step {number} of {total}: {name}"),
                None => String::new(),
            };
            let number = match run.number {
                1 => String::new(),
                number => format!(", run {number}"),
            };
            let bot = format!("{}{number}{step}", run.bot);
            return match self.status() {
                Status::TakingOver => format!("{bot}. It waits before its next command"),
                Status::YourTurn => format!("{bot}. It waits until you let it continue"),
                _ => bot,
            };
        }
        match &self.last {
            Some((bot, Ok(()) | Err(Error::Stopped))) => bot.clone(),
            Some((bot, Err(error))) => format!("{bot}: {error}"),
            None => "Nothing played yet".into(),
        }
    }

    /// How long the run takes already, or took.
    pub fn time(&self) -> Option<Duration> {
        let (at, heard) = self.time?;
        Some(match self.run.as_ref().is_some_and(|run| run.began) {
            true => at + heard.elapsed(),
            false => at,
        })
    }

    fn sees_map(&mut self, news: MapNews) {
        match news {
            MapNews::Ground(ground) => self.map.ground = ground,
            MapNews::Seen(seen) => {
                self.map.seen = Some(*seen);
                self.map.problem = None;
            }
            MapNews::Failed(problem) => {
                self.map = ClientMap {
                    problem: Some(problem),
                    ..ClientMap::default()
                };
            }
        }
    }

    /// The one a running bot is at: number, how many there are, and name.
    fn step(&self) -> Option<(usize, usize, String)> {
        self.run.as_ref()?;
        self.played.as_ref()?.walk.now()
    }

    /// How much of the run is done, from 0 to 1. `None` if the bot does not say.
    pub fn progress(&self) -> Option<f32> {
        let (number, total, _) = self.step()?;
        // The step with this number is only beginning
        (total > 0).then(|| number.saturating_sub(1) as f32 / total as f32)
    }

    /// Something was played on it before.
    pub fn has_played(&self) -> bool {
        self.last.is_some()
    }

    pub fn has_failed(&self) -> bool {
        self.status() == Status::Failed
    }

    pub fn is_running(&self) -> bool {
        self.run.is_some()
    }

    pub fn can_stop(&self) -> bool {
        self.active().is_some()
    }

    pub fn can_take_over(&self) -> bool {
        self.active()
            .is_some_and(|control| !control.is_taken_over())
    }

    pub fn can_release(&self) -> bool {
        self.active().is_some_and(Control::is_taken_over)
    }

    /// The user wants no other run after this one.
    pub fn is_last_run(&self) -> bool {
        self.run.as_ref().is_some_and(|run| run.is_last)
    }

    /// The buttons of a run that was not stopped yet.
    fn active(&self) -> Option<&Control> {
        let control = &self.run.as_ref()?.control;
        (!control.is_stopped()).then_some(control)
    }

    /// Whether it was told not to draw its game, or is just being told something.
    fn needs_drawing(&self) -> bool {
        !self.is_closed && (self.drawing.is_sending || !self.drawing.told)
    }

    /// After a command without a bot.
    fn sent(&mut self, command: &Command, result: Result<()>) {
        let failed = match command {
            Command::SetRendering(draws) => {
                self.drawing.is_sending = false;
                if !draws && result.is_err() {
                    self.drawing = Drawing::SHOWN;
                }
                match draws {
                    true => {
                        "The game could not be shown again. Restart the client if it stays like this"
                    }
                    false => "Drawing could not be turned off",
                }
            }
            _ => "The storage could not be opened",
        };
        if let Err(error) = result {
            let kind = Kind::Message(Level::Error);
            self.log
                .add(Duration::ZERO, kind, format!("{failed}: {error}"));
        }
    }

    fn show_items(&mut self, lines: Result<Vec<String>>) {
        let mut add = |level, text: String| {
            let kind = Kind::Message(level);
            self.log.add(Duration::ZERO, kind, text);
        };
        match lines {
            Ok(lines) => {
                let title = "If the bags were too full for a run now. Nothing was changed:";
                add(Level::Info, title.into());
                lines.into_iter().for_each(|line| add(Level::Info, line));
            }
            Err(error) => add(
                Level::Error,
                format!("The items could not be looked at: {error}"),
            ),
        }
    }

    fn close(&mut self) {
        self.is_closed = true;
        self.drawing = Drawing::SHOWN;
        // A bot that only waits would not notice
        if let Some(run) = &self.run {
            run.control.stop();
        }
    }

    /// A bot must not go on with another character, whose items and outposts are not those it was started for.
    fn sees_character(&mut self, character: Option<String>) {
        if let (Some(run), Some(now)) = (&mut self.run, &character) {
            let began_with = run.character.get_or_insert_with(|| now.clone());
            if began_with != now {
                run.lost_character = true;
                run.control.stop();
            }
        }
        self.character = character;
    }

    /// The result is the run that would follow, if bots are repeated.
    fn hear(&mut self, at: Duration, news: News) -> Option<Next> {
        let run = self.run.as_mut()?;
        self.time = Some((at, Instant::now()));
        let mut next = None;
        let (kind, text) = match news {
            News::Began => {
                run.began = true;
                (Kind::Begin, format!("{} begins", run.bot))
            }
            News::Reported(event) => match event {
                Event::Message { level, text } => (Kind::Message(level), text),
                Event::Step {
                    number,
                    total,
                    name,
                } => {
                    if let Some(played) = &mut self.played {
                        played.walk.begin(number, total, &name, at);
                    }
                    (Kind::Step, format!("Step {number} of {total}: {name}"))
                }
                Event::DialogSent(id) => (Kind::Answer, format!("Answered 0x{:X}", id.0)),
                Event::ChestOpened => {
                    let kind = Kind::Message(Level::Info);
                    (kind, "Opened a chest".into())
                }
                Event::Waiting => {
                    run.waits = true;
                    (Kind::Turn, "Your turn: the bot waits".into())
                }
                Event::GoingOn => {
                    run.waits = false;
                    (Kind::Turn, "The bot goes on".into())
                }
            },
            News::Ended {
                result,
                can_repeat,
                gains,
            } => {
                // It was stopped only because the client is gone
                let result = match result {
                    Err(Error::Stopped) if self.is_closed => Err(Error::GameClosed),
                    Err(Error::Stopped) if run.lost_character => Err(Error::Failed(
                        "another character was chosen in the game".into(),
                    )),
                    result => result,
                };
                self.is_closed |= result == Err(Error::GameClosed);
                let bot = std::mem::take(&mut run.bot);
                // Stop can be pressed when the bot is just done
                if can_repeat && !run.is_last && !run.control.is_stopped() {
                    next = Some(Next {
                        bot: bot.clone(),
                        path: std::mem::take(&mut run.path),
                        variant: run.variant.take(),
                        number: run.number + 1,
                        is_taken_over: run.control.is_taken_over(),
                        team: None,
                    });
                }
                let line = match &result {
                    Ok(()) => (Kind::Finished, format!("{bot} finished")),
                    Err(Error::Stopped) => (Kind::Stopped, format!("{bot} stopped")),
                    Err(error) => (
                        Kind::Message(Level::Error),
                        format!("{bot} failed: {error}"),
                    ),
                };
                if let Some(played) = self.played.as_mut().filter(|_| result.is_ok()) {
                    played.walk.finish(at);
                }
                if let Some(run) = self.run.take() {
                    self.count_run(&run, at, &result, gains);
                }
                self.last = Some((bot, result));
                line
            }
        };
        self.log.add(at, kind, text);
        next
    }
}

impl Hub {
    /// Reads the settings and begins to read the bots. The messages have to be passed to [`Hub::receive`].
    pub fn new(parts: Parts) -> (Self, Receiver<Message>) {
        let (messages, received) = async_channel::unbounded();
        let (settings, settings_problem) = settings::load(&parts.home);
        let mut hub = Self {
            bot: settings.last_bot.as_ref().map(|bot| {
                // See `key_of`
                let folder = match bot.starts_with(OWN_BOTS) {
                    true => parts.home.clone(),
                    false => parts.home.join("bots"),
                };
                folder.join(bot)
            }),
            parts,
            workers: Workers {
                messages,
                whispers: Seen::default(),
                pictures: Pictures::default(),
            },
            settings,
            clients: Vec::new(),
            client: None,
            clients_found: None,
            is_looking: false,
            bots: Found::default(),
            is_reading: false,
            skills: Skills::default(),
            looks_at_items: None,
            team_page: teams::Page::default(),
            changes_own: false,
            preset_page: presets::Page::default(),
            by_hand: by_hand::Page::default(),
            recordings: recordings::Page::default(),
            loot: LootEditor::default(),
            settings_problem,
            progress: Progress::default(),
            progress_problem: None,
            asks_to_clear: false,
            asks_to_reset: false,
            starts_game: None,
            started: Vec::new(),
            start_problem: None,
            drawn: None,
        };
        hub.read_bots();
        hub.look_for_clients();
        (hub, received)
    }

    pub fn receive(&mut self, message: Message) {
        match message {
            Message::Clients { game, found } => {
                self.is_looking = false;
                // An answer from before the other game was chosen
                if game == self.settings.game {
                    if let (GameChoice::Real, Ok(found)) = (game, &found) {
                        let is_open = |id| found.iter().any(|info| info.id == id);
                        self.started.retain(|(_, id)| is_open(*id));
                    }
                    self.clients_found = Some(found.map(|found| self.update_clients(found)));
                    self.read_progress();
                }
            }
            Message::Bots(mut found) => {
                self.is_reading = false;
                if self.parts.player.python.is_some() {
                    for bot in &mut found.bots {
                        if bot.state == BotState::Python {
                            bot.state = BotState::Ready;
                        }
                    }
                }
                let old = std::mem::replace(&mut self.bots, *found);
                self.teams_read(old.teams);
                self.read_progress();
                self.load_skills();
                self.draw_route();
                if std::mem::take(&mut self.by_hand.read_again) {
                    self.read_bots();
                }
            }
            Message::Map { client, news } => {
                if let Some(client) = self.client_mut(client) {
                    client.sees_map(news);
                }
            }
            Message::Drawn { bot, ground } => {
                if let Some(drawn) = self.drawn.as_mut().filter(|(path, _)| *path == bot) {
                    drawn.1 = ground;
                }
            }
            Message::ByHand(news) => self.hear_by_hand(news),
            Message::Recordings(news) => self.hear_of_recordings(news),
            Message::Items { client, lines } => {
                self.looks_at_items = None;
                if let Some(client) = self.client_mut(client) {
                    client.show_items(lines);
                }
            }
            Message::Party { client, read } => self.party_read(client, read),
            Message::Sent {
                client,
                command,
                result,
            } => {
                if let Some(client) = self.client_mut(client) {
                    client.sent(&command, result);
                }
                self.tell_drawing(client);
            }
            Message::Started { program, result } => self.game_started(program, result),
            Message::Skill(loaded) => self.skills.add(loaded),
            Message::SkillsEnded => self.skills.loading = self.skills.loading.saturating_sub(1),
            Message::Run { client, at, news } => {
                // Progress is saved with each action
                let is_saved = !matches!(news, News::Reported(Event::Message { .. }));
                let is_end = matches!(news, News::Ended { .. });
                let hears = self.client_mut(client);
                let next = hears.and_then(|client| client.hear(at, news));
                if let Some(next) = next.filter(|_| self.settings.repeat) {
                    self.play(client, next);
                } else if is_end {
                    self.draw(client, true);
                }
                if is_saved {
                    self.read_progress();
                }
            }
        }
    }

    // Clients

    pub fn clients(&self) -> &[Client] {
        &self.clients
    }

    /// The one that is selected.
    pub fn client(&self) -> Option<&Client> {
        let id = self.client?;
        self.clients.iter().find(|client| client.id == id)
    }

    fn client_mut(&mut self, id: ClientId) -> Option<&mut Client> {
        self.clients.iter_mut().find(|client| client.id == id)
    }

    pub fn select_client(&mut self, id: ClientId) {
        self.client = Some(id);
        self.asks_to_clear = false;
        self.read_progress();
    }

    fn look_for_clients(&mut self) {
        if !self.is_looking {
            self.is_looking = true;
            let game = self.settings.game;
            self.workers.look_for_clients(game, self.game());
        }
    }

    /// To be called every few seconds. Finds games that were started or closed, and other characters.
    pub fn tick(&mut self) {
        self.look_for_clients();
    }

    /// Clients that are gone stay in the list as long as there is something to read about them.
    fn update_clients(&mut self, found: Vec<ClientInfo>) {
        for client in &mut self.clients {
            if !found.iter().any(|info| info.id == client.id) {
                client.close();
            }
        }
        for info in found {
            match self.client_mut(info.id) {
                Some(client) => {
                    client.sees_character(info.character);
                    client.is_closed = false;
                }
                None => self.clients.push(Client::new(info)),
            }
        }
        self.clients
            .retain(|client| !client.is_closed || client.is_running() || !client.log.is_empty());
        self.select_any_client();
    }

    // BotsHub-GUI.au3: RefreshCharactersComboBox, which takes the first one too
    fn select_any_client(&mut self) {
        if self.client().is_none() {
            self.client = self.clients.first().map(|client| client.id);
        }
    }

    pub fn can_remove(&self) -> bool {
        self.client()
            .is_some_and(|client| client.is_closed && !client.is_running())
    }

    /// Takes the selected client out of the list, if it is closed.
    pub fn remove_client(&mut self) {
        if self.can_remove() {
            self.clients.retain(|client| Some(client.id) != self.client);
            self.select_any_client();
        }
    }

    /// Why the list is empty or not up to date.
    pub fn clients_note(&self) -> Option<String> {
        match &self.clients_found {
            Some(Err(error)) => Some(format!("Looking for clients failed: {error}")),
            _ if !self.clients.is_empty() => None,
            Some(Ok(())) => Some("No game client is running.".into()),
            None => Some("Looking for clients...".into()),
        }
    }

    /// Counts the runs of the character on the selected client from 0 again.
    pub fn clear_stats(&mut self) {
        if let Some(client) = self.client.and_then(|id| self.client_mut(id)) {
            let character = client.character.clone();
            client.stats.retain(|(name, _)| *name != character);
        }
    }

    // Which game

    pub fn game_choice(&self) -> GameChoice {
        self.settings.game
    }

    fn game(&self) -> SharedClients {
        Arc::clone(match self.settings.game {
            GameChoice::Simulated => &self.parts.simulated,
            GameChoice::Real => &self.parts.real,
        })
    }

    /// Not while a bot runs.
    pub fn can_choose_game(&self) -> bool {
        !self.is_anything_running()
    }

    pub fn choose_game(&mut self, game: GameChoice) {
        if game == self.settings.game || !self.can_choose_game() {
            return;
        }
        self.show_all();
        self.settings.game = game;
        self.save();
        self.clients.clear();
        self.client = None;
        self.clients_found = None;
        // An answer that is still on its way is for the other game
        self.is_looking = false;
        self.tick();
    }

    fn save(&mut self) {
        self.settings_problem = settings::save(&self.parts.home, &self.settings).err();
    }

    /// Whether the next run starts when one has ended.
    pub fn repeats(&self) -> bool {
        self.settings.repeat
    }

    /// Also counts for the runs that are going on.
    // BotsHub-GUI.au3: Loop Runs
    pub fn switch_repeat(&mut self) {
        self.settings.repeat = !self.settings.repeat;
        self.save();
    }

    pub fn mode(&self) -> ModeChoice {
        self.options().mode
    }

    /// From the next run on.
    pub fn choose_mode(&mut self, mode: ModeChoice) {
        self.change_options(|options| options.mode = mode);
    }

    pub fn district(&self) -> DistrictChoice {
        self.options().district
    }

    /// From the next run on.
    pub fn choose_district(&mut self, district: DistrictChoice) {
        self.change_options(|options| options.district = district);
    }

    /// The consumables that bots may use.
    pub fn allowed(&self) -> Allowed {
        self.options().allowed
    }

    /// From the next run on.
    pub fn change_allowed(&mut self, change: impl FnOnce(&mut Allowed)) {
        self.change_options(|options| change(&mut options.allowed));
    }

    /// What is done for every bot. A bot can have its own weapon set and use of faction points, but nothing else of these.
    pub fn general(&self) -> GeneralOptions {
        let options = self.options();
        GeneralOptions {
            weapon_set: options.weapon_set,
            faction_points: options.faction_points,
            ..self.settings.general
        }
    }

    /// From the next run on, and the status from the next start on.
    pub fn change_general(&mut self, change: impl FnOnce(&mut GeneralOptions)) {
        let mut general = self.general();
        change(&mut general);
        self.settings.general = GeneralOptions {
            weapon_set: self.settings.general.weapon_set,
            faction_points: self.settings.general.faction_points,
            ..general
        };
        self.change_options(|options| {
            options.weapon_set = general.weapon_set;
            options.faction_points = general.faction_points;
        });
    }

    // The selected client, without a bot

    /// Not while a bot sends commands there.
    pub fn can_open_storage(&self) -> bool {
        let is_free = |client: &Client| !client.is_running() && !client.is_closed;
        self.client().is_some_and(is_free)
    }

    // BotsHub-GUI.au3: the button for the storage
    pub fn open_storage(&self) {
        if let Some(client) = self.client.filter(|_| self.can_open_storage()) {
            self.workers.send(client, self.game(), Command::OpenStorage);
        }
    }

    /// Whether the selected client shows its game, as the user wants it. `None` if there is no open client.
    pub fn draws(&self) -> Option<bool> {
        let client = self.client().filter(|client| !client.is_closed)?;
        Some(client.drawing.is_wanted)
    }

    /// Until the end of the bot, or until this program closes.
    // GWA2.au3: EnableRendering, DisableRendering
    pub fn switch_drawing(&mut self) {
        if let (Some(client), Some(draws)) = (self.client, self.draws()) {
            self.draw(client, !draws);
        }
    }

    fn draw(&mut self, id: ClientId, draws: bool) {
        if let Some(client) = self.client_mut(id).filter(|client| !client.is_closed) {
            client.drawing.is_wanted = draws;
            self.tell_drawing(id);
        }
    }

    /// One command after the other, so that the last one counts.
    fn tell_drawing(&mut self, id: ClientId) {
        let Some(client) = self.client_mut(id) else {
            return;
        };
        let drawing = &mut client.drawing;
        if !client.is_closed && !drawing.is_sending && drawing.is_wanted != drawing.told {
            drawing.told = drawing.is_wanted;
            drawing.is_sending = true;
            let command = Command::SetRendering(drawing.told);
            self.workers.send(id, self.game(), command);
        }
    }

    fn show_all(&mut self) {
        let ids: Vec<_> = self.clients.iter().map(|client| client.id).collect();
        ids.into_iter().for_each(|id| self.draw(id, true));
    }

    // Items

    /// What may be done with the items in the bags.
    pub fn items(&self) -> ItemChoices {
        self.options().items
    }

    /// From the next run on.
    pub fn change_items(&mut self, change: impl FnOnce(&mut ItemChoices)) {
        self.change_options(|options| change(&mut options.items));
    }

    /// The names of the files that can be chosen, and which one is. It is in the list even if it is not there any more.
    pub fn loot_files(&self) -> Vec<(String, bool)> {
        let chosen = self.loot_file();
        let mut names = self.bots.loot_files.clone();
        if !names.contains(&chosen) {
            names.insert(0, chosen.to_owned());
        }
        if !names.iter().any(|name| name == LOOT_FILE) {
            names.insert(0, LOOT_FILE.to_owned());
        }
        let is_chosen = |name: String| {
            let is_chosen = name == chosen;
            (name, is_chosen)
        };
        names.into_iter().map(is_chosen).collect()
    }

    /// From the next run on.
    pub fn choose_loot_file(&mut self, name: &str) {
        let file = (name != LOOT_FILE).then(|| name.to_owned());
        self.change_options(|options| options.loot_file = file);
    }

    /// The name of the file that is chosen.
    pub fn loot_file(&self) -> String {
        self.options().loot_file().to_owned()
    }

    /// What is in it. Has to be [read](Self::read_loot) first.
    pub fn loot(&self) -> &LootEditor {
        &self.loot
    }

    /// To open groups and to search. Settings are changed with [`Hub::switch_loot`].
    pub fn loot_mut(&mut self) -> &mut LootEditor {
        &mut self.loot
    }

    /// When its page is opened. The user can change the file in other ways too.
    pub fn read_loot(&mut self) {
        self.loot.read(&self.conf(), &self.loot_file());
    }

    /// Switches a setting or a whole group, and saves it. Counts from the next run on.
    pub fn switch_loot(&mut self, path: &Names) {
        let (conf, name) = (self.conf(), self.loot_file());
        let Some(saved) = self.loot.switch(path, &conf, &name) else {
            return;
        };
        if saved != name {
            self.choose_loot_file(&saved);
            self.add_loot_file(saved);
        }
    }

    /// The chosen file gets the default settings, also if it is gone or broken. What was in it is kept in another file.
    pub fn reset_loot(&mut self) {
        let (conf, name) = (self.conf(), self.loot_file());
        if let Some(kept) = self.loot.reset(&conf, &name) {
            self.add_loot_file(kept);
        }
        // It can be a new one
        if crate::loot_tree::path_of(&conf, &name).exists() {
            self.add_loot_file(name);
        }
    }

    /// As if the folder was read again.
    fn add_loot_file(&mut self, name: String) {
        let names = &mut self.bots.loot_files;
        if !names.contains(&name) {
            names.push(name);
            names.sort_by_key(|name| name.to_lowercase());
        }
    }

    /// Not while a bot plays there, which may be changing them.
    pub fn can_show_items(&self) -> bool {
        let is_free = |client: &Client| !client.is_running() && !client.is_closed;
        self.looks_at_items.is_none() && self.client().is_some_and(is_free)
    }

    /// Writes into the log of the selected client what would happen to each of its items. Only reads, so the real game is
    /// allowed too.
    pub fn show_items(&mut self) {
        let Some(client) = self.client.filter(|_| self.can_show_items()) else {
            return;
        };
        self.looks_at_items = Some(client);
        let choices = self.settings.choices_for(self.changed_key().as_deref());
        let game = self.game();
        self.workers.show_items(client, game, choices, self.conf());
    }

    /// Whether each run is written to a file of its own.
    pub fn writes_runs(&self) -> bool {
        self.settings.run_log
    }

    /// From the next run on.
    pub fn switch_run_log(&mut self) {
        self.settings.run_log = !self.settings.run_log;
        self.save();
    }

    /// Whether each run is recorded.
    pub fn records_runs(&self) -> bool {
        self.settings.record
    }

    /// From the next run on.
    pub fn switch_recording(&mut self) {
        self.settings.record = !self.settings.record;
        self.save();
    }

    pub fn settings_problem(&self) -> Option<&str> {
        self.settings_problem.as_deref()
    }

    // Bots

    pub fn bots(&self) -> &[BotFile] {
        &self.bots.bots
    }

    /// The one that is selected.
    pub fn bot(&self) -> Option<&BotFile> {
        let path = self.bot.as_deref()?;
        self.bots().iter().find(|bot| bot.path == path)
    }

    pub fn select_bot(&mut self, path: &Path) {
        self.bot = Some(path.into());
        self.asks_to_clear = false;
        self.change_own_options(false);
        self.answer_no();
        self.read_progress();
        self.load_skills();
        self.draw_route();
    }

    /// Asks for the ground on which the selected bot plays, if its file says where that is.
    fn draw_route(&mut self) {
        let Some(bot) = self.bot() else {
            return;
        };
        let path = bot.path.clone();
        let Some(route) = bot.route.clone() else {
            return;
        };
        if self.drawn.as_ref().is_none_or(|(drawn, _)| *drawn != path) {
            self.drawn = Some((path.clone(), None));
            let home = self.parts.home.clone();
            self.workers.draw(path, home, route.map, route.points);
        }
    }

    /// The way of the selected bot, and the ground below it.
    pub fn route(&self) -> Option<(&Route, &Arc<Landscape>)> {
        let bot = self.bot()?;
        let (_, ground) = self.drawn.as_ref().filter(|(path, _)| *path == bot.path)?;
        Some((bot.route.as_ref()?, ground.as_ref()?))
    }

    /// The bot as the settings call it. Those of the user are named with their folder.
    fn key_of(&self, bot: &Path) -> Option<String> {
        let path = match bot.starts_with(self.own_bots()) {
            true => bot.strip_prefix(&self.parts.home).ok()?,
            false => bot.strip_prefix(self.bots_folder()).ok()?,
        };
        let parts = path.iter().map(|part| part.to_str());
        Some(parts.collect::<Option<Vec<_>>>()?.join("/"))
    }

    /// The variant chosen for this bot, if it still has it. `None`: the bot as it is.
    fn variant_of(&self, bot: &Path) -> Option<&str> {
        let chosen = self.settings.variants.get(&self.key_of(bot)?)?;
        let bot = self.bots().iter().find(|one| one.path == bot)?;
        bot.variants.contains(chosen).then_some(chosen)
    }

    /// The variant chosen for the selected bot.
    pub fn variant(&self) -> Option<&str> {
        self.variant_of(self.bot.as_deref()?)
    }

    /// From the next run on. `None`: the bot as it is.
    pub fn choose_variant(&mut self, variant: Option<&str>) {
        let Some(key) = self.bot.as_deref().and_then(|bot| self.key_of(bot)) else {
            return;
        };
        match variant {
            Some(variant) => self.settings.variants.insert(key, variant.to_owned()),
            None => self.settings.variants.remove(&key),
        };
        self.save();
    }

    /// The builds for the selected bot and its variant. `None` for a campaign, and if the file has mistakes.
    pub fn builds(&self) -> Option<&Builds> {
        let bot = self.bot()?;
        let place = self.variant().and_then(|variant| {
            let place = bot.variants.iter().position(|name| name == variant)?;
            Some(place + 1)
        });
        bot.builds.get(place.unwrap_or(0))
    }

    // Skills

    pub fn skills(&self) -> &Skills {
        &self.skills
    }

    /// All that can be seen on the page with the builds of the selected bot, also after a click on another profession or variant.
    fn shown_skills(&self) -> BTreeSet<SkillId> {
        let builds = self.bot().map_or(&[][..], |bot| &bot.builds);
        let mut skills: BTreeSet<_> = builds.iter().flat_map(Builds::skills).collect();
        if self.brings_own_team() {
            skills.extend(self.skills_of_teams());
        }
        skills
    }

    fn skills_of_teams(&self) -> BTreeSet<SkillId> {
        let teams = self.bots.teams.all().iter();
        let heroes = teams.clone().flat_map(|team| team.heroes());
        let codes = teams.map(|team| &team.player_build);
        let codes = codes.chain(heroes.map(|hero| &hero.build));
        let templates = codes.filter_map(|code| template::read(code.trim()).ok());
        templates
            .flat_map(|template| template.skills)
            .flatten()
            .collect()
    }

    /// Only once for each: what cannot be loaded is not asked for again and again.
    fn load_skills(&mut self) {
        self.ask_for_skills(self.shown_skills());
    }

    fn ask_for_skills(&mut self, skills: BTreeSet<SkillId>) {
        let ids = self.skills.ask(skills);
        if !ids.is_empty() {
            self.skills.loading += 1;
            let (data, fetch) = (self.parts.home.join("data"), Arc::clone(&self.parts.fetch));
            self.workers.load_skills(ids, data, fetch);
        }
    }

    /// Some pictures or descriptions for the selected bot could not be loaded.
    pub fn misses_skills(&self) -> bool {
        self.skills.have_failed(&self.shown_skills())
    }

    pub fn load_skills_again(&mut self) {
        self.skills.forget_failed();
        self.load_skills();
    }

    fn bots_folder(&self) -> PathBuf {
        self.parts.home.join("bots")
    }

    fn conf(&self) -> PathBuf {
        self.parts.home.join("conf")
    }

    /// The user's own teams.
    pub fn teams(&self) -> &Teams {
        &self.bots.teams
    }

    pub fn read_bots(&mut self) {
        if !self.is_reading {
            self.is_reading = true;
            let folders = vec![self.bots_folder(), self.own_bots()];
            self.workers.read_bots(folders, self.conf());
        }
    }

    /// Why the list is empty or not complete.
    pub fn bots_note(&self) -> Option<String> {
        if !self.bots.problems.is_empty() {
            return Some(self.bots.problems.join("\n"));
        }
        if !self.bots().is_empty() {
            return None;
        }
        Some(match self.is_reading {
            true => "Reading the bots...".into(),
            false => format!("No bots in {}.", self.bots_folder().display()),
        })
    }

    // Campaigns

    /// The selected campaign, and the character that would play it.
    fn campaign(&self) -> Option<(&Campaign, &str)> {
        let campaign = self.bot()?.campaign.as_ref()?;
        Some((campaign, self.client()?.character.as_deref()?))
    }

    // RecordedBots.au3: CampaignProgress
    fn progress_file(&self) -> ProgressFile {
        ProgressFile::new(self.conf().join("campaign_progress.ini"))
    }

    fn read_progress(&mut self) {
        let read = self.campaign().map(|(campaign, character)| {
            let read = self.progress_file().read(character, &campaign.name);
            read.map_err(|error| format!("The progress cannot be read: {error}"))
        });
        (self.progress, self.progress_problem) = match read {
            Some(Err(problem)) => (Progress::default(), Some(problem)),
            Some(Ok(progress)) => (progress, None),
            None => (Progress::default(), None),
        };
    }

    /// The steps of the selected campaign on the chosen side. Empty if none is selected.
    pub fn steps(&self) -> Vec<StepRow> {
        let campaign = self.bot().and_then(|bot| bot.campaign.as_ref());
        let side = self.side().map(gw_json::format::Faction::from);
        let steps = campaign.map_or(&[][..], |campaign| &campaign.steps);
        let steps = steps
            .iter()
            .filter(|step| step.side.is_none() || step.side == side);
        let steps: Vec<_> = steps.collect();
        let start = self.progress.start();
        let last = self.campaign_settings().last;
        let next = steps
            .iter()
            .map(|step| step.index)
            .find(|index| *index >= start);
        let row = |step: &gw_json::StepFile| StepRow {
            index: step.index,
            // Many classes have quests of their own at the same place of the story
            label: match step.profession {
                Some(class) => format!("{} ({})", step.label(), builds::profession_name(class)),
                None => step.label(),
            },
            is_done: self.progress.is_done(&step.path),
            is_next: Some(step.index) == next,
            is_last: Some(step.index) == last,
            part: None,
        };
        let mut rows: Vec<_> = steps.into_iter().map(row).collect();
        if let Some((end, name)) = self.bot().and_then(|bot| bot.first_part.as_ref()) {
            if let Some(first) = rows.first_mut() {
                first.part = Some(format!("Part 1: {name}"));
            }
            if let Some(next) = rows.iter_mut().find(|row| row.index > *end) {
                next.part = Some("Part 2: the rest".into());
            }
        }
        rows
    }

    /// The bot whose steps are shown: the one that plays on the selected client, otherwise the selected one.
    pub fn stepping(&self) -> Option<&BotFile> {
        let playing = self.client().and_then(|client| client.run.as_ref());
        match playing {
            Some(run) => self.bots().iter().find(|bot| bot.path == run.path),
            None => self.bot(),
        }
    }

    /// Its steps, with those done if it played last on the selected client. `None` for the campaign that is selected,
    /// which has [`Hub::steps`].
    pub fn walk(&self) -> Option<Walk> {
        let bot = self.stepping()?;
        let is_selected = self.bot().is_some_and(|selected| selected.path == bot.path);
        if bot.campaign.is_some() && is_selected {
            return None;
        }
        let client = self.client();
        let is_running = client.is_some_and(Client::is_running);
        let variant = self.variant_of(&bot.path);
        let played = client.and_then(|client| client.played.as_ref());
        let played = played.filter(|played| {
            is_running || (played.path == bot.path && played.variant.as_deref() == variant)
        });
        Some(match played {
            Some(played) => played.walk.clone(),
            None => Walk::new(self.plan_of(&bot.path, variant)),
        })
    }

    fn plan_of(&self, bot: &Path, variant: Option<&str>) -> Plan {
        let Some(bot) = self.bots().iter().find(|one| one.path == bot) else {
            return Plan::default();
        };
        let place = variant.and_then(|variant| bot.variants.iter().position(|one| one == variant));
        let plan = bot.plans.get(place.map_or(0, |place| place + 1));
        plan.cloned().unwrap_or_default()
    }

    /// How the selected campaign is played.
    fn campaign_settings(&self) -> CampaignSettings {
        let campaign = self.bot().and_then(|bot| bot.campaign.as_ref());
        let settings = campaign.and_then(|one| self.settings.campaigns.get(&one.name));
        settings.cloned().unwrap_or_default()
    }

    fn change_campaign(&mut self, change: impl FnOnce(&mut CampaignSettings)) {
        let campaign = self.bot().and_then(|bot| bot.campaign.as_ref());
        if let Some(name) = campaign.map(|campaign| campaign.name.clone()) {
            change(self.settings.campaigns.entry(name).or_default());
            self.save();
        }
    }

    /// The side whose steps are played in the selected campaign. `None` if it has none for one side.
    pub fn side(&self) -> Option<Side> {
        let campaign = self.bot().and_then(|bot| bot.campaign.as_ref())?;
        side_of(campaign, &self.campaign_settings())
    }

    /// From the next run on.
    pub fn choose_side(&mut self, side: Side) {
        self.change_campaign(|campaign| campaign.side = Some(side));
    }

    /// What becomes of a new character in the selected campaign. `None` if nothing is known about that.
    pub fn growing(&self) -> Option<Growing> {
        let campaign = self.bot().and_then(|bot| bot.campaign.as_ref())?;
        growing_of(campaign, &self.campaign_settings())
    }

    /// The name of the first part of the selected campaign. `None` if it is not divided.
    pub fn first_part(&self) -> Option<&str> {
        let (_, name) = self.bot()?.first_part.as_ref()?;
        Some(name)
    }

    /// The other campaigns that can come after the first part, and whether they do.
    pub fn other_campaigns(&self) -> Vec<StoryRow> {
        let Some(name) = self
            .bot()
            .and_then(|bot| Some(&bot.campaign.as_ref()?.name))
        else {
            return Vec::new();
        };
        let chosen = self.campaign_settings().stories;
        let character = self.client().and_then(|client| client.character.as_deref());
        let others = STORIES.iter().filter(|(other, _)| other != name);
        let row = |&(name, label): &(&str, &'static str)| {
            let campaign = self.campaign_named(name)?;
            let progress = character.map(|who| self.progress_file().read(who, name));
            Some(StoryRow {
                name: name.into(),
                label,
                is_chosen: chosen.contains(name),
                is_complete: progress
                    .and_then(|read| read.ok())
                    .is_some_and(|progress| campaign.is_complete(&progress)),
            })
        };
        others.filter_map(row).collect()
    }

    fn campaign_named(&self, name: &str) -> Option<&Campaign> {
        let mut all = self.bots().iter().filter_map(|bot| bot.campaign.as_ref());
        all.find(|campaign| campaign.name == name)
    }

    /// From the next run on.
    pub fn switch_story(&mut self, name: &str) {
        self.change_campaign(|campaign| {
            if !campaign.stories.remove(name) {
                campaign.stories.insert(name.to_owned());
            }
        });
    }

    /// The selected campaign goes on after its first part, and after the other ones that are chosen.
    pub fn wants_rest(&self) -> bool {
        !self.campaign_settings().only_first_part
    }

    /// From the next run on.
    pub fn switch_rest(&mut self) {
        self.change_campaign(|campaign| campaign.only_first_part ^= true);
    }

    /// From the next run on.
    pub fn change_growing(&mut self, change: impl FnOnce(&mut Growing)) {
        self.change_campaign(|campaign| change(&mut campaign.growing));
    }

    /// The campaign stops after this step. Chosen again, it does not.
    // BotsHub-GUI.au3: Stop after step
    pub fn switch_last_step(&mut self, step: u32) {
        self.change_campaign(|campaign| {
            campaign.last = (campaign.last != Some(step)).then_some(step);
        });
    }

    pub fn progress_problem(&self) -> Option<&str> {
        self.progress_problem.as_deref()
    }

    /// Not while the bot runs, which writes it too.
    // BotsHub-GUI.au3: Pause the bot before clearing the checkmarks
    pub fn can_change_progress(&self) -> bool {
        self.campaign().is_some() && self.client().is_some_and(|client| !client.is_running())
    }

    /// The campaign goes on with this step, at its beginning.
    pub fn go_on_with(&mut self, step: u32) {
        self.change_progress(|file, character, campaign| {
            file.resume_from(character, campaign, step)
        });
    }

    /// Clear was pressed once and has to be pressed again.
    pub fn asks_to_clear(&self) -> bool {
        self.asks_to_clear
    }

    /// Forgets what the character has done of the campaign, when it is called twice.
    // BotsHub-GUI.au3: Clear checkmarks, which asks too
    pub fn clear_checkmarks(&mut self) {
        if !self.asks_to_clear {
            self.asks_to_clear = self.can_change_progress();
            return;
        }
        self.change_progress(|file, character, campaign| file.clear(character, campaign));
    }

    fn change_progress(
        &mut self,
        change: impl FnOnce(&ProgressFile, &str, &str) -> std::io::Result<()>,
    ) {
        let Some((campaign, character)) = self.campaign().filter(|_| self.can_change_progress())
        else {
            return;
        };
        let changed = change(&self.progress_file(), character, &campaign.name);
        self.asks_to_clear = false;
        self.read_progress();
        if let Err(error) = changed {
            self.progress_problem = Some(format!("The progress could not be saved: {error}"));
        }
    }

    // Playing

    /// Why the selected bot cannot be started on the selected client. `None` if it can.
    pub fn why_not_start(&self) -> Option<&'static str> {
        let Some(client) = self.client() else {
            return Some("Choose a game client.");
        };
        if client.is_running() {
            return Some("A bot is running on this client.");
        }
        if self.is_recorded(client.id) || self.is_recording_play_of(client.id) {
            return Some("You are recording on this client.");
        }
        if client.is_closed {
            return Some("This game client was closed.");
        }
        let Some(bot) = self.bot() else {
            return Some("Choose a bot.");
        };
        match bot.state {
            BotState::Mistakes => return Some("The bot file has mistakes."),
            BotState::Python => {
                return Some("Python bots need the program gw-python next to this one.");
            }
            BotState::NotBuiltYet => return Some("The bot uses parts that are not built yet."),
            BotState::Planned => return Some("No bot plays this mission yet."),
            BotState::Ready => {}
        }
        if bot.campaign.is_some() && client.character.is_none() {
            return Some("A campaign needs a character in the game.");
        }
        None
    }

    /// Starts the selected bot on the selected client.
    pub fn start(&mut self) {
        if self.why_not_start().is_some() {
            return;
        }
        let Some(bot) = self.bot() else {
            return;
        };
        let (path, mut name) = (bot.path.clone(), bot.name.clone());
        if let Some(variant) = self.variant() {
            name = format!("{name} ({variant})");
        }
        let Some(client) = self.client else {
            return;
        };
        let next = Next {
            bot: name,
            path: path.clone(),
            variant: self.variant().map(str::to_owned),
            number: 1,
            is_taken_over: false,
            team: None,
        };
        self.play(client, next);

        let last = self.key_of(&path).map(PathBuf::from);
        if self.settings.last_bot != last {
            self.settings.last_bot = last;
            self.save();
        }
    }

    fn campaign_job(&self, id: ClientId, bot: &Path) -> Option<CampaignJob> {
        let bot = self.bots().iter().find(|one| one.path == bot)?;
        let client = self.clients.iter().find(|client| client.id == id)?;
        let campaign = bot.campaign.clone()?;
        let settings_of = |campaign: &Campaign| {
            let settings = self.settings.campaigns.get(&campaign.name);
            settings.cloned().unwrap_or_default()
        };
        let settings = settings_of(&campaign);
        let chosen = STORIES
            .iter()
            .filter(|(name, _)| *name != campaign.name && settings.stories.contains(*name));
        let stories = chosen.filter_map(|(name, _)| {
            let campaign = self.campaign_named(name)?.clone();
            let settings = settings_of(&campaign);
            Some(Story {
                side: side_of(&campaign, &settings).map(Into::into),
                classes: growing_of(&campaign, &settings).map(|it| Arc::new(it.into())),
                campaign,
            })
        });
        Some(CampaignJob {
            then: Then {
                stories: stories.collect(),
                rest: !settings.only_first_part,
            },
            side: side_of(&campaign, &settings).map(Into::into),
            classes: growing_of(&campaign, &settings).map(Into::into),
            campaign,
            last: settings.last,
            character: client.character.clone()?,
            progress: self.progress_file(),
        })
    }

    fn play(&mut self, id: ClientId, next: Next) {
        if self.is_recorded(id) || self.is_recording_play_of(id) {
            return;
        }
        let control = Control::new();
        if next.is_taken_over {
            control.take_over();
        }
        let campaign = self.campaign_job(id, &next.path);
        // Also for Repeat, whichever bot is selected then
        let options = self
            .settings
            .choices_for(self.key_of(&next.path).as_deref());
        let mut general = options.general;
        if next.number > 1 {
            // Only when the user starts a bot, so that a change by hand stays
            general.status = None;
        }
        let choices = Choices {
            general,
            variant: next.variant.clone(),
            followers: self.followers_of(id),
            own_team: self.wants_own_team(&next.path),
            ..options
        };
        let client = self.clients.iter().find(|client| client.id == id);
        let folder = self.parts.home.join(runlog::FOLDER);
        let mut bots = self.bots().iter();
        let has_to_record = bots.any(|bot| bot.path == next.path && bot.record);
        let job = Job {
            name: next.bot.clone(),
            character: client.and_then(|client| client.character.clone()),
            log_folder: self.settings.run_log.then_some(folder),
            recordings: (self.settings.record || has_to_record)
                .then(|| self.parts.home.join(gw_record::FOLDER)),
            client: id,
            clients: self.game(),
            game: self.settings.game,
            bot: next.path.clone(),
            campaign,
            team: next.team.clone(),
            player: self.parts.player.clone(),
            choices,
            conf: self.conf(),
            skills: self.parts.home.join(gw_json::skill_rules::FOLDER),
            home: self.parts.home.clone(),
            control: control.clone(),
            is_repeat: next.number > 1,
        };
        let plan = self.plan_of(&next.path, next.variant.as_deref());
        let uses_teams = self.uses_teams(&next.path, next.variant.as_deref());
        let Some(client) = self.client_mut(id) else {
            return;
        };
        let is_same = |played: &Played| played.path == next.path && played.variant == next.variant;
        client.played = Some(Played {
            walk: match client.played.take().filter(is_same) {
                Some(played) if next.number > 1 => played.walk.again(),
                _ => Walk::new(plan),
            },
            path: next.path.clone(),
            variant: next.variant.clone(),
        });
        client.run = Some(Run {
            bot: next.bot,
            path: next.path,
            variant: next.variant,
            number: next.number,
            is_last: false,
            control,
            began: false,
            waits: false,
            character: None,
            lost_character: false,
            leader: next.team.as_ref().and_then(TeamJob::leader),
            uses_teams,
            is_team_job: next.team.is_some(),
        });
        self.workers.play(job);
    }

    // Several clients in one party

    /// Whom the character of the selected client could follow now, with the names.
    pub fn leaders(&self) -> Vec<(ClientId, String)> {
        let is_free = |client: &&Client| {
            !client.is_running() && !client.is_closed && client.character.is_some()
        };
        let Some(selected) = self.client().filter(is_free) else {
            return Vec::new();
        };
        // One who leads others cannot follow
        if !self.followers_of(selected.id).is_empty() {
            return Vec::new();
        }
        let others = self.clients.iter().filter(|client| {
            let follows = client.run.as_ref().is_some_and(|run| run.leader.is_some());
            client.id != selected.id && !client.is_closed && !follows
        });
        others
            .filter_map(|client| Some((client.id, client.character.clone()?)))
            .collect()
    }

    /// The selected client follows this one until it is stopped.
    pub fn follow(&mut self, leader: ClientId) {
        let mut leaders = self.leaders().into_iter();
        if let Some((leader, name)) = leaders.find(|(id, _)| *id == leader) {
            self.play_team(TeamJob::Follow {
                leader,
                name,
                draws: !self.settings.hide_followers && self.draws() == Some(true),
            });
        }
    }

    /// The characters that follow this client now.
    fn followers_of(&self, leader: ClientId) -> Vec<String> {
        let follows = |client: &&Client| {
            let run = client.run.as_ref();
            client.active().is_some() && run.is_some_and(|run| run.leader == Some(leader))
        };
        let clients = self.clients.iter().filter(follows);
        clients
            .filter_map(|client| client.character.clone())
            .collect()
    }

    /// Those of the selected client.
    pub fn followers(&self) -> Vec<String> {
        self.client.map_or(Vec::new(), |id| self.followers_of(id))
    }

    /// A bot in JSON invites them by itself.
    pub fn can_invite(&self) -> bool {
        let is_free = |client: &Client| !client.is_running() && !client.is_closed;
        self.client().is_some_and(is_free) && !self.followers().is_empty()
    }

    pub fn invite(&mut self) {
        if self.can_invite() {
            self.play_team(TeamJob::Invite);
        }
    }

    fn play_team(&mut self, team: TeamJob) {
        let Some(client) = self.client else {
            return;
        };
        let next = Next {
            bot: team.label(),
            path: PathBuf::new(),
            variant: None,
            number: 1,
            is_taken_over: false,
            team: Some(team),
        };
        self.play(client, next);
    }

    pub fn hides_followers(&self) -> bool {
        self.settings.hide_followers
    }

    /// Counts for those who begin to follow from now on.
    pub fn switch_hide_followers(&mut self) {
        self.settings.hide_followers = !self.settings.hide_followers;
        self.save();
    }

    // Starting the game

    /// The programs that can be started.
    pub fn games(&self) -> &[PathBuf] {
        &self.settings.games
    }

    /// `Gw.exe` in a folder of its own: two clients cannot use the same one.
    pub fn add_game(&mut self, program: PathBuf) {
        let is_game = program
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("gw.exe"));
        self.start_problem = match is_game {
            true => None,
            false => Some(format!("{} is not Gw.exe.", program.display())),
        };
        if is_game && !self.settings.games.contains(&program) {
            self.settings.games.push(program);
            self.save();
        }
    }

    /// Only takes it out of the list. Its files stay.
    pub fn remove_game(&mut self, program: &Path) {
        self.settings.games.retain(|game| game != program);
        self.settings.logins.remove(program);
        self.save();
    }

    /// How the user logs in to this game.
    pub fn login(&self, program: &Path) -> LoginChoice {
        let login = self.settings.logins.get(program);
        login.copied().unwrap_or_default()
    }

    /// From the next start on.
    pub fn choose_login(&mut self, program: &Path, login: LoginChoice) {
        self.settings.logins.insert(program.to_owned(), login);
        self.save();
    }

    pub fn game_state(&self, program: &Path) -> GameState {
        if self.starts_game.as_deref() == Some(program) {
            GameState::Starting
        } else if self.started.iter().any(|(game, _)| game == program) {
            GameState::Open
        } else {
            GameState::Closed
        }
    }

    /// One after the other.
    pub fn can_start_game(&self, program: &Path) -> bool {
        self.starts_game.is_none() && self.game_state(program) == GameState::Closed
    }

    /// Starts the real game with this program. The user logs in there.
    pub fn start_game(&mut self, program: &Path) {
        if !self.can_start_game(program) {
            return;
        }
        self.start_problem = None;
        self.starts_game = Some(program.to_owned());
        let clients = Arc::clone(&self.parts.real);
        let login = self.login(program).into();
        self.workers.start_game(clients, program.to_owned(), login);
    }

    fn game_started(&mut self, program: PathBuf, result: Result<ClientId>) {
        self.starts_game = None;
        match result {
            Ok(id) => {
                self.started.push((program, id));
                // Its character shows up there. Does nothing while a bot runs in the simulated game
                self.choose_game(GameChoice::Real);
            }
            Err(error) => {
                let folder = program.parent().unwrap_or(&program);
                self.start_problem = Some(format!(
                    "The game in {} was not started: {error}",
                    folder.display()
                ));
            }
        }
    }

    pub fn start_problem(&self) -> Option<&str> {
        self.start_problem.as_deref()
    }

    /// Whether another run would follow the one on the selected client.
    pub fn can_end_after_run(&self) -> bool {
        self.settings.repeat && self.client().is_some_and(Client::can_stop)
    }

    /// No other run follows the one on the selected client. Pressed again, it does.
    // BotsHub-GUI.au3: Pause, which waits for the end of the run
    pub fn switch_last_run(&mut self) {
        if !self.can_end_after_run() {
            return;
        }
        let client = self.client.and_then(|id| self.client_mut(id));
        if let Some(run) = client.and_then(|client| client.run.as_mut()) {
            run.is_last = !run.is_last;
        }
    }

    /// Stops the bot on the selected client.
    pub fn stop(&self) {
        if let Some(control) = self.client().and_then(Client::active) {
            control.stop();
        }
    }

    /// The user plays on the selected client.
    // BotsHub-GUI.au3: GuiTakeOverHandler
    pub fn take_over(&self) {
        if let Some(control) = self.client().and_then(Client::active) {
            control.take_over();
        }
    }

    /// The bot goes on.
    pub fn release(&self) {
        if let Some(control) = self.client().and_then(Client::active) {
            control.release();
        }
    }

    pub fn is_anything_running(&self) -> bool {
        let is_recording = self.is_recording() || self.is_recording_play();
        is_recording || self.clients.iter().any(Client::is_running)
    }

    /// Whether the window should wait before it closes: a bot is running, a recording is not saved, or a client does not draw its game yet.
    pub fn is_busy(&self) -> bool {
        self.is_anything_running()
            || self.has_unsaved_recording()
            || self.clients.iter().any(Client::needs_drawing)
    }

    /// Before the window closes.
    pub fn stop_all(&mut self) {
        self.show_all();
        self.close_recording();
        self.stop_recording_play();
        for control in self.clients.iter().filter_map(Client::active) {
            control.stop();
        }
    }
}
