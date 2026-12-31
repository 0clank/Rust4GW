//! `world/ground.db`: the ground of all maps, each landscape once. Apart from `world.db`, because it is large and only
//! changes with the game.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use rusqlite::{Connection, OpenFlags, OptionalExtension};

use super::boxes::{self, NUMBERS, Numbers};
use super::props::Side;
use super::{Heights, Landscape, MapPlace, Placed, Terrain, UNIT, name_of};
use crate::Ground;
use crate::world::FOLDER;

type Answer<T> = Result<T, String>;

const FILE: &str = "ground.db";
const TABLES: &str = include_str!("ground.sql");
/// Which map has which ground. By themselves, because they can be written anew without `Gw.dat`.
const PLACES: &str = include_str!("places.sql");
/// Every second point of the game is kept. More cannot be seen on a map, and would take four times the room.
const STEP: usize = 2;
/// Apart from `ground.db`, so that git does not get all of that again when only this changes.
const PROPS_FILE: &str = "props.db";
const PROPS_TABLE: &str = include_str!("props.sql");
/// Numbers for each piece.
const COLUMNS: usize = 7;

fn path(home: &Path) -> PathBuf {
    home.join(FOLDER).join(FILE)
}

/// Writes the file anew, and gives its size in bytes.
pub(super) fn write(
    home: &Path,
    landscapes: &[(u32, Landscape)],
    places: &[MapPlace],
) -> Answer<u64> {
    let path = path(home);
    let new = path.with_extension("db.new");
    let failed = |error: &dyn std::fmt::Display| format!("{}: {error}", new.display());
    fs::create_dir_all(home.join(FOLDER)).map_err(|error| failed(&error))?;
    let _ = fs::remove_file(&new);
    let fill = || -> rusqlite::Result<()> {
        let mut db = Connection::open(&new)?;
        let changes = db.transaction()?;
        changes.execute_batch(TABLES)?;
        changes.execute_batch(PLACES)?;
        for (file, it) in landscapes {
            let sql = "INSERT INTO landscape VALUES (?, ?, ?, ?, ?, ?, ?, ?)";
            let (columns, heights) = pack_terrain(&it.terrain);
            let values = (
                file,
                it.west,
                it.south,
                it.east,
                it.north,
                pack_ground(&it.ground),
                columns,
                heights,
            );
            changes.execute(sql, values)?;
        }
        add_places(&changes, places)?;
        changes.commit()
    };
    fill().map_err(|error| failed(&error))?;
    fs::rename(&new, &path).map_err(|error| failed(&error))?;
    let size = fs::metadata(&path).map_err(|error| failed(&error))?;
    Ok(size.len())
}

fn add_places(changes: &Connection, places: &[MapPlace]) -> rusqlite::Result<()> {
    for MapPlace { placed, edges } in places {
        let (map, name) = (placed.map.0, name_of(placed.map));
        if placed.is_mission {
            let sql = "INSERT INTO mission_ground VALUES (?, ?, ?)";
            changes.execute(sql, (map, name, placed.landscape))?;
            continue;
        }
        let sql = "INSERT INTO map_place VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
        let (continent, at) = placed.place.unzip();
        let [west, south, east, north] = edges;
        let values = (
            map,
            name,
            placed.landscape,
            continent.map(|it| it.0),
            at.map(|it| it.left),
            at.map(|it| it.top),
            at.map(|it| it.right),
            at.map(|it| it.bottom),
            west,
            south,
            east,
            north,
        );
        changes.execute(sql, values)?;
    }
    Ok(())
}

/// The edges of all ground, by its file: west, south, east and north.
pub(super) fn edges(home: &Path) -> Answer<BTreeMap<u32, [f32; 4]>> {
    let path = path(home);
    let read = || -> rusqlite::Result<BTreeMap<u32, [f32; 4]>> {
        let db = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut rows = db.prepare("SELECT file, west, south, east, north FROM landscape")?;
        let rows = rows.query_map([], |row| {
            let edges = [row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?];
            Ok((row.get(0)?, edges))
        })?;
        rows.collect()
    };
    read().map_err(|error| format!("{}: {error}", path.display()))
}

/// Writes anew which map has which ground, and leaves the ground as it is.
pub(super) fn write_places(home: &Path, places: &[MapPlace]) -> Answer<()> {
    let path = path(home);
    let write = || -> rusqlite::Result<()> {
        let mut db = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        let changes = db.transaction()?;
        changes.execute_batch(
            "DROP TABLE IF EXISTS map_place; DROP TABLE IF EXISTS mission_ground;",
        )?;
        changes.execute_batch(PLACES)?;
        add_places(&changes, places)?;
        changes.commit()
    };
    write().map_err(|error| format!("{}: {error}", path.display()))
}

