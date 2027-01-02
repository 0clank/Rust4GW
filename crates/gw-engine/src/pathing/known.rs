//! The ground that can be reached, as a plan needs it: what is seen from each place, and the ways between places.

use std::rc::Rc;

use gw_core::quick::QuickMap;

use super::grid::{CellId, WalkMap};
use super::search::{ACROSS, STEP, Search};
use super::ways::{Queues, Spots, Ways};

/// Ways from so many places count as known. Those from others count as work again, see [`Known::work`].
const MOST_WAYS: usize = 700;
/// Ways are kept until all together lead to so many places, which takes 4 bytes for each. The ones that count as known are never given up.
const MOST_KEPT: usize = 16_000_000;
/// What is around so many goals is kept.
const MOST_AROUND: usize = 10_000;
/// The same for legs, which are small.
const MOST_LEGS: usize = 50_000;
/// Finding all ways from a place takes about as long as looking at so many cells for each place.
const WORK_OF_WAYS: usize = 25;
/// The same for each place on a leg.
const WORK_OF_LEGS: usize = 50;

/// The cells to which a way leads, numbered one after the other, because most squares of a map are walls.
#[derive(Debug)]
pub(super) struct Known {
    changes: u32,
    pub cover: f32,
    pub cells: Vec<CellId>,
    /// For all cells of the map.
    places: Vec<Option<u32>>,
    /// Column and row of each place.
    squares: Vec<(u32, u32)>,
    /// What is seen from each place, once somebody has asked.
    views: Vec<Option<Rc<[u32]>>>,
    /// How much that is, or [`Self::UNKNOWN`].
    view_counts: Vec<u32>,
    /// The same for goals, by their cell and from how far away they are seen.
    around: QuickMap<(CellId, u32), Rc<[u32]>>,
    spots: Spots,
    queues: Queues,
    /// From each place, once somebody has asked.
    ways: Vec<Option<Box<Ways>>>,
    /// The places from which there are some,
    with_ways: Vec<usize>,
    /// those of them that count as known, and whether each place is one of them.
    known_ways: Vec<usize>,
    is_known: Vec<bool>,
    /// The memory of some that were given up.
    spare: Vec<Ways>,
    /// The places that the player walks over from one to another.
    legs: QuickMap<(usize, usize), Rc<[u32]>>,
    /// How often all of these were forgotten.
    pub forgotten: usize,
    /// For all cells of the map: whether they are on the way that is looked at just now.
    on_chain: Vec<bool>,
    /// How much was looked at so far. Unlike time, it is the same on each computer.
    pub work: usize,
}

impl Known {
    const UNKNOWN: u32 = u32::MAX;

    pub fn new(ground: &WalkMap, search: &Search, cover: f32) -> Self {
        let cells = search.reached().to_vec();
        let mut places = vec![None; ground.cell_count()];
        for (place, cell) in cells.iter().enumerate() {
            places[cell.index()] = Some(place as u32);
        }
        let open = ground.open();
        Self {
            changes: ground.changes(),
            cover,
            squares: cells.iter().map(|&it| open.column_and_row(it)).collect(),
            views: vec![None; cells.len()],
            view_counts: vec![Self::UNKNOWN; cells.len()],
            around: QuickMap::default(),
            spots: Spots::new(&open, &cells, &places),
            queues: Queues::new(),
            ways: cells.iter().map(|_| None).collect(),
            with_ways: Vec::new(),
            known_ways: Vec::new(),
            is_known: vec![false; cells.len()],
            spare: Vec::new(),
            cells,
            places,
            legs: QuickMap::default(),
            forgotten: 0,
            on_chain: vec![false; ground.cell_count()],
            work: 0,
        }
    }

    /// Whether it is still true, and goes for this search too.
    pub fn fits(&self, ground: &WalkMap, search: &Search, cover: f32) -> bool {
        let start = search.reached().first();
        self.changes == ground.changes()
            && self.cover == cover
            && self.cells.len() == search.reached().len()
            && start.is_some_and(|start| self.place(*start).is_some())
    }

    pub fn place(&self, cell: CellId) -> Option<usize> {
        let place = self.places.get(cell.index()).copied().flatten();
        place.map(|place| place as usize)
    }

