//! Which items the user wants.

use std::collections::HashSet;

use gw_api::item_stats::{
    is_perfect_for_requirement, is_perfect_with_low_requirement, requirement, weapon_name,
};
use gw_core::{Item, ModelId};
use gw_data::item_kinds::{
    ALCOHOLS, BASIC_MATERIALS, BLUE_SCROLLS, CONSETS, ELITE_TOMES, FARMED_TROPHIES, FESTIVAL_DROPS,
    FESTIVE, GOLD_SCROLLS, KEYS, MAP_PIECES, OWN_MORALE, PARTY_TONICS, RARE_MATERIALS,
    RARE_WEAPONS, REWARD_TROPHIES, SUMMONING_STONES, SWEETS, TEAM_MORALE, TOMES, TOWN_SWEETS,
    TROPHIES,
};
use gw_data::{DYES, ITEM_TYPES, ITEMS, RARITIES};

/// What the user ticked in the loot settings, by the names of the original.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LootRules {
    ticked: HashSet<String>,
    /// All names there are, ticked or not.
    known: HashSet<String>,
}

/// With more gold than this in the purse, gold is no longer a case of its own.
// Utils-Storage.au3: DefaultShouldPickItem
const PURSE_NEARLY_FULL: u32 = 99_000;

impl LootRules {
    /// Each name is what the original has below `Pick up items`, with dots between the levels: `Gold`,
    /// `Weapons and offhands.Gold.Axe.Req 9`. What is missing is not picked up.
    pub fn new(settings: impl IntoIterator<Item = (String, bool)>) -> Self {
        let mut rules = Self::default();
        for (name, is_ticked) in settings {
            if is_ticked {
                rules.ticked.insert(name.clone());
            }
            rules.known.insert(name);
        }
        rules
    }

    /// Then nothing at all is picked up, not even what usually needs no tick.
    // BotsHub.au3: BuildInventoryDerivedFlags, '@pickup.nothing'
    pub fn want_nothing(&self) -> bool {
        self.ticked.is_empty()
    }

    fn has(&self, name: &str) -> bool {
        self.ticked.contains(name)
    }

    fn has_in(&self, group: &str, name: Option<&str>) -> bool {
        name.is_some_and(|name| self.has(&format!("{group}.{name}")))
    }

    /// Whether an item on the ground is to be picked up. `carried_gold` is what is in the purse.
    // Utils-Storage.au3: DefaultShouldPickItem. '@pickup.everything' is never set there, so it is left out
    pub fn wants(&self, item: &Item, carried_gold: u32) -> bool {
        let model = item.model;
        let is = |name| ITEMS.id(name) == Some(model);
        let is_type = |name| ITEM_TYPES.id(name).is_some_and(|kind| kind.0 == item.kind);
        let is_material = is_type("TYPE_MATERIAL");

        if self.want_nothing() || is("STALKERS_RATION") || is("BIRDS_EYE_COMPASS") {
            false
        } else if is("MONEY") && carried_gold < PURSE_NEARLY_FULL {
            self.has("Gold")
        } else if weapon_name(item).is_some() {
            self.wants_weapon(item)
        } else if is_type("TYPE_ARMOR_SALVAGE") {
            self.has_in("Armor salvageables", rarity_name(item))
        } else if ALCOHOLS.holds(model) {
            self.has("Alcohols")
        } else if FESTIVE.holds(model) || PARTY_TONICS.holds(model) {
            self.has("Party")
        } else if TOWN_SWEETS.holds(model) {
            self.has("Sweets")
        } else if is_consumable(model) {
            self.has("Consumables")
        } else if let Some(name) = FESTIVAL_DROPS.name(model) {
            self.has_in("Festival Items", Some(name))
        } else if TROPHIES.holds(model) || REWARD_TROPHIES.holds(model) {
            self.has_in(
                "Trophies",
                FARMED_TROPHIES.name(model).or(Some("Other trophies")),
            )
        } else if is_material && item.interaction & Item::BASIC_MATERIAL != 0 {
            self.has_in("Basic Materials", BASIC_MATERIALS.name(model))
        } else if is_material {
            self.has_in("Rare Materials", RARE_MATERIALS.name(model))
        } else if let Some(name) = TOMES.name(model) {
            self.has_in("Tomes.Normal", Some(name))
        } else if let Some(name) = ELITE_TOMES.name(model) {
            self.has_in("Tomes.Elite", Some(name))
        } else if let Some(name) = GOLD_SCROLLS.name(model) {
            let is_known = self.known.contains(&format!("Scrolls.Gold.{name}"));
            let name = if is_known { name } else { "Other gold scrolls" };
            self.has_in("Scrolls.Gold", Some(name))
        } else if BLUE_SCROLLS.holds(model) {
            self.has("Scrolls.Blue")
        } else if KEYS.holds(model) {
            self.has("Keys")
        } else if is("LOCKPICK") {
            self.has("Lockpicks")
        } else if is("DYES") {
            self.has_in("Dyes", dye_name(item))
        } else if is("JAR_OF_INVIGORATION") {
            false
        } else if MAP_PIECES.holds(model) {
            self.has("Quest items.Map pieces")
        } else if is_type("TYPE_MINIPET") {
            self.has("Miniatures")
        } else {
            item.is_stackable()
        }
    }

