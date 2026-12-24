//! The points of a map file at which the player can come in. No other project was found that describes them, so what they mean
//! is worked out from the files: the layout ends exactly at the end of its part in all 370 maps, and 7 of the points are within
//! 100 units of where a player was recorded right after coming in.

use gw_core::Position;

use super::map_file::{Bytes, find};

type Answer<T> = Result<T, String>;

const PART: u32 = 0x2000_0007;
const PART_MARK: u32 = 0x4001_0020;
const VERSION: u8 = 0x0A;

/// A point at which the player can come in.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Arrival {
    /// The first or the second list of the file. What makes the difference is not known.
    pub list: u8,
    /// Up to 4 letters. Four digits are the number of a map that uses this file. Others are probably short for a neighbour, such
    /// as `mark` for The Marketplace, or for a place in a mission.
    pub name: String,
    pub at: Position,
    /// A guess: where the player looks, as part of a full turn of 256.
    pub direction: u8,
}

/// Reads them from the file of a map. Empty if it has none.
pub(super) fn read(file: &[u8]) -> Answer<Vec<Arrival>> {
    let Some(part) = find(file, PART) else {
        return Ok(Vec::new());
    };
    let mut bytes = Bytes(part);
    if (bytes.u32()?, bytes.u8()?) != (PART_MARK, VERSION) {
        return Err("its arrival points are of another version".into());
    }
    // Five numbers and four bytes that are not known
    bytes.skip(5 * 4 + 4)?;
    let mut arrivals = Vec::new();
    for list in [1, 2] {
        for _ in 0..bytes.u16()? {
            arrivals.push(arrival(&mut bytes, list)?);
        }
    }
    // Points without a name follow. If they do not end with the part, all was read wrong
    let others = usize::from(bytes.u16()?);
    bytes.skip(others * 8)?;
    if !bytes.0.is_empty() {
        return Err("its arrival points do not end where they should".into());
    }
    Ok(arrivals)
}

fn arrival(bytes: &mut Bytes<'_>, list: u8) -> Answer<Arrival> {
    let mut coordinate = || bytes.u32().map(|it| it.cast_signed() as f32);
    let at = Position::new(coordinate()?, coordinate()?);
    let direction = bytes.u8()?;
    // From the last letter to the first, filled up with zeros
    let letters: [u8; 4] = bytes.array()?;
    let letters = letters.iter().rev().filter(|letter| **letter != 0);
    Ok(Arrival {
        list,
        name: letters.map(|letter| char::from(*letter)).collect(),
        at,
        direction,
    })
}
