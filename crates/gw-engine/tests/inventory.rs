//! Identifying, salvaging, selling, buying and storing by the settings of the user.

#![allow(clippy::unwrap_used)]

mod common;

use common::Play;
use gw_core::*;
use gw_engine::inventory_rules::{Action, Decision, Reason};
use gw_engine::inventory_run::Report;
use gw_engine::{
    Clearing, InventoryOptions, InventoryRules, Permitted, TradeTown, manage_before_run,
    manage_mid_run, plan,
};
use gw_sim::*;

// GWA2_ID_Maps.au3: ID_EMBARK_BEACH
const TOWN: MapId = MapId(857);
const FIELD: MapId = MapId(2);

// GWA2_ID_Items.au3
const SALVAGE_KIT: ModelId = ModelId(2992);
const IDENTIFICATION_KIT: ModelId = ModelId(5899);
const LOCKPICK: ModelId = ModelId(22751);
const IRON: ModelId = ModelId(948);
const ECTO: ModelId = ModelId(930);
const OBSIDIAN: ModelId = ModelId(945);
const CLOTH: ModelId = ModelId(925);
const SWORD: ModelId = ModelId(1);
const MATERIAL: u32 = 11;
const SWORD_KIND: u32 = 27;
const WHITE: u32 = 2621;
const BLUE: u32 = 2623;
const GOLD: u32 = 2624;

const IDENTIFY: &str = "Identify items.Blue";
const SELL: &str = "Sell items.Weapons and offhands.Blue.Sword.Req 9";
const SALVAGE: &str = "Salvage items.Weapons and offhands.White.Sword.Req 9";
const SELL_CLOTH: &str = "Sell items.Basic Materials.Bolt of Cloth";
const STORE_CLOTH: &str = "Store items.Basic Materials.Bolt of Cloth";

fn options(ticked: &[&str]) -> InventoryOptions {
    let ticked = ticked.iter().map(|name| ((*name).to_owned(), true));
    let rune = "Keep components.Armor upgrades.All.Runes.Clarity".to_owned();
    InventoryOptions {
        town: TradeTown::EmbarkBeach,
        ..InventoryOptions::new(InventoryRules::new(ticked.chain([(rune, false)])))
    }
}

fn kit(model: ModelId, uses: u32) -> Stuff {
    // 2.5 for a superior one is made up as 2 or 3 here, which only matters for its last use
    let per_use = if model == SALVAGE_KIT { 2 } else { 3 };
    Stuff::kit(model, uses, per_use).kind(29).rarity(WHITE)
}

/// The merchants of Embark Beach.
// Utils.au3: NPCCoordinatesInTown
fn town() -> Map {
    let wares = [
        Stuff::kit(SALVAGE_KIT, 25, 2),
        Stuff::kit(IDENTIFICATION_KIT, 125, 2),
        Stuff::lockpicks(1).value(750),
    ];
    let start = Position::new(1_950.0, -500.0);
    Map::outpost(TOWN, start)
        .npc(Npc::at(2_158.0, -2_006.0).merchant(wares))
        .npc(Npc::at(2_997.0, -2_271.0).trader([(CLOTH, 40), (IRON, 60)]))
        .npc(Npc::at(2_928.0, -2_452.0).trader([(ECTO, 6_000)]))
}

fn scenario(first: Map, gold: u32) -> Scenario {
    Scenario::new(first)
        .gold(Gold {
            carried: gold,
            stored: 0,
        })
        .bag(BagIndex::MATERIALS, 38)
        // A loop without end fails instead of running for ever
        .at(ms(3_600_000), |world| world.close_client())
}

/// It needs 9 and has nothing special.
fn sword(rarity: u32) -> Stuff {
    let mods = [[9, 0, 0x98, 0x27], [15, 21, 0xA8, 0xA7], [0, 0, 0, 0]];
    Stuff::new(SWORD)
        .kind(SWORD_KIND)
        .rarity(rarity)
        .interaction(Item::INSCRIBABLE)
        .mods(&mods.concat())
        .value(100)
        .salvages_into(IRON, 4)
}

