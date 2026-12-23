//! The options of the user that count for every bot.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;
use std::time::Duration;

use common::*;
use gw_api::travel::Districts;
use gw_core::*;
use gw_data::{ITEMS, SKILLS};
use gw_json::{Allowed, Choices, FactionPoints, GeneralOptions, JsonBot, Status, read_text};
use gw_sim::*;

// GWA2_ID_Maps.au3: ID_CAVALON, ID_ASPENWOOD_GATE_LUXON, ID_MOUNT_QINKAI
const TOWN: MapId = MapId(193);
const GATE: MapId = MapId(389);
const FIELD: MapId = MapId(200);

fn bot(general: GeneralOptions, fields: &str) -> JsonBot {
    let choices = Choices {
        general,
        ..Choices::new(Districts::Europe, Difficulty::Normal)
    };
    bot_with(choices, fields)
}

fn bot_with(choices: Choices, fields: &str) -> JsonBot {
    let text = format!(
        r#"{{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Test", "duration": 20,
        "start": "ASPENWOOD_GATE_LUXON", {fields} "party": {{"team": "keep"}}, "actions": [
            {{"do": "exit", "at": [500, 0], "map": "MOUNT_QINKAI"}},
            {{"do": "clear", "at": [3000, 0]}},
            {{"do": "wait", "seconds": 60}},
            {{"do": "clear", "at": [3000, 500]}}
        ]}}"#
    );
    let file = read_text(&text, Path::new("test.json"), june()).unwrap();
    JsonBot::new(&file, choices).unwrap()
}

fn scenario(npc: Option<Npc>) -> Scenario {
    let town = Map::outpost(TOWN, at(8_500.0, -1_100.0));
    let town = match npc {
        Some(npc) => town.npc(npc),
        None => town,
    };
    let gate = Map::outpost(GATE, at(0.0, 0.0)).exit(at(500.0, 0.0), FIELD, at(0.0, 0.0));
    Scenario::new(gate)
        .map(town)
        .map(Map::explorable(FIELD, at(0.0, 0.0)))
}

fn is_weapon_set(command: &Command) -> bool {
    matches!(command, Command::ChangeWeaponSet(_))
}

#[test]
fn the_weapons_are_chosen_before_the_run_only_if_the_user_wants_it() {
    // A number that somebody wrote into the settings by hand does nothing either
    for (weapon_set, expected) in [(None, None), (Some(3), Some(3)), (Some(9), None)] {
        let general = GeneralOptions {
            weapon_set,
            ..GeneralOptions::default()
        };
        let sim = scenario(None).start();
        assert_eq!(play(&bot(general, ""), &sim).result, Ok(()));
        let set = sim.world(|world| world.weapon_set());
        assert_eq!(set.map(WeaponSet::number), expected);
        let outside = arrivals(&sim, FIELD)[0];
        let commands = sim.commands();
        let mut sets = commands
            .iter()
            .filter(|(_, command)| is_weapon_set(command));
        assert!(sets.all(|(when, _)| *when < outside));
    }
}

#[test]
fn a_lost_change_of_weapons_does_not_stop_the_run() {
    let general = GeneralOptions {
        weapon_set: Some(2),
        ..GeneralOptions::default()
    };
    let sim = scenario(None).start();
    sim.world(|world| world.lose_next_of(9, is_weapon_set));
    assert_eq!(play(&bot(general, ""), &sim).result, Ok(()));
}

#[test]
fn faction_points_are_given_for_what_the_user_wants() {
    // Utils.au3: ManageFactionPointsFarm. 28 times 1000, and 5 times 5000
    for (faction_points, answer, left) in [
        (FactionPoints::Donate, None, 3_500),
        (FactionPoints::Materials, Some(0x80_0501), 3_500),
        (FactionPoints::Scrolls, Some(0x80_1C02), 500),
    ] {
        let mut npc = Npc::at(9_076.0, -1_111.0).takes(Faction::Luxon);
        if let Some(answer) = answer {
            npc = npc.answer(DialogId(answer), move |world: &mut World| {
                world.set_factions(points(left));
            });
        }
        let sim = scenario(Some(npc)).factions(points(28_500)).start();
        let general = GeneralOptions {
            faction_points,
            ..GeneralOptions::default()
        };
        let played = play(&bot(general, r#""faction": "luxon","#), &sim);
        assert_eq!(played.result, Ok(()));
        assert_eq!(played.warnings, [""; 0]);
        assert_eq!(sim.factions().unwrap().luxon, left);
        let donations = count(&sim, |command| matches!(command, Command::DonateFaction(_)));
        assert_eq!(donations > 0, answer.is_none());
    }
}

#[test]
fn the_status_is_only_touched_if_the_user_wants_it() {
    for (status, expected) in [
        (None, None),
        (Some(Status::Offline), Some(OnlineStatus::Offline)),
        (Some(Status::Online), Some(OnlineStatus::Online)),
    ] {
        let general = GeneralOptions {
            status,
            ..GeneralOptions::default()
        };
        let sim = scenario(None).start();
        assert_eq!(play(&bot(general, ""), &sim).result, Ok(()));
        assert_eq!(sim.world(|world| world.status()), expected);
    }
}

#[test]
fn whispers_are_only_counted_if_the_user_wants_it() {
    for flash_whispers in [false, true] {
        let general = GeneralOptions {
            flash_whispers,
            ..GeneralOptions::default()
        };
        let sim = scenario(None).start();
        assert_eq!(play(&bot(general, ""), &sim).result, Ok(()));
        sim.world(World::whisper);
        assert_eq!(sim.whispers(), Ok(flash_whispers.then_some(1)));
    }
}

#[test]
fn a_feast_is_kept_up_in_a_bot_that_asks_for_nothing() {
    let feast = ITEMS.id("EMPOWERING_FEAST").unwrap();
    for (is_wanted, left) in [(false, 9), (true, 7)] {
        let effect = SKILLS.id("WELL_SUPPLIED").unwrap();
        let time = Duration::from_secs(40);
        let stuff = Stuff::new(feast).stack(9).effect(effect, time);
        let sim = scenario(None).carries(stuff).start();
        let choices = Choices {
            allowed: Allowed {
                feast: is_wanted,
                ..Allowed::default()
            },
            ..Choices::new(Districts::Europe, Difficulty::Normal)
        };
        assert_eq!(play(&bot_with(choices, ""), &sim).result, Ok(()));
        assert_eq!(sim.world(|world| world.carried(feast)), left);
    }
}

fn points(luxon: u32) -> Factions {
    Factions {
        kurzick: 0,
        kurzick_max: 50_000,
        luxon,
        luxon_max: 50_000,
    }
}
