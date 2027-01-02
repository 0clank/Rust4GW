//! Records what can be seen in a game client, for looking at a run later. It only reads: the only commands it sends ask the
//! game to tell what happens in fights and dialogs.
//!
//! [`Recorder`] writes a file with one JSON object for each line, see [`Entry`]. Whoever owns it calls [`Recorder::look`] every
//! [`EVERY`]. [`route`] makes a bot of what somebody plays by hand, and [`deaths`] says why somebody of the party has died. [`skills`]
//! writes the skills of the game to a file, [`world`] puts together what recordings tell about foes, and [`landscape`] reads the ground of all maps from the files of the game.

pub mod deaths;
mod entry;
mod ground;
pub mod landscape;
mod recorder;
pub mod route;
pub mod skills;
mod visits;
pub mod world;

pub use entry::{Entry, Ground, Heights, Offer, Place, Playing, Side, Stats, Ware, What, Worn};
pub use ground::GROUND_FOLDER;
pub use recorder::{EVERY, FOLDER, Recorder, worn};
pub use visits::VISITS_FOLDER;