fn cloth(count: u32) -> Stuff {
    Stuff::new(CLOTH)
        .kind(MATERIAL)
        .rarity(WHITE)
        .interaction(Item::BASIC_MATERIAL)
        .stack(count)
}

fn before_run(sim: &Sim, ticked: &[&str], clearing: Clearing) -> Result<Report> {
    let play = Play::new();
    manage_before_run(&play.session(sim), &options(ticked), clearing)
}

fn carried(sim: &Sim, model: ModelId) -> u32 {
    sim.world(|world| world.carried(model))
}

fn stored(sim: &Sim, model: ModelId) -> u32 {
    sim.world(|world| world.stored(model))
}

fn gold(sim: &Sim) -> u32 {
    sim.world(|world| world.gold().carried)
}

fn count(sim: &Sim, which: impl Fn(&Command) -> bool) -> usize {
    let commands = sim.commands();
    commands.iter().filter(|(_, sent)| which(sent)).count()
}

/// Commands that make an item disappear.
fn is_final(command: &Command) -> bool {
    use Command::{AcceptPrice, DropItem, SalvageMaterials, SellItem};
    matches!(
        command,
        SellItem { .. } | AcceptPrice(_) | SalvageMaterials | DropItem { .. }
    )
}

#[test]
fn does_everything_in_order() {
    let sim = scenario(town(), 5_000)
        .carries(kit(SALVAGE_KIT, 10))
        .carries(kit(IDENTIFICATION_KIT, 10))
        .carries(sword(BLUE))
        .carries(sword(WHITE))
        .carries(cloth(25))
        .carries(Stuff::lockpicks(3).kind(9).rarity(WHITE))
        .start();
    let ticked = [
        IDENTIFY,
        SELL,
        SALVAGE,
        SELL_CLOTH,
        STORE_CLOTH,
        "Buy items.Lockpicks",
    ];
    let report = before_run(&sim, &ticked, Clearing::Usual).unwrap();
    let expected = Report {
        identified: 1,
        salvaged: 1,
        sold: 1,
        traded: 2,
        stored: 1,
        ..Report::default()
    };
    assert_eq!(report, expected);
    assert_eq!((carried(&sim, SWORD), carried(&sim, IRON)), (0, 4));
    // 5 cannot be sold
    assert_eq!((carried(&sim, CLOTH), stored(&sim, CLOTH)), (0, 5));
    assert_eq!(gold(&sim), 5_000 + 2 * 40 + 100);
    assert_eq!(carried(&sim, LOCKPICK), 3);
}

#[test]
fn a_dry_run_tells_what_would_happen_and_sends_nothing() {
    let sim = scenario(town(), 0)
        .carries(sword(BLUE))
        .carries(sword(BLUE).interaction(Item::IDENTIFIED))
        .carries(sword(BLUE).interaction(Item::IDENTIFIED).customised())
        .carries(sword(WHITE))
        .carries(cloth(10))
        .carries(cloth(9).dye(1))
        .carries(kit(SALVAGE_KIT, 1))
        .start();
    let play = Play::new();
    let options = options(&[IDENTIFY, SELL, SALVAGE, SELL_CLOTH, STORE_CLOTH]);
    let planned = plan(&play.session(&sim), &options, Clearing::Usual).unwrap();
    let decisions: Vec<_> = planned
        .into_iter()
        .map(|planned| (planned.place.slot, planned.decision))
        .collect();
    use Action::*;
    let expected = [
        Decision::Do(Identify),
        Decision::Do(SellToMerchant),
        Decision::Keep(Reason::Customised),
        Decision::Do(Salvage),
        Decision::Do(SellToTrader),
        Decision::Do(Store),
        Decision::Leave,
    ];
    assert_eq!(decisions, (1..).zip(expected).collect::<Vec<_>>());
    assert_eq!(sim.commands(), []);
}

