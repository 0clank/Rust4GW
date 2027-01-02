//! Going to far points around walls, with fights, and finding another way when stuck.

mod common;

use common::*;
use gw_core::*;
use gw_engine::*;
use gw_sim::mission::Mission;
use gw_sim::*;

/// 15 by 9 squares, with a wall from the lower edge up to y = 1200. The player starts at (500, 500), left of it.
const WALL: [&str; 9] = [
    "###############",
    "###############",
    "###############",
    "#######.#######",
    "#######.#######",
    "#######.#######",
    "#######.#######",
    "#######.#######",
    "#######.#######",
];
const BEHIND: Position = Position::new(2_500.0, 500.0);

fn on(lines: &[&str]) -> Map {
    Map::explorable(FIELD, at(500.0, 500.0)).ground(Ground::drawn(lines))
}

fn fighter() -> Character {
    Character::new().skill(SimSkill::damage(100, 150))
}

fn go(play: &Play, sim: &Sim, to: Position, options: &GoOptions) -> Result<Ended> {
    let session = play.session(sim);
    Walker::start(&session)?.go_to(&session, to, options)
}

fn is_near(sim: &Sim, to: Position) -> bool {
    // 150 is close enough to the center of a square
    player(sim).position.distance_to(to) <= 150.0
}

fn blocked(sim: &Sim) -> usize {
    let log = sim.log();
    let hits = log
        .iter()
        .filter(|entry| matches!(entry.what, Happened::Blocked(_)));
    hits.count()
}

