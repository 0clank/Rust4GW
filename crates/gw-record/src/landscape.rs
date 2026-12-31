//! The ground of all maps, from `Gw.dat`: the file of the game with everything in it. Nobody has to visit the maps, and the
//! game does not have to run.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;

use gw_core::{Continent, MapId, WorldRectangle};

use crate::entry::Ground;
use crate::world;

mod archive;
mod arrivals;
mod boxes;
mod find;
mod inflate;
mod map_file;
mod props;
mod store;

use archive::Archive;
pub use find::{Points, find};
pub use props::Side;

type Answer<T> = Result<T, String>;

const MAPS: &str = include_str!("landscape/maps.txt");
/// In the list, instead of a place.
const MISSION: &str = "mission";
/// Of the parts of a file, this one is the map.
// PathingMapDataLoader.cpp: LoadPathingMapDataFromDAT
const STREAM: u8 = 1;
/// Between two heights in the file.
const UNIT: f32 = 96.0;

/// A map with the file of its ground.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Placed {
    pub map: MapId,
    /// Where it is on the map of its continent. Dungeons are nowhere.
    pub place: Option<(Continent, WorldRectangle)>,
    /// Number of the file with its ground. Several maps can share one.
    pub landscape: u32,
    /// Only for the mission. The outpost with the same number has another ground.
    pub is_mission: bool,
}

/// The same with its edges in the west, south, east and north, in units of the game.
struct MapPlace {
    pub placed: Placed,
    pub edges: [f32; 4],
}

struct Landscape {
    west: f32,
    south: f32,
    east: f32,
    north: f32,
    ground: Ground,
    terrain: Terrain,
}

/// The terrain of a map, also of mountains, but without what stands on it.
#[derive(Clone, Debug, PartialEq)]
pub struct Heights {
    /// Where the first point is.
    pub west: f32,
    pub north: f32,
    /// From one point to the next.
    pub apart: f32,
    /// Points in a row.
    pub columns: usize,
    /// In rows from north to south, each from west to east. More is higher.
    pub points: Vec<f32>,
}

/// Heights in rows from north to south, each from west to east. More is higher.
struct Terrain {
    columns: usize,
    rows: usize,
    heights: Vec<f32>,
}

impl Landscape {
    /// How high the terrain is at a point. `None` outside.
    fn height(&self, x: f32, y: f32) -> Option<f32> {
        let Terrain {
            columns,
            rows,
            heights,
        } = &self.terrain;
        let (right, down) = ((x - self.west) / UNIT, (self.north - y) / UNIT);
        if right < 0.0 || down < 0.0 {
            return None;
        }
        let at = |column: usize, row: usize| {
            let is_inside = column < *columns && row < *rows;
            is_inside.then(|| heights.get(row * columns + column))?
        };
        let (column, row) = (right as usize, down as usize);
        let between = |a: &f32, b: &f32, part: f32| a + (b - a) * part;
        let upper = between(at(column, row)?, at(column + 1, row)?, right.fract());
        let lower = between(
            at(column, row + 1)?,
            at(column + 1, row + 1)?,
            right.fract(),
        );
        Some(between(&upper, &lower, down.fract()))
    }
}

/// Without the missions that have another ground than their outpost.
fn maps() -> impl Iterator<Item = Placed> {
    listed().filter(|placed| !placed.is_mission)
}

fn listed() -> impl Iterator<Item = Placed> {
    MAPS.lines().filter_map(placed)
}

/// Where the ground of a map is, or that of the mission with this number.
fn of(map: u32, is_mission: bool) -> Option<Placed> {
    let mission = listed().find(|placed| placed.is_mission && placed.map.0 == map);
    let mission = mission.filter(|_| is_mission);
    mission.or_else(|| maps().find(|placed| placed.map.0 == map))
}

