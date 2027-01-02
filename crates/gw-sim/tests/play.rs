//! Plays small scenarios through a session, as bots do. Expected times and places are worked out by hand from the numbers in
//! the scenario: walking 290 per second, a ping of 50 ms, and an attack every 1330 ms.

// The rule against `unwrap` is for bots, and its exception does not reach the helpers of a test file
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::Fighter;
use gw_sim::*;

const TOWN: MapId = MapId(1);
const FIELD: MapId = MapId(2);

fn at(x: f32, y: f32) -> Position {
    Position::new(x, y)
}

fn field() -> Map {
    Map::explorable(FIELD, at(0.0, 0.0))
}

/// A town whose exit at (1000, 0) leads to the field.
fn town() -> Map {
    Map::outpost(TOWN, at(0.0, 0.0)).exit(at(1_000.0, 0.0), FIELD, at(0.0, 0.0))
}

fn play(sim: &Sim) -> Session<'_> {
    Session::new(sim, Control::new(), 1, |_| {})
}

fn walk(x: f32, y: f32) -> Command {
    Command::Move(at(x, y))
}

fn skill(slot: u8, target: Option<AgentId>) -> Command {
    Command::UseSkill {
        slot: SkillSlot::new(slot).unwrap(),
        target,
    }
}

fn travel(map: MapId) -> Command {
    Command::Travel {
        map,
        region: District::English.region(),
        number: 0,
        language: District::English.language(),
    }
}

fn foes(session: &Session) -> Vec<Agent> {
    let mut agents = session.agents().unwrap();
    agents.retain(|agent| agent.allegiance == Allegiance::Foe);
    agents
}

fn wait_for_map(session: &Session, map: MapId) -> Result<()> {
    session.wait_until("the map", ms(10_000), ms(50), || {
        let state = session.map()?;
        Ok(state.loaded && state.id == map)
    })
}

fn when(sim: &Sim, which: impl Fn(&Happened) -> bool) -> Vec<Duration> {
    let log = sim.log().into_iter();
    log.filter(|entry| which(&entry.what))
        .map(|entry| entry.at)
        .collect()
}

fn refusals(sim: &Sim) -> Vec<&'static str> {
    let log = sim.log().into_iter();
    log.filter_map(|entry| match entry.what {
        Happened::Refused { reason, .. } => Some(reason),
        _ => None,
    })
    .collect()
}

fn assert_near(position: Position, x: f32, y: f32) {
    assert!(
        position.distance_to(at(x, y)) < 5.0,
        "{position:?} is not at {x}, {y}"
    );
}

#[test]
fn the_player_walks_after_a_ping_and_stands_still_when_there() -> Result<()> {
    let sim = Scenario::new(field()).ping(ms(200)).start();
    let session = play(&sim);
    session.send(walk(0.0, 580.0))?;

    session.sleep(ms(150))?;
    assert_eq!(session.player()?.position, at(0.0, 0.0));
    session.sleep(ms(1_050))?;
    assert_near(session.player()?.position, 0.0, 290.0);
    assert!(session.player()?.is_moving());
    session.sleep(ms(2_000))?;
    assert_near(session.player()?.position, 0.0, 580.0);
    assert!(!session.player()?.is_moving());
    Ok(())
}

#[test]
fn an_obstacle_stops_the_player_until_it_walks_around() -> Result<()> {
    let sim = Scenario::new(field().obstacle(at(500.0, 0.0), 200.0)).start();
    let session = play(&sim);
    session.send(walk(1_000.0, 0.0))?;
    session.sleep(ms(5_000))?;
    assert_near(session.player()?.position, 300.0, 0.0);
    assert!(!session.player()?.is_moving());

    session.send(walk(300.0, 300.0))?;
    session.sleep(ms(2_000))?;
    session.send(walk(1_000.0, 300.0))?;
    session.sleep(ms(5_000))?;
    assert_near(session.player()?.position, 1_000.0, 300.0);
    Ok(())
}

#[test]
fn a_blocked_player_gets_free_by_going_elsewhere_first() -> Result<()> {
    let sim = Scenario::new(field())
        .at(ms(1_050), |world| world.block_player())
        .start();
    let session = play(&sim);
    session.send(walk(1_000.0, 0.0))?;
    session.sleep(ms(3_000))?;
    session.send(walk(1_000.0, 0.0))?;
    session.sleep(ms(3_000))?;
    assert_near(session.player()?.position, 290.0, 0.0);

    session.send(walk(290.0, 300.0))?;
    session.sleep(ms(2_000))?;
    session.send(walk(290.0, 0.0))?;
    session.sleep(ms(2_000))?;
    session.send(walk(1_000.0, 0.0))?;
    session.sleep(ms(3_000))?;
    assert_near(session.player()?.position, 1_000.0, 0.0);
    Ok(())
}

#[test]
fn stuck_frees_a_blocked_player_but_not_from_a_real_obstacle() -> Result<()> {
    let real = field().obstacle(at(500.0, 0.0), 200.0);
    for (map, end) in [(field(), 1_000.0), (real, 300.0)] {
        let sim = Scenario::new(map).start();
        let session = play(&sim);
        sim.world(|world| world.block_player());
        session.send(Command::Stuck)?;
        session.sleep(ms(100))?;
        session.send(walk(1_000.0, 0.0))?;
        session.sleep(ms(5_000))?;
        assert_near(session.player()?.position, end, 0.0);
    }
    Ok(())
}

#[test]
fn an_attacked_foe_dies_lies_there_and_is_counted() -> Result<()> {
    // 3 hits of 30 kill the first foe. The second is too far away to notice
    let map = field()
        .foe(Foe::at(100.0, 0.0).health(90))
        .foe(Foe::at(3_000.0, 0.0));
    let sim = Scenario::new(map).hard_mode().start();
    let session = play(&sim);
    let foe = foes(&session)[0].clone();
    // The game does not know the health of a foe it has not seen hurt
    assert_eq!((foe.health, foe.max_health), (1.0, 0));
    session.send(Command::ChangeTarget(foe.id))?;
    session.send(Command::Attack(foe.id))?;

    // Hits at 50, 1380 and 2710 ms
    session.sleep(ms(1_500))?;
    let hurt = session.agent(foe.id)?.unwrap();
    assert!((hurt.health - 1.0 / 3.0).abs() < 0.01);
    assert_eq!(hurt.max_health, 90);

    session.sleep(ms(1_250))?;
    let dying = session.agent(foe.id)?.unwrap();
    assert!(dying.has_no_health() && !dying.is_dead());
    assert_eq!(session.vanquish()?, Vanquish { killed: 0, left: 2 });

    // The sign of a death came 0.27 s after the last hit in recordings
    session.sleep(ms(250))?;
    assert!(session.agent(foe.id)?.unwrap().is_dead());
    assert_eq!(session.vanquish()?, Vanquish { killed: 1, left: 1 });
    assert_eq!(session.target()?, Some(foe.id));

    session.sleep(ms(50_000))?;
    assert_eq!(session.agent(foe.id)?, None);
    assert_eq!(session.target()?, None);
    assert_eq!(session.vanquish()?, Vanquish { killed: 1, left: 1 });
    Ok(())
}

