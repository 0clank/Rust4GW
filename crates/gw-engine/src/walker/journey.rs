//! Walking to another map, through all that lie between.

use std::time::Duration;

use gw_core::{Error, MapId, MapState, Position, Result, Session};
use gw_data::connections::{self, Connection};
use gw_data::maps;

use super::Walker;
use crate::Ended;
use crate::watch::finish;

/// How to get to another map on foot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Journey {
    pub to: MapId,
    /// No further map is begun after this time.
    pub limit: Duration,
}

impl Journey {
    /// Enough for the longest ways that are known.
    pub const LIMIT: Duration = Duration::from_secs(4 * 60 * 60);
}

impl Walker {
    /// Walks to another map, through as few others as possible, and fights on the way. During a festival, a town and its
    /// decorated form are the same. If an exit cannot be reached or leads elsewhere, it looks for a way without it.
    ///
    /// The walker is then the one of the new map, with the same fights and looter. `enter` is called on each map that was
    /// entered. [`Ended::MapChanged`] if the party was sent away without a wipe.
    pub fn walk_to(
        &mut self,
        session: &Session,
        journey: &Journey,
        enter: &mut dyn FnMut(&MapState) -> Result<()>,
    ) -> Result<Ended> {
        let to = maps::without_festival(journey.to);
        let start = session.now();
        let mut closed: Vec<Connection> = Vec::new();
        let mut first_error = None;
        loop {
            let here = self.map.id;
            if maps::without_festival(here) == to {
                return Ok(Ended::Done);
            }
            if session.now().saturating_sub(start) >= journey.limit {
                session.warn(format!("Gave up the way to {}: the time is over", name(to)));
                return Ok(Ended::TimeLimit);
            }
            let mut me = None;
            let found = finish((|| {
                me = Some(self.on_map(session)?.me()?.position);
                Ok(Ended::Done)
            })())?;
            if found != Ended::Done {
                return Ok(found);
            }
            let Some(way) = connections::way(here, me, to, &closed) else {
                let unknown = || {
                    let (here, to) = (name(here), name(to));
                    Error::Failed(format!("no way on foot is known from {here} to {to}"))
                };
                return Err(first_error.unwrap_or_else(unknown));
            };
            let Some(next) = way.first() else {
                return Ok(Ended::Done);
            };
            let count = way.len();
            let (ahead, goal) = (name(next.to), name(to));
            session.info(format!("Going to {ahead}, {count} maps to {goal}"));
            match self.exit_anywhere(session, self.place_of(next)) {
                Ok(Ended::Done) => {}
                Ok(Ended::MapChanged) if self.was_wiped() => return Ok(Ended::PartyWiped),
                Ok(ended) => return Ok(ended),
                Err(Error::Failed(why)) => {
                    session.warn(format!("The exit to {ahead} is out of reach: {why}"));
                    closed.push(*next);
                    // The detours after it fail only because of this one
                    first_error.get_or_insert(Error::Failed(why));
                    continue;
                }
                Err(error) => return Err(error),
            }
            self.enter_next(session)?;
            enter(&self.map)?;
            let now = self.map.id;
            if maps::without_festival(now) != next.to {
                let now = name(now);
                session.warn(format!("That exit led to {now} instead of {ahead}"));
                closed.push(*next);
            }
        }
    }

    /// The exit as this map has it. A town can have it elsewhere during a festival.
    fn place_of(&self, next: &Connection) -> Position {
        if next.from == self.map.id {
            return next.at;
        }
        let exits = self.ground.closed_exits().iter().copied();
        let distance = |exit: &Position| exit.distance_to(next.at);
        let nearest = exits.min_by(|a, b| distance(a).total_cmp(&distance(b)));
        nearest.unwrap_or(next.at)
    }

    /// Becomes the walker of the map where the player is now.
    fn enter_next(&mut self, session: &Session) -> Result<()> {
        let mut next = Self::start(session)?;
        next.fights = self.fights.clone();
        next.looter = self.looter.take();
        *self = next;
        Ok(())
    }
}

fn name(map: MapId) -> String {
    match maps::display_name(map) {
        Some(name) => name.to_owned(),
        None => format!("map {}", map.0),
    }
}
