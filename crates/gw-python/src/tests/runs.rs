//! The runs of bots/runs, as in `farms`.

use super::farms::*;
use super::*;

// Pongmei

const BOREAS_SEABED: MapId = MapId(219);
const PONGMEI_VALLEY: MapId = MapId(211);
const DEATHS_CHARGE: u32 = 952;
const HEART_OF_SHADOW: u32 = 1032;
const SHADOW_FORM: u32 = 826;
const DEADLY_PARADOX: u32 = 572;
const PIOUS_HASTE: u32 = 1543;
const I_AM_UNSTOPPABLE: u32 = 2356;
const PONGMEI: &str = "runs/pongmei";
// GWA2_ID.au3: GADGETID_NM_CHEST
const CHEST: u32 = 4582;

/// The valley with some foes on the way. How long the skills last is made up.
pub fn valley(fill: impl FnOnce(Map) -> Map) -> Scenario {
    let area = Area {
        outpost: (BOREAS_SEABED, at(-25_000., 1_000.)),
        out: at(-26_200., 2_800.),
        area: (PONGMEI_VALLEY, at(23_000., 1_000.)),
        back: at(24_500., 1_000.),
    };
    let foe = |x, y| Foe::at(x, y).damage(2);
    let player = Character::new()
        .professions(Profession::Dervish, Some(Profession::Assassin))
        .health(9_000)
        .energy(500);
    let scenario = area.scenario(|map| {
        let map = map
            .group(3, foe(17_000., -300.))
            .group(3, foe(11_600., 8_000.))
            .foe(foe(-9_000., 2_000.));
        fill(map)
    });
    scenario
        .player(player)
        .knows(upkept(PIOUS_HASTE, 8, 10))
        .knows(upkept(SHADOW_FORM, 21, 30))
        .knows(at_once(DEADLY_PARADOX).recharge(ms(10_000)))
        .knows(at_once(I_AM_UNSTOPPABLE).recharge(ms(20_000)))
        .knows(
            SimSkill::damage(DEATHS_CHARGE, 1)
                .jumps()
                .recharge(ms(30_000)),
        )
}

/// One chest near the way, and one that is only close enough to be seen at the full range of the compass.
fn chests() -> Scenario {
    valley(|map| {
        map.chest(at(13_000., -1_000.), CHEST, [Stuff::gold(100)])
            .chest(at(-7_000., 9_000.), CHEST, [Stuff::gold(200)])
    })
    .carries(Stuff::lockpicks(10))
    // Three foes who reach the player stand around it
    .knows(SimSkill::new(HEART_OF_SHADOW, Effect::Nothing).jumps())
}

#[test]
fn pongmei_opens_the_chests_on_the_way() {
    let sim = play_farm(PONGMEI, chests());
    assert_eq!(map_of(&sim), BOREAS_SEABED);
    let gold = sim.world(|world| world.gold().carried);
    assert_eq!(gold, 300);
    assert_eq!(arrivals(&sim, PONGMEI_VALLEY), 1);
    // Shadow Form as soon as foes are ahead, with Deadly Paradox before it each time
    let (forms, paradoxes) = (
        when_used(&sim, SHADOW_FORM),
        when_used(&sim, DEADLY_PARADOX),
    );
    assert!(!forms.is_empty() && paradoxes.len() == forms.len());
    assert!(paradoxes[0] < forms[0]);
    assert!(!when_used(&sim, DEATHS_CHARGE).is_empty());
    assert!(when_used(&sim, PIOUS_HASTE).len() > 10);
}

#[test]
fn pongmei_gets_free_with_heart_of_shadow_and_goes_on() {
    // Something holds the player, and somebody stands behind it
    let blocked = chests().at(ms(60_000), |world| {
        let me = world.player().unwrap();
        let (cos, sin) = me.rotation;
        let (x, y) = (me.position.x - 400. * cos, me.position.y - 400. * sin);
        world.add_foe(Foe::at(x, y).notices(-1.));
        world.block_player();
    });
    let sim = play_farm(PONGMEI, blocked);
    assert_eq!(sim.world(|world| world.gold().carried), 300);
    // Each spell counts as standing still too, but undisturbed that takes far longer
    assert!(when_used(&sim, HEART_OF_SHADOW)[0] < ms(65_000));
}

#[test]
fn pongmei_fails_without_a_chest() {
    let sim = valley(|map| map).carries(Stuff::lockpicks(1)).start();
    let run = play_on(&bot(PONGMEI), &sim);
    assert!(run.error().contains("no chest was opened"));
    assert_eq!(map_of(&sim), BOREAS_SEABED);
}

