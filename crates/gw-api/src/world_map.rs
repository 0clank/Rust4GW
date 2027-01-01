//! The world map: all maps, what the character has done, and what is left to uncover.

use std::collections::BTreeSet;

use gw_core::{
    Anchor, AreaFlags, AreaInfo, AreaKind, Campaign, Completion, Continent, Error, Explored,
    MAP_COUNT, MapEdges, MapId, MapSet, Position, Result, Session, Square, TitleId, Trapezoid,
    Walkable, WorldRectangle,
};
use gw_data::cartography::Mask;
use gw_memory::Memory;

use crate::GameClient;
use crate::client::{MemoryResult, unreadable};
use crate::teams::MAX_LIMIT;
use crate::wait::{map_name, read_patiently};

/// The begin of a map in the table, in numbers of 4 bytes, and what the places in it mean. A whole one has 0x7C bytes.
// GWA2_Assembly.au3: AREA_INFO_STRUCT_TEMPLATE, GWA2.au3: GetAreaInfoByID
type RawArea = [u32; 26];
mod place {
    pub const CAMPAIGN: usize = 0;
    pub const CONTINENT: usize = 1;
    pub const REGION: usize = 2;
    pub const KIND: usize = 3;
    pub const FLAGS: usize = 4;
    pub const MAX_PARTY_SIZE: usize = 7;
    pub const ICON: usize = 18;
    pub const SECOND_ICON: usize = 22;
}
const AREA_SIZE: u32 = 0x7C;

/// From the base pointer to the structure that knows what the character has done.
// Utils-Completion.au3: CompletionReadBits
const WORLD: [u32; 3] = [0, 0x18, 0x2C];
/// From the base pointer to that of the loaded map.
// Utils-Completion.au3: WorldMapAnchor
const LOADED_MAP: [u32; 3] = [0, 0x18, 0x14];

/// More than this means that what was read is not the number.
// Utils-Completion.au3: CompletionReadBits, CartographyRead
const MAX_WORDS: u32 = 1_024;
const MAX_EXPLORED_WORDS: u32 = 65_536;
const MAX_SQUARES: u32 = 4_096;

impl<M: Memory> GameClient<M> {
    // GWA2.au3: GetAreaInfoByID, TitleTour.au3: TitleTourReadMaps
    pub(crate) fn read_area(&self, map: MapId) -> Result<AreaInfo> {
        let what = format!("the description of map {map}");
        if map.0 == 0 || map.0 >= MAP_COUNT {
            return Err(Error::Unreadable(format!("{what}: there is no such map")));
        }
        let address = self
            .addresses
            .area_info
            .wrapping_add(map.0.wrapping_mul(AREA_SIZE));
        let raw: MemoryResult<RawArea> = self.read_numbers(address);
        let raw = raw.map_err(unreadable(&what))?;
        // Utils-Completion.au3: WorldMapRectangle
        let icon = match raw[place::ICON] {
            0 => place::SECOND_ICON,
            _ => place::ICON,
        };
        let rectangle = WorldRectangle {
            left: raw[icon],
            top: raw[icon + 1],
            right: raw[icon + 2],
            bottom: raw[icon + 3],
        };
        let has_place = rectangle.right > rectangle.left && rectangle.bottom > rectangle.top;
        let limit = raw[place::MAX_PARTY_SIZE];
        Ok(AreaInfo {
            campaign: Campaign(raw[place::CAMPAIGN]),
            continent: Continent(raw[place::CONTINENT]),
            region: raw[place::REGION],
            kind: AreaKind(raw[place::KIND]),
            flags: AreaFlags(raw[place::FLAGS]),
            party_limit: (1..=MAX_LIMIT).contains(&limit).then_some(limit),
            rectangle: has_place.then_some(rectangle),
        })
    }

    // Utils-Completion.au3: the COMPLETION constants
    pub(crate) fn read_completion(&self, what: Completion) -> Result<MapSet> {
        let (offset, name) = match what {
            Completion::Vanquished => (0x83C, "the vanquished areas"),
            Completion::Unlocked => (0x60C, "the unlocked outposts"),
            Completion::Missions { hard, bonus } => {
                let offset = match (hard, bonus) {
                    (false, false) => 0x5CC,
                    (false, true) => 0x5DC,
                    (true, false) => 0x5EC,
                    (true, true) => 0x5FC,
                };
                (offset, "the missions that are done")
            }
        };
        self.read_bits(offset, MAX_WORDS, name).map(MapSet)
    }

