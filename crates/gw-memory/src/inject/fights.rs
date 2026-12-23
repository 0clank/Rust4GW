//! Keeps the last messages of the server about fights: hits, attacks, skills, interrupts, knock downs, effects and projectiles.
//!
//! The game has a table with a function for each kind of message. This puts functions of its own into some places of that table.
//! They copy the message and go on with the function of the game, so the code of the game itself is not changed.
//!
//! The original has nothing like it. Where the table is and what the messages hold is from the public source of
//! [Py4GW_Reforged_Native](https://github.com/apoguita/Py4GW_Reforged_Native), Apache 2.0. No code was taken from it.
// Py4GW_Reforged_Native: src/GW/stoc/stoc_patterns.cpp ResolveGameServerHandlers, src/GW/stoc/stoc.cpp EnableHooks

use iced_x86::code_asm::{CodeAssembler, dword_ptr, eax, edi, edx, esi, esp};
use iced_x86::{BlockEncoderOptions, IcedError};

use super::{CodeMemory, InjectError, check_written};
use crate::scan::Address;
use crate::{Memory, MemoryError};

const MARKER: [u8; 8] = *b"RUST4GWF";
/// Change it with every change of the code or of the block.
const VERSION: u32 = 2;

// The block: marker, version, its own address, the functions of the game, then the code for each kind of message
const ORIGINALS: u32 = 0x10;
const CODE: u32 = 0x80;
const CODE_SIZE: u32 = 0x80;
/// Number of messages so far, away from the code.
const COUNT: u32 = 0x0800;
const RING: u32 = 0x1000;
/// A power of 2. Enough for many seconds of a big fight.
const SLOTS: u32 = 2048;
/// A power of 2: header, the values, and the time.
const SLOT_SIZE: u32 = 64;
/// The most values that a kind can have.
const VALUES: usize = 8;
const BLOCK_SIZE: u32 = RING + SLOTS * SLOT_SIZE;

/// Low part of a clock of Windows that each process can read, in steps of 100 ns.
// KUSER_SHARED_DATA: InterruptTime
pub(super) const CLOCK: u32 = 0x7FFE_0008;
const PER_MILLISECOND: u32 = 10_000;

/// The kinds of messages with the number of their values.
// include/GW/common/opcodes.h: GAME_SMSG_AGENT_ATTR_*, GAME_SMSG_AGENT_PROJECTILE_LAUNCHED, include/GW/common/stoc.h
const KINDS: [(u32, u32); 6] = [
    (FightPacket::VALUE, 3),
    (FightPacket::VALUE_WITH_TARGET, 4),
    (FightPacket::NUMBER, 3),
    (FightPacket::HIT, 4),
    (FightPacket::EFFECT_AT, 7),
    (FightPacket::PROJECTILE, 8),
];
/// So many of them have to work. The others are left out if the function of the game does not look as expected.
const NEEDED: usize = 4;

// From the variable of the game to the table: src/GW/stoc/stoc.cpp GameServer, StoCHandlerArray, StoCHandler
const CODEC: u32 = 0x8;
const TABLE: u32 = 0x2C;
const TABLE_SIZE: u32 = 0x34;
const ENTRY_SIZE: u32 = 12;
const ENTRY_FUNCTION: u32 = 8;
/// With another number of kinds, their numbers could mean something else.
// include/GW/common/opcodes.h
const KNOWN_SIZE: u32 = 0x1E8;
/// `push ebp`, `mov ebp,esp`
const FUNCTION_START: [u8; 3] = [0x55, 0x8B, 0xEC];

/// A message as the game has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FightPacket {
    pub header: u32,
    /// Those that the kind does not have are 0.
    pub values: [u32; VALUES],
    /// Milliseconds since it has come.
    pub ago: u32,
}

impl FightPacket {
    pub const VALUE: u32 = 0x9F;
    pub const VALUE_WITH_TARGET: u32 = 0xA0;
    pub const NUMBER: u32 = 0xA2;
    pub const HIT: u32 = 0xA3;
    pub const EFFECT_AT: u32 = 0xA1;
    pub const PROJECTILE: u32 = 0xA4;
}

/// What [`FightHook::read`] has found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FightPackets {
    /// All that have ever come.
    pub count: u32,
    pub missed: u32,
    pub packets: Vec<FightPacket>,
}

