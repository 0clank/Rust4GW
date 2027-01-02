//! Everything that may take long runs here, on threads of its own: bots, looking for clients, reading bot files. The results
//! come back as messages.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use async_channel::Sender;
use gw_core::{
    Bot, ClientId, ClientInfo, Clients, Command, Control, Error, Event, Level, Login, MapId,
    Position, Result, Session, SkillId,
};
use gw_json::classes::Classes;
use gw_json::format::Faction;
use gw_json::setup::{LOOT_FOLDER, TEAMS_FILE};
use gw_json::teams::Teams;
use gw_json::{
    Campaign, CampaignBot, CampaignChoices, Choices, Mistake, ProgressFile, ScriptPlayer, Then,
    dry_run, read_file,
};
use gw_python::{Played, Said, Start};
use gw_record::world;

use crate::bots::{self, Found};
use crate::by_hand::ByHand;
use crate::hub::RecordingNews;
use crate::import::{Imported, read_party};
use crate::landscape::Landscape;
use crate::lookout::{self, Lookout, MapNews, Pictures};
use crate::player::Player;
use crate::recording::Recording;
use crate::runlog::RunLog;
use crate::settings::GameChoice;
use crate::stats::{Counter, Gains};
use crate::together::{ShowAgain, TeamBot, TeamJob};
use crate::whispers::{Seen, Watcher};
use crate::wiki::{self, Fetch, Loaded};

/// One way to the game clients, used by several workers at once.
pub type SharedClients = Arc<dyn Clients + Sync>;

#[derive(Debug)]
pub enum Message {
    Clients {
        game: GameChoice,
        found: Result<Vec<ClientInfo>>,
    },
    Bots(Box<Found>),
    /// What would happen to the items of this client: a line for each.
    Items {
        client: ClientId,
        lines: Result<Vec<String>>,
    },
    /// The party of this client, to become a team of the user.
    Party {
        client: ClientId,
        read: Result<Imported>,
    },
    /// A game was started by the user, or could not be.
    Started {
        program: PathBuf,
        result: Result<ClientId>,
    },
    /// A command for which no bot is needed was handed over, or could not be.
    Sent {
        client: ClientId,
        command: Command,
        result: Result<()>,
    },
    /// For the map of this client.
    Map {
        client: ClientId,
        news: MapNews,
    },
    /// The ground on which this bot plays, for its route.
    Drawn {
        bot: PathBuf,
        ground: Option<Arc<Landscape>>,
    },
    /// Something about the recording of what the user plays.
    ByHand(ByHand),
    /// Something about the recordings of runs.
    Recordings(RecordingNews),
    /// Something about a skill.
    Skill(Loaded),
    /// All of one request are done, loaded or not.
    SkillsEnded,
    Run {
        client: ClientId,
        /// Time since the bot began.
        at: Duration,
        news: News,
    },
}

/// Something new about a run.
#[derive(Debug)]
pub enum News {
    /// The client is open, and the bot begins.
    Began,
    Reported(Event),
    /// Always the last one, whatever happened.
    Ended {
        result: Result<()>,
        /// False if the next run would only end in the same way at once.
        can_repeat: bool,
        /// What the run has brought. `None` if it could not be read.
        gains: Option<Gains>,
    },
}

/// One run of a bot on a client.
pub struct Job {
    pub client: ClientId,
    pub clients: SharedClients,
    /// The one that `clients` belongs to.
    pub game: GameChoice,
    pub bot: PathBuf,
    /// Its name, for the log.
    pub name: String,
    /// The character that plays, if one is in the game.
    pub character: Option<String>,
    /// The folder for the file of this run, if the user wants one.
    pub log_folder: Option<PathBuf>,
    /// The folder for its recording, if the user wants one.
    pub recordings: Option<PathBuf>,
    /// Instead of the file.
    pub campaign: Option<CampaignJob>,
    /// Instead of any bot.
    pub team: Option<TeamJob>,
    pub player: Player,
    /// Without the files of the user, which are read when the run begins.
    pub choices: Choices,
    /// The folder with these files.
    pub conf: PathBuf,
    /// The folder with the rules for skills.
    pub skills: PathBuf,
    /// The folder of the program, for what is known about the maps.
    pub home: PathBuf,
    pub control: Control,
    /// It follows another run.
    pub is_repeat: bool,
}

