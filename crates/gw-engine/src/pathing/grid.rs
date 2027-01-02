//! The walkable ground as a grid of squares.

use std::sync::{Arc, OnceLock};

use gw_core::{MapId, Position, Walkable, math};
use gw_data::connections::{self, EarlyExit};

use super::cells::CellSet;
use super::pieces::{Area, Piece, Pieces};
use super::search::Open;

/// Width of a square, if the map is not too big for it.
// Utils-Pathing.au3: PATHING_CELL_SIZE
const SQUARE: f64 = 200.0;
/// Bigger maps get bigger squares.
// Utils-Pathing.au3: PATHING_MAX_CELLS
const MAX_SQUARES: f64 = 90_000.0;
// Utils-Pathing.au3: PATHING_LINK_SLOTS
const MAX_LINKS: usize = 16;

/// The exits closer than this to a cell keep the player away from it, so that it stays on the map.
// Utils-Pathing.au3: PATHING_EXIT_RADIUS
pub(crate) const EXIT_RADIUS: f64 = 800.0;
/// Less open ground than this is only a corner that the ground around an exit cuts off: that is 50 squares itself.
const CORNER: usize = 50;
/// Exits closer than this to each other are one exit.
// Utils-Pathing.au3: PATHING_SAME_EXIT
const SAME_EXIT: f64 = 600.0;

// Utils-Pathing.au3: PATHING_COST_EDGE, PATHING_COST_NEAR_EDGE. Ways keep to the middle of the ground
const COST_EDGE: u8 = 4;
const COST_NEAR_EDGE: u8 = 2;
const COST_OPEN: u8 = 1;
/// Near foes that are known. One that stands in the way is worth a detour of some seconds, and a fight takes longer
const COST_NEAR_FOES: u8 = COST_EDGE;
pub(super) const MAX_COST: u8 = COST_EDGE;
/// So far a point to walk to is from where one piece of the ground ends and the next one begins. In a recording of The Eternal Grove the
/// player did not stop at a point right there. It ran past it and back again, for minutes.
const OFF_NEXT_PIECE: f64 = 5.0;

/// One place on one plane of a [`WalkMap`], and only of this one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CellId(u32);

impl CellId {
    pub(super) fn new(index: usize) -> Self {
        Self(index as u32)
    }

    pub(super) fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum State {
    /// A square without ground.
    Wall,
    Open,
    /// The player got stuck here.
    Blocked,
    NearExit,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Cell {
    pub state: State,
    pub square: usize,
    pub plane: u32,
    /// The next cell of the same square.
    next: Option<CellId>,
    /// The piece in which its center is, or a thin one that only touches the square if not `exact`.
    pub piece: usize,
    exact: bool,
    pub cost: u8,
    /// Next to a wall or to the edge of its plane.
    pub edge: bool,
    /// See [`WalkMap::keep_away_from`].
    pub near_foes: bool,
}

/// Stands for a cell of another map, which was not to be asked for here.
const NOWHERE: Cell = Cell {
    state: State::Wall,
    square: 0,
    plane: 0,
    next: None,
    piece: 0,
    exact: false,
    cost: COST_OPEN,
    edge: true,
    near_foes: false,
};

/// Cells to which one can walk from another one.
#[derive(Clone, Copy, Debug)]
pub(super) struct Links {
    count: usize,
    cells: [CellId; MAX_LINKS],
}

/// A cell at a corner of a square, and the two beside both. One gets there in a straight line only if all three are open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Corner {
    pub to: CellId,
    pub beside: [CellId; 2],
}

impl Links {
    pub const NONE: Self = Self {
        count: 0,
        cells: [CellId(0); MAX_LINKS],
    };

