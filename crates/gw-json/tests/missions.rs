//! Plays bots that enter a mission and win it by its goals.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::*;
use gw_api::travel::Districts;
use gw_core::*;
use gw_json::{Choices, JsonBot, read_file, read_text};
use gw_sim::mission::{Do, If, Mission, Step};
use gw_sim::*;

// GWA2_ID_Maps.au3: the outpost and the mission have the same ID
const SANCTUM: MapId = MapId(226);
// https://wiki.guildwars.com/wiki/Imperial_Sanctum: the party is in Divine Path after it
const DIVINE_PATH: MapId = MapId(351);
/// Shiro, as the bot of the mission calls the model.
const SHIRO: ModelId = ModelId(4174);

fn bot() -> JsonBot {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"));
    let path = path.join("../../bots/missions/factions/imperial_sanctum.json");
    let file = read_file(&path, june()).unwrap();
    JsonBot::new(&file, Choices::new(Districts::Europe, Difficulty::Normal)).unwrap()
}

/// The outpost, the mission with a boss who does this much damage, and what follows.
fn start(damage: u32) -> Sim {
    let edge = |y| Edge {
        y,
        left: -1_000.0,
        right: 7_000.0,
    };
    let ground = Ground::drawn(&[]).trapezoid(Trapezoid {
        plane: 0,
        top: edge(1_000.0),
        bottom: edge(-3_000.0),
    });
    let boss = Foe::at(5_000.0, -1_500.0)
        .model(SHIRO)
        .named("Shiro")
        .damage(damage);
    let wins = Step::new("won")
        .needs(If::Dead("Shiro".to_owned()))
        .does(Do::Win);
    let mission = Mission::new().step(wins).leads_to(DIVINE_PATH);
    let sanctum = Map::explorable(SANCTUM, at(0.0, 0.0)).ground(ground);
    let outpost = Map::outpost(SANCTUM, at(0.0, 0.0)).challenge(SANCTUM);
    Scenario::new(outpost)
        .map(sanctum.foe(boss).mission(mission))
        .map(Map::outpost(DIVINE_PATH, at(0.0, 0.0)))
        .start()
}

#[test]
fn a_mission_is_entered_and_won_from_its_outpost() {
    let sim = start(1);
    let played = play(&bot(), &sim);
    assert_eq!(played.result, Ok(()));
    let has_won = |entry: &Entry| entry.what == Happened::Won;
    assert!(sim.log().iter().any(has_won));
    assert_eq!(arrivals(&sim, DIVINE_PATH).len(), 1);
}

#[test]
fn a_lost_mission_is_no_success_although_it_leads_to_another_map() {
    let sim = start(100_000);
    let played = play(&bot(), &sim);
    assert!(played.error().contains("the party was wiped"));
    assert!(arrivals(&sim, DIVINE_PATH).is_empty());
}

#[test]
fn mistakes_in_a_mission_are_found_before_it_begins() {
    let read = |goal: &str| {
        let text = format!(
            r#"{{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Test", "duration": 20,
            "start": "IMPERIAL_SANCTUM", "actions": [
                {{"do": "enter_mission", "map": "IMPERIAL_SANCTUM"}},
                {{"do": "mission", "map": "DIVINE_PATH", "goals": [{goal}]}}
            ]}}"#
        );
        read_text(&text, Path::new("test.json"), june()).map(|_| ())
    };
    let right = r#"{"name": "Weaken it", "way": [[1, 2]], "below": {"model": 7, "percent": 25}, "reach": [3, 4]}"#;
    assert!(read(right).is_ok());
    for wrong in [
        // Without a name nobody knows what the bot does
        r#"{"way": [[1, 2]]}"#,
        // Nobody can have less than nothing, and everybody has less than all
        r#"{"name": "Kill it", "below": {"model": 7, "percent": 0}}"#,
        r#"{"name": "Kill it", "below": {"model": 7, "percent": 100}}"#,
        r#"{"name": "Kill it", "dead": [{"modle": 7}]}"#,
        "",
    ] {
        assert!(read(wrong).is_err(), "{wrong}");
    }
}
