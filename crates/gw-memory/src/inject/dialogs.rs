//! What NPCs offer. It cannot be read from the state of the game, so a second hook copies the messages about dialogs that the
//! game sends to its interface, and asks the game for their readable text. It changes and sends nothing.
//!
//! It is only put into the game when somebody asks for it, and then stays, as the hook of the main loop does.
//!
//! It also notes the numbers of the answers that the user clicks, for recording. Answers sent as commands from here do not come
//! this way. Nothing else of what the user does is noted.
//!
//! It notes too which shop an NPC opens, and the prices that traders name, because the game tells its interface that in the same way.
//!
//! With the same hook the game is asked for the readable text of other names, such as those of NPCs: see [`DialogHook::ask`].
// Utils-DialogCapture.au3

use iced_x86::code_asm::{
    CodeAssembler, ax, dword_ptr, dx, eax, ebp, ebx, ecx, edi, edx, esi, esp, word_ptr,
};
use iced_x86::{BlockEncoderOptions, IcedError};

use super::{CodeMemory, InjectError, JUMP, check_written, redirect};
use crate::scan::Address;
use crate::{Memory, MemoryError};

/// What this hook needs to know of the game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DialogAddresses {
    pub ui_message: Address,
    /// Without it, the texts stay unknown.
    pub validate_async_decode_str: Address,
}

const MARKER: [u8; 8] = *b"RUST4GWD";
/// Change it with every change of the code or of the block.
const VERSION: u32 = 4;

// The block: marker, version, its own address, how many bytes of the game were replaced, these bytes, then the code
const REPLACED: u32 = 0x10;
const CODE: u32 = 0x40;
const CALLBACK: u32 = 0x0400;
/// Number of messages so far. The values that change begin here, away from the code.
const COUNT: u32 = 0x0800;
/// Number of answers of the user so far, and the last of them. Apart from the messages, which they do not change.
const ANSWERS: u32 = 0x0804;
/// The slot of [`DialogHook::ask`] whose text the game shall be asked for, 0 for none.
const ASKED: u32 = 0x0808;
/// Number of messages about shops so far, and the last of them: the message and its first three fields.
const SHOPS: u32 = 0x080C;
const ANSWER_IDS: u32 = 0x0840;
const SHOP_SLOTS: u32 = 0x0900;
/// A power of 2, as is the size of each. Somebody who looks 10 times in a second misses none.
const KEPT_SHOPS: u32 = 64;
const SHOP_SLOT_SIZE: u32 = 16;
const KEPT_ANSWERS: u32 = 16;
const SLOTS_BEGIN: u32 = 0x1000;
// Utils-DialogCapture.au3: DIALOG_CAPTURE_SLOT_COUNT, DIALOG_CAPTURE_SLOT_SIZE
const SLOTS: u32 = 64;
const SLOT_SIZE: u32 = 0x1000;
/// Behind the messages, like their slots but only with the state and the texts. Several, because the game may never answer to one.
const NAMES_BEGIN: u32 = SLOTS_BEGIN + SLOTS * SLOT_SIZE;
const NAME_SLOTS: u32 = 16;
const BLOCK_SIZE: u32 = NAMES_BEGIN + NAME_SLOTS * SLOT_SIZE;

// A slot: the message, its first three fields, then these
const STATE: i32 = 0x10;
const ENCODED: i32 = 0x14;
const TEXT: i32 = 0x20C;
const ENCODED_LENGTH: u32 = 250;
const TEXT_LENGTH: u32 = 1700;

const TEXT_PENDING: u32 = 1;
const TEXT_READY: u32 = 2;

// Utils-DialogCapture.au3: UI_MESSAGE_DIALOG_BUTTON, UI_MESSAGE_DIALOG_BODY
const BUTTON: u32 = 0x1000_00A3;
const BODY: u32 = 0x1000_00A6;
/// The user has clicked an answer. Comes with its number, and not with a structure.
// Utils-DialogCapture.au3: UI_MESSAGE_SEND_DIALOG
const ANSWER: u32 = 0x3000_0016;

/// An NPC opens a shop: kind of the shop, something unknown, agent of the NPC.
// Py4GW_Reforged_Native: include/GW/common/constants/ui.h kVendorWindow, include/GW/context/ui.h VendorWindowPacket
const SHOP_WINDOW: u32 = 0x1000_00B5;
/// The wares of a shop: kind of the shop, how many, and where their numbers are.
// The same files: kVendorItems, VendorItemsPacket
const SHOP_WARES: u32 = 0x1000_00B9;
/// A trader names a price: item, price.
// The same files: kVendorQuote, VendorQuotePacket
const SHOP_PRICE: u32 = 0x1000_00BD;

