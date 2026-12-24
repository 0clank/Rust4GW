//! Code put into the game, and the queue of commands it reads.
//!
//! [`Hook::install`] puts a block of memory into the game and leads its main loop there. [`Hook::send`] writes a command into
//! that block, and the main loop carries it out.
//!
//! Two more hooks are only put in place when a command needs them: [`Hook::watch_trader`] for the answers of traders, and
//! [`Hook::draw`] for the drawing. The original also hooks the end of loading and the trade partner. No command needs those yet.

mod code;
mod dialogs;
mod drawing;
mod entry;
mod fights;
mod heights;
#[cfg(test)]
mod tests;
mod trade;
mod whispers;

pub use dialogs::{
    AskedName, ClickedAnswers, DialogAddresses, DialogHook, DialogMessage, DialogMessages,
    DialogPart, DialogText, EncodedName, ShopMessage, ShopMessages,
};
pub use entry::Entry;
pub use fights::{FightHook, FightPacket, FightPackets};
pub use heights::HeightAsker;
pub use trade::TradeAddresses;
pub use whispers::WhisperHook;

use crate::process::{Regions, is_modified_by_autoit};
use crate::scan::{Address, CommandAddresses, ReadingAddresses};
use crate::{Memory, MemoryError};
use code::{Handlers, Places};
use entry::Handler;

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
const VERSION: u32 = 7;

// The block: marker, version, its own address, the original code of the game, then the code. `CODE` has to stay the same in
// all versions, because a restarted program follows the jump to the code and finds the marker before it.
const CODE: u32 = 0x20;
/// The values that change begin here, away from the code.
const SAVED_INDEX: u32 = 0x1000;
const QUEUE_COUNTER: u32 = 0x1004;
// What the trader has answered
const QUOTE_NUMBER: u32 = 0x1008;
const QUOTE_ITEM: u32 = 0x100C;
const QUOTE_PRICE: u32 = 0x1010;
/// 1: the game does not draw.
const STOP_DRAWING: u32 = 0x1014;
/// Number of the slot for the next command, plus 1. 0 before the first one. The code in the game does not use it: it is there
/// for all who send commands, such as the bot, its recording and the window, so that they do not leave gaps in the queue.
const NEXT: u32 = 0x1018;
const QUEUE: u32 = 0x1100;
/// A chat packet in the last slot is read 32 bytes past its end, so something has to follow.
const BLOCK_SIZE: u32 = QUEUE + SLOTS * SLOT_SIZE + 0x100;

/// How often the game is stopped to find a moment in which its code can be changed.
const PAUSES: u32 = 50;

/// Memory of the game that new code can be put into, and code of the game that can be changed.
pub trait CodeMemory: Regions {
    /// Gives new memory, at least `size` bytes, that can be read, written and run. Its address is never 0 and a multiple of
    /// 256. It is never given back: the game may be running the code in it.
    // GWA2_Assembly.au3: ModifyMemory, VirtualAllocEx
    fn allocate_code(&self, size: u32) -> Result<u32, MemoryError>;

    /// Stops all threads of the game until the result is dropped. If one cannot be stopped, the others run on and this fails.
    fn pause(&self) -> Result<Box<dyn Paused + '_>, MemoryError>;

    /// Lets the game run for a moment between two pauses.
    fn let_run(&self);

    /// To be called after code was changed, so that the processor does not run what was there before.
    fn flush_code(&self, address: u32, size: u32) -> Result<(), MemoryError>;
}

/// A game that is stopped. It runs on when this is dropped, whatever happened meanwhile.
pub trait Paused {
    /// The address of the next instruction of each thread.
    fn instruction_pointers(&self) -> Result<Vec<u32>, MemoryError>;
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InjectError {
    #[error(transparent)]
    Memory(#[from] MemoryError),
    #[error(
        "the code of the game at {address:#010x} is not as expected ({found:02x?}): another program may have changed it"
    )]
    UnknownCode { address: u32, found: [u8; 5] },
    #[error(
        "the function of the game for its messages at {address:#010x} is not known ({found:02x?})"
    )]
    UnknownFunction { address: u32, found: [u8; 16] },
    /// The number of kinds of messages is another one, so their numbers are not known.
    #[error(
        "the game has {size} kinds of messages, which is not known: an update may have changed them"
    )]
    UnknownTable { size: u32 },
    #[error("another version of this program has modified this client: restart Guild Wars first")]
    OtherVersion,
    #[error("the code of the game was in use each time it should be changed")]
    Busy,
    #[error("the code of the game was changed only by half: restart the game")]
    HalfChanged,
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
    pub base_pointer: u32,
    pub agent_base: u32,
    pub max_agents: u32,
    // No command works without these
    pub environment: Address,
    pub main_start: Address,
    pub main_return: Address,
    // Some commands do not work without these
    pub packet_location: Address,
    pub packet_send: Address,
    pub use_skill: Address,
    pub use_hero_skill: Address,
    pub change_target: Address,
    pub move_to: Address,
    pub action: Address,
    pub action_base: Address,
    pub increase_attribute: Address,
    pub decrease_attribute: Address,
    pub enter_mission: Address,
    pub player_status: Address,
    // Only to read what NPCs offer
    pub dialogs: DialogAddresses,
    pub trade: TradeAddresses,
    // Only to stop the drawing
    pub drawing_start: Address,
    pub drawing_return: Address,
    /// Only to count whispers: the function that writes a line into the chat.
    pub chat_log: Address,
    /// Only to record fights: the variable that leads to the functions for the messages of the server.
    pub server: Address,
    /// Only to record the ground: the function that tells how high it is at a point.
    pub height: Address,
}

