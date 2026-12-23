//! Which items the user wants to pick up, in the files that BotsHub uses too: `conf/loot/<name>.json`.
//!
//! These files are personal and never part of the repository. Only `Pick up items` is read here: the rest is about storing and
//! selling, see [`inventory`](crate::inventory).

use std::path::Path;
use std::{fs, io};

use gw_engine::LootRules;
use serde_json::{Map, Value};

/// `Pick up items` of `conf/loot/Default Loot Configuration.json` of the original.
pub(crate) const DEFAULTS: &str = include_str!("default_loot.json");

const SECTION: &str = "Pick up items";

/// Names of older files. They are changed only at the end of a whole name.
// BotsHub.au3: MigrateLegacyInventoryCacheKeys
const OLD_NAMES: [(&str, &str); 3] = [
    ("Onyx Gemstones", "Onyx Gemstone"),
    ("Lumps of Charcoal", "Lump of Charcoal"),
    ("Leather Squares", "Leather Square"),
];

#[derive(Debug, thiserror::Error)]
pub enum LootError {
    #[error("the file of the loot settings: {0}")]
    File(#[from] io::Error),
    #[error("the file of the loot settings is not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// Names the setting.
    #[error("in the file of the loot settings, {0} has the wrong type")]
    WrongType(String),
}

/// Reads the file of the user. Without one, these are the defaults of the original.
// BotsHub.au3: LoadLootConfiguration
pub fn load(path: &Path) -> Result<LootRules, LootError> {
    match text_of(path)? {
        Some(text) => read(&text),
        None => defaults(),
    }
}

/// The settings that the original comes with. They are part of the program, so an error is a mistake in it.
pub fn defaults() -> Result<LootRules, LootError> {
    read(DEFAULTS)
}

fn read(text: &str) -> Result<LootRules, LootError> {
    let settings = settings(text, &[SECTION])?.into_iter();
    let below = SECTION.len() + 1;
    Ok(LootRules::new(settings.map(|(name, is_ticked)| {
        (name[below..].to_owned(), is_ticked)
    })))
}

/// The text of a file, or `None` if there is no such file.
pub(crate) fn text_of(path: &Path) -> Result<Option<String>, LootError> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// All settings of these sections, with dots between the levels. A section that is missing has none.
pub(crate) fn settings(text: &str, sections: &[&str]) -> Result<Vec<(String, bool)>, LootError> {
    let file: Map<String, Value> =
        serde_json::from_str(text.strip_prefix('\u{feff}').unwrap_or(text))?;
    let mut settings = Vec::new();
    for name in sections {
        match file.get(*name) {
            None => {}
            Some(Value::Object(section)) => flatten(name, section, &mut settings)?,
            Some(_) => return Err(LootError::WrongType((*name).to_owned())),
        }
    }
    Ok(settings)
}

fn flatten(
    above: &str,
    section: &Map<String, Value>,
    settings: &mut Vec<(String, bool)>,
) -> Result<(), LootError> {
    for (name, value) in section {
        match value {
            Value::Object(inner) => flatten(&format!("{above}.{name}"), inner, settings)?,
            Value::Bool(is_ticked) => {
                let old = OLD_NAMES.iter().find(|(old, _)| old == name);
                let name = old.map_or(name.as_str(), |(_, new)| new);
                settings.push((format!("{above}.{name}"), *is_ticked));
            }
            _ => return Err(LootError::WrongType(format!("{above}.{name}"))),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gw_core::{Item, ItemId, ModelId};
    use gw_data::{DYES, ITEMS};

    /// Not of a type with rules of its own. Type 0 would be armour for salvage.
    fn item(name: &str) -> Item {
        let mut item = Item::new(ItemId(1), ITEMS.id(name).unwrap());
        item.kind = USABLE;
        item
    }

    fn wants(rules: &LootRules, name: &str) -> bool {
        rules.wants(&item(name), 0)
    }

    // GWA2_ID_Items.au3: region Item Type IDs, and the rarities
    const USABLE: u32 = 9;
    const SWORD: u32 = 27;
    const SCYTHE: u32 = 35;
    const BLUE: u32 = 2623;
    const GOLD: u32 = 2624;
    const GREEN: u32 = 2627;

    fn weapon(kind: u32, rarity: u32) -> Item {
        let mut weapon = Item::new(ItemId(1), ModelId(1));
        (weapon.kind, weapon.rarity) = (kind, Some(rarity));
        weapon.mods = vec![9, 0, 0x98, 0x27, 0, 0, 0, 0];
        weapon
    }

    #[test]
    fn the_defaults_are_those_of_the_original() {
        let reference = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../reference/BotsHub/conf/loot/Default Loot Configuration.json");
        let Ok(text) = fs::read_to_string(reference) else {
            eprintln!(
                "SKIPPED: reference/BotsHub is empty, run git submodule update --init reference/BotsHub"
            );
            return;
        };
        assert_eq!(read(&text).unwrap(), defaults().unwrap());
    }

    #[test]
    fn what_the_defaults_want() {
        let rules = load(Path::new("/there/is/no/such/file.json")).unwrap();
        for name in [
            "MONEY",
            "LOCKPICK",
            "GLACIAL_STONE",
            "MONK_ELITETOME",
            "RUBY",
        ] {
            let mut item = item(name);
            if name == "RUBY" {
                item.kind = 11;
            }
            assert!(rules.wants(&item, 0), "{name}");
        }
        assert!(!wants(&rules, "MONK_TOME"));
        assert!(!wants(&rules, "BIRDS_EYE_COMPASS"));

        assert!(rules.wants(&weapon(SWORD, GOLD), 0));
        assert!(rules.wants(&weapon(SCYTHE, GOLD), 0));
        assert!(!rules.wants(&weapon(SWORD, BLUE), 0));
        assert!(rules.wants(&weapon(SWORD, GREEN), 0));
        assert!(!rules.wants(&weapon(SCYTHE, GREEN), 0));

        let dye = |name| {
            let mut dye = item("DYES");
            dye.dye = DYES.id(name).unwrap().0;
            rules.wants(&dye, 0)
        };
        assert!(dye("BLACK_DYE") && dye("WHITE_DYE"));
        assert!(!dye("RED_DYE"));
    }

    #[test]
    fn old_names_still_work() {
        let text = "\u{feff}{\"Pick up items\": {\"Rare Materials\": {\"Onyx Gemstones\": true}}}";
        let rules = read(text).unwrap();
        let mut stone = item("ONYX_GEMSTONE");
        stone.kind = 11;
        assert!(rules.wants(&stone, 0));
    }

    #[test]
    fn a_file_without_the_section_wants_nothing() {
        let rules = read(r#"{"Sell items": {"Keys": true}}"#).unwrap();
        assert!(rules.want_nothing());
    }

    #[test]
    fn a_broken_file_is_an_error_that_says_where() {
        assert!(matches!(read("{"), Err(LootError::Json(_))));
        let error = read(r#"{"Pick up items": {"Dyes": {"Black": 1}}}"#).unwrap_err();
        assert!(error.to_string().contains("Pick up items.Dyes.Black"));
        let error = read(r#"{"Pick up items": true}"#).unwrap_err();
        assert!(error.to_string().contains("Pick up items"));
    }
}
