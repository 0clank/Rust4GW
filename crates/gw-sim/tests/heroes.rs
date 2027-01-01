//! What heroes do by themselves: which skill, for whom, and how soon. Numbers without a link are from recordings.

#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

const LONG: Duration = Duration::from_secs(600);
/// So much health that nothing here changes it noticeably.
const MUCH: u32 = 100_000;
const MEND_BODY_AND_SOUL: u32 = 1234;
const SPIRIT_LIGHT: u32 = 915;
const SPIRIT_TRANSFER: u32 = 962;

fn unarmed() -> Fighter {
    let fighter = Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750));
    fighter.armor(60).energy(1_000)
}

fn skill(id: u32, kind: SkillKind, aim: Aim, deeds: impl IntoIterator<Item = Deed>) -> SimSkill {
    SimSkill::new(id, Effect::Nothing)
        .range(1_000.0)
        .activation(ms(250))
        .energy(0)
        .recharge(ms(2_000))
        .does(kind, aim, deeds)
}

fn heals(id: u32) -> SimSkill {
    let heals = Deed::new(Does::Heal(1), To::Target);
    skill(id, SkillKind::Spell, Aim::Ally, [heals])
}

fn hurts(id: u32) -> SimSkill {
    let hurts = Deed::new(Does::Damage(1, None), To::Target);
    skill(id, SkillKind::Spell, Aim::Foe, [hurts])
}

/// Something that stays on the whole party, from a skill of the player.
fn on_party(id: u32, kind: SkillKind, stay: Stay) -> SimSkill {
    let leaves = Deed::new(Does::Leaves(stay), To::Party(2_500.0));
    skill(id, kind, Aim::Own, [leaves])
}

fn member(skills: impl IntoIterator<Item = SimSkill>) -> Character {
    let member = Character::new().health(MUCH).energy(1_000).reach(1_000.0);
    skills
        .into_iter()
        .fold(member.fighter(unarmed()), Character::skill)
}

/// It fights, but does not move and takes nothing.
fn foe(x: f32, y: f32) -> Foe {
    let foe = Foe::at(x, y).health(MUCH).reach(1_000.0).notices(5_000.0);
    foe.fighter(unarmed().speed(0.0))
}

fn asleep(x: f32) -> Foe {
    foe(x, 0.0).notices(0.0)
}

fn party(
    foes: impl IntoIterator<Item = Foe>,
    player: Character,
    heroes: impl IntoIterator<Item = Character>,
    seed: u64,
) -> Sim {
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let scenario = Scenario::new(foes.into_iter().fold(map, Map::foe)).player(player);
    let heroes = heroes.into_iter().zip(1..);
    let scenario = heroes.fold(scenario, |all, (hero, id)| all.hero(HeroId(id), hero));
    scenario.seed(seed).start()
}

fn wait(sim: &Sim, milliseconds: u64) {
    sim.sleep(ms(milliseconds));
}

/// The player does, on itself.
fn use_skill(sim: &Sim, slot: u8) {
    let slot = SkillSlot::new(slot).unwrap();
    sim.send(&Command::UseSkill { slot, target: None }).unwrap();
}

/// When a skill was used, and on whom.
fn uses(sim: &Sim, wanted: u32) -> Vec<(Duration, AgentId)> {
    let uses = sim.log().into_iter().filter_map(|it| match it.what {
        Happened::SkillUsed { skill, target, .. } if skill.0 == wanted => Some((it.at, target)),
        _ => None,
    });
    uses.collect()
}

fn all_of(sim: &Sim, wanted: Who) -> Vec<Agent> {
    let all = sim.world(|world| world.fighting()).into_iter();
    all.filter(|(who, ..)| *who == wanted)
        .map(|(_, _, agent, _)| agent)
        .collect()
}

/// The player walks to and fro.
fn walk(sim: &Sim, seconds: u64) {
    for second in 0..seconds {
        let x = if second / 4 % 2 == 0 {
            2_000.0
        } else {
            -2_000.0
        };
        sim.send(&Command::Move(Position::new(x, 0.0))).unwrap();
        wait(sim, 1_000);
    }
}

/// Of 3,600 recorded uses on somebody without a condition hardly any was above these numbers. While the lowest one had 81 to 92% of its
/// health, Mend Body and Soul was used 2.8 times in 10 minutes of fights and much more often between them.
#[test]
fn heroes_heal_with_each_skill_below_its_own_part_of_the_health() {
    // Of ten fights
    let used_in = |id, part, foe: Foe| {
        let is_used = |&seed: &u64| {
            let sim = party([foe.clone()], member([]), [member([heals(id)])], seed);
            sim.world(|world| world.set_health(world.player().unwrap().id, part));
            wait(&sim, 40_000);
            !uses(&sim, id).is_empty()
        };
        (0..10).filter(is_used).count()
    };
    let fights = || foe(900.0, 0.0);
    for (id, below, foe) in [
        (MEND_BODY_AND_SOUL, 0.905, asleep(4_500.0)),
        (MEND_BODY_AND_SOUL, 0.805, fights()),
        (SPIRIT_LIGHT, 0.855, fights()),
        (SPIRIT_TRANSFER, 0.805, fights()),
    ] {
        assert!(used_in(id, below - 0.02, foe.clone()) >= 8, "{id}");
        assert_eq!(used_in(id, below + 0.02, foe), 0, "{id}");
    }
}

/// https://wiki.guildwars.com/wiki/Protective_Was_Kaolai#Hero_Usage: "They will drop the ashes once three or more party members need
/// healing." In recordings they kept them with three at 83 to 87%. The healing reaches "all party members", so it does not matter how far
/// away they are.
#[test]
fn heroes_drop_ashes_that_heal_once_three_of_the_party_are_below_80_percent() {
    let heals = Deed::new(Does::Heal(1_000), To::Party(5_000.0));
    let holds = Does::Leaves(Stay::new(LONG).on(When::Dropped, heals));
    let ashes = skill(1, SkillKind::Item, Aim::Own, [Deed::new(holds, To::Own)]);
    let is_dropped = |parts: [f32; 3], away: f32| {
        let heroes = [member([ashes.clone()]), member([])];
        let sim = party([foe(900.0, 0.0)], member([]), heroes, 1);
        wait(&sim, 5_000);
        assert_eq!(uses(&sim, 1).len(), 1);
        let members = all_of(&sim, Who::Party);
        sim.world(|world| {
            for (member, part) in members.iter().zip(parts) {
                world.set_health(member.id, part);
            }
            world.put(members[2].id, Position::new(-away, 0.0));
        });
        let health = || all_of(&sim, Who::Party)[0].health;
        let before = health();
        wait(&sim, 1_000);
        health() > before + 0.005
    };
    assert!(is_dropped([0.78, 0.78, 0.78], 100.0));
    assert!(is_dropped([0.78, 0.78, 0.78], 2_000.0));
    assert!(!is_dropped([0.84, 0.84, 0.84], 100.0));
    assert!(!is_dropped([0.84, 0.5, 0.5], 100.0));
}

/// With somebody below 80% recorded heroes took up the ashes of Protective Was Kaolai before anything else in 22 of 47 cases, so that is as
/// urgent as healing. Simulated ones that healed first did so in 25%.
#[test]
fn ashes_that_heal_are_as_urgent_as_healing() {
    let heals_all = Deed::new(Does::Heal(1), To::Party(5_000.0));
    let holds = Does::Leaves(Stay::new(LONG).on(When::Dropped, heals_all));
    let ashes = skill(1, SkillKind::Item, Aim::Own, [Deed::new(holds, To::Own)]);
    let is_first = |&seed: &u64| {
        let hero = member([ashes.clone().kept_up(), heals(2)]);
        let sim = party([foe(900.0, 0.0)], member([]), [hero], seed);
        sim.world(|world| world.set_health(world.player().unwrap().id, 0.7));
        wait(&sim, 5_000);
        let at = |id| uses(&sim, id).first().map_or(LONG, |it| it.0);
        at(1) < at(2)
    };
    let first = (0..200).filter(is_first).count();
    assert!((80..=120).contains(&first), "{first}");
}

/// The player raises one that has this part of its health. How often a hero uses a healing skill on it in 10 minutes.
fn heals_minion(id: u32, part: f32, is_player_hurt: bool) -> usize {
    let servant = Minion::new(unarmed(), 1_000_000, 144.0);
    let raises = Deed::new(Does::Spawn(servant), To::Own);
    let raises = skill(1, SkillKind::Other, Aim::Own, [raises]);
    let sim = party(
        [asleep(4_500.0)],
        member([raises]),
        [member([heals(id)])],
        1,
    );
    use_skill(&sim, 1);
    wait(&sim, 1_000);
    let minion = all_of(&sim, Who::Minion)[0].id;
    let mut count = 0;
    for _ in 0..60 {
        sim.world(|world| {
            world.set_health(minion, part);
            if is_player_hurt {
                world.set_health(world.player().unwrap().id, 0.5);
            }
        });
        wait(&sim, 10_000);
        count = uses(&sim, id).iter().filter(|it| it.1 == minion).count();
    }
    count
}

/// 494 of 497 recorded uses on a minion were on one with less than 70%, and 483 of them while the whole party had more than 95%. With one
/// near the player and nobody fighting, a hero within 600 did it 5 to 14 times in a minute. https://wiki.guildwars.com/wiki/Spirit_Light: heroes do not use that on minions.
#[test]
fn heroes_heal_a_hurt_minion_now_and_then_while_the_party_is_well() {
    let often = heals_minion(MEND_BODY_AND_SOUL, 0.6, false);
    assert!((50..=140).contains(&often), "{often}");
    assert_eq!(heals_minion(MEND_BODY_AND_SOUL, 0.8, false), 0);
    assert_eq!(heals_minion(SPIRIT_LIGHT, 0.6, false), 0);
    let less = heals_minion(MEND_BODY_AND_SOUL, 0.6, true);
    assert!(less < often, "{less} of {often}");
}

/// 495 of 501 recorded minions that heroes healed were within 1,012 of the player. With one only further away nobody did it in two hours,
/// although it was in reach.
#[test]
fn heroes_leave_a_hurt_minion_alone_that_is_far_from_the_player() {
    let heals_at = |x: f32| {
        let servant = Minion::new(unarmed(), 1_000_000, 144.0);
        let raises = Deed::new(Does::Spawn(servant), To::Own);
        let raises = skill(1, SkillKind::Other, Aim::Own, [raises]);
        let healer = member([heals(MEND_BODY_AND_SOUL)]);
        let sim = party([asleep(4_500.0)], member([raises]), [healer], 1);
        let hero = HeroIndex::new(1).unwrap();
        let at = Some(Position::new(600.0, 0.0));
        sim.send(&Command::FlagHero { hero, at }).unwrap();
        use_skill(&sim, 1);
        wait(&sim, 5_000);
        let minion = all_of(&sim, Who::Minion)[0].id;
        for _ in 0..600 {
            sim.world(|world| {
                world.set_health(minion, 0.5);
                world.put(minion, Position::new(x, 0.0));
            });
            wait(&sim, 100);
        }
        uses(&sim, MEND_BODY_AND_SOUL).len()
    };
    assert!(heals_at(950.0) > 0);
    assert_eq!(heals_at(1_100.0), 0);
}

/// Once two minions were below half, recorded heroes began Blood of the Master within half a second in 101 of 165 cases up to 600 from the
/// player and in 170 of 461 up to 1,300, and 0.02 to 0.05 times in a second after 3 s. Further away it was hardly ever used.
#[test]
fn heroes_heal_all_minions_at_once_or_not_for_a_long_time() {
    let first_use = |away: f32, seed: u64| {
        let servant = Minion::new(unarmed(), 1_000_000, 144.0);
        let raise = Deed::new(Does::Spawn(servant), To::Own);
        let raises = skill(1, SkillKind::Other, Aim::Own, [raise.clone(), raise]);
        let heals = Deed::new(Does::HealUndead(1), To::Own);
        let hero = member([skill(5, SkillKind::Spell, Aim::Own, [heals])]);
        let sim = party([asleep(4_500.0)], member([raises]), [hero], seed);
        let hero = HeroIndex::new(1).unwrap();
        let at = Some(Position::new(-away, 0.0));
        sim.send(&Command::FlagHero { hero, at }).unwrap();
        use_skill(&sim, 1);
        wait(&sim, 8_000);
        let begins = sim.world(|world| world.now());
        let minions = all_of(&sim, Who::Minion);
        sim.world(|world| {
            minions.iter().for_each(|it| world.set_health(it.id, 0.45));
        });
        wait(&sim, 13_000);
        uses(&sim, 5).first().map(|it| it.0 - begins)
    };
    let count = |away| {
        let all: Vec<_> = (0..40).filter_map(|seed| first_use(away, seed)).collect();
        let soon = all.iter().filter(|&&it| it < ms(3_500)).count();
        let in_that_moment = all.iter().filter(|&&it| it < ms(1_000)).count();
        assert!(away > 1_300.0 || in_that_moment >= 21, "{away} {all:?}");
        (soon, all.len() - soon)
    };
    let (soon, later) = count(500.0);
    assert!(soon >= 30 && later <= 8, "{soon} {later}");
    count(1_000.0);
    let (soon, later) = count(1_600.0);
    assert!(soon + later <= 16, "{soon} {later}");
}

/// The first one of player and two heroes from whom a third hero takes a condition, by their places in the party.
fn cured_first(has_player: bool, seed: u64) -> usize {
    let cures = Deed::new(Does::RemoveConditions, To::Target);
    let cures = skill(5, SkillKind::Spell, Aim::OtherAlly, [cures]);
    let ill = Stay::condition(Condition::Weakness, LONG);
    let ill = on_party(1, SkillKind::Other, ill);
    let cured = Deed::new(Does::RemoveConditions, To::Own);
    let cured = skill(2, SkillKind::Other, Aim::Own, [cured]).activation(ms(0));
    let heroes = [member([cures.recharge(LONG)]), member([]), member([])];
    let sim = party([foe(900.0, 0.0)], member([ill, cured]), heroes, seed);
    // Until they are in the middle of an attack
    wait(&sim, 1_200);
    use_skill(&sim, 1);
    wait(&sim, 300);
    if !has_player {
        use_skill(&sim, 2);
    }
    wait(&sim, 30_000);
    let first = uses(&sim, 5)[0].1;
    let party = all_of(&sim, Who::Party);
    party.iter().position(|it| it.id == first).unwrap()
}

/// 167 of the 202 times that the player and somebody else had a condition, the player got rid of it first. Else it was nearly by
/// chance.
#[test]
fn heroes_cure_the_player_first_and_else_anybody() {
    assert!((0..20).all(|seed| cured_first(true, seed) == 0));
    let of_heroes: Vec<_> = (0..40).map(|seed| cured_first(false, seed)).collect();
    let second = of_heroes.iter().filter(|it| **it == 2).count();
    let third = of_heroes.iter().filter(|it| **it == 3).count();
    assert!(second > 8 && third > 8, "{of_heroes:?}");
}

