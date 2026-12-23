//! The files in the folder `skills`: those that come with the program, and wrong ones.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::*;
use gw_api::travel::Districts;
use gw_core::*;
use gw_data::skills::{by_name, of_profession};
use gw_engine::tactics::{RuleBook, SkillRule};
use gw_json::skill_rules::load;
use gw_json::{Choices, JsonBot, read_file};
use gw_sim::*;

fn shipped() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills")
}

fn id(name: &str) -> SkillId {
    by_name(name).next().unwrap()
}

fn rule<'a>(book: &'a RuleBook, name: &str) -> &'a SkillRule {
    book.rule(id(name), None).unwrap()
}

fn bar(names: &[&str]) -> Skillbar {
    let mut bar = Skillbar::default();
    for (slot, name) in bar.slots.iter_mut().zip(names) {
        slot.skill = Some(id(name));
    }
    bar
}

/// Reads files made up for one test.
fn read(test: &str, files: &[(&str, &str)]) -> (RuleBook, Vec<String>) {
    let folder = std::env::temp_dir().join(format!("rust4gw-{}-{test}", std::process::id()));
    fs::create_dir_all(folder.join("builds")).unwrap();
    for (name, text) in files {
        fs::write(folder.join(name), text).unwrap();
    }
    let read = load(&folder);
    fs::remove_dir_all(&folder).unwrap();
    read
}

const COMMON: &str = r#"{"format": "Rust4GW skills", "version": 1,
    "types": {"attack": {"forbids": {"self": "blind"}}, "lead": {"priority": 44}},
    "skills": {}}"#;

fn assassin(skills: &str) -> String {
    format!(
        r#"{{"format": "Rust4GW skills", "version": 1, "profession": "{}", "skills": {skills}}}"#,
        Profession::Assassin.name()
    )
}

/// Nobody has them on a bar where the engine fights.
fn is_left_out(name: &str) -> bool {
    // PvP versions, and those of characters in the story
    let is_version = ["(PvP)", "(Togo)", "(Gwen)", "(Saul D'Alessio)"]
        .iter()
        .any(|end| name.ends_with(end));
    // Only lent out for one mission, or for the snowball fight at Wintersday
    let lent = [
        "Star Strike",
        "Star Shine",
        "Star Servant",
        "Storm of Swords",
        "Celestial Stance",
        "Celestial Haste",
        "Celestial Storm",
        "Celestial Summoning",
        "Ice Breaker",
        "Icicles",
        "Jack Frost",
        "Holiday Blues",
        "Blinding Snow",
        "Flurry of Ice",
        "Avatar of Dwayna (snow fighting skill)",
        "Avatar of Grenth (snow fighting skill)",
        // Nothing was found about these
        "\"Let's Get 'Em!\"",
        "Soul Ignition",
        "Dragon Empire Rage",
        "Call to the Spirit Realm",
    ];
    is_version || lent.contains(&name)
}

#[test]
fn the_files_that_come_with_the_program_have_no_mistakes() {
    let (book, problems) = load(&shipped());
    assert_eq!(problems, Vec::<String>::new());
    let missing: Vec<_> = Profession::ALL
        .into_iter()
        .flat_map(of_profession)
        .filter(|(id, name)| !book.has_rule(*id) && !is_left_out(name))
        .map(|(_, name)| name)
        .collect();
    assert_eq!(missing, Vec::<&str>::new());
}

#[test]
fn auto_vanquish_plays_an_assassin_by_the_shipped_rules() {
    // GWA2_ID_Maps.au3: ID_MOUNT_QINKAI
    let field = MapId(200);
    let foes = Foe::at(2_500.0, 1_000.0).damage(1).health(400);
    let map = Map::explorable(field, at(1_000.0, 1_000.0))
        .ground(Ground::drawn(&["#".repeat(20).as_str(); 10]))
        .group(2, foes);
    let skill = |name| id(name).0;
    let dagger = |name, gives, needs| {
        SimSkill::damage(skill(name), 20)
            .strike(gives, needs)
            .recharge(ms(2_000))
    };
    let player = Character::new()
        .energy(1_000)
        .skill(dagger("Death Blossom", Strike::Dual, Some(Strike::OffHand)))
        .skill(dagger("Fox Fangs", Strike::OffHand, Some(Strike::Lead)))
        .skill(dagger("Jagged Strike", Strike::Lead, None));
    let sim = Scenario::new(map).player(player).hard_mode().start();

    let file = shipped().join("../bots/auto/auto_vanquish.json");
    let choices = Choices {
        skill_rules: Some(Arc::new(load(&shipped()).0)),
        ..Choices::new(Districts::Europe, Difficulty::Hard)
    };
    let bot = JsonBot::new(&read_file(&file, june()).unwrap(), choices).unwrap();
    assert_eq!(play(&bot, &sim).result, Ok(()));
    let commands = sim.commands().into_iter();
    let slots = commands.filter_map(|(_, command)| match command {
        Command::UseSkill { slot, .. } => Some(slot.number()),
        _ => None,
    });
    assert_eq!(slots.take(6).collect::<Vec<_>>(), [3, 2, 1, 3, 2, 1]);
}

