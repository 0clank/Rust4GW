//! Bodies in the way: foes and the party cannot walk through each other.
//!
//! The wiki says who stops whom: <https://wiki.guildwars.com/wiki/Body_block>. How near they get and how they pass each other is
//! from the recordings of eight vanquishes. Between foes and the party, with its spirits and minions, there was next to nobody
//! closer than 60, and nearly all of those who walked around somebody passed 75 to 85 away, without getting slower. That was the
//! same for all kinds of foes, and on another level of the ground too. Foes among themselves, the party among itself, and the dead
//! were at any distance.

use std::time::Duration;

use gw_core::{AgentId, AgentKind, Allegiance, Instance, Position, math};

use super::World;
use crate::ms;
use crate::unit::{Role, Unit};

/// Between the middles of two bodies that touch.
pub(super) const TOUCHING: f32 = 80.0;
/// Far from the middle of a map, places are no more exact than this.
const ROUNDING: f32 = 0.05;
/// Whoever walks looks around for bodies this often, and this far, so that none can come up to it in between.
pub(super) const LOOKS_EVERY: Duration = ms(100);
pub(super) const LOOKS: f32 = 220.0;
/// So long after it last touched somebody, it is past.
const PAST: Duration = ms(500);
/// Steps after which it can have been around once.
const ROUND: f32 = 4.0;
/// Half way around a body. Whoever had to go further along others than that did not only pass one.
const PASSES_ONE: f32 = std::f32::consts::PI * TOUCHING;

/// The bodies near somebody who walks, and how it gets past them.
#[derive(Default)]
pub(crate) struct Around {
    near: Vec<Near>,
    looked_at: Option<Duration>,
    detour: Option<Detour>,
    /// Where it was when the others turned out to stand all around it, and the middle of them. It stays there until one of them
    /// moves, or until it got out in another way.
    held: Option<(Position, Position)>,
    /// When it last found no way past the others.
    stopped_at: Option<Duration>,
}

impl Around {
    /// When it has to look again, if nobody was in its way until now.
    pub fn is_free_until(&self) -> Option<Duration> {
        let is_free = self.near.is_empty() && self.detour.is_none() && self.held.is_none();
        let looks_at = self.looked_at.map(|at| at + LOOKS_EVERY);
        looks_at.filter(|_| is_free)
    }

    /// And has seen nobody.
    pub fn has_looked(&mut self, now: Duration) {
        self.looked_at = Some(now);
    }
}

struct Near {
    /// The place in the list of units, which can be another one's by now.
    place: usize,
    id: AgentId,
    seen_at: Position,
}

#[derive(Clone, Copy)]
struct Detour {
    is_left: bool,
    /// The other side was tried already.
    has_turned: bool,
    until: Duration,
    /// Where it met them, and how far it went along them since.
    began: Position,
    way: f32,
    /// How far it went along any of them, also after one has moved.
    whole: f32,
    /// Where it wants to.
    goal: Position,
}

/// Friends walk through each other, and whoever could fight each other does not. In the recordings the player and the heroes also had
/// to go around NPCs and animals. Minions walked through NPCs.
fn blocks(walker: &Unit, other: &Unit, instance: Instance) -> bool {
    if other.agent.kind != AgentKind::Living || !other.is_up() {
        return false;
    }
    let is_made = other.spirit.is_some() || other.minion.is_some();
    match other.role {
        Role::Npc { .. } if !is_made && other.agent.allegiance == Allegiance::Animal => true,
        Role::Npc { .. } if !is_made => instance == Instance::Explorable && walker.minion.is_none(),
        _ => walker.is_against(other),
    }
}

/// Whether a step leads into somebody. Who already stands in somebody can always walk out.
fn leads_into(from: Position, next: Position, body: Position) -> bool {
    let away = next.distance_to(body);
    away < TOUCHING && away + ROUNDING < from.distance_to(body)
}

