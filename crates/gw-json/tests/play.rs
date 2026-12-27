//! Plays bots on the simulated game.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

mod common;

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use common::*;
use gw_api::travel::Districts;
use gw_core::*;
use gw_json::{Choices, JsonBot, read_file, read_text};
use gw_sim::*;

// GWA2_ID_Maps.au3: ID_CAVALON, ID_ASPENWOOD_GATE_LUXON, ID_MOUNT_QINKAI
const TOWN: MapId = MapId(193);
const GATE: MapId = MapId(389);
const FIELD: MapId = MapId(200);
const FLESH_OF_MY_FLESH: u32 = 791;

fn choices() -> Choices {
    Choices::new(Districts::Europe, Difficulty::Normal)
}

/// A bot from Aspenwood Gate to Mount Qinkai. `more` are fields after the others, each with a comma in front.
fn bot_with(more: &str, actions: &[&str]) -> JsonBot {
    let text = format!(
        r#"{{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Test", "duration": 20,
        "start": "ASPENWOOD_GATE_LUXON", "party": {{"team": "keep"}},
        "fight": {{"chase": true, "loot": false, "chests": false}}, "actions": [{}]{more}}}"#,
        actions.join(", ")
    );
    let file = read_text(&text, Path::new("test.json"), june()).unwrap();
    JsonBot::new(&file, choices()).unwrap()
}

fn bot(actions: &[&str]) -> JsonBot {
    bot_with("", actions)
}

const EXIT: &str = r#"{"do": "exit", "at": [500, 0], "map": "MOUNT_QINKAI"}"#;
const CLEAR: &str = r#"{"do": "clear", "note": "Yetis", "at": [3000, 0]}"#;

fn town() -> Map {
    Map::outpost(TOWN, at(0.0, 0.0))
}

fn gate() -> Map {
    Map::outpost(GATE, at(0.0, 0.0)).exit(at(500.0, 0.0), FIELD, at(0.0, 0.0))
}

fn field() -> Map {
    Map::explorable(FIELD, at(0.0, 0.0))
}

/// The player is in the town, and Aspenwood Gate leads to this field.
fn scenario(field: Map) -> Scenario {
    Scenario::new(town()).map(gate()).map(field)
}

#[test]
fn the_whole_vanquish_of_mount_qinkai() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"));
    let path = path.join("../../bots/vanquishes/mount_qinkai.json");
    let file = read_file(&path, june()).unwrap();
    let bot = JsonBot::new(&file, choices()).unwrap();
    // The game begins at the gate, in normal mode
    let sim = demo::scenario().start();
    // The state of the vanquish is gone once the player is back
    let counts = Rc::new(RefCell::new(None));
    let seen = counts.clone();
    let game = sim.clone();
    let session = Session::new(&sim, Control::new(), 1, move |event| {
        if let Event::Step { name, .. } = event
            && name == "check_vanquished"
        {
            *seen.borrow_mut() = Some((game.vanquish(), game.party().map(|party| party.hard_mode)));
        }
    });
    assert_eq!(bot.run(&session), Ok(()));

    // 29 groups of 3 foes, and 4 of a boss with 2 others
    let vanquished = Vanquish {
        killed: 99,
        left: 0,
    };
    assert_eq!(counts.take(), Some((Ok(vanquished), Ok(true))));
    // Utils.au3: TakeFactionBlessing without a bribe
    let answers = sim.log().into_iter().filter_map(|entry| match entry.what {
        Happened::Answered { dialog, .. } => Some(dialog.0),
        _ => None,
    });
    assert_eq!(answers.collect::<Vec<_>>(), [0x85, 0x86]);
    assert_eq!(arrivals(&sim, demo::MOUNT_QINKAI).len(), 1);
    assert_eq!(map_of(&sim), demo::ASPENWOOD_GATE);
}

