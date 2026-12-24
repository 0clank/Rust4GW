//! What blocks the view, as simple boxes: only where one is, how large it is and how it is turned. The exact shapes of the game are
//! not kept.
//!
//! Compared with the 7,467 attacks of `props.rs`, boxes find the same 410 of 412 that the game stopped, and are in the way of 6.6%
//! of those that hit. With the exact shapes it is 5.8%.

use super::props::Side;

type Point = [f64; 3];

/// The middle and half of the size are rounded to this many units, and the angles to whole degrees.
const STEP: f64 = 10.0;
/// A middle further away than this is on no map.
const FAR: f64 = 32_767.0 * STEP;
/// So many numbers for each box.
pub(super) const NUMBERS: usize = 9;
/// Degrees between two directions that are tried.
const TURN: usize = 3;
/// A block that fills less of its box is cut in two, so that ramps do not become walls,
const FILLS: f64 = 0.8;
/// but only a large one. The second longest side of its box has to be this long,
const LARGE: f64 = 600.0;
/// and so often at most.
const CUTS: u32 = 3;
/// A side is only cut if it is this long.
const SHORTEST: f64 = 100.0;
/// A cut has to make the boxes smaller than this part of the old one.
const WORTH: f64 = 0.95;
/// Points in each direction to find out how much of its box a block fills.
const LOOKS: usize = 10;

/// A row of `props.sql`: position, scale and rotation.
pub(super) type Numbers = [i32; NUMBERS];

/// Three directions at right angles, and along each of them the middle and half of the size.
#[derive(Clone)]
struct Fitted {
    directions: [Point; 3],
    middle: Point,
    half: Point,
}

/// Boxes that are together about as large as the block, and stand where it stands. No box if its sides do not close it.
pub(super) fn around(block: &[Side]) -> Vec<Numbers> {
    let sides: Vec<[f64; 4]> = block.iter().map(|side| side.map(f64::from)).collect();
    let mut boxes = Vec::new();
    cut(&sides, CUTS, &mut boxes);
    boxes
}

fn cut(sides: &[[f64; 4]], cuts: u32, boxes: &mut Vec<Numbers>) {
    let Some(fitted) = fit(sides) else { return };
    let filled = fitted.filled(sides);
    let mut sizes = fitted.half.map(|half| half * 2.0);
    sizes.sort_by(f64::total_cmp);
    if cuts > 0 && filled < FILLS && sizes[1] >= LARGE {
        let halves = (0..3)
            .filter(|at| fitted.half[*at] * 2.0 >= SHORTEST)
            .map(|at| fitted.halves(sides, at))
            .map(|halves| {
                let fits = halves.iter().filter_map(|half| fit(half));
                (fits.map(|it| it.volume()).sum::<f64>(), halves)
            })
            .min_by(|(one, _), (other, _)| one.total_cmp(other));
        if let Some((volume, halves)) = halves
            && volume < fitted.volume() * WORTH
        {
            halves.iter().for_each(|half| cut(half, cuts - 1, boxes));
            return;
        }
    }
    boxes.extend(fitted.numbers(filled));
}

/// The smallest box around a block that lies flat on one of its sides.
fn fit(sides: &[[f64; 4]]) -> Option<Fitted> {
    let corners = corners(sides);
    if corners.len() < 4 {
        return None;
    }
    let mut best: Option<Fitted> = None;
    let mut done: Vec<Point> = Vec::new();
    for side in sides {
        let Some(up) = unit([side[0], side[1], side[2]]) else {
            continue;
        };
        if done.iter().any(|other| dot(up, *other).abs() > 0.9995) {
            continue;
        }
        done.push(up);
        let other = if up[0].abs() < 0.8 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let Some(first) = unit(cross(up, other)) else {
            continue;
        };
        let second = cross(up, first);
        for turn in (0..90).step_by(TURN) {
            let (sin, cos) = f64::from(turn as u32).to_radians().sin_cos();
            let mix = |a: f64, b: f64| [0, 1, 2].map(|at| first[at] * a + second[at] * b);
            let fitted = Fitted::new([mix(cos, sin), mix(-sin, cos), up], &corners);
            if best
                .as_ref()
                .is_none_or(|best| fitted.volume() < best.volume())
            {
                best = Some(fitted);
            }
        }
    }
    best
}

