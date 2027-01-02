//! Finding ways on small maps. Squares are 200 wide, so the center of the first is at (100, 100).

// The rule against `unwrap` is for bots, and its exception does not reach the helpers of a test file
#![allow(clippy::unwrap_used)]

mod common;

use std::ops::RangeInclusive;

use common::*;
use gw_core::*;
use gw_engine::pathing::*;
use gw_sim::*;

fn map(ground: &Ground) -> WalkMap {
    WalkMap::new(&ground.walkable())
}

fn with_exits(ground: &Ground, exits: &[Position]) -> WalkMap {
    WalkMap::new(&Walkable {
        exits: Some(exits.to_vec()),
        ..ground.walkable()
    })
}

fn cell(map: &WalkMap, x: f32, y: f32, plane: u32) -> CellId {
    map.cell_at(at(x, y), plane).unwrap()
}

/// Length of the way between two points on the first plane: 200 to a square beside, and 280 to one at a corner.
fn length(map: &WalkMap, from: Position, to: Position) -> Option<f32> {
    let search = map.search_from(map.cell_at(from, 0)?);
    search.length_to(map.cell_at(to, 0)?).map(f32::round)
}

fn point(x: f32, y: f32, plane: u32) -> Waypoint {
    Waypoint {
        position: at(x, y),
        plane,
    }
}

/// Whether the straight legs of a way never leave the drawn ground.
fn stays_on(lines: &[&str], from: Position, way: &[Waypoint]) -> bool {
    let is_ground = |x: f32, y: f32| {
        let line = lines[lines.len() - 1 - (y / 200.0) as usize].as_bytes();
        line[(x / 200.0) as usize] == b'#'
    };
    let mut from = from;
    way.iter().all(|to| {
        let (start, to) = (from, to.position);
        from = to;
        (0..=100).all(|step| {
            let part = step as f32 / 100.0;
            is_ground(
                start.x + (to.x - start.x) * part,
                start.y + (to.y - start.y) * part,
            )
        })
    })
}

#[test]
fn a_way_goes_around_a_wall() {
    let lines = ["#######", "###.###", "###.###", "###.###"];
    let map = map(&Ground::drawn(&lines));
    let from = at(300.0, 100.0);
    let search = map.search_from(cell(&map, from.x, from.y, 0));
    let to = cell(&map, 1_100.0, 100.0, 0);
    // Up to the opening are 3 squares and 1 to the side, one of them across a corner. The same down again, and 2 to the right in
    // between. The corners of the wall cannot be cut
    let up = 2.0 * 200.0 + 280.0;
    assert_eq!(
        length(&map, from, at(1_100.0, 100.0)),
        Some(2.0 * up + 400.0)
    );
    let way = map.way_to(&search, to);
    assert!(stays_on(&lines, from, &way), "{way:?}");
    assert_eq!(way.last(), Some(&point(1_100.0, 100.0, 0)));
    // Few legs, not one for each square
    assert!(way.len() <= 4, "{way:?}");
}

#[test]
fn ways_keep_off_walls() {
    let map = map(&Ground::drawn(&["#########"; 5]));
    // A step costs its length times what both cells cost: 4 at the wall, 2 in the next row and 1 in the middle. The 8 steps along
    // the lower wall cost 8 * 200 * 8 = 12800. Through the middle it is 280 * (6 + 3 + 3 + 6) + 4 * 200 * 2 = 6640
    let (from, to) = (at(100.0, 100.0), at(1_700.0, 100.0));
    assert_eq!(length(&map, from, to), Some(4.0 * 280.0 + 4.0 * 200.0));
}

#[test]
fn a_way_across_open_ground_is_straight() {
    let map = map(&Ground::drawn(&["###############"; 15]));
    let (from, to) = (at(900.0, 900.0), at(2_100.0, 2_100.0));
    // 6 squares, each across a corner. Around the corners it would be 12
    assert_eq!(length(&map, from, to), Some(6.0 * 280.0));
    let search = map.search_from(cell(&map, from.x, from.y, 0));
    let way = map.way_to(&search, cell(&map, to.x, to.y, 0));
    assert_eq!(way, [point(2_100.0, 2_100.0, 0)]);
}