    fn all(&self) -> &[CellId] {
        &self.cells[..self.count]
    }
}

/// Where one can walk on a map, for finding ways: see [`WalkMap::search_from`] and [`WalkMap::way_to`].
///
/// The ground is divided into squares. A square has a cell for each plane that covers its center, so one under a bridge has
/// two. Cells are linked where the ground leads from one to the other, and only there: a bridge over a street is not joined to
/// it.
///
/// Cells near an exit are never walked on, unless it is opened with [`WalkMap::open_exit`]. Others can be blocked for a while.
// Utils-Pathing.au3
#[derive(Debug)]
pub struct WalkMap {
    pub(super) pieces: Pieces,
    /// Width of a square.
    pub(super) size: f64,
    left: f64,
    low: f64,
    pub(super) width: usize,
    pub(super) height: usize,
    /// First one for each square, then the others of squares with more than one plane.
    cells: Vec<Cell>,
    pub(super) links: Vec<Links>,
    /// The links while all doors are open.
    all_links: Vec<Links>,
    /// For each cell those at its corners, unless there is a wall.
    corners: Vec<[Option<Corner>; 4]>,
    exits: Vec<Position>,
    /// Those of them that take the player before it is there.
    early: Vec<EarlyExit>,
    /// How close to an exit the player has been without being taken, for those that it came close to.
    been_near: Vec<(Position, f32)>,
    /// How often something was closed or opened since the ground was read.
    changes: u32,
    /// What all searches go over, until something is closed or opened.
    open: OnceLock<Arc<Open>>,
}

impl WalkMap {
    // Utils-Pathing.au3: PathingBuildGrid and PathingMarkExits
    pub fn new(walkable: &Walkable) -> Self {
        let pieces = Pieces::new(walkable);
        let bounds = pieces.iter().map(|(_, piece)| piece.bounds());
        let bounds = bounds.reduce(Area::around).unwrap_or(Area {
            left: 0.0,
            right: 0.0,
            low: 0.0,
            high: 0.0,
        });
        let mut size = SQUARE;
        let (width, height) = loop {
            let width = ((bounds.right - bounds.left) / size).floor() + 1.0;
            let height = ((bounds.high - bounds.low) / size).floor() + 1.0;
            if width * height <= MAX_SQUARES {
                break (width as usize, height as usize);
            }
            size += 25.0;
        };
        let wall = |square| Cell {
            state: State::Wall,
            square,
            plane: 0,
            next: None,
            piece: 0,
            exact: false,
            cost: COST_OPEN,
            edge: false,
            near_foes: false,
        };
        let mut map = Self {
            size,
            left: bounds.left,
            low: bounds.low,
            width,
            height,
            cells: (0..width * height).map(wall).collect(),
            links: Vec::new(),
            all_links: Vec::new(),
            corners: Vec::new(),
            exits: walkable.exits.clone().unwrap_or_default(),
            early: Vec::new(),
            been_near: Vec::new(),
            changes: 0,
            open: OnceLock::new(),
            pieces,
        };
        for index in 0..walkable.trapezoids.len() {
            if let Some(piece) = map.pieces.get(index).copied() {
                map.cover(index, &piece);
            }
        }
        map.links = vec![Links::NONE; map.cells.len()];
        map.link_neighbours();
        for index in 0..map.cells.len() {
            if map.cells[index].state != State::Wall {
                map.link_corners(CellId::new(index), &[1]);
            }
        }
        map.bridge_gaps();
        map.open_shortcuts();
        map.all_links.clone_from(&map.links);
        map.find_corners();
        map.set_costs();
        map.close_exits();
        map
    }

    /// Makes the cells whose centers are in a piece.
    fn cover(&mut self, index: usize, piece: &Piece) {
        if piece.is_flat() {
            return;
        }
        // First and last row or column whose center is between the two. Nothing if the last is before the first
        let between = |from: f64, to: f64, count: usize| {
            let first = (from / self.size - 0.5).ceil().max(0.0) as i64;
            let last = ((to / self.size - 0.5).floor() as i64).min(count as i64 - 1);
            first..=last
        };
        let rows = between(piece.low.y - self.low, piece.high.y - self.low, self.height);
        let mut found = Vec::new();
        for row in rows {
            let (left, right) = piece.ends_at(self.low + (row as f64 + 0.5) * self.size);
            let columns = between(left - self.left, right - self.left, self.width);
            found.extend(columns.map(|column| row as usize * self.width + column as usize));
        }
        for &square in &found {
            let cell = match self.on_plane(square, piece.plane) {
                Some(cell) if self.cells[cell.index()].exact => continue,
                Some(cell) => cell,
                None => self.add_cell(square, piece.plane),
            };
            let cell = &mut self.cells[cell.index()];
            cell.piece = index;
            cell.exact = true;
        }
        // One without the center of any square still gets a cell
        if found.is_empty() {
            let (low, high) = (piece.low, piece.high);
            let square = self.square_near(
                (low.left + low.right + high.left + high.right) / 4.0,
                f64::midpoint(low.y, high.y),
            );
            if self.on_plane(square, piece.plane).is_none() {
                self.add_inexact(square, piece.plane, index);
            }
        }
    }

    // Utils-Pathing.au3: PathingNewCell
    fn add_cell(&mut self, square: usize, plane: u32) -> CellId {
        let first = &mut self.cells[square];
        if first.state == State::Wall {
            first.state = State::Open;
            first.plane = plane;
            return CellId::new(square);
        }
        // Behind the first one, before all others
        let mut new = *first;
        new.plane = plane;
        new.exact = false;
        let id = CellId::new(self.cells.len());
        self.cells[square].next = Some(id);
        self.cells.push(new);
        id
    }

    /// A cell whose center is not in its piece.
    pub(super) fn add_inexact(&mut self, square: usize, plane: u32, piece: usize) -> CellId {
        let cell = self.add_cell(square, plane);
        self.cells[cell.index()].piece = piece;
        cell
    }

