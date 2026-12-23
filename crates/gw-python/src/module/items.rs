//! `gw.items`: what the character carries, and what lies on the ground.

use std::time::Duration;

use gw_api::consumables::Saved;
use gw_api::inventory::{self, ALL_BAGS};
use gw_core::{Command, Error, range};
use gw_engine::{Exceptions, Purchase, farm};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use super::agents::Agent;
use super::values::{AgentArgument, Callback, Item, Point, Rarity, Seconds, weapon_set};
use super::{Play, Refused, enter, read, with, with_supplies};

const DROP_PAUSE: Duration = Duration::from_millis(500);

/// Does something with the [`gw_engine::Looter`] of the run, which picks up and opens chests now, whatever the file says.
/// The script may use it too in the meantime.
fn with_looter<T>(
    play: &Play,
    exceptions: Exceptions,
    work: impl FnOnce(&mut gw_engine::Looter) -> gw_core::Result<T>,
) -> gw_core::Result<T> {
    let mut looter = play.looter.borrow().clone();
    looter.loot = true;
    looter.chests = true;
    looter.exceptions = exceptions;
    let result = work(&mut looter);
    looter.exceptions = Exceptions::default();
    play.looter.replace(looter);
    result
}

pub(super) fn exceptions(leave: Vec<Rarity>, also: Vec<Item>) -> Exceptions {
    Exceptions {
        leave: leave.into_iter().map(|rarity| rarity.0).collect(),
        also: also.into_iter().map(|item| item.0).collect(),
    }
}

