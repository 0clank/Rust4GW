//! What stands on the land and stops projectiles. Real maps have thousands of such blocks, and only a few of them are near a shot.

use gw_core::Position;

use super::index::Index;

/// The normal of a side of a block and a distance, see [`super::Ground::props`].
pub(super) type Side = [f32; 4];

/// Blocks count as this much larger on all sides, for rounding.
const MARGIN: f64 = 0.5;

#[derive(Debug, Default)]
pub(super) struct Blocks {
    all: Vec<Vec<Side>>,
    index: Index,
    /// Those that are not boxes and could reach anywhere.
    others: Vec<u32>,
}

impl Blocks {
    pub fn new(all: Vec<Vec<Side>>) -> Self {
        let (mut boxes, mut others) = (Vec::new(), Vec::new());
        for (number, block) in (0..).zip(&all) {
            match around(block) {
                Some(sides) => boxes.push((number, sides)),
                None => others.push(number),
            }
        }
        let index = Index::over(&boxes);
        Self { all, index, others }
    }

    /// All that can stand at this place, with their numbers.
    pub fn at(&self, at: Position) -> impl Iterator<Item = (u32, &[Side])> {
        let near = self.index.at(at).iter().copied();
        self.with_others(near)
    }

    /// All that can be in the way between two places, with their numbers. One can come more than once.
    pub fn between(&self, from: Position, to: Position) -> impl Iterator<Item = (u32, &[Side])> {
        self.with_others(self.index.between(from, to))
    }

    fn with_others(&self, near: impl Iterator<Item = u32>) -> impl Iterator<Item = (u32, &[Side])> {
        let all = near.chain(self.others.iter().copied());
        all.filter_map(|number| Some((number, self.all.get(number as usize)?.as_slice())))
    }
}

/// The rectangle that a box stands on: west, east, south and north. `None` if the block is something else than three pairs of
/// opposite sides.
fn around(block: &[Side]) -> Option<[f32; 4]> {
    let mut pairs = block.as_chunks().0.iter().map(|pair| {
        let [[a, b, c, d], [e, f, g, h]] = *pair;
        let is_opposite = (a, b, c) == (-e, -f, -g);
        // How far the block reaches along the normal
        let ends = (f64::from(h) - MARGIN, -f64::from(d) + MARGIN);
        is_opposite.then_some(([a, b, c].map(f64::from), ends))
    });
    if block.len() != 6 {
        return None;
    }
    let (one, two, three) = (pairs.next()??, pairs.next()??, pairs.next()??);
    // Each corner is where three sides meet. These are the directions of the edges: how it goes on when only one distance changes
    let across =
        |[a, b, c]: [f64; 3], [d, e, f]: [f64; 3]| [b * f - c * e, c * d - a * f, a * e - b * d];
    let edges = [
        across(two.0, three.0),
        across(three.0, one.0),
        across(one.0, two.0),
    ];
    let size: f64 = one.0.iter().zip(edges[0]).map(|(a, b)| a * b).sum();
    if size.abs() < 0.1 {
        return None;
    }
    let ends = |way: usize| {
        let parts = edges.iter().zip([one.1, two.1, three.1]);
        parts.fold((0.0, 0.0), |(low, high), (edge, (first, last))| {
            let (first, last) = (edge[way] / size * first, edge[way] / size * last);
            (low + first.min(last), high + first.max(last))
        })
    };
    let ((west, east), (south, north)) = (ends(0), ends(1));
    let sides = [west, east, south, north].map(|it| it as f32);
    sides.iter().all(|it| it.is_finite()).then_some(sides)
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;

    /// Boxes that are turned and tilted in all ways, as in `gw-record`, and one that has no bottom. Always the same ones.
    fn boxes() -> Vec<Vec<Side>> {
        let mut last = 11_u32;
        let mut roll = |most: f32| {
            last = last.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (last >> 8) as f32 / (1 << 24) as f32 * most
        };
        let one = |number: u32| {
            let middle = [
                roll(9_000.0) - 4_000.0,
                roll(9_000.0) - 6_000.0,
                roll(500.0),
            ];
            let [(st, ct), (su, cu), (sr, cr)] = [0, 1, 2].map(|way| match number % 4 > way {
                true => gw_core::math::sin_cos(roll(TAU)),
                false => (0.0, 1.0),
            });
            let normals = [
                [ct * cu, st * cu, -su],
                [ct * su * sr - st * cr, st * su * sr + ct * cr, cu * sr],
                [ct * su * cr + st * sr, st * su * cr - ct * sr, cu * cr],
            ];
            let sides = normals.into_iter().flat_map(|[a, b, c]| {
                let away = a * middle[0] + b * middle[1] + c * middle[2];
                let half = 5.0 + roll(300.0);
                [[a, b, c, -away - half], [-a, -b, -c, away - half]]
            });
            sides.collect()
        };
        let mut all: Vec<Vec<Side>> = (0..400).map(one).collect();
        all[7].remove(5);
        all
    }

    /// As if there was no index.
    fn numbers<T>(all: &[Vec<Side>], is_it: impl Fn(&[Side]) -> Option<T>) -> Vec<u32> {
        let all = (0..).zip(all).filter(|(_, block)| is_it(block).is_some());
        all.map(|(number, _)| number).collect()
    }

    #[test]
    fn blocks_are_the_same_as_without_an_index() {
        let all = boxes();
        let blocks = Blocks::new(all.clone());
        assert_eq!(blocks.others, [7]);
        let mut hits = 0;
        // Over the blocks, beside them and far outside
        for step in 0..3_000_u32 {
            let far = if step % 10 == 0 { 40.0 } else { 9.0 };
            let at = |step: u32| {
                Position::new(
                    ((step * 37) % 1_009) as f32 * far - 4_000.0,
                    ((step * 61) % 1_013) as f32 * far - 6_000.0,
                )
            };
            let (from, to) = (at(step), at(step + step % 90));
            let top = |block: &[Side]| super::super::top(block, from);
            let there = blocks.at(from).filter(|(_, block)| top(block).is_some());
            let mut there: Vec<u32> = there.map(|(number, _)| number).collect();
            there.sort_unstable();
            assert_eq!(there, numbers(&all, top), "{from:?}");

            let (first, last) = ([from.x, from.y, 90.0], [to.x, to.y, 300.0]);
            let enters = |block: &[Side]| super::super::enters(block, first, last);
            let between = blocks.between(from, to);
            let between = between.filter(|(_, block)| enters(block).is_some());
            let mut between: Vec<u32> = between.map(|(number, _)| number).collect();
            between.sort_unstable();
            between.dedup();
            assert_eq!(between, numbers(&all, enters), "{from:?} {to:?}");
            hits += there.len() + between.len();
        }
        assert!(hits > 3_000, "{hits}");
    }
}
