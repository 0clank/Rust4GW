//! What runes, insignias and weapon mods do, from `world/gears`. The game only has it as text, so the files are from the wiki.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use gw_core::Profession;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{AttributeId, gears, skills};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    Armor,
    Health,
    Energy,
    Ranks,
    EnergyRegeneration,
    HealthRegeneration,
    DamagePercent,
    LessPhysicalDamage,
    MoreDamageTaken,
    DamageType,
    ArmorPenetration,
    LifeStealing,
    EnergyOnHit,
    DoubleAdrenaline,
    LongerCondition,
    ShorterCondition,
    LongerEnchantments,
    ShorterHexes,
    FasterCasting,
    FasterRecharge,
    Other,
}

/// Something that an upgrade gives. The notes in the files say what the fields mean.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gives {
    pub what: What,
    #[serde(default)]
    pub amount: i32,
    /// Instead of `amount`.
    pub by_piece: Option<ByPiece>,
    #[serde(default)]
    pub of: Vec<String>,
    pub against: Option<String>,
    pub when: Option<String>,
    pub chance: Option<u32>,
    #[serde(default)]
    pub once: bool,
    pub text: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByPiece {
    pub head: i32,
    pub chest: i32,
    pub hands: i32,
    pub legs: i32,
    pub feet: i32,
}

/// A rune or an insignia.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Upgrade {
    pub name: String,
    /// `None`: for all.
    #[serde(deserialize_with = "profession")]
    pub profession: Option<Profession>,
    /// The name in [`MODS`](crate::MODS) without `STRUCT_`.
    #[serde(rename = "mod")]
    pub id: String,
    pub gives: Vec<Gives>,
}

/// For a weapon, a shield or a focus.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponMod {
    pub name: String,
    pub fits: Vec<String>,
    /// As in [`Upgrade`].
    #[serde(rename = "mod")]
    pub id: String,
    pub gives: Vec<Gives>,
}

// The files are part of the program, and a test reads them: the lists are never empty
static RUNES: LazyLock<Vec<Upgrade>> = LazyLock::new(|| read(gears::RUNES, "runes"));
static INSIGNIAS: LazyLock<Vec<Upgrade>> = LazyLock::new(|| read(gears::INSIGNIAS, "insignias"));
static WEAPON_MODS: LazyLock<Vec<WeaponMod>> = LazyLock::new(|| {
    let files = MOD_FILES.iter();
    files.flat_map(|(text, kind)| read(text, kind)).collect()
});

const MOD_FILES: [(&str, &str); 4] = [
    (gears::PREFIXES, "prefixes"),
    (gears::SUFFIXES, "suffixes"),
    (gears::INSCRIPTIONS, "inscriptions"),
    (gears::INHERENT, "inherent"),
];

fn read<T: DeserializeOwned>(text: &str, kind: &str) -> Vec<T> {
    try_read(text, kind).unwrap_or_default()
}

fn try_read<T: DeserializeOwned>(text: &str, kind: &str) -> serde_json::Result<Vec<T>> {
    let mut file: Value = serde_json::from_str(text)?;
    serde_json::from_value(file[kind].take())
}

fn profession<'a, D: serde::Deserializer<'a>>(from: D) -> Result<Option<Profession>, D::Error> {
    let Some(name) = Option::<String>::deserialize(from)? else {
        return Ok(None);
    };
    let mut all = Profession::ALL.into_iter();
    let known = all.find(|it| it.name().eq_ignore_ascii_case(&name));
    let wrong = || serde::de::Error::custom(format!("{name:?} is not a profession"));
    known.map(Some).ok_or_else(wrong)
}

/// By the name as people write it: `Superior Vigor`, `Minor Shadow Arts`.
pub fn rune(name: &str) -> Option<Upgrade> {
    find(&RUNES, name)
}

/// Such as `Sentry's` or `Blessed`.
pub fn insignia(name: &str) -> Option<Upgrade> {
    find(&INSIGNIAS, name)
}

fn find(all: &[Upgrade], name: &str) -> Option<Upgrade> {
    let simple = |name: &str| name.replace(['\'', '’'], "").to_lowercase();
    let name = simple(name);
    all.iter().find(|it| simple(&it.name) == name).cloned()
}

/// A rune or an insignia by the name in [`MODS`](crate::MODS), with or without `STRUCT_`, as recordings have it.
pub fn of_mod(name: &str) -> Option<Upgrade> {
    let id = name.strip_prefix("STRUCT_").unwrap_or(name);
    let mut all = RUNES.iter().chain(&*INSIGNIAS);
    all.find(|it| it.id == id).cloned()
}

/// As [`of_mod`], for what is on weapons, shields and focus items.
pub fn weapon_mod(name: &str) -> Option<&'static WeaponMod> {
    let id = name.strip_prefix("STRUCT_").unwrap_or(name);
    WEAPON_MODS.iter().find(|it| it.id == id)
}

/// What all upgrades of a character give together, without what depends on the fight.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Total {
    pub health: i32,
    pub energy: i32,
    pub ranks: BTreeMap<AttributeId, i32>,
}