/// Two banks with a street between them, and a bridge from bank to bank.
fn bridge() -> Ground {
    Ground::drawn(&["#######", ".......", "#######", ".......", "#######"])
        .plane(&[".......", "...#...", "...#...", "...#...", "......."])
}

fn joined_bridge() -> Ground {
    bridge()
        .joined((0, at(700.0, 150.0)), (1, at(700.0, 250.0)))
        .joined((0, at(700.0, 850.0)), (1, at(700.0, 750.0)))
}

#[test]
fn a_way_leads_over_a_bridge_or_under_it() {
    let map = map(&joined_bridge());
    let search = map.search_from(cell(&map, 700.0, 100.0, 0));
    let way = map.way_to(&search, cell(&map, 700.0, 900.0, 0));
    let over = [
        point(700.0, 300.0, 1),
        point(700.0, 700.0, 1),
        point(700.0, 900.0, 0),
    ];
    assert_eq!(way, over);
    // On the bridge, but not on the street below
    assert!(search.is_reached(cell(&map, 700.0, 500.0, 1)));
    assert!(!search.is_reached(cell(&map, 700.0, 500.0, 0)));

    let search = map.search_from(cell(&map, 100.0, 500.0, 0));
    let way = map.way_to(&search, cell(&map, 1_300.0, 500.0, 0));
    assert_eq!(way, [point(1_300.0, 500.0, 0)]);
}

#[test]
fn planes_without_a_portal_are_not_joined() {
    let map = map(&bridge());
    let search = map.search_from(cell(&map, 700.0, 100.0, 0));
    assert!(!search.is_reached(cell(&map, 700.0, 300.0, 1)));
    let north = cell(&map, 700.0, 900.0, 0);
    assert_eq!(search.length_to(north), None);
    assert_eq!(map.way_to(&search, north), []);
}

#[test]
fn planes_over_each_other_are_joined_only_near_their_portal() {
    // Both go up from y = 0 to 1200, and the portal is in the lowest square
    let ground = Ground::drawn(&["#"; 6]).plane(&["#"; 6]);
    let map = map(&ground.joined((0, at(100.0, 100.0)), (1, at(100.0, 100.0))));
    let search = map.search_from(cell(&map, 100.0, 1_100.0, 0));
    // The portal reaches half a square further, so one gets to the other plane between the second and the third square: 3 down
    // to the third, 1 to the second of the other plane, 4 up
    let above = cell(&map, 100.0, 1_100.0, 1);
    assert_eq!(search.length_to(above), Some(8.0 * 200.0));
}

#[test]
fn a_search_of_another_map_gives_a_useless_way_but_no_crash() {
    let big = map(&Ground::drawn(&["#######"; 7]));
    let far = cell(&big, 1_300.0, 1_300.0, 0);
    let search = big.search_from(cell(&big, 100.0, 100.0, 0));
    let mut small = map(&Ground::drawn(&["#"]));
    small.way_to(&search, far);
    small.block(far);
    assert!(small.search_from(far).reached().is_empty());
}

/// Two rooms of 3 by 3 squares, 400 apart.
fn rooms() -> Ground {
    Ground::drawn(&["###", "###", "###", "...", "...", "###", "###", "###"])
}

#[test]
fn a_passage_narrower_than_a_square_is_found() {
    // Its squares have their centers at x = 500
    let edge = |y| Edge {
        y,
        left: 410.0,
        right: 450.0,
    };
    let passage = Trapezoid {
        plane: 0,
        top: edge(1_000.0),
        bottom: edge(600.0),
    };
    let map = map(&rooms().trapezoid(passage));
    let (from, to) = (at(500.0, 500.0), at(500.0, 1_100.0));
    assert!(length(&map, from, to).is_some());
    // One walks to the middle of the passage, not into the wall
    let search = map.search_from(cell(&map, 500.0, 500.0, 0));
    let way = map.way_to(&search, cell(&map, 500.0, 900.0, 0));
    assert_eq!(way.last(), Some(&point(430.0, 900.0, 0)));
}