impl HookAddresses {
    pub fn new(reading: &ReadingAddresses, commands: &CommandAddresses) -> Self {
        Self {
            base_pointer: reading.base_pointer,
            agent_base: reading.agent_base,
            max_agents: reading.max_agents,
            environment: commands.environment.clone(),
            main_start: commands.main_start.clone(),
            main_return: commands.main_return.clone(),
            packet_location: commands.packet_location.clone(),
            packet_send: commands.packet_send.clone(),
            use_skill: commands.use_skill.clone(),
            use_hero_skill: commands.use_hero_skill.clone(),
            change_target: commands.change_target.clone(),
            move_to: commands.move_to.clone(),
            action: commands.action.clone(),
            action_base: commands.action_base.clone(),
            increase_attribute: commands.increase_attribute.clone(),
            decrease_attribute: commands.decrease_attribute.clone(),
            enter_mission: commands.enter_mission.clone(),
            player_status: commands.player_status.clone(),
            dialogs: DialogAddresses {
                ui_message: commands.ui_message.clone(),
                validate_async_decode_str: commands.validate_async_decode_str.clone(),
            },
            trade: TradeAddresses::new(commands),
            drawing_start: commands.rendering_mod.clone(),
            drawing_return: commands.rendering_mod_return.clone(),
            chat_log: commands.chat_log_start.clone(),
            server: commands.server.clone(),
            height: commands.height.clone(),
        }
    }

    /// Everything that was not found. Each error names it.
    pub fn missing(&self) -> Vec<MemoryError> {
        let functions = [
            &self.use_skill,
            &self.use_hero_skill,
            &self.change_target,
            &self.move_to,
            &self.action,
            &self.action_base,
            &self.increase_attribute,
            &self.decrease_attribute,
            &self.enter_mission,
            &self.player_status,
            &self.dialogs.ui_message,
            &self.dialogs.validate_async_decode_str,
            &self.drawing_start,
            &self.drawing_return,
            &self.chat_log,
            &self.server,
            &self.height,
        ];
        let all = self.for_all().into_iter().chain(self.for_packets());
        all.chain(functions)
            .chain(self.trade.all())
            .filter_map(|address| address.get().err())
            .collect()
    }

    /// Fails with the first address that this command needs and that was not found.
    pub fn check(&self, entry: &Entry) -> Result<(), MemoryError> {
        for address in self.for_all() {
            address.get()?;
        }
        match entry.handler {
            Handler::PacketSend | Handler::SendChat => {
                for address in self.for_packets() {
                    address.get()?;
                }
            }
            Handler::UseSkill => {
                self.use_skill.get()?;
            }
            Handler::UseHeroSkill => {
                self.use_hero_skill.get()?;
            }
            Handler::ChangeTarget => {
                self.change_target.get()?;
            }
            Handler::MoveTo => {
                self.move_to.get()?;
            }
            Handler::Action => {
                self.action.get()?;
                self.action_base.get()?;
            }
            Handler::IncreaseAttribute => {
                self.increase_attribute.get()?;
            }
            Handler::DecreaseAttribute => {
                self.decrease_attribute.get()?;
            }
            Handler::EnterMission => {
                self.enter_mission.get()?;
            }
            Handler::PlayerStatus => {
                self.player_status.get()?;
            }
            Handler::UiMessage => {
                self.dialogs.ui_message.get()?;
            }
            // It was found before there was this code
            Handler::Own(_) => {}
            Handler::Trade(handler) => {
                for address in self.trade.needed(handler) {
                    address.get()?;
                }
            }
        }
        Ok(())
    }

