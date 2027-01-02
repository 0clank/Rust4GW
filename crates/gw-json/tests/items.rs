//! The bags before a run: cleared as far as the user permits it, and nothing else.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

mod common;

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use common::*;
use gw_api::travel::Districts;
use gw_core::*;
use gw_engine::{InventoryRules, Permitted};
use gw_json::{
    Campaign, CampaignBot, CampaignChoices, Choices, ItemChoices, JsonBot, ProgressFile, dry_run,
    read_text,
};
use gw_sim::*;

// GWA2_ID_Maps.au3: ID_ASPENWOOD_GATE_LUXON, ID_MOUNT_QINKAI, ID_EYE_OF_THE_NORTH_DEFAULT and _WINTERSDAY
const GATE: MapId = MapId(389);
const FIELD: MapId = MapId(200);
const TRADE_TOWNS: [MapId; 2] = [MapId(642), MapId(821)];

// GWA2_ID.au3: ID_KOSS
const KOSS: HeroId = HeroId(6);

// GWA2_ID_Items.au3
const SALVAGE_KIT: ModelId = ModelId(2992);
const IDENTIFICATION_KIT: ModelId = ModelId(5899);
const IRON: ModelId = ModelId(948);
const CLOTH: ModelId = ModelId(925);
const SWORD: ModelId = ModelId(1);
const WHITE: u32 = 2621;
const BLUE: u32 = 2623;
const GOLD: u32 = 2624;

const SELL: &str = "Sell items.Weapons and offhands.Blue.Sword.Req 9";
const SALVAGE: &str = "Salvage items.Weapons and offhands.White.Sword.Req 9";
const STORE: &str = "Store items.Basic Materials.Bolt of Cloth";

fn sword(rarity: u32) -> Stuff {
    let mods = [[9, 0, 0x98, 0x27], [15, 21, 0xA8, 0xA7], [0, 0, 0, 0]];
    Stuff::new(SWORD)
        .kind(27)
        .rarity(rarity)
        .interaction(Item::INSCRIBABLE)
        .mods(&mods.concat())
        .value(100)
        .salvages_into(IRON, 4)
}

fn known_sword(rarity: u32) -> Stuff {
    sword(rarity).interaction(Item::IDENTIFIED)
}

fn cloth() -> Stuff {
    let cloth = Stuff::new(CLOTH).kind(11).rarity(WHITE);
    cloth.interaction(Item::BASIC_MATERIAL).stack(5)
}

fn kit(model: ModelId, uses: u32) -> Stuff {
    Stuff::kit(model, uses, 2).kind(29).rarity(WHITE)
}

fn choices(permitted: Permitted) -> Choices {
    let ticked = [SELL, SALVAGE, STORE, "Identify items.Blue"];
    let rune = "Keep components.Armor upgrades.All.Runes.Clarity";
    let rules = ticked.map(|name| (name.to_owned(), true)).into_iter();
    Choices {
        items: ItemChoices {
            permitted,
            ..ItemChoices::default()
        },
        item_rules: InventoryRules::new(rules.chain([(rune.to_owned(), false)])),
        ..Choices::new(Districts::Europe, Difficulty::Normal)
    }
}

/// Needs 3 free slots.
fn bot(choices: Choices, party: &str) -> JsonBot {
    let text = format!(
        r#"{{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Test", "duration": 20,
        "start": "ASPENWOOD_GATE_LUXON", "free_slots": 3, "party": {party},
        "fight": {{"loot": false, "chests": false}}, "actions": [
            {{"do": "exit", "at": [500, 0], "map": "MOUNT_QINKAI"}},
            {{"do": "clear", "at": [1000, 0], "here": "MOUNT_QINKAI"}}
        ]}}"#
    );
    let file = read_text(&text, Path::new("test.json"), june()).unwrap();
    JsonBot::new(&file, choices).unwrap()
}

const KEEP: &str = r#"{"team": "keep"}"#;

