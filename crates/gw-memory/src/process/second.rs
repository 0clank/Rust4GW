//! Lets the game start although another copy of it runs.
//!
//! Each copy asks at its start whether there is another one, and ends if so. The function that asks is changed in the memory of
//! a client that has not run yet: its file and the other clients stay as they are. Each client still needs a folder of its
//! own, because it does not share its `Gw.dat`.
//!
//! Not in the original. The place was looked up in two versions of the game, from March and December 2026, and is there exactly
//! once in each. The method is the one that GW Launcher uses. This is no copy of its code.

use super::Regions;
use crate::MemoryError;

/// The begin of the function up to an address that is another one in each version.
const START: [u8; 10] = [0x55, 0x8B, 0xEC, 0x81, 0xEC, 0x2C, 0x01, 0x00, 0x00, 0xA1];
/// What comes at [`PATTERN_PLACE`] of the function.
const PATTERN: [u8; 19] = [
    0x56, 0x57, 0x68, 0x00, 0x01, 0x00, 0x00, 0x89, 0x85, 0xF4, 0xFE, 0xFF, 0xFF, 0xC7, 0x00, 0x00,
    0x00, 0x00, 0x00,
];
const PATTERN_PLACE: u32 = 0x1A;
/// `xor eax,eax`, `nop` and `ret`: there is no other copy.
pub(super) const ANSWER_NO: [u8; 4] = [0x31, 0xC0, 0x90, 0xC3];

const PART: usize = 0x1_0000;

/// Changes the function. Only for a client that has not run yet. Changes nothing if the function is not there exactly once.
pub(super) fn allow_second(memory: &dyn Regions) -> Result<(), MemoryError> {
    let unknown = |why: &str| {
        MemoryError::Other(format!(
            "the check for a second copy {why} in this version of the game"
        ))
    };
    let places = find(memory)?;
    let place = match places[..] {
        [place] => place,
        [] => return Err(unknown("was not found")),
        _ => return Err(unknown("was found more than once")),
    };
    memory.write(place, &ANSWER_NO)?;
    let mut written = [0; ANSWER_NO.len()];
    memory.read(place, &mut written)?;
    if written != ANSWER_NO {
        let size = ANSWER_NO.len();
        return Err(MemoryError::Write {
            address: place,
            size,
        });
    }
    Ok(())
}

/// Every place where the function begins.
fn find(memory: &dyn Regions) -> Result<Vec<u32>, MemoryError> {
    let mut found = Vec::new();
    // Parts overlap, so that a pattern on the edge is seen
    let mut bytes = vec![0; PART + PATTERN.len() - 1];
    for region in memory.regions()? {
        let mut at = region.start;
        while at < region.end {
            let size = bytes.len().min((region.end - at) as usize);
            let read = memory.read_some(at, &mut bytes[..size])?;
            let matches = bytes[..read].windows(PATTERN.len()).enumerate();
            for (offset, _) in matches.filter(|(_, part)| *part == PATTERN) {
                let place = (at + offset as u32).wrapping_sub(PATTERN_PLACE);
                let mut start = [0; START.len()];
                let is_there = memory.read_some(place, &mut start)? == START.len();
                if is_there && start == START {
                    found.push(place);
                }
            }
            match at.checked_add(PART as u32) {
                Some(next) => at = next,
                None => break,
            }
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use super::*;
    use crate::Memory;
    use crate::fake::FakeMemory;

    const CODE: u32 = 0x0040_1000;

    struct Game(FakeMemory, Range<u32>);

    impl Memory for Game {
        fn read_some(&self, address: u32, buffer: &mut [u8]) -> Result<usize, MemoryError> {
            self.0.read_some(address, buffer)
        }
        fn write(&self, address: u32, data: &[u8]) -> Result<(), MemoryError> {
            self.0.write(address, data)
        }
    }

    impl Regions for Game {
        fn regions(&self) -> Result<Vec<Range<u32>>, MemoryError> {
            Ok(vec![self.1.clone()])
        }
    }

    /// The first bytes of the function as they are in the file of December 2026, with a made-up address.
    fn function() -> Vec<u8> {
        let mut code = START.to_vec();
        code.extend([0x10, 0x20, 0x30, 0x01]);
        code.extend([
            0x33, 0xC5, 0x89, 0x45, 0xFC, 0x8B, 0x45, 0x0C, 0x53, 0x8B, 0x5D, 0x08,
        ]);
        code.extend(PATTERN);
        code
    }

    fn game(functions: &[(usize, Vec<u8>)]) -> Game {
        let mut code = vec![0x90; 0x3_0000];
        for (at, function) in functions {
            code[*at..at + function.len()].copy_from_slice(function);
        }
        let end = CODE + code.len() as u32;
        let memory = FakeMemory::new();
        memory.add(CODE, code);
        Game(memory, CODE..end)
    }

    fn begin(game: &Game, at: u32) -> [u8; 5] {
        let mut bytes = [0; 5];
        game.read(CODE + at, &mut bytes).unwrap();
        bytes
    }

    #[test]
    fn the_function_says_that_there_is_no_other_copy() {
        // In the middle, and with its pattern across the edge of two parts
        for at in [0x1234, 0x1_0000 - 0x20] {
            let game = game(&[(at, function())]);
            allow_second(&game).unwrap();
            // Only four bytes, so the fifth is still that of the game
            let expected = [0x31, 0xC0, 0x90, 0xC3, 0xEC];
            assert_eq!(begin(&game, at as u32), expected);
        }
    }

    #[test]
    fn an_unknown_version_is_not_changed() {
        let mut other = function();
        other[0] = 0x56;
        let before = [0x55, 0x8B, 0xEC, 0x81, 0xEC];
        assert!(allow_second(&game(&[])).is_err());
        assert!(allow_second(&game(&[(0x100, other)])).is_err());
        let twice = game(&[(0x100, function()), (0x900, function())]);
        assert!(allow_second(&twice).is_err());
        assert_eq!(
            (begin(&twice, 0x100), begin(&twice, 0x900)),
            (before, before)
        );
    }
}
