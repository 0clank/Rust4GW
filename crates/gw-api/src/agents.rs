//! Reads the agents.

use gw_core::{Agent, AgentId, AgentKind, Error, Instance, Profession, Result};
use gw_memory::{Memory, MemoryError};

use crate::GameClient;
use crate::client::{MemoryResult, unreadable};
use crate::structures::{Raw, agent};

/// More than any map has: a longer array means that what was read is not the length.
const MAX_AGENTS: u32 = 0x10000;

impl<M: Memory> GameClient<M> {
    /// The player, or `None` while a map loads. Not all values change at the same time, so each of them counts.
    // GWA2.au3: WaitMapLoading, GetMyID
    pub(crate) fn loaded_player(&self) -> Result<Option<AgentId>> {
        if self.read_instance()? == Instance::Loading {
            return Ok(None);
        }
        let id = self.memory.read_u32(self.addresses.my_id);
        let id = id.map_err(unreadable("the player"))?;
        let agents = self.agent_count().map_err(unreadable("the agents"))?;
        Ok((id != 0 && agents != 0).then_some(AgentId(id)))
    }

    pub(crate) fn read_player_id(&self) -> Result<AgentId> {
        self.loaded_player()?.ok_or(Error::NotLoaded)
    }

    /// For values that belong to the map: while it loads, those of the old map can still be there.
    pub(crate) fn check_loaded(&self) -> Result<()> {
        self.read_player_id().map(|_| ())
    }

    // GWA2.au3: GetMaxAgents
    fn agent_count(&self) -> MemoryResult<u32> {
        let count = self.memory.read_u32(self.addresses.max_agents)?;
        if count > MAX_AGENTS {
            // Passes like any other failed read
            return Err(MemoryError::Read {
                address: self.addresses.agent_base,
                size: count as usize * 4,
            });
        }
        Ok(count)
    }

    /// Where the agent is, or `None` if there is none with this ID.
    // GWA2.au3: GetAgentPtr, GetAgentExists. The original also looks behind the end of the array
    pub(crate) fn agent_pointer(&self, id: AgentId) -> MemoryResult<Option<u32>> {
        if id.0 >= self.agent_count()? {
            return Ok(None);
        }
        let array = self.memory.read_u32(self.addresses.agent_base)?;
        if array == 0 {
            return Ok(None);
        }
        let pointer = self.memory.read_u32(array.wrapping_add(4 * id.0))?;
        Ok((pointer != 0).then_some(pointer))
    }

    /// `None` if another agent is there by now.
    fn agent_at(&self, pointer: u32, id: AgentId) -> MemoryResult<Option<Agent>> {
        let mut raw = Raw([0; agent::SIZE_LIVING]);
        let size = self.memory.read_some(pointer, &mut raw.0)?;
        let agent = raw.agent(size).ok_or(MemoryError::Read {
            address: pointer,
            size: raw.0.len(),
        })?;
        Ok(Some(agent).filter(|agent| agent.id == id).map(|mut agent| {
            // Without it, the agent is still worth having
            if agent.primary.is_none() && agent.kind == AgentKind::Living {
                agent.primary = self.profession_of_kind(agent.model.0).ok().flatten();
            }
            agent
        }))
    }

    /// The game leaves the profession empty for foes. The list of all kinds of them on this map has it.
    // Utils-Agents.au3: GetAgentProfession
    fn profession_of_kind(&self, model: u32) -> MemoryResult<Option<Profession>> {
        const SIZE: u32 = 0x30;
        const PROFESSION: u32 = 0x14;
        let index = model & 0xFFFF;
        if index == 0 || index >= self.read_chain(&[0, 0x18, 0x2C, 0x804])? {
            return Ok(None);
        }
        let place = SIZE * index + PROFESSION;
        let profession = self.read_chain(&[0, 0x18, 0x2C, 0x7FC, place])?;
        Ok(Profession::from_id(profession))
    }

