//! Finds, counts and moves what the character carries.

use std::time::Duration;

use gw_core::{Bag, BagIndex, Command, Error, Item, ItemId, ModelId, Result, Session, WeaponSet};
use gw_data::ITEM_TYPES;

use crate::orders::change_weapon_set;
use crate::wait::{read_patiently, try_send};

/// How many bags the character has: the backpack, the belt pouch, two bags and the equipment pack.
///
/// The functions here take the number of bags that a bot may use, from the first one. This is the default of the original.
// BotsHub.au3: run.bags_count
pub const ALL_BAGS: u8 = 5;

/// How often something is asked of the game before it is an error.
const TRIES: u32 = 3;
const EFFECT_LIMIT: Duration = Duration::from_secs(2);
const LOOK_AGAIN: Duration = Duration::from_millis(100);
// WarSupplyKeiran.au3: SwitchToKeiranBowToEnterQuest
const CHANGE_PAUSE: Duration = Duration::from_millis(200);

/// The bags that are there, out of these. In outposts also those of the storage chest.
pub fn bags(session: &Session, which: impl IntoIterator<Item = BagIndex>) -> Result<Vec<Bag>> {
    let mut bags = Vec::new();
    for index in which {
        bags.extend(read_patiently(session, || session.bag(index))?);
    }
    Ok(bags)
}

/// The first bags of the character.
pub fn carried_bags(session: &Session, count: u8) -> Result<Vec<Bag>> {
    bags(session, BagIndex::carried().take(count.into()))
}

/// Empty slots in the first bags of the character. The equipment pack counts too, if it is one of them, although it does not
/// take everything.
// Utils-Storage.au3: CountSlots
pub fn free_slots(session: &Session, count: u8) -> Result<usize> {
    let bags = carried_bags(session, count)?;
    Ok(bags.iter().map(|bag| bag.free.len()).sum())
}

/// An item of this model in the first bags. With several, the last one.
// Utils-Storage.au3: FindInInventory, FindInStorages
pub fn find_carried(session: &Session, model: ModelId, count: u8) -> Result<Option<Item>> {
    Ok(last_of(carried_bags(session, count)?, model))
}

pub(crate) fn last_of(bags: Vec<Bag>, model: ModelId) -> Option<Item> {
    let mut items = bags.into_iter().flat_map(|bag| bag.items).rev();
    items
        .find(|(_, item)| item.model == model)
        .map(|(_, item)| item)
}

/// Pieces of this model in the first bags.
// Utils-Storage.au3: CountTheseItems
pub fn count_carried(session: &Session, model: ModelId, count: u8) -> Result<u32> {
    let bags = carried_bags(session, count)?;
    let items = bags.iter().flat_map(|bag| &bag.items);
    Ok(items
        .filter(|(_, item)| item.model == model)
        .map(|(_, item)| item.quantity)
        .sum())
}

/// Sends a command until `is_done`, up to three times. [`Error::CommandLost`] if nothing came of it.
pub(crate) fn send_until(
    session: &Session,
    what: &str,
    command: &Command,
    mut is_done: impl FnMut() -> Result<bool>,
) -> Result<()> {
    for _ in 0..TRIES {
        try_send(session, command.clone())?;
        // A slow answer must not look like a lost command
        let limit = EFFECT_LIMIT + 2 * session.ping().unwrap_or_default();
        match session.wait_until(what, limit, LOOK_AGAIN, &mut is_done) {
            Err(Error::Timeout { .. }) => {}
            result => return result,
        }
    }
    Err(Error::CommandLost(what.to_owned()))
}

/// Changes to a weapon set and puts an item of this model into it, if it is not there yet. False if the character has none with
/// it.
// WarSupplyKeiran.au3: SetupWarSupplyFarm, GWA2.au3: IsItemEquippedInWeaponSlot, EquipItemByModelID. They do not check whether
// it worked
pub fn equip(session: &Session, model: ModelId, set: WeaponSet) -> Result<bool> {
    let is_there = || -> Result<bool> {
        let item = session.equipped_item(model)?;
        Ok(item.is_some_and(|item| item.equipped & (1 << (set.number() - 1)) != 0))
    };
    let what = format!("equipping item {}", model.0);
    for _ in 0..TRIES {
        change_weapon_set(session, set)?;
        session.sleep_with_ping(CHANGE_PAUSE)?;
        if read_patiently(session, is_there)? {
            return Ok(true);
        }
        let item = match find_carried(session, model, ALL_BAGS)? {
            None => read_patiently(session, || session.equipped_item(model))?,
            found => found,
        };
        let Some(item) = item else {
            return Ok(false);
        };
        try_send(session, Command::EquipItem(item.id))?;
        // Then both again, as the change of the weapon set may be what was lost
        let limit = EFFECT_LIMIT + 2 * session.ping().unwrap_or_default();
        match session.wait_until(&what, limit, LOOK_AGAIN, is_there) {
            Err(Error::Timeout { .. }) => {}
            result => return result.map(|()| true),
        }
    }
    Err(Error::CommandLost(what))
}

