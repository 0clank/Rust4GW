//! Ways around walls for all but the player, whom the bot leads.
//!
//! The server of the game leads foes and heroes around walls and over bridges. Here a way goes from piece to piece of the ground, and
//! then leaves out the points in between that nobody needs.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use gw_core::quick::QuickMap;
use gw_core::{Position, Trapezoid};

use super::{Ground, edges_at};

/// How far from the end of an opening somebody goes through it, if it is wide enough. Recorded foes turn exactly at the end: of the bot
/// Mantids 141 mantids stood at -255, -14369, and on three other maps foes stood within 1 of such a corner in 75 cases, where it would
/// be one by chance. The wiki has nothing about it. The rest is for rounding.
const BESIDE: f32 = 1.0;
/// Between two points of a straight line that are looked at.
const LOOK: f32 = 40.0;
/// So many rings of cells are looked at around a point, before all pieces are.
const RINGS: i32 = 6;
/// Pieces whose heights overlap by less lie above each other, and not beside each other.
const FLAT: f32 = 1.0;

/// A point on the ground and the piece it is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Place {
    pub at: Position,
    pub piece: usize,
}

/// The best way to a piece so far.
struct Reached {
    length: f32,
    /// Where it comes onto the piece, and from which one.
    place: Place,
    before: usize,
    /// All that go on from there are known.
    is_done: bool,
}

impl Ground {
    /// The point of the ground that is nearest to this one, on this plane if one is given. If several pieces are as near, it is on
    /// the first one.
    pub(crate) fn nearest(&self, at: Position, plane: Option<u32>) -> Option<Place> {
        // This is asked very often, so it begins with the pieces close by
        let mut best = None;
        for ring in 0..RINGS {
            let pieces = self.index.ring(at, ring);
            best = self.nearest_of(best, pieces.map(|it| it as usize), at, plane);
            let seen = self.index.seen_within(at, ring);
            if let Some((_, there)) = best.filter(|(away, _)| *away < seen * seen) {
                return Some(there);
            }
        }
        let all = 0..self.walkable.trapezoids.len();
        self.nearest_of(best, all, at, plane)
            .map(|(_, there)| there)
    }

    /// The nearest point of these pieces, or `best` if that is nearer, with the square of the distance.
    fn nearest_of(
        &self,
        mut best: Option<(f32, Place)>,
        pieces: impl Iterator<Item = usize>,
        at: Position,
        plane: Option<u32>,
    ) -> Option<(f32, Place)> {
        for piece in pieces {
            let it = &self.walkable.trapezoids[piece];
            let is_better = |away: f32| match &best {
                Some((least, first)) => away < *least || away == *least && piece < first.piece,
                None => away < f32::INFINITY,
            };
            // Pieces that are too far up or down are left out before anything else is worked out
            let up = at.y.max(it.bottom.y).min(it.top.y) - at.y;
            if !is_better(up * up) || plane.is_some_and(|plane| it.plane != plane) {
                continue;
            }
            let there = within(it, at);
            let (x, y) = (there.x - at.x, there.y - at.y);
            let away = x * x + y * y;
            if is_better(away) {
                best = Some((away, Place { at: there, piece }));
            }
        }
        best
    }

    /// The points to walk to one after the other, without the start. `None` if no way leads there.
    pub(crate) fn way(&self, from: Place, to: Place) -> Option<Vec<Place>> {
        if self.is_straight(from, to) {
            return Some(vec![to]);
        }
        let all = self.over_pieces(from, to)?;
        let mut way = Vec::new();
        let mut last = from;
        for pair in all.windows(2) {
            if !self.is_straight(last, pair[1]) {
                way.push(pair[0]);
                last = pair[0];
            }
        }
        way.push(to);
        Some(way)
    }

    /// The point so far ahead on the way from a point on a plane to another one, or the other one if that is nearer. `None` if no way
    /// leads there.
    pub(crate) fn ahead(&self, from: (Position, u32), to: Position, far: f32) -> Option<Position> {
        let start = self.nearest(from.0, Some(from.1))?;
        let way = self.way(start, self.nearest(to, None)?)?;
        let (mut at, mut left) = (start.at, far);
        for Place { at: next, .. } in way {
            let length = at.distance_to(next);
            if length > left {
                let part = left / length;
                let (x, y) = (next.x - at.x, next.y - at.y);
                return Some(Position::new(at.x + x * part, at.y + y * part));
            }
            (at, left) = (next, left - length);
        }
        Some(to)
    }

    fn is_straight(&self, from: Place, to: Place) -> bool {
        let last = self.straight_towards(from, to.at);
        last.at == to.at && self.plane_of(last.piece) == self.plane_of(to.piece)
    }

