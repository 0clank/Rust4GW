//! Which of its skills somebody uses, when, and on whom. Where the wiki says something about it, it is linked.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

const LONG: Duration = Duration::from_secs(60);
const INFUSE_HEALTH: u32 = 292;
const REVERSAL_OF_FORTUNE: u32 = 307;
const OVERLOAD: u32 = 898;
const ACCUMULATED_PAIN: u32 = 1052;
const PAINFUL_BOND: u32 = 1237;
/// An elite skill.
const MIND_BURN: u32 = 185;

/// Its attacks hit, but take nothing.
fn unarmed() -> Fighter {
    let fighter = Fighter::new(24).weapon((0, 0), DamageKind::Physical, ms(1_750));
    fighter.armor(60).energy(1_000)
}

fn skill(id: u32, kind: SkillKind, aim: Aim, deeds: impl IntoIterator<Item = Deed>) -> SimSkill {
    SimSkill::new(id, Effect::Nothing)
        .range(1_000.0)
        .activation(ms(250))
        .energy(0)
        .recharge(ms(5_000))
        .does(kind, aim, deeds)
}

fn at_foe(id: u32, does: Does) -> SimSkill {
    skill(
        id,
        SkillKind::Spell,
        Aim::Foe,
        [Deed::new(does, To::Target)],
    )
}

fn hurts(id: u32) -> SimSkill {
    at_foe(id, Does::Damage(1, None))
}

/// Something that lasts and does nothing.
fn hex(id: u32) -> SimSkill {
    let deed = Deed::new(Does::Leaves(Stay::new(LONG)), To::Target);
    skill(id, SkillKind::Hex, Aim::Foe, [deed])
}

fn foe(skills: impl IntoIterator<Item = SimSkill>) -> Foe {
    let foe = Foe::at(900.0, 0.0).health(100_000).reach(1_000.0);
    skills.into_iter().fold(foe.fighter(unarmed()), Foe::skill)
}

fn player(skills: impl IntoIterator<Item = SimSkill>) -> Character {
    let player = Character::new().health(100_000).energy(1_000);
    let player = player.fighter(unarmed());
    skills.into_iter().fold(player, Character::skill)
}

fn start(foes: impl IntoIterator<Item = Foe>, player: Character, seed: u64) -> Sim {
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let map = foes.into_iter().fold(map, Map::foe);
    Scenario::new(map).player(player).seed(seed).start()
}

fn wait(sim: &Sim, milliseconds: u64) {
    sim.sleep(Duration::from_millis(milliseconds));
}

fn use_skill(sim: &Sim, slot: u8) {
    let target = sim.world(|world| world.foes().first().map(|foe| foe.id));
    let slot = SkillSlot::new(slot).unwrap();
    sim.send(&Command::UseSkill { slot, target }).unwrap();
}

fn targets(sim: &Sim, wanted: u32) -> Vec<AgentId> {
    let uses = sim.log().into_iter().filter_map(|it| match it.what {
        Happened::SkillUsed { skill, target, .. } if skill.0 == wanted => Some(target),
        _ => None,
    });
    uses.collect()
}

fn used(sim: &Sim) -> Vec<u32> {
    let uses = sim.log().into_iter().filter_map(|it| match it.what {
        Happened::SkillUsed { skill, .. } => Some(skill.0),
        _ => None,
    });
    uses.collect()
}

/// Three foes with so much health lose 500, and the last one has a skill for allies. Whom it uses that on in 10 s.
fn helped(health: [u32; 3], id: u32, deeds: impl IntoIterator<Item = Deed>) -> Vec<usize> {
    let helps = skill(id, SkillKind::Spell, Aim::Ally, deeds).recharge(LONG);
    let around = To::FoesNear {
        range: 1_500.0,
        most: None,
    };
    let hits = Deed::new(Does::Damage(500, None), around);
    let hits = skill(1, SkillKind::Other, Aim::Own, [hits]).recharge(LONG);
    let foes = [foe([]), foe([]), foe([helps])];
    let foes = foes.into_iter().zip(health);
    let sim = start(
        foes.map(|(foe, health)| foe.health(health)),
        player([hits]),
        1,
    );
    use_skill(&sim, 1);
    wait(&sim, 10_000);
    let ids: Vec<_> = sim.world(|world| world.foes().iter().map(|foe| foe.id).collect());
    let targets = targets(&sim, id).into_iter();
    let place = |target| ids.iter().position(|id| *id == target);
    targets.filter_map(place).collect()
}

