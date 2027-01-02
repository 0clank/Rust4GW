//! Which places to go to in which order, so that everything is seen on a short way.

use std::ops::Range;
use std::rc::Rc;

use gw_core::math;
use gw_core::quick::QuickMap;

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
    /// The goals that are reached at each place, one place after the other, and where those of each place begin.
    goals_at: Vec<u32>,
    goals_begin: Vec<u32>,
    /// The places at which each goal is reached.
    places_of: Vec<Rc<[u32]>>,
    /// How often each of `open` that is true is seen on the way.
    seen: Vec<u32>,
    is_ground_open: bool,
    /// What is seen on legs, once somebody has asked, and how often [`Known`] had forgotten all legs before.
    sights: QuickMap<(usize, usize), Rc<Sight>>,
    forgotten: usize,
    /// For [`Self::sight`], with 0 for everything.
    times: Vec<u32>,
    /// Only every so many places on a way are looked from. Who sees far sees the same from the next one.
    apart: usize,
    ground: &'a WalkMap,
    known: &'a mut Known,
}

/// A part of the way from one stop to the next one, or its end.
struct Leg {
    before: usize,
    after: Option<usize>,
    length: i64,
}

/// What is seen from a leg.
struct Sight {
    /// Only what has to be seen, and from how many places. Whatever is seen for longer comes later.
    sees: Vec<(u32, u32)>,
    /// For how much it counts to find that out: see [`Known::work`].
    work: usize,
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
        let mut places_of = Vec::new();
        for goal in goals {
            let places = known.around(ground, goal.at, goal.reach);
            open.push(!places.is_empty());
            places_of.push(places);
        }
        let (goals_at, goals_begin) = by_place(&places_of, ground_count);
        let mut plan = Self {
            start,
            stops,
            seen: vec![0; open.len()],
            is_ground_open: open[..ground_count].contains(&true),
            sights: QuickMap::default(),
            forgotten: known.forgotten,
            times: vec![0; open.len()],
            open,
            ground_count,
            goals_at,
            goals_begin,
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
            let allowed = WARMTH * (1.0 - done) * -math::ln_f64(random.part().max(1e-9));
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
                let goals = &self.goals_at[self.goals_of(place)];
                passes.extend(goals.iter().map(|&goal| goal as usize - self.ground_count));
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

    /// By how much a stop makes the way longer. After the last stop nothing comes, which costs nothing.
    fn detour(&mut self, leg: &Leg, stop: usize) -> i64 {
        let there = self.known.length(leg.before, stop);
        // The way back has the same length, and the ways from the stop may not be known
        let back = leg.after.map(|after| self.known.length(after, stop));
        there + back.unwrap_or(0) - leg.length
    }

    /// It is at least so much.
    fn least_detour(&self, leg: &Leg, stop: usize) -> i64 {
        let there = self.known.least_length(leg.before, stop);
        let back = leg.after.map(|after| self.known.least_length(after, stop));
        there + back.unwrap_or(0) - leg.length
    }

    /// The parts of the way, and at last its end, where a stop can be added.
    fn legs(&mut self) -> Vec<Leg> {
        let legs = (0..=self.stops.len()).map(|at| {
            let (before, after) = (self.before(at), self.stops.get(at).copied());
            self.known.uses_ways(before);
            let length = after.map_or(0, |after| self.known.length(before, after));
            Leg {
                before,
                after,
                length,
            }
        });
        legs.collect()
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
            length += self.known.length(self.before(at), stop) + self.at_wall(stop);
        }
        length
    }

    /// Where the goals that are reached at a place are in [`Self::goals_at`].
    fn goals_of(&self, place: usize) -> Range<usize> {
        self.goals_begin[place] as usize..self.goals_begin[place + 1] as usize
    }

    /// What is seen from a place and has to be seen: ground and goals. The ground only if there is any that has to be seen, and then also
    /// what does not, which [`Self::open`] tells.
    fn view(&mut self, place: usize) -> (Option<Rc<[u32]>>, Range<usize>) {
        let (ground, count) = match self.is_ground_open {
            true => {
                let ground = self.known.view(self.ground, place);
                let count = ground.len();
                (Some(ground), count)
            }
            false => (None, self.known.view_count(self.ground, place)),
        };
        self.known.work += count;
        (ground, self.goals_of(place))
    }

