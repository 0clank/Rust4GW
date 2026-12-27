//! What heroes wait for with single skills, by "Hero Usage" and the notes on the page of each skill in the wiki, such as
//! <https://wiki.guildwars.com/wiki/Guardian>.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

const LONG: Duration = Duration::from_secs(600);
/// So much health that nothing here changes it noticeably.
const MUCH: u32 = 100_000;

fn unarmed() -> Fighter {
    let fighter = Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750));
    fighter.armor(60).energy(1_000)
}

fn skill(id: u32, kind: SkillKind, aim: Aim, deeds: impl IntoIterator<Item = Deed>) -> SimSkill {
    SimSkill::new(id, Effect::Nothing)
        .range(1_000.0)
        .activation(ms(250))
        .energy(0)
        .recharge(ms(1_000))
        .does(kind, aim, deeds)
}

/// Leaves something on an ally or on oneself that is over before the skill is ready again.
fn blocks(id: u32, kind: SkillKind, aim: Aim) -> SimSkill {
    let stay = Stay::new(ms(500)).gives(Gives::Block(50));
    let to = if aim == Aim::Own { To::Own } else { To::Target };
    skill(id, kind, aim, [Deed::new(Does::Leaves(stay), to)])
}

fn heals(id: u32, more: impl IntoIterator<Item = Deed>) -> SimSkill {
    let heals = Deed::new(Does::Heal(1), To::Target);
    let deeds = [heals].into_iter().chain(more);
    skill(id, SkillKind::Spell, Aim::Ally, deeds)
}

fn heals_party(id: u32) -> SimSkill {
    let heals = Deed::new(Does::Heal(1), To::Party(5_020.0));
    skill(id, SkillKind::Spell, Aim::Own, [heals])
}

fn member(skills: impl IntoIterator<Item = SimSkill>) -> Character {
    let member = Character::new().health(MUCH).energy(1_000).reach(1_000.0);
    skills
        .into_iter()
        .fold(member.fighter(unarmed()), Character::skill)
}

/// It does not move. If it `attacks`, that reaches everybody, and else nobody.
fn foe(attacks: bool) -> Foe {
    let reach = if attacks { 1_200.0 } else { 50.0 };
    let foe = Foe::at(900.0, 0.0).health(MUCH).notices(5_000.0);
    foe.reach(reach).fighter(unarmed().speed(0.0))
}

fn party(foes: u32, foe: Foe, members: impl IntoIterator<Item = Character>) -> Scenario {
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).group(foes, foe);
    let mut members = members.into_iter();
    let scenario = Scenario::new(map).player(members.next().unwrap());
    let heroes = members.zip(1..);
    heroes.fold(scenario, |all, (hero, id)| all.hero(HeroId(id), hero))
}

/// Whom the skill was used on in ten fights of 15 s, by their place in the party, while the player attacks and the members keep these parts of their health.
/// The last of them is the only one with a skill.
fn used_on(scenario: impl Fn() -> Scenario, health: &[f32]) -> Vec<usize> {
    let mut on = Vec::new();
    for seed in 0..10 {
        let sim = scenario().seed(seed).start();
        let all_of = |side: Who| -> Vec<AgentId> {
            let those = |world: &mut World| {
                let those = world.who_fights().filter(|(who, _)| *who == side);
                those.map(|(_, id)| id).collect()
            };
            sim.world(those)
        };
        let party = all_of(Who::Party);
        sim.send(&Command::Attack(all_of(Who::Foe)[0])).unwrap();
        assert_eq!(party.len(), health.len());
        for _ in 0..150 {
            for (id, part) in party.iter().zip(health) {
                sim.world(|world| world.set_health(*id, *part));
            }
            sim.sleep(ms(100));
        }
        on.extend(sim.log().into_iter().filter_map(|it| match it.what {
            Happened::SkillUsed { by, target, .. } if Some(&by) == party.last() => {
                party.iter().position(|it| *it == target)
            }
            _ => None,
        }));
    }
    on
}

