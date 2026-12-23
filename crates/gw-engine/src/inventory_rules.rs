//! What the user wants to happen with the items in the bags.
//!
//! Selling and salvaging cannot be undone. So an item is only sold or salvaged if all that speaks for it is known: whatever
//! cannot be read or told is a reason to keep it.

use std::collections::HashSet;
use std::fmt::{self, Display, Formatter};

use gw_api::item_stats::{
    highest_damage, is_perfect_for_requirement, is_perfect_with_low_requirement, requirement,
    weapon_name,
};
use gw_api::trade::batch;
use gw_core::{Item, ItemId, ModelId};
use gw_data::item_kinds::worth::{
    BONE_TROPHIES, DUST_TROPHIES, FEATHER_TROPHIES, FIBER_TROPHIES, MAJOR_ALCOHOLS, MINOR_ALCOHOLS,
    NICHOLAS_ITEMS, RARE_MATERIAL_TROPHIES, RARE_SKINS, SUPERIOR_ALCOHOLS, ULTRA_RARE_WEAPONS,
};
use gw_data::item_kinds::{
    ALCOHOLS, BASIC_MATERIALS, BLUE_SCROLLS, ELITE_TOMES, FARMED_TROPHIES, FESTIVAL_DROPS,
    GOLD_SCROLLS, KEYS, NamedKind, RARE_MATERIALS, REWARD_TROPHIES, TOMES, TROPHIES,
};
use gw_data::{ITEM_TYPES, ITEMS};
use serde::{Deserialize, Serialize};

use crate::loot_rules::{dye_name, is_consumable, rarity_name};
use crate::upgrades::{KeptUpgrades, Worth, has_perfect_mods};

/// What is done with an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Identify,
    /// All pieces of it, for materials.
    Salvage,
    /// Materials, in portions of ten or one.
    SellToTrader,
    SellToMerchant,
    /// In the storage chest.
    Store,
}

/// Which items the user wants to have identified.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Identified {
    /// By the settings.
    Ticked,
    /// All that could have something of worth in them.
    // Utils-Storage.au3: IdentifyAllLootItems
    All,
}

/// The answer to whether something should be done with an item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Yes,
    /// The user has not asked for it, or it is not possible with such an item.
    No,
    /// The user wants it with items like this, but not with this one.
    Keep(Reason),
}

/// Why an item is kept, although others like it are sold or salvaged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    /// Something about it could not be read, or makes no sense.
    Unclear(String),
    Equipped,
    Customised,
    NotIdentified,
    /// It has this in it.
    Upgrade(String),
    RareWeapon,
    GoodNumbers,
    /// It is needed for something, or gives something rare.
    Useful,
}

impl Display for Reason {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        match self {
            Self::Unclear(what) => write!(f, "not sure: {what}"),
            Self::Equipped => write!(f, "it is equipped"),
            Self::Customised => write!(f, "it is customised"),
            Self::NotIdentified => write!(f, "it is not identified"),
            Self::Upgrade(name) => write!(f, "it has {name}"),
            Self::RareWeapon => write!(f, "it is a rare weapon"),
            Self::GoodNumbers => write!(f, "its numbers are very good"),
            Self::Useful => write!(f, "it is of use"),
        }
    }
}

/// What will be done with an item, or why nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    Do(Action),
    Keep(Reason),
    /// No setting is about it.
    Leave,
}

/// What may be done with items at all, whatever the settings say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Permitted {
    /// Kits for it are bought if none is left.
    pub identify: bool,
    /// Same here.
    pub salvage: bool,
    /// Also to buy what the settings want.
    pub sell: bool,
    /// Items and gold.
    pub store: bool,
}

impl Permitted {
    pub const ALL: Self = Self {
        identify: true,
        salvage: true,
        sell: true,
        store: true,
    };

    pub fn is_anything(self) -> bool {
        self != Self::default()
    }

    /// The names of the settings that are about something permitted.
    fn covers(self, setting: &str) -> bool {
        let starts = |section: &str| setting.starts_with(section);
        !(starts("Identify ") && !self.identify
            || starts("Salvage ") && !self.salvage
            || (starts("Sell ") || starts("Buy ")) && !self.sell
            || starts("Store ") && !self.store)
    }
}

/// The settings of the user, by the names of the original.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InventoryRules {
    ticked: HashSet<String>,
    /// All names there are, ticked or not.
    known: HashSet<String>,
    kept: KeptUpgrades,
    permitted: Permitted,
}

const KEEP: &str = "Keep components.";
const STORE_UNIDENTIFIED: &str = "Store items.Unidentified gold items";
const LOW_REQUIREMENT_TYPES: [&str; 6] = ["Sword", "Focus", "Shield", "Dagger", "Scythe", "Spear"];
const OLD_TYPES: [&str; 3] = ["Shield", "Focus", "Wand"];
/// Trophies are only stored as a full stack.
// Utils-Storage.au3: DefaultShouldStoreItem
const FULL_STACK: u32 = 250;

fn is(item: &Item, name: &str) -> bool {
    ITEMS.id(name) == Some(item.model)
}

