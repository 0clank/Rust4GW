//! Chest runs that the original has beside those of its README, each on a made-up piece of its area. As in [`super::farms`],
//! they cannot show that the player survives.

use std::time::Duration;

use super::farms::*;
use super::own_farms_2::ends_well;
use super::runs::{gold, refuses_without_lockpicks};
use super::*;

// GWA2_ID_Skills.au3
const DEATHS_CHARGE: u32 = 952;
const HEART_OF_SHADOW: u32 = 1032;
const SHADOW_FORM: u32 = 826;
const DEADLY_PARADOX: u32 = 572;
const I_AM_UNSTOPPABLE: u32 = 2356;
const DASH: u32 = 1043;
const DARK_ESCAPE: u32 = 1037;
const DWARVEN_STABILITY: u32 = 2423;

/// An assassin with the skills that most of these runs have. How long they last is made up.
fn assassin(scenario: Scenario) -> Scenario {
    let player = Character::new()
        .professions(Profession::Assassin, Some(Profession::Warrior))
        .health(9_000)
        .energy(500);
    scenario
        .player(player)
        .knows(upkept(SHADOW_FORM, 21, 30).activation(ms(1_000)))
        .knows(at_once(DEADLY_PARADOX).recharge(ms(10_000)))
        .knows(at_once(I_AM_UNSTOPPABLE).recharge(ms(20_000)))
        .knows(upkept(DWARVEN_STABILITY, 30, 30))
        .knows(upkept(DASH, 3, 8))
        .knows(upkept(DARK_ESCAPE, 11, 20))
        .knows(SimSkill::new(HEART_OF_SHADOW, Effect::Nothing).jumps())
        .knows(
            SimSkill::damage(DEATHS_CHARGE, 1)
                .jumps()
                .recharge(ms(30_000)),
        )
}

fn with_heroes(scenario: Scenario, heroes: &[(u32, Profession)]) -> Scenario {
    heroes.iter().fold(scenario, |scenario, (id, profession)| {
        let hero = Character::new().professions(*profession, None);
        scenario.available(HeroId(*id), hero)
    })
}

/// The moments at which it was seen to use a skill for the first time come in this order.
fn firsts(sim: &Sim, skills: &[u32]) -> Vec<Duration> {
    skills.iter().map(|id| when_used(sim, *id)[0]).collect()
}

/// Something holds the player, and somebody stands behind it.
fn block_with_foe_behind(world: &mut World) {
    let me = world.player().unwrap();
    let (cos, sin) = me.rotation;
    let (x, y) = (me.position.x - 400. * cos, me.position.y - 400. * sin);
    world.add_foe(Foe::at(x, y).notices(-1.));
    world.block_player();
}

// Bukdek Byway

const BUKDEK_BYWAY: MapId = MapId(240);
const BUKDEK: &str = "runs/bukdek_byway";

/// It is another one during festivals.
fn kaineng_center() -> MapId {
    gw_data::maps::by_name("KAINENG_CENTER", std::time::SystemTime::now()).unwrap()
}

/// With foes around the chest.
fn byway(chests: &[Position]) -> Scenario {
    let area = Area {
        outpost: (kaineng_center(), at(2_600., -1_300.)),
        out: at(3_200., -4_805.),
        area: (BUKDEK_BYWAY, at(-6_700., 19_800.)),
        back: at(-6_595., 20_254.),
    };
    let scenario = area.scenario(|map| {
        let map = map.group(3, Foe::at(3_900., 14_900.).damage(2));
        let chests = chests.iter();
        chests.fold(map, |map, at| map.chest(*at, CHEST, [Stuff::gold(100)]))
    });
    let heroes = [
        (12, Profession::Ranger),
        (11, Profession::Paragon),
        (6, Profession::Warrior),
        (16, Profession::Dervish),
        (9, Profession::Dervish),
        (23, Profession::Dervish),
        (18, Profession::Warrior),
    ];
    with_heroes(assassin(scenario), &heroes)
}

fn chest_of_bukdek() -> Scenario {
    byway(&[at(3_908., 14_348.)]).carries(Stuff::lockpicks(10))
}

#[test]
fn bukdek_byway_enters_twice_at_first_and_opens_the_chest() {
    let sim = chest_of_bukdek().start();
    let run = play_on(&bot(BUKDEK), &sim);
    assert_eq!(run.result, Ok(()));
    assert_eq!((map_of(&sim), gold(&sim)), (kaineng_center(), 100));
    assert_eq!(arrivals(&sim, BUKDEK_BYWAY), 2);
    // Before it is at the chest, and without Deadly Paradox
    let opened = sim.commands().into_iter();
    let mut opened = opened.filter(|(_, command)| *command == Command::OpenChest);
    let opened = opened.next().unwrap().0;
    let [form, unstoppable] = firsts(&sim, &[SHADOW_FORM, I_AM_UNSTOPPABLE])[..] else {
        panic!()
    };
    assert!(form < unstoppable && unstoppable < opened);
    assert!(opened - form < ms(15_000), "{:?}", opened - form);
    assert!(when_used(&sim, DEADLY_PARADOX).is_empty());

    // The game puts the player at the exit after resigning, and from there once is enough
    sim.world(|world| world.put_player(at(3_000., -4_600.)));
    let run = play_on(&bot(BUKDEK), &sim);
    assert_eq!(run.result, Ok(()));
    assert_eq!(arrivals(&sim, BUKDEK_BYWAY), 3);
}

