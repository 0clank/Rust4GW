//! Asks the game for the heights of the ground, a few points at a time.

use std::time::Duration;

use gw_core::{Error, Game, MOST_HEIGHTS, MapId, Position, Result, Walkable};

use crate::entry::{Ground, Heights};

/// The most between two points of a piece, close enough to see slopes and stairs.
const STEP: f32 = 150.0;
/// The game answers in the next round of its main loop, or it has thrown the question away.
const ANSWER: Duration = Duration::from_secs(2);
const TRIES: u32 = 5;

/// The points of one map.
pub(super) struct Climb {
    pub map: MapId,
    pub is_town: bool,
    ground: Ground,
    /// Points in a row of each piece, and its number of points.
    pieces: Vec<(usize, usize)>,
    points: Vec<(Position, u32)>,
    found: Vec<Option<f32>>,
    asked: Option<Duration>,
    tries: u32,
}

impl Climb {
    pub fn new(map: MapId, is_town: bool, ground: Ground, walkable: &Walkable) -> Self {
        let mut points = Vec::new();
        let mut pieces = Vec::new();
        for piece in &walkable.trapezoids {
            let (top, bottom) = (piece.top, piece.bottom);
            let steps = |length: f32| (length.abs() / STEP).ceil().clamp(1.0, 200.0) as usize;
            let rows = steps(top.y - bottom.y);
            let columns = steps((top.right - top.left).max(bottom.right - bottom.left));
            for row in 0..=rows {
                let down = row as f32 / rows as f32;
                let between = |from: f32, to: f32, part: f32| from + (to - from) * part;
                let left = between(top.left, bottom.left, down);
                let right = between(top.right, bottom.right, down);
                let y = between(top.y, bottom.y, down);
                for column in 0..=columns {
                    let x = between(left, right, column as f32 / columns as f32);
                    points.push((Position::new(x, y), piece.plane));
                }
            }
            pieces.push((columns + 1, (rows + 1) * (columns + 1)));
        }
        Self {
            map,
            is_town,
            ground,
            pieces,
            points,
            found: Vec::new(),
            asked: None,
            tries: 0,
        }
    }

    /// True when all are there.
    pub fn look(&mut self, game: &dyn Game, now: Duration) -> Result<bool> {
        if let Some(asked) = self.asked {
            match game.heights() {
                Ok(Some(heights)) => {
                    self.found.extend(heights);
                    self.tries = 0;
                }
                Err(error) if !error.is_passing() => return Err(error),
                _ if now < asked + ANSWER => return Ok(false),
                _ if self.tries >= TRIES => {
                    return Err(Error::Failed("the game does not answer".to_owned()));
                }
                _ => {}
            }
            self.asked = None;
        }
        let left = self.points.get(self.found.len()..).unwrap_or_default();
        if left.is_empty() {
            return Ok(true);
        }
        match game.ask_heights(&left[..left.len().min(MOST_HEIGHTS)]) {
            Err(error) if !error.is_passing() => Err(error),
            // Also if it could not be asked just now: then it is the same as no answer
            _ => {
                self.asked = Some(now);
                self.tries += 1;
                Ok(false)
            }
        }
    }

    pub fn finish(&mut self) -> &Ground {
        let mut found = self.found.iter().map(|it| it.map(|it| it.round() as i32));
        let heights = self.pieces.iter().map(|(columns, count)| Heights {
            columns: *columns,
            all: found.by_ref().take(*count).collect(),
        });
        self.ground.heights = heights.collect();
        &self.ground
    }
}
