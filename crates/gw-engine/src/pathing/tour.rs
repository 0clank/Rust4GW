//! A short way through a map from which everything is seen that was not seen yet.

use std::collections::{BinaryHeap, HashMap};
use std::rc::Rc;

use super::grid::{CellId, WalkMap};
use super::search::Search;

/// So often a plan is changed to find a shorter one.
const ROUNDS: u32 = 6;
/// Changing the order makes the way shorter each time, so it ends much earlier by itself.
const MOST_CHANGES: u32 = 1_000;
/// Ways from so many places are kept. Each takes about 100 KB.
const MOST_WAYS: usize = 500;
/// Up to so many neighbouring stops are moved to another place of the order together.
const LONGEST_CHAIN: usize = 3;
/// A new stop can take away what was seen on the direct way, so there may have to be more.
const FILLS: u32 = 4;
/// So many places are tried for each stop, the best first.
const SHIFTS: usize = 12;
/// A stop at a wall counts as so many steps more.
const WALL: i64 = 4;
/// Steps to a cell to which no way leads.
const FAR: i64 = 1 << 40;

/// The next place to go to.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stop {
    pub at: CellId,
    /// To be walked through before. Nothing is seen on the way to them that is not seen later too.
    pub via: Vec<CellId>,
    /// What has to be seen before the player can go on. All else is also seen later on the way.
    pub sees: Vec<CellId>,
}

/// The stops that are left, in their order.
#[derive(Debug, Default)]
pub(crate) struct Tour {
    stops: Vec<CellId>,
    known: Option<Known>,
}

impl Tour {
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// Plans the way from the start of a search through all reached cells that are open, and gives its first stop. A cell is
    /// seen from those around it up to `cover` away, also in passing. `None` if nothing is open.
    ///
    /// The last plan stays unless there is a shorter one, so the player does not turn back and forth between two.
    pub fn next(
        &mut self,
        ground: &WalkMap,
        search: &Search,
        is_open: impl Fn(CellId) -> bool,
        cover: f32,
    ) -> Option<Stop> {
        let fits = |known: &Known| known.fits(ground, search, cover);
        if !self.known.as_ref().is_some_and(fits) {
            self.known = Some(Known::new(ground, search, cover));
        }
        let known = self.known.as_mut()?;
        let open: Vec<bool> = known.cells.iter().map(|cell| is_open(*cell)).collect();
        if !open.contains(&true) {
            self.stops.clear();
            return None;
        }
        let stops = self.stops.iter().filter_map(|stop| known.place(*stop));
        let mut plan = Plan {
            stops: stops.collect(),
            here: Rc::new(Way::new(known, search)),
            seen_by: vec![0; open.len()],
            open: &open,
            ground,
            known,
        };
        plan.fill();
        plan.leave_out();
        plan.shift();
        let mut best = (plan.length(), plan.stops.clone());
        for _ in 0..ROUNDS {
            plan.order();
            plan.fill();
            plan.leave_out();
            plan.shift();
            let length = plan.length();
            if length >= best.0 {
                break;
            }
            best = (length, plan.stops.clone());
        }
        plan.stops = best.1;
        let first = plan.first();
        let stops = std::mem::take(&mut plan.stops);
        if known.ways.len() > MOST_WAYS {
            known.ways.retain(|place, _| stops.contains(place));
        }
        self.stops = stops.iter().map(|&stop| known.cells[stop]).collect();
        first
    }
}

/// The ground that can be reached, with its cells numbered one after the other, because most squares of a map are walls.
#[derive(Debug)]
struct Known {
    changes: u32,
    cover: f32,
    cells: Vec<CellId>,
    /// For all cells of the map.
    places: Vec<Option<u32>>,
    /// What is seen from each place, once somebody has asked.
    views: Vec<Option<Rc<[u32]>>>,
    /// The ways from each stop.
    ways: HashMap<usize, Rc<Way>>,
}

impl Known {
    fn new(ground: &WalkMap, search: &Search, cover: f32) -> Self {
        let cells = search.reached().to_vec();
        let mut places = vec![None; ground.cell_count()];
        for (place, cell) in cells.iter().enumerate() {
            places[cell.index()] = Some(place as u32);
        }
        Self {
            changes: ground.changes(),
            cover,
            views: vec![None; cells.len()],
            cells,
            places,
            ways: HashMap::new(),
        }
    }

    fn fits(&self, ground: &WalkMap, search: &Search, cover: f32) -> bool {
        let start = search.reached().first();
        self.changes == ground.changes()
            && self.cover == cover
            && self.cells.len() == search.reached().len()
            && start.is_some_and(|start| self.place(*start).is_some())
    }

    fn place(&self, cell: CellId) -> Option<usize> {
        let place = self.places.get(cell.index()).copied().flatten();
        place.map(|place| place as usize)
    }

