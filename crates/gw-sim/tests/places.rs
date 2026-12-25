//! What the ground of a map does to those who are on it. The numbers are those of the wiki and of recordings.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

const EFFECT: SkillId = SkillId(493);
const START: Position = Position { x: 0.0, y: 0.0 };

fn at(x: f32) -> Position {
    Position::new(x, 0.0)
}

fn effect(stay: Stay) -> GroundEffect {
    GroundEffect::new(EFFECT, GroundFor::All).leaves(stay)
}

fn unarmed() -> Fighter {
    Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750))
}

fn player() -> Character {
    Character::new().health(500).energy(100).fighter(unarmed())
}

fn field(effect: GroundEffect) -> Map {
    Map::explorable(MapId(1), START).ground_effect(effect)
}

fn wait(sim: &Sim, milliseconds: u64) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.sleep(ms(milliseconds)).unwrap();
}

fn walk(sim: &Sim, to: Position) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.send(Command::Move(to)).unwrap();
}

fn place(sim: &Sim) -> Position {
    sim.world(|world| world.player().unwrap().position)
}

fn health(sim: &Sim) -> f32 {
    sim.world(|world| {
        let player = world.player().unwrap();
        player.health * player.max_health as f32
    })
}

/// Icy Ground: looked at each 2 s, and only on those who stand.
fn ice() -> GroundEffect {
    let stay = Stay::new(ms(5_000)).gives(Gives::MovesAt(25));
    effect(stay)
        .every(ms(2_000))
        .only_standing()
        .circle(START, 5_000.0)
}

/// 72 of 288 in recordings, also with Fall Back!
#[test]
fn nothing_makes_faster_on_ice() {
    let faster = Stay::new(ms(60_000)).gives(Gives::FasterMove(33));
    let faster = GroundEffect::new(SkillId(2), GroundFor::All).leaves(faster);
    let map = field(ice()).ground_effect(faster.circle(START, 5_000.0));
    let sim = Scenario::new(map).player(player()).start();
    wait(&sim, 2_500);
    let from = place(&sim);
    walk(&sim, at(4_000.0));
    wait(&sim, 4_000);
    let way = place(&sim).distance_to(from);
    assert!((way - 4.0 * 72.0).abs() < 15.0, "{way}");
}

#[test]
fn ice_makes_those_slower_who_stand_on_it() {
    let way = |stands: u64| {
        let sim = Scenario::new(field(ice())).player(player()).start();
        wait(&sim, stands);
        let from = place(&sim);
        walk(&sim, at(4_000.0));
        wait(&sim, 2_000);
        place(&sim).distance_to(from)
    };
    let (at_once, after_standing) = (way(100), way(3_000));
    assert!(after_standing > 0.0);
    assert!(after_standing < at_once / 3.0, "{after_standing} {at_once}");
}

/// Miasma: 5 arrows, so 10 points in a second, and for 15 s after leaving it.
#[test]
fn gas_takes_health_also_for_a_time_after_leaving_it() {
    let gas = effect(Stay::new(ms(15_000)).gives(Gives::HealthPips(-5.0))).circle(START, 150.0);
    let sim = Scenario::new(field(gas)).player(player()).start();
    wait(&sim, 1_000);
    walk(&sim, at(2_000.0));
    wait(&sim, 8_000);
    let inside = health(&sim);
    wait(&sim, 1_000);
    assert!(health(&sim) < inside);
    wait(&sim, 10_000);
    let later = health(&sim);
    wait(&sim, 3_000);
    assert!(health(&sim) >= later);
}

#[test]
fn what_ends_outside_is_gone_at_once() {
    let water = effect(Stay::new(ms(60_000)).gives(Gives::HealthPips(-5.0)))
        .ends_outside()
        .circle(START, 150.0);
    let sim = Scenario::new(field(water)).player(player()).start();
    wait(&sim, 1_000);
    let before = health(&sim);
    assert!(before < 500.0);
    walk(&sim, at(1_000.0));
    wait(&sim, 1_500);
    let outside = health(&sim);
    wait(&sim, 1_000);
    assert!(health(&sim) >= outside);
}