    pub(super) fn is_wall(&self, cell: CellId) -> bool {
        self.cell(cell).state == State::Wall
    }

    fn link_neighbours(&mut self) {
        for square in 0..self.width * self.height {
            for one in self.cells_of(square).collect::<Vec<_>>() {
                let mut other = self.cells[one.index()].next;
                while let Some(id) = other {
                    self.link_if_joined(one, id);
                    other = self.cells[id.index()].next;
                }
                for beside in [(1, 0), (0, 1)] {
                    let Some(beside) = self.beside(square, beside) else {
                        continue;
                    };
                    for other in self.cells_of(beside).collect::<Vec<_>>() {
                        self.link_if_joined(one, other);
                    }
                }
            }
        }
    }

    pub(super) fn link_if_joined(&mut self, one: CellId, other: CellId) {
        let (a, b) = (&self.cells[one.index()], &self.cells[other.index()]);
        if self.is_joined((a.square, a.piece), (b.square, b.piece)) {
            self.link(one, other);
        }
    }

    // Utils-Pathing.au3: PathingLink. One with too many links gets no more
    fn link(&mut self, one: CellId, other: CellId) {
        if [one, other]
            .iter()
            .any(|&cell| self.links(cell).len() >= MAX_LINKS)
        {
            return;
        }
        for (from, to) in [(one, other), (other, one)] {
            let links = &mut self.links[from.index()];
            links.cells[links.count] = to;
            links.count += 1;
        }
    }

    /// Whether the ground leads from a piece in one square to a piece in the same square or one beside it, corners included,
    /// without going further than half a square outside of them. For corners, not at all outside.
    // Utils-Pathing.au3: PathingCellsJoin and PathingSquaresJoin
    pub(super) fn is_joined(
        &self,
        (square, piece): (usize, usize),
        (other, to): (usize, usize),
    ) -> bool {
        if piece == to {
            return true;
        }
        let (column, row) = self.column_and_row(square);
        let (other_column, other_row) = self.column_and_row(other);
        let margin = if column != other_column && row != other_row {
            0.0
        } else {
            0.5
        };
        let from = |a: usize, b: usize| (a.min(b) as f64 - margin) * self.size;
        let to_end = |a: usize, b: usize| (a.max(b) as f64 + 1.0 + margin) * self.size;
        let area = Area {
            left: self.left + from(column, other_column),
            right: self.left + to_end(column, other_column),
            low: self.low + from(row, other_row),
            high: self.low + to_end(row, other_row),
        };
        self.pieces.lead_to(piece, to, area)
    }

    pub(super) fn is_linked(&self, one: CellId, other: CellId) -> bool {
        self.links(one).contains(&other)
    }

    /// Links a cell with those at the corners of its square, if no cell beside both leads there: in a narrow passage the
    /// squares may touch only at their corners. `rows` are 1 for the corners above and -1 for those below.
    // Utils-Pathing.au3: PathingLinkDiagonals
    pub(super) fn link_corners(&mut self, one: CellId, rows: &[isize]) {
        for &row in rows {
            for column in [-1, 1] {
                let Cell { square, piece, .. } = self.cells[one.index()];
                let Some(corner) = self.beside(square, (column, row)) else {
                    continue;
                };
                for other in self.cells_of(corner).collect::<Vec<_>>() {
                    let is_around = || {
                        let mut links = self.links(one).iter();
                        links.any(|&between| self.is_linked(between, other))
                    };
                    let to = (corner, self.cells[other.index()].piece);
                    if !self.is_linked(one, other)
                        && !is_around()
                        && self.is_joined((square, piece), to)
                    {
                        self.link(one, other);
                    }
                }
            }
        }
    }

    /// Cells with less than four squares linked beside them are at a wall, and cost most.
    // Utils-Pathing.au3: PathingSetCosts
    fn set_costs(&mut self) {
        for index in 0..self.cells.len() {
            let Cell { state, square, .. } = self.cells[index];
            if state == State::Wall {
                continue;
            }
            let sides = [(1, 0), (-1, 0), (0, 1), (0, -1)];
            let is_open = sides.iter().all(|&side| {
                let beside = self.beside(square, side);
                let mut links = self.links[index].all().iter();
                beside.is_some()
                    && links.any(|cell| Some(self.cells[cell.index()].square) == beside)
            });
            self.cells[index].edge = !is_open;
        }
        for index in 0..self.cells.len() {
            let mut links = self.links[index].all().iter();
            let cost = if self.cells[index].edge {
                COST_EDGE
            } else if links.any(|cell| self.cells[cell.index()].edge) {
                COST_NEAR_EDGE
            } else {
                COST_OPEN
            };
            self.cells[index].cost = cost;
        }
    }

