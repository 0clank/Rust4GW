//! Notices a character that is stuck, and frees it.

use std::time::Duration;

use gw_core::{Command, Error, Position, Result, Session, range};

use crate::survival::is_wiped;
use crate::watch::{self, Around, Watch};

/// Notices that the player does not get on, from its position after each step.
// Utils.au3: IsPlayerStuck
#[derive(Default)]
pub(crate) struct StuckDetector {
    last: Option<Position>,
    blocked: u32,
}

impl StuckDetector {
    const SHORTEST_STEP: f32 = 5.0;
    const BLOCKED_STEPS: u32 = 6;

    pub fn is_stuck(&mut self, at: Position) -> bool {
        let Some(last) = self.last.replace(at) else {
            return false;
        };
        if last.distance_to(at) < Self::SHORTEST_STEP {
            self.blocked += 1;
        } else {
            // Not back to 0: walking a little now and then is stuck too
            self.blocked = self.blocked.saturating_sub(2);
        }
        self.blocked >= Self::BLOCKED_STEPS
    }
}

pub(crate) const UNSTUCK_LIMIT: Duration = Duration::from_secs(20);
const UNSTUCK_PAUSE: Duration = Duration::from_millis(1_500);
const UNSTUCK_STEP: f32 = 500.0;

/// Goes in all directions until the player is somewhere else. False if that did not work in time.
// Utils.au3: TryToGetUnstuck
pub(crate) fn get_unstuck(
    watch: &Watch,
    target: Position,
    around: &mut Around,
    limit: Duration,
) -> watch::Result<bool> {
    let session = watch.session;
    let start = session.now();
    let stuck_at = watch.me()?.position;
    let mut at = stuck_at;
    while session.now().saturating_sub(start) < limit {
        for center in [at, target] {
            watch.send(Command::Move(around.next(center, UNSTUCK_STEP)))?;
            session.sleep_about(UNSTUCK_PAUSE)?;
        }
        let view = watch.look()?;
        at = view.me.position;
        if stuck_at.distance_to(at) >= range::AREA {
            session.debug("Not stuck any more");
            return Ok(true);
        }
        if watch.read(|| is_wiped(session, &view))? {
            return Err(Error::PartyWiped.into());
        }
    }
    Ok(false)
}

/// The longest time a run may take. Longer means that the bot is stuck somewhere.
// Utils.au3: CheckStuck
#[derive(Clone, Copy, Debug)]
pub struct RunLimit {
    start: Duration,
    limit: Duration,
}

impl RunLimit {
    /// The time counts from now.
    pub fn new(session: &Session, limit: Duration) -> Self {
        Self {
            start: session.now(),
            limit,
        }
    }

    /// Fails with [`Error::Timeout`] when the time is over. `place` is where the bot is, for the message.
    pub fn check(&self, session: &Session, place: &str) -> Result<()> {
        if session.now().saturating_sub(self.start) > self.limit {
            return Err(Error::Timeout {
                what: format!("the run, now at {place},"),
                limit: self.limit,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stuck_after(steps: &[f32]) -> Option<usize> {
        let mut detector = StuckDetector::default();
        let mut x = 0.0;
        assert!(!detector.is_stuck(Position::new(x, 0.0)));
        steps.iter().position(|step| {
            x += step;
            detector.is_stuck(Position::new(x, 0.0))
        })
    }

    #[test]
    fn six_steps_without_getting_on_are_stuck() {
        assert_eq!(stuck_after(&[4.0; 6]), Some(5));
        assert_eq!(stuck_after(&[5.0; 20]), None);
    }

    #[test]
    fn one_real_step_takes_back_two_blocked_ones() {
        // 5 blocked, back to 3, then 3 more
        let steps = [0.0, 0.0, 0.0, 0.0, 0.0, 70.0, 0.0, 0.0, 0.0];
        assert_eq!(stuck_after(&steps), Some(8));
    }
}
