//! Finding ways on a [`WalkMap`], and making few straight legs of them.

use std::cell::{OnceCell, Ref, RefCell};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};
use std::sync::Arc;

use gw_core::Position;

use super::grid::{Cell, CellId, MAX_COST, WalkMap};

/// Longest straight leg of a way.
// Utils-Pathing.au3: PATHING_MAX_LEG
pub const MAX_LEG: f32 = 2_000.0;
/// So far apart are the points of a line that are looked up.
const LINE_STEP: f32 = 20.0;
/// On a bridge the player is only told to go to points that are so far from the ground below it, if there is one. In Gyala Hatchery the
/// game led it to that ground from a point of the bridge near 9731, -12881, which has nothing below, but is 5 from where that begins. In
/// The Eternal Grove it did so from one near -3660, 6140, which is 33 away.
const ROOM: f64 = 100.0;

/// Length of a step to the square beside, and to one at a corner: 1.4 times as long.
pub(super) const STEP: u32 = 5;
pub(super) const ACROSS: u32 = 7;
/// So many costs can be open at the same time.
pub(super) const QUEUES: usize = 2 * MAX_COST as usize * ACROSS as usize + 1;

/// From one cell to the next.
#[derive(Clone, Copy, Debug)]
pub(super) struct Step {
    pub to: CellId,
    /// In parts of a square, see [`STEP`].
    pub length: u8,
    /// The length times what both cells cost, so that it is the same in both directions.
    pub cost: u8,
}

/// All cells that can be reached from one, with the way there. It stands for the [`WalkMap`] as it was when the search began.
///
/// Most ways are short and most maps are big, so it only goes as far as somebody asks.
#[derive(Clone, Debug)]
pub struct Search {
    start: CellId,
    ground: Arc<Open>,
    found: RefCell<Found>,
    /// All cells, once somebody has asked for them.
    all: OnceCell<Vec<CellId>>,
    /// Width of a square.
    size: f32,
}

/// The cells that can be walked on, and where one can go on to from each.
#[derive(Debug, Default)]
pub(super) struct Open {
    /// Where the steps of each cell begin. Those of the next one begin where they end.
    begins: Vec<u32>,
    steps: Vec<Step>,
    /// Column and row of each cell.
    squares: Vec<(u32, u32)>,
    /// For straight lines: see [`Beside`].
    beside: Vec<[Beside; 4]>,
}

/// The cell in the square to the right, to the left, above or below, if it is linked, on the same plane and can be walked on.
#[derive(Clone, Copy, Debug)]
struct Beside(u32);

impl Beside {
    const NONE: Self = Self(u32::MAX);
    /// Set if the cell is next to a wall or to the edge of its plane.
    const EDGE: u32 = 1 << 31;
    /// Set if known foes are near, see [`WalkMap::keep_away_from`].
    const NEAR_FOES: u32 = 1 << 30;

    fn cell(self) -> CellId {
        CellId::new((self.0 & !(Self::EDGE | Self::NEAR_FOES)) as usize)
    }

    fn is_any(self, of: u32) -> bool {
        self.0 & of != 0
    }

    fn is_none(self) -> bool {
        self.0 == Self::NONE.0
    }
}

/// How far a [`Search`] has come.
#[derive(Clone, Debug)]
struct Found {
    places: Vec<Place>,
    order: Vec<CellId>,
    /// One for each cost that can be open at the same time. Among ways of the same cost, the one found first counts.
    queues: Vec<Vec<CellId>>,
    waiting: usize,
    /// All that costs less has been looked at. So up to this, there are no cheaper ways than those found.
    cost: u32,
}

#[derive(Clone, Copy, Debug)]
struct Place {
    /// What it costs to walk there.
    cost: u32,
    /// Length of the way, in parts of a square: see [`STEP`].
    length: u32,
    /// The cell before it.
    before: Option<CellId>,
}

/// See [`WalkMap::ways_with_open_doors`].
#[derive(Debug)]
pub(crate) struct OpenWays {
    costs: Vec<u32>,
    before: Vec<Option<CellId>>,
}