fn is_type(item: &Item, names: &[&str]) -> bool {
    let mut names = names.iter();
    names.any(|name| ITEM_TYPES.id(name).is_some_and(|kind| kind.0 == item.kind))
}

/// Without trophies that have such an ID, but are something else.
// Utils-Storage.au3: IsTrophy, which only asks for the ID
fn is_trophy(item: &Item) -> bool {
    TROPHIES.holds(item.model) || REWARD_TROPHIES.holds(item.model)
}

pub(crate) fn is_trophy_or_material(item: &Item) -> bool {
    is_type(item, &["TYPE_MATERIAL"]) || weapon_name(item).is_none() && is_trophy(item)
}

/// The group in the settings and the name of a material.
// Utils-Storage.au3: IsBasicMaterial, IsRareMaterial
fn material(item: &Item) -> Option<(&'static str, &'static str)> {
    if !is_type(item, &["TYPE_MATERIAL"]) {
        return None;
    }
    let (group, names): (_, &NamedKind) = if item.interaction & Item::BASIC_MATERIAL != 0 {
        ("Basic Materials", &BASIC_MATERIALS)
    } else {
        ("Rare Materials", &RARE_MATERIALS)
    };
    Some((group, names.name(item.model)?))
}

/// Reasons that are true for every item.
fn never(item: &Item) -> Option<Reason> {
    let unclear = |what: &str| Some(Reason::Unclear(what.to_owned()));
    if item.id == ItemId(0) || item.model == ModelId(0) || item.quantity == 0 {
        unclear("it could not be read as a whole")
    } else if item.equipped > 0 {
        Some(Reason::Equipped)
    } else if item.is_customised {
        Some(Reason::Customised)
    } else if rarity_name(item).is_none() {
        unclear("its rarity is not known")
    } else {
        None
    }
}

impl InventoryRules {
    /// Each name is what the original has, with dots between the levels: `Sell items.Keys`,
    /// `Keep components.Armor upgrades.All.Runes.Vitae`. What is missing is not done.
    pub fn new(settings: impl IntoIterator<Item = (String, bool)>) -> Self {
        let mut rules = Self {
            permitted: Permitted::ALL,
            ..Self::default()
        };
        let mut unticked = HashSet::new();
        for (name, is_ticked) in settings {
            if is_ticked {
                rules.ticked.insert(name.clone());
            } else {
                unticked.insert(name.clone());
            }
            rules.known.insert(name);
        }
        // With both, as from an old and a new name for the same, nothing is lost
        let is_final = |name: &str| name.starts_with("Sell ") || name.starts_with("Salvage ");
        let is_clear = |name: &String| !(is_final(name) && unticked.contains(name));
        rules.ticked.retain(is_clear);
        let mut kept: Vec<_> = rules.ticked.iter().collect();
        kept.sort();
        let kept = kept.into_iter().filter_map(|name| name.strip_prefix(KEEP));
        rules.kept = KeptUpgrades::new(kept);
        rules
    }

    /// The same settings, without what is not permitted.
    pub fn permit(mut self, permitted: Permitted) -> Self {
        if !permitted.salvage {
            // It stays: someone who wants its materials does not want it sold instead
            let salvaged = self.ticked.iter();
            let salvaged: HashSet<_> = salvaged
                .filter_map(|name| Some(format!("Sell {}", name.strip_prefix("Salvage ")?)))
                .collect();
            self.ticked.retain(|name| !salvaged.contains(name));
        }
        self.ticked.retain(|name| permitted.covers(name));
        self.permitted = permitted;
        self
    }

    pub fn permitted(&self) -> Permitted {
        self.permitted
    }

    /// Whether this very setting is ticked.
    pub fn has(&self, name: &str) -> bool {
        self.ticked.contains(name)
    }

    /// Whether anything below this level is ticked.
    // BotsHub.au3: IsAnyChecked
    pub fn has_any(&self, group: &str) -> bool {
        let mut names = self.ticked.iter();
        names.any(|name| {
            let rest = name.strip_prefix(group);
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        })
    }

    /// The first thing that will happen to an item before a run. After it has been identified, it has to be asked again.
    ///
    /// With `All`, unidentified golds are not put away first.
    // Utils-Storage.au3: InventoryManagementBeforeRun
    pub fn decide(&self, item: &Item, identified: Identified) -> Decision {
        if identified == Identified::Ticked && self.stores_unidentified(item) {
            return Decision::Do(Action::Store);
        }
        if self.identifies(item, identified) {
            return Decision::Do(Action::Identify);
        }
        let mut reason = None;
        let mut asks = |answer: Answer| match answer {
            Answer::Yes => true,
            Answer::No => false,
            Answer::Keep(why) => {
                reason.get_or_insert(why);
                false
            }
        };
        let action = if asks(self.salvages(item)) {
            Some(Action::Salvage)
        } else if asks(self.trades(item)) {
            Some(Action::SellToTrader)
        } else if asks(self.sells(item)) {
            Some(Action::SellToMerchant)
        } else if self.stores(item) {
            Some(Action::Store)
        } else {
            None
        };
        match (action, reason) {
            (Some(action), _) => Decision::Do(action),
            (None, Some(reason)) => Decision::Keep(reason),
            (None, None) => Decision::Leave,
        }
    }

