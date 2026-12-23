//! Whether the user's own team can play a bot.

use crate::format::{Bot, Team};

/// What a bot says about playing with a team of the user.
///
/// The original has a switch for every bot. Here the file of the bot decides whether there is a choice: a bot with
/// `"required": true` gives orders to certain heroes by their place, and would give them to the wrong ones.
// BotsHub-GUI.au3: CreateTeamPage, "Set up the team automatically, by party size (this bot)"
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnTeam {
    /// It has no other.
    Always,
    /// If the user wants it.
    Possible,
    /// It only works with its own heroes.
    NeedsItsOwn,
    /// The character goes alone.
    Alone,
    /// It begins where the character is, and no party is set up there.
    NotAtStart,
}

impl OwnTeam {
    pub fn of(bot: &Bot) -> Self {
        match bot.party.team {
            Team::User => Self::Always,
            Team::None => Self::Alone,
            Team::Bot | Team::Keep if bot.start.is_none() => Self::NotAtStart,
            Team::Bot if bot.party.required => Self::NeedsItsOwn,
            Team::Bot | Team::Keep => Self::Possible,
        }
    }
}
