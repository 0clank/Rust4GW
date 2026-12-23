//! How a bot file becomes something that can be played.

use std::sync::Arc;

use gw_core::Bot;
use gw_json::{Choices, File, JsonBot, Mistake};
use gw_python::Program;

/// Turns a bot file into something that can be played, or says what in it cannot be played.
pub type MakeBot = dyn Fn(&File, Choices) -> Result<Box<dyn Bot>, Vec<Mistake>> + Send + Sync;

/// Plays bot files. The window has exactly one, made in `main`.
#[derive(Clone)]
pub struct Player {
    /// Called on the worker, for a file without mistakes.
    pub make: Arc<MakeBot>,
    /// False: it may only be used on the simulated game.
    pub plays_real_game: bool,
    /// Plays Python bots. `None` if it is not there: everything else works without it.
    pub python: Option<Program>,
}

/// Plays JSON bots, and Python bots if the program for them lies next to this one.
pub fn with_python() -> Player {
    let program = std::env::current_exe().unwrap_or_default();
    Player {
        python: program.parent().and_then(Program::in_folder),
        ..json()
    }
}

/// Plays JSON bots.
pub fn json() -> Player {
    Player {
        make: Arc::new(|file, choices| Ok(Box::new(JsonBot::new(file, choices)?))),
        // docs/decisions.md, 44: not before the commands were tried there
        plays_real_game: false,
        python: None,
    }
}
