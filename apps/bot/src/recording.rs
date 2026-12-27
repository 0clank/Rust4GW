//! Records a run while a bot plays, on a thread of its own with its own way to the game. So it works for scripts too, and the
//! bot does not wait for it.

use std::fs::File;
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gw_core::{Error, Event, Game, Result};
use gw_record::{EVERY, Recorder};

enum Told {
    Event(Event),
    End(Result<()>),
}

pub struct Recording {
    path: PathBuf,
    tell: Sender<Told>,
    /// Ends with what went wrong with the recording itself.
    thread: JoinHandle<Result<()>>,
}

impl Recording {
    /// `bot` is its name and its file, or `None` if the user plays. The ground of maps goes to the folder `ground`.
    pub fn start(
        game: Box<dyn Game>,
        path: PathBuf,
        bot: Option<(&str, &str)>,
        character: Option<&str>,
        ground: Option<PathBuf>,
    ) -> Result<Self> {
        let create = || {
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder)?;
            }
            File::create_new(&path)
        };
        let file = create().map_err(|error| Error::Failed(error.to_string()))?;
        let clock = SystemTime::now().duration_since(UNIX_EPOCH);
        let clock = clock.unwrap_or_default();
        let mut recorder = Recorder::start(file, game.now(), clock, bot, character)?;
        if let Some(folder) = ground {
            recorder = recorder.with_ground_in(folder);
        }
        recorder.look(&*game)?;
        let (tell, told) = mpsc::channel();
        let record = move || {
            let mut next = Instant::now() + EVERY;
            loop {
                match told.recv_timeout(next.saturating_duration_since(Instant::now())) {
                    Ok(Told::Event(event)) => recorder.hears(game.now(), &event)?,
                    Ok(Told::End(result)) => {
                        // The last moment. The game can be closed by now
                        let _ = recorder.look(&*game);
                        return recorder.end(game.now(), &result);
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        next = Instant::now() + EVERY;
                        match recorder.look(&*game) {
                            // The bot notices it too, and its end comes soon
                            Err(Error::GameClosed) => next += Duration::from_secs(1),
                            result => result?,
                        }
                    }
                    Err(RecvTimeoutError::Disconnected) => return Ok(()),
                }
            }
        };
        let thread = thread::Builder::new()
            .name("recording".into())
            .spawn(record);
        Ok(Self {
            path,
            tell,
            thread: thread.map_err(|error| Error::Failed(error.to_string()))?,
        })
    }

    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    pub fn hears(&self, event: &Event) {
        // If the recording has failed, its end says so
        let _ = self.tell.send(Told::Event(event.clone()));
    }

    pub fn end(self, result: &Result<()>) -> Result<()> {
        let _ = self.tell.send(Told::End(result.clone()));
        let crashed = |_| Err(Error::Failed("the recording crashed".into()));
        self.thread.join().unwrap_or_else(crashed)
    }
}
