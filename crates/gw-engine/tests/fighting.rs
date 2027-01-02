//! Fights, on the way and around the player.

mod common;

use common::*;
use gw_core::*;
use gw_engine::*;
use gw_sim::*;

fn fight(sim: &Sim, options: &FightOptions) -> Result<Ended> {
    kill_foes(&session(sim), options, None)
}

fn is_flag(command: &Command) -> bool {
    matches!(command, Command::FlagHero { at: Some(_), .. })
}

fn is_call_back(command: &Command) -> bool {
    matches!(command, Command::FlagHero { at: None, .. })
}

#[test]
fn kills_the_foes_on_the_way_and_goes_on() {
    let map = field().group(3, Foe::at(2_500.0, 0.0));
    let sim = scenario(map)
        .player(Character::new().skill(SimSkill::damage(100, 80)))
        .start();
    let ended = walk_and_fight(&session(&sim), at(6_000.0, 0.0), &FightOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
    assert!(player(&sim).position.distance_to(at(6_000.0, 0.0)) <= 240.0);
    // Each foe is shown to the heroes once
    assert_eq!(count(&sim, |c| matches!(c, Command::CallTarget(_))), 3);
}

#[test]
fn does_not_call_targets_if_not_wanted() {
    let sim = scenario(field().foe(Foe::at(500.0, 0.0))).start();
    let options = FightOptions {
        call_target: false,
        ..FightOptions::default()
    };
    assert_eq!(fight(&sim, &options), Ok(Ended::Done));
    assert_eq!(count(&sim, |c| matches!(c, Command::CallTarget(_))), 0);
}

#[test]
fn foes_out_of_range_are_left_alone() {
    let map = field().foe(Foe::at(1_000.0, 1_300.0).notices(0.0));
    let sim = scenario(map).start();
    let options = FightOptions {
        range: range::EARSHOT,
        ..FightOptions::default()
    };
    let ended = walk_and_fight(&session(&sim), at(3_000.0, 0.0), &options);
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 1);
    assert_eq!(count(&sim, |c| matches!(c, Command::Attack(_))), 0);
}

#[test]
fn uses_skills_in_order_without_those_that_are_empty_or_recharging() {
    let quick = |id| {
        SimSkill::damage(id, 10)
            .activation(ms(250))
            .recharge(ms(500))
    };
    let player = Character::new()
        .energy(1_000)
        .skill(quick(101))
        .skill(quick(102).recharge(ms(600_000)))
        .skill(quick(103));
    let map = field().foe(Foe::at(800.0, 0.0).health(400));
    let sim = scenario(map).player(player).start();
    assert_eq!(fight(&sim, &FightOptions::default()), Ok(Ended::Done));

    let slots = used_slots(&sim);
    assert_eq!(slots[..3], [1, 2, 3]);
    assert!(slots.len() > 6, "{slots:?}");
    // The second one is not ready again, and there are only three
    let expected = [1, 3].iter().cycle().take(slots.len() - 3);
    assert!(slots[3..].iter().eq(expected), "{slots:?}");
    assert_eq!(refusals(&sim, "the skill is not recharged"), 0);
}

#[test]
fn no_skill_is_used_on_a_foe_that_has_just_died() {
    // Attacked after 150 ms, and the first skill would come at 300 ms
    let sim = scenario(field().foe(Foe::at(500.0, 0.0)))
        .player(Character::new().skill(SimSkill::damage(100, 80)))
        .at(ms(200), |world| {
            let foe = world.foes()[0].id;
            world.kill(foe);
        })
        .start();
    assert_eq!(fight(&sim, &FightOptions::default()), Ok(Ended::Done));
    assert_eq!(count(&sim, |c| matches!(c, Command::Attack(_))), 1);
    assert!(used_slots(&sim).is_empty());
}