    fn view(&mut self, ground: &WalkMap, place: usize) -> Rc<[u32]> {
        if let Some(view) = &self.views[place] {
            return view.clone();
        }
        let cells = ground.cells_seen_from(self.cells[place], self.cover);
        let places = cells.into_iter().filter_map(|cell| self.place(cell));
        let view: Rc<[u32]> = places.map(|place| place as u32).collect();
        self.views[place] = Some(view.clone());
        view
    }

    /// Finds the steps and the way between two places. The way back can have another length, but the order of the stops needs
    /// one number.
    fn between(&mut self, ground: &WalkMap, a: usize, b: usize) -> (Rc<Way>, usize) {
        let (from, to) = (a.min(b), a.max(b));
        if !self.ways.contains_key(&from) && self.ways.contains_key(&to) {
            return (self.ways(ground, to), from);
        }
        (self.ways(ground, from), to)
    }

    fn ways(&mut self, ground: &WalkMap, from: usize) -> Rc<Way> {
        if let Some(way) = self.ways.get(&from) {
            return way.clone();
        }
        let way = Rc::new(Way::new(self, &ground.search_from(self.cells[from])));
        self.ways.insert(from, way.clone());
        way
    }
}

/// The ways from one place to all others.
#[derive(Debug)]
struct Way {
    steps: Vec<u16>,
    before: Vec<u32>,
}

impl Way {
    const NOWHERE: u32 = u32::MAX;

    fn new(known: &Known, search: &Search) -> Self {
        let mut way = Self {
            steps: vec![u16::MAX; known.cells.len()],
            before: vec![Self::NOWHERE; known.cells.len()],
        };
        // Whatever is on the way to a cell was reached before it
        for &cell in search.reached() {
            let Some(place) = known.place(cell) else {
                continue;
            };
            let before = search.before(cell).and_then(|before| known.place(before));
            way.steps[place] = before.map_or(0, |before| way.steps[before].saturating_add(1));
            way.before[place] = before.map_or(Self::NOWHERE, |before| before as u32);
        }
        way
    }

    fn steps_to(&self, place: usize) -> i64 {
        match self.steps[place] {
            u16::MAX => FAR,
            steps => steps.into(),
        }
    }

    /// The places on the way, both ends included, the last one first.
    fn places_to(&self, to: usize) -> impl Iterator<Item = usize> {
        std::iter::successors(Some(to), |&place| {
            let before = self.before[place];
            (before != Self::NOWHERE).then_some(before as usize)
        })
    }
}

struct Plan<'a> {
    stops: Vec<usize>,
    /// The ways from the player.
    here: Rc<Way>,
    /// From how many places on the way each place is seen.
    seen_by: Vec<u32>,
    open: &'a [bool],
    ground: &'a WalkMap,
    known: &'a mut Known,
}