/// A campaign, and who plays it.
pub struct CampaignJob {
    pub campaign: Campaign,
    pub character: String,
    pub side: Option<Faction>,
    /// What becomes of a new character. `None` if the campaign does nothing about it.
    pub classes: Option<Classes>,
    /// Stop after this step.
    pub last: Option<u32>,
    /// What comes after the first part.
    pub then: Then,
    pub progress: ProgressFile,
}

#[derive(Clone)]
pub struct Workers {
    pub messages: Sender<Message>,
    pub whispers: Seen,
    pub pictures: Pictures,
}

impl Workers {
    pub fn look_for_clients(&self, game: GameChoice, clients: SharedClients) {
        self.work("clients", move || {
            let found = catch_unwind(AssertUnwindSafe(|| clients.list()))
                .unwrap_or_else(|panic| Err(crashed(&*panic)));
            Message::Clients { game, found }
        });
    }

    /// Starts another client with this program. Takes a few seconds.
    pub fn start_game(&self, clients: SharedClients, program: PathBuf, login: Login) {
        self.work("start", move || {
            let result = catch_unwind(AssertUnwindSafe(|| clients.start(&program, login)))
                .unwrap_or_else(|panic| Err(crashed(&*panic)));
            Message::Started { program, result }
        });
    }

    pub fn read_bots(&self, folders: Vec<PathBuf>, conf: PathBuf) {
        self.work("bots", move || {
            let look = move || {
                let mut found = bots::find_in(folders, SystemTime::now());
                match Teams::load(&conf.join(TEAMS_FILE)) {
                    Ok(teams) => found.teams = teams,
                    Err(error) => {
                        found.problems.push(error.to_string());
                        found.teams_problem = Some(error.to_string());
                    }
                }
                found.loot_files = bots::loot_files(&conf.join(LOOT_FOLDER));
                found
            };
            Message::Bots(Box::new(catch_unwind(look).unwrap_or_else(|panic| Found {
                problems: vec![crashed(&*panic).to_string()],
                teams_problem: Some(crashed(&*panic).to_string()),
                ..Found::default()
            })))
        });
    }

    /// Finds out what would happen to the items in the bags. Sends nothing to the game.
    pub fn show_items(
        &self,
        client: ClientId,
        clients: SharedClients,
        mut choices: Choices,
        conf: PathBuf,
    ) {
        self.work("items", move || {
            let mut look = || {
                let mut lines = choices.read_files(&conf);
                let game = clients.open(client)?;
                let session = Session::new(&*game, Control::new(), 0, |_| {});
                lines.extend(dry_run(&session, &choices)?);
                Ok(lines)
            };
            let lines = catch_unwind(AssertUnwindSafe(&mut look))
                .unwrap_or_else(|panic| Err(crashed(&*panic)));
            Message::Items { client, lines }
        });
    }

    /// Reads the player and as many heroes as there are places. Sends nothing to the game.
    pub fn import_party(&self, client: ClientId, clients: SharedClients, places: usize) {
        self.work("party", move || {
            let look = || {
                let game = clients.open(client)?;
                let session = Session::new(&*game, Control::new(), 0, |_| {});
                read_party(&session, places)
            };
            let read =
                catch_unwind(AssertUnwindSafe(look)).unwrap_or_else(|panic| Err(crashed(&*panic)));
            Message::Party { client, read }
        });
    }

