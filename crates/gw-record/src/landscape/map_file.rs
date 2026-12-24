//! What the file of a map says about its ground.
//!
//! The parts of the file, the walkable ground and the exits are ported from GWToolboxpp (`Utils/ArenaNetFileParser.cpp`,
//! `Windows/Pathfinding/PathingMapDataLoader.h` and `.cpp`), the heights from GuildWarsMapBrowser by Jonathan Bjørn Greve
//! (`FFNA_MapFile.h` and `Terrain.cpp`). See `NOTICE.md`.

use std::collections::{BTreeSet, HashMap};

use gw_core::{Edge, Position, Trapezoid, Walkable};

use super::{Landscape, Terrain};

type Answer<T> = Result<T, String>;

const MARK: [u8; 4] = *b"ffna";
/// The mark, and a byte for the kind of file.
const HEAD: usize = 5;

// ArenaNetFileParser.h: ChunkType
const TERRAIN: u32 = 0x2000_0002;
const THINGS: u32 = 0x2000_0004;
const GROUND: u32 = 0x2000_0008;
const INFO: u32 = 0x2000_000C;
const THING_FILES: u32 = 0x2100_0004;

// PathingMapDataLoader.cpp: LoadPathingMapDataFromDAT
const GROUND_MARK: u32 = 0xEEFE_704C;
const MOST_PLANES: usize = 256;
/// More of anything means that it was read wrong.
const MOST: usize = 1_000_000;
/// Flag of a portal that is not for walking.
const CLOSED: u8 = 0x4;
/// Files of the models of travel portals, as in `gw-api`.
// Utils-Pathing.au3: PATHING_TRAVEL_PORTAL_MODELS
const TRAVEL_PORTALS: [u32; 8] = [
    0x4E6B2, 0x3C5AC, 0xA825, 0xE723, 0x858B, 0x28DA0, 0x1C533, 0x5E77A,
];

/// The heights are stored in squares of so many points.
// Terrain.cpp: GenerateTerrainMesh
const PATCH: usize = 32;

/// Reads the file of a map.
pub(super) fn read(file: &[u8]) -> Answer<Landscape> {
    if !file.starts_with(&MARK) {
        return Err("it is no file of a map".into());
    }
    let chunk =
        |kind: u32| find(file, kind).ok_or_else(|| format!("the part {kind:#x} is missing"));
    // PathingMapDataLoader.cpp: MapInfoChunk
    let mut info = Bytes(chunk(INFO)?);
    info.skip(5)?;
    let [west, south, east, north] = [info.f32()?, info.f32()?, info.f32()?, info.f32()?];
    if !(west < east && south < north) {
        return Err(format!("its edges are {west}, {south}, {east} and {north}"));
    }
    let mut ground = ground(chunk(GROUND)?)?;
    ground.exits = match (find(file, THING_FILES), find(file, THINGS)) {
        (Some(files), Some(things)) => Some(exits(files, things)?),
        _ => None,
    };
    Ok(Landscape {
        west,
        south,
        east,
        north,
        ground: crate::recorder::rounded(&ground),
        terrain: terrain(chunk(TERRAIN)?)?,
    })
}

/// The content of the first part of this kind.
pub(super) fn find(file: &[u8], kind: u32) -> Option<&[u8]> {
    let mut rest = Bytes(file.get(HEAD..)?);
    loop {
        let (found, size) = (rest.u32().ok()?, rest.u32().ok()?);
        let content = rest.take(size as usize).ok()?;
        if found == kind {
            return Some(content);
        }
    }
}

struct Portal {
    along: Vec<usize>,
    behind: usize,
    shared: u16,
    is_closed: bool,
}

