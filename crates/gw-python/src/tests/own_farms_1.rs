//! Siege Golems, Spirit Slaves with an assassin and Missing Daughter of bots/farms, as in `farms`.

use super::farms::*;
use super::spirit_slaves::{
    BONE_PALACE, RAVINES, interrupt_slaves, ravines, ravines_where, slaves,
};
use super::*;

// GWA2_ID_Skills.au3
const ARCANE_ECHO: u32 = 75;
const I_AM_UNSTOPPABLE: u32 = 2356;
const MANTRA_OF_RESOLVE: u32 = 17;

fn a(primary: Profession) -> Character {
    Character::new().professions(primary, None).health(3_000)
}

fn count(sim: &Sim, id: u32) -> usize {
    when_used(sim, id).len()
}

fn gold(sim: &Sim) -> u32 {
    sim.world(|world| world.gold().carried)
}

/// An enchantment that takes a second to cast, so that a step can break it off.
fn enchantment(id: u32, lasts: u32, recharge: u32) -> SimSkill {
    upkept(id, lasts, recharge)
        .activation(ms(1_000))
        .aftercast(ms(750))
}

// The game takes a skill also while another one is being cast

#[test]
fn a_skill_can_be_started_while_another_one_is_being_cast() {
    let folder = Folder::new();
    let bot = folder.bot(&[
        LEAVE,
        "gw.skills.start_skill(1)",
        "gw.sleep(0.2)",
        "print(gw.agents.player().is_casting)",
        "gw.skills.start_skill(2)",
        "gw.sleep(4)",
    ]);
    let player = Character::new()
        .skill(enchantment(1, 10, 10))
        .skill(enchantment(2, 10, 10));
    let sim = scenario(field()).player(player).start();
    let run = play_on(&bot, &sim);
    assert_eq!(run.result, Ok(()));
    assert!(run.messages(Level::Info).contains(&"True"));
    assert_eq!(used(&sim), [1, 2]);
}

// Siege Golems

const ICE_CAVES_OF_SORROW: MapId = MapId(22);
const SHIELD_OF_JUDGMENT: u32 = 262;
const PROTECTIVE_SPIRIT: u32 = 245;
const SHIELD_OF_ABSORPTION: u32 = 1399;
const ICE_IMP: ModelId = ModelId(2584);

/// Once Arcane Echo was used and Shield of Judgment after it, its place has a copy of that.
fn echo(world: &mut World, bar: [SimSkill; 8]) {
    let is_judgment = |entry: &Entry| matches!(entry.what, Happened::SkillUsed { skill, .. } if skill.0 == SHIELD_OF_JUDGMENT);
    if world.log().iter().any(is_judgment) {
        return world.change_skills(&bar);
    }
    world.after(ms(200), |world| echo(world, bar));
}

fn golems(fill: impl FnOnce(Map) -> Map) -> Scenario {
    let area = Area {
        outpost: (ICE_CAVES_OF_SORROW, at(-20_000., -5_000.)),
        out: at(-23_186., -5_575.),
        area: (MapId(26), at(22_700., -11_850.)),
        back: at(23_239., -11_387.),
    };
    let judgment = SimSkill::damage(SHIELD_OF_JUDGMENT, 200).around(range::EARSHOT);
    let bar = [
        enchantment(PROTECTIVE_SPIRIT, 20, 5),
        enchantment(SHIELD_OF_ABSORPTION, 11, 10),
        judgment.clone().recharge(ms(45_000)),
        judgment.clone(),
        upkept(MANTRA_OF_RESOLVE, 50, 20),
        upkept(I_AM_UNSTOPPABLE, 16, 20),
        enchantment(256, 3_600, 2),
        enchantment(242, 3_600, 2),
    ];
    let scenario = area
        .scenario(fill)
        .player(a(Profession::Monk).energy(100))
        .available(HeroId(27), a(Profession::Monk))
        .available(HeroId(11), a(Profession::Paragon))
        .knows(judgment.recharge(ms(45_000)))
        .knows(SimSkill::new(ARCANE_ECHO, Effect::Nothing).recharge(ms(20_000)));
    let skills = [0, 1, 4, 5, 6, 7].map(|slot| bar[slot].clone());
    let scenario = skills.into_iter().fold(scenario, Scenario::knows);
    scenario.at(ms(1_000), |world| echo(world, bar))
}

fn golem(x: f32, y: f32) -> Foe {
    Foe::at(x, y).health(700).damage(2).drops(Stuff::gold(10))
}

/// One group on the way and the last one.
fn two_groups() -> Scenario {
    golems(|map| {
        map.item(at(16_700., -5_400.), Stuff::gold(5))
            .group(3, golem(17_300., -5_800.))
            .group(3, golem(21_300., -300.))
    })
}

