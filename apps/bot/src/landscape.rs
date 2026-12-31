//! The ground of a map, seen from above. No GPUI in here: `map_view` puts it on the screen.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use gw_core::{MapId, Position, Walkable};
use gw_record::{Ground, world};

/// Around the ground, in units of the game.
const MARGIN: f32 = 800.;
/// Somebody can stand this far beside a piece: its corners are rounded.
const BESIDE: f32 = 60.;
/// So far apart two sides can lie and still be the same one, for the same reason.
const SAME_SIDE: f32 = 8.;
/// The squares by which it is counted how much was seen.
const SQUARE: f32 = 400.;

#[derive(Clone, PartialEq)]
pub struct Landscape {
    pub map: MapId,
    /// The upper left corner and the size, in units of the game.
    west: f32,
    north: f32,
    width: f32,
    height: f32,
    /// What to draw, one above the other.
    pub layers: Vec<Layer>,
    /// The middles of the squares with ground that can be reached.
    squares: Vec<Position>,
}

/// All ground of one kind.
#[derive(Clone, PartialEq)]
pub struct Layer {
    pub kind: Kind,
    /// Their corners, all in the same direction.
    pub pieces: Vec<[Position; 4]>,
    /// The lines where it ends.
    pub edges: Vec<Vec<Position>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Nobody gets there on this map.
    Beyond,
    Ground,
    /// Bridges, stairs and whatever else lies above the ground.
    Upper,
}

impl std::fmt::Debug for Landscape {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Landscape of {:?}", self.map)
    }
}

impl Landscape {
    /// From the files in `world`. `None` if they do not have the map, or if none of these places is on its ground. A mission has the
    /// number of its outpost, and `is_outpost` says which of the two it is.
    pub fn known(home: &Path, map: MapId, is_outpost: bool, places: &[Position]) -> Option<Self> {
        let ground = world::ground(home, map.0, !is_outpost).ok()??;
        Self::draw(map, &ground, places)
    }

    /// From what the game has loaded.
    pub fn loaded(map: MapId, ground: &Walkable, places: &[Position]) -> Option<Self> {
        let edge = |it: gw_core::Edge| [it.y, it.left, it.right].map(|it| it.round() as i32);
        let pieces = ground.trapezoids.iter();
        let ground = Ground {
            pieces: pieces
                .map(|it| (it.plane, edge(it.top), edge(it.bottom)))
                .collect(),
            links: ground.links.clone(),
            ..Ground::default()
        };
        Self::draw(map, &ground, places)
    }

    fn draw(map: MapId, ground: &Ground, places: &[Position]) -> Option<Self> {
        let pieces: Vec<Piece> = ground.pieces.iter().map(Piece::new).collect();
        let reached = reached(&pieces, &ground.links, places)?;
        let mut sides = [f32::MAX, f32::MIN, f32::MAX, f32::MIN];
        for piece in reached.iter().map(|&place| &pieces[place]) {
            let [west, east, south, north] = sides;
            sides = [
                west.min(piece.top[1]).min(piece.bottom[1]),
                east.max(piece.top[2]).max(piece.bottom[2]),
                south.min(piece.bottom[0]),
                north.max(piece.top[0]),
            ];
        }
        let (west, north) = (sides[0] - MARGIN, sides[3] + MARGIN);
        let mut lines = edges(&pieces, &reached, &ground.links);
        let kinds = [Kind::Beyond, Kind::Ground, Kind::Upper];
        let layers = kinds.map(|kind| {
            let is_kind = |(place, piece): &(usize, &Piece)| match reached.contains(place) {
                false => kind == Kind::Beyond,
                true => kind == piece.kind(),
            };
            let of_kind = pieces.iter().enumerate().filter(is_kind);
            Layer {
                kind,
                pieces: of_kind.map(|(_, piece)| piece.corners()).collect(),
                edges: chained(lines.remove(&kind).unwrap_or_default()),
            }
        });
        Some(Self {
            map,
            west,
            north,
            width: sides[1] + MARGIN - west,
            height: north - (sides[2] - MARGIN),
            layers: layers.into(),
            squares: squares(reached.iter().map(|&place| &pieces[place]), west, north),
        })
    }