/// https://wiki.guildwars.com/wiki/Infuse_Health: heroes use it on allies below 55%. Of 800, 38% are left, of 1,000 50%, and of 1,250 60%.
#[test]
fn infuse_health_is_for_the_most_hurt_ally_below_55_percent() {
    let infused = |health| {
        let gives = Deed::new(Does::Heal(1), To::Target);
        let costs = Deed::new(Does::LosePart(50), To::Own);
        helped(health, INFUSE_HEALTH, [costs, gives])
    };
    assert_eq!(infused([1_000, 800, 100_000]), [1]);
    assert!(infused([1_250, 1_250, 100_000]).is_empty());
    // It has 90% itself, and keeps them
    assert!(infused([1_000, 800, 5_000]).is_empty());
}

/// https://wiki.guildwars.com/wiki/Reversal_of_Fortune: below 70%. Of 1,500, 67% are left, and of 2,000 75%.
#[test]
fn reversal_of_fortune_waits_until_somebody_is_below_70_percent() {
    let reversed = |health| {
        let stays = Does::Leaves(Stay::new(ms(8_000)));
        helped(health, REVERSAL_OF_FORTUNE, [Deed::new(stays, To::Target)])
    };
    assert_eq!(reversed([1_500, 2_000, 100_000]), [0]);
    assert!(reversed([2_000, 2_000, 100_000]).is_empty());
}

/// https://wiki.guildwars.com/wiki/Accumulated_Pain: with two hexes on the target.
#[test]
fn accumulated_pain_waits_for_two_hexes() {
    let uses = |hexes: &[u32]| {
        let skills = hexes
            .iter()
            .map(|id| hex(*id))
            .chain([hurts(ACCUMULATED_PAIN)]);
        let sim = start([foe(skills)], player([]), 1);
        wait(&sim, 30_000);
        used(&sim)
    };
    assert!(!uses(&[1]).contains(&ACCUMULATED_PAIN));
    let with_two = uses(&[1, 2]);
    let first = with_two.iter().position(|id| *id == ACCUMULATED_PAIN);
    assert!(first >= Some(2), "{with_two:?}");
}

/// https://wiki.guildwars.com/wiki/Overload: on somebody who is using a skill.
#[test]
fn overload_waits_for_somebody_who_uses_a_skill() {
    let uses = |casts| {
        let slow = hurts(1).activation(ms(10_000));
        let sim = start([foe([hurts(OVERLOAD)])], player([slow]), 1);
        wait(&sim, 5_000);
        if casts {
            use_skill(&sim, 1);
        }
        wait(&sim, 8_000);
        targets(&sim, OVERLOAD).len()
    };
    assert_eq!(uses(false), 0);
    assert!(uses(true) > 0);
}

/// https://wiki.guildwars.com/wiki/Painful_Bond: on somebody near an own spirit.
#[test]
fn painful_bond_waits_for_an_own_spirit_near_the_target() {
    let uses = |has_spirit| {
        let spirit = Deed::new(Does::Summon(Spirit::new(10, LONG)), To::Own);
        let ritual = skill(1, SkillKind::Ritual, Aim::Own, [spirit]);
        let bond = Deed::new(Does::Leaves(Stay::new(LONG)), To::Target);
        let bond = skill(PAINFUL_BOND, SkillKind::Hex, Aim::Foe, [bond]);
        let near = Foe::at(250.0, 0.0).reach(1_000.0);
        let near = near.fighter(unarmed()).skill(bond);
        let near = if has_spirit { near.skill(ritual) } else { near };
        let sim = start([near], player([]), 1);
        wait(&sim, 30_000);
        used(&sim)
    };
    assert_eq!(uses(false), []);
    let with_spirit = uses(true);
    assert_eq!(with_spirit.first(), Some(&1), "{with_spirit:?}");
    assert!(with_spirit.contains(&PAINFUL_BOND));
}