    /// Draws the ground on which these places are.
    pub fn draw(&self, bot: PathBuf, home: PathBuf, map: MapId, places: Vec<Position>) {
        self.work("ground", move || {
            let known = |is_outpost| Landscape::known(&home, map, is_outpost, &places);
            let draw = || known(false).or_else(|| known(true));
            let ground = catch_unwind(AssertUnwindSafe(draw)).ok().flatten();
            Message::Drawn {
                bot,
                ground: ground.map(Arc::new),
            }
        });
    }

    /// Sends one command, without any bot.
    pub fn send(&self, client: ClientId, clients: SharedClients, command: Command) {
        self.work("command", move || {
            let send = || clients.open(client)?.send(&command);
            let result =
                catch_unwind(AssertUnwindSafe(send)).unwrap_or_else(|panic| Err(crashed(&*panic)));
            Message::Sent {
                client,
                command,
                result,
            }
        });
    }

    /// Loads pictures and descriptions of skills into this folder.
    pub fn load_skills(&self, ids: Vec<SkillId>, data: PathBuf, fetch: Arc<Fetch>) {
        let messages = self.messages.clone();
        self.work("skills", move || {
            let say = |loaded| {
                let _ = messages.send_blocking(Message::Skill(loaded));
            };
            let load = || wiki::load(&ids, &data, &*fetch, &say);
            if let Err(panic) = catch_unwind(AssertUnwindSafe(load)) {
                eprintln!("Loading skills: {}", crashed(&*panic));
            }
            Message::SkillsEnded
        });
    }

    /// Fails only if there can be no more threads.
    pub fn work(&self, name: &str, work: impl FnOnce() -> Message + Send + 'static) {
        let messages = self.messages.clone();
        let started = thread::Builder::new().name(name.into()).spawn(move || {
            // Nobody listens any more: the window is closed
            let _ = messages.send_blocking(work());
        });
        if let Err(error) = started {
            eprintln!("No thread for {name}: {error}");
        }
    }

    /// Plays one run. [`News::Ended`] comes in any case, also when the bot crashes.
    pub fn play(&self, job: Job) {
        let client = job.client;
        let messages = self.messages.clone();
        let say = move |at, news| {
            let _ = messages.send_blocking(Message::Run { client, at, news });
        };
        let say_failed = say.clone();
        let seen = self.whispers.clone();
        let pictures = self.pictures.clone();
        let to_map = self.messages.clone();
        let name = format!("bot on client {}", client.0);
        let started = thread::Builder::new().name(name).spawn(move || {
            // `None` until the bot has begun
            let time = Cell::new(None);
            let log = RefCell::new(start_log(&job, &say));
            let recording = start_recording(&job, &say);
            let watcher = start_watcher(&job, &seen, &say);
            let lookout = Lookout::new(job.home.clone(), pictures);
            let shown = move |news| {
                let _ = to_map.send_blocking(Message::Map { client, news });
            };
            let map = lookout::watch(job.clients.clone(), client, lookout, shown);
            let counter = RefCell::new(None);
            let hears = |at, news| {
                if let (Some(recording), News::Reported(event)) = (&recording, &news) {
                    recording.hears(event);
                }
                if let Some(log) = &mut *log.borrow_mut() {
                    log.hears(&news);
                }
                match (&news, &mut *counter.borrow_mut()) {
                    (News::Began, counter) => {
                        *counter = Counter::begin(&job.clients, job.client);
                    }
                    (News::Reported(event), Some(counter)) => counter.hears(event),
                    _ => {}
                }
                say(at, news);
            };
            let result = catch_unwind(AssertUnwindSafe(|| play(&job, &time, &log, &hears)));
            drop(map);
            let can_repeat = time.get().is_some()
                && job.team.is_none()
                // RecordedBots.au3: CampaignFarm. It would begin again with the first step
                && (job.campaign.is_none() || !matches!(result, Ok(Ok(()))))
                && result.as_ref().is_ok_and(|result| {
                    // BotsHub.au3: BotHubLoop goes on after a failed run too, but pauses when the user has to do something
                    !matches!(
                        result,
                        Err(Error::Stopped | Error::GameClosed | Error::Refused(_))
                    )
                });
            let result = result.unwrap_or_else(|panic| Err(crashed(&*panic)));
            let at = time.get().unwrap_or_default();
            if let Some(Err(error)) = watcher.map(Watcher::end) {
                say(
                    at,
                    warning(format!("The taskbar cannot show whispers: {error}")),
                );
            }
            if let Some(recording) = recording
                && let Err(error) = recording.end(&result)
            {
                say(
                    at,
                    warning(format!("The recording is not complete: {error}")),
                );
            }
            let counter = counter.take().filter(|_| result != Err(Error::GameClosed));
            let gains = counter.and_then(|counter: Counter| {
                catch_unwind(AssertUnwindSafe(|| counter.end(&job.control))).ok()?
            });
            let news = News::Ended {
                result,
                can_repeat,
                gains,
            };
            if let Some(log) = &mut *log.borrow_mut() {
                log.hears(&news);
            }
            say(at, news);
        });
        if let Err(error) = started {
            let error = Error::Failed(format!("there is no thread for the bot: {error}"));
            let news = News::Ended {
                result: Err(error),
                can_repeat: false,
                gains: None,
            };
            say_failed(Duration::ZERO, news);
        }
    }
}

