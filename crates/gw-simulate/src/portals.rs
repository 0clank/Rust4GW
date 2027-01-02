//! The exits of a simulated map, and where a party stands that comes in through one.

use gw_core::{MapId, Position, Trapezoid, Walkable, math};
use gw_data::connections;
use gw_engine::pathing::WalkMap;
use gw_sim::{Map, Scenario};

use super::shrines::{distance, reached};

/// A party that comes in stands about this far from the exit that leads back: 9 of 21 recorded ones began 684 to 899 from one.
const COMES_IN: f32 = 700.0;
/// Exits closer than this to each other are the same one.
const SAME: f32 = 100.0;
/// So many directions are tried from an exit.
const DIRECTIONS: usize = 32;
/// So many squares around a foe the ground is looked for that one walks on to get to it.
const BESIDE_FOE: u32 = 2;

/// An exit, and the map behind it with the place there. Without one nobody knows where it leads.
pub struct Portal {
    pub at: Position,
    /// Where the party is taken.
    begins: Position,
    leads: Option<(MapId, Position)>,
    /// Whether the client tells of it.
    is_marked: bool,
}

impl Portal {
    pub fn leads_to(&self) -> Option<MapId> {
        self.leads.map(|(map, _)| map)
    }
}

/// `on_map` are those of the ground. Not all of them are known to lead somewhere: some may only open for a quest or a mission. Those
/// without a portal are not on the ground, but take the party all the same.
pub fn of_map(map: MapId, on_map: &[(i32, i32)]) -> Vec<Portal> {
    let known = connections::exits(map).map(|exit| Portal {
        at: exit.at,
        begins: exit.begins(),
        leads: Some((exit.to, exit.arrive)),
        is_marked: true,
    });
    let unmarked = connections::unmarked_exits(map).map(|exit| Portal {
        at: exit.at,
        begins: exit.at,
        leads: Some((exit.to, exit.arrive)),
        is_marked: false,
    });
    let mut portals: Vec<_> = known.chain(unmarked).collect();
    for (x, y) in on_map {
        let at = Position::new(*x as f32, *y as f32);
        if portals.iter().all(|known| known.at.distance_to(at) >= SAME) {
            portals.push(Portal {
                at,
                begins: at,
                leads: None,
                is_marked: true,
            });
        }
    }
    portals
}

/// What the bot gets to on a map: nothing behind an exit or a closed door. The ground can go on behind an exit, up to one of the
/// map next to it, and the bot stays away from exits.
pub struct Reach {
    map: WalkMap,
    /// So many squares around a place that is beside an exit the ground is looked for that is open.
    around: u32,
}

impl Reach {
    pub fn new(ground: &Walkable, portals: &[Portal], closed: &[u32]) -> Self {
        let mut walkable = ground.clone();
        let exits = portals.iter().flat_map(|it| [it.at, it.begins]);
        walkable.exits = Some(exits.collect());
        let mut map = WalkMap::new(&walkable);
        map.set_closed_planes(closed);
        let around = (COMES_IN / map.square_size()) as u32;
        Self { map, around }
    }

    /// Whether the bot gets from a place to those that are at most so many squares from the ground. Nowhere if the place is not
    /// on the ground.
    fn gets_from(&mut self, place: Position, beside: u32) -> impl Fn(Position) -> bool + '_ {
        // Who comes in begins too close to the exit, and walks away from it first
        self.map.open_way_out(place, None, self.around);
        let map = &self.map;
        let start = map.nearest_walkable(place, None, self.around);
        let search = start.map(|start| map.search_from(start));
        move |to| {
            let cell = map.nearest_walkable(to, None, beside);
            let search = search.as_ref();
            cell.is_some_and(|cell| search.is_some_and(|it| it.is_reached(cell)))
        }
    }

    /// Those of some places beside the ground or an exit that the bot gets to.
    pub fn of(&mut self, places: &[Position], start: Position) -> Vec<Position> {
        let gets_to = self.gets_from(start, self.around);
        places.iter().copied().filter(|to| gets_to(*to)).collect()
    }
}

/// The way in from which the bot gets to most of the foes, and the first of those that are equally good. Behind some there is only a
/// small part of the map.
pub fn best_way_in(ways: &[Position], foes: &[Position], reach: &mut Reach) -> Option<Position> {
    let mut gets_to = |way: &Position| {
        let gets_to = reach.gets_from(*way, BESIDE_FOE);
        foes.iter().filter(|foe| gets_to(**foe)).count()
    };
    let ways = ways.iter().rev().map(|way| (gets_to(way), *way));
    ways.max_by_key(|(foes, _)| *foes).map(|(_, way)| way)
}

