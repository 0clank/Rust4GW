//! Reads the party and its heroes.

use gw_core::{AgentId, Error, HeroId, HeroIndex, Party, PartyHero, Result};
use gw_memory::{Memory, MemoryError};

use crate::GameClient;
use crate::client::{MemoryResult, unreadable};

/// More than any party has: a larger number means that what was read is not the number of heroes.
const MAX_HEROES: u32 = 100;

// GWA2.au3: GetPartyState
const STATE_HARD_MODE: u32 = 0x10;
const STATE_DEFEATED: u32 = 0x20;

impl<M: Memory> GameClient<M> {
    // GWA2.au3: GetPartySize, GetPartyState, GetHeroID
    pub(crate) fn read_party(&self) -> Result<Party> {
        self.check_loaded()?;
        let read = || -> MemoryResult<_> {
            let state = self.read_chain(&[0, 0x18, 0x4C, 0x14])?;
            let players = self.read_chain(&[0, 0x18, 0x4C, 0x54, 0xC])?;
            let henchmen = self.party_henchmen()?;
            let heroes = (0..self.hero_count()?)
                .map(|index| {
                    let agent = self.hero_agent(index)?;
                    // GWA2.au3: GetHeroNumberByHeroID
                    let hero = self.read_chain(&[0, 0x18, 0x4C, 0x54, 0x24, 8 + 0x18 * index])?;
                    // Utils-Agents.au3: CountAliveHeroes. Heroes that are far away have no agent
                    let there = agent.0 != 0 && self.agent_pointer(agent)?.is_some();
                    Ok(PartyHero {
                        hero: HeroId(hero),
                        agent: there.then_some(agent),
                    })
                })
                .collect::<MemoryResult<_>>()?;
            Ok(Party {
                heroes,
                players,
                henchmen,
                hard_mode: state & STATE_HARD_MODE != 0,
                defeated: state & STATE_DEFEATED != 0,
            })
        };
        read().map_err(unreadable("the party"))
    }

    /// The first value of what the own party is read from.
    // Not in the original. From the public headers of GWToolbox: PartyInfo, party_id
    pub(crate) fn read_party_id(&self) -> Result<u32> {
        self.check_loaded()?;
        let id = self.read_chain(&[0, 0x18, 0x4C, 0x54, 0]);
        id.map_err(unreadable("the ID of the party"))
    }

    /// Heroes of all players.
    // GWA2.au3: GetHeroCount
    pub(crate) fn hero_count(&self) -> MemoryResult<u32> {
        let place = [0, 0x18, 0x4C, 0x54, 0x2C];
        let address = self.memory.follow(self.addresses.base_pointer, &place)?;
        let count = self.memory.read_u32(address)?;
        if count > MAX_HEROES {
            return Err(MemoryError::Read { address, size: 4 });
        }
        Ok(count)
    }

    /// `index` is counted from 0.
    // GWA2.au3: GetHeroID
    fn hero_agent(&self, index: u32) -> MemoryResult<AgentId> {
        self.read_chain(&[0, 0x18, 0x4C, 0x54, 0x24, 0x18 * index])
            .map(AgentId)
    }

    /// The agent of a hero, whether or not it is on the map.
    pub(crate) fn read_hero_agent(&self, hero: HeroIndex) -> Result<AgentId> {
        let what = format!("hero {}", hero.number());
        let index = hero.index() as u32;
        let count = self.hero_count().map_err(unreadable(&what))?;
        if index >= count {
            return Err(Error::Unreadable(format!("{what}: the party has {count}")));
        }
        match self.hero_agent(index).map_err(unreadable(&what))? {
            AgentId(0) => Err(Error::Unreadable(format!("{what}: it has no agent"))),
            agent => Ok(agent),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::FakeGame;
    use gw_core::{Game, PartyHenchman, Profession};

    #[test]
    fn heroes_come_in_party_order_and_without_an_agent_if_far_away() {
        let game = FakeGame::new();
        game.set_heroes(&[(AgentId(3), HeroId(4)), (AgentId(4), HeroId(11))]);
        game.place(AgentId(3), FakeGame::agent(AgentId(3), 0xDB, (0.0, 0.0)));

        let party = game.client().party().unwrap();
        let hero = |hero, agent| PartyHero {
            hero: HeroId(hero),
            agent,
        };
        assert_eq!(party.heroes, [hero(4, Some(AgentId(3))), hero(11, None)]);
        // One player and one henchman besides
        let henchman = PartyHenchman {
            agent: AgentId(7),
            profession: Some(Profession::Ritualist),
            level: 3,
        };
        assert_eq!(party.henchmen, [henchman]);
        assert_eq!((party.players, party.size()), (1, 4));
    }

    #[test]
    fn the_id_is_that_of_the_own_party() {
        let game = FakeGame::new();
        game.set(FakeGame::PARTY, 42);
        assert_eq!(game.client().party_id(), Ok(42));
        game.set(FakeGame::INSTANCE_INFO + 4, 2);
        assert_eq!(game.client().party_id(), Err(Error::NotLoaded));
    }

    #[test]
    fn a_party_without_heroes_has_no_list_of_them() {
        let party = FakeGame::new().client().party().unwrap();
        assert_eq!(party.heroes, []);
        assert_eq!(party.size(), 2);
    }

    #[test]
    fn hard_mode_and_defeat_are_bits() {
        let state = |state| {
            let game = FakeGame::new();
            game.set(FakeGame::PARTY_CONTEXT + 0x14, state);
            let party = game.client().party().unwrap();
            (party.hard_mode, party.defeated)
        };
        assert_eq!(state(0x80), (false, false));
        assert_eq!(state(0x90), (true, false));
        assert_eq!(state(0xA0), (false, true));
    }

    #[test]
    fn an_impossible_number_of_heroes_is_an_error() {
        let game = FakeGame::new();
        game.set(FakeGame::PARTY + 0x2C, 0xFFFF_FFFF);
        assert!(game.client().party().unwrap_err().is_passing());
    }
}
