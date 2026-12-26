//! Finding ways on a [`WalkMap`], and making few straight legs of them.

use std::cell::{OnceCell, Ref, RefCell};
use std::sync::Arc;

use gw_core::Position;

use super::grid::{CellId, MAX_COST, WalkMap};

/// Longest straight leg of a way.
// Utils-Pathing.au3: PATHING_MAX_LEG
pub const MAX_LEG: f32 = 2_000.0;
/// So far apart are the points of a line that are looked up.
const LINE_STEP: f32 = 20.0;

/// All cells that can be reached from one, with the way there. It stands for the [`WalkMap`] as it was when the search began.
///
/// Most ways are short and most maps are big, so it only goes as far as somebody asks.
#[derive(Clone, Debug)]
pub struct Search {
    ground: Arc<Open>,
    found: RefCell<Found>,
    /// All cells, once somebody has asked for them.
    all: OnceCell<Vec<CellId>>,
}

/// The cells that can be walked on, and those one can walk to from each, with what that costs.
#[derive(Debug, Default)]
pub(super) struct Open {
    /// Where the links of each cell begin. Those of the next one begin where they end.
    begins: Vec<u32>,
    links: Vec<(CellId, u8)>,
    /// Column and row of each cell.
    squares: Vec<(u32, u32)>,
}

/// How far a [`Search`] has come.
#[derive(Clone, Debug)]
struct Found {
    places: Vec<Place>,
    order: Vec<CellId>,
    /// One for each cost that can be open at the same time. Among ways of the same cost, the one found first counts.
    queues: [Vec<CellId>; MAX_COST as usize + 1],
    waiting: usize,
    /// All that costs less has been looked at. So up to this, there are no cheaper ways than those found.
    cost: u32,
}

#[derive(Clone, Copy, Debug)]
struct Place {
    cost: u32,
    /// The cell before it.
    before: Option<CellId>,
}

/// A point to walk to in a straight line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waypoint {
    pub position: Position,
    pub plane: u32,
}

impl Open {
    pub fn new(ground: &WalkMap) -> Self {
        let mut open = Self::default();
        for cell in ground.all_cells() {
            open.begins.push(open.links.len() as u32);
            let (column, row) = ground.column_and_row(ground.cell(cell).square);
            open.squares.push((column as u32, row as u32));
            if !ground.is_walkable(cell) {
                continue;
            }
            let links = ground.links(cell).iter().copied();
            let links = links.filter(|&next| ground.is_walkable(next));
            open.links
                .extend(links.map(|next| (next, ground.cell(next).cost)));
        }
        open.begins.push(open.links.len() as u32);
        open
    }

    pub fn column_and_row(&self, cell: CellId) -> (u32, u32) {
        self.squares.get(cell.index()).copied().unwrap_or_default()
    }

    pub fn links(&self, cell: CellId) -> &[(CellId, u8)] {
        let ends = self.begins.get(cell.index()..cell.index() + 2);
        match ends {
            Some(&[from, to]) => &self.links[from as usize..to as usize],
            _ => &[],
        }
    }
}

impl Place {
    const NOT_REACHED: Self = Self {
        cost: u32::MAX,
        before: None,
    };
}

impl Found {
    fn place(&self, cell: CellId) -> Place {
        let place = self.places.get(cell.index()).copied();
        place.unwrap_or(Place::NOT_REACHED)
    }

    fn reach(&mut self, cell: CellId, place: Place) {
        self.places[cell.index()] = place;
        self.queues[place.cost as usize % (MAX_COST as usize + 1)].push(cell);
        self.waiting += 1;
    }

    /// Goes on from all cells of the lowest cost. False if everything was found.
    fn go_on(&mut self, ground: &Open) -> bool {
        if self.waiting == 0 {
            return false;
        }
        let cost = self.cost;
        let queue = cost as usize % (MAX_COST as usize + 1);
        let mut cells = std::mem::take(&mut self.queues[queue]);
        self.waiting -= cells.len();
        for cell in cells.drain(..) {
            // A cheaper way was found in the meantime
            if self.places[cell.index()].cost != cost {
                continue;
            }
            self.order.push(cell);
            for &(next, more) in ground.links(cell) {
                let place = Place {
                    cost: cost + u32::from(more),
                    before: Some(cell),
                };
                if place.cost < self.places[next.index()].cost {
                    self.reach(next, place);
                }
            }
        }
        // Keeps its memory
        self.queues[queue] = cells;
        self.cost += 1;
        true
    }
}

impl Search {
    // Utils-Pathing.au3: PathingIsReached
    pub fn is_reached(&self, cell: CellId) -> bool {
        let is_found = |found: &Found| found.place(cell).cost != u32::MAX;
        is_found(&self.found_until(is_found))
    }

    /// The reached cells, the cheapest first. The first one is the start.
    pub fn reached(&self) -> &[CellId] {
        self.all.get_or_init(|| {
            drop(self.found_until(|_| false));
            std::mem::take(&mut self.found.borrow_mut().order)
        })
    }

    /// Number of cells to walk through. Times [`WalkMap::square_size`], this is about the length of the way.
    // Utils-Pathing.au3: PathingStepsTo
    pub fn steps_to(&self, cell: CellId) -> Option<usize> {
        self.place(cell).map(|_| self.chain(cell).len() - 1)
    }

    /// The cell before this one on the way.
    pub(super) fn before(&self, cell: CellId) -> Option<CellId> {
        self.place(cell).and_then(|place| place.before)
    }

    /// What it costs to walk there. A cell at a wall counts up to four times.
    // Utils-Pathing.au3: $pathing_distance, which is one more
    pub fn cost_to(&self, cell: CellId) -> Option<u32> {
        self.place(cell).map(|place| place.cost)
    }

    fn place(&self, cell: CellId) -> Option<Place> {
        let is_final = |found: &Found| found.place(cell).cost <= found.cost;
        let place = self.found_until(is_final).place(cell);
        (place.cost != u32::MAX).then_some(place)
    }

    /// Goes on until this is found, or until there is nothing more.
    fn found_until(&self, is_found: impl Fn(&Found) -> bool) -> Ref<'_, Found> {
        let found = self.found.borrow();
        if found.waiting == 0 || is_found(&found) {
            return found;
        }
        drop(found);
        let mut found = self.found.borrow_mut();
        while !is_found(&found) && found.go_on(&self.ground) {}
        drop(found);
        self.found.borrow()
    }

    /// The cells from the start to this one. Only itself if it was not reached.
    fn chain(&self, to: CellId) -> Vec<CellId> {
        let is_final = |found: &Found| found.place(to).cost <= found.cost;
        let found = self.found_until(is_final);
        let before = |cell: &CellId| found.place(*cell).before;
        let mut chain: Vec<CellId> = std::iter::successors(Some(to), before).collect();
        chain.reverse();
        chain
    }
}

impl WalkMap {
    /// Finds the cheapest ways from a cell to all others. Nothing is reached from one that cannot be walked on.
    // Utils-Pathing.au3: PathingSearchFrom
    pub fn search_from(&self, start: CellId) -> Search {
        let mut found = Found {
            places: vec![Place::NOT_REACHED; self.cell_count()],
            order: Vec::new(),
            queues: Default::default(),
            waiting: 0,
            cost: 0,
        };
        if self.is_walkable(start) {
            let place = Place {
                cost: 0,
                before: None,
            };
            found.reach(start, place);
        }
        Search {
            ground: self.open(),
            found: RefCell::new(found),
            all: OnceCell::new(),
        }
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