/// Shatter Hex "will prioritize targets with foes in range", https://wiki.guildwars.com/wiki/Shatter_Hex. With the skill ready recorded
/// heroes began it within 2 s for 28% of 601 hexes on somebody without a foe nearby, and for 52% of 149 with one. Remove Hex is for
/// hexes only, and was as quick for both.
#[test]
fn heroes_take_a_moment_to_notice_a_hex_that_harms_no_foe_when_it_goes() {
    let within = |foe_at: f32, shatters: bool, time: u64| {
        let waits = (0..100).map(|seed| {
            let hex = on_party(1, SkillKind::Hex, Stay::new(LONG));
            let mut deeds = vec![Deed::new(Does::RemoveHex, To::Target)];
            if shatters {
                let foes = To::FoesAround {
                    range: 252.0,
                    with_target: true,
                    most: None,
                };
                deeds.push(Deed::new(Does::Damage(1, None), foes));
            }
            let removes = skill(5, SkillKind::Spell, Aim::Ally, deeds).recharge(LONG);
            let foe = foe(foe_at, 0.0).moves(Moves::Never);
            let sim = party([foe], member([hex]), [member([removes])], seed);
            use_skill(&sim, 1);
            wait(&sim, 15_000);
            let (hexed, removed) = (uses(&sim, 1), uses(&sim, 5));
            removed.first().map_or(LONG, |it| it.0 - hexed[0].0)
        });
        waits.filter(|it| *it <= ms(time)).count()
    };
    let (soon, at_last) = (within(900.0, true, 2_500), within(900.0, true, 15_000));
    assert!(soon < 40 && at_last > 80, "{soon} {at_last}");
    let with_foe = within(150.0, true, 2_500);
    assert!(with_foe > 80, "{with_foe}");
    let only_hexes = within(900.0, false, 2_500);
    assert!(only_hexes > 80, "{only_hexes}");
}

/// Of 348 recorded Remove Hex 90 were for minions, and simulated heroes used as many for them as for the party when they saw their hexes
/// as quickly.
#[test]
fn heroes_leave_a_hex_on_a_minion_for_longer_than_one_on_the_party() {
    let soon = |to: To| {
        let removed = |seed: &u64| {
            let minion = Minion::new(Fighter::new(10), 400, 144.0);
            let raises = Deed::new(Does::Spawn(minion), To::Own);
            let raises = skill(2, SkillKind::Spell, Aim::Own, [raises]);
            let hex = Deed::new(Does::Leaves(Stay::new(LONG)), to);
            let hex = skill(1, SkillKind::Hex, Aim::Own, [hex]);
            let removes = Deed::new(Does::RemoveHex, To::Target);
            let removes = skill(5, SkillKind::Spell, Aim::Ally, [removes]).recharge(LONG);
            let foes = [foe(900.0, 0.0).moves(Moves::Never)];
            let sim = party(foes, member([hex, raises]), [member([removes])], *seed);
            use_skill(&sim, 2);
            wait(&sim, 1_500);
            use_skill(&sim, 1);
            wait(&sim, 5_000);
            !uses(&sim, 5).is_empty()
        };
        (0..100).filter(removed).count()
    };
    let (of_party, of_minion) = (soon(To::Party(5_000.0)), soon(To::Minions(5_000.0)));
    assert!(of_party > 70, "{of_party}");
    assert!((3..40).contains(&of_minion), "{of_minion}");
}

/// https://wiki.guildwars.com/wiki/Soul_Leech: "Unlike Backfire, the AI will cast until death while under the effects of this hex." In
/// 64 s with Backfire on them recorded heroes began no spell but Remove Hex, where 18 are usual, and ten signets, skills and rituals.
#[test]
fn heroes_stop_casting_under_backfire() {
    const BACKFIRE: u32 = 28;
    let used_under = |hex: u32| {
        let hex = on_party(hex, SkillKind::Hex, Stay::new(LONG)).recharge(LONG);
        let harms = Deed::new(Does::LoseHealth(1), To::Target);
        let signet = skill(6, SkillKind::Signet, Aim::Foe, [harms]);
        let removes = Deed::new(Does::RemoveHex, To::Target);
        let removes = skill(7, SkillKind::Spell, Aim::Ally, [removes]).recharge(LONG);
        let heroes = [[hurts(5)], [signet], [removes]].map(member);
        let sim = party([foe(900.0, 0.0)], member([hex]), heroes, 1);
        use_skill(&sim, 1);
        wait(&sim, 60_000);
        let later = |id| uses(&sim, id).iter().filter(|it| it.0 > ms(2_000)).count();
        [later(5), later(6), uses(&sim, 7).len()]
    };
    let [spells, signets, removed] = used_under(BACKFIRE);
    assert_eq!(spells, 0);
    assert!(signets > 5 && removed == 1, "{signets} {removed}");
    assert!(used_under(1)[0] > 5);
}

/// https://wiki.guildwars.com/wiki/Union: heroes use it when they have entered combat. After a skill a ritualist without Union, Shelter
/// and Displacement attacked in 11% of 98 recorded choices, and in 25% of 1,222 with one of them missing.
#[test]
fn heroes_seldom_attack_while_several_of_their_spirits_are_missing() {
    let attacks_after_signet = |rituals: u32| {
        let next = (0..400).filter_map(|seed| {
            let ritual = |id| {
                let spirit = Deed::new(Does::Summon(Spirit::new(10, LONG)), To::Own);
                skill(id, SkillKind::Ritual, Aim::Own, [spirit]).recharge(LONG)
            };
            let harms = Deed::new(Does::LoseHealth(1), To::Target);
            let signet = skill(5, SkillKind::Signet, Aim::Foe, [harms]).recharge(LONG);
            let hero = member((0..rituals).map(|it| ritual(10 + it)).chain([signet]));
            let sim = party([foe(900.0, 0.0)], member([]), [hero], seed);
            let hero = all_of(&sim, Who::Party)[1].id;
            wait(&sim, 4_000);
            let mut deeds = sim.log().into_iter().filter_map(|it| match it.what {
                Happened::Attacks { by, .. } if by == hero => Some(None),
                Happened::SkillBegun { by, skill, .. } if by == hero => Some(Some(skill.0)),
                _ => None,
            });
            let is_signet_first = deeds.next() == Some(Some(5));
            is_signet_first.then(|| deeds.next() == Some(None))
        });
        let next: Vec<_> = next.collect();
        next.iter().filter(|it| **it).count() * 100 / next.len()
    };
    let (one, three) = (attacks_after_signet(1), attacks_after_signet(3));
    assert!(three < 15 && one > 17, "{one}% {three}%");
}

/// In recordings a necromancer began 153 attacks with a weapon in its hand, and none in 397 minutes with the ashes of Protective Was
/// Kaolai.
#[test]
fn a_hero_with_ashes_in_its_hands_does_not_attack() {
    let attacks = |kind| {
        let holds = Deed::new(Does::Leaves(Stay::new(LONG)), To::Own);
        let holds = skill(5, kind, Aim::Own, [holds]).recharge(LONG);
        let sim = party([foe(900.0, 0.0)], member([]), [member([holds])], 1);
        wait(&sim, 5_000);
        assert_eq!(uses(&sim, 5).len(), 1);
        let hero = all_of(&sim, Who::Party)[1].id;
        let since = sim.log().len();
        wait(&sim, 20_000);
        let log = sim.log().into_iter().skip(since);
        let of_hero = |it: &Entry| matches!(it.what, Happened::Attacks { by, .. } if by == hero);
        log.filter(of_hero).count()
    };
    assert_eq!(attacks(SkillKind::Item), 0);
    assert!(attacks(SkillKind::Enchantment) > 5);
}

/// As "Fall Back!": all allies are faster, and those who walk are healed.
fn faster_and_healed(id: u32) -> SimSkill {
    let heals = Deed::new(Does::GainHealth(1), To::Holder).only_if(OnlyIf::HolderIs(While::Moving));
    let stay = Stay::new(ms(9_000)).gives(Gives::FasterMove(33));
    let leaves = Does::Leaves(stay.on(When::EachSecond, heals));
    let leaves = Deed::new(leaves, To::Allies(2_500.0));
    skill(id, SkillKind::Shout, Aim::Own, [leaves])
}

/// 96 of 148 recorded ones were with somebody below 80% of the health, about 3 in a minute, and there were 0.1 in a minute with more.
#[test]
fn heroes_use_a_shout_that_heals_those_who_walk_for_the_hurt_too() {
    let shouts = |part: f32, walks: bool| {
        let fast = Stay::new(LONG).gives(Gives::FasterMove(33));
        let fast = on_party(1, SkillKind::Other, fast);
        let heroes = [member([faster_and_healed(5)])];
        let sim = party([asleep(4_500.0)], member([fast]), heroes, 1);
        use_skill(&sim, 1);
        // The first time it makes everybody faster
        wait(&sim, 1_000);
        let before = uses(&sim, 5).len();
        sim.world(|world| world.set_health(world.player().unwrap().id, part));
        match walks {
            true => walk(&sim, 12),
            false => wait(&sim, 12_000),
        }
        uses(&sim, 5).len() - before
    };
    assert!(shouts(0.7, true) > 0);
    assert_eq!(shouts(0.9, true), 0);
    assert_eq!(shouts(0.7, false), 0);
}

/// Between fights 2 of 149 recorded ones of "Fall Back!" and "Incoming!" came within 0.5 s of the other one, and 6 within 1 s.
#[test]
fn heroes_do_not_use_two_shouts_for_those_who_walk_at_once() {
    let mut both = (0, 0);
    for seed in 0..40 {
        let heroes = [member([faster_and_healed(5), faster_and_healed(6)])];
        let sim = party([asleep(4_500.0)], member([]), heroes, seed);
        sim.world(|world| world.set_health(world.player().unwrap().id, 0.5));
        walk(&sim, 6);
        let (one, other) = (uses(&sim, 5), uses(&sim, 6));
        both.0 += usize::from(!one.is_empty() || !other.is_empty());
        let together = |a: Duration| other.iter().any(|b| a.abs_diff(b.0) < ms(900));
        let together = one.iter().any(|a| together(a.0));
        both.1 += usize::from(together);
    }
    assert!(both.0 > 20 && both.1 == 0, "{both:?}");
}

/// Between fights they used 3 to 6 of these in 100 s at any distance from the player up to 1,400.
#[test]
fn heroes_heal_on_their_way_to_the_player() {
    let healed = (0..20).filter(|&seed| {
        let heroes = [member([heals(5)])];
        let sim = party([asleep(4_500.0)], member([]), heroes, seed);
        sim.world(|world| world.set_health(world.player().unwrap().id, 0.5));
        walk(&sim, 4);
        !uses(&sim, 5).is_empty()
    });
    assert!(healed.count() >= 18);
}

/// https://wiki.guildwars.com/wiki/Masochism: heroes use it again when it lasts less than 4 more seconds.
#[test]
fn a_skill_can_be_used_again_before_it_ends() {
    let uses_in_62_seconds = |early: u64| {
        let stays = Deed::new(Does::Leaves(Stay::new(ms(12_000))), To::Own);
        let stays = skill(5, SkillKind::Enchantment, Aim::Own, [stays]);
        let stays = stays.renewed_before_end(ms(early));
        // A foe in reach, but no fight
        let sim = party([asleep(1_100.0)], member([]), [member([stays])], 1);
        wait(&sim, 62_000);
        uses(&sim, 5).len()
    };
    // Each time 0.25 s to use it, and until the next beat of 0.5 s: every 12.5 and 8.5 s
    assert_eq!(uses_in_62_seconds(0), 5);
    assert_eq!(uses_in_62_seconds(4_000), 8);
}

/// Of 85 recorded Shatter Hexes for one of several with foes near somebody, 89% were on the one with the most of them.
#[test]
fn a_hex_removal_that_does_damage_is_for_the_one_with_the_most_foes_beside_it() {
    let around = To::FoesAround {
        range: 240.0,
        with_target: false,
        most: None,
    };
    let shatters = [
        Deed::new(Does::RemoveHex, To::Target),
        Deed::new(Does::Damage(1, None), around),
    ];
    let shatters = skill(5, SkillKind::Spell, Aim::Ally, shatters).recharge(LONG);
    let hex = on_party(1, SkillKind::Hex, Stay::new(LONG));
    let foes = [foe(600.0, 100.0), foe(600.0, -100.0), foe(-150.0, 0.0)];
    // The second one fights hand to hand, so that it does not step back from the foes
    let heroes = [member([shatters.range(2_000.0)]), member([]).reach(100.0)];
    // It can take them long to notice the hex, so that one or the other does not come to it
    let shattered = (0..12).flat_map(|seed| {
        let sim = party(foes.clone(), member([hex.clone()]), heroes.clone(), seed);
        let send = |command| sim.send(&command).unwrap();
        for (hero, x) in [(1, 0.0), (2, 600.0)] {
            send(Command::FlagHero {
                hero: HeroIndex::new(hero).unwrap(),
                at: Some(Position::new(x, 0.0)),
            });
        }
        wait(&sim, 5_000);
        use_skill(&sim, 1);
        wait(&sim, 15_000);
        let beside = all_of(&sim, Who::Party)[2].id;
        uses(&sim, 5).into_iter().map(move |it| it.1 == beside)
    });
    let shattered: Vec<bool> = shattered.collect();
    assert!(shattered.len() >= 9, "{}", shattered.len());
    assert!(shattered.iter().all(|&it| it), "{shattered:?}");
}

/// 248 recorded uses of Empathy were all on foes of professions that fight with weapons, and the player's target was often another.
#[test]
fn heroes_look_for_a_foe_that_a_hex_against_attacks_is_good_for() {
    let harm = Deed::new(Does::Damage(1, None), To::Target);
    let stay = Stay::new(LONG).on(When::Attacks, harm);
    let hex = Deed::new(Does::Leaves(stay), To::Target);
    let hex = skill(5, SkillKind::Hex, Aim::Foe, [hex]).recharge(LONG);
    let foes = [
        foe(800.0, 0.0).profession(Profession::Elementalist),
        foe(900.0, 0.0).profession(Profession::Warrior),
    ];
    let sim = party(foes, member([]), [member([hex])], 1);
    let [first, warrior] = [0, 1].map(|it| sim.world(|world| world.foes()[it].id));
    sim.send(&Command::Attack(first)).unwrap();
    wait(&sim, 20_000);
    let hexed: Vec<_> = uses(&sim, 5).into_iter().map(|it| it.1).collect();
    assert_eq!(hexed, [warrior]);
}

/// With a foe below half of its health and Signet of Lost Souls ready, recorded heroes used it within a second.
#[test]
fn a_skill_for_weak_foes_comes_before_the_others() {
    let is_soon = |seed: &u64| {
        let gains = Deed::new(Does::Heal(1), To::Own).against([Against::HealthBelow(50)]);
        let gains = skill(5, SkillKind::Signet, Aim::Foe, [gains]).recharge(LONG);
        let others = (6..9).map(|id| hurts(id).recharge(ms(0)));
        let hero = member(others.chain([gains]));
        let sim = party([foe(900.0, 0.0)], member([]), [hero], *seed);
        wait(&sim, 5_000);
        assert!(uses(&sim, 5).is_empty());
        let weak_since = sim.world(|world| {
            world.set_health(world.foes()[0].id, 0.4);
            world.now()
        });
        wait(&sim, 5_000);
        let used = uses(&sim, 5);
        // It may just attack, which takes up to 1.75 s, and once more after a skill
        used.first().is_some_and(|it| it.0 - weak_since < ms(4_000))
    };
    // One in a hundred attacks even longer
    assert!((0..20).filter(is_soon).count() >= 18);
}

