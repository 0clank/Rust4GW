//! A picture of the ground of a map, seen from above. No GPUI in here: `map_view` puts it on the screen.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use gw_core::{MapId, Position, Walkable};
use gw_record::{Ground, landscape::Heights, world};

/// The longer side of a picture has at most so many pixels.
const LONGEST: f32 = 1_400.;
/// A pixel is at least this wide, in units of the game.
const FINEST: f32 = 12.;
/// Around the ground, in units of the game.
const MARGIN: f32 = 1_500.;
/// Somebody can stand this far beside a piece: its corners are rounded.
const BESIDE: f32 = 60.;
/// The squares by which it is counted how much was seen.
const SQUARE: f32 = 400.;

/// Height and colour. Those between two of them are mixed.
const COLORS: [(f32, [f32; 3]); 7] = [
    (-3_000., [22., 49., 58.]),
    (-200., [31., 68., 74.]),
    (0., [51., 80., 63.]),
    (1_500., [77., 91., 60.]),
    (3_500., [108., 98., 66.]),
    (6_000., [138., 122., 92.]),
    (10_000., [194., 182., 156.]),
];
/// Slopes are lit as if they were this much steeper, so that gentle ones can be seen too.
const STEEPER: f32 = 1.8;
/// How light what one cannot walk on is, beside what one can.
const OUTSIDE: f32 = 0.42;
const EDGE: [f32; 3] = [196., 190., 208.];

/// One pixel: blue, green, red and how opaque, as GPUI wants it.
type Pixel = [u8; 4];

#[derive(Clone, PartialEq)]
pub struct Landscape {
    pub map: MapId,
    /// Of the picture.
    pub columns: usize,
    pub rows: usize,
    /// In rows from north to south.
    pub pixels: Vec<Pixel>,
    /// The upper left corner, in units of the game.
    west: f32,
    north: f32,
    /// The side of a pixel in units of the game.
    scale: f32,
    /// The middles of the squares with ground that can be reached.
    squares: Vec<Position>,
}

impl std::fmt::Debug for Landscape {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Landscape of {:?}", self.map)
    }
}

/// What the ground is at a pixel.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Spot {
    None,
    /// Nobody gets there on this map.
    Beyond,
    Ground,
}

impl Landscape {
    /// From the files in `world`. `None` if they do not have the map, or if none of these places is on its ground: a mission can
    /// have the number of its outpost, but another ground.
    pub fn known(home: &Path, map: MapId, places: &[Position]) -> Option<Self> {
        let ground = world::ground(home, map.0).ok()??;
        let heights = world::heights(home, map.0).ok().flatten();
        Self::draw(map, &ground, heights.as_ref(), places)
    }

