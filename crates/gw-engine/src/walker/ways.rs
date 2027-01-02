//! How far it is on foot to a foe, which can stand behind a wall.

use std::cell::RefCell;

use gw_core::{Agent, Position};

use super::Walker;
use crate::pathing::Search;

/// The ways from a place count until the player is this far away from it.
const GONE_ON: f32 = 100.0;
/// A foe to which the way is so much longer than the straight line stands behind something. The player would run around it, and maybe into
/// others.
const DETOUR: f32 = 1_500.0;

/// The ways from where the player was a moment ago.
#[derive(Debug, Default)]
pub(super) struct Ways(RefCell<Option<Known>>);

#[derive(Debug)]
struct Known {
    from: (Position, u32),
    changes: u32,
    search: Search,
}

impl Walker {
    /// How long the way on foot to a foe is. `None` if none is known.
    pub(super) fn way_to(&self, me: &Agent, foe: &Agent) -> Option<f32> {
        let changes = self.ground.changes();
        let mut known = self.ways.0.borrow_mut();
        let still_counts = |known: &Known| {
            let (at, plane) = known.from;
            known.changes == changes && plane == me.plane && at.distance_to(me.position) <= GONE_ON
        };
        if !known.as_ref().is_some_and(still_counts) {
            *known = self.search_from(me).map(|search| Known {
                from: (me.position, me.plane),
                changes,
                search,
            });
        }
        let search = &known.as_ref()?.search;
        search.length_to(self.cell_near(search, foe)?)
    }

    /// Whether the player can only get to a foe around something that is between them.
    pub(super) fn is_behind_wall(&self, me: &Agent, foe: &Agent) -> bool {
        let way = self.way_to(me, foe);
        way.is_some_and(|way| way > foe.distance_to(me) + DETOUR)
    }
}