/// A step around a body, with the same distance to it.
fn step_around(from: Position, body: Position, step: f32, is_left: bool) -> Position {
    let away = from.distance_to(body);
    let angle = math::atan2(from.y - body.y, from.x - body.x);
    let turn = step / away.max(1.0);
    let turn = if is_left { turn } else { -turn };
    body.towards(angle + turn, away.max(TOUCHING.min(away + ROUNDING)))
}

fn middle_of(bodies: &[Position]) -> Position {
    let count = bodies.len().max(1) as f32;
    let (x, y) = bodies
        .iter()
        .fold((0.0, 0.0), |(x, y), it| (x + it.x, y + it.y));
    Position::new(x / count, y / count)
}

impl World {
    /// Where a step ends if there are bodies in the way: beside them, on the side that is nearer to the goal, or on the other one.
    /// `None` if there is no way past them. `is_ground` tells whether somebody can stand at a point.
    pub(super) fn step_past_bodies(
        &mut self,
        index: usize,
        next: Position,
        goal: Position,
        is_ground: impl Fn(&Self, Position) -> bool,
    ) -> Option<Position> {
        let beside = self.look_past_bodies(index, next, goal, is_ground);
        if beside.is_none() {
            self.units[index].around.stopped_at = Some(self.now);
        }
        beside
    }

    /// Whether others stand in its way, and it has found none past them for a while.
    pub(super) fn is_stopped_by_bodies(&self, index: usize) -> bool {
        let around = &self.units[index].around;
        let detour = around.detour.filter(|it| it.until > self.now);
        detour.is_some_and(|it| it.whole > PASSES_ONE)
            || around
                .stopped_at
                .is_some_and(|at| self.now <= at + LOOKS_EVERY)
    }

