//! What a run picks up, carries and uses: items, chests, consumables, gold and faction points.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::*;
use gw_api::travel::Districts;
use gw_core::*;
use gw_engine::LootRules;
use gw_json::{Allowed, Choices, JsonBot, read_text};
use gw_sim::*;

// GWA2_ID_Maps.au3: ID_CAVALON, ID_ASPENWOOD_GATE_LUXON, ID_MOUNT_QINKAI
const TOWN: MapId = MapId(193);
const GATE: MapId = MapId(389);
const FIELD: MapId = MapId(200);

// GWA2_ID_Items.au3 and GWA2_ID_Skills.au3
const CUPCAKE: ModelId = ModelId(22269);
const CUPCAKE_EFFECT: SkillId = SkillId(1945);
const LOCKPICK: ModelId = ModelId(22751);
// GWA2_ID.au3: CHESTS_ARRAY
const CHEST: u32 = 8141;

fn bot(choices: Choices, fields: &str, fight: &str) -> JsonBot {
    let text = format!(
        r#"{{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Test", "duration": 20,
        "start": "ASPENWOOD_GATE_LUXON", "party": {{"team": "keep"}}, {fields}
        "fight": {{"chase": true{fight}}}, "actions": [
            {{"do": "exit", "at": [500, 0], "map": "MOUNT_QINKAI"}},
            {{"do": "clear", "at": [3000, 0]}},
            {{"do": "clear", "at": [3000, 1500]}}
        ]}}"#
    );
    let file = read_text(&text, Path::new("test.json"), june()).unwrap();
    JsonBot::new(&file, choices).unwrap()
}

fn choices() -> Choices {
    let wanted = ["Gold", "Keys"].map(|name| (name.to_owned(), true));
    Choices {
        loot: LootRules::new(wanted),
        ..Choices::new(Districts::Europe, Difficulty::Normal)
    }
}

fn scenario(field: Map) -> Scenario {
    let gate = Map::outpost(GATE, at(0.0, 0.0)).exit(at(500.0, 0.0), FIELD, at(0.0, 0.0));
    let town = Map::outpost(TOWN, at(8_500.0, -1_100.0));
    let player = Character::new().skill(SimSkill::damage(100, 200));
    Scenario::new(town).map(gate).map(field).player(player)
}

fn field() -> Map {
    Map::explorable(FIELD, at(0.0, 0.0))
}

fn cupcakes(count: u32) -> Stuff {
    let time = ms(10 * 60_000);
    Stuff::new(CUPCAKE)
        .stack(count)
        .effect(CUPCAKE_EFFECT, time)
}