    /// Where the name of an NPC or a foe is, in the code of the game. `None` for players, and if there is none.
    // Py4GW_Reforged_Native: src/GW/agent/agent_methods.cpp GetAgentEncName, include/GW/context/world.h agent_infos,
    // include/GW/context/agent.h AgentInfo, include/GW/context/npc.h NPC. The original has no names of agents
    pub(crate) fn name_of_agent(&self, id: AgentId) -> MemoryResult<Option<u32>> {
        const INFO_SIZE: u32 = 0x38;
        const INFO_NAME: u32 = 0x34;
        const KIND_SIZE: u32 = 0x30;
        const KIND_NAME: u32 = 0x20;
        let Some(pointer) = self.agent_pointer(id)? else {
            return Ok(None);
        };
        let Some(agent) = self.agent_at(pointer, id)? else {
            return Ok(None);
        };
        if agent.kind != AgentKind::Living || agent.login_number != 0 {
            return Ok(None);
        }
        // Its own name comes before that of its kind
        if id.0 < self.read_chain(&[0, 0x18, 0x2C, 0x7D4])? {
            let place = INFO_SIZE * id.0 + INFO_NAME;
            let own = self.read_chain(&[0, 0x18, 0x2C, 0x7CC, place])?;
            if own != 0 {
                return Ok(Some(own));
            }
        }
        let kind = agent.model.0 & 0xFFFF;
        if kind == 0 || kind >= self.read_chain(&[0, 0x18, 0x2C, 0x804])? {
            return Ok(None);
        }
        let place = KIND_SIZE * kind + KIND_NAME;
        let name = self.read_chain(&[0, 0x18, 0x2C, 0x7FC, place])?;
        Ok((name != 0).then_some(name))
    }

    // GWA2.au3: GetAgentByID
    pub(crate) fn read_agent(&self, id: AgentId) -> Result<Option<Agent>> {
        if self.loaded_player()?.is_none() {
            return Ok(None);
        }
        let read = || match self.agent_pointer(id)? {
            Some(pointer) => self.agent_at(pointer, id),
            None => Ok(None),
        };
        read().map_err(unreadable(format!("agent {id}")))
    }

    // GWA2.au3: GetAgentArray. It filters by type, here the caller does
    pub(crate) fn read_agents(&self) -> Result<Vec<Agent>> {
        let mut agents = Vec::new();
        let mut skipped = None;
        for (_, agent) in self.each_agent()? {
            match agent {
                Ok(agent) => agents.extend(agent),
                Err(error) => skipped = Some(error),
            }
        }
        match skipped {
            // One bad agent is left out. If all are, it must not look as if nobody was there
            Some(error) if agents.is_empty() => Err(error),
            _ => Ok(agents),
        }
    }

    /// What became of each entry in the list of agents, to see why one is not in [`gw_core::Game::agents`]. An agent is `None`
    /// if another one was there by the time it was read. Empty while a map loads.
    pub fn each_agent(&self) -> Result<Vec<(AgentId, Result<Option<Agent>>)>> {
        if self.loaded_player()?.is_none() {
            return Ok(Vec::new());
        }
        let pointers = self.agent_pointers();
        let mut agents = Vec::new();
        for (id, pointer) in pointers.map_err(unreadable("the list of agents"))? {
            let agent = self.agent_at(pointer, id);
            match agent.map_err(unreadable(format!("agent {id}"))) {
                Err(Error::GameClosed) => return Err(Error::GameClosed),
                agent => agents.push((id, agent)),
            }
        }
        Ok(agents)
    }

    /// Without the empty entries.
    fn agent_pointers(&self) -> MemoryResult<Vec<(AgentId, u32)>> {
        let array = self.memory.read_u32(self.addresses.agent_base)?;
        if array == 0 {
            return Ok(Vec::new());
        }
        let mut bytes = vec![0; self.agent_count()? as usize * 4];
        self.memory.read(array, &mut bytes)?;
        let (pointers, _) = bytes.as_chunks::<4>();
        Ok((0..)
            .map(AgentId)
            .zip(pointers.iter().map(|bytes| u32::from_le_bytes(*bytes)))
            .filter(|(_, pointer)| *pointer != 0)
            .collect())
    }

