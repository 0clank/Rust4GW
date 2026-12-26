//! Those who walk straight on over the same piece of ground, with nobody near. Most foes on a map do that most of the time, so their
//! steps are taken together. They are the very same as those of [`super::World::walk_around`], up to the last bit.

use std::time::Duration;

use gw_core::Position;

use super::bodies::LOOKS_EVERY;
use super::units::{ROOM, whole_groups};
use super::{THINK, TICK, World};

/// Nobody goes on for longer without a look at the ground, so that rounding cannot add up.
const MOST_STEPS: f32 = 100.0;
/// It is not worth it for fewer.
const LEAST_STEPS: f32 = 3.0;
/// Whoever comes this close to the end of a way, or to where it wants to, looks where it goes.
const CLOSE: f32 = 2.0;

/// What is known about somebody who walks straight on.
pub(super) struct Straight {
    /// The next point of its way.
    to: Position,
    /// Way per second.
    speed: f32,
    /// So many steps can be taken like this.
    steps: u32,
    /// When it looks for others who could be in its way.
    looks_at: Duration,
}

/// So many steps are found out at once.
pub(super) const AHEAD: u32 = (THINK.as_millis() / TICK.as_millis()) as u32;

/// Where everybody is, and the next steps of those who walk straight on. All lists go by the place in the list of units.
#[derive(Default)]
pub(super) struct Strides {
    at: Vec<Position>,
    walks: Vec<Walk>,
    ahead: Ahead,
}

#[derive(Clone, Copy, Default)]
struct Walk {
    to: Position,
    /// How far it gets with one step.
    far: f32,
    /// So many steps are left.
    steps: u32,
    looks_at: Duration,
    /// Its place in [`Ahead`], if its next steps are there.
    place: Option<u32>,
}

/// The next steps of several who walk at the same time, so that the computer can work on some of them at once.
#[derive(Default)]
struct Ahead {
    /// One row for each step, and in it one place for everybody. The first one is where they were before all of these steps.
    x: Vec<f32>,
    y: Vec<f32>,
    to_x: Vec<f32>,
    to_y: Vec<f32>,
    far: Vec<f32>,
    /// The step that is being taken, counted from 1.
    now: u32,
}

impl Ahead {
    fn find(&mut self) {
        self.now = 1;
        let count = self.far.len();
        let rows = (AHEAD as usize + 1) * count;
        self.x.resize(rows, 0.0);
        self.y.resize(rows, 0.0);
        if count == 0 {
            return;
        }
        for step in 0..AHEAD as usize {
            let (before, after) = self.x.split_at_mut((step + 1) * count);
            let (x, next_x) = (&before[step * count..], &mut after[..count]);
            let (before, after) = self.y.split_at_mut((step + 1) * count);
            let (y, next_y) = (&before[step * count..], &mut after[..count]);
            let to = self.to_x.iter().zip(&self.to_y).zip(&self.far);
            let next = next_x.iter_mut().zip(next_y);
            for (((x, y), ((to_x, to_y), far)), (next_x, next_y)) in
                x.iter().zip(y).zip(to).zip(next)
            {
                let at = step_towards(Position::new(*x, *y), Position::new(*to_x, *to_y), *far);
                (*next_x, *next_y) = (at.x, at.y);
            }
        }
    }

    #[inline(always)]
    fn at(&self, place: u32) -> Option<Position> {
        let place = self.now as usize * self.far.len() + place as usize;
        Some(Position::new(*self.x.get(place)?, *self.y.get(place)?))
    }
}

#[inline(always)]
fn step_towards(at: Position, to: Position, far: f32) -> Position {
    let part = far / at.distance_to(to);
    Position::new(at.x + (to.x - at.x) * part, at.y + (to.y - at.y) * part)
}

impl Strides {
    pub fn clear(&mut self, count: usize) {
        self.at.clear();
        self.at.resize(count, Position::default());
        // Nobody is there
        let nowhere = Position::new(f32::INFINITY, f32::INFINITY);
        self.at.resize(whole_groups(count), nowhere);
        self.walks.clear();
        self.walks.resize(count, Walk::default());
    }

