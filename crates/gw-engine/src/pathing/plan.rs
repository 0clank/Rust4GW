//! Which places to go to in which order, so that everything is seen on a short way.

use std::collections::HashMap;
use std::rc::Rc;

use super::grid::{CellId, WalkMap};
use super::known::Known;
use super::search::STEP;
use super::tour::{Goal, Stop};

/// A stop at a wall counts as so much more, because the player can get stuck there.
const WALL: i64 = 4 * STEP as i64;
/// So many neighbouring stops are taken out together, at most.
const MOST_OUT: usize = 8;
/// So many parts of the way are looked at for a new stop, those that lead past it closest.
const LEGS: usize = 8;
/// So many places are looked at for it.
const PLACES: usize = 40;
/// How much longer a plan may get for a while, so that the search does not end at the first one that no small change makes
/// better. It sinks to nothing.
const WARMTH: f64 = 3.0 * STEP as f64;
/// A stop that costs nothing is still worth less than another one from which more is seen.
const LEAST_DETOUR: f64 = 3.0;
/// By so much the worth of a place is changed at random.
const CHANCE: f64 = 0.3;

/// How long to look for a shorter plan. The end does not depend on time, so the same map has the same plan on each computer.
#[derive(Clone, Copy, Debug)]
pub(super) struct Effort {
    /// So many tries for each stop.
    pub tries: usize,
    /// Not more than this, see [`Known::work`].
    pub work: usize,
}

/// The stops in their order.
pub(super) struct Plan<'a> {
    start: usize,
    stops: Vec<usize>,
    /// What has to be seen: the ground, and then the goals.
    open: Vec<bool>,
    ground_count: usize,
    /// The goals that are reached at a place.
    goals_at: HashMap<usize, Vec<u32>>,
    /// The places at which each goal is reached.
    places_of: Vec<Rc<[u32]>>,
    /// How often each of `open` is seen on the way.
    seen: Vec<u32>,
    /// Only every so many places on a way are looked from. Who sees far sees the same from the next one.
    apart: usize,
    ground: &'a WalkMap,
    known: &'a mut Known,
}

impl<'a> Plan<'a> {
    /// A way from `start` on which all of `open` is seen, which has one entry for each of [`Known::cells`], and all goals are
    /// reached. A goal that cannot be reached is left out.
    ///
    /// `stops` are those of the last plan. Others are added for what is not seen from them.
    pub fn new(
        ground: &'a WalkMap,
        known: &'a mut Known,
        start: usize,
        mut open: Vec<bool>,
        goals: &[Goal],
        stops: Vec<usize>,
        random: &mut Random,
    ) -> Self {
        let ground_count = open.len();
        let mut goals_at = HashMap::<usize, Vec<u32>>::new();
        let mut places_of = Vec::new();
        for goal in goals {
            let places = known.view_within(ground, goal.at, goal.reach);
            for &place in places.iter() {
                let goals = goals_at.entry(place as usize).or_default();
                goals.push(open.len() as u32);
            }
            open.push(!places.is_empty());
            places_of.push(places);
        }
        let mut plan = Self {
            start,
            stops,
            seen: vec![0; open.len()],
            open,
            ground_count,
            goals_at,
            places_of,
            apart: (known.cover / ground.square_size() / 5.0).max(1.0) as usize,
            ground,
            known,
        };
        plan.count_all();
        let left = (0..plan.open.len()).filter(|&it| plan.open[it] && plan.seen[it] == 0);
        let left = left.collect();
        plan.put_in(left, random);
        plan.leave_out(plan.stops.clone());
        plan
    }

    pub fn into_stops(self) -> Vec<CellId> {
        let cells = &self.known.cells;
        self.stops.iter().map(|&stop| cells[stop]).collect()
    }

    /// Takes some stops out again and again, sees the same from others, and keeps what is shorter.
    pub fn improve(&mut self, effort: Effort, random: &mut Random) {
        let begun = self.known.work;
        let most_tries = (effort.tries * self.stops.len()).max(1);
        let mut length = self.length();
        let mut now = (self.stops.clone(), self.seen.clone());
        let mut best = (length, self.stops.clone());
        for tries in 0..most_tries {
            let work = (self.known.work - begun) as f64 / effort.work as f64;
            let done = work.max(tries as f64 / most_tries as f64);
            if done >= 1.0 || self.stops.is_empty() {
                break;
            }
            let left = self.take_out(random);
            let added = self.put_in(left, random);
            self.leave_out(self.around(&added));
            let new = self.length();
            let allowed = WARMTH * (1.0 - done) * -random.part().max(1e-9).ln();
            if new <= length + allowed as i64 {
                length = new;
                now.0.clone_from(&self.stops);
                now.1.clone_from(&self.seen);
                if new < best.0 {
                    best = (new, self.stops.clone());
                }
            } else {
                self.stops.clone_from(&now.0);
                self.seen.clone_from(&now.1);
            }
            self.known.forget_ways(&self.stops);
        }
        if self.stops != best.1 {
            self.stops = best.1;
            self.count_all();
        }
    }

