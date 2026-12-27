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

/// Whom of these foes the only hero used its skill on in ten fights of 15 s. The player attacks the first one, which keeps this part of
/// its health, and begins with a skill on it that does this.
fn aimed_at(foes: &[Foe], health: f32, begins: Option<Deed>, own: &SimSkill) -> Vec<usize> {
    let mut on = Vec::new();
    for seed in 0..10 {
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let map = foes.iter().cloned().fold(map, Map::foe);
        let deeds = begins.clone().into_iter();
        let begins = skill(9_001, SkillKind::Other, Aim::Foe, deeds).recharge(LONG);
        let scenario = Scenario::new(map).player(member([begins]));
        let sim = scenario.hero(HeroId(1), member([own.clone()])).seed(seed);
        let sim = sim.start();
        let foes: Vec<_> = sim.world(|world| world.foes().iter().map(|it| it.id).collect());
        let (slot, target) = (SkillSlot::new(1).unwrap(), Some(foes[0]));
        sim.world(|world| world.set_health(foes[0], health));
        sim.send(&Command::UseSkill { slot, target }).unwrap();
        sim.sleep(ms(400));
        sim.send(&Command::Attack(foes[0])).unwrap();
        for _ in 0..150 {
            sim.world(|world| world.set_health(foes[0], health));
            sim.sleep(ms(100));
        }
        let hero = sim.world(|world| {
            let mut party = world.who_fights().filter(|(who, _)| *who == Who::Party);
            party.nth(1).unwrap().1
        });
        on.extend(sim.log().into_iter().filter_map(|it| match it.what {
            Happened::SkillUsed { by, target, .. } if by == hero => {
                foes.iter().position(|it| *it == target)
            }
            _ => None,
        }));
    }
    on
}

fn leaves(condition: Condition) -> Option<Deed> {
    let stay = Stay::condition(condition, LONG);
    Some(Deed::new(Does::Leaves(stay), To::Target))
}

fn strikes(id: u32) -> SimSkill {
    let deed = Deed::new(Does::StrikeHarder(1), To::Target);
    skill(id, SkillKind::Attack, Aim::Foe, [deed])
}

fn hurts(id: u32) -> SimSkill {
    let hurts = Deed::new(Does::Damage(1, None), To::Target);
    skill(id, SkillKind::Spell, Aim::Foe, [hurts])
}

fn hexes(id: u32) -> SimSkill {
    let stay = Stay::new(ms(500)).gives(Gives::HealthPips(-1.0));
    let hexes = Deed::new(Does::Leaves(stay), To::Target);
    skill(id, SkillKind::Hex, Aim::Foe, [hexes])
}

#[test]
fn attack_skills_wait_until_the_foe_is_as_they_need_it() {
    let down = || Some(Deed::new(Does::KnockDown(LONG), To::Target));
    let is_used = |begins, id| !aimed_at(&[foe(false)], 1.0, begins, &strikes(id)).is_empty();
    for (name, id, needs) in [
        ("Belly Smash", 350, down()),
        ("Crushing Blow", 352, down()),
        ("Pulverizing Smash", 2008, down()),
        ("Renewing Smash", 994, down()),
        ("Heavy Blow", 359, leaves(Condition::Weakness)),
        ("Agonizing Chop", 1403, leaves(Condition::DeepWound)),
        ("Axe Twist", 342, leaves(Condition::DeepWound)),
    ] {
        assert!(is_used(needs, id), "{name}");
        assert!(!is_used(None, id), "{name}");
    }
    // Dismember
    assert!(is_used(None, 337));
    assert!(!is_used(leaves(Condition::DeepWound), 337));
    // Hammer Bash, without anything that makes attacks faster
    assert!(!is_used(None, 331));
}

/// Counter Blow, Spiteful Spirit and Lightning Javelin. The last one also stops attacks, but nobody waits with it for a spell.
#[test]
fn some_skills_are_only_for_foes_who_attack() {
    let stops = Deed::new(Does::Interrupt { only_spells: false }, To::Target);
    let stops = stops.against([Against::Attacking]);
    let harms = Deed::new(Does::Damage(1, None), To::Target);
    let javelin = skill(230, SkillKind::Spell, Aim::Foe, [harms, stops]);
    for own in [strikes(357), hexes(121), javelin] {
        assert!(!aimed_at(&[foe(true)], 1.0, None, &own).is_empty());
        assert!(aimed_at(&[foe(false)], 1.0, None, &own).is_empty());
    }
}

#[test]
fn some_skills_wait_until_the_foe_has_lost_enough_health() {
    for (name, own, below) in [
        ("Icy Veins", hexes(821), 0.83),
        ("Dark Pact", hurts(133), 0.8),
        ("Rodgort's Invocation", hurts(189), 0.25),
    ] {
        let used = |part| aimed_at(&[foe(false)], part, None, &own).len();
        assert!(used(below - 0.02) > 0, "{name}");
        assert_eq!(used(below + 0.02), 0, "{name}");
    }
}

