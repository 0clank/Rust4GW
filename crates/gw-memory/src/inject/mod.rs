//! Code put into the game, and the queue of commands it reads.
//!
//! [`Hook::install`] puts a block of memory into the game and leads its main loop there. [`Hook::send`] writes a command into
//! that block, and the main loop carries it out.
//!
//! The original also hooks the trader, the rendering, the end of loading and the trade partner. No command needs those yet.

mod code;
mod entry;
#[cfg(test)]
mod tests;

pub use entry::Entry;

use crate::process::{Regions, is_modified_by_autoit};
use crate::scan::{CommandAddresses, ReadingAddresses};
use crate::{Memory, MemoryError};
use code::{Handlers, Places};

/// Slots in the queue.
// GWA2_Assembly.au3: MapScanResultsToLabels, QueueSize
const SLOTS: u32 = 64;
// GWA2_Assembly.au3: AssemblerCreateData, QueueBase
const SLOT_SIZE: u32 = 256;

/// What the game has at the place of the hook: `mov ebp,esp` and `fld dword[ebp+8]`. The hook does the same at its end.
// GWA2_Assembly.au3: AssemblerCreateMain
const ORIGINAL: [u8; 5] = [0x8B, 0xEC, 0xD9, 0x45, 0x08];
/// First byte of a jump, followed by the distance from its end.
// GWA2_Assembly.au3: WriteDetour
const JUMP: u8 = 0xE9;

/// Marks a client that this program has modified. The one of the original is `GWA2RAPI`.
const MARKER: [u8; 8] = *b"RUST4GW!";
/// Change it with every change of the code or of the block.
const VERSION: u32 = 1;

// The block: marker, version, its own address, the original code of the game, then the code. `CODE` has to stay the same in
// all versions, because a restarted program follows the jump to the code and finds the marker before it.
const CODE: u32 = 0x20;
/// The values that change begin here, away from the code.
const SAVED_INDEX: u32 = 0x1000;
const QUEUE_COUNTER: u32 = 0x1004;
const QUEUE: u32 = 0x1100;
/// A chat packet in the last slot is read 32 bytes past its end, so something has to follow.
const BLOCK_SIZE: u32 = QUEUE + SLOTS * SLOT_SIZE + 0x100;

/// Memory of the game that new code can be put into.
pub trait CodeMemory: Regions {
    /// Gives new memory, at least `size` bytes, that can be read, written and run. Its address is never 0 and a multiple of
    /// 256. It is never given back: the game may be running the code in it.
    // GWA2_Assembly.au3: ModifyMemory, VirtualAllocEx
    fn allocate_code(&self, size: u32) -> Result<u32, MemoryError>;
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InjectError {
    #[error(transparent)]
    Memory(#[from] MemoryError),
    #[error(
        "the main loop of the game at {address:#010x} is not as expected ({found:02x?}): another program may have changed it"
    )]
    UnknownCode { address: u32, found: [u8; 5] },
    #[error("another version of this program has modified this client: restart the game first")]
    OtherVersion,
    /// The game has not yet taken the command that was written 64 commands ago.
    #[error("the command queue is full")]
    QueueFull,
}

impl From<InjectError> for gw_core::Error {
    fn from(error: InjectError) -> Self {
        match error {
            InjectError::Memory(error) => error.into(),
            InjectError::QueueFull => Self::CommandLost(format!("a command, because {error}")),
            other => Self::Failed(other.to_string()),
        }
    }
}

/// What the hook needs to know of the game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookAddresses {
    base_pointer: u32,
    environment: u32,
    packet_location: u32,
    packet_send: u32,
    use_skill: u32,
    change_target: u32,
    move_to: u32,
    main_start: u32,
    main_return: u32,
}

impl HookAddresses {
    /// Fails with the first address that was not found.
    pub fn new(
        reading: &ReadingAddresses,
        commands: &CommandAddresses,
    ) -> Result<Self, MemoryError> {
        Ok(Self {
            base_pointer: reading.base_pointer,
            environment: commands.environment.get()?,
            packet_location: commands.packet_location.get()?,
            packet_send: commands.packet_send.get()?,
            use_skill: commands.use_skill.get()?,
            change_target: commands.change_target.get()?,
            move_to: commands.move_to.get()?,
            main_start: commands.main_start.get()?,
            main_return: commands.main_return.get()?,
        })
    }
}

/// The code in the game, ready to take commands. There must be only one for each client.
#[derive(Debug)]
pub struct Hook {
    block: u32,
    handlers: Handlers,
    /// Number of the slot for the next command.
    next: u32,
}

impl Hook {
    /// Puts the code into the client, or uses the code that this program has put there before.
    ///
    /// The game runs on meanwhile. Its main loop is changed last, with a single write. If anything fails before that, the
    /// game is as it was, except for some memory that nothing uses.
    // GWA2_Assembly.au3: ModifyMemory
    pub fn install(
        game: &dyn CodeMemory,
        module_base: u32,
        addresses: &HookAddresses,
    ) -> Result<Self, InjectError> {
        if is_modified_by_autoit(game, module_base)? {
            return Err(MemoryError::ModifiedByAutoIt.into());
        }
        let mut found = [0; ORIGINAL.len()];
        game.read(addresses.main_start, &mut found)?;
        if found == ORIGINAL {
            Self::install_new(game, addresses)
        } else {
            Self::reuse(game, addresses, found)
        }
    }

