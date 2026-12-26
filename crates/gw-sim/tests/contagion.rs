//! How Disease and Miasma spread, by <https://wiki.guildwars.com/wiki/Disease> and its talk page.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

const LASTS: Duration = Duration::from_secs(10);

fn fighter(creature: &str) -> Fighter {
    let fighter = Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750));
    fighter.creature(creature)
}

/// It stands there and does nothing.
fn foe(x: f32, creature: &str) -> Foe {
    Foe::at(x, 0.0)
        .health(10_000)
        .notices(0.0)
        .reach(3_000.0)
        .fighter(fighter(creature))
}

fn skill(id: u32, does: Does, recharge: u64) -> SimSkill {
    let deed = Deed::new(does, To::Target);
    SimSkill::new(id, Effect::Nothing)
        .range(3_000.0)
        .activation(ms(0))
        .energy(0)
        .recharge(ms(recharge))
        .does(SkillKind::Spell, Aim::Foe, [deed])
}

fn disease() -> Stay {
    Stay::condition(Condition::Disease, LASTS)
}

/// Makes the first foe sick with skill 1, and cures one with skill 2.
fn start(foes: impl IntoIterator<Item = Foe>, stay: Stay) -> Sim {
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let map = foes.into_iter().fold(map, Map::foe);
    let player = Character::new().health(10_000).fighter(fighter("Human"));
    let player =
        player
            .skill(skill(1, Does::Leaves(stay), 0))
            .skill(skill(2, Does::RemoveConditions, 0));
    Scenario::new(map).player(player).start()
}

fn use_on(sim: &Sim, slot: u8, foe: usize) {
    let target = Some(sim.world(|world| world.foes()[foe].id));
    let slot = SkillSlot::new(slot).unwrap();
    sim.send(&Command::UseSkill { slot, target }).unwrap();
    sim.sleep(ms(400));
}

fn is_sick(agent: &Agent) -> bool {
    agent.effects & Agent::EFFECT_CONDITION != 0
}

fn sick(sim: &Sim) -> Vec<bool> {
    sim.world(|world| world.foes().iter().map(is_sick).collect())
}

#[test]
fn disease_goes_from_one_to_the_next_of_its_kind() {
    // 150 apart is adjacent, 300 is not, so the third one has it from the second one
    let row = [
        foe(1_000.0, "Tengu"),
        foe(1_150.0, "Tengu"),
        foe(1_300.0, "Tengu"),
        foe(1_600.0, "Tengu"),
        foe(1_000.0, "Skale"),
    ];
    let sim = start(row, disease());
    use_on(&sim, 1, 0);
    assert_eq!(sick(&sim), [true, true, true, false, false]);
    // All of it, and not again from each other
    sim.sleep(LASTS + ms(1_000));
    assert_eq!(sick(&sim), [false; 5]);
}

#[test]
fn other_conditions_do_not_spread() {
    let pair = || [foe(1_000.0, "Tengu"), foe(1_100.0, "Tengu")];
    let sim = start(pair(), Stay::condition(Condition::Poison, LASTS));
    use_on(&sim, 1, 0);
    assert_eq!(sick(&sim), [true, false]);
}

#[test]
fn who_was_cured_gets_only_a_new_disease() {
    let sim = start([foe(1_000.0, "Tengu"), foe(1_100.0, "Tengu")], disease());
    use_on(&sim, 1, 0);
    assert_eq!(sick(&sim), [true, true]);
    use_on(&sim, 2, 1);
    sim.sleep(ms(1_000));
    assert_eq!(sick(&sim), [true, false]);
    use_on(&sim, 2, 0);
    use_on(&sim, 1, 0);
    assert_eq!(sick(&sim), [true, true]);
}

#[test]
fn it_lasts_as_long_for_the_next_one_as_it_did_at_first() {
    // The second one comes by after 5 of the 10 seconds, and not because the first one calls it to a fight
    let walker = foe(2_600.0, "Tengu").patrols(290.0, [Position::new(1_100.0, 0.0)]);
    let walker = walker.passive();
    let sim = start([foe(1_000.0, "Tengu"), walker], disease());
    use_on(&sim, 1, 0);
    assert_eq!(sick(&sim), [true, false]);
    sim.sleep(ms(5_600));
    assert_eq!(sick(&sim), [true, true]);
    sim.sleep(ms(5_000));
    assert_eq!(sick(&sim), [false, true]);
}

#[test]
fn it_does_not_care_for_sides() {
    let is_player_sick = |creature: &str| {
        let sim = start([foe(100.0, creature)], disease());
        use_on(&sim, 1, 0);
        sim.world(|world| is_sick(&world.player().unwrap()))
    };
    assert!(is_player_sick("Human"));
    assert!(!is_player_sick("Tengu"));
}

#[test]
fn whoever_is_immune_does_not_get_it() {
    let immune = Stay::new(LASTS).gives(Gives::Immune(Immune::Condition(Condition::Disease)));
    let two = foe(1_100.0, "Tengu").fighter(fighter("Tengu").always(SkillId(9), immune));
    let sim = start([foe(1_000.0, "Tengu"), two], disease());
    use_on(&sim, 1, 0);
    assert_eq!(sick(&sim), [true, false]);
}

/// https://wiki.guildwars.com/wiki/Miasma: 5 pips less, which is 10 health in a second.
#[test]
fn other_things_can_spread_too() {
    let lost = |stay: Stay| {
        let sim = start([foe(1_000.0, "Tengu"), foe(1_100.0, "Tengu")], stay);
        use_on(&sim, 1, 0);
        sim.sleep(ms(3_000));
        sim.world(|world| world.foes()[1].health < 1.0)
    };
    let miasma = || Stay::new(LASTS).gives(Gives::HealthPips(-5.0));
    assert!(lost(miasma().spreads()));
    assert!(!lost(miasma()));
}