#[test]
fn pongmei_does_not_begin_without_lockpicks() {
    let sim = valley(|map| map).start();
    let run = play_on(&bot(PONGMEI), &sim);
    // Refused, so that it is not repeated
    let expected = Error::Refused("there are no lockpicks to open chests".into());
    assert_eq!(run.result, Err(expected));
    assert_eq!(arrivals(&sim, PONGMEI_VALLEY), 0);
}

#[test]
fn pongmei_ends_well_when_it_is_interrupted() {
    ends_well_whenever(PONGMEI, BOREAS_SEABED, chests);
}

// Boreal

const BOREAL_STATION: MapId = MapId(675);
const ICE_CLIFF_CHASMS: MapId = MapId(499);
const BOREAL: &str = "runs/boreal";
const KAHMU: HeroId = HeroId(23);
const MELONNI: HeroId = HeroId(9);
const MORGAHN: HeroId = HeroId(11);
const MYSTIC_HEALING: u32 = 1527;
const CAUTERY_SIGNET: u32 = 1588;
const DASH: u32 = 1043;
const DWARVEN_STABILITY: u32 = 2423;
const SHROUD_OF_DISTRESS: u32 = 1031;
const PIOUS_RENEWAL: u32 = 1499;

/// The heroes and skills that both runs share. How long the skills last is made up.
pub fn with_support(scenario: Scenario, player: Profession) -> Scenario {
    let hero = |primary| Character::new().professions(primary, None);
    let second = (player != Profession::Assassin).then_some(Profession::Assassin);
    let player = Character::new()
        .professions(player, second)
        .health(9_000)
        .energy(500);
    scenario
        .player(player)
        .available(KAHMU, hero(Profession::Dervish))
        .available(MELONNI, hero(Profession::Dervish))
        .available(MORGAHN, hero(Profession::Paragon))
        .knows(at_once(MYSTIC_HEALING).recharge(ms(3_000)))
        .knows(at_once(CAUTERY_SIGNET).recharge(ms(4_000)))
        .knows(upkept(DWARVEN_STABILITY, 30, 30))
        .knows(upkept(SHROUD_OF_DISTRESS, 30, 45))
        .knows(at_once(I_AM_UNSTOPPABLE).recharge(ms(20_000)))
        .knows(SimSkill::new(HEART_OF_SHADOW, Effect::Nothing).jumps())
        .knows(
            SimSkill::damage(DEATHS_CHARGE, 1)
                .jumps()
                .recharge(ms(30_000)),
        )
}

fn chasms(player: Profession, fill: impl FnOnce(Map) -> Map) -> Scenario {
    let area = Area {
        outpost: (BOREAL_STATION, at(7_500., -27_900.)),
        out: at(3_986., -27_642.),
        area: (ICE_CLIFF_CHASMS, at(4_200., -27_600.)),
        back: at(5_232., -27_891.),
    };
    let aloe = Foe::at(2_900., -23_500.).model(ModelId(6540)).damage(2);
    with_support(area.scenario(|map| fill(map.foe(aloe))), player)
        .knows(upkept(DASH, 3, 8))
        .knows(at_once(PIOUS_RENEWAL).recharge(ms(5_000)))
        .knows(upkept(PIOUS_HASTE, 8, 10))
}

/// One at the first spot, and two that are only seen from the second one, in opposite directions.
fn three_chests() -> Scenario {
    chasms(Profession::Assassin, |map| {
        map.chest(at(-1_500., -18_500.), CHEST, [Stuff::gold(100)])
            .chest(at(-4_000., -10_800.), CHEST, [Stuff::gold(200)])
            .chest(at(-9_000., -14_500.), CHEST, [Stuff::gold(400)])
    })
    .carries(Stuff::lockpicks(10))
}

pub fn gold(sim: &Sim) -> u32 {
    sim.world(|world| world.gold().carried)
}

#[test]
fn boreal_opens_the_chests_around_both_spots() {
    let sim = play_farm(BOREAL, three_chests());
    assert_eq!((map_of(&sim), gold(&sim)), (BOREAL_STATION, 700));
    // Out, back once and out again
    assert_eq!(arrivals(&sim, ICE_CLIFF_CHASMS), 2);
    // Against the plants
    assert!(!when_used(&sim, I_AM_UNSTOPPABLE).is_empty());
    assert!(when_used(&sim, DASH).len() > 5);
    // Not while the player is healthy
    assert!(when_used(&sim, SHROUD_OF_DISTRESS).is_empty());
    assert!(when_used(&sim, HEART_OF_SHADOW).is_empty());
    assert_eq!(when_used(&sim, SHADOW_FORM).len(), 0);
}

