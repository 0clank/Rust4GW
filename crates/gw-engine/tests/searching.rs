//! Searching a whole map for foes, or only to see all of it.

// The rule against `unwrap` is for bots, and its exception does not reach the helpers of a test file
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use common::*;
use gw_core::*;
use gw_engine::*;
use gw_sim::*;

/// Three rooms side by side, each 4000 wide and 3000 high. The first two are joined at the top, the others at the bottom.
/// Behind the last one is a small room without a door.
fn rooms() -> Vec<String> {
    let line = |first: char, second: char| {
        let room = "#".repeat(20);
        format!("{room}{first}{room}{second}{room}.{}", "#".repeat(8))
    };
    let mut lines = vec![line('#', '.'); 2];
    lines.extend(vec![line('.', '.'); 11]);
    lines.extend(vec![line('.', '#'); 2]);
    lines
}

/// The middle of the rooms with a door.
const FIRST: Position = Position::new(2_000.0, 1_500.0);
const SECOND: Position = Position::new(6_200.0, 1_500.0);
const THIRD: Position = Position::new(10_400.0, 1_500.0);
/// In the middle of the room without a door.
const CLOSED: Position = Position::new(13_500.0, 1_500.0);

/// A chest in normal mode.
const CHEST: u32 = 4582;

fn ground(lines: &[String]) -> Ground {
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    Ground::drawn(&lines)
}

fn area() -> Map {
    Map::explorable(FIELD, FIRST).ground(ground(&rooms()))
}

fn foe(at: Position) -> Foe {
    Foe::at(at.x, at.y).damage(1)
}

fn fighter() -> Character {
    Character::new().skill(SimSkill::damage(100, 250))
}

fn sweep(play: &Play, sim: &Sim, how: Sweep) -> Result<Ended> {
    sweep_with(play, sim, how, &[])
}

/// Remembers how far the player gets to the right, looked at every half second.
fn track_to_the_right(mut scenario: Scenario, furthest: &Arc<AtomicU32>) -> Scenario {
    for step in 0..1_000 {
        let furthest = furthest.clone();
        scenario = scenario.at(ms(step * 500), move |world| {
            let x = world.player().map_or(0.0, |player| player.position.x);
            furthest.fetch_max(x as u32, Relaxed);
        });
    }
    scenario
}

/// With recordings that show foes at these places.
fn sweep_with(play: &Play, sim: &Sim, how: Sweep, known: &[Position]) -> Result<Ended> {
    let session = play.session(sim);
    let mut walker = Walker::start(&session)?;
    walker.set_known_foes(known.to_vec());
    walker.sweep(&session, &how, &mut || Ok(()))
}

