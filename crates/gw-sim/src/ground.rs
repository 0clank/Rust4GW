//! Walkable ground with walls, bridges and gaps.

use std::collections::BTreeSet;

use gw_core::{Edge, Position, Trapezoid, Walkable};

pub(crate) use lake::Lake;
pub(crate) use way::Place;

mod lake;
mod way;

/// How far beside a trapezoid still counts as on it, for rounding.
const ROUNDING: f32 = 0.01;

/// The walkable ground of a map, drawn with characters or put together from trapezoids.
///
/// ```
/// use gw_core::Position;
/// use gw_sim::Ground;
///
/// // A street from left to right, and over it a bridge from the lower to the upper bank
/// let ground = Ground::drawn(&[
///     "#####", // y from 600 to 800
///     ".....",
///     "#####",
///     "#####", // y from 0 to 200
/// ])
/// .plane(&[
///     "..#..",
///     "..#..",
///     "..#..",
///     ".....",
/// ])
/// // Its lower end is open to the street, the upper end is not joined yet
/// .joined((0, Position::new(500.0, 100.0)), (1, Position::new(500.0, 210.0)));
/// ```
#[derive(Clone, Debug)]
pub struct Ground {
    terrain: Option<Terrain>,
    props: Vec<Vec<[f32; 4]>>,
    walkable: Walkable,
    /// The pieces linked to each piece.
    near: Vec<Vec<usize>>,
    planes: u32,
    closed: BTreeSet<u32>,
    /// The game client finds no way around the walls for the player.
    hides_ways: bool,
}

/// How high the land is, in rows from north to south, each from west to east.
#[derive(Clone, Debug)]
pub struct Terrain {
    /// Where the first point is.
    pub west: f32,
    pub north: f32,
    /// From one point to the next.
    pub apart: f32,
    /// Points in a row.
    pub columns: usize,
    /// More is higher.
    pub heights: Vec<f32>,
}

/// Whoever shoots or is shot at is seen this high above the ground. A projectile needs a clear line of sight, not a clear way to
/// fly: https://wiki.guildwars.com/wiki/Projectile. Tried out with 7,467 attacks from afar in recordings of three maps: something is
/// in the way of 410 of the 412 that the game stopped, and of 6% of those that hit.
const EYES: f32 = 83.0;
/// Between two points that are looked at.
const LOOK: f32 = 40.0;

impl Terrain {
    /// Between the four points around it. Outside it is as high as at the edge.
    fn height(&self, at: Position) -> f32 {
        let point = |column: usize, row: usize| {
            let place = row * self.columns + column;
            self.heights.get(place).copied().unwrap_or(0.0)
        };
        let rows = self.heights.len() / self.columns.max(1);
        let place = |way: f32, count: usize| {
            let way = (way / self.apart).clamp(0.0, count.saturating_sub(1) as f32);
            let first = (way as usize).min(count.saturating_sub(2));
            (first, way - first as f32)
        };
        let (column, right) = place(at.x - self.west, self.columns);
        let (row, down) = place(self.north - at.y, rows);
        let along = |row| point(column, row) * (1.0 - right) + point(column + 1, row) * right;
        along(row) * (1.0 - down) + along(row + 1) * down
    }

    /// Whether no land is higher than the line between the two.
    fn is_clear(&self, from: Position, to: Position) -> bool {
        let (first, last) = (self.height(from), self.height(to));
        let looks = (from.distance_to(to) / LOOK) as u32;
        (1..looks).all(|look| {
            let part = look as f32 / looks as f32;
            let at = Position::new(
                from.x + (to.x - from.x) * part,
                from.y + (to.y - from.y) * part,
            );
            self.height(at) <= first + (last - first) * part + EYES
        })
    }
}

/// Whether the line between two points goes through a block.
fn is_through(block: &[[f32; 4]], first: [f32; 3], last: [f32; 3]) -> bool {
    let away = |[a, b, c, d]: [f32; 4], [x, y, z]: [f32; 3]| x * a + y * b + z * c + d;
    // The part of the line that is inside of all sides so far
    let (mut enters, mut leaves) = (0.0_f32, 1.0_f32);
    for side in block {
        let (first, last) = (away(*side, first), away(*side, last));
        if first > 0.0 && last > 0.0 {
            return false;
        }
        let crosses = first / (first - last);
        if first > 0.0 {
            enters = enters.max(crosses);
        } else if last > 0.0 {
            leaves = leaves.min(crosses);
        }
    }
    !block.is_empty() && enters < leaves
}

impl Ground {
    /// Width and height of the place that one character stands for.
    pub const SQUARE: f32 = 200.0;

    /// The first plane, with `#` for ground and anything else for walls. The first line is the northern one, and the lower left
    /// corner of the last line is at (0, 0).
    pub fn drawn(lines: &[&str]) -> Self {
        let empty = Self {
            terrain: None,
            props: Vec::new(),
            walkable: Walkable {
                complete: true,
                ..Walkable::default()
            },
            near: Vec::new(),
            planes: 0,
            closed: BTreeSet::new(),
            hides_ways: false,
        };
        empty.plane(lines)
    }