/// The roots of the western tree in The Eternal Grove around 7136, 7510. The bot was to wait at 7100, 7600, where no ground is. It went to a
/// point exactly between two pieces of the roots, and the player ran through that and back again for minutes.
#[test]
fn a_way_does_not_end_where_two_pieces_of_the_ground_meet() {
    let edge = |y: f32, left: f32, right: f32| Edge { y, left, right };
    // So that the squares lie as in the game
    let corner = (
        edge(7_240.0, 6_440.0, 6_640.0),
        edge(7_040.0, 6_440.0, 6_640.0),
    );
    let roots = [
        (
            edge(7_547.0, 6_788.0, 7_092.0),
            edge(7_539.0, 6_775.0, 7_103.0),
        ),
        (
            edge(7_539.0, 6_775.0, 7_103.0),
            edge(7_522.0, 6_764.0, 7_127.0),
        ),
        (
            edge(7_522.0, 6_764.0, 7_127.0),
            edge(7_510.0, 6_757.0, 7_176.0),
        ),
        (
            edge(7_510.0, 6_757.0, 7_333.0),
            edge(7_494.0, 6_747.0, 7_332.0),
        ),
        (
            edge(7_494.0, 6_747.0, 7_332.0),
            edge(7_440.0, 6_594.0, 7_331.0),
        ),
    ];
    let pieces = std::iter::once(&corner).chain(&roots);
    let ground = pieces.fold(Ground::drawn(&[]), |ground, &(top, bottom)| {
        ground.trapezoid(Trapezoid {
            plane: 1,
            top,
            bottom,
        })
    });
    let map = map(&ground);
    let start = map
        .nearest_walkable(at(6_900.0, 7_470.0), Some(1), 1)
        .unwrap();
    let end = map.nearest_walkable(at(7_100.0, 7_600.0), None, 1).unwrap();
    let way = map.way_to(&map.search_from(start), end);
    let to = way.last().unwrap().position;
    assert!(to.distance_to(at(7_140.0, 7_540.0)) < 60.0, "{to:?}");
    for (top, bottom) in &roots {
        assert!(
            (to.y - top.y).abs() >= 5.0 && (to.y - bottom.y).abs() >= 5.0,
            "{to:?}"
        );
    }
}

/// On the way to the Phoenix of Nahpui Quarter is a bridge 150 wide, and the way around it is 30,000 long.
#[test]
fn a_narrow_passage_is_used_if_the_way_around_it_is_long() {
    let between_rooms = |corridor: usize| {
        let wide = "#".repeat(3 + corridor);
        let room = format!("###{}#", ".".repeat(corridor - 1));
        let wall = format!("...{}#", ".".repeat(corridor - 1));
        let lines = [&wide, &room, &wall, &wall, &room, &wide].map(String::as_str);
        // The centers of its squares are at x = 500
        let edge = |y| Edge {
            y,
            left: 410.0,
            right: 450.0,
        };
        let passage = Trapezoid {
            plane: 0,
            top: edge(800.0),
            bottom: edge(400.0),
        };
        let map = map(&Ground::drawn(&lines).trapezoid(passage));
        length(&map, at(500.0, 300.0), at(500.0, 900.0)).unwrap()
    };
    assert!(between_rooms(14) < 1_000.0);
    // 5 squares to the right, 5 up and 5 back. For so little it is not worth a cell at a wall
    assert!(between_rooms(5) > 2_000.0);
}