#[test]
fn a_skill_takes_its_time_and_recharges() -> Result<()> {
    let sim = Scenario::new(field().foe(Foe::at(500.0, 0.0).damage(0).health(1_000)))
        .player(
            Character::new().damage(0).energy(20).skill(
                SimSkill::damage(7, 250)
                    .activation(ms(1_000))
                    .aftercast(ms(750))
                    .recharge(ms(4_000))
                    .energy(15),
            ),
        )
        .start();
    let session = play(&sim);
    let foe = foes(&session)[0].id;
    let recharged = || Ok::<_, Error>(session.skillbar(Member::Player)?.slots[0].recharged);
    session.send(skill(1, Some(foe)))?;

    // Used from 50 to 1050 ms
    session.sleep(ms(1_000))?;
    assert!(session.player()?.is_casting() && recharged()?);
    assert_eq!(session.agent(foe)?.unwrap().health, 1.0);
    session.sleep(ms(100))?;
    assert!(!session.player()?.is_casting() && !recharged()?);
    assert_eq!(session.agent(foe)?.unwrap().health, 0.75);

    // Walking has to wait for the aftercast, until 1800 ms
    let before = session.player()?.position;
    session.send(walk(0.0, 500.0))?;
    session.sleep(ms(600))?;
    assert_eq!(session.player()?.position, before);
    session.sleep(ms(200))?;
    assert_ne!(session.player()?.position, before);

    // Not recharged before 5050 ms
    session.send(skill(1, Some(foe)))?;
    session.sleep(ms(3_100))?;
    assert!(!recharged()?);
    session.sleep(ms(100))?;
    assert!(recharged()?);

    // 5 left of 20, and about 7 back
    session.send(skill(1, Some(foe)))?;
    session.sleep(ms(100))?;
    assert_eq!(
        refusals(&sim),
        ["the skill is not recharged", "there is not enough energy"]
    );
    Ok(())
}

/// A mission gives the player another skill bar in the middle of a fight, such as the wurm of the spirit slaves.
#[test]
fn a_skill_can_be_used_after_the_bar_has_become_shorter() -> Result<()> {
    let hits = SimSkill::damage(7, 250).activation(ms(250));
    let shorter = [hits.clone()];
    let sim = Scenario::new(field().foe(Foe::at(500.0, 0.0).damage(0).health(1_000)))
        .player(Character::new().damage(0).skill(hits.clone()).skill(hits))
        .at(ms(1_000), move |world| world.change_skills(&shorter))
        .start();
    let session = play(&sim);
    let foe = foes(&session)[0].id;
    session.send(skill(2, Some(foe)))?;
    session.sleep(ms(1_500))?;
    session.send(skill(1, Some(foe)))?;
    session.sleep(ms(500))?;
    assert_eq!(session.agent(foe)?.unwrap().health, 0.5);
    Ok(())
}

#[test]
fn a_skill_out_of_range_is_used_after_walking_up_and_ended_by_moving() -> Result<()> {
    let shot = SimSkill::damage(7, 50).range(1_000.0);
    let map = field().foe(Foe::at(1_580.0, 0.0).notices(0.0).damage(0));
    let sim = Scenario::new(map)
        .player(Character::new().damage(0).skill(shot))
        .start();
    let session = play(&sim);
    let foe = foes(&session)[0].id;
    session.send(skill(1, Some(foe)))?;

    // 580 to walk takes 2 s
    session.sleep(ms(1_900))?;
    assert!(!session.player()?.is_casting());
    session.sleep(ms(300))?;
    assert!(session.player()?.is_casting());
    session.send(walk(0.0, 0.0))?;
    session.sleep(ms(3_000))?;
    assert!(session.skillbar(Member::Player)?.slots[0].recharged);
    assert_eq!(session.agent(foe)?.unwrap().health, 1.0);
    Ok(())
}

#[test]
fn a_group_wakes_together_and_foes_give_up_far_away() -> Result<()> {
    // Only the nearest of the group is within 1010 of the player after its first steps. The other one comes by itself or is told, and
    // then it can take some seconds
    for seed in 0..10 {
        let map = field()
            .group(2, Foe::at(1_200.0, 0.0))
            .foe(Foe::at(0.0, 1_300.0));
        let sim = Scenario::new(map).seed(seed).start();
        let session = play(&sim);
        let places = || foes(&session).into_iter().map(|foe| foe.position);
        let first: Vec<_> = places().collect();
        let gone = || {
            let ways = places().zip(&first).map(|(at, from)| at.distance_to(*from));
            ways.filter(|way| *way > 50.0).count()
        };
        session.sleep(ms(1_000))?;
        assert_eq!(gone(), 0);
        session.send(walk(150.0, 0.0))?;
        session.sleep(ms(12_000))?;
        assert_eq!(gone(), 2, "seed {seed}");

        sim.world(|world| world.put_player(at(-4_000.0, 0.0)));
        session.sleep(ms(500))?;
        let moving = foes(&session).iter().filter(|foe| foe.is_moving()).count();
        assert_eq!(moving, 0);
    }
    Ok(())
}

#[test]
fn a_foe_runs_away_when_hurt_and_heals() -> Result<()> {
    let coward = Foe::at(100.0, 0.0)
        .health(100)
        .heals(5.0)
        .flees_below(0.8)
        .speed(400.0);
    let sim = Scenario::new(field().foe(coward)).start();
    let session = play(&sim);
    let foe = foes(&session)[0].id;
    session.send(Command::Attack(foe))?;

    session.sleep(ms(1_000))?;
    let running = session.agent(foe)?.unwrap();
    assert!(running.position.x > 300.0, "{:?}", running.position);
    assert!(running.health < 0.8);

    // Hit once, it needs 2 s to get from 70 back to 80. Then it comes back, about 700 of way
    session.send(Command::CancelAction)?;
    session.sleep(ms(4_000))?;
    let back = session.agent(foe)?.unwrap();
    assert!(back.distance_to(&session.player()?) < 200.0);
    assert!(session.player()?.health < 1.0);
    Ok(())
}

/// Bots keep some shouts and stances for when the player fights, and see it from this.
#[test]
fn whoever_attacks_looks_like_it_until_it_stops_but_not_on_the_way() -> Result<()> {
    let foe = Foe::at(2_000.0, 0.0).notices(0.0).health(10_000);
    let fighter = || Character::new().fighter(Fighter::new(20));
    let sim = Scenario::new(field().foe(foe))
        .player(fighter())
        .hero(HeroId(24), fighter())
        .start();
    let session = play(&sim);
    let foe = foes(&session)[0].id;
    session.send(Command::Attack(foe))?;
    session.sleep(ms(2_000))?;
    let player = session.player()?;
    assert!(player.is_moving() && !player.is_attacking());

    session.sleep(ms(8_000))?;
    let hero = session.party()?.heroes[0].agent.unwrap();
    for _ in 0..30 {
        session.sleep(ms(100))?;
        assert!(session.player()?.is_attacking());
        assert!(session.agent(hero)?.unwrap().is_attacking());
    }
    session.send(Command::CancelAction)?;
    session.sleep(ms(2_000))?;
    assert!(!session.player()?.is_attacking());
    Ok(())
}