/// Puts an item into a slot. What is there takes its place.
// GWA2.au3: MoveItem, which does not check whether it worked
pub fn move_item(session: &Session, item: ItemId, to: &Bag, slot: u8) -> Result<()> {
    let command = Command::MoveItem {
        item,
        bag: to.id,
        slot,
    };
    send_until(session, "moving an item", &command, || {
        let bag = session.bag(to.index)?;
        let items = bag.into_iter().flat_map(|bag| bag.items);
        Ok(items
            .into_iter()
            .any(|(at, there)| at == slot && there.id == item))
    })
}

// GWA2_ID_Items.au3: ARMOR_TYPES_ARRAY, WEAPON_TYPES_ARRAY
const ARMOUR: [&str; 5] = [
    "TYPE_FOOT_ARMOR",
    "TYPE_CHEST_ARMOR",
    "TYPE_HAND_ARMOR",
    "TYPE_HEADGEAR_ARMOR",
    "TYPE_LEG_ARMOR",
];
const WEAPONS: [&str; 11] = [
    "TYPE_AXE",
    "TYPE_BOW",
    "TYPE_OFFHAND",
    "TYPE_HAMMER",
    "TYPE_WAND",
    "TYPE_SHIELD",
    "TYPE_STAFF",
    "TYPE_SWORD",
    "TYPE_DAGGER",
    "TYPE_SCYTHE",
    "TYPE_SPEAR",
];

fn is_type(item: &Item, types: &[&str]) -> bool {
    let mut types = types.iter();
    types.any(|name| ITEM_TYPES.id(name).is_some_and(|kind| kind.0 == item.kind))
}

/// Whether it is worn. Armour that only serves for salvage is not.
// Utils-Storage.au3: IsArmor
pub fn is_armour(item: &Item) -> bool {
    is_type(item, &ARMOUR)
}

/// Moves weapons and armour from the bags to the equipment pack, as far as there is room. Returns how many.
///
/// One that does not move is left where it is.
// Utils-Storage.au3: MoveItemsToEquipmentBag
pub fn fill_equipment_pack(session: &Session) -> Result<usize> {
    let mut all = carried_bags(session, ALL_BAGS)?;
    let Some(pack) = all.pop_if(|bag| bag.index == BagIndex::EQUIPMENT_PACK) else {
        return Ok(0);
    };
    let items = all.iter().rev().flat_map(|bag| &bag.items);
    let equipment = items.filter(|(_, item)| is_armour(item) || is_type(item, &WEAPONS));
    let mut moved = 0;
    for ((_, item), slot) in equipment.zip(&pack.free) {
        match move_item(session, item.id, &pack, *slot) {
            Ok(()) => moved += 1,
            Err(Error::CommandLost(_)) => {
                session.warn(format!(
                    "Item {} does not go into the equipment pack",
                    item.model.0
                ));
            }
            Err(error) => return Err(error),
        }
    }
    Ok(moved)
}

/// Whether the player carries something in both hands.
// CampaignStory.au3: CampaignStoryHasBundle
pub fn has_bundle(session: &Session) -> Result<bool> {
    Ok(session.player()?.weapon_type == 0)
}