    pub fn view(&mut self, ground: &WalkMap, place: usize) -> Rc<[u32]> {
        if let Some(view) = &self.views[place] {
            return view.clone();
        }
        let view = self.view_within(ground, self.cells[place], self.cover);
        self.views[place] = Some(view.clone());
        self.view_counts[place] = view.len() as u32;
        view
    }

    /// How many places are seen from one.
    pub fn view_count(&mut self, ground: &WalkMap, place: usize) -> usize {
        match self.view_counts[place] {
            Self::UNKNOWN => self.view(ground, place).len(),
            count => count as usize,
        }
    }

    /// The places from which something in a cell is seen by somebody who sees so far.
    pub fn around(&mut self, ground: &WalkMap, cell: CellId, reach: f32) -> Rc<[u32]> {
        let key = (cell, reach.to_bits());
        if let Some(around) = self.around.get(&key) {
            return around.clone();
        }
        let around = self.view_within(ground, cell, reach);
        if self.around.len() >= MOST_AROUND {
            self.around.clear();
        }
        self.around.insert(key, around.clone());
        around
    }

    fn view_within(&self, ground: &WalkMap, cell: CellId, cover: f32) -> Rc<[u32]> {
        let cells = ground.cells_seen_from(cell, cover).into_iter();
        let places = cells.filter_map(|cell| self.place(cell));
        places.map(|place| place as u32).collect()
    }

    /// To be called before the ways from a place are used, because that is counted as work.
    pub fn uses_ways(&mut self, from: usize) {
        if self.is_known[from] {
            return;
        }
        self.work += WORK_OF_WAYS * self.cells.len();
        self.is_known[from] = true;
        self.known_ways.push(from);
        if self.ways[from].is_none() {
            let mut ways = self.spare.pop().unwrap_or_default();
            ways.begin_at(from, &self.spots);
            self.ways[from] = Some(Box::new(ways));
            self.with_ways.push(from);
        }
    }

    /// Length of the way from one place to another in parts of a square: see [`STEP`].
    pub fn length(&mut self, from: usize, to: usize) -> i64 {
        self.uses_ways(from);
        let ways = self.ways[from].as_mut();
        ways.map_or(Ways::FAR, |ways| {
            ways.length_to(to, &self.spots, &mut self.queues)
        })
    }

    /// The way is at least this long, because it would be if there were no walls.
    pub fn least_length(&self, from: usize, to: usize) -> i64 {
        let ((column, row), (last_column, last_row)) = (self.squares[from], self.squares[to]);
        let (columns, rows) = (column.abs_diff(last_column), row.abs_diff(last_row));
        let across = columns.min(rows);
        (ACROSS * across + STEP * (columns.max(rows) - across)).into()
    }

    /// The places over which the player walks from one to another, as [`WalkMap::way_to`] leads it: in straight lines and not from
    /// square to square. Without the first one, unless it is the last one too.
    pub fn leg(&mut self, ground: &WalkMap, from: usize, to: usize) -> Rc<[u32]> {
        if let Some(leg) = self.legs.get(&(from, to)) {
            return leg.clone();
        }
        self.uses_ways(from);
        let places = match &mut self.ways[from] {
            Some(ways) => ways.places_to(to, &self.spots, &mut self.queues),
            None => Vec::new(),
        };
        let mut chain: Vec<CellId> = places.into_iter().map(|place| self.cells[place]).collect();
        chain.reverse();
        for cell in &chain {
            self.on_chain[cell.index()] = true;
        }
        let mut passed = Vec::new();
        ground.straighten(&chain, &self.on_chain, |from, to| {
            let before = passed.len();
            if !ground.walk_line(from, to, &self.on_chain, |cell| passed.push(cell)) {
                // From one level to another
                passed.truncate(before);
                passed.push(to);
            }
        });
        for cell in &chain {
            self.on_chain[cell.index()] = false;
        }
        if from == to {
            passed.push(self.cells[to]);
        }
        self.work += WORK_OF_LEGS * passed.len();
        let places = passed.into_iter().filter_map(|cell| self.place(cell));
        let leg: Rc<[u32]> = places.map(|place| place as u32).collect();
        if self.legs.len() >= MOST_LEGS {
            self.legs.clear();
            self.forgotten += 1;
        }
        self.legs.insert((from, to), leg.clone());
        leg
    }

