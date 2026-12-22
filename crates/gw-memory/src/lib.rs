//! Access to the game process. The only crate that knows addresses, patterns and injected code, and the only one with `unsafe`.

pub mod inject;
pub mod process;
pub mod scan;
