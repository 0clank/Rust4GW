//! Which armor and weapons a character has crafted in which town of a campaign, and out of what.
//!
//! What a crafter wants is not in the memory of the game, so `gear.json` has it from the wiki.

use std::collections::BTreeMap;

use gw_core::{AttributeId, Build, MapId, ModelId, Position, Profession};
use gw_data::{ITEM_TYPES, ITEMS, maps, skills};
use gw_engine::{Offer, Recipe};
use serde::Deserialize;

/// The pieces of a set, the most important first. The amounts of materials in the file are in this order.
// How often each is hit: https://wiki.guildwars.com/wiki/Armor_rating
const PIECES: [&str; 5] = [
    "TYPE_CHEST_ARMOR",
    "TYPE_LEG_ARMOR",
    "TYPE_FOOT_ARMOR",
    "TYPE_HAND_ARMOR",
    HEAD,
];
const HEAD: &str = "TYPE_HEADGEAR_ARMOR";

/// A town with crafters.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Town {
    /// How the names of the map begin, whatever festival there is.
    town: String,
    /// The trader for basic materials, and that for rare ones.
    basic: [f32; 2],
    rare: [f32; 2],
    /// Sets that are equally good, by profession.
    armor: BTreeMap<String, Vec<Set>>,
    weapons: Weapons,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Set {
    #[serde(rename = "crafter")]
    _crafter: String,
    at: [f32; 2],
    /// For each piece.
    gold: u32,
    armor: u32,
    /// For each of [`PIECES`]. What takes nothing is not made.
    materials: BTreeMap<String, [u32; 5]>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Weapons {
    #[serde(rename = "crafter")]
    _crafter: String,
    at: [f32; 2],
    /// For each.
    gold: u32,
    /// The rank that they need.
    needs: u32,
    of: BTreeMap<String, Vec<Weapon>>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Weapon {
    #[serde(rename = "type")]
    kind: String,
    /// The one that it is good for.
    attribute: String,
    /// The one that it needs, if it is another one.
    needs: Option<String>,
    /// Its highest damage, or the armor of a shield.
    worth: u32,
    materials: BTreeMap<String, u32>,
}

fn position([x, y]: [f32; 2]) -> Position {
    Position::new(x, y)
}

/// The town that a map is, if something is crafted there for a campaign.
pub fn town(map: MapId) -> Option<Town> {
    let towns: Vec<Town> = serde_json::from_str(include_str!("gear.json")).unwrap_or_default();
    let mut towns = towns.into_iter();
    towns.find(|town| maps::names(map).any(|name| name.starts_with(&town.town)))
}

fn attribute(name: &str) -> Option<AttributeId> {
    skills::attribute(name).map(|id| AttributeId(id.0))
}

/// `None` if a name is wrong, which a test finds.
fn materials<'a>(all: impl Iterator<Item = (&'a String, u32)>) -> Option<Vec<(ModelId, u32)>> {
    let some = all.filter(|(_, pieces)| *pieces > 0);
    some.map(|(name, pieces)| Some((ModelId(ITEMS.id(name)?.0), pieces)))
        .collect()
}

/// What the file has for a profession.
fn of<T>(all: &BTreeMap<String, Vec<T>>, profession: Profession) -> impl Iterator<Item = &T> {
    let mut all = all.iter();
    let found = all.find(|(name, _)| Profession::from_name(name) == Some(profession));
    found.into_iter().flat_map(|(_, all)| all)
}

impl Town {
    /// The traders for basic materials and for rare ones.
    pub fn traders(&self) -> (Position, Position) {
        (position(self.basic), position(self.rare))
    }

    /// The rank that somebody needs for the weapons that are made here.
    pub fn rank_for_weapons(&self) -> u32 {
        self.weapons.needs
    }

    /// The sets of armor for a profession. The headpiece raises `main`.
    pub fn armor(&self, profession: Profession, main: Option<AttributeId>) -> Vec<Offer> {
        let sets = of(&self.armor, profession);
        sets.map(|set| {
            let pieces = PIECES.iter().enumerate();
            let recipes = pieces.filter_map(|(place, piece)| {
                let amounts = set.materials.iter();
                let materials = materials(amounts.map(|(name, all)| (name, all[place])))?;
                (!materials.is_empty()).then_some(Recipe {
                    kind: ITEM_TYPES.id(piece)?.0,
                    attribute: main.filter(|_| *piece == HEAD),
                    worth: set.armor,
                    gold: set.gold,
                    materials,
                })
            });
            Offer {
                crafter: position(set.at),
                recipes: recipes.collect(),
            }
        })
        .collect()
    }

