//! Puts items into the storage chest. Only in outposts, where its panes can be read.

use std::time::Duration;

use gw_core::{Bag, BagIndex, Command, Error, Item, Result, Session};
use gw_data::ITEM_TYPES;
use gw_data::item_kinds::worth::material_slot;

use crate::inventory::{bags, move_item};
use crate::place::Place;
use crate::wait::try_send;

/// Pieces in a full stack.
// Utils-Storage.au3: StoreItemInXunlaiStorage
pub const FULL_STACK: u32 = 250;

const EFFECT_LIMIT: Duration = Duration::from_secs(2);
const LOOK_AGAIN: Duration = Duration::from_millis(100);

/// What came of storing an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use = "with `Full`, all or a part of the item is still in the bags"]
pub enum Stored {
    Done,
    /// There is no room for all of it.
    Full,
    /// Something else is in the slot now. Nothing was sent.
    Changed,
}

/// Stores an item: materials in their own slots, stacks on those that are there, and all else in the first empty slot.
// Utils-Storage.au3: StoreItemInXunlaiStorage, which goes on as if each move had worked
pub fn store(session: &Session, place: &Place) -> Result<Stored> {
    if !place.is_unchanged(session)? {
        return Ok(Stored::Changed);
    }
    let mut left = place.clone();
    if let Some(slot) = own_slot(&left.item)
        && let Some(pane) = bags(session, [BagIndex::MATERIALS])?.first()
        && move_onto(session, &mut left, pane, slot)?
    {
        return Ok(Stored::Done);
    }
    if left.item.is_stackable() && left.item.quantity < FULL_STACK {
        for pane in bags(session, BagIndex::storage())? {
            for (slot, there) in &pane.items {
                let fits = goes_with(&left.item, there) && there.quantity < FULL_STACK;
                if fits && move_onto(session, &mut left, &pane, *slot)? {
                    return Ok(Stored::Done);
                }
            }
        }
    }
    // The last look at the slots was before all of that
    let panes = bags(session, BagIndex::storage())?;
    let mut free = panes
        .iter()
        .filter_map(|pane| Some((pane, *pane.free.first()?)));
    let Some((pane, slot)) = free.next() else {
        return Ok(Stored::Full);
    };
    if left.now(session)?.as_ref() != Some(&left.item) {
        return Ok(Stored::Changed);
    }
    move_item(session, left.item.id, pane, slot)?;
    Ok(Stored::Done)
}

/// The slot of a material in the material storage.
// Utils-Storage.au3: IsMaterial, which asks for the type too
fn own_slot(item: &Item) -> Option<u8> {
    let is_material = ITEM_TYPES
        .id("TYPE_MATERIAL")
        .is_some_and(|kind| kind.0 == item.kind);
    material_slot(item.model).filter(|_| is_material)
}

/// Whether two stacks go together.
// Utils-Storage.au3: FindAllInStorages. The original only looks at the colour of dyes; here nothing may differ
fn goes_with(item: &Item, other: &Item) -> bool {
    let same = |a: &Item, b: &Item| {
        (a.model, a.kind, a.dye) == (b.model, b.kind, b.dye) && a.mods == b.mods
    };
    other.is_stackable() && same(item, other)
}

/// Moves a stack onto another one. True if nothing of it is left; otherwise `place` has what is. If nothing happens, as when
/// there is no room, it is left at that.
fn move_onto(session: &Session, place: &mut Place, to: &Bag, slot: u8) -> Result<bool> {
    let command = Command::MoveItem {
        item: place.item.id,
        bag: to.id,
        slot,
    };
    try_send(session, command)?;
    let limit = EFFECT_LIMIT + 2 * session.ping().unwrap_or_default();
    let has_moved = || place.has_shrunk(session);
    match session.wait_until("storing an item", limit, LOOK_AGAIN, has_moved) {
        Ok(()) | Err(Error::Timeout { .. }) => {}
        Err(error) => return Err(error),
    }
    match place.now(session)? {
        Some(now) if now.id == place.item.id => {
            place.item = now;
            Ok(false)
        }
        _ => Ok(true),
    }
}

