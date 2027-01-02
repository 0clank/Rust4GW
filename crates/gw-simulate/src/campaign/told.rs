//! What is told about a step of a simulated campaign: one line for a person, or one of JSON for the website.

use std::time::Duration;

use gw_core::{AgentId, Gold, MapId, Party};
use gw_data::{heroes, quests};
use gw_json::StepFile;
use gw_sim::{Entry, Happened};
use serde_json::{Value, json};

use super::super::map_name;

/// What a step was like.
pub(super) struct Played {
    pub step: StepFile,
    /// In the game.
    pub time: Duration,
    pub here: MapId,
    /// Of its own, and not the one that Eye of the North shows.
    pub level: u8,
    pub gold: Gold,
    pub skills: usize,
    pub deaths: usize,
    pub wipes: usize,
    /// Who was with the character at the end.
    pub party: Party,
    pub error: Option<String>,
    /// The last that the bot said.
    pub said: Vec<String>,
    pub events: Vec<Event>,
}

/// When it happened in the step, of which kind it is, and what it is about.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Event(pub Duration, pub &'static str, pub Value);

impl Event {
    /// Whatever changes the story, and not each fight. `me` is the character.
    pub fn of(entry: &Entry, began: Duration, me: AgentId) -> Option<Self> {
        let named = |quest| Some(json!(quests::display_name(quest)?));
        let (kind, what) = match &entry.what {
            Happened::Arrived(map) => ("map", json!(map.0)),
            Happened::QuestTaken(quest) => ("quest", named(gw_data::QuestId(quest.0))?),
            Happened::QuestDone(quest) => ("reward", named(gw_data::QuestId(quest.0))?),
            Happened::NewLevel(level) => ("level", json!(level)),
            Happened::Died(who) if *who == me => ("died", Value::Null),
            Happened::Defeated => ("defeat", Value::Null),
            _ => return None,
        };
        Some(Self(entry.at.saturating_sub(began), kind, what))
    }

    /// The game does not tell these by itself, so they are what the bot says about this step.
    pub fn said(at: Duration, text: &str, step: &StepFile) -> Option<Self> {
        let left = format!("Step {} is left out: ", step.label());
        let (kind, what) = if let Some(skill) = text.strip_prefix("Learned ") {
            ("skill", skill)
        } else if text.starts_with("Crafted ") {
            ("gear", text)
        } else if let Some(why) = text.strip_prefix(&left) {
            ("left", why)
        } else {
            // "{why}. Starting the step over (2/3)"
            ("again", text.split_once(". Starting the step over")?.0)
        };
        Some(Self(at, kind, json!(what)))
    }
}

impl Played {
    pub fn as_json(&self) -> String {
        let of_hero = |hero| heroes::by_id(hero).map(|it| it.display_name);
        let heroes = self.party.heroes.iter().map(|it| of_hero(it.hero));
        let henchmen = self.party.henchmen.iter();
        let henchmen = henchmen.map(|it| (it.profession.map(|it| it.name()), it.level));
        let events = self.events.iter();
        let events = events.map(|Event(at, kind, what)| json!([at.as_secs(), kind, what]));
        json!({
            "is": "step",
            "index": self.step.index,
            "name": self.step.name,
            "seconds": self.time.as_secs(),
            "map": self.here.0,
            "level": self.level,
            "gold": self.gold.carried,
            "stored": self.gold.stored,
            "skills": self.skills,
            "deaths": self.deaths,
            "defeats": self.wipes,
            "heroes": heroes.collect::<Vec<_>>(),
            "henchmen": henchmen.collect::<Vec<_>>(),
            "error": self.error,
            "events": events.collect::<Vec<_>>(),
        })
        .to_string()
    }

    pub fn as_text(&self) -> String {
        let error = self.error.as_ref();
        let error = error.map(|it| format!("\n  FAILED: {it}\n    {}", self.said.join("\n    ")));
        format!(
            "{:04} {}: {} in {}, level {}, {} skills, {} gold and {} in the chest, {} dead, {} defeats{}",
            self.step.index,
            self.step.name,
            clock(self.time),
            map_name(self.here),
            self.level,
            self.skills,
            self.gold.carried,
            self.gold.stored,
            self.deaths,
            self.wipes,
            error.unwrap_or_default(),
        )
    }
}

pub(super) fn clock(time: Duration) -> String {
    let seconds = time.as_secs();
    format!(
        "{}:{:02}:{:02}",
        seconds / 3_600,
        seconds / 60 % 60,
        seconds % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The heroes of Eye of the North take a step of another campaign, which has steps of its own that are left out.
    #[test]
    fn only_the_step_itself_counts_as_left_out() {
        let step = StepFile {
            path: "0217_Factions_All_Heroes from the Eye of the North.json".into(),
            index: 217,
            profession: None,
            side: None,
            name: "Heroes from the Eye of the North".into(),
        };
        let said = |text: &str| Event::said(Duration::from_secs(5), text, &step);
        let left = |why: &str| Some(Event(Duration::from_secs(5), "left", json!(why)));
        assert_eq!(
            said(
                "Step 0217 · Heroes from the Eye of the North is left out: it is for level 10 and higher"
            ),
            left("it is for level 10 and higher")
        );
        assert_eq!(
            said("Step 0010 · Against the Destroyers is left out: Lions Arch is not unlocked"),
            None
        );
    }
}
