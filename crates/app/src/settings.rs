//! Personal settings, in `conf/window.json`. Not in git.

use std::path::{Path, PathBuf};

use gw_api::travel::Districts;
use gw_core::{Difficulty, District};
use gw_json::{Allowed, Choices};
use serde::{Deserialize, Serialize};

/// Which game the window looks at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameChoice {
    #[default]
    Simulated,
    Real,
}

/// Mode for the bots that leave it open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModeChoice {
    Normal,
    // Default Farm Configuration.json: run.hard_mode
    #[default]
    Hard,
}

/// Where to travel.
// GWA2_ID.au3: DISTRICT_NAMES
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DistrictChoice {
    /// Any in the part of the world that fits the time zone.
    #[default]
    TimeZone,
    Any,
    AnyInEurope,
    AnyInAmerica,
    AnyInAsia,
    English,
    French,
    German,
    Italian,
    Spanish,
    Polish,
    Russian,
    America,
    International,
    China,
    Japan,
    Korea,
}

impl DistrictChoice {
    /// All of them, with what the user reads.
    pub const ALL: [(Self, &'static str); 17] = [
        (Self::TimeZone, "By time zone"),
        (Self::Any, "Any"),
        (Self::AnyInEurope, "Any in Europe"),
        (Self::AnyInAmerica, "Any in America"),
        (Self::AnyInAsia, "Any in Asia"),
        (Self::English, "English"),
        (Self::French, "French"),
        (Self::German, "German"),
        (Self::Italian, "Italian"),
        (Self::Spanish, "Spanish"),
        (Self::Polish, "Polish"),
        (Self::Russian, "Russian"),
        (Self::America, "America"),
        (Self::International, "International"),
        (Self::China, "China"),
        (Self::Japan, "Japan"),
        (Self::Korea, "Korea"),
    ];

    fn districts(self) -> Districts {
        Districts::One(match self {
            Self::TimeZone => {
                return utc_offset().map_or(Districts::Any, Districts::for_utc_offset);
            }
            Self::Any => return Districts::Any,
            Self::AnyInEurope => return Districts::Europe,
            Self::AnyInAmerica => return Districts::America,
            Self::AnyInAsia => return Districts::Asia,
            Self::English => District::English,
            Self::French => District::French,
            Self::German => District::German,
            Self::Italian => District::Italian,
            Self::Spanish => District::Spanish,
            Self::Polish => District::Polish,
            Self::Russian => District::Russian,
            Self::America => District::America,
            Self::International => District::International,
            Self::China => District::China,
            Self::Japan => District::Japan,
            Self::Korea => District::Korea,
        })
    }
}

/// Minutes ahead of UTC now, with daylight saving time. `None` if the computer does not say.
// Utils.au3: GetUTCOffset
fn utc_offset() -> Option<i32> {
    let zone = jiff::tz::TimeZone::try_system().ok()?;
    Some(zone.to_offset(jiff::Timestamp::now()).seconds() / 60)
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub game: GameChoice,
    /// The bot started last, from the folder `bots` on.
    // BotsHub-GUI.au3: SaveLastFarmSelection, RestoreLastFarmSelection
    pub last_bot: Option<PathBuf>,
    /// Start the next run when one has ended.
    // BotsHub.au3: run.loop_mode
    pub repeat: bool,
    pub mode: ModeChoice,
    pub district: DistrictChoice,
    /// The consumables that bots may use.
    // BotsHub.au3: run.use_consets, run.use_legionnaire, run.consume_consumables
    pub allowed: Allowed,
}

impl Settings {
    /// For the next run, without the teams and loot settings: they have files of their own.
    pub fn choices(&self) -> Choices {
        let mode = match self.mode {
            ModeChoice::Normal => Difficulty::Normal,
            ModeChoice::Hard => Difficulty::Hard,
        };
        Choices {
            allowed: self.allowed,
            ..Choices::new(self.district.districts(), mode)
        }
    }
}

fn file(folder: &Path) -> PathBuf {
    folder.join("conf").join("window.json")
}

/// The settings, and what is wrong with the file if it cannot be used. A missing file is no problem.
pub fn load(folder: &Path) -> (Settings, Option<String>) {
    let file = file(folder);
    let problem = match std::fs::read_to_string(&file) {
        Ok(text) => match serde_json::from_str(&text) {
            Ok(settings) => return (settings, None),
            Err(error) => error.to_string(),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return (Settings::default(), None);
        }
        Err(error) => error.to_string(),
    };
    let problem = format!("The settings in {} are not used: {problem}", file.display());
    (Settings::default(), Some(problem))
}

pub fn save(folder: &Path, settings: &Settings) -> Result<(), String> {
    let file = file(folder);
    let write = || -> std::io::Result<()> {
        if let Some(conf) = file.parent() {
            std::fs::create_dir_all(conf)?;
        }
        std::fs::write(&file, serde_json::to_string_pretty(settings)?)
    };
    write().map_err(|error| format!("{} could not be written: {error}", file.display()))
}