#[test]
fn a_mistake_in_one_rule_leaves_the_others() {
    let skills = r#"{
        "Jagged Strike": {"type": "lead"},
        "Fox Fangs": {"type": "off_hand", "requires": {"combo": "led"}},
        "Fox Teeth": {"type": "off_hand"}
    }"#;
    let files = [("common.json", COMMON), ("a.json", &assassin(skills))];
    let (book, problems) = read("mistake", &files);
    assert!(book.has_rule(id("Jagged Strike")) && !book.has_rule(id("Fox Fangs")));
    let has = |parts: &[&str]| {
        let is_it = |text: &&String| parts.iter().all(|part| text.contains(part));
        problems.iter().filter(is_it).count() == 1
    };
    assert!(has(&["a.json", "Fox Fangs", "led"]), "{problems:?}");
    assert!(has(&["a.json", "Fox Teeth", "no skill"]), "{problems:?}");
    assert_eq!(problems.len(), 2);
}

#[test]
fn a_file_that_cannot_be_read_leaves_the_others() {
    let good = assassin(r#"{"Jagged Strike": {"type": "lead"}}"#);
    let files = [
        ("common.json", COMMON),
        ("a.json", "{\"format\":"),
        ("b.json", &good),
    ];
    let (book, problems) = read("broken", &files);
    assert!(book.has_rule(id("Jagged Strike")));
    assert!(problems.len() == 1 && problems[0].contains("a.json"));
}

#[test]
fn what_holds_for_a_type_is_added_to_each_skill() {
    let skills = r#"{
        "Jagged Strike": {"type": "lead", "forbids": {"self": "weakness"}},
        "Golden Lotus Strike": {"type": "lead", "priority": 9, "forbids": null}
    }"#;
    let files = [("common.json", COMMON), ("a.json", &assassin(skills))];
    let (book, problems) = read("types", &files);
    assert_eq!(problems, Vec::<String>::new());
    let jagged = rule(&book, "Jagged Strike");
    assert_eq!((jagged.priority, jagged.forbids.myself.len()), (44, 2));
    let golden = rule(&book, "Golden Lotus Strike");
    assert_eq!((golden.priority, golden.forbids.is_empty()), (9, true));
}

#[test]
fn a_build_changes_single_fields_for_its_skills_on_the_bar() {
    let skills = r#"{
        "Jagged Strike": {"type": "lead", "requires": {"self": "enchanted"}},
        "Fox Fangs": {"type": "off_hand"}
    }"#;
    let build = r#"{"format": "Rust4GW build", "version": 1, "name": "Mine", "when": ["Fox Fangs"],
        "skills": {"Jagged Strike": {"priority": 7, "requires": null}}}"#;
    let files = [
        ("common.json", COMMON),
        ("a.json", &assassin(skills)),
        ("builds/mine.json", build),
    ];
    let (book, problems) = read("build", &files);
    assert_eq!(problems, Vec::<String>::new());
    assert!(book.build_for(&bar(&["Jagged Strike"])).is_none());
    let mine = book.build_for(&bar(&["Jagged Strike", "Fox Fangs"]));
    let changed = book.rule(id("Jagged Strike"), mine).unwrap();
    assert_eq!((changed.priority, changed.requires.is_empty()), (7, true));
    // What the type says still holds
    assert_eq!(changed.forbids.myself.len(), 1);
    assert_eq!(rule(&book, "Jagged Strike").priority, 44);
}

#[test]
fn without_the_folder_there_are_no_rules_and_it_is_said() {
    let (book, problems) = load(Path::new("no such folder"));
    assert!(book.is_empty() && problems.len() == 1);
}
