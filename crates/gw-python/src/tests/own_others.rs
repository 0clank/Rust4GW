//! Runs and missions that the original has beside those of its README, each on a made-up piece of its area. As in
//! [`super::farms`], they cannot show that the build survives, or that real foes come together as they should.

use std::time::Duration;

use super::farms::{at_once, bot, is_dead, play_farm, used};
use super::*;

/// Presses stop at these parts of a run that takes `length`.
fn stops_at_once(name: &str, length: Duration, scenario: impl Fn() -> Scenario, parts: &[f64]) {
    for part in parts {
        let moment = length.mul_f64(*part);
        let control = Control::new();
        let button = control.clone();
        let sim = scenario().at(moment, move |_| button.stop()).start();
        let run = play_with(&bot(name), &sim, control);
        assert_eq!(run.result, Err(Error::Stopped), "stop at {moment:?}");
        let late = now(&sim) - moment;
        assert!(late < ms(1_000), "went on for {late:?} after {moment:?}");
    }
}

/// An enchantment or stance on the player.
fn effect(id: u32, cast: u64, lasts: u64, recharge: u64) -> SimSkill {
    let skill = SimSkill::new(id, Effect::Nothing).activation(ms(cast));
    let skill = skill.aftercast(ms(if cast == 0 { 0 } else { 750 }));
    skill.lasts(ms(lasts)).recharge(ms(recharge))
}

// Wajjun Bazaar. The maps and skills are from GWA2_ID_Maps.au3 and GWA2_ID_Skills.au3

const WAJJUN: &str = "runs/wajjun_bazaar";
const THE_MARKETPLACE: MapId = MapId(303);
const WAJJUN_BAZAAR: MapId = MapId(239);
const ESCAPE: u32 = 448;
const LIGHTNING_REFLEXES: u32 = 453;
const GRENTHS_AURA: u32 = 2013;
const CRIPPLING_VICTORY: u32 = 2147;
const REAP_IMPURITIES: u32 = 1486;

/// Two groups beside the quay, `count` foes in all.
fn quay(count: u32, damage: u32) -> Scenario {
    let town = Map::outpost(THE_MARKETPLACE, at(13_400., 16_700.)).exit(
        at(11_350., 15_100.),
        WAJJUN_BAZAAR,
        at(11_300., 15_000.),
    );
    let foe = |x, y| {
        let foe = Foe::at(x, y).health(400).damage(damage).speed(320.);
        foe.drops(Stuff::gold(10))
    };
    let bazaar = Map::explorable(WAJJUN_BAZAAR, at(11_300., 15_000.));
    let bazaar = match count / 2 {
        0 => bazaar,
        half => bazaar
            .group(half, foe(8_600., 13_400.))
            .group(half, foe(6_200., 13_900.)),
    };
    let player = Character::new()
        .professions(Profession::Ranger, Some(Profession::Dervish))
        .health(3_000)
        .damage(40)
        .energy(200);
    let strike = |id| {
        SimSkill::damage(id, 150)
            .adrenaline(100)
            .around(range::NEARBY)
            .range(range::ADJACENT)
    };
    Scenario::new(town)
        .map(bazaar)
        .player(player)
        .knows(effect(ESCAPE, 0, 8_000, 12_000))
        .knows(effect(LIGHTNING_REFLEXES, 0, 9_000, 20_000))
        .knows(at_once(2359).recharge(ms(10_000)))
        .knows(at_once(GRENTHS_AURA).recharge(ms(12_000)))
        .knows(effect(2417, 0, 18_000, 25_000))
        .knows(effect(2423, 0, 30_000, 35_000))
        .knows(strike(CRIPPLING_VICTORY))
        .knows(strike(REAP_IMPURITIES))
}

