//! A short way through a map on which everything is seen that was not seen yet.

use super::grid::{CellId, WalkMap};
use super::known::Known;
use super::plan::{Effort, Plan, Random};
use super::search::Search;

/// For the first plan of a map. On a big one that takes 1 to 2 seconds.
const AT_FIRST: Effort = Effort {
    tries: 15,
    work: 1_000_000_000,
};
/// Each time it goes on. Less than 0.1 seconds.
const LATER: Effort = Effort {
    tries: 1,
    work: 40_000_000,
};

/// Something else than ground to go to, such as a foe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Goal {
    pub at: CellId,
    /// The player has to come this near, to a place that is not behind a wall.
    pub reach: f32,
}

/// The next place to go to.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stop {
    pub at: CellId,
    /// To be walked through before. Nothing is seen on the way to them that is not seen later too.
    pub via: Vec<CellId>,
    /// What has to be seen before the player can go on. All else is also seen later on the way.
    pub sees: Vec<CellId>,
    /// The same for the goals: which of those that the plan was made for.
    pub goals: Vec<usize>,
    /// All goals that are reached until then.
    pub passes: Vec<usize>,
}

/// The stops that are left, in their order.
#[derive(Debug, Default)]
pub(crate) struct Tour {
    stops: Vec<CellId>,
    known: Option<Known>,
    random: Random,
}

impl Tour {
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// Plans the way from the start of a search to all goals and through all reached cells that are open, and gives its first
    /// stop. A cell is seen from those around it up to `cover` away, also in passing. `None` if there is nothing to see.
    ///
    /// The last plan stays unless there is a shorter one, so the player does not turn back and forth between two.
    pub fn next(
        &mut self,
        ground: &WalkMap,
        search: &Search,
        is_open: impl Fn(CellId) -> bool,
        cover: f32,
        goals: &[Goal],
    ) -> Option<Stop> {
        let fits = |known: &Known| known.fits(ground, search, cover);
        if !self.known.as_ref().is_some_and(fits) {
            self.known = Some(Known::new(ground, search, cover));
        }
        let known = self.known.as_mut()?;
        let start = known.place(*search.reached().first()?)?;
        let stops = self.stops.iter().filter_map(|stop| known.place(*stop));
        let stops: Vec<usize> = stops.collect();
        let effort = match stops.is_empty() {
            true => AT_FIRST,
            false => LATER,
        };
        let open = known.cells.iter().map(|cell| is_open(*cell)).collect();
        let random = &mut self.random;
        let mut plan = Plan::new(ground, known, start, open, goals, stops, random);
        plan.improve(effort, random);
        let first = plan.first();
        self.stops = plan.into_stops();
        first
    }
}

#[cfg(test)]
mod tests {
    use gw_core::{Edge, Position, Trapezoid, Walkable};

    use super::*;

    /// A street, one square high.
    fn street(squares: usize) -> WalkMap {
        let edge = |y| Edge {
            y,
            left: 0.0,
            right: 200.0 * squares as f32,
        };
        WalkMap::new(&Walkable {
            trapezoids: vec![Trapezoid {
                plane: 0,
                top: edge(200.0),
                bottom: edge(0.0),
            }],
            ..Walkable::default()
        })
    }

    fn cell(ground: &WalkMap, square: usize) -> CellId {
        let at = Position::new(200.0 * square as f32 + 100.0, 100.0);
        ground.cell_at(at, 0).unwrap()
    }

    #[test]
    fn what_is_only_seen_from_the_start_ends_the_plan_there() {
        let ground = street(5);
        let start = cell(&ground, 2);
        let search = ground.search_from(start);
        let goal = Goal {
            at: start,
            reach: 100.0,
        };
        let stop = Tour::default().next(&ground, &search, |_| false, 800.0, &[goal]);
        let stop = stop.unwrap();
        assert_eq!((stop.at, stop.goals, stop.sees), (start, vec![0], vec![]));
    }

    #[test]
    fn a_goal_that_is_passed_again_later_does_not_hold_the_player_up() {
        // Both ends have to be seen from 400 away, and the left one is nearer. The goal is between the start and that end
        let ground = street(40);
        let search = ground.search_from(cell(&ground, 10));
        let ends = [cell(&ground, 0), cell(&ground, 39)];
        let goal = Goal {
            at: cell(&ground, 6),
            reach: 100.0,
        };
        let is_open = |cell| ends.contains(&cell);
        let stop = Tour::default().next(&ground, &search, is_open, 400.0, &[goal]);
        let stop = stop.unwrap();
        assert_eq!(stop.at, cell(&ground, 2));
        assert_eq!(
            (stop.sees, stop.goals, stop.passes),
            (vec![ends[0]], vec![], vec![0])
        );
    }

    #[test]
    fn a_goal_that_cannot_be_reached_is_left_out() {
        let mut ground = street(5);
        ground.block(cell(&ground, 2));
        let search = ground.search_from(cell(&ground, 0));
        let beyond = Goal {
            at: cell(&ground, 4),
            reach: 100.0,
        };
        let next = Tour::default().next(&ground, &search, |_| false, 800.0, &[beyond]);
        assert_eq!(next, None);
    }
}