#[test]
fn siege_golems_are_pulled_and_killed_by_the_echo() {
    let sim = play_farm("siege_golems", two_groups());
    assert_eq!(map_of(&sim), ICE_CAVES_OF_SORROW);
    assert_eq!(is_dead(&sim), 6);
    // The last group, and what lay on the way. That is too far away at the end
    assert!(gold(&sim) >= 35, "{}", gold(&sim));
    let log = sim.log();
    let first = |wanted: fn(&Happened) -> bool| log.iter().position(|entry| wanted(&entry.what));
    let picked_up = first(|what| matches!(what, Happened::PickedUp(_)));
    assert!(picked_up < first(|what| matches!(what, Happened::Died(_))));
    // The copy comes right before it would be gone, if a foe is near then
    let judged = when_used(&sim, SHIELD_OF_JUDGMENT);
    let pauses = judged.windows(2).map(|pair| pair[1] - pair[0]);
    let shortest = pauses.min().unwrap();
    assert!(shortest > ms(18_500) && shortest < ms(20_500), "{judged:?}");
    // It breaks off none of its spells by walking on: 11 seconds, or 10 for their recharge, and a bit for other spells
    for skill in [PROTECTIVE_SPIRIT, SHIELD_OF_ABSORPTION] {
        let times = when_used(&sim, skill);
        let longest = times.windows(2).map(|pair| pair[1] - pair[0]).max();
        assert!(longest < Some(ms(17_000)), "{skill}: {times:?}");
    }
    assert!(count(&sim, I_AM_UNSTOPPABLE) >= 1);
    // Nobody interrupts
    assert_eq!(count(&sim, MANTRA_OF_RESOLVE), 0);
}

#[test]
fn siege_golems_prepares_itself_before_the_ice_imps() {
    let imp = golem(19_500., -11_500.).model(ICE_IMP).notices(500.);
    let sim = golems(|map| map.foe(imp).group(3, golem(21_300., -300.))).start();
    let run = play_on(&bot("siege_golems"), &sim);
    assert_eq!(run.result, Ok(()));
    let infos = run.messages(Level::Info);
    assert!(infos.contains(&"There are foes on the way already"));
    assert!(count(&sim, MANTRA_OF_RESOLVE) >= 1);
}

#[test]
fn siege_golems_fails_without_golems() {
    let sim = golems(|map| map).start();
    let run = play_on(&bot("siege_golems"), &sim);
    let error = run.error();
    assert!(error.contains("there are no siege golems"), "{error}");
    assert_eq!(map_of(&sim), ICE_CAVES_OF_SORROW);
}

#[test]
fn siege_golems_ends_well_when_it_is_interrupted() {
    ends_well_whenever("siege_golems", ICE_CAVES_OF_SORROW, two_groups);
}

// Spirit Slaves with an assassin

const SLAVES: &str = "spirit_slaves_sin";
const CRIPPLING_VICTORY: u32 = 2147;
const REAP_IMPURITIES: u32 = 1486;
const SHROUD_OF_DISTRESS: u32 = 1031;

fn with_a_scythe(scenario: Scenario) -> Scenario {
    let attack = |id, strikes: u32| {
        SimSkill::damage(id, 100)
            .activation(ms(0))
            .weapon(32)
            .energy(0)
            .recharge(ms(0))
            .adrenaline(25 * strikes)
            .range(range::ADJACENT)
            .around(range::ADJACENT)
    };
    let player = a(Profession::Assassin).damage(20).energy(50);
    scenario
        .player(player)
        .knows(attack(CRIPPLING_VICTORY, 6))
        .knows(attack(REAP_IMPURITIES, 5))
        .knows(upkept(SHROUD_OF_DISTRESS, 60, 45))
        // "You Are All Weaklings!", "I Am Unstoppable!", Critical Agility, Vow of Strength
        .knows(upkept(2359, 10, 10))
        .knows(upkept(I_AM_UNSTOPPABLE, 16, 20))
        .knows(upkept(2101, 30, 30))
        .knows(upkept(1759, 15, 20))
}

#[test]
fn slaves_are_killed_with_a_scythe_too() {
    let sim = play_farm(SLAVES, with_a_scythe(ravines_where(slaves, false)));
    assert_eq!(map_of(&sim), BONE_PALACE);
    assert_eq!(arrivals(&sim, RAVINES), 4);
    // 8 in the first wave of a round, and then 16, 16 and 8
    assert_eq!((is_dead(&sim), gold(&sim)), (4 * 48, 4 * 48));
    assert!(count(&sim, CRIPPLING_VICTORY) > 0 && count(&sim, REAP_IMPURITIES) > 0);
    // Before each fight, and one that ends in it
    assert!(count(&sim, SHROUD_OF_DISTRESS) >= 4);
    assert_eq!(sim.world(|world| world.weapon_set()), WeaponSet::new(4));
}