#[test]
fn gold_and_chests_are_taken_along_the_way_unless_the_bot_does_not_want_them() {
    for (fight, gold, lockpicks) in [
        ("", 30, 4),
        (r#", "chests": false"#, 20, 5),
        (r#", "loot": false"#, 0, 4),
    ] {
        let field = field()
            .foe(Foe::at(3_000.0, 0.0).drops(Stuff::gold(20)))
            .chest(at(3_000.0, 900.0), CHEST, [Stuff::gold(10)]);
        let sim = scenario(field).carries(Stuff::lockpicks(5)).start();
        assert_eq!(play(&bot(choices(), "", fight), &sim).result, Ok(()));
        let carried = sim.world(|world| (world.gold().carried, world.carried(LOCKPICK)));
        assert_eq!(carried, (gold, lockpicks), "{fight}");
    }
}

#[test]
fn a_required_consumable_that_is_missing_refuses_the_run() {
    let needs = r#""use": {"items": {"BIRTHDAY_CUPCAKE": "required"}},"#;
    let sim = scenario(field()).start();
    let played = play(&bot(choices(), needs, ""), &sim);
    assert!(matches!(played.result, Err(Error::Refused(_))));
    assert!(played.error().contains("BIRTHDAY_CUPCAKE"));
    assert_eq!(sim.commands(), []);

    // With it, it is used, whatever the user permits
    let sim = scenario(field()).carries(cupcakes(3)).start();
    assert_eq!(play(&bot(choices(), needs, ""), &sim).result, Ok(()));
    assert_eq!(sim.world(|world| world.carried(CUPCAKE)), 2);
}

#[test]
fn what_is_only_allowed_needs_the_permission_of_the_user() {
    let uses = r#""use": {"items": {"BIRTHDAY_CUPCAKE": "allowed"}},"#;
    for (other, left) in [(false, 3), (true, 2)] {
        let allowed = Allowed {
            other,
            ..Allowed::default()
        };
        let choices = Choices {
            allowed,
            ..choices()
        };
        let sim = scenario(field()).carries(cupcakes(3)).start();
        assert_eq!(play(&bot(choices, uses, ""), &sim).result, Ok(()));
        assert_eq!(sim.world(|world| world.carried(CUPCAKE)), left);
    }
}

#[test]
fn an_allowed_conset_is_saved_for_hard_mode() {
    const ITEMS: [&str; 3] = [
        "ARMOR_OF_SALVATION",
        "ESSENCE_OF_CELERITY",
        "GRAIL_OF_MIGHT",
    ];
    let models = ITEMS.map(|name| gw_data::ITEMS.id(name).unwrap());
    for (mode, left) in [(Difficulty::Normal, 2), (Difficulty::Hard, 1)] {
        let allowed = Allowed {
            conset: true,
            ..Allowed::default()
        };
        let choices = Choices {
            allowed,
            mode,
            ..choices()
        };
        let mut scenario = scenario(field());
        for (name, model) in ITEMS.iter().zip(models) {
            let effect = gw_data::SKILLS.id(&format!("{name}_EFFECT")).unwrap();
            let item = Stuff::new(model).stack(2);
            scenario = scenario.carries(item.effect(effect, ms(30 * 60_000)));
        }
        let sim = scenario.start();
        let bot = bot(choices, r#""use": {"conset": "allowed"},"#, "");
        assert_eq!(play(&bot, &sim).result, Ok(()));
        let carried = models.map(|model| sim.world(|world| world.carried(model)));
        assert_eq!(carried, [left; 3], "{mode:?}");
    }
}

#[test]
fn full_bags_refuse_the_run() {
    let sim = scenario(field())
        .bag(BagIndex::new(1).unwrap(), 8)
        .carries(Stuff::new(ModelId(5)))
        .start();
    let free = gw_api::inventory::free_slots(&session(&sim), 5).unwrap();
    let needs = |count| format!(r#""free_slots": {count},"#);
    let played = play(&bot(choices(), &needs(free + 1), ""), &sim);
    assert!(matches!(played.result, Err(Error::Refused(_))));
    assert_eq!(sim.commands(), []);
    let played = play(&bot(choices(), &needs(free), ""), &sim);
    assert_eq!(played.result, Ok(()));
}

fn session(sim: &Sim) -> Session<'_> {
    Session::new(sim, Control::new(), 1, |_| {})
}

#[test]
fn takes_gold_out_of_the_storage_chest_for_the_run() {
    let gold = |carried, stored| Gold { carried, stored };
    for (before, after) in [
        (gold(30, 1_000), gold(150, 880)),
        // What is there already stays, and too little is no reason not to play
        (gold(500, 1_000), gold(500, 1_000)),
        (gold(30, 50), gold(30, 50)),
    ] {
        let sim = scenario(field()).gold(before).start();
        let played = play(&bot(choices(), r#""gold": 150,"#, ""), &sim);
        assert_eq!(played.result, Ok(()));
        assert_eq!(sim.world(|world| world.gold()), after);
    }
}

#[test]
fn hands_in_faction_points_before_they_are_too_many() {
    let points = |luxon| Factions {
        kurzick: 0,
        kurzick_max: 50_000,
        luxon,
        luxon_max: 50_000,
    };
    // Utils.au3: ManageFactionPointsFarm. Once less than 25000 fit
    for (before, after) in [(24_999, 24_999), (26_000, 1_000)] {
        // Utils.au3: ManageFactionPointsLuxonFarm
        let npc = Npc::at(9_076.0, -1_111.0).takes(Faction::Luxon);
        let town = Map::outpost(TOWN, at(8_500.0, -1_100.0)).npc(npc);
        let gate = Map::outpost(GATE, at(0.0, 0.0)).exit(at(500.0, 0.0), FIELD, at(0.0, 0.0));
        let sim = Scenario::new(gate)
            .map(town)
            .map(field())
            .factions(points(before))
            .start();
        let played = play(&bot(choices(), r#""faction": "luxon","#, ""), &sim);
        assert_eq!(played.result, Ok(()));
        assert_eq!(sim.factions().unwrap().luxon, after);
    }
}

#[test]
fn faction_points_that_cannot_be_handed_in_do_not_stop_the_run() {
    let sim = scenario(field())
        .factions(Factions {
            kurzick: 0,
            kurzick_max: 50_000,
            luxon: 40_000,
            luxon_max: 50_000,
        })
        .start();
    let played = play(&bot(choices(), r#""faction": "luxon","#, ""), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.warnings_with("were not handed in"), 1);
}

#[test]
fn the_files_of_the_user_are_read_or_said_to_be_wrong() {
    let conf = std::env::temp_dir().join(format!("gw-json-conf-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&conf);
    let mut read = choices();
    assert_eq!(read.read_files(&conf), [""; 0]);
    let standard = Choices::new(Districts::Europe, Difficulty::Normal);
    assert_eq!(read, standard);

    std::fs::create_dir_all(conf.join("loot")).unwrap();
    // The names of the original
    let loot = conf.join("loot/Default Loot Configuration.json");
    std::fs::write(&loot, r#"{"Pick up items": {"Gold": true}}"#).unwrap();
    std::fs::write(conf.join("teams.json"), "{").unwrap();
    let problems = read.read_files(&conf);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("teams"), "{problems:?}");
    assert_eq!(read.loot, LootRules::new([("Gold".to_owned(), true)]));
    std::fs::remove_dir_all(&conf).unwrap();
}