    // Utils-Completion.au3: CartographyRead
    pub(crate) fn read_explored(&self) -> Result<Explored> {
        let what = "the uncovered part of the world map";
        let bits = self.read_bits(0x5A4, MAX_EXPLORED_WORDS, what)?;
        let [a, b, c] = WORLD;
        let read = |offset| self.read_chain(&[a, b, c, offset]);
        let width = read(0x5B4).map_err(unreadable(what))?;
        let height = read(0x5B8).map_err(unreadable(what))?;
        let sizes = 1..=MAX_SQUARES;
        if bits.is_empty()
            || !sizes.contains(&width)
            || !width.is_multiple_of(32)
            || !sizes.contains(&height)
        {
            return Err(Error::Unreadable(format!(
                "{what}: {width} x {height} squares in {} words",
                bits.len()
            )));
        }
        Ok(Explored {
            width,
            height,
            bits,
        })
    }

    /// A list of bits. Empty if the game has none, which is no error: it is so for a character that has done nothing yet.
    // Utils-Completion.au3: CompletionReadBits
    pub(crate) fn read_bits(&self, offset: u32, most: u32, what: &str) -> Result<Vec<u32>> {
        // Without a map, the lists are empty for a while
        self.check_loaded()?;
        let [a, b, c] = WORLD;
        let read = |offset| self.read_chain(&[a, b, c, offset]);
        let address = read(offset).map_err(unreadable(what))?;
        let count = read(offset + 8).map_err(unreadable(what))?;
        if count > most || (count > 0 && address == 0) {
            return Err(Error::Unreadable(format!(
                "{what}: {count} words at {address:#x}"
            )));
        }
        let bits = self.read_list::<1>(address, count as usize);
        let bits = bits.map_err(unreadable(what))?;
        Ok(bits.into_iter().map(|[word]| word).collect())
    }

    // Utils-Completion.au3: WorldMapAnchor
    pub(crate) fn read_map_edges(&self) -> Result<MapEdges> {
        self.check_loaded()?;
        let [a, b, c] = LOADED_MAP;
        let read = |offset| self.read_chain(&[a, b, c, offset]).map(f32::from_bits);
        let what = "the edges of the map";
        let edges = MapEdges {
            west: read(0x04).map_err(unreadable(what))?,
            north: read(0x10).map_err(unreadable(what))?,
        };
        let is_set = edges.west != 0.0 || edges.north != 0.0;
        if !is_set || !edges.west.is_finite() || !edges.north.is_finite() {
            return Err(Error::Unreadable(format!(
                "{what}: {}, {}",
                edges.west, edges.north
            )));
        }
        Ok(edges)
    }

    // Utils-Completion.au3: IsTitleMaxed. The template TITLE_STRUCT_TEMPLATE has the last tier 4 bytes earlier
    pub(crate) fn read_title_is_maxed(&self, title: TitleId) -> Result<bool> {
        let what = format!("the tier of title {title}");
        let tier = self.read_title(title, 0x08).map_err(unreadable(&what))?;
        let last = self.read_title(title, 0x20).map_err(unreadable(&what))?;
        Ok(last > 0 && tier == last)
    }
}

/// All maps of the game with their descriptions.
// TitleTour.au3: TitleTourReadMaps
pub fn areas(session: &Session) -> Result<Vec<(MapId, AreaInfo)>> {
    let read = |map| Ok((map, read_patiently(session, || session.area(map))?));
    (1..MAP_COUNT).map(MapId).map(read).collect()
}

/// Where the current map lies on the world map. `None` if it has no place there.
// Utils-Completion.au3: WorldMapAnchor
pub fn anchor(session: &Session) -> Result<Option<Anchor>> {
    read_patiently(session, || {
        let area = session.area(session.map()?.id)?;
        match area.rectangle {
            None => Ok(None),
            Some(rectangle) => Ok(Some(Anchor::new(rectangle, session.map_edges()?))),
        }
    })
}