fn placed(line: &str) -> Option<Placed> {
    let words: Vec<_> = line.split(' ').collect();
    let (map, place, file) = match words[..] {
        [map, "-" | MISSION, file] => (map, None, file),
        [map, continent, left, top, right, bottom, file] => {
            let rectangle = WorldRectangle {
                left: left.parse().ok()?,
                top: top.parse().ok()?,
                right: right.parse().ok()?,
                bottom: bottom.parse().ok()?,
            };
            let place = (Continent(continent.parse().ok()?), rectangle);
            (map, Some(place), file)
        }
        _ => return None,
    };
    Some(Placed {
        map: MapId(map.parse().ok()?),
        place,
        landscape: u32::from_str_radix(file.strip_prefix("0x")?, 16).ok()?,
        is_mission: words[1] == MISSION,
    })
}

/// The ground of a map from `world/ground.db`. `None` if it is not in there.
pub(crate) fn ground(home: &Path, map: u32, is_mission: bool) -> Answer<Option<Ground>> {
    match of(map, is_mission) {
        Some(placed) => store::ground(home, &placed),
        None => Ok(None),
    }
}

/// How high the terrain of a map is, from `world/ground.db`. `None` if it is not in there.
pub(crate) fn heights(home: &Path, map: u32, is_mission: bool) -> Answer<Option<Heights>> {
    match of(map, is_mission) {
        Some(placed) => store::heights(home, &placed),
        None => Ok(None),
    }
}

/// What blocks the view on a map, from `world/props.db`. `None` if it is not in there.
pub(crate) fn props(home: &Path, map: u32, is_mission: bool) -> Answer<Option<Vec<Vec<Side>>>> {
    match of(map, is_mission) {
        Some(placed) => store::props(home, &placed),
        None => Ok(None),
    }
}

/// The number of the file with the ground of a map. `None` if it is not in the list.
pub(crate) fn file_of(map: u32, is_mission: bool) -> Option<u32> {
    Some(of(map, is_mission)?.landscape)
}

/// The numbers of the files in the list, and then those of all others, of which most are no maps.
fn files<R: Read + Seek>(archive: &Archive<R>) -> (BTreeSet<u32>, Vec<u32>) {
    let known: BTreeSet<u32> = listed().map(|placed| placed.landscape).collect();
    let mut others = archive.files(STREAM);
    others.retain(|file| !known.contains(file));
    (known, others)
}

/// The names of the maps with this ground.
fn names_on(file: u32) -> String {
    let names = listed().filter(|placed| placed.landscape == file);
    let names: Vec<_> = names.map(|placed| name(placed.map)).collect();
    names.join(", ")
}

/// Reads what blocks the view on all ground from `Gw.dat`, and writes it to `world/props.db` as simple boxes.
pub fn load_props(home: &Path, archive: &Path) -> Answer<String> {
    load_props_from(home, Archive::<File>::open(archive)?)
}

fn load_props_from<R: Read + Seek>(home: &Path, mut archive: Archive<R>) -> Answer<String> {
    let (known, others) = files(&archive);
    let mut props = Vec::new();
    let mut out = String::new();
    let mut add = |file: u32, blocks: Vec<Vec<Side>>| {
        let boxes = blocks.iter().flat_map(|block| boxes::around(block));
        props.push((file, boxes.collect::<Vec<_>>()));
    };
    for file in known {
        let content = archive.file(file, STREAM);
        match content.and_then(|content| props::read(&content)) {
            Ok(blocks) => add(file, blocks),
            Err(error) => {
                let _ = writeln!(out, "Left out: {}, because {error}", names_on(file));
            }
        }
    }
    for file in others {
        let content = archive.file(file, STREAM);
        let content = content.ok().filter(|it| map_file::read(it).is_ok());
        if let Some(Ok(blocks)) = content.map(|content| props::read(&content)) {
            add(file, blocks);
        }
    }
    props.sort_unstable_by_key(|(file, _)| *file);
    if props.is_empty() {
        return Err(format!("{out}Nothing could be read"));
    }
    let size = store::write_props(home, &props)?;
    let _ = writeln!(
        out,
        "{} boxes on {} landscapes. world/props.db has {} KB",
        props.iter().map(|(_, blocks)| blocks.len()).sum::<usize>(),
        props.len(),
        size / 1024
    );
    Ok(out)
}

