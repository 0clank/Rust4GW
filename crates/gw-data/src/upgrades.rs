//! What runes and insignias do. The game only has it as text, so it is from the wiki:
//! <https://wiki.guildwars.com/wiki/Rune> and <https://wiki.guildwars.com/wiki/Insignia>.

use std::collections::BTreeMap;

use gw_core::Profession;

use crate::{AttributeId, MODS, skills};

/// Something that an upgrade gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gives {
    /// Ranks of an attribute. Of several runes for the same one, only the best counts.
    Ranks(AttributeId, u32),
    /// Each one counts, also those of several runes for the same attribute.
    Health(i32),
    /// Only the best counts.
    HealthOnce(u32),
    Energy(u32),
    /// On the chest, on the legs, and on each other piece.
    HealthByPiece([u32; 3]),
    EnergyByPiece([u32; 3]),
    /// Armor of the piece it is on, and when. Empty for always.
    Armor(i32, &'static str),
    /// Points less from each hit of physical damage. Of runes, only the best counts.
    LessPhysical(u32),
    /// These conditions end 20% sooner.
    Shorter([&'static str; 2]),
    /// What has no number here.
    Other(&'static str),
}

use Gives::{Armor, EnergyByPiece, HealthByPiece, HealthOnce, LessPhysical, Other, Shorter};

/// A rune or an insignia.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Upgrade {
    pub is_rune: bool,
    /// `None`: for all.
    pub profession: Option<Profession>,
    pub gives: Vec<Gives>,
}

const RUNES: [(&str, &[Gives]); 12] = [
    ("MINOR_VIGOR", &[HealthOnce(30)]),
    ("MAJOR_VIGOR", &[HealthOnce(41)]),
    ("SUPERIOR_VIGOR", &[HealthOnce(50)]),
    ("VITAE", &[Gives::Health(10)]),
    ("ATTUNEMENT", &[Gives::Energy(2)]),
    ("CLARITY", &[Shorter(["Blind", "Weakness"])]),
    ("PURITY", &[Shorter(["Disease", "Poison"])]),
    ("RECOVERY", &[Shorter(["Dazed", "Deep Wound"])]),
    ("RESTORATION", &[Shorter(["Bleeding", "Crippled"])]),
    ("MINOR_ABSORPTION", &[LessPhysical(1)]),
    ("MAJOR_ABSORPTION", &[LessPhysical(2)]),
    ("SUPERIOR_ABSORPTION", &[LessPhysical(3)]),
];

const ELEMENTAL: &str = "against elemental damage";
const PHYSICAL: &str = "against physical damage";

#[rustfmt::skip]
const INSIGNIAS: [(&str, &[Gives]); 45] = [
    ("SURVIVOR", &[HealthByPiece([15, 10, 5])]),
    ("RADIANT", &[EnergyByPiece([3, 2, 1])]),
    ("STALWART", &[Armor(10, PHYSICAL)]),
    ("BRAWLERS", &[Armor(10, "while attacking")]),
    ("BLESSED", &[Armor(10, "while enchanted")]),
    ("HERALDS", &[Armor(10, "while holding an item")]),
    ("SENTRYS", &[Armor(10, "in a stance")]),
    ("DREADNOUGHT", &[Armor(10, ELEMENTAL)]),
    ("KNIGHTS", &[LessPhysical(3)]),
    ("LIEUTENANTS", &[Armor(-20, ""), Other("hexes end 20% sooner, 5% less damage dealt")]),
    ("SENTINELS", &[Armor(20, "against elemental damage, with 13 Strength")]),
    ("STONEFIST", &[Other("foes stay knocked down 1 second longer, up to 3 seconds")]),
    ("FROSTBOUND", &[Armor(15, "against cold damage")]),
    ("PYREBOUND", &[Armor(15, "against fire damage")]),
    ("SCOUTS", &[Armor(10, "with a preparation")]),
    ("STORMBOUND", &[Armor(15, "against lightning damage")]),
    ("EARTHBOUND", &[Armor(15, "against earth damage")]),
    ("BEASTMASTERS", &[Armor(10, "while the pet is alive")]),
    ("WANDERERS", &[Armor(10, ELEMENTAL)]),
    ("DISCIPLES", &[Armor(15, "with a condition")]),
    ("ANCHORITES", &[Armor(5, "with 1 skill recharging"), Armor(5, "with 3 skills recharging"), Armor(5, "with 5 skills recharging")]),
    ("BLIGHTERS", &[Armor(20, "while hexed")]),
    ("BLOODSTAINED", &[Other("spells that use corpses are cast 25% faster")]),
    ("BONELACE", &[Armor(15, "against piercing damage")]),
    ("MINION_MASTERS", &[Armor(5, "with 1 minion"), Armor(5, "with 3 minions"), Armor(5, "with 5 minions")]),
    ("TORMENTORS", &[Armor(10, ""), Other("more holy damage taken: 6 on the chest, 4 on the legs, 2 on others")]),
    ("UNDERTAKERS", &[Armor(5, "below 80% health"), Armor(5, "below 60% health"), Armor(5, "below 40% health"), Armor(5, "below 20% health")]),
    ("VIRTUOSOS", &[Armor(15, "while using a skill")]),
    ("ARTIFICERS", &[Armor(3, "for each signet on the skill bar")]),
    ("PRODIGYS", &[Armor(5, "with 1 skill recharging"), Armor(5, "with 3 skills recharging"), Armor(5, "with 5 skills recharging")]),
    ("AEROMANCER", &[Armor(10, ELEMENTAL), Armor(10, "against lightning damage")]),
    ("GEOMANCER", &[Armor(10, ELEMENTAL), Armor(10, "against earth damage")]),
    ("HYDROMANCER", &[Armor(10, ELEMENTAL), Armor(10, "against cold damage")]),
    ("PYROMANCER", &[Armor(10, ELEMENTAL), Armor(10, "against fire damage")]),
    ("PRISMATIC", &[Armor(5, "with 9 Air Magic"), Armor(5, "with 9 Earth Magic"), Armor(5, "with 9 Fire Magic"), Armor(5, "with 9 Water Magic")]),
    ("INFILTRATORS", &[Armor(10, PHYSICAL), Armor(10, "against piercing damage")]),
    ("NIGHTSTALKERS", &[Armor(15, "while attacking")]),
    ("SABOTEURS", &[Armor(10, PHYSICAL), Armor(10, "against slashing damage")]),
    ("VANGUARDS", &[Armor(10, PHYSICAL), Armor(10, "against blunt damage")]),
    ("GHOST_FORGE", &[Armor(15, "with a weapon spell")]),
    ("MYSTICS", &[Armor(15, "while using a skill")]),
    ("SHAMANS", &[Armor(5, "with 1 spirit"), Armor(5, "with 2 spirits"), Armor(5, "with 3 spirits")]),
    ("CENTURIONS", &[Armor(10, "with a shout, echo or chant")]),
    ("FORSAKEN", &[Armor(10, "while not enchanted")]),
    ("WINDWALKER", &[Armor(5, "with 1 enchantment"), Armor(5, "with 2 enchantments"), Armor(5, "with 3 enchantments"), Armor(5, "with 4 enchantments")]),
];

/// By the name as people write it: `Superior Vigor`, `Minor Shadow Arts`.
pub fn rune(name: &str) -> Option<Upgrade> {
    find("RUNES", name)
}

/// Such as `Sentry's` or `Blessed`.
pub fn insignia(name: &str) -> Option<Upgrade> {
    find("INSIGNIAS", name)
}

/// By the name in [`MODS`], with or without `STRUCT_`, as recordings have it.
pub fn of_mod(name: &str) -> Option<Upgrade> {
    let name = name.strip_prefix("STRUCT_").unwrap_or(name);
    let (owner, rest) = name.split_once('_')?;
    let profession = Profession::ALL
        .into_iter()
        .find(|it| it.name().eq_ignore_ascii_case(owner));
    if profession.is_none() && owner != "ALL" {
        return None;
    }
    let (is_rune, name) = match rest.strip_prefix("RUNES_") {
        Some(name) => (true, name),
        None => (false, rest.strip_prefix("INSIGNIAS_")?),
    };
    let table: &[(&str, &[Gives])] = if is_rune { &RUNES } else { &INSIGNIAS };
    let known = table.iter().find(|(other, _)| *other == name);
    let gives = match known {
        Some((_, gives)) => gives.to_vec(),
        None if is_rune => of_attribute(name)?,
        None => return None,
    };
    Some(Upgrade {
        is_rune,
        profession,
        gives,
    })
}

fn find(kind: &str, name: &str) -> Option<Upgrade> {
    let name = name.replace(['\'', '’'], "").replace(' ', "_");
    let end = format!("_{kind}_{}", name.to_uppercase());
    let (name, _) = MODS.iter().find(|(other, _)| other.ends_with(&end))?;
    of_mod(name)
}

fn of_attribute(name: &str) -> Option<Vec<Gives>> {
    let (size, attribute) = name.split_once('_')?;
    let attribute = attribute.replace('_', " ");
    let attribute = skills::attribute(&attribute)?;
    Some(match size {
        "MINOR" => vec![Gives::Ranks(attribute, 1)],
        "MAJOR" => vec![Gives::Ranks(attribute, 2), Gives::Health(-35)],
        "SUPERIOR" => vec![Gives::Ranks(attribute, 3), Gives::Health(-75)],
        _ => return None,
    })
}

/// What all upgrades of a character give together, without what depends on the fight.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Total {
    pub health: i32,
    pub energy: u32,
    pub ranks: BTreeMap<AttributeId, u32>,
}

/// `insignias` are in the order head, chest, hands, legs, feet.
pub fn total(runes: &[Upgrade], insignias: &[Upgrade]) -> Total {
    let mut total = Total::default();
    let mut best = 0;
    let pieces = insignias.iter().enumerate();
    let pieces = pieces.map(|(place, it)| (it, [2, 0, 2, 1, 2].get(place).copied().unwrap_or(2)));
    for (upgrade, piece) in pieces.chain(runes.iter().map(|it| (it, 2))) {
        for gives in &upgrade.gives {
            match *gives {
                Gives::Ranks(attribute, ranks) => {
                    let old = total.ranks.entry(attribute).or_default();
                    *old = ranks.max(*old);
                }
                Gives::Health(points) => total.health += points,
                HealthOnce(points) => best = points.max(best),
                Gives::Energy(points) => total.energy += points,
                HealthByPiece(points) => total.health += points[piece] as i32,
                EnergyByPiece(points) => total.energy += points[piece],
                Armor(..) | LessPhysical(_) | Shorter(_) | Other(_) => {}
            }
        }
    }
    total.health += best as i32;
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rune_and_insignia_of_the_game_does_something() {
        let mods = MODS.iter().map(|(name, _)| name);
        let ours = mods.filter(|name| name.contains("_RUNES_") || name.contains("_INSIGNIAS_"));
        let ours: Vec<_> = ours.collect();
        assert_eq!(ours.len(), 183);
        for name in ours {
            assert!(
                of_mod(name).is_some_and(|it| !it.gives.is_empty()),
                "{name}"
            );
        }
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
