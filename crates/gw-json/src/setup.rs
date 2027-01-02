//! What happens before the first action of a bot: the same for JSON bots and for scripts.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::sync::Arc;

use gw_api::consumables::{Consumables, Need};
use gw_api::faction::{hand_in_faction, has_to_hand_in};
use gw_api::gold::{Balance, carry_gold};
use gw_api::inventory::ALL_BAGS;
use gw_api::travel::{Districts, travel_to};
use gw_api::vanquish::set_difficulty;
use gw_core::{Difficulty, Error, Faction, MapId, Position, Result, Session};
use gw_engine::cinematics::wait_loaded;
use gw_engine::tactics::{self, RuleBook};
use gw_engine::{InventoryRules, LootRules, Looter};
use serde::{Deserialize, Serialize};

use crate::classes::Classes;
use crate::clearing::{Cleaner, ItemChoices};
use crate::format::{self, Bot, Mode, Permission};
use crate::general::GeneralOptions;
use crate::own_team::OwnTeam;
use crate::play::party::{PartyPlan, Places};
use crate::teams::Teams;
use crate::{inventory, loot, skill_rules};

/// Where recordings show foes in hard mode, one place for each foe.
pub type KnownFoes = BTreeMap<MapId, Vec<Position>>;

type PlayScript = dyn Fn(&Path, &Choices, &Session) -> Result<()> + Send + Sync;

/// Plays a bot file that names a script, and tells the session what it says. Given by the program, as this crate knows no scripts.
#[derive(Clone)]
pub struct ScriptPlayer(Arc<PlayScript>);

impl ScriptPlayer {
    pub fn new(
        play: impl Fn(&Path, &Choices, &Session) -> Result<()> + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(play))
    }

    pub fn play(&self, file: &Path, choices: &Choices, session: &Session) -> Result<()> {
        (self.0)(file, choices, session)
    }
}

impl fmt::Debug for ScriptPlayer {
    fn fmt(&self, to: &mut fmt::Formatter) -> fmt::Result {
        to.write_str("ScriptPlayer")
    }
}

impl PartialEq for ScriptPlayer {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// What the user has chosen and a bot file leaves open.
#[derive(Clone, Debug, PartialEq)]
pub struct Choices {
    pub districts: Districts,
    /// For bots with the mode `"user"`.
    pub mode: Difficulty,
    /// What bots may use. What they need, they use in any case.
    pub allowed: Allowed,
    /// What is done for every bot.
    pub general: GeneralOptions,
    /// The user's own teams, for bots with the team `"user"`.
    pub teams: Teams,
    /// They also play a bot that has a team of its own, or keeps the party, if it can do without: see [`OwnTeam`].
    pub own_team: bool,
    /// Characters on other clients of the user, which follow this one. If there are any, they are invited instead of heroes.
    pub followers: Vec<String>,
    /// Henchmen take the places that the user's own team leaves open. Campaigns always have it on.
    pub henchmen: bool,
    /// What becomes of a new character. Only campaigns have it.
    pub classes: Option<Arc<Classes>>,
    /// The name of the file with the loot settings, which are about what is picked up, sold and stored.
    pub loot_file: String,
    /// Which items are picked up.
    pub loot: LootRules,
    /// What may be done with the items in the bags.
    pub items: ItemChoices,
    /// What is done with each kind of item, if it is permitted.
    pub item_rules: InventoryRules,
    /// How the skills of the player are used in fights. `None`: from 1 to 8.
    pub skill_rules: Option<Arc<RuleBook>>,
    /// The search of a map goes there first, see [`gw_engine::Walker::set_known_foes`]. Empty: nothing was recorded.
    pub known_foes: Arc<KnownFoes>,
    /// The variant of the bot to play. `None`: the bot as it is.
    pub variant: Option<String>,
    /// For a bot that plays other bots. `None`: it can play only those without a script.
    pub scripts: Option<ScriptPlayer>,
}

/// The consumables that the user permits. All are off at first, as in the original.
// BotsHub.au3: run.use_consets, run.use_legionnaire, run.consume_consumables
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Allowed {
    /// Only in hard mode.
    pub conset: bool,
    pub summoning_stone: bool,
    /// Those that a bot names, such as food.
    pub other: bool,
    // These are used in every bot, also those that do not name them
    // BotsHub.au3: run.use_trifecta, run.use_feast, run.use_scouting_items
    /// Heroes' Trifecta, in both modes.
    pub trifecta: bool,
    /// Empowering Feast.
    pub feast: bool,
    /// Bird's Eye Compass and Stalker's Ration.
    pub scouting_items: bool,
}

impl Allowed {
    /// Only with what the user wants in every bot.
    pub(crate) fn consumables(self) -> Consumables {
        let mut all = Consumables::new(ALL_BAGS);
        if self.trifecta {
            all = all.trifecta();
        }
        if self.feast {
            all = all.feast();
        }
        if self.scouting_items {
            all = all.scouting_items();
        }
        all
    }
}

/// The files of the user in the folder `conf`. They have the format of the original.
pub const TEAMS_FILE: &str = "teams.json";
/// In it are the files with loot settings.
pub const LOOT_FOLDER: &str = "loot";
/// The one that is used at first, without its ending.
// BotsHub.au3: LoadDefaultLootConfiguration
pub const LOOT_FILE: &str = "Default Loot Configuration";

/// The looting leaves so much room for the rewards of quests, and for what is crafted, which is up to five pieces of armor.
pub(crate) const KEPT_FREE_IN_CAMPAIGNS: usize = 6;

impl Choices {
    /// Without teams and consumables, and with the loot settings of the original.
    pub fn new(districts: Districts, mode: Difficulty) -> Self {
        Self {
            districts,
            mode,
            allowed: Allowed::default(),
            general: GeneralOptions::default(),
            teams: Teams::default(),
            own_team: false,
            followers: Vec::new(),
            henchmen: false,
            classes: None,
            loot_file: LOOT_FILE.to_owned(),
            loot: loot::defaults().unwrap_or_default(),
            items: ItemChoices::default(),
            item_rules: inventory::defaults().unwrap_or_default(),
            skill_rules: None,
            known_foes: Arc::default(),
            variant: None,
            scripts: None,
        }
    }

