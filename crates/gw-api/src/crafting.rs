//! Having weapons and armor made by a crafter, and putting armor on. The player has to stand in front of the crafter, with its
//! window open: see [`go_to_npc`](crate::npc::go_to_npc).

use std::time::Duration;

use gw_core::{Command, Error, Item, ItemId, ModelId, Result, Session};

use crate::inventory::{carried_bags, free_slots};
use crate::kits::BAGS;
use crate::trade::{carried_gold, comes_true};
use crate::wait::{read_patiently, try_send};

const TRIES: u32 = 3;
const WEAR_LIMIT: Duration = Duration::from_secs(2);
const LOOK_AGAIN: Duration = Duration::from_millis(100);

/// Has one of the wares made, and gives the piece as it is in the bags.
///
/// Gold, materials and room are checked first, and each lack is an [`Error::Failed`] that says what is missing. The character
/// has to carry all of it. The game does not say what a crafter wants: if it is not this, the command seems to be lost, and
/// nothing is gone.
// GWA2.au3: CraftItem, which no bot uses, and which does not check whether it worked
pub fn craft(
    session: &Session,
    ware: &Item,
    price: u32,
    materials: &[(ModelId, u32)],
) -> Result<Item> {
    let failed = |why: String| {
        Err(Error::Failed(format!(
            "item {} cannot be crafted: {why}",
            ware.model.0
        )))
    };
    let gold = carried_gold(session)?;
    if gold < price {
        return failed(format!("it costs {price} gold, and there are {gold}"));
    }
    if free_slots(session, BAGS)? == 0 {
        return failed("there is no room in the bags".to_owned());
    }
    let mut stacks = Vec::new();
    for &(material, pieces) in materials {
        match stacks_of(session, material, pieces)? {
            Ok(found) => stacks.extend(found),
            Err(missing) => {
                return failed(format!(
                    "{missing} pieces of material {} are missing",
                    material.0
                ));
            }
        }
    }
    let command = Command::CraftItem {
        ware: ware.id,
        price,
        materials: stacks,
    };
    let before: Vec<ItemId> = pieces_of(session, ware.model)?
        .iter()
        .map(|item| item.id)
        .collect();
    let what = "crafting";
    for _ in 0..TRIES {
        try_send(session, command.clone())?;
        let mut new = None;
        comes_true(session, what, || {
            let all = pieces_of(session, ware.model)?;
            new = all.into_iter().find(|item| !before.contains(&item.id));
            Ok(new.is_some())
        })?;
        if let Some(new) = new {
            return Ok(new);
        }
        // Never twice
        if carried_gold(session)? != gold {
            break;
        }
    }
    Err(Error::CommandLost(what.to_owned()))
}

fn pieces_of(session: &Session, model: ModelId) -> Result<Vec<Item>> {
    let bags = carried_bags(session, BAGS)?;
    let items = bags.into_iter().flat_map(|bag| bag.items);
    let items = items.map(|(_, item)| item);
    Ok(items.filter(|item| item.model == model).collect())
}

/// How much to take of which stacks, or how many pieces are missing. The biggest stacks come first, so that it is few.
fn stacks_of(
    session: &Session,
    material: ModelId,
    pieces: u32,
) -> Result<std::result::Result<Vec<(ItemId, u32)>, u32>> {
    let mut stacks = pieces_of(session, material)?;
    stacks.sort_by_key(|stack| std::cmp::Reverse(stack.quantity));
    let mut left = pieces;
    let mut taken = Vec::new();
    for stack in stacks {
        if left == 0 {
            break;
        }
        let some = stack.quantity.min(left);
        taken.push((stack.id, some));
        left -= some;
    }
    Ok(if left == 0 { Ok(taken) } else { Err(left) })
}

