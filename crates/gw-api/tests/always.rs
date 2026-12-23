//! Consumables that the user wants in every bot.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_api::consumables::{Consumables, Need};
use gw_api::inventory::ALL_BAGS;
use gw_core::*;
use gw_data::{ITEMS, SKILLS};
use gw_sim::*;

const FIELD: MapId = MapId(200);
const TOWN: MapId = MapId(1);
const CONSET: [&str; 3] = [
    "ARMOR_OF_SALVATION",
    "ESSENCE_OF_CELERITY",
    "GRAIL_OF_MIGHT",
];
const EFFECTS: [&str; 3] = [
    "ARMOR_OF_SALVATION_EFFECT",
    "GRAIL_OF_MIGHT_EFFECT",
    "ESSENCE_OF_CELERITY_EFFECT",
];

fn item(name: &str) -> ModelId {
    ITEMS.id(name).unwrap()
}

fn skill(name: &str) -> SkillId {
    SKILLS.id(name).unwrap()
}

/// So many trifectas and of each conset. They last this many seconds.
fn field(trifectas: u32, consets: u32, seconds: u64) -> Scenario {
    let time = Duration::from_secs(seconds);
    let here = Position::default();
    let mut scenario = Scenario::new(Map::explorable(FIELD, here)).map(Map::outpost(TOWN, here));
    if trifectas > 0 {
        let trifecta = Stuff::new(item("HEROES_TRIFECTA")).stack(trifectas);
        let add = |stuff: Stuff, name| stuff.effect(skill(name), time);
        scenario = scenario.carries(EFFECTS.into_iter().fold(trifecta, add));
    }
    if consets > 0 {
        for name in CONSET {
            let one = Stuff::new(item(name)).stack(consets);
            scenario = scenario.carries(one.effect(skill(&format!("{name}_EFFECT")), time));
        }
    }
    scenario
}

fn left(sim: &Sim, name: &str) -> u32 {
    sim.world(|world| world.carried(item(name)))
}

/// Calls it often for this long, as a bot between its steps.
fn play_for(all: &mut Consumables, sim: &Sim, seconds: u64) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    let end = session.now() + Duration::from_secs(seconds);
    while session.now() < end {
        all.keep_up(&session).unwrap();
        session.sleep(ms(200)).unwrap();
    }
}

#[test]
fn consets_are_only_used_once_no_trifecta_is_left() {
    // Utils-Storage.au3: UseConset
    let sim = field(2, 5, 60).start();
    let mut all = Consumables::new(ALL_BAGS).conset(Need::Allowed).trifecta();
    play_for(&mut all, &sim, 100);
    assert_eq!(left(&sim, "HEROES_TRIFECTA"), 0);
    assert_eq!(CONSET.map(|name| left(&sim, name)), [5; 3]);
    play_for(&mut all, &sim, 60);
    assert_eq!(CONSET.map(|name| left(&sim, name)), [4; 3]);
}

#[test]
fn a_trifecta_waits_until_everyone_is_alive_and_is_never_used_in_towns() {
    let sim = field(5, 0, 600).hero(HeroId(25), Character::new()).start();
    let hero = sim.world(|world| world.heroes())[0].id;
    let mut all = Consumables::new(ALL_BAGS).trifecta();
    sim.world(|world| world.kill(hero));
    // It takes a moment to fall
    Session::new(&sim, Control::new(), 1, |_| {})
        .sleep(ms(500))
        .unwrap();
    play_for(&mut all, &sim, 20);
    assert_eq!(left(&sim, "HEROES_TRIFECTA"), 5);
    sim.world(|world| world.change_map(TOWN));
    play_for(&mut all, &sim, 20);
    assert_eq!(left(&sim, "HEROES_TRIFECTA"), 5);
    sim.world(|world| world.change_map(FIELD));
    play_for(&mut all, &sim, 20);
    assert_eq!(left(&sim, "HEROES_TRIFECTA"), 4);
}

#[test]
fn an_item_whose_effect_never_shows_up_is_used_three_times_per_instance() {
    // Utils-Storage.au3: MaintainItemEffects
    let feast = Stuff::new(item("EMPOWERING_FEAST")).stack(9);
    let sim = field(0, 0, 0).carries(feast).start();
    let mut all = Consumables::new(ALL_BAGS).feast();
    play_for(&mut all, &sim, 60);
    assert_eq!(left(&sim, "EMPOWERING_FEAST"), 6);
    sim.world(|world| world.change_map(FIELD));
    play_for(&mut all, &sim, 60);
    assert_eq!(left(&sim, "EMPOWERING_FEAST"), 3);
}

#[test]
fn scouting_items_that_last_for_ever_go_first() {
    let time = Duration::from_secs(600);
    let view = skill("BIRDS_EYE_VIEW");
    let seek = skill("SEEK_AND_DESTROY");
    let sim = field(0, 0, 0)
        .carries(
            Stuff::new(item("BIRDS_EYE_COMPASS"))
                .stack(3)
                .effect(view, time),
        )
        .carries(
            Stuff::new(item("INFINITE_BIRDS_EYE_COMPASS"))
                .lasting()
                .effect(view, time),
        )
        .carries(
            Stuff::new(item("STALKERS_RATION"))
                .stack(3)
                .effect(seek, time),
        )
        .start();
    let mut all = Consumables::new(ALL_BAGS).scouting_items();
    play_for(&mut all, &sim, 20);
    assert_eq!(left(&sim, "BIRDS_EYE_COMPASS"), 3);
    assert_eq!(left(&sim, "STALKERS_RATION"), 2);
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    let effects = session.effects(Member::Player).unwrap();
    assert!(effects.iter().any(|active| active.skill == view));
}

#[test]
fn three_trifectas_replace_consets_that_a_bot_needs() {
    // SoO.au3: SoOHasEnoughConsets
    for (trifectas, missing) in [(2, 3), (3, 0)] {
        let sim = field(trifectas, 0, 600).start();
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let needs = || Consumables::new(ALL_BAGS).conset(Need::Required);
        assert_eq!(needs().missing(&session).unwrap().len(), 3);
        let permitted = needs().trifecta().missing(&session).unwrap();
        assert_eq!(permitted.len(), missing);
    }
}
