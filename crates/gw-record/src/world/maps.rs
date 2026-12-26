//! The tables about maps: their ground, the visits, and the places of foes.

use std::collections::BTreeMap;

use gw_core::{MapId, Position};
use rusqlite::{Connection, Params};

use super::db::{self, Sql, all, one, put};
use super::npcs::Met;
use super::{Counts, Group, GroupKind, KnownPlace, MapSeen, Point, Running, Spawn, Visit};
use crate::entry::{Ground, Heights};

fn point(row: &rusqlite::Row<'_>) -> Sql<Point> {
    Ok((row.get("x")?, row.get("y")?))
}

/// The maps for which `which` is true and that were recorded, or that somebody wrote something about. Sorted by ID.
pub(super) fn read(db: &Connection, which: &str, values: impl Params) -> Sql<Vec<MapSeen>> {
    let sql = format!(
        "SELECT map.id, name FROM map LEFT JOIN location ON location.id = location \
         WHERE (map.id IN (SELECT map FROM visit) OR map.id IN (SELECT map FROM map_note)) AND {which} ORDER BY map.id"
    );
    let mut maps = all(db, &sql, values, |row| {
        Ok(MapSeen {
            id: row.get(0)?,
            name: row.get(1)?,
            ..MapSeen::default()
        })
    })?;
    for map in &mut maps {
        let sql = "SELECT what, x, y, normal_level, hard_level, source FROM map_note WHERE map = ? ORDER BY id";
        map.known = all(db, sql, [map.id], |row| {
            Ok(KnownPlace {
                what: row.get("what")?,
                x: row.get("x")?,
                y: row.get("y")?,
                level: row.get("normal_level")?,
                hard_level: row.get("hard_level")?,
                source: row.get("source")?,
            })
        })?;
        map.only_part = one(db, "SELECT what FROM partly_seen WHERE map = ?", [map.id])?;
        map.groups = groups(db, map.id)?;
        let sql = "SELECT recording, hard FROM visit WHERE map = ? ORDER BY id";
        map.visits = all(db, sql, [map.id], |row| {
            Ok(Visit {
                id: row.get("recording")?,
                hard: row.get("hard")?,
            })
        })?;
        let sql = "SELECT running_foe.*, recording FROM running_foe JOIN visit ON visit.id = visit WHERE map = ? ORDER BY running_foe.id";
        map.running = all(db, sql, [map.id], |row| {
            Ok(Running {
                visit: row.get("recording")?,
                model: row.get("seen_foe")?,
                level: row.get("level")?,
                x: row.get("x")?,
                y: row.get("y")?,
                plane: row.get("plane")?,
            })
        })?;
    }
    Ok(maps)
}

/// See [`super::places_of_foes`].
pub(super) fn places_of_foes(db: &Connection) -> Sql<BTreeMap<MapId, Vec<Position>>> {
    let sql = "SELECT map, spawn.x, spawn.y FROM spawn JOIN spawn_group ON spawn_group.id = spawn_group \
         WHERE hard = 1 AND appeared = 0";
    let mut maps: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (map, (x, y)) in all(db, sql, [], |row| Ok((row.get("map")?, point(row)?)))? {
        let at = Position::new(x as f32, y as f32);
        maps.entry(MapId(map)).or_default().push(at);
    }
    Ok(maps)
}

