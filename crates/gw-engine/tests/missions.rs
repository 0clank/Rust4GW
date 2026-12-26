//! Playing a mission by its goals.

// The rule against `unwrap` is for bots, and its exception does not reach the helpers of a test file
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use gw_core::*;
use gw_engine::*;
use gw_sim::mission::{Do, If, Mission, Step};
use gw_sim::*;

const BOSS: ModelId = ModelId(77);
/// A mission that is lost leads back to the outpost, and one that is won to another map.
const WON: MapId = ELSEWHERE;

/// Two rooms, joined by a door on a plane of its own.
fn ground() -> Ground {
    let line = |door: char| format!("{}{door}{}", "#".repeat(20), "#".repeat(20));
    let lines = [line('.'), line('.'), line('.'), line('.')];
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let gap = format!("{}#", ".".repeat(20));
    Ground::drawn(&lines)
        .plane(&[".", &gap, &gap, "."])
        .joined((0, at(3_900.0, 500.0)), (1, at(4_100.0, 500.0)))
        .joined((0, at(4_300.0, 500.0)), (1, at(4_100.0, 500.0)))
        .door(1)
}

fn area(mission: Mission) -> Map {
    Map::explorable(FIELD, at(500.0, 500.0))
        .ground(ground())
        .mission(mission.leads_to(WON))
}

fn fighter() -> Character {
    Character::new().skill(SimSkill::damage(100, 250))
}

fn boss(x: f32) -> Foe {
    Foe::at(x, 500.0).damage(1).model(BOSS).named("boss")
}

fn wins(needs: If) -> Step {
    Step::new("won").needs(needs).does(Do::Win)
}

fn goal(name: &str, x: f32) -> MissionGoal {
    MissionGoal {
        name: name.to_owned(),
        way: vec![at(x, 500.0)],
        ..MissionGoal::default()
    }
}

fn dead(at: Option<Position>) -> Vec<MissionFoe> {
    vec![MissionFoe { model: BOSS, at }]
}

fn mission(play: &Play, sim: &Sim, goals: &[MissionGoal], limit: u64) -> Result<Ended> {
    let session = play.session(sim);
    let mut walker = Walker::start(&session)?;
    walker.mission(&session, goals, ms(limit), &mut || Ok(()))
}

#[test]
fn a_closed_gate_is_waited_for_until_the_boss_behind_it_is_dead() {
    let opens = Step::new("opens")
        .needs(If::Passed(ms(90_000)))
        .does(Do::Open(1));
    let plan = Mission::new()
        .step(opens)
        .step(wins(If::Dead("boss".to_owned())));
    let sim = scenario(area(plan).foe(boss(7_500.0)))
        .player(fighter())
        .hard_mode()
        .start();
    let play = Play::new();
    let kill = MissionGoal {
        dead: dead(None),
        ..goal("Kill the boss", 6_000.0)
    };
    assert_eq!(
        mission(&play, &sim, &[kill], 600_000),
        Ok(Ended::MapChanged)
    );
    assert_eq!(sim.map().unwrap().id, WON);
    let died = when(&sim, |what| matches!(what, Happened::Died(_))).unwrap();
    assert!((ms(90_000)..ms(130_000)).contains(&died), "{died:?}");
    // It neither gave the way up nor took waiting for being stuck
    assert!(!play.has_message("No way leads to"));
    assert!(!play.has_message("does not get on"));
}

#[test]
fn a_dragon_beside_the_way_is_fought_until_it_is_weak_enough() {
    // The gate to it never opens
    let plan = Mission::new().step(wins(If::Below("boss".to_owned(), 0.5)));
    let sim = scenario(area(plan).foe(boss(4_900.0).health(2_000).moves(Moves::Never)))
        .player(fighter())
        .start();
    let play = Play::new();
    let weaken = MissionGoal {
        below: Some((BOSS, 0.5)),
        ..goal("Weaken the dragon", 3_800.0)
    };
    assert_eq!(
        mission(&play, &sim, &[weaken], 600_000),
        Ok(Ended::MapChanged)
    );
    assert_eq!(sim.map().unwrap().id, WON);
    let died = when(&sim, |what| matches!(what, Happened::Died(_)));
    assert_eq!(died, None);
}

#[test]
fn goals_that_were_reached_before_their_turn_are_left_out() {
    // Another one of the same kind is far away from the place of the goal
    let plan = Mission::new()
        .step(Step::new("open").does(Do::Open(1)))
        .step(wins(If::Dead("boss".to_owned())));
    let map = area(plan).foe(boss(2_500.0)).foe(
        Foe::at(7_800.0, 500.0)
            .damage(1)
            .model(ModelId(5))
            .named("boss"),
    );
    let sim = scenario(map).player(fighter()).start();
    let play = Play::new();
    let goals = [
        MissionGoal {
            reach: Some(at(3_500.0, 500.0)),
            ..goal("Go to the gate", 3_500.0)
        },
        MissionGoal {
            dead: dead(Some(at(2_500.0, 500.0))),
            ..goal("Kill the boss", 2_500.0)
        },
        goal("Kill the rest", 7_800.0),
    ];
    assert_eq!(mission(&play, &sim, &goals, 600_000), Ok(Ended::MapChanged));
    let told = play.messages_with("Next goal");
    assert_eq!(
        told,
        ["Next goal: Go to the gate", "Next goal: Kill the rest"]
    );
}

#[test]
fn a_mission_ends_at_its_time_limit_and_when_the_user_stops_it() {
    let play = Play::new();
    let never = || area(Mission::new());
    let sim = scenario(never()).start();
    let behind = [goal("Go through the gate", 6_000.0)];
    let ended = mission(&play, &sim, &behind, 60_000);
    assert!(matches!(ended, Err(Error::Timeout { .. })), "{ended:?}");

    let control = play.control.clone();
    let sim = scenario(never())
        .at(ms(20_000), move |_| control.stop())
        .start();
    assert_eq!(mission(&play, &sim, &behind, 60_000), Err(Error::Stopped));
}
