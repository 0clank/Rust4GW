//! What a running bot reports to the window.

use crate::DialogId;

/// Importance of a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Debug,
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A message for the log.
    Message { level: Level, text: String },
    /// The bot begins with one of its steps, counted from 1.
    Step {
        number: usize,
        total: usize,
        name: String,
    },
    /// An answer was sent to an NPC.
    DialogSent(DialogId),
    /// A chest was opened with a lockpick.
    ChestOpened,
    /// The bot waits because the user plays.
    Waiting,
    /// The bot goes on after the user played.
    GoingOn,
}
