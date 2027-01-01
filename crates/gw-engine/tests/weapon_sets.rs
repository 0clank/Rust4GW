//! When the player takes another weapon set. The uses are those of https://wiki.guildwars.com/wiki/Weapon_swap

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

mod common;

use std::collections::HashMap;
use std::sync::Arc;

use common::*;
use gw_core::*;
use gw_engine::tactics::{RuleBook, SkillRule, Swap, Use};
use gw_engine::*;
use gw_sim::*;
use serde_json::{Value, json};

const CRIPPLED: SkillId = SkillId(481);

fn id(name: &str) -> SkillId {
    gw_data::skills::by_name(name).next().unwrap()
}

fn swap(set: u8, uses: &[Use], skills: &[&str]) -> Swap {
    Swap {
        set: WeaponSet::new(set).unwrap(),
        uses: uses.iter().copied().collect(),
        skills: skills.iter().map(|name| id(name)).collect(),
    }
}

/// Flare is a spell, Aura of Restoration an enchantment, and Jagged Strike an attack.
fn options(swaps: Vec<Swap>, seconds: u64) -> FightOptions {
    let rules = json!({
        "Flare": {"type": "spell", "priority": 50},
        "Aura of Restoration": {"type": "enchantment", "priority": 70},
        "Jagged Strike": {"type": "lead", "priority": 40},
    });
    let rules = rules.as_object().unwrap().clone().into_iter();
    let rules = rules.map(|(name, rule): (String, Value)| {
        let rule: SkillRule = serde_json::from_value(rule).unwrap();
        (id(&name), rule)
    });
    let book = RuleBook::new(HashMap::new(), rules.collect(), Vec::new());
    FightOptions {
        rules: Some(Arc::new(book.with_swaps(swaps))),
        timeout: ms(seconds * 1_000),
        ..FightOptions::default()
    }
}

fn skill(name: &str, energy: u32, seconds: u64) -> SimSkill {
    let skill = SimSkill::damage(id(name).0, 1);
    skill.energy(energy).recharge(ms(seconds * 1_000))
}

fn start(player: Character, others: impl IntoIterator<Item = Character>, foe: Foe) -> Sim {
    let player = others.into_iter().fold(player, Character::weapon_set);
    scenario(field().foe(foe)).player(player).start()
}

/// Lives long enough to see what the player does.
fn dummy(x: f32) -> Foe {
    Foe::at(x, 0.0).health(100_000).damage(0)
}

fn fight(sim: &Sim, swaps: Vec<Swap>, seconds: u64) {
    let ended = kill_foes(&session(sim), &options(swaps, seconds), None);
    assert_eq!(ended, Ok(Ended::TimeLimit));
}

/// The skills that the player has used, each with the set that was in its hands.
fn used(sim: &Sim) -> Vec<(SkillId, u8)> {
    let (me, mut worn) = (player(sim).id, 1);
    let log = sim.log().into_iter();
    log.filter_map(|entry| match entry.what {
        Happened::TookWeaponSet(set) => {
            worn = set.number();
            None
        }
        Happened::SkillUsed { by, skill, .. } if by == me => Some((skill, worn)),
        _ => None,
    })
    .collect()
}

fn worn(sim: &Sim) -> u8 {
    sim.weapon_set().unwrap().unwrap().number()
}

fn is_swap(command: &Command) -> bool {
    matches!(command, Command::ChangeWeaponSet(_))
}

#[test]
fn each_skill_gets_the_set_that_is_for_it() {
    let player = || {
        let player = Character::new().energy(1_000);
        let player = player.skill(skill("Flare", 5, 3));
        let aura = SimSkill::new(id("Aura of Restoration").0, Effect::Nothing);
        let player = player.skill(aura.energy(5).recharge(ms(60_000)));
        player.skill(skill("Jagged Strike", 5, 2))
    };
    let swaps = vec![
        swap(2, &[Use::Spells], &[]),
        swap(3, &[Use::Enchantments], &[]),
    ];
    let sim = start(player(), [player(), player()], dummy(100.0));
    fight(&sim, swaps, 20);
    let used = used(&sim);
    for (name, set) in [
        ("Flare", 2),
        ("Aura of Restoration", 3),
        ("Jagged Strike", 1),
    ] {
        let sets: Vec<_> = used.iter().filter(|it| it.0 == id(name)).collect();
        assert!(!sets.is_empty(), "{name}: {used:?}");
        assert!(sets.iter().all(|it| it.1 == set), "{name}: {used:?}");
    }
    assert_eq!(worn(&sim), 1, "the first one is back after the fight");
}

#[test]
fn a_skill_with_a_set_of_its_own_comes_before_what_is_for_all_spells() {
    let player = || Character::new().skill(skill("Flare", 0, 3));
    let swaps = vec![swap(2, &[Use::Spells], &[]), swap(4, &[], &["Flare"])];
    let sim = start(player(), [player(), player(), player()], dummy(300.0));
    fight(&sim, swaps, 10);
    let used = used(&sim);
    assert!(
        !used.is_empty() && used.iter().all(|it| it.1 == 4),
        "{used:?}"
    );
}