#[test]
fn goes_on_with_the_target_the_user_has_chosen_meanwhile() {
    let immortal = |x| Foe::at(x, 0.0).health(1_000_000).damage(0);
    let control = Control::new();
    let (take, release) = (control.clone(), control.clone());
    let sim = scenario(field().foe(immortal(300.0)).foe(immortal(-900.0)))
        .at(ms(3_000), move |_| take.take_over())
        .at(ms(5_000), move |_| release.release())
        .start();
    let chosen = sim.world(|world| world.foes()[1].id);
    let session = Session::new(&sim, control, 1, |event| {
        if event == Event::Waiting {
            Game::send(&sim, &Command::ChangeTarget(chosen)).unwrap();
        }
    });
    let options = FightOptions {
        timeout: ms(10_000),
        ..FightOptions::default()
    };
    assert_eq!(kill_foes(&session, &options, None), Ok(Ended::TimeLimit));
    let last = sim.commands().into_iter().rev().find_map(|(_, c)| match c {
        Command::Attack(id) => Some(id),
        _ => None,
    });
    assert_eq!(last, Some(chosen));
}

// As in the original, whose check of the energy never stops a skill
#[test]
fn a_skill_is_tried_without_enough_energy() {
    let player = Character::new()
        .energy(10)
        .skill(SimSkill::damage(101, 10).energy(25))
        .skill(SimSkill::damage(102, 200).energy(5));
    let map = field().foe(Foe::at(500.0, 0.0));
    let sim = scenario(map).player(player).start();
    assert_eq!(fight(&sim, &FightOptions::default()), Ok(Ended::Done));
    assert_eq!(used_slots(&sim)[..2], [1, 2]);
    assert!(refusals(&sim, "there is not enough energy") > 0);
}

/// Next to the path, and runs away from it slower than the player.
fn coward() -> Map {
    field().foe(Foe::at(600.0, 1_000.0).speed(200.0).flees_below(2.0))
}

#[test]
fn a_foe_that_runs_away_from_the_path_is_not_chased() {
    let play = Play::new();
    let sim = scenario(coward()).start();
    let ended = walk_and_fight(
        &play.session(&sim),
        at(3_000.0, 0.0),
        &FightOptions::default(),
    );
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 1);
    assert!(play.has_message("ran away"));
    assert!(count(&sim, |c| matches!(c, Command::CancelAction)) > 0);
}

#[test]
fn the_same_foe_is_chased_in_a_vanquish() {
    let sim = scenario(coward()).hard_mode().start();
    let options = FightOptions {
        chase: true,
        ..FightOptions::default()
    };
    let ended = walk_and_fight(&session(&sim), at(3_000.0, 0.0), &options);
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
}