/// With a foe below half of its health and both ready, 339 recorded deeds of heroes were Signet of Lost Souls in 37% and Putrid Bile in
/// 33% of the cases, and an attack in 17%.
#[test]
fn putrid_bile_on_a_weak_foe_comes_as_soon_as_what_is_only_for_weak_foes() {
    let first = (0..200).map(|seed| {
        let gains = Deed::new(Does::Heal(1), To::Own).against([Against::HealthBelow(50)]);
        let signet = skill(5, SkillKind::Signet, Aim::Foe, [gains]);
        let others = (6..9).map(hurts).chain([signet, hurts(2058)]);
        let hero = member(others.map(|it| it.recharge(LONG)));
        let sim = party([foe(900.0, 0.0)], member([]), [hero], seed);
        sim.world(|world| world.set_health(world.foes()[0].id, 0.4));
        wait(&sim, 5_000);
        let mut log = sim.log().into_iter();
        log.find_map(|it| match it.what {
            Happened::SkillBegun { skill, .. } => Some(skill.0),
            _ => None,
        })
    });
    let first: Vec<_> = first.flatten().collect();
    let part = |id| first.iter().filter(|it| **it == id).count() * 100 / first.len();
    let (signet, bile) = (part(5), part(2058));
    assert!((35..=65).contains(&signet), "{signet}% {bile}%");
    assert!((20..=45).contains(&bile), "{signet}% {bile}%");
}

/// Of 480 recorded uses of Spirit Transfer 2 were outside of a fight.
#[test]
fn spirits_give_their_health_only_in_a_fight() {
    let is_used = |foe: Foe| {
        let costs = Deed::new(Does::LoseHealth(1), To::NearestAnySpirit);
        let heals = Deed::new(Does::Heal(1), To::Target);
        let transfer = skill(SPIRIT_TRANSFER, SkillKind::Spell, Aim::Ally, [costs, heals]);
        let spirit = Deed::new(Does::Summon(Spirit::new(10, LONG)), To::Own);
        let spirit = skill(1, SkillKind::Ritual, Aim::Own, [spirit]);
        let sim = party([foe], member([spirit]), [member([transfer])], 1);
        use_skill(&sim, 1);
        wait(&sim, 1_000);
        sim.world(|world| world.set_health(world.player().unwrap().id, 0.5));
        wait(&sim, 10_000);
        !uses(&sim, SPIRIT_TRANSFER).is_empty()
    };
    assert!(is_used(foe(900.0, 0.0)));
    assert!(!is_used(asleep(4_500.0)));
}

/// What the player does once to a hero, and for whom a second hero then uses a skill first.
fn helped_first(deeds: Vec<Deed>, helps: SimSkill, seed: u64) -> usize {
    let does = skill(1, SkillKind::Other, Aim::OtherAlly, deeds);
    let heroes = [member([helps.recharge(LONG)]), member([]), member([])];
    let sim = party([foe(900.0, 0.0)], member([does]), heroes, seed);
    let last = all_of(&sim, Who::Party)[3].id;
    let slot = SkillSlot::new(1).unwrap();
    let target = Some(last);
    sim.send(&Command::UseSkill { slot, target }).unwrap();
    wait(&sim, 30_000);
    let first = uses(&sim, MEND_BODY_AND_SOUL)[0].1;
    let party = all_of(&sim, Who::Party);
    party.iter().position(|it| it.id == first).unwrap()
}

/// 54 of 55 recorded cures were for the one with the most of them, and none of 22 for the player who had fewer than somebody else.
#[test]
fn heroes_first_cure_whoever_has_the_most_conditions() {
    for seed in 0..20 {
        let ill = |condition| Does::Leaves(Stay::condition(condition, LONG));
        let deeds = vec![
            Deed::new(ill(Condition::Weakness), To::Party(2_500.0)),
            Deed::new(ill(Condition::Blind), To::Target),
        ];
        let cures = Deed::new(Does::RemoveConditions, To::Target);
        let cures = skill(
            MEND_BODY_AND_SOUL,
            SkillKind::Spell,
            Aim::OtherAlly,
            [cures],
        );
        assert_eq!(helped_first(deeds, cures, seed), 3);
    }
}

/// 28 of 28 recorded Remove Hex were for the player while others had hexes too, 4 of them while somebody had more than the player.
#[test]
fn heroes_first_take_a_hex_off_the_player() {
    let mut removed = 0;
    for seed in 0..20 {
        let more = Deed::new(Does::Leaves(Stay::new(LONG)), To::Target);
        let more = skill(2, SkillKind::Hex, Aim::OtherAlly, [more]);
        let more = more.activation(ms(0)).aftercast(ms(0));
        let all = on_party(1, SkillKind::Hex, Stay::new(LONG)).activation(ms(0));
        let player = member([all, more]);
        let takes = [Deed::new(Does::RemoveHex, To::Target)];
        let takes = skill(5, SkillKind::Spell, Aim::Ally, takes).recharge(LONG);
        let sim = party(
            [foe(900.0, 0.0)],
            player,
            [member([takes]), member([])],
            seed,
        );
        let party = all_of(&sim, Who::Party);
        let slot = SkillSlot::new(2).unwrap();
        let target = Some(party[2].id);
        sim.send(&Command::UseSkill { slot, target }).unwrap();
        wait(&sim, 50);
        use_skill(&sim, 1);
        wait(&sim, 15_000);
        let (hexed, used) = (uses(&sim, 1)[0].0, uses(&sim, 5));
        // Now and then it begins before there is a second hex
        if let Some((at, whom)) = used.first().filter(|it| it.0 > hexed + ms(300)) {
            assert_eq!(*whom, party[0].id, "{at:?}");
            removed += 1;
        }
    }
    assert!(removed > 10, "{removed}");
}

/// With one of the party hurt and another one ill, 79 of 84 recorded uses of Mend Body and Soul were for the one with the condition.
#[test]
fn heroes_first_heal_whoever_has_a_condition() {
    for seed in 0..20 {
        let ill = Does::Leaves(Stay::condition(Condition::Weakness, LONG));
        let hurts = Does::LoseHealth(MUCH / 2);
        let deeds = vec![Deed::new(ill, To::Target), Deed::new(hurts, To::Own)];
        let mends = [Does::Heal(1), Does::RemoveConditions].map(|it| Deed::new(it, To::Target));
        let mends = skill(MEND_BODY_AND_SOUL, SkillKind::Spell, Aim::OtherAlly, mends);
        assert_eq!(helped_first(deeds, mends, seed), 3);
    }
}

/// https://wiki.guildwars.com/wiki/Rejuvenation: heroes use it "so long as at least one party member in earshot needs healing".
#[test]
fn heroes_wait_for_somebody_hurt_with_rejuvenation() {
    let is_used = |part| {
        let spirit = Deed::new(Does::Summon(Spirit::new(10, LONG)), To::Own);
        let spirit = skill(2204, SkillKind::Ritual, Aim::Own, [spirit]);
        let sim = party([foe(900.0, 0.0)], member([]), [member([spirit])], 1);
        sim.world(|world| world.set_health(world.player().unwrap().id, part));
        wait(&sim, 10_000);
        !uses(&sim, 2204).is_empty()
    };
    assert!(is_used(0.7));
    assert!(!is_used(1.0));
}

/// How often a hero uses a ritual within some seconds after the spirit of its first one has been put so far away from everybody. A foe is
/// near all the time.
fn made_again(id: u32, away: f32, health: f32, seconds: u64, seed: u64) -> usize {
    let spirit = Deed::new(Does::Summon(Spirit::new(10, LONG)), To::Own);
    let ritual = skill(id, SkillKind::Ritual, Aim::Own, [spirit]).recharge(ms(0));
    let sim = party([foe(900.0, 0.0)], member([]), [member([ritual])], seed);
    sim.world(|world| world.set_health(world.player().unwrap().id, 0.7));
    while uses(&sim, id).is_empty() {
        wait(&sim, 100);
    }
    let made = all_of(&sim, Who::Spirit);
    sim.world(|world| {
        world.put(made[0].id, Position::new(0.0, away));
        world.set_health(world.player().unwrap().id, health);
    });
    wait(&sim, seconds * 1_000);
    uses(&sim, id).len() - 1
}

/// https://wiki.guildwars.com/wiki/Rejuvenation: "If party members move out of earshot range of the spirit and are still in need of
/// healing, the hero will recast it."
#[test]
fn heroes_use_rejuvenation_again_for_the_hurt_that_it_does_not_reach() {
    let is_made_again = |away, health| made_again(2204, away, health, 10, 1) > 0;
    assert!(is_made_again(1_300.0, 0.7));
    assert!(!is_made_again(800.0, 0.7));
    assert!(!is_made_again(1_300.0, 1.0));
}

/// With a foe near and the last spirit up, recorded heroes made Union, Shelter and Displacement again 4 to 8 times in 100 s while it was
/// 2,200 to 2,500 away, 17 to 26 times from there on, and never closer.
#[test]
fn heroes_sometimes_make_a_spirit_again_before_they_are_out_of_its_reach() {
    let made = |away: f32| -> usize {
        let again = (0..20).map(|seed| made_again(5, away, 1.0, 5, seed));
        again.filter(|&it| it > 0).count()
    };
    let (near, early, far) = (made(2_000.0), made(2_350.0), made(2_700.0));
    assert_eq!(near, 0);
    assert!(0 < early && early < far, "{early} and {far}");
    assert!(far > 15, "{far}");
}

/// A spell takes as long as it says, whenever the last one was over: 520 of 1,439 recorded Spirit Siphons took 0.2 s, and most others
/// were within 0.02 s of it.
#[test]
fn each_spell_of_a_hero_takes_its_whole_time() {
    let spell = hurts(5).activation(ms(370)).recharge(ms(0));
    let sim = party([foe(900.0, 0.0)], member([]), [member([spell])], 1);
    wait(&sim, 60_000);
    let log = sim.log();
    let begun = log
        .iter()
        .filter(|it| matches!(it.what, Happened::SkillBegun { .. }));
    let begun: Vec<_> = begun.map(|it| it.at).collect();
    let used = uses(&sim, 5);
    assert!(used.len() > 10);
    for (begun, (used, _)) in begun.iter().zip(used) {
        assert_eq!(used - *begun, ms(370));
    }
}

/// How many uses of this skill, which stays on the party for a second, come while the hero rests from another one, and how many there are.
fn uses_while_resting(id: u32, skill: SimSkill) -> (usize, usize) {
    let stay = Deed::new(Does::Leaves(Stay::new(ms(1_000))), To::Party(2_500.0));
    let skill = skill.does(SkillKind::Other, Aim::Own, [stay]);
    let hero = member([
        hurts(5).recharge(ms(0)),
        skill.energy(0).recharge(ms(2_000)),
    ]);
    let sim = party([foe(900.0, 0.0)], member([]), [hero], 1);
    wait(&sim, 60_000);
    let others = uses(&sim, 5);
    let is_during_rest = |at: Duration| {
        let mut before = others.iter().rev().filter(|it| it.0 <= at);
        before.next().is_some_and(|it| at - it.0 < ms(700))
    };
    let uses = uses(&sim, id);
    let during = uses.iter().filter(|it| is_during_rest(it.0)).count();
    (during, uses.len())
}

/// https://wiki.guildwars.com/wiki/Shout: they can be used during other skills. After those half of the recorded "Stand Your Ground!"
/// came within 0.5 s, and their aftercast is 0.75 s.
#[test]
fn heroes_shout_while_they_rest_from_a_skill() {
    let shout = SimSkill::new(6, Effect::Nothing).activation(ms(0));
    let (during, all) = uses_while_resting(6, shout.aftercast(ms(0)));
    assert!(during > 5, "{during} of {all}");
}

/// The simulation broke off here, because the rest from the last skill was not over yet.
#[test]
fn heroes_get_energy_while_they_rest_from_a_skill() {
    let uses_with = |seed| {
        let gains = Deed::new(Does::GainEnergy(10), To::Own);
        let stance = skill(6, SkillKind::Stance, Aim::Own, [gains]);
        let stance = stance.activation(ms(0)).aftercast(ms(0)).energy(0);
        let costly = hurts(5).energy(10).recharge(ms(0));
        let hero = member([costly, stance.recharge(ms(2_000))]);
        let sim = party([foe(900.0, 0.0)], member([]), [hero], seed);
        wait(&sim, 60_000);
        uses(&sim, 6).len()
    };
    let all: usize = (1..=6).map(uses_with).sum();
    assert!(all > 10, "{all}");
}

/// https://wiki.guildwars.com/wiki/Aftercast_delay: "All skills without an activation time" have none, although the game's numbers give
/// Soul Twisting one. Asuran Scan and Burning Shield have it. In recordings Soul Twisting came 0.3 s after the end of a ritual.
#[test]
fn skills_without_a_time_to_cast_have_no_delay_either() {
    let uses = |id| {
        let real = SimSkill::real(SkillId(id), 12, Effect::Nothing);
        uses_while_resting(id, real.unwrap())
    };
    let (during, all) = uses(1240);
    assert!(during > 5, "{during} of {all}");
    for with_delay in [2208, 2415] {
        let (during, all) = uses(with_delay);
        assert!(during == 0 && all > 5, "{with_delay}: {during} of {all}");
    }
}

/// In recordings 97% of the skills of heroes went on against the last foe of the player while it used something on itself.
#[test]
fn heroes_keep_to_the_last_foe_of_the_player() {
    let summons = skill(1, SkillKind::Other, Aim::Own, []).activation(ms(10_000));
    let foes = [foe(700.0, 0.0), foe(900.0, 0.0)];
    let hero = member([hurts(5).recharge(ms(0))]);
    let since = (0..6).flat_map(|seed| {
        let heroes = [hero.clone()];
        let sim = party(foes.clone(), member([summons.clone()]), heroes, seed);
        let further = sim.world(|world| world.foes()[1].id);
        sim.send(&Command::Attack(further)).unwrap();
        wait(&sim, 5_000);
        use_skill(&sim, 1);
        wait(&sim, 1_000);
        let before = uses(&sim, 5).len();
        wait(&sim, 8_000);
        let since = uses(&sim, 5).split_off(before);
        since.into_iter().map(move |it| it.1 == further)
    });
    let since: Vec<bool> = since.collect();
    assert!(since.len() > 8 && since.iter().all(|&it| it), "{since:?}");
}

/// Bots call each new target before they do anything to it. Of 1,418 recorded attacks of heroes 24 were on the foe of a skill of the player
/// while the one that it had attacked lived. Once that one was dead, 604 of 728 were on the foe of the last skill, and 64 on the next one.
#[test]
fn heroes_leave_the_foe_of_the_player_for_a_called_one_only_when_it_is_dead() {
    let foes = [foe(700.0, 300.0), foe(700.0, -300.0), foe(900.0, 0.0)];
    let short = hurts(1).activation(ms(500));
    let heroes = [member([]), member([])];
    let sim = party(foes, member([short]), heroes, 1);
    let ids: Vec<_> = all_of(&sim, Who::Foe).iter().map(|it| it.id).collect();
    let heroes: Vec<_> = all_of(&sim, Who::Party)[1..]
        .iter()
        .map(|it| it.id)
        .collect();
    // Whom heroes attack in 6 s, once their attacks from before are over
    let attacked = || {
        wait(&sim, 2_000);
        let from = sim.world(|world| world.now());
        wait(&sim, 6_000);
        let log = sim.log().into_iter().filter(|it| it.at >= from);
        let on = log.filter_map(|it| match it.what {
            Happened::Attacks { by, target } if heroes.contains(&by) => target,
            _ => None,
        });
        on.collect::<Vec<_>>()
    };
    let only = |id: AgentId| {
        let all = attacked();
        assert!(all.len() >= 3 && all.iter().all(|&it| it == id), "{all:?}");
    };
    // Nobody fights yet
    sim.send(&Command::CallTarget(ids[0])).unwrap();
    only(ids[0]);
    sim.send(&Command::Attack(ids[1])).unwrap();
    only(ids[1]);
    sim.send(&Command::CallTarget(ids[2])).unwrap();
    only(ids[1]);
    // The player stands and does nothing more
    sim.send(&Command::CancelAction).unwrap();
    sim.world(|world| world.kill(ids[1]));
    only(ids[2]);
}