    fn for_all(&self) -> [&Address; 3] {
        [&self.main_start, &self.main_return, &self.environment]
    }

    fn for_packets(&self) -> [&Address; 2] {
        [&self.packet_send, &self.packet_location]
    }
}

/// The code in the game, ready to take commands. Several can be used for one client, also by several programs.
#[derive(Debug)]
pub struct Hook {
    addresses: HookAddresses,
    block: u32,
    handlers: Handlers,
}

impl Hook {
    /// Puts the code into the client, or uses the code that this program has put there before.
    ///
    /// The game runs on meanwhile, and is stopped only for the moment in which its main loop is changed. That comes last. If
    /// anything fails before, the game is as it was, except for some memory that nothing uses.
    // GWA2_Assembly.au3: ModifyMemory
    pub fn install(
        game: &dyn CodeMemory,
        module_base: u32,
        addresses: &HookAddresses,
    ) -> Result<Self, InjectError> {
        if is_modified_by_autoit(game, module_base)? {
            return Err(MemoryError::ModifiedByAutoIt.into());
        }
        match Self::find(game, addresses)? {
            Some(hook) => Ok(hook),
            None => Self::install_new(game, addresses),
        }
    }

    /// Looks for the code of this program in the client, and only reads. `None` if the main loop is as the game has it, and
    /// an error if it is neither.
    pub fn find(game: &dyn Memory, addresses: &HookAddresses) -> Result<Option<Self>, InjectError> {
        let main_start = addresses.main_start.get()?;
        let mut found = [0; ORIGINAL.len()];
        game.read(main_start, &mut found)?;
        if found == ORIGINAL {
            Ok(None)
        } else {
            Self::reuse(game, addresses, main_start, found).map(Some)
        }
    }

    fn install_new(game: &dyn CodeMemory, addresses: &HookAddresses) -> Result<Self, InjectError> {
        let main_start = addresses.main_start.get()?;
        let block = game.allocate_code(BLOCK_SIZE)?;
        let (mut bytes, handlers) = fixed_part(block, addresses)?;
        // The changing values and all slots begin with 0
        bytes.resize(BLOCK_SIZE as usize, 0);
        game.write(block, &bytes)?;
        check_written(game, block, &bytes)?;
        match redirect(game, main_start, &ORIGINAL, &jump(main_start, block + CODE)) {
            // Another program of ours was faster, such as the window while a script plays. Its code is as good
            Err(error @ InjectError::UnknownCode { .. }) => {
                return Self::find(game, addresses)?.ok_or(error);
            }
            result => result?,
        }
        Ok(Self {
            addresses: addresses.clone(),
            block,
            handlers,
        })
    }

    /// `found` is what the game has instead of the original code.
    fn reuse(
        game: &dyn Memory,
        addresses: &HookAddresses,
        main_start: u32,
        found: [u8; ORIGINAL.len()],
    ) -> Result<Self, InjectError> {
        let unknown = InjectError::UnknownCode {
            address: main_start,
            found,
        };
        let [JUMP, distance @ ..] = found else {
            return Err(unknown);
        };
        let block = main_start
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
        // Fails if the values of the queue make no sense
        first_free_slot(game, block)?;
        Ok(Self {
            addresses: addresses.clone(),
            block,
            handlers,
        })
    }

    /// Hands a command to the game. `Ok` means that it was handed over, not that it happened: on some maps the hook
    /// throws commands away, and the game can ignore them too.
    // GWA2_Assembly.au3: Enqueue
    pub fn send(&mut self, memory: &dyn Memory, entry: &Entry) -> Result<(), InjectError> {
        self.addresses.check(entry)?;
        let _turn = memory.take_turn()?;
        let next = next_slot(memory, self.block)?;
        let slot = slot(self.block, next);
        if memory.read_u32(slot)? != 0 {
            return Err(InjectError::QueueFull);
        }
        for (offset, bytes) in &entry.values {
            memory.write(slot + offset, bytes)?;
        }
        // From here on the game can take the command
        memory.write_u32(slot, entry.handler.address(&self.handlers))?;
        let after = (next + 1) % SLOTS;
        Ok(memory.write_u32(self.block + NEXT, after + 1)?)
    }

    /// How many commands the game has not taken yet. It takes one in each round of its main loop, so a number that stays says
    /// that the main loop does not come past the hook.
    pub fn waiting(&self, memory: &dyn Memory) -> Result<usize, MemoryError> {
        let mut waiting = 0;
        for number in 0..SLOTS {
            if memory.read_u32(slot(self.block, number))? != 0 {
                waiting += 1;
            }
        }
        Ok(waiting)
    }
}

