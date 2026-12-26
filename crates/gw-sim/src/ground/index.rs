//! Finds the pieces of the ground that are near a point without looking at all of them.

use gw_core::{Position, Trapezoid};

/// Width and height of a cell, unless there would be too many. Real maps have some thousand pieces, and most of them are smaller than this.
const CELL: f32 = 400.0;
/// Pieces count as this much larger on all sides, for rounding.
const MARGIN: f32 = 1.0;
/// So many cells there are at most.
const MOST_CELLS: usize = 1 << 20;

/// A grid over the whole ground. Each cell has the numbers of all pieces that reach into it, in their order.
#[derive(Clone, Debug, Default)]
pub(super) struct Index {
    west: f32,
    south: f32,
    cell: f32,
    columns: usize,
    rows: usize,
    /// Where the pieces of each cell begin in the list, and at last its end.
    begins: Vec<u32>,
    pieces: Vec<u32>,
}

/// From west to east and from south to north.
fn sides(piece: &Trapezoid) -> [f32; 4] {
    let (top, bottom) = (&piece.top, &piece.bottom);
    [
        top.left.min(bottom.left) - MARGIN,
        top.right.max(bottom.right) + MARGIN,
        bottom.y.min(top.y) - MARGIN,
        bottom.y.max(top.y) + MARGIN,
    ]
}

impl Index {
    pub fn of(pieces: &[Trapezoid]) -> Self {
        Self::over(&(0..).zip(pieces.iter().map(sides)).collect::<Vec<_>>())
    }

    /// Of rectangles with their numbers. Each has its west, east, south and north side.
    pub fn over(pieces: &[(u32, [f32; 4])]) -> Self {
        let start = [f32::INFINITY, -f32::INFINITY, f32::INFINITY, -f32::INFINITY];
        let [west, east, south, north] = pieces.iter().fold(start, |all, (_, it)| {
            [
                all[0].min(it[0]),
                all[1].max(it[1]),
                all[2].min(it[2]),
                all[3].max(it[3]),
            ]
        });
        if ![west, east, south, north].iter().all(|it| it.is_finite()) {
            return Self::default();
        }
        let mut cell = CELL;
        let (columns, rows) = loop {
            let count = |from: f32, to: f32| ((to - from) / cell) as usize + 1;
            let (columns, rows) = (count(west, east), count(south, north));
            if columns.saturating_mul(rows) <= MOST_CELLS {
                break (columns, rows);
            }
            cell *= 2.0;
        };
        let mut index = Self {
            west,
            south,
            cell,
            columns,
            rows,
            begins: Vec::new(),
            pieces: Vec::new(),
        };
        let mut cells = vec![Vec::new(); columns * rows];
        for (number, [west, east, south, north]) in pieces.iter().copied() {
            let (first, last) = (
                index.cell(Position::new(west, south)),
                index.cell(Position::new(east, north)),
            );
            for row in first.1..=last.1 {
                for column in first.0..=last.0 {
                    cells[row as usize * columns + column as usize].push(number);
                }
            }
        }
        for cell in cells {
            index.begins.push(index.pieces.len() as u32);
            index.pieces.extend(cell);
        }
        index.begins.push(index.pieces.len() as u32);
        index
    }

    /// Column and row, which can be outside.
    fn cell(&self, at: Position) -> (i32, i32) {
        let place = |way: f32| (way / self.cell).floor() as i32;
        (place(at.x - self.west), place(at.y - self.south))
    }

    fn pieces_of(&self, column: i32, row: i32) -> &[u32] {
        let is_inside =
            |place: i32, count: usize| usize::try_from(place).is_ok_and(|it| it < count);
        if !is_inside(column, self.columns) || !is_inside(row, self.rows) {
            return &[];
        }
        let cell = row as usize * self.columns + column as usize;
        &self.pieces[self.begins[cell] as usize..self.begins[cell + 1] as usize]
    }

    /// The pieces that can hold this point, in their order.
    pub fn at(&self, at: Position) -> &[u32] {
        let (column, row) = self.cell(at);
        self.pieces_of(column, row)
    }