    /// From what the game has loaded, which has no heights.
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
        Self::draw(map, &ground, None, places)
    }

    fn draw(
        map: MapId,
        ground: &Ground,
        heights: Option<&Heights>,
        places: &[Position],
    ) -> Option<Self> {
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
        let [west, east, south, north] = [
            sides[0] - MARGIN,
            sides[1] + MARGIN,
            sides[2] - MARGIN,
            sides[3] + MARGIN,
        ];
        let scale = ((east - west).max(north - south) / LONGEST).max(FINEST);
        let columns = ((east - west) / scale).ceil() as usize;
        let rows = ((north - south) / scale).ceil() as usize;
        let mut picture = Self {
            map,
            columns,
            rows,
            pixels: Vec::new(),
            west,
            north,
            scale,
            squares: Vec::new(),
        };
        let mut spots = vec![Spot::None; columns * rows];
        for (place, piece) in pieces.iter().enumerate() {
            let spot = match reached.contains(&place) {
                true => Spot::Ground,
                false => Spot::Beyond,
            };
            picture.lay(piece, spot, &mut spots);
        }
        picture.squares = picture.squares_of(&spots);
        picture.pixels = picture.paint(&spots, heights);
        Some(picture)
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
        let scale = 100.;
        let count = |low: f32, high: f32| ((high - low) / scale).ceil() as usize;
        let (columns, rows) = (
            count(west - aside, east + aside),
            count(south - above, north + above),
        );
        Self {
            map,
            columns,
            rows,
            pixels: vec![[0; 4]; columns * rows],
            west: west - aside,
            north: north + above,
            scale,
            squares: Vec::new(),
        }
    }

    /// The place in the picture, from 0 to 1 in both directions. Beside the picture it is less or more.
    pub fn place(&self, at: Position) -> (f32, f32) {
        let (width, height) = self.size();
        ((at.x - self.west) / width, (self.north - at.y) / height)
    }

    /// In units of the game.
    pub fn size(&self) -> (f32, f32) {
        (
            self.columns as f32 * self.scale,
            self.rows as f32 * self.scale,
        )
    }

    /// The middles of the squares of ground, to count how many of them somebody has seen.
    pub fn squares(&self) -> &[Position] {
        &self.squares
    }

    fn lay(&self, piece: &Piece, spot: Spot, spots: &mut [Spot]) {
        let row = |y: f32| (self.north - y) / self.scale;
        let last = (row(piece.bottom[0]).ceil().max(0.) as usize).min(self.rows);
        for down in (row(piece.top[0]).floor().max(0.) as usize)..last {
            // Through the middle of the row, or the edge of the piece if it ends before that
            let y = self.north - (down as f32 + 0.5) * self.scale;
            let (left, right) = piece.across(y.clamp(piece.bottom[0], piece.top[0]));
            let column = |x: f32| ((x - self.west) / self.scale).max(0.);
            let to = (column(right).ceil() as usize).min(self.columns);
            let from = (column(left).floor() as usize).min(to);
            for old in &mut spots[down * self.columns + from..down * self.columns + to] {
                if *old != Spot::Ground {
                    *old = spot;
                }
            }
        }
    }

    fn squares_of(&self, spots: &[Spot]) -> Vec<Position> {
        let step = (SQUARE / self.scale).round().max(1.) as usize;
        let middles = |count: usize| (step / 2..count).step_by(step);
        let all = middles(self.rows).flat_map(|row| middles(self.columns).map(move |it| (it, row)));
        all.filter(|(column, row)| spots[row * self.columns + column] == Spot::Ground)
            .map(|(column, row)| {
                Position::new(
                    self.west + (column as f32 + 0.5) * self.scale,
                    self.north - (row as f32 + 0.5) * self.scale,
                )
            })
            .collect()
    }

    fn paint(&self, spots: &[Spot], heights: Option<&Heights>) -> Vec<Pixel> {
        let heights = heights.filter(|it| it.columns > 1 && it.points.len() >= 2 * it.columns);
        let is_edge = |column: usize, row: usize| {
            let there = |column: usize, row: usize| {
                column >= self.columns
                    || row >= self.rows
                    || spots[row * self.columns + column] != Spot::Ground
            };
            there(column.wrapping_sub(1), row)
                || there(column + 1, row)
                || there(column, row.wrapping_sub(1))
                || there(column, row + 1)
        };
        let all = (0..self.rows).flat_map(|row| (0..self.columns).map(move |it| (it, row)));
        let paint = |(column, row): (usize, usize)| {
            let x = self.west + (column as f32 + 0.5) * self.scale;
            let y = self.north - (row as f32 + 0.5) * self.scale;
            let spot = spots[row * self.columns + column];
            if spot == Spot::None && heights.is_some_and(|it| !reaches(it, x, y)) {
                return [0; 4];
            }
            let color = match heights {
                Some(heights) => lit(heights, x, y),
                // As the terrain at the sea
                None => COLORS[3].1,
            };
            let color = match spot {
                Spot::Ground if is_edge(column, row) => {
                    std::array::from_fn(|i| color[i] * 0.45 + EDGE[i] * 0.55)
                }
                Spot::Ground => color.map(|part| part * 1.12),
                Spot::Beyond => color.map(|part| part * (OUTSIDE + 0.12)),
                Spot::None => color.map(|part| part * OUTSIDE),
            };
            let [red, green, blue] = color.map(|part| part.clamp(0., 255.) as u8);
            [blue, green, red, 255]
        };
        all.map(paint).collect()
    }
}

/// A piece of ground: y, left and right of its upper and of its lower side.
struct Piece {
    top: [f32; 3],
    bottom: [f32; 3],
}

