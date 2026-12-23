//! What the window and the program `gw-python` say to each other: one JSON object per line, [`Told`] on the standard input of
//! the program and [`Said`] on its output.
//!
//! ```text
//! -> {"do":"start","bot":"bots/farms/minotaurs.json","game":"simulated","client":1,...}
//! <- {"say":"began"}
//! <- {"say":"step","number":1,"total":12,"name":"Minotaurs group 1"}
//! -> {"do":"stop"}
//! <- {"say":"ended","how":"stopped"}
//! ```

use std::path::PathBuf;
use std::time::Duration;

use gw_api::travel::Districts;
use gw_core::{ClientId, DialogId, Difficulty, District, Error, Event, Level, Result};
use gw_json::setup::LOOT_FILE;
use gw_json::{Allowed, Choices, GeneralOptions, ItemChoices};
use serde::{Deserialize, Serialize};

/// From the window to the program.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Told {
    /// Always the first one, and only once: one program plays one run.
    Start(Start),
    /// The script gets an exception at its next call.
    Stop,
    /// The user plays: the script waits before its next command.
    TakeOver,
    Release,
}

/// Which bot to play, and on what.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Start {
    /// The JSON file.
    pub bot: PathBuf,
    pub game: Played,
    /// Process ID of a real game client. The simulated game has only one and does not look at it.
    pub client: u32,
    #[serde(with = "DistrictsForm")]
    pub districts: Districts,
    #[serde(with = "DifficultyForm")]
    pub mode: Difficulty,
    /// The user's folder `conf`, for the teams and the loot settings.
    pub conf: PathBuf,
    #[serde(default)]
    pub allowed: Allowed,
    /// What is done for every bot.
    #[serde(default)]
    pub general: GeneralOptions,
    /// What may be done with the items in the bags.
    #[serde(default)]
    pub items: ItemChoices,
    /// The name of the file with the loot settings in `conf`.
    #[serde(default = "loot_file")]
    pub loot_file: String,
    #[serde(default)]
    pub variant: Option<String>,
    /// The user's own team plays, if the bot can do without its own.
    #[serde(default)]
    pub own_team: bool,
    /// The user plays already.
    #[serde(default)]
    pub is_taken_over: bool,
    /// Time for the script to end by itself when the window is gone. Milliseconds in the line.
    #[serde(default = "patience", with = "milliseconds")]
    pub patience: Duration,
}

impl Start {
    /// The teams and loot settings in `choices` are not passed on: the program reads them from `conf`.
    pub fn new(
        bot: PathBuf,
        game: Played,
        client: ClientId,
        conf: PathBuf,
        choices: &Choices,
    ) -> Self {
        Self {
            bot,
            game,
            client: client.0,
            districts: choices.districts,
            mode: choices.mode,
            conf,
            allowed: choices.allowed,
            general: choices.general,
            items: choices.items,
            loot_file: choices.loot_file.clone(),
            variant: choices.variant.clone(),
            own_team: choices.own_team,
            is_taken_over: false,
            patience: PATIENCE,
        }
    }

    /// The choices of the user as they were sent, still without the files in `conf`.
    pub fn choices(&self) -> Choices {
        Choices {
            allowed: self.allowed,
            general: self.general,
            items: self.items,
            loot_file: self.loot_file.clone(),
            variant: self.variant.clone(),
            own_team: self.own_team,
            ..Choices::new(self.districts, self.mode)
        }
    }
}

fn loot_file() -> String {
    LOOT_FILE.to_owned()
}

fn patience() -> Duration {
    PATIENCE
}

mod milliseconds {
    use std::time::Duration;

    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(time: &Duration, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_u64(time.as_millis().try_into().unwrap_or(u64::MAX))
    }

    pub fn deserialize<'a, D: Deserializer<'a>>(from: D) -> Result<Duration, D::Error> {
        u64::deserialize(from).map(Duration::from_millis)
    }
}

/// Which game is played.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Played {
    Real,
    /// A game of its own inside of the program, not the one the window shows.
    Simulated,
}

/// From the program to the window.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "say", rename_all = "snake_case")]
pub enum Said {
    /// The client is open and the script could be read: the bot begins.
    Began,
    Message {
        #[serde(with = "LevelForm")]
        level: Level,
        text: String,
    },
    /// The script begins with one of its steps, counted from 1.
    Step {
        number: usize,
        total: usize,
        name: String,
    },
    /// An answer was sent to an NPC.
    DialogSent {
        id: u32,
    },
    /// A chest was opened.
    ChestOpened,
    /// The script waits because the user plays.
    Waiting,
    GoingOn,
    /// Always the last one.
    Ended(End),
}

/// How a run ended.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "how", rename_all = "snake_case")]
pub enum End {
    Finished,
    Stopped,
    GameClosed,
    /// It did not begin, and would not the next time either.
    Refused {
        reason: String,
    },
    Failed {
        reason: String,
    },
}

impl From<Event> for Said {
    fn from(event: Event) -> Self {
        match event {
            Event::Message { level, text } => Self::Message { level, text },
            Event::Step {
                number,
                total,
                name,
            } => Self::Step {
                number,
                total,
                name,
            },
            Event::DialogSent(id) => Self::DialogSent { id: id.0 },
            Event::ChestOpened => Self::ChestOpened,
            Event::Waiting => Self::Waiting,
            Event::GoingOn => Self::GoingOn,
        }
    }
}

