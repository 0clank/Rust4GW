//! The ways from one place of a plan to all others. A plan asks for thousands of them, so they are kept small and close together in
//! memory.

use std::ops::Range;

use super::grid::{CellId, MAX_COST};
use super::search::{ACROSS, Open, QUEUES};

/// One for each cost that can be open at the same time, and some more, so that the last bits of a cost say which one it is.
const LEVELS: usize = 64;
/// A step is kept as the spot where it leads, and its length and cost in these lowest bits.
const SHIFT: u32 = 8;
const IS_ACROSS: u32 = 0x80;
const COST: u32 = 0x7f;
const _: () = assert!(QUEUES <= LEVELS);
const _: () = assert!(2 * MAX_COST as u32 * ACROSS <= COST);
/// So many cells are looked at beyond the one that somebody has asked for, because the next one is often just behind it.
const BEYOND: usize = 1_000;

/// The cells to which a way leads, by where they are on the map, so that those beside each other are close together in memory too.
/// Each is called a spot here.
#[derive(Debug)]
pub(super) struct Spots {
    /// The spot of each place of a [`super::known::Known`], and the place at each spot.
    of_places: Vec<u32>,
    places: Vec<u32>,
    /// Where the steps from each spot begin. Those of the next one begin where they end.
    begins: Vec<u32>,
    steps: Vec<u32>,
    /// Which of the steps to the same spot this is.
    numbers: Vec<u8>,
    /// From where the steps to each spot come, and where those of each begin.
    comes_from: Vec<u32>,
    comes_begins: Vec<u32>,
}

impl Spots {
    /// `places` has the place of each cell of the map, if it has one.
    pub fn new(open: &Open, cells: &[CellId], places: &[Option<u32>]) -> Self {
        let mut order: Vec<u32> = (0..cells.len() as u32).collect();
        order.sort_unstable_by_key(|&place| {
            let cell = cells[place as usize];
            let (column, row) = open.column_and_row(cell);
            (row, column, cell)
        });
        let mut of_places = vec![0; cells.len()];
        for (spot, place) in order.iter().enumerate() {
            of_places[*place as usize] = spot as u32;
        }
        let (mut begins, mut steps) = (vec![0], Vec::new());
        let mut coming = vec![0_u32; cells.len()];
        let mut numbers = Vec::new();
        for place in &order {
            for step in open.steps(cells[*place as usize]) {
                let Some(to) = places[step.to.index()] else {
                    continue;
                };
                let to = of_places[to as usize];
                let is_across = u32::from(step.length) == ACROSS;
                let length = if is_across { IS_ACROSS } else { 0 };
                steps.push(to << SHIFT | length | u32::from(step.cost));
                // A cell has at most 16 links and four corners, so far fewer steps lead to it than fit in there
                numbers.push(coming[to as usize] as u8);
                coming[to as usize] += 1;
            }
            begins.push(steps.len() as u32);
        }
        let mut comes_begins = vec![0];
        let mut count = 0;
        for more in coming {
            count += more;
            comes_begins.push(count);
        }
        let mut comes_from = vec![0; steps.len()];
        for from in 0..cells.len() {
            for at in begins[from] as usize..begins[from + 1] as usize {
                let to = (steps[at] >> SHIFT) as usize;
                comes_from[comes_begins[to] as usize + usize::from(numbers[at])] = from as u32;
            }
        }
        Self {
            of_places,
            places: order,
            begins,
            steps,
            numbers,
            comes_from,
            comes_begins,
        }
    }

    fn count(&self) -> usize {
        self.places.len()
    }

    fn steps_from(&self, spot: usize) -> Range<usize> {
        self.begins[spot] as usize..self.begins[spot + 1] as usize
    }
}

/// The cells to go on from, by the last bits of what it costs to get there. All searches take turns with the same ones.
#[derive(Debug)]
pub(super) struct Queues {
    all: Vec<Vec<u32>>,
    waiting: usize,
}

impl Queues {
    pub fn new() -> Self {
        Self {
            all: vec![Vec::new(); LEVELS],
            waiting: 0,
        }
    }
}

/// The ways from one place to others. As with a [`super::Search`], they are only found as far as somebody asks.
#[derive(Debug, Default)]
pub(super) struct Ways {
    /// What is known of the way to each spot, see [`Found`].
    found: Vec<Found>,
    /// The spots to go on from, the cheapest first.
    edge: Vec<u32>,
    /// The last bits of the cost up to which all has been looked at.
    level: u8,
}

/// In the lowest 8 bits whether the way is found: one of the values below, or [`Found::MAYBE`] and the last bits of what it costs. In the
/// next 8 bits by which of the steps that lead there it comes, and in the others its length.
#[derive(Clone, Copy, Debug)]
struct Found(u32);

impl Found {
    /// There is no cheaper way.
    const SURE: u32 = 0;
    const MAYBE: u32 = 0x80;
    /// More than any step costs.
    const NOT: u32 = 0x7f;
    const NOTHING: Self = Self(u32::MAX << 8 | Self::NOT);
    const START: Self = Self(0x0000_ff00 | Self::MAYBE);
    /// The number of a step that is none.
    const NO_STEP: u32 = 0xff;

