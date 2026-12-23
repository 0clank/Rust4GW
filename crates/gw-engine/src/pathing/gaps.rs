//! Passages so narrow that they miss the centers of all their squares.

use super::grid::{CellId, Links, WalkMap};
use super::pieces::Piece;

/// A square on the way through a piece that has no cell for it.
struct Candidate {
    square: usize,
    piece: usize,
    plane: u32,
    /// The next candidate of the same square.
    next: Option<usize>,
    /// The part of the grid from which it was reached, and the candidate before it on the way from there.
    owner: Option<usize>,
    before: Option<usize>,
    /// It lies between two parts and becomes a cell.
    keep: bool,
}

/// Parts of the grid that belong together, by the part each was joined to.
struct Parts(Vec<usize>);

impl Parts {
    // Utils-Pathing.au3: PathingRoot
    fn root(&mut self, mut part: usize) -> usize {
        while self.0[part] != part {
            self.0[part] = self.0[self.0[part]];
            part = self.0[part];
        }
        part
    }

    fn are_joined(&mut self, a: usize, b: usize) -> bool {
        self.root(a) == self.root(b)
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a), self.root(b));
        self.0[a] = b;
    }
}

const SQUARES_AROUND: [(isize, isize); 9] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (0, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];

impl WalkMap {
    /// Without this, what is behind a passage narrower than a square can be cut off. The squares along the middle of the pieces
    /// are looked at, and the shortest rows of them that join parts of the grid become cells. The others would only be edges of
    /// walls.
    // Utils-Pathing.au3: PathingBridgeGaps
    pub(super) fn bridge_gaps(&mut self) {
        let (part_of, count) = self.parts();
        if count < 2 {
            return;
        }
        let mut parts = Parts((0..count).collect());
        let (mut candidates, first) = self.candidates();

        // Those beside a part belong to it. One beside two parts joins them
        let mut order = Vec::new();
        for (index, candidate) in candidates.iter_mut().enumerate() {
            for around in SQUARES_AROUND {
                let Some(square) = self.beside(candidate.square, around) else {
                    continue;
                };
                for cell in self.cells_of(square) {
                    let part = part_of[cell.index()];
                    let is_new = match candidate.owner {
                        Some(owner) => !parts.are_joined(part, owner),
                        None => true,
                    };
                    let to = (square, self.cell(cell).piece);
                    if !is_new || !self.is_joined((candidate.square, candidate.piece), to) {
                        continue;
                    }
                    if let Some(owner) = candidate.owner {
                        parts.join(part, owner);
                        candidate.keep = true;
                    } else {
                        candidate.owner = Some(part);
                        order.push(index);
                    }
                }
            }
        }

        // From there outwards. Where two parts meet, the candidates in between are kept
        let mut at = 0;
        while let Some(&index) = order.get(at) {
            at += 1;
            let Candidate { square, piece, .. } = candidates[index];
            for around in SQUARES_AROUND {
                let Some(beside) = self.beside(square, around) else {
                    continue;
                };
                let mut next = first[beside];
                while let Some(other) = next {
                    next = candidates[other].next;
                    let Some(owner) = candidates[index].owner.filter(|_| other != index) else {
                        continue;
                    };
                    let is_new = match candidates[other].owner {
                        Some(part) => !parts.are_joined(part, owner),
                        None => true,
                    };
                    if !is_new
                        || !self.is_joined((square, piece), (beside, candidates[other].piece))
                    {
                        continue;
                    }
                    if let Some(part) = candidates[other].owner {
                        parts.join(part, owner);
                        keep_way_back(&mut candidates, index);
                        keep_way_back(&mut candidates, other);
                    } else {
                        candidates[other].owner = Some(owner);
                        candidates[other].before = Some(index);
                        order.push(other);
                    }
                }
            }
        }

        let kept = candidates.iter().filter(|candidate| candidate.keep);
        let added: Vec<CellId> = kept
            .map(|candidate| self.add_inexact(candidate.square, candidate.plane, candidate.piece))
            .collect();
        self.links.resize(self.cell_count(), Links::NONE);
        for &cell in &added {
            for side in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                let Some(square) = self.beside(self.cell(cell).square, side) else {
                    continue;
                };
                for other in self.cells_of(square).collect::<Vec<_>>() {
                    if other != cell && !self.is_linked(cell, other) {
                        self.link_if_joined(cell, other);
                    }
                }
            }
        }
        for &cell in &added {
            self.link_corners(cell, &[-1, 1]);
        }
    }

    /// For each cell the part of the grid it is in, and how many parts there are.
    fn parts(&self) -> (Vec<usize>, usize) {
        let mut part_of = vec![usize::MAX; self.cell_count()];
        let mut count = 0;
        for square in 0..self.cell_count() {
            // Also finds the further cells of a square, which come after all squares
            let start = CellId::new(square);
            if self.is_wall(start) || part_of[square] != usize::MAX {
                continue;
            }
            part_of[square] = count;
            let mut open = vec![start];
            while let Some(cell) = open.pop() {
                for &next in self.links(cell) {
                    if part_of[next.index()] == usize::MAX {
                        part_of[next.index()] = count;
                        open.push(next);
                    }
                }
            }
            count += 1;
        }
        (part_of, count)
    }

    /// The candidates, and the first one of each square.
    fn candidates(&self) -> (Vec<Candidate>, Vec<Option<usize>>) {
        let mut candidates = Vec::new();
        let mut first = vec![None; self.width * self.height];
        for (index, piece) in self.pieces.iter() {
            if piece.is_flat() {
                continue;
            }
            let (low, high) = (piece.low, piece.high);
            let mut lines = vec![(
                (f64::midpoint(low.left, low.right), low.y),
                (f64::midpoint(high.left, high.right), high.y),
            )];
            if high.y - low.y < self.size {
                let y = f64::midpoint(low.y, high.y);
                lines.push((
                    (f64::midpoint(low.left, high.left), y),
                    (f64::midpoint(low.right, high.right), y),
                ));
            }
            for (from, to) in lines {
                self.add_candidates(&mut candidates, &mut first, (index, piece), from, to);
            }
        }
        (candidates, first)
    }

    /// Adds the squares on a line in a piece that have neither a cell nor a candidate on its plane.
    // Utils-Pathing.au3: PathingAddCandidates
    fn add_candidates(
        &self,
        candidates: &mut Vec<Candidate>,
        first: &mut [Option<usize>],
        (index, piece): (usize, &Piece),
        from: (f64, f64),
        to: (f64, f64),
    ) {
        let (x, y) = (to.0 - from.0, to.1 - from.1);
        let steps = (x.abs().max(y.abs()) / (self.size / 4.0)).ceil() as u32;
        let mut last = None;
        for step in 0..=steps {
            let part = if steps == 0 {
                0.5
            } else {
                f64::from(step) / f64::from(steps)
            };
            let square = self.square_near(from.0 + x * part, from.1 + y * part);
            if last.replace(square) == Some(square) || self.on_plane(square, piece.plane).is_some()
            {
                continue;
            }
            let mut known =
                std::iter::successors(first[square], |&known: &usize| candidates[known].next);
            if known.any(|known| candidates[known].plane == piece.plane) {
                continue;
            }
            candidates.push(Candidate {
                square,
                piece: index,
                plane: piece.plane,
                next: first[square],
                owner: None,
                before: None,
                keep: false,
            });
            first[square] = Some(candidates.len() - 1);
        }
    }
}

/// Keeps a candidate and all before it, back to the part of the grid it was reached from.
fn keep_way_back(candidates: &mut [Candidate], from: usize) {
    let mut next = Some(from);
    while let Some(index) = next.filter(|&index| !candidates[index].keep) {
        candidates[index].keep = true;
        next = candidates[index].before;
    }
}