    /// The places on the way from which one looks around, also from its end. Its start is the end of the leg before.
    fn leg(&mut self, from: usize, to: usize) -> impl DoubleEndedIterator<Item = usize> + use<> {
        let leg = self.known.leg(self.ground, from, to);
        let last = leg.len().saturating_sub(1);
        let count = leg.len().div_ceil(self.apart);
        let apart = self.apart;
        (0..count).map(move |at| leg[last - at * apart] as usize)
    }

    fn sight(&mut self, from: usize, to: usize) -> Rc<Sight> {
        if self.forgotten != self.known.forgotten {
            self.forgotten = self.known.forgotten;
            self.sights.clear();
        }
        if let Some(sight) = self.sights.get(&(from, to)) {
            self.known.work += sight.work;
            return sight.clone();
        }
        let places = self.leg(from, to);
        let begun = self.known.work;
        let mut sees = Vec::new();
        let mut times = std::mem::take(&mut self.times);
        for place in places.rev() {
            let (ground, goals) = self.view(place);
            let mut see = |it: u32| {
                let times = &mut times[it as usize];
                if *times == 0 {
                    sees.push(it);
                }
                *times += 1;
            };
            self.goals_at[goals].iter().rev().for_each(|&it| see(it));
            let ground = ground.iter().flat_map(|ground| ground.iter().rev());
            let ground = ground.filter(|&&it| self.open[it as usize]);
            ground.for_each(|&it| see(it));
        }
        let work = self.known.work - begun;
        let sees = sees.into_iter().rev();
        let sees = sees.map(|it| (it, std::mem::take(&mut times[it as usize])));
        let sees = sees.collect();
        self.times = times;
        let sight = Rc::new(Sight { sees, work });
        self.sights.insert((from, to), sight.clone());
        sight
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
        for &(it, times) in &self.sight(from, to).sees {
            self.seen[it as usize] += times;
        }
    }

