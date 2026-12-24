//! Reads the walkable ground of the current map and its exits.

use std::collections::HashMap;

use gw_core::{Edge, Error, Position, Result, Trapezoid, Walkable, WalkableMark};
use gw_memory::{Memory, MemoryError};

use crate::GameClient;
use crate::client::{MemoryResult, unreadable};

// Utils-Pathing.au3: the PATHING_MAX constants. More than this means that what was read is not the number
const MAX_PLANES: usize = 512;
const MAX_TRAPEZOIDS: usize = 200_000;
const MAX_PORTALS: usize = 50_000;
const MAX_PORTAL_TRAPEZOIDS: usize = 5_000;
const MAX_PROPS: usize = 100_000;

/// From the base pointer to the list of planes, and to their number.
// Utils-Pathing.au3: PathingReadMap
const PLANES: [u32; 6] = [0, 0x18, 0x14, 0x74, 0, 0x18];
const PLANE_COUNT: [u32; 6] = [0, 0x18, 0x14, 0x74, 0, 0x20];
/// From the base pointer to the list with a number for each plane, and to its length.
// GWToolbox++, GWCA/Context/MapContext.h: PathContext
const PLANE_STATES: [u32; 5] = [0, 0x18, 0x14, 0x74, 0x4];
const PLANE_STATE_COUNT: [u32; 5] = [0, 0x18, 0x14, 0x74, 0xC];
/// From the base pointer to the list of the things that stand on the map, and to their number.
// Utils-Pathing.au3: PathingReadExits
const PROPS: [u32; 5] = [0, 0x18, 0x14, 0x7C, 0x194];
const PROP_COUNT: [u32; 5] = [0, 0x18, 0x14, 0x7C, 0x19C];

// The structures as numbers of 4 bytes. Utils-Pathing.au3: PathingReadMap and PathingReadExits
/// Trapezoid count at +0x14, trapezoids at +0x18, portal count at +0x3C, portals at +0x40.
type Plane = [u32; 21];
/// Four neighbours at +0x04, then at +0x18 the coordinates.
type RawTrapezoid = [u32; 12];
/// Its plane and the plane behind it at +0x00, flags at +0x04, the portal on the other side at +0x08, the number of
/// trapezoids along it at +0x0C and a list of them at +0x10.
type Portal = [u32; 5];
/// Position at +0x20, what it looks like at +0x54.
type Prop = [u32; 22];

/// Flag of a portal that is not for walking.
const PORTAL_CLOSED: u32 = 0x4;

/// Bit of a plane that nobody can step on just now.
// GWToolbox++, Pathing.cpp: FindReachableTrapezoids
const PLANE_CLOSED: u32 = 0x1;

/// Files of the models of travel portals.
// Utils-Pathing.au3: PATHING_TRAVEL_PORTAL_MODELS
const TRAVEL_PORTALS: [u32; 8] = [
    0x4E6B2, 0x3C5AC, 0xA825, 0xE723, 0x858B, 0x28DA0, 0x1C533, 0x5E77A,
];

impl<M: Memory> GameClient<M> {
    // Utils-Pathing.au3: PathingSignature
    pub(crate) fn read_walkable_mark(&self) -> Result<WalkableMark> {
        self.check_loaded()?;
        let map = self.read_map()?;
        let (address, planes) = self.read_planes()?;
        let mut mark = vec![map.id.0, map.instance as u32, address, planes.len() as u32];
        for plane in planes {
            mark.extend([plane[5], plane[6], plane[15], plane[16]]);
        }
        Ok(WalkableMark(mark))
    }

    // GWToolbox++, Pathing.cpp: CopyBlockedPlanes. The original does not know closed doors
    pub(crate) fn read_closed_planes(&self) -> Result<Vec<u32>> {
        self.check_loaded()?;
        let nothing = unreadable("the closed doors");
        let count = self.read_chain(&PLANE_STATE_COUNT).map_err(&nothing)? as usize;
        if count > MAX_PLANES {
            return Err(Error::Unreadable(format!(
                "the closed doors: {count} planes"
            )));
        }
        if count == 0 {
            return Ok(Vec::new());
        }
        let states = self.read_chain(&PLANE_STATES);
        let states = states.and_then(|list| self.read_list::<1>(list, count));
        let states = (0..).zip(states.map_err(&nothing)?);
        let closed = states.filter(|(_, [state])| state & PLANE_CLOSED != 0);
        Ok(closed.map(|(plane, _)| plane).collect())
    }