    // Utils-Pathing.au3: PathingMarkExits
    fn close_exits(&mut self) {
        let radius = (EXIT_RADIUS / self.size).ceil() as i64;
        for exit in self.closed_places().collect::<Vec<_>>() {
            for square in self.squares_around(exit, radius) {
                if self.square_center(square).distance_to(exit) > EXIT_RADIUS as f32 {
                    continue;
                }
                for cell in self.cells_of(square).collect::<Vec<_>>() {
                    self.cells[cell.index()].state = State::NearExit;
                }
            }
        }
    }

    /// Keeps the player away from what the client does not know of the exits of this map too: those without a portal, and where
    /// those begin that take the player early.
    pub fn close_exits_of(&mut self, map: MapId) {
        let unmarked = connections::unmarked_exits(map);
        self.exits.extend(unmarked.map(|exit| exit.at));
        self.early.extend(connections::early_exits(map));
        self.close_exits();
        self.has_changed();
    }

    /// Lets the player walk to the exit at this point, to leave the map through it. The others stay closed.
    // Utils-Pathing.au3: PathingOpenExit
    pub fn open_exit(&mut self, at: Position) {
        self.has_changed();
        self.exits
            .retain(|exit| exit.distance_to(at) >= SAME_EXIT as f32);
        self.early
            .retain(|exit| exit.at.distance_to(at) >= SAME_EXIT as f32);
        for cell in &mut self.cells {
            if cell.state == State::NearExit {
                cell.state = State::Open;
            }
        }
        self.close_exits();
    }

    /// The player can come in so close to an exit that the ground around it cuts the player off from the map, as on the way down to
    /// Unwaking Waters. Then this opens the shortest way out of there, over ground that is not closer to the exit than the player
    /// has been, whom it has not taken. `plane` and `radius` are as for [`WalkMap::nearest_walkable`]. Returns whether it did.
    pub fn open_way_out(&mut self, at: Position, plane: Option<u32>, radius: u32) -> bool {
        self.note_exits_near(at);
        let Some(own) = self.standing_on(at, plane) else {
            return false;
        };
        if self.is_walkable(own) && !self.is_in_corner(own) {
            return false;
        }
        let is_open = |state| state == State::Open;
        let mut before = vec![None; self.cells.len()];
        before[own.index()] = Some(own);
        let mut met = vec![own];
        let mut known = CellSet::default();
        // The largest open ground that is joined to the player like this, and where one gets on it
        let mut best: Option<(usize, CellId)> = None;
        let mut next = 0;
        while let Some(&cell) = met.get(next) {
            next += 1;
            if self.is_walkable(cell) && !known.contains(&cell) {
                let around = self.joined_cells(cell, is_open);
                if around.len() >= best.map_or(CORNER, |(most, _)| most + 1) {
                    best = Some((around.len(), cell));
                }
                known.extend(around);
            }
            for &link in self.links(cell) {
                let leads_on = match self.cell(link).state {
                    State::Open => true,
                    State::NearExit => self.is_as_far_as_before(link),
                    State::Wall | State::Blocked => false,
                };
                if leads_on && before[link.index()].is_none() {
                    before[link.index()] = Some(cell);
                    met.push(link);
                }
            }
        }
        let Some((_, out)) = best else {
            return false;
        };
        // All ways begin at the nearest open place, and that one is as good
        let usual = self.nearest_walkable(at, plane, radius);
        if usual.is_some_and(|cell| self.joined_cells(cell, is_open).contains(&out)) {
            return false;
        }
        let mut cell = out;
        while let Some(from) = before[cell.index()].filter(|from| *from != cell) {
            cell = from;
            self.cells[cell.index()].state = State::Open;
        }
        self.has_changed();
        true
    }

    /// Whether only few cells can be walked to from this one.
    fn is_in_corner(&self, cell: CellId) -> bool {
        let mut met = vec![cell];
        let mut next = 0;
        while let Some(&cell) = met.get(next).filter(|_| met.len() < CORNER) {
            next += 1;
            for &link in self.links(cell) {
                if self.is_walkable(link) && !met.contains(&link) {
                    met.push(link);
                }
            }
        }
        met.len() < CORNER
    }

    /// Remembers how close to each exit the player has been.
    fn note_exits_near(&mut self, at: Position) {
        let exits = self
            .closed_places()
            .map(|exit| (exit, exit.distance_to(at)));
        let near: Vec<_> = exits
            .filter(|(_, away)| *away <= EXIT_RADIUS as f32)
            .collect();
        for (exit, away) in near {
            match self.been_near.iter_mut().find(|(it, _)| *it == exit) {
                Some((_, least)) => *least = least.min(away),
                None => self.been_near.push((exit, away)),
            }
        }
    }

