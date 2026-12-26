//! The exits of a simulated map, and where a party stands that comes in through one.

use gw_core::{MapId, Position, Trapezoid, Walkable};
use gw_data::connections;
use gw_sim::{Map, Scenario};

use super::shrines::{distance, reached};

/// A party that comes in stands about this far from the exit that leads back: 9 of 21 recorded ones began 684 to 899 from one.
const COMES_IN: f32 = 700.0;
/// Exits closer than this to each other are the same one.
const SAME: f32 = 100.0;
/// So many directions are tried from an exit.
const DIRECTIONS: usize = 32;

/// An exit, and the map behind it with the place there. Without one nobody knows where it leads.
pub struct Portal {
    pub at: Position,
    /// Where the party is taken.
    begins: Position,
    leads: Option<(MapId, Position)>,
}

/// `on_map` are those of the ground. Not all of them are known to lead somewhere: some may only open for a quest or a mission.
pub fn of_map(map: MapId, on_map: &[(i32, i32)]) -> Vec<Portal> {
    let known = connections::exits(map).map(|exit| Portal {
        at: exit.at,
        begins: exit.begins(),
        leads: Some((exit.to, exit.arrive)),
    });
    let mut portals: Vec<_> = known.collect();
    for (x, y) in on_map {
        let at = Position::new(*x as f32, *y as f32);
        if portals.iter().all(|known| known.at.distance_to(at) >= SAME) {
            portals.push(Portal {
                at,
                begins: at,
                leads: None,
            });
        }
    }
    portals
}

pub fn put(portals: &[Portal], map: Map) -> Map {
    portals.iter().fold(map, |map, portal| match portal.leads {
        Some((to, arrive)) => map.early_exit(portal.at, portal.begins, to, arrive),
        None => map.closed_exit(portal.at),
    })
}

/// The maps behind the portals. Whoever gets there has left the simulated one, so nothing is on them.
pub fn behind(portals: &[Portal], scenario: Scenario) -> Scenario {
    let leads = portals.iter().filter_map(|portal| portal.leads);
    leads.fold(scenario, |scenario, (to, arrive)| {
        scenario.map(Map::explorable(to, arrive))
    })
}

/// Where a party stands that comes in through this exit: in the middle of the ground around it, on the side of the map. The exit
/// itself if no ground is there.
pub fn comes_in(exit: Position, ground: &Walkable) -> Position {
    let pieces = reached(ground, &[], exit);
    let pieces: Vec<_> = pieces.iter().map(|it| &ground.trapezoids[*it]).collect();
    let around: Vec<_> = (0..DIRECTIONS)
        .map(|number| {
            let turn = number as f32 / DIRECTIONS as f32 * std::f32::consts::TAU;
            let (x, y) = (turn.cos() * COMES_IN, turn.sin() * COMES_IN);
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