#[test]
fn a_kit_that_is_used_up_is_replaced() {
    let mut start = scenario(town(), 100)
        .carries(kit(SALVAGE_KIT, 1))
        .stores(cloth(1));
    for _ in 0..3 {
        start = start.carries(sword(WHITE));
    }
    let sim = start.start();
    let report = before_run(&sim, &[SALVAGE], Clearing::Usual).unwrap();
    assert_eq!(report.salvaged, 3);
    assert_eq!(report.bought, [(SALVAGE_KIT, 1)]);
    assert_eq!((gold(&sim), carried(&sim, IRON)), (0, 12));
}

#[test]
fn without_a_kit_and_without_gold_the_items_stay() {
    let sim = scenario(town(), 99)
        .carries(sword(BLUE))
        .carries(sword(WHITE))
        .start();
    let report = before_run(&sim, &[IDENTIFY, SALVAGE, SELL], Clearing::Usual).unwrap();
    assert_eq!((report.identified, report.salvaged, report.sold), (0, 0, 0));
    assert!(report.problems.iter().any(|text| text.contains("gold")));
    assert_eq!(carried(&sim, SWORD), 2);
    assert_eq!(count(&sim, is_final), 0);
}

#[test]
fn gold_for_a_kit_comes_out_of_the_storage_chest() {
    let sim = scenario(town(), 0).carries(sword(WHITE)).start();
    sim.world(|world| {
        world.set_gold(Gold {
            carried: 0,
            stored: 100,
        });
    });
    let report = before_run(&sim, &[SALVAGE], Clearing::Usual).unwrap();
    assert_eq!((report.salvaged, gold(&sim)), (1, 0));
}

#[test]
fn full_bags_make_room_in_the_storage_and_take_the_item_back() {
    let sim = scenario(town(), 1_000)
        .bag(BagIndex::new(1).unwrap(), 3)
        .carries(kit(SALVAGE_KIT, 10))
        .carries(sword(WHITE))
        .carries(sword(GOLD))
        .start();
    let report = before_run(&sim, &[SALVAGE], Clearing::Usual).unwrap();
    assert_eq!((report.salvaged, report.problems), (1, vec![]));
    // The kit, the iron, and the gold sword that nobody asked for
    assert_eq!((carried(&sim, SWORD), stored(&sim, SWORD)), (1, 0));
    assert_eq!(carried(&sim, IRON), 4);
}

#[test]
fn a_full_storage_ends_storing_and_nothing_is_lost() {
    let sim = scenario(town(), 0)
        .bag(BagIndex::MATERIALS, 0)
        .bag(BagIndex::new(8).unwrap(), 1)
        .carries(cloth(200))
        .carries(cloth(200))
        .start();
    let report = before_run(&sim, &[STORE_CLOTH], Clearing::Usual).unwrap();
    assert_eq!((report.stored, report.problems.len()), (1, 1));
    assert_eq!(carried(&sim, CLOTH) + stored(&sim, CLOTH), 400);
}

/// A new character of Cantha cannot travel to Embark Beach or the Eye of the North yet.
#[test]
fn who_has_only_unlocked_kaineng_center_trades_there() {
    let kaineng = MapId(194);
    // Recorded: Natsuko [Merchant] and Yutake [Material Trader]
    let center = || {
        Map::outpost(kaineng, Position::new(1_000.0, -1_500.0))
            .npc(Npc::at(1_448.0, -2_024.0).merchant([Stuff::lockpicks(1).value(750)]))
            .npc(Npc::at(1_592.0, -796.0).trader([(CLOTH, 40), (IRON, 60)]))
    };
    for (is_locked, town_of_trade) in [(true, kaineng), (false, TOWN)] {
        let first = Map::outpost(MapId(250), Position::new(0.0, 0.0));
        let mut all = scenario(first, 0).map(center()).map(town());
        if is_locked {
            all = all.locked(TOWN);
        }
        let all = all.carries(sword(BLUE).interaction(Item::IDENTIFIED));
        let sim = all.carries(cloth(20)).start();
        let report = before_run(&sim, &[SELL, SELL_CLOTH], Clearing::Full).unwrap();
        assert_eq!((report.sold, report.traded), (1, 2));
        assert_eq!(sim.map().unwrap().id, town_of_trade);
    }
}

