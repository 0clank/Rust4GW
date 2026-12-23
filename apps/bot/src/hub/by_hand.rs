//! Recording what the user plays, and the bots that come of it.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use std::{fs, io};

use gw_core::{ClientId, Control, Error};
use gw_record::route::{OWN_BOTS, Route, Step};

use super::{Client, Hub};
use crate::by_hand::{ByHand, file_for, write};

/// The recording that goes on, or waits to be saved. There is only one at a time.
#[derive(Default)]
pub(super) struct Page {
    /// While it goes on.
    now: Option<Now>,
    route: Route,
    steps: Vec<Step>,
    /// It is over and was not saved yet.
    is_unsaved: bool,
    asks: Option<Question>,
    /// What came of the last button, and whether that is a problem.
    said: Option<(bool, String)>,
    /// Why the last bot could not be deleted.
    not_deleted: Option<String>,
    /// The window closes, so nobody can give it a name any more.
    is_closing: bool,
    /// A bot was saved or deleted while the bots were being read.
    pub read_again: bool,
}

struct Now {
    client: ClientId,
    control: Control,
    has_begun: bool,
}

/// What the user has to answer first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question {
    /// There is a bot with this name.
    Replace,
    Discard,
    /// The bot that is selected.
    Delete,
}

/// Where the recording is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The next one can begin.
    None,
    Starting,
    Recording,
    Stopping,
    Unsaved,
}

impl Hub {
    pub fn stage(&self) -> Stage {
        match &self.by_hand.now {
            Some(now) if now.control.is_stopped() => Stage::Stopping,
            Some(now) if !now.has_begun => Stage::Starting,
            Some(_) => Stage::Recording,
            None if self.by_hand.is_unsaved => Stage::Unsaved,
            None => Stage::None,
        }
    }

    pub(super) fn is_recording(&self) -> bool {
        self.by_hand.now.is_some()
    }

    pub(super) fn has_unsaved_recording(&self) -> bool {
        self.by_hand.is_unsaved
    }

    pub(super) fn is_recorded(&self, client: ClientId) -> bool {
        let now = self.by_hand.now.as_ref();
        now.is_some_and(|now| now.client == client)
    }

    /// The name of the character that is recorded.
    pub fn recorded_client(&self) -> Option<String> {
        let mut clients = self.clients.iter();
        let client = clients.find(|client| self.is_recorded(client.id));
        client.map(Client::name)
    }

    /// What a bot would do that was recorded so far.
    pub fn recorded_steps(&self) -> &[Step] {
        &self.by_hand.steps
    }

    pub fn recorded_time(&self) -> Duration {
        self.by_hand.route.played()
    }

    pub fn recorded_chests(&self) -> usize {
        self.by_hand.route.chests()
    }

    /// Something was recorded, but not what the user answered to NPCs.
    pub fn misses_answers(&self) -> bool {
        !self.by_hand.steps.is_empty() && !self.by_hand.route.sees_answers()
    }

    pub fn said_about_recording(&self) -> Option<(bool, &str)> {
        let said = self.by_hand.said.as_ref();
        said.map(|(is_problem, text)| (*is_problem, text.as_str()))
    }

    pub fn question(&self) -> Option<Question> {
        self.by_hand.asks
    }

    pub fn answer_no(&mut self) {
        self.by_hand.asks = None;
        self.by_hand.not_deleted = None;
    }

