//! The trapezoids of the walkable ground, and how one leads to another.

use std::collections::BTreeSet;

use gw_core::{Trapezoid, Walkable};

/// Trapezoids further out than this are nonsense.
// Utils-Pathing.au3: PATHING_MAX_COORDINATE
const MAX_COORDINATE: f64 = 150_000.0;
/// Trapezoids looked at to get from one to another.
// Utils-Pathing.au3: PATHING_CHAIN_LIMIT
const CHAIN_LIMIT: usize = 48;

#[derive(Clone, Copy, Debug)]
pub(super) struct Side {
    pub y: f64,
    pub left: f64,
    pub right: f64,
}

/// A trapezoid with its lower side at the smaller y, and its sides from left to right.
#[derive(Clone, Copy, Debug)]
pub(super) struct Piece {
    pub plane: u32,
    pub low: Side,
    pub high: Side,
}

impl Piece {
    /// `None` if a coordinate makes no sense.
    // Utils-Pathing.au3: PathingSetTrapezoids
    fn new(trapezoid: &Trapezoid) -> Option<Self> {
        let side = |edge: &gw_core::Edge| {
            let [y, left, right] = [edge.y, edge.left, edge.right].map(f64::from);
            // Not a number is not less either
            let is_known = [y, left, right].iter().all(|c| c.abs() < MAX_COORDINATE);
            is_known.then_some(Side {
                y,
                left: left.min(right),
                right: left.max(right),
            })
        };
        let (top, bottom) = (side(&trapezoid.top)?, side(&trapezoid.bottom)?);
        let (low, high) = if top.y >= bottom.y {
            (bottom, top)
        } else {
            (top, bottom)
        };
        Some(Self {
            plane: trapezoid.plane,
            low,
            high,
        })
    }

    /// Without height, it only joins the pieces around it.
    pub fn is_flat(&self) -> bool {
        self.high.y - self.low.y < 0.01
    }

    /// Its left and right end at this height. Not for flat ones.
    pub fn ends_at(&self, y: f64) -> (f64, f64) {
        let part = (y - self.low.y) / (self.high.y - self.low.y);
        (
            self.low.left + (self.high.left - self.low.left) * part,
            self.low.right + (self.high.right - self.low.right) * part,
        )
    }

    /// Whether a point is on it. Never for flat ones.
    pub fn has(&self, x: f64, y: f64) -> bool {
        if self.is_flat() || y < self.low.y || y > self.high.y {
            return false;
        }
        let (left, right) = self.ends_at(y);
        (left..=right).contains(&x)
    }

    pub fn bounds(&self) -> Area {
        Area {
            left: self.low.left.min(self.high.left),
            right: self.low.right.max(self.high.right),
            low: self.low.y,
            high: self.high.y,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Area {
    pub left: f64,
    pub right: f64,
    pub low: f64,
    pub high: f64,
}

impl Area {
    pub fn around(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            right: self.right.max(other.right),
            low: self.low.min(other.low),
            high: self.high.max(other.high),
        }
    }

    /// Whether a part is in both.
    pub fn meets(self, other: Self) -> bool {
        let both = self.overlap(other);
        both.left <= both.right && both.low <= both.high
    }

    /// The part in both, turned inside out if there is none.
    pub fn overlap(self, other: Self) -> Self {
        Self {
            left: self.left.max(other.left),
            right: self.right.min(other.right),
            low: self.low.max(other.low),
            high: self.high.min(other.high),
        }
    }
}

#[derive(Debug)]
pub(super) struct Pieces {
    /// In the order of [`Walkable::trapezoids`].
    list: Vec<Option<Piece>>,
    links: Vec<Vec<usize>>,
    /// Planes with a closed door: one can leave them, but not enter them.
    pub closed: BTreeSet<u32>,
}

impl Pieces {
    // Utils-Pathing.au3: PathingSetTrapezoids and PathingSetTrapezoidLinks
    pub fn new(walkable: &Walkable) -> Self {
        let count = walkable.trapezoids.len();
        let mut links = vec![Vec::new(); count];
        for &(a, b) in &walkable.links {
            if a != b && a < count && b < count {
                links[a].push(b);
                links[b].push(a);
            }
        }
        Self {
            list: walkable.trapezoids.iter().map(Piece::new).collect(),
            links,
            closed: BTreeSet::new(),
        }
    }

    pub fn get(&self, index: usize) -> Option<&Piece> {
        self.list.get(index)?.as_ref()
    }

    pub fn iter(&self) -> impl Iterator<Item = (usize, &Piece)> {
        let list = self.list.iter().enumerate();
        list.filter_map(|(index, piece)| Some((index, piece.as_ref()?)))
    }

    /// Whether a plane has ground at a point.
    pub fn has_plane(&self, x: f64, y: f64, plane: u32) -> bool {
        self.planes_at(x, y).any(|found| found == plane)
    }

    /// Whether another plane has ground at this point too.
    pub fn has_other_plane(&self, x: f64, y: f64, plane: u32) -> bool {
        self.planes_at(x, y).any(|found| found != plane)
    }

    /// Whether another plane has ground in the square that reaches so far to each side of this point.
    pub fn is_near_other_plane(&self, x: f64, y: f64, plane: u32, reach: f64) -> bool {
        self.iter().any(|(_, piece)| {
            let (low, high) = (piece.low.y.max(y - reach), piece.high.y.min(y + reach));
            if piece.plane == plane || piece.is_flat() || low > high {
                return false;
            }
            let (from, to) = (piece.ends_at(low), piece.ends_at(high));
            from.0.min(to.0) <= x + reach && from.1.max(to.1) >= x - reach
        })
    }

    fn planes_at(&self, x: f64, y: f64) -> impl Iterator<Item = u32> {
        self.iter()
            .filter(move |(_, piece)| piece.has(x, y))
            .map(|(_, piece)| piece.plane)
    }

    /// Whether one can walk from a piece to another without leaving the area: each step goes over the side that two linked
    /// pieces share, which has to reach into the area.
    // Utils-Pathing.au3: PathingTrapezoidChain
    pub fn lead_to(&self, from: usize, to: usize, area: Area) -> bool {
        let mut met = Vec::with_capacity(CHAIN_LIMIT);
        met.push(from);
        let mut next = 0;
        while let Some(&index) = met.get(next) {
            next += 1;
            let Some(piece) = self.get(index) else {
                continue;
            };
            let bounds = piece.bounds();
            for &link in &self.links[index] {
                let Some(other) = self.get(link) else {
                    continue;
                };
                if other.plane != piece.plane && self.closed.contains(&other.plane) {
                    continue;
                }
                let shared = bounds.overlap(other.bounds());
                let is_shared =
                    shared.left <= shared.right + 1.0 && shared.low <= shared.high + 1.0;
                let is_inside = shared.left <= area.right
                    && shared.right >= area.left
                    && shared.low <= area.high
                    && shared.high >= area.low;
                if !is_shared || !is_inside || met.contains(&link) {
                    continue;
                }
                if link == to {
                    return true;
                }
                if met.len() >= CHAIN_LIMIT {
                    return false;
                }
                met.push(link);
            }
        }
        false
    }
}
