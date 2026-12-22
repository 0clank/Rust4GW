//! Everything that may take long runs here, on threads of its own: bots, looking for clients, reading bot files. The results
//! come back as messages.

use std::any::Any;
use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_channel::Sender;
use gw_core::{ClientId, ClientInfo, Clients, Control, Error, Event, Level, Result, Session};
use gw_json::{Mistake, read_file};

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
    Ended(Result<()>),
}

/// One run of a bot on a client.
pub struct Job {
    pub client: ClientId,
    pub clients: SharedClients,
    pub bot: PathBuf,
    pub player: Player,
    pub control: Control,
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

    /// [`News::Ended`] comes in any case, also when the bot crashes.
    pub fn play(&self, job: Job) {
        let client = job.client;
        let messages = self.messages.clone();
        let say = move |at, news| {
            let _ = messages.send_blocking(Message::Run { client, at, news });
        };
        let say_failed = say.clone();
        let name = format!("bot on client {}", client.0);
        let started = thread::Builder::new().name(name).spawn(move || {
            let time = Cell::new(Duration::ZERO);
            let result = catch_unwind(AssertUnwindSafe(|| play(&job, &time, &say)));
            let result = result.unwrap_or_else(|panic| Err(crashed(&*panic)));
            say(time.get(), News::Ended(result));
        });
        if let Err(error) = started {
            let error = Error::Failed(format!("there is no thread for the bot: {error}"));
            say_failed(Duration::ZERO, News::Ended(Err(error)));
        }
    }
}

fn play(job: &Job, time: &Cell<Duration>, say: &dyn Fn(Duration, News)) -> Result<()> {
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
    let missing = file.not_built_yet();
    if !missing.is_empty() {
        return Err(refuse(missing));
    }
    let bot = (job.player.make)(&file)?;
    let game = job.clients.open(job.client)?;
    if job.control.is_stopped() {
        return Err(Error::Stopped);
    }

    let began = game.now();
    let tick = || {
        time.set(game.now().saturating_sub(began));
        time.get()
    };
    say(Duration::ZERO, News::Began);
    let seed = now.duration_since(UNIX_EPOCH).unwrap_or_default();
    let session = Session::new(
        &*game,
        job.control.clone(),
        seed.as_nanos() as u64,
        |event| say(tick(), News::Reported(event)),
    );
    let result = bot.run(&session);
    tick();
    result
}

fn crashed(panic: &(dyn Any + Send)) -> Error {
    let text = panic.downcast_ref::<&str>().copied();
    let text = text.or_else(|| panic.downcast_ref::<String>().map(String::as_str));
    Error::Failed(format!("crashed: {}", text.unwrap_or("no reason given")))
}
