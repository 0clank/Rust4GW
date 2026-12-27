//! Where a wiped party comes back.

use std::collections::{BTreeMap, BTreeSet};

use gw_core::{Position, Trapezoid, Walkable, math, range::exact};

/// A shrine stands on ground that is at most this far from its middle: it was 87 to 106 for all on the maps that were recorded.
const STANDS_WITHIN: f32 = 200.0;

/// How close a party has to come to a shrine until it is active. Most shrines of a campaign are alike in that.
// https://wiki.guildwars.com/wiki/Resurrection_Shrine
pub fn wakes_within(campaign: Option<&str>) -> f32 {
    match campaign {
        Some("Prophecies") => exact::PARTY,
        Some("Factions") => exact::SPIRIT,
        // Nightfall and Eye of the North: earshot. All others: "near aggro range"
        _ => exact::EARSHOT,
    }
}

/// A shrine, and whether it is active as soon as the party is there.
pub type Shrine = (Position, bool);

/// The shrines of a map: those known that can be reached from `start`, and one at each such entrance that has none around it.
/// Nobody gets to what is behind the planes in `closed`: they are closed doors.
///
/// "Most explorable areas include a shrine close enough to each entrance portal that it is activated as soon as the party enters",
/// says the wiki. So where none is known, one is assumed right at the entrance, and that of `start` is active.
// https://wiki.guildwars.com/wiki/Resurrection_Shrine
pub fn of_map(
    known: Vec<Position>,
    entrances: &[Position],
    start: Position,
    ground: &Walkable,
    closed: &[u32],
) -> Vec<Shrine> {
    let reached = reached(ground, closed, start);
    let is_reached = |at: &Position| {
        let pieces = reached
            .iter()
            .filter_map(|piece| ground.trapezoids.get(*piece));
        let mut far = pieces.map(|piece| distance(piece, *at));
        far.any(|far| far <= STANDS_WITHIN)
    };
    let mut shrines = known;
    shrines.retain(is_reached);
    let known = shrines.len();
    for entrance in entrances.iter().filter(|at| is_reached(at)) {
        let mut around = shrines[..known].iter();
        if !around.any(|shrine| shrine.distance_to(*entrance) <= exact::PARTY) {
            shrines.push(*entrance);
        }
    }
    let far = |at: &Position| at.distance_to(start);
    let first = shrines.iter().copied();
    let first = first.min_by(|one, other| far(one).total_cmp(&far(other)));
    let first = first.filter(|at| far(at) <= exact::PARTY);
    let is_active = |at| Some(at) == first;
    shrines.into_iter().map(|at| (at, is_active(at))).collect()
}

/// The pieces of ground that can be walked to from the one nearest to a point, but not over the planes in `closed`.
pub(super) fn reached(ground: &Walkable, closed: &[u32], from: Position) -> BTreeSet<usize> {
    let mut beside: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (one, other) in &ground.links {
        beside.entry(*one).or_default().push(*other);
        beside.entry(*other).or_default().push(*one);
    }
    let pieces = ground.trapezoids.iter().enumerate();
    let far = pieces.map(|(number, piece)| (number, distance(piece, from)));
    let first = far.min_by(|one, other| one.1.total_cmp(&other.1));
    let mut next: Vec<_> = first.into_iter().map(|(number, _)| number).collect();
    let mut reached = BTreeSet::new();
    while let Some(piece) = next.pop() {
        if reached.insert(piece) {
            let beside = beside.get(&piece).into_iter().flatten();
            let is_open = |piece: &&usize| {
                let piece = ground.trapezoids.get(**piece);
                piece.is_some_and(|piece| !closed.contains(&piece.plane))
            };
            next.extend(beside.filter(is_open));
        }
    }
    reached
}

/// From a point to a piece of ground, nearly: at the height of the point its left and right side are looked at. 0 if it is on it.
pub(super) fn distance(piece: &Trapezoid, at: Position) -> f32 {
    let (top, bottom) = (piece.top, piece.bottom);
    let y = at.y.clamp(bottom.y.min(top.y), top.y.max(bottom.y));
    let part = if top.y == bottom.y {
        0.0
    } else {
        (y - bottom.y) / (top.y - bottom.y)
    };
    let left = bottom.left + (top.left - bottom.left) * part;
    let right = bottom.right + (top.right - bottom.right) * part;
    let aside = (left - at.x).max(at.x - right).max(0.0);
    math::hypot(aside, at.y - y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gw_core::Edge;

    fn at(x: f32, y: f32) -> Position {
        Position::new(x, y)
    }

    /// A field from one x to another, 2,000 high.
    fn field(left: f32, right: f32) -> Trapezoid {
        let edge = |y| Edge { y, left, right };
        Trapezoid {
            plane: 0,
            top: edge(1_000.0),
            bottom: edge(-1_000.0),
        }
    }

    /// Two fields that belong together, and an island.
    fn ground() -> Walkable {
        Walkable {
            trapezoids: vec![
                field(0.0, 10_000.0),
                field(10_000.0, 30_000.0),
                field(40_000.0, 50_000.0),
            ],
            links: vec![(0, 1)],
            exits: None,
            complete: true,
        }
    }

    #[test]
    fn only_shrines_that_can_be_reached_count_and_the_first_is_active() {
        let near = at(3_000.0, 1_100.0);
        let far = at(20_000.0, 0.0);
        let known = vec![far, at(45_000.0, 0.0), at(5_000.0, 1_500.0), near];
        let start = at(100.0, 0.0);
        let shrines = of_map(known, &[start], start, &ground(), &[]);
        assert_eq!(shrines, [(far, false), (near, true)]);
    }

    #[test]
    fn an_entrance_without_a_known_shrine_gets_one() {
        let start = at(100.0, 0.0);
        let (known, other) = (at(20_000.0, 0.0), at(29_000.0, 0.0));
        let shrines = of_map(vec![known], &[start, other], start, &ground(), &[]);
        assert_eq!(shrines, [(known, false), (start, true), (other, false)]);
    }

    /// On Zen Daijun a wiped party came back behind closed doors, and the bot found no way out.
    #[test]
    fn nothing_behind_a_closed_door_is_a_shrine() {
        let mut ground = ground();
        ground.trapezoids[1].plane = 7;
        let start = at(100.0, 0.0);
        let (known, entrance) = (at(20_000.0, 0.0), at(29_000.0, 0.0));
        let shrines = of_map(vec![known], &[start, entrance], start, &ground, &[7]);
        assert_eq!(shrines, [(start, true)]);
    }
}