    /// Whether a cell is not closer to any exit than the player has been, give or take half a square.
    fn is_as_far_as_before(&self, cell: CellId) -> bool {
        let center = self.center(cell);
        self.closed_places().all(|exit| {
            let been = self.been_near.iter().find(|(it, _)| *it == exit);
            let least = been.map_or(EXIT_RADIUS as f32, |(_, least)| {
                least - self.square_size() / 2.0
            });
            center.distance_to(exit) >= least
        })
    }

    /// The cell under a player, also one near an exit. One beside it if the middle of its square is in a wall.
    fn standing_on(&self, at: Position, plane: Option<u32>) -> Option<CellId> {
        let distance = |cell: &CellId| self.center(*cell).distance_to(at);
        self.squares_around(at, 1)
            .flat_map(|square| self.cells_of(square))
            .filter(|&cell| !self.is_wall(cell))
            .filter(|&cell| plane.is_none_or(|plane| self.plane(cell) == plane))
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
    }

    /// Closes the doors on these planes, and opens all others. The cells stay the same. Returns whether anything has changed.
    pub fn set_closed_planes(&mut self, planes: &[u32]) -> bool {
        let planes = planes.iter().copied().collect();
        if self.pieces.closed == planes {
            return false;
        }
        self.pieces.closed = planes;
        self.has_changed();
        for index in 0..self.links.len() {
            let Cell { square, piece, .. } = self.cells[index];
            let mut links = Links::NONE;
            for &to in self.all_links[index].all() {
                let other = &self.cells[to.index()];
                if self.is_joined((square, piece), (other.square, other.piece)) {
                    links.cells[links.count] = to;
                    links.count += 1;
                }
            }
            self.links[index] = links;
        }
        self.find_corners();
        true
    }

    /// A cell is at an open corner if one gets to it on both ways around that corner.
    fn find_corners(&mut self) {
        let corners = (0..self.cells.len()).map(|index| self.corners_of(CellId::new(index)));
        self.corners = corners.collect();
    }

    fn corners_of(&self, cell: CellId) -> [Option<Corner>; 4] {
        let square = self.cell(cell).square;
        [(-1, -1), (1, -1), (-1, 1), (1, 1)].map(|(column, row)| {
            let to = self.beside(square, (column, row))?;
            let linked = |side| {
                let beside = self.beside(square, side);
                let links = self.links(cell).iter().copied();
                links.filter(move |link| Some(self.cell(*link).square) == beside)
            };
            linked((column, 0)).find_map(|one| {
                let mut ends = self.links(one).iter().copied();
                ends.find_map(|end| {
                    let other = linked((0, row)).find(|&other| self.is_linked(other, end))?;
                    (self.cell(end).square == to).then_some(Corner {
                        to: end,
                        beside: [one, other],
                    })
                })
            })
        })
    }

    /// The cells that one gets to from this one across a corner of its square.
    pub(super) fn corners(&self, cell: CellId) -> impl Iterator<Item = CellId> {
        let corners = self.corners.get(cell.index()).into_iter().flatten();
        let open = corners.flatten().filter(|corner| {
            let mut beside = corner.beside.iter();
            beside.all(|&cell| self.is_walkable(cell))
        });
        open.map(|corner| corner.to)
    }

    /// The exits that the player is kept away from.
    pub fn closed_exits(&self) -> &[Position] {
        &self.exits
    }

    /// The same, and where those of them begin that take the player earlier.
    pub(crate) fn closed_places(&self) -> impl Iterator<Item = Position> {
        let early = self.early.iter().map(|exit| exit.begins);
        self.exits.iter().copied().chain(early)
    }

    /// Where the closed exit at this point begins, if the player is taken before it is there.
    pub(crate) fn early_place_of(&self, exit: Position) -> Option<Position> {
        let mut early = self.early.iter();
        let found = early.find(|early| early.at.distance_to(exit) < SAME_EXIT as f32);
        found.map(|early| early.begins)
    }

    /// No way goes through this cell any more, until [`WalkMap::unblock_all`].
    // Utils-Pathing.au3: PathingBlockCell
    pub fn block(&mut self, cell: CellId) {
        if let Some(cell) = self.cells.get_mut(cell.index())
            && cell.state == State::Open
        {
            cell.state = State::Blocked;
            self.has_changed();
        }
    }

    pub(crate) fn unblock(&mut self, cell: CellId) {
        if let Some(cell) = self.cells.get_mut(cell.index())
            && cell.state == State::Blocked
        {
            cell.state = State::Open;
            self.has_changed();
        }
    }

    /// From now on ways go around these places if that is not much longer. They still go there if they end there, or if nothing else
    /// leads on.
    pub fn keep_away_from(&mut self, places: &[Position], distance: f32) {
        for index in 0..self.cells.len() {
            if self.cells[index].state == State::Wall {
                continue;
            }
            let center = self.square_center(self.cells[index].square);
            if places.iter().any(|it| it.distance_to(center) < distance) {
                let cell = &mut self.cells[index];
                cell.near_foes = true;
                cell.cost = cell.cost.max(COST_NEAR_FOES);
            }
        }
        self.has_changed();
    }

