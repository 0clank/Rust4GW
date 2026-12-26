//! What can go wrong while a bot plays.

use std::time::Duration;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The user pressed stop. Always pass it on, never try again.
    #[error("stopped by the user")]
    Stopped,
    /// The user played, and the map is not the same any more: the command was left out, and what led to it is out of date.
    #[error("the map changed while the user played")]
    Interrupted,
    /// The game client has ended.
    #[error("the game client was closed")]
    GameClosed,
    /// A map is loading, so there is no player and no agents.
    #[error("no map is loaded")]
    NotLoaded,
    /// A value could not be read. May work a moment later.
    #[error("could not read {0}")]
    Unreadable(String),
    /// Something did not happen in time.
    #[error("{what} took longer than {} s", .limit.as_secs_f32())]
    Timeout { what: String, limit: Duration },
    /// A command was sent but did not take effect.
    #[error("the game did not carry out: {0}")]
    CommandLost(String),
    /// The player is dead and nobody left can revive.
    #[error("the party was wiped")]
    PartyWiped,
    /// The game has given the party up although the player lives, as when somebody died who had to live. It only offers the way
    /// back to the outpost then.
    #[error("the mission was lost, or the party has resigned")]
    Defeated,
    /// The bot does not begin, for the reason given: the user has to do something first, and another try would end the same.
    #[error("{0}")]
    Refused(String),
    /// The bot cannot go on, for the reason given.
    #[error("{0}")]
    Failed(String),
}

impl Error {
    /// True if the same read may work a moment later, so that a loop can go on.
    pub fn is_passing(&self) -> bool {
        matches!(self, Self::NotLoaded | Self::Unreadable(_))
    }
}
