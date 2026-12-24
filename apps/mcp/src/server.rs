//! The MCP server: what an AI can ask for. It works with files only and never touches the game.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use gw_core::Error;
use gw_data::{FOES, ITEMS, heroes, maps, quests};
use gw_record::world::{self, Question};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::transport::stdio;
use rmcp::{ServiceExt, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::bots::Bots;
use crate::builds::{Skills, Wanted};
use crate::runs::Runs;

/// Longest answer, in letters: about 3000 tokens.
const LONGEST: usize = 12_000;

const BOT_FORMAT: &str = include_str!("../../../docs/bot-format.md");
const PYTHON: &str = include_str!("../../../docs/python.md");
const PYTHON_TYPES: &str = include_str!("../../../crates/gw-python/gw.pyi");

type Answer = Result<String, String>;

pub struct Server {
    home: PathBuf,
    bots: Bots,
    runs: Runs,
}

#[derive(Deserialize, JsonSchema)]
struct FindSkills {
    /// Part of the name, or an ID.
    name: Option<String>,
    /// Such as "assassin".
    profession: Option<String>,
    /// Such as "Shadow Arts".
    attribute: Option<String>,
    elite: Option<bool>,
    /// Where to go on in a long answer.
    offset: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
struct ReadBuild {
    /// A skill template code.
    code: String,
}

#[derive(Deserialize, JsonSchema)]
struct WriteBuild {
    primary: String,
    secondary: Option<String>,
    /// Ranks by the name of the attribute, without runes: 12 at most.
    attributes: BTreeMap<String, u32>,
    /// Names or IDs of up to 8 skills, in the order of the bar. An empty text leaves a slot empty.
    skills: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Map,
    Hero,
    Item,
    Quest,
    Foe,
}

#[derive(Deserialize, JsonSchema)]
struct FindNames {
    kind: Kind,
    /// Part of the name, in any case.
    name: String,
}

#[derive(Deserialize, JsonSchema)]
struct ListBots {
    /// Only lines with this text.
    contains: Option<String>,
    offset: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
struct ReadBot {
    /// As list_bots shows it, such as "farms/mantids.json". Its script is "farms/mantids.py".
    path: String,
    offset: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
struct CheckBot {
    /// The whole JSON text.
    bot: String,
}

#[derive(Deserialize, JsonSchema)]
struct SaveBot {
    /// Name of the file without its ending: letters, digits, _ and -.
    name: String,
    /// The whole JSON text.
    bot: String,
    /// The whole Python text, if the bot has a script. The bot has to name it NAME.py.
    script: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Guide {
    /// All fields and actions of JSON bots.
    BotFormat,
    /// How Python bots work, with their functions.
    Python,
    /// All functions for Python bots with their arguments.
    PythonTypes,
}

#[derive(Deserialize, JsonSchema)]
struct ReadGuide {
    guide: Guide,
    offset: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
struct RunOverview {
    /// As list_runs shows it.
    run: String,
}

#[derive(Deserialize, JsonSchema)]
struct RunDetail {
    /// As list_runs shows it.
    run: String,
    /// Seconds since the recording began.
    from: f64,
    /// Seconds since the recording began. Keep it short: 10 to 30 seconds.
    to: f64,
    /// Seconds between two looks at where everybody is and their health. 2 if left out.
    every: Option<f64>,
    /// Only those with one of these texts in their name, such as "player" or "Koss".
    only: Option<Vec<String>>,
}

#[derive(Deserialize, JsonSchema)]
struct CompareRuns {
    /// 2 to 20 recordings, as list_runs shows them.
    runs: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
struct WorldFacts {
    /// Part of the name of a map, or its ID. Shows its groups of foes with their places and patrols, and each kind in one line.
    map: Option<String>,
    /// Part of the name of a foe, or its model. Shows all its numbers and skills. With map, only those from there.
    foe: Option<String>,
    /// Part of the name of an NPC, of what it does, of something it sells or of one of its quests, or its model. Shows where it is, its dialogs with their numbers, what it sells for which price, and what the wiki says about it, also for those that nobody has recorded. With map, only those from there.
    npc: Option<String>,
    /// Part of the name of armor, a weapon, a mod, a rune, an insignia or a profession. Shows what it gives, and nothing else.
    gear: Option<String>,
    /// Part of the name of a skill, or its ID. Shows its costs, what it does and what it is strong against, and nothing else.
    skill: Option<String>,
    /// A kind of damage, a creature or a state, such as fire, undead or burning. Shows the skills that are strong against it, and nothing else.
    against: Option<String>,
    /// true for hard mode only, false for normal mode only.
    hard: Option<bool>,
    offset: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
struct WorldSql {
    /// One or more statements in the SQL of SQLite, or ".schema" for all tables with their notes, or ".schema foe" for one.
    sql: String,
    /// true if it may change something. Only when the user asked for that. All of it is done, or nothing.
    change: Option<bool>,
    offset: Option<usize>,
}

#[tool_router]
impl Server {
    pub fn new(home: &Path) -> Self {
        Self {
            home: home.to_owned(),
            bots: Bots::new(home),
            runs: Runs::new(home),
        }
    }

    #[tool(
        description = "Find skills with their costs, times and values. Pairs such as 5..21 are the values at the attribute \
        ranks 0 and 15; areas and distances are in units of the game (nearby is 240, earshot 1000). Give at least one filter."
    )]
    fn find_skills(&self, Parameters(it): Parameters<FindSkills>) -> Answer {
        let wanted = Wanted {
            name: it.name,
            profession: it.profession,
            attribute: it.attribute,
            elite: it.elite,
        };
        // Read again each time: the user can save the skills while the server runs
        part(&Skills::load(&self.home).find(&wanted), it.offset)
    }

    #[tool(description = "Show what is in a skill template code")]
    fn read_build(&self, Parameters(it): Parameters<ReadBuild>) -> Answer {
        Skills::load(&self.home).read_build(&it.code)
    }

    #[tool(
        description = "Make a skill template code for the game. Says what is wrong if the game would not take the build"
    )]
    fn write_build(&self, Parameters(it): Parameters<WriteBuild>) -> Answer {
        let second = it
            .secondary
            .as_deref()
            .filter(|name| !name.trim().is_empty());
        Skills::load(&self.home).write_build(&it.primary, second, &it.attributes, &it.skills)
    }

    #[tool(description = "Find the names that bots use for maps, heroes, items, quests and foes")]
    fn find_names(&self, Parameters(it): Parameters<FindNames>) -> Answer {
        let wanted = it
            .name
            .trim()
            .to_uppercase()
            .replace([' ', '-'], "_")
            .replace('\'', "");
        let fits = |name: &&str| name.contains(&wanted);
        let mut names: Vec<_> = match it.kind {
            Kind::Map => maps::all_names().filter(fits).collect(),
            Kind::Hero => heroes::HEROES
                .iter()
                .map(|it| it.name)
                .filter(fits)
                .collect(),
            Kind::Item => ITEMS.iter().map(|(name, _)| name).filter(fits).collect(),
            Kind::Quest => quests::QUESTS
                .iter()
                .map(|(name, _)| name)
                .filter(fits)
                .collect(),
            Kind::Foe => FOES.iter().map(|(name, _)| name).filter(fits).collect(),
        };
        names.sort_unstable();
        names.dedup();
        match names.is_empty() {
            true => Ok("No name fits.".into()),
            false => part(&names.join("\n"), None),
        }
    }

    #[tool(description = "List all bots with their file, name and category")]
    fn list_bots(&self, Parameters(it): Parameters<ListBots>) -> Answer {
        let list = self.bots.list()?;
        let wanted = it.contains.unwrap_or_default().to_lowercase();
        let lines = list
            .lines()
            .filter(|line| line.to_lowercase().contains(&wanted));
        part(&lines.collect::<Vec<_>>().join("\n"), it.offset)
    }

    #[tool(description = "Read the JSON of a bot or its Python script")]
    fn read_bot(&self, Parameters(it): Parameters<ReadBot>) -> Answer {
        part(&self.bots.read(&it.path)?, it.offset)
    }

    #[tool(description = "Look for mistakes in the JSON of a bot without saving it")]
    fn check_bot(&self, Parameters(it): Parameters<CheckBot>) -> Answer {
        self.bots.check(&it.bot)
    }

    #[tool(
        description = "Save a new or changed bot in the folder bots/ai. Other bots are never changed, so save a changed one \
        under a new name. A bot with mistakes is not saved"
    )]
    fn save_bot(&self, Parameters(it): Parameters<SaveBot>) -> Answer {
        self.bots.save(&it.name, &it.bot, it.script.as_deref())
    }

    #[tool(description = "Read how bots are written. Do this before you write one")]
    fn read_guide(&self, Parameters(it): Parameters<ReadGuide>) -> Answer {
        let text = match it.guide {
            Guide::BotFormat => BOT_FORMAT,
            Guide::Python => PYTHON,
            Guide::PythonTypes => PYTHON_TYPES,
        };
        part(text, it.offset)
    }

    #[tool(description = "List the recorded runs, the newest first, with their result")]
    fn list_runs(&self) -> Answer {
        part(&self.runs.list()?, None)
    }

    #[tool(
        description = "What happened in a run: maps, each fight, deaths, skills used, warnings. Begin with this"
    )]
    fn run_overview(&self, Parameters(it): Parameters<RunOverview>) -> Answer {
        part(&self.runs.overview(&it.run)?, None)
    }

    #[tool(
        description = "A few seconds of a run in detail: skills, effects, deaths, health, energy and distances"
    )]
    fn run_detail(&self, Parameters(it): Parameters<RunDetail>) -> Answer {
        let only = it.only.unwrap_or_default();
        let every = it.every.unwrap_or(2.0);
        part(
            &self.runs.detail(&it.run, it.from, it.to, every, &only)?,
            None,
        )
    }

    #[tool(
        description = "What all recorded runs together tell about maps, NPCs and foes: where NPCs stand, what they say and sell, where foes stand and walk, health, \
        attack times, speeds, skills and weaknesses, and what armor, weapons, mods and runes give, and what skills do. Without arguments, an overview. For anything else, use world_sql"
    )]
    fn world_facts(&self, Parameters(it): Parameters<WorldFacts>) -> Answer {
        let question = Question {
            map: it.map,
            foe: it.foe,
            npc: it.npc,
            gear: it.gear,
            skill: it.skill,
            against: it.against,
            hard: it.hard,
        };
        part(&world::facts(&self.home, &question)?, it.offset)
    }

    #[tool(
        description = "Ask the database world/world.db anything with SQL: foes, areas, maps with their ground, recorded numbers and \
        places, skills with their effects, gear and NPCs. Read the tables with .schema first. What was recorded is in the tables \
        seen_, spawn_, visit and npc, and is only changed by adding recordings. foe_on_map has the foes of a map, each once"
    )]
    fn world_sql(&self, Parameters(it): Parameters<WorldSql>) -> Answer {
        let answer = world::sql(&self.home, &it.sql, it.change.unwrap_or(false))?;
        part(&answer, it.offset)
    }

    #[tool(
        description = "Compare runs in a table, such as those before and after a change of a bot"
    )]
    fn compare_runs(&self, Parameters(it): Parameters<CompareRuns>) -> Answer {
        part(&self.runs.compare(&it.runs)?, None)
    }
}