    /// Returns how many cells were blocked.
    // Utils-Pathing.au3: PathingUnblockAll
    pub fn unblock_all(&mut self) -> usize {
        let blocked = self.cells.iter_mut();
        let blocked = blocked.filter(|cell| cell.state == State::Blocked);
        let count = blocked.map(|cell| cell.state = State::Open).count();
        if count > 0 {
            self.has_changed();
        }
        count
    }

    fn has_changed(&mut self) {
        self.changes += 1;
        self.open = OnceLock::new();
    }

    pub(super) fn open(&self) -> Arc<Open> {
        self.open.get_or_init(|| Arc::new(Open::new(self))).clone()
    }

    /// Another number than before means that ways can lead elsewhere now.
    pub(crate) fn changes(&self) -> u32 {
        self.changes
    }

    /// Width of the squares.
    pub fn square_size(&self) -> f32 {
        self.size as f32
    }

    /// Neither blocked nor near a closed exit.
    pub fn is_walkable(&self, cell: CellId) -> bool {
        let cell = self.cells.get(cell.index());
        cell.is_some_and(|cell| cell.state == State::Open)
    }

    /// How many cells can be walked on.
    pub fn walkable_count(&self) -> usize {
        let open = self.cells.iter().filter(|cell| cell.state == State::Open);
        open.count()
    }

    /// Center of the square of a cell. It can lie in a wall, if the passage there is narrow.
    pub fn center(&self, cell: CellId) -> Position {
        self.square_center(self.cell(cell).square)
    }

    /// Next to a wall or to the edge of its plane.
    pub fn is_at_wall(&self, cell: CellId) -> bool {
        self.cell(cell).edge
    }

    pub fn plane(&self, cell: CellId) -> u32 {
        self.cell(cell).plane
    }

    /// The cell of a point on a plane, also one that is blocked or near an exit.
    // Utils-Pathing.au3: PathingCellAt
    pub fn cell_at(&self, at: Position, plane: u32) -> Option<CellId> {
        let (column, row) = self.place(at);
        self.on_plane(self.square_at(column, row)?, plane)
    }

    /// The walkable cell nearest to a point, up to `radius` squares around it. With a plane, one of this plane if there is any.
    ///
    /// Cells are looked at ring by ring, and the first ring with one ends the search.
    // Utils-Pathing.au3: PathingNearestWalkableCell
    pub fn nearest_walkable(
        &self,
        at: Position,
        plane: Option<u32>,
        radius: u32,
    ) -> Option<CellId> {
        let nearest = |plane: Option<u32>| {
            (0..=i64::from(radius)).find_map(|ring| self.nearest_in_ring(at, plane, ring))
        };
        nearest(plane).or_else(|| plane.and_then(|_| nearest(None)))
    }

    // Utils-Pathing.au3: PathingNearestCellOnPlane
    fn nearest_in_ring(&self, at: Position, plane: Option<u32>, ring: i64) -> Option<CellId> {
        let (column, row) = self.place(at);
        let squares = self.squares_around(at, ring).filter(|&square| {
            let (c, r) = self.column_and_row(square);
            (r as i64 - row).abs() == ring || (c as i64 - column).abs() == ring
        });
        let distance = |cell: &CellId| self.center(*cell).distance_to(at);
        squares
            .flat_map(|square| self.cells_of(square))
            .filter(|&cell| {
                self.is_walkable(cell) && plane.is_none_or(|plane| self.plane(cell) == plane)
            })
            // The first of several
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
    }

    /// Walkable cells that can be reached from a cell in this many steps, not further away than `distance` in a straight line:
    /// what is around it, but not behind walls or on other levels. Begins with the cell itself.
    // Utils-Pathing.au3: PathingCellsWithin
    pub fn cells_within(&self, start: CellId, steps: u32, distance: f32) -> Vec<CellId> {
        self.spread(start, steps, distance, &mut vec![false; self.cells.len()])
    }

    /// The same. Notes in `is_met` which cells they are.
    fn spread(&self, start: CellId, steps: u32, distance: f32, is_met: &mut [bool]) -> Vec<CellId> {
        if !self.is_walkable(start) {
            return Vec::new();
        }
        let ground = self.open();
        let (column, row) = ground.column_and_row(start);
        let reach = self.reach(distance);
        let is_near = |cell: CellId| {
            let (other_column, other_row) = ground.column_and_row(cell);
            let columns = reach.get(row.abs_diff(other_row) as usize);
            columns.is_some_and(|columns| column.abs_diff(other_column) <= *columns)
        };
        is_met[start.index()] = true;
        let mut met = vec![start];
        let mut from = 0;
        for _ in 0..steps {
            let to = met.len();
            for index in from..to {
                for &next in self.links(met[index]) {
                    if !is_met[next.index()] && is_near(next) && self.is_walkable(next) {
                        is_met[next.index()] = true;
                        met.push(next);
                    }
                }
            }
            from = to;
        }
        met
    }

