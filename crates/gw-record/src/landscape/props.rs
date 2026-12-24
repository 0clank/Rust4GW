//! What stands on a map and blocks the view, such as walls, bridges and rocks. The game keeps it as simple shapes, and
//! `boxes.rs` makes boxes of them.
//!
//! No source describes this part of the file. It was worked out from the files of Panjiang Peninsula, Sunqua Vale and Kinya
//! Province, and tested with 7,467 attacks from afar in recordings: with the terrain it is in the way of 410 of the 412 that the
//! game stopped.

use super::map_file::{Bytes, find};

type Answer<T> = Result<T, String>;

/// The game calls it "Sight".
const MARK: [u8; 4] = *b"THGS";
const SIGHT: u32 = 0x2000_0011;
const VERSION: u32 = 2;
/// A tree to find things faster, then the things, then their shapes.
const TREE: u8 = 0;
const THINGS: u8 = 1;
const SHAPES: u8 = 2;
/// More of anything means that it was read wrong.
const MOST: u32 = 10_000;

/// A side of a block: x, y and height of its normal, and how far it is from the middle of the map. Inside of the block,
/// `x * a + y * b + height * c + d` is below 0 for all of its sides.
pub type Side = [f32; 4];

/// All blocks of the file of a map. None if it has no such part.
pub(super) fn read(file: &[u8]) -> Answer<Vec<Vec<Side>>> {
    let Some(content) = find(file, SIGHT) else {
        return Ok(Vec::new());
    };
    let mut bytes = Bytes(content);
    if bytes.array()? != MARK || bytes.u32()? != VERSION {
        return Err("what blocks the view is of another version".into());
    }
    bytes.tag(TREE)?;
    let mut things = Bytes(bytes.tag(THINGS)?);
    let shapes = bytes.tag(SHAPES)?;
    let mut blocks = Vec::new();
    while !things.0.is_empty() {
        let shape = things.u32()? as usize;
        // From the map to the shape: three rows of a direction and a way
        let mut rows = [[0.0; 4]; 3];
        for number in rows.iter_mut().flatten() {
            *number = things.f32()?;
        }
        things.skip(4)?;
        for sides in shape_at(shapes, shape)? {
            blocks.push(sides.into_iter().map(|side| placed(side, &rows)).collect());
        }
    }
    Ok(blocks)
}

/// The blocks that a shape is made of, each as its sides.
fn shape_at(shapes: &[u8], at: usize) -> Answer<Vec<Vec<Side>>> {
    let from = |at: usize| shapes.get(at..).map(Bytes).ok_or("a shape is missing");
    let mut shape = from(at)?;
    let count = few(shape.u32()?)?;
    let mut blocks = Vec::new();
    for _ in 0..count {
        let mut block = from(shape.u32()? as usize)?;
        // 12 in all shapes that were looked at
        block.skip(4)?;
        let count = few(block.u32()?)?;
        let sides =
            (0..count).map(|_| Ok([block.f32()?, block.f32()?, block.f32()?, block.f32()?]));
        blocks.push(sides.collect::<Answer<_>>()?);
    }
    Ok(blocks)
}

fn few(count: u32) -> Answer<u32> {
    match count {
        0..=MOST => Ok(count),
        _ => Err(format!("a shape has {count} parts")),
    }
}

/// A side of a shape where it stands on the map. In the game, less is higher.
fn placed([a, b, c, d]: Side, rows: &[[f32; 4]; 3]) -> Side {
    let sum = |column: usize| a * rows[0][column] + b * rows[1][column] + c * rows[2][column];
    [sum(0), sum(1), -sum(2), sum(3) + d]
}
