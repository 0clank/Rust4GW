//! Several clients of the user in one party: following a leader, and inviting those who follow. Runs on the workers like a bot.

use gw_core::{Bot, ClientId, Command, Error, Game, Result, Session};
use gw_engine::{Following, follow, gather};
use gw_json::Choices;

use crate::worker::SharedClients;

/// What a client does instead of playing a bot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TeamJob {
    Follow {
        leader: ClientId,
        /// The character of the leader.
        name: String,
        /// Whether the client shows its game meanwhile.
        draws: bool,
    },
    /// Invites the followers, whose names are in the choices.
    Invite,
}

impl TeamJob {
    /// For the log and the list of characters.
    pub fn label(&self) -> String {
        match self {
            Self::Follow { name, .. } => format!("Follow {name}"),
            Self::Invite => "Invite followers".into(),
        }
    }

    pub fn leader(&self) -> Option<ClientId> {
        match self {
            Self::Follow { leader, .. } => Some(*leader),
            Self::Invite => None,
        }
    }

    /// Whether the client may be left without its picture.
    pub fn hides_the_game(&self) -> bool {
        matches!(self, Self::Follow { draws: false, .. })
    }
}

/// Plays a [`TeamJob`].
pub struct TeamBot {
    pub job: TeamJob,
    pub clients: SharedClients,
    pub choices: Choices,
}

impl Bot for TeamBot {
    fn run(&self, session: &Session) -> Result<()> {
        let (leader, name, draws) = match &self.job {
            TeamJob::Invite => return gather(session, &self.choices.followers),
            TeamJob::Follow {
                leader,
                name,
                draws,
            } => (*leader, name, *draws),
        };
        // Only to read. Nothing is ever sent to it from here
        let leader = self.clients.open(leader).map_err(|error| {
            // Otherwise it would look as if the own game was closed
            Error::Failed(format!("the client of {name} cannot be read: {error}"))
        })?;
        // Also switches it on again, if an earlier run could not do that
        match session.send(Command::SetRendering(draws)) {
            Err(error @ (Error::Stopped | Error::GameClosed)) => return Err(error),
            Err(error) => session.warn(format!("Drawing cannot be switched: {error}")),
            Ok(()) if !draws => session.info("The game is not drawn while it follows"),
            Ok(()) => {}
        }
        let following = Following {
            leader: &*leader,
            name: name.clone(),
            rules: self.choices.skill_rules.clone(),
            loot: self.choices.loot.clone(),
        };
        follow(session, &following)
    }
}

/// Shows the game again when it goes away, also after Stop or a crash. A stopped session would not send that any more.
pub struct ShowAgain<'a> {
    pub game: &'a dyn Game,
    pub warn: &'a dyn Fn(String),
}

impl Drop for ShowAgain<'_> {
    fn drop(&mut self) {
        match self.game.send(&Command::SetRendering(true)) {
            Ok(()) | Err(Error::GameClosed) => {}
            Err(error) => (self.warn)(format!(
                "The game could not be shown again: {error}. Follow once more with drawing, or restart the client"
            )),
        }
    }
}
