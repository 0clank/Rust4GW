//! What the character, its heroes and the henchmen are at a certain level, with the gear that they have by then.

use std::collections::BTreeMap;

use gw_core::{AttributeId, Build, HeroId, Item, Profession, SkillId};
use gw_data::{ITEM_TYPES, skills};
use gw_json::teams::Teams;
use gw_record::Worn;
use gw_record::world::{self, SeenBuild};
use gw_sim::{Character, Sheet};

use super::super::{
    Answer, Loader, armor_of_character, energy_of, id_of, modes, profession_of, weapons,
};
use super::story::Heroes;

/// https://wiki.guildwars.com/wiki/Health
const HEALTH: u32 = 80;
const HEALTH_OF_LEVEL: u32 = 20;
/// A hero or henchman has so much armor for each level, and what its profession has more.
// https://wiki.guildwars.com/wiki/Armor_rating
const ARMOR_OF_LEVEL: i32 = 3;
const LEVELS: u8 = 20;
/// https://wiki.guildwars.com/wiki/Journey_to_the_North
const WEAPON_WHEN_LIFTED: u32 = 12;
const OTHER_WHEN_LIFTED: u32 = 9;
const OTHERS_WHEN_LIFTED: usize = 3;
/// Chest, legs, feet, hands and head, as a build has them.
const PIECES: [&str; 5] = [
    "TYPE_CHEST_ARMOR",
    "TYPE_LEG_ARMOR",
    "TYPE_FOOT_ARMOR",
    "TYPE_HAND_ARMOR",
    "TYPE_HEADGEAR_ARMOR",
];
/// The bytes that say that the one before them is energy, as on the staffs of Hiroyuki in Shing Jea Monastery.
const ENERGY: [u8; 2] = [0xC8, 0x62];

/// By the attribute in which somebody is best, and else by the profession: the weapon, as the original and the wiki name it.
// https://wiki.guildwars.com/wiki/Weapon
const WEAPONS: [(&str, &str, &str); 8] = [
    ("Axe Mastery", "TYPE_AXE", "axe"),
    ("Hammer Mastery", "TYPE_HAMMER", "hammer"),
    ("Swordsmanship", "TYPE_SWORD", "sword"),
    ("Marksmanship", "TYPE_BOW", "recurve bow"),
    ("Dagger Mastery", "TYPE_DAGGER", "daggers"),
    ("Scythe Mastery", "TYPE_SCYTHE", "scythe"),
    ("Spear Mastery", "TYPE_SPEAR", "spear"),
    ("", "TYPE_STAFF", "staff"),
];

pub(super) fn is_mercenary(hero: HeroId) -> bool {
    gw_data::heroes::by_id(hero).is_some_and(gw_data::Hero::is_mercenary)
}

pub(super) fn health_at(level: u8) -> u32 {
    HEALTH + HEALTH_OF_LEVEL * u32::from(level)
}

/// The armor of one who gets better with each level.
fn armor_at(level: u8, profession: Option<Profession>) -> i32 {
    let most = i32::from(LEVELS) * ARMOR_OF_LEVEL;
    i32::from(level.min(LEVELS)) * ARMOR_OF_LEVEL + armor_of_character(profession) - most
}

fn is(item: &Item, kind: &str) -> bool {
    ITEM_TYPES.id(kind).is_some_and(|it| it.0 == item.kind)
}

/// The energy that a weapon gives.
fn energy_of_item(item: &Item) -> u32 {
    let (mods, _) = item.mods.as_chunks::<4>();
    let energy = mods.iter().filter(|it| it[2..] == ENERGY);
    energy.map(|it| u32::from(it[1])).sum()
}

fn name_of(attribute: AttributeId) -> Option<&'static str> {
    skills::attribute_name(gw_data::AttributeId(attribute.0))
}