    /// Reads the rules for skills from the folder `skills`. The result says what is wrong in them.
    pub fn read_skill_rules(&mut self, folder: &Path) -> Vec<String> {
        let (rules, problems) = skill_rules::load(folder);
        self.skill_rules = Some(Arc::new(rules)).filter(|rules| !rules.is_empty());
        problems
    }

    /// Reads the teams and the loot settings from the folder `conf`. Without a file, or with one that cannot be read, they are
    /// the defaults: no team, and the loot settings of the original. The result says what could not be read.
    ///
    /// Nothing is sold, salvaged or stored by a file that cannot be read, or that the user chose and that is not there. Items
    /// are still picked up then, as nothing can get lost by that.
    pub fn read_files(&mut self, conf: &Path) -> Vec<String> {
        let mut problems = Vec::new();
        self.teams = Teams::load(&conf.join(TEAMS_FILE)).unwrap_or_else(|error| {
            problems.push(format!("Your own teams are not used: {error}"));
            Teams::default()
        });
        let file = conf.join(LOOT_FOLDER);
        let file = file.join(format!("{}.json", self.loot_file));
        if self.loot_file != LOOT_FILE && !file.exists() {
            problems.push(format!(
                "The loot settings \"{}\" are not there: the default ones say what is picked up, and nothing is sold or stored",
                self.loot_file
            ));
            self.loot = loot::defaults().unwrap_or_default();
            self.item_rules = InventoryRules::default();
            return problems;
        }
        let rules = loot::load(&file).or_else(|error| {
            problems.push(format!("Your own loot settings are not used: {error}"));
            loot::defaults()
        });
        self.loot = rules.unwrap_or_else(|error| {
            problems.push(format!("Nothing is picked up: {error}"));
            LootRules::default()
        });
        self.item_rules = inventory::load(&file).unwrap_or_else(|error| {
            problems.push(format!(
                "Nothing is done with the items in the bags: {error}"
            ));
            InventoryRules::default()
        });
        problems
    }
}

/// Everything a bot file and the user say about the start of a run.
#[derive(Clone, Debug)]
pub struct Setup {
    /// `None`: where the player stands. Then nothing is done that needs an outpost.
    pub start: Option<MapId>,
    pub mode: Difficulty,
    pub districts: Districts,
    faction: Option<Faction>,
    gold: Option<u32>,
    free_slots: usize,
    needs: format::Consumables,
    allowed: Allowed,
    general: GeneralOptions,
    loot: LootRules,
    pub(crate) skill_rules: Option<Arc<RuleBook>>,
    pub(crate) known_foes: Arc<KnownFoes>,
    cleaner: Cleaner,
    pub(crate) party: PartyPlan,
}

impl Setup {
    pub fn new(bot: &Bot, choices: Choices) -> Self {
        Self {
            start: bot.start,
            mode: match bot.mode {
                Mode::User => choices.mode,
                Mode::Normal => Difficulty::Normal,
                Mode::Hard => Difficulty::Hard,
            },
            districts: choices.districts,
            faction: bot.faction.map(Faction::from),
            gold: bot.gold,
            free_slots: bot.free_slots as usize,
            needs: bot.consumables.clone(),
            allowed: choices.allowed,
            general: choices.general,
            cleaner: Cleaner::new(&choices),
            loot: choices.loot,
            skill_rules: choices.skill_rules,
            known_foes: choices.known_foes,
            party: PartyPlan::new(bot, choices.teams)
                .with_team_of_user(choices.own_team && OwnTeam::of(bot) == OwnTeam::Possible)
                .with_followers(choices.followers)
                .with_henchmen(choices.henchmen)
                .with_classes(choices.classes),
        }
    }