impl OpenWays {
    /// What it costs to walk to a cell: 2 for each square, and up to four times that at a wall. The same as from there to the start.
    pub fn cost_to(&self, cell: CellId) -> Option<u32> {
        let cost = self.costs.get(cell.index()).copied();
        cost.filter(|cost| *cost != u32::MAX)
    }
}

/// A point to walk to in a straight line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waypoint {
    pub position: Position,
    pub plane: u32,
}

impl Open {
    pub fn new(ground: &WalkMap) -> Self {
        let mut open = Self::default();
        for cell in ground.all_cells() {
            open.begins.push(open.steps.len() as u32);
            let (column, row) = ground.column_and_row(ground.cell(cell).square);
            open.squares.push((column as u32, row as u32));
            if ground.is_walkable(cell) {
                let steps = ground.steps_from(cell);
                open.steps
                    .extend(steps.filter(|step| ground.is_walkable(step.to)));
            }
            let (column, row) = (column as i64, row as i64);
            let beside = [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(right, up)| {
                let beside = ground.linked_at(cell, column + right, row + up);
                beside.map_or(Beside::NONE, |cell| {
                    let Cell {
                        edge, near_foes, ..
                    } = *ground.cell(cell);
                    let edge = if edge { Beside::EDGE } else { 0 };
                    let near_foes = if near_foes { Beside::NEAR_FOES } else { 0 };
                    Beside(cell.index() as u32 | edge | near_foes)
                })
            });
            open.beside.push(beside);
        }
        open.begins.push(open.steps.len() as u32);
        open
    }

    pub fn column_and_row(&self, cell: CellId) -> (u32, u32) {
        self.squares.get(cell.index()).copied().unwrap_or_default()
    }

    pub fn steps(&self, cell: CellId) -> &[Step] {
        let ends = self.begins.get(cell.index()..cell.index() + 2);
        match ends {
            Some(&[from, to]) => &self.steps[from as usize..to as usize],
            _ => &[],
        }
    }

    /// See [`WalkMap::walk_line`]. Both cells have to be on the same plane, and `avoided` are the marks of [`Beside`] that only count on
    /// the chain.
    fn walk_line(
        &self,
        from: CellId,
        to: CellId,
        on_chain: &[bool],
        avoided: u32,
        mut pass: impl FnMut(CellId),
    ) -> bool {
        let (column, row) = self.column_and_row(from);
        let (last_column, last_row) = self.column_and_row(to);
        let (columns, rows) = (last_column.abs_diff(column), last_row.abs_diff(row));
        let sideways = if last_column > column { 0 } else { 1 };
        let upwards = if last_row > row { 2 } else { 3 };
        // Which line the way crosses first, the one to the side if this is negative: (2 * across + 1) * rows - (2 * along + 1) * columns
        let mut first = i64::from(rows) - i64::from(columns);
        let (more, less) = (2 * i64::from(rows), 2 * i64::from(columns));
        let (mut across, mut along) = (0, 0);
        let mut cell = from;
        while across < columns || along < rows {
            let is_sideways = along >= rows || (across < columns && first < 0);
            let side = if is_sideways {
                across += 1;
                first += more;
                sideways
            } else {
                along += 1;
                first -= less;
                upwards
            };
            let Some(next) = self.beside.get(cell.index()).map(|beside| beside[side]) else {
                return false;
            };
            if next.is_none() {
                return false;
            }
            cell = next.cell();
            let steps = across + along;
            let is_at_end = steps <= 1 || steps + 1 >= columns + rows;
            if next.is_any(avoided) && !on_chain[cell.index()] && !is_at_end {
                return false;
            }
            pass(cell);
        }
        cell == to
    }
}

impl Place {
    const NOT_REACHED: Self = Self {
        cost: u32::MAX,
        length: u32::MAX,
        before: None,
    };
}

impl Found {
    fn place(&self, cell: CellId) -> Place {
        let place = self.places.get(cell.index()).copied();
        place.unwrap_or(Place::NOT_REACHED)
    }

