//! Typed functions of the game, on top of its memory and its commands.

pub mod agents;
pub mod builds;
pub mod client;
pub mod clients;
pub mod consumables;
pub mod crafting;
pub mod faction;
pub mod gold;
pub mod henchmen;
pub mod inventory;
pub mod item_stats;
pub mod items;
pub mod kits;
pub mod learning;
pub mod map;
pub mod npc;
pub mod orders;
pub mod party;
pub mod pathing;
pub mod place;
pub mod quests;
mod skill_table;
pub mod skills;
pub mod storage;
pub mod structures;
pub mod teams;
pub mod trade;
pub mod travel;
pub mod vanquish;
mod wait;
pub mod world_map;

#[cfg(test)]
mod testing;

pub use client::GameClient;
pub use clients::GameClients;