/// The squares that are left to uncover on the continent the player is on, whichever map they can be uncovered from.
///
/// Fails on a continent for which it is not known what can be uncovered: only those with a title for it have that.
// Utils-Completion.au3: CartographyRead, CartographyLoadMask, CartographyCanUncover
pub fn to_uncover(session: &Session) -> Result<BTreeSet<Square>> {
    let (map, explored) = read_patiently(session, || Ok((session.map()?.id, session.explored()?)))?;
    let squares = mask_of(session, map)?.squares();
    Ok(squares
        .filter(|square| !explored.contains(*square))
        .collect())
}

fn mask_of(session: &Session, map: MapId) -> Result<&'static Mask> {
    let area = read_patiently(session, || session.area(map))?;
    gw_data::cartography::mask(area.continent).ok_or_else(|| {
        Error::Failed(format!(
            "it is not known what can be uncovered on the continent of {}",
            map_name(map)
        ))
    })
}

/// The squares that can be uncovered from the ground of the current map, also those that are already. Empty if the map has no
/// place on the world map.
///
/// The original looks at the cells of its grid, and so leaves out the ground near exits and pieces narrower than a cell.
// AutoSweep.au3: AutoSweepTilesInit, AutoSweepTilesToUncover
pub fn squares_from_here(session: &Session, ground: &Walkable) -> Result<BTreeSet<Square>> {
    let map = read_patiently(session, || session.map())?.id;
    let mask = mask_of(session, map)?;
    let area = read_patiently(session, || session.area(map))?;
    let (Some(rectangle), Some(anchor)) = (area.rectangle, anchor(session)?) else {
        return Ok(BTreeSet::new());
    };
    let standing: BTreeSet<Square> = ground
        .trapezoids
        .iter()
        .flat_map(|piece| squares_under(piece, anchor))
        .collect();
    let around = standing.into_iter().flat_map(Square::around);
    Ok(around
        .filter(|square| rectangle.reaches(*square) && mask.contains(*square))
        .collect())
}