fn groups(db: &Connection, map: u32) -> Sql<Vec<Group>> {
    let sql = "SELECT * FROM spawn_group WHERE map = ? ORDER BY number";
    let mut groups = all(db, sql, [map], |row| {
        let group = Group {
            number: row.get("number")?,
            hard: row.get("hard")?,
            x: row.get("x")?,
            y: row.get("y")?,
            varies: row.get("varies")?,
            seen: row.get("seen")?,
            of: row.get("visits")?,
            sizes: BTreeMap::new(),
            kinds: BTreeMap::new(),
            way: Vec::new(),
            speeds: Counts::new(),
            watched: row.get("watched")?,
            foes: Vec::new(),
        };
        Ok((row.get::<_, i64>("id")?, group))
    })?;
    for (id, group) in &mut groups {
        let sql = "SELECT foes, visits FROM spawn_size WHERE spawn_group = ?";
        let sizes = all(db, sql, [*id], |row| Ok((row.get(0)?, row.get(1)?)))?;
        group.sizes = sizes.into_iter().collect();
        let sql = "SELECT seen_foe, level, name, count FROM spawn_kind JOIN seen_foe ON model = seen_foe WHERE spawn_group = ?";
        let kinds = all(db, sql, [*id], |row| {
            let (name, count) = (row.get("name")?, row.get("count")?);
            let kind = (row.get("seen_foe")?, row.get("level")?);
            Ok((kind, GroupKind { name, count }))
        })?;
        group.kinds = kinds.into_iter().collect();
        let sql = "SELECT x, y FROM spawn_point WHERE spawn_group = ? ORDER BY place";
        group.way = all(db, sql, [*id], point)?;
        let sql = "SELECT speed, count FROM spawn_speed WHERE spawn_group = ?";
        let speeds = all(db, sql, [*id], |row| {
            Ok((row.get::<_, u32>(0)?.to_string(), row.get(1)?))
        })?;
        group.speeds = speeds.into_iter().collect();
        let sql = "SELECT spawn.*, name FROM spawn JOIN seen_foe ON model = seen_foe WHERE spawn_group = ? ORDER BY id";
        group.foes = all(db, sql, [*id], |row| {
            Ok(Spawn {
                model: row.get("seen_foe")?,
                name: row.get("name")?,
                level: row.get("level")?,
                x: row.get("x")?,
                y: row.get("y")?,
                plane: row.get("plane")?,
                looks: row.get("looks")?,
                walking: row.get("walking")?,
                appeared: row.get("appeared")?,
                player: Option::zip(row.get("player_x")?, row.get("player_y")?),
                wave: row.get("wave")?,
            })
        })?;
    }
    Ok(groups.into_iter().map(|(_, group)| group).collect())
}

/// The foes have to be there already.
pub(super) fn write(db: &Connection, map: &MapSeen) -> Sql<()> {
    db::map(db, map.id, map.name.as_deref())?;
    for visit in &map.visits {
        let sql = "SELECT id FROM visit WHERE recording = ?";
        if one::<i64>(db, sql, [&visit.id])?.is_some() {
            continue;
        }
        let sql = "INSERT INTO visit (recording, map, hard) VALUES (?, ?, ?)";
        let id = put(db, sql, (&visit.id, map.id, visit.hard))?;
        for foe in map.running.iter().filter(|foe| foe.visit == visit.id) {
            let sql = "INSERT INTO running_foe (visit, seen_foe, level, x, y, plane) VALUES (?, ?, ?, ?, ?, ?)";
            let values = (id, foe.model, foe.level, foe.x, foe.y, foe.plane);
            put(db, sql, values)?;
        }
    }
    // Two groups can have become one
    put(db, "DELETE FROM spawn_group WHERE map = ?", [map.id])?;
    for group in &map.groups {
        let sql = "INSERT INTO spawn_group (map, number, hard, x, y, varies, seen, visits, watched) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)";
        let values = (
            map.id,
            group.number,
            group.hard,
            group.x,
            group.y,
            group.varies,
            group.seen,
            group.of,
            group.watched,
        );
        let id = put(db, sql, values)?;
        for (size, visits) in &group.sizes {
            let sql = "INSERT INTO spawn_size (spawn_group, foes, visits) VALUES (?, ?, ?)";
            put(db, sql, (id, size, visits))?;
        }
        for ((model, level), kind) in &group.kinds {
            let sql =
                "INSERT INTO spawn_kind (spawn_group, seen_foe, level, count) VALUES (?, ?, ?, ?)";
            put(db, sql, (id, model, level, kind.count))?;
        }
        for (place, (x, y)) in group.way.iter().enumerate() {
            let sql = "INSERT INTO spawn_point (spawn_group, place, x, y) VALUES (?, ?, ?, ?)";
            put(db, sql, (id, place, x, y))?;
        }
        for (speed, count) in &group.speeds {
            let sql = "INSERT INTO spawn_speed (spawn_group, speed, count) VALUES (?, ?, ?)";
            put(db, sql, (id, speed, count))?;
        }
        for foe in &group.foes {
            let sql = "INSERT INTO spawn (spawn_group, seen_foe, level, x, y, plane, looks, walking, appeared, player_x, player_y, wave) \
                       VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
            let values = (
                id,
                foe.model,
                foe.level,
                foe.x,
                foe.y,
                foe.plane,
                foe.looks,
                foe.walking,
                foe.appeared,
                foe.player.map(|at| at.0),
                foe.player.map(|at| at.1),
                foe.wave,
            );
            put(db, sql, values)?;
        }
    }
    Ok(())
}

