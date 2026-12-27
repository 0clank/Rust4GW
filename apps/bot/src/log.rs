//! What a bot said, for one client.

use std::collections::VecDeque;
use std::time::Duration;

use gw_core::Level;

/// Older lines are dropped: a bot may run for days.
const MOST_LINES: usize = 5_000;

/// What a line is about, for its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Something the bot says.
    Message(Level),
    /// A run begins.
    Begin,
    Step,
    /// An answer to an NPC.
    Answer,
    /// The user and the bot take turns.
    Turn,
    Finished,
    Stopped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// Time since the bot began.
    pub at: Duration,
    pub kind: Kind,
    pub text: String,
}

#[derive(Debug, Default)]
pub struct Log {
    lines: VecDeque<Line>,
    dropped: usize,
}

impl Log {
    pub fn add(&mut self, at: Duration, kind: Kind, text: impl Into<String>) {
        if self.lines.len() == MOST_LINES {
            self.lines.pop_front();
            self.dropped += 1;
        }
        self.lines.push_back(Line {
            at,
            kind,
            text: text.into(),
        });
    }

    pub fn get(&self, index: usize) -> Option<&Line> {
        self.lines.get(index)
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// How many lines are gone from the beginning.
    pub fn dropped(&self) -> usize {
        self.dropped
    }

    /// All lines, to paste them somewhere.
    pub fn to_text(&self) -> String {
        let lines = self.lines.iter();
        let lines = lines.map(|line| format!("{} {}\n", clock(line.at), line.text));
        lines.collect()
    }

    #[cfg(test)]
    pub fn texts(&self) -> Vec<&str> {
        self.lines.iter().map(|line| line.text.as_str()).collect()
    }
}

/// `4:07`, or `1:04:07` from an hour on.
pub fn clock(time: Duration) -> String {
    let seconds = time.as_secs();
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}