fn is_used(attacks: bool, own: SimSkill, health: [f32; 2]) -> bool {
    let scenario = || party(1, foe(attacks), [member([]), member([own.clone()])]);
    !used_on(scenario, &health).is_empty()
}

#[test]
fn protection_is_for_those_who_are_attacked_or_have_little_health() {
    use SkillKind::{Enchantment, Weapon};
    let guardian = blocks(258, Enchantment, Aim::Ally);
    assert!(is_used(true, guardian.clone(), [0.79, 0.79]));
    assert!(!is_used(true, guardian.clone(), [0.81, 0.81]));
    assert!(!is_used(false, guardian, [0.79, 0.79]));

    // Shield of Deflection, Weapon of Warding
    for (id, kind, below) in [(259, Enchantment, 0.5), (793, Weapon, 0.7)] {
        let shield = blocks(id, kind, Aim::Ally);
        assert!(is_used(true, shield.clone(), [1.0, 1.0]), "{id}");
        assert!(is_used(false, shield.clone(), [below - 0.01, 1.0]), "{id}");
        assert!(!is_used(false, shield, [below + 0.01, 1.0]), "{id}");
    }
    // Aura of Faith, Pensive Guardian
    for id in [260, 1683] {
        let aura = blocks(id, Enchantment, Aim::Ally);
        assert!(is_used(true, aura.clone(), [1.0, 1.0]), "{id}");
        assert!(!is_used(false, aura, [0.5, 1.0]), "{id}");
    }
    let watchful_intervention = blocks(1504, Enchantment, Aim::Ally);
    assert!(is_used(false, watchful_intervention.clone(), [0.49, 1.0]));
    assert!(!is_used(true, watchful_intervention, [0.51, 1.0]));
}

#[test]
fn aegis_waits_until_three_of_the_party_are_attacked() {
    for id in [257, 885] {
        let stay = Stay::new(ms(500)).gives(Gives::Block(50));
        let leaves = Deed::new(Does::Leaves(stay), To::Party(1_012.0));
        let aegis = skill(id, SkillKind::Enchantment, Aim::Own, [leaves]);
        let fight = |others: usize| {
            let aegis = aegis.clone();
            let party = || {
                let others = (0..others).map(|_| member([]));
                let all = others.chain([member([aegis.clone()])]);
                party(8, foe(true), all)
            };
            used_on(party, &vec![1.0; others + 1]).len()
        };
        assert_eq!(fight(1), 0, "{id}");
        assert!(fight(4) > 0, "{id}");
    }
}

/// Heaven's Delight and Divine Healing by their pages, and the two others like them.
#[test]
fn heals_for_the_whole_party_wait_until_two_need_them() {
    for id in [1117, 279, 287, 1397] {
        let used = |health: &[f32]| {
            let healer = member([heals_party(id)]);
            let party = || party(1, foe(false), [member([]), member([]), healer.clone()]);
            !used_on(party, health).is_empty()
        };
        assert!(used(&[0.74, 0.74, 1.0]), "{id}");
        assert!(!used(&[0.5, 1.0, 1.0]), "{id}");
        assert!(used(&[1.0, 1.0, 0.49]), "{id}");
        assert!(!used(&[0.76, 0.76, 0.76]), "{id}");
    }
}

/// The pages of such skills have nothing about heroes, but none of them does anything while nobody is hurt.
#[test]
fn other_heals_for_those_around_wait_until_somebody_is_hurt() {
    let heal = |to| {
        skill(
            9_002,
            SkillKind::Spell,
            Aim::Own,
            [Deed::new(Does::Heal(1), to)],
        )
    };
    assert!(!is_used(false, heal(To::Party(1_012.0)), [1.0, 1.0]));
    assert!(is_used(false, heal(To::Party(1_012.0)), [0.8, 1.0]));
}

