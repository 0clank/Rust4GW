//! The party of a bot: who comes along, with which builds, and what happens if someone is missing.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::*;
use gw_api::travel::Districts;
use gw_core::*;
use gw_json::teams::Teams;
use gw_json::{Choices, JsonBot, read_text};
use gw_sim::*;

const TOWN: MapId = MapId(193);
const GATE: MapId = MapId(389);
const FIELD: MapId = MapId(200);

const KOSS: HeroId = HeroId(6);
const MORGAHN: HeroId = HeroId(11);
const HAYDA: HeroId = HeroId(22);
const NORGU: HeroId = HeroId(1);

/// Of JadeBrotherhood.au3, for a Paragon.
const PARAGON: &str = "OQijEqmMKODbe8O2Efjrx0bWMA";
/// Of `bot-format.md`, for a Warrior.
const WARRIOR: &str = "OQMT844QZqe4ualIXsvgmcHUeAA";

fn bot(fields: &str, actions: &str, teams: Teams) -> JsonBot {
    let text = format!(
        r#"{{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Test", "duration": 20,
        "start": "ASPENWOOD_GATE_LUXON", {fields},
        "fight": {{"loot": false, "chests": false}}, "actions": [{actions}]}}"#
    );
    let choices = Choices {
        teams,
        ..Choices::new(Districts::Europe, Difficulty::Normal)
    };
    let file = read_text(&text, Path::new("test.json"), june()).unwrap();
    JsonBot::new(&file, choices).unwrap()
}

const WAIT: &str = r#"{"do": "wait", "seconds": 1}"#;

/// Skills of a template, so that the simulated game knows them.
fn skills_of(code: &str) -> Vec<u32> {
    let skills = gw_json::template::read(code).unwrap().skills;
    skills.into_iter().flatten().map(|skill| skill.0).collect()
}

/// Someone with skills of no build.
fn character(profession: Profession) -> Character {
    let skills = (0..8).map(|slot| SimSkill::damage(5_000 + slot, 10));
    skills.fold(
        Character::new().professions(profession, None),
        Character::skill,
    )
}

/// Koss, Morgahn and Hayda are unlocked, and Norgu is in the party.
fn scenario(player: Profession) -> Scenario {
    // Somebody has to know the skills of the builds
    let knows = |code: &str| {
        let skills = skills_of(code).into_iter();
        skills.fold(Character::new(), |one, id| {
            one.skill(SimSkill::new(id, Effect::Nothing))
        })
    };
    Scenario::new(Map::outpost(TOWN, at(0.0, 0.0)))
        .map(Map::outpost(GATE, at(0.0, 0.0)).exit(at(500.0, 0.0), FIELD, at(0.0, 0.0)))
        .map(Map::explorable(FIELD, at(0.0, 0.0)))
        .player(character(player))
        .hero(NORGU, character(Profession::Mesmer))
        .available(KOSS, character(Profession::Warrior))
        .available(MORGAHN, character(Profession::Paragon))
        .available(HAYDA, character(Profession::Paragon))
        .available(HeroId(100), knows(PARAGON))
        .available(HeroId(101), knows(WARRIOR))
}

fn heroes(sim: &Sim) -> Vec<HeroId> {
    let party = sim.party().unwrap();
    party.heroes.iter().map(|hero| hero.hero).collect()
}

fn skills(sim: &Sim, of: Member) -> Vec<u32> {
    let skills = sim.build(of).unwrap().skills;
    skills.into_iter().flatten().map(|skill| skill.0).collect()
}

fn hero(number: u8) -> HeroIndex {
    HeroIndex::new(number).unwrap()
}