    /// Takes a leg out of the count again, and notes what is not seen any more.
    fn uncount(&mut self, from: usize, to: Option<usize>, left: &mut Vec<usize>) {
        let Some(to) = to else {
            return;
        };
        for &(it, times) in &self.sight(from, to).sees {
            let seen = &mut self.seen[it as usize];
            *seen = seen.saturating_sub(times);
            if *seen == 0 {
                left.push(it as usize);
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
            let from = out[one];
            let known = &mut *self.known;
            let least = out.iter().map(|&stop| known.least_length(from, stop));
            let nearest = lowest(count, least.collect(), |at| known.length(from, out[at]));
            out = nearest.into_iter().map(|(_, at)| out[at]).collect();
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
        let mut weight = Weight::new(0.3 + random.part());
        while !left.is_empty() {
            let one = left[random.below(left.len())];
            for &it in &left {
                is_left[it] = true;
            }
            let (at, stop) = self.best_for(one, &is_left, &mut weight, random);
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
        weight: &mut Weight,
        random: &mut Random,
    ) -> (usize, usize) {
        let goal = what.checked_sub(self.ground_count);
        let places = match goal {
            Some(goal) => self.places_of[goal].clone(),
            None => self.known.view(self.ground, what),
        };
        // It is seen from itself, or a goal from the first of its places
        let itself = goal.map_or(what, |_| places[0] as usize);
        let legs = self.legs();
        let least = legs.iter().map(|leg| self.least_detour(leg, itself));
        let least = least.collect();
        let closest = lowest(LEGS, least, |at| self.detour(&legs[at], itself));
        let mut best = (f64::INFINITY, (closest[0].1, itself));
        let apart = places.len() / PLACES + 1;
        let some = places.iter().skip(random.below(apart)).step_by(apart);
        for place in some.map(|&place| place as usize) {
            let (mut worth, mut sees_it) = (0, false);
            let (ground, goals) = self.view(place);
            let mut see = |it: u32| {
                worth += u32::from(is_left[it as usize]);
                sees_it |= it as usize == what;
            };
            // Nothing is left of what does not have to be seen
            ground
                .iter()
                .flat_map(|it| it.iter())
                .for_each(|&it| see(it));
            self.goals_at[goals].iter().for_each(|&it| see(it));
            // Around a corner, one place can see the other without being seen
            if !sees_it {
                continue;
            }
            let worth = weight.of(worth);
            let wall = self.at_wall(place);
            for &(_, at) in &closest {
                let more = self.detour(&legs[at], place) + wall;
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
            let (before, after) = (self.before(at), self.stops.get(at + 1).copied());
            let past = after.map(|after| self.sight(before, after));
            let there = self.sight(before, stop);
            let back = after.map(|after| self.sight(stop, after));
            if self.sees_all_without(past.as_deref(), [Some(&*there), back.as_deref()]) {
                self.stops.remove(at);
            } else {
                // For putting it in again
                let all = [Some(there), back, past];
                self.known.work += all.iter().flatten().map(|it| it.work).sum::<usize>();
            }
        }
    }

    /// Whether everything is still seen on the way with one leg more and others less. Only if it is, that is counted so from now on.
    fn sees_all_without(&mut self, more: Option<&Sight>, less: [Option<&Sight>; 2]) -> bool {
        let more = more.map_or(&[][..], |it| &it.sees);
        for &(it, times) in more {
            self.seen[it as usize] += times;
        }
        let less = less.into_iter().flatten().flat_map(|it| &it.sees);
        let mut is_only_here = |&&(it, times): &&(u32, u32)| {
            let seen = &mut self.seen[it as usize];
            *seen = seen.saturating_sub(times);
            *seen == 0
        };
        let Some(end) = less.clone().position(|it| is_only_here(&it)) else {
            return true;
        };
        for &(it, times) in less.take(end + 1) {
            self.seen[it as usize] += times;
        }
        for &(it, times) in more {
            self.seen[it as usize] -= times;
        }
        false
    }
}

/// The goals of all places, one place after the other, and where those of each begin. `places_of` are the places of each goal, and goals
/// are numbered after the places.
fn by_place(places_of: &[Rc<[u32]>], place_count: usize) -> (Vec<u32>, Vec<u32>) {
    // One further on than where they belong, because filling the list moves them there
    let mut begins = vec![0; place_count + 2];
    for &place in places_of.iter().flat_map(|places| places.iter()) {
        begins[place as usize + 2] += 1;
    }
    let mut count = 0;
    for begin in &mut begins {
        count += *begin;
        *begin = count;
    }
    let mut goals_at = vec![0; count as usize];
    for (places, goal) in places_of.iter().zip(place_count as u32..) {
        for &place in places.iter() {
            let next = &mut begins[place as usize + 1];
            goals_at[*next as usize] = goal;
            *next += 1;
        }
    }
    begins.pop();
    (goals_at, begins)
}

/// For how much it counts that so many things are seen: their number to this power. That takes long to find out, and the numbers are
/// small and come again and again.
struct Weight {
    power: f64,
    known: Vec<Option<f64>>,
}

impl Weight {
    fn new(power: f64) -> Self {
        Self {
            power,
            known: Vec::new(),
        }
    }

    fn of(&mut self, count: u32) -> f64 {
        let place = count as usize;
        if place >= self.known.len() {
            self.known.resize(place + 1, None);
        }
        *self.known[place].get_or_insert_with(|| math::powf_f64(f64::from(count), self.power))
    }
}

/// The lowest of some values with their numbers, in their order. `least` says for each how low it can be, because it takes long to find
/// the value itself.
fn lowest(count: usize, least: Vec<i64>, mut value: impl FnMut(usize) -> i64) -> Vec<(i64, usize)> {
    let mut least: Vec<_> = least.into_iter().zip(0..).collect();
    least.sort_unstable();
    let mut lowest = Vec::with_capacity(count + 1);
    for (least, at) in least {
        let is_too_high = |last: &(i64, usize)| last.0 < least;
        if lowest.len() == count && lowest.last().is_some_and(is_too_high) {
            break;
        }
        let new = (value(at), at);
        let place = lowest.partition_point(|it| *it < new);
        lowest.insert(place, new);
        lowest.truncate(count);
    }
    lowest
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lowest_values_are_found_without_asking_for_all() {
        let values = [7, 5, 9, 5, 30];
        let mut asked = Vec::new();
        let lowest = lowest(2, vec![6, 5, 0, 1, 20], |at| {
            asked.push(at);
            values[at]
        });
        assert_eq!(lowest, [(5, 1), (5, 3)]);
        // The first one is at least 6 and the last one at least 20
        assert_eq!(asked, [2, 3, 1]);
    }
}
