//! Asks the game how high the ground is.
//!
//! The game has a function for the height at one point. A small block of code calls it for many points in one round of the main
//! loop, and goes back to where all commands end. The game does not change by it, and its own code is not changed either.
//!
//! The original has nothing like it. Where the function is and what it takes is from the public source of
//! [Py4GW_Reforged_Native](https://github.com/apoguita/Py4GW_Reforged_Native), Apache 2.0. No code was taken from it.
// Py4GW_Reforged_Native: src/GW/map/map_methods.cpp QueryAltitude, docs/RE/altitude_plane_reverse_engineering.md

use iced_x86::IcedError;
use iced_x86::code_asm::{CodeAssembler, dword_ptr, eax, edi, esi, esp, ptr};

use super::{CodeMemory, Entry, Handler, Hook, InjectError, check_written};
use crate::scan::Address;
use crate::{Memory, MemoryError};

// The block: the code, then these values, then the points
const ASKED: u32 = 0x80;
const ANSWERED: u32 = 0x84;
const SIZE: u32 = 0x88;
const POINTS: u32 = 0x100;
/// A point: x, y and plane, as the function takes them, then whether there is ground, and its height.
const POINT_SIZE: u32 = 32;
const FOUND: i32 = 12;
const HEIGHT: i32 = 16;
const BLOCK_SIZE: u32 = POINTS + HeightAsker::MOST as u32 * POINT_SIZE;

/// How far around a point the game may look, as Py4GW has it.
const RADIUS: f32 = 5.0;
/// `push ebp`, `mov ebp,esp`
const FUNCTION_START: [u8; 3] = [0x55, 0x8B, 0xEC];

/// The code for this in the game. There is one for each time the program is started: it is small, and never given back.
#[derive(Debug)]
pub struct HeightAsker {
    block: u32,
    asked: u32,
}

impl HeightAsker {
    /// So many points at once, so that the game does not falter.
    pub const MOST: usize = gw_core::MOST_HEIGHTS;

    /// `function` is that of the game. `hook` has to stay the same one.
    pub fn install(
        game: &dyn CodeMemory,
        hook: &Hook,
        function: &Address,
    ) -> Result<Self, InjectError> {
        let function = function.get()?;
        let mut found = [0; 16];
        let read = game.read_some(function, &mut found)?;
        if read < found.len() || !found.starts_with(&FUNCTION_START) {
            return Err(InjectError::UnknownFunction {
                address: function,
                found,
            });
        }
        let block = game.allocate_code(BLOCK_SIZE)?;
        let failed =
            |error: String| MemoryError::Other(format!("could not make the code: {error}"));
        let mut bytes =
            code(block, function, hook.handlers.end).map_err(|error| failed(error.to_string()))?;
        if bytes.len() > ASKED as usize {
            return Err(failed("it is too long".to_owned()).into());
        }
        bytes.resize(BLOCK_SIZE as usize, 0);
        game.write(block, &bytes)?;
        check_written(game, block, &bytes)?;
        Ok(Self { block, asked: 0 })
    }

    /// Points as x, y and plane. More than [`Self::MOST`] are left out. What was asked before is forgotten.
    pub fn ask(
        &mut self,
        memory: &dyn Memory,
        hook: &mut Hook,
        points: &[(f32, f32, u32)],
    ) -> Result<(), InjectError> {
        let points = &points[..points.len().min(Self::MOST)];
        let mut bytes = Vec::new();
        for (x, y, plane) in points {
            bytes.extend(x.to_le_bytes());
            bytes.extend(y.to_le_bytes());
            bytes.extend(plane.to_le_bytes());
            bytes.extend([0; POINT_SIZE as usize - 12]);
        }
        // Until the last value is written, the game would do nothing
        memory.write_u32(self.block + SIZE, 0)?;
        memory.write(self.block + POINTS, &bytes)?;
        self.asked = self.asked.wrapping_add(1);
        memory.write_u32(self.block + ASKED, self.asked)?;
        memory.write_u32(self.block + SIZE, points.len() as u32)?;
        hook.send(memory, &Entry::numbers(Handler::Own(self.block), &[]))
    }

    /// The heights for the last points, in their order. `None` if the game has not answered. A point without ground on its
    /// plane has none. In the game up is less, here it is more.
    pub fn answer(&self, memory: &dyn Memory) -> Result<Option<Vec<Option<f32>>>, MemoryError> {
        if self.asked == 0 || memory.read_u32(self.block + ANSWERED)? != self.asked {
            return Ok(None);
        }
        let size = memory.read_u32(self.block + SIZE)?.min(Self::MOST as u32);
        let mut bytes = vec![0; (size * POINT_SIZE) as usize];
        memory.read(self.block + POINTS, &mut bytes)?;
        let (points, _) = bytes.as_chunks::<{ POINT_SIZE as usize }>();
        let heights = points.iter().map(|point| {
            let (words, _) = point.as_chunks::<4>();
            let height = f32::from_le_bytes(words[HEIGHT as usize / 4]);
            let is_found = words[FOUND as usize / 4] != [0; 4] && height.is_finite();
            is_found.then_some(-height)
        });
        Ok(Some(heights.collect()))
    }
}

/// `end` is where all commands of the hook end. There it brings back all registers.
fn code(block: u32, function: u32, end: u32) -> Result<Vec<u8>, IcedError> {
    let mut a = CodeAssembler::new(32)?;
    let mut next = a.create_label();
    let mut done = a.create_label();
    // The functions of the game keep these two
    a.mov(esi, block + POINTS)?;
    a.mov(edi, dword_ptr(block + SIZE))?;
    a.set_label(&mut next)?;
    a.test(edi, edi)?;
    a.jz(done)?;
    // The direction of the slope is not wanted
    a.push(0)?;
    a.lea(eax, ptr(esi + HEIGHT))?;
    a.push(eax)?;
    a.push(RADIUS.to_bits() as i32)?;
    a.push(esi)?;
    a.call(u64::from(function))?;
    a.add(esp, 16)?;
    a.mov(dword_ptr(esi + FOUND), eax)?;
    a.add(esi, POINT_SIZE as i32)?;
    a.dec(edi)?;
    a.jmp(next)?;
    a.set_label(&mut done)?;
    a.mov(eax, dword_ptr(block + ASKED))?;
    a.mov(dword_ptr(block + ANSWERED), eax)?;
    a.jmp(u64::from(end))?;
    a.assemble(u64::from(block))
}