    /// No ways count as known but those from these places, if there are too many.
    pub fn forget_ways(&mut self, but: &[usize]) {
        if self.known_ways.len() <= MOST_WAYS.max(2 * but.len()) {
            return;
        }
        let is_known = &mut self.is_known;
        self.known_ways.retain(|place| {
            is_known[*place] = but.contains(place);
            is_known[*place]
        });
        // They are the same when somebody asks for them again, so most of them stay as long as there is room
        if self.with_ways.len() * self.cells.len() > MOST_KEPT {
            let (ways, spare) = (&mut self.ways, &mut self.spare);
            self.with_ways.retain(|place| {
                if !is_known[*place] {
                    spare.extend(ways[*place].take().map(|it| *it));
                }
                is_known[*place]
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use gw_core::{Edge, Position, Trapezoid, Walkable};

    use super::*;

    /// A field with slanted sides, and a wall in it that leaves a gap at one end.
    fn field() -> WalkMap {
        let edge = |y, left, right| Edge { y, left, right };
        let mut ground = WalkMap::new(&Walkable {
            trapezoids: vec![Trapezoid {
                plane: 0,
                top: edge(3_000.0, 900.0, 2_300.0),
                bottom: edge(0.0, 0.0, 3_000.0),
            }],
            ..Walkable::default()
        });
        for square in 0..11 {
            let at = Position::new(200.0 * square as f32 + 100.0, 1_100.0);
            if let Some(cell) = ground.cell_at(at, 0) {
                ground.block(cell);
            }
        }
        ground
    }

    #[test]
    fn ways_are_as_long_as_those_of_a_search_and_never_shorter_than_expected() {
        let ground = field();
        let start = ground.cell_at(Position::new(1_500.0, 100.0), 0).unwrap();
        let mut known = Known::new(&ground, &ground.search_from(start), 800.0);
        let mut longer = 0;
        for from in 0..known.cells.len() {
            let search = ground.search_from(known.cells[from]);
            for to in 0..known.cells.len() {
                let length = known.length(from, to);
                let expected = search.length_to(known.cells[to]).unwrap();
                assert_eq!(length as f32 / STEP as f32 * 200.0, expected);
                let least = known.least_length(from, to);
                assert!(least <= length, "{least} from {from} to {to} but {length}");
                longer += usize::from(least < length);
            }
        }
        // Around the wall
        assert!(longer > 0);
    }

    /// Many ways cost the same, and another one of them would change the whole run.
    #[test]
    fn ways_lead_over_the_same_cells_as_those_of_a_search() {
        let edge = |y| Edge {
            y,
            left: 0.0,
            right: 12_000.0,
        };
        let mut ground = WalkMap::new(&Walkable {
            trapezoids: vec![Trapezoid {
                plane: 0,
                top: edge(10_000.0),
                bottom: edge(0.0),
            }],
            ..Walkable::default()
        });
        let cell_at = |ground: &WalkMap, column: u32, row: u32| {
            let at = Position::new(200.0 * column as f32 + 100.0, 200.0 * row as f32 + 100.0);
            ground.cell_at(at, 0).unwrap()
        };
        // Rocks all over it, and walls with gaps
        for (row, column) in (0..50).flat_map(|row| (0..60).map(move |column| (row, column))) {
            let is_rock = (7 * column + 11 * row) % 23 == 0;
            let is_wall = row % 12 == 6 && (column + row) % 17 > 2;
            if is_rock || is_wall {
                ground.block(cell_at(&ground, column, row));
            }
        }
        let start = ground.search_from(cell_at(&ground, 1, 1));
        let Known {
            cells,
            spots,
            mut queues,
            ..
        } = Known::new(&ground, &start, 800.0);
        // Otherwise all ways are found at the first question, and it never has to go on later
        assert!(cells.len() > 2_000);
        // One after the other in the same memory. The nearest places come first
        let mut ways = Ways::default();
        for from in (0..cells.len()).step_by(499) {
            ways.begin_at(from, &spots);
            let search = ground.search_from(cells[from]);
            for to in search.reached() {
                let to = cells.iter().position(|it| it == to).unwrap();
                let places = ways.places_to(to, &spots, &mut queues);
                let way: Vec<_> = places.iter().rev().map(|it| cells[*it]).collect();
                assert_eq!(way, search.chain(cells[to]), "{from} to {to}");
            }
        }
    }
}