#[test]
fn hard_mode_ends_as_soon_as_nothing_is_left() {
    let map = area()
        .group(2, foe(SECOND))
        .foe(foe(at(6_500.0, 400.0)))
        .foe(foe(at(9_000.0, 2_500.0)));
    let sim = scenario(map).player(fighter()).hard_mode().start();
    let play = Play::new();
    assert_eq!(sweep(&play, &sim, Sweep::HUNT), Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
    assert!(play.has_message("vanquished"));
    // The right half of the last room was not looked at any more
    assert!(player(&sim).position.x < 10_400.0);
    assert!(!play.has_message("does not get on"));
}

/// This foe appears once the player is so close to its place, and nobody knows of it before.
fn hide(world: &mut World, foe: Position, range: f32) {
    let me = world.player();
    if me.is_some_and(|me| me.position.distance_to(foe) < range) {
        world.add_foe(Foe::at(foe.x, foe.y).damage(1));
    } else {
        world.after(ms(100), move |world| hide(world, foe, range));
    }
}

#[test]
fn the_whole_map_is_walked_through_from_near_before_no_foe_left_is_believed() {
    // In the corners furthest from the doors
    let hidden = [at(300.0, 300.0), at(12_200.0, 2_700.0)];
    for is_hard in [true, false] {
        let mut scenario = scenario(area().foe(foe(SECOND))).player(fighter());
        for place in hidden {
            scenario = scenario.at(ms(0), move |world| hide(world, place, 1_000.0));
        }
        if is_hard {
            scenario = scenario.hard_mode();
        }
        let sim = scenario.start();
        assert_eq!(sweep(&Play::new(), &sim, Sweep::HUNT_ALL), Ok(Ended::Done));
        let died = |entry: &&Entry| matches!(entry.what, Happened::Died(_));
        let deaths = sim.log().iter().filter(died).count();
        assert_eq!(deaths, 3, "hard mode: {is_hard}");
    }
}

#[test]
fn normal_mode_ends_only_when_everything_was_seen() {
    // The game counts no foes there, so that nobody seems to be left from the beginning
    let map = area().foe(foe(at(3_000.0, 1_500.0))).foe(foe(SECOND));
    let furthest = Arc::new(AtomicU32::new(0));
    let scenario = track_to_the_right(scenario(map).player(fighter()), &furthest);
    let sim = scenario.start();
    let play = Play::new();
    assert_eq!(sweep(&play, &sim, Sweep::HUNT), Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
    assert!(play.has_message("In normal mode foes are not counted"));
    // The far end of the last room is at 12400, and it is seen from 3000 away or a little more
    let furthest = furthest.load(Relaxed);
    assert!(furthest > 9_200, "{furthest}");
}

#[test]
fn exploring_leaves_foes_alone_that_are_far_away() {
    // 1900 above the way through the bottom of the hall
    let hall = vec!["#".repeat(20); 14];
    let still = |x| foe(at(x, 2_700.0)).notices(0.0);
    let map = || {
        Map::explorable(FIELD, at(300.0, 300.0))
            .ground(ground(&hall))
            .foe(still(3_900.0))
    };
    let attacks = |sim: &Sim| count(sim, |c| matches!(c, Command::Attack(_)));
    let only_near = Sweep {
        cover: 3_000.0,
        ..Sweep::EXPLORE
    };
    let sim = scenario(map()).player(fighter()).start();
    assert_eq!(sweep(&Play::new(), &sim, only_near), Ok(Ended::Done));
    assert_eq!((living_foes(&sim), attacks(&sim)), (1, 0));

    let hunting = Sweep {
        hunt: true,
        ..only_near
    };
    let sim = scenario(map()).player(fighter()).start();
    assert_eq!(sweep(&Play::new(), &sim, hunting), Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
}

#[test]
fn exploring_works_in_a_town_and_hunting_is_refused_there() {
    let town = || Map::outpost(FIELD, FIRST).ground(ground(&rooms()));
    let sim = scenario(town()).start();
    let play = Play::new();
    assert_eq!(sweep(&play, &sim, Sweep::EXPLORE), Ok(Ended::Done));
    assert!(play.has_message("The search is over: "));

    let sim = scenario(town()).start();
    let ended = sweep(&Play::new(), &sim, Sweep::HUNT);
    assert!(matches!(ended, Err(Error::Refused(_))), "{ended:?}");
}

#[test]
fn foes_behind_a_wall_do_not_keep_it_going() {
    // Seen by the compass from the last room, but nobody can go there
    let map = area().foe(foe(SECOND)).foe(foe(CLOSED).notices(0.0));
    let sim = scenario(map).player(fighter()).start();
    assert_eq!(sweep(&Play::new(), &sim, Sweep::HUNT), Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 1);
    assert!(session(&sim).now() < ms(300_000));

    // Hard mode tells that one is left, and the map is searched three times for it
    let map = area().foe(foe(SECOND)).foe(foe(CLOSED).notices(0.0));
    let sim = scenario(map).player(fighter()).hard_mode().start();
    let ended = sweep(&Play::new(), &sim, Sweep::HUNT);
    let is_told = |why: &String| why.contains("3 times") && why.contains("1 foes killed, 1 left");
    assert!(
        matches!(&ended, Err(Error::Failed(why)) if is_told(why)),
        "{ended:?}"
    );
}

/// Length of the way that the player walks until the search is done.
fn way_walked(scenario: Scenario, how: Sweep) -> f32 {
    way_walked_with(scenario, how, &[])
}

fn way_walked_with(scenario: Scenario, how: Sweep, known: &[Position]) -> f32 {
    let places = Arc::new(Mutex::new(Vec::<Position>::new()));
    let mut scenario = scenario.player(fighter());
    for step in 0..300 {
        let places = places.clone();
        scenario = scenario.at(ms(step * 500), move |world| {
            let place = world.player().map(|player| player.position);
            places.lock().unwrap().extend(place);
        });
    }
    let ended = sweep_with(&Play::new(), &scenario.start(), how, known);
    assert_eq!(ended, Ok(Ended::Done));
    let places = places.lock().unwrap();
    let steps = places.windows(2).map(|it| it[0].distance_to(it[1]));
    steps.sum()
}

#[test]
fn a_short_side_is_seen_first_so_nobody_has_to_come_back_for_it() {
    // 12000 long, and one end is nearer than the other: 4000 and 6000 until it is in sight
    let street = vec!["#".repeat(60); 3];
    for x in [5_000.0, 7_000.0] {
        let map = || Map::explorable(FIELD, at(x, 300.0)).ground(ground(&street));
        // To the near end and then to the other one: 4000 + 10000. The other way around: 6000 + 10000
        let way = way_walked(scenario(map()), Sweep::EXPLORE);
        assert!((13_000.0..15_000.0).contains(&way), "from {x}: {way}");

        // The same with a foe on the long side that is known from the start: it is met on the way there
        let foe = foe(at(if x < 6_000.0 { 9_000.0 } else { 3_000.0 }, 300.0));
        let hunting = Sweep {
            hunt: true,
            whole: true,
            ..Sweep::EXPLORE
        };
        let way = way_walked(scenario(map().foe(foe.notices(0.0))), hunting);
        assert!((13_000.0..15_000.0).contains(&way), "from {x}: {way}");
    }
}

#[test]
fn each_dead_end_is_walked_into_once() {
    // A street with 5 side streets to the north, each 600 wide and 1200 from the next. They end at y = 3000
    let side_streets = format!("{}...", "...###".repeat(5));
    let mut lines = vec![side_streets; 12];
    lines.extend(vec!["#".repeat(33); 3]);
    let map = Map::explorable(FIELD, at(300.0, 300.0)).ground(ground(&lines));
    // The corners at the end, at y = 2900 and 200 to the side, are seen from y = 1920. So from the upper side of the street, at
    // y = 500, it is 1420 into each one and back again, except for the last one. In between are 4 * 1200, and 630 to the first
    let longest = 9.0 * 1_420.0 + 4.0 * 1_200.0 + 630.0;
    let way = way_walked(scenario(map), Sweep::EXPLORE);
    assert!(way < longest, "{way} of {longest}");
}

#[test]
fn a_bridge_over_ground_that_was_seen_is_not_walked_to() {
    // A street with a yard at its right end. From there one gets onto a bridge that lies over the street and ends at the left.
    // The game takes the lower ground for a point where there are both, so nobody can be sent along it
    let street = "#".repeat(43);
    let yard = format!("{}###", ".".repeat(40));
    let gate = format!("{}#######", ".".repeat(36));
    let ramp = format!("{}###....", ".".repeat(36));
    let bridge = format!("...{}....", "#".repeat(36));
    let nothing = ".".repeat(43);
    let ground = Ground::drawn(&[&gate, &yard, &yard, &street, &street, &street])
        .plane(&[&nothing, &ramp, &ramp, &bridge, &bridge, &nothing])
        .joined((0, at(7_500.0, 1_010.0)), (1, at(7_500.0, 990.0)));
    let map = Map::explorable(FIELD, at(300.0, 300.0)).ground(ground);
    // All of the yard and the ramp is seen from its middle, 8000 to the right and 600 up
    let way = way_walked(scenario(map), Sweep::EXPLORE);
    assert!((6_000.0..9_000.0).contains(&way), "{way}");
}

#[test]
fn a_passage_that_is_open_on_one_side_is_not_left_for_later() {
    // Something that the ground does not show stands in a street 600 wide, and leaves 250 free on the lower side. Beyond it is the
    // nearer end of the street, seen after 4000. Then it is 10000 to the other one. Going there first and coming back takes 16000
    let street = vec!["#".repeat(60); 3];
    let map = Map::explorable(FIELD, at(7_000.0, 300.0))
        .ground(ground(&street))
        .obstacle(at(8_500.0, 400.0), 150.0);
    let way = way_walked(scenario(map), Sweep::EXPLORE);
    assert!((13_000.0..15_500.0).contains(&way), "{way}");
}

/// A street, 12000 long.
fn street() -> Map {
    Map::explorable(FIELD, at(5_000.0, 300.0)).ground(ground(&vec!["#".repeat(60); 3]))
}

#[test]
fn the_player_goes_straight_to_the_places_where_recordings_show_foes() {
    // 6500 to the right, too far for the compass. Without the recording, the nearer end to the left is seen first, and the way
    // to the foe is 2000 + 2000 longer
    let place = at(11_500.0, 300.0);
    let map = street().foe(foe(place));
    let way = way_walked_with(scenario(map).hard_mode(), Sweep::HUNT, &[place]);
    assert!(way < 6_500.0, "{way}");
}

#[test]
fn foes_that_are_not_where_recordings_show_them_are_searched_for() {
    // The recording shows the foe at the other end, or where no way leads
    let cases = [
        (street(), at(300.0, 300.0), at(11_500.0, 300.0)),
        (area(), THIRD, CLOSED),
    ];
    for (map, place, known) in cases {
        let sim = scenario(map.foe(foe(place)))
            .player(fighter())
            .hard_mode()
            .start();
        let ended = sweep_with(&Play::new(), &sim, Sweep::HUNT, &[known]);
        assert_eq!((ended, living_foes(&sim)), (Ok(Ended::Done), 0));
    }
}

#[test]
fn recordings_that_show_only_some_of_the_foes_are_not_followed() {
    let place = at(11_500.0, 300.0);
    let map = street().foe(foe(place)).foe(foe(at(1_000.0, 300.0)));
    let sim = scenario(map).player(fighter()).hard_mode().start();
    let play = Play::new();
    let ended = sweep_with(&play, &sim, Sweep::HUNT, &[place]);
    assert_eq!((ended, living_foes(&sim)), (Ok(Ended::Done), 0));
    assert!(play.has_message("only 1 of 2 foes"));
}

#[test]
fn foes_that_hide_are_searched_from_near_if_the_game_says_that_some_are_left() {
    // The game counts the one behind the wall, so it is known that somebody is left
    let hidden = at(300.0, 300.0);
    let map = area().foe(foe(CLOSED).notices(0.0));
    let sim = scenario(map)
        .player(fighter())
        .hard_mode()
        .at(ms(0), move |world| hide(world, hidden, 1_000.0))
        .start();
    let play = Play::new();
    assert!(sweep(&play, &sim, Sweep::HUNT).is_err());
    assert!(play.has_message("Going closer to all ground"));
    assert_eq!(living_foes(&sim), 1);
}

#[test]
fn a_foe_that_was_seen_is_not_forgotten_while_nearer_ones_are_hunted() {
    // One foe stands at the right end of a hall. The three on the left lead the player so far away that the compass does not show
    // that one any more, and all ground there was seen from the start
    let hall = vec!["#".repeat(48); 3];
    let mut map = Map::explorable(FIELD, at(7_300.0, 300.0)).ground(ground(&hall));
    for x in [9_500.0, 5_300.0, 3_800.0, 2_300.0] {
        map = map.foe(foe(at(x, 300.0)).notices(0.0));
    }
    let sim = scenario(map).player(fighter()).hard_mode().start();
    let play = Play::new();
    assert_eq!(sweep(&play, &sim, Sweep::HUNT), Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
    assert!(!play.has_message("Going closer to all ground"));
}

#[test]
fn a_foe_that_was_given_up_is_hunted_as_soon_as_it_is_elsewhere() {
    // Things that the ground does not show stand across a hall 18000 long, with the foe behind them. The other end is much further
    // away, and not seen yet when the foe is given up. Then it is on the side of the player, as is another foe to which the game
    // gives the same number
    fn put_once(world: &mut World, is_given_up: Arc<AtomicBool>) {
        if is_given_up.load(Relaxed) {
            let id = world.foes()[0].id;
            world.put(id, at(9_000.0, 1_500.0));
        } else {
            world.after(ms(100), move |world| put_once(world, is_given_up));
        }
    }
    let hall = vec!["#".repeat(90); 15];
    let mut map = Map::explorable(FIELD, at(12_200.0, 1_500.0))
        .ground(ground(&hall))
        .foe(foe(at(14_400.0, 1_500.0)).notices(0.0));
    for y in [300.0, 900.0, 1_500.0, 2_100.0, 2_700.0] {
        map = map.obstacle(at(13_000.0, y), 450.0);
    }
    let is_given_up = Arc::new(AtomicBool::new(false));
    let put = is_given_up.clone();
    let sim = scenario(map)
        .player(fighter())
        .hard_mode()
        .at(ms(0), move |world| put_once(world, put))
        .start();
    let play = Play::new();
    let session = play.session(&sim);
    let mut between = || {
        is_given_up.store(play.has_message("Giving up foe"), Relaxed);
        Ok(())
    };
    let ended = Walker::start(&session)
        .and_then(|mut walker| walker.sweep(&session, &Sweep::HUNT, &mut between));
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
    assert_eq!(play.messages_with("Giving up foe").len(), 1);
    assert!(!play.has_message("Trying the places again"));
}

#[test]
fn a_foe_that_walks_away_is_followed_and_not_given_up_at_once() {
    // The player sees it at the other end of the street, and it goes back and forth there
    let street = vec!["#".repeat(60); 3];
    let foe = foe(at(5_000.0, 300.0)).notices(0.0);
    let away = vec![at(9_500.0, 300.0), at(5_000.0, 300.0)];
    let map = Map::explorable(FIELD, at(300.0, 300.0))
        .ground(ground(&street))
        .foe(foe.patrols(250.0, away));
    let sim = scenario(map).player(fighter()).hard_mode().start();
    let play = Play::new();
    assert_eq!(sweep(&play, &sim, Sweep::HUNT), Ok(Ended::Done));
    assert!(!play.has_message("Giving up foe"));
}

/// This foe comes once the player is past it, and walks away from the player. It sees nobody until it is attacked.
fn walk_off_behind(world: &mut World) {
    let me = world.player();
    if me.is_some_and(|me| me.position.x > 7_000.0) {
        let back_and_forth = vec![at(300.0, 300.0), at(3_500.0, 300.0)];
        let foe = foe(at(3_500.0, 300.0)).notices(0.0);
        world.add_foe(foe.patrols(200.0, back_and_forth));
    } else {
        world.after(ms(100), walk_off_behind);
    }
}

/// In simulated vanquishes the way led near to a foe on patrol, which went on a little before a fight began. The bot gave it up at once
/// and searched the whole map for it at the end.
#[test]
fn a_foe_that_the_way_only_led_near_to_is_gone_up_to() {
    let street = vec!["#".repeat(60); 3];
    let map = Map::explorable(FIELD, at(300.0, 300.0))
        .ground(ground(&street))
        .foe(foe(at(11_500.0, 300.0)));
    let scenario = scenario(map).player(fighter()).hard_mode();
    let sim = scenario.at(ms(0), walk_off_behind).start();
    let play = Play::new();
    assert_eq!(sweep(&play, &sim, Sweep::HUNT_ALL), Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
    assert!(!play.has_message("Giving up foe"));
}

/// On Unwaking Waters a foe walks around beside the exit to the outpost, where the bot never goes. In the simulation it searched the map
/// three times and failed.
#[test]
fn a_foe_beside_an_exit_is_lured_away_from_it() {
    let street = vec!["#".repeat(30); 3];
    let map = Map::explorable(FIELD, at(300.0, 300.0))
        .ground(ground(&street))
        .closed_exit(at(5_700.0, 300.0))
        .foe(foe(at(5_700.0, 300.0)));
    let sim = scenario(map).player(fighter()).hard_mode().start();
    let play = Play::new();
    assert_eq!(sweep(&play, &sim, Sweep::HUNT), Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
    assert!(!play.has_message("Searching the map again"));
}

#[test]
fn a_foe_beside_an_exit_that_does_not_come_is_given_up() {
    let street = vec!["#".repeat(30); 3];
    let map = Map::explorable(FIELD, at(300.0, 300.0))
        .ground(ground(&street))
        .closed_exit(at(5_700.0, 300.0))
        .foe(foe(at(5_700.0, 300.0)).notices(0.0))
        .foe(foe(at(2_500.0, 300.0)));
    let sim = scenario(map).player(fighter()).hard_mode().start();
    let play = Play::new();
    assert!(sweep(&play, &sim, Sweep::HUNT).is_err());
    assert_eq!(living_foes(&sim), 1);
    assert!(play.has_message("it does not come"));
}

/// Two halls beside each other with a wall in between, joined at the far right.
fn halls() -> Vec<String> {
    let mut lines = vec!["#".repeat(20); 3];
    lines.extend(vec![format!("{}###", ".".repeat(17)); 2]);
    lines.extend(vec!["#".repeat(20); 3]);
    lines
}

#[test]
fn a_foe_behind_a_wall_is_reached_around_it() {
    for is_hard in [true, false] {
        // In the hall above, 1000 from the player in a straight line, and it waits there
        let map = Map::explorable(FIELD, at(500.0, 300.0))
            .ground(ground(&halls()))
            .foe(foe(at(500.0, 1_300.0)).notices(0.0));
        let near = SimSkill::damage(100, 250).range(range::ADJACENT);
        let mut scenario = scenario(map).player(Character::new().skill(near));
        if is_hard {
            scenario = scenario.hard_mode();
        }
        let sim = scenario.start();
        let play = Play::new();
        assert_eq!(sweep(&play, &sim, Sweep::HUNT), Ok(Ended::Done));
        assert_eq!(living_foes(&sim), 0, "hard mode: {is_hard}");
        // Without waiting for the time limit of a fight
        assert!(!play.has_message("Gave up the fight"));
        assert!(session(&sim).now() < ms(120_000));
    }
}

#[test]
fn a_foe_that_was_given_up_is_hunted_again_before_the_end() {
    // Heals itself faster than it is hurt, until the player gets better skills. That is after it was fought
    // four times for three minutes and given up
    let map = area().foe(foe(SECOND).notices(0.0).health(2_000).heals(500.0));
    let better = [SimSkill::damage(100, 5_000)];
    let sim = scenario(map)
        .player(fighter().health(10_000))
        .at(ms(770_000), move |world| world.change_skills(&better))
        .start();
    let play = Play::new();
    assert_eq!(sweep(&play, &sim, Sweep::HUNT), Ok(Ended::Done));
    assert_eq!(play.messages_with("could not kill it").len(), 1);
    assert_eq!(living_foes(&sim), 0);
}

#[test]
fn a_foe_that_comes_to_a_place_already_seen_is_found_in_the_next_pass() {
    let street = vec!["#".repeat(60); 3];
    let map = Map::explorable(FIELD, at(300.0, 300.0))
        .ground(ground(&street))
        .foe(foe(at(11_800.0, 300.0)));
    let sim = scenario(map)
        .player(fighter())
        .hard_mode()
        // Behind the player, too far away for the compass
        .at(ms(30_000), |world| world.add_foe(foe(at(300.0, 300.0))))
        .start();
    let play = Play::new();
    assert_eq!(sweep(&play, &sim, Sweep::HUNT), Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
    assert!(play.has_message("Searching the map again (2/3)"));
}

/// This foe appears once the player is so far away from its place.
fn come_behind(world: &mut World, at: Position, range: f32) {
    let me = world.player();
    if me.is_some_and(|me| me.position.distance_to(at) > range) {
        world.add_foe(foe(at));
    } else {
        world.after(ms(100), move |world| come_behind(world, at, range));
    }
}

/// In Arborstone six foes came to a place that the player had passed long before, and were left at the end. The search of the whole map
/// began anew, and after five minutes the user went there.
#[test]
fn foes_that_are_left_are_first_looked_for_where_recordings_show_them() {
    let (first, late) = (at(11_800.0, 300.0), at(300.0, 300.0));
    for how in [Sweep::HUNT, Sweep::HUNT_ALL] {
        // From here the player sees the left end, and nobody is there yet
        let map = Map::explorable(FIELD, at(2_900.0, 300.0));
        let map = map.ground(ground(&vec!["#".repeat(60); 3]));
        let sim = scenario(map.foe(foe(first)))
            .player(fighter())
            .hard_mode()
            .at(ms(0), move |world| come_behind(world, late, 8_000.0))
            .start();
        let play = Play::new();
        let ended = sweep_with(&play, &sim, how, &[first, late]);
        assert_eq!((ended, living_foes(&sim)), (Ok(Ended::Done), 0));
        assert!(play.has_message("where recordings show foes and none were met"));
        assert!(!play.has_message("Searching the map again"));
    }
}

#[test]
fn a_door_that_the_ground_does_not_know_is_closed_is_given_up() {
    // Something stands in the only door to the second room. It is 400 wide
    let map = area().obstacle(at(4_100.0, 2_800.0), 450.0);
    let sim = scenario(map).player(fighter()).start();
    let play = Play::new();
    assert_eq!(sweep(&play, &sim, Sweep::HUNT), Ok(Ended::Done));
    assert!(play.has_message("looking for another way"));
    assert_eq!(play.messages_with("Trying the places again").len(), 2);
    assert!(player(&sim).position.x < 4_100.0);
}

/// In Kinya Province three foes were left and the bot had seen all three. It searched the rest of the map first, for five minutes.
#[test]
fn foes_that_were_seen_come_before_ground_where_probably_none_are() {
    // The ground that was not seen yet is on the other side of the player, and nearer than the foe that it sees
    let street = vec!["#".repeat(60); 3];
    let (seen, unseen) = (at(3_000.0, 300.0), at(300.0, 300.0));
    let cases = [
        ("no other foe is left", vec![seen], vec![], false),
        ("one is left somewhere", vec![seen, unseen], vec![], true),
        (
            "others are only known there",
            vec![seen, unseen],
            vec![seen; 2],
            false,
        ),
    ];
    for (why, foes, known, searches_first) in cases {
        let map = Map::explorable(FIELD, at(7_500.0, 300.0)).ground(ground(&street));
        let map = foes.iter().fold(map, |map, at| map.foe(foe(*at)));
        let scenario = scenario(map).player(fighter()).hard_mode();
        let furthest = Arc::new(AtomicU32::new(0));
        let sim = track_to_the_right(scenario, &furthest).start();
        let play = Play::new();
        assert_eq!(
            sweep_with(&play, &sim, Sweep::HUNT, &known),
            Ok(Ended::Done)
        );
        assert_eq!(living_foes(&sim), 0);
        let furthest = furthest.load(Relaxed);
        assert_eq!(furthest > 8_000, searches_first, "{why}: {furthest}");
    }
}

/// In Raisu Palace and Tahnnakai Temple the bot went back to places where it had got stuck after the last foe was dead, and got stuck there
/// again. That took one and two minutes.
#[test]
fn after_the_last_foe_nobody_goes_back_to_where_the_way_was_blocked() {
    for (is_hard, goes_back) in [(true, false), (false, true)] {
        // Something stands in the only door to the second room
        let map = area().obstacle(at(4_100.0, 2_800.0), 450.0);
        let map = map.foe(foe(at(3_000.0, 1_500.0)));
        let mut scenario = scenario(map).player(fighter());
        if is_hard {
            scenario = scenario.hard_mode();
        }
        let play = Play::new();
        assert_eq!(
            sweep(&play, &scenario.start(), Sweep::HUNT_ALL),
            Ok(Ended::Done)
        );
        assert!(play.has_message("looking for another way"));
        // In normal mode nobody knows whether a foe is left there
        assert_eq!(play.has_message("Trying the places again"), goes_back);
    }
}

#[test]
fn a_player_who_cannot_move_tries_everything_and_then_ends() {
    let sim = scenario(area()).player(fighter()).start();
    sim.world(|world| world.lose_next_of(u32::MAX, |c| matches!(c, Command::Move(_))));
    let play = Play::new();
    let ended = sweep(&play, &sim, Sweep::HUNT);
    assert_eq!(ended, Ok(Ended::Done));
    assert!(play.has_message("getting free"));
    assert!(play.has_message("% of the map seen"));
    // Many of them can get an account banned
    let stuck = count(&sim, |c| matches!(c, Command::Stuck));
    assert!((1..=5).contains(&stuck), "{stuck}");
}

#[test]
fn exits_are_not_walked_to() {
    let map = area().exit(at(12_300.0, 300.0), ELSEWHERE, at(0.0, 0.0));
    let sim = scenario(map).start();
    assert_eq!(sweep(&Play::new(), &sim, Sweep::EXPLORE), Ok(Ended::Done));
    assert_eq!(session(&sim).map().unwrap().id, FIELD);
}

/// The run through the outposts of Factions on 2026-12-26 lost the player in five of them like this, such as Gyala Hatchery.
/// On 2027-01-01 the party came into Unwaking Waters 498 from the portal to Harvest Temple, on the way down that winds around it. The bot
/// said that it had searched the whole map, and the user had to walk down by hand.
#[test]
fn a_party_that_comes_in_close_to_an_exit_gets_away_from_it() {
    let (ring, side) = ("....#######", "....#.....#");
    let field = "####################";
    let lines = [
        ring, side, side, side, side, side, ring, ".......#", field, field, field,
    ];
    let map = Map::explorable(FIELD, at(1_500.0, 2_100.0))
        .ground(Ground::drawn(&lines))
        .exit(at(1_500.0, 1_500.0), ELSEWHERE, at(0.0, 0.0))
        .foe(foe(at(3_700.0, 300.0)));
    let sim = scenario(map).player(fighter()).hard_mode().start();
    assert_eq!(sweep(&Play::new(), &sim, Sweep::HUNT), Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
}

#[test]
fn ground_behind_an_exit_is_given_up_before_the_game_leads_the_player_out() {
    // Two rooms, each 3000 wide and 3000 high. The only door between them is at the top, and it is an exit. So the search knows
    // no way to the second room, but the game does
    let wall = format!("{}.{}", "#".repeat(15), "#".repeat(15));
    let mut lines = vec!["#".repeat(31); 2];
    lines.extend(vec![wall; 13]);
    let map = Map::explorable(FIELD, at(1_500.0, 1_000.0)).ground(ground(&lines));
    let map = map.exit(at(3_100.0, 2_650.0), ELSEWHERE, at(0.0, 0.0));
    let sim = scenario(map).start();
    let play = Play::new();
    assert_eq!(sweep(&play, &sim, Sweep::EXPLORE), Ok(Ended::Done));
    assert!(play.has_message("trying a straight line"));
    assert!(play.has_message("Could not get to"));
    assert_eq!(session(&sim).map().unwrap().id, FIELD);
}

/// In Nahpui Quarter portals lead to the other parts of the map.
#[test]
fn ground_to_which_a_portal_takes_the_player_is_not_given_up() {
    // Two rooms without a door, each 3000 wide. Halfway to the wall a portal takes the player to the far end of the second one
    let wall = format!("{}.{}", "#".repeat(15), "#".repeat(15));
    let map = Map::explorable(FIELD, at(300.0, 500.0)).ground(ground(&vec![wall; 5]));
    let sim = scenario(map)
        .at(ms(11_000), |world| world.put_player(at(6_100.0, 500.0)))
        .start();
    let play = Play::new();
    assert_eq!(sweep(&play, &sim, Sweep::EXPLORE), Ok(Ended::Done));
    assert!(play.has_message("trying a straight line"));
    assert!(!play.has_message("Could not get to"));
}

/// In Morostav Trail the log said that all 8,270 cells of the map were left, and that 86% of it had been seen.
#[test]
fn ground_behind_an_exit_does_not_count_as_ground_of_the_map() {
    // A hall of 51 squares by 5, with an exit in its middle. That closes the squares up to 800 around it: 4 to each side in the
    // middle row, and 3 in the others. The player is on the left. On the right 21 are left in the middle row and 4 times 22
    let map = Map::explorable(FIELD, at(1_500.0, 500.0)).ground(ground(&vec!["#".repeat(51); 5]));
    let map = map.exit(at(5_100.0, 500.0), ELSEWHERE, at(0.0, 0.0));
    let sim = scenario(map).start();
    let play = Play::new();
    assert_eq!(sweep(&play, &sim, Sweep::EXPLORE), Ok(Ended::Done));
    assert!(play.has_message("leaving its 109 cells"));
    assert!(play.has_message("The search is over: 100% of the map seen"));
}

#[test]
fn stop_ends_the_search_at_any_moment() {
    // Reading the ground, walking, fighting, after a death
    for time in [500, 4_000, 9_010, 15_020, 26_000, 40_000] {
        let play = Play::new();
        let control = play.control.clone();
        let map = area().shrine(FIRST).group(3, foe(SECOND).health(3_000));
        let sim = scenario(map)
            .player(fighter())
            .at(ms(24_000), |world| world.kill_party())
            .at(ms(time), move |_| control.stop())
            .start();
        assert_eq!(sweep(&play, &sim, Sweep::HUNT), Err(Error::Stopped));
        let late = session(&sim).now().saturating_sub(ms(time));
        assert!(late <= ms(60), "{time}: {late:?}");
    }
}

#[test]
fn a_wiped_party_goes_on_from_the_shrine() {
    let map = area().shrine(FIRST).foe(foe(THIRD));
    let sim = scenario(map)
        .player(fighter())
        .hard_mode()
        .at(ms(20_000), |world| world.kill_party())
        .start();
    let play = Play::new();
    assert_eq!(sweep(&play, &sim, Sweep::HUNT), Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
    assert!(play.has_message("The party was wiped, count 1"));
}

#[test]
fn a_party_that_is_not_revived_or_wiped_too_often_ends_the_search() {
    let sim = scenario(area())
        .at(ms(10_000), |world| world.kill_party())
        .start();
    let ended = sweep(&Play::new(), &sim, Sweep::HUNT);
    assert_eq!(ended, Err(Error::PartyWiped));
    assert!(session(&sim).now() < ms(132_000));

    let mut sim = scenario(area().shrine(FIRST));
    for time in 1..=6 {
        sim = sim.at(ms(time * 13_000), |world| world.kill_party());
    }
    let sim = sim.start();
    let play = Play::new();
    let ended = sweep(&play, &sim, Sweep::HUNT);
    assert_eq!(ended, Err(Error::PartyWiped));
    assert!(play.has_message("count 6"));
}

#[test]
fn the_search_ends_at_its_time_limit_and_on_another_map() {
    let sim = scenario(area()).start();
    let how = Sweep {
        timeout: ms(10_000),
        ..Sweep::EXPLORE
    };
    let ended = sweep(&Play::new(), &sim, how);
    assert!(
        matches!(&ended, Err(Error::Timeout { what, .. }) if what.contains("% of the map seen"))
    );

    let sim = scenario(area())
        .at(ms(8_000), |world| world.change_map(ELSEWHERE))
        .start();
    let ended = sweep(&Play::new(), &sim, Sweep::EXPLORE);
    assert_eq!(ended, Ok(Ended::MapChanged));
}

#[test]
fn chests_are_opened_if_the_looter_wants_to() {
    for wants in [true, false] {
        let map = area().chest(at(6_200.0, 400.0), CHEST, [Stuff::gold(80)]);
        let sim = scenario(map).carries(Stuff::lockpicks(3)).start();
        let play = Play::new();
        let session = play.session(&sim);
        let mut walker = Walker::start(&session).unwrap();
        let mut looter = Looter::new(LootRules::default());
        looter.chests = wants;
        walker.set_looter(looter);
        let ended = walker.sweep(&session, &Sweep::HUNT, &mut || Ok(()));
        assert_eq!(ended, Ok(Ended::Done));
        let opened = when(&sim, |what| matches!(what, Happened::ChestOpened(_)));
        assert_eq!(opened.is_some(), wants);
    }
}

/// Whether the player was close to a place, and when first.
fn visited(sim: &Sim, place: Position) -> Option<std::time::Duration> {
    let sent = sim.commands().into_iter();
    let mut moves = sent.filter_map(|(at, command)| match command {
        Command::Move(to) => Some((at, to)),
        _ => None,
    });
    let near = moves.find(|(_, to)| to.distance_to(place) < 400.0);
    near.map(|(at, _)| at)
}

#[test]
fn a_search_goes_to_some_points_first_and_leaves_out_those_without_a_way() {
    let sim = scenario(area()).player(fighter()).start();
    let play = Play::new();
    let session = play.session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let first = [THIRD, CLOSED, at(300.0, 2_700.0)];
    let ended = walker.sweep_until(&session, &Sweep::EXPLORE, &first, &mut || Ok(()), None);
    assert_eq!(ended, Ok(Ended::Done));
    assert!(play.has_message("No way leads to 13500, 1500"));
    // The corner of the first room is close to where it begins
    assert!(visited(&sim, THIRD) < visited(&sim, at(300.0, 2_700.0)));
}

#[test]
fn a_search_that_was_cut_short_goes_on_where_it_was() {
    let sim = scenario(area()).player(fighter()).start();
    let play = Play::new();
    let session = play.session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let explore = Sweep::EXPLORE;
    let is_in_second = || session.player().is_ok_and(|me| me.position.x > 6_000.0);
    let first = [THIRD];
    let until = Some(&is_in_second as &dyn Fn() -> bool);
    let ended = walker.sweep_until(&session, &explore, &first, &mut || Ok(()), until);
    assert_eq!(ended, Ok(Ended::Done));
    let cut_at = player(&sim).position;
    assert!((6_000.0..6_400.0).contains(&cut_at.x), "{cut_at:?}");

    // It is told no points again, but has kept the one that it did not get to
    let begun = session.now();
    let ended = walker.sweep(&session, &explore, &mut || Ok(()));
    assert_eq!(ended, Ok(Ended::Done));
    assert!(visited(&sim, THIRD).unwrap() < begun + ms(25_000));

    // The one after that begins anew
    let told = play.messages_with("The search is over").len();
    assert_eq!(told, 1);
    let begun = session.now();
    let ended = walker.sweep(&session, &explore, &mut || Ok(()));
    assert_eq!(ended, Ok(Ended::Done));
    assert!(session.now() - begun > ms(30_000));
}

#[test]
fn a_fight_on_the_way_can_be_cut_short() {
    for searches in [true, false] {
        let map = area().foe(foe(SECOND).health(100_000));
        let sim = scenario(map).player(fighter()).start();
        let play = Play::new();
        let session = play.session(&sim);
        let mut walker = Walker::start(&session).unwrap();
        let is_late = || session.now() > ms(30_000);
        let until = Some(&is_late as &dyn Fn() -> bool);
        let ended = match searches {
            true => walker.sweep_until(&session, &Sweep::HUNT, &[], &mut || Ok(()), until),
            false => walker.go_to_until(&session, SECOND, &GoOptions::default(), until),
        };
        assert_eq!(ended, Ok(Ended::Done));
        assert!(count(&sim, |c| matches!(c, Command::Attack(_))) > 0);
        assert!(session.now() < ms(33_000), "{:?}", session.now());
        assert_eq!(living_foes(&sim), 1);
    }
}

#[test]
fn a_lost_connection_does_not_end_the_search() {
    // While walking, and in the fight in the second room
    for time in [3_000, 16_000] {
        let map = area().foe(foe(SECOND).health(3_000)).foe(foe(THIRD));
        let sim = scenario(map)
            .player(fighter())
            .hard_mode()
            .at(ms(time), |world| world.reconnect(ms(30_000)))
            .start();
        let play = Play::new();
        assert_eq!(sweep(&play, &sim, Sweep::HUNT), Ok(Ended::Done));
        assert_eq!(living_foes(&sim), 0);
        assert_eq!(play.messages_with("The connection was lost").len(), 1);
    }
}

#[test]
fn the_same_map_begun_anew_is_another_one() {
    let sim = scenario(area().foe(foe(THIRD)))
        .player(fighter())
        .at(ms(20_000), |world| world.change_map(FIELD))
        .start();
    let ended = sweep(&Play::new(), &sim, Sweep::HUNT);
    assert_eq!(ended, Ok(Ended::MapChanged));
}

#[test]
fn a_connection_that_hangs_is_no_obstacle() {
    let street = vec!["#".repeat(60); 3];
    let map = Map::explorable(FIELD, at(300.0, 300.0))
        .ground(ground(&street))
        .foe(foe(at(11_800.0, 300.0)));
    let sim = scenario(map)
        .player(fighter())
        .hero(HeroId(1), fighter())
        .hard_mode()
        .at(ms(4_000), |world| world.hang(ms(78_000)))
        .start();
    let play = Play::new();
    assert_eq!(sweep(&play, &sim, Sweep::HUNT), Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
    assert!(play.has_message("waiting for the connection"));
    assert!(!play.has_message("Stuck at"));
    assert!(!play.has_message("does not get on"));
}

#[test]
fn a_foe_to_which_no_way_led_is_fought_when_it_comes() {
    // The player cannot take a step
    let map = area().foe(foe(SECOND).notices(0.0));
    let sim = scenario(map)
        .player(fighter())
        .at(ms(0), |world| {
            world.lose_next_of(u32::MAX, |c| matches!(c, Command::Move(_)));
        })
        .at(ms(60_000), |world| {
            let foe = world.foes()[0].id;
            world.put(foe, at(2_100.0, 1_500.0));
        })
        .start();
    let play = Play::new();
    let ended = sweep(&play, &sim, Sweep::HUNT);
    assert_eq!(ended, Ok(Ended::Done));
    assert!(play.has_message("could not reach it"));
    let died = when(&sim, |what| matches!(what, Happened::Died(_))).unwrap();
    assert!(died < ms(66_000), "{died:?}");
}

#[test]
fn a_foe_that_nobody_can_reach_does_not_lead_away_from_the_others() {
    let line = format!("###..{}", "#".repeat(27));
    let map = Map::explorable(FIELD, at(1_150.0, 1_500.0)).ground(ground(&vec![line; 15]));
    let behind_a_wall = foe(at(300.0, 1_500.0)).notices(0.0).health(1_000_000);
    let other = foe(at(2_900.0, 1_500.0)).notices(0.0);
    let sim = scenario(map.foe(behind_a_wall).foe(other))
        .player(fighter())
        .start();
    let how = Sweep {
        timeout: ms(60_000),
        ..Sweep::HUNT
    };
    // The one behind the wall is nearer when the other comes in range
    let _ = sweep(&Play::new(), &sim, how);
    assert!(when(&sim, |what| matches!(what, Happened::Died(_))).is_some());
}

#[test]
fn foes_that_still_fight_after_the_time_of_a_fight_are_not_left_for_the_next() {
    let tough = foe(at(2_600.0, 1_500.0)).health(2_000).heals(500.0);
    let map = area().foe(tough).foe(foe(SECOND).notices(0.0));
    let sim = scenario(map)
        .player(fighter())
        // Longer than a fight may last
        .at(ms(200_000), |world| {
            let foe = world.foes()[0].id;
            world.kill(foe);
        })
        .start();
    let tough = sim.world(|world| world.foes()[0].id);
    let play = Play::new();
    assert_eq!(sweep(&play, &sim, Sweep::HUNT), Ok(Ended::Done));
    assert!(!play.has_message("could not kill it"));
    let targets = sim.commands().into_iter();
    let mut others = targets.filter_map(|(at, command)| match command {
        Command::ChangeTarget(foe) if foe != tough => Some(at),
        _ => None,
    });
    assert!(others.next().unwrap() > ms(200_000));
}
