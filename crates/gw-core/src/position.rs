//! Places on a map.

use crate::math;

/// A point on the current map.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Position {
    pub x: f32,
    pub y: f32,
}

impl Position {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn distance_to(self, other: Self) -> f32 {
        let (x, y) = (self.x - other.x, self.y - other.y);
        // The same as `f32::hypot`, which is a call into the C library, and this is asked more often than anything else
        let (x, y) = (f64::from(x), f64::from(y));
        (x * x + y * y).sqrt() as f32
    }

    /// The point this far away in a direction, given in radians.
    pub fn towards(self, angle: f32, distance: f32) -> Self {
        Self::new(
            self.x + distance * math::cos(angle),
            self.y + distance * math::sin(angle),
        )
    }
}
