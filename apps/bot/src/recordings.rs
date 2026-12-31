//! What takes long about recordings, on threads of its own: reading them, and recording what the user plays without any bot.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use gw_core::{ClientId, Command, Control, Error, MapId, Result};
use gw_record::deaths::{self, Report};
use gw_record::{FOLDER, world};

use crate::hub::{Ground, RecordingNews};
use crate::landscape::Landscape;
use crate::lookout::{self, Lookout};
use crate::recording::Recording;
use crate::replay::{self, Replay, Scene, Summary};
use crate::worker::{Message, SharedClients, Workers, crashed};

/// How often it is looked whether the user has stopped, or the game was closed.
const LOOK: Duration = Duration::from_millis(100);

impl Workers {
    /// Finds all recordings in this folder. `known` are those that need no second look, as long as they have the same size.
    pub fn find_recordings(&self, folder: PathBuf, known: HashMap<PathBuf, u64>) {
        let messages = self.messages.clone();
        self.work("recordings", move || {
            let find = || -> Result<()> {
                let failed = |error: std::io::Error| Error::Failed(error.to_string());
                for path in replay::files(&folder).map_err(failed)? {
                    let size = std::fs::metadata(&path).map(|it| it.len()).ok();
                    if size.is_some() && size == known.get(&path).copied() {
                        continue;
                    }
                    // One that cannot be read does not keep the others away
                    if let Ok(summary) = Summary::read(&path)
                        && !replay::is_going_on(&summary)
                    {
                        let news = RecordingNews::Found(Box::new(summary));
                        let _ = messages.send_blocking(Message::Recordings(news));
                    }
                }
                Ok(())
            };
            Message::Recordings(RecordingNews::AllFound(caught(find)))
        });
    }

    pub fn open_recording(&self, path: PathBuf) {
        self.work("recording", move || {
            let read = || match Replay::read(&path) {
                Ok(replay) => Ok(Arc::new(replay)),
                Err(error) => Err(Error::Failed(error.to_string())),
            };
            let result = caught(read);
            Message::Recordings(RecordingNews::Opened { path, result })
        });
    }

    pub fn find_deaths(&self, home: PathBuf, path: PathBuf) {
        self.work("deaths", move || {
            let read = || {
                let failed = |error: std::io::Error| Error::Failed(error.to_string());
                let mut report = deaths::read(&path).map_err(failed)?;
                name_foes(&home, &mut report);
                Ok(Arc::new(report))
            };
            let result = caught(read);
            Message::Recordings(RecordingNews::Deaths { path, result })
        });
    }

    /// The ground of one of the maps of a recording.
    pub fn draw_scene(&self, home: PathBuf, path: PathBuf, replay: Arc<Replay>, scene: usize) {
        self.work("ground", move || {
            let visit = &replay.scenes[scene];
            let ground = caught(|| Ok(ground_of(&home, visit)));
            let ground = ground.unwrap_or_else(|_| nothing_known(visit));
            Message::Recordings(RecordingNews::Ground {
                path,
                scene,
                ground,
            })
        });
    }

    /// Records this client until `control` is stopped or the game is closed. Only reads, as with a bot.
    pub fn record_play(
        &self,
        client: ClientId,
        clients: SharedClients,
        character: Option<String>,
        home: PathBuf,
        control: Control,
    ) {
        let messages = self.messages.clone();
        let to_map = self.messages.clone();
        let pictures = self.pictures.clone();
        self.work("recording by hand", move || {
            let say = |news| {
                let _ = messages.send_blocking(Message::Recordings(news));
            };
            let record = || {
                let day = jiff::Zoned::now().strftime("%Y-%m-%d_%H-%M-%S%.3f");
                let name = format!("{day}_by hand_{}.jsonl", client.0);
                let game = clients.open(client)?;
                if game.map().is_ok_and(|map| map.id == MapId(0)) {
                    return Err(Error::Failed("no character is in the game".into()));
                }
                if let Err(error) = game.send(&Command::WatchFights) {
                    let text = format!("This recording has no hits: {error}");
                    say(RecordingNews::Warned(text));
                }
                let path = home.join(FOLDER).join(name);
                let ground = Some(home.join(gw_record::GROUND_FOLDER));
                let name = character.as_deref();
                let recording =
                    Recording::start(clients.open(client)?, path.clone(), None, name, ground)?;
                say(RecordingNews::Began(path));
                // For the map in the window
                let lookout = Lookout::new(home.clone(), pictures);
                let show = move |news| {
                    let _ = to_map.send_blocking(Message::Map { client, news });
                };
                let map = lookout::watch(clients.clone(), client, lookout, show);
                let result = loop {
                    if control.is_stopped() {
                        break Ok(());
                    }
                    if game.map() == Err(Error::GameClosed) {
                        break Err(Error::GameClosed);
                    }
                    thread::sleep(LOOK);
                };
                drop(map);
                recording.end(&result)?;
                result
            };
            Message::Recordings(RecordingNews::Ended(caught(record)))
        });
    }
}

/// The game tells the name of a foe only when the player aims at it.
fn name_foes(home: &Path, report: &mut Report) {
    let foes = report.fights.iter_mut().flat_map(|it| &mut it.foes);
    let mut unnamed: Vec<_> = foes.filter(|foe| foe.name.is_none()).collect();
    if unnamed.is_empty() {
        return;
    }
    // Without the database they are only called by their professions
    let known = world::kinds(home).unwrap_or_default().into_iter();
    let names: HashMap<_, _> = known.filter_map(|it| Some((it.model, it.name?))).collect();
    for foe in &mut unnamed {
        foe.name = names.get(&foe.model).cloned();
    }
}

pub fn caught<T>(work: impl FnOnce() -> Result<T>) -> Result<T> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|panic| Err(crashed(&*panic)))
}

fn ground_of(home: &Path, scene: &Scene) -> Ground {
    let way: Vec<_> = scene.way().collect();
    match Landscape::known(home, scene.map, false, &way) {
        Some(picture) => Ground {
            sighted: scene.sighted(&picture),
            picture: Arc::new(picture),
            is_unknown: false,
        },
        None => nothing_known(scene),
    }
}

fn nothing_known(scene: &Scene) -> Ground {
    let way: Vec<_> = scene.way().collect();
    Ground {
        picture: Arc::new(Landscape::empty(scene.map, &way)),
        sighted: Vec::new(),
        is_unknown: true,
    }
}