/// The points at which the player can come into a map, from `Gw.dat`. Nothing is saved.
pub fn arrivals(archive: &Path, map: MapId) -> Answer<String> {
    arrivals_from(Archive::<File>::open(archive)?, map)
}

fn arrivals_from<R: Read + Seek>(mut archive: Archive<R>, map: MapId) -> Answer<String> {
    let name = name(map);
    let mut out = String::new();
    for placed in listed().filter(|placed| placed.map == map) {
        let points = arrivals::read(&archive.file(placed.landscape, STREAM)?)?;
        let part = if placed.is_mission { ", mission" } else { "" };
        let _ = writeln!(out, "{} arrival points in {name}{part}", points.len());
        for point in points {
            let arrivals::Arrival {
                list,
                name,
                at,
                direction,
            } = point;
            let (x, y) = (at.x, at.y);
            let _ = writeln!(
                out,
                "  {name:4}  {x}, {y}  list {list}, direction {direction}"
            );
        }
    }
    if out.is_empty() {
        return Err(format!("the file of {name} is not known"));
    }
    Ok(out)
}

/// Reads all ground from `Gw.dat`, also that of which nobody knows the map, and says how it fits to that which was recorded. Only
/// if `is_saved`, it is written to `world/ground.db`. What was recorded stays as it is.
pub fn load(home: &Path, archive: &Path, is_saved: bool) -> Answer<String> {
    load_from(home, Archive::<File>::open(archive)?, is_saved)
}

fn load_from<R: Read + Seek>(
    home: &Path,
    mut archive: Archive<R>,
    is_saved: bool,
) -> Answer<String> {
    let mut landscapes = BTreeMap::new();
    let mut failed: BTreeMap<u32, String> = BTreeMap::new();
    let (known, others) = files(&archive);
    for file in known {
        let content = archive.file(file, STREAM);
        match content.and_then(|content| map_file::read(&content)) {
            Ok(landscape) => {
                landscapes.insert(file, landscape);
            }
            Err(error) => {
                failed.insert(file, error);
            }
        }
    }
    for file in others {
        let content = archive.file(file, STREAM);
        if let Ok(landscape) = content.and_then(|content| map_file::read(&content)) {
            landscapes.insert(file, landscape);
        }
    }
    let mut out = String::new();
    for (map, recorded) in world::recorded_ground(home)? {
        let found = of(map, true).and_then(|placed| landscapes.get(&placed.landscape));
        let compared = match found {
            Some(landscape) => compare(&recorded, landscape),
            None => "not found in Gw.dat".into(),
        };
        let _ = writeln!(out, "{}: {compared}", name(MapId(map)));
    }
    let places = places(|file| {
        let it = landscapes.get(&file)?;
        Some([it.west, it.south, it.east, it.north])
    });
    for MapPlace { placed, edges } in &places {
        // The heights and the place on the world map have to be about the same area
        let Some((_, at)) = placed.place else {
            continue;
        };
        let sizes = [edges[2] - edges[0], edges[3] - edges[1]].map(|size| size / UNIT);
        let terrain = &landscapes[&placed.landscape].terrain;
        let expected = [at.right - at.left, at.bottom - at.top];
        if sizes != expected.map(|size| size as f32)
            || sizes != [terrain.columns, terrain.rows].map(|size| size as f32)
        {
            let _ = writeln!(
                out,
                "{}: {} by {} units large, but {} by {} on the world map and {} by {} heights",
                name(placed.map),
                sizes[0],
                sizes[1],
                expected[0],
                expected[1],
                terrain.columns,
                terrain.rows
            );
        }
    }
    for (file, error) in &failed {
        let _ = writeln!(out, "Left out: {}, because {error}", names_on(*file));
    }
    let _ = writeln!(
        out,
        "{}, {} landscapes and {} pieces of ground",
        count_of(&places),
        landscapes.len(),
        landscapes
            .values()
            .map(|it| it.ground.pieces.len())
            .sum::<usize>()
    );
    if landscapes.is_empty() {
        return Err(format!("{out}Nothing could be read"));
    }
    if is_saved {
        let landscapes: Vec<_> = landscapes.into_iter().collect();
        let size = store::write(home, &landscapes, &places)?;
        let _ = writeln!(out, "Saved. world/ground.db has {} KB", size / 1024);
    } else {
        let _ = writeln!(out, "Nothing is saved yet. Do the same with --save.");
    }
    Ok(out)
}

