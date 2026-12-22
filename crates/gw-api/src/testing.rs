//! A made-up game in memory, for the tests of this crate.

use std::sync::Arc;

use gw_core::{AgentId, HeroId};
use gw_memory::Memory;
use gw_memory::fake::FakeMemory;
use gw_memory::scan::ReadingAddresses;

use crate::GameClient;
use crate::client::MemoryResult;

pub(crate) fn put<const N: usize>(bytes: &mut [u8], offset: usize, value: [u8; N]) {
    bytes[offset..offset + N].copy_from_slice(&value);
}

/// The player with ID 2 at the point (0, 0) of an explorable area, with 1 henchman and no heroes.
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
    pub const SKILL_TIMER: u32 = 0x1030;

    // What the pointer chains go through
    const CONTEXT: u32 = 0x2000;
    pub const GAME_CONTEXT: u32 = 0x3000;
    const CHARACTER: u32 = 0x4000;
    const WORLD: u32 = 0x5000;
    pub const PARTY_CONTEXT: u32 = 0x6000;
    pub const PARTY: u32 = 0x7000;
    const HEROES: u32 = 0x8000;
    const SKILLBARS: u32 = 0x9000;
    const AGENTS: u32 = 0xA000;
    const SKILLS: u32 = 0x10_0000;

    pub fn new() -> Self {
        let memory = Shared::default();
        for (address, size) in [
            (0x1000, 0x100),
            (Self::CONTEXT, 0x100),
            (Self::GAME_CONTEXT, 0x100),
            (Self::CHARACTER, 0x200),
            (Self::WORLD, 0x900),
            (Self::PARTY_CONTEXT, 0x100),
            (Self::PARTY, 0x100),
            (Self::AGENTS, 10 * 4),
        ] {
            memory.0.add(address, vec![0; size]);
        }
        let game = Self { memory };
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
        ] {
            game.set(address, value);
        }
        game.place(Self::PLAYER, Self::agent(Self::PLAYER, 0xDB, (0.0, 0.0)));
        game
    }

    /// Sees every later change. The tick count is always 0xFFFF_FF00.
    pub fn client(&self) -> GameClient<Shared> {
        let addresses = ReadingAddresses {
            base_pointer: 0x1000,
            ping: Self::PING,
            agent_base: Self::AGENT_BASE,
            max_agents: Self::MAX_AGENTS,
            my_id: Self::MY_ID,
            current_target: Self::TARGET,
            instance_info: Self::INSTANCE_INFO,
            region: 0,
            area_info: 0,
            skill_base: Self::SKILLS,
            skill_timer: Self::SKILL_TIMER,
            attribute_info: 0,
        };
        GameClient::new(self.memory.clone(), addresses, || 0xFFFF_FF00)
    }

    pub fn set(&self, address: u32, value: u32) {
        self.memory.write_u32(address, value).unwrap();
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
        self.memory.0.add(address, agent);
        self.set(Self::agent_slot(id), address);
    }

    pub fn set_heroes(&self, heroes: &[(AgentId, HeroId)]) {
        let mut list = vec![0; 0x18 * heroes.len()];
        for (entry, (agent, hero)) in list.as_chunks_mut::<0x18>().0.iter_mut().zip(heroes) {
            put(entry, 0, agent.0.to_le_bytes());
            put(entry, 8, hero.0.to_le_bytes());
        }
        self.memory.0.add(Self::HEROES, list);
        self.set(Self::PARTY + 0x24, Self::HEROES);
        self.set(Self::PARTY + 0x2C, heroes.len() as u32);
    }

    pub fn set_skillbars(&self, bars: &[u8]) {
        self.memory.0.add(Self::SKILLBARS, bars);
        self.set(Self::WORLD + 0x6F0, Self::SKILLBARS);
    }

    pub fn set_skills(&self, table: &[u8]) {
        self.memory.0.add(Self::SKILLS, table);
    }
}

/// Memory that the test changes while a client reads it.
#[derive(Clone, Default)]
pub(crate) struct Shared(Arc<FakeMemory>);

impl Memory for Shared {
    fn read_some(&self, address: u32, buffer: &mut [u8]) -> MemoryResult<usize> {
        self.0.read_some(address, buffer)
    }

    fn write(&self, address: u32, data: &[u8]) -> MemoryResult<()> {
        self.0.write(address, data)
    }
}