    // Utils-Storage.au3: ShouldStoreUnidentifiedGoldItem
    pub fn stores_unidentified(&self, item: &Item) -> bool {
        self.has(STORE_UNIDENTIFIED)
            && never(item).is_none()
            && rarity_name(item) == Some("Gold")
            && !item.is_identified()
            && !GOLD_SCROLLS.holds(item.model)
            && !is_type(item, &["TYPE_ARMOR_SALVAGE"])
    }

    /// Asks only for items that can be identified: weapons and armour for salvage.
    // Utils-Storage.au3: IdentifyItems, IdentifyAllLootItems. They try it with every item, such as a gold scroll
    pub fn identifies(&self, item: &Item, which: Identified) -> bool {
        let is_armour = is_type(item, &["TYPE_ARMOR_SALVAGE"]);
        let can_be = is_armour || weapon_name(item).is_some();
        if !self.permitted.identify || !can_be || item.is_identified() || never(item).is_some() {
            return false;
        }
        let Some(rarity) = rarity_name(item) else {
            return false;
        };
        match which {
            // The game has nothing to find out about green ones either
            Identified::All => !matches!(rarity, "White" | "Green"),
            Identified::Ticked => {
                self.has(&format!("Identify items.{rarity}"))
                    || is_armour
                        && rarity == "Gold"
                        && self.has("Identify items.Gold armor salvageables")
            }
        }
    }

    /// Whether the setting for a weapon is ticked in this section.
    // Utils-Storage.au3: CheckSalvageWeapon, CheckSellWeapon, CheckStoreWeapon
    fn has_weapon(&self, section: &str, item: &Item) -> bool {
        let (Some(rarity), Some(weapon)) = (rarity_name(item), weapon_name(item)) else {
            return false;
        };
        let needs = requirement(item);
        let group = "Weapons and offhands";
        self.has(&format!("{section}.{group}.{rarity}.{weapon}.Req {needs}"))
    }

    // Utils-Storage.au3: DefaultShouldSalvageItem
    pub fn salvages(&self, item: &Item) -> Answer {
        const SECTION: &str = "Salvage items";
        if !self.has_any(SECTION) || rarity_name(item) == Some("Green") {
            return Answer::No;
        }
        let is_wanted = if weapon_name(item).is_some() {
            self.has_weapon(SECTION, item)
        } else if is_type(item, &["TYPE_ARMOR_SALVAGE"]) {
            self.has_in("Salvage items.Armor salvageables", rarity_name(item))
        } else if is_trophy(item) {
            // SalvageItems leaves out all trophies then, although this setting is not about all of them
            self.has_any("Salvage items.Trophies") && self.salvages_trophy(item)
        } else if let Some(("Rare Materials", name)) = material(item) {
            self.has_in("Salvage items.Rare Materials", Some(name))
        } else {
            false
        };
        if !is_wanted {
            return Answer::No;
        }
        // The original asks this only for weapons, and leaves it to the game otherwise
        if !item.has_materials {
            return Answer::No;
        }
        self.unless_worth_keeping(item, false)
    }

    // Utils-Storage.au3: DefaultShouldSalvageItem
    fn salvages_trophy(&self, item: &Item) -> bool {
        let model = item.model;
        if let Some(name) = FARMED_TROPHIES.name(model) {
            return self.has_in("Salvage items.Trophies", Some(name));
        }
        let gives_much = [
            &FEATHER_TROPHIES,
            &DUST_TROPHIES,
            &BONE_TROPHIES,
            &FIBER_TROPHIES,
        ];
        !NICHOLAS_ITEMS.holds(model)
            && !RARE_MATERIAL_TROPHIES.holds(model)
            && gives_much.iter().any(|kind| kind.holds(model))
    }

    /// Materials for a trader, if there are enough for one portion. None that are to be salvaged.
    // Utils-Storage.au3: DefaultShouldSellBasicMaterial, DefaultShouldSellRareMaterial
    pub fn trades(&self, item: &Item) -> Answer {
        let Some((group, name)) = material(item) else {
            return Answer::No;
        };
        let is_wanted = self.has_in(&format!("Sell items.{group}"), Some(name));
        if !is_wanted || item.quantity < batch(item) || self.salvages(item) == Answer::Yes {
            return Answer::No;
        }
        never(item).map_or(Answer::Yes, Answer::Keep)
    }

    /// For a merchant. An item that is to be salvaged is not sold, even if both are ticked.
    // Utils-Storage.au3: DefaultShouldSellItem
    pub fn sells(&self, item: &Item) -> Answer {
        const SECTION: &str = "Sell items";
        let rarity = rarity_name(item);
        if !self.has_any(SECTION) || item.value == 0 || rarity == Some("Green") {
            return Answer::No;
        }
        let model = item.model;
        let is_wanted = if weapon_name(item).is_some() {
            self.has_weapon(SECTION, item)
        } else if is_type(item, &["TYPE_ARMOR_SALVAGE"]) {
            self.has_in("Sell items.Armor salvageables", rarity)
        } else if is_trophy(item) {
            if let Some(name) = FARMED_TROPHIES.name(model) {
                self.has_in("Sell items.Trophies", Some(name))
            } else {
                return self.sells_other_trophy(item);
            }
        } else if BLUE_SCROLLS.holds(model) {
            self.has("Sell items.Scrolls.Blue")
        } else if let Some(name) = GOLD_SCROLLS.name(model) {
            self.has_scroll(SECTION, name)
        } else if KEYS.holds(model) {
            self.has("Sell items.Keys")
        } else {
            false
        };
        if !is_wanted {
            return Answer::No;
        }
        if self.salvages(item) == Answer::Yes {
            return Answer::No;
        }
        self.unless_worth_keeping(item, true)
    }

