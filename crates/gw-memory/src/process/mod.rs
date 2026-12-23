//! Finds the game clients and opens them. Only a command makes one writable.

#[cfg(windows)]
mod client;
#[cfg(not(windows))]
#[path = "no_client.rs"]
mod client;
mod inspect;
#[cfg(any(windows, test))]
mod login;
mod regions;
#[cfg(any(windows, test))]
mod second;
#[cfg(windows)]
mod start;
#[cfg(windows)]
mod threads;
#[cfg(windows)]
mod window;

pub use client::{Process, list, tick_count};
#[cfg(not(windows))]
pub use client::{flash, start};
pub use inspect::{character_name, is_modified_by_autoit};
pub use regions::Regions;
#[cfg(windows)]
pub use start::start;
#[cfg(windows)]
pub use window::flash;
