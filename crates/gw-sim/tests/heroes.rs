//! What heroes do by themselves: which skill, for whom, and how soon. Numbers without a link are from recordings.

#![allow(clippy::unwrap_used)]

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
    let is_used = |id, part, foe| {
        let sim = party([foe], member([]), [member([heals(id)])], 1);
        sim.world(|world| world.set_health(world.player().unwrap().id, part));
        wait(&sim, 10_000);
        !uses(&sim, id).is_empty()
    };
    let fights = || foe(900.0, 0.0);
    for (id, below, foe) in [
        (MEND_BODY_AND_SOUL, 0.905, asleep(4_500.0)),
        (MEND_BODY_AND_SOUL, 0.805, fights()),
        (SPIRIT_LIGHT, 0.855, fights()),
        (SPIRIT_TRANSFER, 0.805, fights()),
    ] {
        assert!(is_used(id, below - 0.02, foe.clone()), "{id}");
        assert!(!is_used(id, below + 0.02, foe), "{id}");
    }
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

/// 494 of 497 recorded uses on a minion were on one with less than 70%, and 483 of them while the whole party had more than 95%. They
/// come once in about a minute. https://wiki.guildwars.com/wiki/Spirit_Light: heroes do not use that on minions.
#[test]
fn heroes_heal_a_hurt_minion_now_and_then_while_the_party_is_well() {
    let often = heals_minion(MEND_BODY_AND_SOUL, 0.6, false);
    assert!((3..=20).contains(&often), "{often}");
    assert_eq!(heals_minion(MEND_BODY_AND_SOUL, 0.8, false), 0);
    assert_eq!(heals_minion(SPIRIT_LIGHT, 0.6, false), 0);
    let less = heals_minion(MEND_BODY_AND_SOUL, 0.6, true);
    assert!(less < often, "{less} of {often}");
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

/// With the skill ready, 29% of 348 recorded hexes were taken off within 2.5 s from the beginning of the hex spell, 47% within 4 s, and
/// 63% within 15 s. The others ended before, or somebody else did it.
#[test]
fn heroes_take_a_moment_to_notice_a_hex() {
    let hex = || on_party(1, SkillKind::Hex, Stay::new(LONG));
    let removes = || {
        skill(
            5,
            SkillKind::Spell,
            Aim::Ally,
            [Deed::new(Does::RemoveHex, To::Target)],
        )
    };
    let waits = (0..100).map(|seed| {
        let heroes = [member([removes().recharge(LONG)])];
        let sim = party([foe(900.0, 0.0)], member([hex()]), heroes, seed);
        use_skill(&sim, 1);
        wait(&sim, 15_000);
        let (hexed, removed) = (uses(&sim, 1), uses(&sim, 5));
        removed.first().map_or(LONG, |it| it.0 - hexed[0].0)
    });
    let waits: Vec<_> = waits.collect();
    let within = |time| waits.iter().filter(|it| **it <= ms(time)).count();
    let (soon, at_last) = (within(2_500), within(15_000));
    assert!(soon < 40 && at_last > 80, "{soon} {at_last}");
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
        wait(&sim, 500);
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
    let uses_in_a_minute = |early: u64| {
        let stays = Deed::new(Does::Leaves(Stay::new(ms(12_000))), To::Own);
        let stays = skill(5, SkillKind::Enchantment, Aim::Own, [stays]);
        let stays = stays.renewed_before_end(ms(early));
        let sim = party([asleep(4_500.0)], member([]), [member([stays])], 1);
        wait(&sim, 60_000);
        uses(&sim, 5).len()
    };
    // Each time 0.25 s to use it, and up to 0.1 s until the hero thinks of it
    assert_eq!(uses_in_a_minute(0), 5);
    assert_eq!(uses_in_a_minute(4_000), 8);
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
    let sim = party(foes, member([hex]), heroes, 1);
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
    let shattered: Vec<_> = uses(&sim, 5).into_iter().map(|it| it.1).collect();
    assert_eq!(shattered, [beside]);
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
    for seed in 0..10 {
        let gains = Deed::new(Does::Heal(1), To::Own).against([Against::HealthBelow(50)]);
        let gains = skill(5, SkillKind::Signet, Aim::Foe, [gains]).recharge(LONG);
        let others = (6..9).map(|id| hurts(id).recharge(ms(0)));
        let hero = member(others.chain([gains]));
        let sim = party([foe(900.0, 0.0)], member([]), [hero], seed);
        wait(&sim, 5_000);
        assert!(uses(&sim, 5).is_empty());
        let weak_since = sim.world(|world| {
            world.set_health(world.foes()[0].id, 0.4);
            world.now()
        });
        wait(&sim, 5_000);
        let used = uses(&sim, 5);
        // It may just attack, which takes up to 1.75 s, and once more after a skill
        assert!(used[0].0 - weak_since < ms(4_000), "{used:?}");
    }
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

/// While the player had no condition, 30 of 31 recorded cures were for the one with the most of them.
#[test]
fn heroes_first_cure_whoever_has_the_most_conditions() {
    for seed in 0..20 {
        let ill = |condition| Does::Leaves(Stay::condition(condition, LONG));
        let deeds = vec![
            Deed::new(ill(Condition::Weakness), To::Party(2_500.0)),
            Deed::new(ill(Condition::Blind), To::Target),
            Deed::new(Does::RemoveConditions, To::Own),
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
    assert!(used.len() > 20);
    for (begun, (used, _)) in begun.iter().zip(used) {
        assert_eq!(used - *begun, ms(370));
    }
}

/// https://wiki.guildwars.com/wiki/Shout: they can be used during other skills. After those half of the recorded "Stand Your Ground!"
/// came within 0.5 s, and their aftercast is 0.75 s.
#[test]
fn heroes_shout_while_they_rest_from_a_skill() {
    let stay = Deed::new(Does::Leaves(Stay::new(ms(1_000))), To::Party(2_500.0));
    let shout = skill(6, SkillKind::Shout, Aim::Own, [stay]);
    let shout = shout.activation(ms(0)).aftercast(ms(0));
    let hero = member([hurts(5).recharge(ms(0)), shout]);
    let sim = party([foe(900.0, 0.0)], member([]), [hero], 1);
    wait(&sim, 60_000);
    let others = uses(&sim, 5);
    let is_during_rest = |at: Duration| {
        let mut before = others.iter().rev().filter(|it| it.0 <= at);
        before.next().is_some_and(|it| at - it.0 < ms(700))
    };
    let shouts = uses(&sim, 6);
    let during = shouts.iter().filter(|it| is_during_rest(it.0)).count();
    assert!(during > 5, "{during} of {}", shouts.len());
}

/// In recordings 97% of the skills of heroes went on against the last foe of the player while it used something on itself.
#[test]
fn heroes_keep_to_the_last_foe_of_the_player() {
    let summons = skill(1, SkillKind::Other, Aim::Own, []).activation(ms(10_000));
    let foes = [foe(700.0, 0.0), foe(900.0, 0.0)];
    let hero = member([hurts(5).recharge(ms(0))]);
    let sim = party(foes, member([summons]), [hero], 1);
    let further = sim.world(|world| world.foes()[1].id);
    sim.send(&Command::Attack(further)).unwrap();
    wait(&sim, 5_000);
    use_skill(&sim, 1);
    wait(&sim, 1_000);
    let before = uses(&sim, 5).len();
    wait(&sim, 8_000);
    let since: Vec<_> = uses(&sim, 5).split_off(before);
    assert!(
        since.len() > 2 && since.iter().all(|it| it.1 == further),
        "{since:?}"
    );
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

/// The next skill is sent while the last one still has its aftercast. After 2,300 recorded skills on foes the player had begun an attack
/// before it in 85%, and the skill ended that attack 0.15 to 0.4 s later. After 250 rituals it had not in 84%, and the skill began at once.
#[test]
fn between_two_skills_on_foes_the_player_begins_an_attack() {
    let ritual = Deed::new(Does::Summon(Spirit::new(10, LONG)), To::Own);
    let ritual = skill(2, SkillKind::Ritual, Aim::Own, [ritual]);
    let begin_after = |slot: u8, seed| {
        let skills = [hurts(1), ritual.clone(), hurts(3)];
        let sim = party([foe(500.0, 0.0)], member(skills), [], seed);
        let target = Some(all_of(&sim, Who::Foe)[0].id);
        let uses = |slot| {
            let slot = SkillSlot::new(slot).unwrap();
            sim.send(&Command::UseSkill { slot, target }).unwrap();
        };
        // It has a foe already
        uses(3);
        wait(&sim, 5_000);
        let from = sim.now();
        if slot == 2 {
            use_skill(&sim, 2);
        } else {
            uses(1);
        }
        wait(&sim, 400);
        uses(3);
        wait(&sim, 3_000);
        let log = sim.log().into_iter().filter(|it| it.at >= from);
        let player = sim.world(|world| world.player().unwrap().id);
        let log: Vec<_> = log.collect();
        let used = log
            .iter()
            .position(|it| matches!(it.what, Happened::SkillUsed { .. }));
        let rest = &log[used.unwrap()..];
        let next = rest
            .iter()
            .position(|it| matches!(it.what, Happened::SkillBegun { .. }));
        let next = next.unwrap();
        let attacks = rest[..next]
            .iter()
            .filter(|it| matches!(it.what, Happened::Attacks { by, .. } if by == player));
        (attacks.count(), rest[next].at - rest[0].at)
    };
    let aftercast = ms(750);
    for seed in 0..10 {
        let (attacks, later) = begin_after(1, seed);
        assert_eq!(attacks, 1, "{seed}");
        let late = later - aftercast;
        assert!(late >= ms(140) && late <= ms(400), "{seed}: {late:?}");
        let (attacks, later) = begin_after(2, seed);
        assert_eq!(attacks, 0, "{seed}");
        assert!(later <= aftercast + ms(20), "{seed}: {later:?}");
    }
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

/// With a healing skill ready and somebody hurt, the next act of recorded heroes was an attack 15 to 20% of the time, and 43% with nobody
/// hurt. After an attack this one almost always finds something to use, so of all it does that is less.
#[test]
fn a_healer_attacks_less_while_somebody_is_hurt() {
    let attacks = |health| {
        let quick = |skill: SimSkill| skill.recharge(ms(500));
        let skills = [heals(SPIRIT_LIGHT), hurts(2), hurts(3), hurts(4), hurts(5)];
        let hero = member(skills.map(quick));
        let sim = party([foe(900.0, 0.0)], member([]), [hero], 1);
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
    let (dying, hurt, well) = (attacks(0.3), attacks(0.7), attacks(1.0));
    assert!(
        dying < 0.12 && hurt < 0.2 && well > 0.25,
        "{dying} {hurt} {well}"
    );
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
        wait(&sim, 20_000);
        assert_eq!(uses(&sim, 1).len(), 1);
        uses(&sim, 2).len()
    });
    let used: Vec<usize> = used.collect();
    let once = used.iter().filter(|&&it| it == 1).count();
    assert!(used.iter().all(|&it| it <= 1), "{used:?}");
    assert!((28..=52).contains(&once), "{once}");
}