    /// The first stop on the way to which something is seen that is not seen later.
    pub fn first(&mut self) -> Option<Stop> {
        let (mut via, mut passes) = (Vec::new(), Vec::new());
        for at in 0..self.stops.len() {
            let stop = self.stops[at];
            for place in self.leg(self.before(at), stop) {
                let goals = self.goals_at.get(&place).into_iter().flatten();
                passes.extend(goals.map(|&goal| goal as usize - self.ground_count));
            }
            let mut only_here = Vec::new();
            self.uncount(self.before(at), Some(stop), &mut only_here);
            let cell = self.known.cells[stop];
            if only_here.is_empty() {
                via.push(cell);
                continue;
            }
            let (ground, goals): (Vec<usize>, Vec<usize>) = only_here
                .into_iter()
                .partition(|&it| it < self.ground_count);
            let cells = &self.known.cells;
            passes.sort_unstable();
            passes.dedup();
            return Some(Stop {
                at: cell,
                via,
                sees: ground.into_iter().map(|it| cells[it]).collect(),
                goals: goals.into_iter().map(|it| it - self.ground_count).collect(),
                passes,
            });
        }
        None
    }

    fn before(&self, at: usize) -> usize {
        at.checked_sub(1).map_or(self.start, |at| self.stops[at])
    }

    fn steps(&mut self, from: usize, to: usize) -> i64 {
        self.known.ways(from).steps_to(to)
    }

    /// By how much a stop makes the way longer. After the last stop nothing comes, which costs nothing.
    fn detour(&mut self, before: usize, stop: usize, after: Option<usize>) -> i64 {
        let there = self.steps(before, stop);
        // The way back has the same length, and the ways from the stop may not be known
        after.map_or(there, |after| {
            there + self.steps(after, stop) - self.steps(before, after)
        })
    }

    fn at_wall(&self, place: usize) -> i64 {
        match self.ground.is_at_wall(self.known.cells[place]) {
            true => WALL,
            false => 0,
        }
    }

    fn length(&mut self) -> i64 {
        let mut length = 0;
        for at in 0..self.stops.len() {
            let stop = self.stops[at];
            length += self.steps(self.before(at), stop) + self.at_wall(stop);
        }
        length
    }

    /// What is seen from a place: ground and goals.
    fn view(&mut self, place: usize) -> impl Iterator<Item = usize> + use<> {
        let ground = self.known.view(self.ground, place);
        self.known.work += ground.len();
        let goals = self.goals_at.get(&place).cloned().unwrap_or_default();
        let ground = (0..ground.len()).map(move |at| ground[at]);
        ground.chain(goals).map(|it| it as usize)
    }

    /// The places on the way from which one looks around, also from its end. Its start is the end of the leg before.
    fn leg(&mut self, from: usize, to: usize) -> impl Iterator<Item = usize> + use<> {
        let leg = self.known.leg(self.ground, from, to);
        let places = (0..leg.len()).rev().step_by(self.apart);
        places.map(move |at| leg[at] as usize)
    }

    fn count_all(&mut self) {
        self.seen.fill(0);
        for at in 0..self.stops.len() {
            self.count(self.before(at), Some(self.stops[at]));
        }
    }

    /// Counts what is seen on a leg.
    fn count(&mut self, from: usize, to: Option<usize>) {
        let Some(to) = to else {
            return;
        };
        for place in self.leg(from, to) {
            for it in self.view(place) {
                self.seen[it] += 1;
            }
        }
    }

    /// Takes a leg out of the count again, and notes what is not seen any more.
    fn uncount(&mut self, from: usize, to: Option<usize>, left: &mut Vec<usize>) {
        let Some(to) = to else {
            return;
        };
        for place in self.leg(from, to) {
            for it in self.view(place) {
                self.seen[it] = self.seen[it].saturating_sub(1);
                if self.seen[it] == 0 && self.open[it] {
                    left.push(it);
                }
            }
        }
    }

    /// Of what was not seen for a moment, only what still is not, and each only once.
    fn keep_unseen(&self, left: &mut Vec<usize>) {
        left.retain(|&it| self.seen[it] == 0);
        left.sort_unstable();
        left.dedup();
    }

    fn insert(&mut self, at: usize, stop: usize, left: &mut Vec<usize>) {
        let (before, after) = (self.before(at), self.stops.get(at).copied());
        self.count(before, Some(stop));
        self.count(stop, after);
        self.uncount(before, after, left);
        self.stops.insert(at, stop);
    }

    fn remove(&mut self, at: usize, left: &mut Vec<usize>) {
        let (before, stop) = (self.before(at), self.stops[at]);
        let after = self.stops.get(at + 1).copied();
        self.count(before, after);
        self.uncount(before, Some(stop), left);
        self.uncount(stop, after, left);
        self.stops.remove(at);
    }

