//! Farms that the original has beside those of its README, each on a made-up piece of its area. As in [`super::farms`], they
//! cannot show that the build survives, or that real foes come together as they should.

use super::farms::{at_once, bot, is_dead, play_farm, used};
use super::*;

/// Dies and presses stop at these parts of the run, once each. Dying may only be survived in the outpost.
fn ends_well(name: &str, start: MapId, scenario: impl Fn() -> Scenario, parts: &[f64]) {
    let length = now(&play_farm(name, scenario()));
    for part in parts {
        let moment = length.mul_f64(*part);
        let control = Control::new();
        let button = control.clone();
        let sim = scenario().at(moment, move |_| button.stop()).start();
        let run = play_with(&bot(name), &sim, control);
        assert_eq!(run.result, Err(Error::Stopped), "stop at {moment:?}");
        let late = now(&sim) - moment;
        assert!(late < ms(1_000), "went on for {late:?} after {moment:?}");

        let sim = scenario().at(moment, |world| world.kill_player()).start();
        let run = play_on(&bot(name), &sim);
        let error = run.error();
        assert!(error.contains("the player died"), "{moment:?}: {error}");
        let late = now(&sim) - moment;
        assert!(late < ms(30_000), "{late:?} after dying at {moment:?}");
        assert_eq!(map_of(&sim), start);
    }
}

fn hero_like(primary: Profession) -> Character {
    Character::new().professions(primary, None)
}

// Varajar Berserkers. The maps, skills and heroes are from GWA2_ID_Maps.au3, GWA2_ID_Skills.au3 and GWA2_ID.au3

const OLAFSTEAD: MapId = MapId(645);
const VARAJAR_FELLS: MapId = MapId(553);
const I_AM_UNSTOPPABLE: u32 = 2356;
const HUNDRED_BLADES: u32 = 381;
const WHIRLWIND_ATTACK: u32 = 2107;
const MARGRID: HeroId = HeroId(12);
const MORGAHN: HeroId = HeroId(11);

/// Two groups inside of the circle that the bot runs, `count` berserkers in all.
fn berserkers(count: u32) -> Scenario {
    let town = Map::outpost(OLAFSTEAD, at(100., 700.)).exit(
        at(-1_435., 1_217.),
        VARAJAR_FELLS,
        at(-2_252., 831.),
    );
    let berserker = |x, y| {
        let berserker = Foe::at(x, y).health(400).damage(2).speed(320.);
        berserker.drops(Stuff::gold(10))
    };
    let fells = Map::explorable(VARAJAR_FELLS, at(-2_252., 831.));
    let fells = match count / 2 {
        0 => fells,
        half => fells
            .group(half, berserker(-17_000., -6_900.))
            .group(half, berserker(-16_400., -6_800.)),
    };
    let player = Character::new()
        .professions(Profession::Assassin, Some(Profession::Warrior))
        .health(9_000)
        .energy(500);
    let whirlwind = SimSkill::damage(WHIRLWIND_ATTACK, 1_000)
        .adrenaline(130)
        .around(range::NEARBY)
        .range(range::ADJACENT);
    let mut scenario = Scenario::new(town)
        .map(fells)
        .player(player)
        .knows(whirlwind)
        .knows(at_once(I_AM_UNSTOPPABLE).recharge(ms(30_000)));
    let heroes = [
        (MARGRID, Profession::Ranger),
        (MORGAHN, Profession::Paragon),
        (HeroId(6), Profession::Warrior),
        (HeroId(16), Profession::Dervish),
        (HeroId(9), Profession::Dervish),
        (HeroId(23), Profession::Dervish),
        (HeroId(18), Profession::Warrior),
    ];
    for (id, profession) in heroes {
        scenario = scenario.available(id, hero_like(profession));
    }
    scenario
}

#[test]
fn berserkers_are_gathered_and_killed_with_one_strike() {
    let sim = play_farm("varajar_berserkers", berserkers(20));
    assert_eq!(map_of(&sim), OLAFSTEAD);
    let state = sim.world(|world| (world.gold().carried, world.weapon_set()));
    assert_eq!((is_dead(&sim), state), (20, (200, WeaponSet::new(2))));
    let used = used(&sim);
    // Edge of Extinction, Winnowing; "Vocal was Sogolon", Enduring Harmony, Shroud of Distress, "Make Haste!", Anthem of Flame,
    // Bladeturn Refrain; the player once on the way, and all in the order of the original at the end
    let expected = [
        464,
        463,
        1731,
        1574,
        1031,
        1591,
        1557,
        1580,
        I_AM_UNSTOPPABLE,
        810,
        1699,
        2233,
        I_AM_UNSTOPPABLE,
        1041,
        HUNDRED_BLADES,
        WHIRLWIND_ATTACK,
    ];
    assert_eq!(used, expected);
    let commands = sim.commands().into_iter().map(|(_, command)| command);
    let flags: Vec<_> = commands
        .filter_map(|command| match command {
            Command::FlagHero { hero, at: Some(at) } => Some((hero, at)),
            _ => None,
        })
        .collect();
    let flag = |hero, x, y| (HeroIndex::new(hero).unwrap(), at(x, y));
    let shields = [4, 5, 6, 7].map(|hero| flag(hero, -6_998., -2_526.));
    let away = [1, 2, 3].map(|hero| flag(hero, -2_300., 550.));
    assert_eq!(flags, [&shields[..], &away].concat());

    // "Incoming!" and "Fall Back!" of the first three, once all are there: two of them would draw the berserkers apart
    let commands = sim.commands().into_iter().map(|(_, command)| command);
    let switched: Vec<_> = commands
        .filter_map(|command| match command {
            Command::ToggleHeroSkill { hero, slot } => Some((hero.number(), slot.number())),
            _ => None,
        })
        .collect();
    let expected = [(1, 2), (1, 3), (2, 5), (2, 6), (3, 1), (3, 2)];
    assert_eq!(switched[switched.len() - 6..], expected);
}

#[test]
fn varajar_berserkers_fails_with_few_or_none() {
    for (count, why) in [(0, "there are no berserkers"), (10, "only 10 berserkers")] {
        let sim = berserkers(count).start();
        let run = play_on(&bot("varajar_berserkers"), &sim);
        assert!(run.error().contains(why), "{}", run.error());
        assert_eq!(map_of(&sim), OLAFSTEAD);
        // What fell is taken in any case
        assert_eq!(sim.world(|world| world.gold().carried), 10 * count);
    }
}

#[test]
fn varajar_berserkers_gives_up_when_a_caster_dies_on_the_way() {
    for (index, name) in [(0, "Margrid"), (1, "Morgahn")] {
        let dies = move |world: &mut World| {
            let hero = world.heroes()[index].id;
            world.kill(hero);
        };
        let sim = berserkers(20).at(ms(60_000), dies).start();
        let run = play_on(&bot("varajar_berserkers"), &sim);
        let error = run.error();
        assert!(
            error.contains(name) && error.contains("died on the way"),
            "{error}"
        );
        assert!(now(&sim) < ms(90_000), "{:?}", now(&sim));
        assert_eq!(map_of(&sim), OLAFSTEAD);
    }
}

#[test]
fn varajar_berserkers_ends_well_when_it_is_interrupted() {
    let parts = [0.3, 0.55, 0.8, 0.93];
    ends_well("varajar_berserkers", OLAFSTEAD, || berserkers(20), &parts);
}
