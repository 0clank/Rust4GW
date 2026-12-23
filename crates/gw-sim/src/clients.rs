//! Simulated game clients, for the window.

use gw_core::{ClientId, ClientInfo, Clients, Error, Game, Result};

use crate::Sim;

/// Simulated games that look like running game clients. A client that closes is no longer in the list.
#[derive(Default)]
pub struct SimClients {
    clients: Vec<(ClientInfo, Sim)>,
}

impl SimClients {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a client with this character, or with nobody logged in. The IDs count from 1.
    pub fn with(mut self, character: Option<&str>, sim: Sim) -> Self {
        let info = ClientInfo {
            id: ClientId(self.clients.len() as u32 + 1),
            character: character.map(str::to_owned),
        };
        self.clients.push((info, sim));
        self
    }

    fn running(&self) -> impl Iterator<Item = &(ClientInfo, Sim)> {
        let clients = self.clients.iter();
        clients.filter(|(_, sim)| !sim.world(|world| world.is_closed()))
    }
}

impl Clients for SimClients {
    fn list(&self) -> Result<Vec<ClientInfo>> {
        Ok(self.running().map(|(info, _)| info.clone()).collect())
    }

    /// Opening a client twice gives the same game.
    fn open(&self, id: ClientId) -> Result<Box<dyn Game>> {
        self.running()
            .find(|(info, _)| info.id == id)
            .map(|(_, sim)| Box::new(sim.clone()) as Box<dyn Game>)
            .ok_or(Error::GameClosed)
    }

    fn flash(&self, id: ClientId) -> Result<()> {
        let (_, sim) = self
            .running()
            .find(|(info, _)| info.id == id)
            .ok_or(Error::GameClosed)?;
        sim.world(|world| world.flash());
        Ok(())
    }
}