#[test]
fn boreal_heroes_stay_at_the_entrance_and_heal_in_turns() {
    let sim = play_farm(BOREAL, three_chests());
    let commands = sim.commands();
    let flags = commands.iter().filter_map(|(_, command)| match command {
        Command::FlagHero { at: Some(at), .. } => Some(*at),
        _ => None,
    });
    let flags: Vec<_> = flags.collect();
    assert_eq!(flags.len(), 3);
    assert!(
        flags
            .iter()
            .all(|flag| flag.distance_to(at(4_200., -27_600.)) < 500.)
    );
    let healers = commands.iter().filter_map(|(_, command)| match command {
        Command::UseHeroSkill { hero, .. } if hero.number() < 3 => Some(hero.number()),
        _ => None,
    });
    let healers: Vec<_> = healers.collect();
    // Melonni is the second hero and begins
    assert_eq!(healers[..4], [2, 1, 2, 1]);
    let curing = when_used(&sim, CAUTERY_SIGNET);
    assert!(curing.len() > 2);
    assert!(curing.windows(2).all(|pair| pair[1] - pair[0] >= ms(4_900)));
}

#[test]
fn boreal_as_a_dervish_is_fast_with_pious_haste() {
    let dervish = chasms(Profession::Dervish, |map| map).carries(Stuff::lockpicks(1));
    let sim = play_farm(BOREAL, dervish);
    let hastes = when_used(&sim, PIOUS_HASTE).len();
    assert!(hastes > 3);
    assert_eq!(when_used(&sim, PIOUS_RENEWAL).len(), hastes);
    assert!(when_used(&sim, DASH).is_empty());
}

#[test]
fn boreal_with_low_health_uses_shroud_and_heart() {
    // From 9,000 points down within a few seconds
    let hurt = three_chests().at(ms(60_000), |world| {
        let me = world.player().unwrap().position;
        world.add_foe(Foe::at(me.x + 50., me.y).damage(8_000));
    });
    let sim = hurt.start();
    let _ = play_on(&bot(BOREAL), &sim);
    assert!(!when_used(&sim, SHROUD_OF_DISTRESS).is_empty());
    assert!(!when_used(&sim, HEART_OF_SHADOW).is_empty());
}

#[test]
fn boreal_ends_well_without_a_chest() {
    let sim = play_farm(
        BOREAL,
        chasms(Profession::Assassin, |map| map).carries(Stuff::lockpicks(1)),
    );
    assert_eq!((map_of(&sim), gold(&sim)), (BOREAL_STATION, 0));
}

#[test]
fn boreal_does_not_begin_without_lockpicks() {
    refuses_without_lockpicks(
        BOREAL,
        chasms(Profession::Assassin, |map| map),
        ICE_CLIFF_CHASMS,
    );
}

pub fn refuses_without_lockpicks(name: &str, scenario: Scenario, area: MapId) {
    let sim = scenario.start();
    let run = play_on(&bot(name), &sim);
    let expected = Error::Refused("there are no lockpicks to open chests".into());
    assert_eq!(run.result, Err(expected));
    assert_eq!(arrivals(&sim, area), 0);
}

#[test]
fn boreal_gives_up_a_point_it_cannot_reach() {
    let sim = three_chests().at(ms(60_000), World::block_player).start();
    let run = play_on(&bot(BOREAL), &sim);
    assert!(run.error().contains("did not get to"), "{}", run.error());
    assert!(now(&sim) < ms(330_000), "{:?}", now(&sim));
    assert_eq!(map_of(&sim), BOREAL_STATION);
}

#[test]
fn boreal_ends_well_when_it_is_interrupted() {
    ends_well_whenever(BOREAL, BOREAL_STATION, three_chests);
}

// Tasca

const GRANITE_CITADEL: MapId = MapId(156);
const TASCAS_DEMISE: MapId = MapId(92);
const DARK_ESCAPE: u32 = 1037;
const TASCA: &str = "runs/tasca";