/// Without a file the run is played all the same.
fn start_log(job: &Job, say: &dyn Fn(Duration, News)) -> Option<RunLog> {
    let folder = job.log_folder.as_ref()?;
    let format = |format| jiff::Zoned::now().strftime(format).to_string();
    let (day, name) = (format("%Y-%m-%d_%H-%M-%S"), job.character.as_deref());
    let clock = || jiff::Zoned::now().strftime("%H:%M:%S%.3f").to_string();
    let log = RunLog::start(folder, &job.name, name, &day, clock);
    let (level, text) = match &log {
        Ok(log) => (
            Level::Info,
            format!("The run is written to {}", log.path().display()),
        ),
        Err(error) => (
            Level::Warning,
            format!("The run cannot be written to a file: {error}"),
        ),
    };
    say(
        Duration::ZERO,
        News::Reported(Event::Message { level, text }),
    );
    log.ok()
}

/// Without a recording the run is played all the same.
fn start_recording(job: &Job, say: &dyn Fn(Duration, News)) -> Option<Recording> {
    let folder = job.recordings.as_ref()?;
    let is_bad = |letter: char| letter.is_control() || "\\/:*?\"<>|".contains(letter);
    let day = jiff::Zoned::now().strftime("%Y-%m-%d_%H-%M-%S%.3f");
    let name = format!(
        "{day}_{}_{}.jsonl",
        job.name.replace(is_bad, ""),
        job.client.0
    );
    let file = job.bot.to_string_lossy();
    let start = || {
        let game = job.clients.open(job.client)?;
        // The recorder asks for them too, but the user has to know before a long run
        if let Err(error) = game.send(&Command::WatchFights) {
            let text = format!("This recording will have no hits: {error}");
            say(Duration::ZERO, warning(text));
        }
        let bot = Some((job.name.as_str(), &*file));
        let path = folder.join(name);
        let ground = home_of(&path).map(|home| home.join(gw_record::GROUND_FOLDER));
        let character = job.character.as_deref();
        Recording::start(game, path, bot, character, ground)
    };
    let result = catch_unwind(AssertUnwindSafe(start));
    match result.unwrap_or_else(|panic| Err(crashed(&*panic))) {
        Ok(recording) => {
            let event = Event::Message {
                level: Level::Info,
                text: format!("The run is recorded to {}", recording.path().display()),
            };
            say(Duration::ZERO, News::Reported(event));
            Some(recording)
        }
        Err(error) => {
            let text = format!("The run cannot be recorded: {error}");
            say(Duration::ZERO, warning(text));
            None
        }
    }
}

