//! The hook that keeps the game from drawing.
//!
//! The code of the hook is part of the block from the beginning. The code of the game is only changed when the drawing is
//! stopped for the first time, by the same rules as the main loop.

use iced_x86::IcedError;
use iced_x86::code_asm::{CodeAssembler, CodeLabel, dword_ptr, esp};

use super::code::Places;
use super::{CodeMemory, Hook, InjectError, jump, redirect};

/// What the game has at the place of the hook: `add esp,4`, and the begin of a `cmp` of a number in its memory with a number
/// of one byte. Together they are the 10 bytes that the hook skips. The original writes over them without a look.
// GWA2_Assembly.au3: AssemblerCreateRenderingMod, and RenderingModReturn in the labels
pub(super) const DRAWING_ORIGINAL: [u8; 5] = [0x83, 0xC4, 0x04, 0x83, 0x3D];

/// Does the comparison of the game with our number instead. The game decides by the result whether to draw.
// GWA2_Assembly.au3: AssemblerCreateRenderingMod
pub(super) fn assemble(
    a: &mut CodeAssembler,
    places: &Places,
    back: Option<u32>,
    end: CodeLabel,
) -> Result<(), IcedError> {
    let Some(back) = back else {
        return a.jmp(end);
    };
    a.add(esp, 4)?;
    a.cmp(dword_ptr(places.stop_drawing), 1)?;
    a.jmp(u64::from(back))
}

impl Hook {
    /// Lets the game draw or not. Does nothing if it is so already.
    ///
    /// The original also hides the window. This leaves it, so that nobody has to look for a game that cannot be seen.
    // GWA2.au3: EnableRendering, DisableRendering
    pub fn draw(&self, game: &dyn CodeMemory, draws: bool) -> Result<(), InjectError> {
        let place = self.addresses.drawing_start.get()?;
        self.addresses.drawing_return.get()?;
        let ours = jump(place, self.handlers.drawing);
        let mut found = [0; DRAWING_ORIGINAL.len()];
        game.read(place, &mut found)?;
        let is_hooked = found == ours;
        if draws && !is_hooked {
            return Ok(());
        }
        let flag = Places::of(self.block).stop_drawing;
        game.write_u32(flag, u32::from(!draws))?;
        if is_hooked {
            return Ok(());
        }
        // Checks for unknown code itself
        redirect(game, place, &DRAWING_ORIGINAL, &ours)
    }
}