pub(super) fn ground(db: &Connection, map: u32) -> Sql<Option<Ground>> {
    let sql = "SELECT * FROM ground_piece WHERE map = ? ORDER BY place";
    let pieces = all(db, sql, [map], |row| {
        let top = [row.get("top")?, row.get("top_left")?, row.get("top_right")?];
        let bottom = [
            row.get("bottom")?,
            row.get("bottom_left")?,
            row.get("bottom_right")?,
        ];
        Ok((row.get("plane")?, top, bottom))
    })?;
    if pieces.is_empty() {
        return Ok(None);
    }
    let sql = "SELECT piece, other FROM ground_link WHERE map = ? ORDER BY piece, other";
    let links = all(db, sql, [map], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let sql = "SELECT x, y FROM ground_exit WHERE map = ? ORDER BY place";
    let exits = all(db, sql, [map], point)?;
    let sql = "SELECT columns, heights FROM ground_height WHERE map = ? ORDER BY piece";
    let heights = all(db, sql, [map], |row| {
        let heights: String = row.get(1)?;
        Ok(Heights {
            columns: row.get(0)?,
            // The table takes nothing but JSON
            all: serde_json::from_str(&heights).unwrap_or_default(),
        })
    })?;
    Ok(Some(Ground {
        pieces,
        links,
        exits,
        heights,
    }))
}

/// Instead of the one that was there.
pub(super) fn write_ground(
    db: &Connection,
    map: u32,
    name: Option<&str>,
    ground: &Ground,
) -> Sql<()> {
    db::map(db, map, name)?;
    for table in ["ground_link", "ground_exit", "ground_piece"] {
        put(db, &format!("DELETE FROM {table} WHERE map = ?"), [map])?;
    }
    for (place, (plane, top, bottom)) in ground.pieces.iter().enumerate() {
        let sql = "INSERT INTO ground_piece VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)";
        let values = (
            map, place, plane, top[0], top[1], top[2], bottom[0], bottom[1], bottom[2],
        );
        put(db, sql, values)?;
    }
    for (piece, it) in ground.heights.iter().enumerate() {
        let heights = serde_json::json!(it.all).to_string();
        let sql = "INSERT INTO ground_height VALUES (?, ?, ?, ?)";
        put(db, sql, (map, piece, it.columns, heights))?;
    }
    for (piece, other) in &ground.links {
        let sql = "INSERT INTO ground_link VALUES (?, ?, ?) ON CONFLICT DO NOTHING";
        put(db, sql, (map, piece, other))?;
    }
    for (place, (x, y)) in ground.exits.iter().enumerate() {
        put(
            db,
            "INSERT INTO ground_exit VALUES (?, ?, ?, ?)",
            (map, place, x, y),
        )?;
    }
    Ok(())
}

/// Gives how many are new.
pub(super) fn add_doors(db: &Connection, met: &Met) -> Sql<usize> {
    let mut new = 0;
    for plane in &met.doors {
        db::map(db, met.map, met.name.as_deref())?;
        let sql = "INSERT INTO door VALUES (?, ?) ON CONFLICT DO NOTHING";
        new += db.prepare_cached(sql)?.execute((met.map, plane))?;
    }
    Ok(new)
}