/// How often eight foes with this skill use it on the spirit of the player instead of the player.
fn part_on_a_spirit(does: &[Does], by: Profession) -> f32 {
    let parts = (1..=5).map(|seed| part_on_a_spirit_once(does, by, seed));
    parts.sum::<f32>() / 5.0
}

fn part_on_a_spirit_once(does: &[Does], by: Profession, seed: u64) -> f32 {
    let spirit = Deed::new(Does::Summon(Spirit::new(15, ms(600_000))), To::Own);
    let ritual = skill(1, SkillKind::Ritual, Aim::Own, [spirit]);
    let deeds = does.iter().map(|does| Deed::new(does.clone(), To::Target));
    let used = skill(5, SkillKind::Spell, Aim::Foe, deeds);
    let foes = (0..8).map(|_| foe([used.clone()]).profession(by));
    let sim = start(foes, player([ritual]).health(480), seed);
    use_skill(&sim, 1);
    wait(&sim, 120_000);
    let player = sim.world(|world| world.player().unwrap().id);
    let all = targets(&sim, 5);
    assert!(all.len() >= 50, "{}", all.len());
    let on_spirit = all.iter().filter(|it| **it != player);
    on_spirit.count() as f32 / all.len() as f32
}

/// A spirit uses no spells. None of 77 recorded Broad Head Arrows was on a spirit or a minion.
#[test]
fn what_only_makes_spells_harder_is_not_used_on_spirits() {
    let part = |condition| {
        let leaves = Does::Leaves(Stay::condition(condition, ms(1_000)));
        part_on_a_spirit(&[Does::Damage(1, None), leaves], Profession::Ritualist)
    };
    assert_eq!(part(Condition::Dazed), 0.0);
    assert!(part(Condition::Weakness) > 0.1);
}

/// Of 306 recorded spells of ritualists 52% were on spirits, and far fewer of those of others.
#[test]
fn ritualists_use_their_spells_more_often_on_spirits() {
    let part = |by| part_on_a_spirit(&[Does::Damage(1, None)], by);
    let by_ritualists = part(Profession::Ritualist);
    let by_others = part(Profession::Elementalist);
    assert!(
        by_ritualists > 1.3 * by_others,
        "{by_ritualists} and {by_others}"
    );
}

/// When another skill was ready too, recorded foes took Mind Burn in 84% of 317 cases and Triple Chop in 67% of 238. Two of the same
/// kind would be the first one in half of the cases each.
#[test]
fn foes_prefer_their_elite_skill() {
    let elite = |id| {
        let real = SimSkill::real(SkillId(id), 12, Effect::Nothing).unwrap();
        let deed = Deed::new(Does::Damage(1, None), To::Target);
        real.does(SkillKind::Spell, Aim::Foe, [deed])
            .energy(0)
            .range(1_000.0)
    };
    let first = |seed| {
        let sim = start([foe([hurts(5), elite(MIND_BURN)])], player([]), seed);
        wait(&sim, 10_000);
        used(&sim).first().copied()
    };
    let elites = (0..200)
        .filter(|&seed| first(seed) == Some(MIND_BURN))
        .count();
    assert!((120..185).contains(&elites), "{elites}");
}