/// `insignias` are in the order head, chest, hands, legs, feet.
pub fn total(runes: &[Upgrade], insignias: &[Upgrade]) -> Total {
    let mut total = Total::default();
    let mut best = 0;
    // No rune depends on the piece it is on
    let runes = runes.iter().map(|it| (0, it));
    for (piece, upgrade) in insignias.iter().enumerate().chain(runes) {
        for gives in &upgrade.gives {
            let amount = gives.by_piece.map_or(gives.amount, |all| {
                let all = [all.head, all.chest, all.hands, all.legs, all.feet];
                all.get(piece).copied().unwrap_or_default()
            });
            match gives.what {
                What::Ranks => {
                    for attribute in gives.of.iter().filter_map(|name| skills::attribute(name)) {
                        let old = total.ranks.entry(attribute).or_default();
                        *old = amount.max(*old);
                    }
                }
                What::Health if gives.once => best = amount.max(best),
                What::Health => total.health += amount,
                What::Energy => total.energy += amount,
                _ => {}
            }
        }
    }
    total.health += best;
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MODS;

    /// Names of attributes and professions in the files are read by their name, so a wrong one would be lost without a word.
    fn is_complete(gives: &[Gives]) -> bool {
        let ranks = gives.iter().filter(|it| it.what == What::Ranks);
        let mut names = ranks.flat_map(|it| &it.of);
        let general = |name: &str| name.contains("attribute of the");
        !gives.is_empty() && names.all(|it| general(it) || skills::attribute(it).is_some())
    }

    #[test]
    fn the_files_can_be_read() {
        let upgrades = [(gears::RUNES, "runes"), (gears::INSIGNIAS, "insignias")];
        for (text, kind) in upgrades {
            let all = try_read::<Upgrade>(text, kind);
            assert!(all.is_ok_and(|it| !it.is_empty()), "{kind}");
        }
        for (text, kind) in MOD_FILES {
            let all = try_read::<WeaponMod>(text, kind);
            assert!(all.is_ok_and(|it| !it.is_empty()), "{kind}");
        }
    }

    #[test]
    fn every_rune_and_insignia_of_the_game_does_something() {
        let mods = MODS.iter().map(|(name, _)| name);
        let ours = mods.filter(|name| name.contains("_RUNES_") || name.contains("_INSIGNIAS_"));
        let ours: Vec<_> = ours.collect();
        assert_eq!(ours.len(), 183);
        for name in ours {
            assert!(
                of_mod(name).is_some_and(|it| is_complete(&it.gives)),
                "{name}"
            );
        }
    }

    #[test]
    fn every_mod_of_a_weapon_does_something() {
        // Parts that several mods are made of
        let parts = ["MOD_HCT_", "MOD_HSR_", "INHERENT_HCT_ID", "INHERENT_HSR_ID"];
        let mods = MODS
            .iter()
            .filter_map(|(name, _)| name.strip_prefix("STRUCT_"));
        let kinds = ["MOD_", "INSCRIPTION_", "INHERENT_"];
        let ours = mods.filter(|name| kinds.iter().any(|kind| name.starts_with(kind)));
        let ours = ours.filter(|name| !parts.iter().any(|part| name.starts_with(part)));
        let ours: Vec<_> = ours.collect();
        assert!(ours.len() > 150, "{}", ours.len());
        for name in ours {
            assert!(
                weapon_mod(name).is_some_and(|it| is_complete(&it.gives)),
                "{name}"
            );
        }
        let zealous = weapon_mod("STRUCT_MOD_ZEALOUS").unwrap();
        assert_eq!(zealous.gives[1].what, What::EnergyRegeneration);
        assert_eq!(zealous.gives[1].amount, -1);
    }

    #[test]
    fn runes_of_the_same_attribute_cost_health_twice_and_help_once() {
        let runes = [
            "Superior Shadow Arts",
            "Superior Shadow Arts",
            "Superior Vigor",
            "Minor Vigor",
        ];
        let runes = runes.map(|name| rune(name).unwrap());
        assert_eq!(runes[0].profession, Some(Profession::Assassin));
        let total = total(&runes, &[]);
        // -75 - 75 + 50
        assert_eq!(total.health, -100);
        let shadow_arts = skills::attribute("Shadow Arts").unwrap();
        assert_eq!(total.ranks, [(shadow_arts, 3)].into());
    }

    #[test]
    fn a_full_set_of_insignias_counts_by_piece() {
        // 5 + 15 + 5 + 10 + 5, and 1 + 3 + 1 + 2 + 1
        let set = |name| vec![insignia(name).unwrap(); 5];
        assert_eq!(total(&[], &set("Survivor")).health, 40);
        assert_eq!(total(&[], &set("Radiant")).energy, 8);
    }

    #[test]
    fn names_are_found_with_and_without_apostrophe() {
        assert_eq!(insignia("Sentry's"), insignia("sentrys"));
        assert!(insignia("Superior Vigor").is_none() && rune("Blessed").is_none());
        assert!(rune("Superior Cooking").is_none());
    }
}