    fn look_past_bodies(
        &mut self,
        index: usize,
        next: Position,
        goal: Position,
        is_ground: impl Fn(&Self, Position) -> bool,
    ) -> Option<Position> {
        self.look_for_bodies(index);
        let now = self.now;
        let from = self.units[index].agent.position;
        if self.units[index].around.near.is_empty() {
            let around = &mut self.units.quietly(index).around;
            (around.detour, around.held) = (None, None);
            return Some(next);
        }
        let bodies: Vec<Position> = self.bodies_near(index).collect();
        let step = from.distance_to(next);
        let detour = self.units[index].around.detour.filter(|it| {
            // The way around for another goal can be the long one for this one
            it.until > now && it.goal.distance_to(goal) < 2.0 * TOUCHING
        });
        // Along the others until it is nearer to the goal than where it met them, or it would walk back into a pocket between them
        let is_nearer = |it: Detour| from.distance_to(goal) < it.began.distance_to(goal);
        // Beside those who stand on the goal there is nothing to look for
        let is_there = from.distance_to(goal) < 2.0 * TOUCHING
            && bodies.iter().any(|body| goal.distance_to(*body) < TOUCHING);
        let goes_on = !is_there && detour.is_some_and(|it| it.way > 0.0 && !is_nearer(it));
        let in_front = bodies.iter().find(|body| leads_into(from, next, **body));
        let beside = || {
            bodies
                .iter()
                .find(|body| from.distance_to(**body) < TOUCHING + step)
        };
        let Some(body) = in_front.or_else(|| goes_on.then(beside).flatten()) else {
            // Whom it meets next, it meets anew
            self.units.quietly(index).around.detour = detour.map(|it| Detour { way: 0.0, ..it });
            return Some(next);
        };
        let away = from.distance_to(*body);
        let direction = |to: Position| math::atan2(to.y - body.y, to.x - body.x);
        let own = direction(from);
        let turn = (direction(goal) - own + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        // Somebody stands on the goal, and this is as near as it gets
        let beside = goal.distance_to(*body);
        if beside < 1.0 || beside < TOUCHING && turn.abs() * away <= step {
            return None;
        }
        let mut detour = detour.unwrap_or(Detour {
            is_left: turn > 0.0,
            has_turned: false,
            until: now + PAST,
            began: from,
            way: 0.0,
            whole: 0.0,
            goal,
        });
        if detour.way == 0.0 {
            detour.began = from;
        }
        let middle = middle_of(&bodies);
        let is_held = |(at, by): (Position, Position)| {
            from.distance_to(at) < 2.0 * TOUCHING && by.distance_to(middle) < 1.0
        };
        if self.units[index].around.held.is_some_and(is_held) {
            return None;
        }
        // Back where it began: they stand all around it
        if detour.way > ROUND * step && from.distance_to(detour.began) < ROUND / 2.0 * step {
            let around = &mut self.units.quietly(index).around;
            (around.detour, around.held) = (None, Some((from, middle)));
            return None;
        }
        // Whoever wants to a place that somebody stands on does not run around the others too
        let is_taken = goal.distance_to(*body) < TOUCHING;
        let touched = bodies
            .iter()
            .filter(|it| *it != body && !is_taken && from.distance_to(**it) < TOUCHING + step);
        let touched: Vec<_> = std::iter::once(body).chain(touched).collect();
        loop {
            let free = touched.iter().find_map(|body| {
                let beside = step_around(from, **body, step, detour.is_left);
                let is_free = !bodies.iter().any(|it| leads_into(from, beside, *it));
                (is_free && is_ground(self, beside)).then_some(beside)
            });
            if let Some(beside) = free {
                detour.until = now + PAST;
                detour.way += step;
                detour.whole += step;
                self.units.quietly(index).around.detour = Some(detour);
                return Some(beside);
            }
            if detour.has_turned || is_taken {
                self.units.quietly(index).around.detour = Some(detour);
                return None;
            }
            detour.has_turned = true;
            detour.is_left = !detour.is_left;
            (detour.began, detour.way) = (from, 0.0);
        }
    }

    /// Whether this step leads into somebody who was near a moment ago.
    pub(super) fn is_body_in_the_way(&self, index: usize, next: Position) -> bool {
        let from = self.units[index].agent.position;
        let mut bodies = self.bodies_near(index);
        bodies.any(|body| leads_into(from, next, body))
    }

    fn look_for_bodies(&mut self, index: usize) {
        let now = self.now;
        let around = &self.units[index].around;
        if around.looked_at.is_some_and(|at| now < at + LOOKS_EVERY) {
            return;
        }
        let mut near = std::mem::take(&mut self.units.quietly(index).around.near);
        let before: Vec<_> = near.drain(..).map(|it| (it.id, it.seen_at)).collect();
        let walker = &self.units[index];
        let at = walker.agent.position;
        for (place, unit) in self.units.near(at, LOOKS) {
            let other = unit.agent.position;
            if (other.x - at.x).abs() < LOOKS
                && (other.y - at.y).abs() < LOOKS
                && blocks(walker, unit, self.map.instance)
            {
                near.push(Near {
                    place,
                    id: unit.id(),
                    seen_at: other,
                });
            }
        }
        // Along somebody who moves it would go wherever that one goes
        let has_moved = near.iter().any(|it| {
            let is_close = it.seen_at.distance_to(at) < 2.0 * TOUCHING;
            let last = before.iter().find(|(id, _)| *id == it.id);
            is_close && last.is_some_and(|(_, place)| place.distance_to(it.seen_at) > 1.0)
        });
        let around = &mut self.units.quietly(index).around;
        if let Some(detour) = around.detour.as_mut().filter(|_| has_moved) {
            detour.way = 0.0;
        }
        around.near = near;
        around.looked_at = Some(now);
    }

    fn bodies_near(&self, index: usize) -> impl Iterator<Item = Position> {
        let near = self.units[index].around.near.iter();
        near.filter_map(|Near { place, id, .. }| {
            let unit = self.units.get(*place).filter(|unit| unit.id() == *id);
            let unit = unit.or_else(|| self.find(*id).map(|place| &self.units[place]))?;
            unit.is_up().then_some(unit.agent.position)
        })
    }
}
