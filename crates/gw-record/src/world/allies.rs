//! Those on a map who fight for the party, and what the wiki says that they use.

use std::collections::BTreeMap;
use std::path::Path;

use rusqlite::Connection;

use super::db::{self, Said, Sql, all};
use super::{Answer, Point, npcs};

/// Lists of skills with one of these words are for somebody else: those who are in the party, fight against it, or play.
const OTHER_LISTS: [&str; 7] = [
    "henchm",
    "hero",
    "foe",
    "boss",
    "snowball",
    "norn fighting tournament",
    "pony",
];
pub(super) const CAMPAIGNS: [&str; 5] = [
    "prophecies",
    "factions",
    "nightfall",
    "eye of the north",
    "bonus mission pack",
];
/// What the wiki has in brackets behind a skill although it does not depend on anything.
const ONLY_NOTES: [&str; 13] = [
    "skill",
    "spell",
    "monster",
    "golem",
    "npc",
    "non-damaging",
    "palawa joko",
    "white mantle",
    "thackeray",
    "see notes below",
    "brawling skill",
    "snow fighting skill",
    "reaper skill",
];

/// Somebody recorded on the map whom the wiki knows skills of.
#[derive(Clone, Debug, PartialEq)]
pub struct Ally {
    /// As in the wiki.
    pub name: String,
    pub model: u32,
    pub level: u8,
    pub profession: Option<String>,
    /// Where it was first seen.
    pub x: i32,
    pub y: i32,
    pub plane: u32,
    /// With the player, as in a mission.
    pub goes_along: bool,
    /// Its patrol and its speed on it, if it has one.
    pub way: Vec<Point>,
    pub patrol_speed: Option<u32>,
    /// The mission fails when it dies.
    pub must_live: bool,
    /// Foes attack it, although it does not fight.
    pub is_prey: bool,
    pub skills: Vec<String>,
    pub ranks: BTreeMap<String, u32>,
}

/// What a list of skills or a rank can depend on. All names are in small letters.
pub(super) struct Here {
    /// The map, its region and its campaign.
    pub names: Vec<String>,
    pub campaign: Option<String>,
    pub level: u8,
    pub profession: Option<String>,
    pub is_hard: bool,
}

/// Only those with skills for this map, because nobody knows what the others do.
pub fn allies(home: &Path, map: u32, is_hard: bool) -> Answer<Vec<Ally>> {
    read(&*db::read(home)?, map, is_hard).said()
}

