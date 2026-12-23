//! Runes, insignias, inscriptions and weapon upgrades: which ones an item has, and which ones the user keeps.
//!
//! Like the original, this looks for the digits of an upgrade anywhere in the modifiers, so it finds rather too much than too
//! little. What it finds is kept.

use gw_api::item_stats::weapon_name;
use gw_core::Item;
use gw_data::MODS;

/// Whether an item has something in it that the user wants to keep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Worth {
    Nothing,
    /// The name of an upgrade.
    Valuable(String),
    /// It cannot be told, for this reason.
    Unsure(String),
}

/// An upgrade by its name in the original, and the digits that show it. `None` if they are not known.
type Upgrade = (String, Option<String>);

/// The upgrades that the user has ticked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeptUpgrades {
    armour: Vec<Upgrade>,
    /// Each with the name of its weapon.
    mods: Vec<(String, Upgrade)>,
    /// Each with the weapons it can be on.
    inscriptions: Vec<(&'static [&'static str], Upgrade)>,
}

const MARTIAL: &[&str] = &["Axe", "Bow", "Dagger", "Hammer", "Scythe", "Spear", "Sword"];
const CASTER: &[&str] = &["Wand", "Staff"];
const WEAPON: &[&str] = &[
    "Axe", "Bow", "Dagger", "Hammer", "Scythe", "Spear", "Sword", "Wand", "Staff",
];
const OFFHAND: &[&str] = &["Focus", "Shield"];
const FOCUS: &[&str] = &["Focus"];
const ALL: &[&str] = &[
    "Axe", "Bow", "Dagger", "Hammer", "Scythe", "Spear", "Sword", "Wand", "Staff", "Focus",
    "Shield",
];

/// The digits of an upgrade, by its name in the original. `None` for a name that it does not know.
///
/// Twenty of them have a digit too few or too many there. They are written down as they have to be, as far as the source
/// says so.
// Utils-Items_Modstructs.au3
fn digits(name: &str) -> Option<String> {
    let digits = MODS.id(name)?.0;
    if name == "STRUCT_MOD_HEAVY" {
        // 'E601824' in the source. Barbed, Crippling, Cruel, Poisonous and Silencing are all like 'DE016824'
        return Some("E6016824".to_owned());
    }
    // The nineteen STRUCT_INHERENT_OF_..., such as '0A18240': the attribute, 1824, and the first digit of whatever comes next.
    // Without that one digit, more is found and nothing is missed
    if digits.len() == 7 && digits.ends_with("18240") {
        return Some(digits[..6].to_owned());
    }
    digits.len().is_multiple_of(2).then(|| digits.to_owned())
}

/// `Of Axe Mastery (Item's attribute +1)` becomes `OF_AXE_MASTERY`.
// Utils-Items_Modstructs.au3: ModNameCleanupHelper
fn clean(name: &str) -> String {
    let mut cleaned = String::new();
    let mut rest = name;
    while let Some((before, inside)) = rest.split_once('(') {
        cleaned.push_str(before.trim_end());
        let Some((_, after)) = inside.split_once(')') else {
            cleaned.push('(');
            rest = inside;
            break;
        };
        rest = after;
    }
    cleaned.push_str(rest);
    cleaned.replace(' ', "_").to_uppercase()
}

