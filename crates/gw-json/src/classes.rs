//! What becomes of a new character in a campaign: its second profession, its skills and its attribute points.
//!
//! For each profession, `classes.json` names skills that it can learn in Cantha without a boss to capture them from. From those
//! that the character has, the most important ones go on its bar.

use std::collections::BTreeMap;

use gw_core::{AttributeId, Build, HeroId, Profession, SkillBook, SkillId};
use gw_data::{SKILLS, skills};
use serde::Deserialize;

use crate::format::Extra;

/// The classes, and what the user has chosen about them.
#[derive(Clone, Debug, PartialEq)]
pub struct Classes {
    plans: Vec<ClassPlan>,
    heroes: Vec<HeroBuild>,
    /// The second profession that the user wants. `None`: the one that goes best with the first.
    pub second: Option<Profession>,
    /// The character plays what is planned for it. Otherwise it keeps its skills and points as they are.
    pub makes_builds: bool,
    /// Skills that it needs for that are bought with its own gold.
    pub buys_skills: bool,
    /// Better armor is crafted, with gold from the storage chest.
    pub crafts_armor: bool,
    /// So are weapons.
    pub crafts_weapons: bool,
    /// The most gold for that in one town, with the materials.
    pub gear_gold: u32,
    /// Quests that the story does not need.
    pub side_quests: bool,
    /// Other characters of the account come along, if they are in the user's team.
    pub mercenaries: bool,
    /// The character gets heroes that do not take long, and takes them along.
    pub quick_heroes: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct ClassPlan {
    profession: Profession,
    second: Profession,
    /// The ranks at level 20. Before, all grow in the same proportion.
    attributes: Vec<(AttributeId, u32)>,
    /// In the order on the bar.
    skills: Vec<WantedSkill>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct WantedSkill {
    id: SkillId,
    /// 1 is the most important.
    importance: u8,
    attribute: Option<AttributeId>,
}

/// As it is in the file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanText {
    second: String,
    attributes: BTreeMap<String, u32>,
    skills: Vec<SkillText>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SkillText {
    Common(String, u8),
    OfAttribute(String, u8, String),
}

/// What a hero plays that joins on the way.
#[derive(Clone, Debug, PartialEq)]
struct HeroBuild {
    hero: HeroId,
    build: Build,
}

/// As it is in the file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HeroText {
    second: String,
    attributes: BTreeMap<String, u32>,
    skills: [String; 8],
}

/// Armor and weapons for a warrior in Kaineng Center, the dearest of all, cost about 25,000 gold with the prices that were
/// recorded in Shing Jea Monastery.
const GEAR_GOLD: u32 = 30_000;

/// Attribute points at the levels 1 to 20. Two quests give more, which are spent once the others are.
// https://guildwars.fandom.com/wiki/Attribute_Point, as in the table `character_level` of world/world.db
const POINTS: [u32; 20] = [
    0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 55, 65, 75, 85, 95, 110, 125, 140, 155, 170,
];

/// Points for each rank, on top of those below it.
// https://wiki.guildwars.com/wiki/Attribute_point, as in the table `attribute_cost` of world/world.db
const COSTS: [u32; 12] = [1, 2, 3, 4, 5, 6, 7, 9, 11, 13, 16, 20];

impl Default for Classes {
    fn default() -> Self {
        let texts: BTreeMap<String, PlanText> =
            serde_json::from_str(include_str!("classes.json")).unwrap_or_default();
        let plans = texts.iter().filter_map(|(name, text)| plan(name, text));
        let heroes: BTreeMap<String, HeroText> =
            serde_json::from_str(include_str!("campaign_heroes.json")).unwrap_or_default();
        let heroes = heroes.iter();
        let heroes = heroes.filter_map(|(name, text)| build_of_hero(name, text));
        Self {
            plans: plans.collect(),
            heroes: heroes.collect(),
            second: None,
            makes_builds: true,
            buys_skills: true,
            crafts_armor: true,
            crafts_weapons: true,
            gear_gold: GEAR_GOLD,
            side_quests: false,
            mercenaries: true,
            quick_heroes: true,
        }
    }
}

fn attribute(name: &str) -> Option<AttributeId> {
    skills::attribute(name).map(|id| AttributeId(id.0))
}

/// `None` if a name in it is wrong, which a test finds.
fn plan(name: &str, text: &PlanText) -> Option<ClassPlan> {
    let attributes = text.attributes.iter();
    let attributes = attributes.map(|(name, rank)| Some((attribute(name)?, *rank)));
    let mut attributes = attributes.collect::<Option<Vec<_>>>()?;
    attributes.sort_by_key(|(_, rank)| std::cmp::Reverse(*rank));
    let skills = text.skills.iter().map(|skill| {
        let (name, importance, of) = match skill {
            SkillText::Common(name, importance) => (name, importance, None),
            SkillText::OfAttribute(name, importance, of) => (name, importance, Some(of)),
        };
        Some(WantedSkill {
            id: SkillId(SKILLS.id(name)?.0),
            importance: *importance,
            attribute: match of {
                Some(of) => Some(attribute(of)?),
                None => None,
            },
        })
    });
    Some(ClassPlan {
        profession: Profession::from_name(name)?,
        second: Profession::from_name(&text.second)?,
        attributes,
        skills: skills.collect::<Option<_>>()?,
    })
}

/// `None` if a name in it is wrong, which a test finds.
fn build_of_hero(name: &str, text: &HeroText) -> Option<HeroBuild> {
    let hero = gw_data::heroes::by_name(name)?;
    let attributes = text.attributes.iter();
    let attributes = attributes.map(|(name, rank)| Some((attribute(name)?, *rank)));
    let mut skills = [None; 8];
    for (slot, name) in skills.iter_mut().zip(&text.skills) {
        *slot = Some(SkillId(SKILLS.id(name)?.0));
    }
    Some(HeroBuild {
        hero: hero.id,
        build: Build {
            primary: hero.profession?,
            secondary: Profession::from_name(&text.second),
            attributes: attributes.collect::<Option<_>>()?,
            skills,
        },
    })
}

impl Classes {
    /// What one of the heroes plays that join on the way. They come with skills that are hardly better than those of henchmen.
    pub fn build_of_hero(&self, hero: HeroId) -> Option<&Build> {
        let mut all = self.heroes.iter();
        all.find(|it| it.hero == hero).map(|it| &it.build)
    }

