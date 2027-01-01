//! A made-up game in memory, for the tests of this crate.

use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use gw_core::{AgentId, HeroId};
use gw_memory::fake::FakeMemory;
use gw_memory::inject::{CodeMemory, DialogAddresses, HookAddresses, Paused, TradeAddresses};
use gw_memory::process::Regions;
use gw_memory::scan::ReadingAddresses;
use gw_memory::{Memory, MemoryError};

use crate::GameClient;
use crate::client::MemoryResult;

pub(crate) fn put<const N: usize>(bytes: &mut [u8], offset: usize, value: [u8; N]) {
    bytes[offset..offset + N].copy_from_slice(&value);
}

/// The player with ID 2 at the point (0, 0) of an explorable area, with 1 henchman, a Ritualist of level 3, and no heroes.
pub(crate) struct FakeGame {
    memory: Shared,
}

impl FakeGame {
    pub const PLAYER: AgentId = AgentId(2);

    // Values of `ReadingAddresses`
    pub const PING: u32 = 0x1004;
    pub const AGENT_BASE: u32 = 0x1008;
    pub const MAX_AGENTS: u32 = 0x1010;
    pub const MY_ID: u32 = 0x1014;
    pub const TARGET: u32 = 0x1018;
    pub const INSTANCE_INFO: u32 = 0x1020;
    pub const REGION: u32 = 0x102C;
    pub const SKILL_TIMER: u32 = 0x1030;

    // Values of `HookAddresses`
    const MODULE: u32 = 0x0040_0000;
    pub const MAIN_START: u32 = 0x0045_6700;
    /// The function that brings messages to the interface.
    pub const UI_MESSAGE: u32 = 0x0050_B000;
    pub const TRADER_START: u32 = 0x0046_0000;
    pub const DRAWING_START: u32 = 0x0047_0000;
    /// The function that writes a line into the chat.
    pub const CHAT_LOG: u32 = 0x0048_0000;
    /// The variable that leads to the functions for the messages of the server.
    pub const SERVER: u32 = 0x00B1_0000;
    /// The function that tells how high the ground is.
    pub const HEIGHT: u32 = 0x004A_0000;
    /// The table of these functions.
    const MESSAGES: u32 = 0x00B2_0000;
    /// The clock of Windows that each process can read.
    pub const CLOCK: u32 = 0x7FFE_0008;
    /// The last answer of a trader in the block: its number, item and price.
    pub const QUOTE: u32 = FakeMemory::CODE + 0x1008;
    /// Of the code that was put into the game.
    pub const VERSION: u32 = FakeMemory::CODE + 8;
    /// Begin of the queue in the code that is put into the game, 0x1100 behind the begin of the block.
    const QUEUE: u32 = FakeMemory::CODE + 0x1100;

    // What the pointer chains go through
    const CONTEXT: u32 = 0x2000;
    pub const GAME_CONTEXT: u32 = 0x3000;
    pub const CHARACTER: u32 = 0x4000;
    pub const WORLD: u32 = 0x5000;
    pub const PARTY_CONTEXT: u32 = 0x6000;
    pub const PARTY: u32 = 0x7000;
    const HEROES: u32 = 0x8000;
    const HENCHMEN: u32 = 0x8800;
    const SKILLBARS: u32 = 0x9000;
    pub const AGENTS: u32 = 0xA000;
    const SKILLS: u32 = 0x10_0000;
    /// The table of maps. Nothing is there yet.
    pub const MAPS: u32 = 0x20_0000;

