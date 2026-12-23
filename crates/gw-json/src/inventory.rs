//! What the user wants done with the items in the bags, in the same files as the [loot settings](crate::loot).
//!
//! A file that is there counts as it is: what is missing in it is not done. Without any file, these are the defaults of the
//! original, which sell and store some things.

use std::path::Path;

use gw_engine::InventoryRules;

use crate::loot::{LootError, settings, text_of};

/// The other sections of `conf/loot/Default Loot Configuration.json` of the original.
pub(crate) const DEFAULTS: &str = include_str!("default_inventory.json");

const SECTIONS: [&str; 6] = [
    "Identify items",
    "Keep components",
    "Salvage items",
    "Sell items",
    "Buy items",
    "Store items",
];

/// Reads the file of the user. Without one, these are the defaults of the original.
// BotsHub.au3: LoadLootConfiguration
pub fn load(path: &Path) -> Result<InventoryRules, LootError> {
    match text_of(path)? {
        Some(text) => read(&text),
        None => defaults(),
    }
}

/// The settings that the original comes with. They are part of the program, so an error is a mistake in it.
pub fn defaults() -> Result<InventoryRules, LootError> {
    read(DEFAULTS)
}

fn read(text: &str) -> Result<InventoryRules, LootError> {
    Ok(InventoryRules::new(settings(text, &SECTIONS)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gw_core::{Item, ItemId, ModelId};
    use gw_data::ITEMS;
    use gw_engine::inventory_rules::{Action, Answer, Decision, Identified, Reason};

    // GWA2_ID_Items.au3: region Item Type IDs, and the rarities
    const SALVAGE: u32 = 0;
    const MATERIAL: u32 = 11;
    const SWORD: u32 = 27;
    const WHITE: u32 = 2621;
    const GOLD: u32 = 2624;
    const PURPLE: u32 = 2626;

    #[test]
    fn the_defaults_are_those_of_the_original() {
        let reference = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../reference/BotsHub/conf/loot/Default Loot Configuration.json");
        let Ok(text) = std::fs::read_to_string(reference) else {
            eprintln!(
                "SKIPPED: reference/BotsHub is empty, run git submodule update --init reference/BotsHub"
            );
            return;
        };
        assert_eq!(read(&text).unwrap(), defaults().unwrap());
    }

    fn equipment(kind: u32, rarity: u32) -> Item {
        let mut item = Item::new(ItemId(1), ModelId(1));
        (item.kind, item.rarity, item.value) = (kind, Some(rarity), 100);
        item.interaction = Item::IDENTIFIED | Item::INSCRIBABLE;
        let mods = [[9, 0, 0x98, 0x27], [15, 20, 0xA8, 0xA7], [0, 0, 0, 0]];
        item.mods = mods.concat();
        item
    }

    fn material(name: &str, bits: u32) -> Item {
        let mut item = Item::new(ItemId(1), ITEMS.id(name).unwrap());
        (item.kind, item.rarity, item.quantity) = (MATERIAL, Some(WHITE), 20);
        item.interaction = bits;
        item
    }

    #[test]
    fn what_the_defaults_do() {
        let rules = load(Path::new("/there/is/no/such/file.json")).unwrap();
        let decide = |item: &Item| rules.decide(item, Identified::Ticked);
        assert_eq!(
            decide(&equipment(SWORD, PURPLE)),
            Decision::Do(Action::SellToMerchant)
        );
        assert_eq!(
            decide(&equipment(SALVAGE, GOLD)),
            Decision::Do(Action::SellToMerchant)
        );
        // Major Vigor is kept
        let mut armour = equipment(SALVAGE, GOLD);
        let vigor = gw_data::MODS.id("STRUCT_ALL_RUNES_MAJOR_VIGOR").unwrap().0;
        let bytes = (0..vigor.len()).step_by(2);
        armour.mods = bytes
            .map(|at| u8::from_str_radix(&vigor[at..at + 2], 16).unwrap())
            .collect();
        assert!(matches!(
            rules.sells(&armour),
            Answer::Keep(Reason::Upgrade(_))
        ));
        assert_eq!(rules.salvages(&equipment(SWORD, WHITE)), Answer::No);

        let basic = |name| material(name, Item::BASIC_MATERIAL);
        assert_eq!(
            decide(&basic("BOLT_OF_CLOTH")),
            Decision::Do(Action::SellToTrader)
        );
        assert_eq!(decide(&basic("BONE")), Decision::Do(Action::Store));
        assert_eq!(decide(&material("RUBY", 0)), Decision::Do(Action::Store));
        assert!(rules.has("Store items.Gold"));
        assert!(!rules.has_any("Buy items"));
    }

    #[test]
    fn a_file_without_the_sections_does_nothing() {
        let rules = read(r#"{"Pick up items": {"Keys": true}}"#).unwrap();
        let purple = equipment(SWORD, PURPLE);
        assert_eq!(rules.decide(&purple, Identified::Ticked), Decision::Leave);
    }

    #[test]
    fn a_setting_that_stands_there_twice_loses_nothing() {
        // The old and the new name of the same material
        let text = r#"{"Sell items": {"Rare Materials": {"Onyx Gemstones": true, "Onyx Gemstone": false}},
            "Store items": {"Rare Materials": {"Onyx Gemstones": true}}}"#;
        let stone = material("ONYX_GEMSTONE", 0);
        let rules = read(text).unwrap();
        assert_eq!(rules.trades(&stone), Answer::No);
        assert!(rules.stores(&stone));
    }

    #[test]
    fn a_broken_file_is_an_error_that_says_where() {
        let error = read(r#"{"Sell items": {"Keys": 1}}"#).unwrap_err();
        assert!(error.to_string().contains("Sell items.Keys"), "{error}");
    }
}
