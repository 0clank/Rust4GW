//! `world/ground.db`: the ground of all maps, each landscape once. Apart from `world.db`, because it is large and only
//! changes with the game.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use rusqlite::{Connection, OpenFlags, OptionalExtension};

use super::map_file::Bytes;
use super::props::Side;
use super::{Heights, Landscape, MapPlace, Placed, Terrain, UNIT, name_of};
use crate::Ground;
use crate::world::FOLDER;

type Answer<T> = Result<T, String>;

const FILE: &str = "ground.db";
const TABLES: &str = include_str!("ground.sql");
/// Every second point of the game is kept. More cannot be seen on a map, and would take four times the room.
const STEP: usize = 2;
/// Apart from `ground.db`, so that git does not get all of that again when only this changes.
const PROPS_FILE: &str = "props.db";
const PROPS_TABLE: &str = "CREATE TABLE props (
    -- what blocks the view on a map, read from Gw.dat with `mcp props`. Packed with zlib, all numbers with the low byte first
    file INTEGER PRIMARY KEY, -- the landscape, as in ground.db
    -- for each block how many sides it has, in 4 bytes, and then 4 numbers of 4 bytes for each side: x, y and height of its
    -- normal, and its distance
    blocks BLOB NOT NULL
) STRICT;";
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
        for MapPlace { placed, edges } in places {
            let sql = "INSERT INTO map_place VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
            let at = placed.rectangle;
            let [west, south, east, north] = edges;
            let values = (
                placed.map.0,
                name_of(placed.map),
                placed.landscape,
                placed.continent.0,
                at.left,
                at.top,
                at.right,
                at.bottom,
                west,
                south,
                east,
                north,
            );
            changes.execute(sql, values)?;
        }
        changes.commit()
    };
    fill().map_err(|error| failed(&error))?;
    fs::rename(&new, &path).map_err(|error| failed(&error))?;
    let size = fs::metadata(&path).map_err(|error| failed(&error))?;
    Ok(size.len())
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
pub(super) fn write_props(home: &Path, props: &[(u32, Vec<Vec<Side>>)]) -> Answer<u64> {
    let path = home.join(FOLDER).join(PROPS_FILE);
    let new = path.with_extension("db.new");
    let failed = |error: &dyn std::fmt::Display| format!("{}: {error}", new.display());
    fs::create_dir_all(home.join(FOLDER)).map_err(|error| failed(&error))?;
    let _ = fs::remove_file(&new);
    let fill = || -> rusqlite::Result<()> {
        let mut db = Connection::open(&new)?;
        let changes = db.transaction()?;
        changes.execute_batch(PROPS_TABLE)?;
        for (file, blocks) in props {
            let bytes = blocks.iter().flat_map(|sides| {
                let count = (sides.len() as u32).to_le_bytes();
                let numbers = sides.iter().flatten().flat_map(|it| it.to_le_bytes());
                count.into_iter().chain(numbers)
            });
            let sql = "INSERT INTO props VALUES (?, ?)";
            changes.execute(sql, (file, pack(bytes)))?;
        }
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
    let find = || -> rusqlite::Result<Option<Vec<u8>>> {
        let db = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let sql = "SELECT blocks FROM props WHERE file = ?";
        db.query_row(sql, [placed.landscape], |row| row.get(0))
            .optional()
    };
    let Some(packed) = find().map_err(|error| failed(error.to_string()))? else {
        return Ok(None);
    };
    let mut bytes = Vec::new();
    ZlibDecoder::new(&packed[..])
        .read_to_end(&mut bytes)
        .map_err(|error| failed(error.to_string()))?;
    let mut bytes = Bytes(&bytes);
    let mut blocks = Vec::new();
    while !bytes.0.is_empty() {
        let count = bytes.u32().map_err(failed)?;
        let sides =
            (0..count).map(|_| Ok([bytes.f32()?, bytes.f32()?, bytes.f32()?, bytes.f32()?]));
        blocks.push(sides.collect::<Answer<_>>().map_err(failed)?);
    }
    Ok(Some(blocks))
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