#[test]
fn foes_of_wajjun_bazaar_are_drawn_along_the_quay_and_killed() {
    let sim = play_farm(WAJJUN, quay(8, 2));
    assert_eq!(map_of(&sim), THE_MARKETPLACE);
    let state = sim.world(|world| (world.gold().carried, world.weapon_set()));
    assert_eq!((is_dead(&sim), state), (8, (80, WeaponSet::new(3))));
    let used = used(&sim);
    // Dwarven Stability, Mental Block, Escape
    assert_eq!(used[..3], [2423, 2417, ESCAPE], "{used:?}");
    assert!(used.contains(&CRIPPLING_VICTORY) && used.contains(&REAP_IMPURITIES));
    let stances: Vec<_> = used
        .iter()
        .filter(|id| [ESCAPE, LIGHTNING_REFLEXES].contains(id))
        .collect();
    assert!(stances.len() >= 4, "{stances:?}");
    assert!(
        stances.windows(2).all(|pair| pair[0] != pair[1]),
        "{stances:?}"
    );
}

#[test]
fn wajjun_bazaar_fails_without_foes() {
    let sim = quay(0, 2).start();
    let run = play_on(&bot(WAJJUN), &sim);
    let error = run.error();
    assert!(error.contains("no foes have followed"), "{error}");
    assert_eq!(map_of(&sim), THE_MARKETPLACE);
}

#[test]
fn wajjun_bazaar_ends_well_when_it_is_interrupted() {
    let length = now(&play_farm(WAJJUN, quay(8, 2)));
    let parts = [0.3, 0.6, 0.8];
    stops_at_once(WAJJUN, length, || quay(8, 2), &parts);
    for part in parts {
        let moment = length.mul_f64(part);
        let sim = quay(8, 2).at(moment, |world| world.kill_player()).start();
        let error = play_on(&bot(WAJJUN), &sim).error();
        assert!(error.contains("the player died"), "{moment:?}: {error}");
        assert!(now(&sim) - moment < ms(30_000));
        assert_eq!(map_of(&sim), THE_MARKETPLACE);
    }
}
fn count_of(sim: &Sim, skill: u32) -> usize {
    used(sim).into_iter().filter(|used| *used == skill).count()
}

fn uses(sim: &Sim, wanted: u32) -> Vec<Duration> {
    let log = sim.log().into_iter();
    log.filter(
        |entry| matches!(&entry.what, Happened::SkillUsed { skill, .. } if skill.0 == wanted),
    )
    .map(|entry| entry.at)
    .collect()
}

fn hero_like(primary: Profession) -> Character {
    Character::new().professions(primary, None)
}

// VSF Perma Tank. The maps, skills, heroes and foes are from GWA2_ID_Maps.au3, GWA2_ID_Skills.au3 and GWA2_ID.au3

const VSF: &str = "missions/vsf_perma_tank";
const UMBRAL_GROTTO: MapId = MapId(639);
const VERDANT_CASCADES: MapId = MapId(566);
const SLAVERS_EXILE: MapId = MapId(577);
const WING: MapId = MapId(620);
const GLYPH_OF_SWIFTNESS: u32 = 2002;
const SHADOW_FORM: u32 = 826;
const DARK_ESCAPE: u32 = 1037;
const DWARVEN_STABILITY: u32 = 2423;
const FROZEN_SOIL: u32 = 471;
const PRIEST: ModelId = ModelId(6549);
const DREAMER: ModelId = ModelId(6545);
const CIDER: ModelId = ModelId(28435);

/// The wing alone has foes: `count` in each of two groups on the way.
fn slavers_exile_from(first: Map, count: u32) -> Scenario {
    let foe = |x, y| Foe::at(x, y).health(600).damage(1).speed(320.);
    let wing = Map::explorable(WING, at(-13_000., -17_500.));
    let wing = match count {
        0 => wing,
        count => wing
            .group(count, foe(-14_000., -8_800.).model(DREAMER))
            .group(count, foe(-16_800., -8_300.).model(PRIEST)),
    };
    let player = Character::new()
        .professions(Profession::Assassin, Some(Profession::Elementalist))
        .health(9_000)
        .energy(900);
    let mut scenario = Scenario::new(first)
        .map(wing)
        .player(player)
        .knows(effect(GLYPH_OF_SWIFTNESS, 1_000, 15_000, 15_000))
        .knows(effect(SHADOW_FORM, 1_000, 24_000, 22_000))
        .knows(effect(1031, 1_000, 60_000, 45_000))
        .knows(effect(DWARVEN_STABILITY, 250, 30_000, 20_000))
        .knows(effect(DARK_ESCAPE, 0, 11_000, 11_000))
        .knows(at_once(2356).recharge(ms(30_000)))
        .knows(at_once(1032).recharge(ms(15_000)));
    for (id, hero) in heroes_of_the_tank() {
        scenario = scenario.available(id, hero);
    }
    scenario
}

