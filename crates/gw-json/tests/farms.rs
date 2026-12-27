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
use gw_sim::fight::Fighter;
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

/// A bot that is on its map already, with these actions.
fn on_the_map(actions: &str) -> JsonBot {
    let text = format!(
        r#"{{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Tests", "duration": 1, "start": "here",
            "mode": "user", "party": {{"team": "keep"}}, "actions": [{actions}]}}"#
    );
    let file = gw_json::read_text(&text, Path::new("test.json"), june()).unwrap();
    JsonBot::new(&file, Choices::new(Districts::Europe, Difficulty::Hard)).unwrap()
}

/// When the player used this skill, each time.
fn times_of(sim: &Sim, id: u32) -> Vec<Duration> {
    let is_it =
        |entry: &Entry| matches!(entry.what, Happened::SkillUsed { skill, .. } if skill.0 == id);
    let log = sim.log().into_iter();
    log.filter(is_it).map(|entry| entry.at).collect()
}

const HEAL: u32 = 281;

/// The player walks 6,000 far, which takes 21 s, and loses 20 of its 600 health each second.
fn runs_bleeding(heal: &str) -> Vec<Duration> {
    let skill = SimSkill::heal(HEAL, 100).recharge(ms(4_000));
    let player = Character::new().energy(100).skill(skill);
    let player = player
        .fighter(Fighter::new(20).health_pips(-10.0))
        .health(600);
    let field = Map::explorable(WAJJUN_BAZAAR, at(0.0, 0.0));
    let sim = Scenario::new(field).player(player).start();
    let run = format!(r#"{{"do": "run_past", "points": [[6000, 0]], "heal": {heal}}}"#);
    assert_eq!(play(&on_the_map(&run), &sim).result, Ok(()));
    times_of(&sim, HEAL)
}

#[test]
fn a_run_heals_the_player_only_when_it_has_lost_enough() {
    // 300 are left after 15 s. Then it takes 1 s to get 100, which last for 5 s
    let used = runs_bleeding(r#"{"slot": 1, "below": 50}"#);
    assert!(used[0] > ms(14_000) && used[0] < ms(17_500), "{used:?}");
    assert_eq!(used.len(), 2, "{used:?}");
    // At the end it still has 180
    assert_eq!(runs_bleeding(r#"{"slot": 1, "below": 20}"#), []);
}

/// Two foes come from 1,000 away. The third one hits from afar and never comes close.
#[test]
fn a_pause_ends_once_all_foes_are_close_or_the_time_is_over() {
    let took = |foes: &[Foe]| {
        let field = Map::explorable(WAJJUN_BAZAAR, at(0.0, 0.0));
        let field = foes.iter().cloned().fold(field, Map::foe);
        let player = Character::new().health(5_000);
        let sim = Scenario::new(field).player(player).start();
        let pause = r#"{"do": "pause", "seconds": 20, "until_foes_within": "area"}"#;
        let played = play(&on_the_map(pause), &sim);
        assert_eq!(played.result, Ok(()));
        played.took
    };
    let walks = |x, y| Foe::at(x, y).damage(1);
    let both = took(&[walks(900.0, 0.0), walks(-600.0, 0.0)]);
    assert!(both > ms(2_000) && both < ms(5_000), "{both:?}");
    let shoots = walks(0.0, 900.0).reach(1_200.0);
    let never = took(&[walks(900.0, 0.0), shoots]);
    assert!(never >= ms(20_000) && never < ms(21_000), "{never:?}");
    // Nobody is there, so nobody has come
    let alone = took(&[]);
    assert!(alone >= ms(20_000) && alone < ms(21_000), "{alone:?}");
}