impl KeptUpgrades {
    /// Each name is what the original has below `Keep components`, with dots between the levels.
    // Utils-Items_Modstructs.au3: CreateValuableRunesAndInsigniasArray, CreateValuableModsByWeaponTypeMap,
    // CreateValuableInscriptionsByWeaponTypeMap
    pub fn new<'a>(ticked: impl IntoIterator<Item = &'a str>) -> Self {
        let mut kept = Self::default();
        for name in ticked {
            if let Some(upgrade) = name.strip_prefix("Armor upgrades.") {
                let name = format!("STRUCT_{}", clean(&upgrade.replace('.', " ")));
                kept.armour.push(upgrade_of(name));
            } else if let Some(upgrade) = name.strip_prefix("Mods.") {
                // The weapon, prefix or suffix, and the name
                let mut parts = upgrade.splitn(3, '.');
                let weapon = parts.next().unwrap_or_default().to_owned();
                let name = parts.nth(1).unwrap_or_default();
                let name = format!("STRUCT_MOD_{}", clean(name));
                kept.mods.push((weapon, upgrade_of(name)));
            } else if let Some(upgrade) = name.strip_prefix("Inscriptions.") {
                let groups = [
                    ("Weapon.Martial.", MARTIAL),
                    ("Weapon.Spellcasting.", CASTER),
                    ("Weapon.", WEAPON),
                    ("Offhand.Focus.", FOCUS),
                    ("Offhand.", OFFHAND),
                    ("", ALL),
                ];
                let mut groups = groups.into_iter();
                let found = groups
                    .find_map(|(group, weapons)| Some((weapons, upgrade.strip_prefix(group)?)));
                let (weapons, name) = found.unwrap_or((ALL, upgrade));
                let name = format!("STRUCT_INSCRIPTION_{}", clean(name));
                kept.inscriptions.push((weapons, upgrade_of(name)));
            } else {
                // Something new: with it, nothing can be told of any item
                let unknown = (name.to_owned(), None);
                kept.armour.push(unknown.clone());
                kept.inscriptions.push((ALL, unknown));
            }
        }
        kept
    }

    /// Whether there is one of these in a weapon or in armour for salvage. All else has none.
    // Utils-Items_Modstructs.au3: ContainsValuableUpgrades
    pub fn worth(&self, item: &Item) -> Worth {
        let text = text(item);
        let Some(weapon) = weapon_name(item) else {
            return first_of(self.armour.iter().map(|upgrade| found(&text, upgrade)));
        };
        let mods = self.mods.iter().filter(|(on, _)| on == weapon);
        let mods = mods.map(|(_, upgrade)| upgrade);
        let inscriptions = self.inscriptions.iter();
        let inscriptions = inscriptions
            .filter(|(on, _)| on.contains(&weapon))
            .map(|(_, upgrade)| upgrade);
        if item.is_inscribable() {
            let mods = mods.map(|upgrade| found_as(&text, upgrade, UPGRADE));
            let inscriptions = inscriptions.map(|upgrade| found_as(&text, upgrade, INSCRIPTION));
            return first_of(mods.chain(inscriptions));
        }
        // The original has only this list for weapons without a place for inscriptions, and says itself that the rest is not
        // finished. What the user has ticked counts too here
        let fixed: Vec<_> = always_kept(weapon)
            .iter()
            .map(|name| upgrade_of(format!("STRUCT_MOD_{name}")))
            .collect();
        first_of(
            fixed
                .iter()
                .chain(mods)
                .map(|upgrade| found(&text, upgrade)),
        )
    }
}

fn upgrade_of(name: String) -> Upgrade {
    let digits = digits(&name);
    (name, digits)
}

/// The digits of the modifiers of an item.
fn text(item: &Item) -> String {
    item.mods.iter().map(|byte| format!("{byte:02X}")).collect()
}

/// The first that is not nothing, but something valuable before something unsure.
fn first_of(all: impl Iterator<Item = Worth>) -> Worth {
    let mut result = Worth::Nothing;
    for worth in all {
        match worth {
            Worth::Valuable(_) => return worth,
            Worth::Unsure(_) if result == Worth::Nothing => result = worth,
            _ => {}
        }
    }
    result
}

fn not_known(name: &str) -> Worth {
    Worth::Unsure(format!("it is not known how to find {name}"))
}

fn found(text: &str, (name, digits): &Upgrade) -> Worth {
    match digits {
        None => not_known(name),
        Some(digits) if text.contains(digits.as_str()) => Worth::Valuable(name.clone()),
        Some(_) => Worth::Nothing,
    }
}

// Utils-Items_Modstructs.au3: STRUCT_WEAPON_UPGRADE, STRUCT_INSCRIPTION
const UPGRADE: &str = "30";
const INSCRIPTION: &str = "32";

/// The same effect can come from an inscription or from an upgrade: what stands before it tells which of them it is.
// Utils-Items_Modstructs.au3: IsWeaponUpgradeStruct, IsInscriptionStruct
fn found_as(text: &str, (name, digits): &Upgrade, wanted: &str) -> Worth {
    let Some(digits) = digits else {
        return not_known(name);
    };
    let mut result = Worth::Nothing;
    for place in 0..text.len() {
        if !text[place..].starts_with(digits.as_str()) {
            continue;
        }
        let kind = place.checked_sub(4).and_then(|at| text.get(at..at + 2));
        match kind {
            Some(kind) if kind == wanted => return Worth::Valuable(name.clone()),
            Some(UPGRADE | INSCRIPTION) => {}
            // The original only writes a warning
            _ => result = Worth::Unsure(format!("{name} is in it in an unknown way")),
        }
    }
    result
}

