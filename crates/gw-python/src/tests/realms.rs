//! The small bots of the Underworld and the Fissure of Woe in bots/missions, as in `farms`: the ways are as long as in the game,
//! the foes are few and weak.

use super::farms::*;
use super::fow::{gold, in_week};
use super::froggy::{answers, visits};
use super::*;

// GWA2_ID_Maps.au3
const TEMPLE_OF_THE_AGES: MapId = MapId(138);
const CHANTRY_OF_SECRETS: MapId = MapId(393);
const UNDERWORLD: MapId = MapId(72);
const FISSURE: MapId = MapId(34);
const WITH_SCROLL: &str = "With a scroll";
// GWA2_ID_Items.au3: ID_UW_SCROLL, ID_FOW_SCROLL
const UW_SCROLL: ModelId = ModelId(3746);
const FOW_SCROLL: ModelId = ModelId(22280);
// GWA2_ID.au3: ID_BLADED_AATXE
const AATXE: ModelId = ModelId(2389);

const PURSE: Gold = Gold {
    carried: 5_000,
    stored: 0,
};

/// Who appears at the statue and lets the party in for free.
fn servant(place: Position, realm: MapId) -> Npc {
    Npc::at(place.x, place.y).answer(DialogId(0x86), move |world| world.change_map(realm))
}

fn underworld(inside: Map, player: Character) -> Scenario {
    let temple = Map::outpost(TEMPLE_OF_THE_AGES, at(-4_000., 19_000.));
    let chantry = Map::outpost(CHANTRY_OF_SECRETS, at(-9_500., 3_500.));
    Scenario::new(temple.npc(servant(at(-4_100., 19_800.), UNDERWORLD)))
        .map(chantry.npc(servant(at(-9_000., 3_900.), UNDERWORLD)))
        .map(inside)
        .player(player)
        .gold(PURSE)
}

fn fissure(inside: Map, player: Character) -> Scenario {
    let chantry = Map::outpost(CHANTRY_OF_SECRETS, at(-9_500., 1_500.));
    let temple = Map::outpost(TEMPLE_OF_THE_AGES, at(-3_000., 18_000.));
    Scenario::new(chantry.npc(servant(at(-9_900., 1_000.), FISSURE)))
        .map(temple.npc(servant(at(-2_400., 18_750.), FISSURE)))
        .map(inside)
        .player(player)
        .gold(PURSE)
}

fn play_in_week(name: &str, scenario: Scenario, control: Control) -> (Run, Sim) {
    let (_folder, bot) = in_week(name, true);
    let sim = scenario.start();
    (play_with(&bot, &sim, control), sim)
}

fn good_run(name: &str, scenario: Scenario) -> Sim {
    let (run, sim) = play_in_week(name, scenario, Control::new());
    assert_eq!(run.result, Ok(()), "after {:?}", now(&sim));
    assert_eq!(run.messages(Level::Warning), [""; 0]);
    assert_eq!(answers(&sim), [0x85, 0x86]);
    sim
}

/// Dies and presses stop at these parts of the run, once each. Dying may only be survived in the outpost.
fn ends_well(name: &str, scenario: impl Fn() -> Scenario, parts: &[f64]) {
    let whole = good_run(name, scenario());
    let length = now(&whole);
    let start = map_of(&whole);
    for part in parts {
        let moment = length.mul_f64(*part);
        let control = Control::new();
        let button = control.clone();
        let stopped = scenario().at(moment, move |_| button.stop());
        let (run, sim) = play_in_week(name, stopped, control);
        assert_eq!(run.result, Err(Error::Stopped), "stop at {moment:?}");
        let late = now(&sim) - moment;
        assert!(late < ms(1_000), "went on for {late:?} after {moment:?}");

        let dies = scenario().at(moment, |world| world.kill_player());
        let (run, sim) = play_in_week(name, dies, Control::new());
        let error = run.error();
        assert!(error.contains("the player died"), "{moment:?}: {error}");
        let late = now(&sim) - moment;
        assert!(late < ms(30_000), "{late:?} after dying at {moment:?}");
        assert_eq!(map_of(&sim), start);
    }
}

/// Neither another week nor a missing scroll costs anything.
fn refuses_for_free(name: &str, scenario: impl Fn() -> Scenario) {
    for (variant, why) in [
        (None, "no Pantheon bonus week"),
        (Some(WITH_SCROLL), "there is no Passage Scroll"),
    ] {
        let (_folder, bot) = in_week(name, false);
        let sim = scenario().start();
        let run = play_variant(&bot, variant, &sim, Control::new());
        let Err(Error::Refused(text)) = &run.result else {
            panic!("{why}: {:?}", run.result);
        };
        assert!(text.contains(why), "{text}");
        assert_eq!((gold(&sim), answers(&sim)), (5_000, vec![]));
        assert_eq!(visits(&sim).len(), 1);
    }
}