#[test]
fn heroes_follow_and_attack_the_called_target() -> Result<()> {
    let map = field()
        .foe(Foe::at(2_000.0, 0.0).notices(0.0))
        .foe(Foe::at(2_000.0, 600.0).notices(0.0));
    let sim = Scenario::new(map)
        .hero(HeroId(24), Character::new())
        .start();
    let session = play(&sim);
    session.send(walk(1_200.0, 0.0))?;
    session.sleep(ms(6_000))?;
    let hero = session.party()?.heroes[0].agent.unwrap();
    let position = session.agent(hero)?.unwrap().position;
    assert!(position.distance_to(at(1_200.0, 0.0)) < 200.0);

    // The nearest foe is not the called one
    let called = foes(&session)[1].id;
    session.send(Command::CallTarget(called))?;
    session.sleep(ms(20_000))?;
    let died = when(&sim, |what| *what == Happened::Died(called));
    assert_eq!(died.len(), 1);
    assert_eq!(foes(&session)[0].health, 1.0);
    Ok(())
}

#[test]
fn a_hero_revives_the_player_unless_it_is_flagged_far_away() -> Result<()> {
    let hero = Character::new().skill(SimSkill::revive(791).activation(ms(3_000)));
    let sim = Scenario::new(field()).hero(HeroId(25), hero).start();
    let session = play(&sim);
    let first = HeroIndex::new(1).unwrap();
    session.send(Command::FlagHero {
        hero: first,
        at: Some(at(2_000.0, 0.0)),
    })?;
    session.sleep(ms(10_000))?;

    sim.world(|world| world.kill_player());
    session.sleep(ms(30_000))?;
    assert!(session.player()?.is_dead());
    assert!(!session.party()?.defeated);
    session.send(walk(500.0, 0.0))?;

    session.send(Command::FlagHero {
        hero: first,
        at: None,
    })?;
    // Walks 915 of the 2000 until it is in range, then uses the skill: about 6.3 s
    session.sleep(ms(5_500))?;
    assert!(session.player()?.is_dead());
    session.sleep(ms(1_500))?;
    let player = session.player()?;
    assert!(!player.is_dead());
    assert!((0.5..0.7).contains(&player.health));
    assert_eq!(refusals(&sim), ["the player is dead"]);
    Ok(())
}

#[test]
fn a_wiped_party_goes_back_only_after_the_defeat() -> Result<()> {
    let sim = Scenario::new(town())
        .map(field().foe(Foe::at(500.0, 0.0).damage(400)))
        .hero(HeroId(25), Character::new().skill(SimSkill::revive(791)))
        .start();
    let session = play(&sim);
    session.send(walk(1_000.0, 0.0))?;
    wait_for_map(&session, FIELD)?;

    // Two hits each for player and hero, and nobody is left to revive
    session.wait_until("death", ms(20_000), ms(50), || {
        Ok(session.player()?.is_dead())
    })?;
    session.send(Command::ReturnToOutpost)?;
    session.wait_until("defeat", ms(20_000), ms(50), || {
        Ok(session.party()?.defeated)
    })?;
    assert_eq!(session.map()?.id, FIELD);
    session.send(Command::ReturnToOutpost)?;
    wait_for_map(&session, TOWN)?;

    assert!(!session.player()?.is_dead());
    assert!(!session.party()?.defeated);
    assert_eq!(refusals(&sim), ["the party is not defeated"]);
    Ok(())
}

#[test]
fn a_wiped_party_comes_back_at_the_shrine() -> Result<()> {
    let sim = Scenario::new(field().shrine(at(3_000.0, 0.0)))
        .hero(HeroId(25), Character::new())
        .start();
    let session = play(&sim);
    sim.world(|world| world.kill_party());
    session.sleep(ms(9_000))?;
    assert!(session.player()?.is_dead());
    session.sleep(ms(2_000))?;
    assert!(!session.player()?.is_dead());
    assert_near(session.player()?.position, 3_000.0, 0.0);
    assert!(!session.party()?.defeated);
    Ok(())
}

/// Far from the start, and active only for those who have been within 2,512 of it.
const FAR_SHRINE: f32 = 6_000.0;

fn with_two_shrines() -> Map {
    let far = at(FAR_SHRINE, 0.0);
    field()
        .shrine(at(-500.0, 0.0))
        .sleeping_shrine(far, 2_512.0)
}

/// Where the player is 11 s after the party died at this X. The player was at all these points before.
fn back_after_a_wipe(map: Map, was_at: &[f32]) -> Result<Option<Position>> {
    let sim = Scenario::new(map).start();
    let session = play(&sim);
    for x in was_at {
        sim.world(|world| world.put_player(at(*x, 0.0)));
        session.sleep(ms(200))?;
    }
    sim.world(|world| world.kill_party());
    session.sleep(ms(11_000))?;
    let player = session.player()?;
    Ok((!player.is_dead()).then_some(player.position))
}

#[test]
fn the_nearest_shrine_that_the_party_has_been_to_brings_it_back() -> Result<()> {
    // 3,000 away from the far one is nearer to it, but it is not active yet
    let back = back_after_a_wipe(with_two_shrines(), &[3_000.0])?;
    assert_near(back.unwrap(), -500.0, 0.0);
    let back = back_after_a_wipe(with_two_shrines(), &[3_600.0, 3_000.0])?;
    assert_near(back.unwrap(), FAR_SHRINE, 0.0);
    // Nearer to the first one again
    let back = back_after_a_wipe(with_two_shrines(), &[3_600.0, 1_000.0])?;
    assert_near(back.unwrap(), -500.0, 0.0);
    Ok(())
}

#[test]
fn without_an_active_shrine_the_party_is_defeated() -> Result<()> {
    let map = field().sleeping_shrine(at(FAR_SHRINE, 0.0), 2_512.0);
    let sim = Scenario::new(map).start();
    let session = play(&sim);
    sim.world(|world| world.kill_party());
    session.sleep(ms(12_000))?;
    assert!(session.party()?.defeated);
    assert!(session.player()?.is_dead());
    Ok(())
}

#[test]
fn a_shrine_gives_the_dead_all_health_and_a_living_hero_keeps_its_own() -> Result<()> {
    // The hero cannot resurrect anybody, so it goes to the shrine too
    let sim = Scenario::new(field().shrine(at(3_000.0, 0.0)))
        .hero(HeroId(25), Character::new())
        .start();
    let session = play(&sim);
    let hero = session.party()?.heroes[0].agent.unwrap();
    let player = session.player_id()?;
    sim.world(|world| world.kill_player());
    session.sleep(ms(9_500))?;
    // It has had time to recover by itself
    sim.world(|world| world.set_health(hero, 0.5));
    session.sleep(ms(1_000))?;
    let agents = session.agents()?;
    let shown = |id| agents.iter().find(|agent| agent.id == id).unwrap();
    // Beside the player
    assert!(shown(hero).position.distance_to(at(3_000.0, 0.0)) < 150.0);
    assert_eq!(shown(player).health, 1.0);
    assert!(shown(hero).health < 1.0);
    Ok(())
}