#[test]
fn squares_that_touch_only_at_their_corners_are_joined_if_the_ground_is() {
    // Goes up by one square for each square to the right
    let slope = Trapezoid {
        plane: 0,
        top: Edge {
            y: 800.0,
            left: 800.0,
            right: 960.0,
        },
        bottom: Edge {
            y: 0.0,
            left: 0.0,
            right: 160.0,
        },
    };
    let map_of_slope = map(&Ground::drawn(&[]).trapezoid(slope));
    let (from, to) = (at(100.0, 100.0), at(700.0, 700.0));
    assert_eq!(length(&map_of_slope, from, to), Some(3.0 * 280.0));

    let two_rooms = map(&Ground::drawn(&[".#", "#."]));
    assert_eq!(length(&two_rooms, from, at(300.0, 300.0)), None);
}

#[test]
fn a_real_gap_has_no_way() {
    let map = map(&rooms());
    let search = map.search_from(cell(&map, 500.0, 500.0, 0));
    let beyond = cell(&map, 500.0, 1_100.0, 0);
    assert!(!search.is_reached(beyond));
    // The room and nothing else
    assert_eq!(search.reached().len(), 9);
    // The nearest place with a way to it, 600 before the point
    let nearest = |range| map.nearest_reached(&search, at(500.0, 1_100.0), range);
    assert_eq!(nearest(601.0), map.cell_at(at(500.0, 500.0), 0));
    assert_eq!(nearest(600.0), None);
}

#[test]
fn points_off_the_ground_are_led_to_the_nearest_place() {
    let map = map(&joined_bridge());
    // In the wall between street and bank, and left of the grid
    let nearest = |x, y, plane| map.nearest_walkable(at(x, y), plane, 6);
    assert_eq!(
        nearest(150.0, 390.0, None),
        map.cell_at(at(100.0, 500.0), 0)
    );
    assert_eq!(
        nearest(-900.0, 100.0, None),
        map.cell_at(at(100.0, 100.0), 0)
    );
    // 7 squares away
    assert_eq!(nearest(-1_300.0, 100.0, None), None);

    // Over the street: on the plane asked for, on any if it is nowhere near
    assert_eq!(
        nearest(700.0, 500.0, Some(1)),
        map.cell_at(at(700.0, 500.0), 1)
    );
    assert_eq!(
        nearest(700.0, 500.0, Some(7)),
        map.cell_at(at(700.0, 500.0), 0)
    );
}

#[test]
fn exits_are_kept_away_from_until_one_is_opened() {
    let ground = Ground::drawn(&["###############"; 5]);
    let (west, east) = (at(100.0, 500.0), at(2_900.0, 500.0));
    let mut map = with_exits(&ground, &[west, east]);
    let is_open = |map: &WalkMap, x, y| map.is_walkable(cell(map, x, y, 0));
    // 800 and 1000 away
    assert!(!is_open(&map, 2_100.0, 500.0));
    assert!(is_open(&map, 1_900.0, 500.0));
    // 400 down it is only 693 to the side
    assert!(!is_open(&map, 2_300.0, 100.0));
    assert!(is_open(&map, 2_100.0, 100.0));
    let middle = cell(&map, 1_500.0, 500.0, 0);
    assert!(
        !map.search_from(middle)
            .is_reached(cell(&map, 2_900.0, 500.0, 0))
    );
    // The nearest place to the exit that one can walk to is 825 away, 800 to the side and 200 down
    let nearest = map.nearest_walkable(east, None, 6);
    assert_eq!(nearest, map.cell_at(at(2_100.0, 300.0), 0));

    // A point close to the exit is enough
    map.open_exit(at(2_900.0, 950.0));
    assert!(
        map.search_from(middle)
            .is_reached(cell(&map, 2_900.0, 500.0, 0))
    );
    assert!(!is_open(&map, 100.0, 500.0));
    assert_eq!(map.closed_exits(), [west]);
}

/// An exit in the middle of a ring, as on the way down to Unwaking Waters. The ring is 600 from it, and 848 at its corners. South of it is
/// a field of 60 squares. `spokes` is the row through the exit, and `sides` are those beside it.
fn around_an_exit(spokes: &str, sides: &str) -> WalkMap {
    let ring = "....#######";
    let field = "####################";
    let lines = [
        ring, sides, sides, spokes, sides, sides, ring, ".......#", field, field, field,
    ];
    with_exits(&Ground::drawn(&lines), &[at(1_500.0, 1_500.0)])
}