#[test]
fn shouts_that_help_the_weak_wait_until_somebody_is() {
    // "Never Surrender!"
    let stay = Stay::new(ms(500)).gives(Gives::HealthPips(5.0));
    let leaves = Deed::new(Does::Leaves(stay), To::Party(1_012.0));
    let shout = skill(1598, SkillKind::Shout, Aim::Own, [leaves.clone()]);
    let shout = shout.activation(Duration::ZERO);
    assert!(is_used(false, shout.clone(), [0.74, 1.0]));
    assert!(!is_used(false, shout, [0.76, 1.0]));
    // Angelic Bond
    let bond = skill(1587, SkillKind::Other, Aim::Own, [leaves]);
    assert!(is_used(false, bond.clone(), [0.3, 1.0]));
    assert!(!is_used(false, bond, [0.6, 1.0]));
}

#[test]
fn heroes_protect_themselves_only_with_little_health_of_their_own() {
    use SkillKind::{Enchantment, Stance};
    for (name, id, kind, below) in [
        ("Armor of Earth", 165, Enchantment, 0.8),
        ("Disciplined Stance", 376, Stance, 0.8),
        ("Shroud of Distress", 1031, Enchantment, 0.3),
    ] {
        let own = blocks(id, kind, Aim::Own);
        assert!(is_used(true, own.clone(), [1.0, below - 0.01]), "{name}");
        assert!(!is_used(true, own, [0.1, below + 0.01]), "{name}");
    }
    let mirage_cloak = blocks(1500, Enchantment, Aim::Own);
    assert!(is_used(true, mirage_cloak.clone(), [1.0, 1.0]));
    assert!(!is_used(false, mirage_cloak, [1.0, 1.0]));
}

/// Of two who are hurt, the one with a bit more health gets it if it has what the skill heals more for.
#[test]
fn heals_that_do_more_for_some_are_rather_for_them() {
    let stays = |kind, condition: Option<Condition>| {
        let stay = match condition {
            Some(condition) => Stay::condition(condition, LONG),
            None => Stay::new(LONG),
        };
        skill(
            9_001,
            kind,
            Aim::Own,
            [Deed::new(Does::Leaves(stay), To::Own)],
        )
    };
    let ill = stays(SkillKind::Other, Some(Condition::Dazed));
    for (name, id, has) in [
        ("Dwayna's Kiss", 283, stays(SkillKind::Enchantment, None)),
        ("Words of Comfort", 1396, ill),
        ("Wielder's Boon", 1265, stays(SkillKind::Weapon, None)),
    ] {
        let party = || {
            let healer = member([heals(id, [])]);
            party(1, foe(false), [member([]), member([]), healer]).player_begins_with(has.clone())
        };
        let on = used_on(party, &[0.7, 0.6, 1.0]);
        assert!(
            !on.is_empty() && on.iter().all(|it| *it == 0),
            "{name}: {on:?}"
        );
        // But nobody dies for that
        let on = used_on(party, &[0.7, 0.2, 1.0]);
        assert!(on.contains(&1), "{name}: {on:?}");
    }
}

#[test]
fn dismiss_condition_heals_nobody_who_has_no_condition() {
    let removes = Deed::new(Does::RemoveCondition(1, None), To::Target);
    assert!(!is_used(false, heals(1691, [removes.clone()]), [0.5, 1.0]));
    let stay = Stay::condition(Condition::Dazed, LONG);
    let ill = skill(
        9_001,
        SkillKind::Other,
        Aim::Own,
        [Deed::new(Does::Leaves(stay), To::Own)],
    );
    let party = || {
        let healer = member([heals(1691, [removes.clone()])]);
        party(1, foe(false), [member([]), healer]).player_begins_with(ill.clone())
    };
    assert!(!used_on(party, &[1.0, 1.0]).is_empty());
}

/// Here that is 5% of the health.
#[test]
fn orison_of_healing_is_used_as_soon_as_nothing_of_it_is_wasted() {
    let heal = Deed::new(Does::Heal(5_000), To::Target);
    let orison = skill(281, SkillKind::Spell, Aim::Ally, [heal]);
    assert!(is_used(false, orison.clone(), [0.94, 1.0]));
    assert!(!is_used(false, orison, [0.96, 1.0]));
}