#[test]
fn a_foe_that_flees_heals_and_comes_back_is_killed() {
    // Hit from afar, it runs away as fast as the player for about 2 s, then attacks. The second skill only works close by
    let foe = Foe::at(1_000.0, 0.0)
        .notices(0.0)
        .flees_below(0.9)
        .heals(60.0);
    let player = Character::new()
        .skill(SimSkill::damage(101, 160).recharge(ms(60_000)))
        .skill(SimSkill::damage(102, 300).range(range::ADJACENT));
    let sim = scenario(field().foe(foe)).player(player).start();
    let ended = walk_and_fight(&session(&sim), at(3_000.0, 0.0), &FightOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
}

#[test]
fn a_fight_ends_at_its_time_limit_and_says_so() {
    let play = Play::new();
    let immortal = Foe::at(500.0, 0.0).health(1_000_000).damage(0);
    let sim = scenario(field().foe(immortal)).start();
    let options = FightOptions {
        timeout: ms(20_000),
        ..FightOptions::default()
    };
    let session = play.session(&sim);
    assert_eq!(kill_foes(&session, &options, None), Ok(Ended::TimeLimit));
    assert!(session.now() < ms(22_000), "{:?}", session.now());
    assert!(play.has_message("the time is over"));

    // On a walk too, where the fight uses up the time
    let ended = walk_and_fight(&session, at(6_000.0, 0.0), &options);
    assert_eq!(ended, Ok(Ended::TimeLimit));
}

#[test]
fn the_player_is_revived_and_fights_on() {
    let foe = Foe::at(1_500.0, 0.0).health(3_000);
    let sim = scenario(field().foe(foe))
        .hero(HeroId(25), healer().health(5_000))
        .at(ms(6_000), |world| world.kill_player())
        .start();
    let ended = walk_and_fight(&session(&sim), at(4_000.0, 0.0), &FightOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
    let me = player(&sim).id;
    assert!(when(&sim, |what| *what == Happened::Revived(me)).is_some());
    assert_eq!(living_foes(&sim), 0);
}

#[test]
fn waiting_to_be_revived_ends_at_the_time_limit() {
    let foe = Foe::at(500.0, 0.0).health(1_000_000).damage(0);
    // The hero has the skill, but never the energy for it
    let sim = scenario(field().foe(foe))
        .hero(HeroId(25), healer().energy(1))
        .at(ms(1_000), |world| world.kill_player())
        .start();
    let options = FightOptions {
        timeout: ms(20_000),
        ..FightOptions::default()
    };
    assert_eq!(fight(&sim, &options), Ok(Ended::TimeLimit));
    assert!(session(&sim).now() < ms(22_000));
}

#[test]
fn the_player_is_revived_outside_a_fight() {
    let sim = scenario(field())
        .hero(HeroId(25), healer())
        .at(ms(3_000), |world| world.kill_player())
        .start();
    let ended = walk_and_fight(&session(&sim), at(4_000.0, 0.0), &FightOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
}

#[test]
fn a_wiped_party_in_a_fight_and_outside() {
    let foe = Foe::at(1_500.0, 0.0).health(100_000);
    let wiped_at = |map| {
        scenario(map)
            .hero(HeroId(25), healer())
            .at(ms(6_000), |world| world.kill_party())
            .start()
    };
    // As in the original, a walk does not fail because of a wipe in a fight
    let sim = wiped_at(field().foe(foe.clone()));
    let ended = walk_and_fight(&session(&sim), at(9_000.0, 0.0), &FightOptions::default());
    assert_eq!(ended, Ok(Ended::PartyWiped));
    assert!(session(&sim).now() < ms(12_000));

    let sim = wiped_at(field().foe(foe));
    let ended = fight(&sim, &FightOptions::default());
    assert_eq!(ended, Err(Error::PartyWiped));

    let sim = wiped_at(field());
    let ended = walk_and_fight(&session(&sim), at(9_000.0, 0.0), &FightOptions::default());
    assert_eq!(ended, Err(Error::PartyWiped));
    assert!(session(&sim).now() < ms(7_000));
}

#[test]
fn heroes_without_a_lasting_skill_to_revive_do_not_count() {
    // A Resurrection Signet, which works only once
    let sim = scenario(field())
        .hero(HeroId(25), Character::new().skill(SimSkill::damage(2, 1)))
        .at(ms(1_000), |world| world.kill_player())
        .start();
    let ended = walk_and_fight(&session(&sim), at(9_000.0, 0.0), &FightOptions::default());
    assert_eq!(ended, Err(Error::PartyWiped));
}

#[test]
fn a_party_with_a_living_henchman_is_not_wiped() {
    // What skills a henchman has cannot be read, and nearly all of them revive
    let medic = healer().professions(Profession::Monk, None);
    let outpost = Map::outpost(ELSEWHERE, at(0.0, 0.0)).henchman("Mhenlo", medic);
    let sim = Scenario::new(outpost)
        .map(field())
        .at(ms(900_000), |world| world.close_client())
        .start();
    session(&sim).sleep(ms(500)).unwrap();
    let medic = sim.henchmen().unwrap()[0];
    sim.send(&Command::AddHenchman(medic)).unwrap();
    session(&sim).sleep(ms(500)).unwrap();
    sim.world(|world| {
        world.change_map(FIELD);
        world.after(ms(8_000), |world| world.kill_player());
    });
    session(&sim).sleep(ms(5_000)).unwrap();
    let ended = walk_and_fight(&session(&sim), at(9_000.0, 0.0), &FightOptions::default());
    assert_eq!(ended, Ok(Ended::Done));
}

#[test]
fn heroes_are_spread_and_called_back() {
    let sim = scenario(field().foe(Foe::at(0.0, 1_000.0)))
        .hero(HeroId(25), healer())
        .hero(HeroId(24), healer())
        .start();
    let options = FightOptions {
        flag_heroes: true,
        ..FightOptions::default()
    };
    assert_eq!(fight(&sim, &options), Ok(Ended::Done));

    let flags: Vec<_> = sim
        .commands()
        .into_iter()
        .filter_map(|(_, command)| match command {
            Command::FlagHero { hero, at } => Some((hero.number(), at)),
            _ => None,
        })
        .collect();
    // The foe is where y goes up, so the right side is where x goes up
    assert_eq!(
        flags,
        [
            (1, Some(at(270.0, 0.0))),
            (2, Some(at(-270.0, 0.0))),
            (1, None),
            (2, None),
        ]
    );
}

#[test]
fn spread_heroes_are_called_back_to_revive_the_player() {
    let foe = Foe::at(1_000.0, 0.0).health(3_000);
    let sim = scenario(field().foe(foe))
        .hero(HeroId(25), healer().health(5_000))
        .at(ms(4_000), |world| {
            // Too far away for a hero at its flag
            world.put_player(at(0.0, -2_000.0));
            world.kill_player();
        })
        .start();
    // The first time they are called back, nothing comes of it
    sim.world(|world| world.lose_next_of(1, is_call_back));
    let options = FightOptions {
        flag_heroes: true,
        range: range::COMPASS,
        ..FightOptions::default()
    };
    assert_eq!(fight(&sim, &options), Ok(Ended::Done));
    assert!(count(&sim, is_flag) > 0);
    let me = player(&sim).id;
    assert!(when(&sim, |what| *what == Happened::Revived(me)).is_some());
}

#[test]
fn heroes_that_stayed_at_their_flags_are_called_back_when_the_player_dies_later() {
    let sim = scenario(field().foe(Foe::at(500.0, 0.0)))
        .hero(HeroId(25), healer())
        .at(ms(22_000), |world| world.kill_player())
        .start();
    // The fight ends after 13 s. When the player dies it is too far from the flag, and the call back after it was lost
    sim.world(|world| world.lose_next_of(1, is_call_back));
    let options = FightOptions {
        flag_heroes: true,
        ..FightOptions::default()
    };
    let ended = walk_and_fight(&session(&sim), at(9_000.0, 0.0), &options);
    assert_eq!(ended, Ok(Ended::Done));
    let me = player(&sim).id;
    assert!(when(&sim, |what| *what == Happened::Revived(me)).is_some());
}

#[test]
fn stops_at_the_edge_of_the_group_first_if_wanted() {
    // Attacks nobody by itself, so its place stays the same
    let foe = Foe::at(4_000.0, 0.0).notices(0.0);
    let sim = scenario(field().foe(foe))
        .hero(HeroId(25), healer())
        .start();
    let options = FightOptions {
        range: range::SPIRIT,
        approach_first: true,
        flag_heroes: true,
        ..FightOptions::default()
    };
    let ended = walk_and_fight(&session(&sim), at(4_000.0, 0.0), &options);
    assert_eq!(ended, Ok(Ended::Done));
    let commands = sim.commands();
    let spread = commands.iter().find_map(|(_, command)| match command {
        Command::FlagHero { at: Some(at), .. } => Some(at.x),
        _ => None,
    });
    // 1185 from the foe, give or take the 100 at which a walk ends
    let x = spread.unwrap();
    assert!((2_700.0..=2_815.0).contains(&x), "{x}");
}

#[test]
fn lost_commands_do_not_end_a_fight() {
    let sim = scenario(field().group(2, Foe::at(1_000.0, 0.0)))
        .player(Character::new().skill(SimSkill::damage(100, 80)))
        .start();
    sim.world(|world| {
        world.lose_next_of(1, |c| matches!(c, Command::ChangeTarget(_)));
        world.lose_next_of(2, |c| matches!(c, Command::Attack(_)));
        world.lose_next_of(1, |c| matches!(c, Command::UseSkill { .. }));
    });
    assert_eq!(fight(&sim, &FightOptions::default()), Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
    // The first foe is chosen twice, but shown to the heroes only once
    let chosen = count(&sim, |c| matches!(c, Command::ChangeTarget(_)));
    let called = count(&sim, |c| matches!(c, Command::CallTarget(_)));
    assert_eq!((chosen, called), (3, 2));
}

#[test]
fn late_values_do_not_end_a_fight() {
    for value in [Value::Agents, Value::Target, Value::Skillbar, Value::Party] {
        let sim = scenario(field().group(3, Foe::at(1_000.0, 0.0)))
            .player(Character::new().skill(SimSkill::damage(100, 80)))
            .start();
        sim.world(|world| world.delay(value, ms(700)));
        let ended = fight(&sim, &FightOptions::default());
        assert_eq!(ended, Ok(Ended::Done), "{value:?}");
        assert_eq!(living_foes(&sim), 0, "{value:?}");
    }
}

#[test]
fn values_missing_for_a_moment_do_not_end_a_fight() {
    let values = [
        Value::Map,
        Value::Player,
        Value::Agents,
        Value::Target,
        Value::Skillbar,
        Value::Skill,
        Value::Party,
        Value::Ping,
    ];
    for value in values {
        let sim = scenario(field().foe(Foe::at(1_000.0, 0.0).health(600)))
            .player(Character::new().skill(SimSkill::damage(100, 30)))
            .hero(HeroId(25), healer())
            .at(ms(3_000), move |world| {
                world.unreadable(value, ms(4_000));
                world.kill_player();
            })
            .start();
        let ended = fight(&sim, &FightOptions::default());
        assert_eq!(ended, Ok(Ended::Done), "{value:?}");
        assert_eq!(living_foes(&sim), 0, "{value:?}");
    }
}

#[test]
fn stop_ends_a_fight_at_once() {
    let slow = SimSkill::damage(100, 1).activation(ms(5_000));
    for is_dead in [false, true] {
        let play = Play::new();
        let control = play.control.clone();
        let foe = Foe::at(500.0, 0.0).health(1_000_000).damage(0);
        // A hero that could revive but does not get there: the bot waits for it
        let sim = scenario(field().foe(foe))
            .player(Character::new().skill(slow.clone()))
            .hero(HeroId(25), healer().energy(1))
            .at(ms(1_000), move |world| {
                if is_dead {
                    world.kill_player();
                }
            })
            .at(ms(3_010), move |_| control.stop())
            .start();
        let session = play.session(&sim);
        let ended = kill_foes(&session, &FightOptions::default(), None);
        assert_eq!(ended, Err(Error::Stopped));
        assert!(session.now() <= ms(3_060), "{:?}", session.now());
    }
}

#[test]
fn a_map_change_ends_a_fight() {
    // In the pause after the last foe
    let sim = scenario(field())
        .at(ms(200), |world| world.change_map(ELSEWHERE))
        .start();
    let ended = fight(&sim, &FightOptions::default());
    assert_eq!(ended, Ok(Ended::MapChanged));

    let foe = || Foe::at(500.0, 0.0).health(1_000_000).damage(0);
    let sim = scenario(field().foe(foe()))
        .at(ms(3_000), |world| world.change_map(ELSEWHERE))
        .start();
    let ended = fight(&sim, &FightOptions::default());
    assert_eq!(ended, Ok(Ended::MapChanged));

    let play = Play::new();
    let (take, release) = (play.control.clone(), play.control.clone());
    let sim = scenario(field().foe(foe()))
        .at(ms(2_000), move |_| take.take_over())
        .at(ms(3_000), |world| world.change_map(ELSEWHERE))
        .at(ms(20_000), move |_| release.release())
        .start();
    let ended = kill_foes(&play.session(&sim), &FightOptions::default(), None);
    assert_eq!(ended, Err(Error::Interrupted));
}

#[test]
fn a_party_that_stays_wiped_counts_every_ten_seconds() {
    let sim = scenario(field())
        .at(ms(5_000), |world| world.kill_party())
        .start();
    let session = session(&sim);
    let mut tracker = WipeTracker::new();
    let mut failed_at = None;
    while failed_at.is_none() && session.now() < ms(100_000) {
        if tracker.is_run_failed(&session).unwrap() {
            failed_at = Some(session.now());
        }
        session.sleep(ms(100)).unwrap();
    }
    // Seen at 10, 20 up to 60 seconds: five are allowed
    assert_eq!(failed_at, Some(ms(60_000)));
    assert_eq!(tracker.wipes(), 6);
}

#[test]
fn nothing_is_counted_while_a_map_loads() {
    let sim = scenario(field()).start();
    let session = session(&sim);
    sim.world(|world| {
        world.kill_party();
        world.change_map(ELSEWHERE);
    });
    let mut tracker = WipeTracker::new();
    assert_eq!(tracker.is_run_failed(&session), Ok(false));
    assert_eq!(tracker.wipes(), 0);
}