    fn reach(&mut self, cell: CellId, place: Place) {
        self.places[cell.index()] = place;
        self.queues[place.cost as usize % QUEUES].push(cell);
        self.waiting += 1;
    }

    /// Goes on from all cells of the lowest cost. False if everything was found.
    fn go_on(&mut self, ground: &Open) -> bool {
        if self.waiting == 0 {
            return false;
        }
        let cost = self.cost;
        let queue = cost as usize % QUEUES;
        let mut cells = std::mem::take(&mut self.queues[queue]);
        self.waiting -= cells.len();
        for cell in cells.drain(..) {
            let from = self.places[cell.index()];
            // A cheaper way was found in the meantime
            if from.cost != cost {
                continue;
            }
            self.order.push(cell);
            for step in ground.steps(cell) {
                let place = Place {
                    cost: cost + u32::from(step.cost),
                    length: from.length + u32::from(step.length),
                    before: Some(cell),
                };
                if place.cost < self.places[step.to.index()].cost {
                    self.reach(step.to, place);
                }
            }
        }
        // Keeps its memory
        self.queues[queue] = cells;
        self.cost += 1;
        true
    }
}

impl Search {
    // Utils-Pathing.au3: PathingIsReached
    pub fn is_reached(&self, cell: CellId) -> bool {
        let is_found = |found: &Found| found.place(cell).cost != u32::MAX;
        is_found(&self.found_until(is_found))
    }

    /// The reached cells, the cheapest first. The first one is the start.
    pub fn reached(&self) -> &[CellId] {
        self.all.get_or_init(|| {
            drop(self.found_until(|_| false));
            std::mem::take(&mut self.found.borrow_mut().order)
        })
    }

    /// Length of the way. As it is walked, it can be up to 8% shorter.
    pub fn length_to(&self, cell: CellId) -> Option<f32> {
        let length = self.place(cell)?.length;
        Some(length as f32 / STEP as f32 * self.size)
    }

    /// What it costs to walk there: 10 for each square, and up to four times that at a wall.
    // Utils-Pathing.au3: $pathing_distance, which is one more
    pub fn cost_to(&self, cell: CellId) -> Option<u32> {
        self.place(cell).map(|place| place.cost)
    }

    fn place(&self, cell: CellId) -> Option<Place> {
        let is_final = |found: &Found| found.place(cell).cost <= found.cost;
        let place = self.found_until(is_final).place(cell);
        (place.cost != u32::MAX).then_some(place)
    }

    /// Goes on until this is found, or until there is nothing more.
    fn found_until(&self, is_found: impl Fn(&Found) -> bool) -> Ref<'_, Found> {
        let found = self.found.borrow();
        if found.waiting == 0 || is_found(&found) {
            return found;
        }
        drop(found);
        let mut found = self.found.borrow_mut();
        while !is_found(&found) && found.go_on(&self.ground) {}
        drop(found);
        self.found.borrow()
    }

    /// The cells from the start to this one. Only itself if it was not reached.
    pub(super) fn chain(&self, to: CellId) -> Vec<CellId> {
        let is_final = |found: &Found| found.place(to).cost <= found.cost;
        let found = self.found_until(is_final);
        let before = |cell: &CellId| found.place(*cell).before;
        let mut chain: Vec<CellId> = std::iter::successors(Some(to), before).collect();
        chain.reverse();
        chain
    }
}

impl WalkMap {
    /// Finds the cheapest ways from a cell to all others. Nothing is reached from one that cannot be walked on.
    ///
    /// The original only goes from square to square beside each other, so its ways across open ground are up to 1.4 times
    /// longer. These also go across corners.
    // Utils-Pathing.au3: PathingSearchFrom
    pub fn search_from(&self, start: CellId) -> Search {
        let mut found = Found {
            places: vec![Place::NOT_REACHED; self.cell_count()],
            order: Vec::new(),
            queues: vec![Vec::new(); QUEUES],
            waiting: 0,
            cost: 0,
        };
        if self.is_walkable(start) {
            let place = Place {
                cost: 0,
                length: 0,
                before: None,
            };
            found.reach(start, place);
        }
        Search {
            start,
            ground: self.open(),
            found: RefCell::new(found),
            all: OnceCell::new(),
            size: self.square_size(),
        }
    }