/// Two lakes of the same height with a hill between them: only the one with the point in it counts.
#[test]
fn a_lake_is_what_can_be_reached_without_leaving_its_heights() {
    let heights = [-20.0, -20.0, -20.0, 300.0, -20.0, -20.0, -20.0];
    let terrain = Terrain {
        west: -200.0,
        north: 200.0,
        apart: 200.0,
        columns: heights.len(),
        heights: heights.repeat(3),
    };
    let lost = |stands: f32, lake: Option<Position>| {
        let water = effect(Stay::new(ms(1_000)).gives(Gives::HealthPips(-5.0))).heights(
            lake,
            f32::NEG_INFINITY,
            20.0,
        );
        let ground = Ground::drawn(&["#######"]).terrain(terrain.clone());
        // In both orders, because the lakes can only be found with the ground
        let map = Map::explorable(MapId(1), Position::new(stands, 100.0));
        let map = map.ground_effect(water).ground(ground);
        let sim = Scenario::new(map).player(player()).start();
        wait(&sim, 3_000);
        500.0 - health(&sim)
    };
    let west = Some(Position::new(0.0, 100.0));
    assert!(lost(50.0, west) > 0.0);
    assert_eq!(lost(850.0, west), 0.0);
    assert_eq!(lost(400.0, west), 0.0);
    assert!(lost(850.0, None) > 0.0);
}

/// Haiju Lagoon Water: 25 health for each skill.
#[test]
fn water_can_heal_whoever_uses_a_skill() {
    let healed = |has_water: bool| {
        let heals = Deed::new(Does::Heal(25), To::Holder);
        let water = effect(Stay::new(ms(1_000)).on(When::UsesSkill, heals)).ends_outside();
        let radius = if has_water { 500.0 } else { 0.0 };
        let water = water.circle(at(0.0), radius);
        let hurts = Deed::new(Does::LoseHealth(100), To::Own);
        let skill = SimSkill::new(1, Effect::Nothing)
            .activation(ms(250))
            .recharge(ms(0));
        let skill = skill.energy(0).does(SkillKind::Other, Aim::Own, [hurts]);
        let map = field(water).foe(Foe::at(4_000.0, 0.0).notices(0.0));
        let sim = Scenario::new(map).player(player().skill(skill)).start();
        if !has_water {
            sim.world(|world| world.put_player(at(10.0)));
        }
        wait(&sim, 500);
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let slot = SkillSlot::new(1).unwrap();
        // The first one finds nothing to heal
        for _ in 0..2 {
            session
                .send(Command::UseSkill { slot, target: None })
                .unwrap();
            wait(&sim, 2_000);
        }
        health(&sim)
    };
    assert_eq!(healed(true) - healed(false), 25.0);
}

/// Sulfurous Haze: it comes each 2 s, and who still has it then dies.
#[test]
fn haze_kills_at_the_second_time() {
    let haze = effect(Stay::new(ms(3_000)))
        .every(ms(2_000))
        .ends_outside()
        .deadly()
        .circle(START, 300.0);
    let is_dead = |walks: bool| {
        let sim = Scenario::new(field(haze.clone())).player(player()).start();
        wait(&sim, 300);
        if walks {
            walk(&sim, at(2_000.0));
        }
        wait(&sim, 5_000);
        sim.world(|world| world.player().unwrap().is_dead())
    };
    assert!(is_dead(false));
    assert!(!is_dead(true));
}

/// Lava: burning and crippled, for 3 s after the last time.
#[test]
fn lava_burns_for_a_while_after_leaving_it() {
    let lava = effect(Stay::condition(Condition::Burning, Duration::from_secs(3)));
    let sim = Scenario::new(field(lava.circle(START, 150.0)))
        .player(player())
        .start();
    wait(&sim, 2_000);
    let burning = health(&sim);
    // 7 arrows
    assert!(burning < 485.0, "{burning}");
    walk(&sim, at(3_000.0));
    wait(&sim, 5_000);
    let later = health(&sim);
    assert!(later < burning);
    wait(&sim, 1_000);
    assert!(health(&sim) >= later);
}

/// Miasma was not seen on foes.
#[test]
fn some_ground_does_nothing_to_foes() {
    let lost = |is_for: GroundFor| {
        let stay = Stay::new(ms(5_000)).gives(Gives::HealthPips(-5.0));
        let gas = GroundEffect::new(EFFECT, is_for).leaves(stay);
        let foe = Foe::at(3_000.0, 0.0).health(1_000).notices(0.0);
        let map = field(gas.circle(at(3_000.0), 300.0)).foe(foe.fighter(unarmed()));
        let sim = Scenario::new(map).player(player()).start();
        wait(&sim, 4_000);
        1.0 - sim.world(|world| world.foes()[0].health)
    };
    assert!(lost(GroundFor::All) > 0.0);
    assert_eq!(lost(GroundFor::Party), 0.0);
}
