//! What a party does on a map besides walking: waiting, holding a place, following, leaving.

mod common;

use common::*;
use gw_api::npc::NpcFilter;
use gw_core::*;
use gw_engine::*;
use gw_sim::*;

/// 30 by 9 squares without walls. The player starts at (500, 500).
fn plain() -> Map {
    Map::explorable(FIELD, at(500.0, 500.0)).ground(Ground::drawn(&["#".repeat(30).as_str(); 9]))
}

fn fighter() -> Character {
    Character::new().skill(SimSkill::damage(100, 150))
}

fn hold(radius: f32, quiet: Option<u64>, limit: u64) -> Hold {
    Hold {
        at: at(500.0, 500.0),
        radius,
        quiet: quiet.map(ms),
        until: None,
        limit: ms(limit),
    }
}

#[test]
fn a_wait_lasts_as_long_as_it_says_and_fights_back() {
    let sim = scenario(plain()).player(fighter()).start();
    sim.world(|world| world.after(ms(5_000), |world| world.add_foe(Foe::at(1_500.0, 500.0))));
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let start = session.now();
    assert_eq!(walker.wait(&session, ms(60_000)), Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
    let took = session.now() - start;
    assert!(took >= ms(60_000) && took < ms(62_000), "{took:?}");
}

#[test]
fn a_held_place_is_cleared_and_then_left_after_a_quiet_time() {
    // Too far away to start a fight by itself, and one outside the circle
    let map = plain()
        .foe(Foe::at(2_500.0, 500.0).notices(0.0))
        .foe(Foe::at(5_500.0, 500.0).notices(0.0));
    let sim = scenario(map).player(fighter()).start();
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let ended = walker.hold(&session, &hold(2_200.0, Some(5_000), 300_000));
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 1);
    assert!(session.now() < ms(60_000));
}

#[test]
fn a_place_held_without_a_quiet_time_is_held_to_the_end() {
    let sim = scenario(plain()).player(fighter()).start();
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    // Pushed away meanwhile
    sim.world(|world| {
        world.after(ms(10_000), |world| world.put_player(at(3_000.0, 500.0)));
    });
    let start = session.now();
    let ended = walker.hold(&session, &hold(1_000.0, None, 60_000));
    assert_eq!(ended, Ok(Ended::Done));
    assert!(session.now() - start >= ms(60_000));
    assert!(player(&sim).position.distance_to(at(500.0, 500.0)) <= 700.0);
}

/// https://wiki.guildwars.com/wiki/Zen_Daijun: "Follow Master Togo a short walk", and he stops at some places
#[test]
fn a_place_is_held_until_somebody_comes_to_another_one_but_not_for_ever() {
    const TOGO: ModelId = ModelId(3129);
    let took = |comes_at: u64| {
        let there = at(1_500.0, 500.0);
        let map = plain().npc(Npc::at(2_500.0, 500.0).model(TOGO));
        let sim = scenario(map).player(fighter()).start();
        let session = session(&sim);
        let agents = session.agents().unwrap();
        let togo = agents.iter().find(|it| it.model == TOGO).unwrap().id;
        sim.world(|world| world.after(ms(comes_at), move |world| world.put(togo, there)));
        let mut walker = Walker::start(&session).unwrap();
        let start = session.now();
        let hold = Hold {
            until: Some((TOGO, there)),
            ..hold(1_000.0, None, 40_000)
        };
        assert_eq!(walker.hold(&session, &hold), Ok(Ended::Done));
        (session.now(), session.now() - start)
    };
    let (at_time, _) = took(10_000);
    assert!((ms(10_000)..=ms(12_000)).contains(&at_time), "{at_time:?}");
    let (_, never) = took(500_000);
    assert!((ms(40_000)..=ms(42_000)).contains(&never), "{never:?}");
}

#[test]
fn a_foe_that_cannot_be_reached_does_not_hold_up_the_party() {
    let lines = [
        "##############################",
        "..............................",
        "##############################",
        "##############################",
        "##############################",
        "##############################",
        "##############################",
        "##############################",
        "##############################",
    ];
    // Behind the wall
    let map = Map::explorable(FIELD, at(500.0, 500.0))
        .ground(Ground::drawn(&lines))
        .foe(Foe::at(2_500.0, 1_700.0).notices(0.0));
    let sim = scenario(map).player(fighter()).start();
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    // The nearest place that can be reached is close enough to count as there, so the time limit has to end it
    let ended = walker.hold(&session, &hold(2_600.0, Some(2_000), 120_000));
    assert!(matches!(ended, Ok(Ended::Done | Ended::TimeLimit)));
    assert!(session.now() < ms(130_000));
}

#[test]
fn an_npc_is_followed_to_the_end_of_its_way() {
    const GUIDE: ModelId = ModelId(77);
    let map = plain().npc(Npc::at(700.0, 500.0).model(GUIDE));
    let sim = scenario(map).player(fighter()).start();
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let mut follow = Follow {
        npc: NpcFilter {
            at: None,
            model: Some(GUIDE),
        },
        until: at(5_000.0, 500.0),
        radius: 800.0,
        range: 240.0,
        limit: ms(30_000),
    };
    // It stands still, so the player does not get there
    let error = walker.follow(&session, &follow).unwrap_err();
    assert!(matches!(error, Error::Timeout { .. }), "{error}");
    let me = player(&sim).position;
    assert!(me.distance_to(at(700.0, 500.0)) <= 240.0);

    follow.until = at(900.0, 500.0);
    assert_eq!(walker.follow(&session, &follow), Ok(Ended::Done));
}