/// With a scroll in any week, and from the other outpost.
fn enters_with_scroll(name: &str, variant: &str, scroll: ModelId, scenario: Scenario) -> Sim {
    let realm = if scroll == UW_SCROLL {
        UNDERWORLD
    } else {
        FISSURE
    };
    fn wait_for_scroll(world: &mut World, scroll: ModelId, realm: MapId) {
        if world.carried(scroll) < 2 {
            world.change_map(realm);
        } else {
            world.after(ms(100), move |world| wait_for_scroll(world, scroll, realm));
        }
    }
    let scenario = scenario
        .carries(Stuff::new(scroll).stack(2))
        .at(ms(0), move |world| wait_for_scroll(world, scroll, realm));
    let (_folder, bot) = in_week(name, false);
    let sim = scenario.start();
    let run = play_variant(&bot, Some(variant), &sim, Control::new());
    assert_eq!(run.result, Ok(()), "{variant}");
    assert_eq!(sim.world(|world| world.carried(scroll)), 1);
    assert_eq!(answers(&sim), [0; 0]);
    sim
}

fn fights_alone(primary: Profession) -> Character {
    Character::new()
        .professions(primary, Some(Profession::Assassin))
        .health(9_000)
        .energy(60)
        .damage(100)
}

fn aatxe(x: f32, y: f32) -> Foe {
    let aatxe = Foe::at(x, y).model(AATXE).health(900).damage(2);
    aatxe.drops(Stuff::gold(10))
}

// Underworld Pantheon

const PANTHEON: &str = "missions/underworld_pantheon";
// GWA2_ID_Skills.au3, in the order in which UnderworldPantheon.au3 uses them
const SPIRITS: [u32; 6] = [1253, 1247, 2110, 1239, 1745, 871];
const PAINFUL_BOND: u32 = 1237;
const ARMOR_OF_UNFEELING: u32 = 1232;

fn two_aatxes_and(more: impl FnOnce(Map) -> Map) -> Scenario {
    let inside = Map::explorable(UNDERWORLD, at(900., 7_000.));
    let inside = more(inside.group(2, aatxe(800., 8_950.)));
    let player = fights_alone(Profession::Warrior);
    let player = player.professions(Profession::Warrior, Some(Profession::Ritualist));
    underworld(inside, player)
}

fn two_aatxes() -> Scenario {
    two_aatxes_and(|map| map)
}

#[test]
fn underworld_pantheon_kills_two_aatxes_beside_its_spirits() {
    let sim = good_run(PANTHEON, two_aatxes());
    assert_eq!((is_dead(&sim), gold(&sim)), (2, 5_020));
    assert_eq!(
        visits(&sim),
        [TEMPLE_OF_THE_AGES, UNDERWORLD, TEMPLE_OF_THE_AGES]
    );
    let used = used(&sim);
    let expected = [&SPIRITS[..], &[PAINFUL_BOND, ARMOR_OF_UNFEELING]].concat();
    assert_eq!(used[..8], expected);
}

#[test]
fn underworld_pantheon_waits_until_a_third_aatxe_has_left() {
    // Too far away to notice the player
    let scenario = || two_aatxes_and(|map| map.foe(aatxe(2_600., 8_300.)));
    let leaves = |world: &mut World| {
        let is_third = |foe: &&Agent| foe.position.x > 2_000.;
        let third = world.foes().iter().find(is_third).map(|foe| foe.id);
        world.put(third.unwrap(), at(9_000., 9_000.));
    };
    let sim = good_run(PANTHEON, scenario().at(ms(65_000), leaves));
    assert_eq!(is_dead(&sim), 2);
    assert!(when_used(&sim, PAINFUL_BOND)[0] > ms(65_000));

    // It never leaves
    let (run, sim) = play_in_week(PANTHEON, scenario(), Control::new());
    let error = run.error();
    assert!(error.contains("3 Aatxes stayed close"), "{error}");
    assert_eq!(map_of(&sim), TEMPLE_OF_THE_AGES);
}

#[test]
fn underworld_pantheon_does_not_wait_while_it_is_attacked() {
    let scenario = two_aatxes_and(|map| map.foe(aatxe(1_300., 8_300.)));
    let sim = good_run(PANTHEON, scenario);
    assert_eq!(is_dead(&sim), 3);
}

