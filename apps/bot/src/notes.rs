//! What the user has written about recordings: a file beside them, so that the recordings themselves never change.

use std::io;
use std::path::Path;

use serde_json::{Map, Value};

const FILE: &str = "notes.json";
/// The day and time that the name of a recording begins with, such as `2026-12-24_23-39-13`. Notes by hand can have only that.
const STAMP: usize = 19;

/// By the names of the recordings.
#[derive(Debug, Default)]
pub struct Notes {
    all: Map<String, Value>,
    /// The file is there and could not be understood, so it must not be written over.
    is_broken: bool,
}

impl Notes {
    /// Without the file, there are none.
    pub fn read(folder: &Path) -> Self {
        match std::fs::read_to_string(folder.join(FILE)) {
            Ok(text) => match serde_json::from_str(&text) {
                Ok(all) => Self {
                    all,
                    is_broken: false,
                },
                Err(_) => Self {
                    is_broken: true,
                    ..Self::default()
                },
            },
            Err(error) => Self {
                is_broken: error.kind() != io::ErrorKind::NotFound,
                ..Self::default()
            },
        }
    }

    fn key<'a>(&self, recording: &'a str) -> Option<&'a str> {
        let keys = [Some(recording), recording.get(..STAMP)];
        let mut keys = keys.into_iter().flatten();
        keys.find(|key| self.all.contains_key(*key))
    }

    pub fn of(&self, recording: &str) -> Option<&str> {
        self.all.get(self.key(recording)?)?.as_str()
    }

    /// An empty text takes the note away.
    pub fn write(&mut self, folder: &Path, recording: &str, text: &str) -> io::Result<()> {
        if self.is_broken {
            let why = format!("{} cannot be read", folder.join(FILE).display());
            return Err(io::Error::other(why));
        }
        let key = self.key(recording).unwrap_or(recording).to_owned();
        let mut all = self.all.clone();
        match text {
            "" => all.remove(&key),
            text => all.insert(key, text.into()),
        };
        let written = serde_json::to_string_pretty(&all)?;
        std::fs::create_dir_all(folder)?;
        // So that a computer that is switched off just now does not leave half a file
        let new = folder.join("notes.json.new");
        std::fs::write(&new, written + "\n")?;
        std::fs::rename(&new, folder.join(FILE))?;
        self.all = all;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUN: &str = "2026-12-24_23-39-13.585_Auto Vanquish_13212";

    fn folder(name: &str) -> std::path::PathBuf {
        let name = format!("rust4gw-notes-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_note_stays_and_others_are_kept() {
        let folder = folder("kept");
        let by_hand = r#"{"2026-12-24_23-39-13": "Nobody died", "left out": ["x"]}"#;
        std::fs::write(folder.join(FILE), by_hand).unwrap();
        let mut notes = Notes::read(&folder);
        assert_eq!(notes.of(RUN), Some("Nobody died"));

        notes.write(&folder, RUN, "One died").unwrap();
        notes.write(&folder, "another", "Good").unwrap();
        let mut notes = Notes::read(&folder);
        assert_eq!(notes.of(RUN), Some("One died"));
        assert_eq!(notes.of("another"), Some("Good"));
        assert!(notes.all.contains_key("left out"));

        notes.write(&folder, RUN, "").unwrap();
        assert_eq!(Notes::read(&folder).of(RUN), None);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_file_with_a_mistake_is_not_written_over() {
        let folder = folder("broken");
        std::fs::write(folder.join(FILE), "{\"a\": ").unwrap();
        let mut notes = Notes::read(&folder);
        assert!(notes.write(&folder, RUN, "text").is_err());
        let left = std::fs::read_to_string(folder.join(FILE)).unwrap();
        assert_eq!(left, "{\"a\": ");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