#[test]
fn no_shrine_as_long_as_a_living_hero_can_resurrect() -> Result<()> {
    // Its skill is not ready for a long time
    let slow = SimSkill::revive(791).activation(ms(60_000));
    let sim = Scenario::new(field().shrine(at(3_000.0, 0.0)))
        .hero(HeroId(25), Character::new().skill(slow))
        .start();
    let session = play(&sim);
    sim.world(|world| world.kill_player());
    session.sleep(ms(20_000))?;
    assert!(session.player()?.is_dead());
    assert!(!session.party()?.defeated);
    Ok(())
}

#[test]
fn in_hard_mode_shrines_stop_once_all_have_the_highest_death_penalty() -> Result<()> {
    // 15% each time, so the fourth wipe makes it 60%
    for (is_hard, comes_back) in [(true, false), (false, true)] {
        let scenario = Scenario::new(field().shrine(at(3_000.0, 0.0)));
        let sim = match is_hard {
            true => scenario.hard_mode().start(),
            false => scenario.start(),
        };
        let session = play(&sim);
        for _ in 0..3 {
            sim.world(|world| world.kill_party());
            session.sleep(ms(11_000))?;
            assert!(!session.player()?.is_dead());
            // Dying again within 14 s costs nothing
            session.sleep(ms(14_000))?;
        }
        sim.world(|world| world.kill_party());
        session.sleep(ms(11_000))?;
        assert_eq!(!session.player()?.is_dead(), comes_back);
        assert_eq!(session.party()?.defeated, !comes_back);
    }
    Ok(())
}

#[test]
fn nothing_hurts_the_party_right_after_a_shrine() -> Result<()> {
    let foe = Foe::at(3_050.0, 0.0).damage(30);
    let sim = Scenario::new(field().shrine(at(3_000.0, 0.0)).foe(foe)).start();
    let session = play(&sim);
    sim.world(|world| world.kill_party());
    session.sleep(ms(14_500))?;
    assert_eq!(session.player()?.health, 1.0);
    session.sleep(ms(3_500))?;
    assert!(session.player()?.health < 1.0);
    Ok(())
}

#[test]
fn resigning_defeats_a_living_party() -> Result<()> {
    let sim = Scenario::new(town()).map(field()).start();
    let session = play(&sim);
    session.send(Command::Resign)?;
    session.sleep(ms(2_000))?;
    assert!(!session.party()?.defeated);

    session.send(walk(1_000.0, 0.0))?;
    wait_for_map(&session, FIELD)?;
    session.send(Command::Resign)?;
    session.sleep(ms(500))?;
    assert!(!session.party()?.defeated);
    session.sleep(ms(1_000))?;
    assert!(session.party()?.defeated);
    session.send(Command::ReturnToOutpost)?;
    wait_for_map(&session, TOWN)
}

#[test]
fn values_change_one_after_another_while_a_map_loads() -> Result<()> {
    let sim = Scenario::new(town())
        .map(Map::outpost(MapId(3), at(70.0, 80.0)))
        .loading(ms(2_000))
        .start();
    let session = play(&sim);
    let old_id = session.player_id()?;
    session.send(travel(MapId(3)))?;

    let mut seen = vec![session.map()?];
    while session.now() < ms(3_000) {
        let state = session.map()?;
        if seen.last() != Some(&state) {
            seen.push(state);
        }
        if !state.loaded {
            assert_eq!(session.player_id(), Err(Error::NotLoaded));
            assert_eq!(session.agents()?, []);
            assert_eq!(session.party(), Err(Error::NotLoaded));
        }
        session.sleep(ms(10))?;
    }
    let state = |id, instance, loaded| MapState {
        id: MapId(id),
        instance,
        loaded,
    };
    assert_eq!(
        seen,
        [
            state(1, Instance::Outpost, true),
            state(1, Instance::Loading, false),
            state(3, Instance::Loading, false),
            state(3, Instance::Outpost, false),
            state(3, Instance::Outpost, true),
        ]
    );
    assert_eq!(session.player()?.position, at(70.0, 80.0));
    assert_eq!(session.agent(old_id)?, None);
    Ok(())
}

#[test]
fn hard_mode_is_chosen_in_town_and_foes_are_back_after_leaving() -> Result<()> {
    let sim = Scenario::new(town())
        .map(field().group(3, Foe::at(4_000.0, 0.0)))
        .start();
    let session = play(&sim);
    let hard = Command::SetDifficulty(Difficulty::Hard);

    // In normal mode nothing is counted, and changing it is too late
    session.send(walk(1_000.0, 0.0))?;
    wait_for_map(&session, FIELD)?;
    session.send(hard.clone())?;
    session.sleep(ms(100))?;
    assert_eq!(session.vanquish()?, Vanquish { killed: 0, left: 0 });

    session.send(travel(TOWN))?;
    session.sleep(ms(500))?;
    wait_for_map(&session, TOWN)?;
    session.send(hard)?;
    session.send(walk(1_000.0, 0.0))?;
    wait_for_map(&session, FIELD)?;
    assert!(session.party()?.hard_mode);
    let foe = foes(&session)[0].id;
    sim.world(|world| world.kill(foe));
    session.sleep(ms(300))?;
    assert_eq!(session.vanquish()?, Vanquish { killed: 1, left: 2 });

    session.send(travel(TOWN))?;
    session.sleep(ms(500))?;
    wait_for_map(&session, TOWN)?;
    session.send(walk(1_000.0, 0.0))?;
    wait_for_map(&session, FIELD)?;
    assert_eq!(session.vanquish()?, Vanquish { killed: 0, left: 3 });

    // Only to outposts that exist
    session.send(travel(FIELD))?;
    session.send(travel(MapId(99)))?;
    session.sleep(ms(500))?;
    assert_eq!(session.map()?.id, FIELD);
    assert!(session.map()?.loaded);
    Ok(())
}

#[test]
fn an_npc_answers_only_when_the_player_stands_there() -> Result<()> {
    let bribed = Factions {
        luxon: 100,
        ..Factions::default()
    };
    let priest = Npc::at(1_000.0, 0.0).answer(DialogId(0x84), move |world| {
        world.set_factions(bribed);
        world.after(ms(1_000), |world| world.change_map(TOWN));
    });
    let sim = Scenario::new(field().npc(priest)).map(town()).start();
    let session = play(&sim);
    let npc = session.agents()?.into_iter().find(Agent::is_npc).unwrap();

    session.send(Command::Dialog(DialogId(0x84)))?;
    session.send(Command::TalkTo(npc.id))?;
    session.sleep(ms(1_000))?;
    session.send(Command::Dialog(DialogId(0x84)))?;
    session.sleep(ms(3_000))?;
    assert_eq!(refusals(&sim), ["no dialog is open"; 2]);
    assert_eq!(session.factions()?.luxon, 0);

    session.send(Command::Dialog(DialogId(0x81)))?;
    session.send(Command::Dialog(DialogId(0x84)))?;
    session.sleep(ms(500))?;
    assert_eq!(session.factions()?.luxon, 100);
    wait_for_map(&session, TOWN)?;
    let answers: Vec<_> = sim
        .log()
        .into_iter()
        .filter_map(|entry| match entry.what {
            Happened::Answered { dialog, .. } => Some(dialog),
            _ => None,
        })
        .collect();
    assert_eq!(answers, [DialogId(0x81), DialogId(0x84)]);
    Ok(())
}