/// In the ring, north of the exit.
const CAME_IN: Position = Position::new(1_500.0, 2_100.0);

#[test]
fn whoever_comes_in_close_to_an_exit_gets_a_way_out_that_is_no_closer_to_it() {
    let sides = "....#..#..#";
    let mut map = around_an_exit(sides, sides);
    let field = cell(&map, 1_500.0, 300.0, 0);
    let gets_out = |map: &WalkMap| {
        let start = map.nearest_walkable(CAME_IN, Some(0), 6).unwrap();
        map.search_from(start).is_reached(field)
    };
    // Only the corners of the ring are far enough from the exit
    assert!(!gets_out(&map));
    assert!(map.open_way_out(CAME_IN, Some(0), 6));
    assert!(gets_out(&map));
    // The way straight through the exit is shorter
    for y in [1_100.0, 1_300.0, 1_500.0, 1_700.0, 1_900.0] {
        assert!(!map.is_walkable(cell(&map, 1_500.0, y, 0)), "{y}");
    }
    // Once is enough
    assert!(!map.open_way_out(CAME_IN, Some(0), 6));
}

#[test]
fn no_way_out_leads_past_the_exit_or_is_opened_where_there_is_one() {
    // Without the sides of the ring, all ways go through the exit
    let mut map = around_an_exit(".......#", ".......#");
    assert!(!map.open_way_out(CAME_IN, Some(0), 6));
    assert!(!map.is_walkable(cell(&map, CAME_IN.x, CAME_IN.y, 0)));

    // On an open field the nearest place that is far enough from the exit will do
    let exit = at(100.0, 500.0);
    let mut map = with_exits(&Ground::drawn(&["####################"; 5]), &[exit]);
    let came_in = at(700.0, 500.0);
    assert!(!map.open_way_out(came_in, Some(0), 6));
    assert!(!map.is_walkable(cell(&map, came_in.x, came_in.y, 0)));
}

#[test]
fn ways_keep_away_from_known_foes_if_that_is_not_much_longer() {
    // Two corridors to the same place, and the foes are in the short one
    let lines = [
        "############################",
        "############################",
        "############################",
        "############################",
        "############################",
        "#######..............#######",
        "#######..............#######",
        "############################",
        "############################",
        "############################",
        "############################",
        "############################",
    ];
    let mut map = map(&Ground::drawn(&lines));
    let (from, to) = (at(300.0, 500.0), at(5_300.0, 500.0));
    let foes = at(2_800.0, 500.0);
    let nearest = |map: &WalkMap| {
        let search = map.search_from(cell(map, from.x, from.y, 0));
        let way = map.way_to(&search, cell(map, to.x, to.y, 0));
        assert!(stays_on(&lines, from, &way), "{way:?}");
        let starts = std::iter::once(from).chain(way.iter().map(|it| it.position));
        let ends = way.iter().map(|it| it.position);
        // Both corridors run from west to east
        let middle = starts.zip(ends).map(|(a, b)| {
            let part = ((foes.x - a.x) / (b.x - a.x)).clamp(0.0, 1.0);
            at(a.x + (b.x - a.x) * part, a.y + (b.y - a.y) * part)
        });
        middle
            .map(|it| it.distance_to(foes))
            .fold(f32::INFINITY, f32::min)
    };
    assert!(nearest(&map) < 400.0);
    map.keep_away_from(&[foes], 700.0);
    assert!(nearest(&map) > 700.0);

    // With the other corridor closed there is only the way past them
    for row in [1_500.0, 1_700.0, 1_900.0, 2_100.0, 2_300.0] {
        map.block(cell(&map, 2_900.0, row, 0));
    }
    assert!(nearest(&map) < 400.0);
}