impl Fitted {
    fn new(directions: [Point; 3], corners: &[Point]) -> Self {
        let ends = directions.map(|direction| {
            let along = corners.iter().map(|corner| dot(*corner, direction));
            along.fold((f64::MAX, f64::MIN), |(low, high), it| {
                (low.min(it), high.max(it))
            })
        });
        Self {
            directions,
            middle: ends.map(|(low, high)| (low + high) / 2.0),
            half: ends.map(|(low, high)| (high - low) / 2.0),
        }
    }

    /// A flat one counts as 1 unit thick, so that flat ones can be compared too.
    fn volume(&self) -> f64 {
        self.half.iter().map(|half| half * 2.0 + 1.0).product()
    }

    /// The point that is so far from the middle along the three directions.
    fn point(&self, away: Point) -> Point {
        [0, 1, 2].map(|at| {
            (0..3)
                .map(|i| self.directions[i][at] * (self.middle[i] + away[i]))
                .sum()
        })
    }

    /// The part of the box that is inside of the block.
    fn filled(&self, sides: &[[f64; 4]]) -> f64 {
        let away = |look: usize, half: f64| ((look as f64 + 0.5) / LOOKS as f64 * 2.0 - 1.0) * half;
        let inside = (0..LOOKS.pow(3)).filter(|look| {
            let looks = [look % LOOKS, look / LOOKS % LOOKS, look / LOOKS / LOOKS];
            let point = self.point([0, 1, 2].map(|at| away(looks[at], self.half[at])));
            sides.iter().all(|side| over(side, point) <= 0.0)
        });
        inside.count() as f64 / LOOKS.pow(3) as f64
    }

    /// The block cut through the middle of its box.
    fn halves(&self, sides: &[[f64; 4]], at: usize) -> [Vec<[f64; 4]>; 2] {
        let [x, y, z] = self.directions[at];
        let middle = self.middle[at];
        [[x, y, z, -middle], [-x, -y, -z, middle]].map(|new| [sides, &[new]].concat())
    }

    /// Made smaller, so that it is as large as the block. `None` if it is too far away to be on a map.
    fn numbers(&self, filled: f64) -> Option<Numbers> {
        let smaller = filled.max(0.05).cbrt();
        // The direction that points up the most comes last, so that a box is never turned up by 90 degrees: then the other two
        // angles would not be clear
        let mut order = [0, 1, 2];
        order.sort_by(|a, b| {
            self.directions[*a][2]
                .abs()
                .total_cmp(&self.directions[*b][2].abs())
        });
        let mut directions = order.map(|at| self.directions[at]);
        if directions[2][2] < 0.0 {
            directions[2] = directions[2].map(|it| -it);
        }
        if dot(cross(directions[0], directions[1]), directions[2]) < 0.0 {
            directions[1] = directions[1].map(|it| -it);
        }
        let [first, second, third] = directions;
        let turned = [
            first[1].atan2(first[0]),
            (-first[2]).clamp(-1.0, 1.0).asin(),
            second[2].atan2(third[2]),
        ];
        let round = |it: f64| (it / STEP).round() * STEP;
        let middle = self.point([0.0; 3]).map(round);
        // At least one step, so that nothing is lost
        let half = order.map(|at| round(self.half[at] * smaller).max(STEP));
        if middle.iter().chain(&half).any(|it| it.abs() > FAR) {
            return None;
        }
        let mut numbers = [0; NUMBERS];
        let turned = turned.map(|it| it.to_degrees().round());
        let all = [middle, half.map(|it| it * 2.0), turned];
        for (number, exact) in numbers.iter_mut().zip(all.as_flattened()) {
            *number = *exact as i32;
        }
        Some(numbers)
    }
}

/// The six sides of a box.
pub(super) fn sides(numbers: Numbers) -> Vec<Side> {
    let [x, y, z, length, width, height, turned, up, rolled] = numbers.map(f64::from);
    let [(st, ct), (su, cu), (sr, cr)] = [turned, up, rolled].map(|it| it.to_radians().sin_cos());
    let directions = [
        [ct * cu, st * cu, -su],
        [ct * su * sr - st * cr, st * su * sr + ct * cr, cu * sr],
        [ct * su * cr + st * sr, st * su * cr - ct * sr, cu * cr],
    ];
    let middle = [x, y, z];
    let halves = [length, width, height].map(|it| it / 2.0);
    let mut sides = Vec::new();
    for ([a, b, c], half) in directions.into_iter().zip(halves) {
        let away = dot([a, b, c], middle);
        sides.push([a, b, c, -away - half].map(|it| it as f32));
        sides.push([-a, -b, -c, away - half].map(|it| it as f32));
    }
    sides
}

