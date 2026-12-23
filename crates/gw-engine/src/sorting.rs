//! Puts the items in the bags in order.

use gw_api::inventory::{carried_bags, is_armour, move_item};
use gw_api::item_stats::weapon_name;
use gw_core::{Bag, BagIndex, Error, Item, Result, Session};
use gw_data::item_kinds::{ELITE_TOMES, REWARD_TROPHIES, TOMES, TROPHIES};
use gw_data::{ITEM_TYPES, ITEMS};

use crate::inventory_rules::is_any_consumable;
use crate::loot_rules::rarity_name;

/// Groups from here on stand at the end of the bags, the others at the begin.
const FROM_THE_END: u8 = 7;

// Utils-Storage.au3: SortInventory, with the numbers in its first comment
fn group(item: &Item) -> u8 {
    let is_type = |name| ITEM_TYPES.id(name).is_some_and(|kind| kind.0 == item.kind);
    let model = item.model;
    if weapon_name(item).is_some() {
        match rarity_name(item) {
            Some("Blue") => 12,
            Some("Purple") => 13,
            Some("Gold") => 14,
            Some("Green") => 15,
            // For other colours, the original takes the group of the item before
            _ => 11,
        }
    } else if is_type("TYPE_ARMOR_SALVAGE") {
        match rarity_name(item) {
            Some("Gold") => 7,
            Some("Purple") => 8,
            Some("Blue") => 9,
            _ => 10,
        }
    } else if TROPHIES.holds(model) || REWARD_TROPHIES.holds(model) {
        3
    } else if is_any_consumable(model) {
        2
    } else if is_type("TYPE_MATERIAL") {
        5
    } else if ITEMS.id("LOCKPICK") == Some(model) {
        0
    } else if TOMES.holds(model) || ELITE_TOMES.holds(model) {
        4
    } else if is_armour(item) {
        16
    } else if is_type("TYPE_BOOK") {
        1
    } else {
        6
    }
}

/// The equipment pack only takes these.
fn fits(item: Option<&Item>, bag: &Bag) -> bool {
    let is_equipment = item.is_none_or(|item| weapon_name(item).is_some() || is_armour(item));
    bag.index != BagIndex::EQUIPMENT_PACK || is_equipment
}

/// Moving one onto the other would put them together instead.
fn go_together(a: &Item, b: &Item) -> bool {
    a.is_stackable() && b.is_stackable() && (a.model, a.dye) == (b.model, b.dye)
}

/// Sorts the items in the first bags by what they are. Returns how many it has moved.
///
/// An item that cannot be moved stays where it is, and after three of them it ends.
// Utils-Storage.au3: SortInventory
pub fn sort_bags(session: &Session, count: u8) -> Result<usize> {
    let bags = carried_bags(session, count)?;
    if !bags.iter().all(Bag::is_complete) {
        session.warn("Not all items can be read, so they are not sorted");
        return Ok(0);
    }
    let mut slots: Vec<(&Bag, u8, Option<Item>)> = Vec::new();
    for bag in &bags {
        for slot in (1..).take(bag.size) {
            let item = bag.items.iter().find(|(at, _)| *at == slot);
            slots.push((bag, slot, item.map(|(_, item)| item.clone())));
        }
    }
    let mut items: Vec<_> = slots
        .iter()
        .filter_map(|(_, _, item)| item.clone())
        .collect();
    items.sort_by_key(group);
    let from_begin = items.partition_point(|item| group(item) < FROM_THE_END);
    let gap = slots.len() - items.len();
    let (mut moved, mut failed) = (0, 0);
    for (number, item) in items.iter().enumerate() {
        let to = if number < from_begin {
            number
        } else {
            number + gap
        };
        let is_it = |there: &Option<Item>| there.as_ref().is_some_and(|there| there.id == item.id);
        let Some(from) = slots.iter().position(|(_, _, there)| is_it(there)) else {
            continue;
        };
        let other = slots[to].2.clone();
        if from == to
            || !fits(Some(item), slots[to].0)
            || !fits(other.as_ref(), slots[from].0)
            || other.as_ref().is_some_and(|other| go_together(item, other))
        {
            continue;
        }
        match move_item(session, item.id, slots[to].0, slots[to].1) {
            Ok(()) => {
                slots[to].2 = slots[from].2.take();
                slots[from].2 = other;
                moved += 1;
            }
            Err(Error::CommandLost(_)) => {
                failed += 1;
                session.warn(format!("Item {} cannot be moved", item.model.0));
                if failed == 3 {
                    break;
                }
            }
            Err(error) => return Err(error),
        }
    }
    Ok(moved)
}