#[test]
fn slaves_with_a_scythe_end_well_when_it_is_interrupted() {
    interrupt_slaves(SLAVES, with_a_scythe);
}

#[test]
fn slaves_with_a_scythe_fail_with_the_reason_if_none_come() {
    let sim = with_a_scythe(ravines(|map| map)).start();
    let run = play_on(&bot(SLAVES), &sim);
    let error = run.error();
    assert!(error.contains("Destroy the Ungrateful Slaves"), "{error}");
}

// Missing Daughter. The quest, Aiko and the foes are those of Jade Brotherhood

const DAUGHTER: &str = "missing_daughter";
const INTENSITY: u32 = 2104;
const EARTHQUAKE: u32 = 170;
const DRAGONS_STOMP: u32 = 1086;
const RIDE_THE_LIGHTNING: u32 = 836;
const AFTERSHOCK: u32 = 174;
const RITUAL_LORD: u32 = 1217;
const EARTHBIND: u32 = 1252;
const VITAL_WEAPON: u32 = 1267;

/// Alone, no spell kills them.
fn daughter(foes: u32) -> Scenario {
    let spell = |id| {
        SimSkill::damage(id, 90)
            .activation(ms(3_000))
            .around(range::AREA)
    };
    brotherhood(foes)
        .player(a(Profession::Elementalist).energy(100))
        .available(HeroId(19), a(Profession::Ranger))
        .available(HeroId(25), a(Profession::Ritualist))
        .available(HeroId(11), a(Profession::Paragon))
        .knows(spell(EARTHQUAKE).recharge(ms(15_000)))
        .knows(spell(DRAGONS_STOMP).recharge(ms(15_000)))
        .knows(spell(RIDE_THE_LIGHTNING).activation(ms(1_000)).jumps())
        .knows(spell(AFTERSHOCK).activation(ms(750)))
        .knows(upkept(INTENSITY, 10, 10))
        .knows(enchantment(RITUAL_LORD, 10, 1))
        .knows(upkept(MANTRA_OF_RESOLVE, 50, 20))
}

/// The skills used by the player, who is number 0, or by a hero.
fn by(sim: &Sim, number: u32) -> Vec<u32> {
    let log = sim.log().into_iter();
    let used = log.filter_map(|entry| match entry.what {
        Happened::SkillUsed { by, skill, .. } => Some((by.0, skill.0)),
        _ => None,
    });
    let used: Vec<_> = used.collect();
    let me = used.iter().find(|(_, skill)| *skill == EARTHQUAKE);
    let who = me.unwrap().0 + number;
    let of_them = used.into_iter().filter(|(by, _)| *by == who);
    of_them.map(|(_, skill)| skill).collect()
}

#[test]
fn missing_daughter_is_killed_by_spells_one_right_after_the_other() {
    let sim = play_farm(DAUGHTER, daughter(8));
    assert_eq!(map_of(&sim), THE_MARKETPLACE);
    assert_eq!((is_dead(&sim), gold(&sim)), (8, 80));
    let mine = by(&sim, 0);
    let expected = [
        INTENSITY,
        EARTHQUAKE,
        INTENSITY,
        DRAGONS_STOMP,
        RIDE_THE_LIGHTNING,
        AFTERSHOCK,
    ];
    assert!(mine.ends_with(&expected), "{mine:?}");
    // 3 s each, and 0.75 s after a spell
    let stomp = when_used(&sim, DRAGONS_STOMP)[0] - when_used(&sim, EARTHQUAKE)[0];
    assert!(stomp < ms(4_000), "{stomp:?}");
    // Pyre has used all six, and Xandra each one after Ritual Lord
    assert_eq!(by(&sim, 1).len(), 6);
    assert_eq!(
        by(&sim, 2),
        [RITUAL_LORD, EARTHBIND, RITUAL_LORD, VITAL_WEAPON]
    );
}

#[test]
fn missing_daughter_begins_with_seven_after_a_while() {
    let sim = play_farm(DAUGHTER, daughter(7));
    assert_eq!(is_dead(&sim), 7);
}

#[test]
fn missing_daughter_fails_when_nobody_comes() {
    let sim = daughter(0).start();
    let run = play_on(&bot(DAUGHTER), &sim);
    let error = run.error();
    assert!(
        error.contains("the Jade Brotherhood did not come"),
        "{error}"
    );
    assert_eq!(map_of(&sim), THE_MARKETPLACE);
}

#[test]
fn missing_daughter_ends_well_when_it_is_interrupted() {
    ends_well_whenever(DAUGHTER, THE_MARKETPLACE, || daughter(8));
}
