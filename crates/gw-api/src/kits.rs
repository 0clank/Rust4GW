//! Identifying and salvaging with kits.

use std::time::Duration;

use gw_core::{Command, Error, Item, ItemId, ModelId, Result, Session};
use gw_data::ITEMS;

use crate::inventory::{carried_bags, free_slots, send_until};
use crate::place::{Outcome, Place};
use crate::wait::try_send;

/// The bags without the equipment pack, which takes no kits and no materials.
// Utils-Storage.au3: FindKit, CountSlots(1, 4)
pub const BAGS: u8 = 4;

/// What a kit is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KitUse {
    Identify,
    /// Only the simple kits, which give materials without asking.
    // Utils-Storage.au3: FindBasicSalvageKit
    Salvage,
}

impl KitUse {
    /// Names of the kits, and by how much each use lowers twice their value.
    // Utils-Storage.au3: FindKit, with half of these numbers
    fn kits(self) -> &'static [(&'static str, u32)] {
        match self {
            Self::Identify => &[
                ("IDENTIFICATION_KIT", 4),
                ("SUPERIOR_IDENTIFICATION_KIT", 5),
            ],
            Self::Salvage => &[("SALVAGE_KIT", 4), ("SALVAGE_KIT_2", 4)],
        }
    }

    /// `None` if it is no such kit.
    fn kit(self, item: &Item) -> Option<Kit> {
        let mut kits = self.kits().iter();
        let (_, per_use) = kits.find(|(name, _)| ITEMS.id(name) == Some(item.model))?;
        Some(Kit {
            item: item.id,
            model: item.model,
            uses: 2 * item.value / per_use,
        })
    }
}

/// A kit and how often it can still be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kit {
    pub item: ItemId,
    pub model: ModelId,
    pub uses: u32,
}

/// The kits in the bags that can still be used, the one with the fewest uses first.
// Utils-Storage.au3: FindKit, GetInventoryKitCount. The original also finds those in the storage chest, although BuyInTown is
// the only one that puts any there
pub fn find_kits(session: &Session, what_for: KitUse) -> Result<Vec<Kit>> {
    let bags = carried_bags(session, BAGS)?;
    let items = bags.iter().flat_map(|bag| &bag.items);
    let mut kits: Vec<_> = items.filter_map(|(_, item)| what_for.kit(item)).collect();
    kits.retain(|kit| kit.uses > 0);
    kits.sort_by_key(|kit| kit.uses);
    Ok(kits)
}

/// Identifies an item, and checks that it is. Nothing is lost if it is not.
// GWA2.au3: IdentifyItem
pub fn identify(session: &Session, place: &Place, kit: ItemId) -> Result<Outcome> {
    if !place.is_unchanged(session)? {
        return Ok(Outcome::Changed);
    }
    let item = place.item.id;
    let command = Command::IdentifyItem { item, kit };
    send_until(session, "identifying an item", &command, || {
        let now = place.look(session)?;
        Ok(now.is_some_and(|now| now.id == item && now.is_identified()))
    })?;
    Ok(Outcome::Done)
}

/// From the begin of a salvage until the game is ready for the choice.
// Utils-Storage.au3: SalvageItem
const SALVAGE_BEGINS: Duration = Duration::from_millis(600);
const TRIES: u32 = 3;
const EFFECT_LIMIT: Duration = Duration::from_secs(2);
const LOOK_AGAIN: Duration = Duration::from_millis(100);