fn read(db: &Connection, map: u32, is_hard: bool) -> Sql<Vec<Ally>> {
    let sql = "SELECT location.name, region.name, region.campaign FROM map
        JOIN location ON location.id = map.location
        LEFT JOIN area ON area.location = location.id LEFT JOIN region ON region.id = area.region
        WHERE map.id = ? ORDER BY area.id LIMIT 1";
    let place = all(db, sql, [map], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })?;
    let place: Option<(String, Option<String>, Option<String>)> = place.into_iter().next();
    let Some((name, region, campaign)) = place else {
        return Ok(Vec::new());
    };
    let campaign = campaign.map(|it| it.to_lowercase());
    let names = [Some(name), region, campaign.clone()];
    let names: Vec<_> = names.into_iter().flatten().map(|it| plain(&it)).collect();

    // Several of the same kind that were recorded at different places are all there. The wiki does not name all maps that somebody is on: it
    // has Luxon Priests on two, and they were recorded on five more. So a name that only one there has is enough.
    // What is the same for the whole map is asked once and not for each of them, which takes 50 times as long
    let sql = "SELECT wiki_npc.id, wiki_npc.name, npc.model, npc.level, coalesce(npc.profession, wiki_npc.profession),
            npc.x, npc.y, npc.plane, npc.goes_along, npc.id, npc.patrol_speed,
            wiki_npc.name IN (SELECT it.name FROM ally_must_live AS it
                JOIN location_key AS there ON there.location = it.location
                JOIN location_key AS here ON here.key = there.key
                JOIN map ON map.location = here.location
                WHERE map.id = ?1),
            EXISTS (SELECT 1 FROM npc_prey AS it JOIN map ON map.location = it.location
                WHERE map.id = npc.map AND it.name = wiki_npc.name)
        FROM npc LEFT JOIN (SELECT * FROM npc_of_wiki WHERE npc IN (SELECT id FROM npc WHERE map = ?1)) AS known
            ON known.npc = npc.id
        JOIN wiki_npc ON wiki_npc.id = coalesce(known.wiki_npc, (SELECT id FROM wiki_npc AS it
            WHERE it.name = trim(CASE instr(npc.name, '[') WHEN 0 THEN npc.name ELSE substr(npc.name, 1, instr(npc.name, '[') - 1) END)
            GROUP BY name HAVING count(*) = 1))
        WHERE npc.map = ?1 AND EXISTS (SELECT 1 FROM wiki_npc_skill WHERE npc = wiki_npc.id)
        GROUP BY npc.id ORDER BY npc.id";
    let found = all(db, sql, [map], |row| {
        let ally = Ally {
            name: row.get(1)?,
            model: row.get(2)?,
            level: row.get(3)?,
            profession: row.get(4)?,
            x: row.get(5)?,
            y: row.get(6)?,
            plane: row.get(7)?,
            goes_along: row.get(8)?,
            must_live: row.get(11)?,
            is_prey: row.get(12)?,
            way: npcs::way(db, row.get(9)?)?,
            patrol_speed: row.get(10)?,
            skills: Vec::new(),
            ranks: BTreeMap::new(),
        };
        Ok((row.get::<_, i64>(0)?, ally))
    })?;
    let mut allies = Vec::new();
    for (npc, mut ally) in found {
        let here = Here {
            names: names.clone(),
            campaign: campaign.clone(),
            level: ally.level,
            profession: ally.profession.as_ref().map(|it| it.to_lowercase()),
            is_hard,
        };
        let sql = "SELECT heading, skill, only_if FROM wiki_npc_skill WHERE npc = ? ORDER BY place";
        let skills: Vec<(String, String, Option<String>)> = all(db, sql, [npc], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?;
        // The first of several that fit equally well
        let lists = skills.iter().rev();
        let best = lists.filter_map(|(heading, ..)| Some((here.fits(heading)?, heading)));
        let Some((_, list)) = best.max_by_key(|(fits, _)| *fits) else {
            continue;
        };
        let used = skills.iter().filter(|(heading, _, only_if)| {
            heading == list && here.holds(only_if.as_deref().unwrap_or_default()).is_some()
        });
        ally.skills = used.map(|(_, skill, _)| skill.clone()).collect();

        let sql = "SELECT heading, attribute, only_if, (least + most) / 2 FROM wiki_npc_rank
            WHERE npc = ? AND heading IN ('', ?)";
        let ranks: Vec<(String, String, String, u32)> = all(db, sql, (npc, list), |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?;
        let mut best = BTreeMap::new();
        for (heading, attribute, only_if, rank) in ranks {
            let Some(exact) = here.holds(&only_if) else {
                continue;
            };
            let exact = (!heading.is_empty(), exact);
            let old = best.entry(attribute).or_insert((exact, rank));
            if exact > old.0 {
                *old = (exact, rank);
            }
        }
        ally.ranks = best.into_iter().map(|(name, (_, it))| (name, it)).collect();
        if !ally.skills.is_empty() {
            allies.push(ally);
        }
    }
    Ok(allies)
}

/// Small letters, and without what the names of the game and the wiki differ in.
pub(super) fn plain(name: &str) -> String {
    let name = name.to_lowercase().replace('\'', "");
    let name = name.split(" (").next().unwrap_or_default();
    name.trim_end_matches(" default").to_owned()
}

impl Here {
    pub fn is_named_in(&self, text: &str) -> bool {
        let text = text.replace('\'', "");
        self.names.iter().any(|name| text.contains(name.as_str()))
    }

    /// How well a list of skills with this heading fits, or `None` if it is for something else.
    fn fits(&self, heading: &str) -> Option<u32> {
        let heading = heading.to_lowercase();
        if OTHER_LISTS.iter().any(|it| heading.contains(it)) {
            return None;
        }
        let parts = heading.split(" / ").filter(|it| !it.is_empty());
        parts.map(|part| self.part_fits(part)).sum()
    }

    fn part_fits(&self, part: &str) -> Option<u32> {
        let is_campaign = CAMPAIGNS.contains(&part);
        match part {
            "ally" | "as an ally" | "normal" => Some(1),
            _ if part.contains("(hard mode)") && !self.is_hard => None,
            _ if is_campaign => (self.campaign.as_deref() == Some(part)).then_some(10),
            _ if self.is_named_in(part) => Some(100),
            _ if self.profession.as_deref() == Some(part) => Some(5),
            _ if part.contains("level ") => self.holds(part).map(|_| 20),
            // A quest, another map, or one of several sets that nobody knows how to tell apart
            _ => None,
        }
    }

    /// `None` if this is not so here, and else how exact it is.
    pub fn holds(&self, only_if: &str) -> Option<u32> {
        let text = only_if.to_lowercase();
        if text.is_empty() || text.starts_with("unusable") || ONLY_NOTES.contains(&&*text) {
            return Some(0);
        }
        if let Some(level) = level_in(&text) {
            let is_from = text.starts_with("from ") || text.contains("above");
            let is_it = self.level == level || is_from && self.level > level;
            return is_it.then_some(1);
        }
        if text.contains("hard mode") {
            return self.is_hard.then_some(1);
        }
        if text.contains("normal mode") {
            return (!self.is_hard).then_some(1);
        }
        let is_other_way = text.starts_with("not ") || text.starts_with("except ");
        (self.is_named_in(&text) != is_other_way).then_some(2)
    }
}

/// The number in a text such as `from level 20`.
fn level_in(text: &str) -> Option<u8> {
    let (_, after) = text.split_once("level ")?;
    let number = after.split(|it: char| !it.is_ascii_digit()).next()?;
    number.parse().ok()
}