/// More bytes than ever have to be replaced.
pub(super) const LOOKED_AT: usize = 16;
pub(super) const JUMP_SIZE: usize = 5;

/// What the game told its interface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DialogMessage {
    pub what: DialogPart,
    pub text: DialogText,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogPart {
    /// The window was opened with a new text. All options before are gone.
    Opened {
        /// The agent that speaks.
        // Utils-DialogCapture.au3: DialogCaptureRead, `agent`
        agent: u32,
    },
    Closed,
    Option {
        id: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DialogText {
    Unknown,
    /// The game gives it a moment later.
    Pending,
    Known(String),
}

/// The messages about the window that is open now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DialogMessages {
    /// How many there were since the hook is there.
    pub count: u32,
    /// The last [`DialogPart::Opened`] or [`DialogPart::Closed`] and all after it, the oldest first.
    pub last: Vec<DialogMessage>,
}

/// What the user has clicked since the hook is there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClickedAnswers {
    pub count: u32,
    /// The numbers of the last 16, the oldest first.
    pub last: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopMessage {
    /// `kind` as the game has it.
    Opened {
        agent: u32,
        kind: u32,
    },
    /// The wares, or those of the player that the shop would buy: see `kind`.
    Wares {
        count: u32,
        kind: u32,
    },
    Price {
        item: u32,
        price: u32,
    },
}

/// What was told about shops.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShopMessages {
    /// How many there were since the hook is there.
    pub count: u32,
    /// The oldest first. Never more than 64.
    pub last: Vec<ShopMessage>,
}

/// The hook in the function that brings messages to the interface.
#[derive(Debug)]
pub struct DialogHook {
    block: u32,
    /// The function of the game for texts was found.
    can_ask: bool,
}

impl DialogHook {
    /// Puts the hook into the client, or uses the one that this program has put there before.
    // Utils-DialogCapture.au3: DialogCaptureStart
    pub fn install(
        game: &dyn CodeMemory,
        addresses: &DialogAddresses,
    ) -> Result<Self, InjectError> {
        let target = addresses.ui_message.get()?;
        let decode = addresses.validate_async_decode_str.get().ok();
        let mut found = [0; LOOKED_AT];
        game.read(target, &mut found)?;
        if let Some(hook) = Self::reuse(game, target, decode, &found)? {
            return Ok(hook);
        }
        let length = replaced_length(&found).ok_or(InjectError::UnknownFunction {
            address: target,
            found,
        })?;
        let replaced = &found[..length];
        let block = game.allocate_code(BLOCK_SIZE)?;
        let mut bytes = fixed_part(block, target, decode, replaced)?;
        bytes.resize(BLOCK_SIZE as usize, 0);
        game.write(block, &bytes)?;
        check_written(game, block, &bytes)?;
        let mut jump = jump(target, block + CODE).to_vec();
        // `nop`, so that no half instruction is left
        jump.resize(length, 0x90);
        redirect(game, target, replaced, &jump)?;
        Ok(Self {
            block,
            can_ask: decode.is_some(),
        })
    }