/// The first map, and the town where the original trades. A single bag with 5 slots.
fn scenario(first: Map) -> Scenario {
    let mut scenario = Scenario::new(first).bag(BagIndex::new(1).unwrap(), 5);
    for town in TRADE_TOWNS {
        // Utils.au3: NPCCoordinatesInTown
        let wares = [kit(SALVAGE_KIT, 25), kit(IDENTIFICATION_KIT, 100)];
        let map = Map::outpost(town, at(-2_500.0, 500.0));
        scenario = scenario.map(map.npc(Npc::at(-2_700.0, 1_075.0).merchant(wares)));
    }
    scenario
}

fn gate() -> Map {
    Map::outpost(GATE, at(0.0, 0.0)).exit(at(500.0, 0.0), FIELD, at(0.0, 0.0))
}

fn field() -> Map {
    Map::explorable(FIELD, at(0.0, 0.0))
}

fn visits_to_trade(sim: &Sim) -> usize {
    TRADE_TOWNS.map(|town| arrivals(sim, town).len())[..]
        .iter()
        .sum()
}

fn carried(sim: &Sim, model: ModelId) -> u32 {
    sim.world(|world| world.carried(model))
}

fn is_about_items(command: &Command) -> bool {
    use Command::*;
    matches!(
        command,
        SellItem { .. } | IdentifyItem { .. } | StartSalvage { .. } | MoveItem { .. }
    )
}

#[test]
fn full_bags_are_cleared_only_as_far_as_the_user_permits() {
    let start = || {
        let scenario = scenario(gate()).map(field()).carries(cloth());
        let scenario = scenario.carries(known_sword(BLUE));
        scenario.carries(known_sword(BLUE)).start()
    };
    let nothing = Permitted::default();
    let sim = start();
    let played = play(&bot(choices(nothing), KEEP), &sim);
    assert!(matches!(played.result, Err(Error::Refused(_))));
    assert!(played.error().contains("there are 2"), "{}", played.error());
    assert_eq!(sim.commands(), []);

    let sell = Permitted {
        sell: true,
        ..nothing
    };
    let sim = start();
    assert_eq!(play(&bot(choices(sell), KEEP), &sim).result, Ok(()));
    assert_eq!((carried(&sim, SWORD), carried(&sim, CLOTH)), (0, 5));
    assert_eq!((visits_to_trade(&sim), map_of(&sim)), (1, GATE));

    let store = Permitted {
        store: true,
        ..nothing
    };
    let sim = start();
    assert_eq!(play(&bot(choices(store), KEEP), &sim).result, Ok(()));
    assert_eq!((carried(&sim, SWORD), carried(&sim, CLOTH)), (2, 0));
    assert_eq!(count(&sim, |c| matches!(c, Command::SellItem { .. })), 0);
}

