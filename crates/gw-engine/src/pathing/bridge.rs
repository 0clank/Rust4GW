//! Ways over a bridge that bends, with other ground below it.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use gw_core::Position;

use super::grid::WalkMap;
use super::pieces::{Area, Piece};
use super::search::{MAX_LEG, Waypoint, straight};

/// The points of a bridge that are looked at are so far apart, or further if that were more than [`MOST`].
const APART: f64 = 80.0;
const MOST: f64 = 150.0;
/// So far beside both ends a way over a bridge can lead.
const BESIDE: f64 = 600.0;

impl WalkMap {
    /// Points to go to one after the other, from one end of a stretch of a bridge to the other: the shortest way with a straight line to
    /// each, on which the game takes none of them for the ground below. Without both ends. `None` if there is no such way.
    pub(super) fn points_over(
        &self,
        from: Waypoint,
        to: Waypoint,
        plane: u32,
    ) -> Option<Vec<Waypoint>> {
        let spot = |at: Position| {
            let (x, y) = (f64::from(at.x), f64::from(at.y));
            Area {
                left: x - BESIDE,
                right: x + BESIDE,
                low: y - BESIDE,
                high: y + BESIDE,
            }
        };
        let area = spot(from.position).around(spot(to.position));
        let pieces = self.pieces.iter().map(|(_, piece)| piece);
        let (bridge, others): (Vec<&Piece>, Vec<&Piece>) = pieces
            .filter(|piece| !piece.is_flat() && piece.bounds().meets(area))
            .partition(|piece| piece.plane == plane);
        let bounds = bridge.iter().map(|piece| piece.bounds());
        let bounds = bounds.reduce(Area::around)?.overlap(area);

        let has = |pieces: &[&Piece], x, y| pieces.iter().any(|piece| piece.has(x, y));
        let size = (bounds.right - bounds.left) * (bounds.high - bounds.low);
        let apart = (size / MOST).sqrt().max(APART);
        let columns = ((bounds.right - bounds.left) / apart) as u32;
        let rows = ((bounds.high - bounds.low) / apart) as u32;
        let places = (0..=rows).flat_map(|row| (0..=columns).map(move |column| (column, row)));
        let places = places.filter_map(|(column, row)| {
            let x = bounds.left + f64::from(column) * apart;
            let y = bounds.low + f64::from(row) * apart;
            let position = Position::new(x as f32, y as f32);
            let is_good = has(&bridge, x, y) && self.has_room(position, plane);
            is_good.then_some(Waypoint { position, plane })
        });
        let places: Vec<Waypoint> = [from, to].into_iter().chain(places).collect();

        // From the first place to the second one
        let length = |one: usize, other: usize| {
            let (one, other) = (places[one], places[other]);
            let far = one.position.distance_to(other.position);
            let others = &others;
            let look = |x, y| (has(&bridge, x, y), move || has(others, x, y));
            (far <= MAX_LEG && straight(one, other, plane, look)).then_some(far)
        };
        let mut best = vec![(f32::INFINITY, 0); places.len()];
        let mut is_done = vec![false; places.len()];
        best[0].0 = 0.0;
        // Whole units, because the heap has to order them
        let mut open = BinaryHeap::from([(Reverse(0_u32), 0)]);
        while let Some((_, place)) = open.pop() {
            if place == 1 {
                break;
            }
            if std::mem::replace(&mut is_done[place], true) {
                continue;
            }
            for next in (1..places.len()).filter(|&next| !is_done[next]) {
                let straight = places[place].position.distance_to(places[next].position);
                if best[place].0 + straight < best[next].0
                    && let Some(far) = length(place, next)
                {
                    best[next] = (best[place].0 + far, place);
                    open.push((Reverse(best[next].0 as u32), next));
                }
            }
        }
        if best[1].0.is_infinite() {
            return None;
        }
        let way = std::iter::successors(Some(best[1].1), |&place| Some(best[place].1));
        let way = way.take_while(|&place| place != 0);
        let mut way: Vec<Waypoint> = way.map(|place| places[place]).collect();
        way.reverse();
        Some(way)
    }
}