/// A party with so many heroes, whose player walks to the right for so long.
fn after_walk(heroes: usize, time: u64) -> (Position, Vec<Position>) {
    let heroes = (0..heroes).map(|_| member([]));
    let sim = party([asleep(-4_500.0)], member([]), heroes, 1);
    let to = Position::new(288.0 * time as f32 / 1_000.0, 0.0);
    sim.send(&Command::Move(to)).unwrap();
    wait(&sim, time);
    let party = all_of(&sim, Who::Party);
    let heroes = party[1..].iter().map(|it| it.position).collect();
    (party[0].position, heroes)
}

/// The places of recorded heroes around a standing player: three beside each other, 100 apart, the player in the middle of the second row,
/// and the last row with one place free on its right. With fewer heroes the last places are free.
#[test]
fn heroes_stand_in_a_grid_around_the_player() {
    let grid = [(1, 0), (1, -1), (1, 1), (0, 1), (0, -1), (-1, 0), (-1, 1)];
    for number in [3, 5, 7] {
        let heroes = (0..number).map(|_| member([]));
        let sim = party([asleep(-4_500.0)], member([]), heroes, 1);
        sim.send(&Command::Move(Position::new(1_000.0, 0.0)))
            .unwrap();
        wait(&sim, 12_000);
        let party = all_of(&sim, Who::Party);
        let player = party[0].position;
        let mut free = grid[..number].to_vec();
        for hero in &party[1..] {
            let (x, y) = (hero.position.x - player.x, hero.position.y - player.y);
            // They stop up to 25 before their place
            let near = |&(ahead, left): &(i32, i32)| {
                (x - ahead as f32 * 100.0).hypot(y - left as f32 * 100.0) < 30.0
            };
            let place = free.iter().position(near);
            assert!(place.is_some(), "{number} heroes: {x} {y}, free {free:?}");
            free.remove(place.unwrap());
        }
    }
}

/// Recorded heroes kept their places in the grid in the first seconds, three lines of them, 70 from each other in the middle. Later all of
/// them came closer and closer to a line 100 left of the way of the player.
#[test]
fn heroes_leave_the_grid_when_the_player_walks_on() {
    let lines = |heroes: &[Position]| {
        let on = |line: f32| heroes.iter().any(|it| (it.y - line).abs() < 40.0);
        [100.0, 0.0, -100.0].map(on)
    };
    let (_, heroes) = after_walk(7, 2_000);
    assert_eq!(lines(&heroes), [true; 3], "{heroes:?}");
    let (player, heroes) = after_walk(7, 9_000);
    assert_eq!(lines(&heroes), [true, false, false], "{heroes:?}");
    assert!(heroes.iter().all(|it| it.x < player.x - 200.0));
}

/// Recorded heroes with a place in the middle or on the right still made for the left one when the player walked on after a stop of up to a
/// second, 38% to 42% of them, and 4% for the right one. When it had stood longer, more went for the right one.
#[test]
fn heroes_go_back_to_the_grid_only_after_a_second() {
    let on_the_right = |stood: u64| {
        let heroes = (0..7).map(|_| member([]));
        let sim = party([asleep(-4_500.0)], member([]), heroes, 1);
        let walk = |to: f32| sim.send(&Command::Move(Position::new(to, 0.0))).unwrap();
        walk(288.0 * 9.0);
        wait(&sim, 9_000 + stood);
        walk(6_000.0);
        wait(&sim, 1_200);
        let party = all_of(&sim, Who::Party);
        party[1..].iter().filter(|it| it.position.y < 40.0).count()
    };
    assert_eq!(on_the_right(700), 0);
    assert!(on_the_right(2_500) >= 4);
}

/// Recorded heroes behind a walking player made for a line 100 left of its way. Those that had been more than 1,400 away made for the way
/// itself, 53% of them, and for the left line 14%.
#[test]
fn a_hero_left_behind_goes_straight_to_the_player() {
    let left_of_the_way = |stays: u64| {
        let sim = party([asleep(-4_500.0)], member([]), [member([])], 1);
        let send = |command| sim.send(&command).unwrap();
        let hero = HeroIndex::new(1).unwrap();
        let at = Some(Position::new(0.0, 0.0));
        send(Command::FlagHero { hero, at });
        send(Command::Move(Position::new(6_000.0, 0.0)));
        wait(&sim, stays);
        send(Command::FlagHero { hero, at: None });
        wait(&sim, 6_000);
        all_of(&sim, Who::Party)[1].position.y
    };
    // 288 a second
    assert!(left_of_the_way(4_000) > 50.0);
    assert!(left_of_the_way(6_000) < 10.0);
}

/// 73% of the times between two recorded skills that began after their heroes had stood or walked were whole multiples of 0.5 s.
#[test]
fn a_standing_hero_begins_in_the_common_beat() {
    let hero = member([heals(5).recharge(ms(0))]);
    let sim = party([asleep(-4_500.0)], member([]), [hero], 1);
    let player = all_of(&sim, Who::Party)[0].id;
    let hurt = |part| sim.world(|world| world.set_health(player, part));
    // Somebody is hurt at moments that have nothing to do with the beat
    for time in [2_130, 2_270, 2_390, 2_440, 2_160, 2_310] {
        wait(&sim, time);
        hurt(0.4);
        wait(&sim, 700);
        hurt(1.0);
    }
    let begun: Vec<_> = uses(&sim, 5).into_iter().map(|it| it.0).collect();
    let fits = |it: &Duration| (*it - begun[0]).as_millis().is_multiple_of(500);
    assert!(begun.len() >= 5 && begun.iter().all(fits), "{begun:?}");
}

/// The player walks in legs of half a second, 145 long, so where it stops depends on where it began. With this it stops anywhere.
fn part_of_leg(seed: u64) -> f32 {
    (seed % 10) as f32 * 14.5
}

/// The player walks this far, and then to a foe so far from its start until its own attack reaches it. Returns how far from the foe the
/// player and the five heroes are 3 s after it has stopped.
fn rest_beside_a_foe(walks: f32, foe: f32, reach: f32, seed: u64) -> (f32, Vec<f32>) {
    let hero = || member([hurts(5).range(range::exact::SPELL)]).reach(range::exact::SPELL);
    let player = member([]).reach(reach);
    let sim = party([asleep(foe)], player, (0..5).map(|_| hero()), seed);
    let there = Position::new(walks, 0.0);
    sim.send(&Command::Move(there)).unwrap();
    while all_of(&sim, Who::Party)[0].position.distance_to(there) > 1.0 {
        wait(&sim, 100);
    }
    let foe = &all_of(&sim, Who::Foe)[0];
    sim.send(&Command::Attack(foe.id)).unwrap();
    wait(&sim, 100);
    while all_of(&sim, Who::Party)[0].velocity != (0.0, 0.0) {
        wait(&sim, 100);
    }
    wait(&sim, 3_000);
    let party = all_of(&sim, Who::Party).into_iter();
    let far: Vec<f32> = party
        .map(|it| it.position.distance_to(foe.position))
        .collect();
    (far[0], far[1..].to_vec())
}

/// Recorded heroes on their way to a player that has stopped beside a foe did not hesitate one by one: when one of them began, 75% of the
/// others that walked near it with a foe in reach began in the same beat, and 16% in the next. So they stand together where they were.
#[test]
fn heroes_on_their_way_begin_as_soon_as_the_player_stops_beside_a_foe() {
    let far: Vec<f32> = (0..20)
        .flat_map(|seed| rest_beside_a_foe(3_000.0, 4_000.0, 1_000.0, seed).1)
        .collect();
    // In one beat they walk 144, and some have a foe in reach a moment before the player stands. Their places are 900 to 1,100 from it
    let at_once = |it: &&f32| **it > range::exact::SPELL - 200.0;
    let at_once = far.iter().filter(at_once).count();
    assert!(far.len() == 100 && at_once >= 55, "{at_once} {far:?}");
}

/// Of recorded heroes that began with a foe within 5 s after a stop of the player, 7% were more than 130 nearer to it than the player. They
/// follow the player to their place, and do not go straight to the foe that it has chosen.
#[test]
fn heroes_go_to_their_place_before_they_go_to_a_foe() {
    let ahead = |seed| {
        let foe = 2_600.0 + part_of_leg(seed);
        let (player, heroes) = rest_beside_a_foe(500.0, foe, range::exact::SPELL, seed);
        let ahead = heroes.into_iter().filter(|it| *it < player - 130.0);
        ahead.count()
    };
    let ahead: usize = (0..60).map(ahead).sum();
    // Of 300 it would be 21
    assert!(ahead <= 5, "{ahead}");
}

/// When the first recorded hero began with a foe while the player walked or had just stopped, 88% of 159 others that walked with a foe in
/// reach stood 0.3 s later. They stop as one group, and not one after the other.
#[test]
fn heroes_stop_together_when_the_first_of_them_begins_with_a_foe() {
    let others = |seed| {
        let hero = || member([hurts(5).range(range::exact::SPELL)]).reach(range::exact::SPELL);
        let player = member([]).reach(1_000.0);
        let foe = asleep(4_000.0 + part_of_leg(seed));
        let sim = party([foe], player, (0..5).map(|_| hero()), seed);
        let foe = all_of(&sim, Who::Foe).remove(0);
        sim.send(&Command::Attack(foe.id)).unwrap();
        let begins = |it: &Entry| matches!(it.what, Happened::SkillBegun { .. });
        let mut before = Vec::new();
        while !sim.log().iter().any(begins) {
            before = all_of(&sim, Who::Party);
            wait(&sim, 100);
        }
        wait(&sim, 300);
        let after = all_of(&sim, Who::Party);
        let walks = |it: &Agent| it.velocity != (0.0, 0.0);
        let is_near = |it: &Agent| it.position.distance_to(foe.position) <= range::exact::SPELL;
        let others = before.iter().zip(&after).skip(1);
        let others = others.filter(|(before, _)| walks(before) && is_near(before));
        others.map(|(_, after)| walks(after)).collect::<Vec<_>>()
    };
    let others: Vec<_> = (0..30).flat_map(others).collect();
    let stand = others.iter().filter(|walks| !**walks).count();
    assert!(
        others.len() >= 100 && stand * 10 >= others.len() * 8,
        "{stand} of {}",
        others.len()
    );
}

/// Half of 251 recorded heroes whose next foe was 1,200 to 1,300 from a standing player, and out of their own reach, walked 300 or more and
/// rested 115 nearer to it than the player. They did not turn to their places on the way.
#[test]
fn heroes_in_a_fight_go_straight_to_the_next_foe() {
    let ahead = |seed| {
        let hero = || member([hurts(5).range(range::exact::SPELL)]).reach(range::exact::SPELL);
        let foes = [asleep(-1_400.0), asleep(1_200.0)];
        let sim = party(
            foes,
            member([]).reach(1_500.0),
            (0..5).map(|_| hero()),
            seed,
        );
        for foe in all_of(&sim, Who::Foe) {
            sim.send(&Command::Attack(foe.id)).unwrap();
            wait(&sim, 10_000);
        }
        let party = all_of(&sim, Who::Party).into_iter();
        party.filter(|it| it.position.x > 60.0).count()
    };
    let ahead: usize = (0..10).map(ahead).sum();
    assert!(ahead >= 30, "{ahead} of 50");
}

/// The way of recorded heroes behind a walking player: half of them were within 60 of another one, and most went left behind it. When
/// they stand, they are 100 apart.
#[test]
fn heroes_walk_in_a_bunch_left_behind_the_player() {
    let heroes = || (0..6).map(|_| member([]));
    let sim = party([asleep(-4_500.0)], member([]), heroes(), 1);
    sim.send(&Command::Move(Position::new(3_000.0, 0.0)))
        .unwrap();
    wait(&sim, 6_000);
    let party = all_of(&sim, Who::Party);
    let player = party[0].position;
    let heroes: Vec<_> = party[1..].iter().map(|it| it.position).collect();
    let next = |at: &Position| {
        let others = heroes.iter().filter(|it| *it != at);
        others
            .map(|it| at.distance_to(*it))
            .fold(f32::MAX, f32::min)
    };
    let close = heroes.iter().filter(|it| next(it) < 60.0).count();
    let behind_left = |at: &&Position| at.x < player.x && at.y > player.y;
    let behind_left = heroes.iter().filter(behind_left).count();
    assert!(close >= 3 && behind_left >= 4, "{player:?} {heroes:?}");
}

/// After a skill, with Spiritual Pain and Mistrust ready too, 50% of 847 recorded deeds were Unnatural Signet with a hex on the target,
/// and 26% of 210 without one. The wiki says that heroes do not look at that: https://wiki.guildwars.com/wiki/Unnatural_Signet
#[test]
fn heroes_use_unnatural_signet_more_on_a_foe_with_a_hex() {
    let part = |has_hex: bool| {
        let hex = Deed::new(Does::Leaves(Stay::new(LONG)), To::Target);
        let hex = skill(1, SkillKind::Hex, Aim::Foe, [hex]).recharge(LONG);
        let at_any_time = |id| hurts(id).recharge(ms(0));
        let hero = member([934, 6, 7].map(at_any_time));
        let sim = party([foe(900.0, 0.0)], member([hex]), [hero], 1);
        if has_hex {
            let slot = SkillSlot::new(1).unwrap();
            let target = Some(sim.world(|world| world.foes()[0].id));
            sim.send(&Command::UseSkill { slot, target }).unwrap();
        }
        wait(&sim, 5_000);
        let signets = uses(&sim, 934).len();
        wait(&sim, 600_000);
        let others = uses(&sim, 6).len() + uses(&sim, 7).len();
        let signets = uses(&sim, 934).len() - signets;
        signets as f32 / (signets + others) as f32
    };
    let (with, without) = (part(true), part(false));
    assert!(with > 0.45 && without < 0.4, "{with} {without}");
}

/// "Fall Back!" with somebody hurt who walks came after 2 to 3 s at any distance from the player, and without a stop.
#[test]
fn heroes_far_behind_the_player_shout_and_walk_on() {
    let shout = faster_and_healed(5).activation(ms(0)).aftercast(ms(0));
    let shout = shout.recharge(ms(4_000)).range(1_000.0);
    let sim = party([asleep(-4_500.0)], member([]), [member([shout])], 1);
    let send = |command| sim.send(&command).unwrap();
    let hero = HeroIndex::new(1).unwrap();
    let at = Some(Position::new(0.0, 0.0));
    send(Command::FlagHero { hero, at });
    send(Command::Move(Position::new(2_000.0, 0.0)));
    wait(&sim, 9_000);
    let own = all_of(&sim, Who::Party)[1].id;
    sim.world(|world| world.set_health(own, 0.7));
    send(Command::FlagHero { hero, at: None });
    let place = || all_of(&sim, Who::Party)[1].position.x;
    let mut last = place();
    let before = uses(&sim, 5).len();
    for _ in 0..12 {
        wait(&sim, 250);
        assert!(place() > last, "it stands at {last}");
        last = place();
    }
    assert!(uses(&sim, 5).len() > before);
}

