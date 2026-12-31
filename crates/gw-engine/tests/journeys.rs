//! Walking to a map with others in between. The exits are where `connections.txt` of `gw-data` has them.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use gw_core::*;
use gw_engine::*;
use gw_sim::*;

const WAJJUN: MapId = MapId(239);
const MARKETPLACE: MapId = MapId(303);
const XAQUANG: MapId = MapId(31);
const BUKDEK: MapId = MapId(240);

/// Open ground everywhere between these corners.
fn open(map: Map, low: Position, high: Position) -> Map {
    let edge = |y| Edge {
        y,
        left: low.x,
        right: high.x,
    };
    map.ground(Ground::drawn(&[]).trapezoid(Trapezoid {
        plane: 0,
        top: edge(high.y),
        bottom: edge(low.y),
    }))
}

fn area(id: MapId, low: Position, high: Position) -> Map {
    open(Map::explorable(id, at(0.0, 0.0)), low, high)
}

/// Close to the exit to The Marketplace, and further from the one to Xaquang Skyway. Both lead on to Bukdek Byway.
fn wajjun() -> Map {
    let start = at(10_300.0, 14_500.0);
    let map = Map::explorable(WAJJUN, start);
    open(map, at(9_500.0, 4_500.0), at(18_000.0, 16_000.0)).exit(
        at(17_384.0, 5_240.0),
        XAQUANG,
        at(-15_400.0, 9_300.0),
    )
}

/// The exit to The Marketplace, which leads to this map.
fn first_exit(map: Map, to: MapId, arrive: Position) -> Map {
    map.exit(at(11_646.0, 15_383.0), to, arrive)
}

fn beyond(wajjun: Map) -> Scenario {
    let marketplace = area(MARKETPLACE, at(11_000.0, 14_800.0), at(17_200.0, 20_200.0)).exit(
        at(16_649.0, 19_623.0),
        BUKDEK,
        at(-13_000.0, -13_000.0),
    );
    let xaquang = area(XAQUANG, at(-17_000.0, 7_700.0), at(-7_500.0, 17_000.0)).exit(
        at(-8_120.0, 16_546.0),
        BUKDEK,
        at(-5_000.0, -19_000.0),
    );
    let bukdek = area(BUKDEK, at(-15_000.0, -21_000.0), at(-4_000.0, -12_000.0));
    scenario(wajjun)
        .player(healer())
        .map(marketplace)
        .map(xaquang)
        .map(bukdek)
}

const IN_MARKETPLACE: Position = Position::new(12_600.0, 16_300.0);

/// How it ended, and the maps that were entered.
fn walk(play: &Play, sim: &Sim, to: MapId, limit: u64) -> (Result<Ended>, Vec<MapId>) {
    let session = play.session(sim);
    let mut walker = Walker::start(&session).unwrap();
    let mut entered = Vec::new();
    let journey = Journey {
        to,
        limit: ms(limit),
    };
    let ended = walker.walk_to(&session, &journey, &mut |map| {
        entered.push(map.id);
        Ok(())
    });
    (ended, entered)
}

#[test]
fn walks_through_the_maps_between() {
    let sim = beyond(first_exit(wajjun(), MARKETPLACE, IN_MARKETPLACE)).start();
    let (ended, entered) = walk(&Play::new(), &sim, BUKDEK, 900_000);
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(entered, [MARKETPLACE, BUKDEK]);
}

#[test]
fn a_closed_exit_is_walked_around() {
    // Nothing happens where the exit to The Marketplace should be
    let sim = beyond(wajjun()).start();
    let play = Play::new();
    let (ended, entered) = walk(&play, &sim, BUKDEK, 900_000);
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(entered, [XAQUANG, BUKDEK]);
    assert!(play.has_message("The exit to The Marketplace is out of reach"));
}

#[test]
fn an_exit_that_leads_elsewhere_is_not_the_end() {
    let sim = beyond(first_exit(wajjun(), XAQUANG, at(-15_400.0, 9_300.0))).start();
    let play = Play::new();
    let (ended, entered) = walk(&play, &sim, BUKDEK, 900_000);
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(entered, [XAQUANG, BUKDEK]);
    assert!(play.has_message("That exit led to Xaquang Skyway instead of The Marketplace"));
}

#[test]
fn without_a_known_way_the_player_stays() {
    // Ascalon City is on another continent
    let sim = beyond(wajjun()).start();
    let (ended, entered) = walk(&Play::new(), &sim, MapId(81), 900_000);
    let error = ended.unwrap_err().to_string();
    assert!(error.contains("no way on foot is known"), "{error}");
    assert_eq!(entered, []);
    assert_eq!(count(&sim, |c| matches!(c, Command::Move(_))), 0);
}