fn ground(chunk: &[u8]) -> Answer<Walkable> {
    let mut bytes = Bytes(chunk);
    if bytes.u32()? != GROUND_MARK {
        return Err("its ground is of another version".into());
    }
    bytes.skip(8)?;
    bytes.tag(7)?;
    // All planes are in the next one
    bytes.begin(8)?;
    let count = bytes.u32()? as usize;
    if count > MOST_PLANES {
        return Err(format!("it says that it has {count} planes"));
    }
    let mut walkable = Walkable {
        complete: true,
        ..Walkable::default()
    };
    let mut planes = Vec::new();
    for number in 0..count {
        planes.push(plane(&mut bytes, number as u32, &mut walkable)?);
    }
    join(&planes, &mut walkable);
    Ok(walkable)
}

/// Adds the pieces of a plane, and gives the portals along them.
// PathingMapDataLoader.h: parse_plane
fn plane(bytes: &mut Bytes<'_>, number: u32, walkable: &mut Walkable) -> Answer<Vec<Portal>> {
    let mut head = Bytes(bytes.tag(0)?);
    let corners = head.u32()? as usize;
    head.skip(4)?;
    let count = head.u32()? as usize;
    head.skip(12)?;
    let portals = head.u32()? as usize;
    let along = head.u32()? as usize;
    if [corners, count, portals, along].iter().any(|it| *it > MOST) {
        return Err("it has too many pieces of ground".into());
    }
    // Its size is not that which it says
    bytes.begin(11)?;
    bytes.skip(corners * 8)?;
    bytes.tag(1)?;

    let first = walkable.trapezoids.len();
    let mut pieces = Bytes(bytes.tag(2)?);
    for index in first..first + count {
        for _ in 0..4 {
            let neighbour = pieces.u32()? as usize;
            // The other way round, it is the neighbour that says so
            if neighbour < count && first + neighbour > index {
                walkable.links.push((index, first + neighbour));
            }
        }
        pieces.skip(4)?;
        let [top, bottom] = [pieces.f32()?, pieces.f32()?];
        let mut edge = |y: f32| -> Answer<Edge> {
            let (left, right) = (pieces.f32()?, pieces.f32()?);
            Ok(Edge { y, left, right })
        };
        walkable.trapezoids.push(Trapezoid {
            plane: number,
            top: edge(top)?,
            bottom: edge(bottom)?,
        });
    }
    // The tree for finding the piece at a point
    for tag in 3..=6 {
        bytes.tag(tag)?;
    }
    let mut list = Bytes(bytes.tag(10)?);
    let along = (0..along).map(|_| Ok(list.u32()? as usize));
    let along = along.collect::<Answer<Vec<_>>>()?;
    let mut list = Bytes(bytes.tag(9)?);
    let portals = (0..portals).map(|_| {
        let (size, start) = (list.u16()? as usize, list.u16()? as usize);
        let (behind, shared) = (list.u16()? as usize, list.u16()?);
        let is_closed = list.u8()? & CLOSED != 0;
        let pieces = along.get(start..start + size).unwrap_or_default();
        let pieces = pieces.iter().filter(|piece| **piece < count);
        Ok(Portal {
            along: pieces.map(|piece| first + piece).collect(),
            behind,
            shared,
            is_closed,
        })
    });
    portals.collect()
}

/// Links the pieces on both sides of each portal, as `gw-api` does with the loaded map.
fn join(planes: &[Vec<Portal>], walkable: &mut Walkable) {
    // Both sides of a portal have the same number
    let mut sides: HashMap<(usize, usize, u16), &Portal> = HashMap::new();
    for (number, portals) in planes.iter().enumerate() {
        for portal in portals.iter().filter(|portal| !portal.is_closed) {
            let key = (number, portal.behind, portal.shared);
            sides.entry(key).or_insert(portal);
        }
    }
    let mut links = BTreeSet::new();
    for ((plane, behind, shared), portal) in &sides {
        let Some(other) = sides.get(&(*behind, *plane, *shared)) else {
            continue;
        };
        for &one in portal.along.iter().filter(|_| plane < behind) {
            links.extend(other.along.iter().map(|&other| (one, other)));
        }
    }
    walkable.links.extend(links);
}