#[tool_handler(
    name = "rust4gw",
    instructions = "Helps to write and improve bots for Guild Wars 1, to look at recorded runs and to plan builds. It never \
        touches the game: the user starts bots in the window of Rust4GW. To improve a bot, look at run_overview, then at the \
        seconds before a death with run_detail, change a copy with save_bot, let the user play both a few times, and use \
        compare_runs. What a build survives only shows in the game."
)]
impl rmcp::ServerHandler for Server {}

/// At most [`LONGEST`] letters from `offset` on, and how to get the rest.
fn part(text: &str, offset: Option<usize>) -> Answer {
    let offset = offset.unwrap_or(0);
    let total = text.chars().count();
    if offset > 0 && offset >= total {
        return Err(format!("there are only {total} letters"));
    }
    let shown: String = text.chars().skip(offset).take(LONGEST).collect();
    let end = offset + shown.chars().count();
    Ok(match end < total {
        true => format!(
            "{shown}\n[Cut off: {end} of {total} letters. Ask for less, or go on with offset {end} if this tool has it.]"
        ),
        false => shown,
    })
}

/// Until the AI closes its end.
pub fn serve(home: &Path) -> Result<(), Error> {
    let failed = |error: String| Error::Failed(format!("the server ended: {error}"));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    let runtime = runtime.map_err(|error| failed(error.to_string()))?;
    runtime.block_on(async {
        let running = Server::new(home).serve(stdio()).await;
        let running = running.map_err(|error| failed(error.to_string()))?;
        running
            .waiting()
            .await
            .map_err(|error| failed(error.to_string()))?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_answers_come_in_parts_that_fit_together() {
        let text = "aé".repeat(LONGEST);
        let first = part(&text, None).unwrap();
        assert!(
            first.contains(&format!("offset {LONGEST}")),
            "{}",
            &first[first.len() - 120..]
        );
        let begin = first.split("\n[").next().unwrap();
        let rest = part(&text, Some(LONGEST)).unwrap();
        assert_eq!(format!("{begin}{rest}"), text);
        assert!(part(&text, Some(2 * LONGEST)).is_err());
    }
}