    pub fn new() -> Self {
        let memory = Shared::default();
        for (address, size) in [
            (0x1000, 0x100),
            (Self::CONTEXT, 0x100),
            (Self::GAME_CONTEXT, 0x100),
            (Self::CHARACTER, 0x300),
            (Self::WORLD, 0x900),
            (Self::PARTY_CONTEXT, 0x100),
            (Self::PARTY, 0x100),
            (Self::HENCHMEN, 0x34),
            (Self::AGENTS, 10 * 4),
        ] {
            memory.memory.add(address, vec![0; size]);
        }
        // GWA2_Assembly.au3: AssemblerCreateMain. `mov ebp,esp` and `fld dword[ebp+8]`
        let main_loop = [0x8B, 0xEC, 0xD9, 0x45, 0x08];
        memory.memory.add(Self::MAIN_START, main_loop);
        // GWA2_Assembly.au3: AssemblerCreateTrader. `mov ebx,dword[ebp+C]` and `mov esi,eax`
        let trader = [0x8B, 0x5D, 0x0C, 0x8B, 0xF0];
        memory.memory.add(Self::TRADER_START, trader);
        // GWA2_Assembly.au3: AssemblerCreateRenderingMod. `add esp,4` and the begin of a `cmp`
        let drawing = [0x83, 0xC4, 0x04, 0x83, 0x3D];
        memory.memory.add(Self::DRAWING_START, drawing);
        // A usual begin of a function: `push ebp`, `mov ebp,esp`, `sub esp,0x10`
        let mut chat_log = [0x90; 0x40];
        put(&mut chat_log, 0, [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x10]);
        memory.memory.add(Self::CHAT_LOG, chat_log);
        // `push ebp`, `mov ebp,esp`: one function for all messages
        let mut function = [0x90; 0x20];
        put(&mut function, 0, [0x55, 0x8B, 0xEC]);
        memory.memory.add(0x0049_0000, function);
        memory.memory.add(Self::SERVER, [0; 0x40]);
        memory.memory.add(Self::MESSAGES, [0; 0x1E8 * 12]);
        memory.memory.add(Self::CLOCK, [0; 4]);
        let game = Self { memory };
        for (address, value) in [
            // Py4GW_Reforged_Native, stoc.cpp: GameServer. All in one place here
            (Self::SERVER, Self::SERVER),
            (Self::SERVER + 0x8, Self::SERVER),
            (Self::SERVER + 0x2C, Self::MESSAGES),
            (Self::SERVER + 0x34, 0x1E8),
        ] {
            game.set(address, value);
        }
        for header in [0x9F, 0xA0, 0xA2, 0xA3] {
            game.set(Self::MESSAGES + header * 12 + 8, 0x0049_0000);
        }
        for (address, value) in [
            (0x1000, Self::CONTEXT),
            (Self::CONTEXT + 0x18, Self::GAME_CONTEXT),
            (Self::GAME_CONTEXT + 0x44, Self::CHARACTER),
            (Self::GAME_CONTEXT + 0x2C, Self::WORLD),
            (Self::GAME_CONTEXT + 0x4C, Self::PARTY_CONTEXT),
            (Self::PARTY_CONTEXT + 0x54, Self::PARTY),
            (Self::AGENT_BASE, Self::AGENTS),
            (Self::MAX_AGENTS, 10),
            (Self::MY_ID, Self::PLAYER.0),
            (Self::INSTANCE_INFO + 4, 1),
            (Self::CHARACTER + 0x198, 200),
            (Self::WORLD + 0x84C, 12),
            (Self::WORLD + 0x850, 130),
            (Self::WORLD + 0x748, 1000),
            (Self::WORLD + 0x7B8, 20000),
            (Self::WORLD + 0x758, 3000),
            (Self::WORLD + 0x7BC, 40000),
            (Self::PARTY + 0xC, 1),
            (Self::PARTY + 0x1C, 1),
            (Self::PARTY + 0x14, Self::HENCHMEN),
            (Self::HENCHMEN, 7),
            (Self::HENCHMEN + 0x2C, 8),
            (Self::HENCHMEN + 0x30, 3),
        ] {
            game.set(address, value);
        }
        game.place(Self::PLAYER, Self::agent(Self::PLAYER, 0xDB, (0.0, 0.0)));
        game
    }

