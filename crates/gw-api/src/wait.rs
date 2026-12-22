//! What every function that waits for the game needs.

use std::time::Duration;

use gw_core::{Command, Error, MapId, MapState, Result, Session};

/// Longest time a value may be unreadable.
const READ_LIMIT: Duration = Duration::from_secs(10);
const READ_AGAIN: Duration = Duration::from_millis(100);

/// Reads something, again and again if it fails for a moment. In the end the error of the read itself.
pub(crate) fn read_patiently<T>(session: &Session, read: impl Fn() -> Result<T>) -> Result<T> {
    let start = session.now();
    loop {
        match read() {
            Err(error)
                if error.is_passing() && session.now().saturating_sub(start) < READ_LIMIT =>
            {
                session.sleep(READ_AGAIN)?;
            }
            result => return result,
        }
    }
}

/// Sends a command whose effect the caller checks, to send it again. True if it was handed to the game: one that was not
/// counts as lost, not as an error.
pub(crate) fn try_send(session: &Session, command: Command) -> Result<bool> {
    match session.send(command) {
        Ok(()) => Ok(true),
        Err(error) if error.is_passing() || matches!(error, Error::CommandLost(_)) => Ok(false),
        Err(error) => Err(error),
    }
}

/// Whether the player is somewhere else now, or on the way there. A map that cannot be read is not a new one.
// ActionPlayback.au3: ActionPlaybackHasLeftMap. The kind too: a mission has the ID of its outpost
pub(crate) fn has_left(session: &Session, from: &MapState) -> Result<bool> {
    match session.map() {
        Ok(map) => Ok(map.id != from.id || map.instance != from.instance),
        Err(error) if error.is_passing() => Ok(false),
        Err(error) => Err(error),
    }
}

/// The map as the user knows it.
pub(crate) fn map_name(id: MapId) -> String {
    gw_data::maps::display_name(id).map_or_else(|| format!("map {id}"), str::to_owned)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use gw_core::Control;
    use gw_sim::Sim;

    /// A session on a simulated game, without messages.
    pub fn play(sim: &Sim) -> Session<'_> {
        Session::new(sim, Control::new(), 1, |_| {})
    }

    /// How often a command of this kind arrived, lost or not.
    pub fn count(sim: &Sim, which: impl Fn(&Command) -> bool) -> usize {
        let commands = sim.commands();
        commands
            .iter()
            .filter(|(_, command)| which(command))
            .count()
    }
}
