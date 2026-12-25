//! Bodies in the way: foes and the party cannot walk through each other.
//!
//! The wiki says who stops whom: <https://wiki.guildwars.com/wiki/Body_block>. How near they get and how they pass each other is
//! from the recordings of eight vanquishes. Between foes and the party, with its spirits and minions, there was next to nobody
//! closer than 60, and nearly all of those who walked around somebody passed 75 to 85 away, without getting slower. That was the
//! same for all kinds of foes, and on another level of the ground too. Foes among themselves, the party among itself, and the dead
//! were at any distance.

use std::time::Duration;

use gw_core::{AgentId, AgentKind, Allegiance, Instance, Position};

use super::World;
use crate::ms;
use crate::unit::{Role, Unit};

/// Between the middles of two bodies that touch.
pub(super) const TOUCHING: f32 = 80.0;
/// Far from the middle of a map, places are no more exact than this.
const ROUNDING: f32 = 0.05;
/// Whoever walks looks around for bodies this often, and this far, so that none can come up to it in between.
const LOOKS_EVERY: Duration = ms(100);
const LOOKS: f32 = 220.0;
/// So long after it last touched somebody, it is past.
const PAST: Duration = ms(500);

/// The bodies near somebody who walks, and how it gets past them.
#[derive(Default)]
pub(crate) struct Around {
    /// With their places in the list of units, which can be others by now.
    near: Vec<(usize, AgentId)>,
    looked_at: Option<Duration>,
    detour: Option<Detour>,
}

#[derive(Clone, Copy)]
struct Detour {
    is_left: bool,
    /// The other side was tried already.
    has_turned: bool,
    until: Duration,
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
        self.look_for_bodies(index);
        let now = self.now;
        let from = self.units[index].agent.position;
        if self.units[index].around.near.is_empty() {
            self.units[index].around.detour = None;
            return Some(next);
        }
        let bodies: Vec<Position> = self.bodies_near(index).collect();
        let Some(body) = bodies.iter().find(|body| leads_into(from, next, **body)) else {
            let detour = &mut self.units[index].around.detour;
            *detour = detour.filter(|it| it.until > now);
            return Some(next);
        };
        let away = from.distance_to(*body);
        let step = from.distance_to(next);
        let direction = |to: Position| (to.y - body.y).atan2(to.x - body.x);
        let own = direction(from);
        let turn = (direction(goal) - own + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        // Somebody stands on the goal, and this is as near as it gets
        let beside = goal.distance_to(*body);
        if beside < 1.0 || beside < TOUCHING && turn.abs() * away <= step {
            return None;
        }
        let detour = self.units[index].around.detour;
        let mut detour = detour.filter(|it| it.until > now).unwrap_or(Detour {
            is_left: turn > 0.0,
            has_turned: false,
            until: now + PAST,
        });
        loop {
            let angle = step / away.max(1.0);
            let angle = if detour.is_left { angle } else { -angle };
            let beside = body.towards(own + angle, away.max(TOUCHING.min(away + ROUNDING)));
            let mut others = bodies.iter().filter(|other| *other != body);
            if !others.any(|other| leads_into(from, beside, *other)) && is_ground(self, beside) {
                detour.until = now + PAST;
                self.units[index].around.detour = Some(detour);
                return Some(beside);
            }
            // Whoever wants to a place that somebody stands on does not run to and fro in front of it
            if detour.has_turned || goal.distance_to(*body) < TOUCHING {
                self.units[index].around.detour = Some(detour);
                return None;
            }
            detour.has_turned = true;
            detour.is_left = !detour.is_left;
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
        let mut near = std::mem::take(&mut self.units[index].around.near);
        near.clear();
        let walker = &self.units[index];
        let at = walker.agent.position;
        for (place, unit) in self.units.iter().enumerate() {
            let other = unit.agent.position;
            if (other.x - at.x).abs() < LOOKS
                && (other.y - at.y).abs() < LOOKS
                && blocks(walker, unit, self.map.instance)
            {
                near.push((place, unit.id()));
            }
        }
        let around = &mut self.units[index].around;
        around.near = near;
        around.looked_at = Some(now);
    }

    fn bodies_near(&self, index: usize) -> impl Iterator<Item = Position> {
        let near = self.units[index].around.near.iter();
        near.filter_map(|(place, id)| {
            let unit = self.units.get(*place).filter(|unit| unit.id() == *id);
            let unit = unit.or_else(|| self.find(*id).map(|place| &self.units[place]))?;
            unit.is_up().then_some(unit.agent.position)
        })
    }
}
