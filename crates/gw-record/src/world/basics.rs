//! What the game gives every character, whatever it wears, from the tables that the editor for builds uses too.

use std::collections::BTreeMap;

use rusqlite::Connection;

use super::db::{Sql, all};

/// Only characters of this level were recorded, and all heroes grow up to it.
const LEVEL: u8 = 20;

/// Of a character of level 20, without equipment, morale and effects.
#[derive(Clone, Debug, PartialEq)]
pub struct Basics {
    pub health: u32,
    pub energy: u32,
    /// For each rank.
    pub energy_of_energy_storage: u32,
    /// The ranks of the player if nobody says them, by names such as `Norn rank`.
    pub titles: BTreeMap<String, u32>,
    pub blessings: Vec<Blessing>,
    pub unmet: Unmet,
}

/// What is held is worth to somebody with fewer ranks than it needs. Its upgrades work all the same.
// https://wiki.guildwars.com/wiki/Requirement
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unmet {
    pub damage_divided_by: u32,
    /// The most that any shield has then.
    pub armor_of_shield: u8,
    /// So much less energy than a focus gives otherwise.
    pub less_energy_of_focus: u32,
}

impl Basics {
    /// 0 for whatever is no title.
    pub fn rank_of_title(&self, name: &str) -> u32 {
        self.titles.get(name).copied().unwrap_or(0)
    }
}

/// Only the player gets it, and keeps it when it dies. Of each side only one counts.
#[derive(Clone, Debug, PartialEq)]
pub struct Blessing {
    /// The effect, as a skill of the game.
    pub effect: u32,
    /// `kurzick` or `luxon`.
    pub side: String,
    /// Points of maximum health.
    pub health: i32,
    /// Arrows.
    pub health_regeneration: i32,
}

pub(super) fn read(db: &Connection) -> Sql<Basics> {
    let sql = "SELECT health, energy, \
               (SELECT CAST(value AS INTEGER) FROM rule WHERE name = 'energy_of_energy_storage') \
               FROM character_level WHERE level = ?";
    let (health, energy, energy_of_energy_storage) = db.query_row(sql, [LEVEL], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })?;
    let titles = all(db, "SELECT title, of_player FROM title_rank", [], |row| {
        Ok((row.get(0)?, row.get(1)?))
    })?;
    let sql =
        "SELECT game_skill, side, health, health_regeneration FROM blessing ORDER BY game_skill";
    let blessings = all(db, sql, [], |row| {
        Ok(Blessing {
            effect: row.get(0)?,
            side: row.get(1)?,
            health: row.get(2)?,
            health_regeneration: row.get(3)?,
        })
    })?;
    let sql = "SELECT (SELECT CAST(value AS INTEGER) FROM rule WHERE name = 'damage_without_the_ranks_divided_by'), \
               coalesce(max(armor_without_the_ranks), 0), \
               coalesce(max(energy - energy_without_the_ranks), 0) FROM weapon";
    let unmet = db.query_row(sql, [], |row| {
        Ok(Unmet {
            damage_divided_by: row.get(0)?,
            armor_of_shield: row.get(1)?,
            less_energy_of_focus: row.get(2)?,
        })
    })?;
    Ok(Basics {
        health,
        energy,
        energy_of_energy_storage,
        titles: titles.into_iter().collect(),
        blessings,
        unmet,
    })
}
