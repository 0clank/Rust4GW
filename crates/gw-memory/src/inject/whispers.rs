//! Counts the whispers that the player gets. The state of the game does not tell of them, so a hook looks at each line that
//! the game writes into its chat.
//!
//! It only counts. Unlike the original, it keeps neither the text nor the sender, so nothing can read them from here.
//!
//! It is only put into the game when somebody asks for it, and then stays, as the hook of the main loop does. The original
//! takes it out again when it ends.
// GWA2_Assembly_Chatlog.au3

use iced_x86::code_asm::{CodeAssembler, dword_ptr, eax, ebp, ecx, esi, word_ptr};
use iced_x86::{BlockEncoderOptions, IcedError};

use super::dialogs::{JUMP_SIZE, LOOKED_AT, jump, jump_target, replaced_length};
use super::{CodeMemory, InjectError, JUMP, check_written, redirect};
use crate::scan::Address;
use crate::{Memory, MemoryError};

const MARKER: [u8; 8] = *b"RUST4GWW";
/// Change it with every change of the code or of the block.
const VERSION: u32 = 1;

// The block: marker, version, its own address, how many bytes of the game were replaced, these bytes, then the code
const REPLACED: u32 = 0x10;
const CODE: u32 = 0x40;
/// Number of whispers so far, away from the code.
const COUNT: u32 = 0x0800;
const BLOCK_SIZE: u32 = 0x1000;

/// The channel of whispers that come in.
// GWA2_Assembly_Chatlog.au3: AssemblerCreateChatLog, GetChannelName
const RECEIVED: i32 = 14;
/// Is behind the name of the sender. The names of areas come through the same channel, without it.
// GWA2_Assembly_Chatlog.au3: ChatLogPollCallback
const SEPARATOR: i32 = 0x0108;
/// How far it is looked for, in letters.
// GWA2_Assembly_Chatlog.au3: ChatLogPollCallback, `wchar[256]`
const LOOKED_THROUGH: u32 = 256;

/// The hook in the function that writes a line into the chat.
#[derive(Clone, Copy, Debug)]
pub struct WhisperHook {
    block: u32,
}

impl WhisperHook {
    /// Puts the hook into the client, or uses the one that this program has put there before.
    // GWA2_Assembly_Chatlog.au3: MemoryWriteDetourEx, which replaces five bytes whatever they are
    pub fn install(game: &dyn CodeMemory, chat_log: &Address) -> Result<Self, InjectError> {
        if let Some(hook) = Self::find(game, chat_log)? {
            return Ok(hook);
        }
        let target = chat_log.get()?;
        let mut found = [0; LOOKED_AT];
        game.read(target, &mut found)?;
        let unknown = InjectError::UnknownFunction {
            address: target,
            found,
        };
        // A jump would be the one of another program
        let length = match found[0] {
            JUMP => return Err(unknown),
            _ => replaced_length(&found).ok_or(unknown)?,
        };
        let replaced = &found[..length];
        let block = game.allocate_code(BLOCK_SIZE)?;
        let mut bytes = fixed_part(block, target, replaced)?;
        bytes.resize(BLOCK_SIZE as usize, 0);
        game.write(block, &bytes)?;
        check_written(game, block, &bytes)?;
        let mut jump = jump(target, block + CODE).to_vec();
        // `nop`, so that no half instruction is left
        jump.resize(length, 0x90);
        redirect(game, target, replaced, &jump)?;
        Ok(Self { block })
    }

    /// Looks for the hook of this program, and only reads. `None` if it is not there.
    pub fn find(game: &dyn Memory, chat_log: &Address) -> Result<Option<Self>, InjectError> {
        let target = chat_log.get()?;
        let mut found = [0; JUMP_SIZE];
        game.read(target, &mut found)?;
        let Some(code) = jump_target(target, &found) else {
            return Ok(None);
        };
        let block = code.wrapping_sub(CODE);
        let mut begin = [0; CODE as usize];
        let read = game.read_some(block, &mut begin)?;
        if read < begin.len() || begin[..MARKER.len()] != MARKER {
            return Ok(None);
        }
        let length = usize::from(begin[REPLACED as usize]);
        let replaced = begin[REPLACED as usize + 4..].get(..length);
        let replaced = replaced.filter(|replaced| replaced.len() >= JUMP_SIZE);
        let expected = fixed_part(block, target, replaced.unwrap_or(&[0x90; JUMP_SIZE]))?;
        let mut present = vec![0; expected.len()];
        let read = game.read_some(block, &mut present)?;
        if read < present.len() || present != expected {
            return Err(InjectError::OtherVersion);
        }
        Ok(Some(Self { block }))
    }

    /// How many whispers have come since the hook is there.
    // GWA2_Assembly_Chatlog.au3: GetWhisperCounter
    pub fn count(self, memory: &dyn Memory) -> Result<u32, MemoryError> {
        memory.read_u32(self.block + COUNT)
    }
}

/// Everything in the block that never changes.
fn fixed_part(block: u32, target: u32, replaced: &[u8]) -> Result<Vec<u8>, MemoryError> {
    let code = detour(block, target, replaced)
        .map_err(|error| MemoryError::Other(format!("could not make the code: {error}")))?;
    let mut bytes = Vec::from(MARKER);
    bytes.extend(VERSION.to_le_bytes());
    bytes.extend(block.to_le_bytes());
    bytes.extend((replaced.len() as u32).to_le_bytes());
    bytes.extend(replaced);
    bytes.resize(CODE as usize, 0);
    bytes.extend(code);
    Ok(bytes)
}

/// Adds one to the count for each line of the right channel that has the separator.
///
/// The instructions of the game come first here, and last in the original. The game reads the message and the channel from the
/// same places a little later, `[ebp+8]` and `[ebp+C]`, so they are right after these instructions in any case.
// GWA2_Assembly_Chatlog.au3: AssemblerCreateChatLog
fn detour(block: u32, target: u32, replaced: &[u8]) -> Result<Vec<u8>, IcedError> {
    let mut a = CodeAssembler::new(32)?;
    let mut next = a.create_label();
    let mut count = a.create_label();
    let mut done = a.create_label();

    a.db(replaced)?;
    a.pushfd()?;
    a.pushad()?;
    a.cmp(dword_ptr(ebp + 0xC), RECEIVED)?;
    a.jne(done)?;
    a.mov(esi, dword_ptr(ebp + 8))?;
    a.test(esi, esi)?;
    a.je(done)?;
    a.mov(ecx, LOOKED_THROUGH)?;
    a.set_label(&mut next)?;
    a.movzx(eax, word_ptr(esi))?;
    a.test(eax, eax)?;
    a.je(done)?;
    a.cmp(eax, SEPARATOR)?;
    a.je(count)?;
    a.add(esi, 2)?;
    a.dec(ecx)?;
    a.jne(next)?;
    a.jmp(done)?;
    a.set_label(&mut count)?;
    a.inc(dword_ptr(block + COUNT))?;
    a.set_label(&mut done)?;
    a.popad()?;
    a.popfd()?;
    a.jmp(u64::from(target.wrapping_add(replaced.len() as u32)))?;

    let code = a.assemble_options(u64::from(block + CODE), BlockEncoderOptions::NONE)?;
    Ok(code.inner.code_buffer)
}
