//! `gw.items`: what the character carries, and what lies on the ground.

use std::time::Duration;

use gw_api::inventory::{self, ALL_BAGS};
use gw_core::range;
use gw_engine::farm;
use pyo3::prelude::*;

use super::agents::Agent;
use super::values::{AgentArgument, Callback, Item, Seconds};
use super::{Play, with};

/// Does something with the [`gw_engine::Looter`] of the run, which picks up and opens chests now, whatever the file says.
/// The script may use it too in the meantime.
fn with_looter<T>(
    play: &Play,
    work: impl FnOnce(&mut gw_engine::Looter) -> gw_core::Result<T>,
) -> gw_core::Result<T> {
    let mut looter = play.looter.borrow().clone();
    looter.loot = true;
    looter.chests = true;
    let result = work(&mut looter);
    play.looter.replace(looter);
    result
}

/// Items in the bags and on the ground, and chests.
#[pymodule(submodule)]
pub mod items {
    use super::*;

    /// Pieces of an item in the bags of the character.
    #[pyfunction]
    fn count_carried(item: Item) -> PyResult<u32> {
        with(|play| inventory::count_carried(&play.session, item.0, ALL_BAGS))
    }

    /// Empty slots in the bags of the character.
    #[pyfunction]
    fn free_slots() -> PyResult<usize> {
        with(|play| inventory::free_slots(&play.session, ALL_BAGS))
    }

    /// Uses one piece of an item. False if there is none. Raises CommandLost if nothing came of it.
    #[pyfunction]
    fn use_item(item: Item) -> PyResult<bool> {
        with(|play| gw_api::consumables::use_item(&play.session, item.0, ALL_BAGS))
    }

    /// Picks up what the user's loot settings want, this far away. Foes do not interrupt it.
    #[pyfunction]
    #[pyo3(signature = (range = range::COMPASS))]
    fn pick_up_items(range: f32) -> PyResult<()> {
        with(|play| {
            with_looter(play, |looter| looter.pick_up_items(&play.session, range)).map(|_| ())
        })
    }

    /// Items on the ground that the player may pick up, the nearest first. With an item only those.
    #[pyfunction]
    #[pyo3(signature = (item = None))]
    fn on_ground(item: Option<Item>) -> PyResult<Vec<Agent>> {
        with(|play| {
            let items = farm::items_on_ground(&play.session, item.map(|item| item.0))?;
            Ok(items.into_iter().map(Agent).collect())
        })
    }

    /// Picks up one item from the ground, whatever the user's loot settings say. False if it still lies there in the end.
    #[pyfunction]
    #[pyo3(signature = (agent, timeout = Seconds(Duration::from_secs(20))))]
    fn pick_up(agent: AgentArgument, timeout: Seconds) -> PyResult<bool> {
        with(|play| farm::pick_up(&play.session, agent.0, timeout.0.min(play.time_left())))
    }

    /// Opens the chests this far away, 2500 at most, and picks up what falls out. Gives their number. `while_walking()` is
    /// called before each step.
    #[pyfunction]
    #[pyo3(signature = (range = range::EARSHOT, while_walking = None))]
    fn open_chests(range: f32, while_walking: Option<Py<PyAny>>) -> PyResult<u32> {
        let call = Callback::new(while_walking);
        call.run(|play| {
            with_looter(play, |looter| {
                farm::open_chests(looter, &play.session, range, &mut || call.call())
            })
        })
    }
}