/// The maps and missions of the list whose ground is there, with its `edges`.
fn places(edges: impl Fn(u32) -> Option<[f32; 4]>) -> Vec<MapPlace> {
    let places = listed().filter_map(|placed| {
        let edges = edges(placed.landscape)?;
        Some(MapPlace { placed, edges })
    });
    places.collect()
}

fn count_of(places: &[MapPlace]) -> String {
    let missions = places.iter().filter(|it| it.placed.is_mission).count();
    let maps = places.len() - missions;
    format!("{maps} maps, {missions} missions apart from their outposts")
}

/// Writes anew which map has which ground, after the list has changed. This does not need `Gw.dat`, because all ground is in
/// `world/ground.db` already.
pub fn place(home: &Path) -> Answer<String> {
    let edges = store::edges(home)?;
    let places = places(|file| edges.get(&file).copied());
    store::write_places(home, &places)?;
    let mut out = format!("Saved: {}\n", count_of(&places));
    let missing = listed().map(|placed| placed.landscape);
    let missing: BTreeSet<u32> = missing.filter(|file| !edges.contains_key(file)).collect();
    for file in missing {
        let _ = writeln!(
            out,
            "Left out: {}, because {file:#x} is not in it",
            names_on(file)
        );
    }
    Ok(out)
}

fn name_of(map: MapId) -> &'static str {
    gw_data::maps::display_name(map).unwrap_or("Map")
}

fn name(map: MapId) -> String {
    format!("{} ({})", name_of(map), map.0)
}

/// How much of the recorded ground is also in the file, and how far the heights are apart.
fn compare(recorded: &Ground, found: &Landscape) -> String {
    let mut pieces: HashMap<_, usize> = HashMap::new();
    for piece in &found.ground.pieces {
        *pieces.entry(piece).or_default() += 1;
    }
    let mut same = 0;
    for piece in &recorded.pieces {
        if let Some(left) = pieces.get_mut(piece).filter(|left| **left > 0) {
            *left -= 1;
            same += 1;
        }
    }
    let mut away: Vec<f32> = Vec::new();
    for ((plane, top, bottom), heights) in recorded.pieces.iter().zip(&recorded.heights) {
        // Bridges and stairs are things that stand on the terrain
        if *plane != 0 || heights.columns < 2 {
            continue;
        }
        let rows = heights.all.len() / heights.columns;
        for (place, height) in heights.all.iter().enumerate() {
            let (row, column) = (place / heights.columns, place % heights.columns);
            let down = row as f32 / rows.saturating_sub(1).max(1) as f32;
            let across = column as f32 / (heights.columns - 1) as f32;
            let between = |from: f32, to: f32, part: f32| from + (to - from) * part;
            let [y, left, right] =
                [0, 1, 2].map(|it| between(top[it] as f32, bottom[it] as f32, down));
            let there = found.height(between(left, right, across), y);
            if let (Some(height), Some(there)) = (height, there) {
                away.push((*height as f32 - there).abs());
            }
        }
    }
    away.sort_by(f32::total_cmp);
    let part = |part: usize| {
        away.get(away.len() * part / 100)
            .copied()
            .unwrap_or_default()
    };
    let mut out = format!(
        "{same} of {} recorded pieces are the same, Gw.dat has {}. Links: {} recorded, {} in Gw.dat. Exits: {} and {}",
        recorded.pieces.len(),
        found.ground.pieces.len(),
        recorded.links.len(),
        found.ground.links.len(),
        recorded.exits.len(),
        found.ground.exits.len()
    );
    if !away.is_empty() {
        let _ = write!(
            out,
            ". Heights: half of {} differ by less than {:.0}, 95 % by less than {:.0}",
            away.len(),
            part(50),
            part(95)
        );
    }
    out
}

#[cfg(test)]
mod tests;