#[test]
fn ways_go_around_blocked_cells() {
    // The wall has a gap near and one far from the start
    let lines = ["#########", ".#.....#.", "#########"];
    let mut map = map(&Ground::drawn(&lines));
    let (from, to) = (at(300.0, 100.0), at(300.0, 500.0));
    assert_eq!(length(&map, from, to), Some(400.0));
    let gap = cell(&map, 300.0, 300.0, 0);
    map.block(gap);
    // 6 to the other gap, 2 through it and 6 back
    assert_eq!(length(&map, from, to), Some(14.0 * 200.0));
    let search = map.search_from(cell(&map, from.x, from.y, 0));
    let way = map.way_to(&search, cell(&map, to.x, to.y, 0));
    assert!(stays_on(&lines, from, &way), "{way:?}");

    map.block(cell(&map, 1_500.0, 300.0, 0));
    assert_eq!(length(&map, from, to), None);
    assert!(map.search_from(gap).reached().is_empty());
    assert_eq!(map.unblock_all(), 2);
    assert_eq!(length(&map, from, to), Some(400.0));
}

#[test]
fn legs_are_not_longer_than_the_limit() {
    let line = "#".repeat(25);
    let map = map(&Ground::drawn(&[line.as_str(); 5]));
    let search = map.search_from(cell(&map, 100.0, 500.0, 0));
    let way = map.way_to(&search, cell(&map, 4_900.0, 500.0, 0));
    // 4800 are 3 legs, all of the same length
    let legs = [
        point(1_700.0, 500.0, 0),
        point(3_300.0, 500.0, 0),
        point(4_900.0, 500.0, 0),
    ];
    assert_eq!(way, legs);
}

/// Over a bridge straight up from y = 200 to `end`, which lies over a street. The heights of the points that the player is told to go to.
fn over_a_street(street: RangeInclusive<u32>, end: u32) -> Vec<f32> {
    let rows = |has: &dyn Fn(u32) -> bool| -> Vec<&str> {
        let rows = (0..=end).rev();
        rows.map(|row| if has(row) { "#" } else { "." }).collect()
    };
    let far = end as f32 * 200.0;
    let ground = rows(&|row| row == 0 || row == end || street.contains(&row));
    let bridge = rows(&|row| (1..end).contains(&row));
    let ground = Ground::drawn(&ground)
        .plane(&bridge)
        .joined((0, at(100.0, 150.0)), (1, at(100.0, 250.0)))
        .joined((0, at(100.0, far + 50.0)), (1, at(100.0, far - 50.0)));
    let map = map(&ground);
    let search = map.search_from(cell(&map, 100.0, 100.0, 0));
    let way = map.way_to(&search, cell(&map, 100.0, far + 100.0, 0));
    let heights: Vec<f32> = way.iter().map(|it| it.position.y).collect();
    let mut last = 100.0;
    for &y in &heights {
        assert!(y > last && y - last <= MAX_LEG, "{heights:?}");
        last = y;
    }
    assert_eq!(last, far + 100.0);
    heights
}

/// The bridge near 8200, 4400 in Arborstone is 2,700 long, and the half of it lies over other ground. The player was sent there, turned
/// round and went to the lower one, for seven minutes.
#[test]
fn a_long_bridge_is_not_cut_where_other_ground_lies_below() {
    let way = over_a_street(5..=9, 15);
    let is_over_street = |y: &f32| (1_000.0..=2_000.0).contains(y);
    assert!(!way.iter().any(is_over_street), "{way:?}");
}

/// The bridge near 9300, -12000 in Gyala Hatchery: the player was sent to the last point before the lower ground, 5 away from it, turned
/// round and went to that ground.
#[test]
fn a_long_bridge_is_not_cut_close_to_where_other_ground_begins_below() {
    let way = over_a_street(4..=11, 17);
    let is_close_to_street = |y: &f32| (700.0..=2_500.0).contains(y);
    assert!(!way.iter().any(is_close_to_street), "{way:?}");
}

