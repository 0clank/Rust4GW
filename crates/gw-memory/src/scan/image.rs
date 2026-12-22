//! Where the parts of the program lie in memory, and reading them.

use std::ops::Range;

use crate::{Memory, MemoryError};

const PAGE: u32 = 0x1000;
/// How much is read at once.
const PIECE: u32 = 0x10_0000;
/// The code of the game is about 10 MB. Far more means that the header was not understood.
const LARGEST_SECTION: u32 = 0x400_0000;

/// The two parts of the program that are searched.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Sections {
    /// `.text`
    pub code: Range<u32>,
    /// `.rdata`. Without it only the patterns made from texts are missing.
    pub constants: Option<Range<u32>>,
}

/// Reads the header of the program that is loaded at `module_base`.
// GWA2_Assembly.au3: ReadExecutableSections
pub(super) fn sections(memory: &dyn Memory, module_base: u32) -> Result<Sections, MemoryError> {
    let no_program = || {
        MemoryError::Other(format!(
            "there is no program at address {module_base:#010x}"
        ))
    };
    let at = |offset: u32| module_base.wrapping_add(offset);

    if read_u16(memory, at(0))? != 0x5A4D {
        return Err(no_program());
    }
    let header = at(memory.read_u32(at(0x3C))?);
    let header_at = |offset: u32| header.wrapping_add(offset);
    if memory.read_u32(header)? != 0x4550 {
        return Err(no_program());
    }
    let count = read_u16(memory, header_at(6))?;
    let optional_size = read_u16(memory, header_at(20))?;

    let mut code = None;
    let mut constants = None;
    for index in 0..u32::from(count) {
        let mut entry = [0; 40];
        memory.read(
            header_at(24 + u32::from(optional_size) + index * 40),
            &mut entry,
        )?;
        let [n0, n1, n2, n3, n4, n5, n6, n7, rest @ ..] = entry;
        let [v0, v1, v2, v3, a0, a1, a2, a3, r0, r1, r2, r3, ..] = rest;
        let virtual_size = u32::from_le_bytes([v0, v1, v2, v3]);
        let raw_size = u32::from_le_bytes([r0, r1, r2, r3]);
        let start = at(u32::from_le_bytes([a0, a1, a2, a3]));
        let range = start..start.saturating_add(virtual_size.max(raw_size));
        match &[n0, n1, n2, n3, n4, n5, n6, n7] {
            b".text\0\0\0" => code = Some(range),
            b".rdata\0\0" => constants = Some(range),
            _ => {}
        }
    }
    let code = code.ok_or_else(|| {
        MemoryError::Other(format!(
            "the program at address {module_base:#010x} has no code section"
        ))
    })?;
    Ok(Sections { code, constants })
}

fn read_u16(memory: &dyn Memory, address: u32) -> Result<u16, MemoryError> {
    let mut bytes = [0; 2];
    memory.read(address, &mut bytes)?;
    Ok(u16::from_le_bytes(bytes))
}

/// Bytes that follow each other without a gap.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Block {
    pub address: u32,
    pub bytes: Vec<u8>,
}

/// Reads all of a range that can be read. The pieces are joined, so only a gap in the memory separates two blocks.
pub(super) fn load(memory: &dyn Memory, range: Range<u32>) -> Result<Vec<Block>, MemoryError> {
    let size = range.end.saturating_sub(range.start);
    if size > LARGEST_SECTION {
        return Err(MemoryError::Other(format!(
            "a section of the program is {size} bytes large: the header was not understood"
        )));
    }
    let mut blocks: Vec<Block> = Vec::new();
    let mut piece = vec![0; PIECE as usize];
    let mut address = range.start;
    // Whether the last block ends at `address`
    let mut joined = false;
    while address < range.end {
        let wanted = PIECE.min(range.end - address);
        let piece = &mut piece[..wanted as usize];
        let read = match memory.read_some(address, piece) {
            Ok(read) => read,
            Err(MemoryError::Read { .. }) => 0,
            Err(error) => return Err(error),
        };
        let bytes = &piece[..read.min(piece.len())];
        match blocks.last_mut() {
            Some(block) if joined => block.bytes.extend_from_slice(bytes),
            _ if bytes.is_empty() => {}
            _ => blocks.push(Block {
                address,
                bytes: bytes.to_vec(),
            }),
        }
        joined = bytes.len() == piece.len();
        let end = address + bytes.len() as u32;
        address = if joined {
            end
        } else {
            // What can be read changes only from page to page
            (end | (PAGE - 1)).saturating_add(1)
        };
    }
    Ok(blocks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakeMemory;

    #[test]
    fn gaps_separate_blocks_and_pieces_do_not() {
        let memory = FakeMemory::new();
        memory.add(0x1000, vec![1; PIECE as usize + 0x2000]);
        // Behind a gap of one page
        let second = 0x1000 + PIECE + 0x3000;
        memory.add(second, vec![2; 0x1800]);

        let blocks = load(&memory, 0x1000..second + 0x4000).unwrap();

        let found: Vec<_> = blocks.iter().map(|b| (b.address, b.bytes.len())).collect();
        assert_eq!(found, [(0x1000, PIECE as usize + 0x2000), (second, 0x1800)]);
    }
}
