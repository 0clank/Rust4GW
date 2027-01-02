//! What each character has done of a campaign, in the file `conf/campaign_progress.ini` of the original, which can go on with
//! it too.
//!
//! The file has a section `[character | campaign]` for each. Its keys are the file names of the steps done, with the time, and
//! `start`, `checkpoint` and `profession`.
// RecordedBots.au3: CampaignProgress, CampaignSetProgress

use std::collections::BTreeMap;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use gw_core::MapId;

use crate::play::step::Checkpoint;

/// The progress of all characters.
#[derive(Clone, Debug)]
pub struct ProgressFile {
    path: PathBuf,
}

/// The progress of one character in one campaign.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    /// By key in lower case.
    values: BTreeMap<String, String>,
}

/// Bots of several game clients write to the same file. Each change reads it first.
static WRITING: Mutex<()> = Mutex::new(());

pub(crate) const START: &str = "start";
pub(crate) const CHECKPOINT: &str = "checkpoint";
pub(crate) const PROFESSION: &str = "profession";

impl ProgressFile {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Empty for a character that has not begun.
    pub fn read(&self, character: &str, campaign: &str) -> Result<Progress> {
        let text = Text::read(&self.path)?;
        let mut values = BTreeMap::new();
        for line in &text.lines[text.section(character, campaign).unwrap_or_default()] {
            if let Some((key, value)) = entry(line) {
                // The first one counts if a key is there twice, as in Windows
                values
                    .entry(key.to_lowercase())
                    .or_insert_with(|| value.to_owned());
            }
        }
        Ok(Progress { values })
    }

    /// The next run begins with this step, and at its beginning.
    pub fn resume_from(&self, character: &str, campaign: &str, step: u32) -> Result<()> {
        let step = step.to_string();
        self.set(character, campaign, &[(START, &step), (CHECKPOINT, "")])
    }

    /// Forgets the steps done and where to go on.
    // RecordedBots.au3: CampaignClearProgress
    pub fn clear(&self, character: &str, campaign: &str) -> Result<()> {
        self.change(|text| {
            if let Some(entries) = text.section(character, campaign) {
                text.lines.drain(entries.start - 1..entries.end);
            }
        })
    }

    pub(crate) fn set(
        &self,
        character: &str,
        campaign: &str,
        values: &[(&str, &str)],
    ) -> Result<()> {
        self.change(|text| {
            for (key, value) in values {
                text.set(character, campaign, key, value);
            }
        })
    }

    fn change(&self, change: impl FnOnce(&mut Text)) -> Result<()> {
        let _alone = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
        let mut text = Text::read(&self.path)?;
        change(&mut text);
        text.write(&self.path)
    }
}

impl Progress {
    /// Whether the step of this file was played to its end.
    pub fn is_done(&self, step: &Path) -> bool {
        self.values.contains_key(&key_of(step).to_lowercase())
    }

    /// The step to go on with was left in the middle.
    pub(crate) fn is_inside_a_step(&self) -> bool {
        let checkpoint = self.values.get(CHECKPOINT);
        checkpoint.is_some_and(|text| !text.trim().is_empty())
    }

    /// The index of the step to go on with. 0 for the first one.
    pub fn start(&self) -> u32 {
        let start = self.values.get(START);
        start
            .and_then(|start| start.trim().parse().ok())
            .unwrap_or(0)
    }

    /// Where to go on in a step with so many actions. `None` if there is nothing for this file, or if it was changed since.
    // CampaignStory.au3: CampaignStoryBegin
    pub(crate) fn checkpoint(&self, step: &Path, count: usize) -> Option<Checkpoint> {
        let mut parts = self.values.get(CHECKPOINT)?.split('|');
        let mut next = || parts.next().map(str::trim);
        let (file, action, map, actions) = (next()?, next()?, next()?, next()?);
        let action = action.parse().ok()?;
        let is_same = file.to_lowercase() == key_of(step).to_lowercase()
            && actions.parse() == Ok(count)
            && action < count
            && next().is_none();
        let map = MapId(map.parse().ok()?);
        is_same.then_some(Checkpoint { action, map })
    }
}

// CampaignStory.au3: CampaignStoryPlay
pub(crate) fn checkpoint_text(step: &Path, reached: Checkpoint, count: usize) -> String {
    let Checkpoint { action, map } = reached;
    format!("{}|{action}|{map}|{count}", key_of(step))
}

