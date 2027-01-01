//! Foes that hide until the party is near, and foes that come after others are dead.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::{Game, Instance, MapId, Position};
use gw_sim::fight::*;
use gw_sim::*;

fn foe(x: f32) -> Foe {
    let fighter = Fighter::new(20).energy(40);
    Foe::at(x, 0.0).in_group(1).reach(1_200.0).fighter(fighter)
}

fn start(foes: impl IntoIterator<Item = Foe>) -> Sim {
    start_with(foes, 1)
}

fn start_with(foes: impl IntoIterator<Item = Foe>, seed: u64) -> Sim {
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let map = foes.into_iter().fold(map, Map::foe);
    let player = Character::new().health(100_000).fighter(Fighter::new(20));
    let sim = Scenario::new(map).player(player).hard_mode();
    let sim = sim.seed(seed).start();
    assert_eq!(sim.map().unwrap().instance, Instance::Explorable);
    sim
}

fn ms(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

fn wait(sim: &Sim, milliseconds: u64) {
    sim.sleep(Duration::from_millis(milliseconds));
}

fn left(sim: &Sim) -> u32 {
    sim.vanquish().unwrap().left
}

/// The last one is 1,900 from the player, and comes out with the others.
#[test]
fn hidden_foes_come_out_one_after_the_other_when_the_party_is_near_and_count_only_then() {
    let near = (0..5).map(|_| foe(1_500.0).hides());
    let sim = start(near.chain([foe(2_400.0).hides()]));
    wait(&sim, 4_000);
    assert!(sim.world(|world| world.foes().is_empty()));
    assert_eq!((left(&sim), sim.world(|world| world.hidden_foes())), (0, 6));
    sim.world(|world| world.put_player(Position::new(500.0, 0.0)));
    let mut counts = Vec::new();
    for _ in 0..30 {
        wait(&sim, 100);
        let (there, hidden) = (left(&sim), sim.world(|world| world.hidden_foes()));
        assert_eq!(there + hidden as u32, 6);
        counts.push(there);
    }
    counts.dedup();
    assert_eq!(counts.last(), Some(&6));
    assert!(counts.len() > 3, "{counts:?}");
}

/// How long after it came out each of 40 foes does its first deed, with a skill only for itself or with none. The player does nothing.
fn first_deeds(creature: &str, has_skill: bool) -> Vec<Duration> {
    let first_deed = |seed| {
        let fighter = Fighter::new(20).energy(40).creature(creature);
        let foe = Foe::at(300.0, 0.0).reach(1_200.0).fighter(fighter);
        let lasts = Deed::new(Does::Leaves(Stay::new(ms(60_000))), To::Own);
        let stance = SimSkill::new(1, Effect::Nothing).recharge(ms(60_000));
        let stance = stance.does(SkillKind::Stance, Aim::Own, [lasts]);
        let foe = if has_skill { foe.skill(stance) } else { foe };
        let sim = start_with([foe.hides()], seed);
        while left(&sim) == 0 {
            wait(&sim, 10);
        }
        let came = sim.world(|world| world.now());
        wait(&sim, 10_000);
        let log = sim.log();
        let first = log.iter().find(|it| match it.what {
            Happened::SkillBegun { .. } => has_skill,
            Happened::Attacks { .. } => !has_skill,
            _ => false,
        });
        first.map_or(Duration::MAX, |it| it.at - came)
    };
    (0..40).map(first_deed).collect()
}

fn how_many(times: &[Duration], from: u64, to: u64) -> usize {
    let those = times.iter().filter(|it| (ms(from)..ms(to)).contains(it));
    those.count()
}

/// Of 123 recorded foes that are no demons and have a skill for themselves or an ally 104 began with it, 3 to 3.5 s after they were seen.
/// The first deed on the party came later, after 5 s in the middle.
#[test]
fn who_comes_out_thinks_of_itself_before_it_turns_to_the_party() {
    let own = first_deeds("Human", true);
    assert!(how_many(&own, 3_500, 3_700) > 25, "{own:?}");
    let others = first_deeds("Human", false);
    assert_eq!(how_many(&others, 3_600, 6_600), 40, "{others:?}");
    assert!(how_many(&others, 4_500, 6_600) > 18, "{others:?}");
}

/// Of 98 recorded Oni 59% began with a skill for themselves, and 20% did something to the party within 2.5 s after they were seen.
#[test]
fn demons_come_out_sooner_and_some_turn_to_the_party_at_once() {
    let own = first_deeds("Demon", true);
    assert!((15..=36).contains(&how_many(&own, 2_500, 2_700)), "{own:?}");
    let others = first_deeds("Demon", false);
    assert_eq!(how_many(&others, 2_500, 4_800), 40, "{others:?}");
    assert!(
        (5..=22).contains(&how_many(&others, 2_500, 2_700)),
        "{others:?}"
    );
}

/// Recorded in Ice Cliff Chasms: 9 of 10 Mountain Aloes began their first skill 2 to 2.5 s after they were seen, mostly on the party.
#[test]
fn plants_turn_to_the_party_as_soon_as_they_have_come_out() {
    let own = first_deeds("Plant", true);
    assert_eq!(how_many(&own, 2_000, 2_600), 40, "{own:?}");
    let others = first_deeds("Plant", false);
    assert_eq!(how_many(&others, 2_000, 2_600), 40, "{others:?}");
}

/// Saoshang Trail: mantids hide around one that everybody sees.
#[test]
fn hidden_foes_come_out_when_the_party_is_near_one_of_their_group() {
    let sim = start([foe(1_000.0), foe(1_800.0).hides()]);
    wait(&sim, 3_000);
    assert_eq!(left(&sim), 2);
}

#[test]
fn a_wave_comes_when_all_before_it_are_dead() {
    let far = |x: f32| foe(x).notices(0.0);
    let sim = start([
        far(3_000.0),
        far(3_100.0),
        far(3_000.0).wave(1),
        far(3_000.0).wave(2),
    ]);
    let kill = |place: usize| {
        sim.world(|world| {
            let foes = world.foes();
            let alive = foes.iter().filter(|foe| !foe.is_dead());
            let id = alive.map(|foe| foe.id).nth(place).unwrap();
            world.kill(id);
        });
        wait(&sim, 3_000);
        (left(&sim), sim.world(|world| world.hidden_foes()))
    };
    // One of the first two still lives
    assert_eq!(kill(0), (1, 2));
    assert_eq!(kill(0), (1, 1));
    assert_eq!(kill(0), (1, 0));
    assert_eq!(kill(0), (0, 0));
}

/// A wave comes after the death of those before it, not because they are not there yet.
#[test]
fn a_foe_from_afar_comes_when_the_party_is_near_the_place_it_comes_for() {
    let place = Position::new(3_000.0, 0.0);
    let sim = start([foe(6_000.0).hides_until_near(place).patrols(300.0, [place])]);
    let there = || sim.world(|world| world.foes().first().map(|it| it.position.x));
    // Not when somebody is where it will stand
    sim.world(|world| world.put_player(Position::new(6_000.0, 0.0)));
    wait(&sim, 4_000);
    assert_eq!((left(&sim), there()), (0, None));
    sim.world(|world| world.put_player(Position::new(2_100.0, 0.0)));
    wait(&sim, 2_900);
    assert_eq!(left(&sim), 1);
    // It did not have to come out of the ground first
    wait(&sim, 2_000);
    assert!(there().unwrap() < 5_500.0, "{:?}", there());
}

#[test]
fn a_wave_waits_for_hidden_foes_too() {
    let sim = start([foe(3_000.0).hides(), foe(3_000.0).wave(1)]);
    wait(&sim, 5_000);
    assert_eq!((left(&sim), sim.world(|world| world.hidden_foes())), (0, 2));
}
