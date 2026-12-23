//! Getting free with `/stuck`.

use std::cell::Cell;
use std::time::Duration;

use gw_core::{Command, Result, Session, range};

use super::{foes_among, here};

/// At least this long between two of them: many of them can get an account banned.
const PAUSE: Duration = Duration::from_secs(10);
const SETTLE: Duration = Duration::from_millis(500);

/// Sends `/stuck` when the player hangs somewhere, and not too often. Use only one for each run.
// Utils.au3: CheckAndSendStuckCommand
#[derive(Debug, Default)]
pub struct Unstuck {
    /// When it was asked for the first time, or was sent last.
    since: Cell<Option<Duration>>,
}

impl Unstuck {
    /// Sends it if the player stands still, no foe is so close that it may be what blocks the way, and more than 10 s have
    /// passed since the last one. The first time only starts to count them. True if it was sent.
    ///
    /// Whether it helped cannot be read. A dead player is left alone, which the original leaves to the bots.
    pub fn unstick(&self, session: &Session) -> Result<bool> {
        here(session, |watch| {
            let now = session.now();
            let Some(since) = self.since.get() else {
                self.since.set(Some(now));
                return Ok(false);
            };
            if now.saturating_sub(since) <= PAUSE {
                return Ok(false);
            }
            let view = watch.look()?;
            let me = &view.me;
            if me.is_moving() || me.is_dead() || me.has_no_health() {
                return Ok(false);
            }
            if !foes_among(view.agents, Some(range::NEARBY), me.position).is_empty() {
                return Ok(false);
            }
            session.warn("Sending /stuck");
            // Counts from here, also if sending fails
            self.since.set(Some(now));
            watch.send(Command::Stuck)?;
            session.sleep_about(SETTLE)?;
            Ok(true)
        })
    }
}