#[test]
fn after_the_time_limit_no_other_map_is_begun() {
    let sim = beyond(first_exit(wajjun(), MARKETPLACE, IN_MARKETPLACE)).start();
    let (ended, entered) = walk(&Play::new(), &sim, BUKDEK, 3_000);
    assert_eq!(ended, Ok(Ended::TimeLimit));
    assert_eq!(entered, [MARKETPLACE]);
}

#[test]
fn a_wiped_party_that_is_sent_home_is_a_wipe() {
    let sim = beyond(first_exit(wajjun(), MARKETPLACE, IN_MARKETPLACE))
        .at(ms(2_500), |world| world.kill_party())
        .at(ms(6_000), |world| world.change_map(ELSEWHERE))
        .start();
    let (ended, entered) = walk(&Play::new(), &sim, BUKDEK, 900_000);
    assert_eq!(ended, Ok(Ended::PartyWiped));
    assert_eq!(entered, []);
}

#[test]
fn a_decorated_town_can_have_its_exit_elsewhere() {
    // Lion's Arch in winter. The list has the exit of the usual town, at 253, 12387
    let (town, outside) = (MapId(809), MapId(58));
    let map = Map::outpost(town, at(1_000.0, 9_000.0));
    let map = open(map, at(0.0, 8_000.0), at(6_000.0, 13_000.0));
    let map = map.exit(at(4_000.0, 10_000.0), outside, at(6_000.0, -17_000.0));
    let there = area(outside, at(5_000.0, -19_000.0), at(8_000.0, -16_000.0));
    let sim = scenario(map).map(there).start();
    let (ended, entered) = walk(&Play::new(), &sim, outside, 900_000);
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(entered, [outside]);
}

/// An alley of Bukdek Byway. The exit to The Marketplace is near its end, but takes the player already in the middle of it.
fn alley() -> Scenario {
    let map = Map::explorable(BUKDEK, at(-13_837.0, -8_000.0));
    let map = open(map, at(-13_937.0, -14_300.0), at(-13_737.0, -7_800.0));
    let (exit, begins) = (at(-14_071.0, -14_169.0), at(-13_837.0, -11_274.0));
    let there = at(16_506.0, 19_041.0);
    let marketplace = area(MARKETPLACE, at(14_000.0, 16_000.0), at(17_200.0, 20_200.0));
    scenario(map.early_exit(exit, begins, MARKETPLACE, there)).map(marketplace)
}

#[test]
fn a_search_does_not_leave_through_an_exit_that_begins_early() {
    let sim = alley().start();
    let session = Play::new().session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let ended = walker.sweep(&session, &Sweep::EXPLORE, &mut || Ok(()));
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(session.map().unwrap().id, BUKDEK);
    // It has still been in the alley, up to 800 before that place
    let y = player(&sim).position.y;
    assert!((-10_474.0..-8_500.0).contains(&y), "{y}");
}

#[test]
fn a_journey_leads_through_an_exit_that_begins_early() {
    let (ended, entered) = walk(&Play::new(), &alley().start(), MARKETPLACE, 900_000);
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(entered, [MARKETPLACE]);
}

/// The last corridor of Raisu Palace. The door at its end is an exit to the outpost, and the client does not tell of it.
fn corridor() -> Scenario {
    let (palace, outpost) = (MapId(233), MapId(225));
    let map = Map::explorable(palace, at(-12_000.0, -4_700.0));
    let map = open(map, at(-20_000.0, -4_800.0), at(-11_800.0, -4_600.0));
    let there = at(-19_365.0, -5_390.0);
    let outpost = open(
        Map::outpost(outpost, there),
        at(-21_000.0, -6_000.0),
        at(-17_000.0, -4_000.0),
    );
    scenario(map.unmarked_exit(at(-16_485.0, -4_728.0), MapId(225), there)).map(outpost)
}

#[test]
fn a_search_does_not_leave_through_a_door_without_a_portal() {
    let sim = corridor().start();
    let session = Play::new().session(&sim);
    assert_eq!(session.walkable().unwrap().exits, Some(vec![]));
    let mut walker = Walker::start(&session).unwrap();
    let ended = walker.sweep(&session, &Sweep::EXPLORE, &mut || Ok(()));
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(session.map().unwrap().id, MapId(233));
    // It has still been in the corridor, up to 800 before the door
    let x = player(&sim).position.x;
    assert!((-15_685.0..-13_000.0).contains(&x), "{x}");
}
