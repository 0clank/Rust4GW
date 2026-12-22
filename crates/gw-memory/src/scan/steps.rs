//! What has to be done with a found place to get the address that is wanted.

use crate::{Memory, MemoryError};

/// Reads a pointer that is part of the code.
pub(super) fn pointer(memory: &dyn Memory, address: u32) -> Result<u32, MemoryError> {
    match memory.read_u32(address)? {
        0 => Err(MemoryError::NullPointer { address }),
        pointer => Ok(pointer),
    }
}

/// Where a call or a long jump leads to.
///
/// The original does not check that there is one. The game would then jump to a random address, so here it is an error.
// Utils.au3: GetCallTargetAddress
pub(super) fn call_target(memory: &dyn Memory, address: u32) -> Result<u32, MemoryError> {
    match read_u8(memory, address)? {
        0xE8 | 0xE9 => long_target(memory, address),
        _ => Err(MemoryError::Other(format!(
            "there is no call at {address:#010x}"
        ))),
    }
}

fn long_target(memory: &dyn Memory, address: u32) -> Result<u32, MemoryError> {
    let distance = memory.read_u32(address.wrapping_add(1))?;
    Ok(address.wrapping_add(5).wrapping_add(distance))
}

/// Follows calls and jumps until there is other code.
// Utils.au3: ResolveDirectBranchTarget
pub(super) fn branch_target(memory: &dyn Memory, address: u32) -> Result<u32, MemoryError> {
    let mut place = address;
    for _ in 0..8 {
        place = match read_u8(memory, place)? {
            0xE8 | 0xE9 => long_target(memory, place)?,
            0xEB => {
                let distance = read_u8(memory, place.wrapping_add(1))?;
                // Looks like a bug in the original, kept as it is: `And` instead of `BitAND` makes every jump backwards
                // one of 1 byte
                let distance = if distance & 0x80 == 0 {
                    i32::from(distance)
                } else {
                    -1
                };
                place.wrapping_add(2).wrapping_add_signed(distance)
            }
            _ => return Ok(place),
        };
    }
    Err(MemoryError::Other(format!(
        "too many jumps from {address:#010x}"
    )))
}

/// Finds the first `wanted` in the code from `address` on. As in the original the last byte of the range is left out.
// Utils.au3: FindInRange, forwards
pub(super) fn find_after(
    memory: &dyn Memory,
    address: u32,
    range: usize,
    wanted: &[u8],
) -> Result<u32, MemoryError> {
    let mut code = vec![0; range.saturating_sub(1)];
    let read = memory.read_some(address, &mut code)?;
    code.truncate(read);
    code.windows(wanted.len())
        .position(|bytes| bytes == wanted)
        .map(|offset| address.wrapping_add(offset as u32))
        .ok_or_else(|| not_near(address))
}

/// Finds the start of the function that `address` lies in: the nearest one before it, at most 512 bytes away.
// Utils.au3: ScanToFunctionStart, and FindInRange backwards
pub(super) fn function_start(memory: &dyn Memory, address: u32) -> Result<u32, MemoryError> {
    const START: [u8; 3] = [0x55, 0x8B, 0xEC];
    let mut code = [0; 0x1FF];
    let first = address.wrapping_sub(code.len() as u32);
    memory.read(first, &mut code)?;
    code.windows(START.len())
        .rposition(|bytes| bytes == START)
        .map(|offset| first.wrapping_add(offset as u32))
        .ok_or_else(|| not_near(address))
}

fn not_near(address: u32) -> MemoryError {
    MemoryError::Other(format!("the expected code is not near {address:#010x}"))
}

fn read_u8(memory: &dyn Memory, address: u32) -> Result<u8, MemoryError> {
    let mut byte = [0];
    memory.read(address, &mut byte)?;
    Ok(byte[0])
}
