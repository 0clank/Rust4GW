//! Everything that may take long runs here, on threads of its own: bots, looking for clients, reading bot files. The results
//! come back as messages.

use std::any::Any;
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use async_channel::Sender;
use gw_core::{
    ClientId, ClientInfo, Clients, Control, Error, Event, Level, MapId, Result, Session,
};
use gw_json::{Choices, Mistake, read_file};
use gw_python::{Played, Said, Start};

use crate::bots::{self, Found};
use crate::player::Player;
use crate::settings::GameChoice;

/// One way to the game clients, used by several workers at once.
pub type SharedClients = Arc<dyn Clients + Sync>;

#[derive(Debug)]
pub enum Message {
    Clients {
        game: GameChoice,
        found: Result<Vec<ClientInfo>>,
    },
    Bots(Found),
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
    },
}

/// One run of a bot on a client.
pub struct Job {
    pub client: ClientId,
    pub clients: SharedClients,
    /// The one that `clients` belongs to.
    pub game: GameChoice,
    pub bot: PathBuf,
    pub player: Player,
    /// Without the files of the user, which are read when the run begins.
    pub choices: Choices,
    /// The folder with these files.
    pub conf: PathBuf,
    pub control: Control,
    /// It follows another run.
    pub is_repeat: bool,
}

#[derive(Clone)]
pub struct Workers {
    pub messages: Sender<Message>,
}

impl Workers {
    pub fn look_for_clients(&self, game: GameChoice, clients: SharedClients) {
        self.work("clients", move || {
            let found = catch_unwind(AssertUnwindSafe(|| clients.list()))
                .unwrap_or_else(|panic| Err(crashed(&*panic)));
            Message::Clients { game, found }
        });
    }

    pub fn read_bots(&self, folder: PathBuf) {
        self.work("bots", move || {
            let look = || bots::find(&folder, SystemTime::now());
            Message::Bots(catch_unwind(look).unwrap_or_else(|panic| Found {
                bots: Vec::new(),
                problems: vec![crashed(&*panic).to_string()],
            }))
        });
    }

    /// Fails only if there can be no more threads.
    fn work(&self, name: &str, work: impl FnOnce() -> Message + Send + 'static) {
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
        let name = format!("bot on client {}", client.0);
        let started = thread::Builder::new().name(name).spawn(move || {
            // `None` until the bot has begun
            let time = Cell::new(None);
            let result = catch_unwind(AssertUnwindSafe(|| play(&job, &time, &say)));
            let can_repeat = time.get().is_some()
                && result.as_ref().is_ok_and(|result| {
                    // BotsHub.au3: BotHubLoop goes on after a failed run too, but pauses when the user has to do something
                    !matches!(
                        result,
                        Err(Error::Stopped | Error::GameClosed | Error::Refused(_))
                    )
                });
            let result = result.unwrap_or_else(|panic| Err(crashed(&*panic)));
            let news = News::Ended { result, can_repeat };
            say(time.get().unwrap_or_default(), news);
        });
        if let Err(error) = started {
            let error = Error::Failed(format!("there is no thread for the bot: {error}"));
            let news = News::Ended {
                result: Err(error),
                can_repeat: false,
            };
            say_failed(Duration::ZERO, news);
        }
    }
}

/// Between two runs.
// BotsHub.au3: BotHubLoop
const REST: Duration = Duration::from_secs(1);

fn play(job: &Job, time: &Cell<Option<Duration>>, say: &dyn Fn(Duration, News)) -> Result<()> {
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
    let file = read_file(&job.bot, now).map_err(refuse)?;
    if gw_python::script(&file).is_some() {
        return play_script(job, time, say);
    }
    let mut choices = job.choices.clone();
    for text in choices.read_files(&job.conf) {
        let level = Level::Warning;
        let event = Event::Message { level, text };
        say(Duration::ZERO, News::Reported(event));
    }
    let bot = (job.player.make)(&file, choices).map_err(refuse)?;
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
        |event| say(tick(), News::Reported(event)),
    );
    if job.is_repeat {
        session.sleep(REST)?;
        began.set(game.now());
    }
    say(tick(), News::Began);
    let result = bot.run(&session);
    tick();
    result
}

/// A run of a Python bot. Its program opens the client itself.
fn play_script(
    job: &Job,
    time: &Cell<Option<Duration>>,
    say: &dyn Fn(Duration, News),
) -> Result<()> {
    let Some(program) = &job.player.python else {
        return Err(Error::Failed("the program gw-python is not there".into()));
    };
    let rest = Instant::now();
    while job.is_repeat && rest.elapsed() < REST {
        if job.control.is_stopped() {
            return Err(Error::Stopped);
        }
        thread::sleep(Duration::from_millis(50));
    }
    let game = match job.game {
        GameChoice::Real => Played::Real,
        GameChoice::Simulated => Played::Simulated,
    };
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

fn crashed(panic: &(dyn Any + Send)) -> Error {
    let text = panic.downcast_ref::<&str>().copied();
    let text = text.or_else(|| panic.downcast_ref::<String>().map(String::as_str));
    Error::Failed(format!("crashed: {}", text.unwrap_or("no reason given")))
}