#[test]
fn walks_around_a_wall_without_touching_it() {
    let sim = scenario(on(&WALL)).start();
    let ended = go(&Play::new(), &sim, BEHIND, &GoOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert!(is_near(&sim, BEHIND));
    assert_eq!(blocked(&sim), 0);
}

#[test]
fn walks_over_a_bridge() {
    // The street in the middle is too deep to cross
    let ground = Ground::drawn(&["#######", "#######", ".......", "#######", "#######"])
        .plane(&[".......", ".......", "...#...", ".......", "......."])
        .joined((0, at(700.0, 350.0)), (1, at(700.0, 450.0)))
        .joined((0, at(700.0, 650.0)), (1, at(700.0, 550.0)));
    let sim = scenario(Map::explorable(FIELD, at(700.0, 100.0)).ground(ground)).start();
    let to = at(700.0, 900.0);
    let ended = go(&Play::new(), &sim, to, &GoOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert!(is_near(&sim, to));
}

/// The bridge near -8500, 4400 in Sunqua Vale: told to walk to a point of it that has ground below, the player turned round
/// again and again, on its way to the lower one. With the plane, the server ended the connection.
#[test]
fn never_walks_to_a_point_of_a_bridge_that_lies_over_other_ground() {
    let street = [
        "######", "......", "######", "######", "######", "######", "######", "######", "######",
        "......", "######",
    ];
    // Slanting, so that the way over it has corners, but wide enough for a straight line
    let bridge = [
        "......", "###...", "###...", ".###..", ".###..", "..###.", "..###.", "...###", "...###",
        "...###", "......",
    ];
    let ground = Ground::drawn(&street)
        .plane(&bridge)
        .joined((0, at(900.0, 150.0)), (1, at(900.0, 250.0)))
        .joined((0, at(300.0, 2_050.0)), (1, at(300.0, 1_950.0)));
    let sim = scenario(Map::explorable(FIELD, at(900.0, 100.0)).ground(ground)).start();
    let to = at(300.0, 2_100.0);
    let ended = go(&Play::new(), &sim, to, &GoOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    let told: Vec<Position> = sim
        .commands()
        .iter()
        .filter_map(|(_, command)| match *command {
            Command::Move(at) => Some(at),
            _ => None,
        })
        .collect();
    let is_over_street = |at: &Position| (400.0..=1_800.0).contains(&at.y);
    assert!(
        !told.is_empty() && !told.iter().any(is_over_street),
        "{told:?}"
    );
}

/// The bridge that begins near 5500, -2270 in The Eternal Grove: the player was still beside it when it was sent on to the other end. It
/// went straight ahead into the wall, and the bot was stuck there for 15 s.
#[test]
fn goes_onto_a_bridge_before_it_goes_on_over_it() {
    let ground = ["##", "##.......#", "##", "##", "##", "##"];
    let edge = |y| Edge {
        y,
        left: 400.0,
        right: 1_800.0,
    };
    let bridge = Trapezoid {
        plane: 1,
        top: edge(1_000.0),
        bottom: edge(870.0),
    };
    let ground = Ground::drawn(&ground)
        .trapezoid(bridge)
        .joined((0, at(350.0, 900.0)), (1, at(450.0, 900.0)))
        .joined((0, at(1_850.0, 900.0)), (1, at(1_750.0, 900.0)));
    let sim = scenario(Map::explorable(FIELD, at(300.0, 100.0)).ground(ground)).start();
    let (play, to) = (Play::new(), at(1_900.0, 900.0));
    assert_eq!(go(&play, &sim, to, &GoOptions::default()), Ok(Ended::Done));
    assert!(is_near(&sim, to));
    assert_eq!(blocked(&sim), 0);
}

/// On the bridge near 8200, 4400 in Arborstone the player went to the ground below instead, and the bot only noticed it after 16 s and
/// 4,000 away. There it looked for what was in the way, and sent the player back to the bridge again and again, for seven minutes.
#[test]
fn leaves_a_bridge_on_which_the_game_leads_elsewhere() {
    // The bridge bends over the street, and there is no straight line past that
    let (all, end) = ("#".repeat(41), format!("{}#", ".".repeat(40)));
    let ground = [&all, &end, &all, &all, &all, &end, &all].map(String::as_str);
    let bridge = ["", "....#", "....#", "#####", "#....", "#....", ""];
    let ground = Ground::drawn(&ground)
        .plane(&bridge)
        .joined((0, at(100.0, 150.0)), (1, at(100.0, 250.0)))
        .joined((0, at(900.0, 1_250.0)), (1, at(900.0, 1_150.0)));
    let sim = scenario(Map::explorable(FIELD, at(100.0, 100.0)).ground(ground)).start();
    let to = at(1_500.0, 1_300.0);
    let ended = go(&Play::new(), &sim, to, &GoOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert!(is_near(&sim, to));
}

#[test]
fn a_portal_that_takes_the_player_away_is_nothing_in_its_way() {
    let ground = Ground::drawn(&["#".repeat(51).as_str(); 5]);
    let map = Map::explorable(FIELD, at(5_100.0, 500.0)).ground(ground);
    let sim = scenario(map)
        .at(ms(4_000), |world| world.put_player(at(7_500.0, 500.0)))
        .start();
    let (play, to) = (Play::new(), at(3_500.0, 500.0));
    assert_eq!(go(&play, &sim, to, &GoOptions::default()), Ok(Ended::Done));
    assert!(is_near(&sim, to));
    assert!(!play.has_message("looking for another way"));
}

#[test]
fn fights_on_the_way_and_goes_on() {
    let map = on(&WALL).group(2, Foe::at(1_500.0, 1_500.0));
    let sim = scenario(map).player(fighter()).start();
    let ended = go(&Play::new(), &sim, BEHIND, &GoOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
    assert!(is_near(&sim, BEHIND));
}

#[test]
fn without_fighting_the_foes_are_only_passed() {
    let foe = Foe::at(1_500.0, 1_500.0).damage(1);
    let sim = scenario(on(&WALL).foe(foe)).player(fighter()).start();
    let options = GoOptions {
        fight: false,
        ..GoOptions::default()
    };
    let ended = go(&Play::new(), &sim, BEHIND, &options);
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(count(&sim, |c| matches!(c, Command::Attack(_))), 0);
}

/// The ground up to y = 1000, and a room without a door above y = 1200.
const ROOM: [&str; 7] = [
    "###############",
    "...............",
    "###############",
    "###############",
    "###############",
    "###############",
    "###############",
];

#[test]
fn foes_that_cannot_be_reached_neither_start_nor_prolong_a_fight() {
    // In the room, on a roof over the ground, and one on the way
    let ground = Ground::drawn(&ROOM).plane(&["##########"; 7]);
    let map = Map::explorable(FIELD, at(500.0, 500.0))
        .ground(ground)
        .foe(Foe::at(1_500.0, 1_300.0).notices(0.0))
        .foe(Foe::at(1_500.0, 1_100.0).notices(0.0).plane(1))
        .foe(Foe::at(1_000.0, 500.0));
    let sim = scenario(map).player(fighter()).start();
    let ended = go(&Play::new(), &sim, BEHIND, &GoOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 2);
    // A fight with the others would last three minutes
    assert!(session(&sim).now() < ms(40_000));
}

#[test]
fn a_foe_right_behind_a_wall_is_fought() {
    // Narrow, so that the way leads along the wall
    let mut lines = ROOM;
    lines[4..].fill(ROOM[1]);
    let map = Map::explorable(FIELD, at(500.0, 900.0))
        .ground(Ground::drawn(&lines))
        .foe(Foe::at(1_500.0, 1_300.0).notices(0.0));
    let sim = scenario(map).player(fighter()).start();
    let ended = go(
        &Play::new(),
        &sim,
        at(2_500.0, 900.0),
        &GoOptions::default(),
    );
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
}

/// Like [`WALL`], but with one more gap near the player.
fn two_gaps() -> [&'static str; 9] {
    let mut lines = WALL;
    // y from 400 to 600
    lines[6] = "###############";
    lines
}

#[test]
fn finds_another_way_when_something_unknown_is_in_the_way() {
    let map = on(&two_gaps()).obstacle(at(1_500.0, 500.0), 120.0);
    let sim = scenario(map).start();
    let play = Play::new();
    let ended = go(&play, &sim, BEHIND, &GoOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert!(is_near(&sim, BEHIND));
    assert!(blocked(&sim) > 0);
    assert!(play.has_message("looking for another way"));
}

#[test]
fn places_where_it_was_stuck_are_tried_again_if_there_is_no_other_way() {
    let mut lines = two_gaps();
    lines[..3].fill(WALL[3]);
    let sim = scenario(on(&lines)).start();
    let play = Play::new();
    let session = play.session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let gap = walker.ground().cell_at(at(1_500.0, 500.0), 0).unwrap();
    walker.ground_mut().block(gap);
    let ended = walker.go_to(&session, BEHIND, &GoOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert!(is_near(&sim, BEHIND));
}

/// Two halves with a wall between them that is 200 thick and has no gap.
fn closed() -> [&'static str; 9] {
    [WALL[8]; 9]
}

#[test]
fn goes_through_a_door_once_it_is_open() {
    let sim = scenario(on(&closed()))
        .at(ms(9_000), |world| {
            world.change_ground(Ground::drawn(&two_gaps()));
        })
        .start();
    let play = Play::new();
    let ended = go(&play, &sim, BEHIND, &GoOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert!(is_near(&sim, BEHIND));
    assert!(play.has_message("has changed"));
}

#[test]
fn a_point_without_a_way_is_an_error_after_some_tries() {
    let sim = scenario(on(&closed())).start();
    // 1300 behind the nearest place
    let ended = go(
        &Play::new(),
        &sim,
        at(2_600.0, 500.0),
        &GoOptions::default(),
    );
    assert!(
        matches!(&ended, Err(Error::Failed(why)) if why.contains("no way")),
        "{ended:?}"
    );
    // 6 times 3 seconds, after reading the ground
    let now = session(&sim).now();
    assert!(now > ms(18_000) && now < ms(25_000), "{now:?}");
}

#[test]
fn the_nearest_place_will_do_if_the_point_itself_is_cut_off() {
    let sim = scenario(on(&closed())).start();
    let ended = go(
        &Play::new(),
        &sim,
        at(1_700.0, 500.0),
        &GoOptions::default(),
    );
    assert_eq!(ended, Ok(Ended::Done));
    assert!(is_near(&sim, at(1_300.0, 500.0)));
}

#[test]
fn a_player_off_the_ground_steps_back_on_it() {
    // 7 squares away, and only 6 are looked at
    let map = Map::explorable(FIELD, at(-1_250.0, 500.0)).ground(Ground::drawn(&["#####"; 5]));
    let sim = scenario(map).start();
    let ended = go(&Play::new(), &sim, at(500.0, 500.0), &GoOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
}

#[test]
fn the_player_stays_away_from_exits_until_one_is_opened() {
    let exit = at(2_700.0, 300.0);
    let map = on(&["###############"; 3]).exit(exit, ELSEWHERE, at(0.0, 0.0));
    let sim = scenario(map).start();
    let play = Play::new();
    let session = play.session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let options = GoOptions::default();
    assert_eq!(walker.go_to(&session, exit, &options), Ok(Ended::Done));
    assert!(player(&sim).position.distance_to(exit) > 650.0);

    walker.ground_mut().open_exit(exit);
    let through = at(2_900.0, 300.0);
    let ended = walker.go_to(&session, through, &options);
    assert_eq!(ended, Ok(Ended::MapChanged));
    // What it knows is of no use on the other map
    session.sleep(ms(5_000)).unwrap();
    assert_eq!(
        walker.go_to(&session, exit, &options),
        Ok(Ended::MapChanged)
    );
}

#[test]
fn stop_ends_the_walk_at_once() {
    let play = Play::new();
    let control = play.control.clone();
    let sim = scenario(on(&WALL))
        .at(ms(5_000), move |_| control.stop())
        .start();
    let ended = go(&play, &sim, BEHIND, &GoOptions::default());
    assert_eq!(ended, Err(Error::Stopped));
    assert!(session(&sim).now() <= ms(5_100));
}

#[test]
fn a_map_change_and_the_time_limit_end_the_walk() {
    let sim = scenario(on(&WALL))
        .at(ms(5_000), |world| world.change_map(ELSEWHERE))
        .start();
    let ended = go(&Play::new(), &sim, BEHIND, &GoOptions::default());
    assert_eq!(ended, Ok(Ended::MapChanged));

    let sim = scenario(on(&closed())).start();
    let options = GoOptions {
        timeout: ms(5_000),
        ..GoOptions::default()
    };
    let ended = go(&Play::new(), &sim, BEHIND, &options);
    assert_eq!(ended, Ok(Ended::TimeLimit));
}

#[test]
fn lost_commands_and_missing_values_do_not_end_the_walk() {
    let sim = scenario(on(&WALL)).start();
    sim.world(|world| {
        world.lose_next_of(2, |command| matches!(command, Command::Move(_)));
        for (at, value) in [
            (4_000, Value::Agents),
            (6_000, Value::Player),
            (8_000, Value::Map),
        ] {
            world.after(ms(at), move |world| world.unreadable(value, ms(400)));
        }
    });
    let ended = go(&Play::new(), &sim, BEHIND, &GoOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert!(is_near(&sim, BEHIND));
}

#[test]
fn a_dead_player_is_revived_and_walks_on() {
    let sim = scenario(on(&WALL))
        .hero(HeroId(25), healer())
        .at(ms(5_000), |world| world.kill_player())
        .start();
    let ended = go(&Play::new(), &sim, BEHIND, &GoOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert!(is_near(&sim, BEHIND));
}

#[test]
fn a_lost_party_is_counted_and_not_waited_for_long() {
    let sim = scenario(on(&WALL))
        .at(ms(5_000), |world| world.kill_party())
        .start();
    let play = Play::new();
    let session = play.session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let ended = walker.go_to(&session, BEHIND, &GoOptions::default());
    assert_eq!(ended, Err(Error::PartyWiped));
    // There is no shrine, so the game says at once that it is defeated. Ten seconds, in case that it is sent home
    assert!(session.now() >= ms(15_000) && session.now() < ms(17_000));
    assert_eq!(walker.wipes(), 1);
}

#[test]
fn a_dead_player_whom_nobody_revives_is_given_up_after_two_minutes() {
    // What a henchman can do is not known, and this one cannot revive
    let warrior = Character::new().professions(Profession::Warrior, None);
    let outpost = Map::outpost(MapId(1), at(0.0, 0.0)).henchman("Lukas", warrior);
    let sim = Scenario::new(outpost).map(on(&WALL)).start();
    let play = Play::new();
    let session = play.session(&sim);
    session.sleep(ms(500)).unwrap();
    let lukas = sim.henchmen().unwrap()[0];
    sim.send(&Command::AddHenchman(lukas)).unwrap();
    session.sleep(ms(500)).unwrap();
    sim.world(|world| {
        world.change_map(FIELD);
        world.after(ms(8_000), |world| world.kill_player());
    });
    session.sleep(ms(5_000)).unwrap();
    let mut walker = Walker::start(&session).unwrap();
    let ended = walker.go_to(&session, BEHIND, &GoOptions::default());
    assert_eq!(ended, Err(Error::PartyWiped));
    let limit = ms(129_000);
    assert!(session.now() >= limit && session.now() < limit + ms(2_000));
}

#[test]
fn a_foe_that_cannot_be_killed_is_given_up() {
    let foe = Foe::at(1_500.0, 1_500.0)
        .health(5_000)
        .heals(5_000.0)
        .damage(0);
    let sim = scenario(on(&WALL).foe(foe)).start();
    let play = Play::new();
    let ended = go(&play, &sim, BEHIND, &GoOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert!(play.has_message("could not kill it"));
    assert!(is_near(&sim, BEHIND));
    // Three minutes once, and not again
    assert!(session(&sim).now() < ms(220_000));
}

/// A wall with a gap at y = 500, and in it a door on a plane of its own.
fn with_a_door(wall: &[&str; 9]) -> Ground {
    let none = "...............";
    Ground::drawn(wall)
        .plane(&[".......#.......", none, none])
        .joined((0, at(1_390.0, 500.0)), (1, at(1_410.0, 500.0)))
        .joined((1, at(1_590.0, 500.0)), (0, at(1_610.0, 500.0)))
}

#[test]
fn goes_around_a_closed_door_instead_of_running_into_it() {
    let start = |ground: Ground| {
        let map = Map::explorable(FIELD, at(500.0, 500.0)).ground(ground);
        let sim = scenario(map).start();
        let ended = go(&Play::new(), &sim, BEHIND, &GoOptions::default());
        assert_eq!(ended, Ok(Ended::Done));
        assert_eq!(blocked(&sim), 0);
        session(&sim).now()
    };
    let (open, closed) = (start(with_a_door(&WALL)), start(with_a_door(&WALL).door(1)));
    // 2000 straight on, and over 2700 around the wall
    assert!(closed > open + ms(2_000), "{open:?} {closed:?}");
}

#[test]
fn waits_at_a_closed_door_and_goes_through_once_it_opens() {
    let mut wall = WALL;
    wall[..3].fill(WALL[8]);
    let ground = with_a_door(&wall).door(1);
    let map = Map::explorable(FIELD, at(500.0, 500.0)).ground(ground);
    let sim = scenario(map)
        .at(ms(9_000), |world| world.open_door(1))
        .start();
    let ended = go(&Play::new(), &sim, BEHIND, &GoOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert!(is_near(&sim, BEHIND));
    assert_eq!(blocked(&sim), 0);
}

/// With a door that is the only way to the other side.
fn behind_a_door() -> Map {
    let mut wall = WALL;
    wall[..3].fill(WALL[8]);
    let ground = with_a_door(&wall).door(1);
    Map::explorable(FIELD, at(500.0, 500.0)).ground(ground)
}

/// The first gate of Vizunah Square opens 94 seconds after the beginning. The bot gave up after 18 and left out the points behind it.
#[test]
fn waits_at_a_closed_door_for_as_long_as_a_mission_may_take() {
    let sim = scenario(behind_a_door())
        .at(ms(94_000), |world| {
            assert!(
                world
                    .player()
                    .unwrap()
                    .position
                    .distance_to(at(1_300.0, 500.0))
                    <= 200.0
            );
            world.open_door(1);
        })
        .start();
    let play = Play::new();
    let ended = go(&play, &sim, BEHIND, &GoOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert!(is_near(&sim, BEHIND));
    assert_eq!(play.messages_with("waiting for it to open").len(), 1);
    assert!(session(&sim).now() < ms(110_000));
}

#[test]
fn does_not_take_the_near_side_of_a_closed_door_for_the_far_one() {
    let sim = scenario(behind_a_door())
        .at(ms(30_000), |world| world.open_door(1))
        .start();
    // 500 behind the door, so the place before it is close enough if nothing else can be done
    let to = at(2_000.0, 500.0);
    let ended = go(&Play::new(), &sim, to, &GoOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert!(is_near(&sim, to));
}

#[test]
fn a_door_that_stays_closed_is_given_up() {
    let sim = scenario(behind_a_door()).start();
    let to = at(2_700.0, 500.0);
    let ended = go(&Play::new(), &sim, to, &GoOptions::default());
    assert!(
        matches!(&ended, Err(Error::Failed(why)) if why.contains("no way")),
        "{ended:?}"
    );
    let now = session(&sim).now();
    assert!(now > ms(310_000) && now < ms(330_000), "{now:?}");
}

#[test]
fn foes_that_come_to_a_closed_door_are_fought_and_it_is_waited_for_longer() {
    let sim = scenario(behind_a_door())
        .player(fighter())
        .at(ms(200_000), |world| {
            world.add_foe(Foe::at(700.0, 500.0));
        })
        .at(ms(400_000), |world| world.open_door(1))
        .start();
    let ended = go(&Play::new(), &sim, BEHIND, &GoOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
    assert!(is_near(&sim, BEHIND));
}

#[test]
fn stop_ends_the_wait_at_a_closed_door() {
    let play = Play::new();
    let control = play.control.clone();
    let sim = scenario(behind_a_door())
        .at(ms(60_000), move |_| control.stop())
        .start();
    let ended = go(&play, &sim, BEHIND, &GoOptions::default());
    assert_eq!(ended, Err(Error::Stopped));
    assert!(session(&sim).now() <= ms(60_300));
}

/// One stands in the first gate of Vizunah Square. The party walked through it in a recording and stayed on the map.
#[test]
fn a_portal_in_a_mission_is_no_exit() {
    let to = at(2_700.0, 300.0);
    let map = || on(&["###############"; 3]).closed_exit(at(1_500.0, 300.0));
    let sim = scenario(map()).start();
    let ended = go(&Play::new(), &sim, to, &GoOptions::default());
    assert!(matches!(ended, Err(Error::Failed(_))), "{ended:?}");

    let sim = scenario(map().mission(Mission::new())).start();
    let ended = go(&Play::new(), &sim, to, &GoOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert!(is_near(&sim, to));
}

/// Two long rooms beside each other with a closed door at each end, on planes 1 and 2.
fn between_two_doors() -> Map {
    let room = "#".repeat(30);
    let none = ".".repeat(30);
    let rooms = [&room, &room, &room, &none, &room, &room, &room].map(String::as_str);
    let mut ground = Ground::drawn(&rooms);
    for (plane, column) in [(1, 2), (2, 27)] {
        let door = format!("{}#", ".".repeat(column));
        let x = column as f32 * 200.0 + 100.0;
        ground = ground
            .plane(&[&none, &none, &none, &door, &none, &none, &none])
            .joined((0, at(x, 590.0)), (plane, at(x, 610.0)))
            .joined((plane, at(x, 790.0)), (0, at(x, 810.0)))
            .door(plane);
    }
    Map::explorable(FIELD, at(1_100.0, 300.0)).ground(ground)
}

/// In a recording of Minister Cho's Estate, the bot stood before the next door and went all the way back to another one, only because
/// the rest of the way is shorter from there.
#[test]
fn waits_at_the_door_on_the_shortest_way() {
    let sim = scenario(between_two_doors())
        .at(ms(20_000), |world| {
            let me = world.player().unwrap().position;
            assert!(me.distance_to(at(500.0, 500.0)) <= 300.0, "{me:?}");
            world.open_door(1);
        })
        .start();
    // 3,100 behind the first door, and 1,900 behind the second one
    let to = at(3_600.0, 1_100.0);
    let ended = go(&Play::new(), &sim, to, &GoOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert!(is_near(&sim, to));
    assert!(session(&sim).now() < ms(40_000));
}

/// The shortest way leads through two closed doors, but one can walk around the first one.
#[test]
fn waits_at_the_second_door_if_a_way_leads_around_the_first_one() {
    let mut lines: Vec<String> = WALL.iter().map(|line| format!("{line}.#######")).collect();
    let doors = [7, 15].map(|column| format!("{}#", ".".repeat(column)));
    lines.truncate(9);
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let mut ground = Ground::drawn(&lines);
    for (plane, (door, column)) in (1..).zip(doors.iter().zip([7.0, 15.0])) {
        let (left, right) = (column * 200.0, column * 200.0 + 200.0);
        ground = ground
            .plane(&[door, ".", "."])
            .joined((0, at(left - 10.0, 500.0)), (plane, at(left + 10.0, 500.0)))
            .joined(
                (plane, at(right - 10.0, 500.0)),
                (0, at(right + 10.0, 500.0)),
            )
            .door(plane);
    }
    let map = Map::explorable(FIELD, at(500.0, 500.0)).ground(ground);
    let sim = scenario(map)
        .at(ms(40_000), |world| {
            let me = world.player().unwrap().position;
            assert!(me.distance_to(at(2_900.0, 500.0)) <= 300.0, "{me:?}");
            world.open_door(2);
        })
        .start();
    let to = at(4_300.0, 500.0);
    let ended = go(&Play::new(), &sim, to, &GoOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert!(is_near(&sim, to));
}
