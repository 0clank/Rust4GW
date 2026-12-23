//! Farms that the original has beside those of its README, each on a made-up piece of its area. As in [`super::farms`], they
//! cannot show that the build survives, or that real foes come together as they should.

use super::farms::{at_once, bot, is_dead, play_farm, used};
use super::*;

/// Dies and presses stop at these parts of the run, once each. Dying may only be survived in the outpost.
pub fn ends_well(name: &str, start: MapId, scenario: impl Fn() -> Scenario, parts: &[f64]) {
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
/// When a skill was used.
fn uses(sim: &Sim, id: u32) -> Vec<std::time::Duration> {
    let used = sim.log().into_iter().filter_map(|entry| match entry.what {
        Happened::SkillUsed { skill, .. } if skill.0 == id => Some(entry.at),
        _ => None,
    });
    used.collect()
}

// Warden

const ALTRUMM_RUINS: MapId = MapId(272);
const ARBORSTONE_EXPLORABLE: MapId = MapId(244);
const PROTECTIVE_SPIRIT: u32 = 245;
const SHIELD_OF_ABSORPTION: u32 = 1399;
const SHIELDING_HANDS: u32 = 299;
const BALTHAZARS_SPIRIT: u32 = 242;

fn warden(x: f32, y: f32) -> Foe {
    let warden = Foe::at(x, y).health(900).damage(2).speed(320.);
    warden.drops(Stuff::gold(10))
}

/// Two groups near the point where the bot waits for them, and a third one further on. How long skills last is made up, but
/// close to what the script expects.
fn wardens_with(count: u32) -> Scenario {
    let arrive = at(9_600., -19_700.);
    let town = Map::outpost(ALTRUMM_RUINS, at(5_000., 6_500.)).exit(
        at(5_994., 7_232.),
        ARBORSTONE_EXPLORABLE,
        arrive,
    );
    let arborstone = Map::explorable(ARBORSTONE_EXPLORABLE, arrive);
    let arborstone = match count {
        0 => arborstone,
        count => arborstone
            .group(count, warden(11_600., -16_100.))
            .group(count, warden(11_700., -16_900.))
            .group(count, warden(13_300., -14_500.)),
    };
    let player = Character::new()
        .professions(Profession::Warrior, Some(Profession::Monk))
        .health(9_000)
        .energy(900);
    let whirlwind = SimSkill::damage(WHIRLWIND_ATTACK, 300)
        .adrenaline(130)
        .around(range::NEARBY)
        .range(range::ADJACENT);
    let enchantment = |id, cast, lasts, recharge| {
        let skill = SimSkill::new(id, Effect::Nothing).activation(ms(cast));
        skill.lasts(ms(lasts)).recharge(ms(recharge))
    };
    Scenario::new(town)
        .map(arborstone)
        .player(player)
        .available(MORGAHN, hero_like(Profession::Paragon))
        .knows(whirlwind)
        .knows(at_once(I_AM_UNSTOPPABLE).recharge(ms(30_000)))
        .knows(at_once(HUNDRED_BLADES).recharge(ms(8_000)))
        .knows(enchantment(PROTECTIVE_SPIRIT, 250, 23_000, 5_000))
        .knows(enchantment(SHIELD_OF_ABSORPTION, 1_000, 7_200, 5_000))
        .knows(enchantment(SHIELDING_HANDS, 250, 9_600, 5_000))
        .knows(enchantment(BALTHAZARS_SPIRIT, 2_000, 900_000, 0))
}

fn wardens() -> Scenario {
    wardens_with(4)
}

#[test]
fn wardens_are_gathered_and_killed_under_enchantments() {
    let sim = play_farm("warden", wardens());
    assert_eq!(map_of(&sim), ALTRUMM_RUINS);
    let gold = sim.world(|world| world.gold().carried);
    assert_eq!((is_dead(&sim), gold), (12, 120));
    let used = used(&sim);
    // Enduring Harmony first. "Incoming!" is told in time, but heroes do nothing at once here
    let first = [
        1574,
        BALTHAZARS_SPIRIT,
        PROTECTIVE_SPIRIT,
        SHIELD_OF_ABSORPTION,
    ];
    assert_eq!(used[..4], first);
    let commands = sim.commands().into_iter().map(|(_, command)| command);
    let shouts: Vec<_> = commands
        .filter_map(|command| match command {
            Command::UseHeroSkill { slot, .. } => Some(slot.number()),
            _ => None,
        })
        .collect();
    assert_eq!(shouts, [4, 2]);
    // The two shields in turns, one always before the other ends
    let shields: Vec<_> = used
        .iter()
        .filter(|id| [SHIELD_OF_ABSORPTION, SHIELDING_HANDS].contains(id))
        .collect();
    assert!(shields.len() >= 5, "{used:?}");
    assert!(
        shields.windows(2).all(|pair| pair[0] != pair[1]),
        "{shields:?}"
    );
    let mut times = [
        uses(&sim, SHIELD_OF_ABSORPTION),
        uses(&sim, SHIELDING_HANDS),
    ]
    .concat();
    times.sort();
    for (pair, lasts) in times.windows(2).zip([7_200, 9_600].into_iter().cycle()) {
        assert!(pair[1] - pair[0] < ms(lasts), "{times:?}");
    }
    for pair in uses(&sim, PROTECTIVE_SPIRIT).windows(2) {
        let pause = pair[1] - pair[0];
        assert!(pause > ms(21_000) && pause < ms(23_000), "{pause:?}");
    }
}

#[test]
fn warden_goes_on_as_soon_as_the_third_group_is_there() {
    let sim = play_farm("warden", wardens());
    let early = |world: &mut World| {
        for number in 0..3 {
            world.add_foe(warden(11_900., -16_500. + 40. * number as f32));
        }
    };
    let arrives = sim.log().into_iter();
    let arrives = arrives.filter(|entry| matches!(&entry.what, Happened::SkillUsed { skill, .. } if skill.0 == SHIELD_OF_ABSORPTION));
    let began = arrives.map(|entry| entry.at).next().unwrap();
    let sim = wardens().at(began + ms(5_000), early).start();
    let run = play_on(&bot("warden"), &sim);
    assert_eq!(run.result, Ok(()));
    let infos = run.messages(Level::Info);
    assert!(
        !infos.contains(&"The third group did not come"),
        "{infos:?}"
    );
    assert_eq!(is_dead(&sim), 15);
}

#[test]
fn warden_uses_protective_spirit_again_when_the_command_was_lost() {
    // The second time, as the first one is used without anything else going on
    let sim = wardens().start();
    let count = AtomicUsize::new(0);
    sim.world(|world| {
        let slot = SkillSlot::new(1).unwrap();
        world.lose_next_of(1, move |command| {
            matches!(command, Command::UseSkill { slot: used, .. } if *used == slot)
                && count.fetch_add(1, Ordering::Relaxed) == 1
        });
    });
    assert_eq!(play_on(&bot("warden"), &sim).result, Ok(()));
    let times = uses(&sim, PROTECTIVE_SPIRIT);
    // It is used 1 s before the last one ends, and tried again a second later
    assert!(times[1] - times[0] < ms(24_500), "{times:?}");
}

#[test]
fn warden_fails_without_wardens_and_without_its_first_enchantment() {
    let sim = wardens_with(0).start();
    let run = play_on(&bot("warden"), &sim);
    let error = run.error();
    assert!(error.contains("no warden came close"), "{error}");
    assert_eq!(map_of(&sim), ALTRUMM_RUINS);

    let sim = wardens().start();
    sim.world(|world| {
        world.lose_next_of(u32::MAX, |command| {
            matches!(command, Command::UseSkill { .. })
        });
    });
    let run = play_on(&bot("warden"), &sim);
    let error = run.error();
    assert!(error.contains("Balthazar's Spirit did not work"), "{error}");
    assert_eq!(map_of(&sim), ALTRUMM_RUINS);
}

#[test]
fn warden_ends_well_when_it_is_interrupted() {
    ends_well("warden", ALTRUMM_RUINS, wardens, &[0.3, 0.5, 0.7, 0.85]);
}

// Focus of Hanaku

const SEAFARERS_REST: MapId = MapId(289);
const RHEAS_CRATER: MapId = MapId(202);
const SHADOW_FORM: u32 = 826;
const DEADLY_PARADOX: u32 = 572;
const CRIPPLING_VICTORY: u32 = 2147;
const REAP_IMPURITIES: u32 = 1486;
const DEATHS_CHARGE: u32 = 952;
/// Any item will do. The type is that of a focus.
const FOCUS: ModelId = ModelId(1);

/// Hanaku with four guards. How long skills last is made up.
fn hanaku_with(health: u32, guard: u32) -> Scenario {
    let arrive = at(-10_400., -18_150.);
    let town = Map::outpost(SEAFARERS_REST, at(-10_900., -18_600.)).exit(
        at(-11_194., -18_352.),
        RHEAS_CRATER,
        arrive,
    );
    let foe = |x, y, model| Foe::at(x, y).model(ModelId(model)).damage(2);
    let crater = Map::explorable(RHEAS_CRATER, arrive);
    let crater = match health {
        0 => crater,
        health => crater
            .foe(
                foe(-6_201., -21_074., 4029)
                    .boss()
                    .health(health)
                    .drops(Stuff::new(FOCUS).kind(12).rarity(2627)),
            )
            .group(4, foe(-6_300., -20_900., guard).health(9_000)),
    };
    let player = Character::new()
        .professions(Profession::Assassin, Some(Profession::Dervish))
        .health(9_000)
        .energy(500)
        .damage(20);
    let attack = |id, adrenaline| {
        let attack = SimSkill::damage(id, 100).adrenaline(adrenaline);
        attack.around(range::NEARBY).range(range::ADJACENT)
    };
    let upkept = |id, lasts, recharge| at_once(id).lasts(ms(lasts)).recharge(ms(recharge));
    let mut scenario = Scenario::new(town)
        .map(crater)
        .player(player)
        .knows(attack(CRIPPLING_VICTORY, 150))
        .knows(attack(REAP_IMPURITIES, 120))
        .knows(
            SimSkill::new(SHADOW_FORM, Effect::Nothing)
                .lasts(ms(21_000))
                .recharge(ms(20_000)),
        )
        .knows(at_once(DEADLY_PARADOX).recharge(ms(10_000)))
        .knows(upkept(1031, 60_000, 45_000))
        .knows(upkept(2013, 10_000, 8_000))
        .knows(upkept(2101, 15_000, 20_000))
        .knows(
            SimSkill::damage(DEATHS_CHARGE, 1)
                .jumps()
                .recharge(ms(30_000)),
        );
    let heroes = [
        (MORGAHN, Profession::Paragon),
        (HeroId(4), Profession::Necromancer),
        (HeroId(14), Profession::Necromancer),
        (HeroId(21), Profession::Necromancer),
        (HeroId(1), Profession::Mesmer),
        (HeroId(15), Profession::Mesmer),
        (HeroId(24), Profession::Mesmer),
    ];
    for (id, profession) in heroes {
        scenario = scenario.available(id, hero_like(profession));
    }
    scenario
}

fn hanaku() -> Scenario {
    hanaku_with(2_500, 1)
}

#[test]
fn hanaku_is_killed_under_shadow_form_and_his_focus_taken() {
    let sim = play_farm("focus_hanaku", hanaku());
    assert_eq!(map_of(&sim), SEAFARERS_REST);
    let state = sim.world(|world| (world.carried(FOCUS), world.weapon_set()));
    // The scythe
    assert_eq!((is_dead(&sim), state), (1, (1, WeaponSet::new(4))));

    // Without a gap from the first time on, and Deadly Paradox each time
    let forms = uses(&sim, SHADOW_FORM);
    assert!(forms.len() >= 3, "{forms:?}");
    for pair in forms.windows(2) {
        let pause = pair[1] - pair[0];
        assert!(pause < ms(23_500), "{forms:?}");
    }
    assert_eq!(uses(&sim, DEADLY_PARADOX).len(), forms.len());
    assert_eq!(uses(&sim, DEATHS_CHARGE).len(), 1);

    let attacks: Vec<_> = used(&sim)
        .into_iter()
        .filter(|id| [CRIPPLING_VICTORY, REAP_IMPURITIES].contains(id))
        .collect();
    assert!(attacks.len() >= 3, "{attacks:?}");
    assert_eq!(attacks[..2], [CRIPPLING_VICTORY, REAP_IMPURITIES]);
}

#[test]
fn hanaku_is_left_alone_when_a_ranger_guards_him_or_he_is_not_there() {
    for (health, guard, why) in [
        (2_500, 3912, "a ranger stands beside Hanaku"),
        (0, 1, "Hanaku is not there"),
    ] {
        let sim = hanaku_with(health, guard).start();
        let run = play_on(&bot("focus_hanaku"), &sim);
        assert!(run.error().contains(why), "{}", run.error());
        assert!(uses(&sim, DEATHS_CHARGE).is_empty());
        assert_eq!(map_of(&sim), SEAFARERS_REST);
    }
}

#[test]
fn focus_hanaku_gives_up_if_he_does_not_die() {
    let sim = hanaku_with(10_000_000, 1).start();
    let run = play_on(&bot("focus_hanaku"), &sim);
    let error = run.error();
    assert!(error.contains("Hanaku still lives"), "{error}");
    assert!(now(&sim) < ms(8 * 60_000), "{:?}", now(&sim));
    assert_eq!(map_of(&sim), SEAFARERS_REST);
}

#[test]
fn focus_hanaku_ends_well_when_it_is_interrupted() {
    let parts = [0.35, 0.5, 0.65, 0.85];
    ends_well("focus_hanaku", SEAFARERS_REST, hanaku, &parts);
}