#[test]
fn only_the_chosen_commands_are_lost_and_the_sender_is_not_told() -> Result<()> {
    let sim = Scenario::new(town()).start();
    sim.world(|world| world.lose_next_of(2, |command| matches!(command, Command::Move(_))));
    let session = play(&sim);
    let hard = Command::SetDifficulty(Difficulty::Hard);
    session.send(walk(0.0, 500.0))?;
    session.send(hard.clone())?;
    session.send(walk(0.0, 500.0))?;
    session.sleep(ms(1_000))?;
    assert!(session.party()?.hard_mode);
    assert_eq!(session.player()?.position, at(0.0, 0.0));

    session.send(walk(0.0, 500.0))?;
    session.sleep(ms(1_000))?;
    assert!(session.player()?.position.y > 200.0);
    let move_there = walk(0.0, 500.0);
    assert_eq!(
        sim.commands(),
        [
            (ms(0), move_there.clone()),
            (ms(0), hard),
            (ms(0), move_there.clone()),
            (ms(1_000), move_there),
        ]
    );
    Ok(())
}

#[test]
fn late_values_are_those_of_a_moment_ago() -> Result<()> {
    let sim = Scenario::new(field())
        .at(ms(0), |world| world.delay(Value::Agents, ms(500)))
        .start();
    let session = play(&sim);
    let player = session.player_id()?;
    session.send(Command::ChangeTarget(player))?;
    session.send(walk(1_000.0, 0.0))?;
    session.sleep(ms(500))?;
    assert_eq!(session.player()?.position, at(0.0, 0.0));
    // Others are not late
    assert_eq!(session.target()?, Some(player));

    // As it was after 1050 ms
    session.sleep(ms(1_050))?;
    assert_near(session.player()?.position, 290.0, 0.0);
    sim.world(|world| world.delay(Value::Agents, ms(0)));
    assert_near(session.player()?.position, 435.0, 0.0);
    Ok(())
}

#[test]
fn values_can_be_unreadable_for_a_time_and_a_closed_client_ends_all() -> Result<()> {
    let sim = Scenario::new(field())
        .at(ms(1_000), |world| {
            world.unreadable(Value::Party, ms(500));
        })
        .at(ms(3_000), |world| world.close_client())
        .start();
    let session = play(&sim);
    session.sleep(ms(1_000))?;
    assert!(session.party().unwrap_err().is_passing());
    assert!(session.agents().is_ok());
    session.sleep(ms(500))?;
    assert!(session.party().is_ok());

    session.sleep(ms(1_500))?;
    assert_eq!(session.party(), Err(Error::GameClosed));
    assert_eq!(session.ping(), Err(Error::GameClosed));
    assert_eq!(session.send(Command::Resign), Err(Error::GameClosed));
    Ok(())
}

#[test]
fn agents_out_of_sight_are_not_listed() -> Result<()> {
    let sim = Scenario::new(field().foe(Foe::at(5_200.0, 0.0))).start();
    let session = play(&sim);
    assert_eq!(foes(&session), []);
    session.send(walk(500.0, 0.0))?;
    session.sleep(ms(2_000))?;
    assert_eq!(foes(&session).len(), 1);
    Ok(())
}

/// A run with a bit of everything, up to the stop button.
fn eventful_run() -> (Vec<Entry>, Duration) {
    let control = Control::new();
    let button = control.clone();
    let healer = Character::new()
        .skill(SimSkill::revive(791))
        .skill(SimSkill::heal(915, 100));
    let map = field()
        .group(4, Foe::at(1_500.0, 0.0).damage(25))
        .group(3, Foe::at(3_000.0, 0.0).flees_below(0.3))
        .obstacle(at(2_300.0, 0.0), 100.0);
    let sim = Scenario::new(town())
        .map(map)
        .player(Character::new().skill(SimSkill::damage(39, 90)))
        .hero(HeroId(24), Character::new())
        .hero(HeroId(25), healer)
        .hard_mode()
        .at(ms(20_000), |world| world.kill_player())
        .at(ms(90_000), move |_| button.stop())
        // The hero revives the player in 55 of 60 seeds, and in this one
        .seed(1)
        .start();
    let session = Session::new(&sim, control, 7, |_| {});
    let run = || -> Result<()> {
        session.send(walk(1_000.0, 0.0))?;
        wait_for_map(&session, FIELD)?;
        loop {
            let player = session.player()?;
            let mut near = foes(&session);
            near.retain(|foe| foe.is_enemy() && foe.distance_to(&player) < 1_500.0);
            if let Some(foe) = near.first() {
                session.send(Command::Attack(foe.id))?;
                session.send(skill(1, Some(foe.id)))?;
            } else {
                session.send(walk(3_500.0, 400.0 * session.random() - 200.0))?;
            }
            session.sleep_about(ms(500))?;
        }
    };
    assert_eq!(run(), Err(Error::Stopped));
    (sim.log(), session.now())
}

#[test]
fn the_same_scenario_plays_the_same_way_twice() {
    let (first, stopped) = eventful_run();
    let (second, _) = eventful_run();
    assert_eq!(first, second);

    assert!(stopped >= ms(90_000) && stopped <= ms(90_050));
    // It would prove little if nothing had happened
    for (name, which) in [
        (
            "fight",
            (|what| matches!(what, Happened::SkillUsed { .. })) as fn(&Happened) -> bool,
        ),
        ("death", |what| matches!(what, Happened::Died(_))),
        ("revival", |what| matches!(what, Happened::Revived(_))),
        ("arrival", |what| matches!(what, Happened::Arrived(_))),
    ] {
        assert!(first.iter().any(|entry| which(&entry.what)), "no {name}");
    }
}

#[test]
fn clients_can_be_opened_until_they_close() {
    let sim = Scenario::new(field()).start();
    let clients = SimClients::new()
        .with(Some("First"), sim.clone())
        .with(None, Scenario::new(town()).start());
    let characters = || -> Vec<_> {
        let list = clients.list().unwrap().into_iter();
        list.map(|client| (client.id, client.character)).collect()
    };
    let nobody = (ClientId(2), None);
    assert_eq!(
        characters(),
        [(ClientId(1), Some("First".to_owned())), nobody.clone()]
    );

    // Both are the same game
    let (one, other) = (
        clients.open(ClientId(1)).unwrap(),
        clients.open(ClientId(1)).unwrap(),
    );
    one.sleep(ms(700));
    assert_eq!(other.now(), ms(700));

    sim.world(|world| world.close_client());
    assert_eq!(characters(), [nobody]);
    assert!(matches!(clients.open(ClientId(1)), Err(Error::GameClosed)));
}