/// The bridge that begins near -3860, 6940 in The Eternal Grove bends, and the lower ground begins 33 beside the corner of the way over it.
/// The player was sent to that corner, and went to the lower ground, a way of 8,000.
#[test]
fn a_bridge_that_bends_is_not_walked_along_close_to_lower_ground() {
    let edge = |y| Edge {
        y,
        left: 540.0,
        right: 1_200.0,
    };
    let street = Trapezoid {
        plane: 0,
        top: edge(880.0),
        bottom: edge(600.0),
    };
    let bends = [
        "###########",
        "###########",
        "###########",
        "###........",
        "###........",
        "###........",
        "...........",
    ];
    let ends = ["", "...........#", "", "", "", "", "###"];
    let ground = Ground::drawn(&ends)
        .plane(&bends)
        .joined((0, at(300.0, 150.0)), (1, at(300.0, 250.0)))
        .joined((0, at(2_250.0, 1_100.0)), (1, at(2_150.0, 1_100.0)))
        .trapezoid(street);
    let map = map(&ground);
    let search = map.search_from(cell(&map, 300.0, 100.0, 0));
    let way = map.way_to(&search, cell(&map, 2_300.0, 1_100.0, 0));
    let is_close = |it: &Waypoint| {
        let beside = (540.0 - it.position.x).max(it.position.x - 1_200.0);
        let above = (600.0 - it.position.y).max(it.position.y - 880.0);
        beside.max(0.0).hypot(above.max(0.0)) < 100.0
    };
    let on_bridge: Vec<&Waypoint> = way.iter().filter(|it| it.plane == 1).collect();
    assert!(!on_bridge.is_empty());
    assert!(!on_bridge.iter().any(|it| is_close(it)), "{way:?}");
}

#[test]
fn what_is_around_a_place_ends_at_walls() {
    let map = map(&Ground::drawn(&["####", "....", "####"]));
    let start = cell(&map, 100.0, 100.0, 0);
    let around = |steps, distance| map.cells_within(start, steps, distance).len();
    assert_eq!(around(6, 2_000.0), 4);
    assert_eq!(around(2, 2_000.0), 3);
    assert_eq!(around(6, 200.0), 2);
}

#[test]
fn a_big_map_gets_bigger_squares() {
    // 80000 wide: 321 squares of 250 on each side are too many, 291 of 275 are not
    let edge = |y| Edge {
        y,
        left: 0.0,
        right: 80_000.0,
    };
    let field = Trapezoid {
        plane: 0,
        top: edge(80_000.0),
        bottom: edge(0.0),
    };
    let map = map(&Ground::drawn(&[]).trapezoid(field));
    assert_eq!(map.square_size(), 275.0);
}

#[test]
fn nonsense_coordinates_are_left_out() {
    let mut walkable = Ground::drawn(&["##"]).walkable();
    let good = walkable.trapezoids[0];
    for bad in [f32::NAN, f32::INFINITY, -150_000.0] {
        let mut trapezoid = good;
        trapezoid.top.left = bad;
        walkable.trapezoids.push(trapezoid);
        walkable.links.push((0, walkable.trapezoids.len() - 1));
    }
    walkable.links.push((0, 99));
    let map = WalkMap::new(&walkable);
    assert_eq!(map.walkable_count(), 2);
    assert_eq!(
        length(&map, at(100.0, 100.0), at(300.0, 100.0)),
        Some(200.0)
    );

    let nothing = WalkMap::new(&Walkable::default());
    assert_eq!(nothing.nearest_walkable(at(0.0, 0.0), None, 6), None);
}

/// Reads the ground of a map that changes, and returns how many cells it has and how long that took.
fn read(play: &Play, scenario: Scenario) -> Result<(usize, std::time::Duration)> {
    let sim = scenario.start();
    let session = play.session(&sim);
    let (map, mark) = WalkMap::read(&session)?;
    assert_eq!(session.walkable_mark(), Ok(mark));
    Ok((map.walkable_count(), session.now()))
}

fn on(ground: Ground) -> Scenario {
    scenario(field().ground(ground))
}

