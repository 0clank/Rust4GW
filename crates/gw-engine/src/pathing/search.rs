//! Finding ways on a [`WalkMap`], and making few straight legs of them.

use std::collections::VecDeque;

use gw_core::Position;

use super::grid::{CellId, MAX_COST, WalkMap};

/// Longest straight leg of a way.
// Utils-Pathing.au3: PATHING_MAX_LEG
pub const MAX_LEG: f32 = 2_000.0;
/// So far apart are the points of a line that are looked up.
const LINE_STEP: f32 = 20.0;

/// All cells that can be reached from one, with the way there. Valid until the [`WalkMap`] changes.
#[derive(Clone, Debug)]
pub struct Search {
    /// For each cell the cost of walking there, and the cell before it.
    reached: Vec<Option<(u32, Option<CellId>)>>,
    order: Vec<CellId>,
}

/// A point to walk to in a straight line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waypoint {
    pub position: Position,
    pub plane: u32,
}

impl Search {
    // Utils-Pathing.au3: PathingIsReached
    pub fn is_reached(&self, cell: CellId) -> bool {
        self.place(cell).is_some()
    }

    /// The reached cells, the cheapest first. The first one is the start.
    pub fn reached(&self) -> &[CellId] {
        &self.order
    }

    /// Number of cells to walk through. Times [`WalkMap::square_size`], this is about the length of the way.
    // Utils-Pathing.au3: PathingStepsTo
    pub fn steps_to(&self, cell: CellId) -> Option<usize> {
        self.is_reached(cell).then(|| self.chain(cell).len() - 1)
    }

    /// The cell before this one on the way.
    pub(super) fn before(&self, cell: CellId) -> Option<CellId> {
        self.place(cell).and_then(|(_, before)| before)
    }

    /// What it costs to walk there. A cell at a wall counts up to four times.
    // Utils-Pathing.au3: $pathing_distance, which is one more
    pub fn cost_to(&self, cell: CellId) -> Option<u32> {
        self.place(cell).map(|(cost, _)| cost)
    }

    fn place(&self, cell: CellId) -> Option<(u32, Option<CellId>)> {
        self.reached.get(cell.index()).copied().flatten()
    }

    /// The cells from the start to this one. Only itself if it was not reached.
    fn chain(&self, to: CellId) -> Vec<CellId> {
        let before = |cell: &CellId| self.place(*cell).and_then(|(_, before)| before);
        let mut chain: Vec<CellId> = std::iter::successors(Some(to), before).collect();
        chain.reverse();
        chain
    }
}

impl WalkMap {
    /// Finds the cheapest ways from a cell to all others. Nothing is reached from one that cannot be walked on.
    // Utils-Pathing.au3: PathingSearchFrom
    pub fn search_from(&self, start: CellId) -> Search {
        let mut search = Search {
            reached: vec![None; self.cell_count()],
            order: Vec::new(),
        };
        if !self.is_walkable(start) {
            return search;
        }
        // One queue for each cost that can be open at the same time. Among ways of the same cost, the one found first counts
        let mut queues = [const { VecDeque::new() }; MAX_COST as usize + 1];
        let queue_of = |cost: u32| cost as usize % (MAX_COST as usize + 1);
        search.reached[start.index()] = Some((0, None));
        queues[0].push_back((0, start));
        let mut waiting = 1;
        let mut cost = 0;
        while waiting > 0 {
            while let Some((then, cell)) = queues[queue_of(cost)].pop_front() {
                waiting -= 1;
                // A cheaper way was found in the meantime
                if search.reached[cell.index()].is_none_or(|(now, _)| now != then) {
                    continue;
                }
                search.order.push(cell);
                for &next in self.links(cell) {
                    let next_cost = cost + u32::from(self.cell(next).cost);
                    let known = search.reached[next.index()];
                    if !self.is_walkable(next) || known.is_some_and(|(known, _)| known <= next_cost)
                    {
                        continue;
                    }
                    search.reached[next.index()] = Some((next_cost, Some(cell)));
                    queues[queue_of(next_cost)].push_back((next_cost, next));
                    waiting += 1;
                }
            }
            cost += 1;
        }
        search
    }

