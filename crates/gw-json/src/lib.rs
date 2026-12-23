//! JSON bots and campaign steps: read, checked, and only then played.
//!
//! [`read_file`] gives a [`File`] in which everything is known to be valid, or every [`Mistake`] in it. Nothing here needs the
//! game. [`File::not_built_yet`] says what is valid but cannot be played by this version. [`JsonBot`] plays the rest.

mod built;
mod check;
pub mod format;
pub mod inventory;
pub mod loot;
mod mistake;
mod play;
pub mod teams;
pub mod template;
#[cfg(test)]
mod tests;

pub use check::{File, read_file, read_text};
pub use format::{Action, ActionKind, Bot, Content, Fight, Step};
pub use mistake::Mistake;
pub use play::{Choices, JsonBot};
