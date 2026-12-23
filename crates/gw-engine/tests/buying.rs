//! Buying materials with the gold of the user.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use gw_core::*;
use gw_engine::{Purchase, buy_material, take_from_storage};
use gw_sim::*;

// GWA2_ID_Maps.au3: ID_EYE_OF_THE_NORTH and its version at Wintersday. GWA2_ID_Items.au3: ID_BONE
const BONE: ModelId = ModelId(921);

fn town_today() -> MapId {
    gw_engine::TradeTown::EyeOfTheNorth.map().unwrap()
}

/// Utils.au3: NPCCoordinatesInTown
fn town(price: u32) -> Scenario {
    let trader = Npc::at(-1_850.0, 875.0).material_trader([(BONE, price)]);
    let town = Map::outpost(town_today(), at(-1_500.0, 1_000.0)).npc(trader);
    Scenario::new(town).at(ms(3_600_000), |world| world.close_client())
}

fn gold(carried: u32, stored: u32) -> Gold {
    Gold { carried, stored }
}

fn bones(amount: u32, gold: u32) -> Purchase {
    Purchase {
        material: BONE,
        amount,
        gold,
    }
}

fn bought(sim: &Sim) -> (u32, Gold) {
    sim.world(|world| (world.carried(BONE), world.gold()))
}

fn basic(count: u32) -> Stuff {
    let bone = Stuff::new(BONE).interaction(Item::BASIC_MATERIAL);
    bone.stack(count)
}

#[track_caller]
fn assert_refused(result: Result<u32>, why: &str) {
    let is_it = matches!(&result, Err(Error::Refused(text)) if text.contains(why));
    assert!(is_it, "expected {why}, not {result:?}");
}

#[test]
fn buys_the_amount_and_puts_the_rest_of_the_gold_back() {
    let sim = town(120).gold(gold(700, 50_000)).start();
    assert_eq!(buy_material(&session(&sim), &bones(200, 40_000)), Ok(200));
    // 20 times 120
    assert_eq!(bought(&sim), (200, gold(700, 47_600)));
}

#[test]
fn only_what_is_missing_is_bought() {
    let sim = town(100).gold(gold(0, 5_000)).carries(basic(35)).start();
    // 70 would be more than wanted
    assert_eq!(buy_material(&session(&sim), &bones(60, 5_000)), Ok(20));
    assert_eq!(bought(&sim), (55, gold(0, 4_800)));
    assert_eq!(buy_material(&session(&sim), &bones(60, 5_000)), Ok(0));
    assert_eq!(bought(&sim), (55, gold(0, 4_800)));
}

#[test]
fn never_spends_more_than_allowed_also_if_there_is_more() {
    let sim = town(300).gold(gold(50_000, 50_000)).start();
    let result = buy_material(&session(&sim), &bones(200, 1_000));
    assert_refused(result, "cost more than the 100 gold");
    // 3 times 300. The fourth would be 200 too much
    assert_eq!(bought(&sim), (30, gold(50_000, 49_100)));
}

#[test]
fn the_whole_limit_can_be_spent() {
    let sim = town(300).gold(gold(0, 50_000)).start();
    assert_eq!(buy_material(&session(&sim), &bones(20, 600)), Ok(20));
    assert_eq!(bought(&sim), (20, gold(0, 49_400)));
}

#[test]
fn without_enough_gold_it_stops_and_says_so() {
    let sim = town(100).gold(gold(150, 200)).start();
    let result = buy_material(&session(&sim), &bones(200, 40_000));
    assert_refused(result, "not enough gold");
    // All that there was pays for 3
    assert_eq!(bought(&sim), (30, gold(50, 0)));
}

#[test]
fn a_purchase_can_cost_more_than_the_character_can_carry() {
    // FeatherBuyer.au3: $FEATHER_BUYER_GOLD_WITHDRAW is 160000, and WithdrawGold stops at 100000
    let sim = town(8_000).gold(gold(1_000, 200_000)).start();
    assert_eq!(buy_material(&session(&sim), &bones(200, 160_000)), Ok(200));
    assert_eq!(bought(&sim), (200, gold(1_000, 40_000)));
}