    // Utils-Pathing.au3: PathingReadMap and PathingReadExits
    pub(crate) fn read_walkable(&self) -> Result<Walkable> {
        self.check_loaded()?;
        let (_, planes) = self.read_planes()?;
        let mut planes = Planes::new(&planes)?;
        let mut walkable = Walkable {
            complete: true,
            ..Walkable::default()
        };
        let nothing = unreadable("the walkable ground");
        self.read_trapezoids(&mut planes, &mut walkable)
            .map_err(&nothing)?;
        if walkable.trapezoids.is_empty() {
            return Err(unknown_ground("none of it"));
        }
        let joined = self
            .read_portals(&planes, &mut walkable)
            .map_err(&nothing)?;
        if planes.portal_count > 0 && joined == 0 {
            walkable.complete = false;
        }
        walkable.exits = self
            .read_exits()
            .map_err(unreadable("the exits of the map"))?;
        Ok(walkable)
    }

    /// Where the list of planes is, and all of it.
    fn read_planes(&self) -> Result<(u32, Vec<Plane>)> {
        let count = self.read_chain(&PLANE_COUNT);
        let count = count.map_err(unreadable("the walkable ground"))? as usize;
        if count == 0 || count > MAX_PLANES {
            return Err(unknown_ground(format!("{count} planes")));
        }
        let read = || -> MemoryResult<_> {
            let address = self.read_chain(&PLANES)?;
            Ok((address, self.read_list(address, count)?))
        };
        read().map_err(unreadable("the walkable ground"))
    }

    /// Leaves out the planes that cannot be read, with all that belongs to them.
    fn read_trapezoids(&self, planes: &mut Planes, walkable: &mut Walkable) -> MemoryResult<()> {
        for (number, plane) in (0..).zip(&mut planes.list) {
            let raw = self.read_list::<12>(plane.trapezoids, plane.trapezoid_count);
            let Some(raw): Option<Vec<RawTrapezoid>> = if_readable(raw)? else {
                walkable.complete = false;
                plane.trapezoid_count = 0;
                continue;
            };
            plane.first = walkable.trapezoids.len();
            for (index, raw) in raw.iter().enumerate() {
                for &neighbour in &raw[1..5] {
                    // The other way round, it is the neighbour that says so
                    if let Some(neighbour) = plane.index(neighbour)
                        && neighbour > plane.first + index
                    {
                        walkable.links.push((plane.first + index, neighbour));
                    }
                }
                let edge = |at: usize, y: usize| Edge {
                    y: f32::from_bits(raw[y]),
                    left: f32::from_bits(raw[at]),
                    right: f32::from_bits(raw[at + 1]),
                };
                walkable.trapezoids.push(Trapezoid {
                    plane: number,
                    top: edge(6, 8),
                    bottom: edge(9, 11),
                });
            }
        }
        Ok(())
    }

    /// Links the trapezoids on both sides of each portal. Returns how many pairs of portals there are.
    fn read_portals(&self, planes: &Planes, walkable: &mut Walkable) -> MemoryResult<usize> {
        // For each portal the one on the other side, and the trapezoids along it. Without them it leads nowhere
        let mut portals: HashMap<PortalPlace, (PortalPlace, Vec<usize>)> = HashMap::new();
        let mut order = Vec::new();
        for (number, plane) in planes.list.iter().enumerate() {
            if plane.trapezoid_count == 0 {
                continue;
            }
            let raw = self.read_list(plane.portals, plane.portal_count);
            let raw: Vec<Portal> = if_readable(raw)?.unwrap_or_default();
            for (index, [sides, flags, pair, count, list]) in raw.into_iter().enumerate() {
                let count = count as usize;
                if flags & PORTAL_CLOSED != 0 || count == 0 || count > MAX_PORTAL_TRAPEZOIDS {
                    continue;
                }
                let behind = (sides >> 16) as usize;
                let Some(pair) = planes.list.get(behind).and_then(|plane| {
                    place_in(pair, plane.portals, size_of::<Portal>(), plane.portal_count)
                }) else {
                    continue;
                };
                let Some(list) = if_readable(self.read_list::<1>(list, count))? else {
                    continue;
                };
                let along: Vec<usize> = list
                    .iter()
                    .filter_map(|[address]| plane.index(*address))
                    .collect();
                if !along.is_empty() {
                    portals.insert((number, index), ((behind, pair), along));
                    order.push((number, index));
                }
            }
        }
        let mut joined = 0;
        for portal in order {
            let (pair, along) = &portals[&portal];
            let Some((back, behind)) = portals.get(pair) else {
                continue;
            };
            if *pair < portal && *back == portal {
                // Was already linked from the other side
                continue;
            }
            for &one in along {
                walkable
                    .links
                    .extend(behind.iter().map(|&other| (one, other)));
            }
            joined += 1;
        }
        Ok(joined)
    }