    pub fn builds_of_heroes(&self) -> impl Iterator<Item = &Build> {
        self.heroes.iter().map(|it| &it.build)
    }

    fn plan(&self, profession: Profession) -> Option<&ClassPlan> {
        self.plans.iter().find(|plan| plan.profession == profession)
    }

    pub(crate) fn wants(&self, extra: Extra) -> bool {
        match extra {
            Extra::SideQuests => self.side_quests,
            Extra::Mercenaries => self.mercenaries,
            Extra::QuickHeroes => self.quick_heroes,
        }
    }

    /// The second profession for a character. `None` if nothing is planned for its first one.
    pub fn second_for(&self, primary: Profession) -> Option<Profession> {
        let chosen = self.second.filter(|second| *second != primary);
        chosen.or_else(|| Some(self.plan(primary)?.second))
    }

    /// The attribute that matters most for a profession.
    pub fn main_attribute(&self, primary: Profession) -> Option<AttributeId> {
        Some(self.plan(primary)?.attributes.first()?.0)
    }

    /// What the character plays with what it has learned. `None` if nothing is planned for its profession.
    pub fn build(
        &self,
        primary: Profession,
        secondary: Option<Profession>,
        level: u8,
        book: &SkillBook,
    ) -> Option<Build> {
        let plan = self.plan(primary)?;
        let bar = plan.bar(secondary, |skill| book.knows(skill));
        let mut skills = [None; 8];
        for (slot, wanted) in skills.iter_mut().zip(&bar) {
            *slot = Some(wanted.id);
        }
        Some(Build {
            primary,
            secondary,
            attributes: plan.ranks(secondary, level, &bar),
            skills,
        })
    }

    /// The skills to buy of those that somebody teaches, in this order: each would be on the bar.
    pub fn to_learn(
        &self,
        primary: Profession,
        secondary: Option<Profession>,
        book: &SkillBook,
        taught: &[SkillId],
    ) -> Vec<SkillId> {
        let Some(plan) = self.plan(primary) else {
            return Vec::new();
        };
        let can = |skill| book.knows(skill) || taught.contains(&skill);
        let mut wanted = plan.bar(secondary, can);
        wanted.retain(|skill| !book.knows(skill.id));
        wanted.sort_by_key(|skill| skill.importance);
        wanted.into_iter().map(|skill| skill.id).collect()
    }
}

impl ClassPlan {
    fn is_of(&self, attribute: AttributeId, secondary: Option<Profession>) -> bool {
        let second = secondary.into_iter().flat_map(|second| {
            let primary = second.primary_attribute();
            second.attributes().filter(move |one| *one != primary)
        });
        self.profession
            .attributes()
            .chain(second)
            .any(|one| one == attribute)
    }

