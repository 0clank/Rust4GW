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
const WITH_SCROLL: &str = "With a scroll";
// GWA2_ID_Items.au3: ID_UW_SCROLL
const UW_SCROLL: ModelId = ModelId(3746);
// GWA2_ID.au3: ID_BLADED_AATXE
const AATXE: ModelId = ModelId(2389);

/// Who appears at the statue and lets the party in.
fn servant(place: Position, fee: u32, realm: MapId) -> Npc {
    Npc::at(place.x, place.y).answer(DialogId(0x86), move |world| {
        let mut gold = world.gold();
        gold.carried -= fee;
        world.set_gold(gold);
        world.change_map(realm);
    })
}

fn underworld(fee: u32, inside: Map, player: Character) -> Scenario {
    let temple = Map::outpost(TEMPLE_OF_THE_AGES, at(-4_000., 19_000.));
    let chantry = Map::outpost(CHANTRY_OF_SECRETS, at(-9_500., 3_500.));
    Scenario::new(temple.npc(servant(at(-4_100., 19_800.), fee, UNDERWORLD)))
        .map(chantry.npc(servant(at(-9_000., 3_900.), fee, UNDERWORLD)))
        .map(inside)
        .player(player)
        .gold(Gold {
            carried: 5_000,
            stored: 0,
        })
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
        assert_eq!(map_of(&sim), TEMPLE_OF_THE_AGES);
    }
}

/// With a scroll in any week, and from the other outpost.
fn enters_with_scroll(name: &str, variant: &str, scroll: ModelId, scenario: Scenario) -> Sim {
    let realm = UNDERWORLD;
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
    underworld(0, inside, player)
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
