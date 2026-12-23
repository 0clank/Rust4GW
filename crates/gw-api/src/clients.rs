//! The game clients that run on this computer.
//!
//! Needs `gw_memory::process`, and in it a safe `tick_count() -> u32` around `GetTickCount` of Windows.

use std::path::Path;

use gw_core::{ClientId, ClientInfo, Clients, Error, Game, Login, Result};
use gw_memory::MemoryError;
use gw_memory::inject::HookAddresses;
use gw_memory::process::{self, Process};
use gw_memory::scan::{self, Missing};

use crate::GameClient;

/// Finds and opens the real game.
#[derive(Clone, Copy, Debug, Default)]
pub struct GameClients;

impl Clients for GameClients {
    /// Also lists clients that the AutoIt version has modified. [`Clients::open`] refuses them.
    fn list(&self) -> Result<Vec<ClientInfo>> {
        let mut clients = Vec::new();
        for id in process::list()? {
            let name = Process::open(id)
                .and_then(|process| process::character_name(&process, process.module_base()));
            // Closed since the list was made
            if name != Err(MemoryError::ProcessClosed) {
                clients.push(ClientInfo {
                    id: ClientId(id),
                    character: name.ok().flatten(),
                });
            }
        }
        Ok(clients)
    }

    fn open(&self, id: ClientId) -> Result<Box<dyn Game>> {
        Ok(Box::new(open(id)?.client?))
    }

    fn start(&self, program: &Path, login: Login) -> Result<ClientId> {
        Ok(ClientId(process::start(program, login)?))
    }

    fn flash(&self, id: ClientId) -> Result<()> {
        Ok(process::flash(id.0)?)
    }
}

/// A client that was opened, and what the scan could not find in it.
pub struct Opened {
    /// An error if something is missing that reading needs.
    pub client: Result<GameClient<Process>>,
    pub missing: Vec<Missing>,
}

/// Opens a client, only for reading until the first command, and tells more about it than [`Clients::open`], which is for the bots.
pub fn open(id: ClientId) -> Result<Opened> {
    let process = Process::open(id.0)?;
    let module_base = process.module_base();
    if process::is_modified_by_autoit(&process, module_base)? {
        return Err(Error::from(MemoryError::ModifiedByAutoIt));
    }
    let scan = scan::scan(&process, module_base)?;
    Ok(Opened {
        client: scan
            .reading
            .map(|reading| {
                let for_commands = HookAddresses::new(&reading, &scan.commands);
                GameClient::new(
                    process,
                    module_base,
                    reading,
                    for_commands,
                    process::tick_count,
                )
            })
            .map_err(Error::from),
        missing: scan.missing,
    })
}
