//! Finds the game clients and opens them. Only a command makes one writable.

#[cfg(windows)]
mod client;
#[cfg(not(windows))]
#[path = "no_client.rs"]
mod client;
mod inspect;
mod regions;
#[cfg(windows)]
mod threads;

pub use client::{Process, list, tick_count};
pub use inspect::{character_name, is_modified_by_autoit};
pub use regions::Regions;