#[test]
fn the_heroes_of_the_bot_replace_the_party() {
    let fields = format!(
        r#""title": "norn", "player": [
            {{"profession": "any"}},
            {{"profession": "warrior", "build": "{WARRIOR}", "weapon_set": 3}}],
        "party": {{"team": "bot", "required": true, "size": 3, "heroes": [
            {{"hero": "Koss", "with": "monk"}},
            {{"hero": "General Morgahn", "build": "{PARAGON}", "behaviour": "avoid", "disabled_skills": [2]}},
            {{"hero": "Koss", "behaviour": "guard", "with": "warrior"}}]}}"#
    );
    let sim = scenario(Profession::Warrior).start();
    let played = play(&bot(&fields, WAIT, Teams::default()), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(heroes(&sim), [MORGAHN, KOSS]);
    assert_eq!(skills(&sim, Member::Player), skills_of(WARRIOR));
    assert_eq!(skills(&sim, Member::Hero(hero(1))), skills_of(PARAGON));
    let bar = sim.skillbar(Member::Hero(hero(1))).unwrap();
    assert!(bar.slots[1].disabled && !bar.slots[0].disabled);
    sim.world(|world| {
        assert_eq!(world.behaviour(MORGAHN), Some(HeroBehaviour::Avoid));
        assert_eq!(world.behaviour(KOSS), Some(HeroBehaviour::Guard));
        assert_eq!(world.weapon_set(), WeaponSet::new(3));
        // GWA2_ID.au3: ID_NORN_TITLE
        assert_eq!(world.title(), Some(TitleId(41)));
    });
}

#[test]
fn a_wrong_profession_ends_the_run_before_it_begins() {
    let fields = format!(
        r#""player": [{{"profession": "warrior", "build": "{WARRIOR}"}}, {{"profession": "monk"}}],
        "party": {{"team": "none"}}"#
    );
    let sim = scenario(Profession::Mesmer).start();
    let played = play(&bot(&fields, WAIT, Teams::default()), &sim);
    let error = played.error();
    assert!(
        error.contains("mesmer") && error.contains("warrior, monk"),
        "{error}"
    );
    assert_eq!(sim.commands(), []);
}

/// The first of these heroes is not unlocked. The action means the second one.
fn with_missing_hero(required: bool) -> JsonBot {
    let fields = format!(
        r#""party": {{"team": "bot", "required": {required},
            "heroes": [{{"hero": "Dunkoro"}}, {{"hero": "Koss"}}]}}"#
    );
    let order = r#"{"do": "behaviour", "heroes": [1, 2], "behaviour": "avoid"}"#;
    bot(&fields, order, Teams::default())
}

#[test]
fn a_missing_hero_ends_the_run_if_the_bot_needs_it() {
    let sim = scenario(Profession::Warrior).start();
    let error = play(&with_missing_hero(true), &sim).error();
    assert!(error.contains("Dunkoro"), "{error}");
    assert_eq!(sim.world(|world| world.behaviour(KOSS)), None);
}

#[test]
fn without_a_missing_hero_the_others_are_still_the_ones_that_are_meant() {
    let sim = scenario(Profession::Warrior).start();
    let played = play(&with_missing_hero(false), &sim);
    assert_eq!(played.result, Ok(()));
    // The second hero of the bot is the first one of the party
    assert_eq!(heroes(&sim), [KOSS]);
    let behaviour = sim.world(|world| world.behaviour(KOSS));
    assert_eq!(behaviour, Some(HeroBehaviour::Avoid));
    assert_eq!(played.warnings_with("Hero 1 is not there"), 1);
}

/// A team for 4 with Morgahn and Koss, and a build for the player.
fn teams(player_build: &str) -> Teams {
    let text = format!(
        r#"{{"team_4": {{"load_player_build": true, "player_build": "{player_build}",
            "hero_1": "General Morgahn", "load_hero_1_build": true, "hero_1_build": "{PARAGON}",
            "hero_2": "Koss"}}}}"#
    );
    Teams::read(&text).unwrap()
}

