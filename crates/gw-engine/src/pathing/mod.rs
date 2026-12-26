//! Finding ways on the walkable ground of a map.

mod cells;
mod gaps;
mod grid;
mod known;
mod pieces;
mod plan;
mod search;
mod tour;

use std::time::Duration;

use gw_core::{Error, Result, Session, Walkable, WalkableMark};

pub use cells::CellSet;
pub(crate) use grid::EXIT_RADIUS;
pub use grid::{CellId, WalkMap};
pub use search::{MAX_LEG, Search, Waypoint};
pub(crate) use tour::{Goal, Tour};

/// While a map loads, the ground in memory is still that of the map before, or half of it. So it has to stay the same for
/// this long, and is waited for at most this long.
// Utils-Pathing.au3: PATHING_STABLE_MS, PATHING_READ_TIMEOUT_MS
const STABLE: Duration = Duration::from_millis(1_500);
const READ_LIMIT: Duration = Duration::from_secs(20);
const READ_PAUSE: Duration = Duration::from_millis(250);
/// How often the ground is read again because it has changed meanwhile.
// Utils-Pathing.au3: PATHING_MAX_BUILDS
const MAX_READS: u32 = 3;

impl WalkMap {
    /// Reads the ground of the current map once it no longer changes, which takes at least 1.5 seconds. The mark is that of the
    /// ground: another one from [`gw_core::Game::walkable_mark`] says that it is out of date.
    ///
    /// If a part of the ground stays unreadable for 20 seconds, the rest is used.
    // Utils-Pathing.au3: PathingLoadMap
    pub fn read(session: &Session) -> Result<(Self, WalkableMark)> {
        let mut reads = 1;
        loop {
            let (walkable, mark) = read_when_stable(session)?;
            let mut map = Self::new(&walkable);
            map.look_at_doors(session)?;
            let is_same = match session.walkable_mark() {
                Ok(now) => now == mark,
                Err(error) if error.is_passing() => false,
                Err(error) => return Err(error),
            };
            if !is_same && reads < MAX_READS {
                reads += 1;
                session.info("The map was still loading, reading its walkable ground again");
                continue;
            }
            if walkable.exits.is_none() {
                session.warn("The exits of the map are not known, so a way can lead through one");
            }
            session.debug(format!(
                "Walkable ground: {} trapezoids, {} cells of {}, away from {} exits",
                walkable.trapezoids.len(),
                map.walkable_count(),
                map.square_size(),
                map.closed_exits().len()
            ));
            return Ok((map, mark));
        }
    }

    /// Learns which doors are closed right now. Without an answer from the game, those closed before stay closed.
    pub fn look_at_doors(&mut self, session: &Session) -> Result<()> {
        match session.closed_planes() {
            Ok(planes) => {
                if self.set_closed_planes(&planes) {
                    session.debug(format!("Closed doors are on the planes {planes:?}"));
                }
                Ok(())
            }
            Err(error) if error.is_passing() => Ok(()),
            Err(error) => Err(error),
        }
    }
}

// Utils-Pathing.au3: PathingReadLoadedMap
fn read_when_stable(session: &Session) -> Result<(Walkable, WalkableMark)> {
    let read_mark = || match session.walkable_mark() {
        Ok(mark) => Ok(Some(mark)),
        Err(error) if error.is_passing() => Ok(None),
        Err(error) => Err(error),
    };
    let start = session.now();
    let mut stable_since = start;
    let mut mark = read_mark()?;
    while session.now().saturating_sub(start) < READ_LIMIT {
        session.sleep(READ_PAUSE)?;
        let now = read_mark()?;
        if now.is_none() || now != mark {
            mark = now;
            stable_since = session.now();
            continue;
        }
        if session.now().saturating_sub(stable_since) < STABLE {
            continue;
        }
        match (session.walkable(), &mark) {
            (Ok(walkable), Some(mark)) if walkable.complete => {
                return Ok((walkable, mark.clone()));
            }
            (Err(error), _) if !error.is_passing() => return Err(error),
            _ => stable_since = session.now(),
        }
    }
    let mark = session.walkable_mark()?;
    let walkable = session.walkable()?;
    if walkable.trapezoids.is_empty() {
        return Err(Error::Unreadable("the walkable ground".to_owned()));
    }
    session.warn("The walkable ground of the map is not complete, some places may not be reached");
    Ok((walkable, mark))
}
