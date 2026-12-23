//! Records what can be seen in a game client, for looking at a run later. It only reads and never sends anything.
//!
//! [`Recorder`] writes a file with one JSON object for each line, see [`Entry`]. Whoever owns it calls [`Recorder::look`] every
//! [`EVERY`]. [`route`] makes a bot of what somebody plays by hand. [`skills`] writes the skills of the game to a file, and
//! [`world`] puts together what recordings tell about foes.

mod entry;
mod recorder;
pub mod route;
pub mod skills;
pub mod world;

pub use entry::{Entry, Ground, Place, Playing, Side, Stats, What, Worn};
pub use recorder::{EVERY, FOLDER, Recorder};