    /// The ground of a real map.
    pub fn real(walkable: Walkable) -> Self {
        let planes = walkable.trapezoids.iter().map(|it| it.plane + 1).max();
        let mut near = vec![Vec::new(); walkable.trapezoids.len()];
        for &(one, other) in &walkable.links {
            if one < near.len() && other < near.len() {
                near[one].push(other);
                near[other].push(one);
            }
        }
        Self {
            terrain: None,
            props: Vec::new(),
            walkable,
            near,
            planes: planes.unwrap_or(0),
            closed: BTreeSet::new(),
            hides_ways: false,
        }
    }

    /// Projectiles stop at hills of it. Nobody walks up or down.
    pub fn terrain(mut self, terrain: Terrain) -> Self {
        self.terrain = Some(terrain);
        self
    }

    /// What stands on the land: blocks, each with its sides. A side is x, y and height of its normal and a distance `d`, and inside of
    /// the block `x * a + y * b + height * c + d` is below 0 for all of them. They only count together with a terrain.
    pub fn props(mut self, blocks: Vec<Vec<[f32; 4]>>) -> Self {
        self.props = blocks;
        self
    }

    /// How much higher the land is at the one than at the other. 0 if nobody knows the land.
    pub(crate) fn climb(&self, from: Position, to: Position) -> f32 {
        let terrain = self.terrain.as_ref();
        terrain.map_or(0.0, |it| it.height(to) - it.height(from))
    }

    /// Whether no hill and nothing that stands there hides one point from the other.
    pub(crate) fn is_clear(&self, from: Position, to: Position) -> bool {
        let terrain = self.terrain.as_ref();
        let Some(terrain) = terrain else {
            return true;
        };
        let eyes = |at: Position| [at.x, at.y, terrain.height(at) + EYES];
        let (first, last) = (eyes(from), eyes(to));
        terrain.is_clear(from, to)
            && !self
                .props
                .iter()
                .any(|block| is_through(block, first, last))
    }

    /// The next plane, over or under the others and drawn in the same way. Joined to nothing at first.
    pub fn plane(mut self, lines: &[&str]) -> Self {
        let plane = self.planes;
        self.planes += 1;
        for (row, line) in lines.iter().rev().enumerate() {
            let y = row as f32 * Self::SQUARE;
            let squares: Vec<char> = line.chars().collect();
            let mut column = 0;
            for run in squares.chunk_by(|a, b| (*a == '#') == (*b == '#')) {
                if run[0] == '#' {
                    let left = column as f32 * Self::SQUARE;
                    let right = left + run.len() as f32 * Self::SQUARE;
                    let edge = |y| Edge { y, left, right };
                    self = self.trapezoid(Trapezoid {
                        plane,
                        top: edge(y + Self::SQUARE),
                        bottom: edge(y),
                    });
                }
                column += run.len();
            }
        }
        self
    }

    /// One more piece, not wider at its sides than from left to right and with its top above its bottom. Like those that are
    /// drawn, it is linked to the pieces of its plane that touch its top or bottom, but not to those beside it.
    // Utils-Pathing.au3: PathingLinkTrapezoids
    pub fn trapezoid(mut self, new: Trapezoid) -> Self {
        let place = self.walkable.trapezoids.len();
        let mut found = Vec::new();
        let touch = |low: &Edge, high: &Edge| {
            (low.y - high.y).abs() <= 0.5
                && low.left.max(high.left) < low.right.min(high.right) - 1.0
        };
        for (other, trapezoid) in self.walkable.trapezoids.iter().enumerate() {
            if trapezoid.plane == new.plane
                && (touch(&trapezoid.top, &new.bottom) || touch(&new.top, &trapezoid.bottom))
            {
                found.push(other);
            }
        }
        self.walkable.trapezoids.push(new);
        self.near.push(Vec::new());
        for other in found {
            self.link(other, place);
        }
        self.planes = self.planes.max(new.plane + 1);
        self
    }

    /// A portal: joins the pieces at two points, each given with its plane. Without ground at one of them, nothing happens.
    pub fn joined(mut self, one: (u32, Position), other: (u32, Position)) -> Self {
        let find = |(plane, at)| self.find(at, |trapezoid| trapezoid.plane == plane);
        if let (Some(one), Some(other)) = (find(one), find(other)) {
            self.link(one, other);
        }
        self
    }

    fn link(&mut self, one: usize, other: usize) {
        self.walkable.links.push((one, other));
        self.near[one].push(other);
        self.near[other].push(one);
    }

    /// Nobody can step on this plane until [`crate::World::open_door`]: it is a closed door.
    pub fn door(mut self, plane: u32) -> Self {
        self.set_closed(plane, true);
        self
    }