#[test]
fn nobody_at_the_place_of_the_merchant() {
    let empty = Map::outpost(TOWN, Position::new(1_950.0, -500.0));
    // Someone who sells nothing
    let other = Map::outpost(TOWN, Position::new(1_950.0, -500.0)).npc(Npc::at(2_158.0, -2_006.0));
    for map in [empty, other] {
        let sim = scenario(map, 0)
            .carries(sword(BLUE).interaction(Item::IDENTIFIED))
            .carries(cloth(20))
            .start();
        let report = before_run(&sim, &[SELL, SELL_CLOTH], Clearing::Usual).unwrap();
        assert_eq!((report.sold, report.traded), (0, 0));
        assert!(report.problems.len() >= 2, "{:?}", report.problems);
        assert_eq!((carried(&sim, SWORD), carried(&sim, CLOTH)), (1, 20));
        assert_eq!(count(&sim, is_final), 0);
    }
}

#[test]
fn a_trader_without_a_price_leaves_the_materials() {
    let sim = scenario(town(), 0)
        .carries(cloth(20))
        .carries(Stuff::new(ModelId(953)).kind(MATERIAL).rarity(WHITE))
        .start();
    sim.world(|world| {
        let is_question = |c: &Command| matches!(c, Command::AskPrice { .. });
        world.lose_next_of(999, is_question);
    });
    let report = before_run(&sim, &[SELL_CLOTH], Clearing::Usual).unwrap();
    assert_eq!(report.traded, 0);
    assert!(
        report.problems[0].contains("price"),
        "{:?}",
        report.problems
    );
    assert_eq!(carried(&sim, CLOTH), 20);
}

#[test]
fn a_valuable_item_that_takes_the_place_of_another_is_not_sold() {
    let sim = scenario(town(), 0)
        .carries(sword(BLUE).interaction(Item::IDENTIFIED))
        .start();
    // The player is on the way to the merchant
    sim.world(|world| {
        world.after(ms(3_000), |world| {
            assert!(world.replace_item(ItemId(1), sword(GOLD)));
        });
    });
    let report = before_run(&sim, &[SELL], Clearing::Usual).unwrap();
    assert_eq!(report.sold, 0);
    assert_eq!(carried(&sim, SWORD), 1);
    assert_eq!(count(&sim, is_final), 0);
}

#[test]
fn lost_commands_are_sent_again() {
    let sim = scenario(town(), 0)
        .carries(kit(SALVAGE_KIT, 10))
        .carries(kit(IDENTIFICATION_KIT, 10))
        .carries(sword(BLUE))
        .carries(sword(WHITE))
        .carries(cloth(25))
        .start();
    sim.world(|world| {
        use Command::*;
        world.lose_next_of(1, |c| matches!(c, IdentifyItem { .. }));
        world.lose_next_of(1, |c| matches!(c, StartSalvage { .. }));
        world.lose_next_of(1, |c| matches!(c, SalvageMaterials));
        world.lose_next_of(1, |c| matches!(c, SellItem { .. }));
        world.lose_next_of(1, |c| matches!(c, AskPrice { .. }));
        world.lose_next_of(1, |c| matches!(c, AcceptPrice(_)));
        world.lose_next_of(1, |c| matches!(c, MoveItem { .. }));
    });
    let ticked = [IDENTIFY, SELL, SALVAGE, SELL_CLOTH, STORE_CLOTH];
    let report = before_run(&sim, &ticked, Clearing::Usual).unwrap();
    assert_eq!(report.problems, Vec::<String>::new());
    assert_eq!((report.identified, report.salvaged), (1, 1));
    assert_eq!((report.sold, report.traded, report.stored), (1, 2, 1));
}

#[test]
fn a_step_that_never_works_ends_after_three_items() {
    let mut start = scenario(town(), 0);
    for _ in 0..5 {
        start = start.carries(sword(BLUE).interaction(Item::IDENTIFIED));
    }
    let sim = start.start();
    sim.world(|world| world.lose_next_of(999, is_final));
    let report = before_run(&sim, &[SELL], Clearing::Usual).unwrap();
    assert_eq!(report.sold, 0);
    // Three items with three tries each
    assert_eq!(count(&sim, is_final), 9);
}