/// The player with these skills, near a foe that it has attacked.
fn in_a_fight(skills: impl IntoIterator<Item = SimSkill>, seed: u64) -> Sim {
    let sim = party([foe(500.0, 0.0)], member(skills), [], seed);
    let foe = all_of(&sim, Who::Foe)[0].id;
    sim.send(&Command::Attack(foe)).unwrap();
    wait(&sim, 3_000);
    sim
}

fn use_on_foe(sim: &Sim, slot: u8) {
    let slot = SkillSlot::new(slot).unwrap();
    let target = Some(all_of(sim, Who::Foe)[0].id);
    sim.send(&Command::UseSkill { slot, target }).unwrap();
}

fn ritual(id: u32) -> SimSkill {
    let spirit = Deed::new(Does::Summon(Spirit::new(10, LONG)), To::Own);
    skill(id, SkillKind::Ritual, Aim::Own, [spirit])
}

/// Recorded: from the end of the cast to that of the movement it took 0.75 s with Channeled Strike and Painful Bond, 0.52 s with Summon
/// Spirits and 0.22 to 0.31 s with six of seven rituals. The bot sends nothing before that.
#[test]
fn the_player_still_looks_like_casting_after_the_end_of_a_skill() {
    let looks = |used: SimSkill| {
        let sim = in_a_fight([used], 1);
        use_on_foe(&sim, 1);
        let ended = |it: &Entry| matches!(it.what, Happened::SkillUsed { .. });
        for _ in 0..500 {
            if sim.log().iter().any(ended) {
                break;
            }
            wait(&sim, 10);
        }
        let end = sim.log().into_iter().find(ended).unwrap().at;
        let is_casting = || sim.world(|world| world.player().unwrap().is_casting());
        while is_casting() && sim.now() < end + ms(3_000) {
            wait(&sim, 10);
        }
        sim.now() - end
    };
    let about = |time: Duration, wanted| time >= ms(wanted) && time <= ms(wanted + 20);
    let summon = looks(hurts(1).poses(ms(520)));
    assert!(about(summon, 520), "{summon:?}");
    let ritual = looks(ritual(1).poses(ms(240)));
    assert!(about(ritual, 240), "{ritual:?}");
    // Never longer than the aftercast
    let strike = looks(hurts(1).poses(ms(2_000)));
    assert!(about(strike, 750), "{strike:?}");
}

/// The next skill is sent while the last one still has its aftercast. After 71% of 1,900 recorded Summon Spirits the player had begun an
/// attack before it, and half of the skills stopped that within 0.04 s. After 250 rituals it had not in 84%, and the skill began at once.
#[test]
fn a_skill_that_waits_for_the_last_one_begins_right_after_it_and_mostly_stops_an_attack() {
    let begin_after = |slot: u8, seed| {
        let sim = in_a_fight([hurts(1), ritual(2), hurts(3)], seed);
        let from = sim.now();
        use_on_foe(&sim, slot);
        wait(&sim, 400);
        use_on_foe(&sim, 3);
        wait(&sim, 3_000);
        let player = sim.world(|world| world.player().unwrap().id);
        let log = sim.log().into_iter().filter(|it| it.at >= from);
        let used = |it: &Entry| matches!(it.what, Happened::SkillUsed { .. });
        let rest: Vec<_> = log.skip_while(|it| !used(it)).collect();
        let begins = |it: &Entry| matches!(it.what, Happened::SkillBegun { .. });
        let next = rest.iter().position(begins).unwrap();
        let attacks = rest[..next]
            .iter()
            .filter(|it| matches!(it.what, Happened::Attacks { by, .. } if by == player));
        (attacks.count(), rest[next].at - rest[0].at)
    };
    let mut attacks = 0;
    for seed in 0..40 {
        let after_spell = begin_after(1, seed);
        let after_ritual = begin_after(2, seed);
        for (_, later) in [after_spell, after_ritual] {
            assert!((ms(750)..=ms(800)).contains(&later), "{seed}: {later:?}");
        }
        assert_eq!(after_ritual.0, 0, "{seed}");
        attacks += after_spell.0;
    }
    assert!((20..=36).contains(&attacks), "{attacks}");
}

/// After 86% of 870 recorded Signets of Spirits the player attacked again by itself as soon as the aftercast was over, and after 97% of
/// Painful Bonds. After rituals it did not.
#[test]
fn without_a_command_the_player_attacks_again_after_a_signet_but_not_after_a_ritual() {
    let attacks_after = |used: SimSkill| {
        let sim = in_a_fight([used], 1);
        let from = sim.now();
        use_on_foe(&sim, 1);
        wait(&sim, 3_000);
        let player = sim.world(|world| world.player().unwrap().id);
        let log = sim.log().into_iter().filter(|it| it.at >= from);
        let used = |it: &Entry| matches!(it.what, Happened::SkillUsed { .. });
        let mut rest = log.skip_while(|it| !used(it));
        let end = rest.next().unwrap().at;
        let attack =
            rest.find(|it| matches!(it.what, Happened::Attacks { by, .. } if by == player));
        attack.map(|it| it.at - end)
    };
    let signet = attacks_after(skill(1, SkillKind::Signet, Aim::Own, []));
    assert!(signet.is_some_and(|it| it <= ms(800)), "{signet:?}");
    assert_eq!(attacks_after(ritual(1)), None);
}

/// 82% of 330 recorded Summon Spirits were followed by an attack 0.94 s after their beginning, with a staff that takes 1.75 s. So the time
/// of the attack that they broke off did not have to end first.
#[test]
fn an_attack_that_a_quick_skill_breaks_off_does_not_delay_the_next_one() {
    let quick = skill(1, SkillKind::Spell, Aim::Own, []).activation(ms(250));
    let sim = in_a_fight([quick], 1);
    let player = sim.world(|world| world.player().unwrap().id);
    let attacks = || {
        let log = sim.log().into_iter();
        log.filter(|it| matches!(it.what, Happened::Attacks { by, .. } if by == player))
            .map(|it| it.at)
            .collect::<Vec<_>>()
    };
    let before = attacks().len();
    while attacks().len() == before && sim.now() < ms(10_000) {
        wait(&sim, 10);
    }
    let begun = sim.now();
    use_on_foe(&sim, 1);
    wait(&sim, 3_000);
    let next = attacks()[before + 1] - begun;
    assert!((ms(1_000)..=ms(1_100)).contains(&next), "{next:?}");
}

/// 18 of 24 recorded attacks on a foe just out of range began after a way of half a second, however far it was. The skill that the bot
/// sent 0.15 s after the attack began at once if the foe was in range by then: 34 of 67 ways were 50 to 70 long.
#[test]
fn the_player_walks_for_half_a_second_before_it_looks_again_whether_a_foe_is_in_range() {
    let way = |away: f32, seed: u64, then_uses: bool| {
        let sim = party([asleep(away)], member([hurts(1)]), [], seed);
        let foe = all_of(&sim, Who::Foe)[0].id;
        sim.send(&Command::Attack(foe)).unwrap();
        if then_uses {
            wait(&sim, 300);
            use_on_foe(&sim, 1);
        }
        wait(&sim, 2_500);
        sim.world(|world| world.player().unwrap().position.x)
    };
    // At 290 a second, with a reach of 1,000
    for seed in 0..5 {
        for (away, wanted) in [(1_010.0, 145.0), (1_140.0, 145.0), (1_200.0, 290.0)] {
            let way = way(away, seed, false);
            assert!((way - wanted).abs() <= 6.0, "{seed}: {away}: {way}");
        }
        let way = way(1_050.0, seed, true);
        assert!((way - 87.0).abs() <= 6.0, "{seed}: {way}");
    }
}

/// A player that walks up to foes sends an attack every 0.15 s. Recorded ones took effect 0.03 s after they were sent, though the pauses of
/// the bot, which have the ping in them, were as long as with a ping of 0.05 s.
#[test]
fn commands_can_take_less_than_the_ping() {
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let sim = Scenario::new(map)
        .ping(ms(50))
        .commands_take(ms(20), ms(20));
    let sim = sim.start();
    assert_eq!(sim.ping(), Ok(ms(50)));
    sim.send(&Command::Move(Position::new(500.0, 0.0))).unwrap();
    let is_moving = || sim.world(|world| world.player().unwrap().is_moving());
    wait(&sim, 10);
    assert!(!is_moving());
    wait(&sim, 20);
    assert!(is_moving());
}

/// From an attack of the player to a skill that the bot sent one pause later it was 0.13 to 0.19 s in recordings, so commands do not all take
/// equally long.
#[test]
fn each_command_can_take_another_time() {
    let takes = |seed: u64| {
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let sim = Scenario::new(map).seed(seed);
        let sim = sim.commands_take(ms(0), ms(50)).start();
        sim.send(&Command::Move(Position::new(500.0, 0.0))).unwrap();
        while !sim.world(|world| world.player().unwrap().is_moving()) {
            wait(&sim, 10);
        }
        sim.now()
    };
    let all: Vec<_> = (0..100).map(takes).collect();
    // A step of the simulation is 10 ms
    assert!(all.iter().all(|it| *it <= ms(60)), "{all:?}");
    for (from, to) in [(0, 20), (20, 40), (40, 60)] {
        let within = |it: &&Duration| ms(from) < **it && **it <= ms(to);
        let part = all.iter().filter(within).count();
        assert!((20..=60).contains(&part), "{from}: {part}");
    }
}

/// The recorded player used the same skill again 0.02 to 0.04 s later than a bot does that sees at once when it is ready.
#[test]
fn a_skill_can_show_as_ready_a_little_late() {
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let player = member([hurts(5).recharge(ms(2_000))]);
    let sim = Scenario::new(map.foe(asleep(500.0))).player(player);
    let sim = sim.shows_ready_after(ms(30)).start();
    let is_ready = || sim.skillbar(Member::Player).unwrap().slots[0].recharged;
    assert!(is_ready());
    use_on_foe(&sim, 1);
    while is_ready() {
        wait(&sim, 10);
    }
    while uses(&sim, 5).is_empty() {
        wait(&sim, 10);
    }
    let (used, _) = uses(&sim, 5)[0];
    while !is_ready() {
        wait(&sim, 10);
    }
    assert_eq!(sim.now() - used, ms(2_030));
}

/// With 33% faster attacks a staff takes 1.1725 s, recorded 1.175 s. Rounded up to a step of 0.01 s each time it would be 1.18 s.
#[test]
fn attacks_of_the_player_do_not_get_later_with_each_one() {
    let staff = Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_173));
    let player = Character::new().health(MUCH).reach(1_000.0).fighter(staff);
    let sim = party([asleep(500.0)], player, [], 1);
    let foe = all_of(&sim, Who::Foe)[0].id;
    sim.send(&Command::Attack(foe)).unwrap();
    wait(&sim, 50_000);
    let attacks = sim.log().into_iter().filter_map(|it| match it.what {
        Happened::Attacks { by: AgentId(1), .. } => Some(it.at),
        _ => None,
    });
    let attacks: Vec<_> = attacks.collect();
    let time = attacks[40] - attacks[0];
    assert!((ms(46_910)..=ms(46_930)).contains(&time), "{time:?}");
}

/// Recorded skills of the bot after 30 of its pauses did not all begin at the same time, but spread over a whole pause.
#[test]
fn the_ping_changes_every_few_seconds() {
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let sim = Scenario::new(map).ping(ms(50)).ping_varies(ms(5)).start();
    let mut seen = Vec::new();
    for _ in 0..50 {
        wait(&sim, 5_000);
        seen.push(sim.ping().unwrap());
    }
    let (least, most) = (seen.iter().min().unwrap(), seen.iter().max().unwrap());
    assert!((ms(45)..ms(48)).contains(least), "{least:?}");
    assert!((ms(52)..=ms(55)).contains(most), "{most:?}");
}

/// 30 pauses of the bot, each 0.1 s and a ping of 0.05 s, took 4.63 s in recordings instead of 4.5 s.
#[test]
fn a_sleep_can_last_a_little_longer_than_asked() {
    let after_1000 = |longer: u64| {
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let sim = Scenario::new(map).sleeps_longer(ms(longer)).start();
        for _ in 0..1_000 {
            wait(&sim, 50);
        }
        sim.now()
    };
    assert_eq!(after_1000(0), ms(50_000));
    let longer = after_1000(3);
    assert!((ms(51_400)..=ms(51_600)).contains(&longer), "{longer:?}");
}

/// Of 210 recorded attacks right after a skill on another foe than the last attacked one, 209 went to the old one while it lived. If it had
/// died during the skill, the player began no attack by itself: the next came 1.0 s later than otherwise, after the next command.
#[test]
fn after_a_skill_on_somebody_else_the_player_goes_on_with_its_foe() {
    let next = |dies: Option<usize>, walks: bool| {
        let foes = [foe(700.0, 300.0), foe(700.0, -300.0)];
        let slow = hurts(1).activation(ms(2_000));
        let sim = party(foes, member([slow]), [], 1);
        let ids: Vec<_> = all_of(&sim, Who::Foe).iter().map(|it| it.id).collect();
        sim.send(&Command::Attack(ids[0])).unwrap();
        wait(&sim, 3_000);
        if walks {
            sim.send(&Command::Move(Position::new(100.0, 0.0))).unwrap();
            wait(&sim, 1_000);
        }
        let slot = SkillSlot::new(1).unwrap();
        let target = Some(ids[1]);
        sim.send(&Command::UseSkill { slot, target }).unwrap();
        wait(&sim, 1_000);
        if let Some(which) = dies {
            sim.world(|world| world.kill(ids[which]));
        }
        wait(&sim, 4_000);
        let log = sim.log();
        let is_over = |it: &Happened| {
            matches!(
                it,
                Happened::SkillUsed { .. } | Happened::SkillFailed { .. }
            )
        };
        let used = log.iter().position(|it| is_over(&it.what));
        let player = sim.world(|world| world.player().unwrap().id);
        let next = log[used.unwrap()..].iter().find_map(|it| match it.what {
            Happened::Attacks { by, target } if by == player => target,
            _ => None,
        });
        next.map(|id| id == ids[0])
    };
    assert_eq!(next(None, false), Some(true));
    assert_eq!(next(Some(0), false), None);
    assert_eq!(next(Some(1), false), Some(true));
    // Whoever is told to walk gives up its attack
    assert_eq!(next(None, true), Some(false));
}

/// While the last hit on its foe came in the first quarter of its attack, the recorded player began the next one at once in 135 of 149 cases.
/// Otherwise it waited for the usual time, in 205 of 213.
#[test]
fn an_attack_that_was_not_let_go_before_its_target_died_costs_no_time() {
    let gap = |after: u64| {
        let sim = party([foe(500.0, 0.0), foe(600.0, 200.0)], member([]), [], 1);
        let player = sim.world(|world| world.player().unwrap().id);
        let ids: Vec<_> = all_of(&sim, Who::Foe).iter().map(|it| it.id).collect();
        let attacks = || {
            let log = sim.log().into_iter();
            let own =
                log.filter(|it| matches!(it.what, Happened::Attacks { by, .. } if by == player));
            own.map(|it| it.at).collect::<Vec<_>>()
        };
        sim.send(&Command::Attack(ids[0])).unwrap();
        while attacks().len() < 3 {
            wait(&sim, 10);
        }
        wait(&sim, after);
        dies(&sim, ids[0]);
        sim.send(&Command::Attack(ids[1])).unwrap();
        wait(&sim, 3_000);
        let times = attacks();
        (times[3] - times[2], times[2] - times[1])
    };
    let (early, _) = gap(100);
    assert!((ms(370)..ms(450)).contains(&early), "{early:?}");
    let (late, usual) = gap(900);
    assert_eq!(late, usual);
}