    /// For each number of rows, how many columns away a square can be to be within a distance.
    fn reach(&self, distance: f32) -> Vec<u32> {
        let radius = f64::from(distance) / self.size;
        let most = radius.max(0.0) as u32;
        let mut columns = most;
        let mut reach = Vec::new();
        for row in 0..=most {
            while math::hypot_f64(f64::from(columns), f64::from(row)) > radius {
                let Some(less) = columns.checked_sub(1) else {
                    return reach;
                };
                columns = less;
            }
            reach.push(columns);
        }
        reach
    }

    /// What a player on a cell sees who sees so far. That is also what lies above or below, because the compass knows no levels.
    pub(crate) fn cells_seen_from(&self, cell: CellId, cover: f32) -> Vec<CellId> {
        let mut is_met = vec![false; self.cells.len()];
        let mut seen = self.spread(cell, self.steps_in_sight(cover), cover, &mut is_met);
        for index in 0..seen.len() {
            for other in self.cells_of(self.cell(seen[index]).square) {
                if self.is_walkable(other) && !std::mem::replace(&mut is_met[other.index()], true) {
                    seen.push(other);
                }
            }
        }
        seen
    }

    /// Ways on the squares are up to 1.4 times longer than straight lines.
    fn steps_in_sight(&self, cover: f32) -> u32 {
        (1.4 * cover / self.square_size()).ceil() as u32
    }

    /// All cells that can be walked on.
    pub(crate) fn walkable_cells(&self) -> impl Iterator<Item = CellId> {
        self.all_cells().filter(|&cell| self.is_walkable(cell))
    }

    pub(super) fn all_cells(&self) -> impl Iterator<Item = CellId> + use<> {
        (0..self.cells.len()).map(CellId::new)
    }

    /// All ground that is joined to a cell, also what is blocked or near an exit. Begins with the cell itself.
    // Utils-Pathing.au3: PathingConnectedCells
    pub(crate) fn connected_cells(&self, start: CellId) -> Vec<CellId> {
        self.joined_cells(start, |_| true)
    }

    /// The ground to which a cell is joined only past a closed exit. The player would leave the map on the way there.
    pub(crate) fn cells_behind_exits(&self, start: CellId) -> CellSet {
        let mut behind = CellSet::default();
        behind.extend(self.connected_cells(start));
        for cell in self.joined_cells(start, |state| state != State::NearExit) {
            behind.remove(&cell);
        }
        behind
    }

    fn joined_cells(&self, start: CellId, leads_on: impl Fn(State) -> bool) -> Vec<CellId> {
        if self.is_wall(start) {
            return Vec::new();
        }
        let mut is_met = vec![false; self.cells.len()];
        is_met[start.index()] = true;
        let mut met = vec![start];
        let mut next = 0;
        while let Some(&cell) = met.get(next) {
            next += 1;
            for &link in self.links(cell) {
                let leads_on = leads_on(self.cell(link).state);
                if leads_on && !std::mem::replace(&mut is_met[link.index()], true) {
                    met.push(link);
                }
            }
        }
        met
    }

    /// The cells on the plane of this one, in the squares up to `radius` around it.
    // Utils-Pathing.au3: PathingCellsAround
    pub(crate) fn cells_around(&self, cell: CellId, radius: u32) -> Vec<CellId> {
        let plane = self.plane(cell);
        let squares = self.squares_around(self.center(cell), radius.into());
        squares
            .filter_map(|square| self.on_plane(square, plane))
            .collect()
    }

    pub(super) fn cell(&self, cell: CellId) -> &Cell {
        self.cells.get(cell.index()).unwrap_or(&NOWHERE)
    }

    pub(super) fn cell_count(&self) -> usize {
        self.cells.len()
    }

    pub(super) fn links(&self, cell: CellId) -> &[CellId] {
        self.links.get(cell.index()).map_or(&[], Links::all)
    }

    /// Where one could go on to if no door were closed.
    pub(super) fn links_with_open_doors(&self, cell: CellId) -> &[CellId] {
        self.all_links.get(cell.index()).map_or(&[], Links::all)
    }

    /// Whether a cell belongs to a door that is closed.
    pub(crate) fn is_closed_door(&self, cell: CellId) -> bool {
        self.pieces.closed.contains(&self.plane(cell))
    }

