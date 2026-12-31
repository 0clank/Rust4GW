//! The world map: what there is, what of it the character has done, and which part is uncovered.
//!
//! The game cuts the world map of each continent into squares. Standing in one uncovers it and the 8 around it.

use std::fmt;

use crate::{MapId, Position};

/// Maps have the IDs from 1 up to, but not including, this one.
// TitleTour.au3: TITLE_TOUR_MAP_COUNT
pub const MAP_COUNT: u32 = 877;

/// Width of a square, in units of the world map.
// Utils-Completion.au3: CARTOGRAPHY_SQUARE
const SQUARE: f64 = 32.0;
/// A unit of the world map, in units of a map.
// Utils-Completion.au3: WORLD_MAP_UNIT
const UNIT: f64 = 96.0;
/// Positions this close to the edge of a square count to the next one.
// Utils-Completion.au3: CartographyColumn, CartographyRow
const ROUNDING: f64 = 1.0 / 64.0;

macro_rules! numbers {
    ($($(#[$doc:meta])* $name:ident { $($constant:ident = $number:literal, $text:literal;)* })*) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub u32);

        impl $name {
            $(pub const $constant: Self = Self($number);)*

            /// `None` for a number that the original does not know.
            pub fn name(self) -> Option<&'static str> {
                match self.0 {
                    $($number => Some($text),)*
                    _ => None,
                }
            }
        }
    )*};
}

numbers! {
    // GWA2_ID_Maps.au3: region Map Campaign
    Campaign {
        CORE = 0, "core";
        PROPHECIES = 1, "prophecies";
        FACTIONS = 2, "factions";
        NIGHTFALL = 3, "nightfall";
        EYE_OF_THE_NORTH = 4, "eye_of_the_north";
        BONUS_PACK = 5, "bonus_pack";
    }

    /// Each has a world map of its own. Eye of the North is on that of Prophecies, which the original calls Kryta.
    // GWA2_ID_Maps.au3: region Map Continent
    Continent {
        KRYTA = 0, "kryta";
        DEVELOPERS = 1, "developers";
        CANTHA = 2, "cantha";
        BATTLE_ISLES = 3, "battle_isles";
        ELONA = 4, "elona";
        REALM_OF_TORMENT = 5, "realm_of_torment";
    }

    /// What kind of place a map is.
    // GWA2_ID_Maps.au3: region Region Type
    AreaKind {
        ALLIANCE_BATTLE = 0, "alliance_battle";
        ARENA = 1, "arena";
        EXPLORABLE = 2, "explorable";
        GUILD_BATTLE = 3, "guild_battle";
        GUILD_HALL = 4, "guild_hall";
        MISSION_OUTPOST = 5, "mission_outpost";
        COOPERATIVE_MISSION = 6, "cooperative_mission";
        COMPETITIVE_MISSION = 7, "competitive_mission";
        ELITE_MISSION = 8, "elite_mission";
        CHALLENGE = 9, "challenge";
        OUTPOST = 10, "outpost";
        ZAISHEN_BATTLE = 11, "zaishen_battle";
        HEROES_ASCENT = 12, "heroes_ascent";
        CITY = 13, "city";
        MISSION_AREA = 14, "mission_area";
        HERO_BATTLE_OUTPOST = 15, "hero_battle_outpost";
        HERO_BATTLE_AREA = 16, "hero_battle_area";
        EYE_OF_THE_NORTH_MISSION = 17, "eye_of_the_north_mission";
        DUNGEON = 18, "dungeon";
        MARKETPLACE = 19, "marketplace";
        UNKNOWN = 20, "unknown";
        DEVELOPERS = 21, "developers";
    }
}

impl AreaKind {
    /// A mission that a party enters from an outpost, most of them under the same ID. Nobody walks in or out: it ends once it is won
    /// or lost. An elite mission is not one of these, as it can have portals from one part to the next.
    pub fn is_mission(self) -> bool {
        let missions = [
            Self::MISSION_OUTPOST,
            Self::COOPERATIVE_MISSION,
            Self::CHALLENGE,
        ];
        missions.contains(&self)
    }
}

/// What the game knows about a map, whether or not the character was ever there. Never changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AreaInfo {
    pub campaign: Campaign,
    pub continent: Continent,
    /// A number for a part of a continent.
    pub region: u32,
    pub kind: AreaKind,
    pub flags: AreaFlags,
    /// How many can be in a party. `None` if the game does not say.
    pub party_limit: Option<u32>,
    /// Its place on the world map. `None` if it has none.
    pub rectangle: Option<WorldRectangle>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AreaFlags(pub u32);

impl AreaFlags {
    // Utils-Completion.au3: the AREA_FLAG constants
    pub const NOT_ON_WORLD_MAP: u32 = 0x20;
    pub const VANQUISHABLE: u32 = 0x1000_0000;
    const PVP: u32 = 0x4_0001;