impl Said {
    /// `None` for [`Said::Began`] and [`Said::Ended`], which are no events of a bot.
    pub fn event(self) -> Option<Event> {
        Some(match self {
            Self::Message { level, text } => Event::Message { level, text },
            Self::Step {
                number,
                total,
                name,
            } => Event::Step {
                number,
                total,
                name,
            },
            Self::DialogSent { id } => Event::DialogSent(DialogId(id)),
            Self::ChestOpened => Event::ChestOpened,
            Self::Waiting => Event::Waiting,
            Self::GoingOn => Event::GoingOn,
            Self::Began | Self::Ended(_) => return None,
        })
    }
}

impl From<Result<()>> for End {
    fn from(result: Result<()>) -> Self {
        match result {
            Ok(()) => Self::Finished,
            Err(Error::Stopped) => Self::Stopped,
            Err(Error::GameClosed) => Self::GameClosed,
            Err(Error::Refused(reason)) => Self::Refused { reason },
            Err(error) => Self::Failed {
                reason: error.to_string(),
            },
        }
    }
}

impl From<End> for Result<()> {
    fn from(end: End) -> Self {
        match end {
            End::Finished => Ok(()),
            End::Stopped => Err(Error::Stopped),
            End::GameClosed => Err(Error::GameClosed),
            End::Refused { reason } => Err(Error::Refused(reason)),
            End::Failed { reason } => Err(Error::Failed(reason)),
        }
    }
}

/// How long the other side may take to end a run after stop, before it is ended by force: a script can ignore the exception, or
/// never call the module again.
pub const PATIENCE: Duration = Duration::from_secs(5);

// The types of the other crates as they are written in a line. The compiler checks that nothing is missing

#[derive(Serialize, Deserialize)]
#[serde(remote = "Level", rename_all = "snake_case")]
enum LevelForm {
    Debug,
    Info,
    Warning,
    Error,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "Difficulty", rename_all = "snake_case")]
enum DifficultyForm {
    Normal,
    Hard,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "Districts", rename_all = "snake_case")]
enum DistrictsForm {
    One(#[serde(with = "DistrictForm")] District),
    Any,
    Europe,
    America,
    Asia,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "District", rename_all = "snake_case")]
enum DistrictForm {
    English,
    French,
    German,
    Italian,
    Polish,
    Russian,
    Spanish,
    America,
    China,
    Japan,
    Korea,
    International,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn there_and_back<T>(value: &T) -> T
    where
        T: Serialize + for<'a> Deserialize<'a>,
    {
        let line = serde_json::to_string(value).unwrap();
        assert!(!line.contains('\n'), "{line}");
        serde_json::from_str(&line).unwrap()
    }

    #[test]
    fn a_start_arrives_as_it_was_sent() {
        let choices = Choices {
            allowed: Allowed {
                summoning_stone: true,
                ..Allowed::default()
            },
            items: ItemChoices {
                sort: true,
                bags: 3,
                ..ItemChoices::default()
            },
            general: GeneralOptions {
                weapon_set: Some(2),
                ..GeneralOptions::default()
            },
            loot_file: "Mine".into(),
            variant: Some("Süß".into()),
            own_team: true,
            ..Choices::new(Districts::One(District::Polish), Difficulty::Hard)
        };
        let bot = "a b/ü.json".into();
        let mut start = Start::new(bot, Played::Real, ClientId(77), "conf".into(), &choices);
        start.is_taken_over = true;
        assert_eq!(start.choices(), choices);
        let told = Told::Start(start);
        assert_eq!(there_and_back(&told), told);
    }

    #[test]
    fn events_arrive_as_they_were_sent() {
        let events = [
            Event::Message {
                level: Level::Warning,
                text: "two\nlines and \"quotes\"".into(),
            },
            Event::Step {
                number: 2,
                total: 12,
                name: "Group 2".into(),
            },
            Event::DialogSent(DialogId(0x85)),
            Event::ChestOpened,
            Event::Waiting,
            Event::GoingOn,
        ];
        for event in events {
            let said = there_and_back(&Said::from(event.clone()));
            assert_eq!(said.event(), Some(event));
        }
    }

    #[test]
    fn a_result_keeps_what_the_window_treats_differently() {
        let results = [
            (Ok(()), Ok(())),
            (Err(Error::Stopped), Err(Error::Stopped)),
            (Err(Error::GameClosed), Err(Error::GameClosed)),
            (
                Err(Error::Refused("no room".into())),
                Err(Error::Refused("no room".into())),
            ),
            (
                Err(Error::PartyWiped),
                Err(Error::Failed("the party was wiped".into())),
            ),
        ];
        for (sent, expected) in results {
            let Said::Ended(end) = there_and_back(&Said::Ended(sent.into())) else {
                panic!("not an end");
            };
            assert_eq!(Result::from(end), expected);
        }
    }

    /// Written by hand, as in the description above: both sides may be of different versions one day.
    #[test]
    fn the_lines_look_as_described() {
        let line = r#"{"do":"start","bot":"x.json","game":"simulated","client":1,"districts":"any","mode":"normal","conf":"conf"}"#;
        let told: Told = serde_json::from_str(line).unwrap();
        assert!(matches!(told, Told::Start(start)
            if start.game == Played::Simulated && !start.items.permitted.is_anything()));
        let ended = Said::Ended(End::Stopped);
        let line = serde_json::to_string(&ended).unwrap();
        assert_eq!(line, r#"{"say":"ended","how":"stopped"}"#);
    }
}