    /// Distance between two cells, in squares.
    // Utils-Pathing.au3: PathingCellsDistance
    pub(super) fn squares_between(&self, a: CellId, b: CellId) -> f64 {
        let (column, row) = self.column_and_row(self.cell(a).square);
        let (other_column, other_row) = self.column_and_row(self.cell(b).square);
        let (x, y) = (column.abs_diff(other_column), row.abs_diff(other_row));
        math::hypot_f64(x as f64, y as f64)
    }

    /// Where to walk to for a cell: its center, or if that is in a wall, the nearest point of its piece.
    // Utils-Pathing.au3: PathingCellPoint
    pub(crate) fn point(&self, cell: CellId) -> Position {
        let center = self.center(cell);
        let cell = self.cell(cell);
        let piece = self.pieces.get(cell.piece);
        let Some(piece) = piece.filter(|piece| !cell.exact && !piece.is_flat()) else {
            return center;
        };
        let (x, y) = (f64::from(center.x), f64::from(center.y));
        let mut best: Option<(f64, f64, f64)> = None;
        for step in -4..=4 {
            let near = y + f64::from(step) * self.size / 8.0;
            let off = OFF_NEXT_PIECE.min((piece.high.y - piece.low.y) / 2.0);
            let near = near.min(piece.high.y - off).max(piece.low.y + off);
            let (left, right) = piece.ends_at(near);
            // A bit off the walls
            let margin = 40f64.min((right - left) / 2.0);
            let inside = x.min(right - margin).max(left + margin);
            let distance = (inside - x).powi(2) + (near - y).powi(2);
            if best.is_none_or(|(least, ..)| distance < least) {
                best = Some((distance, inside, near));
            }
        }
        best.map_or(center, |(_, x, y)| Position::new(x as f32, y as f32))
    }

    /// All cells of a square. None for a wall.
    pub(super) fn cells_of(&self, square: usize) -> impl Iterator<Item = CellId> {
        let first = (self.cells[square].state != State::Wall).then(|| CellId::new(square));
        std::iter::successors(first, |cell| self.cells[cell.index()].next)
    }

    pub(super) fn on_plane(&self, square: usize, plane: u32) -> Option<CellId> {
        self.cells_of(square)
            .find(|&cell| self.plane(cell) == plane)
    }

    pub(super) fn column_and_row(&self, square: usize) -> (usize, usize) {
        (square % self.width, square / self.width)
    }

    /// Column and row of a point, also outside of the grid.
    fn place(&self, at: Position) -> (i64, i64) {
        let column = (f64::from(at.x) - self.left) / self.size;
        let row = (f64::from(at.y) - self.low) / self.size;
        (column.floor() as i64, row.floor() as i64)
    }

    pub(super) fn square_at(&self, column: i64, row: i64) -> Option<usize> {
        let column = usize::try_from(column).ok().filter(|c| *c < self.width)?;
        let row = usize::try_from(row).ok().filter(|r| *r < self.height)?;
        Some(row * self.width + column)
    }

    /// The square of a point, or the one at the edge of the grid that is nearest to it.
    pub(super) fn square_near(&self, x: f64, y: f64) -> usize {
        let within = |at: f64, count: usize| (at.max(0.0) as usize).min(count - 1);
        let column = within((x - self.left) / self.size, self.width);
        let row = within((y - self.low) / self.size, self.height);
        row * self.width + column
    }

    /// The square so many columns and rows away.
    // Utils-Pathing.au3: PathingSquareBeside
    pub(super) fn beside(&self, square: usize, (columns, rows): (isize, isize)) -> Option<usize> {
        let (column, row) = self.column_and_row(square);
        self.square_at(column as i64 + columns as i64, row as i64 + rows as i64)
    }

    /// The walkable cells of all planes in the squares up to `radius` around a point.
    pub(crate) fn walkable_near(&self, at: Position, radius: u32) -> impl Iterator<Item = CellId> {
        let squares = self.squares_around(at, radius.into());
        let cells = squares.flat_map(|square| self.cells_of(square));
        cells.filter(|&cell| self.is_walkable(cell))
    }

    /// The squares up to `radius` around a point, row by row.
    fn squares_around(&self, at: Position, radius: i64) -> impl Iterator<Item = usize> + use<> {
        let (column, row) = self.place(at);
        let part = |center: i64, count: usize| {
            let from = center.saturating_sub(radius).max(0);
            from..center.saturating_add(radius + 1).min(count as i64)
        };
        let columns = part(column, self.width);
        let width = self.width;
        part(row, self.height).flat_map(move |row| {
            let columns = columns.clone();
            columns.map(move |column| row as usize * width + column as usize)
        })
    }

    fn square_center(&self, square: usize) -> Position {
        let (column, row) = self.column_and_row(square);
        Position::new(
            (self.left + (column as f64 + 0.5) * self.size) as f32,
            (self.low + (row as f64 + 0.5) * self.size) as f32,
        )
    }
}