/// Goes to a point in a straight line and says where it ended.
fn go(sim: &Sim, x: f32, y: f32) -> (Position, u32) {
    let session = play(sim);
    session.send(walk(x, y)).unwrap();
    session.sleep(ms(10_000)).unwrap();
    let player = session.player().unwrap();
    (player.position, player.plane)
}

/// https://wiki.guildwars.com/wiki/Movement_controls: the game finds ways around obstacles by itself.
#[test]
fn the_player_walks_around_walls_if_there_is_a_way() {
    // The wall is from y = 200 to 400, with a gap from x = 400 to 600
    let ground = Ground::drawn(&["####", "..#.", "####"]);
    let map = Map::explorable(FIELD, at(100.0, 100.0)).ground(ground);
    let sim = Scenario::new(map).start();
    let is_blocked = || {
        let mut log = sim.log().into_iter();
        log.any(|entry| matches!(entry.what, Happened::Blocked(_)))
    };
    let (end, _) = go(&sim, 100.0, 500.0);
    assert!(end.distance_to(at(100.0, 500.0)) <= 1.0, "{end:?}");
    assert!(!is_blocked());

    // Without a gap it stops at the wall
    let closed = Ground::drawn(&["####", "....", "####"]);
    sim.world(|world| {
        world.change_ground(closed);
        world.put_player(at(100.0, 100.0));
    });
    let (stopped, _) = go(&sim, 100.0, 500.0);
    assert!(stopped.y > 190.0 && stopped.y <= 200.1, "{stopped:?}");
    assert!(is_blocked());
}

/// In the recording of Arborstone the player set out on a way of 10,400 to a point only 1,500 away. In Bukdek Byway it stood still for
/// seven seconds instead of taking one of 15,200 to a foe 2,000 away.
#[test]
fn the_player_walks_far_around_a_wall_but_not_any_way() {
    // The gap is at the far end of the wall, and the way is twice as long as that
    let goes_around = |squares: usize| {
        let wall = format!("{}#", ".".repeat(squares - 1));
        let open = "#".repeat(squares);
        let ground = Ground::drawn(&[&open, &wall, &open]);
        let map = Map::explorable(FIELD, at(100.0, 100.0)).ground(ground);
        let sim = Scenario::new(map).start();
        go(&sim, 100.0, 500.0);
        play(&sim).sleep(ms(30_000)).unwrap();
        let end = play(&sim).player().unwrap().position;
        let stays = end.distance_to(at(100.0, 200.0)) <= 10.0;
        let arrives = end.distance_to(at(100.0, 500.0)) <= 1.0;
        assert!(stays || arrives, "{end:?}");
        arrives
    };
    assert!(goes_around(26));
    assert!(!goes_around(76));
}

/// The bridge near 8200, 4300 in Arborstone: the player stood on it and was sent further along it, to a point with ground below. It
/// turned round and went down there.
#[test]
fn a_point_below_a_bridge_is_meant_if_a_bridge_lies_over_it() {
    // The bridge goes up over a street. Beside it a slope leads down to the street
    let ground = Ground::drawn(&["####", "...#", "####", "...#", "####"])
        .plane(&["....", "#...", "#...", "#...", "...."])
        .joined((0, at(100.0, 150.0)), (1, at(100.0, 250.0)))
        .joined((0, at(100.0, 850.0)), (1, at(100.0, 750.0)));
    let map = Map::explorable(FIELD, at(100.0, 100.0)).ground(ground);
    let sim = Scenario::new(map).start();
    let goes_to = |y, plane| {
        let (end, on) = go(&sim, 100.0, y);
        assert!(end.distance_to(at(100.0, y)) <= 1.0, "{end:?}");
        assert_eq!(on, plane, "{y}");
    };
    // Nothing lies below its ends
    goes_to(300.0, 1);
    goes_to(500.0, 0);
    goes_to(700.0, 1);
    goes_to(900.0, 0);
}

/// The bot Mantids goes 6,620 far to one point like this, around two corners.
#[test]
fn the_player_goes_a_long_way_around_walls_to_a_point_that_is_far_away() {
    // The gap is 700 beside the player, and the point 4,200 above it. The way that it finds is 5,400 long
    let open = "#".repeat(10);
    let wall = format!("{}####", ".".repeat(6));
    let mut rows = vec![open.as_str(); 22];
    rows.push(&wall);
    rows.push(&open);
    let map = Map::explorable(FIELD, at(500.0, 100.0)).ground(Ground::drawn(&rows));
    let sim = Scenario::new(map).start();
    let session = play(&sim);
    session.send(walk(500.0, 4_300.0)).unwrap();
    session.sleep(ms(30_000)).unwrap();
    let end = session.player().unwrap().position;
    assert!(end.distance_to(at(500.0, 4_300.0)) <= 1.0, "{end:?}");
}

/// As on Rhea's Crater at -5145, -7612: the player walked back and forth at a wall for minutes, and its heroes fought without it.
#[test]
fn the_player_stands_still_as_near_to_a_point_behind_a_wall_as_it_gets() {
    // The right wall goes from (200, 0) to (600, 400). Its point nearest to (500, 100) is (400, 200)
    let edge = |y, right| Edge {
        y,
        left: 0.0,
        right,
    };
    let ground = Ground::drawn(&[]).trapezoid(Trapezoid {
        plane: 0,
        bottom: edge(0.0, 200.0),
        top: edge(400.0, 600.0),
    });
    let map = Map::explorable(FIELD, at(100.0, 50.0)).ground(ground);
    let sim = Scenario::new(map).start();
    let session = play(&sim);
    // A bot sends it again and again until the player is there or stands still
    let go_on = |times: u32| {
        for _ in 0..times {
            session.send(walk(500.0, 100.0)).unwrap();
            session.sleep(ms(150)).unwrap();
        }
        session.player().unwrap()
    };
    let there = go_on(20);
    assert!(
        there.position.distance_to(at(400.0, 200.0)) < 5.0,
        "{:?}",
        there.position
    );
    for _ in 0..20 {
        let later = go_on(1);
        assert!(!later.is_moving());
        assert!(later.position.distance_to(there.position) < 5.0);
    }
    // It can go elsewhere, and there again
    assert_eq!(go(&sim, 100.0, 50.0).0, at(100.0, 50.0));
    assert!(go(&sim, 500.0, 100.0).0.distance_to(there.position) < 5.0);
}

