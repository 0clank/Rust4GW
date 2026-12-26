//! What pets are like: each kind of animal, and what a pet of level 20 has become.

use std::time::Duration;

use rusqlite::Connection;

use super::db::{Sql, all};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pets {
    pub animals: Vec<Animal>,
    pub evolutions: Vec<Evolution>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Animal {
    pub name: String,
    /// Of its attacks, such as `slashing`.
    pub damage_type: String,
    /// The same if it has become dire.
    pub damage_type_if_dire: String,
    pub attack_time: Duration,
    /// Percent.
    pub faster_move: u32,
    /// Each fourth attack is this skill, by its number in the game, and takes so long.
    pub each_fourth_attack: Option<(u32, Duration)>,
}

/// What the way of fighting of its master makes of a pet.
#[derive(Clone, Debug, PartialEq)]
pub struct Evolution {
    pub name: String,
    /// More or less than any other of its level.
    pub health: i32,
    /// With 12 ranks of Beast Mastery.
    pub damage: (u32, u32),
}

pub(super) fn read(db: &Connection) -> Sql<Pets> {
    let seconds = |it: f64| Duration::from_secs_f64(it.max(0.0));
    let sql = "SELECT animal.name, damage_type, coalesce(damage_type_if_dire, damage_type), attack_time, faster_move, \
               (SELECT min(game_skill) FROM skill_game_id WHERE skill = skill.id), activation \
               FROM animal LEFT JOIN skill ON skill.id = each_fourth_attack ORDER BY animal.name";
    let animals = all(db, sql, [], |row| {
        let (skill, takes): (Option<u32>, Option<f64>) = (row.get(5)?, row.get(6)?);
        Ok(Animal {
            name: row.get(0)?,
            damage_type: row.get(1)?,
            damage_type_if_dire: row.get(2)?,
            attack_time: seconds(row.get(3)?),
            faster_move: row.get(4)?,
            each_fourth_attack: skill.zip(takes.map(seconds)),
        })
    })?;
    let sql = "SELECT name, health, least_damage, most_damage FROM evolution ORDER BY health DESC";
    let evolutions = all(db, sql, [], |row| {
        Ok(Evolution {
            name: row.get(0)?,
            health: row.get(1)?,
            damage: (row.get(2)?, row.get(3)?),
        })
    })?;
    Ok(Pets {
        animals,
        evolutions,
    })
}
