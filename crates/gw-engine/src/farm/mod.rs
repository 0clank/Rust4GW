//! Single steps for bots with their own logic: the scripts put them together, and what needs exact timing is done here.
//!
//! None of them fights by itself, except for the one skill it is told to use. A change of the map ends each with
//! [`Error::NotLoaded`].

mod foes;
mod picking;
mod running;
mod skills;
mod unstuck;

pub use foes::{foes, has_condition, is_enchanted, is_hexed, middle_of_foes, other_players};
pub use picking::{
    closed_chests, items_on_ground, open_chests, pick_up, pick_up_dungeon_keys, pick_up_items,
};
pub use running::{
    ThroughOptions, WayOut, aggro, approach, enter_mission, leave_outpost, run_through, run_to,
    use_object,
};
pub use skills::{
    force_skill, start_skill, use_hero_skill, use_skill, use_skill_with, use_when_recharged,
};
pub use unstuck::Unstuck;

use foes::foes_among;

use gw_core::{Error, Result, Session};

use crate::watch::{self, Halt, Watch};

/// Does something that makes no sense any more on another map.
fn here<T>(session: &Session, work: impl FnOnce(&Watch) -> watch::Result<T>) -> Result<T> {
    let result = Watch::start(session).and_then(|watch| work(&watch));
    result.map_err(|halt| match halt {
        // Only a walker is cut short
        Halt::MapChanged | Halt::CutShort => Error::NotLoaded,
        Halt::Error(error) => error,
    })
}