#[test]
fn skills_for_several_foes_wait_until_they_stand_together() {
    let at = |x: f32, attacks| {
        let reach = if attacks { 1_200.0 } else { 50.0 };
        let foe = Foe::at(x, 0.0).health(MUCH).notices(5_000.0).reach(reach);
        foe.fighter(unarmed().speed(0.0))
    };
    let rodgorts_invocation = |x| {
        let foes = [at(800.0, false), at(x, false)];
        aimed_at(&foes, 1.0, None, &hurts(189)).len()
    };
    assert!(rodgorts_invocation(1_000.0) > 0);
    assert_eq!(rodgorts_invocation(1_100.0), 0);
    // Earthquake
    let earthquake = |third, attacks| {
        let foes = [at(800.0, attacks), at(850.0, attacks), at(third, attacks)];
        aimed_at(&foes, 1.0, None, &hurts(170)).len()
    };
    assert!(earthquake(750.0, true) > 0);
    assert_eq!(earthquake(1_100.0, true), 0);
    assert_eq!(earthquake(750.0, false), 0);
}

#[test]
fn some_skills_look_for_fighters_and_others_for_casters() {
    use Profession::{Elementalist, Monk, Warrior};
    let of = |professions: &[Profession]| -> Vec<Foe> {
        let foes = professions.iter();
        foes.map(|it| foe(true).profession(*it)).collect()
    };
    for (name, id, wanted, others) in [
        ("Clumsiness", 43, Warrior, vec![Elementalist, Monk]),
        ("Blinding Surge", 1367, Warrior, vec![Elementalist]),
        ("Wastrel's Worry", 50, Elementalist, vec![Warrior]),
        ("Signet of Weariness", 59, Monk, vec![Warrior]),
        ("Backfire", 28, Monk, vec![Elementalist, Warrior]),
    ] {
        let own = hexes(id);
        let mut all = others.clone();
        all.push(wanted);
        let on = aimed_at(&of(&all), 1.0, None, &own);
        let is_wanted = |it: &usize| *it == others.len();
        assert!(!on.is_empty() && on.iter().all(is_wanted), "{name}: {on:?}");
        // With nobody else there they are used all the same
        assert!(
            !aimed_at(&of(&others), 1.0, None, &own).is_empty(),
            "{name}"
        );
    }
    // But Arcane Conundrum is not for fighters
    assert!(aimed_at(&of(&[Warrior]), 1.0, None, &hexes(36)).is_empty());
    assert!(!aimed_at(&of(&[Elementalist]), 1.0, None, &hexes(36)).is_empty());
}

/// Both hurt as much, but Cleave comes after others: https://wiki.guildwars.com/wiki/Cleave
#[test]
fn skills_with_lower_priority_give_way_to_others() {
    let used = |id: u32| {
        let mut both = [0, 0];
        for seed in 0..20 {
            let hero = member([strikes(id).recharge(LONG), strikes(9_003).recharge(LONG)]);
            let sim = party(1, foe(false), [member([]), hero]).seed(seed).start();
            let foe = sim.world(|world| world.foes()[0].id);
            sim.send(&Command::Attack(foe)).unwrap();
            sim.sleep(ms(15_000));
            let first = sim.log().into_iter().find_map(|it| match it.what {
                Happened::SkillUsed { skill, .. } => Some(skill.0),
                _ => None,
            });
            both[usize::from(first == Some(9_003))] += 1;
        }
        both
    };
    let [cleave, other] = used(335);
    assert!(other > 2 * cleave, "{cleave} {other}");
}

/// The skills that the only hero used, one after the other, in ten fights of 15 s with a foe that does nothing.
fn used_by(hero: &Character, seconds: u64) -> Vec<Vec<u32>> {
    let fight = |seed| {
        let sim = party(1, foe(false), [member([]), hero.clone()]);
        let sim = sim.seed(seed).start();
        let hero = sim.world(|world| {
            let mut party = world.who_fights().filter(|(who, _)| *who == Who::Party);
            party.nth(1).unwrap().1
        });
        let foe = sim.world(|world| world.foes()[0].id);
        sim.send(&Command::Attack(foe)).unwrap();
        sim.sleep(Duration::from_secs(seconds));
        let used = sim.log().into_iter().filter_map(|it| match it.what {
            Happened::SkillUsed { by, skill, .. } if by == hero => Some(skill.0),
            _ => None,
        });
        used.collect()
    };
    (0..10).map(fight).collect()
}