#[test]
fn stop_ends_it_in_the_middle() {
    let mut start = scenario(town(), 0);
    for _ in 0..5 {
        start = start.carries(sword(BLUE).interaction(Item::IDENTIFIED));
    }
    let sim = start.start();
    let play = Play::new();
    let button = play.control.clone();
    // When the first one is sold
    sim.world(|world| {
        world.lose_next_of(1, move |command| {
            if is_final(command) {
                button.stop();
            }
            false
        });
    });
    let stopped = manage_before_run(&play.session(&sim), &options(&[SELL]), Clearing::Usual);
    assert_eq!(stopped, Err(Error::Stopped));
    assert_eq!(count(&sim, is_final), 1);
}

#[test]
fn nothing_to_do_means_no_way_to_town() {
    let sim = scenario(Map::explorable(FIELD, Position::default()), 5_000)
        .map(town())
        .carries(sword(GOLD))
        .start();
    let report = before_run(&sim, &[SELL, IDENTIFY, SALVAGE], Clearing::Usual).unwrap();
    assert_eq!(report, Report::default());
    assert_eq!(count(&sim, |c| matches!(c, Command::Travel { .. })), 0);

    // With full bags it goes there in any case, and identifies all
    let report = before_run(&sim, &[], Clearing::Full).unwrap();
    assert!(report.has_travelled);
    assert_eq!(report.identified, 1);
    assert_eq!(carried(&sim, SWORD), 1);
}

#[test]
fn gold_above_the_usual_is_shared_out_or_spent() {
    // Utils-Storage.au3: InventoryManagementBeforeRun
    let sim = scenario(town(), 17_600).start();
    before_run(
        &sim,
        &["Store items.Gold", "Buy items.Lockpicks"],
        Clearing::Usual,
    )
    .unwrap();
    assert_eq!((gold(&sim), carried(&sim, LOCKPICK)), (10_000, 0));

    let sim = scenario(town(), 17_600).start();
    before_run(&sim, &["Buy items.Lockpicks"], Clearing::Usual).unwrap();
    assert_eq!((gold(&sim), carried(&sim, LOCKPICK)), (10_100, 5));

    // The trader has no obsidian, so it is ecto
    let sim = scenario(town(), 24_000).start();
    let shard = "Buy items.Rare Materials.Obsidian Shard";
    let report = before_run(&sim, &[shard], Clearing::Usual).unwrap();
    assert_eq!((gold(&sim), carried(&sim, ECTO)), (12_000, 2));
    assert_eq!(report.bought, [(ECTO, 2)]);
    assert_eq!(carried(&sim, OBSIDIAN), 0);
}

#[test]
fn a_full_purse_is_emptied_before_a_sale() {
    let sim = scenario(town(), 99_950)
        .carries(sword(BLUE).interaction(Item::IDENTIFIED))
        .start();
    let report = before_run(&sim, &[SELL], Clearing::Usual).unwrap();
    assert_eq!((report.sold, gold(&sim)), (1, 10_100));
}

#[test]
fn unidentified_golds_are_put_away_first() {
    let store = "Store items.Unidentified gold items";
    let start = || scenario(town(), 1_000).carries(sword(GOLD)).start();
    let sim = start();
    before_run(&sim, &[store, "Identify items.Gold"], Clearing::Usual).unwrap();
    assert_eq!((stored(&sim, SWORD), gold(&sim)), (1, 1_000));
    // To make room they are identified instead, so that they can be sold
    let sim = start();
    let sell = "Sell items.Weapons and offhands.Gold.Sword.Req 9";
    let report = before_run(&sim, &[store, sell], Clearing::Full).unwrap();
    assert_eq!((report.identified, report.sold), (1, 1));
}

