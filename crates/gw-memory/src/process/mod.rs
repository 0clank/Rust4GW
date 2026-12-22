//! Finds the game clients and opens them, for reading only.

#[cfg(windows)]
mod client;
#[cfg(not(windows))]
#[path = "no_client.rs"]
mod client;
mod inspect;
mod regions;

pub use client::{Process, list, tick_count};
pub use inspect::{character_name, is_modified_by_autoit};
pub use regions::Regions;
