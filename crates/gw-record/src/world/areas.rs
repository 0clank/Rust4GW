//! The tables about areas: what the wiki says about each map, so that one knows what to expect before the first recording.

use std::fmt::Write as _;

use rusqlite::{Connection, Params};

use super::db::{Sql, all};

/// An explorable area, a mission or a dungeon.
#[derive(Clone, Debug, Default)]
pub(super) struct Area {
    id: i64,
    /// As in the game. Several can have the same name, such as a mission and the area it is in.
    name: String,
    /// The name of its page, if that is another one.
    page: Option<String>,
    kind: String,
    region: Option<String>,
    campaign: Option<String>,
    /// About how many foes have to die for a vanquish.
    vanquish: Option<u32>,
    source: String,
    exits: Vec<String>,
    foes: Vec<AreaFoe>,
    /// Those that can be tamed, with their level.
    animals: Vec<String>,
}

#[derive(Clone, Debug, Default)]
struct AreaFoe {
    id: i64,
    foe: i64,
    name: String,
    boss: bool,
    only: Option<String>,
    profession: Option<String>,
    /// In normal and in hard mode.
    levels: Vec<(u8, Option<u8>)>,
    weak_to: Vec<String>,
}

/// Those for which `which` is true, sorted by name.
pub(super) fn read(db: &Connection, which: &str, values: impl Params) -> Sql<Vec<Area>> {
    let sql = format!(
        "SELECT area.id, location.name, page, type, region.name, campaign, vanquish, source FROM area \
         JOIN location ON location.id = location LEFT JOIN region ON region.id = region WHERE {which} \
         ORDER BY location.name, area.id"
    );
    let mut areas = all(db, &sql, values, |row| {
        Ok(Area {
            id: row.get(0)?,
            name: row.get(1)?,
            page: row.get(2)?,
            kind: row.get(3)?,
            region: row.get(4)?,
            campaign: row.get(5)?,
            vanquish: row.get(6)?,
            source: row.get(7)?,
            ..Area::default()
        })
    })?;
    for area in &mut areas {
        let sql = "SELECT animal.name || ' level ' || level FROM area_animal JOIN animal ON animal.id = animal \
                   WHERE area = ? ORDER BY 1";
        area.animals = all(db, sql, [area.id], |row| row.get(0))?;
        let sql = "SELECT name FROM area_exit JOIN location ON location.id = leads_to WHERE area = ? ORDER BY name";
        area.exits = all(db, sql, [area.id], |row| row.get(0))?;
        let sql = "SELECT area_foe.id, foe, area_foe.name, area_foe.boss, only_if, profession FROM area_foe \
                   JOIN foe ON foe.id = foe WHERE area = ? ORDER BY area_foe.id";
        area.foes = all(db, sql, [area.id], |row| {
            Ok(AreaFoe {
                id: row.get(0)?,
                foe: row.get(1)?,
                name: row.get(2)?,
                boss: row.get(3)?,
                only: row.get(4)?,
                profession: row.get(5)?,
                ..AreaFoe::default()
            })
        })?;
        for foe in &mut area.foes {
            let sql = "SELECT normal, hard FROM area_foe_level WHERE area_foe = ? ORDER BY place";
            foe.levels = all(db, sql, [foe.id], |row| Ok((row.get(0)?, row.get(1)?)))?;
            let sql =
                "SELECT damage_type FROM foe_weakness WHERE foe = ? AND NOT resists ORDER BY 1";
            foe.weak_to = all(db, sql, [foe.foe], |row| row.get(0))?;
        }
    }
    Ok(areas)
}

impl Area {
    pub(super) fn show(&self, out: &mut String, is_mode: impl Fn(bool) -> bool) {
        let place = [
            Some(&self.kind),
            self.region.as_ref(),
            self.campaign.as_ref(),
        ];
        let place: Vec<_> = place.into_iter().flatten().map(String::as_str).collect();
        let _ = writeln!(
            out,
            "{} from {}: {}",
            self.page.as_ref().unwrap_or(&self.name),
            self.source,
            place.join(", ")
        );
        if let Some(count) = self.vanquish {
            let _ = writeln!(out, "  About {count} foes for a vanquish");
        }
        if !self.exits.is_empty() {
            let _ = writeln!(out, "  Leads to {}", self.exits.join(", "));
        }
        for foe in &self.foes {
            let levels = foe.levels.iter();
            let levels = levels.map(|(normal, hard)| match hard.filter(|_| is_mode(true)) {
                Some(hard) if !is_mode(false) => hard.to_string(),
                Some(hard) => format!("{normal} ({hard})"),
                None => normal.to_string(),
            });
            let levels: Vec<_> = levels.collect();
            let _ = write!(out, "  {}, level {}", foe.name, levels.join(", "));
            if foe.boss {
                out.push_str(", boss");
            }
            if let Some(profession) = &foe.profession {
                let _ = write!(out, ", {profession}");
            }
            if !foe.weak_to.is_empty() {
                let _ = write!(out, ", weak to {}", foe.weak_to.join(" and "));
            }
            if let Some(only) = &foe.only {
                let _ = write!(out, ", {only}");
            }
            out.push('\n');
        }
        if !self.animals.is_empty() {
            let _ = writeln!(out, "  Can be tamed: {}", self.animals.join(", "));
        }
    }
}