    pub(crate) fn set_closed(&mut self, plane: u32, is_closed: bool) {
        if is_closed {
            self.closed.insert(plane);
        } else {
            self.closed.remove(&plane);
        }
    }

    pub(crate) fn closed(&self) -> impl Iterator<Item = u32> {
        self.closed.iter().copied()
    }

    /// The player walks into walls and only slides along them. The game client gets stuck on some:
    /// <https://wiki.guildwars.com/wiki/Movement_controls>.
    pub fn hides_ways(mut self) -> Self {
        self.hides_ways = true;
        self
    }

    pub(crate) fn shows_ways(&self) -> bool {
        !self.hides_ways
    }

    /// A part of it cannot be read, as while a map loads.
    pub fn incomplete(mut self) -> Self {
        self.walkable.complete = false;
        self
    }

    /// As the game client reads it, on a map without exits.
    pub fn walkable(&self) -> Walkable {
        Walkable {
            exits: Some(Vec::new()),
            ..self.walkable.clone()
        }
    }

    pub(crate) fn find(&self, at: Position, which: impl Fn(&Trapezoid) -> bool) -> Option<usize> {
        let mut all = self.walkable.trapezoids.iter();
        all.position(|trapezoid| which(trapezoid) && holds(trapezoid, at))
    }

    /// Whether a point is on this piece.
    pub(crate) fn is_on(&self, place: usize, at: Position) -> bool {
        let piece = self.walkable.trapezoids.get(place);
        piece.is_some_and(|piece| holds(piece, at))
    }

    pub(crate) fn plane_of(&self, place: usize) -> u32 {
        self.walkable.trapezoids[place].plane
    }

    /// The piece on which a small step from another one ends. `None` if there is a wall.
    pub(crate) fn step(&self, from: usize, start: Position, to: Position) -> Option<usize> {
        let is_there = |place: usize| holds(&self.walkable.trapezoids[place], to);
        if is_there(from) {
            return Some(from);
        }
        // Over a corner, the step goes through a second piece
        let near: Vec<usize> = self.linked(from).collect();
        let mut near_first = near.iter().copied();
        let found = near_first.find(|&place| is_there(place)).or_else(|| {
            let mut further = near.iter().flat_map(|&place| self.linked(place));
            further.find(|&place| is_there(place))
        });
        found.or_else(|| self.step_over_thin_ones(from, start, to))
    }

    /// Real maps have pieces without any height, several in a row, and a step crosses all of them at once.
    fn step_over_thin_ones(&self, from: usize, start: Position, to: Position) -> Option<usize> {
        let mut seen = vec![from];
        let mut next = 0;
        while let Some(&place) = seen.get(next) {
            next += 1;
            for other in self.linked(place) {
                let trapezoid = &self.walkable.trapezoids[other];
                if seen.contains(&other) || !touches(trapezoid, start, to) {
                    continue;
                }
                if holds(trapezoid, to) {
                    return Some(other);
                }
                seen.push(other);
            }
        }
        None
    }

    fn linked(&self, to: usize) -> impl Iterator<Item = usize> {
        self.near[to].iter().copied().filter(move |&place| {
            let plane = self.plane_of(place);
            plane == self.plane_of(to) || !self.closed.contains(&plane)
        })
    }
}

/// Whether the straight line between two points goes over a piece where it comes nearest to its height.
fn touches(trapezoid: &Trapezoid, start: Position, to: Position) -> bool {
    let (low, high) = (trapezoid.bottom.y, trapezoid.top.y);
    let rise = to.y - start.y;
    let part = if rise.abs() < f32::EPSILON {
        1.0
    } else {
        let part = |y: f32| (y - start.y) / rise;
        // Of the part of the line at this height, the end that is nearer to the goal
        part(low).max(part(high)).clamp(0.0, 1.0)
    };
    let at = Position::new(start.x + (to.x - start.x) * part, start.y + rise * part);
    holds(trapezoid, at)
}

fn holds(trapezoid: &Trapezoid, at: Position) -> bool {
    let (left, right) = edges_at(trapezoid, at.y);
    let (top, bottom) = (&trapezoid.top, &trapezoid.bottom);
    if at.y < bottom.y - ROUNDING || at.y > top.y + ROUNDING {
        return false;
    }
    at.x >= left - ROUNDING && at.x <= right + ROUNDING
}

/// Where the left and the right side of a piece are at this height of the map.
fn edges_at(trapezoid: &Trapezoid, y: f32) -> (f32, f32) {
    let (top, bottom) = (&trapezoid.top, &trapezoid.bottom);
    // Rounded numbers make slivers flat, with a side that can be a single point. Bridges are joined to the ground by them
    if top.y - bottom.y <= ROUNDING {
        return (top.left.min(bottom.left), top.right.max(bottom.right));
    }
    let part = (y - bottom.y) / (top.y - bottom.y);
    let left = bottom.left + (top.left - bottom.left) * part;
    let right = bottom.right + (top.right - bottom.right) * part;
    (left, right)
}