    pub fn why_not_record(&self) -> Option<&'static str> {
        match self.client() {
            None => Some("Choose a game client."),
            Some(client) if client.is_closed => Some("This game client was closed."),
            Some(client) if client.is_running() => Some("A bot is running on this client."),
            Some(client) if client.character.is_none() => Some("No character is in the game."),
            Some(_) if self.stage() != Stage::None => Some("There is a recording already."),
            Some(_) => None,
        }
    }

    /// Begins to record the selected client.
    // ActionRecorder.au3: ActionRecorderStart
    pub fn record(&mut self) {
        let Some(client) = self.client.filter(|_| self.why_not_record().is_none()) else {
            return;
        };
        let control = Control::new();
        self.by_hand = Page {
            now: Some(Now {
                client,
                control: control.clone(),
                has_begun: false,
            }),
            read_again: self.by_hand.read_again,
            ..Page::default()
        };
        self.workers.record(client, self.game(), control);
    }

    pub fn stop_recording(&self) {
        if let Some(now) = &self.by_hand.now {
            now.control.stop();
        }
    }

    pub(super) fn hear_by_hand(&mut self, news: ByHand) {
        match news {
            ByHand::Began => {
                if let Some(now) = &mut self.by_hand.now {
                    now.has_begun = true;
                }
            }
            ByHand::Played(route) => {
                self.by_hand.steps = route.steps();
                self.by_hand.route = *route;
            }
            ByHand::Ended(result) => {
                self.by_hand.now = None;
                self.by_hand.is_unsaved = !self.by_hand.steps.is_empty();
                self.by_hand.said = match result {
                    Ok(()) if self.by_hand.is_unsaved => None,
                    Ok(()) => Some((true, "Nothing was played that a bot could do.".into())),
                    Err(Error::GameClosed) if self.by_hand.is_unsaved => Some((
                        true,
                        "The game was closed. This was recorded before.".into(),
                    )),
                    Err(error) => Some((true, format!("The recording has ended: {error}"))),
                };
                if self.by_hand.is_closing {
                    self.keep_recording();
                }
            }
        }
    }

    // Saving

    pub(super) fn own_bots(&self) -> PathBuf {
        self.parts.home.join(OWN_BOTS)
    }

    /// Saves the recording as a bot with this name. If there is one already, it asks, and has to be called with `replace` then.
    pub fn save_recording(&mut self, name: &str, replace: bool) {
        self.by_hand.asks = None;
        if !self.by_hand.is_unsaved {
            return;
        }
        match self.try_to_save(name.trim(), replace) {
            Ok(None) => self.by_hand.asks = Some(Question::Replace),
            Ok(Some(path)) => {
                let missing = self
                    .by_hand
                    .steps
                    .iter()
                    .filter(|step| step.is_incomplete());
                let missing = match missing.count() {
                    0 => String::new(),
                    _ => " Look at the steps marked MISSING before you play it.".into(),
                };
                let text = format!("Saved as {}.{missing}", path.display());
                self.by_hand = Page {
                    said: Some((false, text)),
                    read_again: self.by_hand.read_again,
                    ..Page::default()
                };
                self.bots_changed();
                self.select_bot(&path);
            }
            Err(problem) => self.by_hand.said = Some((true, problem)),
        }
    }

    /// `None` if there is a file with this name already.
    fn try_to_save(&self, name: &str, replace: bool) -> Result<Option<PathBuf>, String> {
        let path = file_for(&self.own_bots(), name)?;
        let mut characters = self.clients.iter().filter_map(|it| it.character.as_ref());
        let said = name.to_lowercase();
        if characters.any(|character| said.contains(&character.to_lowercase())) {
            return Err(
                "Choose a name without the one of your character: the file may be given to others."
                    .into(),
            );
        }
        let text = self.by_hand.route.bot(name, SystemTime::now());
        let text = text.ok_or("Nothing was recorded.")?;
        match write(&path, &text, replace) {
            Ok(()) => Ok(Some(path)),
            Err(error) if !replace && error.kind() == io::ErrorKind::AlreadyExists => Ok(None),
            Err(error) => Err(format!("{} cannot be written: {error}", path.display())),
        }
    }

    /// Forgets the recording, when it is called twice.
    pub fn discard_recording(&mut self) {
        match self.by_hand.asks {
            Some(Question::Discard) => {
                self.by_hand = Page {
                    read_again: self.by_hand.read_again,
                    ..Page::default()
                }
            }
            _ if self.by_hand.is_unsaved => self.by_hand.asks = Some(Question::Discard),
            _ => {}
        }
    }

    /// The window closes. Saves what has no name yet, so that it is not lost.
    pub(super) fn close_recording(&mut self) {
        self.by_hand.is_closing = true;
        self.stop_recording();
        self.keep_recording();
    }

    fn keep_recording(&mut self) {
        let names = (1..100).map(|number| format!("Recording {number}"));
        for name in names {
            if !self.by_hand.is_unsaved {
                return;
            }
            self.save_recording(&name, false);
        }
        // Nothing more can be done, and the window must not stay open for it
        self.by_hand.is_unsaved = false;
    }

    // The bots of the user

    /// The selected bot is one of the user, and not one that came with the program.
    pub fn is_own_bot(&self) -> bool {
        let bot = self.bot();
        bot.is_some_and(|bot| bot.path.starts_with(self.own_bots()))
    }

    /// Deletes the selected bot of the user, when it is called twice.
    pub fn delete_bot(&mut self) {
        let Some(path) = self.bot().filter(|_| self.is_own_bot()) else {
            return;
        };
        let path = path.path.clone();
        if self.by_hand.asks != Some(Question::Delete) {
            self.by_hand.asks = Some(Question::Delete);
            return;
        }
        self.by_hand.asks = None;
        self.by_hand.not_deleted = match delete(&path) {
            Ok(()) => {
                self.bot = None;
                None
            }
            Err(error) => Some(error.to_string()),
        };
        self.bots_changed();
    }

    pub fn why_not_deleted(&self) -> Option<&str> {
        self.by_hand.not_deleted.as_deref()
    }

    fn bots_changed(&mut self) {
        // What is being read now can be from before
        self.by_hand.read_again = self.is_reading;
        self.read_bots();
    }
}

/// It is fine if somebody else was faster.
fn delete(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}
