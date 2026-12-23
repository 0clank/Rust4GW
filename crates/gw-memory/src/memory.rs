//! Reading and writing the memory of a process, real or made up. Shared by `scan`, `inject` and `gw-api`.

use crate::MemoryError;

/// Of [`Memory::take_turn`].
pub trait Turn {}

/// For a game that nobody else uses.
impl Turn for () {}

/// The memory of a 32-bit game client. Addresses and pointers are 4 bytes, whatever this program is built for.
pub trait Memory: Send {
    /// Fills as much of `buffer` as can be read and returns how much that is. Less than all is no error: the end of a
    /// structure can reach into memory that cannot be read.
    fn read_some(&self, address: u32, buffer: &mut [u8]) -> Result<usize, MemoryError>;

    /// Writes all of `data`, or fails.
    fn write(&self, address: u32, data: &[u8]) -> Result<(), MemoryError>;

    /// Fills all of `buffer`, or fails.
    fn read(&self, address: u32, buffer: &mut [u8]) -> Result<(), MemoryError> {
        if self.read_some(address, buffer)? == buffer.len() {
            Ok(())
        } else {
            Err(MemoryError::Read {
                address,
                size: buffer.len(),
            })
        }
    }

    /// Waits until nobody else puts a command into this game, also no other program of ours, and keeps them away until the
    /// result is dropped.
    fn take_turn(&self) -> Result<Box<dyn Turn>, MemoryError> {
        Ok(Box::new(()))
    }

    fn read_u32(&self, address: u32) -> Result<u32, MemoryError> {
        let mut bytes = [0; 4];
        self.read(address, &mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    }

    fn write_u32(&self, address: u32, value: u32) -> Result<(), MemoryError> {
        self.write(address, &value.to_le_bytes())
    }

    /// Follows a chain of pointers and returns the address at its end, not the value there. Takes the offsets as the original
    /// writes them: each but the last is added and a pointer read there, the last one is only added.
    /// A pointer that is 0 on the way is an error, for example while a map loads.
    // Utils.au3: MemoryReadPtr
    fn follow(&self, address: u32, offsets: &[u32]) -> Result<u32, MemoryError> {
        let Some((last, pointers)) = offsets.split_last() else {
            return Ok(address);
        };
        let mut address = address;
        for offset in pointers {
            let place = address.wrapping_add(*offset);
            address = self.read_u32(place)?;
            if address == 0 {
                return Err(MemoryError::NullPointer { address: place });
            }
        }
        Ok(address.wrapping_add(*last))
    }
}