#[test]
fn walls_stop_the_player_and_gaps_let_it_through() {
    // The wall is from y = 200 to 400, with a gap from x = 400 to 600
    let ground = Ground::drawn(&["####", "..#.", "####"]).hides_ways();
    let map = Map::explorable(FIELD, at(100.0, 100.0)).ground(ground);
    let sim = Scenario::new(map).start();
    let (stopped, _) = go(&sim, 100.0, 500.0);
    assert!(stopped.y > 190.0 && stopped.y <= 200.1, "{stopped:?}");
    assert!(
        sim.log()
            .iter()
            .any(|entry| matches!(entry.what, Happened::Blocked(_)))
    );
    // The outer edge is a wall too
    let (stopped, _) = go(&sim, -500.0, stopped.y);
    assert!(stopped.x < 10.0 && stopped.x >= -0.1, "{stopped:?}");

    go(&sim, 500.0, 100.0);
    assert_eq!(go(&sim, 500.0, 500.0).0, at(500.0, 500.0));
    assert_eq!(go(&sim, 100.0, 500.0).0, at(100.0, 500.0));
}

/// As on Sunqua Vale at y = -4416: the pieces between are only linked to each other in a row.
#[test]
fn several_pieces_without_height_are_crossed_in_one_step() {
    let piece = |(low, high)| {
        let edge = |y| Edge {
            y,
            left: 0.0,
            right: 500.0,
        };
        Trapezoid {
            plane: 0,
            top: edge(high),
            bottom: edge(low),
        }
    };
    let heights = [
        (0.0, 300.0),
        (300.0, 300.0),
        (300.0, 300.0),
        (300.0, 300.0),
        (300.0, 600.0),
    ];
    let with_links = |links: &[(usize, usize)]| {
        let ground = Ground::real(Walkable {
            trapezoids: heights.map(piece).to_vec(),
            links: links.to_vec(),
            exits: None,
            complete: true,
        });
        let map = Map::explorable(FIELD, at(100.0, 100.0)).ground(ground);
        go(&Scenario::new(map).start(), 200.0, 500.0).0
    };
    let end = with_links(&[(0, 1), (1, 2), (2, 3), (3, 4)]);
    assert!(end.distance_to(at(200.0, 500.0)) <= 1.0, "{end:?}");
    // Without one of the links there is a wall
    let end = with_links(&[(0, 1), (1, 2), (3, 4)]);
    assert!(end.y < 300.1, "{end:?}");
}

#[test]
fn a_bridge_joined_by_flat_slivers_is_left_anywhere_along_its_end() {
    // As the bridge at -13308, -316 on Minister Cho's Estate: the ground ends in a sliver that is a point at the top, and the
    // bridge begins with one that is a point at the bottom
    let piece = |plane, (low, low_left, low_right), (high, high_left, high_right)| Trapezoid {
        plane,
        bottom: Edge {
            y: low,
            left: low_left,
            right: low_right,
        },
        top: Edge {
            y: high,
            left: high_left,
            right: high_right,
        },
    };
    let ground = Ground::real(Walkable {
        trapezoids: vec![
            piece(0, (0.0, 0.0, 250.0), (300.0, 0.0, 250.0)),
            piece(0, (300.0, 0.0, 250.0), (300.0, 250.0, 250.0)),
            piece(1, (300.0, 0.0, 0.0), (300.0, 0.0, 250.0)),
            piece(1, (300.0, 0.0, 250.0), (600.0, 0.0, 250.0)),
        ],
        links: vec![(0, 1), (1, 2), (2, 3)],
        exits: None,
        complete: true,
    });
    for x in [2.0, 125.0, 248.0] {
        let map = Map::explorable(FIELD, at(x, 100.0)).ground(ground.clone());
        let sim = Scenario::new(map).start();
        assert_eq!(go(&sim, x, 500.0), (at(x, 500.0), 1));
        assert_eq!(go(&sim, x, 100.0), (at(x, 100.0), 0));
    }
}

#[test]
fn the_player_slides_along_a_wall_that_it_does_not_face() {
    // The right wall goes from (200, 0) to (600, 400), and above it the ground is wide
    let edge = |y, right| Edge {
        y,
        left: 0.0,
        right,
    };
    let narrow = Trapezoid {
        plane: 0,
        bottom: edge(0.0, 200.0),
        top: edge(400.0, 600.0),
    };
    let wide = Trapezoid {
        plane: 0,
        bottom: edge(400.0, 1_000.0),
        top: edge(800.0, 1_000.0),
    };
    let ground = Ground::drawn(&[]).trapezoid(narrow).trapezoid(wide);
    let map = Map::explorable(FIELD, at(100.0, 50.0)).ground(ground);
    let (end, _) = go(&Scenario::new(map).start(), 900.0, 450.0);
    assert!(end.distance_to(at(900.0, 450.0)) <= 1.0, "{end:?}");
}

#[test]
fn a_bridge_is_entered_only_through_its_portal() {
    let bridge = Ground::drawn(&["#####", "#####", "#####"])
        .plane(&["..#..", "..#..", "....."])
        .joined((0, at(500.0, 150.0)), (1, at(500.0, 250.0)))
        .hides_ways();
    let map = Map::explorable(FIELD, at(100.0, 300.0)).ground(bridge);
    let sim = Scenario::new(map).start();
    // From the side: under it, and out again
    assert_eq!(go(&sim, 500.0, 300.0), (at(500.0, 300.0), 0));
    assert_eq!(go(&sim, 900.0, 300.0), (at(900.0, 300.0), 0));
    // The street goes on under the bridge, so the way up is where nothing but the portal leads on
    let stairs = Ground::drawn(&[".....", "#####"])
        .plane(&["..#..", "....."])
        .joined((0, at(500.0, 150.0)), (1, at(500.0, 250.0)))
        .hides_ways();
    sim.world(|world| {
        world.change_ground(stairs);
        world.put_player(at(500.0, 100.0));
    });
    let (up, plane) = go(&sim, 500.0, 350.0);
    assert!(up.distance_to(at(500.0, 350.0)) <= 1.0, "{up:?}");
    assert_eq!(plane, 1);
    // Its sides are walls
    assert!(go(&sim, 900.0, 350.0).0.x < 601.0);
}

#[test]
fn the_ground_is_read_with_the_exits_and_its_mark_shows_changes() {
    let ground = Ground::drawn(&["##"]);
    let map = Map::explorable(FIELD, at(100.0, 100.0))
        .ground(ground.clone())
        .exit(at(350.0, 100.0), TOWN, at(0.0, 0.0))
        .closed_exit(at(100.0, 50.0));
    let sim = Scenario::new(map).map(town()).loading(ms(1_000)).start();
    let walkable = sim.walkable().unwrap();
    assert_eq!(
        walkable.exits,
        Some(vec![at(350.0, 100.0), at(100.0, 50.0)])
    );
    assert_eq!(walkable.trapezoids.len(), 1);
    assert!(walkable.complete);

    let mark = sim.walkable_mark().unwrap();
    assert_eq!(sim.walkable_mark().unwrap(), mark);
    sim.world(|world| world.change_ground(ground.incomplete()));
    assert_ne!(sim.walkable_mark().unwrap(), mark);
    assert!(!sim.walkable().unwrap().complete);

    sim.world(|world| world.unreadable(Value::Walkable, ms(100)));
    assert!(sim.walkable().unwrap_err().is_passing());
    sim.sleep(ms(100));
    sim.world(|world| world.change_map(TOWN));
    assert_eq!(sim.walkable_mark(), Err(Error::NotLoaded));
    sim.sleep(ms(5_000));
    // Loaded, but a map without ground
    assert!(matches!(sim.walkable(), Err(Error::Unreadable(_))));
}