    /// Nothing but room for these places, if nobody knows the ground.
    pub fn empty(map: MapId, places: &[Position]) -> Self {
        let start = [f32::MAX, f32::MIN, f32::MAX, f32::MIN];
        let sides = places
            .iter()
            .fold(start, |[west, east, south, north], place| {
                [
                    west.min(place.x),
                    east.max(place.x),
                    south.min(place.y),
                    north.max(place.y),
                ]
            });
        let [west, east, south, north] = if places.is_empty() { [0.; 4] } else { sides };
        // So that somebody who only stands there is not shown from very close
        let room = |low: f32, high: f32| ((8_000. - (high - low)) / 2.).max(MARGIN);
        let (aside, above) = (room(west, east), room(south, north));
        Self {
            map,
            west: west - aside,
            north: north + above,
            width: east - west + 2. * aside,
            height: north - south + 2. * above,
            layers: Vec::new(),
            squares: Vec::new(),
        }
    }

    /// The place on the map, from 0 to 1 in both directions. Beside the map it is less or more.
    pub fn place(&self, at: Position) -> (f32, f32) {
        (
            (at.x - self.west) / self.width,
            (self.north - at.y) / self.height,
        )
    }

    /// In units of the game.
    pub fn size(&self) -> (f32, f32) {
        (self.width, self.height)
    }

    /// The middles of the squares of ground, to count how many of them somebody has seen.
    pub fn squares(&self) -> &[Position] {
        &self.squares
    }
}

/// A piece of ground: y, left and right of its upper and of its lower side.
struct Piece {
    plane: u32,
    top: [f32; 3],
    bottom: [f32; 3],
}

impl Piece {
    fn new((plane, top, bottom): &(u32, [i32; 3], [i32; 3])) -> Self {
        Self {
            plane: *plane,
            top: top.map(|it| it as f32),
            bottom: bottom.map(|it| it as f32),
        }
    }

    fn kind(&self) -> Kind {
        match self.plane {
            0 => Kind::Ground,
            _ => Kind::Upper,
        }
    }

    fn corners(&self) -> [Position; 4] {
        let ([top, top_left, top_right], [bottom, left, right]) = (self.top, self.bottom);
        [
            Position::new(top_left, top),
            Position::new(top_right, top),
            Position::new(right, bottom),
            Position::new(left, bottom),
        ]
    }

    /// From where to where it goes at this height of the map.
    fn across(&self, y: f32) -> (f32, f32) {
        let ([top, top_left, top_right], [bottom, left, right]) = (self.top, self.bottom);
        let up = if top > bottom {
            (y - bottom) / (top - bottom)
        } else {
            0.
        };
        (
            left + (top_left - left) * up,
            right + (top_right - right) * up,
        )
    }

    fn holds(&self, at: Position) -> bool {
        let (left, right) = self.across(at.y.clamp(self.bottom[0], self.top[0]));
        (self.bottom[0] - BESIDE..=self.top[0] + BESIDE).contains(&at.y)
            && (left - BESIDE..=right + BESIDE).contains(&at.x)
    }
}

/// The pieces that one can walk to from one of these places. `None` if none of them is on the ground.
fn reached(
    pieces: &[Piece],
    links: &[(usize, usize)],
    from: &[Position],
) -> Option<HashSet<usize>> {
    let mut beside: HashMap<usize, Vec<usize>> = HashMap::new();
    for &(one, other) in links {
        beside.entry(one).or_default().push(other);
        beside.entry(other).or_default().push(one);
    }
    let stands = |piece: &Piece| from.iter().any(|&at| piece.holds(at));
    let first = pieces.iter().enumerate().filter(|(_, it)| stands(it));
    let mut left: Vec<usize> = first.map(|(place, _)| place).collect();
    let mut reached: HashSet<usize> = left.iter().copied().collect();
    while let Some(place) = left.pop() {
        for &next in beside.get(&place).into_iter().flatten() {
            if next < pieces.len() && reached.insert(next) {
                left.push(next);
            }
        }
    }
    (!reached.is_empty()).then_some(reached)
}