/// The functions in the table of the game.
#[derive(Clone, Copy, Debug)]
pub struct FightHook {
    block: u32,
}

impl FightHook {
    /// Puts the functions into the table, or uses those that this program has put there before.
    pub fn install(game: &dyn CodeMemory, server: &Address) -> Result<Self, InjectError> {
        if let Some(hook) = Self::find(game, server)? {
            return Ok(hook);
        }
        let places = places(game, server)?;
        let mut originals = [0; KINDS.len()];
        for (index, (original, place)) in originals.iter_mut().zip(places).enumerate() {
            *original = game.read_u32(place)?;
            let mut found = [0; 16];
            let read = game.read_some(*original, &mut found)?;
            if read < found.len() || !found.starts_with(&FUNCTION_START) {
                if index >= NEEDED {
                    *original = 0;
                    continue;
                }
                return Err(InjectError::UnknownFunction {
                    address: *original,
                    found,
                });
            }
        }
        let block = game.allocate_code(BLOCK_SIZE)?;
        let mut bytes = fixed_part(block, originals)?;
        bytes.resize(BLOCK_SIZE as usize, 0);
        game.write(block, &bytes)?;
        check_written(game, block, &bytes)?;
        // The game reads each place at once, so it needs no pause. Either function there is a right one
        for (index, place) in places.into_iter().enumerate() {
            if originals[index] == 0 {
                continue;
            }
            let ours = function(block, index);
            let written = game.write_u32(place, ours);
            let written = written.and_then(|()| game.read_u32(place));
            if written != Ok(ours) {
                let changed = places.into_iter().zip(originals).take(index + 1);
                for (place, original) in changed.filter(|(_, original)| *original != 0) {
                    game.write_u32(place, original)?;
                }
                return Err(match written {
                    Err(error) => error.into(),
                    Ok(_) => MemoryError::Write {
                        address: place,
                        size: 4,
                    }
                    .into(),
                });
            }
        }
        Ok(Self { block })
    }

    /// Looks for the functions of this program, and only reads. `None` if they are not there, or another program has put its
    /// own in front of them.
    pub fn find(game: &dyn Memory, server: &Address) -> Result<Option<Self>, InjectError> {
        let places = places(game, server)?;
        let block = game.read_u32(places[0])?.wrapping_sub(CODE);
        for (index, place) in places.into_iter().enumerate().take(NEEDED) {
            if game.read_u32(place)? != function(block, index) {
                return Ok(None);
            }
        }
        let mut begin = [0; MARKER.len()];
        let read = game.read_some(block, &mut begin)?;
        if read < begin.len() || begin != MARKER {
            return Ok(None);
        }
        let mut originals = [0; KINDS.len()];
        for (index, original) in originals.iter_mut().enumerate() {
            *original = game.read_u32(block + ORIGINALS + 4 * index as u32)?;
        }
        let expected = fixed_part(block, originals)?;
        let mut present = vec![0; expected.len()];
        let read = game.read_some(block, &mut present)?;
        if read < present.len() || present != expected {
            return Err(InjectError::OtherVersion);
        }
        for (index, place) in places.into_iter().enumerate().skip(NEEDED) {
            if originals[index] != 0 && game.read_u32(place)? != function(block, index) {
                return Ok(None);
            }
        }
        Ok(Some(Self { block }))
    }

    /// The messages behind the first `after`, or only their number without one.
    pub fn read(
        self,
        memory: &dyn Memory,
        after: Option<u32>,
    ) -> Result<FightPackets, MemoryError> {
        let count = memory.read_u32(self.block + COUNT)?;
        let after = after.unwrap_or(count);
        let new = count.wrapping_sub(after);
        if new == 0 {
            return Ok(FightPackets {
                count,
                ..FightPackets::default()
            });
        }
        // Behind the count, so that none is from the future
        let now = memory.read_u32(CLOCK)?;
        let kept = new.min(SLOTS);
        let mut packets = Vec::new();
        for number in (0..kept).map(|index| count.wrapping_sub(kept - index)) {
            let mut slot = [0; SLOT_SIZE as usize];
            memory.read(self.block + RING + number % SLOTS * SLOT_SIZE, &mut slot)?;
            let (words, _) = slot.as_chunks::<4>();
            let word = |index: usize| u32::from_le_bytes(words[index]);
            packets.push(FightPacket {
                header: word(0),
                values: std::array::from_fn(|index| word(index + 1)),
                ago: now.wrapping_sub(word(VALUES + 1)) / PER_MILLISECOND,
            });
        }
        // The game goes on meanwhile and may have used the oldest slots again. One more, which it may be filling just now
        let more = memory.read_u32(self.block + COUNT)?.wrapping_sub(count);
        let lost = (kept.saturating_add(more) + 1).saturating_sub(SLOTS);
        packets.drain(..packets.len().min(lost as usize));
        Ok(FightPackets {
            count,
            missed: new - packets.len() as u32,
            packets,
        })
    }
}

