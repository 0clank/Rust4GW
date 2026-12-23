//! Chest runs that the original has beside those of its README, each on a made-up piece of its area. As in [`super::farms`],
//! they cannot show that the player survives.

use std::time::Duration;

use super::farms::*;
use super::own_farms_2::ends_well;
use super::runs::{gold, refuses_without_lockpicks, valley};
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
const MYSTIC_HEALING: u32 = 1527;
const CAUTERY_SIGNET: u32 = 1588;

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

/// Those who heal from the entrance, in the order of the bots.
fn with_support(scenario: Scenario) -> Scenario {
    let heroes = [
        (23, Profession::Dervish),
        (9, Profession::Dervish),
        (16, Profession::Dervish),
        (3, Profession::Monk),
        (11, Profession::Paragon),
        (4, Profession::Necromancer),
        (14, Profession::Necromancer),
    ];
    with_heroes(scenario, &heroes)
        .knows(at_once(MYSTIC_HEALING).recharge(ms(3_000)))
        .knows(at_once(CAUTERY_SIGNET).recharge(ms(4_000)))
}

/// The heroes stay at this point, and heal in turns: four of them often, and three seldom.
fn check_support(sim: &Sim, entrance: Position) {
    let (mut flags, mut healers, mut curers) = (0, Vec::new(), Vec::new());
    for (_, command) in sim.commands() {
        match command {
            Command::FlagHero { at: Some(at), .. } => {
                assert!(at.distance_to(entrance) < 500., "{at:?}");
                flags += 1;
            }
            Command::UseHeroSkill { hero, .. } if hero.number() < 5 => healers.push(hero.number()),
            Command::UseHeroSkill { hero, .. } => curers.push(hero.number()),
            _ => {}
        }
    }
    assert_eq!(flags, 7);
    assert_eq!(healers[..5], [2, 1, 3, 4, 2]);
    assert_eq!(curers[..4], [5, 6, 7, 5]);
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

// Pongmei Assassin

const BOREAS_SEABED: MapId = MapId(219);
const PONGMEI_VALLEY: MapId = MapId(211);
const PONGMEI_SIN: &str = "runs/pongmei_sin";

fn chests_of_pongmei() -> Scenario {
    let scenario = valley(|map| {
        map.chest(at(13_000., -1_000.), CHEST, [Stuff::gold(100)])
            .chest(at(-7_000., 9_000.), CHEST, [Stuff::gold(200)])
    });
    with_support(assassin(scenario)).carries(Stuff::lockpicks(10))
}

#[test]
fn pongmei_as_an_assassin_opens_the_chests_with_two_stances_in_turns() {
    let sim = play_farm(PONGMEI_SIN, chests_of_pongmei());
    assert_eq!((map_of(&sim), gold(&sim)), (BOREAS_SEABED, 300));
    check_support(&sim, at(23_000., 1_000.));
    assert!(!when_used(&sim, SHADOW_FORM).is_empty());
    let (dashes, escapes) = (when_used(&sim, DASH), when_used(&sim, DARK_ESCAPE));
    assert!(dashes.len() > 5 && escapes.len() > 5);
    assert!(escapes[0] - dashes[0] >= ms(2_900));
    // Dash would end Dark Escape
    for escape in escapes {
        let next = dashes.iter().find(|dash| **dash > escape);
        assert!(next.is_none_or(|next| *next - escape >= ms(15_900)));
    }
}

#[test]
fn pongmei_as_an_assassin_flees_with_heart_of_shadow_when_it_is_dying() {
    // From 9,000 points down to less than 100
    let hurt = chests_of_pongmei().at(ms(60_000), |world| {
        let me = world.player().unwrap().position;
        world.add_foe(Foe::at(me.x + 50., me.y).damage(8_950));
    });
    let sim = hurt.start();
    let _ = play_on(&bot(PONGMEI_SIN), &sim);
    let fled = when_used(&sim, HEART_OF_SHADOW)[0];
    assert!(fled > ms(60_000) && fled < ms(66_000), "{fled:?}");
}

#[test]
fn pongmei_as_an_assassin_fails_without_a_chest() {
    let empty = with_support(assassin(valley(|map| map))).carries(Stuff::lockpicks(1));
    let sim = empty.start();
    let run = play_on(&bot(PONGMEI_SIN), &sim);
    assert!(run.error().contains("no chest was opened"));
}

#[test]
fn pongmei_as_an_assassin_does_not_begin_without_lockpicks() {
    let without = with_support(assassin(valley(|map| map)));
    refuses_without_lockpicks(PONGMEI_SIN, without, PONGMEI_VALLEY);
}

#[test]
fn pongmei_as_an_assassin_ends_well_when_it_is_interrupted() {
    let parts = [0.15, 0.4, 0.8];
    ends_well(PONGMEI_SIN, BOREAS_SEABED, chests_of_pongmei, &parts);
}

// Barbarous Shore

const BARBAROUS: &str = "runs/barbarous_shore";

fn single_chest() -> Scenario {
    let scenario = shore(|map| {
        map.group(2, Foe::at(-14_600., 7_000.).damage(2)).chest(
            at(-15_600., 5_800.),
            CHEST,
            [Stuff::gold(100)],
        )
    });
    with_support(scenario).carries(Stuff::lockpicks(10))
}

/// Shadow Form all the time, and no stance that ends Deadly Paradox while it is cast.
fn check_perma_shadow_form(sim: &Sim) {
    let (forms, paradoxes) = (when_used(sim, SHADOW_FORM), when_used(sim, DEADLY_PARADOX));
    assert_eq!(forms.len(), paradoxes.len());
    let pauses = forms.windows(2).map(|pair| pair[1] - pair[0]);
    let longest = pauses.max().unwrap();
    assert!(longest < ms(33_000), "{longest:?}");
    for stance in [DASH, DARK_ESCAPE] {
        for used in when_used(sim, stance) {
            let since = paradoxes.iter().filter(|paradox| **paradox <= used).max();
            assert!(used - *since.unwrap() >= ms(2_400), "{used:?}");
        }
    }
}

#[test]
fn barbarous_shore_opens_its_chest_under_shadow_form() {
    let sim = play_farm(BARBAROUS, single_chest());
    println!(
        "LEN {:?} {:?}",
        now(&sim),
        sim.log()
            .iter()
            .filter(|e| matches!(e.what, Happened::Arrived(_)))
            .map(|e| e.at)
            .collect::<Vec<_>>()
    );
    assert_eq!((map_of(&sim), gold(&sim)), (CAMP_HOJANU, 100));
    // Once more at first, so that the next runs begin at the exit
    assert_eq!(arrivals(&sim, BARBAROUS_SHORE), 2);
    check_support(&sim, at(-13_800., 18_000.));
    check_perma_shadow_form(&sim);
    assert!(!when_used(&sim, DARK_ESCAPE).is_empty());
    assert!(when_used(&sim, HEART_OF_SHADOW).is_empty());
}

#[test]
fn barbarous_shore_gets_free_and_goes_on() {
    let blocked = single_chest().at(ms(75_000), block_with_foe_behind);
    let sim = play_farm(BARBAROUS, blocked);
    assert_eq!(gold(&sim), 100);
    let freed = when_used(&sim, HEART_OF_SHADOW)[0];
    assert!(freed > ms(75_000) && freed < ms(79_000), "{freed:?}");
}

#[test]
fn barbarous_shore_fails_if_it_does_not_get_there() {
    // Something stands on one of the points
    let blocked = shore(|map| map.obstacle(at(-14_132., 8_709.), 400.));
    let sim = with_support(blocked).carries(Stuff::lockpicks(1)).start();
    let run = play_on(&bot(BARBAROUS), &sim);
    let expected = "did not get to the place of the chest";
    assert!(run.error().contains(expected), "{}", run.error());
    assert_eq!(map_of(&sim), CAMP_HOJANU);
}

#[test]
fn barbarous_shore_ends_well_without_a_chest() {
    let empty = with_support(shore(|map| map)).carries(Stuff::lockpicks(1));
    let sim = play_farm(BARBAROUS, empty);
    assert_eq!((map_of(&sim), gold(&sim)), (CAMP_HOJANU, 0));
}

#[test]
fn barbarous_shore_does_not_begin_without_lockpicks() {
    let without = with_support(shore(|map| map));
    refuses_without_lockpicks(BARBAROUS, without, BARBAROUS_SHORE);
}

#[test]
fn barbarous_shore_ends_well_when_it_is_interrupted() {
    ends_well(BARBAROUS, CAMP_HOJANU, single_chest, &[0.6, 0.75, 0.85]);
}

// Barbarous Shore, Whole Map

const BARBAROUS_FULL: &str = "runs/barbarous_shore_full";

/// Two chests, one of them past some points of the way, and something on another point.
fn whole_shore() -> Scenario {
    let scenario = shore(|map| {
        map.group(2, Foe::at(-14_600., 7_000.).damage(2))
            .chest(at(-15_600., 5_800.), CHEST, [Stuff::gold(100)])
            .chest(at(9_500., 6_000.), CHEST, [Stuff::gold(200)])
            .obstacle(at(-4_602., -3_268.), 300.)
    });
    with_support(scenario).carries(Stuff::lockpicks(10))
}

#[test]
fn the_whole_barbarous_shore_opens_all_chests_and_leaves_out_what_it_cannot_reach() {
    let sim = whole_shore().start();
    let run = play_on(&bot(BARBAROUS_FULL), &sim);
    assert_eq!(run.result, Ok(()));
    assert_eq!((map_of(&sim), gold(&sim)), (CAMP_HOJANU, 300));
    let warnings = run.messages(Level::Warning);
    let left_out = "Did not get to (-4602, -3268) in 45 seconds";
    assert_eq!(warnings, [left_out]);
    // After a chest it goes on at the nearest point, and never back
    let points: Vec<_> = run.steps().iter().map(|step| step.0).collect();
    assert!(points.is_sorted_by(|one, next| one < next), "{points:?}");
    assert_eq!(points.last(), Some(&133));
    assert!(points.len() < 133);
    check_perma_shadow_form(&sim);
}

#[test]
fn the_whole_barbarous_shore_does_not_begin_without_lockpicks() {
    let without = with_support(shore(|map| map));
    refuses_without_lockpicks(BARBAROUS_FULL, without, BARBAROUS_SHORE);
}

#[test]
fn the_whole_barbarous_shore_ends_well_without_a_chest_and_when_it_is_interrupted() {
    let empty = || with_support(shore(|map| map)).carries(Stuff::lockpicks(1));
    ends_well(BARBAROUS_FULL, CAMP_HOJANU, empty, &[0.25, 0.6]);
}

// Rhea's Crater Chests

const SEAFARERS_REST: MapId = MapId(289);
const RHEAS_CRATER: MapId = MapId(202);
const RHEAS: &str = "runs/rheas_crater";
const SHRINE: Position = Position::new(24., 3_673.);

fn crater(fill: impl FnOnce(Map) -> Map) -> Scenario {
    let area = Area {
        outpost: (SEAFARERS_REST, at(-11_400., -21_500.)),
        out: at(-11_133., -18_232.),
        area: (RHEAS_CRATER, at(-10_800., -18_400.)),
        back: at(-10_900., -17_000.),
    };
    let heroes = [
        (27, Profession::Monk),
        (3, Profession::Monk),
        (11, Profession::Paragon),
        (10, Profession::Elementalist),
        (26, Profession::Elementalist),
        (25, Profession::Ritualist),
        (7, Profession::Monk),
    ];
    let scenario = area.scenario(|map| fill(map.shrine(SHRINE)));
    with_heroes(assassin(scenario), &heroes)
}

/// The first foes kill the whole party a moment after the player is there. In the game it is the player alone.
fn dies_at_first(scenario: Scenario) -> Scenario {
    scenario.at(ms(50_000), World::kill_party)
}

/// One near the shrine and one on the left.
fn chests_of_rhea() -> Scenario {
    let scenario = crater(|map| {
        map.chest(at(-1_200., 4_800.), CHEST, [Stuff::gold(100)])
            .chest(at(-3_800., -1_500.), CHEST, [Stuff::gold(200)])
            .group(2, Foe::at(-2_600., -300.).damage(2))
    });
    dies_at_first(scenario).carries(Stuff::lockpicks(10))
}

#[test]
fn rheas_crater_dies_on_purpose_and_opens_the_chests_around_the_shrine() {
    let sim = play_farm(RHEAS, chests_of_rhea());
    assert_eq!((map_of(&sim), gold(&sim)), (SEAFARERS_REST, 300));
    let state = sim.world(|world| world.weapon_set());
    assert_eq!(state, WeaponSet::new(3));
    // On the way to its death it only runs faster
    assert!(when_used(&sim, DASH)[0] < ms(50_000));
    let (forms, paradoxes) = (
        when_used(&sim, SHADOW_FORM),
        when_used(&sim, DEADLY_PARADOX),
    );
    assert!(forms[0] > ms(50_000) && paradoxes[0] < forms[0]);
    // The heroes stay behind at first, and come along later
    let flags = sim
        .commands()
        .into_iter()
        .filter_map(|(at, command)| matches!(command, Command::FlagParty(Some(_))).then_some(at));
    assert_eq!(flags.count(), 1);
}

#[test]
fn rheas_crater_goes_to_the_left_at_once_without_a_chest_near_the_shrine() {
    let only_left = crater(|map| map.chest(at(-3_900., -3_300.), CHEST, [Stuff::gold(200)]));
    let sim = play_farm(RHEAS, dies_at_first(only_left).carries(Stuff::lockpicks(1)));
    assert_eq!(gold(&sim), 200);
}

#[test]
fn rheas_crater_ends_well_without_a_chest() {
    let empty = dies_at_first(crater(|map| map)).carries(Stuff::lockpicks(1));
    let sim = play_farm(RHEAS, empty);
    assert_eq!((map_of(&sim), gold(&sim)), (SEAFARERS_REST, 0));
}

#[test]
fn rheas_crater_fails_if_nobody_kills_the_player() {
    let sim = crater(|map| map).carries(Stuff::lockpicks(1)).start();
    let run = play_on(&bot(RHEAS), &sim);
    let error = run.error();
    assert!(error.contains("dying at the first foes"), "{error}");
    assert_eq!(map_of(&sim), SEAFARERS_REST);
}

#[test]
fn rheas_crater_does_not_begin_without_lockpicks() {
    refuses_without_lockpicks(RHEAS, crater(|map| map), RHEAS_CRATER);
}

#[test]
fn rheas_crater_ends_well_when_it_is_interrupted() {
    ends_well(RHEAS, SEAFARERS_REST, chests_of_rhea, &[0.7, 0.8, 0.9]);
}