#[test]
fn a_cinematic_stops_everyone_until_it_is_skipped() {
    let sim = Scenario::new(Map::explorable(FIELD, at(0.0, 0.0))).start();
    let session = play(&sim);
    session.send(walk(1_000.0, 0.0)).unwrap();
    session.sleep(ms(500)).unwrap();
    sim.world(|world| world.play_cinematic(ms(60_000)));
    let stopped_at = session.player().unwrap().position;
    // Too early
    session.send(Command::SkipCinematic).unwrap();
    session.sleep(ms(2_000)).unwrap();
    assert_eq!(session.cinematic(), Ok(true));
    assert_eq!(session.player().unwrap().position, stopped_at);
    session.send(Command::SkipCinematic).unwrap();
    session.sleep(ms(5_000)).unwrap();
    assert_eq!(session.cinematic(), Ok(false));
    assert_eq!(session.player().unwrap().position, at(1_000.0, 0.0));
}

/// Goes from foe to foe. The window shows this scenario, so it has to be possible to win it.
#[test]
fn the_demo_can_be_played_to_the_end() -> Result<()> {
    let sim = demo::scenario()
        .at(ms(3_600_000), |world| world.close_client())
        .start();
    let session = play(&sim);
    session.send(Command::SetDifficulty(Difficulty::Hard))?;
    session.send(walk(-4_268.0, 11_628.0))?;
    session.sleep(ms(3_000))?;
    session.send(walk(-5_493.0, 13_712.0))?;
    session.sleep(ms(10_000))?;
    wait_for_map(&session, demo::MOUNT_QINKAI)?;

    // The nearest foe left, as the test and not the bot knows it
    while session.vanquish()?.left > 0 {
        let player = session.player()?;
        let nearest = sim
            .world(|world| world.foes())
            .into_iter()
            .filter(Agent::is_enemy)
            .min_by(|a, b| a.distance_to(&player).total_cmp(&b.distance_to(&player)));
        let Some(foe) = nearest else {
            session.sleep(ms(100))?;
            continue;
        };
        if foe.distance_to(&player) > 1_200.0 {
            session.send(Command::Move(foe.position))?;
        } else {
            session.send(Command::CallTarget(foe.id))?;
            session.send(Command::Attack(foe.id))?;
            session.send(skill(1, Some(foe.id)))?;
        }
        session.sleep(ms(500))?;
    }
    // 29 groups of 3, and 4 bosses with 2 foes each
    assert_eq!(
        session.vanquish()?,
        Vanquish {
            killed: 99,
            left: 0
        }
    );
    Ok(())
}

/// As in the recording of Minister Cho's Estate of 2026-12-31, 14:16
#[test]
fn a_challenge_cannot_begin_right_after_the_party_has_changed() -> Result<()> {
    let outpost = Map::outpost(TOWN, at(0.0, 0.0)).challenge(TOWN);
    let area = Map::explorable(TOWN, at(500.0, 0.0));
    let sim = Scenario::new(outpost).map(area).start();
    let session = play(&sim);
    session.send(Command::SetDifficulty(Difficulty::Hard))?;
    session.sleep(ms(1_000))?;
    session.send(Command::EnterChallenge)?;
    session.sleep(ms(10_000))?;
    assert!(!session.map()?.loaded);
    session.sleep(ms(7_000))?;
    let map = session.map()?;
    assert_eq!((map.instance, map.loaded), (Instance::Outpost, true));
    assert!(!session.party()?.hard_mode);

    // Nobody has changed anything for a while
    session.send(Command::EnterChallenge)?;
    session.sleep(ms(5_000))?;
    assert_eq!(session.map()?.instance, Instance::Explorable);
    Ok(())
}

#[test]
fn a_challenge_leads_from_the_outpost_into_its_map() -> Result<()> {
    // The area has the ID of the outpost, as in Urgoz's Warren
    let outpost = Map::outpost(TOWN, at(0.0, 0.0)).challenge(TOWN);
    let area = Map::explorable(TOWN, at(500.0, 0.0));
    let sim = Scenario::new(outpost).map(area).start();
    let session = play(&sim);
    session.send(Command::EnterChallenge)?;
    session.sleep(ms(5_000))?;
    assert_eq!(session.map()?.instance, Instance::Explorable);
    assert_near(session.player()?.position, 500.0, 0.0);
    // The bot takes the portals on any other map for exits. In The Eternal Grove they stand in the gates
    assert!(session.area(TOWN)?.kind.is_mission());

    // Not from in there, and not where there is none
    session.send(Command::EnterChallenge)?;
    session.sleep(ms(100))?;
    let without = Scenario::new(town()).map(field()).start();
    play(&without).send(Command::EnterChallenge)?;
    play(&without).sleep(ms(5_000))?;
    assert_eq!(refusals(&sim), ["only possible in outposts"]);
    assert_eq!(refusals(&without), ["this outpost has no challenge"]);
    assert_eq!(play(&without).map()?.id, TOWN);
    Ok(())
}

#[test]
fn a_maintained_enchantment_stays_until_it_is_ended() -> Result<()> {
    let bond = || {
        SimSkill::new(242, Effect::Nothing)
            .recharge(ms(0))
            .maintained()
    };
    let sim = Scenario::new(field())
        .player(Character::new().skill(bond()))
        .hero(HeroId(1), Character::new())
        .start();
    let session = play(&sim);
    let hero = Member::Hero(HeroIndex::new(1).unwrap());
    let me = session.player_id()?;
    let other = session.party()?.heroes[0].agent.unwrap();
    for target in [me, other] {
        session.send(skill(1, Some(target)))?;
        session.sleep(ms(3_000))?;
    }
    session.sleep(ms(600_000))?;
    let kept = session.maintained(Member::Player)?;
    let targets: Vec<_> = kept.iter().map(|one| (one.skill, one.target)).collect();
    assert_eq!(targets, [(SkillId(242), me), (SkillId(242), other)]);
    assert_eq!(session.maintained(hero)?, []);
    assert_eq!(session.effects(hero)?.len(), 1);

    session.send(Command::DropBuff(kept[0].id))?;
    session.send(Command::DropBuff(kept[0].id))?;
    session.sleep(ms(100))?;
    assert_eq!(session.maintained(Member::Player)?, [kept[1]]);
    assert_eq!(session.effects(Member::Player)?, []);
    assert_eq!(refusals(&sim), ["nobody maintains this enchantment"]);

    // The one who has it dies
    sim.world(|world| world.kill(other));
    session.sleep(ms(300))?;
    assert_eq!(session.maintained(Member::Player)?, []);
    assert_eq!(session.effects(hero)?, []);
    Ok(())
}