/// With the last foe of the player dead and no new one, 54% of the attacks of recorded heroes went to the nearest other foe, and most to the
/// one that another hero had chosen. They began 0.25 to 1.0 s after the death.
#[test]
fn heroes_choose_a_foe_by_themselves_when_that_of_the_player_has_died() {
    let (mut nearest, mut same, mut times) = (0, 0, Vec::new());
    let runs = 40;
    for seed in 0..runs {
        let foes = [
            foe(500.0, 0.0),
            foe(600.0, 200.0),
            foe(750.0, -200.0),
            foe(800.0, 300.0),
        ];
        let sim = party(foes, member([]), [member([]), member([])], seed);
        let ids: Vec<_> = all_of(&sim, Who::Foe).iter().map(|it| it.id).collect();
        sim.send(&Command::Attack(ids[0])).unwrap();
        wait(&sim, 6_000);
        let died = dies(&sim, ids[0]);
        wait(&sim, 3_000);
        let player = sim.world(|world| world.player().unwrap().id);
        let mut first = HashMap::new();
        for it in sim.log().into_iter().filter(|it| it.at > died) {
            if let Happened::Attacks { by, target } = it.what
                && by != player
                && target.is_some_and(|it| ids[1..].contains(&it))
                && all_of(&sim, Who::Party).iter().any(|it| it.id == by)
            {
                first.entry(by).or_insert((target, it.at - died));
            }
        }
        let first: Vec<_> = first.into_values().collect();
        assert_eq!(first.len(), 2, "{seed}");
        nearest += first.iter().filter(|it| it.0 == Some(ids[1])).count();
        same += usize::from(first[0].0 == first[1].0);
        times.extend(first.iter().map(|it| it.1));
    }
    let part = nearest as f32 / (2 * runs) as f32;
    assert!((0.3..0.75).contains(&part), "{part}");
    assert!(same * 2 > runs as usize, "{same}");
    assert!(times.iter().all(|it| *it >= ms(90)), "{times:?}");
    times.sort();
    assert!(
        (ms(300)..ms(900)).contains(&times[times.len() / 2]),
        "{times:?}"
    );
}

/// With the foe of the player dead, 1,250 recorded attacks and skills of heroes were on foes that had fought already or were hurt, and 4 on
/// others, also with both near them.
#[test]
fn heroes_leave_a_foe_alone_that_has_not_joined_the_fight() {
    for seed in 0..10 {
        // It has noticed them, but reaches nobody
        let waits = foe(600.0, 0.0).reach(100.0);
        let heroes = (0..3).map(|_| member([hurts(5)]));
        let sim = party([waits, foe(900.0, 0.0)], member([]), heroes, seed);
        wait(&sim, 10_000);
        let foes: Vec<_> = all_of(&sim, Who::Foe).iter().map(|it| it.id).collect();
        let on = |foe| {
            let log = sim.log().into_iter();
            log.filter(|it| match it.what {
                Happened::Attacks { target, .. } => target == Some(foe),
                Happened::SkillBegun { target, .. } => target == foe,
                _ => false,
            })
            .count()
        };
        assert_eq!(on(foes[0]), 0);
        assert!(on(foes[1]) > 10);
    }
}

/// Of 2,414 recorded heroes that began a fight with a skill, 100 did it with Mistrust. Then no foe has done anything yet, and the target of the
/// player is the only one that they go for.
#[test]
fn heroes_begin_a_fight_with_a_hex_that_waits_for_spells() {
    let waits = Stay::new(LONG).on(
        When::Uses(Which::Spells),
        Deed::new(Does::Damage(1, None), To::Holder),
    );
    let mistrust = Deed::new(Does::Leaves(waits), To::Target);
    let mistrust = skill(5, SkillKind::Hex, Aim::Foe, [mistrust]);
    let slow = hurts(1).activation(ms(1_000));
    let sleeps = asleep(900.0).skill(slow);
    let sim = party([sleeps], member([]), [member([mistrust])], 1);
    call(&sim);
    wait(&sim, 3_000);
    assert_eq!(uses(&sim, 5).len(), 1);
}

/// Recorded mesmers and necromancers attacked after 37% of their skills, but only 16% of 2,487 began a fight with an attack.
#[test]
fn heroes_begin_a_fight_with_a_skill_more_often_than_they_go_on_with_one() {
    let begins_with_attack = |seed: &u64| {
        let hero = member([hurts(5), heals(1).recharge(LONG)]);
        let sim = party([asleep(900.0)], member([]), [hero], *seed);
        // Its last deed was a skill
        let hurt = all_of(&sim, Who::Party)[0].id;
        sim.world(|world| world.set_health(hurt, 0.4));
        wait(&sim, 3_000);
        assert_eq!(uses(&sim, 1).len(), 1);
        call(&sim);
        wait(&sim, 2_000);
        let attacks =
            |it: &Entry| matches!(it.what, Happened::Attacks { by, .. } if by != AgentId(1));
        let attack = sim.log().iter().find(|it| attacks(it)).map(|it| it.at);
        let skill = uses(&sim, 5).first().map(|it| it.0);
        attack.is_some_and(|attack| skill.is_none_or(|skill| attack < skill))
    };
    let part = (0..1_000).filter(begins_with_attack).count() as f32 / 1_000.0;
    assert!((0.1..0.3).contains(&part), "{part}");
}

/// After 677 recorded attacks with nothing in the 4 s before it, the first skill came within 0.75 s in 21% and within 1.2 s in 78%. It does not
/// matter how far the hero had to walk for the attack.
#[test]
fn a_hero_that_begins_with_an_attack_thinks_of_a_skill_about_a_second_later() {
    let first_skill = |seed: u64| {
        let away = [900.0, 1_100.0, 1_300.0][seed as usize % 3];
        // It has used a skill before, and does not think of an attack else
        let hero = member([hurts(5), heals(1).recharge(LONG)]);
        let sim = party([asleep(away)], member([]), [hero], seed);
        let hurt = all_of(&sim, Who::Party)[0].id;
        sim.world(|world| world.set_health(hurt, 0.4));
        wait(&sim, 8_000);
        call(&sim);
        wait(&sim, 4_000);
        let begins = sim.log().into_iter().filter(|it| match it.what {
            Happened::Attacks { by, .. } => by != AgentId(1),
            Happened::SkillBegun { by, skill, .. } => by != AgentId(1) && skill.0 == 5,
            _ => false,
        });
        let mut begins = begins.map(|it| (it.at, matches!(it.what, Happened::Attacks { .. })));
        let (attack, is_attack) = begins.next()?;
        let (next, is_other_attack) = begins.next()?;
        (is_attack && !is_other_attack).then(|| next - attack)
    };
    let all: Vec<_> = (0..2_000).filter_map(first_skill).collect();
    let part =
        |most: u64| all.iter().filter(|it| **it < ms(most)).count() as f32 / all.len() as f32;
    let (soon, second) = (part(750), part(1_250));
    assert!(all.len() > 60, "{}", all.len());
    assert!(
        (0.1..=0.4).contains(&soon) && (0.68..=0.95).contains(&second),
        "{soon} {second}"
    );
}

/// Of 353 recorded attacks of heroes after the player had attacked somebody else 96% were on the new one, and 10 of 520 after it had used a
/// skill on somebody else, as long as the last one was alive.
#[test]
fn heroes_follow_an_attack_of_the_player_and_not_a_skill() {
    let slow = hurts(1).activation(ms(5_000));
    let foes = [foe(700.0, 300.0), foe(700.0, -300.0)];
    // How many attacks of the heroes in this time after the player began were on the new one, and all of them
    let follow = |command: &dyn Fn(AgentId) -> Command, from: Duration, to: Duration| {
        let (mut new, mut all) = (0, 0);
        for seed in 0..10 {
            let hero = member([]);
            let heroes = [hero.clone(), hero];
            let sim = party(foes.clone(), member([slow.clone()]), heroes, seed);
            let ids: Vec<_> = all_of(&sim, Who::Foe).iter().map(|it| it.id).collect();
            sim.send(&Command::Attack(ids[0])).unwrap();
            wait(&sim, 5_000);
            sim.send(&command(ids[1])).unwrap();
            wait(&sim, 6_000);
            let player = sim.world(|world| world.player().unwrap().id);
            let heroes = all_of(&sim, Who::Party).into_iter().map(|it| it.id);
            let heroes: Vec<_> = heroes.filter(|id| *id != player).collect();
            let log = sim.log();
            let begun = log.iter().find(|it| match it.what {
                Happened::Attacks { by, target } => by == player && target == Some(ids[1]),
                Happened::SkillBegun { by, .. } => by == player,
                _ => false,
            });
            let begun = begun.unwrap().at;
            for it in log {
                if let Happened::Attacks { by, target } = it.what
                    && heroes.contains(&by)
                    && (begun + from..begun + to).contains(&it.at)
                {
                    all += 1;
                    new += usize::from(target == Some(ids[1]));
                }
            }
        }
        assert!(all >= 5, "{all}");
        new as f32 / all as f32
    };
    let attack = |id| Command::Attack(id);
    let use_first = |id| Command::UseSkill {
        slot: SkillSlot::new(1).unwrap(),
        target: Some(id),
    };
    assert!(follow(&attack, ms(1_800), ms(4_900)) > 0.9);
    assert_eq!(follow(&use_first, ms(0), ms(4_900)), 0.0);
}

/// While the last foe that the player had attacked lived, 24 of 1,418 recorded attacks of heroes were on another one that the player had used
/// a skill on, but not attacked yet. If it had walked there it was 2 of 23.
#[test]
fn heroes_stay_with_the_last_foe_until_the_player_really_attacks_another_one() {
    let (mut on_old, mut on_new) = (0, 0);
    for seed in 0..10 {
        let heroes = [member([]), member([])];
        let foes = [foe(300.0, 900.0), foe(1_700.0, 0.0)];
        let slow = hurts(1).activation(ms(5_000));
        let sim = party(foes, member([slow]), heroes, seed);
        let ids: Vec<_> = all_of(&sim, Who::Foe).iter().map(|it| it.id).collect();
        let player = sim.world(|world| world.player().unwrap().id);
        sim.send(&Command::Attack(ids[0])).unwrap();
        wait(&sim, 5_000);
        let turns = sim.world(|world| world.now());
        // It sets out to attack the other one, and uses a skill on it as soon as it is there
        sim.send(&Command::Attack(ids[1])).unwrap();
        wait(&sim, 1_000);
        let slot = SkillSlot::new(1).unwrap();
        let target = Some(ids[1]);
        sim.send(&Command::UseSkill { slot, target }).unwrap();
        wait(&sim, 5_000);
        for it in sim.log().into_iter().filter(|it| it.at >= turns) {
            if let Happened::Attacks { by, target } = it.what {
                assert_ne!(by, player);
                on_old += usize::from(target == Some(ids[0]));
                on_new += usize::from(target == Some(ids[1]));
            }
        }
    }
    assert!(on_old >= 20 && on_new == 0, "{on_old} {on_new}");
}

/// With a healing skill ready and somebody hurt, the next act of recorded heroes was an attack 15 to 20% of the time, and 43% with nobody
/// hurt. After an attack this one almost always finds something to use, so of all it does that is less.
#[test]
fn a_healer_attacks_less_while_somebody_is_hurt() {
    let attacks_with = |health, seed| {
        let quick = |skill: SimSkill| skill.recharge(ms(500));
        let skills = [heals(SPIRIT_LIGHT), hurts(2), hurts(3), hurts(4), hurts(5)];
        let hero = member(skills.map(quick));
        let sim = party([foe(900.0, 0.0)], member([]), [hero], seed);
        for _ in 0..200 {
            sim.world(|world| world.set_health(world.player().unwrap().id, health));
            wait(&sim, 1_000);
        }
        let hero = all_of(&sim, Who::Party)[1].id;
        let log = sim.log().into_iter();
        let acts = log.filter_map(|it| match it.what {
            Happened::Attacks { by, .. } if by == hero => Some(1.0),
            Happened::SkillUsed { by, .. } if by == hero => Some(0.0),
            _ => None,
        });
        let acts: Vec<f32> = acts.collect();
        acts.iter().sum::<f32>() / acts.len() as f32
    };
    // One run alone can be 3% away from the usual
    let attacks = |health| (1..=4).map(|seed| attacks_with(health, seed)).sum::<f32>() / 4.0;
    let (dying, hurt, well) = (attacks(0.3), attacks(0.7), attacks(1.0));
    assert!(
        dying < 0.12 && hurt < 0.2 && well > 0.25,
        "{dying} {hurt} {well}"
    );
}

/// With nobody hurt, recorded ritualists with Spirit Siphon ready and less than 82% of their energy attacked next after 29% of 863 skills.
/// Those with a healing skill and any other one ready did so after 43%.
#[test]
fn a_hero_with_little_energy_gets_some_rather_than_attack() {
    let attacks_after_spell = |ready: SimSkill| {
        let next = (0..400).filter_map(|seed| {
            let costly = hurts(1).energy(500).recharge(LONG);
            let hero = member([heals(SPIRIT_LIGHT), costly, ready.clone()]);
            let sim = party([foe(900.0, 0.0)], member([]), [hero], seed);
            let hero = all_of(&sim, Who::Party)[1].id;
            wait(&sim, 5_000);
            let deeds = sim.log().into_iter().filter_map(|it| match it.what {
                Happened::Attacks { by, .. } if by == hero => Some(None),
                Happened::SkillBegun { by, skill, .. } if by == hero => Some(Some(skill.0)),
                _ => None,
            });
            let mut after = deeds.skip_while(|it| *it != Some(1)).skip(1);
            after.next().map(|next| next.is_none())
        });
        let next: Vec<bool> = next.collect();
        next.iter().filter(|it| **it).count() * 100 / next.len()
    };
    let gives = Deed::new(Does::GainEnergy(1), To::Own);
    let energy = attacks_after_spell(skill(2, SkillKind::Spell, Aim::Own, [gives]));
    let harm = attacks_after_spell(hurts(3));
    assert!(energy < 32 && harm > 38, "{energy}% {harm}%");
}

/// In recordings heroes began Power Drain for 30% of the skills that foes began near them while they had less than 70% of their energy, and
/// for 17% while they had more than 82%. For interrupts that give no energy it did not matter.
#[test]
fn heroes_with_little_energy_interrupt_more_often_for_energy() {
    let part_stopped = |gained: Option<u32>, spent: u32| {
        let stop = Deed::new(Does::Interrupt { only_spells: false }, To::Target);
        let gains = gained.map(|points| Deed::new(Does::GainEnergy(points), To::Own));
        let deeds = [Some(stop), gains].into_iter().flatten();
        let stops = skill(2, SkillKind::Spell, Aim::Foe, deeds).recharge(ms(0));
        let (mut stopped, mut begun) = (0, 0);
        // Ten seeds alone gave 50 to 60% for those with energy
        for seed in 0..40 {
            let costly = hurts(3).energy(spent).recharge(LONG);
            let slow = hurts(1).activation(ms(1_000)).recharge(ms(3_000));
            let hero = member([costly, stops.clone()]);
            let sim = party([foe(900.0, 0.0).skill(slow)], member([]), [hero], seed);
            wait(&sim, 60_000);
            let began =
                |it: &Entry| matches!(it.what, Happened::SkillBegun { skill, .. } if skill.0 == 1);
            begun += sim.log().iter().filter(|it| began(it)).count();
            stopped += uses(&sim, 2).len();
        }
        stopped * 100 / begun
    };
    let (rested, tired) = (part_stopped(Some(1), 0), part_stopped(Some(1), 700));
    assert!(rested < 60 && tired > 80, "{rested}% {tired}%");
    let (rested, tired) = (part_stopped(None, 0), part_stopped(None, 700));
    assert!(rested.abs_diff(tired) < 10, "{rested}% {tired}%");
}

