//! The ground that can be reached, as a plan needs it: what is seen from each place, and the ways between places.

use std::collections::HashMap;
use std::rc::Rc;

use super::grid::{CellId, WalkMap};
use super::search::{ACROSS, QUEUES, STEP, Search};

/// Ways from so many places are kept. Each takes about 100 KB.
const MOST_WAYS: usize = 700;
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
    /// The same for goals, by their cell and from how far away they are seen.
    around: HashMap<(CellId, u32), Rc<[u32]>>,
    steps: Steps,
    /// From each place, once somebody has asked.
    ways: Vec<Option<Box<Ways>>>,
    /// The memory of forgotten ones, for the next ones.
    spare: Vec<Ways>,
    /// The places from which there are some.
    with_ways: Vec<usize>,
    /// The places that the player walks over from one to another.
    legs: HashMap<(usize, usize), Rc<[u32]>>,
    /// How often all of these were forgotten.
    pub forgotten: usize,
    /// For all cells of the map: whether they are on the way that is looked at just now.
    on_chain: Vec<bool>,
    /// How much was looked at so far. Unlike time, it is the same on each computer.
    pub work: usize,
}

/// Where one can go on to from each place.
#[derive(Debug)]
struct Steps {
    /// Where those of each place begin. Those of the next one begin where they end.
    begins: Vec<u32>,
    /// With the length of the step, and what it costs.
    all: Vec<(u32, u8, u8)>,
}

/// The ways from one place to others. As with a [`Search`], they are only found as far as somebody asks.
#[derive(Debug)]
struct Ways {
    lengths: Vec<u16>,
    before: Vec<u32>,
    costs: Vec<u32>,
    queues: Vec<Vec<u32>>,
    waiting: usize,
    /// All that costs less has been looked at.
    cost: u32,
}

impl Known {
    pub fn new(ground: &WalkMap, search: &Search, cover: f32) -> Self {
        let cells = search.reached().to_vec();
        let mut places = vec![None; ground.cell_count()];
        for (place, cell) in cells.iter().enumerate() {
            places[cell.index()] = Some(place as u32);
        }
        let open = ground.open();
        let (mut begins, mut all) = (vec![0], Vec::new());
        for &cell in &cells {
            for step in open.steps(cell) {
                if let Some(place) = places[step.to.index()] {
                    all.push((place, step.length, step.cost));
                }
            }
            begins.push(all.len() as u32);
        }
        Self {
            changes: ground.changes(),
            cover,
            squares: cells.iter().map(|&it| open.column_and_row(it)).collect(),
            views: vec![None; cells.len()],
            around: HashMap::new(),
            steps: Steps { begins, all },
            ways: cells.iter().map(|_| None).collect(),
            spare: Vec::new(),
            with_ways: Vec::new(),
            cells,
            places,
            legs: HashMap::new(),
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
        view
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
        if self.ways[from].is_none() {
            self.work += WORK_OF_WAYS * self.cells.len();
            let spare = self.spare.pop();
            let mut ways = spare.unwrap_or_else(|| Ways::new(self.cells.len()));
            ways.begin_at(from);
            self.ways[from] = Some(Box::new(ways));
            self.with_ways.push(from);
        }
    }

    /// Length of the way from one place to another in parts of a square: see [`STEP`].
    pub fn length(&mut self, from: usize, to: usize) -> i64 {
        self.uses_ways(from);
        let ways = self.ways[from].as_mut();
        ways.map_or(Ways::FAR, |ways| ways.length_to(to, &self.steps))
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
            Some(ways) => ways.places_to(to, &self.steps),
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

    /// Forgets all ways but those from these places, if there are too many.
    pub fn forget_ways(&mut self, but: &[usize]) {
        if self.with_ways.len() > MOST_WAYS.max(2 * but.len()) {
            self.with_ways.retain(|place| {
                let stays = but.contains(place);
                if !stays {
                    self.spare
                        .extend(self.ways[*place].take().map(|ways| *ways));
                }
                stays
            });
        }
    }
}

impl Ways {
    const NOWHERE: u32 = u32::MAX;
    /// Length to a place to which no way leads.
    const FAR: i64 = 1 << 40;

    fn new(count: usize) -> Self {
        Self {
            lengths: vec![u16::MAX; count],
            before: vec![Self::NOWHERE; count],
            costs: vec![u32::MAX; count],
            queues: vec![Vec::new(); QUEUES],
            waiting: 0,
            cost: 0,
        }
    }

    /// Forgets all ways, and begins with those from here.
    fn begin_at(&mut self, start: usize) {
        self.lengths.fill(u16::MAX);
        self.before.fill(Self::NOWHERE);
        self.costs.fill(u32::MAX);
        self.queues.iter_mut().for_each(Vec::clear);
        self.costs[start] = 0;
        self.lengths[start] = 0;
        self.queues[0].push(start as u32);
        self.waiting = 1;
        self.cost = 0;
    }

    /// Finds the same way as [`WalkMap::search_from`], also among those of the same cost, only faster.
    fn find(&mut self, to: usize, steps: &Steps) {
        while self.costs[to] > self.cost && self.waiting > 0 {
            self.go_on(steps);
        }
    }

    /// Goes on from all places of the lowest cost.
    fn go_on(&mut self, steps: &Steps) {
        let cost = self.cost;
        let queue = cost as usize % QUEUES;
        let mut places = std::mem::take(&mut self.queues[queue]);
        self.waiting -= places.len();
        for from in places.drain(..) {
            let place = from as usize;
            // A cheaper way was found in the meantime
            if self.costs[place] != cost {
                continue;
            }
            let length = self.lengths[place];
            let beside = steps.begins[place] as usize..steps.begins[place + 1] as usize;
            for &(to, more_length, more) in &steps.all[beside] {
                let (to, cost) = (to as usize, cost + u32::from(more));
                if cost < self.costs[to] {
                    self.costs[to] = cost;
                    self.lengths[to] = length.saturating_add(more_length.into());
                    self.before[to] = from;
                    self.queues[cost as usize % QUEUES].push(to as u32);
                    self.waiting += 1;
                }
            }
        }
        // Keeps its memory
        self.queues[queue] = places;
        self.cost += 1;
    }

    fn length_to(&mut self, to: usize, steps: &Steps) -> i64 {
        self.find(to, steps);
        match self.lengths[to] {
            u16::MAX => Self::FAR,
            length => length.into(),
        }
    }

    /// The places on the way, both ends included, the last one first.
    fn places_to(&mut self, to: usize, steps: &Steps) -> Vec<usize> {
        self.find(to, steps);
        let places = std::iter::successors(Some(to), |&place| {
            let before = self.before[place];
            (before != Self::NOWHERE).then_some(before as usize)
        });
        places.collect()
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
}