#[test]
fn travels_sets_the_mode_fights_and_comes_back() {
    let sim = scenario(field().group(2, Foe::at(3_000.0, 0.0))).start();
    let bot = bot_with(
        r#", "mode": "hard""#,
        &[EXIT, CLEAR, r#"{"do": "check_vanquished"}"#],
    );
    let played = play(&bot, &sim);
    assert_eq!(played.result, Ok(()));
    let step = |number, name: &str| (number, 3, name.to_owned());
    assert_eq!(
        played.steps,
        [
            step(1, "exit, Mount Qinkai"),
            step(2, "Yetis"),
            step(3, "check_vanquished")
        ]
    );
    assert_eq!(map_of(&sim), GATE);
    // GWA2_ID.au3: $ID_EUROPE is 2
    let is_outside =
        |command: &Command| matches!(command, Command::Travel { region, .. } if region.0 != 2);
    assert_eq!(count(&sim, is_outside), 0);
}

#[test]
fn the_user_decides_the_mode_if_the_bot_does_not() {
    for (more, is_hard) in [
        ("", false),
        (r#", "mode": "user""#, false),
        (r#", "mode": "hard""#, true),
    ] {
        let sim = scenario(field()).start();
        assert_eq!(play(&bot_with(more, &[EXIT]), &sim).result, Ok(()));
        assert_eq!(sim.party().unwrap().hard_mode, is_hard, "{more}");
    }
}

#[test]
fn a_variant_is_played_instead_of_the_bot() {
    let text = format!(
        r#"{{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Test", "duration": 20,
        "start": "ASPENWOOD_GATE_LUXON", "party": {{"team": "keep"}}, "mode": "normal", "actions": [{EXIT}],
        "variants": [{{"name": "Easy"}}, {{"name": "Hard", "mode": "hard", "actions": [{EXIT}, {CLEAR}]}}]}}"#
    );
    let file = read_text(&text, Path::new("test.json"), june()).unwrap();
    let chosen = |variant: Option<&str>| Choices {
        variant: variant.map(str::to_owned),
        ..choices()
    };
    for (variant, steps, is_hard) in [(None, 1, false), (Some("Hard"), 2, true)] {
        let sim = scenario(field()).start();
        let played = play(&JsonBot::new(&file, chosen(variant)).unwrap(), &sim);
        assert_eq!(played.result, Ok(()));
        assert_eq!(played.steps.len(), steps);
        assert_eq!(sim.party().unwrap().hard_mode, is_hard);
    }
    // Rather nothing than something else than the user chose
    let mistakes = JsonBot::new(&file, chosen(Some("Gone"))).err().unwrap();
    assert!(mistakes[0].reason.contains("Gone"), "{mistakes:?}");
}

#[test]
fn an_exit_that_does_not_open() {
    let closed = Map::outpost(GATE, at(0.0, 0.0));
    let sim = Scenario::new(closed).map(field()).start();
    let played = play(&bot(&[EXIT, CLEAR]), &sim);
    let error = played.error();
    assert!(
        error.contains("action 1 (exit, Mount Qinkai) failed"),
        "{error}"
    );
    assert_eq!(played.numbers(), [1]);
}

#[test]
fn a_mode_that_cannot_be_set() {
    let sim = scenario(field()).start();
    sim.world(|world| {
        world.lose_next_of(u32::MAX, |c| matches!(c, Command::SetDifficulty(_)));
    });
    let played = play(&bot_with(r#", "mode": "hard""#, &[EXIT]), &sim);
    assert!(played.error().contains("hard mode"), "{:?}", played.result);
    assert_eq!(played.steps, []);
}

/// A foe that kills a lone player, with a shrine out of its sight.
fn deadly_field() -> Map {
    field()
        .foe(Foe::at(3_000.0, 0.0).health(100_000).damage(200))
        .shrine(at(-1_000.0, 0.0))
}

#[test]
fn a_wiped_party_is_revived_and_goes_on_with_the_same_point() {
    let sim = scenario(deadly_field()).start();
    // The second time the foe is weaker
    sim.world(|world| {
        world.after(ms(60_000), |world| {
            for foe in world.foes() {
                world.kill(foe.id);
            }
        });
    });
    let last = r#"{"do": "clear", "at": [4000, 0]}"#;
    let played = play(&bot(&[EXIT, CLEAR, last]), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.numbers(), [1, 2, 3]);
    assert!(played.warnings_with("wiped at action 2 (Yetis)") >= 1);
    // It walked to the point again after it was alive
    let log = sim.log();
    let revived = log
        .iter()
        .rfind(|entry| matches!(entry.what, Happened::Revived(_)))
        .unwrap();
    let went_back = |(when, command): &(Duration, Command)| {
        *when > revived.at && *command == Command::Move(at(3_000.0, 0.0))
    };
    assert!(sim.commands().iter().any(went_back));
}

#[test]
fn too_many_wipes_end_the_run() {
    let sim = scenario(deadly_field()).start();
    let played = play(&bot(&[EXIT, CLEAR, CLEAR]), &sim);
    let error = played.error();
    // Utils-Agents.au3: IsRunFailed allows 5
    assert!(error.contains("wiped 6 times"), "{error}");
    assert!(error.contains("action 2 (Yetis)"), "{error}");
    assert_eq!(played.warnings_with("The party was wiped"), 5);
    assert_eq!(map_of(&sim), GATE);
}

#[test]
fn wipes_end_the_run_although_the_action_is_optional() {
    let sim = scenario(deadly_field()).start();
    let optional = r#"{"do": "clear", "at": [3000, 0], "optional": true}"#;
    let played = play(&bot(&[EXIT, optional, optional]), &sim);
    assert!(played.error().contains("wiped 6 times"));
    assert_eq!(played.numbers(), [1, 2]);
}

#[test]
fn a_party_that_nobody_revives() {
    let map = field().foe(Foe::at(3_000.0, 0.0).health(100_000).damage(200));
    let sim = scenario(map).start();
    let played = play(&bot(&[EXIT, CLEAR, CLEAR]), &sim);
    assert!(
        played.error().contains("stayed dead"),
        "{:?}",
        played.result
    );
    // One death is one wipe, however long it lasts
    assert_eq!(played.warnings_with("The party was wiped"), 1);
    assert_eq!(map_of(&sim), GATE);
}

#[test]
fn an_action_during_which_the_player_dies_is_done_again() {
    // `run` does not fight, and the hero revives the player
    let healer = Character::new().skill(SimSkill::revive(FLESH_OF_MY_FLESH));
    let sim = scenario(field()).hero(HeroId(25), healer).start();
    let run = r#"{"do": "run", "points": [[3000, 0]]}"#;
    let killer = sim.clone();
    let session = Session::new(&sim, Control::new(), 1, move |event| {
        if matches!(event, Event::Step { number: 2, .. }) {
            killer.world(|world| world.after(ms(3_000), |world| world.kill_player()));
        }
    });
    assert_eq!(bot(&[EXIT, run]).run(&session), Ok(()));
    let revived = |entry: &Entry| matches!(entry.what, Happened::Revived(_));
    let revived = sim.log().into_iter().rfind(revived).unwrap().at;
    let after = |(when, command): &(Duration, Command)| {
        *when > revived && *command == Command::Move(at(3_000.0, 0.0))
    };
    assert!(sim.commands().iter().any(after));
}

/// Where nobody can revive the player, waiting for it only costs time.
#[test]
fn a_bot_that_ends_with_the_death_of_the_player_does_not_wait_for_help() {
    let pause = r#"{"do": "pause", "seconds": 10}"#;
    let dies_with = |fields| {
        let sim = scenario(field()).at(ms(20_000), |world| world.kill_player());
        let played = play(
            &bot_with(fields, &[EXIT, pause, pause, pause, CLEAR]),
            &sim.start(),
        );
        assert!(played.result.is_err());
        played
    };
    let ends = dies_with(r#", "ends_with_death": true"#);
    assert!(ends.error().contains("the player died"), "{}", ends.error());
    assert!(ends.took < ms(40_000), "{:?}", ends.took);
    let waits = dies_with("");
    assert!(waits.took > ends.took + ms(30_000), "{:?}", waits.took);
}

/// A farm cannot go on without a group: the others would come at another time than they should.
#[test]
fn nobody_is_pulled_where_no_foes_are() {
    let sim = || scenario(field().group(3, Foe::at(3_000.0, 0.0))).start();
    let pull = |x: u32| format!(r#"{{"do": "pull", "at": [{x}, 0], "range": "earshot"}}"#);
    let there = play(&bot(&[EXIT, &pull(3_000)]), &sim());
    assert_eq!(there.result, Ok(()));
    let elsewhere = play(&bot(&[EXIT, &pull(9_000)]), &sim());
    let error = elsewhere.error();
    assert!(error.contains("there are no foes near 9000, 0"), "{error}");
}

/// Seen in House zu Heltzer: the straight line to the point led into a wall, and the run failed.
#[test]
fn a_run_goes_around_a_wall() {
    let (open, wall) = ("###############", "............###");
    let ground = Ground::drawn(&[open, open, open, wall, wall, open, open]);
    let gate = Map::outpost(GATE, at(300.0, 200.0)).ground(ground).exit(
        at(2700.0, 1300.0),
        FIELD,
        at(0.0, 0.0),
    );
    let sim = Scenario::new(gate).map(field()).start();
    let run = r#"{"do": "run", "points": [[300, 1100], [2400, 1200]]}"#;
    let exit = r#"{"do": "exit", "at": [2700, 1300], "map": "MOUNT_QINKAI"}"#;
    let played = play(&bot(&[run, exit]), &sim);
    assert_eq!(played.result, Ok(()));
}

#[test]
fn an_optional_action_that_fails_is_left_out() {
    // No priest is there
    let blessing = |more: &str| {
        format!(r#"{{"do": "blessing", "note": "Priest", "at": [0, 0], "faction": "luxon"{more}}}"#)
    };
    let sim = scenario(field()).start();
    let played = play(
        &bot(&[EXIT, &blessing(r#", "optional": true"#), CLEAR]),
        &sim,
    );
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.numbers(), [1, 2, 3]);
    assert_eq!(played.warnings_with("action 2 (Priest) failed"), 1);

    let sim = scenario(field()).start();
    let played = play(&bot(&[EXIT, &blessing(""), CLEAR]), &sim);
    assert!(played.error().contains("action 2 (Priest) failed"));
    assert_eq!(played.numbers(), [1, 2]);
}

const HERE: &str = r#"{"do": "clear", "note": "Yetis", "at": [3000, 0], "here": "MOUNT_QINKAI"}"#;

#[test]
fn begins_where_the_character_is() {
    let sim = Scenario::new(field()).map(gate()).start();
    let played = play(&bot(&[EXIT, HERE]), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.numbers(), [2]);
    assert_eq!(map_of(&sim), GATE);
    // And from anywhere else at the start
    let played = play(&bot(&[EXIT, HERE]), &scenario(field()).start());
    assert_eq!(played.numbers(), [1, 2]);
}

#[test]
fn begins_in_the_outpost_if_the_mode_is_not_right_where_it_is() {
    let sim = Scenario::new(field()).map(gate()).start();
    let played = play(&bot_with(r#", "mode": "hard""#, &[EXIT, HERE]), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.numbers(), [1, 2]);
    assert!(sim.party().unwrap().hard_mode);
}

#[test]
fn stop_ends_the_run_at_once_and_sends_nothing_more() {
    let sim = scenario(field()).start();
    let control = Control::new();
    let button = control.clone();
    sim.world(|world| world.after(ms(30_000), move |_| button.stop()));
    let far = r#"{"do": "clear", "at": [30000, 0], "optional": true}"#;
    let played = play_with(&bot(&[EXIT, far, far]), &sim, control);
    assert_eq!(played.result, Err(Error::Stopped));
    assert!(played.took < ms(30_200), "{:?}", played.took);
    assert_eq!(map_of(&sim), FIELD);
    let late = |(when, _): &(Duration, Command)| *when > ms(30_100);
    assert!(!sim.commands().iter().any(late));
}

#[test]
fn a_run_that_takes_too_long_ends_in_the_middle_of_an_action() {
    let sim = scenario(field()).start();
    // It needs 34 minutes for the way and may take an hour, but the run only 20 minutes. `optional` does not save it
    let far =
        r#"{"do": "clear", "note": "Far", "at": [600000, 0], "timeout": 3600, "optional": true}"#;
    let played = play(
        &bot_with(r#", "max_duration": 20"#, &[EXIT, far, far]),
        &sim,
    );
    let error = played.error();
    assert!(error.contains("1200 s"), "{error}");
    assert!(error.contains("action 2 (Far)"), "{error}");
    assert_eq!(played.numbers(), [1, 2]);
    let limit = ms(1_200_000);
    // With the way back
    assert!(
        (limit..limit + ms(15_000)).contains(&played.took),
        "{:?}",
        played.took
    );
    assert_eq!(map_of(&sim), GATE);
}

#[test]
fn a_point_that_takes_too_long_is_left_out() {
    // Utils.au3: MoveAggroAndKill ends as if it had arrived
    let sim = scenario(field()).start();
    let far = r#"{"do": "clear", "at": [30000, 0], "timeout": 20}"#;
    let played = play(&bot(&[EXIT, far, CLEAR]), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.numbers(), [1, 2, 3]);
    assert_eq!(played.warnings_with("the time is over"), 1);
}

#[test]
fn foes_that_are_left_are_no_success() {
    let map = field()
        .foe(Foe::at(3_000.0, 0.0))
        .foe(Foe::at(-4_000.0, 0.0));
    let sim = scenario(map).start();
    let bot = bot_with(
        r#", "mode": "hard""#,
        &[EXIT, CLEAR, r#"{"do": "check_vanquished"}"#],
    );
    let played = play(&bot, &sim);
    let error = played.error();
    assert!(error.contains("1 foes are left"), "{error}");
    assert!(error.contains("action 3"), "{error}");
    assert_eq!(map_of(&sim), GATE);
}

#[test]
fn walking_into_the_portal_too_early_is_no_problem() {
    let sim = scenario(field()).start();
    let through = r#"{"do": "run", "points": [[1000, 0], [1000, 1000]]}"#;
    let played = play(&bot(&[through, EXIT, CLEAR]), &sim);
    assert_eq!(played.result, Ok(()));
    // The exit has nothing left to do
    assert_eq!(played.numbers(), [1, 3]);
}

#[test]
fn a_map_where_the_bot_does_not_go_ends_the_run() {
    let sim = scenario(field()).start();
    sim.world(|world| world.after(ms(30_000), |world| world.change_map(TOWN)));
    let far = r#"{"do": "clear", "note": "Far", "at": [20000, 0], "optional": true}"#;
    let played = play(&bot(&[EXIT, far, CLEAR]), &sim);
    let error = played.error();
    assert!(error.contains("came to Cavalon"), "{error}");
    assert!(error.contains("action 2 (Far)"), "{error}");
    assert_eq!(played.numbers(), [1, 2]);
}

#[test]
fn resigns_travels_and_stays_in_the_last_outpost() {
    let sim = scenario(field()).start();
    let travel = r#"{"do": "travel", "map": "CAVALON"}"#;
    let played = play(&bot(&[EXIT, r#"{"do": "resign"}"#, travel]), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(count(&sim, |c| *c == Command::Resign), 1);
    assert_eq!(arrivals(&sim, GATE).len(), 2);
    assert_eq!(map_of(&sim), TOWN);
}

#[test]
fn waits_and_fights_back() {
    let sim = scenario(field()).start();
    let ambush = sim.clone();
    let times = Rc::new(RefCell::new(Vec::new()));
    let seen = times.clone();
    let session = Session::new(&sim, Control::new(), 1, move |event| {
        if let Event::Step { number, .. } = event {
            seen.borrow_mut().push(ambush.now());
            if number == 2 {
                ambush.world(|world| {
                    world.after(ms(5_000), |world| world.add_foe(Foe::at(500.0, 0.0)));
                });
            }
        }
    });
    let wait = r#"{"do": "wait", "seconds": 60}"#;
    assert_eq!(
        bot(&[EXIT, wait, r#"{"do": "resign"}"#]).run(&session),
        Ok(())
    );
    let waited = times.borrow()[2] - times.borrow()[1];
    assert!((ms(60_000)..ms(61_000)).contains(&waited), "{waited:?}");
    let died = |entry: &Entry| matches!(entry.what, Happened::Died(_));
    assert!(count(&sim, |c| matches!(c, Command::Attack(_))) > 0);
    assert!(sim.log().iter().any(died));
}

#[test]
fn a_way_back_that_fails_does_not_spoil_the_run() {
    let sim = Scenario::new(gate()).map(field()).start();
    sim.world(|world| {
        world.lose_next_of(u32::MAX, |c| matches!(c, Command::Travel { .. }));
    });
    let played = play(&bot(&[EXIT, CLEAR]), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.warnings_with("way back"), 1);
}

/// Breaker Hollow, behind Mount Qinkai.
const HOLLOW: MapId = MapId(278);
const WALK: &str = r#"{"do": "walk_to", "map": "BREAKER_HOLLOW"}"#;

/// Open ground around a point.
fn around(map: Map, middle: Position) -> Map {
    let edge = |y| Edge {
        y,
        left: middle.x - 6_000.0,
        right: middle.x + 6_000.0,
    };
    map.ground(Ground::drawn(&[]).trapezoid(Trapezoid {
        plane: 0,
        top: edge(middle.y + 3_000.0),
        bottom: edge(middle.y - 3_000.0),
    }))
}

/// The exits are where `connections.txt` of `gw-data` has them.
fn on_the_way(field: Map) -> Sim {
    let out = at(-5_478.0, 13_710.0);
    let gate = Map::outpost(GATE, at(-4_000.0, 13_000.0));
    let gate = around(gate, out).exit(out, FIELD, at(12_000.0, -2_126.0));
    let hollow = around(Map::outpost(HOLLOW, at(0.0, 0.0)), at(16_890.0, -2_126.0));
    let field = around(field, at(14_000.0, -2_126.0));
    Scenario::new(gate).map(field).map(hollow).start()
}

fn into_hollow() -> Map {
    field().exit(at(16_890.0, -2_126.0), HOLLOW, at(16_000.0, -2_126.0))
}

#[test]
fn walks_to_a_town_behind_another_map() {
    let sim = on_the_way(into_hollow());
    let played = play(&bot(&[WALK, r#"{"do": "wait", "seconds": 1}"#]), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.numbers(), [1, 2]);
    assert_eq!(map_of(&sim), HOLLOW);
}

#[test]
fn a_party_that_is_wiped_on_the_way_walks_on() {
    // Kills the party until it is dead itself
    let foe = Foe::at(14_000.0, -2_126.0).health(100_000).damage(200);
    let sim = on_the_way(into_hollow().foe(foe).shrine(at(9_000.0, -2_126.0)));
    sim.world(|world| {
        world.after(ms(90_000), |world| {
            for foe in world.foes() {
                world.kill(foe.id);
            }
        });
    });
    let played = play(&bot(&[WALK]), &sim);
    assert_eq!(played.result, Ok(()));
    let is_revival = |entry: &Entry| matches!(entry.what, Happened::Revived(_));
    assert!(sim.log().iter().any(is_revival));
    assert_eq!(map_of(&sim), HOLLOW);
}

#[test]
fn a_walk_that_ends_halfway_says_why() {
    let sim = on_the_way(field());
    let played = play(&bot(&[WALK]), &sim);
    let error = played.error();
    assert!(error.contains("action 1 (walk_to"), "{error}");
    assert!(error.contains("16890, -2126"), "{error}");
}
