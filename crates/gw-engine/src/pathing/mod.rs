//! Finding ways on the walkable ground of a map.

mod bridge;
mod cells;
mod gaps;
mod grid;
mod known;
mod pieces;
mod plan;
mod quick;
mod search;
mod tour;
mod ways;

use std::time::Duration;

use gw_core::{Error, Instance, Result, Session, Walkable, WalkableMark};

pub use cells::CellSet;
pub(crate) use grid::EXIT_RADIUS;
pub use grid::{CellId, WalkMap};
pub(crate) use search::OpenWays;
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
    ///
    /// In a mission, the portals on the map take nobody anywhere, so there they are no exits. In a recording of Vizunah Square, one
    /// stands right in the first gate: nobody could go through it as long as the player was kept away from exits.
    // Utils-Pathing.au3: PathingLoadMap
    pub fn read(session: &Session) -> Result<(Self, WalkableMark)> {
        let mut reads = 1;
        loop {
            let (mut walkable, mark) = read_when_stable(session)?;
            if is_mission(session)? {
                walkable.exits = Some(Vec::new());
            }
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

    /// Learns which doors are closed right now. Without an answer from the game, those closed before stay closed. Returns whether one
    /// has opened, so that ways can lead to more ground than before.
    pub fn look_at_doors(&mut self, session: &Session) -> Result<bool> {
        match session.closed_planes() {
            Ok(planes) => {
                let mut before = self.pieces.closed.iter();
                let has_opened = before.any(|plane| !planes.contains(plane));
                if self.set_closed_planes(&planes) {
                    session.debug(format!("Closed doors are on the planes {planes:?}"));
                }
                Ok(has_opened)
            }
            Err(error) if error.is_passing() => Ok(false),
            Err(error) => Err(error),
        }
    }
}

/// If the game does not say what the map is, it counts as one that can be left on foot.
fn is_mission(session: &Session) -> Result<bool> {
    let kind = session.map().and_then(|map| {
        let is_outside = map.instance == Instance::Explorable;
        Ok(is_outside && session.area(map.id)?.kind.is_mission())
    });
    match kind {
        Err(error) if error.is_passing() => Ok(false),
        other => other,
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
