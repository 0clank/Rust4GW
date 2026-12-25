//! Foes that hide until the party is near, and foes that come after others are dead.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::{Game, Instance, MapId, Position};
use gw_sim::fight::Fighter;
use gw_sim::{Character, Foe, Map, Scenario, Sim};

fn foe(x: f32) -> Foe {
    let fighter = Fighter::new(20).energy(40);
    Foe::at(x, 0.0).in_group(1).reach(1_200.0).fighter(fighter)
}

fn start(foes: impl IntoIterator<Item = Foe>) -> Sim {
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let map = foes.into_iter().fold(map, Map::foe);
    let player = Character::new().health(100_000).fighter(Fighter::new(20));
    let sim = Scenario::new(map).player(player).hard_mode().start();
    assert_eq!(sim.map().unwrap().instance, Instance::Explorable);
    sim
}

fn wait(sim: &Sim, milliseconds: u64) {
    sim.sleep(Duration::from_millis(milliseconds));
}

fn left(sim: &Sim) -> u32 {
    sim.vanquish().unwrap().left
}

fn health(sim: &Sim) -> f32 {
    sim.world(|world| world.player().unwrap().health)
}

/// The second one is 1,900 from the player, and comes out with the first.
#[test]
fn hidden_foes_come_out_together_when_the_party_is_near_and_count_only_then() {
    let sim = start([foe(1_500.0).hides(), foe(2_400.0).hides()]);
    wait(&sim, 1_000);
    assert!(sim.world(|world| world.foes().is_empty()));
    assert_eq!((left(&sim), sim.world(|world| world.hidden_foes())), (0, 2));
    sim.world(|world| world.put_player(Position::new(500.0, 0.0)));
    wait(&sim, 200);
    assert_eq!((left(&sim), sim.world(|world| world.hidden_foes())), (2, 0));
    // Still coming out
    wait(&sim, 3_000);
    assert_eq!(health(&sim), 1.0);
    wait(&sim, 4_000);
    assert!(health(&sim) < 1.0);
}

/// Saoshang Trail: mantids hide around one that everybody sees.
#[test]
fn hidden_foes_come_out_when_the_party_is_near_one_of_their_group() {
    let sim = start([foe(1_000.0), foe(1_800.0).hides()]);
    wait(&sim, 200);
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
fn a_wave_waits_for_hidden_foes_too() {
    let sim = start([foe(3_000.0).hides(), foe(3_000.0).wave(1)]);
    wait(&sim, 5_000);
    assert_eq!((left(&sim), sim.world(|world| world.hidden_foes())), (0, 2));
}