    /// [`Error::Refused`] if the character cannot play the bot: another profession, or a required consumable that is missing.
    /// Waits until the map has loaded, but does nothing in the game.
    pub fn check(&self, session: &Session) -> Result<()> {
        wait_loaded(session)?;
        self.party.check_character(session)?;
        self.check_consumables(session)
    }

    fn check_consumables(&self, session: &Session) -> Result<()> {
        let missing = self.consumables().missing(session)?;
        if missing.is_empty() {
            return Ok(());
        }
        Err(Error::Refused(format!(
            "the bot needs items that are not in the bags: {}",
            missing.join(", ")
        )))
    }

    /// Clears the bags if they are too full and the user permits it. [`Error::Refused`] if there still is not enough room.
    ///
    /// The player can be in another town afterwards. [`Self::prepare`] travels back and sets everything up again.
    // BotsHub.au3: RunFarmLoop. With full bags it still plays, and pauses after that run
    pub fn make_room(&self, session: &Session) -> Result<()> {
        // Clearing them travels, and the bot is about the map where the player is
        // AutoExplore.au3: AutoExploreFarm fails if that has happened
        let can_travel = self.start.is_some();
        let free = match can_travel {
            true => self.cleaner.clear(session, self.free_slots)?,
            false => self.cleaner.free(session)?,
        };
        if free < self.free_slots && self.party.is_of_campaign() {
            // The story does not wait for that. What does not fit stays on the ground
            session.warn(format!("There are only {free} free inventory slots"));
        } else if free < self.free_slots {
            let advice = match self.cleaner.may_do_anything() {
                _ if !can_travel => ". Sell or store something first",
                true => "",
                false => ". In the settings you can permit to sell and store items",
            };
            return Err(Error::Refused(format!(
                "the bot needs {} free inventory slots, and there are {free}{advice}",
                self.free_slots
            )));
        }
        // The settings can say that they are stored
        self.check_consumables(session)
    }

    /// What the user wants for every bot. Once in each run, before [`Self::prepare`], so that the bot has the last word.
    pub fn apply_general(&self, session: &Session) -> Result<()> {
        self.general.apply(session)
    }