/// Whoever goes to one of these maps comes in there as [`comes_in`] says, and not in the middle of the exit that leads back.
/// `ways_in` are the exits of a map, each with that place.
pub fn arrive_at(portals: &mut [Portal], map: MapId, ways_in: &[(Position, Position)]) {
    for (to, arrive) in portals.iter_mut().filter_map(|it| it.leads.as_mut()) {
        let way_in = ways_in.iter().find(|(exit, _)| exit == arrive);
        if let (true, Some((_, place))) = (*to == map, way_in) {
            *arrive = *place;
        }
    }
}

pub fn put(portals: &[Portal], map: Map) -> Map {
    portals.iter().fold(map, |map, portal| match portal.leads {
        Some((to, arrive)) if !portal.is_marked => map.unmarked_exit(portal.at, to, arrive),
        Some((to, arrive)) => map.early_exit(portal.at, portal.begins, to, arrive),
        None => map.closed_exit(portal.at),
    })
}

/// The maps behind the portals, without those that are simulated themselves. Whoever gets there has left the run, so nothing is on them.
pub fn behind(portals: &[Portal], simulated: &[MapId], scenario: Scenario) -> Scenario {
    let leads = portals.iter().filter_map(|portal| portal.leads);
    let leads = leads.filter(|(to, _)| !simulated.contains(to));
    leads.fold(scenario, |scenario, (to, arrive)| {
        scenario.map(Map::explorable(to, arrive))
    })
}

/// Where a party stands that comes in through this exit: in the middle of the ground around it, on the side of the map. The exit
/// itself if no ground is there.
pub fn comes_in(exit: Position, ground: &Walkable) -> Position {
    let pieces = reached(ground, exit);
    let pieces: Vec<_> = pieces.iter().map(|it| &ground.trapezoids[*it]).collect();
    let around: Vec<_> = (0..DIRECTIONS)
        .map(|number| {
            let turn = number as f32 / DIRECTIONS as f32 * std::f32::consts::TAU;
            let (x, y) = (math::cos(turn) * COMES_IN, math::sin(turn) * COMES_IN);
            Position::new(exit.x + x, exit.y + y)
        })
        .collect();
    let is_ground = |at: &Position| pieces.iter().any(|piece| distance(piece, *at) == 0.0);
    let is_ground: Vec<_> = around.iter().map(is_ground).collect();
    // The ground can go on behind the exit, as on Wajjun Bazaar, and an exit is at the edge of its map
    let middle = middle(&pieces);
    let far = |number: usize| around[number].distance_to(middle);
    let nearest = (0..DIRECTIONS).filter(|number| is_ground[*number]);
    let Some(nearest) = nearest.min_by(|one, other| far(*one).total_cmp(&far(*other))) else {
        return exit;
    };
    let round = DIRECTIONS as i32;
    let turned = |by: i32| (nearest as i32 + by).rem_euclid(round) as usize;
    let row = |step: i32| {
        (1..round)
            .take_while(|it| is_ground[turned(it * step)])
            .count() as i32
    };
    let (after, before) = (row(1), row(-1));
    // With ground all around, there is no middle
    let by = if after == round - 1 {
        0
    } else {
        (after - before) / 2
    };
    around[turned(by)]
}