impl Plan<'_> {
    /// Steps between two places. `None` is the player. After the last stop nothing comes, which costs nothing.
    fn steps(&mut self, from: Option<usize>, to: Option<usize>) -> i64 {
        let Some(to) = to else {
            return 0;
        };
        match from {
            None => self.here.steps_to(to),
            Some(from) => {
                let (ways, to) = self.known.between(self.ground, from, to);
                ways.steps_to(to)
            }
        }
    }

    fn leg(&mut self, from: Option<usize>, to: usize) -> Vec<usize> {
        match from {
            None => self.here.places_to(to).collect(),
            Some(from) => {
                let (ways, to) = self.known.between(self.ground, from, to);
                ways.places_to(to).collect()
            }
        }
    }

    fn before(&self, at: usize) -> Option<usize> {
        at.checked_sub(1).map(|at| self.stops[at])
    }

    fn length(&mut self) -> i64 {
        let legs = 0..self.stops.len();
        legs.map(|at| self.steps(self.before(at), Some(self.stops[at])))
            .sum()
    }

    /// Counts what is seen on a leg, or no longer.
    fn count(&mut self, from: Option<usize>, to: Option<usize>, is_new: bool) {
        let Some(to) = to else {
            return;
        };
        for place in self.leg(from, to) {
            for &seen in self.known.view(self.ground, place).iter() {
                let count = &mut self.seen_by[seen as usize];
                *count = match is_new {
                    true => *count + 1,
                    false => count.saturating_sub(1),
                };
            }
        }
    }

    fn count_all(&mut self) {
        self.seen_by.fill(0);
        for at in 0..self.stops.len() {
            self.count(self.before(at), Some(self.stops[at]), true);
        }
    }

    /// Adds stops until everything open is seen.
    fn fill(&mut self) {
        self.count_all();
        for _ in 0..FILLS {
            let more = self.missing_stops();
            if more.is_empty() {
                return;
            }
            for stop in more {
                self.insert(stop);
            }
            self.count_all();
        }
    }

    /// Stops from which all is seen that is not seen on the way: always the one that sees the most of it.
    fn missing_stops(&mut self) -> Vec<usize> {
        let is_missing = |place: &usize| self.open[*place] && self.seen_by[*place] == 0;
        let missing: Vec<usize> = (0..self.open.len()).filter(is_missing).collect();
        let mut is_missing = vec![false; self.open.len()];
        // How many missing places are seen from each one
        let mut worth = vec![0_u32; self.open.len()];
        for &place in &missing {
            is_missing[place] = true;
            for &from in self.known.view(self.ground, place).iter() {
                worth[from as usize] += 1;
            }
        }
        // Their worth only sinks, so each is looked at again when it comes up
        let candidates = (0..worth.len()).filter(|&place| worth[place] > 0);
        let mut heap: BinaryHeap<(u32, bool, usize)> = candidates
            .map(|place| (worth[place], !self.is_at_wall(place), place))
            .collect();
        let mut stops = Vec::new();
        while let Some((then, is_open, stop)) = heap.pop() {
            let now = worth[stop];
            if now < then {
                heap.push((now, is_open, stop));
                continue;
            }
            if now == 0 {
                break;
            }
            let mut is_of_use = false;
            for &seen in self.known.view(self.ground, stop).iter() {
                if std::mem::take(&mut is_missing[seen as usize]) {
                    is_of_use = true;
                    for &from in self.known.view(self.ground, seen as usize).iter() {
                        let worth = &mut worth[from as usize];
                        *worth = worth.saturating_sub(1);
                    }
                }
            }
            if is_of_use {
                stops.push(stop);
            }
        }
        stops
    }

    fn is_at_wall(&self, place: usize) -> bool {
        self.ground.is_at_wall(self.known.cells[place])
    }

    /// Puts a stop where it makes the way longer by the least.
    fn insert(&mut self, stop: usize) {
        let mut best = (i64::MAX, 0);
        for at in 0..=self.stops.len() {
            let (before, after) = (self.before(at), self.stops.get(at).copied());
            let more = self.detour(before, stop, after);
            best = best.min((more, at));
        }
        self.stops.insert(best.1, stop);
    }

    fn detour(&mut self, before: Option<usize>, stop: usize, after: Option<usize>) -> i64 {
        self.steps(before, Some(stop)) + self.steps(Some(stop), after) - self.steps(before, after)
    }

    /// Turns parts of the order around and moves stops elsewhere, until nothing makes the way shorter.
    fn order(&mut self) {
        // As a table, with the player as number 0
        let count = self.stops.len() + 1;
        let mut table = vec![0; count * count];
        for a in 0..count {
            for b in a + 1..count {
                let steps = self.steps(self.before(a), Some(self.stops[b - 1]));
                (table[a * count + b], table[b * count + a]) = (steps, steps);
            }
        }
        let steps = |a: usize, b: Option<&usize>| b.map_or(0, |b| table[a * count + b]);
        let mut order: Vec<usize> = (0..count).collect();
        for _ in 0..MOST_CHANGES {
            let mut has_changed = false;
            for i in 1..count {
                for j in i + 1..count {
                    let (before, first, last) = (order[i - 1], order[i], order[j]);
                    let after = order.get(j + 1);
                    let now = steps(before, Some(&first)) + steps(last, after);
                    if steps(before, Some(&last)) + steps(first, after) < now {
                        order[i..=j].reverse();
                        has_changed = true;
                    }
                }
            }
            for length in 1..=LONGEST_CHAIN {
                for i in 1..count.saturating_sub(length) + 1 {
                    has_changed |= move_chain(&mut order, i, length, &steps);
                }
            }
            if !has_changed {
                break;
            }
        }
        self.stops = order[1..].iter().map(|&at| self.stops[at - 1]).collect();
    }

    /// Leaves out the stops without which everything is still seen on the way, those that save the most first.
    fn leave_out(&mut self) {
        let mut saved = Vec::new();
        for at in 0..self.stops.len() {
            let (before, after) = (self.before(at), self.stops.get(at + 1).copied());
            saved.push((-self.detour(before, self.stops[at], after), self.stops[at]));
        }
        saved.sort_unstable();
        for (_, stop) in saved {
            let Some(at) = self.stops.iter().position(|it| *it == stop) else {
                continue;
            };
            let (before, after) = (self.before(at), self.stops.get(at + 1).copied());
            self.replace(at, before, after, None);
        }
    }

    /// Moves each stop to the place that lies best between the one before and the one after it, and from which everything is
    /// still seen that is seen nowhere else. So a side way is only walked as far as needed.
    fn shift(&mut self) {
        for at in 0..self.stops.len() {
            let stop = self.stops[at];
            let (before, after) = (self.before(at), self.stops.get(at + 1).copied());
            let mut places = Vec::new();
            for &place in self.known.view(self.ground, stop).iter() {
                let place = place as usize;
                if place != stop && !self.stops.contains(&place) {
                    // Ways from these two are known, and those from all places around would take long
                    let to = self.steps_from(before, place);
                    let on = after.map_or(0, |after| self.steps_from(Some(after), place));
                    places.push((to + on + self.at_wall(place), place));
                }
            }
            let now = self.steps_from(before, stop)
                + after.map_or(0, |after| self.steps_from(Some(after), stop))
                + self.at_wall(stop);
            places.retain(|(steps, _)| *steps < now);
            places.sort_unstable();
            for (_, place) in places.into_iter().take(SHIFTS) {
                if self.replace(at, before, after, Some(place)) {
                    break;
                }
            }
        }
    }

    /// The player can get stuck at walls, so a stop there has to save some steps.
    fn at_wall(&self, place: usize) -> i64 {
        match self.is_at_wall(place) {
            true => WALL,
            false => 0,
        }
    }

    fn steps_from(&mut self, from: Option<usize>, to: usize) -> i64 {
        match from {
            None => self.here.steps_to(to),
            Some(from) => self.known.ways(self.ground, from).steps_to(to),
        }
    }

    /// Puts another stop in the place of one, or none, if everything is still seen then. Returns whether it is so.
    fn replace(
        &mut self,
        at: usize,
        before: Option<usize>,
        after: Option<usize>,
        by: Option<usize>,
    ) -> bool {
        let stop = self.stops[at];
        // Only what is seen from the old legs can be lost
        let mut old = self.leg(before, stop);
        if let Some(after) = after {
            old.extend(self.leg(Some(stop), after));
        }
        match by {
            Some(by) => {
                self.count(before, Some(by), true);
                self.count(Some(by), after, true);
            }
            None => self.count(before, after, true),
        }
        self.count(before, Some(stop), false);
        self.count(Some(stop), after, false);
        let is_seen = old.into_iter().all(|place| {
            let view = self.known.view(self.ground, place);
            let mut open = view.iter().filter(|seen| self.open[**seen as usize]);
            open.all(|seen| self.seen_by[*seen as usize] > 0)
        });
        if is_seen {
            match by {
                Some(by) => self.stops[at] = by,
                None => {
                    self.stops.remove(at);
                }
            }
            return true;
        }
        self.count(before, Some(stop), true);
        self.count(Some(stop), after, true);
        match by {
            Some(by) => {
                self.count(before, Some(by), false);
                self.count(Some(by), after, false);
            }
            None => self.count(before, after, false),
        }
        false
    }

    /// The first stop on the way to which something is seen that is not seen later.
    fn first(&mut self) -> Option<Stop> {
        self.count_all();
        let mut via = Vec::new();
        for at in 0..self.stops.len() {
            let (before, stop) = (self.before(at), self.stops[at]);
            self.count(before, Some(stop), false);
            let mut sees = Vec::new();
            for place in self.leg(before, stop) {
                for &seen in self.known.view(self.ground, place).iter() {
                    let seen = seen as usize;
                    // Counted as seen, so that it is taken once
                    if self.open[seen] && std::mem::replace(&mut self.seen_by[seen], 1) == 0 {
                        sees.push(self.known.cells[seen]);
                    }
                }
            }
            let at = self.known.cells[stop];
            if !sees.is_empty() {
                return Some(Stop { at, via, sees });
            }
            via.push(at);
        }
        None
    }
}

/// Moves some neighbouring stops to where they make the way shorter by the most, maybe turned around. False if they are best
/// where they are.
fn move_chain(
    order: &mut [usize],
    at: usize,
    length: usize,
    steps: &impl Fn(usize, Option<&usize>) -> i64,
) -> bool {
    let end = at + length;
    let (first, last) = (order[at], order[end - 1]);
    let between = |before: usize, after: Option<&usize>, first: usize, last: usize| {
        steps(before, Some(&first)) + steps(last, after) - steps(before, after)
    };
    let saved = between(order[at - 1], order.get(end), first, last);
    let mut best = (saved, at, false);
    for to in (1..at).chain(end + 1..=order.len()) {
        let (before, after) = (order[to - 1], order.get(to));
        for (first, last, is_turned) in [(first, last, false), (last, first, true)] {
            let more = between(before, after, first, last);
            if more < best.0 {
                best = (more, to, is_turned);
            }
        }
    }
    let (more, to, is_turned) = best;
    if more >= saved {
        return false;
    }
    if is_turned {
        order[at..end].reverse();
    }
    match to < at {
        true => order[to..end].rotate_right(length),
        false => order[at..to].rotate_left(length),
    }
    true
}