    /// Positions of the travel portals. `None` if the things on the map cannot be read. One that cannot be read alone is left out.
    fn read_exits(&self) -> MemoryResult<Option<Vec<Position>>> {
        let count = if_readable(self.read_chain(&PROP_COUNT))?.unwrap_or(0) as usize;
        let list = if_readable(self.read_chain(&PROPS))?.unwrap_or(0);
        if list == 0 || count == 0 || count > MAX_PROPS {
            return Ok(None);
        }
        let Some(props) = if_readable(self.read_list::<1>(list, count))? else {
            return Ok(None);
        };
        // Many things look the same
        let mut models: HashMap<u32, bool> = HashMap::new();
        let mut exits = Vec::new();
        for [address] in props.into_iter().filter(|[address]| *address != 0) {
            let Some(prop): Option<Prop> = if_readable(self.read_numbers(address))? else {
                continue;
            };
            let model = prop[21];
            if model == 0 {
                continue;
            }
            let is_exit = match models.get(&model) {
                Some(is_exit) => *is_exit,
                None => {
                    let file = if_readable(self.read_model_file(model))?.flatten();
                    let is_exit = file.is_some_and(|file| TRAVEL_PORTALS.contains(&file));
                    models.insert(model, is_exit);
                    is_exit
                }
            };
            if is_exit {
                exits.push(Position::new(
                    f32::from_bits(prop[8]),
                    f32::from_bits(prop[9]),
                ));
            }
        }
        Ok(Some(exits))
    }

    /// Number of the file of a model. `None` if its name does not stand for one.
    // Utils-Pathing.au3: PathingReadExits and PathingFileHashToId
    fn read_model_file(&self, model: u32) -> MemoryResult<Option<u32>> {
        let name = self.memory.read_u32(model.wrapping_add(4))?;
        if name == 0 {
            return Ok(None);
        }
        let [first, second] = self.read_numbers(name)?;
        let (a, b) = (first & 0xFFFF, first >> 16);
        let (c, d) = (second & 0xFFFF, second >> 16);
        let is_file = a > 0xFF && b > 0xFF && (c == 0 || (c > 0xFF && d == 0));
        Ok(is_file.then(|| a.wrapping_sub(0xFF_00FF).wrapping_add(b * 0xFF00)))
    }

    /// One structure, as numbers of 4 bytes.
    pub(crate) fn read_numbers<const N: usize>(&self, address: u32) -> MemoryResult<[u32; N]> {
        let list = self.read_list(address, 1)?;
        list.first().copied().ok_or(MemoryError::Read {
            address,
            size: 4 * N,
        })
    }

    /// Structures that lie one after the other, as numbers of 4 bytes.
    pub(crate) fn read_list<const N: usize>(
        &self,
        address: u32,
        count: usize,
    ) -> MemoryResult<Vec<[u32; N]>> {
        if count == 0 {
            return Ok(Vec::new());
        }
        let mut bytes = vec![0; count * N * 4];
        self.memory.read(address, &mut bytes)?;
        let (numbers, _) = bytes.as_chunks::<4>();
        let numbers: Vec<u32> = numbers.iter().copied().map(u32::from_le_bytes).collect();
        Ok(numbers.as_chunks::<N>().0.to_vec())
    }
}

/// What is needed of the planes, with counts that make sense.
struct Planes {
    list: Vec<PlaneParts>,
    portal_count: usize,
}

/// The plane and the place on it.
type PortalPlace = (usize, usize);

struct PlaneParts {
    trapezoids: u32,
    trapezoid_count: usize,
    /// Place of its first trapezoid among those of all planes.
    first: usize,
    portals: u32,
    portal_count: usize,
}

