//! How far somebody has come on the way of a goal who often walks ahead of the player, such as Master Togo.

use gw_core::Position;

use super::NEAR;
use crate::pathing::{CellId, OpenWays, WalkMap};

/// Who stands up to 1,000 beside a leg in the open is still on it: 10 squares there and back.
const BESIDE: u32 = 20;
/// And this part of a leg is left for another way than the shortest one.
const OTHER_WAY: u32 = 10;

/// Where the player was at first, and the points of its way. Empty if one of them is not on the ground.
#[derive(Debug, Default)]
pub(super) struct Course {
    points: Vec<(CellId, OpenWays)>,
}

impl Course {
    pub fn new<'a>(
        ground: &WalkMap,
        from: Position,
        way: impl IntoIterator<Item = &'a Position>,
    ) -> Self {
        let points = std::iter::once(from)
            .chain(way.into_iter().copied())
            .map(|at| {
                let cell = ground.nearest_walkable(at, None, NEAR)?;
                Some((cell, ground.ways_with_open_doors(cell)))
            });
        let points = points.collect::<Option<_>>().unwrap_or_default();
        Self { points }
    }

    /// How many of the points that are left somebody at this place is past. Closed doors do not matter.
    pub fn passed(&self, left: usize, at: CellId) -> usize {
        let done = self.points.len().saturating_sub(left + 1);
        let mut legs = self.points[done..].windows(2);
        let leg = legs.position(|leg| match leg {
            [(_, from), (to, back)] => {
                let direct = from.cost_to(*to);
                let over = from.cost_to(at).zip(back.cost_to(at));
                direct.zip(over).is_some_and(|(direct, (there, on))| {
                    there + on <= direct + direct / OTHER_WAY + BESIDE
                })
            }
            _ => false,
        });
        leg.unwrap_or(0)
    }
}