    fn state(self) -> u32 {
        self.0 & 0xff
    }

    fn length(self) -> u16 {
        (self.0 >> 16) as u16
    }

    /// How much more it costs to get there than `level`, if that is known and not sure yet. Nothing is cheaper than what is sure, and
    /// everything is cheaper than nothing.
    fn more_than(self, level: u32) -> u32 {
        let state = self.state();
        match state & Self::MAYBE {
            0 => state,
            _ => state.wrapping_sub(level) % LEVELS as u32,
        }
    }

    /// Whether this is the way that was meant when it came into the queue of this level. A cheaper one can have been found since.
    fn is_at(self, level: u32) -> bool {
        self.state() == Self::MAYBE | level
    }
}

impl Ways {
    /// Length to a place to which no way leads.
    pub const FAR: i64 = 1 << 40;

    /// Forgets everything and begins at another place.
    pub fn begin_at(&mut self, place: usize, spots: &Spots) {
        self.found.clear();
        self.found.resize(spots.count(), Found::NOTHING);
        let start = spots.of_places[place];
        self.found[start as usize] = Found::START;
        self.edge.clear();
        self.edge.push(start);
        self.level = 0;
    }

    fn is_sure(&self, spot: usize) -> bool {
        let found = self.found[spot];
        found.state() == Found::SURE || found.is_at(self.level.into()) || self.edge.is_empty()
    }

    /// Finds the same way as [`super::WalkMap::search_from`], also among those of the same cost, only faster.
    fn find(&mut self, to: usize, spots: &Spots, queues: &mut Queues) {
        if self.is_sure(to) {
            return;
        }
        for spot in self.edge.drain(..) {
            let level = self.found[spot as usize].state() as usize % LEVELS;
            queues.all[level].push(spot);
            queues.waiting += 1;
        }
        let mut level = u32::from(self.level);
        let mut beyond = 0;
        while queues.waiting > 0 && beyond < BEYOND {
            let count = self.go_on(level, spots, queues);
            level = (level + 1) % LEVELS as u32;
            let found = self.found[to];
            if found.state() == Found::SURE {
                beyond += count;
            }
        }
        self.level = level as u8;
        for more in 0..LEVELS as u32 {
            let level = (level + more) % LEVELS as u32;
            let queue = &mut queues.all[level as usize];
            queues.waiting -= queue.len();
            let still = queue.drain(..);
            let found = &self.found;
            self.edge
                .extend(still.filter(|spot| found[*spot as usize].is_at(level)));
        }
    }

    /// Goes on from all spots of the lowest cost, and tells how many they were.
    fn go_on(&mut self, level: u32, spots: &Spots, queues: &mut Queues) -> usize {
        let mut queue = std::mem::take(&mut queues.all[level as usize]);
        queues.waiting -= queue.len();
        let count = queue.len();
        for from in queue.drain(..) {
            let own = self.found[from as usize];
            if !own.is_at(level) {
                continue;
            }
            self.found[from as usize] = Found(own.0 & !0xff | Found::SURE);
            let own_steps = spots.steps_from(from as usize);
            let first = own_steps.start;
            for (number, &step) in spots.steps[own_steps].iter().enumerate() {
                let to = step >> SHIFT;
                let cost = step & COST;
                let found = &mut self.found[to as usize];
                if cost < found.more_than(level) {
                    let length = own.length().saturating_add(length_of(step));
                    let to_level = (level + cost) % LEVELS as u32;
                    let number = u32::from(spots.numbers[first + number]);
                    *found = Found(u32::from(length) << 16 | number << 8 | Found::MAYBE | to_level);
                    queues.all[to_level as usize].push(to);
                    queues.waiting += 1;
                }
            }
        }
        // Keeps its memory
        queues.all[level as usize] = queue;
        count
    }

    /// In parts of a square: see [`super::search::STEP`].
    pub fn length_to(&mut self, place: usize, spots: &Spots, queues: &mut Queues) -> i64 {
        let to = spots.of_places[place] as usize;
        self.find(to, spots, queues);
        match self.found[to].length() {
            u16::MAX => Self::FAR,
            length => length.into(),
        }
    }

    /// The places on the way, both ends included, the last one first.
    pub fn places_to(&mut self, place: usize, spots: &Spots, queues: &mut Queues) -> Vec<usize> {
        let to = spots.of_places[place] as usize;
        self.find(to, spots, queues);
        let spots_on_way = std::iter::successors(Some(to), |&spot| {
            let number = self.found[spot].0 >> 8 & 0xff;
            let begins = spots.comes_begins[spot] as usize;
            (number != Found::NO_STEP).then(|| spots.comes_from[begins + number as usize] as usize)
        });
        spots_on_way
            .map(|spot| spots.places[spot] as usize)
            .collect()
    }
}

fn length_of(step: u32) -> u16 {
    match step & IS_ACROSS {
        0 => super::search::STEP as u16,
        _ => ACROSS as u16,
    }
}