    /// Hands in faction points if it is time, travels to the outpost of the bot, and gets everything ready there: mode, party,
    /// player, weapons, title and gold. Without an outpost, only what can be done anywhere. Gives where the heroes of the bot are.
    // LuxonMountQinkai.au3: LuxonMountQinkaiFarm, LuxonMountQinkaiSetup
    pub fn prepare(&self, session: &Session) -> Result<Places> {
        if let Some(faction) = self.faction
            && has_to_hand_in(session, faction)?
        {
            match hand_in_faction(
                session,
                faction,
                self.general.faction_points.into(),
                self.districts,
            ) {
                Err(error @ (Error::Stopped | Error::GameClosed)) => return Err(error),
                // The run is still worth it, for as long as there is room for more points
                Err(error) => {
                    session.warn(format!("The faction points were not handed in: {error}"));
                }
                Ok(_) => {}
            }
        }
        let Some(start) = self.start else {
            let places = self.party.take_over(session)?;
            let why = "the build or the size of the party is not what the bot needs, and can only be changed in an outpost";
            return places.ok_or_else(|| Error::Refused(why.into()));
        };
        travel_to(session, start, self.districts)?;
        set_difficulty(session, self.mode)?;
        let places = self.party.set_up(session)?;
        if let Some(gold) = self.gold {
            // The bot may get on without it. If there is not enough, there was a warning already
            match carry_gold(session, gold, Balance::OnlyWithdraw) {
                Err(error @ (Error::Stopped | Error::GameClosed)) => return Err(error),
                Err(error) => session.warn(format!("Gold for the bot: {error}")),
                Ok(_) => {}
            }
        }
        Ok(places)
    }

    /// What the bot uses, as far as the user permits it.
    // Minotaurs.au3, LuxonMountQinkai.au3 and most others: If IsHardmodeEnabled() Then UseConset()
    pub fn consumables(&self) -> Consumables {
        self.consumables_in(self.mode)
    }

    /// The same for a run in this mode.
    pub(crate) fn consumables_in(&self, mode: Difficulty) -> Consumables {
        let need = |permission, is_allowed| match permission {
            Some(Permission::Required) => Some(Need::Required),
            Some(Permission::Allowed) if is_allowed => Some(Need::Allowed),
            _ => None,
        };
        let has_conset = self.allowed.conset && mode == Difficulty::Hard;
        let mut all = self.allowed.consumables();
        if let Some(need) = need(self.needs.conset, has_conset) {
            all = all.conset(need);
        }
        if let Some(need) = need(self.needs.summoning_stone, self.allowed.summoning_stone) {
            all = all.summoning_stone(need);
        }
        if let Some(need) = need(self.needs.morale, self.allowed.other) {
            all = all.morale(need);
        }
        for (item, permission) in &self.needs.items {
            if let Some(need) = need(Some(*permission), self.allowed.other) {
                all = all.item(*item, need);
            }
        }
        all
    }

    fn kept_free(&self) -> usize {
        match self.party.is_of_campaign() {
            true => KEPT_FREE_IN_CAMPAIGNS,
            false => 0,
        }
    }

    /// One for the whole run.
    pub fn looter(&self) -> Looter {
        Looter::new(self.loot.clone()).keep_free(self.kept_free())
    }
}

/// Writes into the log how the skills of the player will be used. Nothing if there are no rules for them.
pub(crate) fn tell_skill_rules(session: &Session, rules: Option<&Arc<RuleBook>>) -> Result<()> {
    let Some(rules) = rules else {
        return Ok(());
    };
    match tactics::overview(session, rules) {
        Ok(lines) if lines.is_empty() => {
            session.info("No rules for the skills of this profession: they are used from 1 to 8");
        }
        Ok(lines) => {
            session.info("The skills are used by the rules in the folder \"skills\":");
            lines.into_iter().for_each(|line| session.info(line));
        }
        Err(error @ (Error::Stopped | Error::GameClosed)) => return Err(error),
        Err(error) => session.warn(format!("The rules of the skills cannot be shown: {error}")),
    }
    Ok(())
}

/// Uses what is due. An item that cannot be used does not end the run.
pub fn keep_up(consumables: &mut Consumables, session: &Session) -> Result<()> {
    unless_over(session, consumables.keep_up(session))
}

/// The same, but only for what the user wants in every bot.
pub fn keep_up_always(consumables: &mut Consumables, session: &Session) -> Result<()> {
    unless_over(session, consumables.keep_up_always(session))
}

fn unless_over(session: &Session, result: Result<()>) -> Result<()> {
    match result {
        Err(error @ (Error::Stopped | Error::Interrupted | Error::GameClosed)) => Err(error),
        Err(error) => {
            session.warn(error.to_string());
            Ok(())
        }
        Ok(()) => Ok(()),
    }
}