/// They reach the wall from where they stand.
fn heroes_of_the_tank() -> impl Iterator<Item = (HeroId, Character)> {
    let heroes = [
        (1, Profession::Mesmer),
        (24, Profession::Mesmer),
        (15, Profession::Mesmer),
        (25, Profession::Ritualist),
        (4, Profession::Necromancer),
        (21, Profession::Necromancer),
        (14, Profession::Necromancer),
    ];
    heroes.into_iter().map(|(id, profession)| {
        let hero = hero_like(profession).damage(60).reach(1_300.);
        (HeroId(id), hero)
    })
}

fn slavers_exile() -> Map {
    Map::explorable(SLAVERS_EXILE, at(-16_000., 8_600.)).exit(
        at(-18_300., 12_527.),
        WING,
        at(-13_000., -17_500.),
    )
}

/// The whole way, with something in the way at `troll`.
fn voltaic_with(count: u32, troll: Option<Position>) -> Scenario {
    let town = Map::outpost(UMBRAL_GROTTO, at(-23_000., 7_600.)).exit(
        at(-22_735., 6_339.),
        VERDANT_CASCADES,
        at(-22_300., 6_300.),
    );
    let verdant = Map::explorable(VERDANT_CASCADES, at(-22_300., 6_300.)).exit(
        at(25_729., -9_360.),
        SLAVERS_EXILE,
        at(-16_000., 8_600.),
    );
    let verdant = match troll {
        Some(at) => verdant.obstacle(at, 60.),
        None => verdant,
    };
    slavers_exile_from(town, count)
        .map(verdant)
        .map(slavers_exile())
}

fn voltaic() -> Scenario {
    voltaic_with(3, None)
}

#[test]
fn the_tank_runs_to_thommis_and_holds_the_foes_for_the_heroes() {
    let sim = play_farm(VSF, voltaic());
    assert_eq!((map_of(&sim), is_dead(&sim)), (UMBRAL_GROTTO, 6));
    assert!(count_of(&sim, FROZEN_SOIL) >= 1);
    let mut used = used(&sim);
    used.retain(|id| *id != FROZEN_SOIL);
    assert_eq!(used[..2], [GLYPH_OF_SWIFTNESS, SHADOW_FORM], "{used:?}");
    // Always the glyph right before Shadow Form
    for (place, _) in used
        .iter()
        .enumerate()
        .filter(|(_, id)| **id == SHADOW_FORM)
    {
        assert_eq!(used[place - 1], GLYPH_OF_SWIFTNESS, "{used:?}");
    }
    // On the way it never ends
    let arrived = |map| {
        let log = sim.log().into_iter();
        log.filter(|entry| entry.what == Happened::Arrived(map))
            .map(|entry| entry.at)
            .next()
            .unwrap()
    };
    let there = arrived(SLAVERS_EXILE);
    let run: Vec<_> = uses(&sim, SHADOW_FORM);
    let run: Vec<_> = run.into_iter().filter(|time| *time < there).collect();
    assert!(run.len() >= 6, "{run:?}");
    assert!(
        run.windows(2).all(|pair| pair[1] - pair[0] < ms(24_000)),
        "{run:?}"
    );

    let flags = sim
        .commands()
        .into_iter()
        .filter_map(|(_, command)| match command {
            Command::FlagHero { hero, at: Some(at) } => Some((hero.number(), at)),
            _ => None,
        });
    let flags: Vec<_> = flags.collect();
    for hero in 1..=7 {
        assert!(flags.contains(&(hero, at(-22_020., 6_138.))));
        assert!(flags.contains(&(hero, at(-13_520., -16_160.))));
    }
}

