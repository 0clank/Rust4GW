//! Reads a file and finds all mistakes in it before anything happens in the game.

mod action;
mod bot;
pub(crate) mod reader;

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::Value;

use crate::format::{Content, Step, StepPlay, Written};
use crate::mistake::{Lines, Mistake};
use reader::{Fields, Node, Reader};

/// A file without mistakes.
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub path: PathBuf,
    pub content: Content,
    /// The time for which it was read.
    pub(crate) read_at: SystemTime,
    pub(crate) lines: Lines,
}

/// Reads and checks a bot or a campaign step.
///
/// `now` decides which version of a town is meant during festivals: read a file again before a run.
pub fn read_file(path: &Path, now: SystemTime) -> Result<File, Vec<Mistake>> {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            let folder = path.parent().unwrap_or(Path::new(""));
            read(&text, path, Some(folder), now)
        }
        Err(error) => Err(vec![Mistake {
            file: path.into(),
            line: None,
            place: String::new(),
            reason: format!("cannot be read: {error}"),
        }]),
    }
}

/// Same for a text that does not have to be saved. `path` is only for the messages, so a script is not looked for.
pub fn read_text(text: &str, path: &Path, now: SystemTime) -> Result<File, Vec<Mistake>> {
    read(text, path, None, now)
}

fn read(
    text: &str,
    path: &Path,
    folder: Option<&Path>,
    now: SystemTime,
) -> Result<File, Vec<Mistake>> {
    let mistake = |line, place: String, reason| Mistake {
        file: path.into(),
        line: Some(line),
        place,
        reason,
    };
    // Some editors put it in front
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let parsed = serde_json::from_str(text).and_then(|value| Ok((value, Lines::of(text)?)));
    let (value, lines): (Value, _) = match parsed {
        Ok(parsed) => parsed,
        Err(error) => {
            let reason = format!("is not valid JSON: {error}");
            return Err(vec![mistake(error.line().max(1), String::new(), reason)]);
        }
    };
    let mut reader = Reader::new(now, folder);
    for place in &lines.repeated {
        reader.report(place, "is there more than once");
    }
    let content = content(&mut reader, Node::root(value));
    match content {
        Some(content) if reader.mistakes.is_empty() => Ok(File {
            path: path.into(),
            content,
            read_at: now,
            lines,
        }),
        _ => {
            let mut mistakes: Vec<_> = reader
                .mistakes
                .into_iter()
                .map(|(place, reason)| mistake(lines.line(&place), place, reason))
                .collect();
            mistakes.sort_by_key(|mistake| mistake.line);
            Err(mistakes)
        }
    }
}

/// Newest version of both formats.
const VERSION: u32 = 1;

fn content(r: &mut Reader, root: Node) -> Option<Content> {
    let mut fields = r.object(root)?;
    let is_step = r.need(&mut fields, "format", |r, node| {
        let formats = [("BotsHub bot", false), ("BotsHub campaign step", true)];
        r.one_of(node, &formats)
    })?;
    let version = |r: &mut Reader, node| r.whole(node, 1, u32::MAX);
    let version = if is_step {
        // CampaignStory.au3: CampaignStoryLoad takes a step without a version
        r.maybe(&mut fields, "version", version)
    } else {
        r.need(&mut fields, "version", version)
    };
    if version.is_some_and(|version| version > VERSION) {
        // Everything new in it would look like a mistake
        r.report("version", "is newer than this program: update Rust4GW");
        return None;
    }
    if is_step {
        step(r, fields).map(Content::Step)
    } else {
        r.bot_with_variants(fields)
            .map(|bot| Content::Bot(Box::new(bot)))
    }
}

// CampaignStory.au3: CampaignStoryLoad
fn step(r: &mut Reader, mut fields: Fields) -> Option<Step> {
    let name = r.maybe(&mut fields, "name", Reader::text);
    let note = r.maybe(&mut fields, "note", Reader::text);
    let play = if let Some(node) = fields.take("bot") {
        r.bot_file(node).map(StepPlay::Bot)
    } else if let Some(node) = fields.take("by_hand") {
        r.some(node, Reader::text).map(StepPlay::ByHand)
    } else if let Some(node) = fields.take("as_second_class") {
        let index = r.whole(node, 1, u32::MAX);
        index.map(StepPlay::AsSecondClass)
    } else {
        written(r, &mut fields).map(StepPlay::Written)
    };
    r.finish(fields);
    Some(Step {
        name,
        note,
        play: play?,
    })
}

fn written(r: &mut Reader, fields: &mut Fields) -> Option<Written> {
    let start = r.need(fields, "start", Reader::map);
    let optional = r.maybe(fields, "optional", Reader::flag);
    let opens = r.maybe(fields, "opens", Reader::map);
    let needs = r.maybe(fields, "needs", |r, node| r.some(node, Reader::hero_name));
    let actions = r.need(fields, "actions", |r, node| {
        r.some(node, Reader::step_action)
    });
    Some(Written {
        start: start?,
        optional: optional.unwrap_or(false),
        opens,
        needs: needs.unwrap_or_default(),
        actions: actions?,
    })
}