impl Planes {
    fn new(raw: &[Plane]) -> Result<Self> {
        let count = |address: u32, count: u32, most: usize| {
            let count = count as usize;
            if address == 0 || count > most {
                0
            } else {
                count
            }
        };
        let mut list: Vec<PlaneParts> = raw
            .iter()
            .map(|plane| PlaneParts {
                trapezoids: plane[6],
                trapezoid_count: count(plane[6], plane[5], MAX_TRAPEZOIDS),
                first: 0,
                portals: plane[16],
                portal_count: count(plane[16], plane[15], MAX_PORTALS),
            })
            .collect();
        let total: usize = list.iter().map(|plane| plane.trapezoid_count).sum();
        if total == 0 || total > MAX_TRAPEZOIDS {
            return Err(unknown_ground(format!("{total} trapezoids")));
        }
        let mut portal_count = list.iter().map(|plane| plane.portal_count).sum();
        if portal_count > MAX_PORTALS {
            // As in the original, the planes are not joined then, and the ground still counts as complete
            portal_count = 0;
            for plane in &mut list {
                plane.portal_count = 0;
            }
        }
        Ok(Self { list, portal_count })
    }
}

impl PlaneParts {
    /// Place of the trapezoid at this address among those of all planes, if it is one of this plane.
    // Utils-Pathing.au3: PathingTrapezoidIndex
    fn index(&self, address: u32) -> Option<usize> {
        let size = size_of::<RawTrapezoid>();
        let index = place_in(address, self.trapezoids, size, self.trapezoid_count)?;
        Some(self.first + index)
    }
}

/// Which element of a list is at this address.
fn place_in(address: u32, list: u32, size: usize, count: usize) -> Option<usize> {
    let offset = address.checked_sub(list)? as usize;
    (offset.is_multiple_of(size) && offset / size < count).then_some(offset / size)
}

/// `None` for memory that cannot be read. Other errors stay errors.
fn if_readable<T>(read: MemoryResult<T>) -> MemoryResult<Option<T>> {
    match read {
        Ok(value) => Ok(Some(value)),
        Err(MemoryError::Read { .. } | MemoryError::NullPointer { .. }) => Ok(None),
        Err(error) => Err(error),
    }
}