/// As for all consumables: the run goes on if one cannot be used.
fn go_on_without(play: &Play, used: gw_core::Result<bool>) -> gw_core::Result<bool> {
    match used {
        Err(error @ (Error::Failed(_) | Error::CommandLost(_))) => {
            play.session.warn(error.to_string());
            Ok(false)
        }
        result => result,
    }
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

    /// Gold that the character carries. Not what is in the storage chest.
    #[pyfunction]
    fn gold() -> PyResult<u32> {
        with(|play| Ok(read(&play.session, |session| session.gold())?.carried))
    }

    /// Gold in the storage chest.
    #[pyfunction]
    fn stored_gold() -> PyResult<u32> {
        with(|play| Ok(read(&play.session, |session| session.gold())?.stored))
    }

    /// Buys a basic material from the trader of the town, until the character has `amount` pieces, for `gold` at most. The gold
    /// comes out of the storage chest, and what is left of it goes back. Gives how many pieces were bought. Raises Refused if
    /// only the user can help: too little gold, a price that is too high, no room, or no trader here.
    #[pyfunction]
    fn buy_material(material: Item, amount: u32, gold: u32) -> PyResult<u32> {
        let purchase = Purchase {
            material: material.0,
            amount,
            gold,
        };
        let play = enter()?;
        let bought = gw_engine::buy_material(&play.session, &purchase);
        bought.map_err(|error| match error {
            Error::Refused(why) => Refused::new_err(why),
            error => play.raise(error),
        })
    }

    /// Takes a basic material out of the storage chest, until the character has `amount` pieces. They come in stacks, so there
    /// can be some more. Gives how many came. Only in outposts.
    #[pyfunction]
    fn take_from_storage(material: Item, amount: u32) -> PyResult<u32> {
        with(|play| gw_engine::take_from_storage(&play.session, material.0, amount))
    }

    /// Uses one piece of an item. False if there is none. Raises CommandLost if nothing came of it.
    #[pyfunction]
    fn use_item(item: Item) -> PyResult<bool> {
        with(|play| gw_api::consumables::use_item(&play.session, item.0, ALL_BAGS))
    }

    /// Asks for the bonus items of the account with `/bonus`, and does not wait. Nothing comes if the account has none.
    #[pyfunction]
    fn ask_for_bonus_items() -> PyResult<()> {
        with(|play| play.session.send(Command::BonusItems))
    }

    /// Uses the consumables of `use` that are due, as the functions that walk or fight do. For scripts that only use
    /// `gw.move.start`.
    #[pyfunction]
    fn use_consumables() -> PyResult<()> {
        with_supplies(|_| Ok(()))
    }

    /// Saves some consumables of `use` for later: "conset" and "summoning_stone". They are not used until this is called again
    /// without them.
    #[pyfunction]
    fn save_consumables(names: Vec<String>) -> PyResult<()> {
        let saved = names.iter().map(|name| match name.as_str() {
            "conset" => Ok(Saved::Conset),
            "summoning_stone" => Ok(Saved::SummoningStone),
            other => Err(PyValueError::new_err(format!(
                "\"conset\" and \"summoning_stone\" can be saved, not {other:?}"
            ))),
        });
        let saved = saved.collect::<PyResult<Vec<_>>>()?;
        with(|play| {
            play.consumables.borrow_mut().save(saved);
            Ok(())
        })
    }

    /// Uses items against the death penalty until nobody has one, if `use` has `morale` and the user permits it. False if
    /// somebody still has one.
    #[pyfunction]
    fn raise_morale() -> PyResult<bool> {
        with(|play| {
            let result = play.consumables.borrow().raise_morale(&play.session);
            go_on_without(play, result)
        })
    }

    /// Uses a Powerstone of Courage, which revives the party and takes away its death penalty, if `use` has `morale` and the
    /// user permits it. False if not, if there is none, or if nothing came of it.
    #[pyfunction]
    fn use_powerstone() -> PyResult<bool> {
        with(|play| {
            let result = play.consumables.borrow().use_powerstone(&play.session);
            go_on_without(play, result)
        })
    }

    /// Picks up the keys in sight, whatever the user's loot settings say. Whether the character carries one then that is no
    /// lockpick.
    #[pyfunction]
    fn pick_up_dungeon_keys() -> PyResult<bool> {
        with(|play| farm::pick_up_dungeon_keys(&play.session))
    }

    /// Goes to the lever, door or anything else nearest to a point, and uses it `times` times, a second apart. Raises Error if
    /// nothing is there.
    #[pyfunction]
    #[pyo3(signature = (at, times = 1))]
    fn use_object(at: Point, times: u32) -> PyResult<()> {
        with(|play| farm::use_object(&play.session, at.0, times))
    }

    /// Puts down what the player carries in both hands. Raises CommandLost if it still seems to carry something.
    #[pyfunction]
    fn drop_bundle() -> PyResult<()> {
        with(|play| {
            // At least once, as the bots of the original do: on a wurm the hands may not show it
            play.session.send(Command::DropBundle)?;
            play.session.sleep_with_ping(DROP_PAUSE)?;
            inventory::drop_bundle(&play.session)
        })
    }

    /// Changes to weapon set 1 to 4 and puts an item into it, if it is not there yet. False if the character has none. Raises
    /// CommandLost if nothing came of it.
    #[pyfunction]
    fn equip(item: Item, set: u8) -> PyResult<bool> {
        let set = weapon_set(set)?;
        with(|play| inventory::equip(&play.session, item.0, set))
    }

    /// Picks up what the user's loot settings want, this far away. Foes do not interrupt it. `while_walking()` is called before
    /// each step. Items of the rarities in `leave` stay there, and those in `also` are picked up in any case.
    #[pyfunction]
    #[pyo3(signature = (range = range::COMPASS, while_walking = None, leave = Vec::new(), also = Vec::new()))]
    fn pick_up_items(
        range: f32,
        while_walking: Option<Py<PyAny>>,
        leave: Vec<Rarity>,
        also: Vec<Item>,
    ) -> PyResult<()> {
        let call = Callback::new(while_walking);
        call.run(|play| {
            with_looter(play, exceptions(leave, also), |looter| {
                farm::pick_up_items(looter, &play.session, range, &mut || call.call())
            })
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

    /// Opens the chests this far away, and picks up what falls out. Gives their number. `while_walking()` is
    /// called before each step. `leave` and `also` are as for `pick_up_items`.
    #[pyfunction]
    #[pyo3(signature = (range = range::EARSHOT, while_walking = None, leave = Vec::new(), also = Vec::new()))]
    fn open_chests(
        range: f32,
        while_walking: Option<Py<PyAny>>,
        leave: Vec<Rarity>,
        also: Vec<Item>,
    ) -> PyResult<u32> {
        let call = Callback::new(while_walking);
        call.run(|play| {
            with_looter(play, exceptions(leave, also), |looter| {
                farm::open_chests(looter, &play.session, range, &mut || call.call())
            })
        })
    }

    /// Chests this far away from the player or from `around` that are still closed, the nearest first. Without those that
    /// `open_chests` has given up.
    #[pyfunction]
    #[pyo3(signature = (range = range::COMPASS, around = None))]
    fn chests(range: f32, around: Option<Point>) -> PyResult<Vec<Agent>> {
        with(|play| {
            let around = around.map(|at| at.0);
            let chests = with_looter(play, Exceptions::default(), |looter| {
                farm::closed_chests(looter, &play.session, range, around)
            })?;
            Ok(chests.into_iter().map(Agent).collect())
        })
    }
}