impl Loader<'_> {
    /// How somebody fights with the levels, ranks, skills and gear that it has.
    pub(super) fn fighter(&mut self, sheet: &Sheet) -> Answer<Character> {
        let bar = sheet.skills.iter();
        let skills: Vec<u32> = bar.map(|it| it.map_or(0, |id| id.0)).collect();
        let (level, ranks) = match sheet.is_lifted {
            true => (LEVELS, self.lifted_ranks(sheet, &skills)?),
            false => (sheet.level, sheet.ranks.clone()),
        };
        let ranks = ranks.iter();
        let ranks = ranks.filter_map(|(id, rank)| Some((name_of(*id)?.to_owned(), *rank)));
        let build = SeenBuild {
            is_hero: sheet.hero.is_some(),
            skills,
            ranks: ranks.collect(),
            ..self.of_level(level, sheet.primary)
        };
        let build = match sheet.hero {
            // https://wiki.guildwars.com/wiki/Mercenary_Hero: they come without weapons, and the bot gives them none
            Some(hero) if is_mercenary(hero) => build,
            Some(_) => self.armed(build),
            None => {
                let armor = PIECES.map(|piece| {
                    let item = sheet.worn.iter().find(|item| is(item, piece));
                    let has = item.map_or(0, |item| gw_api::item_stats::armor(item) as i32);
                    match sheet.is_lifted {
                        true => armor_of_character(sheet.primary),
                        false => has,
                    }
                });
                let weapons = sheet
                    .worn
                    .iter()
                    .filter(|it| !PIECES.iter().any(|of| is(it, of)));
                let more: u32 = weapons.map(energy_of_item).sum();
                SeenBuild {
                    armor: Some(armor),
                    max_energy: build.max_energy.map(|energy| energy + more),
                    worn: sheet.worn.iter().map(gw_record::worn).collect(),
                    ..build
                }
            }
        };
        let build = SeenBuild {
            secondary: sheet.secondary.map(|it| it.name().to_owned()),
            ..build
        };
        Ok(self.character(&build, &[])?.level(sheet.level))
    }

    /// The ranks of a player whom Eye of the North treats as one of level 20: 12 for the weapon and 9 for the primary attribute and two
    /// more that it uses, or three more if it has no rank in that of the weapon.
    // https://wiki.guildwars.com/wiki/Journey_to_the_North
    fn lifted_ranks(&mut self, sheet: &Sheet, bar: &[u32]) -> Answer<Vec<(AttributeId, u32)>> {
        self.learn(bar)?;
        let own = [sheet.primary, sheet.secondary].into_iter().flatten();
        let own: Vec<AttributeId> = own.flat_map(Profession::attributes).collect();
        let wields = sheet.worn.iter().find_map(gw_api::item_stats::attribute);
        let wields = wields.filter(|it| own.contains(it));
        let mut ranks: Vec<_> = wields
            .map(|it| (it, WEAPON_WHEN_LIFTED))
            .into_iter()
            .collect();
        let most = ranks.len() + OTHERS_WHEN_LIFTED + usize::from(wields.is_none());
        let used = bar.iter().filter_map(|id| {
            let name = self.skills.get(id)?.attribute.as_deref()?;
            skills::attribute(name).map(|id| AttributeId(id.0))
        });
        let primary = sheet.primary.map(Profession::primary_attribute);
        for attribute in primary.into_iter().chain(used) {
            let is_new = ranks.iter().all(|(known, _)| *known != attribute);
            if is_new && own.contains(&attribute) && ranks.len() < most {
                ranks.push((attribute, OTHER_WHEN_LIFTED));
            }
        }
        Ok(ranks)
    }

    /// Somebody who joins as a hero, at the highest level and with the weapon that fits.
    pub(super) fn hero(
        &mut self,
        profession: Profession,
        bar: &[SkillId],
        ranks: &BTreeMap<String, u32>,
    ) -> Answer<Character> {
        let skills: Vec<u32> = bar.iter().map(|id| id.0).collect();
        self.learn(&skills)?;
        let build = SeenBuild {
            is_hero: true,
            skills,
            ranks: ranks.clone(),
            ..self.of_level(LEVELS, Some(profession))
        };
        let build = self.armed(build);
        let character = self.character(&build, &[])?.level(LEVELS);
        Ok(character.professions(profession, None))
    }

    /// The mercenary heroes of the user's teams, as they join another character: at level 20, and without skills, weapons and runes.
    // https://wiki.guildwars.com/wiki/Mercenary_Hero
    pub(super) fn mercenaries(&mut self, teams: &Teams) -> Answer<Heroes> {
        let plans = teams.all().iter().flat_map(|team| team.plans().0);
        let mut all = Heroes::new();
        for plan in plans {
            // What it is only shows in the build
            let (Some(&hero), Some(build)) = (plan.heroes.first(), plan.build) else {
                continue;
            };
            let Some(known) = gw_data::heroes::by_id(hero).filter(|it| it.is_mercenary()) else {
                continue;
            };
            let sheet = self.of_level(LEVELS, Some(build.primary));
            let is = self.character(&sheet, &[])?.level(LEVELS);
            let is = is.professions(build.primary, None);
            all.insert(known.name.to_owned(), (hero, is));
        }
        Ok(all)
    }

    /// Somebody with a build, whose skills others can load too.
    pub(super) fn owner_of(&mut self, build: &Build) -> Answer<Character> {
        let bar: Vec<SkillId> = build.skills.into_iter().flatten().collect();
        self.hero(build.primary, &bar, &BTreeMap::new())
    }

    /// Somebody who can be hired, at the level that it has there. `own` are its skills if the database does not have them.
    pub(super) fn henchman(
        &mut self,
        is: &world::Henchman,
        own: Option<&[String]>,
        level: u8,
    ) -> Answer<Character> {
        let names = own.unwrap_or(&is.skills);
        let mut bar = Vec::new();
        for name in names {
            let known = world::skills_by_name(self.home, name)?;
            bar.extend(known.iter().find_map(id_of));
        }
        // All others have the rank of somebody of this level in everything that they use
        let usual = modes::usual_rank_in_normal_mode(level).min(MOST_OF_HENCHMAN);
        self.learn(&bar)?;
        let used = bar
            .iter()
            .filter_map(|id| self.skills.get(id)?.attribute.clone());
        let mut ranks: BTreeMap<String, u32> = used.map(|name| (name, usual)).collect();
        ranks.extend(is.ranks.clone());
        let profession = is.profession.as_deref().and_then(profession_of);
        let build = SeenBuild {
            is_hero: true,
            skills: bar,
            ranks,
            ..self.of_level(level, profession)
        };
        let build = self.armed(build);
        let character = self.character(&build, &[])?.level(level);
        Ok(match profession {
            Some(profession) => character.professions(profession, None),
            None => character,
        })
    }

    /// Without skills and weapons.
    fn of_level(&self, level: u8, profession: Option<Profession>) -> SeenBuild {
        SeenBuild {
            profession: profession.map(|it| it.name().to_owned()),
            max_health: Some(health_at(level)),
            max_energy: Some(energy_of(profession).0),
            level: Some(level),
            armor: Some([armor_at(level, profession); 5]),
            ..SeenBuild::default()
        }
    }

    /// Gives it the weapon that fits what it is best in. Nobody knows that of heroes at first and of henchmen.
    fn armed(&self, mut build: SeenBuild) -> SeenBuild {
        let rank = |name: &str| build.ranks.get(name).copied().unwrap_or(0);
        let own = WEAPONS.iter().filter(|(of, ..)| rank(of) > 0);
        let best = own.max_by_key(|(of, ..)| rank(of)).or(WEAPONS.last());
        let Some((of, kind, name)) = best else {
            return build;
        };
        let level = build.level.unwrap_or(LEVELS).min(LEVELS);
        let attribute = skills::attribute(of).map_or(0, |id| id.0);
        let damage = self.weapons.get(*name).map(|it| {
            let (least, most) = weapons::part_of(it.damage, weapons::part_at_level(level));
            (least.max(1) as u8, most.max(1) as u8)
        });
        build.worn = vec![Worn {
            model: 0,
            kind: ITEM_TYPES.id(kind).map_or(0, |id| id.0),
            sets: 1,
            damage,
            shield: None,
            needs: 0,
            customised: false,
            upgrades: Vec::new(),
            mods: format!("00{attribute:02X}9827"),
        }];
        build
    }
}

/// Nobody has more without runes. https://wiki.guildwars.com/wiki/Attribute
const MOST_OF_HENCHMAN: u32 = 12;
