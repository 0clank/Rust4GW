//! The user's own team in place of that of the bot, if the user wants it and the bot can do without.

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

const GATE: MapId = MapId(389);
const NORGU: HeroId = HeroId(1);
const KOSS: HeroId = HeroId(6);
const MORGAHN: HeroId = HeroId(11);

/// Who is in the party after a run of a bot with this `party`. Norgu was there before, and the user's team is Morgahn.
fn party_after(party: &str, own_team: bool) -> Vec<HeroId> {
    let text = format!(
        r#"{{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Test", "duration": 20,
        "start": "ASPENWOOD_GATE_LUXON", "mode": "normal", "party": {party},
        "actions": [{{"do": "wait", "seconds": 1}}]}}"#
    );
    let mut teams = Teams::default();
    teams.team_mut(4).unwrap().heroes_mut()[0].name = "General Morgahn".into();
    let choices = Choices {
        teams,
        own_team,
        ..Choices::new(Districts::Europe, Difficulty::Normal)
    };
    let of = |profession| Character::new().professions(profession, None);
    let sim = Scenario::new(Map::outpost(GATE, at(0.0, 0.0)))
        .player(of(Profession::Mesmer))
        .hero(NORGU, of(Profession::Mesmer))
        .available(KOSS, of(Profession::Warrior))
        .available(MORGAHN, of(Profession::Paragon))
        .start();
    let file = read_text(&text, Path::new("test.json"), june()).unwrap();
    let played = play(&JsonBot::new(&file, choices).unwrap(), &sim);
    assert_eq!(played.result, Ok(()));
    let party = sim.party().unwrap();
    party.heroes.iter().map(|hero| hero.hero).collect()
}

#[test]
fn the_team_of_the_user_plays_only_where_the_bot_can_do_without_its_own() {
    let own = r#"{"team": "bot", "heroes": [{"hero": "Koss"}]}"#;
    let needed = r#"{"team": "bot", "required": true, "heroes": [{"hero": "Koss"}]}"#;
    let cases: [(&str, &[HeroId], &[HeroId]); 4] = [
        (own, &[KOSS], &[MORGAHN]),
        (r#"{"team": "keep"}"#, &[NORGU], &[MORGAHN]),
        (needed, &[KOSS], &[KOSS]),
        (r#"{"team": "none"}"#, &[], &[]),
    ];
    for (party, off, on) in cases {
        assert_eq!(party_after(party, false), off, "{party}");
        assert_eq!(party_after(party, true), on, "{party}");
    }
}