#[test]
fn without_room_nothing_is_bought() {
    let backpack = BagIndex::new(1).unwrap();
    let sim = town(100)
        .gold(gold(0, 50_000))
        .bag(backpack, 2)
        .carries(basic(240))
        .start();
    // One slot of 250, and 10 on top of the others
    let result = buy_material(&session(&sim), &bones(740, 50_000));
    assert_refused(result, "only room for 260 of 500");
    assert_eq!(sim.commands(), []);
    assert_eq!(buy_material(&session(&sim), &bones(500, 50_000)), Ok(260));
}

#[test]
fn a_trader_that_names_no_price_gets_no_gold() {
    for sim in [
        town(100).start(),
        Scenario::new(
            Map::outpost(town_today(), at(-1_500.0, 1_000.0)).npc(Npc::at(-1_850.0, 875.0)),
        )
        .start(),
    ] {
        sim.world(|world| {
            world.set_gold(gold(0, 9_000));
            world.lose_next_of(1_000, |command| matches!(command, Command::AskPrice { .. }));
        });
        let result = buy_material(&session(&sim), &bones(100, 5_000));
        assert!(matches!(result, Err(Error::Failed(_))), "{result:?}");
        assert_eq!(bought(&sim), (0, gold(0, 9_000)));
    }
}

#[test]
fn a_lost_purchase_is_made_again_but_not_paid_twice() {
    let sim = town(100).gold(gold(0, 9_000)).start();
    sim.world(|world| {
        world.lose_next_of(2, |command| matches!(command, Command::AcceptPrice(_)));
    });
    assert_eq!(buy_material(&session(&sim), &bones(30, 5_000)), Ok(30));
    assert_eq!(bought(&sim), (30, gold(0, 8_700)));
}

#[test]
fn stop_ends_it_between_two_purchases() {
    let sim = town(100).gold(gold(0, 90_000)).start();
    let play = Play::new();
    let control = play.control.clone();
    sim.world(|world| world.after(ms(20_000), move |_| control.stop()));
    let result = buy_material(&play.session(&sim), &bones(2_000, 40_000));
    assert_eq!(result, Err(Error::Stopped));
    let (pieces, _) = bought(&sim);
    assert!(pieces > 0 && pieces < 2_000, "{pieces}");
}

#[test]
fn another_town_is_refused() {
    let sim = Scenario::new(Map::outpost(FIELD, at(0.0, 0.0)))
        .gold(gold(0, 90_000))
        .start();
    let result = buy_material(&session(&sim), &bones(10, 1_000));
    assert_refused(result, "no trader is known");
}

fn stored(sim: &Sim) -> u32 {
    let panes = [BagIndex::MATERIALS].into_iter().chain(BagIndex::storage());
    let items = panes.flat_map(|pane| sim.bag(pane).unwrap().map_or(Vec::new(), |bag| bag.items));
    let bones = items.filter(|(_, item)| item.model == BONE);
    bones.map(|(_, item)| item.quantity).sum()
}

#[test]
fn materials_come_out_of_the_storage_chest_in_stacks() {
    let sim = town(100)
        .stores(basic(250))
        .stores(basic(250))
        .stores(basic(250))
        .carries(basic(35))
        .start();
    sim.world(|world| world.lose_next_of(2, |command| matches!(command, Command::MoveItem { .. })));
    assert_eq!(take_from_storage(&session(&sim), BONE, 400), Ok(500));
    assert_eq!((bought(&sim).0, stored(&sim)), (535, 250));
    // Enough is there already
    assert_eq!(take_from_storage(&session(&sim), BONE, 400), Ok(0));
    // The chest has no more than that
    assert_eq!(take_from_storage(&session(&sim), BONE, 2_000), Ok(250));
    assert_eq!((bought(&sim).0, stored(&sim)), (785, 0));
}

#[test]
fn materials_stay_in_the_storage_chest_without_room_or_if_the_game_does_nothing() {
    let sim = town(100).stores(basic(250)).start();
    sim.world(|world| {
        world.lose_next_of(u32::MAX, |command| {
            matches!(command, Command::MoveItem { .. })
        })
    });
    let result = take_from_storage(&session(&sim), BONE, 100);
    assert!(matches!(result, Err(Error::CommandLost(_))), "{result:?}");
    assert_eq!(stored(&sim), 250);

    let backpack = BagIndex::new(1).unwrap();
    let sim = town(100)
        .bag(backpack, 1)
        .carries(basic(35))
        .stores(basic(250))
        .start();
    assert_eq!(take_from_storage(&session(&sim), BONE, 100), Ok(0));
    assert_eq!(stored(&sim), 250);
}
