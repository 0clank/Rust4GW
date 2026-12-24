//! A made-up game client that can be modified.

use std::ops::Range;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use gw_core::{AgentId, Command, HeroIndex};

use crate::fake::FakeMemory;
use crate::inject::{
    CodeMemory, DialogAddresses, Entry, Hook, HookAddresses, InjectError, Paused, TradeAddresses,
};
use crate::process::Regions;
use crate::{Memory, MemoryError};

pub const MODULE: u32 = 0x0040_0000;
pub const MAIN_START: u32 = 0x0045_6700;
pub const BLOCK: u32 = 0x0A00_0000;
/// By hand from the layout of the block.
pub const SAVED_INDEX: u32 = BLOCK + 0x1000;
pub const COUNTER: u32 = BLOCK + 0x1004;
pub const QUEUE: u32 = BLOCK + 0x1100;
pub const QUOTE_NUMBER: u32 = BLOCK + 0x1008;
pub const QUOTE_ITEM: u32 = BLOCK + 0x100C;
pub const QUOTE_PRICE: u32 = BLOCK + 0x1010;
pub const TRADER_START: u32 = 0x0046_0000;
pub const DRAWING_START: u32 = 0x0047_0000;
/// The function that writes a line into the chat.
pub const CHAT_LOG: u32 = 0x0048_0000;
/// The variable that leads to the functions for messages of the server.
pub const SERVER: u32 = 0x00B1_0000;
/// The function that tells how high the ground is.
pub const HEIGHTS: u32 = 0x004A_0000;
pub const STOP_DRAWING: u32 = BLOCK + 0x1014;

/// Where each agent is, by its number. All of them are there.
pub const AGENTS: u32 = 0x00B2_0000;
pub const AGENT_COUNT: u32 = 0x400;

pub struct Addresses {
    pub base_pointer: u32,
    pub agent_base: u32,
    pub max_agents: u32,
    pub environment: u32,
    pub packet_location: u32,
    pub packet_send: u32,
    pub use_skill: u32,
    pub use_hero_skill: u32,
    pub change_target: u32,
    pub move_to: u32,
    pub action: u32,
    pub action_base: u32,
    pub increase_attribute: u32,
    pub decrease_attribute: u32,
    pub enter_mission: u32,
    pub player_status: u32,
    pub main_return: u32,
    pub ui_message: u32,
    pub decode: u32,
    pub transaction: u32,
    pub request_quote: u32,
    pub salvage: u32,
    pub salvage_global: u32,
    pub trader_return: u32,
}

pub const ADDRESSES: Addresses = Addresses {
    base_pointer: 0x00B0_0000,
    agent_base: 0x00B0_0030,
    max_agents: 0x00B0_0038,
    environment: 0x00B0_0010,
    packet_location: 0x00B0_0020,
    packet_send: 0x0050_1000,
    use_skill: 0x0050_2000,
    use_hero_skill: 0x0050_D000,
    change_target: 0x0050_3000,
    move_to: 0x0050_4000,
    action: 0x0050_5000,
    action_base: 0x00B0_0028,
    increase_attribute: 0x0050_6000,
    decrease_attribute: 0x0050_7000,
    enter_mission: 0x0050_E000,
    player_status: 0x0050_F000,
    main_return: MAIN_START + 5,
    ui_message: 0x0050_B000,
    decode: 0x0050_C000,
    transaction: 0x0050_8000,
    request_quote: 0x0050_9000,
    salvage: 0x0050_A000,
    salvage_global: 0x00B0_0018,
    trader_return: TRADER_START + 5,
};

