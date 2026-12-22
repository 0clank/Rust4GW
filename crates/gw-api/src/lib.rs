//! Typed functions of the game, on top of its memory and its commands.

pub mod agents;
pub mod client;
pub mod clients;
pub mod map;
pub mod npc;
pub mod party;
pub mod skills;
pub mod structures;

#[cfg(test)]
mod testing;

pub use client::GameClient;
pub use clients::GameClients;