/// Puts on a piece of armor from the bags. What was worn there comes into the bags.
// GWA2.au3: EquipItem, which does not check whether it worked
pub fn wear(session: &Session, armor: ItemId) -> Result<()> {
    let what = "putting on armor";
    let is_worn = || {
        let worn = session.worn_items()?;
        Ok(worn.iter().any(|item| item.id == armor))
    };
    for _ in 0..TRIES {
        if read_patiently(session, is_worn)? {
            return Ok(());
        }
        try_send(session, Command::EquipItem(armor))?;
        let limit = WEAR_LIMIT + 2 * session.ping().unwrap_or_default();
        match session.wait_until(what, limit, LOOK_AGAIN, is_worn) {
            Err(Error::Timeout { .. }) => {}
            result => return result,
        }
    }
    Err(Error::CommandLost(what.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::{NpcFilter, find_npc, go_to_npc};
    use crate::wait::tests::{count, play};
    use gw_core::{Gold, MapId, Position};
    use gw_sim::{Craft, Map, Npc, Scenario, Sim, Stuff};

    // As recorded in Kaineng Center and Shing Jea Monastery
    const VEST: ModelId = ModelId(10605);
    const CLOTH: ModelId = ModelId(925);
    const SQUARES: ModelId = ModelId(942);
    // GWA2_ID_Items.au3: ID_TYPE_CHEST_ARMOR
    const CHEST: u32 = 7;

    const WANTED: [(ModelId, u32); 2] = [(CLOTH, 75), (SQUARES, 12)];

    /// In front of a crafter who makes a vest, with the window open.
    fn workshop(gold: u32, materials: &[(ModelId, u32)]) -> Sim {
        let crafter = Npc::at(50.0, 0.0).crafter([Craft {
            ware: Stuff::new(VEST).kind(CHEST),
            gold: 1_000,
            materials: WANTED.to_vec(),
        }]);
        let gold = Gold {
            carried: gold,
            stored: 0,
        };
        let town = Scenario::new(Map::outpost(MapId(194), Position::default()).npc(crafter));
        let mut town = town.gold(gold).wears(Stuff::new(ModelId(1)).kind(CHEST));
        for (material, pieces) in materials {
            town = town.carries(Stuff::new(*material).stack(*pieces));
        }
        let sim = town.start();
        let session = play(&sim);
        let npc = find_npc(&session, &NpcFilter::default()).unwrap().unwrap();
        go_to_npc(&session, npc.id).unwrap();
        drop(session);
        sim
    }

    fn vest(session: &Session) -> Item {
        session.wares().unwrap().remove(0)
    }

    fn carried(sim: &Sim, model: ModelId) -> u32 {
        sim.world(|world| world.carried(model))
    }

    #[test]
    fn a_vest_takes_gold_and_materials_from_several_stacks_once() {
        for lost in [0, 2] {
            let sim = workshop(1_500, &[(CLOTH, 200), (CLOTH, 60), (SQUARES, 12)]);
            let session = play(&sim);
            let ware = vest(&session);
            sim.world(|world| world.lose_next(lost));
            let made = craft(&session, &ware, 1_000, &WANTED).unwrap();
            assert_eq!(made.model, VEST);
            assert_eq!(session.gold().unwrap().carried, 500);
            assert_eq!((carried(&sim, CLOTH), carried(&sim, SQUARES)), (185, 0));
            assert_eq!(carried(&sim, VEST), 1);
        }
    }

    #[test]
    fn nothing_is_sent_if_gold_or_materials_are_missing() {
        let is_craft = |command: &Command| matches!(command, Command::CraftItem { .. });
        for (gold, cloth, missing) in [(999, 75, "999"), (1_000, 74, "1 pieces of material 925")] {
            let sim = workshop(gold, &[(CLOTH, cloth), (SQUARES, 12)]);
            let session = play(&sim);
            let made = craft(&session, &vest(&session), 1_000, &WANTED);
            let Err(Error::Failed(why)) = made else {
                panic!("{made:?}");
            };
            assert!(why.contains(missing), "{why}");
            assert_eq!(count(&sim, is_craft), 0);
        }
    }

    #[test]
    fn what_the_crafter_does_not_want_is_an_error_and_costs_nothing() {
        let sim = workshop(1_000, &[(CLOTH, 75), (SQUARES, 12)]);
        let session = play(&sim);
        let made = craft(&session, &vest(&session), 1_000, &[(CLOTH, 75)]);
        assert!(matches!(made, Err(Error::CommandLost(_))), "{made:?}");
        assert_eq!(session.gold().unwrap().carried, 1_000);
        assert_eq!(carried(&sim, CLOTH), 75);
    }

    #[test]
    fn armor_that_is_put_on_changes_places_with_the_old_one() {
        for lost in [0, 2] {
            let sim = workshop(1_000, &[(CLOTH, 75), (SQUARES, 12)]);
            let session = play(&sim);
            let made = craft(&session, &vest(&session), 1_000, &WANTED).unwrap();
            sim.world(|world| world.lose_next(lost));
            wear(&session, made.id).unwrap();
            let worn = session.worn_items().unwrap();
            assert_eq!(worn, [made]);
            assert_eq!((carried(&sim, VEST), carried(&sim, ModelId(1))), (0, 1));
        }
    }
}
