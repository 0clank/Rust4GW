//! The puzzle fights of the website: one boss each, and an odd rule for the team. Each of them has to be one that can be beaten, and our own
//! teams show that it can. This plays them after each change of the bot or of the simulation, as the website does.
//!
//! `puzzles.json` has the fights and the teams. `npm run puzzles` in `tools/website` writes it.

#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// Those that everybody on the website plays: `SEEDS` in `tools/website/src/puzzles/puzzles.ts`.
const SAME_FOR_ALL: (u64, u64) = (1, 5);
/// With other luck, for a team that has lost one of those.
const MORE: (u64, u64) = (101, 15);
/// Percent of all runs. With a team that wins so often, small changes of it find one that wins all five.
const ENOUGH: usize = 75;

struct Fight<'a> {
    slug: &'a str,
    boss: &'a str,
    orders: Vec<String>,
}

fn write(folder: &Path, name: &str, what: &Value) -> String {
    let file = folder.join(name);
    std::fs::write(&file, what.to_string()).unwrap();
    file.to_str().unwrap().to_owned()
}

impl<'a> Fight<'a> {
    fn read(fight: &'a Value, folder: &Path) -> Self {
        let slug = fight["slug"].as_str().unwrap();
        let party = write(folder, &format!("{slug}-party.json"), &fight["party"]);
        let mut orders = vec![fight["map"].to_string(), "--party".to_owned(), party];
        if !fight["bot"].is_null() {
            let bot = write(folder, &format!("{slug}-bot.json"), &fight["bot"]);
            orders.extend(["--bot".to_owned(), bot]);
        }
        if fight["mode"] == "normal" {
            orders.push("--normal".to_owned());
        }
        let boss = fight["boss"].as_str().unwrap();
        Self { slug, boss, orders }
    }

    /// How many of the runs are won.
    fn wins(&self, (seed, runs): (u64, u64)) -> usize {
        let told = Command::new(env!("CARGO_BIN_EXE_mcp"))
            .current_dir(home())
            .arg("simulate")
            .args(&self.orders)
            .args(["--json", "--seed", &seed.to_string()])
            .args(["--runs", &runs.to_string()])
            .output()
            .unwrap();
        let errors = String::from_utf8_lossy(&told.stderr);
        assert!(told.status.success(), "{}: {errors}", self.slug);
        let text = String::from_utf8(told.stdout).unwrap();
        let lines = text.lines().filter(|it| it.starts_with('{'));
        let lines = lines.map(|it| serde_json::from_str(it).unwrap());
        let all: Vec<Value> = lines.filter(|it: &Value| it["is"] == "run").collect();
        assert_eq!(all.len() as u64, runs, "{}: {errors}", self.slug);
        all.iter().filter(|it| is_won(it, self.boss)).count()
    }
}

/// Whether the boss died before the whole party was dead once. A mission has to be won before that. The website decides it in the same way:
/// `beatenAfter` in `tools/website/src/puzzles/puzzles.ts`.
fn is_won(run: &Value, boss: &str) -> bool {
    let party_died = run["shrines"][0][0].as_f64().unwrap_or(f64::INFINITY);
    let won = if run["mission"].is_null() {
        let mut foes = run["foes"].as_array().unwrap().iter();
        let kind = |foe: &Value| foe["kind"].as_u64().unwrap() as usize;
        foes.find(|it| run["kinds"][kind(it)]["name"] == boss)
            .and_then(|it| it["died"].as_f64())
    } else {
        run["mission"]["won"].as_f64().map(|it| it * 1_000.0)
    };
    won.is_some_and(|it| it < party_died)
}

fn home() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn every_puzzle_fight_of_the_website_can_be_beaten() {
    let fights: Value = serde_json::from_str(include_str!("puzzles.json")).unwrap();
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let mut lost = Vec::new();
    // One after the other: each of them plays its runs on all processors
    for fight in fights.as_array().unwrap() {
        let fight = Fight::read(fight, folder);
        let mut won = fight.wins(SAME_FOR_ALL);
        if won as u64 == SAME_FOR_ALL.1 {
            continue;
        }
        won += fight.wins(MORE);
        let runs = (SAME_FOR_ALL.1 + MORE.1) as usize;
        if won * 100 < runs * ENOUGH {
            lost.push(format!("{}: our team won {won} of {runs} runs", fight.slug));
        }
    }
    assert!(
        lost.is_empty(),
        "These puzzle fights of the website may not be beatable any more:\n{}\n\
         Look for a better team in tools/website, for example with `npm run puzzles -- --search alone 5`, and commit what it writes.",
        lost.join("\n")
    );
}