/// Upgrades that are kept on weapons without a place for inscriptions, whatever the user has ticked.
// Utils-Items_Modstructs.au3: DefaultCreateValuableModsByOSWeaponTypeMap
fn always_kept(weapon: &str) -> &'static [&'static str] {
    match weapon {
        "Wand" => &["OF_THE_NECROMANCER"],
        "Dagger" => &["OF_THE_NECROMANCER", "OF_THE_RANGER"],
        "Staff" => &[
            "OF_THE_NECROMANCER",
            "OF_CHARRSLAYING",
            "OF_TROLLSLAYING",
            "OF_GIANT_SLAYING",
            "OF_DWARF_SLAYING",
            "OF_TENGU_SLAYING",
        ],
        "Bow" | "Axe" | "Hammer" | "Sword" => &[
            "OF_THE_NECROMANCER",
            "OF_THE_RANGER",
            "OF_CHARRSLAYING",
            "OF_TROLLSLAYING",
            "OF_GIANT_SLAYING",
            "OF_DWARF_SLAYING",
            "OF_TENGU_SLAYING",
        ],
        _ => &[],
    }
}

// Utils-Items_Modstructs.au3: DefaultCreatePerfectModsByOSWeaponTypeMap, $martialWeapons
#[rustfmt::skip]
const MARTIAL_MODS: &[&str] = &[
    "INSCRIPTION_STRENGTH_AND_HONOR",
    "INSCRIPTION_GUIDED_BY_FATE",
    "INSCRIPTION_DANCE_WITH_DEATH",
    "INSCRIPTION_I_HAVE_THE_POWER",
    "INHERENT_ZEALOUS_STRENGTH",
    "INHERENT_VAMPIRIC_STRENGTH",
];

// Utils-Items_Modstructs.au3: DefaultCreatePerfectModsByOSWeaponTypeMap, $casterWeapons
#[rustfmt::skip]
const CASTER_MODS: &[&str] = &[
    "INSCRIPTION_HALE_AND_HEARTY",
    "INSCRIPTION_HAVE_FAITH",
    "INSCRIPTION_SEIZE_THE_DAY",
    "INSCRIPTION_APTITUDE_NOT_ATTITUDE",
];

// Utils-Items_Modstructs.au3: DefaultCreatePerfectModsByOSWeaponTypeMap, $casterAndFocus
#[rustfmt::skip]
const CASTER_AND_FOCUS: &[&str] = &[
    "INHERENT_FIRE_MAGIC_HCT",
    "INHERENT_FIRE_MAGIC_HSR",
    "INHERENT_WATER_MAGIC_HCT",
    "INHERENT_WATER_MAGIC_HSR",
    "INHERENT_AIR_MAGIC_HCT",
    "INHERENT_AIR_MAGIC_HSR",
    "INHERENT_EARTH_MAGIC_HCT",
    "INHERENT_EARTH_MAGIC_HSR",
    "INHERENT_ENERGY_STORAGE_HCT",
    "INHERENT_ENERGY_STORAGE_HSR",
    "INHERENT_SMITING_PRAYERS_HCT",
    "INHERENT_SMITING_PRAYERS_HSR",
    "INHERENT_DIVINE_FAVOR_HCT",
    "INHERENT_DIVINE_FAVOR_HSR",
    "INHERENT_HEALING_PRAYERS_HCT",
    "INHERENT_HEALING_PRAYERS_HSR",
    "INHERENT_PROTECTION_PRAYERS_HCT",
    "INHERENT_PROTECTION_PRAYERS_HSR",
    "INHERENT_CHANNELING_MAGIC_HCT",
    "INHERENT_CHANNELING_MAGIC_HSR",
    "INHERENT_RESTORATION_MAGIC_HCT",
    "INHERENT_RESTORATION_MAGIC_HSR",
    "INHERENT_COMMUNING_HCT",
    "INHERENT_COMMUNING_HSR",
    "INHERENT_SPAWNING_POWER_HCT",
    "INHERENT_SPAWNING_POWER_HSR",
    "INHERENT_ILLUSION_MAGIC_HCT",
    "INHERENT_ILLUSION_MAGIC_HSR",
    "INHERENT_DOMINATION_MAGIC_HCT",
    "INHERENT_DOMINATION_MAGIC_HSR",
    "INHERENT_INSPIRATION_MAGIC_HCT",
    "INHERENT_INSPIRATION_MAGIC_HSR",
    "INHERENT_DEATH_MAGIC_HCT",
    "INHERENT_DEATH_MAGIC_HSR",
    "INHERENT_BLOOD_MAGIC_HCT",
    "INHERENT_BLOOD_MAGIC_HSR",
    "INHERENT_SOUL_REAPING_HCT",
    "INHERENT_SOUL_REAPING_HSR",
    "INHERENT_CURSES_HCT",
    "INHERENT_CURSES_HSR",
];

