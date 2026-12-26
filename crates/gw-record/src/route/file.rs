//! Writes a route as a bot file.

use std::time::SystemTime;

use gw_api::quests::quest_of;
use gw_core::{Answer, MapId, Position, QuestId};
use gw_data::{maps, quests::QUESTS};
use serde_json::{Value, json};

use super::steps::{Step, StepKind, changes_log};
use super::{MISSING, Route};

/// The folder for the bots of the user, in the one of the program. Git ignores it, and a new version of the program leaves it alone.
pub const FOLDER: &str = "conf/bots";
/// Where the list shows them.
const CATEGORY: &str = "My bots";
const DESCRIPTION: &str = "Recorded by playing it by hand.";
/// Times in the file are in minutes.
const MINUTE: u64 = 60;

type Fields = Vec<(&'static str, Value)>;

impl Route {
    /// The text of the file. `None` if there is nothing in it to play. `now` decides which version of a town is meant during
    /// festivals.
    ///
    /// Nothing in it tells who has played.
    pub fn bot(&self, name: &str, now: SystemTime) -> Option<String> {
        let steps = self.steps();
        let (start, is_here) = self.start()?;
        if steps.is_empty() {
            return None;
        }
        let missing = steps.iter().filter(|step| step.is_incomplete()).count();
        let description = match missing {
            0 => DESCRIPTION.into(),
            _ => format!("{DESCRIPTION} Look at the steps whose note begins with {MISSING}."),
        };
        let mut fields: Fields = vec![
            ("format", json!("BotsHub bot")),
            ("version", json!(1)),
            ("name", json!(name)),
            ("category", json!(CATEGORY)),
            ("description", json!(description)),
            (
                "duration",
                json!(self.played().as_secs().div_ceil(MINUTE).max(1)),
            ),
        ];
        if is_here {
            // Such a bot cannot change the mode or the party
            fields.push(("start", json!("here")));
            fields.push(("party", json!({"team": "keep"})));
        } else {
            fields.push(("start", map_value(start, now)));
            fields.push(("mode", json!(if self.is_hard { "hard" } else { "normal" })));
            fields.push(("party", json!({"team": "user"})));
        }
        if self.is_vanquish() {
            fields.push(("fight", json!({"chase": true})));
        }
        let mut text = String::from("{\n");
        for (name, value) in fields {
            text += &format!("\t\"{name}\": {},\n", line(&value));
        }
        text += "\t\"actions\": [\n";
        let steps: Vec<_> = steps.iter().map(|step| action(step, now)).collect();
        text += &steps.join(",\n");
        text += "\n\t]\n}\n";
        Some(text)
    }
}

/// One line for each step, so that a person can move and change them.
fn action(step: &Step, now: SystemTime) -> String {
    let (name, mut fields): (_, Fields) = match &step.kind {
        StepKind::Route(points) => ("route", vec![("points", way(points))]),
        StepKind::Run(points) => ("run", vec![("points", way(points))]),
        StepKind::Clear(at) => ("clear", vec![("at", place(at))]),
        StepKind::Exit { at, map, is_part } => {
            let mut fields = vec![("at", place(at)), ("map", map_value(*map, now))];
            fields.extend(is_part.then(|| ("part", json!(true))));
            ("exit", fields)
        }
        StepKind::WaitMap { map, is_mission } => {
            let mut fields = vec![("map", map_value(*map, now))];
            fields.extend(is_mission.then(|| ("mission", json!(true))));
            ("wait_map", fields)
        }
        StepKind::EnterMission(map) => ("enter_mission", vec![("map", map_value(*map, now))]),
        StepKind::Travel(map) => ("travel", vec![("map", map_value(*map, now))]),
        StepKind::Talk { at, model, dialogs } => {
            let mut fields = vec![("at", place(at))];
            fields.extend(model.map(|model| ("model", json!(model.0))));
            fields.push(("dialogs", dialogs.iter().map(answer_value).collect()));
            if dialogs.iter().any(changes_log) {
                fields.push(("skip_if_done", json!(true)));
            }
            ("talk", fields)
        }
        StepKind::Use(at) => ("use", vec![("at", place(at))]),
        StepKind::Abandon(quest) => ("abandon", vec![("quest", quest_value(*quest))]),
        StepKind::Gap => ("wait", vec![("seconds", json!(1))]),
        StepKind::CheckVanquished => ("check_vanquished", Vec::new()),
        StepKind::Resign => ("resign", Vec::new()),
    };
    fields.insert(0, ("do", json!(name)));
    if let Some(note) = &step.note {
        fields.insert(1, ("note", json!(note)));
    }
    let fields = fields
        .iter()
        .map(|(name, value)| format!("\"{name}\": {}", line(value)));
    format!("\t\t{{{}}}", fields.collect::<Vec<_>>().join(", "))
}

/// On one line, with a space after each comma.
fn line(value: &Value) -> String {
    match value {
        Value::Array(all) => {
            let all: Vec<_> = all.iter().map(line).collect();
            format!("[{}]", all.join(", "))
        }
        Value::Object(all) => {
            let all = all.iter();
            let all: Vec<_> = all
                .map(|(name, one)| format!("\"{name}\": {}", line(one)))
                .collect();
            format!("{{{}}}", all.join(", "))
        }
        other => other.to_string(),
    }
}

fn place(at: &Position) -> Value {
    json!([at.x.round() as i64, at.y.round() as i64])
}

fn way(points: &[Position]) -> Value {
    points.iter().map(place).collect()
}

/// The name of a map if it has one, for a person to read. For a town that is decorated just now it is the name that counts all
/// year.
fn map_value(map: MapId, now: SystemTime) -> Value {
    let own: Vec<_> = maps::names(map).collect();
    let all_year =
        maps::all_names().find(|name| !own.contains(name) && maps::by_name(name, now) == Some(map));
    match all_year.or(own.first().copied()) {
        Some(name) => json!(name),
        None => json!(map.0),
    }
}

fn answer_value(answer: &Answer) -> Value {
    match answer {
        Answer::Text(text) => json!(text),
        Answer::Id(id) => match quest_of(*id) {
            Some((quest, step)) => json!({ step.name(): quest_value(quest) }),
            None => json!(format!("0x{:X}", id.0)),
        },
    }
}

fn quest_value(quest: QuestId) -> Value {
    let mut names = QUESTS.names(gw_data::QuestId(quest.0));
    let name = names.next().and_then(|name| name.strip_prefix("QUEST_"));
    name.map_or(json!(quest.0), |name| json!(name))
}