    /// The reached cell nearest to a point in a straight line, if one is closer than `range`.
    // CampaignStory.au3: CampaignStoryNearestReached
    pub fn nearest_reached(&self, search: &Search, to: Position, range: f32) -> Option<CellId> {
        let cells = search.reached().iter();
        let distances = cells.map(|&cell| (cell, self.center(cell).distance_to(to)));
        distances
            .filter(|(_, distance)| *distance < range)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(cell, _)| cell)
    }

    /// The way from the start of a search to a reached cell, without the start. Empty if it was not reached.
    ///
    /// Each leg stays on one plane, except those from one plane to another, and is not longer than [`MAX_LEG`].
    // Utils-Pathing.au3: PathingPathTo
    pub fn way_to(&self, search: &Search, to: CellId) -> Vec<Waypoint> {
        if !search.is_reached(to) {
            return Vec::new();
        }
        let chain = search.chain(to);
        let waypoint = |cell| Waypoint {
            position: self.point(cell),
            plane: self.plane(cell),
        };
        if chain.len() < 2 {
            return vec![waypoint(to)];
        }
        let mut on_chain = vec![false; self.cell_count()];
        for cell in &chain {
            if let Some(is_on_chain) = on_chain.get_mut(cell.index()) {
                *is_on_chain = true;
            }
        }

        // Each time to the furthest cell of the chain to which the ground is open
        let longest = f64::from(MAX_LEG) / self.size;
        let mut way = Vec::new();
        let mut from = 0;
        while from + 1 < chain.len() {
            let mut furthest = from + 1;
            while let Some(&next) = chain.get(furthest + 1)
                && self.squares_between(chain[from], next) <= longest
                && self.is_line_open(chain[from], next, &on_chain)
            {
                furthest += 1;
            }
            way.push(waypoint(chain[furthest]));
            from = furthest;
        }
        self.without_doubtful(chain[0], way)
    }

    /// Leaves out waypoints with ground of another plane at the same point: the game would go to the lower one. They stay where
    /// the straight line past them leaves the plane or is longer than [`MAX_LEG`], and at the end of the way.
    fn without_doubtful(&self, from: CellId, way: Vec<Waypoint>) -> Vec<Waypoint> {
        let mut last = Waypoint {
            position: self.point(from),
            plane: self.plane(from),
        };
        let mut clear = Vec::new();
        for (index, waypoint) in way.iter().enumerate() {
            if self.is_doubtful(waypoint.position, waypoint.plane)
                && let Some(next) = way.get(index + 1)
                && last.position.distance_to(next.position) <= MAX_LEG
                && self.is_straight(last, *next, waypoint.plane)
            {
                continue;
            }
            last = *waypoint;
            clear.push(*waypoint);
        }
        clear
    }

    /// Whether a straight line goes over a plane without leaving it. If it begins or ends on another one, it crosses that ground
    /// before or after.
    fn is_straight(&self, from: Waypoint, to: Waypoint, plane: u32) -> bool {
        let (start, end) = (from.position, to.position);
        let steps = (start.distance_to(end) / LINE_STEP).ceil().max(1.0);
        let points = (0..=steps as u32).map(|step| {
            let part = step as f32 / steps;
            let x = f64::from(start.x + (end.x - start.x) * part);
            let y = f64::from(start.y + (end.y - start.y) * part);
            let is_ground = self.pieces.has_other_plane(x, y, plane);
            (self.pieces.has_plane(x, y, plane), is_ground)
        });
        let points: Vec<(bool, bool)> = points.collect();
        let first = points.iter().position(|(is_on, _)| *is_on);
        let last = points.iter().rposition(|(is_on, _)| *is_on);
        let (Some(first), Some(last)) = (first, last) else {
            return false;
        };
        (first == 0 || from.plane != plane)
            && (last + 1 == points.len() || to.plane != plane)
            && points[first..=last].iter().all(|(is_on, _)| *is_on)
            && points.iter().all(|(is_on, is_ground)| *is_on || *is_ground)
    }

    /// Whether the game would go to another plane, if it is told to walk to this point.
    pub(crate) fn is_doubtful(&self, at: Position, plane: u32) -> bool {
        plane != 0
            && self
                .pieces
                .has_other_plane(f64::from(at.x), f64::from(at.y), plane)
    }

    /// Whether the straight line between two cells stays on linked walkable cells of one plane. Cells at a wall only count if
    /// they are on the chain, or next to either end.
    // Utils-Pathing.au3: PathingIsLineWalkable
    fn is_line_open(&self, from: CellId, to: CellId, on_chain: &[bool]) -> bool {
        if self.plane(from) != self.plane(to) {
            return false;
        }
        let (column, row) = self.column_and_row(self.cell(from).square);
        let (last_column, last_row) = self.column_and_row(self.cell(to).square);
        let (columns, rows) = (last_column.abs_diff(column), last_row.abs_diff(row));
        let (mut column, mut row) = (column as i64, row as i64);
        let right = (last_column as i64 - column).signum();
        let up = (last_row as i64 - row).signum();
        let (mut across, mut along) = (0, 0);
        let mut cell = from;
        while across < columns || along < rows {
            // To the side whose line the way crosses first
            let is_sideways = along >= rows
                || (across < columns && (2 * across + 1) * rows < (2 * along + 1) * columns);
            if is_sideways {
                column += right;
                across += 1;
            } else {
                row += up;
                along += 1;
            }
            let Some(next) = self.linked_at(cell, column, row) else {
                return false;
            };
            cell = next;
            let steps = across + along;
            let is_at_end = steps <= 1 || steps + 1 >= columns + rows;
            if self.cell(cell).edge && !on_chain[cell.index()] && !is_at_end {
                return false;
            }
        }
        cell == to
    }

    /// The walkable cell of a square that is linked to another cell and on its plane.
    // Utils-Pathing.au3: PathingLinkedCellOn
    fn linked_at(&self, from: CellId, column: i64, row: i64) -> Option<CellId> {
        let square = self.square_at(column, row)?;
        let mut links = self.links(from).iter().copied();
        links.find(|&cell| {
            let place = self.cell(cell);
            place.square == square && place.plane == self.plane(from) && self.is_walkable(cell)
        })
    }
}