impl Piece {
    fn new((_, top, bottom): &(u32, [i32; 3], [i32; 3])) -> Self {
        Self {
            top: top.map(|it| it as f32),
            bottom: bottom.map(|it| it as f32),
        }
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

/// The terrain ends somewhere behind the last ground.
fn reaches(heights: &Heights, x: f32, y: f32) -> bool {
    let rows = heights.points.len() / heights.columns;
    let (right, down) = (x - heights.west, heights.north - y);
    let last = |count: usize| (count - 1) as f32 * heights.apart;
    (0. ..=last(heights.columns)).contains(&right) && (0. ..=last(rows)).contains(&down)
}

/// The colour of the terrain at a place, with light from the north west, as on most maps.
fn lit(heights: &Heights, x: f32, y: f32) -> [f32; 3] {
    let rows = heights.points.len() / heights.columns;
    let right = ((x - heights.west) / heights.apart).clamp(0., (heights.columns - 1) as f32);
    let down = ((heights.north - y) / heights.apart).clamp(0., (rows - 1) as f32);
    let column = (right as usize).min(heights.columns - 2);
    let row = (down as usize).min(rows - 2);
    let (right, down) = (right - column as f32, down - row as f32);
    let at = |i: usize, j: usize| heights.points[(row + i) * heights.columns + column + j];
    let [a, b, c, d] = [at(0, 0), at(0, 1), at(1, 0), at(1, 1)];
    let mix = |a: f32, b: f32, part: f32| a + (b - a) * part;
    let height = mix(mix(a, b, right), mix(c, d, right), down);
    let steep = STEEPER / heights.apart;
    let east = mix(b - a, d - c, down) * steep;
    let south = mix(c - a, d - b, right) * steep;
    let light = (1. + 0.7 * east + 0.7 * south) / (1. + east * east + south * south).sqrt();
    let light = (0.3 + 0.7 * light).clamp(0.4, 1.4);
    let above = COLORS.iter().position(|(from, _)| height < *from);
    let color = match above {
        Some(0) => COLORS[0].1,
        None => COLORS[COLORS.len() - 1].1,
        Some(next) => {
            let ((from, low), (to, high)) = (COLORS[next - 1], COLORS[next]);
            std::array::from_fn(|i| mix(low[i], high[i], (height - from) / (to - from)))
        }
    };
    color.map(|part| part * light)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two squares of ground with a side of 2,000 beside each other, and one far away that no link leads to.
    fn ground() -> Ground {
        let square = |left: i32| (0, [1_000, left, left + 2_000], [-1_000, left, left + 2_000]);
        Ground {
            pieces: vec![square(0), square(2_000), square(6_000)],
            links: vec![(0, 1)],
            ..Ground::default()
        }
    }

    fn draw(places: &[Position]) -> Option<Landscape> {
        Landscape::draw(MapId(1), &ground(), None, places)
    }

    fn color(picture: &Landscape, x: f32, y: f32) -> Pixel {
        let (across, down) = picture.place(Position::new(x, y));
        let column = (across * picture.columns as f32) as usize;
        let row = (down * picture.rows as f32) as usize;
        picture.pixels[row * picture.columns + column]
    }

    #[test]
    fn shows_the_ground_that_can_be_reached_and_what_is_around_it() {
        let picture = draw(&[Position::new(500., 0.)]).unwrap();
        // From -1,500 to 5,500 and from 2,500 to -2,500
        let (width, height) = picture.size();
        assert!((width - 7_000.).abs() < 24., "{width}");
        assert!((height - 5_000.).abs() < 24., "{height}");
        let ground = color(&picture, 500., 0.);
        assert_eq!(color(&picture, 3_500., -500.), ground);
        let beside = color(&picture, 2_000., 2_000.);
        assert!(ground[1] > beside[1] + 20, "{ground:?} {beside:?}");
        // 10 squares of 400 by 5
        assert!((45..=55).contains(&picture.squares().len()));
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

    #[test]
    fn slopes_to_the_north_west_are_lighter() {
        // A ridge from south west to north east
        let points = (0..5).flat_map(|row| (0..5).map(move |column| (row, column)));
        let height = |(row, column): (i32, i32)| 1_000. - 250. * (row + column - 4).abs() as f32;
        let heights = Heights {
            west: 0.,
            north: 0.,
            apart: 192.,
            columns: 5,
            points: points.map(height).collect(),
        };
        let bright = |x, y| lit(&heights, x, y).iter().sum::<f32>();
        assert!(bright(200., -200.) > 1.3 * bright(600., -600.));
    }
}