// Utils-Items_Modstructs.au3: DefaultCreatePerfectModsByOSWeaponTypeMap, $focus
#[rustfmt::skip]
const FOCUS_MODS: &[&str] = &[
    "INSCRIPTION_FORGET_ME_NOT",
    "INSCRIPTION_HAIL_TO_THE_KING",
    "INSCRIPTION_FAITH_IS_MY_SHIELD",
    "INSCRIPTION_LIFE_IS_PAIN",
    "INSCRIPTION_LIVE_FOR_TODAY",
];

// Utils-Items_Modstructs.au3: DefaultCreatePerfectModsByOSWeaponTypeMap, $shieldAndFocus
#[rustfmt::skip]
const SHIELD_AND_FOCUS: &[&str] = &[
    "INSCRIPTION_NOT_THE_FACE",
    "INSCRIPTION_LEAF_ON_THE_WIND",
    "INSCRIPTION_LIKE_A_ROLLING_STONE",
    "INSCRIPTION_SLEEP_NOW_IN_THE_FIRE",
    "INSCRIPTION_RIDERS_ON_THE_STORM",
    "INSCRIPTION_THROUGH_THICK_AND_THIN",
    "INSCRIPTION_THE_RIDDLE_OF_STEEL",
    "INSCRIPTION_SHELTERED_BY_FAITH",
    "INSCRIPTION_RUN_FOR_YOUR_LIFE",
    "INSCRIPTION_LUCK_OF_THE_DRAW",
    "INHERENT_OF_ILLUSION_MAGIC",
    "INHERENT_OF_DOMINATION_MAGIC",
    "INHERENT_OF_INSPIRATION",
    "INHERENT_OF_BLOOD_MAGIC",
    "INHERENT_OF_DEATH_MAGIC",
    "INHERENT_OF_SOUL_REAPING",
    "INHERENT_OF_CURSE_MAGIC",
    "INHERENT_OF_AIR_MAGIC",
    "INHERENT_OF_EARTH_MAGIC",
    "INHERENT_OF_FIRE_MAGIC",
    "INHERENT_OF_WATER_MAGIC",
    "INHERENT_OF_HEALING_PRAYERS",
    "INHERENT_OF_SMITING_PRAYERS",
    "INHERENT_OF_PROTECTION_PRAYERS",
    "INHERENT_OF_DIVINE_FAVOR",
    "INHERENT_OF_COMMUNING_MAGIC",
    "INHERENT_OF_RESTORATION_MAGIC",
    "INHERENT_OF_CHANNELING_MAGIC",
    "INHERENT_OF_SPAWNING_MAGIC",
    "INHERENT_ARMOR_VS_UNDEAD",
    "INHERENT_ARMOR_VS_CHARR",
    "INHERENT_ARMOR_VS_TROLLS",
    "INHERENT_ARMOR_VS_PLANTS",
    "INHERENT_ARMOR_VS_SKELETONS",
    "INHERENT_ARMOR_VS_GIANTS",
    "INHERENT_ARMOR_VS_DWARVES",
    "INHERENT_ARMOR_VS_TENGU",
    "INHERENT_ARMOR_VS_DEMONS",
    "INHERENT_ARMOR_VS_DRAGONS",
    "INHERENT_ARMOR_VS_OGRES",
    "MOD_OF_DEVOTION",
    "MOD_OF_ENDURANCE",
    "MOD_OF_FORTITUDE",
];

// Utils-Items_Modstructs.au3: DefaultCreatePerfectModsByOSWeaponTypeMap, $shield
#[rustfmt::skip]
const SHIELD_MODS: &[&str] = &[
    "INSCRIPTION_I_CAN_SEE_CLEARLY_NOW",
    "INSCRIPTION_SWIFT_AS_THE_WIND",
    "INSCRIPTION_ONLY_THE_STRONG_SURVIVE",
];