/// Squares of the world map on which one can stand on a piece of ground.
fn squares_under(piece: &Trapezoid, anchor: Anchor) -> Vec<Square> {
    let edges = [&piece.top, &piece.bottom];
    let numbers = edges.map(|edge| [edge.y, edge.left, edge.right]);
    // Read wrong. No map is that large
    if numbers
        .iter()
        .flatten()
        .any(|number| number.is_nan() || number.abs() > 1e6)
    {
        return Vec::new();
    }
    let world = |x, y| Square::at(anchor.world(Position::new(x, y)));
    let height = piece.top.y - piece.bottom.y;
    // The left and right end of the piece at this height
    let ends = |y: f32| {
        let part = if height > 0.0 {
            ((y - piece.bottom.y) / height).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let between = |bottom: f32, top: f32| bottom + (top - bottom) * part;
        (
            between(piece.bottom.left, piece.top.left),
            between(piece.bottom.right, piece.top.right),
        )
    };
    let (first, last) = (world(0.0, piece.top.y).row, world(0.0, piece.bottom.y).row);
    (first..=last)
        .flat_map(|row| {
            // The sides are straight, so the piece is widest at one of the two edges of the row
            let clamp = |y: f32| y.clamp(piece.bottom.y.min(piece.top.y), piece.top.y);
            let (upper, lower) = (
                ends(clamp(anchor.top_of_row(row))),
                ends(clamp(anchor.top_of_row(row + 1))),
            );
            let left = world(upper.0.min(lower.0), 0.0).column;
            let right = world(upper.1.max(lower.1), 0.0).column;
            (left..=right).map(move |column| Square::new(column, row))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::FakeGame;
    use crate::wait::tests::play;
    use gw_core::{Command, Edge, Game, WorldPoint};
    use gw_sim::{Ground, Map, Scenario, ms};

    const LIST: u32 = 0x30_0000;

    fn bytes(numbers: &[u32]) -> Vec<u8> {
        numbers.iter().flat_map(|n| n.to_le_bytes()).collect()
    }

    /// Puts a list where `offset` in the structure of the character says.
    fn set_list(game: &FakeGame, offset: u32, words: &[u32]) {
        let address = LIST + 0x1000 * (offset >> 4);
        game.add(address, &bytes(words));
        game.set(FakeGame::WORLD + offset, address);
        game.set(FakeGame::WORLD + offset + 8, words.len() as u32);
    }

    fn is_unreadable<T>(result: Result<T>) -> bool {
        matches!(result, Err(Error::Unreadable(_)))
    }

    #[test]
    fn the_description_of_a_map() {
        let game = FakeGame::new();
        // $AREA_INFO_STRUCT_TEMPLATE: 31 numbers. Each has its own place as its value, except for these
        let mut maps: Vec<u32> = (0..3 * 31).collect();
        let second = &mut maps[31..62];
        second[4] = 0x1000_0000;
        second[7] = 8;
        // The first rectangle is not there: left is 0
        second[18..26].copy_from_slice(&[0, 9, 9, 9, 100, 200, 300, 400]);
        maps[62 + 4] = 0x21;
        maps[62 + 7] = 0;
        // Right is not right of left
        maps[62 + 20] = 1;
        game.add(FakeGame::MAPS, &bytes(&maps));
        let client = game.client();

        let area = client.area(MapId(1)).unwrap();
        let expected = AreaInfo {
            campaign: Campaign(31),
            continent: Continent(32),
            region: 33,
            kind: AreaKind(34),
            flags: AreaFlags(0x1000_0000),
            party_limit: Some(8),
            rectangle: Some(WorldRectangle {
                left: 100,
                top: 200,
                right: 300,
                bottom: 400,
            }),
        };
        assert_eq!(area, expected);
        let is = |flags: AreaFlags| {
            (
                flags.is_vanquishable(),
                flags.is_on_world_map(),
                flags.is_pvp(),
            )
        };
        assert_eq!(is(area.flags), (true, true, false));

        let area = client.area(MapId(2)).unwrap();
        assert_eq!((area.party_limit, area.rectangle), (None, None));
        assert_eq!(is(area.flags), (false, false, true));

        // No such map, or outside of what can be read
        for map in [0, 3, 877, u32::MAX] {
            assert!(is_unreadable(client.area(MapId(map))), "{map}");
        }
    }

    #[test]
    fn what_is_done_is_not_mixed_up() {
        let game = FakeGame::new();
        let missions = |hard, bonus| Completion::Missions { hard, bonus };
        // Utils-Completion.au3: the COMPLETION constants
        let lists = [
            (missions(false, false), 0x5CC),
            (missions(false, true), 0x5DC),
            (missions(true, false), 0x5EC),
            (missions(true, true), 0x5FC),
            (Completion::Unlocked, 0x60C),
            (Completion::Vanquished, 0x83C),
        ];
        for (number, (_, offset)) in (0..).zip(lists) {
            set_list(&game, offset, &[0, 1 << number]);
        }
        for (number, (what, _)) in (0..).zip(lists) {
            let maps = game.client().completion(what).unwrap();
            assert_eq!(
                maps.iter().collect::<Vec<_>>(),
                [MapId(32 + number)],
                "{what:?}"
            );
        }
    }

    #[test]
    fn nothing_done_is_no_error_but_a_wrong_list_is() {
        let game = FakeGame::new();
        let read = || game.client().completion(Completion::Vanquished);
        let place = FakeGame::WORLD + 0x83C;
        assert_eq!(read(), Ok(MapSet::default()));
        // A number without a list, a list that is gone, and too many words
        for (address, count) in [(0, 5), (0x7000_0000, 5), (LIST, 1_025)] {
            game.set(place, address);
            game.set(place + 8, count);
            assert!(is_unreadable(read()), "{address:#x}, {count}");
        }
        // While a map loads, an empty list would look as if nothing was vanquished
        game.set(place, 0);
        game.set(place + 8, 0);
        game.set(FakeGame::INSTANCE_INFO + 4, 2);
        assert_eq!(read(), Err(Error::NotLoaded));
    }

    #[test]
    fn the_uncovered_squares() {
        let game = FakeGame::new();
        let read = || game.client().explored();
        // Never empty: standing somewhere uncovers it
        assert!(is_unreadable(read()));
        set_list(&game, 0x5A4, &[0, 0, 0, 1 << 5]);
        for (width, height, is_good) in [
            (64, 2, true),
            (0, 2, false),
            (64, 0, false),
            (40, 2, false),
            (4_128, 2, false),
            (64, 4_097, false),
        ] {
            game.set(FakeGame::WORLD + 0x5B4, width);
            game.set(FakeGame::WORLD + 0x5B8, height);
            assert_eq!(read().is_ok(), is_good, "{width} x {height}");
        }
        game.set(FakeGame::WORLD + 0x5B8, 2);
        let explored = read().unwrap();
        assert!(explored.contains(Square::new(37, 1)));
        assert!(!explored.contains(Square::new(37, 0)));
    }

    #[test]
    fn the_edges_of_the_map_are_never_made_up() {
        const LOADED: u32 = 0x31_0000;
        let game = FakeGame::new();
        let read = || game.client().map_edges();
        assert!(is_unreadable(read()));
        game.add(LOADED, &[0; 0x20]);
        game.set(FakeGame::GAME_CONTEXT + 0x14, LOADED);
        assert!(is_unreadable(read()));
        // Smallest x and y, then largest x and y
        for (offset, value) in [(4, -9_600.0), (8, 1.0), (0xC, 2.0), (0x10, 4_800.0f32)] {
            game.set(LOADED + offset, value.to_bits());
        }
        let edges = MapEdges {
            west: -9_600.0,
            north: 4_800.0,
        };
        assert_eq!(read(), Ok(edges));
        game.set(LOADED + 4, f32::NAN.to_bits());
        assert!(is_unreadable(read()));
    }

    #[test]
    fn a_title_is_maxed_at_its_last_tier() {
        const TITLES: u32 = 0x32_0000;
        let game = FakeGame::new();
        let title = TitleId(18);
        let read = || game.client().title_is_maxed(title);
        assert!(is_unreadable(read()));
        game.add(TITLES, &[0; 48 * 0x2C]);
        game.set(FakeGame::WORLD + 0x81C, TITLES);
        // Utils-Completion.au3: IsTitleMaxed
        assert_eq!(read(), Ok(false));
        game.set(TITLES + 18 * 0x2C + 0x20, 90);
        game.set(TITLES + 18 * 0x2C + 0x08, 89);
        assert_eq!(read(), Ok(false));
        game.set(TITLES + 18 * 0x2C + 0x08, 90);
        assert_eq!(read(), Ok(true));
    }

    // The simulated game. In Kryta, all squares from 181, 26 to 188, 33 can be uncovered, and none left of 181 in row 26

    const FIELD: MapId = MapId(200);

    /// Two squares wide and two high, with its north-western corner at that of the square 182, 28.
    const RECTANGLE: WorldRectangle = WorldRectangle {
        left: 182 * 32,
        top: 28 * 32,
        right: 184 * 32,
        bottom: 30 * 32,
    };
    /// So a square goes from 0 to 3072 on the map, and one from 3072 to 6144.
    const EDGES: MapEdges = MapEdges {
        west: 0.0,
        north: 6_144.0,
    };

    fn field() -> Map {
        let entry = Position::new(1_000.0, 5_000.0);
        Map::explorable(FIELD, entry).on_world_map(RECTANGLE, EDGES)
    }

    fn around(column: i32, row: i32) -> BTreeSet<Square> {
        Square::new(column, row).around().collect()
    }

    #[test]
    fn walking_uncovers_what_was_left() {
        let sim = Scenario::new(field()).start();
        let session = play(&sim);
        let before = to_uncover(&session).unwrap();
        session.sleep(ms(100)).unwrap();
        // 5000 is 1144 south of the edge, in the first row
        let after = to_uncover(&session).unwrap();
        assert_eq!(&before - &after, around(182, 28));

        session
            .send(Command::Move(Position::new(4_000.0, 5_000.0)))
            .unwrap();
        session.sleep(ms(15_000)).unwrap();
        let in_the_end = to_uncover(&session).unwrap();
        assert_eq!(&after - &in_the_end, &around(183, 28) - &around(182, 28));
    }

    #[test]
    fn a_continent_without_a_title_has_nothing_to_uncover() {
        let area = AreaInfo {
            continent: Continent::BATTLE_ISLES,
            ..play(&Scenario::new(field()).start()).area(FIELD).unwrap()
        };
        let sim = Scenario::new(field().area(area)).start();
        let error = to_uncover(&play(&sim)).unwrap_err();
        assert!(matches!(error, Error::Failed(_)), "{error}");
    }

    #[test]
    fn the_squares_that_the_ground_reaches() {
        let sim = Scenario::new(field()).start();
        let session = play(&sim);
        let from = |top: Edge, bottom: Edge| {
            let ground = Walkable {
                trapezoids: vec![Trapezoid {
                    plane: 0,
                    top,
                    bottom,
                }],
                ..Walkable::default()
            };
            squares_from_here(&session, &ground).unwrap()
        };
        let edge = |y, left, right| Edge { y, left, right };
        // In the north-western square only
        let one = from(edge(6_000.0, 100.0, 200.0), edge(4_000.0, 100.0, 200.0));
        assert_eq!(one, around(182, 28));
        // Leans from there to the south-eastern one, through the south-western one
        let leaning = from(edge(6_000.0, 100.0, 200.0), edge(100.0, 5_000.0, 5_100.0));
        let expected = &around(182, 28) | &around(182, 29);
        assert_eq!(leaning, &expected | &around(183, 29));
        // Numbers that cannot be right
        let wrong = from(edge(f32::NAN, 0.0, 1.0), edge(0.0, 0.0, 1.0));
        assert_eq!(wrong, BTreeSet::new());
        let wrong = from(edge(3e30, 0.0, 1.0), edge(0.0, 0.0, 1.0));
        assert_eq!(wrong, BTreeSet::new());
        assert_eq!(
            anchor(&session).unwrap().unwrap().0,
            WorldPoint {
                x: 5_824.0,
                // 28 * 32 + 6144 / 96 + 1
                y: 961.0,
            }
        );
    }

    #[test]
    fn a_map_without_a_place_reaches_nothing() {
        let ground = Ground::drawn(&["##"]);
        let map = Map::explorable(FIELD, Position::new(100.0, 100.0)).ground(ground);
        let sim = Scenario::new(map).start();
        let session = play(&sim);
        let ground = session.walkable().unwrap();
        assert_eq!(anchor(&session), Ok(None));
        assert_eq!(squares_from_here(&session, &ground), Ok(BTreeSet::new()));
    }

    #[test]
    fn a_vanquish_and_a_visit_are_remembered() {
        const TOWN: MapId = MapId(193);
        const LOCKED: MapId = MapId(389);
        let origin = Position::new(0.0, 0.0);
        let far = gw_sim::Foe::at(4_000.0, 0.0);
        let sim = Scenario::new(field().foe(far))
            .map(Map::outpost(TOWN, origin))
            .map(Map::outpost(LOCKED, origin))
            .locked(LOCKED)
            .done(Completion::Vanquished, MapId(7))
            .hard_mode()
            .start();
        let session = play(&sim);
        let read = |what| -> Vec<MapId> { session.completion(what).unwrap().iter().collect() };
        session.sleep(ms(100)).unwrap();
        assert_eq!(read(Completion::Vanquished), [MapId(7)]);
        assert_eq!(read(Completion::Unlocked), [TOWN]);
        sim.world(|world| world.kill(world.foes()[0].id));
        session.sleep(ms(500)).unwrap();
        assert_eq!(read(Completion::Vanquished), [MapId(7), FIELD]);

        let travel = |to| crate::travel::travel_to(&session, to, crate::travel::Districts::Any);
        assert!(travel(LOCKED).is_err());
        sim.world(|world| world.change_map(LOCKED));
        session.sleep(ms(5_000)).unwrap();
        assert_eq!(read(Completion::Unlocked), [TOWN, LOCKED]);
        travel(TOWN).unwrap();
        travel(LOCKED).unwrap();
    }

    #[test]
    fn all_maps_are_there() {
        let sim = Scenario::new(field()).start();
        let areas = areas(&play(&sim)).unwrap();
        assert_eq!(areas.len(), 876);
        let here = areas.iter().filter(|(_, area)| area.rectangle.is_some());
        assert_eq!(here.map(|(map, _)| *map).collect::<Vec<_>>(), [FIELD]);
    }
}