    /// What the code in the game does when a message about a fight comes.
    pub fn get_fight_message(&self, number: u32, slot: &[u32]) {
        let block = FakeMemory::CODE;
        for (index, value) in slot.iter().enumerate() {
            self.set(block + 0x1000 + number * 64 + 4 * index as u32, *value);
        }
        self.set(block + 0x800, number + 1);
    }

    /// Sees every later change. The tick count is always 0xFFFF_FF00.
    pub fn client(&self) -> GameClient<Shared> {
        self.client_with(|_| {})
    }

    /// `change` can make some of what commands need missing.
    pub fn client_with(&self, change: impl FnOnce(&mut HookAddresses)) -> GameClient<Shared> {
        let addresses = ReadingAddresses {
            base_pointer: 0x1000,
            ping: Self::PING,
            agent_base: Self::AGENT_BASE,
            max_agents: Self::MAX_AGENTS,
            my_id: Self::MY_ID,
            current_target: Self::TARGET,
            instance_info: Self::INSTANCE_INFO,
            region: Self::REGION,
            area_info: Self::MAPS,
            skill_base: Self::SKILLS,
            skill_timer: Self::SKILL_TIMER,
            attribute_info: 0,
        };
        // The code that is put into the game never runs here, so the functions need not be there
        let mut for_commands = HookAddresses {
            base_pointer: addresses.base_pointer,
            agent_base: addresses.agent_base,
            max_agents: addresses.max_agents,
            environment: Ok(0x00B0_0010).into(),
            main_start: Ok(Self::MAIN_START).into(),
            main_return: Ok(Self::MAIN_START + 5).into(),
            packet_location: Ok(0x00B0_0020).into(),
            packet_send: Ok(0x0050_1000).into(),
            use_skill: Ok(0x0050_2000).into(),
            use_hero_skill: Ok(0x0050_D000).into(),
            change_target: Ok(0x0050_3000).into(),
            move_to: Ok(0x0050_4000).into(),
            action: Ok(0x0050_5000).into(),
            action_base: Ok(0x00B0_0028).into(),
            increase_attribute: Ok(0x0050_6000).into(),
            decrease_attribute: Ok(0x0050_7000).into(),
            enter_mission: Ok(0x0050_E000).into(),
            player_status: Ok(0x0050_F000).into(),
            dialogs: DialogAddresses {
                ui_message: Ok(Self::UI_MESSAGE).into(),
                validate_async_decode_str: Ok(0x0050_C000).into(),
            },
            trade: TradeAddresses {
                transaction: Ok(0x0050_8000).into(),
                request_quote: Ok(0x0050_9000).into(),
                salvage: Ok(0x0050_A000).into(),
                salvage_global: Ok(0x00B0_0018).into(),
                trader_start: Ok(Self::TRADER_START).into(),
                trader_return: Ok(Self::TRADER_START + 5).into(),
            },
            drawing_start: Ok(Self::DRAWING_START).into(),
            drawing_return: Ok(Self::DRAWING_START + 0xA).into(),
            chat_log: Ok(Self::CHAT_LOG).into(),
            server: Ok(Self::SERVER).into(),
            height: Ok(Self::HEIGHT).into(),
        };
        change(&mut for_commands);
        let memory = self.memory.clone();
        GameClient::new(memory, Self::MODULE, addresses, for_commands, || {
            0xFFFF_FF00
        })
    }

    /// Changes the game itself. Not counted in [`FakeGame::writes`].
    pub fn set(&self, address: u32, value: u32) {
        self.memory.memory.write_u32(address, value).unwrap();
    }

    pub fn add(&self, address: u32, bytes: &[u8]) {
        self.memory.memory.add(address, bytes);
    }

    /// How often clients have written to the game.
    pub fn writes(&self) -> usize {
        self.memory.writes.load(Ordering::SeqCst)
    }

    /// How often memory for code was taken in the game.
    pub fn installed(&self) -> usize {
        self.memory.allocated.load(Ordering::SeqCst)
    }

    /// Whether the game has no memory left for code.
    pub fn no_room(&self, no_room: bool) {
        self.memory.no_room.store(no_room, Ordering::SeqCst);
    }