/// With 100 points of energy that do not come back.
fn caster(skills: impl IntoIterator<Item = SimSkill>) -> Character {
    let fighter = unarmed().energy(100).energy_pips(0.0);
    let caster = Character::new().health(MUCH).energy(100).reach(1_000.0);
    skills
        .into_iter()
        .fold(caster.fighter(fighter), Character::skill)
}

fn on_oneself(id: u32, kind: SkillKind, stay: Stay) -> SimSkill {
    skill(id, kind, Aim::Own, [Deed::new(Does::Leaves(stay), To::Own)])
}

#[test]
fn some_skills_for_energy_wait_until_enough_is_gone() {
    for (name, id, enough, too_much) in [
        ("Spirit Channeling", 1231, 74, 76),
        ("Offering of Spirit", 1479, 14, 16),
    ] {
        let used = |left: u32| {
            let costs = hurts(9_001).energy(100 - left).recharge(LONG);
            let gives = Stay::new(ms(500)).gives(Gives::EnergyPips(1.0));
            let gives = on_oneself(id, SkillKind::Enchantment, gives);
            let all = used_by(&caster([costs, gives]), 15);
            all.concat().contains(&id)
        };
        assert!(used(enough), "{name}");
        assert!(!used(too_much), "{name}");
    }
}

#[test]
fn what_needs_a_spirit_waits_for_one() {
    // Ghostly Haste, Signet of Ghostly Might, Lamentation
    let haste = blocks(1244, SkillKind::Enchantment, Aim::Own);
    let stay = Stay::new(ms(500)).gives(Gives::StrikeHarder(1));
    let might = Deed::new(Does::Leaves(stay), To::Spirits(1_012.0));
    let might = skill(1742, SkillKind::Signet, Aim::Own, [might]);
    for (id, own) in [(1244, haste), (1742, might), (916, hurts(916))] {
        let without = used_by(&caster([own.clone()]), 15).concat();
        assert!(without.is_empty(), "{id}: {without:?}");
        let summons = Deed::new(Does::Summon(Spirit::new(10, LONG)), To::Own);
        let ritual = skill(9_001, SkillKind::Ritual, Aim::Own, [summons]).recharge(LONG);
        let all = used_by(&caster([own, ritual]), 15);
        assert!(all.concat().contains(&id), "{id}");
        for used in all.into_iter().filter(|it| it.contains(&id)) {
            assert_eq!(used[0], 9_001, "{id}: {used:?}");
        }
    }
}

#[test]
fn glyphs_and_ritual_lord_let_heroes_leave_out_other_skills() {
    let used_under = |id: u32, own: [SimSkill; 2]| {
        let glyph = Stay::new(LONG).gives(Gives::Block(1));
        let glyph = on_oneself(id, SkillKind::Glyph, glyph).recharge(LONG);
        let [first, second] = own.map(|it| it.recharge(Duration::ZERO));
        let hero = member([glyph, first, second]);
        let after = |used: Vec<u32>| {
            used.into_iter()
                .skip_while(|it| *it != id)
                .skip(1)
                .collect()
        };
        used_by(&hero, 15)
            .into_iter()
            .map(after)
            .collect::<Vec<Vec<u32>>>()
            .concat()
    };
    let only_second = |used: Vec<u32>| !used.is_empty() && used.iter().all(|it| *it == 9_002);
    let both = || [hurts(9_001).energy(5), hurts(9_002).energy(15)];
    // Glyph of Lesser Energy, Glyph of Energy
    assert!(only_second(used_under(200, both())));
    assert!(only_second(used_under(199, both())));
    // Of two cheap ones that of Energy lets neither, and that of Lesser Energy both
    let cheap = || [hurts(9_001).energy(5), hurts(9_002).energy(5)];
    assert!(used_under(199, cheap()).is_empty());
    assert!(!used_under(200, cheap()).is_empty());
    // Glyph of Elemental Power
    let of = |attribute| hurts(9_001).of(attribute);
    let elemental = [of("Curses"), hurts(9_002).of("Fire Magic")];
    assert!(only_second(used_under(198, elemental)));
}

/// By the page of Frozen Burst they "attempt to move within melee range of their target".
#[test]
fn heroes_go_to_a_foe_with_a_spell_that_only_works_around_them() {
    let around = To::FoesNear {
        range: 252.0,
        most: None,
    };
    let harms = Deed::new(Does::Damage(1_000, None), around);
    let spell = skill(212, SkillKind::Hex, Aim::Own, [harms.clone()]).range(0.0);
    let signet = skill(9_001, SkillKind::Signet, Aim::Own, [harms]).range(0.0);
    let lost = |own: SimSkill| {
        let sim = party(1, foe(false), [member([]), member([own])])
            .seed(1)
            .start();
        let foe = |sim: &Sim| sim.world(|world| world.foes()[0].clone());
        sim.send(&Command::Attack(foe(&sim).id)).unwrap();
        sim.sleep(ms(15_000));
        let used = sim.log().into_iter();
        let used = used.filter(|it| matches!(it.what, Happened::SkillUsed { .. }));
        (used.count(), foe(&sim).health < 1.0)
    };
    let (used, hurt) = lost(spell);
    assert!(used > 0 && hurt);
    // Nobody is near the hero for the other one
    assert_eq!(lost(signet), (0, false));
}