#[test]
fn the_tank_gets_around_what_stands_in_its_way() {
    let sim = play_farm(VSF, voltaic_with(3, Some(at(13_050., -4_500.))));
    assert_eq!((map_of(&sim), is_dead(&sim)), (UMBRAL_GROTTO, 6));
}

#[test]
fn cupcake_and_cider_are_only_eaten_at_the_bridge_and_if_permitted() {
    let carries = |scenario: Scenario| {
        let food = |model, skill| {
            Stuff::new(model)
                .stack(2)
                .effect(SkillId(skill), ms(600_000))
        };
        scenario
            .carries(food(CUPCAKE, 1945))
            .carries(food(CIDER, 1946))
    };
    for (other, left) in [(true, 1), (false, 2)] {
        let sim = carries(voltaic()).start();
        let allowed = Allowed {
            other,
            ..Allowed::default()
        };
        let run = play_allowing(&bot(VSF), allowed, &sim);
        assert_eq!(run.result, Ok(()));
        let carried = sim.world(|world| (world.carried(CUPCAKE), world.carried(CIDER)));
        assert_eq!(carried, (left, left));
        let log = sim.log();
        let entered = log
            .iter()
            .find(|entry| entry.what == Happened::Arrived(WING));
        let eaten = sim.commands().into_iter();
        let mut eaten = eaten.filter(|(_, command)| matches!(command, Command::UseItem(_)));
        assert!(eaten.all(|(time, _)| time > entered.unwrap().at));
    }
}

#[test]
fn vsf_ends_well_when_it_is_interrupted() {
    let length = now(&play_farm(VSF, voltaic()));
    stops_at_once(VSF, length, voltaic, &[0.2, 0.5, 0.75, 0.95]);

    let sim = voltaic().at(length.mul_f64(0.4), |world| world.kill_player());
    let sim = sim.start();
    let error = play_on(&bot(VSF), &sim).error();
    assert!(error.contains("the player died"), "{error}");
    assert_eq!(map_of(&sim), UMBRAL_GROTTO);

    // Inside of the wing the player is left there
    for part in [0.8, 0.95] {
        let moment = length.mul_f64(part);
        let sim = voltaic().at(moment, |world| world.kill_player()).start();
        let run = play_on(&bot(VSF), &sim);
        let Err(Error::Refused(reason)) = &run.result else {
            panic!("{:?}", run.result);
        };
        assert!(reason.contains("the player died"), "{reason}");
        assert_eq!(map_of(&sim), WING);
    }
}

#[test]
fn vsf_fails_when_nobody_follows_to_the_wall() {
    let sim = voltaic_with(0, None).start();
    let error = play_on(&bot(VSF), &sim).error();
    assert!(error.contains("no foes have followed"), "{error}");
    assert_eq!(map_of(&sim), UMBRAL_GROTTO);
}

#[test]
fn the_variant_thommis_goes_on_in_slavers_exile() {
    let play = |sim: &Sim| play_variant(&bot(VSF), Some("Thommis"), sim, Control::new());
    let mut scenario = slavers_exile_from(slavers_exile(), 3);
    for (id, hero) in heroes_of_the_tank() {
        scenario = scenario.hero(id, hero);
    }
    let sim = scenario.start();
    assert_eq!(play(&sim).result, Ok(()));
    assert_eq!((map_of(&sim), is_dead(&sim)), (WING, 6));
    // Those who revive first
    let called = sim.commands().into_iter();
    let called = called.filter_map(|(_, command)| match command {
        Command::CallTarget(id) => Some(id),
        _ => None,
    });
    let foes = sim.world(|world| world.foes());
    let model = |id| foes.iter().find(|foe| foe.id == id).map(|foe| foe.model);
    let mut models: Vec<_> = called.map(model).collect();
    models.dedup();
    assert_eq!(models, [Some(PRIEST), Some(DREAMER)]);

    let sim = voltaic().start();
    let run = play(&sim);
    assert!(matches!(run.result, Err(Error::Refused(_))), "{run:?}");
    assert_eq!(map_of(&sim), UMBRAL_GROTTO);
}