#[test]
fn the_team_of_the_user_comes_along() {
    let sim = scenario(Profession::Warrior).start();
    let played = play(&bot(r#""mode": "user""#, WAIT, teams(WARRIOR)), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(heroes(&sim), [MORGAHN, KOSS]);
    assert_eq!(skills(&sim, Member::Player), skills_of(WARRIOR));
    assert_eq!(skills(&sim, Member::Hero(hero(1))), skills_of(PARAGON));

    // A build that does not fit the character says so, and spoils nothing
    let sim = scenario(Profession::Mesmer).start();
    let played = play(&bot(r#""mode": "user""#, WAIT, teams(WARRIOR)), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.warnings_with("needs the profession warrior"), 1);
    assert_eq!(heroes(&sim), [MORGAHN, KOSS]);
}

#[test]
fn a_smaller_party_takes_only_the_first_heroes_and_no_team_leaves_all_as_it_is() {
    let two = r#""party": {"size": 2}"#;
    let sim = scenario(Profession::Warrior).start();
    assert_eq!(play(&bot(two, WAIT, teams("")), &sim).result, Ok(()));
    assert_eq!(heroes(&sim), [MORGAHN]);

    let sim = scenario(Profession::Warrior).start();
    let played = play(&bot(two, WAIT, Teams::default()), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(heroes(&sim), [NORGU]);
    assert_eq!(played.warnings_with("no team of your own"), 1);
}

#[test]
fn a_hero_that_the_game_asks_for_comes_along_in_the_team_of_the_user() {
    let party =
        |needs: &str, size: u8| format!(r#""party": {{"needs": ["{needs}"], "size": {size}}}"#);
    let heroes_with = |needs, size, teams| {
        let sim = scenario(Profession::Warrior).start();
        let played = play(&bot(&party(needs, size), WAIT, teams), &sim);
        (played.result, heroes(&sim))
    };
    // There is room for another one, or it takes the last place
    let all = vec![MORGAHN, KOSS, HAYDA];
    assert_eq!(heroes_with("Hayda", 4, teams("")), (Ok(()), all));
    let two = vec![MORGAHN, HAYDA];
    assert_eq!(heroes_with("Hayda", 3, teams("")), (Ok(()), two));
    // One who would be left out in a smaller party stays instead of those before it
    assert_eq!(heroes_with("Koss", 2, teams("")), (Ok(()), vec![KOSS]));
    // The party stays as it is, and one more joins
    let added = vec![NORGU, HAYDA];
    assert_eq!(heroes_with("Hayda", 3, Teams::default()), (Ok(()), added));

    let sim = scenario(Profession::Warrior).start();
    let error = play(&bot(&party("Dunkoro", 3), WAIT, teams("")), &sim).error();
    assert!(error.contains("Dunkoro"), "{error}");
}

#[test]
fn a_party_of_the_wrong_size_ends_the_run() {
    let sim = scenario(Profession::Warrior).start();
    let three = r#""party": {"team": "keep", "size": 3}"#;
    let error = play(&bot(three, WAIT, Teams::default()), &sim).error();
    assert!(error.contains("has 2 members"), "{error}");

    let sim = scenario(Profession::Warrior).start();
    let alone = r#""party": {"team": "none", "size": 1}"#;
    assert_eq!(
        play(&bot(alone, WAIT, Teams::default()), &sim).result,
        Ok(())
    );
    assert_eq!(heroes(&sim), []);
}

const IN_FIELD: &str = r#"{"do": "exit", "at": [500, 0], "map": "MOUNT_QINKAI"},
    {"do": "behaviour", "here": "MOUNT_QINKAI", "heroes": [2], "behaviour": "guard"}"#;

#[test]
fn a_bot_that_goes_on_in_the_field_needs_its_heroes_there() {
    let party = |heroes: &str| {
        let fields =
            format!(r#""party": {{"team": "bot", "required": true, "heroes": [{heroes}]}}"#);
        bot(&fields, IN_FIELD, Teams::default())
    };
    let in_field = || {
        Scenario::new(Map::explorable(FIELD, at(0.0, 0.0)))
            .map(Map::outpost(GATE, at(0.0, 0.0)).exit(at(500.0, 0.0), FIELD, at(0.0, 0.0)))
            .player(character(Profession::Warrior))
            .hero(KOSS, character(Profession::Warrior))
            .hero(NORGU, character(Profession::Mesmer))
            .available(MORGAHN, character(Profession::Paragon))
    };
    // Both are there, but in the other order. A profession stands for Norgu
    let sim = in_field().start();
    let played = play(
        &party(r#"{"profession": "mesmer"}, {"hero": "Koss"}"#),
        &sim,
    );
    assert_eq!((played.result.clone(), played.numbers()), (Ok(()), vec![2]));
    let behaviour = sim.world(|world| world.behaviour(KOSS));
    assert_eq!(behaviour, Some(HeroBehaviour::Guard));

    // Morgahn is not there, and can only join in an outpost
    let sim = in_field().start();
    let played = play(
        &party(r#"{"hero": "Koss"}, {"hero": "General Morgahn"}"#),
        &sim,
    );
    assert_eq!(
        (played.result.clone(), played.numbers()),
        (Ok(()), vec![1, 2])
    );
    assert_eq!(heroes(&sim), [KOSS, MORGAHN]);
}

#[test]
fn a_hero_uses_a_skill_and_the_player_changes_weapons_in_the_middle() {
    let actions = r#"{"do": "exit", "at": [500, 0], "map": "MOUNT_QINKAI"},
        {"do": "weapon", "set": 2},
        {"do": "hero_skill", "hero": 1, "slot": 1, "target": "player"},
        {"do": "wait", "seconds": 3},
        {"do": "hero_skill", "hero": 7, "slot": 1, "optional": true}"#;
    let healer = Character::new().skill(SimSkill::heal(4_000, 10));
    let sim =
        Scenario::new(Map::outpost(GATE, at(0.0, 0.0)).exit(at(500.0, 0.0), FIELD, at(0.0, 0.0)))
            .map(Map::explorable(FIELD, at(0.0, 0.0)))
            .hero(KOSS, healer)
            .start();
    let played = play(
        &bot(r#""party": {"team": "keep"}"#, actions, Teams::default()),
        &sim,
    );
    assert_eq!(played.result, Ok(()));
    assert_eq!(sim.world(|world| world.weapon_set()), WeaponSet::new(2));
    let used = sim.log().into_iter().filter(
        |entry| matches!(entry.what, Happened::SkillUsed { skill, .. } if skill == SkillId(4_000)),
    );
    assert_eq!(used.count(), 1);
    assert_eq!(played.warnings_with("hero 7 is not there"), 1);
}

fn with_followers(party: &str, sim: &Sim) -> Result<()> {
    let text = format!(
        r#"{{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Test", "duration": 20,
        "start": "ASPENWOOD_GATE_LUXON", "mode": "user", "party": {party}, "actions": [{WAIT}]}}"#
    );
    let choices = Choices {
        followers: vec!["Second One".into()],
        teams: teams(WARRIOR),
        ..Choices::new(Districts::Europe, Difficulty::Normal)
    };
    let file = read_text(&text, Path::new("test.json"), june()).unwrap();
    play(&JsonBot::new(&file, choices).unwrap(), sim).result
}

#[test]
fn followers_come_along_instead_of_the_heroes_of_the_bot_or_the_user() {
    let koss = r#"{"team": "bot", "heroes": [{"hero": "Koss"}]}"#;
    for party in [koss, r#"{"team": "user"}"#] {
        let sim = scenario(Profession::Warrior).friend("Second One").start();
        assert_eq!(with_followers(party, &sim), Ok(()));
        assert_eq!(sim.party().unwrap().players, 2);
        // There is room for Norgu, so it stays
        assert_eq!(heroes(&sim), [NORGU]);
        assert!(count(&sim, |sent| matches!(sent, Command::Invite(_))) > 0);
        let has_own_build = skills(&sim, Member::Player) == skills_of(WARRIOR);
        assert_eq!(has_own_build, party != koss);
    }
}

#[test]
fn a_bot_that_needs_its_heroes_does_not_begin_with_followers() {
    let party = r#"{"team": "bot", "required": true, "heroes": [{"hero": "Koss"}]}"#;
    let sim = scenario(Profession::Warrior).friend("Second One").start();
    let refused = with_followers(party, &sim).unwrap_err();
    assert!(matches!(refused, Error::Refused(_)), "{refused}");
    assert_eq!(count(&sim, |sent| matches!(sent, Command::Invite(_))), 0);
}

#[test]
fn stop_ends_it_while_the_party_gathers() {
    let sim = scenario(Profession::Warrior).start();
    let control = Control::new();
    let button = control.clone();
    // Travelling takes about 8 s
    let is_add = |command: &Command| matches!(command, Command::AddHero(_));
    sim.world(|world| {
        world.lose_next_of(u32::MAX, is_add);
        world.after(ms(10_500), move |_| button.stop());
    });
    let played = play_with(&with_missing_hero(true), &sim, control);
    assert_eq!(played.result, Err(Error::Stopped));
    assert!(count(&sim, is_add) > 0);
    assert!(played.took <= ms(10_600), "{:?}", played.took);
}