/// The folder of the program. The recordings are in two folders below it.
fn home_of(recording: &Path) -> Option<&Path> {
    recording
        .ancestors()
        .nth(1 + Path::new(gw_record::FOLDER).iter().count())
}

/// Without it the run is played all the same.
fn start_watcher(job: &Job, seen: &Seen, say: &dyn Fn(Duration, News)) -> Option<Watcher> {
    if !job.choices.general.flash_whispers || job.team.is_some() {
        return None;
    }
    let start = || Watcher::start(&job.clients, job.client, seen, job.is_repeat);
    let result = catch_unwind(AssertUnwindSafe(start));
    match result.unwrap_or_else(|panic| Err(crashed(&*panic))) {
        Ok(watcher) => Some(watcher),
        Err(error) => {
            let text = format!("The taskbar cannot show whispers: {error}");
            say(Duration::ZERO, warning(text));
            None
        }
    }
}

fn warning(text: String) -> News {
    let level = Level::Warning;
    News::Reported(Event::Message { level, text })
}

/// Between two runs.
// BotsHub.au3: BotHubLoop
const REST: Duration = Duration::from_secs(1);

fn play(
    job: &Job,
    time: &Cell<Option<Duration>>,
    log: &RefCell<Option<RunLog>>,
    say: &dyn Fn(Duration, News),
) -> Result<()> {
    let refuse = |reasons: Vec<Mistake>| {
        for reason in reasons {
            let event = Event::Message {
                level: Level::Error,
                text: reason.to_string(),
            };
            say(Duration::ZERO, News::Reported(event));
        }
        Error::Failed("the bot file cannot be played".into())
    };
    // Again, because it can have changed since the list was made. And towns change with the festivals
    let now = SystemTime::now();
    let file = match job.campaign.is_some() || job.team.is_some() {
        true => None,
        false => Some(read_file(&job.bot, now).map_err(refuse)?),
    };
    if file.as_ref().and_then(gw_python::script).is_some() {
        return play_script(job, time, say);
    }
    let mut choices = job.choices.clone();
    let mut problems = choices.read_files(&job.conf);
    problems.extend(choices.read_skill_rules(&job.skills));
    match world::places_of_foes(&job.home) {
        Ok(places) => choices.known_foes = Arc::new(places),
        Err(error) => problems.push(format!("The places of foes cannot be read: {error}")),
    }
    choices.scripts = script_player(job);
    for text in problems {
        let level = Level::Warning;
        let event = Event::Message { level, text };
        say(Duration::ZERO, News::Reported(event));
    }
    let bot = match (&job.team, &job.campaign, &file) {
        (Some(team), _, _) => Box::new(TeamBot {
            job: team.clone(),
            clients: Arc::clone(&job.clients),
            choices,
        }),
        (None, Some(played), _) => {
            choices.classes = played.classes.clone().map(Arc::new);
            let choices = CampaignChoices {
                user: choices,
                character: played.character.clone(),
                side: played.side,
                last: played.last,
                then: played.then.clone(),
                progress: played.progress.clone(),
                local_time,
            };
            let bot = CampaignBot::new(played.campaign.clone(), choices, now);
            Box::new(bot.map_err(refuse)?) as Box<dyn Bot>
        }
        (None, None, Some(file)) => (job.player.make)(file, choices).map_err(refuse)?,
        (None, None, None) => return Err(Error::Failed("there is nothing to play".into())),
    };
    let game = job.clients.open(job.client)?;
    if job.control.is_stopped() {
        return Err(Error::Stopped);
    }
    // BotsHub.au3: RunFarmLoop. The login and character screens have the map 0
    if game.map().is_ok_and(|map| map.id == MapId(0)) {
        return Err(Error::Failed("no character is in the game".into()));
    }

    let began = Cell::new(game.now());
    let tick = || {
        let passed = game.now().saturating_sub(began.get());
        time.set(Some(passed));
        passed
    };
    let seed = now.duration_since(UNIX_EPOCH).unwrap_or_default();
    let session = Session::new(
        &*game,
        job.control.clone(),
        seed.as_nanos() as u64,
        |event| {
            if let Some(log) = &mut *log.borrow_mut() {
                if let Ok(map) = game.map() {
                    log.is_on(map);
                }
                if matches!(event, Event::DialogSent(_)) {
                    // Only there if something has begun to watch the dialogs
                    log.sees(game.dialog().ok().flatten());
                }
            }
            say(tick(), News::Reported(event));
        },
    );
    if job.is_repeat {
        session.sleep(REST)?;
        began.set(game.now());
    }
    say(tick(), News::Began);
    let warn = |text| {
        let level = Level::Warning;
        say(tick(), News::Reported(Event::Message { level, text }));
    };
    let hides = job.team.as_ref().is_some_and(TeamJob::hides_the_game);
    let show_again = hides.then(|| ShowAgain {
        game: &*game,
        warn: &warn,
    });
    let result = bot.run(&session);
    drop(show_again);
    tick();
    result
}

