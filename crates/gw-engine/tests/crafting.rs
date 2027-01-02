//! Armor and weapons from crafters, with materials from traders and gold out of the storage chest.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use gw_api::npc::{NpcFilter, find_npc, go_to_npc};
use gw_core::*;
use gw_engine::{Crafted, MoveOptions, Offer, Order, Recipe, craft_cheapest, move_to};
use gw_sim::*;

// GWA2_ID_Maps.au3: ID_KAINENG_CENTER. GWA2_ID_Items.au3: the materials and region Item Type IDs
const KAINENG: MapId = MapId(194);
const CLOTH: ModelId = ModelId(925);
const LEATHER: ModelId = ModelId(942);
const DAMASK: ModelId = ModelId(927);
const CHEST: u32 = 7;
const HEAD: u32 = 16;
const SWORD: u32 = 27;

const BASIC: Position = Position::new(500.0, 0.0);
const RARE: Position = Position::new(900.0, 0.0);
const KAKUMEI: Position = Position::new(0.0, 900.0);
const RYOKO: Position = Position::new(0.0, -900.0);

const MARKSMANSHIP: AttributeId = AttributeId(25);
const SWORDSMANSHIP: AttributeId = AttributeId(20);

/// A piece of armor as the game describes it, with its armor in the second byte.
fn piece(model: u32, kind: u32, armor: u8) -> Stuff {
    let armor = [0, armor, 0xC8, 0xA3, 0, 0, 0, 0xC0];
    Stuff::new(ModelId(model)).kind(kind).mods(&armor)
}

fn mask(model: u32, attribute: u8) -> Stuff {
    let mods = [1, attribute, 0xF8, 0x21, 0, 70, 0xC8, 0xA3, 0, 0, 0, 0xC0];
    Stuff::new(ModelId(model)).kind(HEAD).mods(&mods)
}

fn sword(model: u32, attribute: u8, damage: u8) -> Stuff {
    let mods = [
        9, attribute, 0x98, 0x27, 15, damage, 0xA8, 0xA7, 0, 0, 0, 0xC0,
    ];
    Stuff::new(ModelId(model)).kind(SWORD).mods(&mods)
}

fn recipe(kind: u32, worth: u32, materials: &[(ModelId, u32)]) -> Recipe {
    Recipe {
        kind,
        attribute: None,
        worth,
        gold: 1_000,
        materials: materials.to_vec(),
    }
}

fn craft(ware: Stuff, materials: &[(ModelId, u32)]) -> Craft {
    Craft {
        ware,
        gold: 1_000,
        materials: materials.to_vec(),
    }
}

/// Kakumei wants leather squares for a vest and a mask, and Ryoko a little damask.
// https://wiki.guildwars.com/wiki/Assassin_Canthan_armor, https://wiki.guildwars.com/wiki/Assassin_Shing_Jea_armor
const LEATHER_VEST: [(ModelId, u32); 2] = [(CLOTH, 75), (LEATHER, 12)];
const LEATHER_MASK: [(ModelId, u32); 2] = [(CLOTH, 25), (LEATHER, 4)];
const DAMASK_VEST: [(ModelId, u32); 2] = [(CLOTH, 75), (DAMASK, 3)];
const DAMASK_MASK: [(ModelId, u32); 2] = [(CLOTH, 25), (DAMASK, 1)];

fn offers() -> [Offer; 2] {
    let offer = |crafter, vest: &[_], mask: &[_]| Offer {
        crafter,
        recipes: vec![recipe(CHEST, 70, vest), recipe(HEAD, 70, mask)],
    };
    [
        offer(KAKUMEI, &LEATHER_VEST, &LEATHER_MASK),
        offer(RYOKO, &DAMASK_VEST, &DAMASK_MASK),
    ]
}

/// Ten pieces of cloth cost 100, and a leather square 200.
fn shops(damask: Option<u32>) -> Scenario {
    let rare = [(LEATHER, 200)].into_iter();
    let rare = rare.chain(damask.map(|price| (DAMASK, price)));
    let npc = |at: Position| Npc::at(at.x, at.y);
    let map = Map::outpost(KAINENG, at(0.0, 0.0))
        .npc(npc(BASIC).material_trader([(CLOTH, 100)]))
        .npc(npc(RARE).trader(rare))
        .npc(npc(KAKUMEI).crafter([
            craft(mask(1, 24), &LEATHER_MASK),
            craft(piece(2, CHEST, 70), &LEATHER_VEST),
        ]))
        .npc(npc(RYOKO).crafter([
            craft(mask(3, 24), &DAMASK_MASK),
            craft(mask(4, 25), &DAMASK_MASK),
            craft(piece(5, CHEST, 70), &DAMASK_VEST),
        ]));
    Scenario::new(map)
        .gold(gold(300, 50_000))
        .at(ms(900_000), |world| world.close_client())
}

/// The same with the armor of a new character.
fn town(damask: Option<u32>) -> Scenario {
    let old = [piece(8, CHEST, 15), piece(9, HEAD, 15)];
    old.into_iter().fold(shops(damask), Scenario::wears)
}