    /// Takes out some stops that follow each other, or that lie near each other. Gives what is not seen any more.
    fn take_out(&mut self, random: &mut Random) -> Vec<usize> {
        let count = 1 + random.below(MOST_OUT.min(self.stops.len()));
        let one = random.below(self.stops.len());
        let mut out = self.stops.clone();
        if random.below(2) == 0 {
            let from = one.min(out.len() - count);
            out = out[from..from + count].to_vec();
        } else {
            let ways = self.known.ways(out[one]);
            out.sort_by_key(|&stop| ways.steps_to(stop));
            out.truncate(count);
        }
        let mut left = Vec::new();
        for stop in out {
            if let Some(at) = self.stops.iter().position(|it| *it == stop) {
                self.remove(at, &mut left);
            }
        }
        self.keep_unseen(&mut left);
        left
    }

    /// Adds stops until all of this is seen, each where it makes the way longer by little and much of it is seen. Gives the new
    /// stops.
    fn put_in(&mut self, mut left: Vec<usize>, random: &mut Random) -> Vec<usize> {
        let mut added = Vec::new();
        let mut is_left = vec![false; self.open.len()];
        // How much it counts that more is seen from a place
        let weight = 0.3 + random.part();
        while !left.is_empty() {
            let one = left[random.below(left.len())];
            for &it in &left {
                is_left[it] = true;
            }
            let (at, stop) = self.best_for(one, &is_left, weight, random);
            for &it in &left {
                is_left[it] = false;
            }
            self.insert(at, stop, &mut left);
            self.keep_unseen(&mut left);
            added.push(stop);
        }
        added
    }

    /// A place from which something is seen, and where to put it into the order.
    fn best_for(
        &mut self,
        what: usize,
        is_left: &[bool],
        weight: f64,
        random: &mut Random,
    ) -> (usize, usize) {
        let goal = what.checked_sub(self.ground_count);
        let places = match goal {
            Some(goal) => self.places_of[goal].clone(),
            None => self.known.view(self.ground, what),
        };
        // It is seen from itself, or a goal from the first of its places
        let itself = goal.map_or(what, |_| places[0] as usize);
        let mut legs = Vec::new();
        for at in 0..=self.stops.len() {
            let (before, after) = (self.before(at), self.stops.get(at).copied());
            legs.push((self.detour(before, itself, after), at));
        }
        legs.sort_unstable();
        legs.truncate(LEGS);
        let mut best = (f64::INFINITY, (legs[0].1, itself));
        let apart = places.len() / PLACES + 1;
        let some = places.iter().skip(random.below(apart)).step_by(apart);
        for place in some.map(|&place| place as usize) {
            let (mut worth, mut sees_it) = (0, false);
            for it in self.view(place) {
                worth += u32::from(is_left[it]);
                sees_it |= it == what;
            }
            // Around a corner, one place can see the other without being seen
            if !sees_it {
                continue;
            }
            let worth = f64::from(worth).powf(weight);
            for &(_, at) in &legs {
                let (before, after) = (self.before(at), self.stops.get(at).copied());
                let more = self.detour(before, place, after) + self.at_wall(place);
                let cost = (more.max(0) as f64 + LEAST_DETOUR) / worth;
                let cost = cost * (1.0 + CHANCE * random.part());
                if cost < best.0 {
                    best = (cost, (at, place));
                }
            }
        }
        best.1
    }

    /// These stops and those before and after them.
    fn around(&self, stops: &[usize]) -> Vec<usize> {
        let places = stops.iter().filter_map(|stop| {
            let at = self.stops.iter().position(|it| it == stop)?;
            self.stops
                .get(at.saturating_sub(1)..(at + 2).min(self.stops.len()))
        });
        places.flatten().copied().collect()
    }

    /// Leaves out those of these stops without which everything is still seen on the way.
    fn leave_out(&mut self, stops: Vec<usize>) {
        for stop in stops {
            let Some(at) = self.stops.iter().position(|it| *it == stop) else {
                continue;
            };
            let mut left = Vec::new();
            self.remove(at, &mut left);
            self.keep_unseen(&mut left);
            if !left.is_empty() {
                self.insert(at, stop, &mut Vec::new());
            }
        }
    }
}

/// Always gives the same numbers, so that the same map has the same plan.
#[derive(Debug)]
pub(super) struct Random(u64);

impl Default for Random {
    fn default() -> Self {
        Self(0x9E37_79B9_7F4A_7C15)
    }
}

impl Random {
    /// From 0 to 1. This is xorshift64*.
    fn part(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1_u64 << 53) as f64
    }

    /// Less than `count`, or 0.
    fn below(&mut self, count: usize) -> usize {
        ((self.part() * count as f64) as usize).min(count.saturating_sub(1))
    }
}