    // GWA2.au3: GetCurrentTargetID
    pub(crate) fn read_target(&self) -> Result<Option<AgentId>> {
        self.check_loaded()?;
        let target = self.memory.read_u32(self.addresses.current_target);
        let target = target.map_err(unreadable("the target"))?;
        Ok((target != 0).then_some(AgentId(target)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakeGame, put};
    use gw_core::{
        AgentKind, Allegiance, Game, ItemId, ModelId, Position, Profession, SkillId, Strike,
    };

    const FOE: AgentId = AgentId(5);

    fn ids(agents: &[Agent]) -> Vec<u32> {
        agents.iter().map(|agent| agent.id.0).collect()
    }

    #[test]
    fn a_living_agent_is_read_completely() {
        let game = FakeGame::new();
        // Offsets of $AGENT_STRUCT_TEMPLATE, counted by hand
        let mut foe = FakeGame::agent(FOE, 0xDB, (300.0, -400.0));
        put(&mut foe, 124, 12u32.to_le_bytes());
        put(&mut foe, 80, 0.6f32.to_le_bytes());
        put(&mut foe, 84, 0.8f32.to_le_bytes());
        put(&mut foe, 160, 10f32.to_le_bytes());
        put(&mut foe, 164, (-20f32).to_le_bytes());
        // Fields that mean nothing for a foe
        put(&mut foe, 196, 76u32.to_le_bytes());
        put(&mut foe, 200, 77u32.to_le_bytes());
        put(&mut foe, 208, 78u32.to_le_bytes());
        put(&mut foe, 236, 1.75f32.to_le_bytes());
        put(&mut foe, 240, 0.67f32.to_le_bytes());
        put(&mut foe, 280, 0.03f32.to_le_bytes());
        put(&mut foe, 284, 0.1f32.to_le_bytes());
        // No number
        put(&mut foe, 300, f32::NAN.to_le_bytes());
        put(&mut foe, 244, 0x9001u16.to_le_bytes());
        put(&mut foe, 270, [5, 3, 24, 1]);
        put(&mut foe, 288, 0.5f32.to_le_bytes());
        put(&mut foe, 292, 40u32.to_le_bytes());
        put(&mut foe, 308, 0.25f32.to_le_bytes());
        put(&mut foe, 312, 480u32.to_le_bytes());
        put(&mut foe, 316, 0x81u32.to_le_bytes());
        put(&mut foe, 344, 0x41u32.to_le_bytes());
        put(&mut foe, 348, 0x2001u32.to_le_bytes());
        put(&mut foe, 388, 9u32.to_le_bytes());
        put(&mut foe, 400, 1234u32.to_le_bytes());
        put(&mut foe, 436, [2, 3]);
        put(&mut foe, 438, 7u16.to_le_bytes());
        put(&mut foe, 440, 3431u16.to_le_bytes());
        game.place(FOE, foe);

        let expected = Agent {
            id: FOE,
            kind: AgentKind::Living,
            allegiance: Allegiance::Foe,
            model: ModelId(0x9001),
            position: Position::new(300.0, -400.0),
            plane: 12,
            velocity: (10.0, -20.0),
            rotation: (0.6, 0.8),
            primary: Some(Profession::Mesmer),
            secondary: Some(Profession::Monk),
            level: 24,
            health: 0.25,
            max_health: 480,
            energy: 0.5,
            max_energy: 40,
            effects: 0x81,
            type_map: 0x2001,
            model_state: 0x41,
            skill: Some(SkillId(3431)),
            animation: 1234,
            attack_time: 1.75,
            attack_factor: 0.67,
            health_regeneration: 0.0,
            energy_regeneration: 0.03,
            overcast: 0.1,
            item: None,
            owner: None,
            gadget: 0,
            login_number: 9,
            weapon_type: 7,
            last_strike: Some(Strike::OffHand),
        };
        assert_eq!(game.client().agent(FOE), Ok(Some(expected)));
    }

    #[test]
    fn a_foe_has_the_profession_of_its_kind() {
        const KINDS: u32 = 0x31_0000;
        let game = FakeGame::new();
        let mut foe = FakeGame::agent(FOE, 0xDB, (0.0, 0.0));
        put(&mut foe, 244, 3u16.to_le_bytes());
        game.place(FOE, foe);
        let read = || game.client().agent(FOE).unwrap().unwrap().primary;
        // No list
        assert_eq!(read(), None);

        game.add(KINDS, &[0; 4 * 0x30]);
        game.set(FakeGame::WORLD + 0x7FC, KINDS);
        game.set(FakeGame::WORLD + 0x804, 4);
        assert_eq!(read(), None);
        game.set(KINDS + 3 * 0x30 + 0x14, 6);
        assert_eq!(read(), Some(Profession::Elementalist));
        game.set(KINDS + 3 * 0x30 + 0x14, 11);
        assert_eq!(read(), None);

        // The kind is not in the list
        game.set(KINDS + 3 * 0x30 + 0x14, 6);
        game.set(FakeGame::WORLD + 0x804, 3);
        assert_eq!(read(), None);
    }

    #[test]
    fn items_and_chests_need_only_their_part_of_the_structure() {
        let game = FakeGame::new();
        let mut item = FakeGame::agent(AgentId(6), 0x400, (1.0, 2.0));
        put(&mut item, 196, 2u32.to_le_bytes());
        put(&mut item, 200, 77u32.to_le_bytes());
        item.truncate(212);
        game.place(AgentId(6), item);
        let mut chest = FakeGame::agent(AgentId(7), 0x200, (3.0, 4.0));
        put(&mut chest, 208, 8141u32.to_le_bytes());
        // Behind the end is something else
        put(&mut chest, 437, [3]);
        put(&mut chest, 316, 0x10u32.to_le_bytes());
        game.place(AgentId(7), chest);

        let client = game.client();
        let item = client.agent(AgentId(6)).unwrap().unwrap();
        assert_eq!((item.kind, item.item), (AgentKind::Item, Some(ItemId(77))));
        assert_eq!(item.owner, Some(FakeGame::PLAYER));
        let chest = client.agent(AgentId(7)).unwrap().unwrap();
        assert_eq!((chest.kind, chest.gadget), (AgentKind::Static, 8141));
        assert_eq!(chest.item, None);
        assert_eq!(chest.allegiance, Allegiance::Other(0));
        assert!(!chest.is_dead());
    }

    #[test]
    fn a_structure_can_end_after_the_last_field_used() {
        let game = FakeGame::new();
        let mut foe = FakeGame::agent(FOE, 0xDB, (0.0, 0.0));
        foe.truncate(442);
        game.place(FOE, foe.clone());
        assert!(game.client().agent(FOE).unwrap().is_some());

        foe.truncate(441);
        let game = FakeGame::new();
        game.place(FOE, foe);
        assert!(game.client().agent(FOE).unwrap_err().is_passing());
    }

    #[test]
    fn bad_entries_are_skipped_and_the_others_kept() {
        let game = FakeGame::new();
        game.place(FOE, FakeGame::agent(FOE, 0xDB, (0.0, 0.0)));
        // Points to nowhere
        game.set(FakeGame::agent_slot(AgentId(6)), 0x6666_0000);
        // Someone else is there by now
        game.place(AgentId(7), FakeGame::agent(AgentId(99), 0xDB, (0.0, 0.0)));

        let client = game.client();
        assert_eq!(ids(&client.agents().unwrap()), [FakeGame::PLAYER.0, FOE.0]);
        let failed: Vec<_> = client
            .each_agent()
            .unwrap()
            .into_iter()
            .filter(|(_, agent)| agent.is_err())
            .map(|(id, _)| id)
            .collect();
        assert_eq!(failed, [AgentId(6)]);
        assert_eq!(client.agent(AgentId(7)), Ok(None));
        assert!(client.agent(AgentId(6)).unwrap_err().is_passing());
    }

    #[test]
    fn if_no_agent_can_be_read_it_is_an_error() {
        let game = FakeGame::new();
        game.set(FakeGame::agent_slot(FakeGame::PLAYER), 0x6666_0000);
        assert!(game.client().agents().unwrap_err().is_passing());

        let game = FakeGame::new();
        game.set(FakeGame::AGENT_BASE, 0x6666_0000);
        assert!(game.client().agents().unwrap_err().is_passing());

        // Not the length of the array, and 16 GB if it were
        let game = FakeGame::new();
        game.set(FakeGame::MAX_AGENTS, u32::MAX);
        assert!(game.client().agents().unwrap_err().is_passing());
    }

    #[test]
    fn an_agent_that_is_gone_is_none() {
        let client = FakeGame::new().client();
        assert_eq!(client.agent(FOE), Ok(None));
        // Behind the end of the array
        assert_eq!(client.agent(AgentId(5000)), Ok(None));
    }

    #[test]
    fn no_target_is_none() {
        let game = FakeGame::new();
        assert_eq!(game.client().target(), Ok(None));
        game.set(FakeGame::TARGET, 5);
        assert_eq!(game.client().target(), Ok(Some(FOE)));
    }

    #[test]
    fn an_npc_has_its_own_name_or_that_of_its_kind_and_a_player_has_none() {
        const NAMES: u32 = 0x32_0000;
        const KINDS: u32 = 0x33_0000;
        let game = FakeGame::new();
        let npc = |login: u32| {
            let mut npc = FakeGame::agent(FOE, 0xDB, (0.0, 0.0));
            put(&mut npc, 244, 3u16.to_le_bytes());
            put(&mut npc, 388, login.to_le_bytes());
            npc
        };
        game.place(FOE, npc(0));
        let client = game.client();
        assert_eq!(client.name_of_agent(FOE), Ok(None));
        // Four kinds with 0x30 bytes each, and their names at 0x20
        game.add(KINDS, &[0; 4 * 0x30]);
        game.set(KINDS + 3 * 0x30 + 0x20, 0x111);
        game.set(FakeGame::WORLD + 0x7FC, KINDS);
        game.set(FakeGame::WORLD + 0x804, 4);
        assert_eq!(client.name_of_agent(FOE), Ok(Some(0x111)));
        // Six agents with 0x38 bytes each, and their names at 0x34
        game.add(NAMES, &[0; 6 * 0x38]);
        game.set(NAMES + 5 * 0x38 + 0x34, 0x222);
        game.set(FakeGame::WORLD + 0x7CC, NAMES);
        game.set(FakeGame::WORLD + 0x7D4, 6);
        assert_eq!(client.name_of_agent(FOE), Ok(Some(0x222)));
        game.place(FOE, npc(9));
        assert_eq!(client.name_of_agent(FOE), Ok(None));
    }
}
