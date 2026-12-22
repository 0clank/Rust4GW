//! What is wrong in a file, and where.

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;

use serde::Deserializer as _;
use serde::de::{MapAccess, Visitor};
use serde_json::value::RawValue;

/// Something in a file that has to be corrected before it can be played, or that cannot be played yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mistake {
    pub file: PathBuf,
    /// Counted from 1. `None` if the file could not be opened.
    pub line: Option<usize>,
    /// Such as `actions[3].at`, counted from 0. Empty for the whole file.
    pub place: String,
    pub reason: String,
}

impl fmt::Display for Mistake {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}:", self.file.display())?;
        if let Some(line) = self.line {
            write!(f, "{line}:")?;
        }
        if !self.place.is_empty() {
            write!(f, " {}:", self.place)?;
        }
        write!(f, " {}", self.reason)
    }
}

/// Place of a field inside an object.
pub(crate) fn field(object: &str, name: &str) -> String {
    if object.is_empty() {
        name.into()
    } else {
        format!("{object}.{name}")
    }
}

/// Place of an entry of a list.
pub(crate) fn entry(list: &str, index: usize) -> String {
    format!("{list}[{index}]")
}

/// The line of every value in a file, by its place.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Lines {
    lines: BTreeMap<String, usize>,
    /// Places of fields that are there more than once. JSON readers keep only the last one.
    pub repeated: Vec<String>,
}

impl Lines {
    /// `text` has to be valid JSON.
    pub fn of(text: &str) -> serde_json::Result<Self> {
        let mut lines = Self::default();
        let starts: Vec<_> = text.match_indices('\n').map(|(at, _)| at).collect();
        // A raw value is a part of the text itself, so its address tells where it is
        let line = |part: &str| {
            let at = part.as_ptr() as usize - text.as_ptr() as usize;
            starts.partition_point(|start| *start < at) + 1
        };
        let mut left = vec![(String::new(), serde_json::from_str::<&RawValue>(text)?)];
        while let Some((place, value)) = left.pop() {
            let value = value.get();
            if value.starts_with('{') {
                let mut fields = BTreeMap::new();
                for (name, inner) in
                    serde_json::Deserializer::from_str(value).deserialize_map(Fields)?
                {
                    let place = field(&place, &name);
                    if fields.insert(place.clone(), inner).is_some() {
                        lines.repeated.push(place);
                    }
                }
                left.extend(fields);
            } else if value.starts_with('[') {
                let entries: Vec<&RawValue> = serde_json::from_str(value)?;
                let places = (0..).map(|index| entry(&place, index));
                left.extend(places.zip(entries));
            }
            lines.lines.insert(place, line(value));
        }
        Ok(lines)
    }

    /// The line of a place. For one that is missing, the line of what it is missing in.
    pub fn line(&self, mut place: &str) -> usize {
        while !place.is_empty() {
            if let Some(line) = self.lines.get(place) {
                return *line;
            }
            place = &place[..place.rfind(['.', '[']).unwrap_or(0)];
        }
        self.lines.get("").copied().unwrap_or(1)
    }
}

/// Reads an object as a list, with fields that are there twice.
struct Fields;

impl<'a> Visitor<'a> for Fields {
    type Value = Vec<(String, &'a RawValue)>;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("an object")
    }

    fn visit_map<A: MapAccess<'a>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut fields = Vec::new();
        while let Some(entry) = map.next_entry()? {
            fields.push(entry);
        }
        Ok(fields)
    }
}