    /// Where one can go on to from a cell.
    pub(super) fn steps_from(&self, cell: CellId) -> impl Iterator<Item = Step> {
        // Through a narrow passage, squares can also be linked at their corners
        let beside = self.links(cell).iter().map(move |&to| {
            let is_beside = self.squares_between(cell, to) <= 1.0;
            (to, if is_beside { STEP } else { ACROSS })
        });
        let steps = beside.chain(self.corners(cell).map(|to| (to, ACROSS)));
        steps.map(move |(to, length)| Step {
            to,
            length: length as u8,
            cost: length as u8 * (self.cell(cell).cost + self.cell(to).cost),
        })
    }

    /// The reached cell nearest to a point in a straight line, if one is closer than `range`.
    // CampaignStory.au3: CampaignStoryNearestReached
    pub fn nearest_reached(&self, search: &Search, to: Position, range: f32) -> Option<CellId> {
        let cells = search.reached().iter();
        let distances = cells.map(|&cell| (cell, self.center(cell).distance_to(to)));
        distances
            .filter(|(_, distance)| *distance < range)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(cell, _)| cell)
    }

    /// The cell to go to for a point that has no level: the nearest walkable one, or the one above or below it if nobody ever gets to
    /// that one, not even once all doors are open. `None` if there is no ground near the point.
    pub fn cell_to_go_to(&self, search: &Search, to: Position, radius: u32) -> Option<CellId> {
        let nearest = self.nearest_walkable(to, None, radius)?;
        if search.is_reached(nearest) {
            return Some(nearest);
        }
        let levels = self.cells_of(self.cell(nearest).square);
        let levels: Vec<CellId> = levels.filter(|&it| self.is_walkable(it)).collect();
        if levels.len() < 2 {
            return Some(nearest);
        }
        let can_be =
            |it: &CellId| search.is_reached(*it) || self.before_door(search, *it).is_some();
        Some(levels.into_iter().find(can_be).unwrap_or(nearest))
    }

    /// The reached cell in front of the closed door that is in the way to a cell which was not reached. `None` if something else is
    /// in the way too. It lies on the way that would be the shortest one if all doors were open, as far on as one can get.
    pub(crate) fn before_door(&self, search: &Search, to: CellId) -> Option<CellId> {
        if !self.is_walkable(to) || search.is_reached(to) {
            return None;
        }
        let ways = self.ways_with_open_doors(search.start);
        let before = |cell: &CellId| ways.before[cell.index()];
        std::iter::successors(Some(to), before).find(|&cell| search.is_reached(cell))
    }

    /// The ways from a cell to all others while every door is open. They do not go across corners, so they are only good to compare.
    pub(crate) fn ways_with_open_doors(&self, from: CellId) -> OpenWays {
        let mut ways = OpenWays {
            costs: vec![u32::MAX; self.cell_count()],
            before: vec![None; self.cell_count()],
        };
        if !self.is_walkable(from) {
            return ways;
        }
        ways.costs[from.index()] = 0;
        let mut next = BinaryHeap::from([Reverse((0, from))]);
        while let Some(Reverse((cost, cell))) = next.pop() {
            // A cheaper way was found in the meantime
            if cost > ways.costs[cell.index()] {
                continue;
            }
            for &link in self.links_with_open_doors(cell) {
                let cost = cost + u32::from(self.cell(cell).cost) + u32::from(self.cell(link).cost);
                if self.is_walkable(link) && cost < ways.costs[link.index()] {
                    ways.costs[link.index()] = cost;
                    ways.before[link.index()] = Some(cell);
                    next.push(Reverse((cost, link)));
                }
            }
        }
        ways
    }

    /// The way from the start of a search to a reached cell, without the start. Empty if it was not reached.
    ///
    /// Each leg stays on one plane, except those from one plane to another, and is not longer than [`MAX_LEG`] if there is a clear
    /// point to cut it: where a bridge lies over other ground, the game would go to the lower one.
    // Utils-Pathing.au3: PathingPathTo
    pub fn way_to(&self, search: &Search, to: CellId) -> Vec<Waypoint> {
        if !search.is_reached(to) {
            return Vec::new();
        }
        let chain = search.chain(to);
        let waypoint = |cell| Waypoint {
            position: self.point(cell),
            plane: self.plane(cell),
        };
        if chain.len() < 2 {
            return vec![waypoint(to)];
        }
        let mut on_chain = vec![false; self.cell_count()];
        for cell in &chain {
            if let Some(is_on_chain) = on_chain.get_mut(cell.index()) {
                *is_on_chain = true;
            }
        }

        let mut corners = VecDeque::new();
        self.straighten(&chain, &on_chain, |_, to| corners.push_back(waypoint(to)));
        self.legs(waypoint(chain[0]), corners)
    }

    /// Makes straight lines out of a row of linked cells, and tells the ends of each. `on_chain` says for all cells of the map which
    /// are in that row.
    pub(super) fn straighten(
        &self,
        chain: &[CellId],
        on_chain: &[bool],
        mut line: impl FnMut(CellId, CellId),
    ) {
        let ground = self.open();
        // Each time to the furthest cell of the chain to which the ground is open
        let mut from = 0;
        while from + 1 < chain.len() {
            let mut ahead = (from + 2..chain.len()).rev();
            let is_open = |to: &usize| {
                let (from, to) = (chain[from], chain[*to]);
                let avoided = self.avoided_between(from, to);
                self.plane(from) == self.plane(to)
                    && ground.walk_line(from, to, on_chain, avoided, |_| {})
            };
            let furthest = ahead.find(is_open).unwrap_or(from + 1);
            line(chain[from], chain[furthest]);
            from = furthest;
        }
    }

    /// The legs of a way around these corners.
    ///
    /// Corners with ground of another plane at the same point or close to it are left out, because the game would go to the lower one.
    /// They stay where no way past them keeps to the plane, and at the end of the way.
    fn legs(&self, start: Waypoint, mut corners: VecDeque<Waypoint>) -> Vec<Waypoint> {
        let mut way = Vec::new();
        let mut last = start;
        let mut left_out = None;
        // Where no way over a bridge was found from, which is not looked for again at its next corner
        let mut no_way_over = None;
        while let Some(corner) = corners.pop_front() {
            if let Some(&next) = corners.front()
                && self.is_misleading(last, corner, next)
            {
                let plane = corner.plane;
                let mut past = self.past(last, corner, next, |at| self.has_room(at, plane));
                if past.is_none() && no_way_over != Some(plane) {
                    let is_good =
                        |it: &Waypoint| it.plane != plane || self.has_room(it.position, plane);
                    let good = corners.iter().position(is_good);
                    let points = good.and_then(|good| self.points_over(last, corners[good], plane));
                    if let Some((good, points)) = good.zip(points) {
                        corners.drain(..good);
                        last = points.last().copied().unwrap_or(last);
                        way.extend(points);
                        left_out = Some(plane);
                        continue;
                    }
                    no_way_over = Some(plane);
                }
                if past.is_none() {
                    past = self.past(last, corner, next, |at| !self.is_doubtful(at, plane));
                }
                if let Some((before, after)) = past {
                    if before != last {
                        self.cut(last, before, plane, &mut way);
                        last = before;
                    }
                    if after != next {
                        corners.push_front(after);
                    }
                    left_out = Some(plane);
                    continue;
                }
            }
            let plane = left_out.take().unwrap_or(corner.plane);
            self.cut(last, corner, plane, &mut way);
            last = corner;
        }
        way
    }

    /// Whether the game could go to the ground below a bridge instead of this corner, from where the way goes on over the bridge. Close to
    /// other ground is enough for that, but at both ends of a bridge it is the ground that leads on.
    fn is_misleading(&self, last: Waypoint, corner: Waypoint, next: Waypoint) -> bool {
        let is_in_the_middle = last.plane == corner.plane && next.plane == corner.plane;
        self.is_doubtful(corner.position, corner.plane)
            || (is_in_the_middle && !self.has_room(corner.position, corner.plane))
    }

    /// A straight line past a misleading corner: from the point before it to the one after it, or between the good points on the way that are
    /// nearest to it.
    fn past(
        &self,
        last: Waypoint,
        corner: Waypoint,
        next: Waypoint,
        is_good: impl Fn(Position) -> bool,
    ) -> Option<(Waypoint, Waypoint)> {
        let good_towards = |end: Waypoint| {
            let mut points = points_between(corner.position, end.position);
            let good = points.find(|&at| is_good(at));
            good.map(|position| Waypoint { position, ..corner })
        };
        let ends = |end| [Some(end), good_towards(end)].into_iter().flatten();
        let afters: Vec<_> = ends(next).collect();
        let mut lines = ends(last).flat_map(|one| afters.iter().map(move |&it| (one, it)));
        lines.find(|(before, after)| self.is_straight(*before, *after, corner.plane))
    }

    /// A straight line over a plane, cut into legs that are not longer than [`MAX_LEG`]. They are equally long, unless another ground
    /// lies below one of the cuts or close to it.
    fn cut(&self, from: Waypoint, to: Waypoint, over: u32, way: &mut Vec<Waypoint>) {
        let is_on = |at: Position| {
            self.pieces
                .has_plane(f64::from(at.x), f64::from(at.y), over)
        };
        let is_clear = |at: Position| !is_on(at) || !self.is_doubtful(at, over);
        let has_room = |at: Position| !is_on(at) || self.has_room(at, over);
        let (start, end) = (from.position, to.position);
        let count = (start.distance_to(end) / MAX_LEG).ceil().max(1.0) as u16;
        let part = |leg| f32::from(leg) / f32::from(count);
        let mut cuts: Vec<Position> = (1..count)
            .map(|leg| between(start, end, part(leg)))
            .collect();
        if !cuts.iter().all(|&at| has_room(at)) {
            cuts.clear();
            let clear: Vec<_> = points_between(start, end)
                .filter(|&at| is_clear(at))
                .collect();
            let mut ahead = &clear[..];
            let mut last = start;
            while last.distance_to(end) > MAX_LEG && !ahead.is_empty() {
                // The furthest one that is near enough, or the next one if none is
                let is_near = |at: &&Position| last.distance_to(**at) <= MAX_LEG;
                let near = ahead.iter().take_while(is_near).count();
                let roomy = ahead[..near].iter().rposition(|&at| has_room(at));
                let next = roomy.unwrap_or(near.saturating_sub(1));
                last = ahead[next];
                cuts.push(last);
                ahead = &ahead[next + 1..];
            }
        }
        way.extend(cuts.into_iter().map(|position| Waypoint {
            position,
            plane: if is_on(position) { over } else { to.plane },
        }));
        way.push(to);
    }

    /// Whether a straight line goes over a plane without leaving it. If it begins or ends on another one, it crosses that ground
    /// before or after.
    fn is_straight(&self, from: Waypoint, to: Waypoint, plane: u32) -> bool {
        let look = |x, y| {
            let has_other = move || self.pieces.has_other_plane(x, y, plane);
            (self.pieces.has_plane(x, y, plane), has_other)
        };
        straight(from, to, plane, look)
    }

    /// Whether the game gets the player from here to a waypoint. It finds ways around walls to the lowest ground, but to a bridge it only
    /// goes straight ahead. In The Eternal Grove the player stood at the corner of the bridge near 5500, -2270 and was sent to its other
    /// end. It ran against the wall beside it, six times in 15 s.
    pub(crate) fn is_open(&self, from: Position, plane: u32, to: Waypoint) -> bool {
        // Below the bridge, and not on it
        let is_below = plane != to.plane && self.is_on(from, to.plane);
        let from = Waypoint {
            position: from,
            plane,
        };
        to.plane == 0 || (!is_below && self.is_straight(from, to, to.plane))
    }

    fn is_on(&self, at: Position, plane: u32) -> bool {
        self.pieces
            .has_plane(f64::from(at.x), f64::from(at.y), plane)
    }

    /// Whether the game would go to another plane, if it is told to walk to this point.
    pub(crate) fn is_doubtful(&self, at: Position, plane: u32) -> bool {
        plane != 0
            && self
                .pieces
                .has_other_plane(f64::from(at.x), f64::from(at.y), plane)
    }

    /// Whether nobody could take this point for one of another plane, because those are [`ROOM`] away.
    pub(super) fn has_room(&self, at: Position, plane: u32) -> bool {
        plane == 0
            || !self
                .pieces
                .is_near_other_plane(f64::from(at.x), f64::from(at.y), plane, ROOM)
    }

    /// Whether the straight line between two cells stays on linked walkable cells of one plane. Cells at a wall only count if
    /// they are on the chain, or next to either end. It only goes near known foes where the chain does, or from one place near them to
    /// another. Tells each cell on the line but the first one, as far as it is open.
    // Utils-Pathing.au3: PathingIsLineWalkable
    pub(super) fn walk_line(
        &self,
        from: CellId,
        to: CellId,
        on_chain: &[bool],
        pass: impl FnMut(CellId),
    ) -> bool {
        let avoided = self.avoided_between(from, to);
        self.plane(from) == self.plane(to)
            && (self.open()).walk_line(from, to, on_chain, avoided, pass)
    }

    /// The marks of [`Beside`] that a straight line between two cells keeps away from.
    fn avoided_between(&self, from: CellId, to: CellId) -> u32 {
        match self.cell(from).near_foes && self.cell(to).near_foes {
            true => Beside::EDGE,
            false => Beside::EDGE | Beside::NEAR_FOES,
        }
    }

    /// The walkable cell of a square that is linked to another cell and on its plane.
    // Utils-Pathing.au3: PathingLinkedCellOn
    fn linked_at(&self, from: CellId, column: i64, row: i64) -> Option<CellId> {
        let square = self.square_at(column, row)?;
        let mut links = self.links(from).iter().copied();
        links.find(|&cell| {
            let place = self.cell(cell);
            place.square == square && place.plane == self.plane(from) && self.is_walkable(cell)
        })
    }
}