// RecordedBots.au3: CampaignPlay
fn local_time() -> String {
    jiff::Zoned::now().strftime("%Y-%m-%d %H:%M").to_string()
}

/// For a bot that plays others: the Python bot plays in the same client while that one waits for it. In the simulated game it plays in
/// another one, which the other bot does not see.
fn script_player(job: &Job) -> Option<ScriptPlayer> {
    let program = job.player.python.clone()?;
    let game = played(job.game);
    let (client, conf, control) = (job.client, job.conf.clone(), job.control.clone());
    Some(ScriptPlayer::new(move |bot, choices, session| {
        if !choices.followers.is_empty() {
            session.warn(NO_FOLLOWERS);
        }
        let start = Start::new(bot.to_owned(), game, client, conf.clone(), choices);
        program.play(&start, &control, |said| {
            if let Some(event) = said.event() {
                session.report(event);
            }
        })
    }))
}

fn played(game: GameChoice) -> Played {
    match game {
        GameChoice::Real => Played::Real,
        GameChoice::Simulated => Played::Simulated,
    }
}

const NO_FOLLOWERS: &str =
    "Python bots do not invite your followers. Invite them first, by hand or with the button";

/// A run of a Python bot. Its program opens the client itself.
fn play_script(
    job: &Job,
    time: &Cell<Option<Duration>>,
    say: &dyn Fn(Duration, News),
) -> Result<()> {
    let Some(program) = &job.player.python else {
        return Err(Error::Failed("the program gw-python is not there".into()));
    };
    if !job.choices.followers.is_empty() {
        let level = Level::Warning;
        let text = NO_FOLLOWERS.into();
        say(
            Duration::ZERO,
            News::Reported(Event::Message { level, text }),
        );
    }
    let rest = Instant::now();
    while job.is_repeat && rest.elapsed() < REST {
        if job.control.is_stopped() {
            return Err(Error::Stopped);
        }
        thread::sleep(Duration::from_millis(50));
    }
    let game = played(job.game);
    let start = Start::new(
        job.bot.clone(),
        game,
        job.client,
        job.conf.clone(),
        &job.choices,
    );
    let mut began: Option<Instant> = None;
    program.play(&start, &job.control, |said| {
        if said == Said::Began {
            began = Some(Instant::now());
        }
        time.set(began.map(|began| began.elapsed()));
        let at = time.get().unwrap_or_default();
        match said.event() {
            Some(event) => say(at, News::Reported(event)),
            // The end is the result
            None => say(at, News::Began),
        }
    })
}

pub fn crashed(panic: &(dyn Any + Send)) -> Error {
    let text = panic.downcast_ref::<&str>().copied();
    let text = text.or_else(|| panic.downcast_ref::<String>().map(String::as_str));
    Error::Failed(format!("crashed: {}", text.unwrap_or("no reason given")))
}