    /// The pieces that can come near the straight line between two points. A piece can come more than once.
    pub fn between(&self, from: Position, to: Position) -> impl Iterator<Item = u32> {
        let (first, last) = (self.cell(from), self.cell(to));
        let across = |one: i32, other: i32, count: usize| {
            let end = i32::try_from(count).unwrap_or(i32::MAX);
            one.min(other).max(0)..one.max(other).saturating_add(1).min(end)
        };
        let columns = across(first.0, last.0, self.columns);
        let rows = across(first.1, last.1, self.rows);
        let cells = rows.flat_map(move |row| columns.clone().map(move |column| (column, row)));
        cells.flat_map(|(column, row)| self.pieces_of(column, row).iter().copied())
    }

    /// The pieces in the cells of a square around a point, `ring` cells away from its middle. A piece can come more than once.
    pub fn ring(&self, at: Position, ring: i32) -> impl Iterator<Item = u32> {
        let (column, row) = self.cell(at);
        let rows = (-ring..=ring).flat_map(move |up| {
            // Between the first and the last row there are only the two ends
            let is_whole = up.abs() == ring;
            let apart = if is_whole { 1 } else { 2 * ring };
            let across = (-ring..=ring).step_by(apart.max(1) as usize);
            across.map(move |right| (column.saturating_add(right), row.saturating_add(up)))
        });
        rows.flat_map(|(column, row)| self.pieces_of(column, row).iter().copied())
    }

    /// All pieces nearer than this are in the cells up to this ring.
    pub fn seen_within(&self, at: Position, ring: i32) -> f32 {
        let (column, row) = self.cell(at);
        let side = |way: f32, place: i32| {
            let low = way - (place - ring) as f32 * self.cell;
            let high = (place + ring + 1) as f32 * self.cell - way;
            low.min(high)
        };
        let nearest = side(at.x - self.west, column).min(side(at.y - self.south, row));
        (nearest - MARGIN).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use gw_core::Edge;

    use super::super::Ground;
    use super::super::way::within;
    use super::*;

    /// Pieces of all sizes on three planes, some of them above each other. Always the same ones.
    fn pieces() -> Vec<Trapezoid> {
        let mut last = 7_u32;
        let mut roll = |most: f32| {
            last = last.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (last >> 8) as f32 / (1 << 24) as f32 * most
        };
        let edge = |y, left, width| Edge {
            y,
            left,
            right: left + width,
        };
        let one = |number: u32| {
            let (left, low) = (roll(9_000.0) - 4_000.0, roll(9_000.0) - 6_000.0);
            let (width, height) = (roll(900.0), roll(300.0));
            Trapezoid {
                plane: number % 3,
                top: edge(low + height, left + roll(100.0), width),
                bottom: edge(low, left, width),
            }
        };
        (0..400).map(one).collect()
    }

    /// Looks at every piece, as slowly as it was done before there was an index.
    fn nearest_of_all(ground: &Ground, at: Position, plane: Option<u32>) -> Option<(f32, usize)> {
        let all = ground.walkable.trapezoids.iter().enumerate();
        let on_plane = all.filter(|(_, it)| plane.is_none_or(|plane| it.plane == plane));
        let away = on_plane.map(|(piece, it)| {
            let there = within(it, at);
            let (x, y) = (there.x - at.x, there.y - at.y);
            (x * x + y * y, piece)
        });
        away.min_by(|a, b| a.0.total_cmp(&b.0))
    }

    #[test]
    fn the_nearest_piece_is_the_same_as_without_an_index() {
        let ground = Ground::real(gw_core::Walkable {
            trapezoids: pieces(),
            complete: true,
            ..Default::default()
        });
        // On the ground, beside it and far outside of it
        for step in 0..3_000_u32 {
            let far = if step % 10 == 0 { 40.0 } else { 9.0 };
            let at = Position::new(
                ((step * 37) % 1_009) as f32 * far - 4_000.0,
                ((step * 61) % 1_013) as f32 * far - 6_000.0,
            );
            for plane in [None, Some(step % 3), Some(9)] {
                let found = ground.nearest(at, plane);
                let slow = nearest_of_all(&ground, at, plane);
                assert_eq!(
                    found.map(|it| it.piece),
                    slow.map(|it| it.1),
                    "{at:?} {plane:?}"
                );
            }
            let holds = |piece: &usize| ground.is_on(*piece, at);
            let first = (0..ground.walkable.trapezoids.len()).find(holds);
            assert_eq!(ground.find(at, |_| true), first, "{at:?}");
        }
    }
}