/// Recorded foes used a lead attack 142 times on whom they had just used one.
#[test]
fn foes_use_a_lead_attack_again_before_the_attack_that_follows_it() {
    let attack = |id, combo, needed| {
        let deed = Deed::new(Does::StrikeHarder(1), To::Target);
        let attack = skill(id, SkillKind::Attack, Aim::Foe, [deed]);
        attack.recharge(ms(1_000)).combo(combo, needed)
    };
    let sim = start([foe([attack(1, 1, 0), attack(2, 2, 2)])], player([]), 1);
    wait(&sim, 120_000);
    let used = used(&sim);
    assert!(used.contains(&2), "{used:?}");
    assert!(used.windows(2).any(|two| two == [1, 1]), "{used:?}");
}

/// Recorded Afflicted Rangers began 1 of 51 fights with Throw Dirt, but often used it later. DarkFeathers, whose attacks reach less
/// far, began 23% of 84 fights with a touch.
#[test]
fn foes_who_fight_from_afar_do_not_begin_by_running_up_to_touch_somebody() {
    let touches_first = |reach, seed| {
        let touch = hurts(5).range(144.0);
        let sim = start([foe([touch]).reach(reach)], player([]), seed);
        wait(&sim, 60_000);
        let first = |is: fn(&Happened) -> bool| sim.log().into_iter().find(|it| is(&it.what));
        let touch = first(|it| matches!(it, Happened::SkillUsed { .. })).unwrap();
        let attack = first(|it| matches!(it, Happened::Attacks { .. }));
        attack.is_none_or(|attack| touch.at < attack.at)
    };
    let part = |reach| (0..40).filter(|&seed| touches_first(reach, seed)).count();
    assert_eq!(part(1_200.0), 0);
    assert!(part(740.0) > 5, "{}", part(740.0));
}

/// https://wiki.guildwars.com/wiki/Teinai%27s_Wind hurts everybody and interrupts those who burn. Recorded foes used it 48 times on one
/// map, and simulated ones never did, because they waited for somebody to interrupt.
#[test]
fn what_only_interrupts_those_who_suffer_does_not_wait_for_a_skill_to_interrupt() {
    let uses = |against: Option<Against>| {
        let hurts = Deed::new(Does::Damage(1, None), To::Target);
        let stops = Deed::new(Does::Interrupt { only_spells: false }, To::Target);
        let wind = skill(
            5,
            SkillKind::Spell,
            Aim::Foe,
            [hurts, stops.against(against)],
        );
        let sim = start([foe([wind])], player([]), 1);
        wait(&sim, 30_000);
        used(&sim).len()
    };
    assert_eq!(uses(None), 0);
    assert!(uses(Some(Against::Condition(Condition::Burning))) > 1);
}

/// Recorded foes began 50 of 55 interrupts in the first 0.75 s of the skill of their target, and simulated ones hardly used any, because
/// they only looked for a skill once in each attack.
#[test]
fn foes_who_attack_also_notice_skills_that_they_can_interrupt() {
    let stops = Deed::new(Does::Interrupt { only_spells: false }, To::Target);
    let stop = skill(5, SkillKind::Attack, Aim::Foe, [stops]).recharge(ms(0));
    let slow = hurts(6).activation(ms(2_000)).recharge(ms(0));
    let sim = start([foe([stop])], player([slow]), 1);
    wait(&sim, 3_000);
    let before = targets(&sim, 5).len();
    for _ in 0..20 {
        use_skill(&sim, 1);
        wait(&sim, 4_000);
    }
    let uses = targets(&sim, 5).len() - before;
    assert!(uses >= 10, "{uses}");
}

/// 19 of 27 recorded uses of Disrupting Chop, which costs adrenaline, were on somebody who used no skill.
#[test]
fn foes_do_not_keep_attacks_for_adrenaline_until_they_can_interrupt() {
    let uses = |strikes: u32| {
        let stops = Deed::new(Does::Interrupt { only_spells: false }, To::Target);
        let chop = skill(5, SkillKind::Attack, Aim::Foe, [stops]).adrenaline(strikes * 25);
        let sim = start([foe([chop])], player([]), 1);
        wait(&sim, 60_000);
        targets(&sim, 5).len()
    };
    assert_eq!(uses(0), 0);
    assert!(uses(2) > 2);
}