/// The function of this program for the kind at `index`.
fn function(block: u32, index: usize) -> u32 {
    block.wrapping_add(CODE + CODE_SIZE * index as u32)
}

/// Where the table has the functions for [`KINDS`].
fn places(game: &dyn Memory, server: &Address) -> Result<[u32; KINDS.len()], InjectError> {
    let server = game.read_u32(server.get()?)?;
    let codec = game.read_u32(server.wrapping_add(CODEC))?;
    let size = game.read_u32(codec.wrapping_add(TABLE_SIZE))?;
    if size != KNOWN_SIZE {
        return Err(InjectError::UnknownTable { size });
    }
    let table = game.read_u32(codec.wrapping_add(TABLE))?;
    Ok(KINDS.map(|(header, _)| table.wrapping_add(header * ENTRY_SIZE + ENTRY_FUNCTION)))
}

/// Everything in the block that never changes.
fn fixed_part(block: u32, originals: [u32; KINDS.len()]) -> Result<Vec<u8>, MemoryError> {
    let failed = |error: String| MemoryError::Other(format!("could not make the code: {error}"));
    let mut bytes = Vec::from(MARKER);
    bytes.extend(VERSION.to_le_bytes());
    bytes.extend(block.to_le_bytes());
    bytes.extend(originals.iter().flat_map(|original| original.to_le_bytes()));
    for (index, (header, values)) in KINDS.into_iter().enumerate() {
        let start = (CODE + CODE_SIZE * index as u32) as usize;
        if bytes.len() > start {
            return Err(failed("it is too long".to_owned()));
        }
        bytes.resize(start, 0);
        let code = copy(block, index as u32, header, values);
        bytes.extend(code.map_err(|error| failed(error.to_string()))?);
    }
    Ok(bytes)
}

/// Copies the message into the next slot. The count comes last, so that no slot is read before it is full.
///
/// The function of the game is called with the message as its only argument, and gets everything as if this had not been here.
fn copy(block: u32, index: u32, header: u32, values: u32) -> Result<Vec<u8>, IcedError> {
    let mut a = CodeAssembler::new(32)?;
    a.pushfd()?;
    a.pushad()?;
    // Behind 8 registers, the flags and the return address
    a.mov(esi, dword_ptr(esp + 0x28))?;
    a.mov(eax, dword_ptr(block + COUNT))?;
    a.and(eax, (SLOTS - 1) as i32)?;
    a.shl(eax, SLOT_SIZE.trailing_zeros() as i32)?;
    a.lea(edi, dword_ptr(eax + block + RING))?;
    a.mov(dword_ptr(edi), header)?;
    for value in 1..=VALUES as u32 {
        if value <= values {
            // The header comes first there too
            a.mov(edx, dword_ptr(esi + 4 * value))?;
            a.mov(dword_ptr(edi + 4 * value), edx)?;
        } else {
            a.mov(dword_ptr(edi + 4 * value), 0)?;
        }
    }
    a.mov(edx, dword_ptr(CLOCK))?;
    a.mov(dword_ptr(edi + 4 * (VALUES as u32 + 1)), edx)?;
    a.inc(dword_ptr(block + COUNT))?;
    a.popad()?;
    a.popfd()?;
    a.jmp(dword_ptr(block + ORIGINALS + 4 * index))?;
    let code = a.assemble_options(
        u64::from(function(block, index as usize)),
        BlockEncoderOptions::NONE,
    )?;
    Ok(code.inner.code_buffer)
}