#[test]
fn the_ground_is_read_when_it_does_not_change_any_more() {
    let (old, half, new) = (["#"], ["##"], ["###"]);
    let loading = on(Ground::drawn(&old))
        .at(ms(1_000), move |world| {
            world.change_ground(Ground::drawn(&half).incomplete());
        })
        .at(ms(2_000), |world| {
            world.unreadable(Value::Walkable, ms(500))
        })
        .at(ms(4_900), move |world| {
            world.change_ground(Ground::drawn(&new))
        });
    let (cells, time) = read(&Play::new(), loading).unwrap();
    assert_eq!(cells, 3);
    // 1.5 s after the last change, looked at every 0.25 s
    assert!(time >= ms(6_400) && time <= ms(6_900), "{time:?}");
}

#[test]
fn ground_that_stays_incomplete_is_used_after_a_while() {
    let play = Play::new();
    let (cells, time) = read(&play, on(Ground::drawn(&["##"]).incomplete())).unwrap();
    assert_eq!(cells, 2);
    assert!(time >= ms(20_000) && time < ms(21_000), "{time:?}");
    assert!(play.has_message("not complete"));
}

#[test]
fn a_map_without_ground_is_an_error_and_stop_ends_the_wait() {
    let error = read(&Play::new(), scenario(field())).unwrap_err();
    assert!(matches!(error, Error::Unreadable(_)), "{error:?}");

    let play = Play::new();
    let control = play.control.clone();
    let stopped = on(Ground::drawn(&["#"])).at(ms(1_000), move |_| control.stop());
    assert_eq!(read(&play, stopped), Err(Error::Stopped));
}

/// Two rooms with a door between them on a plane of its own, only 40 deep so that it has no center of a square.
fn rooms_with_a_door() -> Ground {
    let edge = |y| Edge {
        y,
        left: 200.0,
        right: 400.0,
    };
    let room = |plane, bottom, top| Trapezoid {
        plane,
        top: Edge {
            y: top,
            left: 0.0,
            right: 600.0,
        },
        bottom: Edge {
            y: bottom,
            left: 0.0,
            right: 600.0,
        },
    };
    let door = Trapezoid {
        plane: 1,
        top: edge(640.0),
        bottom: edge(600.0),
    };
    Ground::drawn(&[])
        .trapezoid(room(0, 0.0, 600.0))
        .trapezoid(door)
        .trapezoid(room(0, 640.0, 1_240.0))
        .joined((0, at(300.0, 590.0)), (1, at(300.0, 610.0)))
        .joined((1, at(300.0, 630.0)), (0, at(300.0, 650.0)))
}

#[test]
fn no_way_leads_through_a_door_while_it_is_closed() {
    let mut map = map(&rooms_with_a_door());
    let (below, above) = (at(300.0, 100.0), at(300.0, 1_100.0));
    let open = length(&map, below, above);
    assert!(open.is_some());
    assert!(map.set_closed_planes(&[1]));
    assert_eq!(length(&map, below, above), None);
    assert_eq!(length(&map, above, below), None);
    // The room itself is as open as before
    assert_eq!(length(&map, below, at(500.0, 500.0)), Some(200.0 + 280.0));
    assert!(!map.set_closed_planes(&[1]));
    // Another door, and this one open again
    assert!(map.set_closed_planes(&[7]));
    assert_eq!(length(&map, below, above), open);
}

#[test]
fn who_stands_in_a_door_that_closes_can_still_leave_it() {
    let ground = Ground::drawn(&["###", "...", "###"])
        .plane(&["...", ".#.", "..."])
        .joined((0, at(300.0, 190.0)), (1, at(300.0, 210.0)))
        .joined((1, at(300.0, 390.0)), (0, at(300.0, 410.0)));
    let mut map = map(&ground);
    map.set_closed_planes(&[1]);
    let door = cell(&map, 300.0, 300.0, 1);
    let search = map.search_from(door);
    assert!(search.is_reached(cell(&map, 300.0, 100.0, 0)));
    let search = map.search_from(cell(&map, 300.0, 100.0, 0));
    assert!(!search.is_reached(door));
}
