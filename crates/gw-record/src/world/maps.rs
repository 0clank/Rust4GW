//! The tables about maps: their ground, the visits, and the places of foes.

use rusqlite::{Connection, Params};

use super::db::{self, Sql, all, one, put};
use super::{KnownPlace, MapSeen, Point, Spawn, Visit};
use crate::entry::Ground;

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
        map.foes = spawns(db, map.id)?;
        let sql = "SELECT id, recording, hard FROM visit WHERE map = ? ORDER BY id";
        let visits = all(db, sql, [map.id], |row| {
            Ok((row.get::<_, i64>(0)?, row.get(1)?, row.get(2)?))
        })?;
        for (number, id, hard) in visits {
            let sql = "SELECT x, y FROM visit_point WHERE visit = ? ORDER BY place";
            let way = all(db, sql, [number], point)?;
            map.visits.push(Visit { id, hard, way });
        }
    }
    Ok(maps)
}

fn spawns(db: &Connection, map: u32) -> Sql<Vec<Spawn>> {
    let sql = "SELECT id, seen_foe, name, level, hard, x, y, plane, looks, group_number, seen, visits, walking, appeared \
               FROM spawn JOIN seen_foe ON model = seen_foe WHERE map = ? ORDER BY place";
    let mut spawns = all(db, sql, [map], |row| {
        let spawn = Spawn {
            model: row.get("seen_foe")?,
            name: row.get("name")?,
            level: row.get("level")?,
            hard: row.get("hard")?,
            x: row.get("x")?,
            y: row.get("y")?,
            plane: row.get("plane")?,
            looks: row.get("looks")?,
            group: row.get("group_number")?,
            seen: row.get("seen")?,
            of: row.get("visits")?,
            way: Vec::new(),
            walking: row.get("walking")?,
            appeared: row.get("appeared")?,
        };
        Ok((row.get::<_, i64>("id")?, spawn))
    })?;
    for (id, spawn) in &mut spawns {
        let sql = "SELECT x, y FROM spawn_point WHERE spawn = ? ORDER BY place";
        spawn.way = all(db, sql, [*id], point)?;
    }
    Ok(spawns.into_iter().map(|(_, spawn)| spawn).collect())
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
        for (place, (x, y)) in visit.way.iter().enumerate() {
            let sql = "INSERT INTO visit_point (visit, place, x, y) VALUES (?, ?, ?, ?)";
            put(db, sql, (id, place, x, y))?;
        }
    }
    // Their groups and counts can all be other ones now
    put(db, "DELETE FROM spawn WHERE map = ?", [map.id])?;
    for (place, spawn) in map.foes.iter().enumerate() {
        let sql = "INSERT INTO spawn (map, place, seen_foe, level, hard, x, y, plane, looks, group_number, seen, visits, \
                   walking, appeared) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
        let values = (
            map.id,
            place,
            spawn.model,
            spawn.level,
            spawn.hard,
            spawn.x,
            spawn.y,
            spawn.plane,
            spawn.looks,
            spawn.group,
            spawn.seen,
            spawn.of,
            spawn.walking,
            spawn.appeared,
        );
        let id = put(db, sql, values)?;
        for (place, (x, y)) in spawn.way.iter().enumerate() {
            let sql = "INSERT INTO spawn_point (spawn, place, x, y) VALUES (?, ?, ?, ?)";
            put(db, sql, (id, place, x, y))?;
        }
    }
    Ok(())
}

/// The maps whose ground is known.
pub(super) fn grounds(db: &Connection) -> Sql<Vec<u32>> {
    // Not all pieces: there are thousands for each map
    let sql = "SELECT id FROM map WHERE EXISTS (SELECT 1 FROM ground_piece WHERE map = map.id)";
    all(db, sql, [], |row| row.get(0))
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
    Ok(Some(Ground {
        pieces,
        links,
        exits,
    }))
}

/// It is always the same, so the first one stays.
pub(super) fn keep_ground(
    db: &Connection,
    map: u32,
    name: Option<&str>,
    ground: &Ground,
) -> Sql<()> {
    let sql = "SELECT place FROM ground_piece WHERE map = ? LIMIT 1";
    if one::<i64>(db, sql, [map])?.is_some() {
        return Ok(());
    }
    db::map(db, map, name)?;
    for (place, (plane, top, bottom)) in ground.pieces.iter().enumerate() {
        let sql = "INSERT INTO ground_piece VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)";
        let values = (
            map, place, plane, top[0], top[1], top[2], bottom[0], bottom[1], bottom[2],
        );
        put(db, sql, values)?;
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