#[test]
fn heroes_let_go_of_enchantments_after_a_fight() {
    let is_enchanted_after = |own: SimSkill| {
        let sim = party(1, foe(true), [member([]), member([own])])
            .seed(1)
            .start();
        let is_enchanted = || {
            let party = sim.world(|world| world.fighting());
            let mut party = party.into_iter().filter(|(who, ..)| *who == Who::Party);
            party.any(|(_, _, agent, _)| agent.effects & Agent::EFFECT_ENCHANTED != 0)
        };
        let foe = sim.world(|world| world.foes()[0].id);
        sim.send(&Command::Attack(foe)).unwrap();
        sim.sleep(ms(15_000));
        assert!(is_enchanted());
        sim.world(|world| world.kill(foe));
        sim.sleep(ms(20_000));
        is_enchanted()
    };
    let enchants = || {
        let stay = Stay::new(LONG).gives(Gives::Block(1)).upkeep(1);
        let leaves = Deed::new(Does::Leaves(stay), To::Target);
        skill(9_001, SkillKind::Enchantment, Aim::Ally, [leaves])
    };
    assert!(!is_enchanted_after(enchants()));
    // Blessed Aura and others are kept up all the time
    assert!(is_enchanted_after(enchants().kept_up()));
}

/// Dodge: "both in and out of combat as a speed boost"
#[test]
fn heroes_run_with_dodge_without_a_foe() {
    let stay = Stay::new(ms(500)).gives(Gives::FasterMove(33));
    let dodge = on_oneself(425, SkillKind::Stance, stay).activation(Duration::ZERO);
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let scenario = Scenario::new(map).player(member([]));
    let sim = scenario.hero(HeroId(1), member([dodge])).seed(1).start();
    let used = || {
        let used = sim.log().into_iter();
        used.filter(|it| matches!(it.what, Happened::SkillUsed { .. }))
            .count()
    };
    // At first it goes to its place
    sim.sleep(ms(5_000));
    let before = used();
    sim.sleep(ms(10_000));
    assert_eq!(used(), before);
    sim.send(&Command::Move(Position::new(8_000.0, 0.0)))
        .unwrap();
    sim.sleep(ms(25_000));
    assert!(used() > before);
}

/// https://wiki.guildwars.com/wiki/Splinter_Weapon: points for a melee weapon and for each foe beside it, others for one that shoots, and
/// none for a wand or staff. Minions get it too, although only members of the party have points.
#[test]
fn splinter_weapon_goes_by_the_weapon_of_the_ally() {
    let splinters = || blocks(792, SkillKind::Weapon, Aim::Ally);
    let armed = |mastery: &str, reach: f32| {
        let fighter = unarmed().weapon_rank(mastery, 12);
        member([]).fighter(fighter).reach(reach)
    };
    let (shoots, strikes) = (
        || armed("Marksmanship", 1_000.0),
        || armed("Swordsmanship", 100.0),
    );
    let on = |others: Vec<Character>| {
        let all = || others.clone().into_iter().chain([member([splinters()])]);
        used_on(|| party(1, foe(true), all()), &vec![1.0; others.len() + 1])
    };
    let of_all = on(vec![member([]), shoots(), strikes()]);
    assert!(
        !of_all.is_empty() && of_all.iter().all(|it| *it == 2),
        "{of_all:?}"
    );
    let without = on(vec![member([]), shoots()]);
    assert!(
        !without.is_empty() && without.iter().all(|it| *it == 1),
        "{without:?}"
    );
    assert_eq!(on(vec![member([]), member([])]), []);

    let minion = Minion::new(unarmed(), 400, 144.0);
    let raises = skill(
        1,
        SkillKind::Spell,
        Aim::Own,
        [Deed::new(Does::Spawn(minion), To::Own)],
    );
    let sim = party(1, foe(true), [member([raises]), member([splinters()])]).start();
    let slot = SkillSlot::new(1).unwrap();
    sim.send(&Command::UseSkill { slot, target: None }).unwrap();
    sim.sleep(ms(20_000));
    let minion = sim.world(|world| {
        let mut all = world.who_fights().filter(|(who, _)| *who == Who::Minion);
        all.next().unwrap().1
    });
    let is_it = |it: &Entry| matches!(it.what, Happened::SkillUsed { skill, target, .. } if skill.0 == 792 && target == minion);
    assert!(sim.log().iter().any(is_it));
}
