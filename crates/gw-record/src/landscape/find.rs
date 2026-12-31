//! Which file of `Gw.dat` is the ground of a map, for those where nobody has written it down.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;

use gw_core::MapId;

use super::archive::Archive;
use super::{Answer, Landscape, STREAM, UNIT, arrivals, map_file, maps, name};
use crate::entry::Ground;

/// How many of the best files are shown for each map.
const SHOWN: usize = 3;

type Point = (f32, f32);
type Pieces = Vec<(u32, [i32; 3], [i32; 3])>;

/// Places on which somebody has stood, by the number of the map and whether it was in its outpost. A mission has the number of its
/// outpost, but often another ground.
pub type Points = BTreeMap<(u32, bool), Vec<Point>>;

/// Looks for ground on which all points of a map are, for those maps that are not in the list, and those with more points on
/// another ground than on that of the list. Then it says of each file with ground which maps say that they are in it. Nothing is saved.
pub fn find(archive: &Path, points: &Points) -> Answer<String> {
    find_in(Archive::<File>::open(archive)?, points)
}

pub(super) fn find_in<R: Read + Seek>(mut archive: Archive<R>, points: &Points) -> Answer<String> {
    let mut found: BTreeMap<(u32, bool), Vec<Fit>> = BTreeMap::new();
    let mut files = String::new();
    let mut count = 0;
    let mut grounds = HashMap::new();
    for file in archive.files(STREAM) {
        // Most of the others are no maps
        let Ok(content) = archive.file(file, STREAM) else {
            continue;
        };
        let Ok(land) = map_file::read(&content) else {
            continue;
        };
        count += 1;
        for (map, points) in points {
            let on = points.iter().filter(|it| is_on(&land.ground, **it)).count();
            let pieces = land.ground.pieces.len();
            let fits = found.entry(*map).or_default();
            fits.push(Fit { on, pieces, file });
        }
        let names = arrivals::read(&content).unwrap_or_default();
        let names = names.into_iter().map(|it| it.name).collect();
        let _ = writeln!(files, "{}", about(file, &land, &names, &mut grounds));
    }
    if count == 0 {
        return Err("there is no map in it".into());
    }
    let mut out = format!("{count} files with the ground of a map\n");
    for (at @ (map, is_outpost), points) in points {
        let mut fits = found.remove(at).unwrap_or_default();
        let listed = maps().find(|it| it.map.0 == *map).map(|it| it.landscape);
        let on_it = listed.map(|file| {
            let fit = fits.iter().find(|it| it.file == file);
            (file, fit.map_or(0, |it| it.on))
        });
        let most = fits.iter().map(|it| it.on).max();
        if on_it.is_some_and(|(_, on)| Some(on) == most) {
            continue;
        }
        // The smaller the ground, the less it is luck that all points are on it
        fits.sort_by_key(|it| (points.len() - it.on, it.pieces, it.file));
        let place = if *is_outpost { ", outpost" } else { "" };
        let _ = write!(out, "{}{place}, {} points", name(MapId(*map)), points.len());
        if let Some((file, on)) = on_it {
            let _ = write!(out, ", {on} on {file:#x} of the list");
        }
        let _ = writeln!(out);
        for Fit { on, pieces, file } in fits.iter().take(SHOWN) {
            let _ = writeln!(out, "  {file:#x}: {on} on its {pieces} pieces");
        }
    }
    let _ = write!(out, "\nAll files, with the maps that they name\n{files}");
    Ok(out)
}

/// What a file says about itself: how large it is, which maps are in the list with it and which it names, and other names.
fn about(
    file: u32,
    land: &Landscape,
    names: &BTreeSet<String>,
    grounds: &mut HashMap<Pieces, u32>,
) -> String {
    let [across, down] = [land.east - land.west, land.north - land.south].map(|it| it / UNIT);
    let (pieces, exits) = (land.ground.pieces.len(), land.ground.exits.len());
    let mut out = format!("{file:#x}: {across} by {down}, {pieces} pieces, {exits} exits");
    let mut say = |what: &str, all: Vec<String>| {
        if !all.is_empty() {
            let _ = write!(out, "; {what} {}", all.join(" "));
        }
    };
    let listed = maps().filter(|it| it.landscape == file);
    say("listed", listed.map(|it| it.map.0.to_string()).collect());
    // Four digits are the number of a map: see `Arrival`
    let is_number = |name: &&String| name.len() == 4 && name.parse::<u32>().is_ok();
    let (numbers, others): (Vec<_>, Vec<_>) = names.iter().partition(is_number);
    say("names", numbers.into_iter().cloned().collect());
    say("and", others.into_iter().cloned().collect());
    // Decorated for a festival, for example
    let same = *grounds.entry(land.ground.pieces.clone()).or_insert(file);
    say(
        "ground of",
        (same != file)
            .then(|| format!("{same:#x}"))
            .into_iter()
            .collect(),
    );
    out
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