/// Turns one piece of an item into materials, for good. Needs an empty slot in the bags for them.
///
/// The slot is read again right before each of the two commands. The kit has to be a simple one, as [`find_kits`] gives them:
/// others open a window that nobody answers. The original presses the Enter key for gold and purple items too, with a note that
/// it does not work. That is left out, so these may end as [`Error::CommandLost`]. Then nothing has happened to the item.
// Utils-Storage.au3: SalvageItem, GWA2.au3: StartSalvageWithKit, SalvageMaterials, which do not check whether it worked
pub fn salvage_piece(session: &Session, place: &Place, kit: ItemId) -> Result<Outcome> {
    if free_slots(session, BAGS)? == 0 {
        return Err(Error::Failed(
            "there is no room in the bags for the materials of a salvage".to_owned(),
        ));
    }
    let what = "salvaging an item";
    let item = place.item.id;
    for attempt in 0..TRIES {
        if !place.is_unchanged(session)? {
            // An answer that came late is no other item
            let is_late = attempt > 0 && place.has_shrunk(session)?;
            return Ok(if is_late {
                Outcome::Done
            } else {
                Outcome::Changed
            });
        }
        if !try_send(session, Command::StartSalvage { item, kit })? {
            session.sleep_with_ping(LOOK_AGAIN)?;
            continue;
        }
        session.sleep_with_ping(SALVAGE_BEGINS)?;
        if !place.is_unchanged(session)? {
            return Ok(Outcome::Changed);
        }
        try_send(session, Command::SalvageMaterials)?;
        let limit = EFFECT_LIMIT + 2 * session.ping().unwrap_or_default();
        match session.wait_until(what, limit, LOOK_AGAIN, || place.has_shrunk(session)) {
            Err(Error::Timeout { .. }) => {}
            result => return result.map(|()| Outcome::Done),
        }
    }
    Err(Error::CommandLost(what.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::place::places;
    use crate::wait::tests::{count, play};
    use gw_core::{BagIndex, MapId, Position};
    use gw_sim::{Map, Scenario, Sim, Stuff, ms};

    const SIMPLE: ModelId = ModelId(2992);
    const SUPERIOR: ModelId = ModelId(5899);
    const SWORD: ModelId = ModelId(399);
    const IRON: ModelId = ModelId(948);

    fn field() -> Scenario {
        Scenario::new(Map::explorable(MapId(200), Position::default()))
    }

    fn sword() -> Stuff {
        Stuff::new(SWORD).salvages_into(IRON, 3)
    }

    fn place(session: &Session, model: ModelId) -> Place {
        let places = places(session, BagIndex::carried()).unwrap();
        places.into_iter().find(|p| p.item.model == model).unwrap()
    }

    fn is_materials(command: &Command) -> bool {
        *command == Command::SalvageMaterials
    }

    #[test]
    fn the_kit_with_the_fewest_uses_comes_first_and_empty_ones_do_not_count() {
        // Utils-Storage.au3: FindKit. 250 / 2.5 and 26 / 2
        let sim = field()
            .carries(Stuff::kit(SUPERIOR, 50, 5))
            .carries(Stuff::kit(ModelId(2989), 13, 2))
            .carries(Stuff::kit(ModelId(2989), 0, 2))
            .carries(Stuff::kit(ModelId(2991), 5, 8))
            .carries(Stuff::kit(SIMPLE, 25, 2))
            .start();
        let session = play(&sim);
        let uses = |what_for| -> Vec<u32> {
            let kits = find_kits(&session, what_for).unwrap();
            kits.iter().map(|kit| kit.uses).collect()
        };
        assert_eq!(uses(KitUse::Identify), [13, 100]);
        // The expert kit opens a window
        assert_eq!(uses(KitUse::Salvage), [25]);
    }

    #[test]
    fn identifying_is_tried_again_when_it_is_lost() {
        let sim = field()
            .carries(Stuff::kit(SUPERIOR, 100, 2))
            .carries(sword())
            .start();
        sim.world(|world| world.lose_next(1));
        let session = play(&sim);
        let (kit, sword) = (place(&session, SUPERIOR), place(&session, SWORD));
        let done = identify(&session, &sword, kit.item.id);
        assert_eq!(done, Ok(Outcome::Done));
        assert!(place(&session, SWORD).item.is_identified());
        // It is not the same any more, so nothing happens to it with what is known from before
        let again = identify(&session, &sword, kit.item.id);
        assert_eq!(again, Ok(Outcome::Changed));
    }

    fn salvage(sim: &Sim) -> Result<Outcome> {
        let session = play(sim);
        let (kit, sword) = (place(&session, SIMPLE), place(&session, SWORD));
        salvage_piece(&session, &sword, kit.item.id)
    }

    fn carried(sim: &Sim) -> (u32, u32) {
        sim.world(|world| (world.carried(SWORD), world.carried(IRON)))
    }

    #[test]
    fn a_lost_salvage_is_begun_again() {
        for lost in 1..=3 {
            let sim = field()
                .carries(Stuff::kit(SIMPLE, 25, 2))
                .carries(sword())
                .start();
            sim.world(|world| world.lose_next(lost));
            assert_eq!(salvage(&sim), Ok(Outcome::Done), "{lost}");
            assert_eq!(carried(&sim), (0, 3));
        }
    }

    #[test]
    fn a_salvage_that_never_works_leaves_the_item() {
        let sim = field()
            .carries(Stuff::kit(SIMPLE, 25, 2))
            .carries(sword())
            .start();
        sim.world(|world| world.lose_next(99));
        assert!(matches!(salvage(&sim), Err(Error::CommandLost(_))));
        assert_eq!(carried(&sim), (1, 0));
    }

    #[test]
    fn another_item_in_the_slot_is_not_salvaged() {
        let start = || {
            field()
                .carries(Stuff::kit(SIMPLE, 25, 2))
                .carries(sword())
                .start()
        };
        // Before the first command
        let sim = start();
        let session = play(&sim);
        let (kit, old) = (place(&session, SIMPLE), place(&session, SWORD));
        sim.world(|world| world.replace_item(old.item.id, sword()));
        let result = salvage_piece(&session, &old, kit.item.id);
        assert_eq!(result, Ok(Outcome::Changed));
        assert_eq!(sim.commands(), []);

        // Between the two commands
        let sim = start();
        let session = play(&sim);
        let (kit, old) = (place(&session, SIMPLE), place(&session, SWORD));
        let id = old.item.id;
        sim.world(|world| {
            world.after(ms(300), move |world| {
                world.replace_item(id, sword());
            });
        });
        let result = salvage_piece(&session, &old, kit.item.id);
        assert_eq!(result, Ok(Outcome::Changed));
        assert_eq!(count(&sim, is_materials), 0);
        assert_eq!(carried(&sim), (1, 0));
    }

    #[test]
    fn a_full_bag_is_an_error_before_anything_happens() {
        let sim = field()
            .bag(BagIndex::new(1).unwrap(), 2)
            .carries(Stuff::kit(SIMPLE, 25, 2))
            .carries(sword())
            .start();
        assert!(matches!(salvage(&sim), Err(Error::Failed(_))));
        assert_eq!(sim.commands(), []);
    }
}