    fn install_new(game: &dyn CodeMemory, addresses: &HookAddresses) -> Result<Self, InjectError> {
        let block = game.allocate_code(BLOCK_SIZE)?;
        let (mut bytes, handlers) = fixed_part(block, addresses)?;
        // The changing values and all slots begin with 0
        bytes.resize(BLOCK_SIZE as usize, 0);
        game.write(block, &bytes)?;
        let mut written = vec![0; bytes.len()];
        game.read(block, &mut written)?;
        if written != bytes {
            let size = bytes.len();
            return Err(MemoryError::Write {
                address: block,
                size,
            }
            .into());
        }
        game.write(
            addresses.main_start,
            &jump(addresses.main_start, block + CODE),
        )?;
        Ok(Self {
            block,
            handlers,
            next: 0,
        })
    }

    /// `found` is what the game has instead of the original code.
    fn reuse(
        game: &dyn CodeMemory,
        addresses: &HookAddresses,
        found: [u8; ORIGINAL.len()],
    ) -> Result<Self, InjectError> {
        let unknown = InjectError::UnknownCode {
            address: addresses.main_start,
            found,
        };
        let [JUMP, distance @ ..] = found else {
            return Err(unknown);
        };
        let block = addresses
            .main_start
            .wrapping_add(ORIGINAL.len() as u32)
            .wrapping_add(u32::from_le_bytes(distance))
            .wrapping_sub(CODE);
        let mut marker = [0; MARKER.len()];
        let read = game.read_some(block, &mut marker)?;
        if read < marker.len() || marker != MARKER {
            return Err(unknown);
        }
        // The version, and in case nobody has changed it, the code too. This also compares all addresses
        let (expected, handlers) = fixed_part(block, addresses)?;
        let mut present = vec![0; expected.len()];
        let read = game.read_some(block, &mut present)?;
        if read < present.len() || present != expected {
            return Err(InjectError::OtherVersion);
        }
        let next = next_slot(game, block)?;
        Ok(Self {
            block,
            handlers,
            next,
        })
    }

    /// Hands a command to the game. `Ok` means that it was handed over, not that it happened: on some maps the hook
    /// throws commands away, and the game can ignore them too.
    // GWA2_Assembly.au3: Enqueue
    pub fn send(&mut self, memory: &dyn Memory, entry: &Entry) -> Result<(), InjectError> {
        let slot = slot(self.block, self.next);
        if memory.read_u32(slot)? != 0 {
            return Err(InjectError::QueueFull);
        }
        for (offset, bytes) in &entry.values {
            memory.write(slot + offset, bytes)?;
        }
        // From here on the game can take the command
        memory.write_u32(slot, entry.handler.address(&self.handlers))?;
        self.next = (self.next + 1) % SLOTS;
        Ok(())
    }
}

/// The begin of the block up to the end of the code: everything that never changes.
fn fixed_part(block: u32, addresses: &HookAddresses) -> Result<(Vec<u8>, Handlers), MemoryError> {
    let places = Places {
        code: block + CODE,
        saved_index: block + SAVED_INDEX,
        queue_counter: block + QUEUE_COUNTER,
        queue: block + QUEUE,
    };
    let (code, handlers) = code::assemble(&places, addresses)?;
    let mut bytes = Vec::from(MARKER);
    bytes.extend(VERSION.to_le_bytes());
    bytes.extend(block.to_le_bytes());
    bytes.extend(ORIGINAL);
    bytes.resize(CODE as usize, 0);
    bytes.extend(code);
    if bytes.len() > SAVED_INDEX as usize {
        return Err(MemoryError::Other(
            "the code for the game is too long".to_owned(),
        ));
    }
    Ok((bytes, handlers))
}

fn jump(from: u32, to: u32) -> [u8; ORIGINAL.len()] {
    let distance = to.wrapping_sub(from).wrapping_sub(ORIGINAL.len() as u32);
    let [a, b, c, d] = distance.to_le_bytes();
    [JUMP, a, b, c, d]
}

fn slot(block: u32, number: u32) -> u32 {
    block + QUEUE + number * SLOT_SIZE
}

/// Where a restarted program goes on: at the counter of the game, or after the commands that still wait there.
///
/// The original always goes on at the counter and so overwrites what still waits.
// GWA2_Assembly.au3: InitializeCommandStructures
fn next_slot(memory: &dyn Memory, block: u32) -> Result<u32, MemoryError> {
    let counter = || memory.read_u32(block + QUEUE_COUNTER);
    let mut first = counter()?;
    // The game can take commands meanwhile, but not more than there are slots
    for _ in 0..=SLOTS {
        if first >= SLOTS {
            break;
        }
        let mut next = first;
        for number in (first..SLOTS).chain(0..first) {
            if memory.read_u32(slot(block, number))? == 0 {
                next = number;
                break;
            }
        }
        let now = counter()?;
        if now == first {
            return Ok(next);
        }
        first = now;
    }
    Err(MemoryError::Other(
        "the command queue in the game is broken: restart the game first".to_owned(),
    ))
}