    pub fn is_vanquishable(self) -> bool {
        self.0 & Self::VANQUISHABLE != 0
    }

    pub fn is_on_world_map(self) -> bool {
        self.0 & Self::NOT_ON_WORLD_MAP == 0
    }

    pub fn is_pvp(self) -> bool {
        self.0 & Self::PVP != 0
    }
}

/// A point on the world map of a continent. `y` grows to the south, unlike on a map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldPoint {
    pub x: f64,
    pub y: f64,
}

/// A square of the world map of a continent, counted from its north-western corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Square {
    pub column: i32,
    pub row: i32,
}

impl Square {
    pub const fn new(column: i32, row: i32) -> Self {
        Self { column, row }
    }

    /// The one that a point is in.
    // Utils-Completion.au3: CartographyColumn, CartographyRow
    pub fn at(point: WorldPoint) -> Self {
        Self {
            column: column_of(point.x),
            row: row_of(point.y),
        }
    }

    /// What is uncovered by standing here: this one and the 8 around it.
    pub fn around(self) -> impl Iterator<Item = Self> {
        (-1..=1).flat_map(move |rows| {
            (-1..=1).map(move |columns| Self::new(self.column + columns, self.row + rows))
        })
    }
}

fn column_of(x: f64) -> i32 {
    ((x + ROUNDING) / SQUARE).floor() as i32
}

fn row_of(y: f64) -> i32 {
    ((y - ROUNDING) / SQUARE).ceil() as i32 - 1
}

/// The place of a map on the world map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldRectangle {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

impl WorldRectangle {
    /// The squares it touches. Not all of them can be uncovered.
    // TitleTour.au3: TitleTourSquaresOnMap
    pub fn squares(self) -> impl Iterator<Item = Square> {
        let columns = column_of(self.left.into())..first_behind(self.right);
        let rows = (f64::from(self.top) / SQUARE).floor() as i32..first_behind(self.bottom);
        rows.flat_map(move |row| {
            let columns = columns.clone();
            columns.map(move |column| Square::new(column, row))
        })
    }

    /// Whether a square can be uncovered from inside of the map. That works up to one square outside.
    // AutoSweep.au3: AutoSweepTileCounts. At the top it allows for one more
    pub fn reaches(self, square: Square) -> bool {
        let columns = column_of(self.left.into()) - 1..=first_behind(self.right);
        let rows = row_of(self.top.into()) - 1..=first_behind(self.bottom);
        columns.contains(&square.column) && rows.contains(&square.row)
    }
}

/// The first square that lies completely behind this edge.
fn first_behind(edge: u32) -> i32 {
    (f64::from(edge) / SQUARE).ceil() as i32
}

/// The western and the northern edge of the loaded map, in its own units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapEdges {
    pub west: f32,
    pub north: f32,
}

/// Where the point (0, 0) of a map lies on the world map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor(pub WorldPoint);

impl Anchor {
    // Utils-Completion.au3: WorldMapAnchor
    pub fn new(rectangle: WorldRectangle, edges: MapEdges) -> Self {
        Self(WorldPoint {
            x: f64::from(rectangle.left) - f64::from(edges.west) / UNIT,
            y: f64::from(rectangle.top) + f64::from(edges.north) / UNIT + 1.0,
        })
    }

    /// Where a row of squares begins, as `y` on the map.
    pub fn top_of_row(self, row: i32) -> f32 {
        ((self.0.y - f64::from(row) * SQUARE) * UNIT) as f32
    }

    pub fn world(self, at: Position) -> WorldPoint {
        WorldPoint {
            x: self.0.x + f64::from(at.x) / UNIT,
            y: self.0.y - f64::from(at.y) / UNIT,
        }
    }
}

/// Something the character does map by map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Completion {
    /// Areas that were vanquished.
    Vanquished,
    /// Outposts the character can travel to.
    Unlocked,
    /// Missions that were done, or those whose bonus was.
    Missions { hard: bool, bonus: bool },
}

/// Maps, as the game keeps them: one bit for each ID.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MapSet(pub Vec<u32>);

impl MapSet {
    // Utils-Completion.au3: CompletionBit
    pub fn contains(&self, map: MapId) -> bool {
        let word = self.0.get(map.0 as usize / 32);
        word.is_some_and(|word| word >> (map.0 % 32) & 1 != 0)
    }

    pub fn iter(&self) -> impl Iterator<Item = MapId> {
        (1..MAP_COUNT).map(MapId).filter(|map| self.contains(*map))
    }
}

/// The uncovered part of the world map of one continent.
#[derive(Clone, PartialEq, Eq)]
pub struct Explored {
    /// In squares. Always a multiple of 32.
    pub width: u32,
    pub height: u32,
    /// One bit for each square, row by row.
    pub bits: Vec<u32>,
}