/// The ground of a map. `None` if there is no file, or not this map in it.
pub(super) fn ground(home: &Path, placed: &Placed) -> Answer<Option<Ground>> {
    let path = path(home);
    if !path.exists() {
        return Ok(None);
    }
    let find = || -> rusqlite::Result<Option<Vec<u8>>> {
        let db = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let sql = "SELECT ground FROM landscape WHERE file = ?";
        db.query_row(sql, [placed.landscape], |row| row.get(0))
            .optional()
    };
    let failed = |error: String| format!("{}: {error}", path.display());
    let packed = find().map_err(|error| failed(error.to_string()))?;
    let ground = packed.map(|packed| {
        unpack_ground(&packed).ok_or_else(|| failed("a piece of ground is damaged".into()))
    });
    ground.transpose()
}

/// The heights of a map. `None` if there is no file, or not this map in it.
pub(super) fn heights(home: &Path, placed: &Placed) -> Answer<Option<Heights>> {
    let path = path(home);
    if !path.exists() {
        return Ok(None);
    }
    type Row = (f32, f32, usize, Vec<u8>);
    let find = || -> rusqlite::Result<Option<Row>> {
        let db = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let sql = "SELECT west, north, columns, terrain FROM landscape WHERE file = ?";
        db.query_row(sql, [placed.landscape], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .optional()
    };
    let failed = |error: String| format!("{}: {error}", path.display());
    let Some((west, north, columns, packed)) = find().map_err(|it| failed(it.to_string()))? else {
        return Ok(None);
    };
    let points = unpack_terrain(columns, &packed)
        .ok_or_else(|| failed("a piece of terrain is damaged".into()))?;
    Ok(Some(Heights {
        west,
        north,
        apart: UNIT * STEP as f32,
        columns,
        points,
    }))
}

/// Writes what blocks the view on all landscapes anew, and gives the size of the file in bytes.
pub(super) fn write_props(home: &Path, props: &[(u32, Vec<Numbers>)]) -> Answer<u64> {
    let path = home.join(FOLDER).join(PROPS_FILE);
    let new = path.with_extension("db.new");
    let failed = |error: &dyn std::fmt::Display| format!("{}: {error}", new.display());
    fs::create_dir_all(home.join(FOLDER)).map_err(|error| failed(&error))?;
    let _ = fs::remove_file(&new);
    let fill = || -> rusqlite::Result<()> {
        let mut db = Connection::open(&new)?;
        let changes = db.transaction()?;
        changes.execute_batch(PROPS_TABLE)?;
        let sql = "INSERT INTO props VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
        let mut insert = changes.prepare(sql)?;
        for (landscape, boxes) in props {
            for (number, numbers) in (1..).zip(boxes) {
                let [x, y, z, length, width, height, yaw, pitch, roll] = numbers;
                insert.execute((
                    landscape, number, x, y, z, length, width, height, yaw, pitch, roll,
                ))?;
            }
        }
        drop(insert);
        changes.commit()
    };
    fill().map_err(|error| failed(&error))?;
    fs::rename(&new, &path).map_err(|error| failed(&error))?;
    let size = fs::metadata(&path).map_err(|error| failed(&error))?;
    Ok(size.len())
}

/// What blocks the view on a map. `None` if there is no file, or not this map in it.
pub(super) fn props(home: &Path, placed: &Placed) -> Answer<Option<Vec<Vec<Side>>>> {
    let path = home.join(FOLDER).join(PROPS_FILE);
    if !path.exists() {
        return Ok(None);
    }
    let failed = |error: String| format!("{}: {error}", path.display());
    let find = || -> rusqlite::Result<Vec<Vec<Side>>> {
        let db = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let sql = "SELECT position_x, position_y, position_height, scale_length, scale_width, scale_height,
            rotation_yaw, rotation_pitch, rotation_roll FROM props WHERE landscape = ? ORDER BY box";
        let mut rows = db.prepare(sql)?;
        let boxes = rows.query_map([placed.landscape], |row| {
            let mut numbers: Numbers = [0; NUMBERS];
            for (at, number) in numbers.iter_mut().enumerate() {
                *number = row.get(at)?;
            }
            Ok(boxes::sides(numbers))
        })?;
        boxes.collect()
    };
    let boxes = find().map_err(|error| failed(error.to_string()))?;
    Ok((!boxes.is_empty()).then_some(boxes))
}

/// As `ground.sql` says.
fn pack_ground(ground: &Ground) -> Vec<u8> {
    let mut numbers = Vec::new();
    // Neighbours in the list are neighbours on the map, so the differences are small
    let mut add = |list: &mut dyn Iterator<Item = i32>| {
        let mut last = 0_i32;
        for number in list {
            numbers.push(number.wrapping_sub(last));
            last = number;
        }
    };
    let counts = [ground.pieces.len(), ground.links.len(), ground.exits.len()];
    for count in counts {
        add(&mut [count as i32].into_iter());
    }
    let row = |(plane, top, bottom): &(u32, [i32; 3], [i32; 3])| -> [i32; COLUMNS] {
        let ([a, b, c], [d, e, f]) = (*top, *bottom);
        [*plane as i32, a, b, c, d, e, f]
    };
    for column in 0..COLUMNS {
        add(&mut ground.pieces.iter().map(|piece| row(piece)[column]));
    }
    let mut links = ground.links.clone();
    links.sort_unstable();
    add(&mut links.iter().map(|(one, _)| *one as i32));
    add(&mut links.iter().map(|(_, other)| *other as i32));
    add(&mut ground.exits.iter().map(|(x, _)| *x));
    add(&mut ground.exits.iter().map(|(_, y)| *y));
    pack(numbers.iter().flat_map(|number| number.to_le_bytes()))
}

fn unpack_ground(packed: &[u8]) -> Option<Ground> {
    let mut bytes = Vec::new();
    ZlibDecoder::new(packed).read_to_end(&mut bytes).ok()?;
    let (numbers, _) = bytes.as_chunks::<4>();
    let mut numbers = numbers.iter().map(|number| i32::from_le_bytes(*number));
    let mut take = |count: usize| -> Option<Vec<i32>> {
        let mut last = 0_i32;
        let mut list = Vec::new();
        for _ in 0..count {
            last = last.wrapping_add(numbers.next()?);
            list.push(last);
        }
        Some(list)
    };
    let mut count = || usize::try_from(*take(1)?.first()?).ok();
    let (pieces, links, exits) = (count()?, count()?, count()?);
    let columns = (0..COLUMNS).map(|_| take(pieces));
    let columns = columns.collect::<Option<Vec<_>>>()?;
    let at = |column: usize, piece: usize| columns[column][piece];
    let side = |first: usize, piece: usize| [0, 1, 2].map(|column| at(first + column, piece));
    let ends = [take(links)?, take(links)?, take(exits)?, take(exits)?];
    let [one, other, x, y] = &ends;
    let links = one.iter().zip(other);
    Some(Ground {
        pieces: (0..pieces)
            .map(|piece| (at(0, piece) as u32, side(1, piece), side(4, piece)))
            .collect(),
        links: links
            .map(|(one, other)| (*one as usize, *other as usize))
            .collect(),
        exits: x.iter().copied().zip(y.iter().copied()).collect(),
        heights: Vec::new(),
    })
}

/// Points in a row, and all of them.
fn pack_terrain(terrain: &Terrain) -> (usize, Vec<u8>) {
    let columns = terrain.columns.div_ceil(STEP);
    let mut bytes = Vec::new();
    for row in terrain.heights.chunks_exact(terrain.columns).step_by(STEP) {
        let mut last = 0_i16;
        for height in row.iter().step_by(STEP) {
            // Never outside of the numbers: `as` stops at the ends
            let height = height.round() as i16;
            bytes.extend(height.wrapping_sub(last).to_le_bytes());
            last = height;
        }
    }
    (columns, pack(bytes))
}

/// The opposite of [`pack_terrain`].
fn unpack_terrain(columns: usize, packed: &[u8]) -> Option<Vec<f32>> {
    let mut bytes = Vec::new();
    ZlibDecoder::new(packed).read_to_end(&mut bytes).ok()?;
    let steps: Vec<i16> = bytes
        .as_chunks()
        .0
        .iter()
        .map(|two| i16::from_le_bytes(*two))
        .collect();
    if columns == 0 || steps.is_empty() || !steps.len().is_multiple_of(columns) {
        return None;
    }
    let rows = steps.chunks_exact(columns).flat_map(|row| {
        row.iter().scan(0_i16, |last, step| {
            *last = last.wrapping_add(*step);
            Some(f32::from(*last))
        })
    });
    Some(rows.collect())
}

fn pack(bytes: impl IntoIterator<Item = u8>) -> Vec<u8> {
    let bytes: Vec<u8> = bytes.into_iter().collect();
    let mut packed = ZlibEncoder::new(Vec::new(), Compression::best());
    // Writing to memory cannot fail
    let _ = packed.write_all(&bytes);
    packed.finish().unwrap_or_default()
}