    // Utils-Storage.au3: CheckPickupWeapon. Without the case for loot that is shared between players
    fn wants_weapon(&self, item: &Item) -> bool {
        let (Some(rarity), Some(weapon)) = (rarity_name(item), weapon_name(item)) else {
            return false;
        };
        let needs = requirement(item);
        match rarity {
            "Red" => return true,
            "Gray" => return false,
            "White" => {}
            _ => {
                let is_unseen = rarity != "Green" && matches!(weapon, "Focus" | "Shield");
                if is_perfect_with_low_requirement(item)
                    // It shows its numbers only once it is identified
                    || is_unseen && needs == 8
                    || RARE_WEAPONS.holds(item.model) && is_perfect_for_requirement(item)
                {
                    return true;
                }
            }
        }
        self.has(&format!(
            "Weapons and offhands.{rarity}.{weapon}.Req {needs}"
        ))
    }
}

// Utils-Storage.au3: IsConsumable, without the kinds that were asked before. No item is an everlasting tonic there, as the
// list EL_TONIC_ARRAY is empty
pub(crate) fn is_consumable(model: ModelId) -> bool {
    [
        &SWEETS,
        &TEAM_MORALE,
        &OWN_MORALE,
        &SUMMONING_STONES,
        &CONSETS,
    ]
    .iter()
    .any(|kind| kind.holds(model))
}

/// What an item is, for the log. Weapons share a model with others, so what sort it is stands first.
pub(crate) fn describe(item: &Item) -> String {
    let model = item.model;
    let name = weapon_name(item).or_else(|| ITEMS.names(model).next());
    let name = if ITEMS.id("DYES") == Some(model) {
        // Its rarity can be white, which without the colour reads like a white dye
        dye_name(item).map_or_else(
            || format!("dye with colour {}", item.dye),
            |colour| format!("{} dye", colour.to_lowercase()),
        )
    } else {
        name.map_or_else(|| "unknown item".into(), str::to_lowercase)
    };
    let rarity = rarity_name(item).unwrap_or("no rarity");
    format!("{name}, {rarity}, model {}", model.0)
}