/// The file name of a step, without the characters that have a meaning in the file of the progress.
// RecordedBots.au3: CampaignProgressKey
pub(crate) fn key_of(step: &Path) -> String {
    let name = step.file_name().unwrap_or_default().to_string_lossy();
    name.replace(['=', ';', '[', ']'], "-")
}

/// All lines of the file. Those that do not belong to a change stay as they are.
struct Text {
    lines: Vec<String>,
    /// Windows only keeps every letter of a name in such a file.
    is_utf16: bool,
}

const UTF16_MARK: [u8; 2] = [0xFF, 0xFE];

impl Text {
    /// A file that does not exist is empty.
    fn read(path: &Path) -> Result<Self> {
        let bytes = match std::fs::read(path) {
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Ok(Self {
                    lines: Vec::new(),
                    is_utf16: true,
                });
            }
            bytes => bytes?,
        };
        let is_utf16 = bytes.starts_with(&UTF16_MARK);
        let text = if is_utf16 {
            let (units, rest) = bytes[2..].as_chunks::<2>();
            let units: Vec<u16> = units.iter().map(|unit| u16::from_le_bytes(*unit)).collect();
            let text = String::from_utf16(&units).ok().filter(|_| rest.is_empty());
            text.ok_or_else(|| Error::new(ErrorKind::InvalidData, "it is not a text"))?
        } else {
            match String::from_utf8(bytes) {
                Ok(text) => text.trim_start_matches('\u{feff}').to_owned(),
                // An old one, with one byte for each letter
                Err(error) => error.as_bytes().iter().copied().map(char::from).collect(),
            }
        };
        let lines = text.lines().map(str::to_owned).collect();
        Ok(Self { lines, is_utf16 })
    }

    /// The new text takes the place of the old one in one step, so it is never there by half.
    fn write(&self, path: &Path) -> Result<()> {
        let mut text = self.lines.join("\r\n");
        if !text.is_empty() {
            text.push_str("\r\n");
        }
        let bytes = if self.is_utf16 || !text.is_ascii() {
            let units = text.encode_utf16().flat_map(u16::to_le_bytes);
            UTF16_MARK.into_iter().chain(units).collect()
        } else {
            text.into_bytes()
        };
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let new = path.with_extension("ini.new");
        std::fs::write(&new, bytes)?;
        std::fs::rename(new, path)
    }

    /// The lines below the head of a section.
    fn section(&self, character: &str, campaign: &str) -> Option<std::ops::Range<usize>> {
        let wanted = section_name(character, campaign).to_lowercase();
        let is_wanted =
            |line: &String| head(line).is_some_and(|name| name.to_lowercase() == wanted);
        let start = self.lines.iter().position(is_wanted)? + 1;
        let next = self.lines[start..]
            .iter()
            .position(|line| head(line).is_some());
        Some(start..next.map_or(self.lines.len(), |next| start + next))
    }

    fn set(&mut self, character: &str, campaign: &str, key: &str, value: &str) {
        let line = format!("{key}={value}");
        let Some(entries) = self.section(character, campaign) else {
            let name = section_name(character, campaign);
            self.lines.extend([format!("[{name}]"), line]);
            return;
        };
        let is_key = |line: &String| {
            entry(line).is_some_and(|(name, _)| name.to_lowercase() == key.to_lowercase())
        };
        if let Some(old) = self.lines[entries.clone()].iter().position(is_key) {
            self.lines[entries.start + old] = line;
            return;
        }
        // Behind the last entry, and before the empty lines that part the sections
        let filled = self.lines[entries.clone()]
            .iter()
            .rposition(|line| !line.trim().is_empty());
        let place = entries.start + filled.map_or(0, |last| last + 1);
        self.lines.insert(place, line);
    }
}

// RecordedBots.au3: CampaignProgressSection
fn section_name(character: &str, campaign: &str) -> String {
    format!("{character} | {campaign}")
}

/// The name if the line is the head of a section.
fn head(line: &str) -> Option<&str> {
    Some(line.trim().strip_prefix('[')?.split(']').next()?.trim())
}

