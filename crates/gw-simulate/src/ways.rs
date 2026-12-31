//! Where a foe walked, in as few places as needed to draw it.

use gw_core::math;
use serde::Serialize;

/// A foe may have been so far from where its way says it was. The map of the editor shows about twice that as one dot.
const OFF_BY: f64 = 100.0;

/// Milliseconds since the start, and where it was then. In between it walked straight and evenly.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Step(pub u64, pub i32, pub i32);

impl Step {
    fn is_at(self, (x, y): (i32, i32)) -> bool {
        (self.1, self.2) == (x, y)
    }

    /// How far it was from a straight and even way between two others.
    fn off(self, from: Step, to: Step) -> f64 {
        let part = (self.0 - from.0) as f64 / (to.0 - from.0).max(1) as f64;
        let between = |a: i32, b: i32| f64::from(a) + f64::from(b - a) * part;
        let x = f64::from(self.1) - between(from.1, to.1);
        let y = f64::from(self.2) - between(from.2, to.2);
        math::hypot_f64(x, y)
    }
}

/// Every place that somebody was seen at.
#[derive(Debug, Default)]
pub struct Way(Vec<Step>);

impl Way {
    pub fn go(&mut self, t: u64, at: (i32, i32)) {
        match self.0.as_mut_slice() {
            // It still stands there
            [.., before, last] if before.is_at(at) && last.is_at(at) => last.0 = t,
            _ => self.0.push(Step(t, at.0, at.1)),
        }
    }

    /// Without the places that are on a straight way between others. Whoever has no later place stays at the last one.
    pub fn short(&self) -> Vec<Step> {
        self.within(OFF_BY)
    }

    /// The same, but with places that may be so far off.
    pub fn within(&self, off_by: f64) -> Vec<Step> {
        let Some((first, end)) = self.0.first().zip(self.0.len().checked_sub(1)) else {
            return Vec::new();
        };
        let mut kept = vec![*first];
        let mut open = vec![(0, end)];
        while let Some((from, to)) = open.pop() {
            let (a, b) = (self.0[from], self.0[to]);
            let between = (from + 1..to).map(|it| (it, self.0[it].off(a, b)));
            match between.max_by(|a, b| a.1.total_cmp(&b.1)) {
                Some((worst, off)) if off > off_by => {
                    // The earlier part comes first
                    open.push((worst, to));
                    open.push((from, worst));
                }
                _ => kept.push(b),
            }
        }
        while let [.., before, last] = kept.as_slice()
            && before.is_at((last.1, last.2))
        {
            kept.pop();
        }
        kept
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn way(all: &[(u64, i32, i32)]) -> Vec<Step> {
        let mut way = Way::default();
        for (t, x, y) in all {
            way.go(*t, (*x, *y));
        }
        way.short()
    }

    #[test]
    fn a_way_keeps_its_corners_and_when_somebody_set_off() {
        // It stands for 1.5 s, walks 600 to the right, and then 300 up
        let all = [
            (0, 0, 0),
            (500, 0, 0),
            (1_000, 0, 0),
            (1_500, 0, 0),
            (2_000, 150, 0),
            (2_500, 300, 0),
            (3_000, 450, 0),
            (3_500, 600, 0),
            (4_000, 600, 150),
            (4_500, 600, 300),
            // Nothing more happens
            (5_000, 600, 300),
            (9_000, 600, 300),
        ];
        let short = way(&all);
        let corners = [
            Step(0, 0, 0),
            Step(1_500, 0, 0),
            Step(3_500, 600, 0),
            Step(4_500, 600, 300),
        ];
        assert_eq!(short, corners);
    }

    #[test]
    fn whoever_never_moves_is_in_one_place() {
        assert_eq!(way(&[(0, 5, 6), (500, 5, 6), (900, 5, 6)]), [Step(0, 5, 6)]);
        // A step to the side and back is not worth telling
        let aside = way(&[(0, 5, 6), (500, 40, 6), (900, 5, 6)]);
        assert_eq!(aside, [Step(0, 5, 6)]);
        assert_eq!(way(&[]), []);
    }
}
