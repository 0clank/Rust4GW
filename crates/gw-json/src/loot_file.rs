//! The files with the loot settings as a whole, to show and change them. What is not changed stays as it is, in the same order,
//! and BotsHub can read the result.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

use serde::de::{Deserialize, Deserializer, Error as _, MapAccess, Visitor};
use serde::ser::{Serialize, SerializeMap, Serializer};
use serde_json::Serializer as JsonSerializer;
use serde_json::ser::PrettyFormatter;

use crate::loot::{LootError, text_of};
use crate::{inventory, loot};

/// All settings of a file, in its order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LootFile {
    pub entries: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub value: Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Ticked(bool),
    Group(LootFile),
}

impl LootFile {
    /// Those that the original comes with.
    pub fn defaults() -> Result<Self, LootError> {
        let mut file = Self::parse(loot::DEFAULTS)?;
        file.entries
            .extend(Self::parse(inventory::DEFAULTS)?.entries);
        Ok(file)
    }

    /// `None` if there is no such file.
    pub fn read(path: &Path) -> Result<Option<Self>, LootError> {
        text_of(path)?.map(|text| Self::parse(&text)).transpose()
    }

    /// Fails for everything that would be lost when it is written again.
    pub fn parse(text: &str) -> Result<Self, LootError> {
        Ok(serde_json::from_str(
            text.strip_prefix('\u{feff}').unwrap_or(text),
        )?)
    }

    /// Ticks a setting or takes the tick away. `path` has the names of all levels. False if there is no such setting.
    pub fn set(&mut self, path: &[String], is_ticked: bool) -> bool {
        let Some((name, below)) = path.split_first() else {
            return false;
        };
        let mut entries = self.entries.iter_mut();
        match entries.find(|entry| entry.name == *name) {
            Some(Entry {
                value: Value::Group(group),
                ..
            }) => group.set(below, is_ticked),
            Some(Entry {
                value: Value::Ticked(value),
                ..
            }) if below.is_empty() => {
                *value = is_ticked;
                true
            }
            _ => false,
        }
    }

    // BotsHub-GUI.au3: BuildJSONFromTreeView. JSON.au3: _JSON_Generate, which uses tabs
    fn text(&self) -> io::Result<Vec<u8>> {
        let mut text = Vec::new();
        let format = PrettyFormatter::with_indent(b"\t");
        self.serialize(&mut JsonSerializer::with_formatter(&mut text, format))?;
        text.push(b'\n');
        Ok(text)
    }

    /// Writes a new file. An error if there is one already.
    pub fn create(&self, path: &Path) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let text = self.text()?;
        let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
        file.write_all(&text)
    }

    /// Replaces a file in one go: a bot that begins just now reads the old or the new one, and never half of it.
    pub fn replace(&self, path: &Path) -> io::Result<()> {
        // Not an ending under which it would be listed
        let new = path.with_extension("json.new");
        fs::write(&new, self.text()?)?;
        fs::rename(&new, path).inspect_err(|_| {
            let _ = fs::remove_file(&new);
        })
    }
}

impl Serialize for LootFile {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let mut map = to.serialize_map(Some(self.entries.len()))?;
        for entry in &self.entries {
            match &entry.value {
                Value::Ticked(is_ticked) => map.serialize_entry(&entry.name, is_ticked)?,
                Value::Group(group) => map.serialize_entry(&entry.name, group)?,
            }
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for LootFile {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        from.deserialize_map(Settings)
    }
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        from.deserialize_any(OneSetting)
    }
}

struct Settings;

impl<'de> Visitor<'de> for Settings {
    type Value = LootFile;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "a group of settings")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<LootFile, A::Error> {
        let mut file = LootFile::default();
        while let Some(name) = map.next_key::<String>()? {
            if file.entries.iter().any(|entry| entry.name == name) {
                return Err(A::Error::custom(format!("{name:?} stands there twice")));
            }
            let value = map.next_value()?;
            file.entries.push(Entry { name, value });
        }
        Ok(file)
    }
}

struct OneSetting;

impl<'de> Visitor<'de> for OneSetting {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "true, false or a group of settings")
    }

    fn visit_bool<E>(self, is_ticked: bool) -> Result<Value, E> {
        Ok(Value::Ticked(is_ticked))
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Value, A::Error> {
        Settings.visit_map(map).map(Value::Group)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_leaves_everything_else_in_its_place() {
        let text = "\u{feff}{\r\n\"Sell items\": {\"Req 2\": true, \"Req 10\": false, \"Keys\": true},\r\n \"Own\": {}, \"Gold\": true}";
        let mut file = LootFile::parse(text).unwrap();
        let path = |names: &[&str]| -> Vec<String> { names.iter().map(|n| (*n).into()).collect() };
        assert!(file.set(&path(&["Sell items", "Req 10"]), true));
        for missing in [
            &["Sell items"][..],
            &["Sell items", "Req 3"],
            &["Gold", "Gold"],
            &[],
        ] {
            assert!(!file.set(&path(missing), false), "{missing:?}");
        }
        let written = String::from_utf8(file.text().unwrap()).unwrap();
        let expected = "{\n\t\"Sell items\": {\n\t\t\"Req 2\": true,\n\t\t\"Req 10\": true,\n\t\t\"Keys\": true\n\t},\n\t\"Own\": {},\n\t\"Gold\": true\n}\n";
        assert_eq!(written, expected);
    }

    /// Both read the same file: the tree in the window, and the rules of a run.
    #[test]
    fn the_defaults_have_all_sections_and_mean_the_same_when_written() {
        let folder = std::env::temp_dir().join(format!("rust4gw-loot-{}", std::process::id()));
        let path = folder.join("loot/Mine.json");
        let defaults = LootFile::defaults().unwrap();
        assert_eq!(defaults.entries.len(), 7);
        defaults.create(&path).unwrap();
        assert_eq!(loot::load(&path).unwrap(), loot::defaults().unwrap());
        assert_eq!(
            inventory::load(&path).unwrap(),
            inventory::defaults().unwrap()
        );
        // An existing file is only replaced on purpose
        assert!(LootFile::default().create(&path).is_err());
        assert_eq!(LootFile::read(&path).unwrap(), Some(defaults));
        LootFile::default().replace(&path).unwrap();
        assert_eq!(LootFile::read(&path).unwrap(), Some(LootFile::default()));
        assert_eq!(fs::read_dir(folder.join("loot")).unwrap().count(), 1);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn what_would_be_lost_by_writing_is_an_error() {
        for text in [
            r#"{"Gold": 1}"#,
            r#"{"Gold": null}"#,
            r#"{"Gold": true, "Gold": false}"#,
            r#"{"Gold": true"#,
            "[]",
            "",
        ] {
            assert!(LootFile::parse(text).is_err(), "{text}");
        }
    }
}
