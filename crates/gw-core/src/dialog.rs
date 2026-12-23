//! What the NPC says that the player talks to.

use crate::DialogId;

/// The dialog window of the game.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DialogWindow {
    /// Grows whenever the window is opened, closed or gets another option. A dialog after which it stays did nothing that could
    /// be seen.
    pub messages: u32,
    /// What can be chosen now. Empty if the window is closed.
    pub offers: Vec<DialogOffer>,
    /// The game gives the texts a moment after the window: false while some are still to come.
    pub complete: bool,
}

/// Something the player can choose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DialogOffer {
    pub id: DialogId,
    /// In the language of the game. `None` if it is not known.
    pub text: Option<String>,
}

/// The answers that the user has clicked, for recording.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DialogAnswers {
    /// How many there were since somebody has sent [`crate::Command::WatchDialogs`], which may have been another program.
    pub count: u32,
    /// The last of them, the oldest first. Never more than `count`.
    pub last: Vec<DialogId>,
}