/// Changes the first instructions of a function while the game stands still. They have to be as in `original`.
///
/// A thread that has already run the first of the instructions would go on in the middle of the jump, so nothing is changed
/// then. At the first instruction it may stand: it runs the jump instead.
fn redirect(
    game: &dyn CodeMemory,
    start: u32,
    original: &[u8],
    code: &[u8],
) -> Result<(), InjectError> {
    let inside = start + 1..start + original.len() as u32;
    for pause in 0..PAUSES {
        if pause > 0 {
            game.let_run();
        }
        // Until the end of this round
        let paused = game.pause()?;
        let threads = paused.instruction_pointers()?;
        if threads.iter().any(|thread| inside.contains(thread)) {
            continue;
        }
        // Another program could have been faster
        let mut found = vec![0; original.len()];
        game.read(start, &mut found)?;
        if found != original {
            let mut begin = [0; ORIGINAL.len()];
            for (byte, found) in begin.iter_mut().zip(&found) {
                *byte = *found;
            }
            return Err(InjectError::UnknownCode {
                address: start,
                found: begin,
            });
        }
        let Err(error) = write_code(game, start, code) else {
            return Ok(());
        };
        // Nothing has run what was written, so it can still be undone. What is there in the end is what counts
        let undone = write_code(game, start, original);
        return match undone.or_else(|_| check_written(game, start, original)) {
            Ok(()) => Err(error.into()),
            Err(MemoryError::ProcessClosed) => Err(MemoryError::ProcessClosed.into()),
            Err(_) => Err(InjectError::HalfChanged),
        };
    }
    Err(InjectError::Busy)
}

fn write_code(game: &dyn CodeMemory, address: u32, code: &[u8]) -> Result<(), MemoryError> {
    game.write(address, code)?;
    game.flush_code(address, code.len() as u32)?;
    check_written(game, address, code)
}

fn check_written(game: &dyn Memory, address: u32, expected: &[u8]) -> Result<(), MemoryError> {
    let mut written = vec![0; expected.len()];
    game.read(address, &mut written)?;
    if written == expected {
        Ok(())
    } else {
        let size = expected.len();
        Err(MemoryError::Write { address, size })
    }
}

/// The begin of the block up to the end of the code: everything that never changes.
fn fixed_part(block: u32, addresses: &HookAddresses) -> Result<(Vec<u8>, Handlers), MemoryError> {
    let places = Places::of(block);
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

/// Where the next command belongs.
///
/// The game goes on to the next slot only after it has run a command, so its counter alone does not tell: the slot there can
/// be empty because its command is running just now.
fn next_slot(memory: &dyn Memory, block: u32) -> Result<u32, MemoryError> {
    let counter = memory.read_u32(block + QUEUE_COUNTER)?;
    let noted = memory.read_u32(block + NEXT)?;
    let next = match noted.checked_sub(1) {
        Some(next) if next < SLOTS && counter < SLOTS => next,
        _ => return tidy(memory, block),
    };
    // A version of this program that does not write the number down has sent commands: then the game would never come to it.
    // One empty slot before it is right, its command is running
    let between = (next + SLOTS - counter) % SLOTS;
    if between < 2 {
        return Ok(next);
    }
    for number in 0..between {
        if memory.read_u32(slot(block, (counter + number) % SLOTS))? != 0 {
            return Ok(next);
        }
    }
    if memory.read_u32(block + QUEUE_COUNTER)? == counter {
        tidy(memory, block)
    } else {
        Ok(next)
    }
}

/// Finds the next slot after an older version of this program. That left gaps in the queue when several sent commands, so
/// behind the first gap there can be commands that never ran. They would run in the middle of the new ones, and the player
/// would go back to where they led, so they are thrown away.
fn tidy(memory: &dyn Memory, block: u32) -> Result<u32, MemoryError> {
    let next = first_free_slot(memory, block)?;
    let counter = memory.read_u32(block + QUEUE_COUNTER)?;
    for number in (1..SLOTS).map(|further| (next + further) % SLOTS) {
        if number == counter {
            break;
        }
        let slot = slot(block, number);
        if memory.read_u32(slot)? != 0 {
            memory.write_u32(slot, 0)?;
        }
    }
    Ok(next)
}

/// Where a restarted program goes on: at the counter of the game, or after the commands that still wait there.
///
/// The original always goes on at the counter and so overwrites what still waits.
// GWA2_Assembly.au3: InitializeCommandStructures
fn first_free_slot(memory: &dyn Memory, block: u32) -> Result<u32, MemoryError> {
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
