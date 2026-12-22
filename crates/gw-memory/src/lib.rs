//! Access to the game process. The only crate that knows addresses, patterns and injected code, and the only one with `unsafe`.

mod error;
pub mod fake;
pub mod inject;
mod memory;
pub mod process;
pub mod scan;

pub use error::MemoryError;
pub use memory::Memory;
