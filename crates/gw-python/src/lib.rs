//! What the window needs to have Python bots played by the program `gw-python`: [`Program`] starts and stops it, and [`lines`]
//! is what the two say to each other. Nothing in this library needs Python.
//!
//! The program itself is in `main.rs`. It is only built with the feature `interpreter`, see `docs/python.md`.

pub mod lines;
mod program;

pub use lines::{Played, Said, Start, Told};
pub use program::Program;

use gw_json::format::Play;
use gw_json::{Content, File, Mistake};

/// Name of the script if the file is a Python bot.
pub fn script(file: &File) -> Option<&str> {
    match &file.content {
        Content::Bot(bot) => match &bot.play {
            Play::Script(script) => Some(script),
            Play::Actions(_) | Play::Planned | Play::CampaignStep { .. } => None,
        },
        Content::Step(_) => None,
    }
}

/// Everything in the file of a Python bot that cannot be played yet, even with the program.
pub fn not_built_yet(file: &File) -> Vec<Mistake> {
    let mut parts = file.not_built_yet();
    // This one is built: here
    parts.retain(|part| part.place != "script");
    parts
}
