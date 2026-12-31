//! The tables about foes: what the wiki says, and what was recorded.

use std::collections::BTreeMap;

use rusqlite::{Connection, Params};

use super::db::{Sql, all, one, put};
use super::{Counts, Kind, KnownKind, KnownSkill, Numbers, Used, items};

/// Those of the wiki for which `which` is true, a condition with the values.
pub(super) fn known(db: &Connection, which: &str, values: impl Params) -> Sql<Vec<KnownKind>> {
    let sql = format!(
        "SELECT id, name, model, profession, creature, boss, fleshy, armor, note, source FROM foe WHERE {which} \
         ORDER BY name, id"
    );
    let mut found = all(db, &sql, values, |row| {
        let armor: Option<i32> = row.get(7)?;
        Ok(KnownKind {
            id: row.get(0)?,
            name: row.get(1)?,
            model: row.get(2)?,
            profession: row.get(3)?,
            creature: row.get(4)?,
            boss: row.get(5)?,
            fleshy: row.get(6)?,
            armor: armor
                .map(|armor| ("all".into(), armor))
                .into_iter()
                .collect(),
            note: row.get(8)?,
            source: row.get(9)?,
            ..KnownKind::default()
        })
    })?;
    for foe in &mut found {
        let id = [foe.id];
        let sql = "SELECT normal, hard FROM foe_level WHERE foe = ? ORDER BY place";
        foe.levels = all(db, sql, id, |row| Ok((row.get(0)?, row.get(1)?)))?;
        let sql = "SELECT name FROM foe_location JOIN location ON location.id = location WHERE foe = ? ORDER BY name";
        foe.maps = all(db, sql, id, |row| row.get(0))?;
        let sql = "SELECT army FROM foe_army WHERE foe = ? ORDER BY army";
        foe.armies = all(db, sql, id, |row| row.get(0))?;
        let sql = "SELECT damage_type, armor FROM foe_armor WHERE foe = ?";
        foe.armor
            .extend(all(db, sql, id, |row| Ok((row.get(0)?, row.get(1)?)))?);
        for (hard, ranks) in [
            (false, &mut foe.attributes),
            (true, &mut foe.hard_attributes),
        ] {
            let sql = "SELECT attribute, rank FROM foe_attribute WHERE foe = ? AND hard = ?";
            let values = (foe.id, hard);
            *ranks = all(db, sql, values, |row| Ok((row.get(0)?, row.get(1)?)))?
                .into_iter()
                .collect();
        }
        for (resists, kinds) in [(false, &mut foe.weak_to), (true, &mut foe.resists)] {
            let sql =
                "SELECT damage_type FROM foe_weakness WHERE foe = ? AND resists = ? ORDER BY 1";
            *kinds = all(db, sql, (foe.id, resists), |row| row.get(0))?;
        }
        let sql = "SELECT name, only_if FROM foe_skill JOIN skill ON skill.id = skill WHERE foe = ? ORDER BY place";
        foe.skills = all(db, sql, id, |row| {
            let (name, only) = (row.get(0)?, row.get(1)?);
            Ok(KnownSkill { name, only })
        })?;
    }
    Ok(found)
}

/// The recorded ones for which `which` is true, sorted by model.
pub(super) fn seen(db: &Connection, which: &str, values: impl Params) -> Sql<Vec<Kind>> {
    let sql = format!(
        "SELECT model, name, profession, secondary, boss, foe, is_guess FROM seen_foe WHERE {which} ORDER BY model"
    );
    let mut found = all(db, &sql, values, |row| {
        Ok(Kind {
            model: row.get(0)?,
            name: row.get(1)?,
            profession: row.get(2)?,
            secondary: row.get(3)?,
            boss: row.get(4)?,
            foe: row.get(5)?,
            is_guess: row.get(6)?,
            stats: Vec::new(),
        })
    })?;
    for kind in &mut found {
        let sql = "SELECT seen_stats.id, map, name, hard, level, seen, died FROM seen_stats JOIN map ON map.id = map \
                   LEFT JOIN location ON location.id = location WHERE seen_foe = ? ORDER BY map, hard, level";
        let stats = all(db, sql, [kind.model], |row| {
            let numbers = Numbers {
                map: row.get(1)?,
                map_name: row.get(2)?,
                hard: row.get(3)?,
                level: row.get(4)?,
                seen: row.get(5)?,
                died: row.get(6)?,
                ..Numbers::default()
            };
            Ok((row.get::<_, i64>(0)?, numbers))
        })?;
        for (id, mut numbers) in stats {
            let sql = "SELECT measure, value, count FROM seen_value WHERE stats = ?";
            let values = all(db, sql, [id], |row| {
                Ok((row.get::<_, String>(0)?, row.get(1)?, row.get(2)?))
            })?;
            let mut measures: BTreeMap<_, _> = numbers.measures_mut().into_iter().collect();
            for (measure, value, count) in values {
                if let Some(counts) = measures.get_mut(measure.as_str()) {
                    counts.insert(value, count);
                }
            }
            let sql = "SELECT game_skill, name, times, again_after FROM seen_skill \
                       JOIN game_skill ON game_skill.id = game_skill WHERE stats = ?";
            let skills = all(db, sql, [id], |row| {
                let used = Used {
                    name: row.get(1)?,
                    times: row.get(2)?,
                    again_after: row.get(3)?,
                };
                Ok((row.get(0)?, used))
            })?;
            numbers.skills = skills.into_iter().collect();
            numbers.holds = items::read(db, id)?;
            kind.stats.push(numbers);
        }
    }
    Ok(found)
}