fn demise(fill: impl FnOnce(Map) -> Map) -> Scenario {
    let area = Area {
        outpost: (GRANITE_CITADEL, at(-12_500., 17_500.)),
        out: at(-9_250., 19_850.),
        area: (TASCAS_DEMISE, at(-9_100., 19_900.)),
        back: at(-10_000., 18_875.),
    };
    let scenario = area.scenario(|map| {
        let foe = |x, y| Foe::at(x, y).damage(2);
        let map = map
            .group(3, foe(2_000., 15_800.))
            .group(3, foe(12_800., 22_500.));
        fill(map)
    });
    let hero = |primary| Character::new().professions(primary, None);
    with_support(scenario, Profession::Mesmer)
        .available(HeroId(16), hero(Profession::Dervish))
        .available(HeroId(3), hero(Profession::Monk))
        .available(HeroId(4), hero(Profession::Necromancer))
        .available(HeroId(14), hero(Profession::Necromancer))
        .knows(upkept(SHADOW_FORM, 21, 30).activation(ms(1_000)))
        .knows(at_once(DEADLY_PARADOX).recharge(ms(10_000)))
        .knows(upkept(DARK_ESCAPE, 11, 20))
}

/// One near the way, one at the northern end, and the bonus chest, which only the way back comes close to.
fn chests_of_tasca() -> Scenario {
    demise(|map| {
        map.chest(at(1_500., 17_500.), CHEST, [Stuff::gold(100)])
            .chest(at(5_000., 30_800.), CHEST, [Stuff::gold(200)])
            .chest(at(5_800., 19_500.), CHEST, [Stuff::gold(400)])
    })
    .carries(Stuff::lockpicks(10))
}

#[test]
fn tasca_opens_the_chests_and_the_one_off_the_way() {
    let sim = play_farm(TASCA, chests_of_tasca());
    assert_eq!((map_of(&sim), gold(&sim)), (GRANITE_CITADEL, 700));
    let (forms, paradoxes) = (
        when_used(&sim, SHADOW_FORM),
        when_used(&sim, DEADLY_PARADOX),
    );
    assert!(!forms.is_empty());
    assert_eq!(forms.len(), paradoxes.len());
    assert!(!when_used(&sim, DARK_ESCAPE).is_empty());
    // Nothing was in the way
    assert!(when_used(&sim, HEART_OF_SHADOW).is_empty());
    // At the beginning, and then once a minute
    let shrouds = when_used(&sim, SHROUD_OF_DISTRESS);
    assert!(shrouds.len() > 1);
    assert!(
        shrouds
            .windows(2)
            .all(|pair| pair[1] - pair[0] > ms(62_000))
    );
    // Four heroes heal, and three cure
    let casts = sim.commands().into_iter();
    let casts: Vec<_> = casts
        .filter_map(|(_, command)| match command {
            Command::UseHeroSkill { hero, .. } => Some(hero.number()),
            _ => None,
        })
        .collect();
    let (healers, curers): (Vec<u8>, Vec<u8>) = casts.into_iter().partition(|hero| *hero < 5);
    assert_eq!(healers[..4], [2, 1, 3, 4]);
    assert_eq!(curers[..4], [5, 6, 7, 5]);
}

#[test]
fn tasca_eats_a_cupcake_only_if_the_user_allows_it() {
    let cupcake = ModelId(22269);
    for (other, expected) in [(false, 0), (true, 1)] {
        let sim = chests_of_tasca()
            .carries(Stuff::new(cupcake).stack(3))
            .start();
        let allowed = Allowed {
            other,
            ..Allowed::default()
        };
        let run = play_allowing(&bot(TASCA), allowed, &sim);
        assert_eq!(run.result, Ok(()));
        let uses = sim.commands().into_iter();
        let uses = uses.filter(|(_, command)| matches!(command, Command::UseItem(_)));
        assert_eq!(uses.count(), expected);
    }
}

#[test]
fn tasca_gets_free_and_goes_on() {
    let blocked = chests_of_tasca().at(ms(75_000), World::block_player);
    let sim = play_farm(TASCA, blocked);
    assert_eq!(gold(&sim), 700);
    assert!(!when_used(&sim, HEART_OF_SHADOW).is_empty());
}

#[test]
fn tasca_ends_well_without_a_chest() {
    let sim = play_farm(TASCA, demise(|map| map).carries(Stuff::lockpicks(1)));
    assert_eq!((map_of(&sim), gold(&sim)), (GRANITE_CITADEL, 0));
}

#[test]
fn tasca_does_not_begin_without_lockpicks() {
    refuses_without_lockpicks(TASCA, demise(|map| map), TASCAS_DEMISE);
}

#[test]
fn tasca_ends_well_when_it_is_interrupted() {
    ends_well_whenever(TASCA, GRANITE_CITADEL, chests_of_tasca);
}