#[test]
fn bukdek_byway_says_so_if_there_is_no_chest() {
    let sim = byway(&[]).carries(Stuff::lockpicks(1)).start();
    let run = play_on(&bot(BUKDEK), &sim);
    assert_eq!(run.result, Ok(()));
    let warnings = run.messages(Level::Warning);
    assert!(warnings.contains(&"No chest was opened"), "{warnings:?}");
}

#[test]
fn bukdek_byway_does_not_begin_without_lockpicks() {
    refuses_without_lockpicks(BUKDEK, byway(&[]), BUKDEK_BYWAY);
}

#[test]
fn bukdek_byway_ends_well_when_it_is_interrupted() {
    let parts = [0.55, 0.7, 0.85];
    ends_well(BUKDEK, kaineng_center(), chest_of_bukdek, &parts);
}

// NF Q8 Chests

const CAMP_HOJANU: MapId = MapId(376);
const BARBAROUS_SHORE: MapId = MapId(375);
const SHADOW_SANCTUARY: u32 = 2091;
const NF_Q8: &str = "runs/nf_q8_chests";

/// The way of the player through Barbarous Shore begins at (-13,800, 18,000).
fn shore(fill: impl FnOnce(Map) -> Map) -> Scenario {
    let area = Area {
        outpost: (CAMP_HOJANU, at(-18_000., 17_000.)),
        out: at(-14_012., 18_242.),
        area: (BARBAROUS_SHORE, at(-13_800., 18_000.)),
        back: at(-14_500., 18_540.),
    };
    assassin(area.scenario(fill)).knows(upkept(SHADOW_SANCTUARY, 5, 30))
}

/// One close to a spot, and one that is too far away.
fn chests_of_nf_q8() -> Scenario {
    let scenario = shore(|map| {
        map.group(2, Foe::at(-14_500., 9_000.).damage(2))
            .chest(at(-14_900., 9_500.), CHEST, [Stuff::gold(100)])
            .chest(at(-17_500., 9_845.), CHEST, [Stuff::gold(200)])
    });
    scenario.carries(Stuff::lockpicks(10))
}

#[test]
fn nf_q8_opens_only_the_chests_close_to_its_spots() {
    let sim = play_farm(NF_Q8, chests_of_nf_q8());
    assert_eq!((map_of(&sim), gold(&sim)), (CAMP_HOJANU, 100));
    assert!(when_used(&sim, DASH).len() > 10);
    // Because of the foes at the chest: the player is healthy all the time
    assert!(!when_used(&sim, SHADOW_FORM).is_empty());
}

#[test]
fn nf_q8_defends_itself_when_it_is_hurt() {
    let hurt = chests_of_nf_q8().at(ms(60_000), |world| {
        let me = world.player().unwrap().position;
        world.add_foe(Foe::at(me.x + 50., me.y).damage(1_500));
    });
    let sim = hurt.start();
    let _ = play_on(&bot(NF_Q8), &sim);
    let [form, sanctuary] = firsts(&sim, &[SHADOW_FORM, SHADOW_SANCTUARY])[..] else {
        panic!()
    };
    assert!(form < ms(70_000), "{form:?}");
    assert!(sanctuary < ms(80_000), "{sanctuary:?}");
}

#[test]
fn nf_q8_gets_free_and_goes_on() {
    let blocked = chests_of_nf_q8().at(ms(30_000), block_with_foe_behind);
    let sim = play_farm(NF_Q8, blocked);
    assert_eq!(gold(&sim), 100);
    let freed = when_used(&sim, HEART_OF_SHADOW)[0];
    assert!(freed > ms(30_000) && freed < ms(40_000), "{freed:?}");
}

#[test]
fn nf_q8_fails_without_a_chest() {
    let sim = shore(|map| map).carries(Stuff::lockpicks(1)).start();
    let run = play_on(&bot(NF_Q8), &sim);
    assert!(run.error().contains("no chest was opened"));
    assert_eq!(map_of(&sim), CAMP_HOJANU);
}

#[test]
fn nf_q8_does_not_begin_without_lockpicks() {
    refuses_without_lockpicks(NF_Q8, shore(|map| map), BARBAROUS_SHORE);
}

#[test]
fn nf_q8_ends_well_when_it_is_interrupted() {
    ends_well(NF_Q8, CAMP_HOJANU, chests_of_nf_q8, &[0.2, 0.35, 0.7]);
}