/// With 30 of 30 energy, a spell for 20 can be used once, and then not again before 7 s. The other set has 30 more.
#[test]
fn a_set_with_more_energy_is_only_for_when_there_is_none() {
    let with = |energy| Character::new().energy(energy).skill(skill("Flare", 20, 1));
    let flares = |swaps: Vec<Swap>| {
        let sim = start(with(30), [with(60)], dummy(300.0));
        fight(&sim, swaps, 6);
        used(&sim).into_iter().map(|it| it.1).collect::<Vec<_>>()
    };
    assert_eq!(flares(vec![]), [1]);
    let with_reserve = flares(vec![swap(2, &[Use::LowEnergy], &[])]);
    assert_eq!(with_reserve[..2], [1, 2], "{with_reserve:?}");
}

/// A staff pays for it, but only the first set has the weapon for it.
#[test]
fn a_set_with_more_energy_is_not_for_attack_skills() {
    let with = |energy| {
        let strike = skill("Jagged Strike", 20, 1);
        Character::new().energy(energy).skill(strike)
    };
    let sim = start(with(30), [with(60)], dummy(100.0));
    fight(&sim, vec![swap(2, &[Use::LowEnergy], &[])], 20);
    // 4 energy come in 3 s: 10 are left at first, and 20 are there again after 7.5 s
    let used = used(&sim);
    assert!(
        used.len() >= 2 && used.iter().all(|it| it.1 == 1),
        "{used:?}"
    );
}

/// Such as a zealous one: it has no more energy, but may bring some.
#[test]
fn a_set_without_more_energy_stays_until_the_skill_can_be_paid() {
    let with = || Character::new().energy(30).skill(skill("Flare", 20, 1));
    let sim = start(with(), [with()], dummy(100.0));
    let swaps = vec![swap(2, &[Use::LowEnergy], &[])];
    fight(&sim, swaps, 25);
    // 4 energy come in 3 s: 10 are left at first, and 20 are there again after 7.5 s
    let used = used(&sim);
    assert!(
        used.len() >= 2 && used.iter().all(|it| it.1 == 1),
        "{used:?}"
    );
    let swaps = count(&sim, is_swap);
    assert!(
        (2..=2 * used.len() + 1).contains(&swaps),
        "{swaps}, {used:?}"
    );
}

#[test]
fn a_set_for_danger_stays_until_the_health_is_back() {
    let with = || {
        Character::new()
            .health(400)
            .skill(skill("Jagged Strike", 0, 600))
    };
    let sim = scenario(field().foe(dummy(100.0)))
        .player(with().weapon_set(with()))
        .at(ms(4_000), |world| set_health(world, 0.4))
        .at(ms(8_000), |world| set_health(world, 0.6))
        .at(ms(12_000), |world| set_health(world, 0.9))
        .start();
    let swaps = vec![swap(2, &[Use::Danger], &[])];
    fight(&sim, swaps, 16);
    let log = sim.log().into_iter();
    let taken: Vec<_> = log
        .filter_map(|entry| match entry.what {
            Happened::TookWeaponSet(set) => Some((entry.at.as_secs(), set.number())),
            _ => None,
        })
        .collect();
    assert_eq!(taken, [(4, 2), (12, 1)]);
}

fn set_health(world: &mut World, part: f32) {
    let id = world.player().unwrap().id;
    world.set_health(id, part);
}

/// A spear for a warrior who is crippled: the foe is hurt from afar, and the attack skill waits.
#[test]
fn a_foe_out_of_reach_is_attacked_with_the_set_for_that() {
    let sword = || Character::new().skill(skill("Jagged Strike", 0, 600));
    let fights = |swaps: Vec<Swap>| {
        let foe = dummy(900.0).speed(0.0);
        let sim = start(sword(), [sword().reach(1_000.0)], foe);
        sim.world(|world| world.give_effect(CRIPPLED, ms(60_000)));
        fight(&sim, swaps, 8);
        let foe = sim.world(|world| world.foes()[0].clone());
        let is_near = foe.distance_to(&player(&sim)) < range::exact::NEARBY;
        (is_near, foe.health < 1.0, used(&sim).len())
    };
    assert_eq!(fights(vec![]), (true, true, 1));
    let spear = vec![swap(2, &[Use::OutOfReach], &[])];
    assert_eq!(fights(spear), (false, true, 0));
}

/// As in the real game: nobody knows which set is in the hands.
#[test]
fn nothing_is_swapped_where_the_set_cannot_be_read() {
    let player = Character::new().skill(skill("Flare", 0, 3));
    let sim = start(player, [], dummy(300.0));
    let swaps = vec![swap(2, &[Use::Spells], &[])];
    fight(&sim, swaps, 10);
    assert_eq!(count(&sim, is_swap), 0);
    assert!(!used(&sim).is_empty());
}

#[test]
fn a_set_that_does_not_come_does_not_stop_the_fight() {
    let player = || Character::new().skill(skill("Flare", 0, 1));
    let sim = start(player(), [player()], dummy(300.0));
    sim.world(|world| world.lose_next_of(1_000, is_swap));
    let swaps = vec![swap(2, &[Use::Spells], &[])];
    fight(&sim, swaps, 20);
    let used = used(&sim);
    assert!(
        used.len() > 5 && used.iter().all(|it| it.1 == 1),
        "{used:?}"
    );
}