    pub fn place(&mut self, index: usize, at: Position) {
        self.at[index] = at;
        self.walks[index].steps = 0;
    }

    pub fn begin(&mut self, index: usize, straight: Straight) {
        let Straight {
            to,
            speed,
            steps,
            looks_at,
        } = straight;
        self.walks[index] = Walk {
            to,
            far: speed * TICK.as_secs_f32(),
            steps,
            looks_at,
            place: None,
        };
    }

    pub fn at(&self, index: usize) -> Position {
        self.at[index]
    }

    /// In whole groups.
    pub fn places(&self) -> &[Position] {
        &self.at
    }

    pub fn looks_at(&self, index: usize) -> Duration {
        self.walks[index].looks_at
    }

    pub fn look_again(&mut self, index: usize, now: Duration) {
        self.walks[index].looks_at = now + LOOKS_EVERY;
    }

    /// Whether it can get further than the room that is around everybody, before the next look at who is near whom.
    pub fn is_fast(&self, index: usize) -> bool {
        self.walks[index].far * (AHEAD + 1) as f32 >= ROOM
    }

    /// Everybody is about to take a step. Finds out the next ones of all of these, unless they are still known.
    pub fn prepare(&mut self, those: impl Iterator<Item = usize>) {
        let ahead = &mut self.ahead;
        ahead.now += 1;
        if ahead.now <= AHEAD {
            return;
        }
        for list in [
            &mut ahead.x,
            &mut ahead.y,
            &mut ahead.to_x,
            &mut ahead.to_y,
            &mut ahead.far,
        ] {
            list.clear();
        }
        for (place, index) in (0..).zip(those) {
            let walk = &mut self.walks[index];
            walk.place = Some(place);
            ahead.x.push(self.at[index].x);
            ahead.y.push(self.at[index].y);
            ahead.to_x.push(walk.to.x);
            ahead.to_y.push(walk.to.y);
            ahead.far.push(walk.far);
        }
        ahead.find();
    }

    /// `None` if it has to look where it goes first.
    #[inline(always)]
    pub fn step(&mut self, index: usize) -> Option<Position> {
        let walk = &mut self.walks[index];
        let left = walk.steps.checked_sub(1)?;
        let from = self.at[index];
        let known = walk.place.and_then(|place| self.ahead.at(place));
        let at = known.unwrap_or_else(|| step_towards(from, walk.to, walk.far));
        if at == from {
            // Too slow for its distance from the middle of the map
            return None;
        }
        walk.steps = left;
        self.at[index] = at;
        Some(at)
    }

    /// Whether somebody is in a square around a place.
    pub fn is_near(&self, index: usize, place: Position, within: f32) -> bool {
        let at = self.at[index];
        (at.x - place.x).abs() < within && (at.y - place.y).abs() < within
    }
}

impl World {
    /// Whoever has just taken an ordinary step towards a point takes the next ones together with others, if nothing is in its way.
    pub(super) fn may_go_straight_on(&mut self, index: usize, to: Position) {
        if let Some(straight) = self.straight(index, to) {
            self.units.goes_straight_on(index, straight);
        }
    }

    fn straight(&self, index: usize, to: Position) -> Option<Straight> {
        let unit = &self.units[index];
        let way = unit.way.as_ref().filter(|way| way.leads_on_to(to))?;
        let looks_at = unit.around.is_free_until()?;
        let next = way.points.front()?.at;
        let at = unit.agent.position;
        let ground = self.here()?.ground.as_ref()?;
        let step = way.speed * TICK.as_secs_f32();
        let steps_in = |room: f32| (room / step - 1.0).min(MOST_STEPS);
        let left = at.distance_to(next).min(at.distance_to(to)) - CLOSE;
        // This is quicker to find out than the room on the ground
        if steps_in(left) < LEAST_STEPS {
            return None;
        }
        let steps = steps_in(ground.room(way.piece, at, next).min(left));
        (step > 0.0 && steps >= LEAST_STEPS).then_some(Straight {
            to: next,
            speed: way.speed,
            steps: steps as u32,
            looks_at,
        })
    }
}
