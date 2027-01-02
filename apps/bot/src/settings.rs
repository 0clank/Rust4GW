//! Personal settings, in `conf/window.json`. Not in git.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use gw_api::travel::Districts;
use gw_core::{District, Login, Profession};
use gw_json::classes::Classes;
use gw_json::format::Faction;
use gw_json::{Allowed, GeneralOptions, ItemChoices};
use serde::{Deserialize, Serialize};

use crate::options::RunOptions;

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

    pub fn districts(self) -> Districts {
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Luxon,
    // The story cannot go on without one. Both take as long, and here nobody has to walk through four maps first
    #[default]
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
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CampaignSettings {
    /// `None`: nothing was chosen.
    pub side: Option<Side>,
    /// The campaign stops after the step with this index.
    pub last: Option<u32>,
    /// The names of other campaigns that are played after the first part.
    pub stories: BTreeSet<String>,
    /// The campaign does not go on after its first part and those.
    pub only_first_part: bool,
    pub growing: Growing,
}

/// What becomes of a new character in a campaign. Only Factions has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Growing {
    /// `None`: the one that goes best with the first.
    #[serde(with = "profession_name")]
    pub second: Option<Profession>,
    pub builds: bool,
    pub skills: bool,
    pub armor: bool,
    pub weapons: bool,
    /// The most gold for armor and weapons in one town.
    pub gear_gold: u32,
    pub mercenaries: bool,
    pub quick_heroes: bool,
    pub side_quests: bool,
}

impl Default for Growing {
    fn default() -> Self {
        let classes = Classes::default();
        Self {
            second: classes.second,
            builds: classes.makes_builds,
            skills: classes.buys_skills,
            armor: classes.crafts_armor,
            weapons: classes.crafts_weapons,
            gear_gold: classes.gear_gold,
            mercenaries: classes.mercenaries,
            quick_heroes: classes.quick_heroes,
            side_quests: classes.side_quests,
        }
    }
}

impl From<Growing> for Classes {
    fn from(growing: Growing) -> Self {
        let mut classes = Self::default();
        classes.second = growing.second;
        classes.makes_builds = growing.builds;
        classes.buys_skills = growing.skills;
        classes.crafts_armor = growing.armor;
        classes.crafts_weapons = growing.weapons;
        classes.gear_gold = growing.gear_gold;
        classes.mercenaries = growing.mercenaries;
        classes.quick_heroes = growing.quick_heroes;
        classes.side_quests = growing.side_quests;
        classes
    }
}

/// A profession as the name that the game shows.
mod profession_name {
    use gw_core::Profession;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(
        one: &Option<Profession>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        one.map(Profession::name).serialize(serializer)
    }

    /// A name that is none counts as no choice.
    pub fn deserialize<'a, D: Deserializer<'a>>(
        deserializer: D,
    ) -> Result<Option<Profession>, D::Error> {
        let name = Option::<String>::deserialize(deserializer)?;
        Ok(name.and_then(|name| Profession::from_name(&name)))
    }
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
    /// The options that a bot has for itself, by its path from the folder `bots` on. They stay here when it goes back to
    /// those above.
    // BotsHub-GUI.au3: BotOptionsPath
    pub own_options: BTreeMap<String, RunOptions>,
    /// The bots that use theirs.
    pub with_own_options: BTreeSet<String>,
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
        // With a mistake in it, for example made by hand, it would be lost with everything in it
        if let Ok(text) = std::fs::read_to_string(&file)
            && serde_json::from_str::<Settings>(&text).is_err()
        {
            std::fs::copy(&file, file.with_file_name("window.broken.json"))?;
        }
        std::fs::write(&file, serde_json::to_string_pretty(settings)?)
    };
    write().map_err(|error| format!("{} could not be written: {error}", file.display()))
}

/// Copies the file to `window.before-reset.json`, in place of the copy from the last time.
pub fn keep_old(folder: &Path) -> Result<(), String> {
    let file = file(folder);
    match std::fs::copy(&file, file.with_file_name("window.before-reset.json")) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(format!(
            "Nothing was reset, as {} could not be copied: {error}",
            file.display()
        )),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_with_a_mistake_are_kept_aside_before_they_are_replaced() {
        let folder = std::env::temp_dir().join(format!("rust4gw-settings-{}", std::process::id()));
        let conf = folder.join("conf");
        std::fs::create_dir_all(&conf).unwrap();
        let broken = r#"{"repeat": true,}"#;
        std::fs::write(conf.join("window.json"), broken).unwrap();
        assert!(load(&folder).1.is_some());

        let kept = || std::fs::read_to_string(conf.join("window.broken.json"));
        for _ in 0..2 {
            save(&folder, &Settings::default()).unwrap();
            assert_eq!(kept().unwrap(), broken);
        }
        assert_eq!(load(&folder), (Settings::default(), None));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