pub(super) fn write_seen(db: &Connection, kind: &Kind) -> Sql<()> {
    let sql = "INSERT INTO seen_foe (model, name, profession, secondary, boss, foe, is_guess) VALUES (?, ?, ?, ?, ?, ?, ?) \
               ON CONFLICT (model) DO UPDATE SET name = excluded.name, profession = excluded.profession, \
               secondary = excluded.secondary, boss = excluded.boss, foe = excluded.foe, is_guess = excluded.is_guess";
    let values = (
        kind.model,
        &kind.name,
        &kind.profession,
        &kind.secondary,
        kind.boss,
        kind.foe,
        kind.is_guess,
    );
    put(db, sql, values)?;
    put(
        db,
        "DELETE FROM seen_stats WHERE seen_foe = ?",
        [kind.model],
    )?;
    for numbers in &kind.stats {
        super::db::map(db, numbers.map, numbers.map_name.as_deref())?;
        let sql = "INSERT INTO seen_stats (seen_foe, map, hard, level, seen, died) VALUES (?, ?, ?, ?, ?, ?)";
        let values = (
            kind.model,
            numbers.map,
            numbers.hard,
            numbers.level,
            numbers.seen,
            numbers.died,
        );
        let id = put(db, sql, values)?;
        for (measure, counts) in numbers.measures() {
            for (value, count) in counts {
                let sql =
                    "INSERT INTO seen_value (stats, measure, value, count) VALUES (?, ?, ?, ?)";
                put(db, sql, (id, measure, value, count))?;
            }
        }
        for (skill, used) in &numbers.skills {
            let sql = "INSERT INTO game_skill (id, name) VALUES (?, ?) ON CONFLICT DO NOTHING";
            put(db, sql, (skill, &used.name))?;
            let sql = "INSERT INTO seen_skill (stats, game_skill, times, again_after) VALUES (?, ?, ?, ?)";
            put(db, sql, (id, skill, used.times, used.again_after))?;
        }
        items::write(db, id, &numbers.holds)?;
    }
    Ok(())
}

/// The most health that a level should give.
pub(super) fn usual_health(db: &Connection, numbers: &Numbers) -> Sql<Option<u32>> {
    let sql = "SELECT health + iif(?, more_health_in_hard_mode, 0) FROM level WHERE level = ?";
    one(db, sql, (numbers.hard, numbers.level))
}

impl Numbers {
    /// With their names in the table `measure`.
    fn measures(&self) -> [(&'static str, &Counts); 11] {
        [
            ("max_health", &self.max_health),
            ("attack_time", &self.attack_time),
            ("attack_factor", &self.attack_factor),
            ("weapon", &self.weapon),
            ("speed", &self.speed),
            ("patrol_speed", &self.patrol_speed),
            ("noticed_at", &self.noticed_at),
            ("attacks", &self.attacks),
            ("plain_damage", &self.plain_damage),
            ("damage", &self.damage),
            ("critical_damage", &self.critical_damage),
        ]
    }

    pub(super) fn measures_mut(&mut self) -> [(&'static str, &mut Counts); 11] {
        [
            ("max_health", &mut self.max_health),
            ("attack_time", &mut self.attack_time),
            ("attack_factor", &mut self.attack_factor),
            ("weapon", &mut self.weapon),
            ("speed", &mut self.speed),
            ("patrol_speed", &mut self.patrol_speed),
            ("noticed_at", &mut self.noticed_at),
            ("attacks", &mut self.attacks),
            ("plain_damage", &mut self.plain_damage),
            ("damage", &mut self.damage),
            ("critical_damage", &mut self.critical_damage),
        ]
    }
}