#[test]
fn with_enough_room_the_items_are_left_alone() {
    let sim = scenario(gate())
        .map(field())
        .carries(known_sword(BLUE))
        .carries(sword(WHITE))
        .start();
    let played = play(&bot(choices(Permitted::ALL), KEEP), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(count(&sim, is_about_items), 0);
    assert_eq!(visits_to_trade(&sim), 0);
}

#[test]
fn every_run_can_begin_with_identifying_and_salvaging_where_the_player_is() {
    let sim = scenario(gate())
        .map(field())
        .bag(BagIndex::new(1).unwrap(), 10)
        .carries(kit(SALVAGE_KIT, 5))
        .carries(kit(IDENTIFICATION_KIT, 5))
        .carries(sword(BLUE))
        .carries(sword(WHITE))
        .start();
    let mut choices = choices(Permitted::ALL);
    choices.items.every_run = true;
    assert_eq!(play(&bot(choices, KEEP), &sim).result, Ok(()));
    // The blue one could be sold now, but there is room
    assert_eq!((carried(&sim, SWORD), carried(&sim, IRON)), (1, 4));
    assert_eq!(visits_to_trade(&sim), 0);
}

#[test]
fn after_a_way_to_town_the_bot_begins_at_its_start_with_its_team() {
    // The bot could go on in the field, if its bags were not full
    let sim = scenario(field())
        .map(gate())
        .hero(KOSS, Character::new())
        .carries(known_sword(BLUE))
        .carries(known_sword(BLUE))
        .carries(cloth())
        .start();
    let team = r#"{"team": "bot", "required": true, "heroes": [{"hero": "Koss"}]}"#;
    let game = sim.clone();
    let hears = move |text: &str, _: &Control| {
        // The party can change in town
        if text.starts_with("Items: ") {
            game.send(&Command::KickHero(KOSS)).unwrap();
        }
    };
    let (result, said) = listen(&bot(choices(Permitted::ALL), team), &sim, hears);
    assert_eq!(result, Ok(()));
    assert!(
        said.contains(&"Items: 2 sold, 1 stored".to_owned()),
        "{said:?}"
    );
    let party = sim.party().unwrap();
    assert_eq!(party.heroes.len(), 1);
    // From the outpost it went there a second time
    assert_eq!(arrivals(&sim, FIELD).len(), 2);
    assert_eq!(visits_to_trade(&sim), 1);
}

#[test]
fn a_clearing_that_does_not_help_refuses_the_run_and_the_next_one_can_work() {
    let gold = || known_sword(GOLD);
    let sim = scenario(gate())
        .map(field())
        .carries(known_sword(BLUE))
        .carries(gold())
        .carries(gold())
        .start();
    let bot = bot(choices(Permitted::ALL), KEEP);
    let sales = |c: &Command| matches!(c, Command::SellItem { .. });
    // The merchant does not listen
    sim.world(|world| world.lose_next_of(3, sales));
    let played = play(&bot, &sim);
    assert!(
        matches!(played.result, Err(Error::Refused(_))),
        "{:?}",
        played.result
    );
    assert!(played.warnings_with("Not everything worked") == 1);
    assert_eq!(carried(&sim, SWORD), 3);

    assert_eq!(play(&bot, &sim).result, Ok(()));
    assert_eq!(carried(&sim, SWORD), 2);
}

/// Plays, and gives all messages. `hears` gets each one at once, with the buttons.
fn listen(bot: &dyn Bot, sim: &Sim, hears: impl Fn(&str, &Control)) -> (Result<()>, Vec<String>) {
    let said = Rc::new(RefCell::new(Vec::new()));
    let control = Control::new();
    let (all, button) = (said.clone(), control.clone());
    let session = Session::new(sim, control, 1, move |event| {
        if let Event::Message { text, .. } = event {
            hears(&text, &button);
            all.borrow_mut().push(text);
        }
    });
    let result = bot.run(&session);
    drop(session);
    (result, said.take())
}

#[test]
fn the_plan_is_shown_first_and_stop_still_saves_everything() {
    let sim = scenario(gate())
        .carries(known_sword(BLUE))
        .carries(sword(WHITE))
        .carries(known_sword(GOLD))
        .start();
    let bot = bot(choices(Permitted::ALL), KEEP);
    let (result, said) = listen(&bot, &sim, |text, control| {
        if text.contains("Press stop") {
            control.stop();
        }
    });
    assert_eq!(result, Err(Error::Stopped));
    assert_eq!(sim.commands(), []);
    let of_items: Vec<_> = said
        .iter()
        .filter(|text| text.starts_with("Bag "))
        .collect();
    assert_eq!(
        of_items,
        [
            "Bag 1, slot 1: Blue Sword (requires 9), number 1, will be sold to a merchant",
            "Bag 1, slot 2: Sword (requires 9), number 1, will be salvaged",
        ]
    );
}

#[test]
fn stop_in_the_middle_of_a_clearing_ends_it() {
    let sim = scenario(gate())
        .carries(known_sword(BLUE))
        .carries(known_sword(BLUE))
        .carries(known_sword(BLUE))
        .start();
    let control = Control::new();
    let button = control.clone();
    sim.world(|world| {
        world.lose_next_of(1, move |command| {
            if matches!(command, Command::SellItem { .. }) {
                button.stop();
            }
            false
        });
    });
    let played = play_with(&bot(choices(Permitted::ALL), KEEP), &sim, control);
    assert_eq!(played.result, Err(Error::Stopped));
    let sales = |c: &Command| matches!(c, Command::SellItem { .. });
    assert_eq!(count(&sim, sales), 1);
    assert_eq!(visits_to_trade(&sim), 1);
    // It did not go on to its start
    assert_ne!(map_of(&sim), GATE);
}

#[test]
fn a_dry_run_lists_every_item_and_sends_nothing() {
    let sim = scenario(gate())
        .carries(known_sword(BLUE))
        .carries(sword(WHITE))
        .carries(known_sword(BLUE).customised())
        .carries(Stuff::lockpicks(3).kind(9).rarity(WHITE))
        .carries(cloth())
        .start();
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    let sell = Permitted {
        sell: true,
        ..Permitted::default()
    };
    let lines = dry_run(&session, &choices(sell)).unwrap();
    let expected = [
        "Blue Sword (requires 9), number 1, would be sold to a merchant",
        "Sword (requires 9), number 1, stays. It would be salvaged, but that is off",
        "Blue Sword (requires 9), number 1, stays: it is customised",
        "3 x Lockpick, number 22751, stays: no setting is about it",
        "5 x Bolt of cloth, number 925, stays. It would be stored, but that is off",
    ];
    let expected = expected.iter().enumerate();
    let expected: Vec<_> = expected
        .map(|(index, text)| format!("Bag 1, slot {}: {text}", index + 1))
        .collect();
    assert_eq!(lines, expected);
    assert_eq!(sim.commands(), []);
}

#[test]
fn a_campaign_clears_the_bags_too_and_goes_on_if_they_stay_full() {
    let folder = std::env::temp_dir().join(format!("gw-json-items-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let step = folder.join("0001_EotN_All_First.json");
    let text = r#"{"format": "BotsHub campaign step", "start": "ASPENWOOD_GATE_LUXON",
        "actions": [{"do": "wait", "seconds": 1}]}"#;
    std::fs::write(&step, text).unwrap();
    for (permitted, sold) in [(Permitted::default(), 0), (Permitted::ALL, 2)] {
        let ground = Ground::drawn(&["###############"; 5]);
        let gate = Map::outpost(GATE, at(500.0, 500.0)).ground(ground);
        let sim = scenario(gate)
            .player(Character::new().professions(Profession::Mesmer, None))
            .carries(known_sword(BLUE))
            .carries(known_sword(BLUE))
            .carries(known_sword(GOLD))
            .start();
        let choices = CampaignChoices {
            user: choices(permitted),
            character: "Test One".into(),
            side: None,
            last: None,
            then: gw_json::Then::default(),
            progress: ProgressFile::new(folder.join("progress.ini")),
            local_time: || "2026-12-23 20:15".into(),
        };
        let campaign = Campaign::all_of([step.clone()]).remove(0);
        let bot = CampaignBot::new(campaign, choices, june()).unwrap();
        let played = play(&bot, &sim);
        assert_eq!(played.result, Ok(()));
        assert_eq!(carried(&sim, SWORD), 3 - sold);
        assert_eq!(played.warnings_with("inventory slots are free"), 1);
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn settings_that_are_not_there_or_broken_sell_nothing() {
    let conf = std::env::temp_dir().join(format!("gw-json-items-conf-{}", std::process::id()));
    std::fs::create_dir_all(conf.join("loot")).unwrap();
    std::fs::write(conf.join("loot/Broken.json"), "{").unwrap();
    std::fs::write(
        conf.join("loot/Mine.json"),
        r#"{"Sell items": {"Keys": true}}"#,
    )
    .unwrap();
    for (name, problems, sells) in [("Broken", 2, false), ("Gone", 1, false), ("Mine", 0, true)] {
        let mut choices = choices(Permitted::ALL);
        choices.loot_file = name.into();
        assert_eq!(choices.read_files(&conf).len(), problems, "{name}");
        assert_eq!(choices.item_rules.has_any("Sell items"), sells, "{name}");
        // Items are still picked up without the file. Mine says nothing about that
        assert_eq!(choices.loot.want_nothing(), name == "Mine", "{name}");
    }
    std::fs::remove_dir_all(&conf).unwrap();
}
