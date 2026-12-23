//! Fewer points for the same way.

use gw_core::Position;

/// A point is left out if the way stays this close to it without it.
const STRAYS: f32 = 60.0;
/// The bot looks for foes and chests on its way, so its points must not be too far apart.
const LONGEST: f32 = 2_500.0;

/// The points that the way needs, with the first and the last. Taken in straight lines, it is never further than [`STRAYS`]
/// from the way that was walked.
pub(super) fn thinned(points: &[Position]) -> Vec<Position> {
    let mut kept = Vec::new();
    if let Some(first) = points.first() {
        kept.push(*first);
        thin(points, &mut kept);
    }
    kept
}

/// Adds everything that is needed after the first point.
// The method of Ramer, Douglas and Peucker
fn thin(points: &[Position], kept: &mut Vec<Position>) {
    let [first, between @ .., last] = points else {
        return;
    };
    let strays = |point: &Position| distance_to_line(*point, *first, *last);
    let farthest = between
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| strays(a).total_cmp(&strays(b)));
    let split = match farthest {
        Some((index, point)) if strays(point) > STRAYS => Some(index + 1),
        Some(_) if first.distance_to(*last) > LONGEST => Some(points.len() / 2),
        _ => None,
    };
    match split {
        Some(split) => {
            thin(&points[..=split], kept);
            thin(&points[split..], kept);
        }
        None => kept.push(*last),
    }
}

/// From a point to the nearest place between two others.
fn distance_to_line(point: Position, from: Position, to: Position) -> f32 {
    let (x, y) = (to.x - from.x, to.y - from.y);
    let length = x * x + y * y;
    if length == 0.0 {
        return point.distance_to(from);
    }
    let part = ((point.x - from.x) * x + (point.y - from.y) * y) / length;
    let part = part.clamp(0.0, 1.0);
    point.distance_to(Position::new(from.x + part * x, from.y + part * y))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(points: &[(f32, f32)]) -> Vec<Position> {
        points.iter().map(|(x, y)| Position::new(*x, *y)).collect()
    }

    #[test]
    fn corners_stay_and_small_turns_do_not() {
        let walked = at(&[
            (0.0, 0.0),
            (150.0, 20.0),
            (300.0, -30.0),
            (450.0, 0.0),
            (450.0, 150.0),
            (470.0, 300.0),
            (450.0, 450.0),
        ]);
        let corners = at(&[(0.0, 0.0), (450.0, 0.0), (450.0, 450.0)]);
        assert_eq!(thinned(&walked), corners);
    }

    #[test]
    fn a_way_there_and_back_keeps_its_far_end() {
        let walked = at(&[(0.0, 0.0), (500.0, 0.0), (1_000.0, 0.0), (0.0, 0.0)]);
        let kept = at(&[(0.0, 0.0), (1_000.0, 0.0), (0.0, 0.0)]);
        assert_eq!(thinned(&walked), kept);
    }

    #[test]
    fn a_long_straight_way_is_divided() {
        let walked: Vec<_> = (0..=40)
            .map(|n| Position::new(150.0 * n as f32, 0.0))
            .collect();
        let kept = thinned(&walked);
        assert_eq!((kept[0], kept[kept.len() - 1]), (walked[0], walked[40]));
        let is_near = |pair: &[Position]| pair[0].distance_to(pair[1]) <= 2_500.0;
        assert!(kept.windows(2).all(is_near), "{kept:?}");
        assert!(kept.len() <= 5, "{kept:?}");
        assert_eq!(thinned(&walked[..1]), walked[..1]);
        assert_eq!(thinned(&[]), []);
    }
}