    /// How far somebody gets in a straight line, before a wall or up to this point.
    pub(crate) fn straight_towards(&self, from: Place, to: Position) -> Place {
        let steps = (from.at.distance_to(to) / LOOK).ceil().max(1.0);
        let mut last = from;
        for step in 1..=steps as usize {
            let part = step as f32 / steps;
            let at = if step == steps as usize {
                to
            } else {
                Position::new(
                    from.at.x + (to.x - from.at.x) * part,
                    from.at.y + (to.y - from.at.y) * part,
                )
            };
            match self.step(last.piece, last.at, at) {
                Some(piece) => last = Place { at, piece },
                None => break,
            }
        }
        last
    }

    /// How far somebody gets from one point to another in a straight line, before a wall.
    pub fn before_wall(&self, from: Position, plane: u32, to: Position) -> Position {
        let start = self.nearest(from, Some(plane));
        start.map_or(from, |start| self.straight_towards(start, to).at)
    }

    fn over_pieces(&self, from: Place, to: Place) -> Option<Vec<Place>> {
        // Whole units, because the heap has to order them
        let whole = |way: f32| way.max(0.0) as u32;
        let mut open = BinaryHeap::from([(Reverse(0), from.piece)]);
        let mut best = QuickMap::<usize, Reached>::default();
        let start = Reached {
            length: 0.0,
            place: from,
            before: from.piece,
            is_done: false,
        };
        best.insert(from.piece, start);
        while let Some((_, piece)) = open.pop() {
            if piece == to.piece {
                break;
            }
            let reached = best.get_mut(&piece)?;
            if std::mem::replace(&mut reached.is_done, true) {
                continue;
            }
            let Reached { length, place, .. } = *reached;
            for next in self.linked(piece) {
                let known = best.get(&next);
                if known.is_some_and(|it| it.is_done) {
                    continue;
                }
                let at = self.opening(piece, next, place.at);
                let length = length + place.at.distance_to(at);
                if known.is_none_or(|it| length < it.length) {
                    let reached = Reached {
                        length,
                        place: Place { at, piece: next },
                        before: piece,
                        is_done: false,
                    };
                    best.insert(next, reached);
                    open.push((Reverse(whole(length + at.distance_to(to.at))), next));
                }
            }
        }
        let mut way = vec![to];
        let mut piece = to.piece;
        while piece != from.piece {
            let reached = best.get(&piece)?;
            way.push(reached.place);
            piece = reached.before;
        }
        way.reverse();
        Some(way)
    }

    /// Where one goes from a piece to a linked one, near a point.
    fn opening(&self, from: usize, to: usize, near: Position) -> Position {
        let pieces = &self.walkable.trapezoids;
        let (one, other) = (&pieces[from], &pieces[to]);
        let low = one.bottom.y.max(other.bottom.y);
        let high = one.top.y.min(other.top.y);
        let y = if high - low <= FLAT {
            (low + high) / 2.0
        } else {
            between(near.y, low, high)
        };
        let ((left, right), (other_left, other_right)) = (edges_at(one, y), edges_at(other, y));
        // Beside each other, both ends are the same
        let (left, right) = (left.max(other_left), right.min(other_right));
        Position::new(between(near.x, left, right), y)
    }
}

/// The number between two others that is nearest to this one, and not quite at their edge.
fn between(number: f32, low: f32, high: f32) -> f32 {
    if high - low <= 2.0 * BESIDE {
        return (low + high) / 2.0;
    }
    number.clamp(low + BESIDE, high - BESIDE)
}

/// The point of a piece that is nearest to this one.
pub(super) fn within(piece: &Trapezoid, at: Position) -> Position {
    let y = at.y.max(piece.bottom.y).min(piece.top.y);
    let (left, right) = edges_at(piece, y);
    let level = Position::new(at.x.max(left).min(right), y);
    // Beside a slanted side, a point further up or down is nearer than the one at the same height
    let (low, high) = (&piece.bottom, &piece.top);
    let side = match (at.x < left, at.x > right) {
        (true, _) => (low.left, high.left),
        (_, true) => (low.right, high.right),
        _ => return level,
    };
    let (x, y) = (side.1 - side.0, high.y - low.y);
    let length = x * x + y * y;
    if x == 0.0 || length == 0.0 {
        return level;
    }
    let part = ((at.x - side.0) * x + (at.y - low.y) * y) / length;
    let part = part.clamp(0.0, 1.0);
    let beside = Position::new(side.0 + x * part, low.y + y * part);
    match beside.distance_to(at) < level.distance_to(at) {
        true => beside,
        false => level,
    }
}