/// [`ADDRESSES`], all found.
pub fn addresses() -> HookAddresses {
    HookAddresses {
        base_pointer: ADDRESSES.base_pointer,
        agent_base: ADDRESSES.agent_base,
        max_agents: ADDRESSES.max_agents,
        environment: Ok(ADDRESSES.environment).into(),
        packet_location: Ok(ADDRESSES.packet_location).into(),
        packet_send: Ok(ADDRESSES.packet_send).into(),
        use_skill: Ok(ADDRESSES.use_skill).into(),
        use_hero_skill: Ok(ADDRESSES.use_hero_skill).into(),
        change_target: Ok(ADDRESSES.change_target).into(),
        move_to: Ok(ADDRESSES.move_to).into(),
        action: Ok(ADDRESSES.action).into(),
        action_base: Ok(ADDRESSES.action_base).into(),
        increase_attribute: Ok(ADDRESSES.increase_attribute).into(),
        decrease_attribute: Ok(ADDRESSES.decrease_attribute).into(),
        enter_mission: Ok(ADDRESSES.enter_mission).into(),
        player_status: Ok(ADDRESSES.player_status).into(),
        main_start: Ok(MAIN_START).into(),
        main_return: Ok(ADDRESSES.main_return).into(),
        dialogs: DialogAddresses {
            ui_message: Ok(ADDRESSES.ui_message).into(),
            validate_async_decode_str: Ok(ADDRESSES.decode).into(),
        },
        trade: TradeAddresses {
            transaction: Ok(ADDRESSES.transaction).into(),
            request_quote: Ok(ADDRESSES.request_quote).into(),
            salvage: Ok(ADDRESSES.salvage).into(),
            salvage_global: Ok(ADDRESSES.salvage_global).into(),
            trader_start: Ok(TRADER_START).into(),
            trader_return: Ok(ADDRESSES.trader_return).into(),
        },
        drawing_start: Ok(DRAWING_START).into(),
        drawing_return: Ok(DRAWING_START + 0xA).into(),
        chat_log: Ok(CHAT_LOG).into(),
        server: Ok(SERVER).into(),
        height: Ok(HEIGHTS).into(),
    }
}

/// `mov ebp,esp` and `fld dword[ebp+8]`
pub const UNCHANGED: [u8; 5] = [0x8B, 0xEC, 0xD9, 0x45, 0x08];

/// `mov ebx,dword[ebp+C]` and `mov esi,eax`, from the comments in AssemblerCreateTrader
pub const TRADER_UNCHANGED: [u8; 5] = [0x8B, 0x5D, 0x0C, 0x8B, 0xF0];

/// `add esp,4` and `cmp dword[00B00020],0`, then a `ret` for the test
pub const DRAWING_UNCHANGED: [u8; 11] = [0x83, 0xC4, 0x04, 0x83, 0x3D, 0x20, 0, 0xB0, 0, 0, 0xC3];

pub const PLAYER: AgentId = AgentId(0x51);

#[derive(Default)]
pub struct FakeGame {
    pub memory: FakeMemory,
    regions: Mutex<Vec<Range<u32>>>,
    /// Address and size of each write.
    pub writes: Mutex<Vec<(u32, usize)>>,
    /// Where the threads stand in each pause, the first one first. After them nowhere near the hook.
    pub threads: Mutex<Vec<Vec<u32>>>,
    pub pauses: AtomicUsize,
    /// How many pauses have not ended.
    pub stopped: AtomicUsize,
    pub allocated: Mutex<Vec<u32>>,
    /// The write with this number, from 0, fails, and all after it.
    pub fail_from: Option<usize>,
    /// Writes to these addresses are reported as done, but are not.
    pub lose: Option<Range<u32>>,
    pub no_room: bool,
    /// The first write to the main loop puts only its first bytes there.
    pub half: Mutex<Option<usize>>,
    /// Happens right before the next pause.
    pub before_pause: Mutex<Option<BeforePause>>,
}

type BeforePause = Box<dyn FnOnce(&FakeGame) + Send>;

impl FakeGame {
    pub fn new() -> Self {
        let game = Self::default();
        game.add(MAIN_START - 1, &{
            let mut code = vec![0x55];
            code.extend(UNCHANGED);
            code.extend([0x90; 10]);
            code
        });
        game.add(ADDRESSES.base_pointer, &[0; 0x40]);
        game.add(AGENTS, &[1; 4 * AGENT_COUNT as usize]);
        game.set(ADDRESSES.agent_base, AGENTS);
        game.set(ADDRESSES.max_agents, AGENT_COUNT);
        game.add(TRADER_START, &TRADER_UNCHANGED);
        game.add(DRAWING_START, &DRAWING_UNCHANGED);
        game
    }

    pub fn add(&self, address: u32, bytes: &[u8]) {
        self.memory.add(address, bytes);
        let mut regions = self.regions.lock().unwrap();
        regions.push(address..address + bytes.len() as u32);
        regions.sort_by_key(|region| region.start);
    }