/// The middle of all ground, where larger pieces count for more.
fn middle(pieces: &[&Trapezoid]) -> Position {
    let (mut x, mut y, mut all) = (0.0, 0.0, 0.0);
    for piece in pieces {
        let (top, bottom) = (piece.top, piece.bottom);
        let width = (top.right - top.left + bottom.right - bottom.left) / 2.0;
        let size = f64::from((width * (top.y - bottom.y)).abs());
        x += size * f64::from(top.left + top.right + bottom.left + bottom.right) / 4.0;
        y += size * f64::from(top.y + bottom.y) / 2.0;
        all += size;
    }
    if all == 0.0 {
        return Position::default();
    }
    Position::new((x / all) as f32, (y / all) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gw_core::Edge;

    fn field(left: f32, right: f32) -> Walkable {
        let edge = |y| Edge { y, left, right };
        Walkable {
            trapezoids: vec![Trapezoid {
                plane: 0,
                top: edge(1_000.0),
                bottom: edge(-1_000.0),
            }],
            links: Vec::new(),
            exits: None,
            complete: true,
        }
    }

    #[test]
    fn a_party_comes_in_on_the_ground_before_the_exit() {
        // The exit is at the western edge of the field
        let place = comes_in(Position::new(0.0, 0.0), &field(0.0, 5_000.0));
        assert!(
            place.distance_to(Position::new(700.0, 0.0)) < 150.0,
            "{place:?}"
        );
        // At the eastern edge the row of directions does not go over the first one
        let place = comes_in(Position::new(5_000.0, 0.0), &field(0.0, 5_000.0));
        assert!(
            place.distance_to(Position::new(4_300.0, 0.0)) < 150.0,
            "{place:?}"
        );
        // Behind this exit the ground goes on, but the map is in the east
        let place = comes_in(Position::new(1_000.0, 0.0), &field(0.0, 9_000.0));
        assert!(place.x > 1_600.0, "{place:?}");
        // No ground is that far away
        let exit = Position::new(100.0, 0.0);
        let mut small = field(0.0, 200.0);
        small.trapezoids[0].top.y = 200.0;
        small.trapezoids[0].bottom.y = -200.0;
        assert_eq!(comes_in(exit, &small), exit);
    }

    /// On Silent Surf the ground goes on behind the exit to Seafarer's Rest, up to an exit of Seafarer's Rest. A simulated party that
    /// came in there met nobody.
    #[test]
    fn a_party_comes_in_where_it_gets_to_most_of_the_foes() {
        let ground = field(0.0, 10_000.0);
        // Two beside each other close the whole width
        let exits = [(500, 0), (4_000, 500), (4_000, -500), (9_500, 0)];
        let portals = of_map(MapId(0), &exits);
        let [behind, west, east] = [1_200.0, 4_700.0, 8_800.0].map(|x| Position::new(x, 0.0));
        let foes = [1_800.0, 6_000.0, 7_000.0].map(|x| Position::new(x, 0.0));
        let best = |ways: &[Position]| {
            let mut reach = Reach::new(&ground, &portals, &[]);
            best_way_in(ways, &foes, &mut reach)
        };
        assert_eq!(best(&[behind, east, west]), Some(east));
        assert_eq!(best(&[behind, west, east]), Some(west));
        assert_eq!(best(&[]), None);
        // A door closes the way as well
        let mut ground = field(0.0, 7_800.0);
        let mut door = field(7_800.0, 8_000.0).trapezoids.remove(0);
        door.plane = 3;
        let right = field(8_000.0, 10_000.0).trapezoids.remove(0);
        ground.trapezoids.extend([door, right]);
        ground.links = vec![(0, 1), (1, 2)];
        let best = |closed: &[u32]| {
            let mut reach = Reach::new(&ground, &portals, closed);
            best_way_in(&[east, west], &foes, &mut reach)
        };
        assert_eq!([best(&[]), best(&[3])], [Some(east), Some(west)]);
    }

    /// The places in the list of `gw-data` are right if the ground behind each of them can be reached only through it.
    #[test]
    fn behind_an_exit_without_a_portal_is_the_ground_of_the_outpost() {
        let home = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        // Where the recorded parties came in, beside the exit to Rhea's Crater, and the middle of Unwaking Waters
        let from = [
            (233, 225, [24_230.0, 474.0]),
            (269, 217, [2_790.0, -15_408.0]),
            (144, 224, [13_681.0, -10_380.0]),
            (227, 297, [2_200.0, 1_300.0]),
            (227, 298, [2_200.0, 1_300.0]),
        ];
        for (map, outpost, [x, y]) in from {
            let ground = gw_record::world::ground(&home, map, false).unwrap();
            let ground = ground.unwrap();
            let portals = of_map(MapId(map), &ground.exits);
            let mut walkable = crate::walkable(&ground);
            let mut gets_there = |without: Option<u32>| {
                let is_closed = |it: &&Portal| {
                    it.is_marked || it.leads.is_none_or(|(to, _)| Some(to.0) != without)
                };
                let closed = portals.iter().filter(is_closed);
                walkable.exits = Some(closed.map(|it| it.at).collect());
                let map = WalkMap::new(&walkable);
                let near = |at| map.nearest_walkable(at, None, 9).unwrap();
                let mut leads = portals.iter().filter_map(|it| it.leads);
                let (_, there) = leads.find(|(to, _)| to.0 == outpost).unwrap();
                let search = map.search_from(near(Position::new(x, y)));
                search.is_reached(near(there))
            };
            assert!(gets_there(Some(outpost)), "{map} to {outpost}");
            assert!(!gets_there(None), "{map} to {outpost}");
        }
    }

    #[test]
    fn exits_of_the_ground_that_lead_nowhere_known_are_there_too() {
        // Panjiang Peninsula, see connections.txt. Its third exit has no other side there
        let known: Vec<_> = connections::exits(MapId(235)).map(|exit| exit.at).collect();
        assert_eq!(known.len(), 2);
        let on_map = known.iter().map(|at| (at.x as i32, at.y as i32));
        let on_map: Vec<_> = on_map.chain([(16_741, 20_504)]).collect();
        let portals = of_map(MapId(235), &on_map);
        let closed: Vec<_> = portals.iter().filter(|it| it.leads.is_none()).collect();
        assert_eq!(portals.len(), 3);
        assert_eq!(closed.len(), 1);
        assert_eq!(closed[0].at, Position::new(16_741.0, 20_504.0));
    }
}
