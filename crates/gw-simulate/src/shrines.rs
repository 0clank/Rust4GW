//! Where a wiped party comes back.

use std::collections::{BTreeMap, BTreeSet};

use super::portals::Reach;
use gw_core::{Position, Trapezoid, Walkable, math, range::exact};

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

/// A shrine stands on ground that is at most this far from its middle: it was 87 to 106 for all on the maps that were recorded.
const STANDS_WITHIN: f32 = 200.0;

/// A shrine, and whether it is active as soon as the party is there.
pub type Shrine = (Position, bool);

/// The shrines of a map: those known that can be reached from `start`, and one at each such entrance that has none around it. What is
/// behind an exit belongs to the map next to it, and its shrines are in the props of both.
///
/// "Most explorable areas include a shrine close enough to each entrance portal that it is activated as soon as the party enters",
/// says the wiki. So where none is known, one is assumed right at the entrance, and that of `start` is active.
// https://wiki.guildwars.com/wiki/Resurrection_Shrine
pub fn of_map(
    known: &[Position],
    entrances: &[Position],
    start: Position,
    ground: &Walkable,
    reach: &mut Reach,
) -> Vec<Shrine> {
    let is_on_ground = |at: &Position| {
        let mut far = ground.trapezoids.iter().map(|piece| distance(piece, *at));
        far.any(|far| far <= STANDS_WITHIN)
    };
    let mut shrines = reach.of(known, start);
    shrines.retain(is_on_ground);
    let known = shrines.len();
    for entrance in reach.of(entrances, start) {
        let mut around = shrines[..known].iter();
        if !around.any(|shrine| shrine.distance_to(entrance) <= exact::PARTY) {
            shrines.push(entrance);
        }
    }
    let far = |at: &Position| at.distance_to(start);
    let first = shrines.iter().copied();
    let first = first.min_by(|one, other| far(one).total_cmp(&far(other)));
    let first = first.filter(|at| far(at) <= exact::PARTY);
    let is_active = |at| Some(at) == first;
    shrines.into_iter().map(|at| (at, is_active(at))).collect()
}

/// The pieces of ground that can be walked to from the one nearest to a point.
pub(super) fn reached(ground: &Walkable, from: Position) -> BTreeSet<usize> {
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
            next.extend(beside.get(&piece).into_iter().flatten());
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
    use crate::portals;
    use gw_core::{Edge, MapId};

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

    fn shrines(
        known: &[Position],
        entrances: &[Position],
        ground: &Walkable,
        exits: &[(i32, i32)],
        closed: &[u32],
    ) -> Vec<Shrine> {
        let mut reach = Reach::new(ground, &portals::of_map(MapId(0), exits), closed);
        of_map(known, entrances, entrances[0], ground, &mut reach)
    }

    #[test]
    fn only_shrines_that_can_be_reached_count_and_the_first_is_active() {
        let near = at(3_000.0, 1_100.0);
        let far = at(20_000.0, 0.0);
        let known = [far, at(45_000.0, 0.0), at(5_000.0, 1_500.0), near];
        let shrines = shrines(&known, &[at(100.0, 0.0)], &ground(), &[], &[]);
        assert_eq!(shrines, [(far, false), (near, true)]);
    }

    #[test]
    fn an_entrance_without_a_known_shrine_gets_one() {
        let start = at(100.0, 0.0);
        let (known, other) = (at(20_000.0, 0.0), at(29_000.0, 0.0));
        let shrines = shrines(&[known], &[start, other], &ground(), &[], &[]);
        assert_eq!(shrines, [(known, false), (start, true), (other, false)]);
    }

    /// On Zen Daijun a wiped party came back behind closed doors, and the bot found no way out.
    #[test]
    fn nothing_behind_a_closed_door_is_a_shrine() {
        let mut ground = ground();
        ground.trapezoids[1].plane = 7;
        let start = at(100.0, 0.0);
        let (known, entrance) = (at(20_000.0, 0.0), at(29_000.0, 0.0));
        let shrines = shrines(&[known], &[start, entrance], &ground, &[], &[7]);
        assert_eq!(shrines, [(start, true)]);
    }

    /// On Mourning Veil Falls a wiped party came back behind the exit to The Eternal Grove, at a shrine of that map, and the bot
    /// found no way back.
    #[test]
    fn what_is_behind_an_exit_belongs_to_the_next_map() {
        // Two exits beside each other close the whole width
        let exits = [(5_000, 500), (5_000, -500)];
        let (behind, start) = (at(3_000.0, 0.0), at(5_700.0, 0.0));
        let (known, other) = (at(8_000.0, 0.0), at(1_000.0, 0.0));
        let ground = ground();
        let shrines = |ways: &[Position]| shrines(&[behind, known], ways, &ground, &exits, &[]);
        assert_eq!(shrines(&[start, other]), [(known, true)]);
        // Whoever is on the other side belongs to that map
        assert_eq!(shrines(&[other]), [(behind, true)]);
    }
}