/// Whether a straight line goes over a plane without leaving it. If it begins or ends on another one, it crosses that ground before or
/// after. `look` tells of a point whether the plane is there, and whether another one is.
pub(super) fn straight<Other: FnOnce() -> bool>(
    from: Waypoint,
    to: Waypoint,
    plane: u32,
    look: impl Fn(f64, f64) -> (bool, Other),
) -> bool {
    let (start, end) = (from.position, to.position);
    let steps = (start.distance_to(end) / LINE_STEP).ceil().max(1.0);
    // Before the plane, on it, and after it
    let (mut was_on, mut is_left) = (false, false);
    for step in 0..=steps as u32 {
        let at = between(start, end, step as f32 / steps);
        let (is_on, has_other) = look(f64::from(at.x), f64::from(at.y));
        let is_good = match is_on {
            true => !is_left,
            false if was_on => to.plane != plane && has_other(),
            false => from.plane != plane && has_other(),
        };
        if !is_good {
            return false;
        }
        is_left |= was_on && !is_on;
        was_on |= is_on;
    }
    was_on
}

/// Points on a straight line, without its ends.
fn points_between(from: Position, to: Position) -> impl Iterator<Item = Position> {
    let steps = (from.distance_to(to) / LINE_STEP).ceil().max(1.0);
    (1..steps as u32).map(move |step| between(from, to, step as f32 / steps))
}

/// The point after this part of a straight line.
fn between(from: Position, to: Position, part: f32) -> Position {
    Position::new(
        from.x + (to.x - from.x) * part,
        from.y + (to.y - from.y) * part,
    )
}