fn entry(line: &str) -> Option<(&str, &str)> {
    let line = line.trim();
    if line.starts_with(';') {
        return None;
    }
    let (key, value) = line.split_once('=')?;
    Some((key.trim(), value.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str) -> ProgressFile {
        let folder = std::env::temp_dir().join(format!("gw-json-progress-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(format!("{name}.ini"));
        let _ = std::fs::remove_file(&path);
        ProgressFile::new(path)
    }

    fn utf16(text: &str) -> Vec<u8> {
        let units = text.encode_utf16().flat_map(u16::to_le_bytes);
        [0xFF, 0xFE].into_iter().chain(units).collect()
    }

    /// As the original writes it.
    const BEFORE: &str = "[Test Öne | EotN]\r\n\
        profession=5\r\n\
        0001_EotN_All_Kaineng to Boreal Station.json=2026-11-02 20:15\r\n\
        start=2\r\n\
        checkpoint=0002_EotN_All_Boreal Station to EotN.json|3|642|9\r\n\
        [Test Two | EotN]\r\n\
        start=12\r\n";

    #[test]
    fn a_file_of_the_original_is_read() {
        let file = file("read");
        std::fs::write(&file.path, utf16(BEFORE)).unwrap();
        let progress = file.read("Test Öne", "EotN").unwrap();
        assert_eq!(progress.start(), 2);
        let step = |name: &str| PathBuf::from(format!("bots/campaign/{name}.json"));
        // Windows does not tell large letters from small ones
        assert!(progress.is_done(&step("0001_eotn_All_Kaineng to Boreal Station")));
        let second = step("0002_EotN_All_Boreal Station to EotN");
        assert!(!progress.is_done(&second));
        let checkpoint = Checkpoint {
            action: 3,
            map: MapId(642),
        };
        assert_eq!(progress.checkpoint(&second, 9), Some(checkpoint));
        // The file of the step has changed, or it is another one
        assert_eq!(progress.checkpoint(&second, 10), None);
        assert_eq!(progress.checkpoint(&step("0003_EotN"), 9), None);
        assert_eq!(file.read("Test Two", "EotN").unwrap().start(), 12);
        let other = file.read("Test Two", "Factions").unwrap();
        assert_eq!(other, Progress::default());
    }

    #[test]
    fn a_change_leaves_everything_else_as_it_was() {
        let file = file("write");
        std::fs::write(&file.path, utf16(BEFORE)).unwrap();
        file.set("test öne", "EotN", &[("Start", "3"), ("0002.json", "x")])
            .unwrap();
        file.set("Third", "EotN", &[("start", "1")]).unwrap();
        let expected = BEFORE
            .replace("start=2\r\n", "Start=3\r\n")
            .replace("|3|642|9\r\n", "|3|642|9\r\n0002.json=x\r\n")
            + "[Third | EotN]\r\nstart=1\r\n";
        assert_eq!(std::fs::read(&file.path).unwrap(), utf16(&expected));

        file.clear("Test Öne", "EotN").unwrap();
        let left = "[Test Two | EotN]\r\nstart=12\r\n[Third | EotN]\r\nstart=1\r\n";
        assert_eq!(std::fs::read(&file.path).unwrap(), utf16(left));
    }

    #[test]
    fn a_new_file_keeps_all_letters_of_a_name() {
        let file = file("new");
        assert_eq!(file.read("Nöbody", "EotN").unwrap(), Progress::default());
        file.resume_from("Nöbody", "EotN", 4).unwrap();
        let expected = "[Nöbody | EotN]\r\nstart=4\r\ncheckpoint=\r\n";
        assert_eq!(std::fs::read(&file.path).unwrap(), utf16(expected));
        assert_eq!(file.read("Nöbody", "EotN").unwrap().start(), 4);
    }

    #[test]
    fn an_old_file_with_one_byte_for_each_letter_is_read_too() {
        let file = file("old");
        std::fs::write(&file.path, b"[N\xF6body | EotN]\nstart = 7\n").unwrap();
        assert_eq!(file.read("Nöbody", "EotN").unwrap().start(), 7);
    }

    #[test]
    fn names_of_steps_cannot_break_the_file() {
        assert_eq!(
            key_of(Path::new("a/0001_X_[a]=b;c.json")),
            "0001_X_-a--b-c.json"
        );
    }
}