/// Puts down what the player carries in both hands. Does nothing if there is nothing.
// GWA2.au3: DropBundle
pub fn drop_bundle(session: &Session) -> Result<()> {
    if !read_patiently(session, || has_bundle(session))? {
        return Ok(());
    }
    let is_done = || has_bundle(session).map(|has| !has);
    send_until(
        session,
        "putting down a bundle",
        &Command::DropBundle,
        is_done,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wait::tests::{count, play};
    use gw_core::{MapId, Position};
    use gw_sim::{Map, Scenario, Stuff, Value, ms};

    const CUPCAKE: ModelId = ModelId(22269);
    // GWA2_ID_Items.au3: ID_TYPE_SWORD, ID_TYPE_LEG_ARMOR
    const SWORD: u32 = 27;
    const LEGS: u32 = 19;

    fn field() -> Map {
        Map::explorable(MapId(200), Position::new(0.0, 0.0))
    }

    fn bag(index: u8) -> BagIndex {
        BagIndex::new(index).unwrap()
    }

    #[test]
    fn counts_only_in_the_bags_it_may_use() {
        let sim = Scenario::new(field())
            .bag(bag(1), 1)
            .bag(bag(2), 3)
            .carries(Stuff::new(CUPCAKE))
            .carries(Stuff::new(CUPCAKE))
            .stores(Stuff::new(CUPCAKE))
            .start();
        let session = play(&sim);
        assert_eq!(count_carried(&session, CUPCAKE, ALL_BAGS), Ok(2));
        assert_eq!(count_carried(&session, CUPCAKE, 1), Ok(1));
        assert_eq!(free_slots(&session, ALL_BAGS), Ok(2));
        assert_eq!(free_slots(&session, 1), Ok(0));
        // The last one
        let found = find_carried(&session, CUPCAKE, ALL_BAGS).unwrap().unwrap();
        let second = session.bag(bag(2)).unwrap().unwrap();
        assert_eq!(found, second.items[0].1);
    }

    #[test]
    fn bags_that_cannot_be_read_do_not_look_empty() {
        let sim = Scenario::new(field()).carries(Stuff::new(CUPCAKE)).start();
        sim.world(|world| world.unreadable(Value::Bags, ms(3_000)));
        assert_eq!(count_carried(&play(&sim), CUPCAKE, ALL_BAGS), Ok(1));
        sim.world(|world| world.unreadable(Value::Bags, ms(60_000)));
        let error = count_carried(&play(&sim), CUPCAKE, ALL_BAGS).unwrap_err();
        assert!(error.is_passing());
    }

    #[test]
    fn weapons_and_armour_go_to_the_equipment_pack_while_there_is_room() {
        let sim = Scenario::new(field())
            .bag(BagIndex::EQUIPMENT_PACK, 2)
            .carries(Stuff::new(ModelId(1)).kind(SWORD))
            .carries(Stuff::new(CUPCAKE).kind(9))
            .carries(Stuff::new(ModelId(2)).kind(LEGS))
            .carries(Stuff::new(ModelId(3)).kind(SWORD))
            .start();
        sim.world(|world| world.lose_next_of(1, |c| matches!(c, Command::MoveItem { .. })));
        let session = play(&sim);
        assert_eq!(fill_equipment_pack(&session), Ok(2));
        let models = |index| -> Vec<u32> {
            let bag = session.bag(index).unwrap().unwrap();
            bag.items.iter().map(|(_, item)| item.model.0).collect()
        };
        assert_eq!(models(BagIndex::EQUIPMENT_PACK), [1, 2]);
        assert_eq!(models(bag(1)), [CUPCAKE.0, 3]);
    }

    #[test]
    fn a_move_that_never_works_is_a_lost_command() {
        let sim = Scenario::new(field()).carries(Stuff::new(CUPCAKE)).start();
        let is_move = |c: &Command| matches!(c, Command::MoveItem { .. });
        sim.world(|world| world.lose_next_of(99, is_move));
        let session = play(&sim);
        let pack = session.bag(bag(1)).unwrap().unwrap();
        let moved = move_item(&session, pack.items[0].1.id, &pack, 9);
        assert!(matches!(moved, Err(Error::CommandLost(_))), "{moved:?}");
        assert_eq!(count(&sim, is_move), 3);
    }

    #[test]
    fn a_weapon_goes_into_the_set_it_is_wanted_in_and_only_once() {
        let bow = Stuff::new(ModelId(35829)).kind(5);
        let sim = Scenario::new(field())
            .carries(Stuff::new(ModelId(1)).kind(SWORD))
            .carries(bow)
            .start();
        let session = play(&sim);
        let four = WeaponSet::new(4).unwrap();
        let is_equip = |c: &Command| matches!(c, Command::EquipItem(_));
        // The change of the set is lost, so that it goes into the wrong one first
        sim.world(|world| world.lose_next(1));
        assert_eq!(equip(&session, ModelId(35829), four), Ok(true));
        let item = session.equipped_item(ModelId(35829)).unwrap().unwrap();
        assert_eq!(item.equipped, 0b1001);
        assert_eq!(count(&sim, is_equip), 2);

        assert_eq!(equip(&session, ModelId(35829), four), Ok(true));
        assert_eq!(count(&sim, is_equip), 2);
        assert_eq!(equip(&session, CUPCAKE, four), Ok(false));

        sim.world(|world| world.lose_next_of(99, is_equip));
        let lost = equip(&session, ModelId(1), four);
        assert!(matches!(lost, Err(Error::CommandLost(_))), "{lost:?}");
    }

    #[test]
    fn a_bundle_is_put_down_even_if_the_command_is_lost_once() {
        let keg = Stuff::new(ModelId(5)).bundle();
        let sim = Scenario::new(field().item(Position::new(0.0, 0.0), keg)).start();
        let session = play(&sim);
        drop_bundle(&session).unwrap();
        assert_eq!(count(&sim, |c| *c == Command::DropBundle), 0);

        let agent = sim.world(|world| world.items_on_ground())[0].agent.unwrap();
        session.send(Command::PickUp(agent)).unwrap();
        session.sleep(ms(1_000)).unwrap();
        assert_eq!(has_bundle(&session), Ok(true));
        sim.world(|world| world.lose_next(1));
        drop_bundle(&session).unwrap();
        assert_eq!(has_bundle(&session), Ok(false));
        assert_eq!(count(&sim, |c| *c == Command::DropBundle), 2);
    }
}
