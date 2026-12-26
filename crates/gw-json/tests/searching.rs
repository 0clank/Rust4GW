//! Bots that begin where the player stands, and search the whole map.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;
use std::sync::Arc;

use common::*;
use gw_api::travel::Districts;
use gw_core::*;
use gw_engine::Permitted;
use gw_json::{Allowed, Choices, ItemChoices, JsonBot, read_file};
use gw_sim::*;

// GWA2_ID_Maps.au3: ID_CAVALON, ID_MOUNT_QINKAI
const TOWN: MapId = MapId(193);
const FIELD: MapId = MapId(200);

fn choices() -> Choices {
    // The bot goes by the mode of the area, not by this one
    Choices::new(Districts::Europe, Difficulty::Normal)
}

fn bot(name: &str, choices: Choices) -> JsonBot {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bots/auto");
    let file = read_file(&path.join(name), june()).unwrap();
    JsonBot::new(&file, choices).unwrap()
}

fn vanquish() -> JsonBot {
    bot("auto_vanquish.json", choices())
}

/// Two rooms, 4000 wide and 2200 high, with a door at the top. The player is in the left one.
fn ground() -> Ground {
    let door = "#".repeat(41);
    let wall = format!("{0}.{0}", "#".repeat(20));
    let mut lines = [&*wall; 11];
    lines[..3].fill(&door);
    Ground::drawn(&lines)
}

fn area() -> Map {
    Map::explorable(FIELD, at(1_000.0, 1_000.0)).ground(ground())
}

fn foe(x: f32, y: f32) -> Foe {
    Foe::at(x, y).damage(1)
}

fn scenario(area: Map) -> Scenario {
    let fighter = Character::new().skill(SimSkill::damage(100, 250));
    Scenario::new(area)
        .map(Map::outpost(TOWN, at(0.0, 0.0)))
        .player(fighter)
}

fn travels(sim: &Sim) -> usize {
    count(sim, |command| matches!(command, Command::Travel { .. }))
}

#[test]
fn auto_vanquish_clears_the_area_the_player_is_in_and_stays_there() {
    let map = area()
        .foe(foe(3_500.0, 300.0))
        .group(3, foe(7_800.0, 300.0));
    let sim = scenario(map).hard_mode().start();
    assert_eq!(play(&vanquish(), &sim).result, Ok(()));
    let foes = sim.world(|world| world.foes());
    assert!(foes.iter().all(|foe| !foe.is_enemy()));
    assert_eq!((map_of(&sim), travels(&sim)), (FIELD, 0));

    // Repeating it ends here
    let again = play(&vanquish(), &sim);
    assert!(matches!(&again.result, Err(Error::Refused(why)) if why.contains("vanquished")));
}

#[test]
fn auto_vanquish_goes_straight_to_a_foe_that_recordings_of_this_map_show() {
    // It is too far away for the compass, and without a recording the nearer end of the street is seen first
    let street = "#".repeat(60);
    let place = at(11_500.0, 300.0);
    let elsewhere = at(300.0, 300.0);
    let map = Map::explorable(FIELD, at(5_000.0, 300.0)).ground(Ground::drawn(&[&*street; 3]));
    let sim = scenario(map.foe(foe(place.x, place.y))).hard_mode().start();
    let known_foes = [(FIELD, vec![place]), (TOWN, vec![elsewhere])];
    let choices = Choices {
        known_foes: Arc::new(known_foes.into()),
        ..choices()
    };
    let played = play(&bot("auto_vanquish.json", choices), &sim);
    assert_eq!(played.result, Ok(()));
    let is_left = |c: &Command| matches!(c, Command::Move(to) if to.x < 4_500.0);
    assert_eq!(count(&sim, is_left), 0);
}