/// Whether a weapon without a place for inscriptions has the best of what such weapons can have.
// Utils-Items_Modstructs.au3: HasPerfectMods
pub fn has_perfect_mods(item: &Item) -> bool {
    let text = text(item);
    let has = |name: &str| match digits(&format!("STRUCT_{name}")) {
        Some(digits) => text.contains(&digits),
        None => true,
    };
    let count = |lists: &[&[&str]]| {
        let names = lists.iter().copied().flatten();
        names.filter(|name| has(name)).count()
    };
    match weapon_name(item) {
        Some("Axe" | "Bow" | "Hammer" | "Sword" | "Dagger") => {
            MARTIAL_MODS.iter().any(|name| match *name {
                // Not if it only looks like it, because of an upgrade
                "INHERENT_ZEALOUS_STRENGTH" => has(name) && !has("MOD_ZEALOUS"),
                "INHERENT_VAMPIRIC_STRENGTH" => {
                    has(name) && !has("MOD_VAMPIRIC_3") && !has("MOD_VAMPIRIC_5")
                }
                name => has(name),
            })
        }
        Some("Staff") => count(&[CASTER_MODS, CASTER_AND_FOCUS]) > 0,
        // These have two of them
        Some("Wand") => count(&[CASTER_MODS, CASTER_AND_FOCUS]) > 1,
        Some("Focus") => count(&[FOCUS_MODS, CASTER_AND_FOCUS, SHIELD_AND_FOCUS]) > 1,
        Some("Shield") => count(&[SHIELD_MODS, SHIELD_AND_FOCUS]) > 1,
        // There are none of the others without a place for inscriptions
        Some(_) => true,
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gw_core::{ItemId, ModelId};

    // GWA2_ID_Items.au3: region Item Type IDs
    const SALVAGE: u32 = 0;
    const FOCUS_KIND: u32 = 12;
    const SHIELD: u32 = 24;
    const SWORD: u32 = 27;

    fn item(kind: u32, mods: &str) -> Item {
        let mut item = Item::new(ItemId(1), ModelId(1));
        item.kind = kind;
        let byte = |at| u8::from_str_radix(&mods[at..at + 2], 16).unwrap();
        item.mods = (0..mods.len()).step_by(2).map(byte).collect();
        item
    }

    fn inscribable(kind: u32, mods: &str) -> Item {
        let mut item = item(kind, mods);
        item.interaction = Item::INSCRIBABLE;
        item
    }

    fn valuable(name: &str) -> Worth {
        Worth::Valuable(name.to_owned())
    }

    #[test]
    fn a_ticked_rune_is_found_and_others_are_not() {
        let kept = KeptUpgrades::new(["Armor upgrades.Mesmer.Runes.Superior Domination Magic"]);
        let name = "STRUCT_MESMER_RUNES_SUPERIOR_DOMINATION_MAGIC";
        // Utils-Items_Modstructs.au3: 0302E8217701, then the one for Illusion Magic
        let rune = |digits: &str| item(SALVAGE, &format!("AABBCCDD{digits}0000"));
        assert_eq!(kept.worth(&rune("0302E8217701")), valuable(name));
        assert_eq!(kept.worth(&rune("0301E8217701")), Worth::Nothing);
    }

    #[test]
    fn the_description_in_brackets_is_not_part_of_a_name() {
        let kept = KeptUpgrades::new([
            "Mods.Sword.Suffix - Pommel.of Fortitude (Health +30)",
            "Inscriptions.Weapon.Martial.I have the power (Energy +5)",
            "Inscriptions.Weapon.Spellcasting.Hale and hearty (Energy +5 while Health is above 50%)",
        ]);
        let names = kept.mods.iter().map(|(_, (name, _))| name);
        let names: Vec<_> = names
            .chain(kept.inscriptions.iter().map(|(_, (name, _))| name))
            .collect();
        assert_eq!(
            names,
            [
                "STRUCT_MOD_OF_FORTITUDE",
                "STRUCT_INSCRIPTION_I_HAVE_THE_POWER",
                "STRUCT_INSCRIPTION_HALE_AND_HEARTY"
            ]
        );
    }

    #[test]
    fn what_stands_before_an_effect_tells_what_it_is() {
        // 001E4823, 30 health
        let kept = KeptUpgrades::new(["Mods.Sword.Suffix - Pommel.of Fortitude (Health +30)"]);
        let name = "STRUCT_MOD_OF_FORTITUDE";
        let digits = digits(name).unwrap();
        let with = |before: &str| inscribable(SWORD, &format!("0102{before}{digits}"));
        assert_eq!(kept.worth(&with("3025")), valuable(name));
        assert_eq!(kept.worth(&with("3225")), Worth::Nothing);
        assert!(matches!(kept.worth(&with("4025")), Worth::Unsure(_)));
        // At the very begin there is nothing before it
        let alone = inscribable(SWORD, &digits);
        assert!(matches!(kept.worth(&alone), Worth::Unsure(_)));
        // On another weapon it was not ticked
        let shield = inscribable(SHIELD, &format!("01023025{digits}"));
        assert_eq!(kept.worth(&shield), Worth::Nothing);
    }

    #[test]
    fn inscriptions_count_on_the_weapons_they_are_made_for() {
        let forget = "Inscriptions.Offhand.Focus.Forget me not (Halves skill recharge)";
        let kept = KeptUpgrades::new([forget]);
        let name = "STRUCT_INSCRIPTION_FORGET_ME_NOT";
        let mods = format!("01023225{}", digits(name).unwrap());
        assert_eq!(kept.worth(&inscribable(FOCUS_KIND, &mods)), valuable(name));
        assert_eq!(kept.worth(&inscribable(SHIELD, &mods)), Worth::Nothing);
    }

    #[test]
    fn an_upgrade_that_cannot_be_looked_for_keeps_all_that_could_have_it() {
        let kept = KeptUpgrades::new(["Armor upgrades.All.Runes.Not Known"]);
        let armour = item(SALVAGE, "00000000");
        assert!(matches!(kept.worth(&armour), Worth::Unsure(_)));
        assert_eq!(kept.worth(&inscribable(SWORD, "00000000")), Worth::Nothing);
        let kept = KeptUpgrades::new(["Something new.Name"]);
        for item in [armour, inscribable(SWORD, "00000000")] {
            assert!(matches!(kept.worth(&item), Worth::Unsure(_)));
        }
    }

    #[test]
    fn old_weapons_have_a_list_of_their_own_besides_what_is_ticked() {
        let ranger = digits("STRUCT_MOD_OF_THE_RANGER").unwrap();
        let old = item(SWORD, &ranger);
        let nothing = KeptUpgrades::default();
        assert_eq!(nothing.worth(&old), valuable("STRUCT_MOD_OF_THE_RANGER"));
        assert_eq!(nothing.worth(&item(SHIELD, &ranger)), Worth::Nothing);
        let heavy = item(SWORD, "E6016824");
        assert_eq!(nothing.worth(&heavy), Worth::Nothing);
        // One digit is missing in the source
        let kept = KeptUpgrades::new(["Mods.Sword.Prefix - Hilt.Heavy (Weakness)"]);
        assert_eq!(kept.worth(&heavy), valuable("STRUCT_MOD_HEAVY"));
    }

    #[test]
    fn every_upgrade_of_the_original_has_whole_bytes() {
        for (name, _) in MODS.iter() {
            assert!(
                digits(name).is_some_and(|digits| digits.len() % 2 == 0),
                "{name}"
            );
        }
    }

    #[test]
    fn perfect_mods_of_old_weapons() {
        let of = |name: &str| digits(&format!("STRUCT_{name}")).unwrap();
        // One is enough for a sword, a shield needs two
        let guided = of("INSCRIPTION_GUIDED_BY_FATE");
        assert!(has_perfect_mods(&item(SWORD, &guided)));
        assert!(!has_perfect_mods(&item(SWORD, "00000000")));
        let (one, two) = (of("INHERENT_ARMOR_VS_UNDEAD"), of("MOD_OF_DEVOTION"));
        assert!(!has_perfect_mods(&item(SHIELD, &one)));
        assert!(has_perfect_mods(&item(SHIELD, &format!("{one}{two}"))));
        // One of those with an odd number of digits in the source, whatever comes behind it
        let fire = "140A1824";
        assert!(has_perfect_mods(&item(
            SHIELD,
            &format!("{fire}FFFFFFFF{one}")
        )));
        // The strength that comes with an upgrade is none of its own
        let strength = of("INHERENT_ZEALOUS_STRENGTH");
        assert!(has_perfect_mods(&item(SWORD, &strength)));
        let upgrade = of("MOD_ZEALOUS");
        assert!(!has_perfect_mods(&item(
            SWORD,
            &format!("{strength}{upgrade}")
        )));
    }
}