/// The middles of all squares with ground in their middle.
fn squares<'a>(pieces: impl Iterator<Item = &'a Piece>, west: f32, north: f32) -> Vec<Position> {
    let first = |from: f32| (from / SQUARE - 0.5).ceil().max(0.) as u32;
    let mut found = HashSet::new();
    for piece in pieces {
        for row in first(north - piece.top[0]).. {
            let y = north - (row as f32 + 0.5) * SQUARE;
            if y < piece.bottom[0] {
                break;
            }
            let (left, right) = piece.across(y);
            let middles = (first(left - west)..).map(|it| (it, west + (it as f32 + 0.5) * SQUARE));
            let inside = middles.take_while(|(_, x)| *x <= right);
            found.extend(inside.map(|(column, _)| (row, column)));
        }
    }
    let mut found: Vec<(u32, u32)> = found.into_iter().collect();
    found.sort_unstable();
    let middle = |(row, column)| {
        let from = |it: u32| (it as f32 + 0.5) * SQUARE;
        Position::new(west + from(column), north - from(row))
    };
    found.into_iter().map(middle).collect()
}

type Line = [Position; 2];

/// All sides of the ground that can be reached, without the parts through which one can walk to another piece.
fn edges(
    pieces: &[Piece],
    reached: &HashSet<usize>,
    links: &[(usize, usize)],
) -> HashMap<Kind, Vec<Line>> {
    let sides = |place: usize| {
        let [a, b, c, d] = pieces[place].corners();
        [[a, b], [b, c], [c, d], [d, a]]
    };
    // For each side the parts that are open, from 0 to 1 along it
    let mut open: HashMap<(usize, usize), Vec<(f32, f32)>> = HashMap::new();
    for &(one, other) in links {
        if !reached.contains(&one) || !reached.contains(&other) {
            continue;
        }
        for (i, a) in sides(one).into_iter().enumerate() {
            for (j, b) in sides(other).into_iter().enumerate() {
                open.entry((one, i)).or_default().extend(shared(a, b));
                open.entry((other, j)).or_default().extend(shared(b, a));
            }
        }
    }
    let mut found: HashMap<Kind, Vec<Line>> = HashMap::new();
    let mut all: Vec<usize> = reached.iter().copied().collect();
    all.sort_unstable();
    for place in all {
        let lines = found.entry(pieces[place].kind()).or_default();
        for (i, [from, to]) in sides(place).into_iter().enumerate() {
            let mut gaps = open.remove(&(place, i)).unwrap_or_default();
            gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
            let length = from.distance_to(to);
            let at = |part: f32| {
                Position::new(
                    from.x + (to.x - from.x) * part,
                    from.y + (to.y - from.y) * part,
                )
            };
            let mut done = 0.;
            for (start, end) in gaps.into_iter().chain([(1., 1.)]) {
                if (start - done) * length >= 1. {
                    lines.push([at(done), at(start)]);
                }
                done = end.max(done);
            }
        }
    }
    found
}

/// The part of `a` that `b` lies on, from 0 to 1 along `a`.
fn shared([from, to]: Line, b: Line) -> Option<(f32, f32)> {
    let (east, north) = (to.x - from.x, to.y - from.y);
    let length = east.hypot(north);
    if length == 0. {
        return None;
    }
    let away = |at: Position| ((at.x - from.x) * north - (at.y - from.y) * east).abs() / length;
    if b.into_iter().any(|at| away(at) > SAME_SIDE) {
        return None;
    }
    let along =
        |at: Position| ((at.x - from.x) * east + (at.y - from.y) * north) / (length * length);
    let [one, other] = b.map(along);
    let (start, end) = (one.min(other).max(0.), one.max(other).min(1.));
    (end > start).then_some((start, end))
}