fn gold(carried: u32, stored: u32) -> Gold {
    Gold { carried, stored }
}

fn order(offers: &[Offer], gold: u32) -> Order<'_> {
    Order {
        offers,
        basic: BASIC,
        rare: RARE,
        gold,
    }
}

/// The models of the armor and the weapons that are in use.
fn worn(sim: &Sim) -> Vec<u32> {
    let worn = Play::new().session(sim).worn_items().unwrap();
    let mut models: Vec<_> = worn.iter().map(|item| item.model.0).collect();
    models.sort_unstable();
    models
}

fn run(sim: &Sim, offers: &[Offer], gold: u32) -> Crafted {
    let session = session(sim);
    let mut visit = |at, _: &str| {
        let _ = move_to(&session, at, &MoveOptions::default())?;
        let filter = NpcFilter {
            at: Some(at),
            model: None,
        };
        go_to_npc(&session, find_npc(&session, &filter)?.unwrap().id)
    };
    craft_cheapest(&session, &order(offers, gold), &mut visit).unwrap()
}

#[test]
fn the_cheapest_armor_is_made_and_put_on_with_gold_from_the_storage_chest() {
    // 2000 for the crafter, 1000 for cloth, and 16 times 200 for leather or 4 times the price of damask
    for (damask, models, cost) in [
        (Some(700), [3, 5], 2_000 + 1_000 + 2_800),
        (Some(900), [1, 2], 2_000 + 1_000 + 3_200),
        (None, [1, 2], 2_000 + 1_000 + 3_200),
    ] {
        let sim = town(damask).start();
        let made = run(&sim, &offers(), 20_000);
        assert_eq!((made.pieces, made.gold), (2, cost));
        assert_eq!(worn(&sim), models);
        sim.world(|world| {
            assert_eq!(world.gold(), gold(300, 50_000 - cost));
            // The old pieces are still there
            assert_eq!(
                (world.carried(ModelId(8)), world.carried(ModelId(9))),
                (1, 1)
            );
        });
    }
}

#[test]
fn a_headpiece_raises_the_attribute_that_was_asked_for() {
    let sim = town(Some(700)).start();
    let mut offers = offers();
    offers[1].recipes[1].attribute = Some(MARKSMANSHIP);
    run(&sim, &offers, 20_000);
    assert_eq!(worn(&sim), [4, 5]);
}

#[test]
fn what_the_limit_does_not_pay_is_left_out() {
    // The vest costs 1000 and 800 for 75 pieces of cloth in batches of ten, and 12 times 200. The mask costs 1000, 300 and
    // 4 times 200
    for (limit, pieces, models) in [(4_200, 1, [2, 9]), (4_199, 1, [1, 8]), (2_099, 0, [8, 9])] {
        let sim = town(None).start();
        let made = run(&sim, &offers(), limit);
        assert_eq!(made.pieces, pieces, "{limit}");
        assert!(made.gold <= limit);
        assert_eq!(worn(&sim), models, "{limit}");
    }
}

#[test]
fn nothing_is_spent_if_the_character_has_as_good_armor() {
    let is_trade = |command: &Command| {
        matches!(
            command,
            Command::CraftItem { .. } | Command::AskPrice { .. } | Command::AcceptPrice(_)
        )
    };
    // The vest lies in the bags: it is only put on
    let sim = shops(Some(100))
        .wears(mask(6, 24))
        .wears(piece(8, CHEST, 15))
        .carries(piece(7, CHEST, 70))
        .start();
    assert_eq!(run(&sim, &offers(), 20_000), Crafted::default());
    assert_eq!(worn(&sim), [6, 7]);
    assert!(!sim.commands().iter().any(|sent| is_trade(&sent.1)));
}

#[test]
fn a_weapon_is_made_for_the_right_attribute_and_only_if_it_is_better() {
    let materials = [(CLOTH, 20)];
    let offer = [Offer {
        crafter: KAKUMEI,
        recipes: vec![Recipe {
            attribute: Some(SWORDSMANSHIP),
            ..recipe(SWORD, 22, &materials)
        }],
    }];
    let town = || {
        let trader = Npc::at(BASIC.x, BASIC.y).material_trader([(CLOTH, 100)]);
        let crafter = Npc::at(KAKUMEI.x, KAKUMEI.y).crafter([
            craft(sword(1, 18, 28), &materials),
            craft(sword(2, 20, 22), &materials),
        ]);
        let map = Map::outpost(KAINENG, at(0.0, 0.0)).npc(trader).npc(crafter);
        Scenario::new(map).gold(gold(5_000, 0))
    };
    let sim = town().carries(sword(3, 20, 21)).start();
    let made = run(&sim, &offer, 5_000);
    assert_eq!(
        made,
        Crafted {
            pieces: 1,
            gold: 1_200
        }
    );
    assert_eq!(worn(&sim), [2]);

    let sim = town().carries(sword(3, 20, 22)).start();
    assert_eq!(run(&sim, &offer, 5_000), Crafted::default());
    assert_eq!(worn(&sim), [3]);
}