    /// The eight most important skills that the character has, in their order on the bar.
    fn bar(
        &self,
        secondary: Option<Profession>,
        has: impl Fn(SkillId) -> bool,
    ) -> Vec<WantedSkill> {
        let can_play = |id| {
            let of = skills::info(id).and_then(|info| info.profession);
            of.is_none_or(|of| of == self.profession || Some(of) == secondary)
        };
        let skills = self.skills.iter().enumerate();
        let mut best: Vec<_> = skills
            .filter(|(_, skill)| has(skill.id) && can_play(skill.id))
            .collect();
        best.sort_by_key(|(_, skill)| skill.importance);
        best.truncate(8);
        best.sort_by_key(|(place, _)| *place);
        best.into_iter().map(|(_, skill)| *skill).collect()
    }

    /// Ranks that the points of this level are enough for. Only attributes that do something for the bar get any.
    fn ranks(
        &self,
        secondary: Option<Profession>,
        level: u8,
        bar: &[WantedSkill],
    ) -> Vec<(AttributeId, u32)> {
        let is_used = |attribute| {
            self.profession.primary_attribute() == attribute
                || bar.iter().any(|skill| skill.attribute == Some(attribute))
        };
        // The first one is that of the weapon, or of most of the skills
        let first = self.attributes.first().map(|(attribute, _)| *attribute);
        let mut ranks: Vec<(AttributeId, u32, u32)> = self
            .attributes
            .iter()
            .filter(|(attribute, _)| self.is_of(*attribute, secondary))
            .filter(|(attribute, _)| Some(*attribute) == first || is_used(*attribute))
            .map(|(attribute, goal)| (*attribute, 0, *goal))
            .collect();
        let level = usize::from(level.clamp(1, 20));
        let mut left = POINTS[level - 1];
        let cost = |rank: u32| COSTS.get(rank as usize).copied();
        loop {
            let can_rise = ranks.iter_mut().filter(|(_, rank, goal)| {
                rank < goal && cost(*rank).is_some_and(|points| points <= left)
            });
            // The one that is the furthest from its goal
            let next = can_rise.min_by(|(_, a, goal_a), (_, b, goal_b)| {
                (a * goal_b, goal_b).cmp(&(b * goal_a, goal_a))
            });
            let Some((_, rank, _)) = next else {
                break;
            };
            left -= cost(*rank).unwrap_or(0);
            *rank += 1;
        }
        let ranks = ranks.into_iter().filter(|(_, rank, _)| *rank > 0);
        ranks
            .map(|(attribute, rank, _)| (attribute, rank))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RITUALIST: Option<Profession> = Some(Profession::Ritualist);

    fn skill(name: &str) -> SkillId {
        SkillId(SKILLS.id(name).unwrap().0)
    }

    fn book(names: &[&str]) -> SkillBook {
        let mut book = SkillBook::default();
        names.iter().for_each(|name| book.add(skill(name)));
        book
    }

    fn rank(build: &Build, name: &str) -> u32 {
        build.rank(attribute(name).unwrap())
    }

    fn cost(build: &Build) -> u32 {
        let ranks = build.attributes.iter().map(|(_, rank)| *rank as usize);
        ranks.map(|rank| COSTS[..rank].iter().sum::<u32>()).sum()
    }

    /// Each name in the file is right, each class has a full bar, and each skill is of one of its two professions.
    #[test]
    fn all_classes_of_factions_are_planned() {
        let classes = Classes::default();
        for class in [
            Profession::Warrior,
            Profession::Ranger,
            Profession::Monk,
            Profession::Necromancer,
            Profession::Mesmer,
            Profession::Elementalist,
            Profession::Assassin,
            Profession::Ritualist,
        ] {
            let plan = classes.plan(class).unwrap_or_else(|| panic!("{class:?}"));
            assert_ne!(plan.second, class);
            let (second, second_primary) = (Some(plan.second), plan.second.primary_attribute());
            for wanted in &plan.skills {
                let info = skills::info(wanted.id).unwrap();
                assert!(!info.is_elite, "{}", info.name);
                let of = info.profession;
                assert!(
                    of.is_none() || of == Some(class) || of == second,
                    "{}",
                    info.name
                );
                let attribute = wanted.attribute;
                assert!(
                    attribute.is_none_or(|one| one == second_primary || plan.is_of(one, second)),
                    "{}",
                    info.name
                );
            }
            assert_eq!(plan.bar(second, |_| true).len(), 8, "{class:?}");
            // Without the second profession too, as it comes only after some quests
            assert_eq!(plan.bar(None, |_| true).len(), 8, "{class:?}");
        }
    }

    /// Each name in the file is right, the skills are of the two professions, and a hero of level 20 has the points for it.
    #[test]
    fn heroes_that_join_on_the_way_have_builds() {
        let classes = Classes::default();
        for name in ["OGDEN", "VEKK", "GWEN", "MOX"] {
            let hero = gw_data::heroes::by_name(name).unwrap();
            let build = classes.build_of_hero(hero.id).unwrap();
            let own = [Some(build.primary), build.secondary];
            for id in build.skills {
                let info = skills::info(id.unwrap()).unwrap();
                let of = info.profession;
                assert!(of.is_none() || own.contains(&of), "{name}: {}", info.name);
            }
            for (attribute, _) in &build.attributes {
                let mut of_own = own.iter().flatten().flat_map(|it| it.attributes());
                assert!(of_own.any(|it| it == *attribute), "{name}: {attribute:?}");
            }
            // https://wiki.guildwars.com/wiki/Attribute_point
            assert!((190..=200).contains(&cost(build)), "{name}");
        }
    }

    #[test]
    fn the_most_important_skills_that_it_knows_are_on_the_bar() {
        let classes = Classes::default();
        let known = book(&[
            "HEALING_SIGNET",
            "GASH",
            "POWER_ATTACK",
            "SEVER_ARTERY",
            "SPLINTER_WEAPON",
        ]);
        let bar = |second| {
            let build = classes.build(Profession::Warrior, second, 5, &known);
            build.unwrap().skills
        };
        let names = |names: [&str; 8]| names.map(|name| SKILLS.id(name).map(|id| SkillId(id.0)));
        assert_eq!(
            bar(None),
            names([
                "SEVER_ARTERY",
                "GASH",
                "POWER_ATTACK",
                "HEALING_SIGNET",
                "",
                "",
                "",
                ""
            ])
        );
        assert_eq!(
            bar(RITUALIST),
            names([
                "SPLINTER_WEAPON",
                "SEVER_ARTERY",
                "GASH",
                "POWER_ATTACK",
                "HEALING_SIGNET",
                "",
                "",
                ""
            ])
        );
    }

    #[test]
    fn the_points_of_the_level_are_enough_and_go_where_they_help() {
        let classes = Classes::default();
        let build = |level, known: &[&str]| {
            let build = classes.build(Profession::Warrior, RITUALIST, level, &book(known));
            build.unwrap()
        };
        let all = [
            "SEVER_ARTERY",
            "GASH",
            "SPLINTER_WEAPON",
            "HEALING_SIGNET",
            "POWER_ATTACK",
        ];
        assert_eq!(build(1, &all).attributes, []);
        for (level, points) in [(2, 5), (10, 45), (20, 170)] {
            let build = build(level, &all);
            // No rank costs more than what may be left over
            assert!(cost(&build) <= points, "{build:?}");
            assert!(cost(&build) + 20 > points, "{build:?}");
            let sword = rank(&build, "Swordsmanship");
            assert!(sword >= rank(&build, "Channeling Magic"));
        }
        // Without the skill that needs it, Channeling Magic is left out, and the sword gets the points
        let without = build(10, &["SEVER_ARTERY", "GASH"]);
        assert_eq!(rank(&without, "Channeling Magic"), 0);
        let with = build(10, &all);
        assert!(rank(&without, "Swordsmanship") > rank(&with, "Swordsmanship"));
    }

    #[test]
    fn only_what_would_be_on_the_bar_is_bought() {
        let classes = Classes::default();
        let taught = ["SAVAGE_SLASH", "SPRINT", "SPLINTER_WEAPON", "GASH"].map(skill);
        let known = book(&["SEVER_ARTERY"]);
        let warrior = Profession::Warrior;
        assert_eq!(
            classes.to_learn(warrior, RITUALIST, &known, &taught),
            ["GASH", "SPLINTER_WEAPON", "SAVAGE_SLASH"].map(skill)
        );
        assert_eq!(
            classes.to_learn(warrior, None, &known, &taught),
            ["GASH", "SAVAGE_SLASH"].map(skill)
        );
        // With eight better ones, the savage slash is not worth its price
        let known = book(&[
            "SEVER_ARTERY",
            "GASH",
            "FINAL_THRUST",
            "HEALING_SIGNET",
            "RESURRECTION_SIGNET",
            "SUN_AND_MOON_SLASH",
            "FOR_GREAT_JUSTICE",
        ]);
        assert_eq!(
            classes.to_learn(warrior, RITUALIST, &known, &taught),
            [skill("SPLINTER_WEAPON")]
        );
    }

    #[test]
    fn the_user_can_choose_the_second_profession() {
        let mut classes = Classes::default();
        let warrior = Profession::Warrior;
        assert_eq!(classes.second_for(warrior), RITUALIST);
        classes.second = Some(Profession::Monk);
        assert_eq!(classes.second_for(warrior), Some(Profession::Monk));
        // A monk cannot be it twice
        assert_eq!(
            classes.second_for(Profession::Monk),
            Some(Profession::Elementalist)
        );
    }
}