fn unknown_ground(found: impl std::fmt::Display) -> Error {
    Error::Unreadable(format!("the walkable ground: {found}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::FakeGame;
    use gw_core::Game;

    const MAP_CONTEXT: u32 = 0x20_0000;
    const PATH_CONTEXT: u32 = 0x20_1000;
    const STATIC_DATA: u32 = 0x20_2000;
    const PLANE_LIST: u32 = 0x20_3000;
    const PROPS_CONTEXT: u32 = 0x20_4000;
    const PROP_LIST: u32 = 0x20_5000;
    const STREET: u32 = 0x21_0000;
    const BRIDGE: u32 = 0x22_0000;
    const PORTALS: [u32; 2] = [0x23_0000, 0x24_0000];
    const ALONG: [u32; 2] = [0x25_0000, 0x26_0000];

    fn bytes(numbers: &[u32]) -> Vec<u8> {
        numbers.iter().flat_map(|n| n.to_le_bytes()).collect()
    }

    fn trapezoid(neighbours: [u32; 4], coordinates: [f32; 6]) -> Vec<u32> {
        let mut raw = vec![0xEEEE];
        raw.extend(neighbours);
        raw.push(0xEEEE);
        raw.extend(coordinates.map(f32::to_bits));
        raw
    }

    fn plane(trapezoids: (u32, u32), portals: (u32, u32)) -> Vec<u32> {
        let mut raw = vec![0xEEEE; 21];
        // 0x14, 0x18, 0x3C, 0x40
        (raw[5], raw[6]) = trapezoids;
        (raw[15], raw[16]) = portals;
        raw
    }

    /// Three trapezoids of a street one above the other, and a bridge joined to the topmost by a portal.
    fn game() -> FakeGame {
        let game = FakeGame::new();
        game.add(MAP_CONTEXT, &[0; 0x80]);
        game.add(PATH_CONTEXT, &bytes(&[STATIC_DATA, 0, 0xEEEE, 0]));
        game.add(STATIC_DATA, &[0; 0x24]);
        game.set(FakeGame::GAME_CONTEXT + 0x14, MAP_CONTEXT);
        game.set(MAP_CONTEXT + 0x74, PATH_CONTEXT);
        game.set(STATIC_DATA + 0x18, PLANE_LIST);
        game.set(STATIC_DATA + 0x20, 2);

        let planes = [
            plane((3, STREET), (1, PORTALS[0])),
            plane((1, BRIDGE), (1, PORTALS[1])),
        ];
        game.add(PLANE_LIST, &bytes(&planes.concat()));
        let (one, two, three) = (STREET, STREET + 0x30, STREET + 0x60);
        let street = [
            trapezoid([two, 0, 0, 0], [10.0, 20.0, 5.0, 11.0, 21.0, -5.0]),
            // Not an address of this plane, and one between two trapezoids
            trapezoid([three, BRIDGE, one, 0], [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]),
            trapezoid([0, 0, two, one + 8], [0.0; 6]),
        ];
        game.add(STREET, &bytes(&street.concat()));
        game.add(BRIDGE, &bytes(&trapezoid([0; 4], [7.0; 6])));
        // Own plane in the lower half, the other in the upper
        let to_bridge = [0x0001_0000, 0, PORTALS[1], 2, ALONG[0]];
        let to_street = [0x0000_0001, 0, PORTALS[0], 1, ALONG[1]];
        game.add(PORTALS[0], &bytes(&to_bridge));
        game.add(PORTALS[1], &bytes(&to_street));
        game.add(ALONG[0], &bytes(&[three, 0x1234]));
        game.add(ALONG[1], &bytes(&[BRIDGE]));
        game
    }

    fn read(game: &FakeGame) -> Walkable {
        game.client().walkable().unwrap()
    }

    #[test]
    fn planes_are_read_and_joined_by_portals() {
        let walkable = read(&game());
        let planes: Vec<u32> = walkable.trapezoids.iter().map(|t| t.plane).collect();
        assert_eq!(planes, [0, 0, 0, 1]);
        let first = Trapezoid {
            plane: 0,
            top: Edge {
                y: 5.0,
                left: 10.0,
                right: 20.0,
            },
            bottom: Edge {
                y: -5.0,
                left: 11.0,
                right: 21.0,
            },
        };
        assert_eq!(walkable.trapezoids[0], first);
        // Each pair once, also that through the two portals
        assert_eq!(walkable.links, [(0, 1), (1, 2), (2, 3)]);
        assert!(walkable.complete);
        assert_eq!(walkable.exits, None);
    }

    #[test]
    fn a_closed_portal_joins_nothing_and_the_ground_is_not_complete() {
        let game = game();
        game.set(PORTALS[0] + 4, 0x4);
        let walkable = read(&game);
        assert_eq!(walkable.links, [(0, 1), (1, 2)]);
        assert!(!walkable.complete);
    }

    #[test]
    fn a_plane_that_cannot_be_read_is_left_out() {
        let game = game();
        // The street lies where nothing can be read
        game.set(PLANE_LIST + 0x18, 0x2F_0000);
        let walkable = read(&game);
        assert_eq!(walkable.trapezoids.len(), 1);
        assert_eq!(walkable.trapezoids[0].plane, 1);
        assert_eq!(walkable.links, []);
        assert!(!walkable.complete);
    }

    #[test]
    fn counts_that_make_no_sense_are_errors() {
        for count in [0, 513, 0xFFFF_FFFF] {
            let game = game();
            game.set(STATIC_DATA + 0x20, count);
            assert!(game.client().walkable().unwrap_err().is_passing());
            assert!(game.client().walkable_mark().unwrap_err().is_passing());
        }
        // No plane has trapezoids
        let game = game();
        game.set(PLANE_LIST + 0x14, 200_001);
        game.set(PLANE_LIST + 84 + 0x18, 0);
        assert!(game.client().walkable().unwrap_err().is_passing());
    }

    #[test]
    fn nonsense_in_one_part_does_not_spoil_the_others() {
        // Trapezoids of one plane
        let nonsense = game();
        nonsense.set(PLANE_LIST + 0x14, 0xFFFF_FFFF);
        assert_eq!(read(&nonsense).trapezoids.len(), 1);
        // Portals of one plane, the length of a list, a plane that is not there, a pair between two portals
        for (address, value) in [
            (PLANE_LIST + 0x3C, 50_001),
            (PORTALS[0] + 0xC, 5_001),
            (PORTALS[0], 0x0002_0000),
            (PORTALS[0] + 8, PORTALS[1] + 4),
        ] {
            let game = game();
            game.set(address, value);
            let walkable = read(&game);
            assert_eq!(walkable.trapezoids.len(), 4, "{address:#x}");
            assert_eq!(walkable.links[..2], [(0, 1), (1, 2)], "{address:#x}");
        }
    }

    #[test]
    fn the_mark_changes_with_the_ground_and_the_map() {
        let game = game();
        let mark = game.client().walkable_mark().unwrap();
        assert_eq!(game.client().walkable_mark().unwrap(), mark);
        // The number and place of trapezoids and portals of the second plane, and the map
        for address in [0x14, 0x18, 0x3C, 0x40].map(|offset| PLANE_LIST + 84 + offset) {
            game.set(address, 77);
            let changed = game.client().walkable_mark().unwrap();
            assert_ne!(changed, mark, "{address:#x}");
            // Back again, so that each counts alone
            let before = [1, BRIDGE, 1, PORTALS[1]];
            let offsets = [0x14, 0x18, 0x3C, 0x40];
            for (offset, value) in offsets.into_iter().zip(before) {
                game.set(PLANE_LIST + 84 + offset, value);
            }
        }
        assert_eq!(game.client().walkable_mark().unwrap(), mark);
        game.set(FakeGame::INSTANCE_INFO + 4, 0);
        assert_ne!(game.client().walkable_mark().unwrap(), mark);
    }

    #[test]
    fn the_ground_of_the_old_map_is_not_shown_while_loading() {
        let game = game();
        game.set(FakeGame::INSTANCE_INFO + 4, 2);
        assert_eq!(game.client().walkable(), Err(Error::NotLoaded));
        assert_eq!(game.client().walkable_mark(), Err(Error::NotLoaded));
    }

    #[test]
    fn a_plane_is_closed_while_its_first_bit_is_set() {
        const STATES: u32 = 0x27_0000;
        let game = game();
        let closed = || game.client().closed_planes();
        assert_eq!(closed(), Ok(vec![]));
        game.add(STATES, &bytes(&[0, 1, 2, 3]));
        game.set(PATH_CONTEXT + 4, STATES);
        game.set(PATH_CONTEXT + 0xC, 4);
        assert_eq!(closed(), Ok(vec![1, 3]));
        game.set(STATES + 4, 0);
        assert_eq!(closed(), Ok(vec![3]));
        // No such number of planes, and a list that is not there
        game.set(PATH_CONTEXT + 0xC, 513);
        assert!(closed().unwrap_err().is_passing());
        game.set(PATH_CONTEXT + 0xC, 4);
        game.set(PATH_CONTEXT + 4, 0);
        assert!(closed().unwrap_err().is_passing());
        game.set(FakeGame::INSTANCE_INFO + 4, 2);
        assert_eq!(closed(), Err(Error::NotLoaded));
    }

    /// Things on the map by the name of their model: each thing is at (its number, 5).
    fn add_props(game: &FakeGame, names: &[[u16; 4]]) {
        game.add(PROPS_CONTEXT, &[0; 0x1A0]);
        game.set(MAP_CONTEXT + 0x7C, PROPS_CONTEXT);
        game.set(PROPS_CONTEXT + 0x194, PROP_LIST);
        // An empty place at the end
        game.set(PROPS_CONTEXT + 0x19C, names.len() as u32 + 1);
        let mut list = Vec::new();
        for (number, name) in (0..).zip(names) {
            let at = 0x30_0000 + 0x1000 * number;
            let mut prop = vec![0; 22];
            prop[8] = (number as f32).to_bits();
            prop[9] = 5f32.to_bits();
            prop[21] = at + 0x100;
            game.add(at, &bytes(&prop));
            game.add(at + 0x100, &bytes(&[0, at + 0x200]));
            let name: Vec<u8> = name.iter().flat_map(|c| c.to_le_bytes()).collect();
            game.add(at + 0x200, &name);
            list.push(at);
        }
        list.push(0);
        game.add(PROP_LIST, &bytes(&list));
    }

    #[test]
    fn exits_are_known_by_their_model() {
        let game = game();
        // a - 0xFF00FF + b * 0xFF00: 0xA825 for the first and 0x4E6B2 for the second. The third is one more than the first
        add_props(
            &game,
            &[
                [0xA924, 0x100, 0, 0],
                [0xEBB1, 0x104, 0x100, 0],
                [0xA925, 0x100, 0, 0],
                // Not the name of a file
                [0xA924, 0x100, 0x100, 1],
            ],
        );
        let exits = vec![Position::new(0.0, 5.0), Position::new(1.0, 5.0)];
        assert_eq!(read(&game).exits, Some(exits));

        // One thing that cannot be read does not hide the others
        game.set(PROP_LIST, 0x3F_0000);
        assert_eq!(read(&game).exits, Some(vec![Position::new(1.0, 5.0)]));
        game.set(PROPS_CONTEXT + 0x19C, 100_001);
        assert_eq!(read(&game).exits, None);
    }
}
