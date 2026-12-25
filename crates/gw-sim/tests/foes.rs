//! What foes do besides fighting the party: whom they fight, when they begin, and what they run from.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::{Agent, Game, MapId, Position};
use gw_sim::fight::*;
use gw_sim::{Character, Effect, Foe, Map, Scenario, Sim, SimSkill, ms};

/// Does 40 to the armor of others here, every 1.75 s.
fn foe(x: f32) -> Foe {
    let fighter = Fighter::new(20).weapon((40, 40), DamageKind::Physical, ms(1_750));
    Foe::at(x, 0.0).health(1_000).fighter(fighter.armor(60))
}

/// The player stands at 0, and does nothing by itself.
fn start(player: Character, foes: impl IntoIterator<Item = Foe>) -> Sim {
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let map = foes.into_iter().fold(map, Map::foe);
    let player = player.health(100_000).energy(1_000);
    let player = player.fighter(Fighter::new(20).armor(60));
    Scenario::new(map).player(player).hard_mode().start()
}

fn wait(sim: &Sim, milliseconds: u64) {
    sim.sleep(Duration::from_millis(milliseconds));
}

fn foes(sim: &Sim) -> Vec<Agent> {
    sim.world(|world| world.foes())
}

fn health(sim: &Sim) -> Vec<f32> {
    foes(sim).iter().map(|foe| foe.health).collect()
}

fn players_health(sim: &Sim) -> f32 {
    sim.world(|world| world.player().unwrap().health)
}

const FAR: f32 = 6_000.0;

#[test]
fn foes_of_rival_camps_fight_each_other_far_from_the_party() {
    let sim = start(
        Character::new(),
        [foe(FAR).camp(2, [3]), foe(FAR + 900.0).camp(3, [])],
    );
    wait(&sim, 15_000);
    assert!(
        health(&sim).iter().all(|it| *it < 1.0),
        "{:?}",
        health(&sim)
    );
    assert_eq!(players_health(&sim), 1.0);
}

#[test]
fn foes_of_other_camps_leave_each_other_alone_and_fight_the_party_together() {
    let sim = start(
        Character::new(),
        [
            foe(800.0).camp(2, [4]).in_group(1),
            foe(1_600.0).camp(3, []).in_group(1),
            foe(900.0),
        ],
    );
    wait(&sim, 15_000);
    assert_eq!(health(&sim), [1.0, 1.0, 1.0]);
    let player = Position::new(0.0, 0.0);
    let near = |foe: &Agent| foe.position.distance_to(player) < 300.0;
    assert!(foes(&sim).iter().all(near));
}

/// The spirit of a foe is of the same camp.
#[test]
fn spirits_of_a_foe_attack_its_rivals() {
    let pain = Spirit::new(20, ms(60_000)).attacks(Does::Damage(100, None));
    let deed = Deed::new(Does::Summon(pain), To::Own);
    let ritual = SimSkill::new(1, Effect::Nothing)
        .activation(ms(500))
        .recharge(ms(60_000))
        .does(SkillKind::Ritual, Aim::Own, [deed]);
    let unarmed = Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750));
    let unarmed = unarmed.energy(40);
    let caller = Foe::at(FAR, 0.0).health(1_000).fighter(unarmed.clone());
    let other = Foe::at(FAR + 900.0, 0.0).health(1_000).fighter(unarmed);
    let sim = start(
        Character::new(),
        [caller.camp(2, [3]).skill(ritual), other.camp(3, [2])],
    );
    wait(&sim, 20_000);
    assert_eq!(health(&sim)[0], 1.0);
    assert!(health(&sim)[1] < 1.0);
}

/// Its own range goes for both, but the party is too far for this one.
#[test]
fn a_foe_that_fights_rivals_does_not_go_for_a_party_it_has_not_noticed() {
    let weak = foe(2_400.0).camp(3, []).health(100);
    let sim = start(Character::new(), [foe(2_000.0).camp(2, [3]), weak]);
    wait(&sim, 30_000);
    assert!(foes(&sim)[1].is_dead());
    assert_eq!(players_health(&sim), 1.0);
}

fn hex() -> SimSkill {
    let stay = Stay::new(ms(5_000)).gives(Gives::HealthPips(0.0));
    let deed = Deed::new(Does::Leaves(stay), To::Target);
    SimSkill::new(1, Effect::Nothing)
        .range(1_000.0)
        .activation(ms(500))
        .does(SkillKind::Hex, Aim::Foe, [deed])
}

/// https://wiki.guildwars.com/wiki/Passive_foe
#[test]
fn a_passive_foe_fights_only_after_somebody_used_a_skill_on_it() {
    let sim = start(
        Character::new().skill(hex()),
        [foe(300.0).passive(), foe(400.0).passive()],
    );
    wait(&sim, 10_000);
    assert_eq!(players_health(&sim), 1.0);
    let id = foes(&sim)[0].id;
    let use_it = gw_core::Command::UseSkill {
        slot: gw_core::SkillSlot::new(1).unwrap(),
        target: Some(id),
    };
    sim.send(&use_it).unwrap();
    wait(&sim, 5_000);
    assert!(players_health(&sim) < 1.0);
    let awake = sim.world(|world| world.fighting());
    let awake = awake.iter().filter(|(_, is_awake, ..)| *is_awake).count();
    assert_eq!(awake, 1);
}