/// Such as `Gold`. `None` if it could not be read, or if it is one that the original does not know.
// GWA2_ID_Items.au3: RARITY_NAMES
pub(crate) fn rarity_name(item: &Item) -> Option<&'static str> {
    const NAMES: [(&str, &str); 7] = [
        ("RARITY_WHITE", "White"),
        ("RARITY_GRAY", "Gray"),
        ("RARITY_BLUE", "Blue"),
        ("RARITY_GOLD", "Gold"),
        ("RARITY_PURPLE", "Purple"),
        ("RARITY_GREEN", "Green"),
        ("RARITY_RED", "Red"),
    ];
    let rarity = item.rarity?;
    let mut names = NAMES.iter();
    names
        .find(|(name, _)| RARITIES.id(name).is_some_and(|id| id.0 == rarity))
        .map(|(_, shown)| *shown)
}

// GWA2_ID_Items.au3: DYES_NAMES_ARRAY
pub(crate) fn dye_name(item: &Item) -> Option<&'static str> {
    const NAMES: [(&str, &str); 12] = [
        ("BLUE_DYE", "Blue"),
        ("GREEN_DYE", "Green"),
        ("PURPLE_DYE", "Purple"),
        ("RED_DYE", "Red"),
        ("YELLOW_DYE", "Yellow"),
        ("BROWN_DYE", "Brown"),
        ("ORANGE_DYE", "Orange"),
        ("SILVER_DYE", "Silver"),
        ("BLACK_DYE", "Black"),
        ("GRAY_DYE", "Gray"),
        ("WHITE_DYE", "White"),
        ("PINK_DYE", "Pink"),
    ];
    let mut names = NAMES.iter();
    names
        .find(|(name, _)| DYES.id(name).is_some_and(|id| id.0 == item.dye))
        .map(|(_, shown)| *shown)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gw_core::ItemId;

    fn rules(ticked: &[&str]) -> LootRules {
        LootRules::new(ticked.iter().map(|name| ((*name).to_owned(), true)))
    }

    /// Not of a type with rules of its own. Type 0 would be armour for salvage.
    fn item(name: &str) -> Item {
        let mut item = Item::new(ItemId(1), ITEMS.id(name).unwrap());
        item.kind = USABLE;
        item
    }

    // GWA2_ID_Items.au3: region Item Type IDs, and the rarities
    const USABLE: u32 = 9;
    const MATERIAL: u32 = 11;
    const SHIELD: u32 = 24;
    const SWORD: u32 = 27;
    const WHITE: u32 = 2621;
    const GRAY: u32 = 2622;
    const GOLD: u32 = 2624;
    const GREEN: u32 = 2627;
    const RED: u32 = 33026;

    /// A weapon with 15 to 22 damage, which is the best for a sword that needs 8 or more.
    fn weapon(kind: u32, rarity: u32, requirement: u8) -> Item {
        let mut weapon = Item::new(ItemId(1), ModelId(1));
        (weapon.kind, weapon.rarity) = (kind, Some(rarity));
        weapon.mods = vec![requirement, 0, 0x98, 0x27, 15, 22, 0xA8, 0xA7, 0, 0, 0, 0];
        weapon
    }

    #[test]
    fn each_kind_has_its_own_setting() {
        for (name, setting) in [
            ("MONEY", "Gold"),
            ("KRYTAN_BRANDY", "Alcohols"),
            ("CHAMPAGNE_POPPER", "Party"),
            ("YULETIDE_TONIC", "Party"),
            ("CC_SHARD", "Festival Items.Candy Cane Shard"),
            ("GLACIAL_STONE", "Trophies.Glacial Stone"),
            ("MONK_TOME", "Tomes.Normal.Monk Tome"),
            ("MONK_ELITETOME", "Tomes.Elite.Elite Monk Tome"),
            ("HUNTERS_INSIGHT_SCROLL", "Scrolls.Blue"),
            ("STEEL_KEY", "Keys"),
            ("LOCKPICK", "Lockpicks"),
        ] {
            assert!(rules(&[setting]).wants(&item(name), 0), "{name}");
            // With only another one ticked
            assert!(!rules(&["Miniatures"]).wants(&item(name), 0), "{name}");
        }
    }

    #[test]
    fn a_dye_is_described_with_its_colour() {
        let mut dye = item("DYES");
        dye.rarity = Some(WHITE);
        // GWA2_ID_Items.au3: ID_BLUE_DYE
        dye.dye = 2;
        assert_eq!(describe(&dye), "blue dye, White, model 146");
        dye.dye = 99;
        assert_eq!(describe(&dye), "dye with colour 99, White, model 146");
    }

    #[test]
    fn nothing_ticked_means_nothing_at_all() {
        let other = item("IDENTIFICATION_KIT");
        let mut stack = other.clone();
        stack.interaction = Item::STACKABLE;
        assert!(rules(&["Gold"]).wants(&stack, 0));
        assert!(!rules(&[]).wants(&stack, 0));
        assert!(!rules(&["Gold"]).wants(&other, 0));
    }

    #[test]
    fn gold_is_left_when_the_purse_is_nearly_full() {
        let rules = rules(&["Gold"]);
        assert!(rules.wants(&item("MONEY"), 98_999));
        assert!(!rules.wants(&item("MONEY"), 99_000));
    }

    #[test]
    fn the_same_material_type_is_basic_or_rare() {
        let mut bone = item("BONE");
        bone.kind = MATERIAL;
        bone.interaction = Item::BASIC_MATERIAL;
        assert!(rules(&["Basic Materials.Bone"]).wants(&bone, 0));
        let mut ruby = item("RUBY");
        ruby.kind = MATERIAL;
        assert!(rules(&["Rare Materials.Ruby"]).wants(&ruby, 0));
        assert!(!rules(&["Basic Materials.Ruby"]).wants(&ruby, 0));
    }

    #[test]
    fn gold_scrolls_without_their_own_setting_are_the_others() {
        let scroll = item("UW_SCROLL");
        let others = ("Scrolls.Gold.Other gold scrolls".to_owned(), true);
        assert!(LootRules::new([others.clone()]).wants(&scroll, 0));
        let own = GOLD_SCROLLS.name(scroll.model).unwrap();
        let own = (format!("Scrolls.Gold.{own}"), false);
        assert!(!LootRules::new([others, own]).wants(&scroll, 0));
    }

    #[test]
    fn weapons_go_by_colour_type_and_requirement() {
        let rules = rules(&["Weapons and offhands.Gold.Sword.Req 9"]);
        assert!(rules.wants(&weapon(SWORD, GOLD, 9), 0));
        assert!(!rules.wants(&weapon(SWORD, GOLD, 10), 0));
        assert!(!rules.wants(&weapon(SWORD, GREEN, 9), 0));
        // A colour that could not be read is no colour
        let mut unknown = weapon(SWORD, GOLD, 9);
        unknown.rarity = None;
        assert!(!rules.wants(&unknown, 0));
    }

    #[test]
    fn some_weapons_are_wanted_without_a_tick() {
        let rules = rules(&["Keys"]);
        // Perfect with a low requirement, but not if it is white
        assert!(rules.wants(&weapon(SWORD, GOLD, 8), 0));
        assert!(!rules.wants(&weapon(SWORD, WHITE, 8), 0));
        assert!(!rules.wants(&weapon(SWORD, GOLD, 9), 0));
        // A shield does not show its armour yet
        assert!(rules.wants(&weapon(SHIELD, GOLD, 8), 0));
        assert!(!rules.wants(&weapon(SHIELD, GREEN, 8), 0));
        // Rare ones only if they are perfect
        let mut rare = weapon(SWORD, GOLD, 9);
        rare.model = RARE_WEAPONS.models().next().unwrap();
        assert!(rules.wants(&rare, 0));
        rare.mods[5] = 21;
        assert!(!rules.wants(&rare, 0));

        assert!(rules.wants(&weapon(SWORD, RED, 13), 0));
        assert!(!rules.wants(&weapon(SWORD, GRAY, 8), 0));
    }
}
