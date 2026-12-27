//! The farms among the JSON bots, each on a made-up piece of its area. They show that the bot does its steps in order and ends well. They
//! cannot show that the build survives, or that real foes come together as they should: `mcp simulate Mantids` shows that.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;
use std::time::Duration;

use common::*;
use gw_api::travel::Districts;
use gw_core::*;
use gw_json::{Choices, JsonBot};
use gw_sim::*;

const NAHPUI_QUARTER: MapId = MapId(216);
const WAJJUN_BAZAAR: MapId = MapId(239);
const MORGAHN: HeroId = HeroId(11);
const DEATHS_CHARGE: u32 = 952;
const WHIRLING_DEFENSE: u32 = 450;
const FALL_BACK: u32 = 1595;
const INCOMING: u32 = 1596;

fn mantids() -> JsonBot {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bots/farms/mantids.json");
    let file = gw_json::read_file(&file, june()).unwrap();
    JsonBot::new(&file, Choices::new(Districts::Europe, Difficulty::Hard)).unwrap()
}

/// The outpost, the area behind its exit, and three groups of three where the bot looks for them.
fn bazaar() -> Scenario {
    let (out, back) = (at(-21_750.0, 14_500.0), at(9_100.0, -20_500.0));
    let arrives = at(9_100.0, -19_400.0);
    let town = Map::outpost(NAHPUI_QUARTER, at(-22_000.0, 10_000.0));
    let town = town.exit(out, WAJJUN_BAZAAR, arrives);
    let mantid = |x, y| Foe::at(x, y).damage(2).drops(Stuff::gold(10));
    let field = Map::explorable(WAJJUN_BAZAAR, arrives)
        .exit(back, NAHPUI_QUARTER, at(-21_750.0, 13_500.0))
        .group(3, mantid(700.0, -16_700.0))
        .group(3, mantid(-1_350.0, -16_250.0))
        .group(3, mantid(-1_600.0, -14_500.0));
    let of = |first, second| Character::new().professions(first, second);
    let player = of(Profession::Ranger, Some(Profession::Assassin));
    let charge = SimSkill::damage(DEATHS_CHARGE, 1).jumps();
    Scenario::new(town)
        .map(field)
        .player(player.health(3_000).energy(200))
        .available(MORGAHN, of(Profession::Paragon, None))
        .knows(charge.recharge(ms(30_000)))
        .knows(SimSkill::damage(WHIRLING_DEFENSE, 1_000).around(range::EARSHOT))
}

fn is_dead(sim: &Sim) -> usize {
    let died = |entry: &Entry| matches!(entry.what, Happened::Died(_));
    sim.log().iter().filter(|entry| died(entry)).count()
}

#[test]
fn mantids_are_pulled_together_and_killed() {
    let sim = bazaar().start();
    let played = play(&mantids(), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(map_of(&sim), NAHPUI_QUARTER);
    let gold = sim.world(|world| world.gold().carried);
    assert_eq!((is_dead(&sim), gold), (9, 90));

    // The hero uses "Incoming!", and "Fall Back!" 8 s later
    let when = |id| {
        let is_it = |entry: &Entry| matches!(entry.what, Happened::SkillUsed { skill, .. } if skill.0 == id);
        let log = sim.log().into_iter();
        let times: Vec<_> = log.filter(is_it).map(|entry| entry.at).collect();
        assert_eq!(times.len(), 1, "skill {id}");
        times[0]
    };
    let later = when(FALL_BACK) - when(INCOMING);
    assert!(later > ms(7_900) && later < ms(8_500), "{later:?}");
}

/// Dies and presses stop at many moments of the run, once each.
#[test]
fn mantids_ends_well_when_it_is_interrupted() {
    let length = play(&mantids(), &bazaar().start()).took;
    let mut deaths = 0;
    for part in 1..12 {
        let moment = length * part / 12;

        let control = Control::new();
        let button = control.clone();
        let sim = bazaar().at(moment, move |_| button.stop()).start();
        let played = play_with(&mantids(), &sim, control);
        assert_eq!(played.result, Err(Error::Stopped), "stop at {moment:?}");
        assert!(played.took < moment + ms(1_000), "{:?}", played.took);

        let sim = bazaar().at(moment, |world| world.kill_player()).start();
        let played = play(&mantids(), &sim);
        if played.result.is_err() {
            deaths += 1;
            let error = played.error();
            // On the way out it only does not arrive
            let expected = error.contains("the player died") || error.contains("did not get");
            assert!(expected, "{moment:?}: {error}");
            let late = played.took.saturating_sub(moment);
            assert!(late < Duration::from_secs(60), "{late:?} after {moment:?}");
        }
        assert_eq!(map_of(&sim), NAHPUI_QUARTER);
    }
    // At some moments it is in the outpost, or the farm is already done
    assert!(deaths >= 5, "{deaths} deaths ended a run");
}

/// A simulated fight begins where the party has come in: no travelling, no hiring, and no way out of the outpost.
#[test]
fn a_farm_can_begin_on_its_map() {
    let of = |first, second| Character::new().professions(first, second);
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bots/farms/mantids.json");
    let file = gw_json::read_file(&file, june()).unwrap();
    let choices = Choices::new(Districts::Europe, Difficulty::Hard);
    let bot = JsonBot::on_its_map(&file, choices).unwrap();
    let mantid = |x, y| Foe::at(x, y).damage(2).drops(Stuff::gold(10));
    let field = Map::explorable(WAJJUN_BAZAAR, at(9_100.0, -19_400.0))
        .group(3, mantid(700.0, -16_700.0))
        .group(3, mantid(-1_350.0, -16_250.0))
        .group(3, mantid(-1_600.0, -14_500.0));
    let charge = SimSkill::damage(DEATHS_CHARGE, 1).jumps();
    let sim = Scenario::new(field)
        .player(
            of(Profession::Ranger, Some(Profession::Assassin))
                .health(3_000)
                .energy(200)
                .skill(SimSkill::damage(1_031, 1))
                .skill(SimSkill::damage(826, 1))
                .skill(SimSkill::damage(1_032, 1))
                .skill(SimSkill::damage(4, 1))
                .skill(SimSkill::damage(5, 1))
                .skill(charge)
                .skill(SimSkill::damage(WHIRLING_DEFENSE, 1_000).around(range::EARSHOT))
                .skill(SimSkill::damage(8, 1)),
        )
        .hero(MORGAHN, of(Profession::Paragon, None))
        .start();
    let played = play(&bot, &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!((map_of(&sim), is_dead(&sim)), (WAJJUN_BAZAAR, 9));
}
