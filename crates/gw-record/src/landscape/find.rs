//! Which file of `Gw.dat` is the ground of a map, for those where nobody has written it down.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;

use gw_core::MapId;

use super::archive::Archive;
use super::{Answer, STREAM, map_file, maps, name};
use crate::entry::Ground;

/// How many of the best files are shown for each map.
const SHOWN: usize = 3;

type Point = (f32, f32);

/// Looks for ground on which all points of a map are, for those maps that are not in the list or have no place on the world map.
/// `points` are places on which somebody has stood, by the number of the map. Nothing is saved.
pub fn find(archive: &Path, points: &BTreeMap<u32, Vec<Point>>) -> Answer<String> {
    find_in(Archive::<File>::open(archive)?, points)
}

pub(super) fn find_in<R: Read + Seek>(
    mut archive: Archive<R>,
    points: &BTreeMap<u32, Vec<Point>>,
) -> Answer<String> {
    let is_placed = |map: u32| maps().any(|it| it.map.0 == map && it.place.is_some());
    let wanted: Vec<_> = points.iter().filter(|(map, _)| !is_placed(**map)).collect();
    let mut found: BTreeMap<u32, Vec<Fit>> = BTreeMap::new();
    let mut count = 0;
    for file in archive.files(STREAM) {
        // Most of the others are no maps
        let content = archive.file(file, STREAM);
        let Ok(land) = content.and_then(|content| map_file::read(&content)) else {
            continue;
        };
        count += 1;
        for (map, points) in &wanted {
            let on = points.iter().filter(|it| is_on(&land.ground, **it)).count();
            let pieces = land.ground.pieces.len();
            found
                .entry(**map)
                .or_default()
                .push(Fit { on, pieces, file });
        }
    }
    if count == 0 {
        return Err("there is no map in it".into());
    }
    let mut out = format!("{count} files with the ground of a map\n");
    for (map, points) in wanted {
        let listed = maps().find(|it| it.map.0 == *map).map(|it| it.landscape);
        let mut fits = found.remove(map).unwrap_or_default();
        // The smaller the ground, the less it is luck that all points are on it
        fits.sort_by_key(|it| (points.len() - it.on, it.pieces, it.file));
        let _ = write!(out, "{}, {} points", name(MapId(*map)), points.len());
        if let Some(file) = listed {
            let on = fits.iter().find(|it| it.file == file).map_or(0, |it| it.on);
            let _ = write!(out, ", {on} on {file:#x} of the list");
        }
        let _ = writeln!(out);
        for Fit { on, pieces, file } in fits.iter().take(SHOWN) {
            let _ = writeln!(out, "  {file:#x}: {on} on its {pieces} pieces");
        }
    }
    Ok(out)
}

struct Fit {
    /// Points that are on this ground.
    on: usize,
    pieces: usize,
    file: u32,
}

fn is_on(ground: &Ground, (x, y): Point) -> bool {
    ground.pieces.iter().any(|(_, top, bottom)| {
        let [
            [top, top_left, top_right],
            [bottom, bottom_left, bottom_right],
        ] = [top, bottom].map(|side| side.map(|it| it as f32));
        if !(bottom..=top).contains(&y) || top <= bottom {
            return false;
        }
        let part = (y - bottom) / (top - bottom);
        let side = |low: f32, high: f32| low + (high - low) * part;
        (side(bottom_left, top_left)..=side(bottom_right, top_right)).contains(&x)
    })
}
