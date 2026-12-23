//! The options of a run: those that all bots share, and those that a bot has for itself.

use gw_core::Difficulty;
use gw_json::setup::LOOT_FILE;
use gw_json::{Allowed, Choices, FactionPoints, GeneralOptions, ItemChoices};
use serde::{Deserialize, Serialize};

use crate::settings::{DistrictChoice, ModeChoice, Settings};

/// What a bot can have for itself, and what a preset holds: everything about how it plays.
///
/// Not in here is what is about the user, the computer or the window and not about one bot: the status for friends,
/// whispers, the files of runs, Repeat, the game and its logins. The variant, the user's own team and the side of a campaign
/// are chosen for each bot anyway.
// BotsHub.au3: WriteConfigToJson
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunOptions {
    pub mode: ModeChoice,
    pub district: DistrictChoice,
    pub allowed: Allowed,
    pub weapon_set: Option<u8>,
    pub faction_points: FactionPoints,
    pub items: ItemChoices,
    /// `None`: the default one.
    pub loot_file: Option<String>,
}

impl RunOptions {
    pub fn loot_file(&self) -> &str {
        self.loot_file.as_deref().unwrap_or(LOOT_FILE)
    }

    /// The most important ones in a few words.
    pub fn summary(&self) -> String {
        let list = |all: &[(bool, &str)]| {
            let names = all.iter().filter(|(is_on, _)| *is_on);
            let names: Vec<_> = names.map(|(_, name)| *name).collect();
            match names.is_empty() {
                true => "nothing".to_owned(),
                false => names.join(", "),
            }
        };
        let mut districts = DistrictChoice::ALL.into_iter();
        let district = districts.find(|(district, _)| *district == self.district);
        let allowed = self.allowed;
        let permitted = self.items.permitted;
        let mut parts = vec![
            match self.mode {
                ModeChoice::Normal => "Normal mode".to_owned(),
                ModeChoice::Hard => "Hard mode".to_owned(),
            },
            format!("District: {}", district.map_or("", |(_, name)| name)),
            format!(
                "Uses up: {}",
                list(&[
                    (allowed.conset, "consets"),
                    (allowed.summoning_stone, "summoning stones"),
                    (allowed.other, "food and others"),
                    (allowed.trifecta, "Trifectas"),
                    (allowed.feast, "feasts"),
                    (allowed.scouting_items, "compasses and rations"),
                ])
            ),
        ];
        parts.extend(self.weapon_set.map(|set| format!("Weapon set {set}")));
        parts.push(format!(
            "When the bags are full: {}",
            list(&[
                (permitted.identify, "identify"),
                (permitted.salvage, "salvage"),
                (permitted.sell, "sell and buy"),
                (permitted.store, "store"),
            ])
        ));
        parts.push(format!("Loot settings: {}", self.loot_file()));
        parts.join(". ")
    }
}

impl Settings {
    /// Those of all bots that have none of their own.
    pub fn shared(&self) -> RunOptions {
        RunOptions {
            mode: self.mode,
            district: self.district,
            allowed: self.allowed,
            weapon_set: self.general.weapon_set,
            faction_points: self.general.faction_points,
            items: self.items,
            loot_file: self.loot_file.clone(),
        }
    }

    pub fn set_shared(&mut self, options: RunOptions) {
        let RunOptions {
            mode,
            district,
            allowed,
            weapon_set,
            faction_points,
            items,
            loot_file,
        } = options;
        (self.mode, self.district, self.allowed) = (mode, district, allowed);
        self.general.weapon_set = weapon_set;
        self.general.faction_points = faction_points;
        (self.items, self.loot_file) = (items, loot_file);
    }

    /// Those that this bot uses, by its path from the folder `bots` on.
    pub fn options_of(&self, bot: Option<&str>) -> RunOptions {
        self.own_options_of(bot)
            .cloned()
            .unwrap_or_else(|| self.shared())
    }

    /// `None` if it uses the shared ones.
    pub fn own_options_of(&self, bot: Option<&str>) -> Option<&RunOptions> {
        let bot = bot.filter(|bot| self.with_own_options.contains(*bot))?;
        self.own_options.get(bot)
    }

    /// For the next run of this bot, without the variant, whose team plays, the teams and what is in the file of the loot
    /// settings.
    pub fn choices_for(&self, bot: Option<&str>) -> Choices {
        let options = self.options_of(bot);
        let mode = match options.mode {
            ModeChoice::Normal => Difficulty::Normal,
            ModeChoice::Hard => Difficulty::Hard,
        };
        Choices {
            allowed: options.allowed,
            general: GeneralOptions {
                weapon_set: options.weapon_set,
                faction_points: options.faction_points,
                ..self.general
            },
            items: options.items,
            loot_file: options.loot_file().to_owned(),
            ..Choices::new(options.district.districts(), mode)
        }
    }
}