#[test]
fn salvage_takes_items_out_of_the_equipment_pack() {
    let sim = scenario(town(), 0)
        .bag(BagIndex::EQUIPMENT_PACK, 5)
        .carries(kit(SALVAGE_KIT, 10))
        .carries(sword(WHITE))
        .start();
    let play = Play::new();
    let session = play.session(&sim);
    assert_eq!(gw_api::inventory::fill_equipment_pack(&session), Ok(1));
    let report = before_run(&sim, &[SALVAGE], Clearing::Usual).unwrap();
    assert_eq!((report.salvaged, carried(&sim, IRON)), (1, 4));
}

#[test]
fn in_the_middle_of_a_run_it_stays_where_it_is_while_there_are_kits() {
    let field = || {
        scenario(Map::explorable(FIELD, Position::default()), 5_000)
            .map(town())
            .carries(sword(BLUE))
            .carries(sword(WHITE))
    };
    let ticked = [IDENTIFY, SALVAGE, SELL];
    let sim = field()
        .carries(kit(SALVAGE_KIT, 1))
        .carries(kit(IDENTIFICATION_KIT, 1))
        .start();
    let play = Play::new();
    let report = manage_mid_run(&play.session(&sim), &options(&ticked)).unwrap();
    assert!(!report.has_travelled);
    assert_eq!((report.identified, report.salvaged, report.sold), (1, 1, 0));
    assert_eq!(gold(&sim), 5_000);

    // Without them it clears the bags in town and buys one of each. The one for the salvage in town has uses left
    let sim = field().start();
    let report = manage_mid_run(&play.session(&sim), &options(&ticked)).unwrap();
    assert!(report.has_travelled);
    assert_eq!((report.identified, report.salvaged, report.sold), (1, 1, 1));
    let kits = (
        carried(&sim, SALVAGE_KIT),
        carried(&sim, IDENTIFICATION_KIT),
    );
    assert_eq!(kits, (1, 1), "{:?}", report.problems);
    assert_eq!(report.bought.len(), 2);
}

#[test]
fn only_the_kit_that_is_used_up_is_bought() {
    let sim = scenario(Map::explorable(FIELD, Position::default()), 5_000)
        .map(town())
        .carries(kit(IDENTIFICATION_KIT, 1))
        .start();
    let play = Play::new();
    let report = manage_mid_run(&play.session(&sim), &options(&[IDENTIFY, SALVAGE])).unwrap();
    assert_eq!(report.bought, [(SALVAGE_KIT, 1)]);
    assert_eq!(gold(&sim), 5_000 - 100);
}

#[test]
fn with_a_simple_identification_kit_nobody_travels_for_a_better_one() {
    let sim = scenario(Map::explorable(FIELD, Position::default()), 5_000)
        .map(town())
        .carries(kit(ModelId(2989), 5))
        .carries(kit(SALVAGE_KIT, 5))
        .carries(sword(BLUE))
        .start();
    let play = Play::new();
    let report = manage_mid_run(&play.session(&sim), &options(&[IDENTIFY])).unwrap();
    assert_eq!((report.identified, report.has_travelled), (1, false));
}

#[test]
fn a_kit_that_runs_out_in_the_middle_of_a_run_leaves_the_rest() {
    let sim = scenario(Map::explorable(FIELD, Position::default()), 5_000)
        .map(town())
        .carries(kit(SALVAGE_KIT, 1))
        .carries(kit(IDENTIFICATION_KIT, 1))
        .carries(sword(WHITE))
        .carries(sword(WHITE))
        .start();
    let play = Play::new();
    let report = manage_mid_run(&play.session(&sim), &options(&[SALVAGE])).unwrap();
    assert_eq!((report.salvaged, report.problems.len()), (1, 1));
    assert_eq!(carried(&sim, SWORD), 1);
    assert!(!report.has_travelled);
}