impl Explored {
    // Utils-Completion.au3: CartographyIsExplored
    pub fn contains(&self, square: Square) -> bool {
        let place = self.place(square);
        place.is_some_and(|(word, bit)| self.bits.get(word).is_some_and(|word| word & bit != 0))
    }

    /// Nothing happens for a square outside.
    pub fn insert(&mut self, square: Square) {
        if let Some((word, bit)) = self.place(square)
            && let Some(word) = self.bits.get_mut(word)
        {
            *word |= bit;
        }
    }

    /// The word and the bit in it.
    fn place(&self, square: Square) -> Option<(usize, u32)> {
        let column = u32::try_from(square.column).ok()?;
        let row = u32::try_from(square.row).ok()?;
        let is_inside = column < self.width && row < self.height;
        is_inside.then(|| {
            let word = row as usize * (self.width as usize / 32) + column as usize / 32;
            (word, 1 << (column % 32))
        })
    }
}

/// Without the thousands of bits.
impl fmt::Debug for Explored {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let count: u32 = self.bits.iter().map(|word| word.count_ones()).sum();
        write!(f, "{count} squares of {} x {}", self.width, self.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, y: f64) -> Square {
        Square::at(WorldPoint { x, y })
    }

    #[test]
    fn a_point_on_an_edge_counts_to_the_square_in_the_east_and_in_the_north() {
        assert_eq!(at(64.0, 64.0), Square::new(2, 1));
        assert_eq!(at(63.99, 64.01), Square::new(2, 1));
        assert_eq!(at(63.9, 64.1), Square::new(1, 2));
        assert_eq!(at(1.0, 1.0), Square::new(0, 0));
    }

    #[test]
    fn a_position_is_put_onto_the_world_map() {
        let rectangle = WorldRectangle {
            left: 320,
            top: 640,
            right: 416,
            bottom: 704,
        };
        // 9600 / 96 = 100 and 4800 / 96 = 50
        let edges = MapEdges {
            west: -9_600.0,
            north: 4_800.0,
        };
        let anchor = Anchor::new(rectangle, edges);
        assert_eq!(anchor.0, WorldPoint { x: 420.0, y: 691.0 });
        // The north-western corner of the map: that of the rectangle, and 1 to the south
        let corner = anchor.world(Position::new(-9_600.0, 4_800.0));
        assert_eq!(corner, WorldPoint { x: 320.0, y: 641.0 });
        assert_eq!(Square::at(corner), Square::new(10, 20));
        // 3072 is one square
        let next = anchor.world(Position::new(-9_600.0 + 3_072.0, 4_800.0 - 3_072.0));
        assert_eq!(Square::at(next), Square::new(11, 21));
        // Row 21 begins at 21 * 32 = 672, which is 19 units or 1824 north of the point (0, 0)
        assert_eq!(anchor.top_of_row(21), 1_824.0);
    }

    #[test]
    fn a_rectangle_has_squares_and_reaches_beyond_them() {
        let rectangle = WorldRectangle {
            left: 64,
            top: 96,
            right: 128,
            bottom: 129,
        };
        let squares: Vec<_> = rectangle.squares().collect();
        let expected = [(2, 3), (3, 3), (2, 4), (3, 4)];
        assert_eq!(squares, expected.map(|(c, r)| Square::new(c, r)));
        // Columns 1 to 4, rows 1 to 5
        for (square, is_reached) in [
            ((1, 3), true),
            ((0, 3), false),
            ((4, 3), true),
            ((5, 3), false),
            ((2, 1), true),
            ((2, 0), false),
            ((2, 5), true),
            ((2, 6), false),
        ] {
            let square = Square::new(square.0, square.1);
            assert_eq!(rectangle.reaches(square), is_reached, "{square:?}");
        }
    }

    #[test]
    fn bits_are_counted_from_the_lowest_and_missing_ones_are_no() {
        let maps = MapSet(vec![1 << 31, 0b10]);
        assert_eq!(maps.iter().collect::<Vec<_>>(), [MapId(31), MapId(33)]);
        assert!(!maps.contains(MapId(64)));

        let mut explored = Explored {
            width: 64,
            height: 3,
            // The last word is missing
            bits: vec![0, 0, 0, 1 << 4, 0],
        };
        assert!(explored.contains(Square::new(36, 1)));
        assert!(!explored.contains(Square::new(4, 1)));
        for (column, row) in [(-1, 1), (64, 0), (36, 2), (0, 3)] {
            let square = Square::new(column, row);
            explored.insert(square);
            assert!(!explored.contains(square), "{square:?}");
        }
        explored.insert(Square::new(63, 0));
        assert_eq!(explored.bits, [0, 1 << 31, 0, 1 << 4, 0]);
    }
}