/// With the called foe near the hero, 169 of 341 recorded Power Drains were on somebody else, and one of 139 Leech Signets. The wiki only
/// says that heroes hardly ever interrupt others than their target: https://wiki.guildwars.com/wiki/Hero_behavior
#[test]
fn heroes_use_only_spells_to_get_energy_from_others_than_their_target() {
    let on_another = |kind| {
        let stop = Deed::new(Does::Interrupt { only_spells: false }, To::Target);
        let gains = Deed::new(Does::GainEnergy(1), To::Own);
        let hero = member([skill(2, kind, Aim::Foe, [stop, gains])]);
        // One seed gave 4 to 16 uses of the spell
        let used = (0..4).map(|seed| {
            let slow = hurts(1).activation(ms(2_000)).recharge(ms(3_000));
            let foes = [foe(900.0, 0.0), foe(900.0, 100.0).skill(slow)];
            let sim = party(foes, member([]), [hero.clone()], seed);
            call(&sim);
            wait(&sim, 120_000);
            uses(&sim, 2).len()
        });
        used.sum::<usize>()
    };
    assert!(on_another(SkillKind::Spell) > 20);
    assert_eq!(on_another(SkillKind::Signet), 0);
}

/// Between fights Spirit Siphon followed 67% of 473 recorded uses of Life by heroes, nearly always at once, and hardly ever came later.
#[test]
fn between_fights_heroes_only_think_of_energy_right_after_a_skill() {
    let used = (0..60).map(|seed| {
        let spirit = Deed::new(Does::Summon(Spirit::new(10, LONG)), To::Own);
        let spirit = skill(1, SkillKind::Ritual, Aim::Own, [spirit]).kept_up();
        let drain = Deed::new(Does::DrainSpirit(50), To::Own);
        let drain = skill(2, SkillKind::Spell, Aim::Own, [drain]);
        let hero = member([spirit.energy(400), drain]);
        let sim = party([asleep(4_500.0)], member([]), [hero], seed);
        wait(&sim, 90_000);
        assert_eq!(uses(&sim, 1).len(), 1);
        uses(&sim, 2).len()
    });
    let used: Vec<usize> = used.collect();
    let once = used.iter().filter(|&&it| it == 1).count();
    assert!(used.iter().all(|&it| it <= 1), "{used:?}");
    assert!((28..=52).contains(&once), "{once}");
}

/// The player calls the first foe as its target.
fn call(sim: &Sim) {
    let foe = all_of(sim, Who::Foe)[0].id;
    sim.send(&Command::CallTarget(foe)).unwrap();
}

/// Kills it, and waits for the sign of its death, from which the times in the recordings count.
fn dies(sim: &Sim, id: AgentId) -> Duration {
    sim.world(|world| world.kill(id));
    let has_died = || sim.log().iter().any(|it| it.what == Happened::Died(id));
    while !has_died() {
        wait(sim, 10);
    }
    sim.now()
}

/// https://wiki.guildwars.com/wiki/Hero: heroes guard the area near a flag. https://wiki.guildwars.com/wiki/Eternal_Grove advises to let three
/// of them guard a gate while the player is at the other one.
#[test]
fn heroes_at_a_flag_far_from_the_player_fight_whoever_comes_there() {
    let fights = |foe_at: f32| {
        let fighter = Fighter::new(20).weapon((10, 10), DamageKind::Physical, ms(1_750));
        let member = || Character::new().health(100_000).fighter(fighter.clone());
        let foe = Foe::at(foe_at, 0.0).health(1_000).fighter(fighter.clone());
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(foe);
        let sim = Scenario::new(map).player(member());
        let sim = sim.hero(HeroId(1), member().reach(1_200.0)).start();
        let hero = sim.world(|world| world.heroes()[0].id);
        let at = Some(Position::new(3_000.0, 0.0));
        sim.send(&Command::FlagHero {
            hero: HeroIndex::new(1).unwrap(),
            at,
        })
        .unwrap();
        sim.world(|world| world.put(hero, Position::new(3_000.0, 0.0)));
        wait(&sim, 20_000);
        let attacks = |what: &Happened| matches!(what, Happened::Attacks { by, .. } if *by == hero);
        sim.log().iter().filter(|it| attacks(&it.what)).count()
    };
    assert!(fights(3_900.0) > 5);
    assert_eq!(fights(5_500.0), 0);
}

/// A hero that a flag led 600 away from the player, with a foe further out that both reach. The flag is gone again.
fn beside_a_foe(hero: Character, seed: u64) -> Sim {
    let sim = party([foe(1_500.0, 0.0)], member([]), [hero], seed);
    let hero = HeroIndex::new(1).unwrap();
    let at = Some(Position::new(600.0, 0.0));
    sim.send(&Command::FlagHero { hero, at }).unwrap();
    wait(&sim, 5_000);
    sim.send(&Command::FlagHero { hero, at: None }).unwrap();
    sim
}

/// Recorded heroes went back in the half second in which the last foe in their reach died in 5% of 872 cases, 33% of the others went in the
/// next half second, and 68% in the one after it.
#[test]
fn heroes_go_back_a_moment_after_the_last_foe_has_died() {
    let begins = (0..40).filter_map(|seed| {
        let sim = beside_a_foe(member([]), seed);
        let place = || all_of(&sim, Who::Party)[1].position.x;
        let before = place();
        dies(&sim, all_of(&sim, Who::Foe)[0].id);
        let mut steps = (1..=30).map(|step| {
            wait(&sim, 100);
            (step, place())
        });
        steps.find(|(_, x)| before - x > 10.0).map(|(step, _)| step)
    });
    let begins: Vec<i32> = begins.collect();
    let by = |step: i32| begins.iter().filter(|&&it| it <= step).count();
    assert!(by(2) <= 2, "{begins:?}");
    assert!((8..=32).contains(&by(8)), "{begins:?}");
    assert!(by(16) >= 38, "{begins:?}");
}

/// With a foe in reach recorded heroes with ashes in their hands went back as seldom as others: 2.1 and 2.4 times in 100 s at 250 to 400
/// from the player.
#[test]
fn a_hero_with_ashes_stays_where_it_is_while_a_foe_is_near() {
    let holds = Deed::new(Does::Leaves(Stay::new(LONG)), To::Own);
    let holds = skill(5, SkillKind::Item, Aim::Own, [holds]).recharge(LONG);
    let mut all = 0;
    let stayed = (0..60).filter(|&seed| {
        let sim = beside_a_foe(member([holds.clone()]), seed);
        // It takes them once it is in the fight, and some attack first
        let has_them = uses(&sim, 5).len() == 1;
        all += usize::from(has_them);
        wait(&sim, 3_000);
        has_them && all_of(&sim, Who::Party)[1].position.x > 500.0
    });
    let stayed = stayed.count();
    assert!(all >= 40 && stayed * 40 >= all * 34, "{stayed} of {all}");
}

/// How often one of two heroes 1,700 behind a player that walks on, all without a foe near, is healed in so many seconds.
fn heals_far_behind(health: f32, seconds: u64, seed: u64) -> usize {
    let healers = [member([heals(5)]), member([heals(5)])];
    let sim = party([asleep(-4_500.0)], member([]), healers, seed);
    let send = |command| sim.send(&command).unwrap();
    let flag = |at| {
        for hero in [1, 2] {
            let hero = HeroIndex::new(hero).unwrap();
            send(Command::FlagHero { hero, at });
        }
    };
    flag(Some(Position::new(0.0, 0.0)));
    send(Command::Move(Position::new(9_000.0, 0.0)));
    wait(&sim, 6_000);
    let own = all_of(&sim, Who::Party)[1].id;
    sim.world(|world| world.set_health(own, health));
    flag(None);
    wait(&sim, seconds * 1_000);
    uses(&sim, 5).len()
}

/// 68 to 76% of 363 recorded uses of Life up to 1,300 from the player were followed by Spirit Siphon at once, and 23% of 31 at 1,600 to
/// 2,000. It was like that for other skills too.
#[test]
fn heroes_far_behind_the_player_seldom_use_two_skills_in_a_row() {
    let in_a_row = |walks: u64| {
        let both = (0..40).filter(|&seed| {
            let healer = member([heals(5), heals(6)]);
            let sim = party([asleep(-4_500.0)], member([]), [healer], seed);
            let send = |command| sim.send(&command).unwrap();
            let hero = HeroIndex::new(1).unwrap();
            let at = Some(Position::new(0.0, 0.0));
            send(Command::FlagHero { hero, at });
            send(Command::Move(Position::new(9_000.0, 0.0)));
            wait(&sim, walks);
            let own = all_of(&sim, Who::Party)[1].id;
            sim.world(|world| world.set_health(own, 0.7));
            send(Command::FlagHero { hero, at: None });
            wait(&sim, 8_000);
            let first = |id| uses(&sim, id).first().map(|it| it.0);
            let both = first(5).zip(first(6));
            both.is_some_and(|(one, other)| one.abs_diff(other) < ms(1_200))
        });
        both.count()
    };
    let near = in_a_row(1_000);
    let far = in_a_row(6_000);
    assert!(near >= 28 && far * 2 < near, "{near} {far}");
}

/// One of nine recorded attacks and skills of heroes on another foe than that of the player went to one that stood 50 to 450 further from it
/// than they reach. For an ally they do not go that far.
#[test]
fn heroes_go_further_from_the_player_for_a_foe_than_for_an_ally() {
    let sim = party([foe(1_250.0, 0.0)], member([]), [member([])], 1);
    call(&sim);
    wait(&sim, 10_000);
    let hero = all_of(&sim, Who::Party)[1].id;
    let log = sim.log().into_iter();
    let mut attacks =
        log.filter(|it| matches!(it.what, Happened::Attacks { by, .. } if by == hero));
    assert!(attacks.next().is_some());

    let heals_at = |away: f32| {
        let sim = party([], member([]), [member([heals(1)]), member([])], 1);
        let hero = HeroIndex::new(2).unwrap();
        let at = Some(Position::new(-away, 0.0));
        sim.send(&Command::FlagHero { hero, at }).unwrap();
        wait(&sim, 8_000);
        let patient = all_of(&sim, Who::Party)[2].id;
        sim.world(|world| world.set_health(patient, 0.82));
        wait(&sim, 10_000);
        !uses(&sim, 1).is_empty()
    };
    assert!(heals_at(1_050.0));
    assert!(!heals_at(1_250.0));
}

/// More than 1,300 from the player recorded heroes used Life, Masochism and Blood of the Master 0.2 to 0.4 times in a minute. But half of
/// those who fell below 80% of their health had more again after 1 s, and nine of ten after 2.5 s, at any distance.
#[test]
fn heroes_far_behind_the_player_only_help_the_badly_hurt() {
    let count = |health, seconds| {
        let healed = (0..20).filter(|&seed| heals_far_behind(health, seconds, seed) > 0);
        healed.count()
    };
    assert!(count(0.85, 6) <= 5);
    assert!(count(0.7, 3) >= 18);
}

/// Recorded heroes 200 to 1,300 from the player without a fight used Life again within 4 s 193 of 400 times, and the other times mostly not for
/// a long time. More than 1,300 away it was 9 of 99 times, and within 300 of a player that walks 65 of 100 in the first second.
#[test]
fn heroes_renew_a_spirit_at_once_every_second_time() {
    let gaps = |away: f32| {
        let spirit = Deed::new(Does::Summon(Spirit::new(10, ms(2_000))), To::Own);
        let spirit = skill(5, SkillKind::Ritual, Aim::Own, [spirit]).kept_up();
        let heroes = [member([spirit.recharge(ms(100))])];
        let sim = party([foe(6_000.0, 0.0)], member([]), heroes, 3);
        let hero = HeroIndex::new(1).unwrap();
        let at = Some(Position::new(-away, 0.0));
        sim.send(&Command::FlagHero { hero, at }).unwrap();
        wait(&sim, 1_200_000);
        let all = uses(&sim, 5);
        let gaps = all.windows(2).map(|two| two[1].0 - two[0].0);
        gaps.collect::<Vec<_>>()
    };
    let near = gaps(500.0);
    let at_once = near.iter().filter(|&&gap| gap < ms(6_000)).count() as f32 / near.len() as f32;
    let later = near.iter().filter(|&&gap| gap > ms(12_000)).count() as f32 / near.len() as f32;
    assert!((0.35..0.75).contains(&at_once) && later > 0.1, "{near:?}");
    let far = gaps(1_600.0);
    assert!(far.len() * 3 < near.len(), "{} {}", far.len(), near.len());
    let beside = gaps(100.0);
    let at_once = beside.iter().filter(|&&gap| gap < ms(6_000)).count();
    assert!(at_once * 20 >= beside.len() * 19, "{beside:?}");
}

/// Within 18 s after a fight they used Life as soon as it was ready 100 of 120 times, 600 to 1,300 from the player too.
#[test]
fn heroes_always_renew_a_spirit_right_after_a_fight() {
    let used = |calm: u64, seed: u64| {
        let spirit = Deed::new(Does::Summon(Spirit::new(10, ms(2_000))), To::Own);
        let spirit = skill(5, SkillKind::Ritual, Aim::Own, [spirit]).kept_up();
        let heroes = [member([spirit.recharge(ms(100))])];
        let sim = party([foe(900.0, 0.0)], member([]), heroes, seed);
        let send = |command| sim.send(&command).unwrap();
        let hero = HeroIndex::new(1).unwrap();
        // It stays where it is, and the player walks away
        let at = Some(Position::new(0.0, 0.0));
        send(Command::FlagHero { hero, at });
        wait(&sim, 5_000);
        sim.world(|world| world.kill(world.foes()[0].id));
        send(Command::Move(Position::new(-900.0, 0.0)));
        wait(&sim, 4_000 + calm);
        let before = uses(&sim, 5).len();
        wait(&sim, 10_000);
        uses(&sim, 5).len() - before
    };
    let all = |calm| (0..10).map(|seed| used(calm, seed)).sum::<usize>();
    let (soon, later) = (all(0), all(90_000));
    assert!(soon > 18 && later * 3 < soon * 2, "{soon} {later}");
}

/// They used Boon of Creation at once 191 of 201 times, also 900 to 1,300 from the player.
#[test]
fn heroes_renew_boon_of_creation_at_once() {
    let effect = Deed::new(
        Does::Leaves(Stay::new(ms(5_000)).gives(Gives::FasterMove(1))),
        To::Own,
    );
    let boon = skill(1230, SkillKind::Enchantment, Aim::Own, [effect]);
    let boon = boon.kept_up().activation(ms(1_000)).recharge(ms(100));
    let sim = party([foe(6_000.0, 0.0)], member([]), [member([boon])], 3);
    let hero = HeroIndex::new(1).unwrap();
    let at = Some(Position::new(-900.0, 0.0));
    sim.send(&Command::FlagHero { hero, at }).unwrap();
    wait(&sim, 120_000);
    let all = uses(&sim, 1230);
    assert!(all.len() > 14, "{}", all.len());
}