/// Puts lines together that begin where another one ends.
fn chained(lines: Vec<Line>) -> Vec<Vec<Position>> {
    let key = |at: Position| (at.x.round() as i32, at.y.round() as i32);
    let mut ends: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (place, line) in lines.iter().enumerate() {
        for end in line {
            ends.entry(key(*end)).or_default().push(place);
        }
    }
    let mut is_used = vec![false; lines.len()];
    let mut chains = Vec::new();
    for first in 0..lines.len() {
        if std::mem::replace(&mut is_used[first], true) {
            continue;
        }
        let mut chain = lines[first].to_vec();
        // From its end, and then from its beginning
        for _ in 0..2 {
            while let Some(&last) = chain.last() {
                let here = ends.get(&key(last)).into_iter().flatten();
                let Some(&next) = here.into_iter().find(|&&place| !is_used[place]) else {
                    break;
                };
                is_used[next] = true;
                let [a, b] = lines[next];
                chain.push(if key(a) == key(last) { b } else { a });
            }
            chain.reverse();
        }
        chains.push(chain);
    }
    chains
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two squares of ground with a side of 2,000 beside each other, a bridge to the north of the first one, and a square far away
    /// that no link leads to.
    fn ground() -> Ground {
        let square = |left: i32| (0, [1_000, left, left + 2_000], [-1_000, left, left + 2_000]);
        let bridge = (3, [3_000, 500, 1_000], [1_000, 500, 1_000]);
        Ground {
            pieces: vec![square(0), square(2_000), bridge, square(6_000)],
            links: vec![(0, 1), (0, 2)],
            ..Ground::default()
        }
    }

    fn draw(places: &[Position]) -> Option<Landscape> {
        Landscape::draw(MapId(1), &ground(), places)
    }

    fn length(lines: &[Vec<Position>]) -> f32 {
        let steps = lines.iter().flat_map(|line| line.windows(2));
        steps.map(|step| step[0].distance_to(step[1])).sum()
    }

    #[test]
    fn shows_the_ground_that_can_be_reached_and_where_it_ends() {
        let picture = draw(&[Position::new(500., 0.)]).unwrap();
        // The ground from 0 to 4,000 and from 3,000 to -1,000, and what is around it
        let around = 2. * MARGIN;
        assert_eq!(picture.size(), (4_000. + around, 4_000. + around));
        let count = picture.layers.iter().map(|it| (it.kind, it.pieces.len()));
        let expected = [(Kind::Beyond, 1), (Kind::Ground, 2), (Kind::Upper, 1)];
        assert_eq!(count.collect::<Vec<_>>(), expected);

        let [beyond, ground, bridge] = &picture.layers[..] else {
            panic!("{:?}", picture.layers.len());
        };
        assert!(beyond.edges.is_empty());
        // 4,000 by 2,000 without a line in the middle, and open for 500 to the bridge
        assert_eq!(length(&ground.edges), 11_500.);
        assert_eq!(ground.edges.len(), 1);
        // Both of its long sides, and the end that leads nowhere
        assert_eq!(length(&bridge.edges), 4_500.);
    }

    #[test]
    fn each_square_of_the_ground_counts_once() {
        let picture = draw(&[Position::new(500., 0.)]).unwrap();
        // 10 by 5 on the ground, and 1 by 5 on the bridge
        assert!((50..=60).contains(&picture.squares().len()));
        let is_on_it =
            |at: &Position| (0. ..=4_000.).contains(&at.x) && (-1_000. ..=3_000.).contains(&at.y);
        assert!(picture.squares().iter().all(is_on_it));
    }

    #[test]
    fn a_place_beside_the_ground_belongs_to_another_map() {
        assert_eq!(draw(&[Position::new(500., 5_000.)]), None);
        assert_eq!(draw(&[]), None);
    }

    #[test]
    fn north_is_up() {
        let picture = draw(&[Position::new(500., 0.)]).unwrap();
        let (left, up) = picture.place(Position::new(0., 1_000.));
        let (right, down) = picture.place(Position::new(4_000., -1_000.));
        assert!(left < right && up < down);
    }
}