    /// `None` if the hook of this program is not there. A jump of another program is fine: the new hook goes on with it.
    // Utils-DialogCapture.au3: DialogCaptureAttach
    fn reuse(
        game: &dyn Memory,
        target: u32,
        decode: Option<u32>,
        found: &[u8; LOOKED_AT],
    ) -> Result<Option<Self>, InjectError> {
        let Some(code) = jump_target(target, found) else {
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
        let expected = fixed_part(block, target, decode, replaced.unwrap_or(&[0x90; 5]))?;
        let mut present = vec![0; expected.len()];
        let read = game.read_some(block, &mut present)?;
        if read < present.len() || present != expected {
            return Err(InjectError::OtherVersion);
        }
        Ok(Some(Self {
            block,
            can_ask: decode.is_some(),
        }))
    }

    // Utils-DialogCapture.au3: DialogCaptureRead, DialogCaptureText
    pub fn read(&self, memory: &dyn Memory) -> Result<DialogMessages, MemoryError> {
        let count = memory.read_u32(self.block + COUNT)?;
        let mut last = Vec::new();
        for back in 1..=count.min(SLOTS) {
            let number = count.wrapping_sub(back) % SLOTS;
            let message = self.message(memory, number)?;
            let is_first = !matches!(message.what, DialogPart::Option { .. });
            last.push(message);
            if is_first {
                break;
            }
        }
        last.reverse();
        Ok(DialogMessages { count, last })
    }

    // Utils-DialogCapture.au3: DialogCaptureRead, `SENT`
    pub fn answers(&self, memory: &dyn Memory) -> Result<ClickedAnswers, MemoryError> {
        let count = memory.read_u32(self.block + ANSWERS)?;
        let first = count.saturating_sub(KEPT_ANSWERS);
        let last = (first..count).map(|number| {
            let place = number % KEPT_ANSWERS;
            memory.read_u32(self.block + ANSWER_IDS + 4 * place)
        });
        Ok(ClickedAnswers {
            count,
            last: last.collect::<Result<_, _>>()?,
        })
    }

    /// The messages about shops behind the first `after`.
    pub fn shops(&self, memory: &dyn Memory, after: u32) -> Result<ShopMessages, MemoryError> {
        let count = memory.read_u32(self.block + SHOPS)?;
        let new = count.wrapping_sub(after).min(KEPT_SHOPS).min(count);
        let mut last = Vec::new();
        for number in count - new..count {
            let slot = self.block + SHOP_SLOTS + number % KEPT_SHOPS * SHOP_SLOT_SIZE;
            let field = |field: u32| memory.read_u32(slot + 4 * field);
            last.push(match field(0)? {
                SHOP_WINDOW => ShopMessage::Opened {
                    kind: field(1)?,
                    agent: field(3)?,
                },
                SHOP_WARES => ShopMessage::Wares {
                    kind: field(1)?,
                    count: field(2)?,
                },
                _ => ShopMessage::Price {
                    item: field(1)?,
                    price: field(2)?,
                },
            });
        }
        Ok(ShopMessages { count, last })
    }

    fn message(&self, memory: &dyn Memory, number: u32) -> Result<DialogMessage, MemoryError> {
        let slot = self.block + SLOTS_BEGIN + number * SLOT_SIZE;
        let third = memory.read_u32(slot + 12)?;
        let what = match memory.read_u32(slot)? {
            BUTTON => DialogPart::Option { id: third },
            _ if third == 0 => DialogPart::Closed,
            _ => DialogPart::Opened {
                agent: memory.read_u32(slot + 8)?,
            },
        };
        let text = text_of(memory, slot)?;
        Ok(DialogMessage { what, text })
    }

    /// Asks the game for the readable text of a name that it has in its own code, such as that of an NPC. The game answers at one
    /// of its next messages to the interface, and [`Self::answer`] then has the text. `None` if the hook cannot ask, the name is
    /// too long, or there is no free place now: then ask again later.
    // GWA2.au3: DecodeEncStringAsync, which does the same through the queue of commands. That has room for only one program
    pub fn ask(
        &self,
        memory: &dyn Memory,
        name: &EncodedName,
    ) -> Result<Option<AskedName>, MemoryError> {
        if !self.can_ask || memory.read_u32(self.block + ASKED)? != 0 {
            return Ok(None);
        }
        for number in 0..NAME_SLOTS {
            let slot = self.block + NAMES_BEGIN + number * SLOT_SIZE;
            if memory.read_u32(slot + STATE as u32)? == TEXT_PENDING {
                continue;
            }
            let bytes: Vec<u8> = name.0.iter().flat_map(|unit| unit.to_le_bytes()).collect();
            memory.write(slot + ENCODED as u32, &bytes)?;
            memory.write_u32(slot + STATE as u32, TEXT_PENDING)?;
            // From here on the game can take it
            memory.write_u32(self.block + ASKED, slot)?;
            return Ok(Some(AskedName(slot)));
        }
        Ok(None)
    }

    /// What the game says to [`Self::ask`]. Unknown if somebody else has used the place meanwhile.
    pub fn answer(
        &self,
        memory: &dyn Memory,
        name: &EncodedName,
        asked: AskedName,
    ) -> Result<DialogText, MemoryError> {
        let text = text_of(memory, asked.0)?;
        // Behind the text, so that it belongs to this name
        let mut bytes = vec![0; 2 * name.0.len()];
        memory.read(asked.0 + ENCODED as u32, &mut bytes)?;
        let is_same = name.0.iter().flat_map(|unit| unit.to_le_bytes()).eq(bytes);
        Ok(if is_same { text } else { DialogText::Unknown })
    }
}

/// A name in the code of the game, with the 0 at its end.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct EncodedName(Vec<u16>);

impl EncodedName {
    /// `None` if there is no name, or it is too long to ask for.
    pub fn read(memory: &dyn Memory, address: u32) -> Result<Option<Self>, MemoryError> {
        let mut bytes = [0; 2 * ENCODED_LENGTH as usize];
        // It can be close to the end of what can be read
        let size = memory.read_some(address, &mut bytes)?;
        let (units, _) = bytes[..size].as_chunks::<2>();
        let units = units.iter().map(|unit| u16::from_le_bytes(*unit));
        let mut name: Vec<u16> = units.take_while(|unit| *unit != 0).collect();
        // Without the 0, it was cut
        if name.is_empty() || name.len() >= size / 2 {
            return Ok(None);
        }
        name.push(0);
        Ok(Some(Self(name)))
    }
}

/// The place for the answer to [`DialogHook::ask`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AskedName(u32);

fn text_of(memory: &dyn Memory, slot: u32) -> Result<DialogText, MemoryError> {
    Ok(match memory.read_u32(slot + STATE as u32)? {
        TEXT_READY => {
            let mut bytes = vec![0; 2 * TEXT_LENGTH as usize];
            memory.read(slot + TEXT as u32, &mut bytes)?;
            let (units, _) = bytes.as_chunks::<2>();
            let units = units.iter().map(|unit| u16::from_le_bytes(*unit));
            let units: Vec<u16> = units.take_while(|unit| *unit != 0).collect();
            DialogText::Known(String::from_utf16_lossy(&units))
        }
        TEXT_PENDING => DialogText::Pending,
        _ => DialogText::Unknown,
    })
}

/// Everything in the block that never changes.
fn fixed_part(
    block: u32,
    target: u32,
    decode: Option<u32>,
    replaced: &[u8],
) -> Result<Vec<u8>, MemoryError> {
    let failed = |error| MemoryError::Other(format!("could not make the code: {error}"));
    let code = detour(block, target, decode, replaced).map_err(failed)?;
    let callback = callback(block).map_err(failed)?;
    let mut bytes = Vec::from(MARKER);
    bytes.extend(VERSION.to_le_bytes());
    bytes.extend(block.to_le_bytes());
    bytes.extend((replaced.len() as u32).to_le_bytes());
    bytes.extend(replaced);
    bytes.resize(CODE as usize, 0);
    bytes.extend(code);
    let is_too_long = bytes.len() > CALLBACK as usize;
    bytes.resize(CALLBACK as usize, 0);
    bytes.extend(callback);
    if is_too_long || bytes.len() > COUNT as usize {
        return Err(MemoryError::Other(
            "the code for the dialogs is too long".to_owned(),
        ));
    }
    Ok(bytes)
}

/// Runs before the function of the game: copies a message about dialogs into the next slot and asks for its text.
// Utils-DialogCapture.au3: DialogCaptureDetourCode
fn detour(
    block: u32,
    target: u32,
    decode: Option<u32>,
    replaced: &[u8],
) -> Result<Vec<u8>, IcedError> {
    let mut a = CodeAssembler::new(32)?;
    let mut button = a.create_label();
    let mut other = a.create_label();
    let mut check = a.create_label();
    let mut copy = a.create_label();
    let mut count = a.create_label();
    let mut done = a.create_label();
    let mut shop = a.create_label();
    let mut no_shop = a.create_label();
    let mut nothing_asked = a.create_label();

    a.pushfd()?;
    a.pushad()?;
    if let Some(decode) = decode {
        a.mov(ebp, dword_ptr(block + ASKED))?;
        a.test(ebp, ebp)?;
        a.je(nothing_asked)?;
        // First, in case the game sends a message while it looks for the text
        a.mov(dword_ptr(block + ASKED), 0)?;
        ask_for_text(&mut a, block, decode)?;
        a.set_label(&mut nothing_asked)?;
    }
    // The message and its structure are the two arguments
    a.mov(eax, dword_ptr(esp + 0x28))?;
    a.mov(esi, dword_ptr(esp + 0x2C))?;
    a.cmp(eax, ANSWER as i32)?;
    a.jne(other)?;
    a.mov(ecx, dword_ptr(block + ANSWERS))?;
    a.and(ecx, (KEPT_ANSWERS - 1) as i32)?;
    a.imul_3(ecx, ecx, 4)?;
    a.mov(dword_ptr(ecx + (block + ANSWER_IDS)), esi)?;
    a.inc(dword_ptr(block + ANSWERS))?;
    a.jmp(done)?;

    a.set_label(&mut other)?;
    a.cmp(eax, SHOP_WINDOW as i32)?;
    a.je(shop)?;
    a.cmp(eax, SHOP_WARES as i32)?;
    a.je(shop)?;
    a.cmp(eax, SHOP_PRICE as i32)?;
    a.jne(no_shop)?;
    a.set_label(&mut shop)?;
    a.test(esi, esi)?;
    a.je(done)?;
    a.mov(edi, dword_ptr(block + SHOPS))?;
    a.and(edi, (KEPT_SHOPS - 1) as i32)?;
    a.imul_3(edi, edi, SHOP_SLOT_SIZE as i32)?;
    a.mov(dword_ptr(edi + (block + SHOP_SLOTS)), eax)?;
    for field in [0, 4, 8] {
        a.mov(ecx, dword_ptr(esi + field))?;
        a.mov(dword_ptr(edi + (block + SHOP_SLOTS + 4 + field)), ecx)?;
    }
    a.inc(dword_ptr(block + SHOPS))?;
    a.jmp(done)?;

    a.set_label(&mut no_shop)?;
    // edx: where in the structure the pointer to the text is
    a.mov(edx, 4)?;
    a.cmp(eax, BUTTON as i32)?;
    a.je(button)?;
    a.mov(edx, 8)?;
    a.cmp(eax, BODY as i32)?;
    a.jne(done)?;
    a.set_label(&mut button)?;
    a.test(esi, esi)?;
    a.jne(check)?;
    a.jmp(done)?;

    a.set_label(&mut check)?;
    a.mov(ecx, dword_ptr(block + COUNT))?;
    a.and(ecx, (SLOTS - 1) as i32)?;
    a.imul_3(ecx, ecx, SLOT_SIZE as i32)?;
    a.lea(ebp, dword_ptr(ecx + (block + SLOTS_BEGIN)))?;
    a.mov(dword_ptr(ebp), eax)?;
    a.mov(dword_ptr(ebp + STATE), 0)?;
    a.mov(dword_ptr(ebp + ENCODED), 0)?;
    a.add(edx, esi)?;
    a.mov(ebx, dword_ptr(edx))?;
    for field in [0, 4, 8] {
        a.mov(ecx, dword_ptr(esi + field))?;
        a.mov(dword_ptr(ebp + 4 + field), ecx)?;
    }
    a.test(ebx, ebx)?;
    a.je(count)?;
    a.lea(edi, dword_ptr(ebp + ENCODED))?;
    a.mov(ecx, ENCODED_LENGTH)?;
    a.set_label(&mut copy)?;
    a.movzx(edx, word_ptr(ebx))?;
    a.mov(word_ptr(edi), dx)?;
    a.test(edx, edx)?;
    a.je(count)?;
    a.add(ebx, 2)?;
    a.add(edi, 2)?;
    a.dec(ecx)?;
    a.jne(copy)?;
    // Too long: a cut text must not be given to the game
    a.mov(dword_ptr(ebp + ENCODED), 0)?;
    a.set_label(&mut count)?;
    a.inc(dword_ptr(block + COUNT))?;
    if let Some(decode) = decode {
        a.movzx(edx, word_ptr(ebp + ENCODED))?;
        a.test(edx, edx)?;
        a.je(done)?;
        a.mov(dword_ptr(ebp + STATE), TEXT_PENDING)?;
        ask_for_text(&mut a, block, decode)?;
    }
    a.set_label(&mut done)?;
    a.popad()?;
    a.popfd()?;
    let mut end = target.wrapping_add(replaced.len() as u32);
    match jump_target(target, replaced) {
        // Such a jump only works from where it was written
        Some(other) => end = other,
        None => a.db(replaced)?,
    }
    a.jmp(u64::from(end))?;

    let code = a.assemble_options(u64::from(block + CODE), BlockEncoderOptions::NONE)?;
    Ok(code.inner.code_buffer)
}

/// For the slot in `ebp`.
fn ask_for_text(a: &mut CodeAssembler, block: u32, decode: u32) -> Result<(), IcedError> {
    a.push(ebp)?;
    a.mov(eax, block + CALLBACK)?;
    a.push(eax)?;
    a.lea(eax, dword_ptr(ebp + ENCODED))?;
    a.push(eax)?;
    a.mov(eax, decode)?;
    a.call(eax)?;
    a.add(esp, 12)
}

/// The game calls it with a slot and its readable text.
// Utils-DialogCapture.au3: DialogCaptureCallbackCode
fn callback(block: u32) -> Result<Vec<u8>, IcedError> {
    let mut a = CodeAssembler::new(32)?;
    let mut copy = a.create_label();
    let mut end = a.create_label();
    a.push(esi)?;
    a.push(edi)?;
    a.mov(edx, dword_ptr(esp + 0xC))?;
    a.mov(esi, dword_ptr(esp + 0x10))?;
    a.lea(edi, dword_ptr(edx + TEXT))?;
    a.mov(word_ptr(edi), 0)?;
    a.test(esi, esi)?;
    a.je(end)?;
    a.mov(ecx, TEXT_LENGTH)?;
    a.set_label(&mut copy)?;
    a.movzx(eax, word_ptr(esi))?;
    a.mov(word_ptr(edi), ax)?;
    a.test(eax, eax)?;
    a.je(end)?;
    a.add(esi, 2)?;
    a.add(edi, 2)?;
    a.dec(ecx)?;
    a.jne(copy)?;
    a.mov(word_ptr(edi), 0)?;
    a.set_label(&mut end)?;
    a.mov(dword_ptr(edx + STATE), TEXT_READY)?;
    a.pop(edi)?;
    a.pop(esi)?;
    a.ret()?;
    let code = a.assemble_options(u64::from(block + CALLBACK), BlockEncoderOptions::NONE)?;
    Ok(code.inner.code_buffer)
}

pub(super) fn jump(from: u32, to: u32) -> [u8; JUMP_SIZE] {
    let distance = to.wrapping_sub(from).wrapping_sub(JUMP_SIZE as u32);
    let [a, b, c, d] = distance.to_le_bytes();
    [JUMP, a, b, c, d]
}

/// Where the code leads if it begins with a jump.
pub(super) fn jump_target(from: u32, code: &[u8]) -> Option<u32> {
    match code {
        [JUMP, a, b, c, d, ..] => {
            let distance = u32::from_le_bytes([*a, *b, *c, *d]);
            let end = from.wrapping_add(JUMP_SIZE as u32);
            Some(end.wrapping_add(distance))
        }
        _ => None,
    }
}

/// How many bytes the jump replaces: whole instructions only. `None` if one of them is unknown or would not work elsewhere.
// Utils-PacketCapture.au3: PacketCapturePrologueLength
pub(super) fn replaced_length(code: &[u8; LOOKED_AT]) -> Option<usize> {
    if code[0] == JUMP {
        return Some(JUMP_SIZE);
    }
    let mut length = 0;
    while length < JUMP_SIZE {
        length += instruction_length(code.get(length..)?)?;
    }
    (length <= LOOKED_AT).then_some(length)
}

// Utils-PacketCapture.au3: PacketCaptureInstructionLength
fn instruction_length(code: &[u8]) -> Option<usize> {
    let with_modrm = |rest: usize| Some(rest + modrm_length(code.get(1..)?)?);
    match code.first()? {
        0x50..=0x5F | 0x90 => Some(1),
        0x6A => Some(2),
        0x68 | 0xB8..=0xBF | 0xA1 | 0xA3 => Some(5),
        0x01 | 0x03 | 0x09 | 0x0B | 0x21 | 0x23 | 0x29 | 0x2B | 0x31 | 0x33 | 0x39 | 0x3B
        | 0x85 | 0x89 | 0x8B | 0x8D => with_modrm(1),
        0x83 | 0xC1 => with_modrm(2),
        0x81 | 0xC7 => with_modrm(5),
        // `inc`, `dec` and `push`, but neither `call` nor `jmp`
        0xFF if matches!((code.get(1)? >> 3) & 7, 0 | 1 | 6) => with_modrm(1),
        0x64 => Some(1 + instruction_length(&code[1..])?),
        _ => None,
    }
}

// Utils-PacketCapture.au3: PacketCaptureModRMLength
fn modrm_length(code: &[u8]) -> Option<usize> {
    let modrm = *code.first()?;
    let (kind, register) = (modrm >> 6, modrm & 7);
    let mut length = 1;
    if kind != 3 && register == 4 {
        length += 1;
        if kind == 0 && code.get(1)? & 7 == 5 {
            length += 4;
        }
    }
    Some(match kind {
        0 if register == 5 => length + 4,
        1 => length + 1,
        2 => length + 4,
        _ => length,
    })
}
