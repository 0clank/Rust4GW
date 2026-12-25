//! Allies of a map, who fight for the party without being in it. https://wiki.guildwars.com/wiki/Ally

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

const HEALTH: u32 = 480;

fn at(x: f32) -> Position {
    Position::new(x, 0.0)
}

fn fighter(damage: u32) -> Fighter {
    Fighter::new(20)
        .weapon((damage, damage), DamageKind::Physical, ms(1_750))
        .armor(60)
}

fn guard(x: f32) -> MapAlly {
    MapAlly::new(
        Summoned::new(fighter(20), HEALTH, range::exact::TOUCH),
        at(x),
    )
}

fn foe(x: f32) -> Foe {
    Foe::at(x, 0.0).fighter(fighter(0)).health(5_000)
}

fn field() -> Map {
    Map::explorable(MapId(1), at(0.0))
}

fn start(map: Map) -> Sim {
    let player = Character::new().health(5_000).fighter(fighter(0));
    Scenario::new(map).player(player).start()
}

fn session(sim: &Sim) -> Session<'_> {
    Session::new(sim, Control::new(), 1, |_| {})
}

fn wait(sim: &Sim, seconds: u64) {
    session(sim).sleep(Duration::from_secs(seconds)).unwrap();
}

fn allies(sim: &Sim) -> Vec<Agent> {
    let those = sim.world(|world| world.fighting()).into_iter();
    let those = those.filter(|(who, ..)| *who == Who::Summoned);
    those.map(|(_, _, agent, _)| agent).collect()
}

fn walk(sim: &Sim, x: f32, seconds: u64) {
    session(sim).send(Command::Move(at(x))).unwrap();
    wait(sim, seconds);
}

fn were_hurt(sim: &Sim) -> bool {
    let mut log = sim.log().into_iter();
    log.any(|entry| matches!(entry.what, Happened::Hurt { who: Who::Foe, .. }))
}

#[test]
fn a_guard_attacks_foes_that_come_near_and_goes_back_to_its_post() {
    let sim = start(field().ally(guard(1_500.0)).foe(foe(2_300.0).health(200)));
    wait(&sim, 5);
    // The foe comes to meet it
    assert!(allies(&sim)[0].position.x > 1_800.0);
    assert!(were_hurt(&sim));
    wait(&sim, 60);
    assert!(sim.world(|world| world.foes()).is_empty());
    assert!(allies(&sim)[0].position.distance_to(at(1_500.0)) <= 100.0);
}

#[test]
fn a_guard_lets_foes_far_from_its_post_alone() {
    let sim = start(field().ally(guard(1_500.0)).foe(foe(4_500.0)));
    wait(&sim, 20);
    assert!(!were_hurt(&sim));
    assert_eq!(allies(&sim)[0].position, at(1_500.0));
}

#[test]
fn a_guard_does_not_follow_the_party() {
    let sim = start(field().ally(guard(0.0)));
    walk(&sim, 3_000.0, 15);
    assert_eq!(allies(&sim)[0].position, at(0.0));
}

/// In the recording of Wajjun Bazaar gangs killed 16 peasants, who did nothing.
#[test]
fn foes_attack_people_who_do_not_fight() {
    let gang = foe(1_800.0).fighter(fighter(20));
    let sim = start(field().ally(guard(1_500.0).does_not_fight()).foe(gang));
    wait(&sim, 20);
    assert!(!were_hurt(&sim));
    assert!(allies(&sim).iter().all(|it| it.health < 1.0));
}

/// It would go on from one to the next, where nobody can see it.
#[test]
fn foes_stop_fighting_others_when_the_party_leaves() {
    let gang = foe(4_700.0).fighter(fighter(1));
    let sim = start(field().ally(guard(4_500.0).does_not_fight()).foe(gang));
    let health = || allies(&sim)[0].health;
    wait(&sim, 20);
    let before = health();
    assert!(before < 1.0);
    walk(&sim, -1_500.0, 15);
    let left = health();
    wait(&sim, 20);
    assert!(health() >= left);
}

/// In the game nothing is there that far from the player.
#[test]
fn nobody_fights_where_the_party_cannot_see_it() {
    let sim = start(field().ally(guard(8_000.0)).foe(foe(8_300.0)));
    wait(&sim, 20);
    assert!(!were_hurt(&sim));
}

#[test]
fn one_that_goes_along_keeps_some_distance_and_fights_with_the_party() {
    let map = field().ally(guard(300.0).goes_along()).foe(foe(5_000.0));
    let sim = start(map);
    walk(&sim, 800.0, 5);
    // Close enough to stay where it is
    assert_eq!(allies(&sim)[0].position, at(300.0));
    walk(&sim, 4_200.0, 25);
    assert!(were_hurt(&sim));
}

#[test]
fn the_mission_fails_when_one_dies_who_has_to_live() {
    let sim = start(field().ally(guard(300.0)).ally(guard(600.0).must_live()));
    let [other, togo] = [0, 1].map(|it| allies(&sim)[it].id);
    sim.world(|world| world.kill(other));
    wait(&sim, 2);
    let is_defeated = |sim: &Sim| {
        sim.log()
            .into_iter()
            .any(|it| matches!(it.what, Happened::Defeated))
    };
    assert!(!is_defeated(&sim));
    sim.world(|world| world.kill(togo));
    wait(&sim, 2);
    assert!(is_defeated(&sim));
}

/// Only one of a stone keeps the player from using another. https://wiki.guildwars.com/wiki/Summoning_stone
#[test]
fn one_of_the_map_does_not_stand_in_the_way_of_a_stone() {
    let stone = ModelId(30961);
    let long = Duration::from_secs(1_800);
    let called = Summoned::new(fighter(20), HEALTH, 100.0);
    let summons = Summons::new(long, (SkillId(2886), long)).one_of([called]);
    let sim = Scenario::new(field().ally(guard(300.0)))
        .carries(Stuff::new(stone).summons(summons))
        .start();
    let bag = session(&sim).bag(BagIndex::new(1).unwrap()).unwrap();
    let item = bag.unwrap().items[0].1.id;
    session(&sim).send(Command::UseItem(item)).unwrap();
    wait(&sim, 1);
    assert_eq!(allies(&sim).len(), 2);
}

#[test]
fn a_guard_on_patrol_walks_back_and_forth() {
    let map = field().ally(guard(0.0).patrols(80.0, [at(1_600.0), at(0.0)]));
    let sim = start(map);
    let position = |sim: &Sim| allies(sim)[0].position.x;
    wait(&sim, 10);
    // 80 a second
    assert!((position(&sim) - 800.0).abs() < 40.0);
    wait(&sim, 15);
    assert!((position(&sim) - 1_200.0).abs() < 60.0);
}

#[test]
fn a_guard_goes_on_with_its_patrol_after_a_fight() {
    let map = field().ally(guard(0.0).patrols(80.0, [at(1_600.0), at(0.0)]));
    let sim = start(map.foe(foe(1_900.0).health(100)));
    wait(&sim, 30);
    let mut foes = sim.world(|world| world.foes()).into_iter();
    assert!(foes.all(|foe| foe.is_dead()));
    let before = allies(&sim)[0].position.x;
    wait(&sim, 5);
    let way = (allies(&sim)[0].position.x - before).abs();
    assert!((300.0..=420.0).contains(&way), "{way}");
}
