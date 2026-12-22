//! A game client that bots can play: the `Game` trait on the real game.

use std::time::{Duration, Instant};

use gw_core::{
    Agent, AgentId, Command, Error, Factions, Game, MapState, Member, Party, Result, Skill,
    SkillId, Skillbar, Vanquish,
};
use gw_memory::scan::ReadingAddresses;
use gw_memory::{Memory, MemoryError};

/// One game client. What it reads is in the files `agents`, `map`, `party` and `skills`.
pub struct GameClient<M> {
    pub(crate) memory: M,
    pub(crate) addresses: ReadingAddresses,
    /// `GetTickCount` of Windows: milliseconds since the computer was started, from 0 again after 2^32.
    pub(crate) tick_count: fn() -> u32,
    started: Instant,
}

impl<M: Memory> GameClient<M> {
    /// `tick_count` has to be `GetTickCount` of Windows for the real game, which measures the recharge of skills with it.
    pub fn new(memory: M, addresses: ReadingAddresses, tick_count: fn() -> u32) -> Self {
        Self {
            memory,
            addresses,
            tick_count,
            started: Instant::now(),
        }
    }

    /// Reads the value at the end of a chain that begins at the base pointer.
    // Utils.au3: MemoryReadPtr with $base_address_ptr
    pub(crate) fn read_chain(&self, offsets: &[u32]) -> MemoryResult<u32> {
        let address = self.memory.follow(self.addresses.base_pointer, offsets)?;
        self.memory.read_u32(address)
    }
}

/// A read that has no name for the bots yet.
pub(crate) type MemoryResult<T> = std::result::Result<T, MemoryError>;

/// Says what could not be read. Other errors stay as they are.
pub(crate) fn unreadable(what: impl std::fmt::Display) -> impl Fn(MemoryError) -> Error {
    move |error| match Error::from(error.clone()) {
        Error::Unreadable(_) => Error::Unreadable(format!("{what}: {error}")),
        other => other,
    }
}

impl<M: Memory> Game for GameClient<M> {
    fn now(&self) -> Duration {
        self.started.elapsed()
    }

    fn sleep(&self, time: Duration) {
        std::thread::sleep(time);
    }

    // GWA2.au3: GetPing
    fn ping(&self) -> Result<Duration> {
        let ping = self.memory.read_u32(self.addresses.ping);
        let ping = ping.map_err(unreadable("the ping"))?;
        Ok(Duration::from_millis(u64::from(ping.max(10))))
    }

    fn map(&self) -> Result<MapState> {
        self.read_map()
    }

    fn player_id(&self) -> Result<AgentId> {
        self.read_player_id()
    }

    fn agent(&self, id: AgentId) -> Result<Option<Agent>> {
        self.read_agent(id)
    }

    fn agents(&self) -> Result<Vec<Agent>> {
        self.read_agents()
    }

    fn target(&self) -> Result<Option<AgentId>> {
        self.read_target()
    }

    fn party(&self) -> Result<Party> {
        self.read_party()
    }

    fn skillbar(&self, of: Member) -> Result<Skillbar> {
        self.read_skillbar(of)
    }

    fn skill(&self, id: SkillId) -> Result<Skill> {
        self.read_skill(id)
    }

    fn vanquish(&self) -> Result<Vanquish> {
        self.read_vanquish()
    }

    fn factions(&self) -> Result<Factions> {
        self.read_factions()
    }

    fn send(&self, _command: &Command) -> Result<()> {
        // Package C2
        Err(Error::Failed("commands are not built yet".to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::FakeGame;

    #[test]
    fn a_ping_is_at_least_10_ms() {
        let game = FakeGame::new();
        assert_eq!(game.client().ping(), Ok(Duration::from_millis(10)));
        game.set(FakeGame::PING, 85);
        assert_eq!(game.client().ping(), Ok(Duration::from_millis(85)));
    }

    #[test]
    fn a_command_is_not_reported_as_sent() {
        let sent = FakeGame::new().client().send(&Command::Resign);
        assert!(matches!(sent, Err(Error::Failed(_))));
    }

    #[test]
    fn a_client_that_ended_is_not_taken_for_an_unreadable_value() {
        let error = unreadable("the ping")(MemoryError::ProcessClosed);
        assert_eq!(error, Error::GameClosed);
    }
}