/// Moves an item to an empty slot, and gives its new place. `None` if there is something else in its slot now.
pub fn move_to_free(
    session: &Session,
    place: &Place,
    to: impl IntoIterator<Item = BagIndex>,
) -> Result<Option<Place>> {
    let bags = bags(session, to)?;
    let mut free = bags
        .iter()
        .filter_map(|bag| Some((bag, *bag.free.first()?)));
    let Some((bag, slot)) = free.next() else {
        return Err(Error::Failed("there is no empty slot".to_owned()));
    };
    if !place.is_unchanged(session)? {
        return Ok(None);
    }
    move_item(session, place.item.id, bag, slot)?;
    Ok(Some(Place {
        bag: bag.index,
        slot,
        item: place.item.clone(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::place::places;
    use crate::wait::tests::play;
    use gw_core::{MapId, ModelId, Position};
    use gw_sim::{Map, Scenario, Sim, Stuff};

    const IRON: ModelId = ModelId(948);
    // GWA2_ID_Items.au3: ID_TYPE_MATERIAL
    const MATERIAL: u32 = 11;
    const DYE: ModelId = ModelId(146);
    const SWORD: ModelId = ModelId(399);

    fn town() -> Scenario {
        Scenario::new(Map::outpost(MapId(1), Position::default()))
    }

    fn store_first(sim: &Sim) -> Result<Stored> {
        let session = play(sim);
        let first = places(&session, BagIndex::carried())?.remove(0);
        store(&session, &first)
    }

    /// What is in the panes: number of the bag, slot and quantity.
    fn stored(sim: &Sim) -> Vec<(u8, u8, u32)> {
        let session = play(sim);
        let all = BagIndex::storage().chain([BagIndex::MATERIALS]);
        let places = places(&session, all).unwrap().into_iter();
        places
            .map(|place| (place.bag.number(), place.slot, place.item.quantity))
            .collect()
    }

    fn iron(count: u32) -> Stuff {
        Stuff::new(IRON).kind(MATERIAL).stack(count)
    }

    #[test]
    fn materials_go_to_their_own_slot_and_what_does_not_fit_goes_on() {
        let slot = material_slot(IRON).unwrap();
        let sim = town()
            .bag(BagIndex::MATERIALS, 38)
            .carries(iron(200))
            .start();
        assert_eq!(store_first(&sim), Ok(Stored::Done));
        assert_eq!(stored(&sim), [(6, slot, 200)]);

        let sim = town()
            .bag(BagIndex::MATERIALS, 38)
            .carries(iron(200))
            .carries(iron(100))
            .stores(iron(170))
            .start();
        for _ in 0..2 {
            assert_eq!(store_first(&sim), Ok(Stored::Done));
        }
        // 50 of the second 100 fit, then the stack takes the rest
        assert_eq!(stored(&sim), [(8, 1, 220), (6, slot, 250)]);
    }

    #[test]
    fn a_shield_with_the_id_of_a_material_is_none() {
        let shield = Stuff::new(IRON).kind(24);
        let sim = town().bag(BagIndex::MATERIALS, 38).carries(shield).start();
        assert_eq!(store_first(&sim), Ok(Stored::Done));
        assert_eq!(stored(&sim), [(8, 1, 1)]);
    }

    #[test]
    fn stacks_of_the_same_are_filled_up_first() {
        let dye = |dye, count| Stuff::new(DYE).dye(dye).stack(count);
        let sim = town()
            .bag(BagIndex::new(8).unwrap(), 4)
            .carries(dye(10, 30))
            .stores(dye(12, 1))
            .stores(dye(10, 240))
            .start();
        assert_eq!(store_first(&sim), Ok(Stored::Done));
        assert_eq!(stored(&sim), [(8, 1, 1), (8, 2, 250), (8, 3, 20)]);
    }

    #[test]
    fn a_full_storage_leaves_the_item_in_the_bag() {
        let sim = town()
            .bag(BagIndex::new(8).unwrap(), 1)
            .carries(Stuff::new(SWORD))
            .stores(Stuff::new(DYE))
            .start();
        assert_eq!(store_first(&sim), Ok(Stored::Full));
        assert_eq!(sim.commands(), []);
        assert_eq!(sim.world(|world| world.carried(SWORD)), 1);
    }

    #[test]
    fn only_the_item_that_was_seen_is_stored() {
        let sim = town().carries(Stuff::new(SWORD)).start();
        let session = play(&sim);
        let old = places(&session, BagIndex::carried()).unwrap().remove(0);
        sim.world(|world| world.replace_item(old.item.id, Stuff::new(SWORD)));
        assert_eq!(store(&session, &old), Ok(Stored::Changed));
        let moved = move_to_free(&session, &old, BagIndex::storage());
        assert_eq!(moved, Ok(None));
        assert_eq!(sim.commands(), []);
    }
}
