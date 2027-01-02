//! What the wiki knows about outposts and quests, and nobody can record: who can be hired where and with which skills, what trainers
//! teach, and what one gets for a quest.

use std::collections::BTreeMap;
use std::path::Path;

use rusqlite::Connection;

use super::Answer;
use super::allies::{CAMPAIGNS, Here, plain};
use super::db::{self, Said, Sql, all};

/// Somebody who can be hired in an outpost.
#[derive(Clone, Debug, PartialEq)]
pub struct Henchman {
    pub name: String,
    pub profession: Option<String>,
    /// By name, in the order of the wiki. Empty if it has no list.
    pub skills: Vec<String>,
    /// Only those that the wiki has.
    pub ranks: BTreeMap<String, u32>,
}

/// One thing that somebody gets for a quest.
#[derive(Clone, Debug, PartialEq)]
pub struct Given {
    /// Such as `Experience` or `Skill Point`.
    pub what: String,
    pub amount: u32,
    /// Who gets it, or what has to be chosen. `None`: everybody does.
    pub only_if: Option<String>,
}

/// Those who can be hired in an outpost, by the title of its page in the wiki, as they are there at this level.
// https://wiki.guildwars.com/wiki/Henchman: "the level and skills of henchmen depend on the outpost"
pub fn henchmen(
    home: &Path,
    (outpost, region, campaign): (&str, &str, &str),
    level: u8,
    is_hard: bool,
) -> Answer<Vec<Henchman>> {
    let names = [outpost, region, campaign].map(plain).to_vec();
    let here = Here {
        names,
        campaign: Some(campaign.to_lowercase()),
        level,
        profession: None,
        is_hard,
    };
    hired(&*db::read(home)?, outpost, &here).said()
}

