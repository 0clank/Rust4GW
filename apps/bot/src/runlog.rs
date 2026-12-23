//! A file for each run, for looking up later what a bot did: its steps, maps and messages, and the dialogs it chose, with
//! everything that the NPC had offered.
//!
//! The name of the character is left out. The files can still show who plays, for example by the names of the heroes, so they
//! are not in git either.
// Utils-RunLog.au3. Without the dialogs that nobody answered, and those the user answers: for them the game would have to be
// watched all the time

use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Result, Write};
use std::path::{Path, PathBuf};

use gw_core::{DialogWindow, Event, Instance, Level, MapId, MapState};
use gw_data::maps;

use crate::worker::News;

pub struct RunLog {
    file: File,
    path: PathBuf,
    character: Option<String>,
    map: Option<MapId>,
    /// The window of the NPC, if it could be read.
    window: Option<DialogWindow>,
    /// The time of day.
    clock: fn() -> String,
}

/// In the folder of the program.
// Utils-RunLog.au3: RunLogStart
pub const FOLDER: &str = "logs/runs";

impl RunLog {
    /// `day` is the date and time for the name of the file.
    pub fn start(
        folder: &Path,
        bot: &str,
        character: Option<&str>,
        day: &str,
        clock: fn() -> String,
    ) -> Result<Self> {
        std::fs::create_dir_all(folder)?;
        let is_bad = |letter: char| letter.is_control() || "\\/:*?\"<>|".contains(letter);
        let bot_name = bot.replace(is_bad, "");
        let mut count = 1;
        let (path, file) = loop {
            // Two clients can begin in the same second
            let number = match count {
                1 => String::new(),
                count => format!(" {count}"),
            };
            let path = folder.join(format!("{day}_{bot_name}{number}.log"));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => break (path, file),
                Err(error) if error.kind() == ErrorKind::AlreadyExists => count += 1,
                Err(error) => return Err(error),
            }
        };
        let mut log = Self {
            file,
            path,
            character: character.filter(|name| !name.is_empty()).map(str::to_owned),
            map: None,
            window: None,
            clock,
        };
        log.write("RUN", bot);
        Ok(log)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// A line that cannot be written is left out: the run is more important.
    // Utils-RunLog.au3: RunLogEntryText
    fn write(&mut self, kind: &str, text: &str) {
        let text = match &self.character {
            Some(name) => text.replace(name, "<character>"),
            None => text.to_owned(),
        };
        let time = (self.clock)();
        let indent = format!("\r\n{:23}", "");
        let text = text.lines().collect::<Vec<_>>().join(&indent);
        let _ = write!(self.file, "{time:12}  {kind:8} {text}\r\n");
    }

    /// Where the player is now. Only another map than before is written.
    // Utils-RunLog.au3: RunLogRead
    pub fn is_on(&mut self, map: MapState) {
        if map.instance == Instance::Loading || self.map == Some(map.id) {
            return;
        }
        self.map = Some(map.id);
        let name = maps::display_name(map.id).unwrap_or_default();
        self.write("MAP", format!("{} {name}", map.id).trim_end());
    }

    /// What the NPC offers, before the bot answers.
    pub fn sees(&mut self, window: Option<DialogWindow>) {
        self.window = window;
    }

    pub fn hears(&mut self, news: &News) {
        match news {
            News::Began => self.write("BEGIN", ""),
            News::Reported(event) => self.event(event),
            News::Ended { result, .. } => match result {
                Ok(()) => self.write("END", "finished"),
                Err(error) => self.write("END", &error.to_string()),
            },
        }
    }

    fn event(&mut self, event: &Event) {
        match event {
            Event::Message { level, text } => {
                let kind = match level {
                    Level::Debug => "DEBUG",
                    Level::Info => "INFO",
                    Level::Warning => "WARNING",
                    Level::Error => "ERROR",
                };
                self.write(kind, text);
            }
            Event::Step {
                number,
                total,
                name,
            } => self.write("STEP", &format!("{number} of {total}: {name}")),
            Event::DialogSent(id) => {
                let window = self.window.take();
                let mut text = format!("0x{:02X}", id.0);
                if let Some(window) = window {
                    let offers = window.offers.iter();
                    let is_offered = window.offers.iter().any(|offer| offer.id == *id);
                    if !is_offered {
                        text.push_str("  *** NOT OFFERED");
                    }
                    for offer in offers {
                        let what = offer.text.as_deref().unwrap_or_default();
                        text.push_str(&format!("\noffered 0x{:02X}  {what}", offer.id.0));
                    }
                }
                self.write("SENT", &text);
            }
            Event::ChestOpened => self.write("CHEST", "opened"),
            Event::Waiting => self.write("INFO", "The user plays"),
            Event::GoingOn => self.write("INFO", "The bot goes on"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gw_core::{DialogId, DialogOffer, Error};

    #[test]
    fn a_log_says_what_happened_but_not_to_whom() {
        let folder = std::env::temp_dir().join(format!("rust4gw-log-{}", std::process::id()));
        let start = || {
            let clock = || "20:15:04.123".to_owned();
            let day = "2026-12-23_20-15-04";
            RunLog::start(&folder, "A: B?", Some("Test One"), day, clock).unwrap()
        };
        let mut log = start();
        assert!(log.path().ends_with("2026-12-23_20-15-04_A B.log"));
        let on = |id, instance| MapState {
            id: MapId(id),
            instance,
            loaded: true,
        };
        // GWA2_ID_Maps.au3: ID_MOUNT_QINKAI
        log.is_on(on(200, Instance::Explorable));
        log.is_on(on(200, Instance::Explorable));
        log.is_on(on(389, Instance::Loading));
        let message = Event::Message {
            level: Level::Warning,
            text: "Test One is lost\nin the woods".into(),
        };
        log.hears(&News::Reported(message));
        let offer = |id, text: &str| DialogOffer {
            id: DialogId(id),
            text: Some(text.into()),
        };
        let window = DialogWindow {
            messages: 1,
            offers: vec![offer(0x84, "Yes"), offer(0x85, "No")],
            complete: true,
            ..DialogWindow::default()
        };
        for (window, answer) in [
            (Some(window.clone()), 0x84),
            (Some(window), 0x7F),
            (None, 5),
        ] {
            log.sees(window);
            log.hears(&News::Reported(Event::DialogSent(DialogId(answer))));
        }
        log.hears(&News::Ended {
            result: Err(Error::PartyWiped),
            can_repeat: true,
            gains: None,
        });

        let expected = "\
20:15:04.123  RUN      A: B?
20:15:04.123  MAP      200 Mount Qinkai
20:15:04.123  WARNING  <character> is lost
                       in the woods
20:15:04.123  SENT     0x84
                       offered 0x84  Yes
                       offered 0x85  No
20:15:04.123  SENT     0x7F  *** NOT OFFERED
                       offered 0x84  Yes
                       offered 0x85  No
20:15:04.123  SENT     0x05
20:15:04.123  END      the party was wiped
";
        let written = std::fs::read_to_string(log.path()).unwrap();
        assert_eq!(written.replace("\r\n", "\n"), expected);

        let second = start();
        assert!(second.path().ends_with("2026-12-23_20-15-04_A B 2.log"));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
