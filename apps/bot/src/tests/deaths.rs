//! Why somebody of the party has died, as the window tells it, with recordings written by hand.

use gw_core::SkillId;
use gw_json::template;
use gw_record::FOLDER;

use super::*;
use crate::again::Wish;
use crate::deaths::{Story, stories};
use crate::replay::Replay;

const RAGE: u32 = 1_246;

/// Three of the party: the player is agent 1, Gwen 2 and a mercenary hero 3. The foes 11 and 12 are knights and 13 is a mage, who has a
/// name. They stand far from each other at the beginning.
fn beginning() -> Vec<String> {
    let member = |number: u32, hero: &str, professions: &str| {
        format!(
            r#"{{"member":{number},"agent":{},"hero":{hero},"professions":[{professions}],"attributes":{{"Domination Magic":12,"Fast Casting":9}},"skills":[952,0,0,0,0,0,0,{RAGE}],"skill_names":[]}}"#,
            number + 1
        )
    };
    let party = [
        member(0, "null", r#""mesmer","ritualist""#),
        member(1, r#""Gwen""#, r#""mesmer""#),
        member(2, r#""Mercenary Hero 4""#, r#""mesmer","monk""#),
    ];
    let seen = |agent: u32, side: &str, model: u32, profession: &str| {
        format!(
            r#"{{"t":0,"is":"seen","agent":{agent},"side":"{side}","model":{model},"level":26,"profession":"{profession}","boss":false}}"#
        )
    };
    vec![
        r#"{"t":0,"is":"start","format":"Rust4GW recording","version":1,"clock":1000,"bot":"Tester"}"#.into(),
        r#"{"t":0,"is":"map","id":239,"name":null,"explorable":true}"#.into(),
        seen(1, "me", 1, "mesmer"),
        seen(2, "hero", 2, "mesmer"),
        seen(3, "hero", 3, "mesmer"),
        format!(r#"{{"t":0,"is":"party","hard_mode":true,"members":[{}]}}"#, party.join(",")),
        seen(11, "foe", 3_000, "warrior"),
        seen(12, "foe", 3_000, "warrior"),
        seen(13, "foe", 3_001, "elementalist"),
        r#"{"t":50,"is":"name","agent":13,"name":"Jade Brotherhood Mage"}"#.into(),
        r#"{"t":100,"is":"places","all":[{"a":1,"x":0,"y":0,"hp":100},{"a":2,"x":120,"y":0,"hp":100},{"a":3,"x":0,"y":900,"hp":100},{"a":11,"x":2000,"y":0,"hp":100},{"a":12,"x":2300,"y":0,"hp":100},{"a":13,"x":4000,"y":0,"hp":100}]}"#.into(),
    ]
}

fn hit(t: u64, on: u32, by: u32, points: u32) -> String {
    format!(
        r#"{{"t":{t},"is":"hit","agent":{on},"by":{by},"name":"damage","id":16,"part":-0.2,"points":-{points},"ago":0}}"#
    )
}

fn died(t: u64, agent: u32) -> String {
    format!(r#"{{"t":{t},"is":"died","agent":{agent}}}"#)
}

/// At 1:08 the last hero still has 90%. The mage kills the player and Gwen with one skill, then the knights kill the other hero, and the player dies once more, of nothing.
fn wipe() -> Vec<String> {
    let mut lines = beginning();
    lines.extend([
        hit(60_000, 2, 11, 40),
        format!(
            r#"{{"t":64000,"is":"told","agent":1,"name":"skill_of_hit","id":10,"value":{RAGE},"ago":0}}"#
        ),
        hit(64_000, 1, 13, 1_150),
        hit(64_000, 2, 13, 160),
        died(64_100, 2),
        died(64_900, 1),
        r#"{"t":68000,"is":"places","all":[{"a":3,"x":0,"y":900,"hp":90}]}"#.into(),
        r#"{"t":68500,"is":"places","all":[{"a":3,"x":0,"y":900,"hp":60}]}"#.into(),
        hit(68_500, 3, 11, 200),
        hit(69_000, 3, 12, 210),
        died(70_000, 3),
        r#"{"t":71000,"is":"revived","agent":1}"#.into(),
        died(200_000, 1),
    ]);
    lines
}

/// Opens it, and shows why somebody died.
fn open(lines: &[String]) -> Window {
    let sim = field().start();
    let mut window = Window::open(plays(|_: &Session| Ok(())), &[&sim]);
    let folder = window.home.0.join(FOLDER);
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("wipe.jsonl");
    let end = r#"{"t":210000,"is":"end","error":null}"#;
    fs::write(&path, format!("{}\n{end}\n", lines.join("\n"))).unwrap();
    window.hub.read_recordings();
    window.hear_until(|hub| hub.recordings().len() == 1);
    window.hub.open_recording(&path);
    window.hear_until(|hub| hub.replay().is_some() && hub.deaths().is_some());
    window
}

fn told(story: &Story) -> [&str; 4] {
    let by = story.by.as_deref().unwrap_or_default();
    [&story.who, by, &story.title, &story.about]
}

#[test]
fn each_death_is_told_in_words() {
    let window = open(&wipe());
    let [together, one, nobody_knows] = window.hub.stories() else {
        panic!("{:?}", window.hub.stories());
    };
    assert_eq!(
        told(together),
        [
            "Two at once",
            "Ancestors' Rage",
            "One Ancestors' Rage killed two of you at 1:04",
            "You and Gwen stood within 150 of each other. It hit both, 1,310 damage together.",
        ]
    );
    assert_eq!((together.from, together.to), (64_100, 64_900));
    let strike = together.strike.as_ref().unwrap();
    assert_eq!((strike.on, strike.at.x, strike.reach), (2, 60., 120.));
    // Without a name, a foe is called by its profession
    assert_eq!(
        together.damage,
        [
            ("Jade Brotherhood Mage".to_owned(), 1_310),
            ("Warrior".to_owned(), 40)
        ]
    );
    assert_eq!(
        told(one),
        [
            "Hero 4",
            "Warrior",
            "Hero 4 died at 1:10",
            "From healthy to dead in 2.0 seconds. Worst of all: 2 × Warrior, 2 hits, 410 damage.",
        ]
    );
    assert_eq!(
        one.foes.as_deref(),
        Some("3 foes at once, out of two groups.")
    );
    assert_eq!(
        told(nobody_knows),
        [
            "You",
            "",
            "You died at 3:20",
            "No foe hit anybody shortly before, so nobody knows why.",
        ]
    );
    assert_eq!(nobody_knows.fight, None);
}

#[test]
fn an_older_recording_says_that_it_does_not_know() {
    let mut lines = beginning();
    lines.push(died(5_000, 2));
    let window = open(&lines);
    let [story] = window.hub.stories() else {
        panic!("{:?}", window.hub.stories());
    };
    assert_eq!(story.title, "Gwen died at 0:05");
    assert!(
        story.about.starts_with("This recording does not tell"),
        "{}",
        story.about
    );
}

#[test]
fn whoever_chooses_a_death_sees_that_moment_and_can_play_the_fight() {
    let mut window = open(&wipe());
    let hub = &mut window.hub;
    let now = Instant::now();
    hub.show_story(1);
    let (place, story) = hub.story().unwrap();
    assert_eq!((place, story.who.as_str()), (1, "Hero 4"));
    let playback = hub.playback().unwrap();
    assert_eq!(
        (playback.at(now), playback.is_playing(now)),
        (70_000, false)
    );
    // From shortly before the first hit
    hub.play_story();
    let now = Instant::now();
    let playback = hub.playback().unwrap();
    assert!((56_000..57_000).contains(&playback.at(now)) && playback.is_playing(now));
    // There is no such one
    hub.show_story(9);
    assert_eq!(hub.story().unwrap().0, 1);
}

#[test]
fn the_health_goes_down_until_somebody_is_dead() {
    let window = open(&wipe());
    let replay = window.hub.replay().unwrap().as_ref().unwrap();
    let told = [
        (65_000, 100),
        (68_000, 90),
        (68_500, 60),
        (70_000, 0),
        (71_000, 0),
    ];
    assert_eq!(replay.health(2, 65_000, 71_000), told);
    assert_eq!(replay.health(7, 65_000, 71_000), []);
}

#[test]
fn a_fight_that_cannot_be_played_again_says_why() {
    let mut window = open(&wipe());
    // There is no database in the folder of a test
    window.hub.play_again(Wish::Search);
    assert!(window.hub.trials().unwrap().is_going_on());
    window.hear_until(|hub| !hub.trials().unwrap().is_going_on());
    assert!(window.hub.trials().unwrap().problem.is_some());
    // Without a fight there is nothing to play
    window.hub.show_story(2);
    window.hub.play_again(Wish::Search);
    assert!(window.hub.trials().is_none());
}

/// Undoes what the browser does not have to undo: nothing in it is made smaller.
fn unpacked(link: &str) -> serde_json::Value {
    let code = link
        .strip_prefix("https://build.shape-box.com/#team=")
        .unwrap();
    let letters = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let bits: String = code
        .chars()
        .map(|it| format!("{:06b}", letters.find(it).unwrap()))
        .collect();
    let bytes: Vec<u8> = bits
        .as_bytes()
        .as_chunks::<8>()
        .0
        .iter()
        .map(|it| u8::from_str_radix(std::str::from_utf8(it).unwrap(), 2).unwrap())
        .collect();
    let length = u16::from_le_bytes([bytes[1], bytes[2]]);
    assert_eq!(bytes[0], 1);
    assert_eq!(u16::from_le_bytes([bytes[3], bytes[4]]), !length);
    assert_eq!(bytes.len(), 5 + usize::from(length));
    serde_json::from_slice(&bytes[5..]).unwrap()
}

#[test]
fn the_party_opens_in_the_build_editor() {
    let window = open(&wipe());
    let team = unpacked(&window.hub.team_link(Instant::now()).unwrap());
    assert_eq!(
        (&team[0], &team[3], &team[9]),
        (&2.into(), &239.into(), &0.into())
    );
    let members = team[8].as_array().unwrap();
    // The numbers of the heroes in the game
    let heroes: Vec<_> = members.iter().map(|it| it[0].as_u64()).collect();
    assert_eq!(heroes, [None, Some(24), Some(31)]);
    let build = template::read(members[2][2].as_str().unwrap()).unwrap();
    assert_eq!(
        (build.primary, build.secondary),
        (Profession::Mesmer, Some(Profession::Monk))
    );
    assert_eq!(
        (build.skills[0], build.skills[7]),
        (Some(SkillId(952)), Some(SkillId(RAGE)))
    );
    let ranks: Vec<_> = build.attributes.iter().map(|(_, rank)| *rank).collect();
    assert_eq!(ranks, [9, 12]);
}

#[test]
fn a_recording_without_deaths_has_no_stories() {
    let mut lines = beginning();
    lines.push(hit(60_000, 2, 11, 40));
    let window = open(&lines);
    assert!(window.hub.stories().is_empty() && window.hub.story().is_none());
    let replay: &Replay = window.hub.replay().unwrap().as_ref().unwrap();
    let report = window.hub.deaths().unwrap().as_ref().unwrap();
    assert_eq!(stories(report, replay), []);
}