    /// Trophies without a setting of their own are sold if anything at all is, except those that are of use.
    fn sells_other_trophy(&self, item: &Item) -> Answer {
        let model = item.model;
        let of_use = [
            &NICHOLAS_ITEMS,
            &RARE_MATERIAL_TROPHIES,
            &FEATHER_TROPHIES,
            &DUST_TROPHIES,
            &BONE_TROPHIES,
            &FIBER_TROPHIES,
            // The original would sell these: rewards such as an Armbrace of Truth
            &REWARD_TROPHIES,
        ];
        if of_use.iter().any(|kind| kind.holds(model)) {
            return Answer::Keep(Reason::Useful);
        }
        self.unless_worth_keeping(item, true)
    }

    /// `Yes` unless something about this one item speaks against losing it.
    fn unless_worth_keeping(&self, item: &Item, is_sale: bool) -> Answer {
        let reason = never(item)
            .or_else(|| wrong_type(item))
            .or_else(|| self.worth_of(item, is_sale));
        reason.map_or(Answer::Yes, Answer::Keep)
    }

    fn worth_of(&self, item: &Item, is_sale: bool) -> Option<Reason> {
        let is_weapon = weapon_name(item).is_some();
        if !is_weapon && !is_type(item, &["TYPE_ARMOR_SALVAGE"]) {
            return None;
        }
        if is_weapon && item.mods.is_empty() {
            return Some(Reason::Unclear("it has no modifiers".into()));
        }
        let rarity = rarity_name(item);
        // Nothing can be in these
        if rarity == Some("White") && (is_weapon || is_sale) {
            return None;
        }
        // The settings of the original have only these
        if !matches!(rarity, Some("White" | "Blue" | "Purple" | "Gold")) {
            return Some(Reason::Unclear("its rarity is not one of the usual".into()));
        }
        if !item.is_identified() {
            return Some(Reason::NotIdentified);
        }
        if item.mods.is_empty() {
            return Some(Reason::Unclear("it has no modifiers".into()));
        }
        if is_weapon && ULTRA_RARE_WEAPONS.holds(item.model) {
            return Some(Reason::RareWeapon);
        }
        if !self.known.iter().any(|name| name.starts_with(KEEP)) {
            let what = "there are no settings for what is to be kept";
            return Some(Reason::Unclear(what.to_owned()));
        }
        match self.kept.worth(item) {
            Worth::Valuable(name) => return Some(Reason::Upgrade(name)),
            Worth::Unsure(why) => return Some(Reason::Unclear(why)),
            Worth::Nothing => {}
        }
        if !is_weapon {
            return None;
        }
        if highest_damage(item) == 0 {
            let what = "its damage, energy or armour cannot be read";
            return Some(Reason::Unclear(what.to_owned()));
        }
        has_good_numbers(item).then_some(Reason::GoodNumbers)
    }

    // Utils-Storage.au3: DefaultShouldStoreItem. Nothing is lost here, so what is wanted is enough
    pub fn stores(&self, item: &Item) -> bool {
        const SECTION: &str = "Store items";
        // Where the original asks only for weapons whether they are equipped
        if !self.has_any(SECTION) || never(item).is_some() {
            return false;
        }
        let model = item.model;
        if weapon_name(item).is_some() {
            let is_odd = matches!(rarity_name(item), Some("Gray" | "Red"));
            !is_odd && self.has_weapon(SECTION, item)
        } else if is_type(item, &["TYPE_ARMOR_SALVAGE"]) {
            self.has_in("Store items.Armor salvageables", rarity_name(item))
        } else if ALCOHOLS.holds(model) {
            let name = if MINOR_ALCOHOLS.holds(model) {
                Some("Minor (1pt)")
            } else if MAJOR_ALCOHOLS.holds(model) {
                Some("Major (3pt)")
            } else if SUPERIOR_ALCOHOLS.holds(model) {
                Some("Superior (50pt)")
            } else {
                None
            };
            self.has_in("Store items.Alcohols", name)
        } else if is_any_consumable(model) {
            self.has("Store items.Consumables")
        } else if let Some(name) = FESTIVAL_DROPS.name(model) {
            self.has_in("Store items.Festival Items", Some(name))
        } else if is_trophy(item) && !is_type(item, &["TYPE_MATERIAL"]) {
            match FARMED_TROPHIES.name(model) {
                Some(name) => self.has_in("Store items.Trophies", Some(name)),
                None => item.quantity == FULL_STACK,
            }
        } else if let Some((group, name)) = material(item) {
            self.has_in(&format!("Store items.{group}"), Some(name))
        } else if let Some(name) = TOMES.name(model) {
            self.has_in("Store items.Tomes.Normal", Some(name))
        } else if let Some(name) = ELITE_TOMES.name(model) {
            self.has_in("Store items.Tomes.Elite", Some(name))
        } else if let Some(name) = GOLD_SCROLLS.name(model) {
            self.has_scroll(SECTION, name)
        } else if BLUE_SCROLLS.holds(model) {
            self.has("Store items.Scrolls.Blue")
        } else if KEYS.holds(model) {
            self.has("Store items.Keys")
        } else if is(item, "DYES") {
            self.has_in("Store items.Dyes", dye_name(item))
        } else {
            false
        }
    }

