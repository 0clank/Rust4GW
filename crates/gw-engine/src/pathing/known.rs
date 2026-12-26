//! The ground that can be reached, as a plan needs it: what is seen from each place, and the ways between places.

use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use super::grid::{CellId, WalkMap};
use super::search::{QUEUES, Search};

/// Ways from so many places are kept. Each takes about 100 KB.
const MOST_WAYS: usize = 700;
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
    /// What is seen from each place, once somebody has asked.
    views: Vec<Option<Rc<[u32]>>>,
    /// Where the places beside each one begin in `beside`.
    begins: Vec<u32>,
    /// With the length of the step, and what it costs.
    beside: Vec<(u32, u8, u8)>,
    ways: HashMap<usize, Rc<Ways>>,
    /// The places that the player walks over from one to another.
    legs: HashMap<(usize, usize), Rc<[u32]>>,
    /// For all cells of the map: whether they are on the way that is looked at just now.
    on_chain: Vec<bool>,
    /// How much was looked at so far. Unlike time, it is the same on each computer.
    pub work: usize,
}

/// The ways from one place to all others.
#[derive(Debug)]
pub(super) struct Ways {
    steps: Vec<u16>,
    before: Vec<u32>,
}

impl Known {
    pub fn new(ground: &WalkMap, search: &Search, cover: f32) -> Self {
        let cells = search.reached().to_vec();
        let mut places = vec![None; ground.cell_count()];
        for (place, cell) in cells.iter().enumerate() {
            places[cell.index()] = Some(place as u32);
        }
        let open = ground.open();
        let (mut begins, mut beside) = (vec![0], Vec::new());
        for &cell in &cells {
            for step in open.steps(cell) {
                if let Some(place) = places[step.to.index()] {
                    beside.push((place, step.length, step.cost));
                }
            }
            begins.push(beside.len() as u32);
        }
        Self {
            changes: ground.changes(),
            cover,
            views: vec![None; cells.len()],
            cells,
            places,
            begins,
            beside,
            ways: HashMap::new(),
            legs: HashMap::new(),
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

    /// The places that are seen from a cell by somebody who sees so far.
    pub fn view_within(&self, ground: &WalkMap, cell: CellId, cover: f32) -> Rc<[u32]> {
        let cells = ground.cells_seen_from(cell, cover).into_iter();
        let places = cells.filter_map(|cell| self.place(cell));
        places.map(|place| place as u32).collect()
    }

    pub fn ways(&mut self, from: usize) -> Rc<Ways> {
        if let Some(ways) = self.ways.get(&from) {
            return ways.clone();
        }
        self.work += WORK_OF_WAYS * self.cells.len();
        let ways = Rc::new(self.find_ways(from));
        self.ways.insert(from, ways.clone());
        ways
    }

    /// The places over which the player walks from one to another, as [`WalkMap::way_to`] leads it: in straight lines and not from
    /// square to square. Without the first one, unless it is the last one too.
    pub fn leg(&mut self, ground: &WalkMap, from: usize, to: usize) -> Rc<[u32]> {
        if let Some(leg) = self.legs.get(&(from, to)) {
            return leg.clone();
        }
        let places = self.ways(from).places_to(to);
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
        }
        self.legs.insert((from, to), leg.clone());
        leg
    }

    /// Forgets all ways but those from these places, if there are too many.
    pub fn forget_ways(&mut self, but: &[usize]) {
        if self.ways.len() > MOST_WAYS.max(2 * but.len()) {
            self.ways.retain(|place, _| but.contains(place));
        }
    }

    /// The same ways as [`WalkMap::search_from`] finds, also among those of the same cost, only faster.
    fn find_ways(&self, start: usize) -> Ways {
        let count = self.cells.len();
        let mut ways = Ways {
            steps: vec![u16::MAX; count],
            before: vec![Ways::NOWHERE; count],
        };
        let mut costs = vec![u32::MAX; count];
        let mut queues = [const { VecDeque::new() }; QUEUES];
        costs[start] = 0;
        ways.steps[start] = 0;
        queues[0].push_back(start as u32);
        let (mut waiting, mut cost) = (1, 0_u32);
        while waiting > 0 {
            while let Some(from) = queues[cost as usize % QUEUES].pop_front() {
                waiting -= 1;
                let place = from as usize;
                // A cheaper way was found in the meantime
                if costs[place] != cost {
                    continue;
                }
                let steps = ways.steps[place];
                let beside = self.begins[place] as usize..self.begins[place + 1] as usize;
                for &(to, length, more) in &self.beside[beside] {
                    let (to, cost) = (to as usize, cost + u32::from(more));
                    if cost < costs[to] {
                        costs[to] = cost;
                        ways.steps[to] = steps.saturating_add(length.into());
                        ways.before[to] = from;
                        queues[cost as usize % QUEUES].push_back(to as u32);
                        waiting += 1;
                    }
                }
            }
            cost += 1;
        }
        ways
    }
}

impl Ways {
    const NOWHERE: u32 = u32::MAX;
    /// Steps to a place to which no way leads.
    const FAR: i64 = 1 << 40;

    /// Length in parts of a square: see [`super::search::STEP`].
    pub fn steps_to(&self, place: usize) -> i64 {
        match self.steps[place] {
            u16::MAX => Self::FAR,
            steps => steps.into(),
        }
    }

    /// The places on the way, both ends included, the last one first.
    fn places_to(&self, to: usize) -> Vec<usize> {
        let places = std::iter::successors(Some(to), |&place| {
            let before = self.before[place];
            (before != Self::NOWHERE).then_some(before as usize)
        });
        places.collect()
    }
}