fn hired(db: &Connection, outpost: &str, here: &Here) -> Sql<Vec<Henchman>> {
    let sql = "SELECT wiki_npc.id, wiki_npc.name, wiki_npc.profession FROM wiki_npc
        JOIN wiki_npc_service AS it ON it.npc = wiki_npc.id AND it.service = 'henchman'
        JOIN wiki_npc_location AS there ON there.npc = wiki_npc.id
        JOIN location ON location.id = there.location
        WHERE location.name = ? COLLATE NOCASE ORDER BY wiki_npc.name";
    let found: Vec<(i64, String, Option<String>)> = all(db, sql, [outpost], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })?;
    let mut henchmen = Vec::new();
    for (npc, name, profession) in found {
        let sql = "SELECT heading, skill, only_if FROM wiki_npc_skill WHERE npc = ? ORDER BY place";
        let skills: Vec<(String, String, Option<String>)> = all(db, sql, [npc], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?;
        // The first of several that fit equally well
        let lists = skills.iter().rev();
        let best = lists.filter_map(|(heading, ..)| Some((fits(here, heading)?, heading)));
        let best = best.max_by_key(|(fits, _)| *fits);
        let used = skills.iter().filter(|(heading, _, only_if)| {
            let is_own = best.is_some_and(|(_, list)| list == heading);
            is_own && is_used(here, only_if.as_deref().unwrap_or_default())
        });

        let sql = "SELECT heading, attribute, only_if, (least + most) / 2 FROM wiki_npc_rank
            WHERE npc = ?";
        let known: Vec<(String, String, String, u32)> = all(db, sql, [npc], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?;
        let known = known
            .into_iter()
            .filter_map(|(heading, name, only_if, rank)| {
                let exact = (fits(here, &heading)?, rank_fits(here, &only_if)?);
                Some((name, exact, rank))
            });
        let mut ranks = BTreeMap::new();
        for (name, exact, rank) in known {
            let old = ranks.entry(name).or_insert((exact, rank));
            if exact > old.0 {
                *old = (exact, rank);
            }
        }
        let ranks = ranks.into_iter().map(|(name, (_, rank))| (name, rank));
        henchmen.push(Henchman {
            name,
            profession,
            skills: used.map(|(_, skill, _)| skill.clone()).collect(),
            ranks: ranks.collect(),
        });
    }
    Ok(henchmen)
}

/// How well a list with this heading is the one of a henchman here. `None`: it is another one.
fn fits(here: &Here, heading: &str) -> Option<u32> {
    let heading = heading.to_lowercase();
    let is_own = |campaign: &&str| here.campaign.as_deref() == Some(*campaign);
    let mut campaigns = CAMPAIGNS.iter().filter(|it| heading.contains(*it));
    let is_for = campaigns.next();
    if is_for.is_some_and(|it| !is_own(it)) {
        return None;
    }
    // Only Shing Jea Island has a list of its own
    let is_island = heading.contains("shing jea island");
    if is_island && !here.is_named_in(&heading) {
        return None;
    }
    let is_of_henchman = heading.contains("hench");
    if !is_of_henchman && !is_island && !heading.is_empty() {
        return None;
    }
    let levels = heading.split_once("lvl ").map(|(_, it)| it);
    let levels = levels.and_then(|it| it.split_once('-'));
    let levels = levels.and_then(|(least, most)| Some((least.parse().ok()?, most.parse().ok()?)));
    if levels.is_some_and(|(least, most)| !(least..=most).contains(&here.level)) {
        return None;
    }
    Some(
        u32::from(is_of_henchman)
            + 2 * u32::from(is_for.is_some())
            + 4 * u32::from(levels.is_some())
            + 8 * u32::from(is_island),
    )
}

/// Whether somebody has a skill here. Some are only for the two last missions, and some are left out there.
fn is_used(here: &Here, only_if: &str) -> bool {
    let text = only_if.to_lowercase();
    // "from level 3-6" is a skill that is replaced later
    if let Some((_, both)) = text.split_once("from level ")
        && let Some((least, most)) = both.split_once('-')
        && let (Ok(least), Ok(most)) = (least.parse(), most.parse())
    {
        return (least..=most).contains(&here.level);
    }
    here.holds(only_if).is_some()
}

/// How exactly a rank is the one of a henchman here. One for an ally in a mission is not.
fn rank_fits(here: &Here, only_if: &str) -> Option<u32> {
    if only_if.contains("ally") {
        return None;
    }
    here.holds(only_if)
}

/// The skills that somebody teaches, by name.
pub fn taught(home: &Path, trainer: &str) -> Answer<Vec<String>> {
    let sql = "SELECT DISTINCT ware.name FROM wiki_npc
        JOIN wiki_npc_ware AS ware ON ware.npc = wiki_npc.id AND ware.kind = 'skill'
        WHERE wiki_npc.name = ? ORDER BY ware.place";
    db::all(&*db::read(home)?, sql, [trainer], |row| row.get(0)).said()
}

/// What one gets for a quest, by the title of its page. Empty if that page has nothing about it.
pub fn rewards(home: &Path, quest: &str) -> Answer<Vec<Given>> {
    let sql =
        "SELECT reward, amount, only_if FROM wiki_quest_reward WHERE quest = ? ORDER BY place";
    let read = |row: &rusqlite::Row| {
        Ok(Given {
            what: row.get(0)?,
            amount: row.get(1)?,
            only_if: row.get(2)?,
        })
    };
    db::all(&*db::read(home)?, sql, [quest], read).said()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn home() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn at(outpost: &str, region: &str, level: u8) -> BTreeMap<String, Henchman> {
        let all = henchmen(&home(), (outpost, region, "Factions"), level, false).unwrap();
        all.into_iter().map(|it| (it.name.clone(), it)).collect()
    }

    /// https://wiki.guildwars.com/wiki/Yuun and https://wiki.guildwars.com/wiki/Su
    #[test]
    fn henchmen_have_the_skills_of_their_outpost_and_level() {
        let island = at("Shing Jea Monastery", "Shing Jea Island", 3);
        let names: Vec<_> = island.keys().map(String::as_str).collect();
        let expected = [
            "Aeson",
            "Headmaster Vhang",
            "Kisai",
            "Lukas",
            "Mai",
            "Taya",
            "Yuun",
        ];
        assert_eq!(names, expected);
        assert_eq!(island["Yuun"].profession.as_deref(), Some("ranger"));
        assert!(!island["Yuun"].skills.is_empty());

        let harbour = at("Zen Daijun (outpost)", "Shing Jea Island", 16);
        let city = at("Kaineng Center", "Kaineng City", 20);
        let golem = "Animate Flesh Golem".to_owned();
        assert!(!harbour["Su"].skills.contains(&golem));
        assert!(city["Su"].skills.contains(&golem));
        assert_eq!(city["Su"].ranks["Death Magic"], 12);
        // That is what she is in two missions, as an ally
        assert_eq!(city["Kai Ying"].ranks["Earth Magic"], 12);
        // As a foe and as an ally she has others
        assert!(
            city["Kai Ying"]
                .skills
                .contains(&"Dragon's Stomp".to_owned())
        );
        assert!(
            !city["Kai Ying"]
                .skills
                .contains(&"Celestial Storm".to_owned())
        );
        let palace = at("Raisu Palace (outpost)", "Kaineng City", 20);
        assert!(
            palace["Kai Ying"]
                .skills
                .contains(&"Celestial Storm".to_owned())
        );
    }

    #[test]
    fn trainers_and_rewards_are_those_of_the_wiki() {
        let skills = taught(&home(), "Zhao Di").unwrap();
        assert!(skills.contains(&"Yeti Smash".to_owned()), "{skills:?}");
        assert_eq!(taught(&home(), "Nobody").unwrap(), [""; 0]);
        // https://wiki.guildwars.com/wiki/To_Zen_Daijun
        let given = rewards(&home(), "To Zen Daijun").unwrap();
        let given: Vec<_> = given.iter().map(|it| (&*it.what, it.amount)).collect();
        let expected = [("Experience", 2_500), ("Gold", 150), ("Skill Point", 1)];
        assert_eq!(given, expected);
    }
}