/// Every point where three sides meet, and that no other side cuts off.
fn corners(sides: &[[f64; 4]]) -> Vec<Point> {
    let mut corners = Vec::new();
    for (i, a) in sides.iter().enumerate() {
        for (j, b) in sides.iter().enumerate().skip(i + 1) {
            for c in &sides[j + 1..] {
                let [na, nb, nc] = [a, b, c].map(|side| [side[0], side[1], side[2]]);
                let (bc, ca, ab) = (cross(nb, nc), cross(nc, na), cross(na, nb));
                let whole = dot(na, bc);
                if whole.abs() < 1e-4 {
                    continue;
                }
                let point =
                    [0, 1, 2].map(|at| -(a[3] * bc[at] + b[3] * ca[at] + c[3] * ab[at]) / whole);
                // The game has only 4 bytes for a number, so the sides do not meet exactly
                if sides.iter().all(|side| over(side, point) <= 1.0) {
                    corners.push(point);
                }
            }
        }
    }
    corners
}

/// How far a point is outside of a side.
fn over(side: &[f64; 4], point: Point) -> f64 {
    dot([side[0], side[1], side[2]], point) + side[3]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: Point) -> Option<Point> {
    let long = dot(a, a).sqrt();
    (long > 1e-6).then(|| a.map(|it| it / long))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_inside(boxes: &[Numbers], point: Point) -> bool {
        boxes.iter().any(|it| {
            let sides = sides(*it);
            sides
                .iter()
                .all(|side| over(&side.map(f64::from), point) <= 0.0)
        })
    }

    #[test]
    fn a_turned_and_slanted_box_stays_what_it_is() {
        // Turned by 30 degrees, down by 20, around itself by 10. 400 long, 200 wide, 100 high
        let before = [1000, -2000, 300, 400, 200, 100, 30, 20, 10];
        let block = sides(before);
        let after = around(&block);
        assert_eq!(after.len(), 1);
        // The same box can be described in several ways, so ask it for points just inside and outside of the ends
        let whole = Fitted::new(
            [0, 2, 4].map(|at| [0, 1, 2].map(|i| f64::from(block[at][i]))),
            &corners(
                &block
                    .iter()
                    .map(|side| side.map(f64::from))
                    .collect::<Vec<_>>(),
            ),
        );
        for (at, half) in [200.0, 100.0, 50.0].into_iter().enumerate() {
            for (away, is_in) in [(half - 12.0, true), (half + 12.0, false)] {
                for away in [away, -away] {
                    let mut point = [0.0; 3];
                    point[at] = away;
                    let point = whole.point(point);
                    assert_eq!(is_inside(&after, point), is_in, "{at} {away}");
                }
            }
        }
    }

    #[test]
    fn a_large_ramp_does_not_become_a_wall() {
        // 2000 long, 1000 wide, and from 0 to 1000 high
        let slope = 5.0_f32.sqrt();
        let ramp = [
            [0.0, 0.0, -1.0, 0.0],
            [1.0, 0.0, 0.0, -2000.0],
            [0.0, 1.0, 0.0, -500.0],
            [0.0, -1.0, 0.0, -500.0],
            [-1.0 / slope, 0.0, 2.0 / slope, 0.0],
        ];
        let boxes = around(&ramp);
        assert!((2..=8).contains(&boxes.len()), "{boxes:?}");
        assert!(is_inside(&boxes, [1700.0, 0.0, 300.0]));
        assert!(!is_inside(&boxes, [300.0, 0.0, 700.0]));
        assert!(!is_inside(&boxes, [1000.0, 0.0, 900.0]));
    }

    #[test]
    fn sides_that_close_nothing_give_no_box() {
        assert!(around(&[[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]]).is_empty());
        assert!(around(&[]).is_empty());
    }
}
