//! Personal settings, in `conf/window.json`. Not in git.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use gw_api::travel::Districts;
use gw_core::{Difficulty, District, Login};
use gw_json::format::Faction;
use gw_json::setup::LOOT_FILE;
use gw_json::{Allowed, Choices, GeneralOptions, ItemChoices};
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

/// How the user logs in to a game that is started from here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoginChoice {
    #[default]
    Normal,
    Portal,
    Steam,
}

impl From<LoginChoice> for Login {
    fn from(login: LoginChoice) -> Self {
        match login {
            LoginChoice::Normal => Self::Normal,
            LoginChoice::Portal => Self::Portal,
            LoginChoice::Steam => Self::Steam,
        }
    }
}

/// The side of a character in Factions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Luxon,
    Kurzick,
}

impl From<Side> for Faction {
    fn from(side: Side) -> Self {
        match side {
            Side::Luxon => Self::Luxon,
            Side::Kurzick => Self::Kurzick,
        }
    }
}

/// How a campaign is played.
// RecordedBots.au3: CampaignSetSetting
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CampaignSettings {
    /// `None`: steps for one side are left out.
    pub side: Option<Side>,
    /// The campaign stops after the step with this index.
    pub last: Option<u32>,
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
    /// What is done for every bot.
    pub general: GeneralOptions,
    /// What may be done with the items in the bags.
    pub items: ItemChoices,
    /// The name of a file in `conf/loot`. `None`: the default one.
    // BotsHub.au3: main.loot_configuration
    pub loot_file: Option<String>,
    /// The variant chosen for a bot, by its path from the folder `bots` on.
    pub variants: BTreeMap<String, String>,
    /// Bots that play with the user's own team in place of theirs, by their path from the folder `bots` on.
    // BotsHub.au3: team.automatic_team_setup
    pub own_teams: BTreeSet<String>,
    /// By the name of the campaign.
    pub campaigns: BTreeMap<String, CampaignSettings>,
    /// The programs of the game that can be started from here. Each is in a folder of its own.
    pub games: Vec<PathBuf>,
    /// How to log in, by the program. Those that are not in here use the first one.
    pub logins: BTreeMap<PathBuf, LoginChoice>,
    /// Followers do not draw their game.
    pub hide_followers: bool,
    /// Write a file for each run.
    // BotsHub.au3: run.debug_log
    pub run_log: bool,
    /// Record each run: where everybody is, and the skills they use.
    pub record: bool,
}

impl Settings {
    /// For the next run, without the variant, whose team plays, the teams and what is in the file of the loot settings.
    pub fn choices(&self) -> Choices {
        let mode = match self.mode {
            ModeChoice::Normal => Difficulty::Normal,
            ModeChoice::Hard => Difficulty::Hard,
        };
        Choices {
            allowed: self.allowed,
            general: self.general,
            items: self.items,
            loot_file: self.loot_file().to_owned(),
            ..Choices::new(self.district.districts(), mode)
        }
    }
}

impl Settings {
    pub fn loot_file(&self) -> &str {
        self.loot_file.as_deref().unwrap_or(LOOT_FILE)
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
