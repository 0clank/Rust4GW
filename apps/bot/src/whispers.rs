//! Lets the button of a client in the taskbar blink when somebody whispers to its character while a bot runs.
//!
//! The bot puts a counter into the game, see `GeneralOptions`. Only its number is read here: neither what a whisper says nor
//! who sent it is known to this program.
// GWA2_Assembly_Chatlog.au3: EnableWhisperFlash

use std::collections::HashMap;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use gw_core::{ClientId, Error, Game, Result};

use crate::worker::SharedClients;

const EVERY: Duration = Duration::from_secs(2);

/// How many whispers of each client the user was told of. Kept from run to run, so that none between two runs is missed.
pub type Seen = Arc<Mutex<HashMap<ClientId, u32>>>;

/// Looks for whispers on a thread of its own, for as long as a run takes.
pub struct Watcher {
    over: mpsc::Sender<()>,
    thread: JoinHandle<Result<()>>,
}

struct Watch {
    clients: SharedClients,
    client: ClientId,
    game: Box<dyn Game>,
    seen: Seen,
}

impl Watcher {
    /// Whispers from before the first run do not count.
    pub fn start(
        clients: &SharedClients,
        client: ClientId,
        seen: &Seen,
        is_repeat: bool,
    ) -> Result<Self> {
        let watch = Watch {
            clients: Arc::clone(clients),
            client,
            game: clients.open(client)?,
            seen: Arc::clone(seen),
        };
        if !is_repeat {
            watch.remember(watch.count().unwrap_or(0));
        }
        let (over, told) = mpsc::channel();
        let look = move || {
            // The next look may work again, so only the last problem counts
            let mut result = Ok(());
            while told.recv_timeout(EVERY) == Err(RecvTimeoutError::Timeout) {
                result = watch.look();
            }
            // Those since the last look
            watch.look().and(result)
        };
        let thread = thread::Builder::new().name("whispers".into()).spawn(look);
        let thread =
            thread.map_err(|error| Error::Failed(format!("there is no thread: {error}")))?;
        Ok(Self { over, thread })
    }

    /// The run is over. Gives what was wrong with the taskbar.
    pub fn end(self) -> Result<()> {
        let _ = self.over.send(());
        let crashed = |_| Err(Error::Failed("crashed".into()));
        self.thread.join().unwrap_or_else(crashed)
    }
}

impl Watch {
    /// `None` if it cannot be read. The bot has said why, if the counter could not be put into the game.
    fn count(&self) -> Option<u32> {
        // Nobody counts until the bot has begun
        Some(self.game.whispers().ok()?.unwrap_or(0))
    }

    /// Gives the number before.
    fn remember(&self, count: u32) -> u32 {
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        seen.insert(self.client, count).unwrap_or(0)
    }

    fn look(&self) -> Result<()> {
        match self.count() {
            Some(count) if count > self.remember(count) => self.clients.flash(self.client),
            _ => Ok(()),
        }
    }
}