    fn has_in(&self, group: &str, name: Option<&str>) -> bool {
        name.is_some_and(|name| self.has(&format!("{group}.{name}")))
    }

    fn has_scroll(&self, section: &str, name: &str) -> bool {
        let own = format!("{section}.Scrolls.Gold.{name}");
        if self.known.contains(&own) {
            return self.has(&own);
        }
        self.has(&format!("{section}.Scrolls.Gold.Other gold scrolls"))
    }
}

/// Some items share an ID with others. If the ID says one thing and the type another, it is not sure what it is.
fn wrong_type(item: &Item) -> Option<Reason> {
    let model = item.model;
    let types: &[&str] = if weapon_name(item).is_some() || is_type(item, &["TYPE_ARMOR_SALVAGE"]) {
        return None;
    } else if is_trophy(item) {
        &["TYPE_TROPHY", "TYPE_TROPHY_2"]
    } else if BLUE_SCROLLS.holds(model) || GOLD_SCROLLS.holds(model) {
        &["TYPE_SCROLL"]
    } else if KEYS.holds(model) {
        &["TYPE_KEY"]
    } else {
        &["TYPE_MATERIAL"]
    };
    let what = "its ID and its type do not belong together";
    (!is_type(item, types)).then(|| Reason::Unclear(what.to_owned()))
}

// Utils-Storage.au3: IsConsumable, with those that IsFestive and IsTownSweet have too
pub(crate) fn is_any_consumable(model: ModelId) -> bool {
    use gw_data::item_kinds::{FESTIVE, PARTY_TONICS, TOWN_SWEETS};
    let others = [&FESTIVE, &PARTY_TONICS, &TOWN_SWEETS];
    is_consumable(model) || others.iter().any(|kind| kind.holds(model))
}