/// "they use Shelter when the hero itself has entered combat or aggroed an enemy", https://wiki.guildwars.com/wiki/Shelter, and the same for
/// other spirits. But every foe was more than 1,500 from the hero in 32% of the first Shelters of recorded fights, and in 4% of the rituals
/// after it.
#[test]
fn heroes_far_behind_the_player_begin_only_with_shelter() {
    let shelter = 982;
    let made = |first: u32, second: u32, seed: u64| {
        let ritual = |id| {
            let spirit = Deed::new(Does::Summon(Spirit::new(10, LONG)), To::Own);
            let ritual = skill(id, SkillKind::Ritual, Aim::Own, [spirit]);
            ritual.recharge(LONG)
        };
        let heroes = [member([ritual(first), ritual(second)])];
        let foe = asleep(2_600.0 + part_of_leg(seed));
        let sim = party([foe], member([]), heroes, seed);
        let send = |command| sim.send(&command).unwrap();
        let hero = HeroIndex::new(1).unwrap();
        let at = Some(Position::new(-600.0, 0.0));
        send(Command::FlagHero { hero, at });
        send(Command::Move(Position::new(1_400.0, 0.0)));
        wait(&sim, 7_000);
        send(Command::FlagHero { hero, at: None });
        wait(&sim, 700);
        assert!(uses(&sim, first).is_empty() && uses(&sim, second).is_empty());
        send(Command::Attack(sim.world(|world| world.foes()[0].id)));
        wait(&sim, 2_500);
        [first, second].map(|id| uses(&sim, id).len())
    };
    let all: Vec<_> = (0..200).map(|seed| made(shelter, 5, seed)).collect();
    let began = all.iter().filter(|it| it[0] > 0).count();
    assert!((20..=120).contains(&began), "{began}");
    assert!(all.iter().all(|it| it[1] == 0), "{all:?}");
}

/// "Heroes will use this spirit as soon as combat has been entered", https://wiki.guildwars.com/wiki/Recuperation. In recordings heroes began
/// it 0.13 times in a second, and "Stand Your Ground!" 0.35 times, while the player fought and every foe was 1,300 to 2,500 from them. Before
/// that they seldom did, although the player was already on its way to the foe. The fourth hero stands beside the player.
#[test]
fn heroes_begin_some_skills_before_a_foe_is_in_their_reach_once_the_player_fights() {
    let (recuperation, stand_your_ground) = (981, 1589);
    let used = |reach: f32, away: f32, attacks: bool, seed: u64| {
        let spirit = Deed::new(Does::Summon(Spirit::new(10, LONG)), To::Own);
        let ritual = skill(recuperation, SkillKind::Ritual, Aim::Own, [spirit]);
        let protects = Does::Leaves(Stay::new(ms(8_000)).gives(Gives::Armor(24)));
        let protects = Deed::new(protects, To::Party(1_000.0));
        let shout = skill(stand_your_ground, SkillKind::Shout, Aim::Own, [protects]);
        let shout = shout.activation(ms(0)).aftercast(ms(0)).recharge(LONG);
        let last = vec![ritual.recharge(LONG), shout];
        let heroes = [vec![], vec![], vec![], last].map(member);
        let player = member([]).reach(reach);
        let sim = party([asleep(away)], player, heroes, seed);
        if attacks {
            let foe = sim.world(|world| world.foes()[0].id);
            sim.send(&Command::Attack(foe)).unwrap();
        }
        // The foe stays more than 1,300 away
        wait(&sim, if away > reach { 500 } else { 4_000 });
        [recuperation, stand_your_ground].map(|id| uses(&sim, id).len())
    };
    let count = |reach: f32, away: f32, attacks: bool| {
        let all = (0..30).map(|seed| used(reach, away, attacks, seed));
        let all: Vec<_> = all.collect();
        [0, 1].map(|which| all.iter().filter(|it| it[which] > 0).count())
    };
    // Of 30 it would be 12 and 23
    let [rituals, shouts] = count(1_400.0, 1_350.0, true);
    assert!((5..=20).contains(&rituals), "{rituals}");
    assert!((16..=29).contains(&shouts), "{shouts}");
    assert_eq!(count(1_400.0, 1_350.0, false), [0, 0]);
    assert_eq!(count(1_000.0, 1_480.0, true), [0, 0]);
}

/// "As soon as combat has been entered", https://wiki.guildwars.com/wiki/Recuperation: in recordings the whole party enters it in the moment
/// in which the first hero begins with a foe. Of 107 heroes with Recuperation ready and every foe out of their reach 14% began it then, and
/// of 178 with "Stand Your Ground!" 37%. Here only the first hero reaches the foe.
#[test]
fn the_whole_party_enters_combat_when_the_first_hero_begins_with_a_foe() {
    let (recuperation, stand_your_ground) = (981, 1589);
    let begins = |seed: u64| {
        let spirit = Deed::new(Does::Summon(Spirit::new(10, LONG)), To::Own);
        let ritual = skill(recuperation, SkillKind::Ritual, Aim::Own, [spirit]);
        let protects = Does::Leaves(Stay::new(ms(8_000)).gives(Gives::Armor(24)));
        let protects = Deed::new(protects, To::Party(1_000.0));
        let shout = skill(stand_your_ground, SkillKind::Shout, Aim::Own, [protects]);
        let shout = shout.activation(ms(0)).aftercast(ms(0)).recharge(LONG);
        let far = member([hurts(5).range(1_500.0).recharge(LONG)]);
        let last = member([ritual.recharge(LONG), shout]);
        let heroes = [far, member([]), member([]), last];
        let player = member([]).reach(1_500.0);
        let sim = party([asleep(1_400.0)], player, heroes, seed);
        let foe = sim.world(|world| world.foes()[0].id);
        sim.send(&Command::Attack(foe)).unwrap();
        wait(&sim, 5_000);
        let begun = |wanted: u32| {
            sim.log().into_iter().find_map(|it| match it.what {
                Happened::SkillBegun { skill, .. } if skill.0 == wanted => Some(it.at),
                _ => None,
            })
        };
        let first = begun(5).unwrap();
        [recuperation, stand_your_ground].map(|id| begun(id) == Some(first))
    };
    // 1,500 seeds gave 27% shouts, but 100 of them only 21
    let all: Vec<_> = (0..400).map(begins).collect();
    let [rituals, shouts] = [0, 1].map(|which| all.iter().filter(|it| it[which]).count());
    assert!((20..=100).contains(&rituals), "{rituals}");
    assert!((88..=200).contains(&shouts), "{shouts}");
}

/// Two streets 800 apart are joined only at their left end, 3,000 away. The foe on the other one is 150 out of the reach of the hero, but
/// no way of less than 6,000 leads there. In a simulated run heroes walked 2,900 away from a player that stood, because of such a foe.
#[test]
fn heroes_do_not_leave_the_player_for_a_foe_behind_a_wall() {
    let street = "####################";
    let place = Position::new(3_000.0, 100.0);
    for skills in [vec![], vec![hurts(1).range(700.0)]] {
        let ground = Ground::drawn(&[street, "#", "#", "#", street]);
        let map = Map::explorable(MapId(1), place).ground(ground);
        let map = map.foe(foe(3_000.0, 950.0));
        let hero = member(skills).reach(700.0);
        let scenario = Scenario::new(map).player(member([]));
        let sim = scenario.hero(HeroId(1), hero).seed(1).start();
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let hero = session.party().unwrap().heroes[0].agent.unwrap();
        let foe = sim.world(|world| world.foes()[0].id);
        session.send(Command::Attack(foe)).unwrap();
        for _ in 0..100 {
            wait(&sim, 200);
            let place = session.agent(hero).unwrap().unwrap().position;
            let away = sim.world(|world| world.player().unwrap().position.distance_to(place));
            assert!(away < 700.0, "{away}");
        }
    }
}

/// https://wiki.guildwars.com/wiki/Union: heroes use it once they have entered combat or aggroed a foe themselves. In recordings a
/// ritualist without a foe in reach used it 0.3 times in a minute behind a walking player, and 2 to 2.6 times with one. The fourth hero
/// stands beside the player, who shoots at a foe 1,330 away.
#[test]
fn heroes_use_what_is_only_for_fights_once_a_foe_is_near_themselves() {
    let made = |x: f32| {
        let spirit = Deed::new(Does::Summon(Spirit::new(10, LONG)), To::Own);
        let ritual = skill(5, SkillKind::Ritual, Aim::Own, [spirit]).recharge(LONG);
        let heroes = [vec![], vec![], vec![], vec![ritual]].map(member);
        let sim = party([foe(x, 0.0)], member([]).reach(1_400.0), heroes, 1);
        let foe = sim.world(|world| world.foes()[0].id);
        sim.send(&Command::Attack(foe)).unwrap();
        wait(&sim, 10_000);
        uses(&sim, 5).len()
    };
    assert_eq!(made(1_330.0), 0);
    assert_eq!(made(1_100.0), 1);
}

/// The foe has made a spirit and died. The hero stands beside the player. In recordings 1.4% of the attacks of heroes behind a walking
/// player were on a spirit that the player did not attack.
#[test]
fn heroes_leave_a_spirit_of_a_foe_alone_when_the_player_walks_on() {
    let attacks = |walks: bool, seed: u64| {
        let spirit = Deed::new(Does::Summon(Spirit::new(10, LONG)), To::Own);
        let ritual = skill(1, SkillKind::Ritual, Aim::Own, [spirit]).recharge(LONG);
        // The hero attacks the foe by then
        let ritual = ritual.activation(ms(1_500));
        let foe = foe(500.0, 0.0).skill(ritual);
        let sim = party([foe], member([]), [member([])], seed);
        while uses(&sim, 1).is_empty() {
            wait(&sim, 100);
        }
        dies(&sim, sim.world(|world| world.foes()[0].id));
        let since = sim.now();
        if walks {
            let away = Command::Move(Position::new(0.0, -1_200.0));
            sim.send(&away).unwrap();
        }
        wait(&sim, 3_500);
        let hero = all_of(&sim, Who::Party)[1].id;
        let log = sim.log().into_iter().filter(|it| it.at > since);
        log.filter(|it| matches!(it.what, Happened::Attacks { by, .. } if by == hero))
            .count()
    };
    assert_eq!((0..20).map(|seed| attacks(true, seed)).sum::<usize>(), 0);
    assert!((0..20).all(|seed| attacks(false, seed) > 0));
}

/// How far a hero has walked when it uses its first skill, with a range of 1,000, and how far inside of that range the foe is then. The
/// foe was 1,000 to 1,250 from the player.
fn first_way(speed: f32, seed: u64) -> (f32, f32) {
    let at = Position::new(1_000.0 + 2.5 * (seed % 240) as f32, 0.0);
    let foe = Foe::at(at.x, at.y)
        .health(MUCH)
        .reach(100.0)
        .notices(5_000.0);
    let foe = foe.fighter(unarmed().speed(speed));
    let sim = party([foe], member([]), [member([hurts(1)])], seed);
    call(&sim);
    let begun = || {
        let mut log = sim.log().into_iter();
        log.any(|it| matches!(it.what, Happened::SkillBegun { .. }))
    };
    let place = |who| all_of(&sim, who).pop().unwrap().position;
    let from = place(Who::Party);
    for _ in 0..1_000 {
        if begun() {
            break;
        }
        wait(&sim, 10);
    }
    let to = place(Who::Party);
    let inside = 1_000.0 - to.distance_to(place(Who::Foe));
    (from.distance_to(to), inside)
}

/// Recorded heroes walked for 0.5 or 1 s for a skill, and hardly ever anything between. At the usual speed that is 144 or 288 far.
#[test]
fn heroes_look_only_every_half_second_whether_they_are_near_enough() {
    let ways: Vec<_> = (0..100).map(|seed| first_way(0.0, seed)).collect();
    for (far, _) in &ways {
        let legs = far / 144.0;
        assert!((legs - legs.round()).abs() < 0.05, "{far}");
    }
    assert!(ways.iter().any(|it| it.0 > 100.0));
    // They set out from up to 1,000 and end within 940, so 60 to 204 inside. One in ten goes on after that
    let inside: Vec<_> = ways
        .iter()
        .filter(|it| it.0 > 100.0)
        .map(|it| it.1)
        .collect();
    assert!(inside.iter().all(|it| *it > 55.0));
    let at_once = inside.iter().filter(|it| **it < 210.0).count() as f32 / inside.len() as f32;
    assert!((0.8..1.0).contains(&at_once), "{at_once}");
}

/// A foe that comes towards them at the same speed is 288 nearer after each half second, not 144. So they end 60 to 348 inside of the range.
#[test]
fn heroes_end_their_ways_closer_to_a_foe_that_comes_towards_them() {
    let inside = |speed| {
        // Few of the nearest have to walk at all, and 240 of them alone gave 40 to 85 more
        let ways = (0..1_200).map(|seed| first_way(speed, seed));
        let ways: Vec<_> = ways.filter(|it| it.0 > 100.0).map(|it| it.1).collect();
        ways.iter().sum::<f32>() / ways.len() as f32
    };
    let (stands, comes) = (inside(0.0), inside(288.0));
    // 132 after the last leg that is needed, and 0.11 more legs
    assert!((120.0..180.0).contains(&stands), "{stands}");
    // 88 more if both began their ways at all distances alike, and up to 160
    assert!((55.0..160.0).contains(&(comes - stands)), "{comes}");
}

/// Of 219 recorded heroes that were hurt after Blood is Power, with another one tired, 18% used it again as the next thing, and 7% of 252
/// simulated ones that healed first.
#[test]
fn a_hurt_hero_does_not_always_heal_before_it_gives_energy() {
    let gives_first = |seed: &u64| {
        let arrows = Stay::new(ms(10_000)).gives(Gives::EnergyPips(6.0));
        let gift = Deed::new(Does::Leaves(arrows), To::Target);
        let gift = skill(119, SkillKind::Enchantment, Aim::OtherAlly, [gift]);
        let hero = member([gift, heals(20), heals(21), heals(22)]);
        let sim = party([foe(900.0, 0.0)], member([]), [hero], *seed);
        call(&sim);
        let hero = all_of(&sim, Who::Party)[1].id;
        sim.world(|world| {
            world.set_health(hero, 0.6);
            world.set_energy(300.0);
        });
        wait(&sim, 10_000);
        let first = |id| uses(&sim, id).first().map(|it| it.0);
        let heals = [20, 21, 22].into_iter().filter_map(first).min();
        first(119).is_some_and(|gift| heals.is_none_or(|heals| gift < heals))
    };
    let part = (0..200).filter(gives_first).count() as f32 / 200.0;
    assert!((0.13..0.3).contains(&part), "{part}");
}

/// https://wiki.guildwars.com/wiki/Hero_behavior: "Shift+click a skill in the hero control panel to disable it"
#[test]
fn a_hero_leaves_out_a_skill_that_is_switched_off() {
    let second = SkillSlot::new(2).unwrap();
    let hero = member([hurts(1), hurts(2)]).disabled(second);
    let sim = party([foe(500.0, 0.0)], member([]), [hero], 1);
    let first = all_of(&sim, Who::Foe)[0].id;
    sim.send(&Command::Attack(first)).unwrap();
    wait(&sim, 20_000);
    let used = |wanted| {
        let mut log = sim.log().into_iter();
        log.any(|it| matches!(it.what, Happened::SkillUsed { skill, .. } if skill.0 == wanted))
    };
    assert!(used(1));
    assert!(!used(2));
}