#[test]
fn underworld_pantheon_is_entered_for_free_or_with_a_scroll() {
    refuses_for_free(PANTHEON, two_aatxes);
    enters_with_scroll(PANTHEON, WITH_SCROLL, UW_SCROLL, two_aatxes());
    let both = "With a scroll, from the Chantry of Secrets";
    let sim = enters_with_scroll(PANTHEON, both, UW_SCROLL, two_aatxes());
    assert_eq!(map_of(&sim), CHANTRY_OF_SECRETS);
}

#[test]
fn underworld_pantheon_ends_well_when_it_is_interrupted() {
    ends_well(PANTHEON, two_aatxes, &[0.35, 0.6, 0.8]);
}

// Tower of Courage

const TOWER: &str = "missions/fow_tower_of_courage";
// GWA2_ID_Skills.au3
const WHIRLING_DEFENSE: u32 = 450;
const DEATHS_CHARGE: u32 = 952;
const HEART_OF_SHADOW: u32 = 1032;
const SHROUD_OF_DISTRESS: u32 = 1031;
const DWARVEN_STABILITY: u32 = 2423;
const MENTAL_BLOCK: u32 = 2417;
// FoWTowerOfCourage.au3: FOW_TOC_MODELID_ABYSSAL, FOW_TOC_MODELID_SHADOW_RANGER
const ABYSSAL: u32 = 2861;
const RANGER: u32 = 2859;

fn abyssals_and(rangers: u32) -> Scenario {
    let foe = |x, y, model| {
        let foe = Foe::at(x, y).model(ModelId(model)).health(900).damage(2);
        foe.drops(Stuff::gold(10))
    };
    let mut inside = Map::explorable(FISSURE, at(-22_500., -1_500.));
    inside = inside.group(4, foe(-13_600., -1_700., ABYSSAL).speed(320.));
    if rangers > 0 {
        // They stay where they are
        inside = inside.group(rangers, foe(-14_275., -1_900., RANGER).notices(0.));
    }
    let whirling = SimSkill::damage(WHIRLING_DEFENSE, 1_000)
        .activation(ms(0))
        .around(range::NEARBY)
        .recharge(ms(60_000));
    let charge = SimSkill::damage(DEATHS_CHARGE, 1).jumps();
    fissure(inside, fights_alone(Profession::Ranger))
        .available(
            HeroId(27),
            Character::new().professions(Profession::Monk, None),
        )
        .available(
            HeroId(11),
            Character::new().professions(Profession::Paragon, None),
        )
        .knows(whirling)
        .knows(charge.recharge(ms(30_000)))
        .knows(at_once(2356).recharge(ms(30_000)))
        .knows(upkept(DWARVEN_STABILITY, 25, 30))
        .knows(upkept(MENTAL_BLOCK, 11, 60))
        .knows(upkept(SHROUD_OF_DISTRESS, 60, 45))
}

fn tower() -> Scenario {
    abyssals_and(4)
}

#[test]
fn tower_of_courage_kills_abyssals_and_rangers_with_whirling_defense() {
    let sim = good_run(TOWER, tower());
    assert_eq!((is_dead(&sim), gold(&sim)), (8, 5_080));
    let visited = [CHANTRY_OF_SECRETS, FISSURE, CHANTRY_OF_SECRETS];
    assert_eq!(visits(&sim), visited);
    // Once for each group
    let whirls = when_used(&sim, WHIRLING_DEFENSE);
    assert_eq!(whirls.len(), 2, "{whirls:?}");
    assert!(whirls[1] - whirls[0] >= ms(60_000), "{whirls:?}");
    assert_eq!(when_used(&sim, DEATHS_CHARGE).len(), 1);
    assert!(when_used(&sim, HEART_OF_SHADOW).is_empty());
    let commands = sim.commands().into_iter().map(|(_, command)| command);
    let told: Vec<_> = commands
        .filter_map(|command| match command {
            Command::UseHeroSkill { hero, slot, .. } => Some((hero.number(), slot.number())),
            _ => None,
        })
        .collect();
    // FoWTowerOfCourage.au3: HeroesCastFoWToCBuffs
    let expected = [
        (1, 1),
        (2, 1),
        (2, 5),
        (1, 2),
        (1, 6),
        (2, 6),
        (2, 7),
        (2, 2),
        (2, 8),
    ];
    assert_eq!(told, expected);
}

#[test]
fn tower_of_courage_fails_without_rangers() {
    let (run, sim) = play_in_week(TOWER, abyssals_and(0), Control::new());
    let error = run.error();
    assert!(error.contains("there are no rangers"), "{error}");
    // What fell before is kept
    assert_eq!((is_dead(&sim), gold(&sim)), (4, 5_040));
}

