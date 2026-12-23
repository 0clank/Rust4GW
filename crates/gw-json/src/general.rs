//! Options of the user that count for all bots.

use gw_api::faction::Exchange;
use gw_api::orders::{change_weapon_set, set_status};
use gw_core::{Command, Error, OnlineStatus, Result, Session, WeaponSet};
use serde::{Deserialize, Serialize};

/// What is done for every bot. At first nothing, and faction points are donated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralOptions {
    /// The weapons to begin with, 1 to 4. `None`: those in hand. What a bot asks for itself comes after it.
    // BotsHub.au3: run.weapon_slot
    pub weapon_set: Option<u8>,
    pub faction_points: FactionPoints,
    /// What friends see. `None`: it stays as it is.
    pub status: Option<Status>,
    /// Whispers are counted, so that a program can tell the user. Neither their text nor their sender is kept.
    pub flash_whispers: bool,
}

/// What friends see of the player.
// GWA2.au3: SetPlayerStatus
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Offline,
    Online,
}

/// What the points of Kurzicks and Luxons are given for, when there is little room for more.
// BotsHub.au3: run.donate_faction_points, run.buy_faction_resources, run.buy_faction_scrolls
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactionPoints {
    #[default]
    Donate,
    /// Amber or jade.
    Materials,
    /// Passage scrolls to Urgoz's Warren or The Deep.
    Scrolls,
}

impl From<FactionPoints> for Exchange {
    fn from(points: FactionPoints) -> Self {
        match points {
            FactionPoints::Donate => Self::Donation,
            FactionPoints::Materials => Self::Materials,
            FactionPoints::Scrolls => Self::Scrolls,
        }
    }
}

impl From<Status> for OnlineStatus {
    fn from(status: Status) -> Self {
        match status {
            Status::Offline => Self::Offline,
            Status::Online => Self::Online,
        }
    }
}

impl GeneralOptions {
    /// Does what the user wants at the begin of a run, before the bot gets ready. What does not work is only a warning.
    // BotsHub.au3: GeneralFarmSetup
    pub fn apply(&self, session: &Session) -> Result<()> {
        if let Some(status) = self.status {
            go_on(session, set_status(session, status.into()))?;
        }
        if self.flash_whispers {
            go_on(session, session.send(Command::WatchWhispers))?;
        }
        if let Some(set) = self.weapon_set.and_then(WeaponSet::new) {
            session.info(format!("Using weapon set {}", set.number()));
            go_on(session, change_weapon_set(session, set))?;
        }
        Ok(())
    }
}

fn go_on(session: &Session, result: Result<()>) -> Result<()> {
    match result {
        Err(error @ (Error::Stopped | Error::GameClosed)) => Err(error),
        Err(error) => {
            session.warn(error.to_string());
            Ok(())
        }
        Ok(()) => Ok(()),
    }
}
