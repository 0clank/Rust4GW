//! Terrain between two heights, such as a frozen lake or the water of a lagoon.

use std::collections::BTreeSet;

use gw_core::Position;

use super::{Ground, Terrain};

/// Between two points that are looked at, half as far as the points of the terrain.
const APART: f32 = 96.0;

#[derive(Clone, Debug)]
pub(crate) struct Lake {
    low: f32,
    high: f32,
    /// The squares that can be reached. Nothing: all count.
    squares: Option<BTreeSet<(i32, i32)>>,
}

fn square(at: Position) -> (i32, i32) {
    ((at.x / APART).round() as i32, (at.y / APART).round() as i32)
}

fn middle((column, row): (i32, i32)) -> Position {
    Position::new(column as f32 * APART, row as f32 * APART)
}

impl Terrain {
    fn is_inside(&self, at: Position) -> bool {
        let rows = self.heights.len() / self.columns.max(1);
        let size = |points: usize| points.saturating_sub(1) as f32 * self.apart;
        (0.0..=size(self.columns)).contains(&(at.x - self.west))
            && (0.0..=size(rows)).contains(&(self.north - at.y))
    }
}

impl Ground {
    /// What is between these heights, and only what can be reached from a point without leaving them, if there is one.
    pub(crate) fn lake(&self, from: Option<Position>, low: f32, high: f32) -> Option<Lake> {
        let terrain = self.terrain.as_ref()?;
        let is_part = |it| {
            let at = middle(it);
            terrain.is_inside(at) && (low..=high).contains(&terrain.height(at))
        };
        let squares = from.map(|from| {
            let mut open: Vec<_> = Some(square(from))
                .into_iter()
                .filter(|it| is_part(*it))
                .collect();
            let mut found: BTreeSet<_> = open.iter().copied().collect();
            while let Some((column, row)) = open.pop() {
                for next in [
                    (column + 1, row),
                    (column - 1, row),
                    (column, row + 1),
                    (column, row - 1),
                ] {
                    if is_part(next) && found.insert(next) {
                        open.push(next);
                    }
                }
            }
            found
        });
        Some(Lake { low, high, squares })
    }

    /// Bridges and stairs are over the terrain, and so over the lake.
    pub(crate) fn is_in(&self, lake: &Lake, at: Position, plane: u32) -> bool {
        let Some(terrain) = &self.terrain else {
            return false;
        };
        plane == 0
            && match &lake.squares {
                Some(squares) => squares.contains(&square(at)),
                None => (lake.low..=lake.high).contains(&terrain.height(at)),
            }
    }
}