#[test]
fn auto_vanquish_is_refused_in_a_town_and_auto_explore_is_not() {
    let town = || Scenario::new(Map::outpost(TOWN, at(1_000.0, 1_000.0)).ground(ground()));
    let sim = town().start();
    let played = play(&vanquish(), &sim);
    assert!(matches!(played.result, Err(Error::Refused(_))));
    assert_eq!(sim.commands(), []);

    let sim = town().start();
    let explore = bot("auto_explore.json", choices());
    assert_eq!(play(&explore, &sim).result, Ok(()));
    let is_right = |c: &Command| matches!(c, Command::Move(to) if to.x > 6_000.0);
    assert!(count(&sim, is_right) > 0);
}

#[test]
fn full_bags_refuse_the_run_and_the_player_does_not_leave_to_clear_them() {
    let sell = Permitted {
        sell: true,
        store: true,
        ..Permitted::default()
    };
    let items = ItemChoices {
        permitted: sell,
        ..ItemChoices::default()
    };
    let sim = scenario(area()).bag(BagIndex::new(1).unwrap(), 4).start();
    let bot = bot("auto_vanquish.json", Choices { items, ..choices() });
    let played = play(&bot, &sim);
    assert!(matches!(&played.result, Err(Error::Refused(why)) if why.contains("5 free")));
    assert_eq!(sim.commands(), []);
}

#[test]
fn after_a_wipe_it_goes_on_and_the_sixth_one_ends_the_run() {
    let wiped = |times: u64| {
        // Far away and in the other room, so that it takes longer than the wipes
        let map = area().shrine(at(1_000.0, 1_000.0)).foe(foe(7_800.0, 300.0));
        let mut scenario = scenario(map).hard_mode();
        for time in 1..=times {
            scenario = scenario.at(ms(time * 13_000), |world| {
                // As if foes had been killed in between. In hard mode shrines do not work if everybody has -60%
                world.set_morale(Member::Player, 0);
                world.kill_party();
            });
        }
        scenario.start()
    };
    assert_eq!(play(&vanquish(), &wiped(1)).result, Ok(()));

    let sim = wiped(6);
    let played = play(&vanquish(), &sim);
    assert!(played.error().contains("the party was wiped"));
    // The search is not begun again
    assert!(played.took < ms(80_000), "{:?}", played.took);
}

#[test]
fn a_conset_is_used_in_hard_mode_and_again_when_it_ends() {
    let model = gw_data::ITEMS.id("GRAIL_OF_MIGHT").unwrap();
    let effect = gw_data::SKILLS.id("GRAIL_OF_MIGHT_EFFECT").unwrap();
    for is_hard in [false, true] {
        let item = Stuff::new(model).stack(3).effect(effect, ms(12_000));
        let mut scenario = scenario(area().foe(foe(7_800.0, 300.0))).carries(item);
        if is_hard {
            scenario = scenario.hard_mode();
        }
        let sim = scenario.start();
        let allowed = Allowed {
            conset: true,
            ..Allowed::default()
        };
        let bot = bot(
            "auto_vanquish.json",
            Choices {
                allowed,
                ..choices()
            },
        );
        assert_eq!(play(&bot, &sim).result, Ok(()));
        let used = 3 - sim.world(|world| world.carried(model));
        assert_eq!(used >= 2, is_hard, "{used}");
        assert!(is_hard || used == 0, "{used}");
    }
}

#[test]
fn stop_ends_the_run_at_once_and_the_player_stays() {
    for time in [100, 1_000, 12_000] {
        let control = Control::new();
        let stop = control.clone();
        let sim = scenario(area().foe(foe(3_500.0, 300.0)))
            .at(ms(time), move |_| stop.stop())
            .start();
        let played = play_with(&vanquish(), &sim, control);
        assert_eq!(played.result, Err(Error::Stopped));
        assert!(played.took <= ms(time + 60), "{:?}", played.took);
        assert_eq!(travels(&sim), 0);
    }
}

#[test]
fn auto_vanquish_is_not_finished_when_the_area_begins_anew() {
    let sim = scenario(area().foe(foe(7_800.0, 300.0)))
        .hard_mode()
        .at(ms(5_000), |world| world.change_map(FIELD))
        .start();
    let played = play(&vanquish(), &sim);
    assert!(matches!(&played.result, Err(Error::Failed(why)) if why.contains("not on the map")));
}