    pub fn install(&self) -> Result<Hook, InjectError> {
        Hook::install(self, MODULE, &addresses())
    }

    pub fn main_start(&self) -> [u8; 5] {
        let mut bytes = [0; 5];
        self.memory.read(MAIN_START, &mut bytes).unwrap();
        bytes
    }

    pub fn number(&self, address: u32) -> u32 {
        self.memory.read_u32(address).unwrap()
    }

    pub fn set(&self, address: u32, value: u32) {
        self.memory.write_u32(address, value).unwrap();
    }

    pub fn bytes(&self, address: u32, size: usize) -> Vec<u8> {
        let mut bytes = vec![0; size];
        self.memory.read(address, &mut bytes).unwrap();
        bytes
    }
}

impl Memory for FakeGame {
    fn read_some(&self, address: u32, buffer: &mut [u8]) -> Result<usize, MemoryError> {
        self.memory.read_some(address, buffer)
    }

    fn write(&self, address: u32, data: &[u8]) -> Result<(), MemoryError> {
        if [MAIN_START, TRADER_START, DRAWING_START, CHAT_LOG].contains(&address) {
            assert_eq!(self.stopped.load(Ordering::SeqCst), 1, "the game runs");
        }
        let mut writes = self.writes.lock().unwrap();
        if self.fail_from.is_some_and(|first| writes.len() >= first) {
            let size = data.len();
            return Err(MemoryError::Write { address, size });
        }
        writes.push((address, data.len()));
        if self
            .lose
            .as_ref()
            .is_some_and(|lost| lost.contains(&address))
        {
            return Ok(());
        }
        if address == MAIN_START
            && let Some(size) = self.half.lock().unwrap().take()
        {
            self.memory.write(address, &data[..size])?;
            let size = data.len();
            return Err(MemoryError::Write { address, size });
        }
        self.memory.write(address, data)
    }
}

impl Regions for FakeGame {
    fn regions(&self) -> Result<Vec<Range<u32>>, MemoryError> {
        Ok(self.regions.lock().unwrap().clone())
    }
}

impl CodeMemory for FakeGame {
    fn allocate_code(&self, size: u32) -> Result<u32, MemoryError> {
        if self.no_room {
            return Err(MemoryError::Other("no room".to_owned()));
        }
        let mut allocated = self.allocated.lock().unwrap();
        let address = BLOCK + allocated.len() as u32 * 0x0010_0000;
        allocated.push(address);
        // Not empty, so that nothing relies on it
        self.add(address, &vec![0xCC; size as usize]);
        Ok(address)
    }

    fn pause(&self) -> Result<Box<dyn Paused + '_>, MemoryError> {
        let before = self.before_pause.lock().unwrap().take();
        if let Some(before) = before {
            before(self);
        }
        self.pauses.fetch_add(1, Ordering::SeqCst);
        self.stopped.fetch_add(1, Ordering::SeqCst);
        let mut threads = self.threads.lock().unwrap();
        let threads = if threads.is_empty() {
            vec![0x7700_0000, MODULE]
        } else {
            threads.remove(0)
        };
        Ok(Box::new(Pause(self, threads)))
    }

    fn let_run(&self) {
        assert_eq!(
            self.stopped.load(Ordering::SeqCst),
            0,
            "the game is stopped"
        );
    }

    fn flush_code(&self, _: u32, _: u32) -> Result<(), MemoryError> {
        Ok(())
    }
}

struct Pause<'a>(&'a FakeGame, Vec<u32>);

impl Paused for Pause<'_> {
    fn instruction_pointers(&self) -> Result<Vec<u32>, MemoryError> {
        Ok(self.1.clone())
    }
}

impl Drop for Pause<'_> {
    fn drop(&mut self) {
        self.0.stopped.fetch_sub(1, Ordering::SeqCst);
    }
}

/// A command from a player with agent 0x51, whose hero 2 is agent 0x62.
pub fn entry(command: &Command) -> Entry {
    let hero = |hero: HeroIndex| {
        assert_eq!(hero.number(), 2);
        Ok(AgentId(0x62))
    };
    Entry::new(command, || Ok(PLAYER), hero).unwrap()
}