#[test]
fn tower_of_courage_is_entered_for_free_or_with_a_scroll() {
    refuses_for_free(TOWER, tower);
    let both = "With a scroll, from the Temple of the Ages";
    let sim = enters_with_scroll(TOWER, both, FOW_SCROLL, tower());
    assert_eq!(map_of(&sim), TEMPLE_OF_THE_AGES);
}

#[test]
fn tower_of_courage_ends_well_when_it_is_interrupted() {
    ends_well(TOWER, tower, &[0.3, 0.5, 0.7, 0.9]);
}

// UW Chamber Traps

const TRAPS: &str = "missions/uw_chamber_traps";
// GWA2_ID_Skills.au3
const TRAPPERS_SPEED: u32 = 1475;
const ARCANE_ECHO: u32 = 75;
const ECHO: u32 = 74;
const DUST_TRAP: u32 = 457;
const BARBED_TRAP: u32 = 458;
const FLAME_TRAP: u32 = 459;
const ETHER_SIGNET: u32 = 881;
// UWChamberTraps.au3: UWCT_DYING_NIGHTMARE_MODEL_ID
const NIGHTMARE: ModelId = ModelId(2318);

/// Copies of skills do not exist here, so Echo and Arcane Echo stay what they are.
fn chamber(first: Option<Foe>) -> Scenario {
    let inside = Map::explorable(UNDERWORLD, at(900., 7_000.));
    let mut inside = inside.group(2, aatxe(-1_900., 6_900.));
    if let Some(first) = first {
        inside = inside.group(2, first);
    }
    let trap = |id, recharge| {
        let trap = SimSkill::damage(id, 1_000).around(range::NEARBY);
        trap.recharge(ms(recharge))
    };
    let player = fights_alone(Profession::Ranger).damage(1).energy(300);
    underworld(inside, player)
        .knows(at_once(TRAPPERS_SPEED).recharge(ms(30_000)))
        .knows(at_once(ARCANE_ECHO).recharge(ms(20_000)))
        .knows(at_once(ECHO).recharge(ms(20_000)))
        .knows(at_once(ETHER_SIGNET).recharge(ms(45_000)).energy(0))
        .knows(at_once(WHIRLING_DEFENSE).recharge(ms(60_000)))
        .knows(trap(DUST_TRAP, 30_000))
        .knows(trap(BARBED_TRAP, 20_000))
        .knows(trap(FLAME_TRAP, 20_000))
}

fn two_groups() -> Scenario {
    chamber(Some(aatxe(-150., 8_600.)))
}

#[test]
fn chamber_traps_kills_both_groups_on_its_traps() {
    let sim = good_run(TRAPS, two_groups());
    assert_eq!((is_dead(&sim), gold(&sim)), (4, 5_040));
    assert_eq!(map_of(&sim), TEMPLE_OF_THE_AGES);
    assert_eq!(when_used(&sim, WHIRLING_DEFENSE).len(), 2);
    let used = used(&sim);
    let expected = [
        TRAPPERS_SPEED,
        ARCANE_ECHO,
        ECHO,
        DUST_TRAP,
        BARBED_TRAP,
        FLAME_TRAP,
    ];
    assert_eq!(used[..6], expected);
    let set = sim.world(|world| world.weapon_set());
    assert_eq!(set, WeaponSet::new(3));
}

#[test]
fn chamber_traps_kills_a_nightmare_that_comes_first() {
    let comes = |world: &mut World| {
        let nightmare = Foe::at(1_300., 7_600.).model(NIGHTMARE).damage(1);
        world.add_foe(nightmare.health(3));
    };
    let sim = good_run(TRAPS, two_groups().at(ms(50_000), comes));
    assert_eq!(is_dead(&sim), 5);
}

#[test]
fn chamber_traps_turns_back_when_an_aatxe_fights_already() {
    let near = aatxe(1_000., 8_600.);
    let sim = good_run(TRAPS, chamber(Some(near)));
    assert_eq!(is_dead(&sim), 4);
}

#[test]
fn chamber_traps_goes_on_when_the_first_group_is_not_there() {
    let (run, sim) = play_in_week(TRAPS, chamber(None), Control::new());
    assert_eq!(run.result, Ok(()));
    assert_eq!(is_dead(&sim), 2);
}

#[test]
fn chamber_traps_is_entered_for_free_or_with_a_scroll() {
    refuses_for_free(TRAPS, two_groups);
    enters_with_scroll(TRAPS, WITH_SCROLL, UW_SCROLL, two_groups());
}

#[test]
fn chamber_traps_ends_well_when_it_is_interrupted() {
    ends_well(TRAPS, two_groups, &[0.2, 0.45, 0.65, 0.9]);
}