    /// The first 16 numbers of a slot of the queue: the handler, then the values.
    pub fn slot(&self, number: u32) -> [u32; 16] {
        let slot = Self::QUEUE + 256 * number;
        std::array::from_fn(|index| {
            let address = slot + 4 * index as u32;
            self.memory.read_u32(address).unwrap()
        })
    }

    /// Empties a slot, as the hook does when it takes the command.
    pub fn take_command(&self, number: u32) {
        self.set(Self::QUEUE + 256 * number, 0);
    }

    /// Where the pointer to an agent is.
    pub fn agent_slot(id: AgentId) -> u32 {
        Self::AGENTS + 4 * id.0
    }

    /// The structure of an agent with full health, and nothing else but this.
    pub fn agent(id: AgentId, kind: u32, (x, y): (f32, f32)) -> Vec<u8> {
        let mut agent = vec![0; 448];
        put(&mut agent, 44, id.0.to_le_bytes());
        put(&mut agent, 116, x.to_le_bytes());
        put(&mut agent, 120, y.to_le_bytes());
        put(&mut agent, 156, kind.to_le_bytes());
        put(&mut agent, 308, 1f32.to_le_bytes());
        agent
    }

    /// Puts a structure where the agent with this ID is looked for.
    pub fn place(&self, id: AgentId, agent: Vec<u8>) {
        let address = 0x2_0000 + 0x1000 * id.0;
        self.memory.memory.add(address, agent);
        self.set(Self::agent_slot(id), address);
    }

    pub fn set_heroes(&self, heroes: &[(AgentId, HeroId)]) {
        let mut list = vec![0; 0x18 * heroes.len()];
        for (entry, (agent, hero)) in list.as_chunks_mut::<0x18>().0.iter_mut().zip(heroes) {
            put(entry, 0, agent.0.to_le_bytes());
            put(entry, 8, hero.0.to_le_bytes());
        }
        self.memory.memory.add(Self::HEROES, list);
        self.set(Self::PARTY + 0x24, Self::HEROES);
        self.set(Self::PARTY + 0x2C, heroes.len() as u32);
    }

    pub fn set_skillbars(&self, bars: &[u8]) {
        self.memory.memory.add(Self::SKILLBARS, bars);
        self.set(Self::WORLD + 0x6F0, Self::SKILLBARS);
    }

    pub fn set_skills(&self, table: &[u8]) {
        self.memory.memory.add(Self::SKILLS, table);
    }
}

/// Memory that the test changes while a client reads it.
#[derive(Clone, Default)]
pub(crate) struct Shared {
    memory: Arc<FakeMemory>,
    writes: Arc<AtomicUsize>,
    allocated: Arc<AtomicUsize>,
    no_room: Arc<AtomicBool>,
}

impl Memory for Shared {
    fn read_some(&self, address: u32, buffer: &mut [u8]) -> MemoryResult<usize> {
        self.memory.read_some(address, buffer)
    }

    fn write(&self, address: u32, data: &[u8]) -> MemoryResult<()> {
        self.writes.fetch_add(1, Ordering::SeqCst);
        self.memory.write(address, data)
    }
}

impl Regions for Shared {
    fn regions(&self) -> MemoryResult<Vec<Range<u32>>> {
        self.memory.regions()
    }
}

impl CodeMemory for Shared {
    fn allocate_code(&self, size: u32) -> MemoryResult<u32> {
        if self.no_room.load(Ordering::SeqCst) {
            return Err(MemoryError::Other("no room".to_owned()));
        }
        self.allocated.fetch_add(1, Ordering::SeqCst);
        self.memory.allocate_code(size)
    }

    fn pause(&self) -> MemoryResult<Box<dyn Paused + '_>> {
        self.memory.pause()
    }

    fn let_run(&self) {
        self.memory.let_run();
    }

    fn flush_code(&self, address: u32, size: u32) -> MemoryResult<()> {
        self.memory.flush_code(address, size)
    }
}