/// The part of the rules for weapons that looks at their numbers, for identified ones that are not white.
// Utils-Storage.au3: ShouldKeepWeapon
fn has_good_numbers(item: &Item) -> bool {
    if !is_perfect_for_requirement(item) {
        return false;
    }
    let is_one_of = |types: &[&str]| weapon_name(item).is_some_and(|name| types.contains(&name));
    let is_rare = RARE_SKINS.holds(item.model);
    let needs = requirement(item);
    if item.is_inscribable() {
        return is_perfect_with_low_requirement(item) && is_one_of(&LOW_REQUIREMENT_TYPES)
            || needs == 9 && is_rare;
    }
    // Low requirements only need perfect mods
    (needs < 9 || is_rare || is_one_of(&OLD_TYPES)) && has_perfect_mods(item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gw_data::MODS;

    // GWA2_ID_Items.au3: region Item Type IDs, and the rarities
    const SALVAGE: u32 = 0;
    const MATERIAL: u32 = 11;
    const KEY: u32 = 18;
    const SHIELD: u32 = 24;
    const HAMMER: u32 = 15;
    const SWORD: u32 = 27;
    const TROPHY: u32 = 30;
    const SCROLL: u32 = 31;
    const WHITE: u32 = 2621;
    const BLUE: u32 = 2623;
    const GOLD: u32 = 2624;
    const PURPLE: u32 = 2626;
    const GREEN: u32 = 2627;

    const ALL: Identified = Identified::All;
    const TICKED: Identified = Identified::Ticked;

    /// With one setting for what is kept that is not ticked, as every file has them.
    fn rules(ticked: &[&str]) -> InventoryRules {
        let ticked = ticked.iter().map(|name| ((*name).to_owned(), true));
        let rune = "Keep components.Armor upgrades.All.Runes.Clarity".to_owned();
        InventoryRules::new(ticked.chain([(rune, false)]))
    }

    fn item(name: &str, kind: u32) -> Item {
        let mut item = Item::new(ItemId(1), ITEMS.id(name).unwrap());
        (item.kind, item.rarity, item.value) = (kind, Some(WHITE), 10);
        item.has_materials = true;
        item
    }

    /// An identified weapon of no special model, with this highest damage and the best lowest one of a sword: 15.
    fn weapon(kind: u32, rarity: u32, needs: u8, highest: u8) -> Item {
        let mut weapon = Item::new(ItemId(1), ModelId(1));
        (weapon.kind, weapon.rarity, weapon.value) = (kind, Some(rarity), 100);
        weapon.has_materials = true;
        weapon.interaction = Item::IDENTIFIED | Item::INSCRIBABLE;
        let mods = [
            [needs, 0, 0x98, 0x27],
            [15, highest, 0xA8, 0xA7],
            [0, 0, 0, 0],
        ];
        weapon.mods = mods.concat();
        weapon
    }

    fn armour(rarity: u32) -> Item {
        let mut armour = Item::new(ItemId(1), ModelId(1));
        (armour.kind, armour.rarity, armour.value) = (SALVAGE, Some(rarity), 50);
        armour.interaction = Item::IDENTIFIED;
        armour.has_materials = true;
        armour.mods = vec![0; 8];
        armour
    }

    const SELL_SWORD: &str = "Sell items.Weapons and offhands.Gold.Sword.Req 9";
    const SALVAGE_SWORD: &str = "Salvage items.Weapons and offhands.Gold.Sword.Req 9";

    #[test]
    fn a_weapon_is_sold_or_salvaged_by_its_own_setting() {
        let sword = weapon(SWORD, GOLD, 9, 21);
        assert_eq!(rules(&[SELL_SWORD]).sells(&sword), Answer::Yes);
        assert_eq!(rules(&[SALVAGE_SWORD]).salvages(&sword), Answer::Yes);
        let rules = rules(&[SELL_SWORD, SALVAGE_SWORD]);
        // Both are ticked: what is to be salvaged is not sold
        assert_eq!(rules.sells(&sword), Answer::No);
        let others = [
            weapon(SWORD, GOLD, 10, 21),
            weapon(SWORD, PURPLE, 9, 21),
            weapon(SWORD, GREEN, 9, 21),
            weapon(SHIELD, GOLD, 9, 21),
        ];
        for other in others {
            assert_eq!(rules.salvages(&other), Answer::No);
            assert_eq!(rules.sells(&other), Answer::No);
        }
    }

    #[test]
    fn what_is_worn_customised_or_unclear_is_never_touched() {
        type Change = fn(&mut Item);
        let changes: [(Change, &str); 8] = [
            (|item| item.equipped = 1, "equipped"),
            (|item| item.is_customised = true, "customised"),
            (
                |item| item.interaction = Item::INSCRIBABLE,
                "not identified",
            ),
            (|item| item.rarity = None, "rarity"),
            (|item| item.rarity = Some(4711), "rarity"),
            (|item| item.id = ItemId(0), "read"),
            (|item| item.mods.clear(), "modifiers"),
            // The damage is not found
            (|item| item.mods[6] = 0, "damage"),
        ];
        let ticked = ["Store items.Keys", SELL_SWORD, SALVAGE_SWORD];
        for (change, why) in changes {
            let mut sword = weapon(SWORD, GOLD, 9, 21);
            change(&mut sword);
            for ticked in [&ticked[..2], &ticked[2..]] {
                let rules = rules(ticked);
                for answer in [rules.sells(&sword), rules.salvages(&sword)] {
                    assert_ne!(answer, Answer::Yes, "{why}");
                    if let Answer::Keep(reason) = answer {
                        assert!(reason.to_string().contains(why), "{reason}");
                    }
                }
            }
        }
    }

    #[test]
    fn without_settings_for_what_is_kept_nothing_with_upgrades_is_lost() {
        let rules = InventoryRules::new([
            (SELL_SWORD.to_owned(), true),
            ("Sell items.Armor salvageables.Gold".to_owned(), true),
        ]);
        for item in [weapon(SWORD, GOLD, 9, 21), armour(GOLD)] {
            assert!(matches!(
                rules.sells(&item),
                Answer::Keep(Reason::Unclear(_))
            ));
        }
    }

    // Utils-Storage.au3: ShouldKeepWeapon
    #[test]
    fn good_weapons_are_kept() {
        let rules = rules(&[
            "Sell items.Weapons and offhands.Gold.Sword.Req 8",
            SELL_SWORD,
            "Sell items.Weapons and offhands.Gold.Hammer.Req 8",
            "Sell items.Weapons and offhands.White.Sword.Req 8",
        ]);
        let good = Answer::Keep(Reason::GoodNumbers);
        // Perfect with a low requirement, but only for some types
        assert_eq!(rules.sells(&weapon(SWORD, GOLD, 8, 22)), good);
        let mut hammer = weapon(HAMMER, GOLD, 8, 34);
        hammer.mods[4] = 18;
        assert_eq!(rules.sells(&hammer), Answer::Yes);
        assert_eq!(rules.sells(&weapon(SWORD, GOLD, 9, 22)), Answer::Yes);
        // White ones never are
        assert_eq!(rules.sells(&weapon(SWORD, WHITE, 8, 22)), Answer::Yes);
        // A rare skin with 9
        let mut rare = weapon(SWORD, GOLD, 9, 22);
        rare.model = RARE_SKINS
            .models()
            .find(|model| !ULTRA_RARE_WEAPONS.holds(*model))
            .unwrap();
        assert_eq!(rules.sells(&rare), good);
        rare.mods[5] = 21;
        assert_eq!(rules.sells(&rare), Answer::Yes);
        rare.model = ULTRA_RARE_WEAPONS.models().next().unwrap();
        assert_eq!(rules.sells(&rare), Answer::Keep(Reason::RareWeapon));
    }

    #[test]
    fn old_weapons_are_kept_with_perfect_mods() {
        let rules = rules(&[
            "Sell items.Weapons and offhands.Gold.Sword.Req 8",
            SELL_SWORD,
            "Sell items.Weapons and offhands.Gold.Shield.Req 9",
        ]);
        let old = |mut weapon: Item, mods: &[[u8; 4]]| {
            weapon.interaction = Item::IDENTIFIED;
            weapon.mods.splice(..0, mods.concat());
            weapon
        };
        // STRUCT_INSCRIPTION_I_HAVE_THE_POWER, 0500D822
        let mods = [[0x05, 0x00, 0xD8, 0x22]];
        let good = Answer::Keep(Reason::GoodNumbers);
        assert_eq!(rules.sells(&old(weapon(SWORD, GOLD, 8, 22), &mods)), good);
        assert_eq!(
            rules.sells(&old(weapon(SWORD, GOLD, 8, 22), &[])),
            Answer::Yes
        );
        // With 9, only shields and rare skins
        assert_eq!(
            rules.sells(&old(weapon(SWORD, GOLD, 9, 22), &mods)),
            Answer::Yes
        );
        let mut shield = weapon(SHIELD, GOLD, 9, 0);
        shield.mods[4..8].copy_from_slice(&[0, 16, 0xB8, 0xA7]);
        // STRUCT_MOD_OF_DEVOTION and STRUCT_INHERENT_OF_FIRE_MAGIC, which has a digit too much in the source
        let devotion = MODS.id("STRUCT_MOD_OF_DEVOTION").unwrap().0;
        let byte = |at: usize| u8::from_str_radix(&devotion[at..at + 2], 16).unwrap();
        let devotion = [byte(0), byte(2), byte(4), byte(6)];
        let two = [devotion, [0x14, 0x0A, 0x18, 0x24]];
        assert_eq!(rules.sells(&old(shield.clone(), &two[..1])), Answer::Yes);
        assert_eq!(rules.sells(&old(shield, &two)), good);
    }

    #[test]
    fn armour_goes_unless_a_kept_rune_is_in_it() {
        let rules = rules(&[
            "Sell items.Armor salvageables.Gold",
            "Keep components.Armor upgrades.Mesmer.Runes.Superior Domination Magic",
        ]);
        let mut armour = armour(GOLD);
        assert_eq!(rules.sells(&armour), Answer::Yes);
        // 0302E8217701
        armour.mods = vec![0, 0, 0, 0, 0x03, 0x02, 0xE8, 0x21, 0x77, 0x01, 0, 0];
        assert!(matches!(
            rules.sells(&armour),
            Answer::Keep(Reason::Upgrade(_))
        ));
        armour.interaction = 0;
        assert_eq!(rules.sells(&armour), Answer::Keep(Reason::NotIdentified));
    }

    #[test]
    fn trophies_without_a_setting_are_sold_unless_they_are_of_use() {
        let rules = rules(&["Sell items.Keys"]);
        // One that no list names
        let is_plain = |model: &ModelId| {
            let lists = [
                &NICHOLAS_ITEMS,
                &RARE_MATERIAL_TROPHIES,
                &FEATHER_TROPHIES,
                &DUST_TROPHIES,
                &BONE_TROPHIES,
                &FIBER_TROPHIES,
                &REWARD_TROPHIES,
            ];
            !FARMED_TROPHIES.holds(*model) && !lists.iter().any(|list| list.holds(*model))
        };
        let mut plain = item("LOCKPICK", TROPHY);
        plain.model = TROPHIES.models().find(is_plain).unwrap();
        assert_eq!(rules.sells(&plain), Answer::Yes);
        // The same ID on something else
        plain.kind = MATERIAL;
        assert!(matches!(
            rules.sells(&plain),
            Answer::Keep(Reason::Unclear(_))
        ));

        let useful = Answer::Keep(Reason::Useful);
        for list in [&NICHOLAS_ITEMS, &FEATHER_TROPHIES, &REWARD_TROPHIES] {
            let mut trophy = item("LOCKPICK", TROPHY);
            let mut models = list.models().filter(|model| {
                (TROPHIES.holds(*model) || REWARD_TROPHIES.holds(*model))
                    && !FARMED_TROPHIES.holds(*model)
            });
            trophy.model = models.next().unwrap();
            assert_eq!(rules.sells(&trophy), useful);
        }
        // One with a setting, and nothing sold at all
        assert_eq!(rules.sells(&item("GLACIAL_STONE", TROPHY)), Answer::No);
        plain.kind = TROPHY;
        assert_eq!(super::InventoryRules::default().sells(&plain), Answer::No);
    }

    #[test]
    fn some_trophies_are_salvaged_once_any_is_ticked() {
        let mut feather = item("LOCKPICK", TROPHY);
        let models = FEATHER_TROPHIES.models().filter(|model| {
            TROPHIES.holds(*model)
                && !NICHOLAS_ITEMS.holds(*model)
                && !RARE_MATERIAL_TROPHIES.holds(*model)
        });
        feather.model = models.last().unwrap();
        let ticked = rules(&["Salvage items.Trophies.Skale Fin"]);
        assert_eq!(ticked.salvages(&feather), Answer::Yes);
        let other = rules(&["Salvage items.Rare Materials.Ruby"]);
        assert_eq!(other.salvages(&feather), Answer::No);
        feather.has_materials = false;
        assert_eq!(ticked.salvages(&feather), Answer::No);
    }

    #[test]
    fn materials_go_to_the_trader_in_whole_portions() {
        let rules = rules(&[
            "Sell items.Basic Materials.Bone",
            "Sell items.Rare Materials.Ruby",
        ]);
        let mut bones = item("BONE", MATERIAL);
        (bones.interaction, bones.quantity) = (Item::BASIC_MATERIAL, 10);
        assert_eq!(rules.trades(&bones), Answer::Yes);
        bones.quantity = 9;
        assert_eq!(rules.trades(&bones), Answer::No);
        assert_eq!(rules.trades(&item("RUBY", MATERIAL)), Answer::Yes);
        assert_eq!(rules.trades(&item("SAPPHIRE", MATERIAL)), Answer::No);
        // A shield with the ID of a material
        assert_eq!(rules.trades(&item("RUBY", SHIELD)), Answer::No);
    }

    #[test]
    fn scrolls_and_keys_go_by_their_settings_and_type() {
        let others = "Sell items.Scrolls.Gold.Other gold scrolls";
        let rules = rules(&[others, "Sell items.Keys", "Sell items.Scrolls.Blue"]);
        assert_eq!(rules.sells(&item("UW_SCROLL", SCROLL)), Answer::Yes);
        assert_eq!(
            rules.sells(&item("HUNTERS_INSIGHT_SCROLL", SCROLL)),
            Answer::Yes
        );
        assert_eq!(rules.sells(&item("STEEL_KEY", KEY)), Answer::Yes);
        for (name, kind) in [("UW_SCROLL", KEY), ("STEEL_KEY", SWORD)] {
            assert_ne!(rules.sells(&item(name, kind)), Answer::Yes, "{name}");
        }
        let mut worthless = item("STEEL_KEY", KEY);
        worthless.value = 0;
        assert_eq!(rules.sells(&worthless), Answer::No);
    }

    #[test]
    fn storing_goes_by_the_settings() {
        for (name, kind, setting) in [
            ("KRYTAN_BRANDY", 9, "Alcohols.Major (3pt)"),
            ("CHAMPAGNE_POPPER", 9, "Consumables"),
            ("CC_SHARD", 9, "Festival Items.Candy Cane Shard"),
            ("GLACIAL_STONE", TROPHY, "Trophies.Glacial Stone"),
            ("RUBY", MATERIAL, "Rare Materials.Ruby"),
            ("MONK_TOME", 9, "Tomes.Normal.Monk Tome"),
            ("MONK_ELITETOME", 9, "Tomes.Elite.Elite Monk Tome"),
            ("HUNTERS_INSIGHT_SCROLL", SCROLL, "Scrolls.Blue"),
            ("STEEL_KEY", KEY, "Keys"),
        ] {
            let setting = format!("Store items.{setting}");
            assert!(rules(&[&setting]).stores(&item(name, kind)), "{name}");
            let other = rules(&["Store items.Dyes.Blue"]);
            assert!(!other.stores(&item(name, kind)), "{name}");
        }
        let store = rules(&["Store items.Weapons and offhands.Gold.Sword.Req 9"]);
        let mut sword = weapon(SWORD, GOLD, 9, 21);
        assert!(store.stores(&sword));
        sword.equipped = 1;
        assert!(!store.stores(&sword));
    }

    #[test]
    fn the_plan_for_an_item_is_the_first_thing_that_happens() {
        use Action::*;
        let all = rules(&[
            "Store items.Unidentified gold items",
            "Store items.Weapons and offhands.Gold.Sword.Req 9",
            "Identify items.Gold armor salvageables",
            "Identify items.Blue",
            SELL_SWORD,
        ]);
        let mut sword = weapon(SWORD, GOLD, 9, 21);
        assert_eq!(all.decide(&sword, TICKED), Decision::Do(SellToMerchant));
        sword.interaction = Item::INSCRIBABLE;
        assert_eq!(all.decide(&sword, TICKED), Decision::Do(Store));
        assert_eq!(all.decide(&sword, ALL), Decision::Do(Identify));
        let mut armour = armour(GOLD);
        armour.interaction = 0;
        assert_eq!(all.decide(&armour, TICKED), Decision::Do(Identify));
        armour.rarity = Some(BLUE);
        assert_eq!(all.decide(&armour, TICKED), Decision::Do(Identify));
        armour.rarity = Some(PURPLE);
        assert_eq!(all.decide(&armour, TICKED), Decision::Leave);

        // Not sold, but nothing speaks against storing it
        let mut good = weapon(SWORD, GOLD, 9, 21);
        good.model = ULTRA_RARE_WEAPONS.models().next().unwrap();
        assert_eq!(all.decide(&good, TICKED), Decision::Do(Store));
        let sell = rules(&[SELL_SWORD]);
        let kept = Decision::Keep(Reason::RareWeapon);
        assert_eq!(sell.decide(&good, TICKED), kept);
        // Nothing happens to a kit
        assert_eq!(all.decide(&item("SALVAGE_KIT", 29), ALL), Decision::Leave);
    }
}
