//! Behaviour shared by all bots. Uses the game only through `gw-core`, and does not know whether it is real.

pub mod combat;
pub mod movement;
pub mod stuck;
pub mod survival;
pub mod targets;
