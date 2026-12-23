//! The files in `world/gears`, which say what armor, weapons and upgrades do.

use serde_json::Value;

pub(crate) const RUNES: &str = include_str!("../../../world/gears/runes.json");
pub(crate) const INSIGNIAS: &str = include_str!("../../../world/gears/insignias.json");
pub(crate) const PREFIXES: &str = include_str!("../../../world/gears/mods/prefixes.json");
pub(crate) const SUFFIXES: &str = include_str!("../../../world/gears/mods/suffixes.json");
pub(crate) const INSCRIPTIONS: &str = include_str!("../../../world/gears/mods/inscriptions.json");
/// Of older items, which have no inscription.
pub(crate) const INHERENT: &str = include_str!("../../../world/gears/mods/inherent.json");
const ARMOR: &str = include_str!("../../../world/gears/armor.json");
const WEAPONS: &str = include_str!("../../../world/gears/weapons.json");

/// What the files have about something, one line for each entry that has `words` in its name. The first part of a line is the
/// kind of entry, such as `suffixes`.
pub fn find(words: &str) -> Vec<String> {
    let words = words.to_lowercase();
    let mut lines = Vec::new();
    let mods = [PREFIXES, SUFFIXES, INSCRIPTIONS, INHERENT];
    let files = [ARMOR, WEAPONS, RUNES, INSIGNIAS].into_iter().chain(mods);
    for text in files {
        // They are part of the program, and a test reads them
        let Ok(Value::Object(file)) = serde_json::from_str(text) else {
            continue;
        };
        for (kind, entries) in file {
            for entry in entries.as_array().into_iter().flatten() {
                let name = entry.get("name").and_then(Value::as_str);
                if name.is_some_and(|name| name.to_lowercase().contains(&words)) {
                    lines.push(format!("{kind}: {entry}"));
                }
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_files_are_searched_without_regard_to_case() {
        let kinds = |words| {
            let lines = find(words).into_iter();
            let kinds = lines.filter_map(|line| Some(line.split_once(':')?.0.to_owned()));
            kinds.collect::<Vec<_>>()
        };
        assert_eq!(kinds("ASSASSIN"), ["professions", "suffixes"]);
        assert_eq!(
            kinds("strength"),
            [
                "runes",
                "runes",
                "runes",
                "inscriptions",
                "inscriptions",
                "inherent",
                "inherent"
            ]
        );
        assert_eq!(kinds("blessed"), ["insignias"]);
        assert_eq!(kinds("shortbow"), ["weapons"]);
        assert_eq!(kinds("superior shadow arts"), ["runes"]);
        assert!(kinds("teapot").is_empty());
    }
}
