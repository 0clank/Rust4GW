//! Made-up memory, for the tests of this crate and of `gw-api`.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::inject::{CodeMemory, Paused};
use crate::process::Regions;
use crate::{Memory, MemoryError};

/// Memory made of blocks. Everything outside of them cannot be read or written, as in a real process.
#[derive(Debug, Default)]
pub struct FakeMemory {
    blocks: Mutex<BTreeMap<u32, Vec<u8>>>,
}

impl FakeMemory {
    /// Where the first code is put.
    pub const CODE: u32 = 0x7000_0000;

    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a block. Blocks must not overlap; two that touch are read as one.
    pub fn add(&self, address: u32, data: impl Into<Vec<u8>>) {
        self.blocks().insert(address, data.into());
    }

    fn blocks(&self) -> MutexGuard<'_, BTreeMap<u32, Vec<u8>>> {
        self.blocks.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn byte_mut(blocks: &mut BTreeMap<u32, Vec<u8>>, address: u32) -> Option<&mut u8> {
    let (start, block) = blocks.range_mut(..=address).next_back()?;
    block.get_mut((address - start) as usize)
}

impl Memory for FakeMemory {
    fn read_some(&self, address: u32, buffer: &mut [u8]) -> Result<usize, MemoryError> {
        let mut blocks = self.blocks();
        for (offset, byte) in buffer.iter_mut().enumerate() {
            let place = address.checked_add(offset as u32);
            match place.and_then(|place| byte_mut(&mut blocks, place)) {
                Some(value) => *byte = *value,
                None => return Ok(offset),
            }
        }
        Ok(buffer.len())
    }

    fn write(&self, address: u32, data: &[u8]) -> Result<(), MemoryError> {
        let mut blocks = self.blocks();
        let failed = MemoryError::Write {
            address,
            size: data.len(),
        };
        // All or nothing
        let places = (0..data.len() as u32).map(|offset| address.checked_add(offset));
        for place in places {
            if place
                .and_then(|place| byte_mut(&mut blocks, place))
                .is_none()
            {
                return Err(failed);
            }
        }
        for (offset, value) in data.iter().enumerate() {
            if let Some(byte) = byte_mut(&mut blocks, address + offset as u32) {
                *byte = *value;
            }
        }
        Ok(())
    }
}

impl Regions for FakeMemory {
    fn regions(&self) -> Result<Vec<Range<u32>>, MemoryError> {
        let blocks = self.blocks();
        let regions = blocks
            .iter()
            .map(|(start, block)| *start..start.saturating_add(block.len() as u32));
        Ok(regions.collect())
    }
}

/// A game without threads, so nothing is ever in the way of a change.
impl CodeMemory for FakeMemory {
    /// The first block is at [`FakeMemory::CODE`], each further one 0x10_0000 behind the last.
    fn allocate_code(&self, size: u32) -> Result<u32, MemoryError> {
        let mut address = Self::CODE;
        while self.blocks().contains_key(&address) {
            address += 0x10_0000;
        }
        self.add(address, vec![0; size as usize]);
        Ok(address)
    }

    fn pause(&self) -> Result<Box<dyn Paused + '_>, MemoryError> {
        Ok(Box::new(NoThreads))
    }

    fn let_run(&self) {}

    fn flush_code(&self, _address: u32, _size: u32) -> Result<(), MemoryError> {
        Ok(())
    }
}

struct NoThreads;

impl Paused for NoThreads {
    fn instruction_pointers(&self) -> Result<Vec<u32>, MemoryError> {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chains_are_followed_as_the_original_writes_them() {
        // GWA2.au3, GetFoesToKill: [0, 0x18, 0x2C, 0x850]
        let memory = FakeMemory::new();
        memory.add(0x1000, 0x2000u32.to_le_bytes());
        memory.add(0x2018, 0x3000u32.to_le_bytes());
        memory.add(0x302C, 0x4000u32.to_le_bytes());

        assert_eq!(memory.follow(0x1000, &[0, 0x18, 0x2C, 0x850]), Ok(0x4850));
    }

    #[test]
    fn an_empty_pointer_in_a_chain_is_an_error_that_may_pass() {
        let memory = FakeMemory::new();
        memory.add(0x1000, 0x2000u32.to_le_bytes());
        memory.add(0x2018, [0; 4]);

        let error = memory.follow(0x1000, &[0, 0x18, 0x2C]).unwrap_err();
        assert_eq!(error, MemoryError::NullPointer { address: 0x2018 });
        assert!(gw_core::Error::from(error).is_passing());
    }

    #[test]
    fn a_structure_can_reach_past_the_end() {
        let memory = FakeMemory::new();
        memory.add(0x1000, [7; 6]);

        assert_eq!(memory.read_some(0x1002, &mut [0; 8]), Ok(4));
        assert!(memory.read(0x1002, &mut [0; 8]).is_err());
        assert!(memory.write(0x1002, &[1; 8]).is_err());
        assert_eq!(memory.read_u32(0x1002), Ok(0x0707_0707));
    }
}
