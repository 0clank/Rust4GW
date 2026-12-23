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