    /// The weapons for a profession that the character can use with its ranks.
    pub fn weapons(&self, profession: Profession, build: &Build) -> Offer {
        let recipes = of(&self.weapons.of, profession).filter_map(|weapon| {
            let good_for = attribute(&weapon.attribute)?;
            let needs = match &weapon.needs {
                Some(other) => attribute(other)?,
                None => good_for,
            };
            let amounts = weapon.materials.iter();
            (build.rank(needs) >= self.weapons.needs).then_some(Recipe {
                kind: ITEM_TYPES.id(&weapon.kind)?.0,
                attribute: Some(good_for),
                worth: weapon.worth,
                gold: self.weapons.gold,
                materials: materials(amounts.map(|(name, pieces)| (name, *pieces)))?,
            })
        });
        Offer {
            crafter: position(self.weapons.at),
            recipes: recipes.collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classes::Classes;

    // GWA2_ID_Maps.au3: ID_SHING_JEA_MONASTERY, its version at the Dragon Festival, ID_SEITUNG_HARBOR,
    // ID_KAINENG_CENTER and ID_MARKETPLACE
    const SHING_JEA: MapId = MapId(242);
    const DRAGON_FESTIVAL: MapId = MapId(815);
    const SEITUNG: MapId = MapId(250);
    const KAINENG: MapId = MapId(194);
    const MARKETPLACE: MapId = MapId(303);

    const CLASSES: [Profession; 8] = [
        Profession::Warrior,
        Profession::Ranger,
        Profession::Monk,
        Profession::Necromancer,
        Profession::Mesmer,
        Profession::Elementalist,
        Profession::Assassin,
        Profession::Ritualist,
    ];

    fn build(profession: Profession, level: u8) -> Build {
        let classes = Classes::default();
        let second = classes.second_for(profession);
        let all = gw_data::SKILLS.iter().map(|(_, id)| gw_core::SkillId(id.0));
        let mut book = gw_core::SkillBook::default();
        all.for_each(|skill| book.add(skill));
        classes.build(profession, second, level, &book).unwrap()
    }

    /// The totals of the wiki for a whole set, such as https://wiki.guildwars.com/wiki/Ritualist_Canthan_armor.
    #[test]
    fn a_set_costs_what_the_wiki_says() {
        let total = |offer: &Offer, name: &str| -> u32 {
            let model = ITEMS.id(name).unwrap().0;
            let all = offer.recipes.iter().flat_map(|recipe| &recipe.materials);
            let of = all.filter(|(material, _)| material.0 == model);
            of.map(|(_, pieces)| pieces).sum()
        };
        let sets = |map, class| town(map).unwrap().armor(class, None);
        let [steel, _] = &sets(KAINENG, Profession::Ritualist)[..] else {
            panic!("two crafters make armor for a ritualist");
        };
        assert_eq!(total(steel, "BOLT_OF_CLOTH"), 200);
        assert_eq!(total(steel, "STEEL_INGOT"), 32);
        // The head is of something else
        let [linen, damask] = &sets(KAINENG, Profession::Monk)[..] else {
            panic!("two crafters make armor for a monk");
        };
        assert_eq!(total(linen, "BOLT_OF_CLOTH"), 175);
        assert_eq!(total(linen, "BOLT_OF_LINEN"), 28);
        assert_eq!(total(damask, "BOLT_OF_DAMASK"), 28);
        assert_eq!(total(damask, "VIAL_OF_INK"), 4);
        let first = &sets(SHING_JEA, Profession::Necromancer)[0];
        assert_eq!(total(first, "TANNED_HIDE_SQUARE"), 7);
        assert_eq!(total(first, "PILE_OF_GLITTERING_DUST"), 1);
        assert!(first.recipes.iter().all(|recipe| recipe.gold == 20));
        // https://wiki.guildwars.com/wiki/Necromancer_Shing_Jea_armor
        let better = &sets(SEITUNG, Profession::Necromancer)[0];
        assert_eq!(total(better, "TANNED_HIDE_SQUARE"), 42);
        assert_eq!(total(better, "PILE_OF_GLITTERING_DUST"), 6);
        let is_as_told = |recipe: &Recipe| (recipe.gold, recipe.worth) == (200, 45);
        assert!(better.recipes.iter().all(is_as_told));
    }

    /// Each name in the file is right: a wrong one leaves something out.
    #[test]
    fn every_class_gets_a_whole_set_and_weapons_in_each_town() {
        for map in [SHING_JEA, SEITUNG, KAINENG] {
            let town = town(map).unwrap();
            for class in CLASSES {
                let main = Classes::default().main_attribute(class);
                let sets = town.armor(class, main);
                let whole = sets.iter().filter(|set| set.recipes.len() == 5);
                assert!(whole.count() > 0, "{class:?} in {map}");
                for set in &sets {
                    for (place, recipe) in set.recipes.iter().enumerate() {
                        let is_head = place == 4;
                        assert_eq!(recipe.attribute.is_some(), is_head, "{class:?} in {map}");
                    }
                }
                // At level 20 each can use its weapon. A warrior never has the strength for the shield of Kaineng Center
                let weapons = town.weapons(class, &build(class, 20)).recipes;
                let has_shield = class == Profession::Warrior && map != KAINENG;
                let count = if has_shield { 2 } else { 1 };
                assert_eq!(weapons.len(), count, "{class:?} in {map}");
            }
        }
        assert!(town(MARKETPLACE).is_none());
        assert!(town(DRAGON_FESTIVAL).is_some());
    }

    #[test]
    fn a_weapon_is_only_made_once_the_character_has_the_rank_for_it() {
        let needs = |level| {
            let town = town(KAINENG).unwrap();
            let weapons = town.weapons(Profession::Ranger, &build(Profession::Ranger, level));
            weapons.recipes.len()
        };
        assert_eq!((needs(5), needs(20)), (0, 1));
    }
}