/// Where the ways out to other maps are.
// PathingMapDataLoader.cpp: ParsePortalProps
fn exits(files: &[u8], things: &[u8]) -> Answer<Vec<Position>> {
    let (names, _) = files.get(5..).unwrap_or_default().as_chunks::<6>();
    let is_exit = |index: u16| {
        names.get(index as usize).is_some_and(|name| {
            let a = u32::from(u16::from_le_bytes([name[0], name[1]]));
            let b = u32::from(u16::from_le_bytes([name[2], name[3]]));
            let file = a.wrapping_sub(0xFF_00FF).wrapping_add(b * 0xFF00);
            a > 0xFF && b > 0xFF && TRAVEL_PORTALS.contains(&file)
        })
    };
    let mut bytes = Bytes(things);
    bytes.skip(10)?;
    let count = bytes.u16()?;
    let mut exits = Vec::new();
    for _ in 0..count {
        let index = bytes.u16()?;
        let (x, y) = (bytes.f32()?, bytes.f32()?);
        bytes.skip(37)?;
        let more = bytes.u8()? as usize;
        bytes.skip(more * 8)?;
        if is_exit(index) {
            exits.push(Position::new(x, y));
        }
    }
    Ok(exits)
}

// FFNA_MapFile.h: Chunk8
fn terrain(chunk: &[u8]) -> Answer<Terrain> {
    let mut bytes = Bytes(chunk);
    bytes.skip(4 + 4 + 1 + 4)?;
    let (columns, rows) = (bytes.u32()? as usize, bytes.u32()? as usize);
    bytes.skip(4 + 4 + 2 + 4 + 4 + 1 + 4)?;
    let is_right = |it: usize| it > 0 && it <= 4096 && it.is_multiple_of(PATCH);
    if !is_right(columns) || !is_right(rows) {
        return Err(format!("its heights are {columns} by {rows} points"));
    }
    let mut heights = vec![0.0; columns * rows];
    for patch in 0..columns * rows / (PATCH * PATCH) {
        let (down, right) = (patch / (columns / PATCH), patch % (columns / PATCH));
        for row in 0..PATCH {
            let start = (down * PATCH + row) * columns + right * PATCH;
            for height in &mut heights[start..start + PATCH] {
                // In the game, less is higher
                *height = -bytes.f32()?;
            }
        }
    }
    Ok(Terrain {
        columns,
        rows,
        heights,
    })
}

/// Reads one number after the other.
pub(super) struct Bytes<'a>(pub &'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, size: usize) -> Answer<&'a [u8]> {
        let parts = self.0.split_at_checked(size);
        let (taken, rest) = parts.ok_or("a part of it is cut off")?;
        self.0 = rest;
        Ok(taken)
    }

    pub(super) fn skip(&mut self, size: usize) -> Answer<()> {
        self.take(size).map(|_| ())
    }

    pub(super) fn array<const N: usize>(&mut self) -> Answer<[u8; N]> {
        let taken = self.take(N)?.first_chunk();
        taken
            .copied()
            .ok_or_else(|| "a part of it is cut off".into())
    }

    pub(super) fn u8(&mut self) -> Answer<u8> {
        self.array().map(|[byte]| byte)
    }

    pub(super) fn u16(&mut self) -> Answer<u16> {
        self.array().map(u16::from_le_bytes)
    }

    pub(super) fn u32(&mut self) -> Answer<u32> {
        self.array().map(u32::from_le_bytes)
    }

    pub(super) fn f32(&mut self) -> Answer<f32> {
        self.array().map(f32::from_le_bytes)
    }

    /// The head of a piece of data that has to be this one, and its size.
    fn begin(&mut self, tag: u8) -> Answer<usize> {
        match self.u8()? {
            found if found == tag => Ok(self.u32()? as usize),
            found => Err(format!("{found} is where {tag} should be")),
        }
    }

    pub(super) fn tag(&mut self, tag: u8) -> Answer<&'a [u8]> {
        let size = self.begin(tag)?;
        self.take(size)
    }
}
