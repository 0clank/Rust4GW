//! Going to a point, and getting past what is in the way.

mod common;

use common::*;
use gw_core::*;
use gw_engine::*;
use gw_sim::*;

/// Obstacles on all sides, 50 away from the player.
fn trap() -> Map {
    let mut map = field();
    for direction in 0..8 {
        let angle = std::f32::consts::FRAC_PI_4 * direction as f32;
        map = map.obstacle(at(0.0, 0.0).towards(angle, 1_050.0), 1_000.0);
    }
    map
}

#[test]
fn walks_to_a_point() {
    let sim = scenario(field()).start();
    let ended = move_to(&session(&sim), at(2_900.0, 0.0), &MoveOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert!(player(&sim).position.distance_to(at(2_900.0, 0.0)) <= 100.0);
    // 2800 at 290 per second
    let now = session(&sim).now();
    assert!(now >= ms(9_600) && now < ms(10_200), "{now:?}");
}

#[test]
fn a_walk_with_fights_stops_when_the_point_is_near() {
    let sim = scenario(field()).start();
    let ended = walk_and_fight(&session(&sim), at(2_000.0, 0.0), &FightOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    let left = player(&sim).position.distance_to(at(2_000.0, 0.0));
    assert!(left <= 240.0 && left > 100.0, "{left}");
}

#[test]
fn gets_past_something_in_the_way() {
    // Close to the point: a walk without fights tries places around the point, not around the player
    let sim = scenario(field())
        .at(ms(5_900), |world| world.block_player())
        .start();
    let ended = move_to(&session(&sim), at(2_000.0, 0.0), &MoveOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert!(when(&sim, |what| matches!(what, Happened::Blocked(_))).is_some());

    let sim = scenario(field())
        .at(ms(2_000), |world| world.block_player())
        .start();
    let ended = walk_and_fight(&session(&sim), at(3_000.0, 0.0), &FightOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert!(when(&sim, |what| matches!(what, Happened::Blocked(_))).is_some());
}

#[test]
fn gives_up_when_it_cannot_get_free() {
    let sim = scenario(trap()).start();
    let ended = move_to(&session(&sim), at(3_000.0, 0.0), &MoveOptions::default());
    assert!(matches!(ended, Err(Error::Failed(_))), "{ended:?}");

    let sim = scenario(trap()).start();
    let ended = walk_and_fight(&session(&sim), at(3_000.0, 0.0), &FightOptions::default());
    assert!(matches!(ended, Err(Error::Failed(_))), "{ended:?}");
    // Noticed within 3 s, then tried for 20 s
    let now = session(&sim).now();
    assert!(now > ms(20_000) && now < ms(28_000), "{now:?}");
}

#[test]
fn a_walk_ends_at_its_time_limit_and_says_so() {
    let play = Play::new();
    let sim = scenario(field()).start();
    let options = MoveOptions {
        timeout: ms(3_000),
        ..MoveOptions::default()
    };
    let ended = move_to(&play.session(&sim), at(9_000.0, 0.0), &options);
    assert_eq!(ended, Ok(Ended::TimeLimit));

    let options = FightOptions {
        timeout: ms(3_000),
        ..FightOptions::default()
    };
    let session = play.session(&sim);
    let start = session.now();
    let ended = walk_and_fight(&session, at(9_000.0, 0.0), &options);
    assert_eq!(ended, Ok(Ended::TimeLimit));
    assert!(session.now() - start < ms(3_500));
    assert!(play.has_message("the time is over"));
}

#[test]
fn walking_fails_when_the_player_dies() {
    let sim = scenario(field())
        .at(ms(2_000), |world| world.kill_player())
        .start();
    let ended = move_to(&session(&sim), at(9_000.0, 0.0), &MoveOptions::default());
    assert!(matches!(ended, Err(Error::Failed(_))), "{ended:?}");
    assert!(session(&sim).now() < ms(2_500));
}

#[test]
fn a_dead_player_who_is_revived_slowly_is_not_stuck() {
    // Longer than the 1.5 s in which it notices being stuck, and the 20 s it then tries to get free
    let slow = SimSkill::revive(791).activation(ms(40_000));
    let sim = scenario(field())
        .hero(HeroId(3), Character::new().skill(slow))
        .at(ms(2_000), |world| world.kill_player())
        .start();
    let ended = walk_and_fight(&session(&sim), at(3_000.0, 0.0), &FightOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert!(session(&sim).now() > ms(40_000));
}

#[test]
fn an_exit_on_the_way_ends_the_walk() {
    let through_the_exit = || scenario(field().exit(at(1_000.0, 0.0), ELSEWHERE, at(0.0, 0.0)));
    let sim = through_the_exit().start();
    let ended = move_to(&session(&sim), at(9_000.0, 0.0), &MoveOptions::default());
    assert_eq!(ended, Ok(Ended::MapChanged));

    let sim = through_the_exit().start();
    let ended = walk_and_fight(&session(&sim), at(9_000.0, 0.0), &FightOptions::default());
    assert_eq!(ended, Ok(Ended::MapChanged));
}

#[test]
fn a_map_change_is_noticed_even_if_loading_is_not_seen_or_the_map_is_the_same() {
    for (to, loading) in [(ELSEWHERE, ms(0)), (FIELD, ms(3_000))] {
        let sim = scenario(field())
            .loading(loading)
            .at(ms(2_000), move |world| world.change_map(to))
            .start();
        let ended = walk_and_fight(&session(&sim), at(9_000.0, 0.0), &FightOptions::default());
        assert_eq!(ended, Ok(Ended::MapChanged), "{to}");
    }
}

#[test]
fn a_wipe_while_getting_free_is_noticed_at_once() {
    let sim = scenario(trap())
        .at(ms(8_000), |world| world.kill_party())
        .start();
    let ended = walk_and_fight(&session(&sim), at(3_000.0, 0.0), &FightOptions::default());
    assert_eq!(ended, Err(Error::PartyWiped));
    // After both steps of this try
    assert!(session(&sim).now() < ms(12_000));
}

#[test]
fn lost_commands_are_sent_again() {
    let sim = scenario(field()).start();
    sim.world(|world| world.lose_next(2));
    let ended = move_to(&session(&sim), at(1_000.0, 0.0), &MoveOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
}

#[test]
fn a_walk_fails_when_no_command_arrives() {
    for with_fights in [false, true] {
        let sim = scenario(field()).start();
        sim.world(|world| world.lose_next(u32::MAX));
        let session = session(&sim);
        let ended = if with_fights {
            walk_and_fight(&session, at(3_000.0, 0.0), &FightOptions::default())
        } else {
            move_to(&session, at(3_000.0, 0.0), &MoveOptions::default())
        };
        assert!(matches!(ended, Err(Error::Failed(_))), "{ended:?}");
        assert!(session.now() < ms(28_000), "{:?}", session.now());
    }
}

#[test]
fn late_values_do_not_end_a_walk() {
    for with_fights in [false, true] {
        let sim = scenario(field()).start();
        sim.world(|world| world.delay(Value::Agents, ms(700)));
        let session = session(&sim);
        let to = at(3_000.0, 0.0);
        let ended = if with_fights {
            walk_and_fight(&session, to, &FightOptions::default())
        } else {
            move_to(&session, to, &MoveOptions::default())
        };
        assert_eq!(ended, Ok(Ended::Done));
        assert!(player(&sim).position.distance_to(to) <= range::NEARBY);
    }
}

#[test]
fn stop_ends_every_kind_of_walk_at_once() {
    type Part = fn(&Session) -> Result<Ended>;
    let far = at(20_000.0, 0.0);
    let parts: [(Map, Part); 3] = [
        (field(), |session| {
            move_to(session, at(20_000.0, 0.0), &MoveOptions::default())
        }),
        (field(), |session| {
            walk_and_fight(session, at(20_000.0, 0.0), &FightOptions::default())
        }),
        // In the middle of getting free
        (trap(), |session| {
            walk_and_fight(session, at(20_000.0, 0.0), &FightOptions::default())
        }),
    ];
    for (map, part) in parts {
        let play = Play::new();
        let control = play.control.clone();
        let sim = scenario(map).at(ms(6_010), move |_| control.stop()).start();
        let session = play.session(&sim);
        assert_eq!(part(&session), Err(Error::Stopped));
        assert!(session.now() <= ms(6_060), "{:?}", session.now());
        assert!(player(&sim).position != far);
    }
}

#[test]
fn a_take_over_with_a_map_change_ends_the_walk() {
    for with_fights in [false, true] {
        let play = Play::new();
        let (take, release) = (play.control.clone(), play.control.clone());
        let sim = scenario(field())
            .at(ms(2_000), move |_| take.take_over())
            .at(ms(3_000), |world| world.change_map(ELSEWHERE))
            .at(ms(20_000), move |_| release.release())
            .start();
        let session = play.session(&sim);
        let ended = if with_fights {
            walk_and_fight(&session, at(9_000.0, 0.0), &FightOptions::default())
        } else {
            move_to(&session, at(9_000.0, 0.0), &MoveOptions::default())
        };
        assert_eq!(ended, Err(Error::Interrupted));
    }
}

#[test]
fn goes_on_after_a_take_over_on_the_same_map() {
    let play = Play::new();
    let (take, release) = (play.control.clone(), play.control.clone());
    let sim = scenario(field())
        .at(ms(2_000), move |_| take.take_over())
        // The user went far away from the path
        .at(ms(3_000), |world| world.put_player(at(0.0, 4_000.0)))
        .at(ms(20_000), move |_| release.release())
        .start();
    let ended = walk_and_fight(
        &play.session(&sim),
        at(3_000.0, 0.0),
        &FightOptions::default(),
    );
    assert_eq!(ended, Ok(Ended::Done));
}

#[test]
fn values_missing_for_a_moment_do_not_end_a_walk() {
    for value in [Value::Map, Value::Player, Value::Agents, Value::Ping] {
        let sim = scenario(field())
            .at(ms(1_000), move |world| world.unreadable(value, ms(4_000)))
            .start();
        let ended = walk_and_fight(&session(&sim), at(3_000.0, 0.0), &FightOptions::default());
        assert_eq!(ended, Ok(Ended::Done), "{value:?}");
    }
}

#[test]
fn values_missing_for_good_end_a_walk() {
    let sim = scenario(field())
        .at(ms(1_000), |world| {
            world.unreadable(Value::Agents, ms(800_000));
        })
        .start();
    let ended = walk_and_fight(&session(&sim), at(9_000.0, 0.0), &FightOptions::default());
    assert!(matches!(ended, Err(Error::Unreadable(_))), "{ended:?}");
    assert!(session(&sim).now() < ms(12_000));
}

#[test]
fn a_closed_client_ends_a_walk_at_once() {
    let sim = scenario(field())
        .at(ms(1_000), |world| world.close_client())
        .start();
    let ended = walk_and_fight(&session(&sim), at(9_000.0, 0.0), &FightOptions::default());
    assert_eq!(ended, Err(Error::GameClosed));
    assert!(session(&sim).now() < ms(2_000));
}

#[test]
fn a_run_has_a_time_limit() {
    let sim = scenario(field()).start();
    let session = session(&sim);
    let limit = RunLimit::new(&session, ms(5_000));
    session.sleep(ms(5_000)).unwrap();
    assert_eq!(limit.check(&session, "Yetis"), Ok(()));
    session.sleep(ms(10)).unwrap();
    let error = limit.check(&session, "Yetis").unwrap_err();
    assert_eq!(
        error.to_string(),
        "the run, now at Yetis, took longer than 5 s"
    );
}