fn beside(guide: ModelId, range: f32) -> Follow {
    Follow {
        npc: NpcFilter {
            at: None,
            model: Some(guide),
        },
        until: at(5_000.0, 500.0),
        radius: 800.0,
        range,
        limit: ms(600_000),
    }
}

#[test]
fn whoever_follows_from_far_enough_fights_with_all_skills() {
    const GUIDE: ModelId = ModelId(77);
    let skills_used = |range| {
        let map = plain()
            .npc(Npc::at(700.0, 500.0).model(GUIDE))
            .foe(Foe::at(1_400.0, 500.0));
        let sim = scenario(map).player(fighter()).start();
        let session = session(&sim);
        let follow = Follow {
            limit: ms(30_000),
            ..beside(GUIDE, range)
        };
        let mut walker = Walker::start(&session).unwrap();
        walker.follow(&session, &follow).unwrap_err();
        count(&sim, |it| matches!(it, Command::UseSkill { .. }))
    };
    assert!(skills_used(1_000.0) > 0);
    // Close to someone who shields the player, it must not be drawn away
    assert_eq!(skills_used(240.0), 0);
}

/// Elsewhere such a party draws foes back to where it came from. The one in front would fight them alone then.
#[test]
fn a_careful_party_stays_beside_somebody_who_walks_on() {
    const GUIDE: ModelId = ModelId(77);
    let guide = at(3_000.0, 500.0);
    let map = plain().npc(Npc::at(guide.x, guide.y).model(GUIDE));
    let sim = scenario(map).player(fighter()).start();
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    walker.be_careful();
    let came = walker.go_to(&session, at(2_500.0, 500.0), &GoOptions::default());
    assert_eq!(came, Ok(Ended::Done));
    let foe = Foe::at(3_700.0, 500.0).health(100_000).damage(1);
    sim.world(|world| world.add_foe(foe));
    let follow = Follow {
        limit: ms(15_000),
        ..beside(GUIDE, 1_000.0)
    };
    walker.follow(&session, &follow).unwrap_err();
    let me = player(&sim).position;
    assert!(me.x > 2_400.0, "{me:?}");
}

/// In the simulated Minister Cho's Estate the player ran against a wall, until Raitahn Nem was dead on the other side. The game leads it
/// around small things, but not that far.
#[test]
fn whoever_walks_behind_a_wall_is_followed_around_it() {
    const GUIDE: ModelId = ModelId(77);
    let open = "#".repeat(35);
    let wall = format!("{}#", ".".repeat(34));
    let ground = Ground::drawn(&[&open, &open, &wall, &open, &open]);
    let guide = at(500.0, 900.0);
    let map = Map::explorable(FIELD, at(500.0, 100.0)).ground(ground);
    let map = map.npc(Npc::at(guide.x, guide.y).model(GUIDE));
    let sim = scenario(map).player(fighter()).start();
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let follow = Follow {
        until: guide,
        radius: 300.0,
        limit: ms(90_000),
        ..beside(GUIDE, 240.0)
    };
    assert_eq!(walker.follow(&session, &follow), Ok(Ended::Done));
}

#[test]
fn nobody_follows_the_dead_for_long() {
    const GUIDE: ModelId = ModelId(77);
    let map = plain().npc(Npc::at(700.0, 500.0).model(GUIDE));
    let sim = scenario(map).player(fighter()).start();
    sim.world(|world| {
        world.after(ms(5_000), |world| {
            let mut all = world.figures().into_iter();
            let guide = all.find(|it| it.agent.model == GUIDE);
            world.kill(guide.unwrap().agent.id);
        })
    });
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let start = session.now();
    let error = walker.follow(&session, &beside(GUIDE, 1_000.0));
    assert!(matches!(error, Err(Error::Failed(_))), "{error:?}");
    assert!(session.now() - start < ms(60_000));
}

#[test]
fn leaves_through_the_exit_that_the_game_knows_near_the_point() {
    let map = plain().exit(at(5_500.0, 900.0), ELSEWHERE, at(0.0, 0.0));
    let sim = scenario(map).player(fighter()).start();
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let ended = walker.exit(&session, at(4_500.0, 500.0), ELSEWHERE);
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(session.map().unwrap().id, ELSEWHERE);
}

#[test]
fn an_exit_that_leads_nowhere_is_an_error() {
    let sim = scenario(plain()).start();
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let error = walker.exit(&session, at(2_500.0, 500.0), ELSEWHERE);
    assert!(matches!(error, Err(Error::Failed(_))), "{error:?}");
}

#[test]
fn a_party_that_is_sent_away_before_the_exit_did_not_leave_through_it() {
    let map = plain().exit(at(5_500.0, 500.0), ELSEWHERE, at(0.0, 0.0));
    let sim = scenario(map)
        .at(ms(5_000), |world| world.kill_party())
        .at(ms(8_000), |world| world.change_map(ELSEWHERE))
        .start();
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let ended = walker.exit(&session, at(5_500.0, 500.0), ELSEWHERE);
    assert_eq!(ended, Ok(Ended::MapChanged));
    assert!(walker.was_wiped());
}

#[test]
fn a_cinematic_on_the_way_is_skipped() {
    let sim = scenario(plain())
        .at(ms(4_000), |world| world.play_cinematic(ms(120_000)))
        .start();
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    // The first skip is lost
    sim.world(|world| world.lose_next_of(1, |command| *command == Command::SkipCinematic));
    let to = at(3_500.0, 500.0);
    let ended = walker.go_to(&session, to, &GoOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(count(&sim, |c| *c == Command::SkipCinematic), 2);
    assert!(session.now() < ms(40_000), "{:?}", session.now());
}