#[test]
fn sorting_puts_each_kind_in_its_place() {
    let sim = scenario(town(), 0)
        .bag(BagIndex::new(1).unwrap(), 6)
        .carries(sword(GOLD))
        .carries(cloth(5))
        .carries(sword(BLUE))
        .carries(Stuff::lockpicks(1).kind(9).rarity(WHITE))
        .start();
    let play = Play::new();
    let session = play.session(&sim);
    gw_engine::sort_bags(&session, 5).unwrap();
    let bag = session.bag(BagIndex::new(1).unwrap()).unwrap().unwrap();
    let items = bag.items.iter();
    let order: Vec<_> = items
        .map(|(slot, item)| (*slot, item.model, item.rarity))
        .collect();
    // Utils-Storage.au3: SortInventory. Weapons stand at the end, blue ones before golds
    let expected = [
        (1, LOCKPICK, Some(WHITE)),
        (2, CLOTH, Some(WHITE)),
        (5, SWORD, Some(BLUE)),
        (6, SWORD, Some(GOLD)),
    ];
    assert_eq!(order, expected);
}

/// Everything the settings want, in full bags, with only some of it permitted.
fn clear_with(permitted: Permitted) -> (Sim, Report) {
    let sim = scenario(town(), 20_000)
        .carries(kit(SALVAGE_KIT, 10))
        .carries(kit(IDENTIFICATION_KIT, 10))
        .carries(sword(BLUE))
        .carries(sword(BLUE).interaction(Item::IDENTIFIED))
        .carries(sword(WHITE))
        .carries(cloth(5))
        .start();
    let sell_white = "Sell items.Weapons and offhands.White.Sword.Req 9";
    let mut options = options(&[
        IDENTIFY,
        SELL,
        sell_white,
        SALVAGE,
        STORE_CLOTH,
        "Store items.Gold",
        "Buy items.Lockpicks",
    ]);
    options.rules = options.rules.permit(permitted);
    let play = Play::new();
    let report = manage_before_run(&play.session(&sim), &options, Clearing::Full).unwrap();
    (sim, report)
}

#[test]
fn what_is_not_permitted_is_not_done_whatever_the_settings_say() {
    let nothing = Permitted::default();
    let (sim, report) = clear_with(nothing);
    assert_eq!(report, Report::default());
    assert_eq!((carried(&sim, SWORD), gold(&sim)), (3, 20_000));

    let sell = Permitted {
        sell: true,
        ..nothing
    };
    let (sim, report) = clear_with(sell);
    assert_eq!((report.identified, report.salvaged), (0, 0));
    assert_eq!((report.sold, report.stored), (1, 0));
    // The white one is wanted for its materials too, and the other is not identified
    assert_eq!(carried(&sim, SWORD), 2);
    assert_eq!(carried(&sim, LOCKPICK), 6);

    let store = Permitted {
        store: true,
        ..nothing
    };
    let (sim, report) = clear_with(store);
    assert_eq!((report.stored, report.sold), (1, 0));
    assert_eq!((gold(&sim), carried(&sim, LOCKPICK)), (10_000, 0));
}

#[test]
fn full_bags_stay_as_they_are_if_nothing_may_be_stored() {
    let sim = scenario(town(), 1_000)
        .bag(BagIndex::new(1).unwrap(), 3)
        .carries(kit(SALVAGE_KIT, 10))
        .carries(sword(WHITE))
        .carries(sword(GOLD))
        .start();
    let mut options = options(&[SALVAGE]);
    options.rules = options.rules.permit(Permitted {
        store: false,
        ..Permitted::ALL
    });
    let play = Play::new();
    let report = manage_before_run(&play.session(&sim), &options, Clearing::Usual).unwrap();
    assert_eq!((report.salvaged, report.problems.len()), (0, 1));
    assert_eq!(count(&sim, |c| matches!(c, Command::MoveItem { .. })), 0);
}

#[test]
fn a_material_that_could_not_be_salvaged_is_not_sold_instead() {
    let ecto = Stuff::new(ECTO).kind(MATERIAL).rarity(WHITE);
    let sim = scenario(town(), 0)
        .carries(ecto.salvages_into(IRON, 1))
        .start();
    let name = "items.Rare Materials.Glob of Ectoplasm";
    let ticked = [&*format!("Salvage {name}"), &*format!("Sell {name}")];
    // No kit, and no gold for one
    let report = before_run(&sim, &ticked, Clearing::Usual).unwrap();
    assert_eq!((report.salvaged, report.traded), (0, 0));
    assert_eq!(carried(&sim, ECTO), 1);
}
