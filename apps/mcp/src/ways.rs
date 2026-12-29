//! The ways of our bots on foot, for the pictures of the website. A bot is written with a few places, and between them it goes around
//! the walls. So this finds the same way as the walker does, from where the player comes in.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs;
use std::path::Path;

use gw_core::{MapId, Position};
use gw_data::connections;
use gw_engine::GoOptions;
use gw_engine::pathing::{CellId, WalkMap};
use gw_record::{Ground, world};
use serde::{Deserialize, Serialize};

use crate::points::{Doing, Leg, Route, read_routes};

/// Missions that are played on the ground of an area nearby: under the ID of these, the files have only that of the outpost.
/// Found by the places in the bots, which are all on it.
pub const PLAYED_IN: [(&str, u32); 7] = [
    // Garden of Seborhin
    ("tihark_orchard", 394),
    // Wilderness of Bahdza
    ("dzagonur_bastion", 404),
    // Dejarin Estate
    ("kodonur_crossroads", 379),
    // Gandara, the Moon Fortress
    ("consulate_docks", 382),
    // The Sulfurous Wastes
    ("gate_of_desolation", 444),
    // Fahranur, the First City
    ("jokanur_diggings", 481),
    // Lahtenda Bog
    ("blacktide_den", 484),
];

/// Only the ground of their outposts is known, and none of another map fits.
pub const GROUND_UNKNOWN: [&str; 5] = [
    "gate_of_madness",
    "gate_of_pain",
    "grand_court_of_sebelkeh",
    "ruins_of_morah",
    "sunspear_armor",
];

/// So far from the last place on foot the exit can be. The walker looks for one up to 2,500 away: EXIT_RANGE in stay.rs of gw-engine.
const ON_FOOT: f32 = 3_000.0;
/// Whoever is this close to an exit can go through it at any moment, also after a talk with somebody who stands beside it.
// EXIT_RADIUS in pathing of gw-engine
const THROUGH: f32 = 800.0;
/// Many outposts are on a part of the same ground as the area around them. Then an exit has the same place on both maps.
const SAME_PLACE: f32 = 200.0;
/// Some places are those of foes behind a wall. The bot goes as close to them as this at least.
const BESIDE: f32 = 1_500.0;
/// So many squares around a place the ground is looked for on which it begins.
const BEGINS: u32 = 5;
/// A corner that is this close to a straight line is none.
const STRAIGHT: f32 = 10.0;

/// The way on one map.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Walked {
    /// The map with its ground, if it is another one than that of the route. 0: the ground is not known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<u32>,
    /// Whether it begins where the player comes in, and not at the first place of the bot.
    #[serde(rename = "in", skip_serializing_if = "std::ops::Not::not")]
    pub comes_in: bool,
    /// From corner to corner. Between two lines there is no way on foot: the game takes the player there, or a door opens.
    pub lines: Vec<Vec<(i32, i32)>>,
}

/// The ways of all routes in this file, as the text of a file in JSON with a line for each.
pub fn of_routes(home: &Path, file: &Path) -> Result<String, String> {
    let mut found = BTreeMap::new();
    for route in read_routes(file)? {
        found.insert(route.id.clone(), of_route(home, &route)?);
    }
    let mut text = String::from("{");
    for (number, (id, legs)) in found.iter().enumerate() {
        let legs = serde_json::to_string(legs).map_err(|error| error.to_string())?;
        let comma = if number == 0 { "" } else { "," };
        let _ = write!(text, "{comma}\n\"{id}\":{legs}");
    }
    text.push_str("\n}\n");
    Ok(text)
}

/// The way on each map of a route. `None` where nobody goes anywhere.
fn of_route(home: &Path, route: &Route) -> Result<Vec<Option<Walked>>, String> {
    let mut before = None;
    let mut walked = Vec::new();
    for leg in &route.legs {
        walked.push(of_leg(home, route, before, leg)?);
        before = Some(leg);
    }
    Ok(walked)
}

/// The exit through which the player comes in, if the last thing on the map before was to go through one that leads here.
fn way_in(before: &Leg, leg: &Leg) -> Option<Position> {
    let (at, range) = left_at(before)?;
    let exits = connections::exits(MapId(before.map)).filter(|exit| exit.to == MapId(leg.map));
    let far = |exit: &connections::Connection| {
        let begins = exit.begins().distance_to(at);
        exit.at.distance_to(at).min(begins)
    };
    let nearest = exits.min_by(|a, b| far(a).total_cmp(&far(b)))?;
    (far(nearest) < range).then_some(nearest.arrive)
}

/// The last place on a map, and how far from it an exit can be through which the player has left.
fn left_at(before: &Leg) -> Option<(Position, f32)> {
    let last = before.parts().last()?;
    let at = last.points.last().map(|&(x, y)| Position::new(x, y))?;
    let is_on_foot = matches!(last.doing, Doing::Exit | Doing::Walk);
    Some((at, if is_on_foot { ON_FOOT } else { THROUGH }))
}

/// The same for an exit that is not in the list of connections: one with the same place on both maps, or else that nearest to the
/// first place, for whoever comes on foot.
fn unlisted_way_in(before: &Leg, first: Position, exits: &[Position]) -> Option<Position> {
    let (at, range) = left_at(before)?;
    let nearest = |to: Position, range: f32| {
        let near = exits.iter().map(|exit| (exit.distance_to(to), *exit));
        let near = near.filter(|(far, _)| *far < range);
        near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|it| it.1)
    };
    nearest(at, SAME_PLACE).or_else(|| (range >= ON_FOOT).then(|| nearest(first, ON_FOOT))?)
}

/// Where the party begins, for the missions that can be simulated.
fn start_of_mission(home: &Path, mission: &str) -> Option<Position> {
    #[derive(Deserialize)]
    struct Mission {
        start: (f32, f32),
    }
    let file = home.join("world/missions").join(format!("{mission}.json"));
    let read: Mission = serde_json::from_str(&fs::read_to_string(file).ok()?).ok()?;
    Some(Position::new(read.start.0, read.start.1))
}

fn of_leg(
    home: &Path,
    route: &Route,
    before: Option<&Leg>,
    leg: &Leg,
) -> Result<Option<Walked>, String> {
    let places: Vec<_> = leg.places().collect();
    let Some(first) = places.first() else {
        return Ok(None);
    };
    let mission = route.file.strip_prefix("missions/").filter(|_| !leg.town);
    let mission = mission.and_then(|it| it.rsplit('/').next());
    let elsewhere = PLAYED_IN.iter().find(|(it, _)| Some(*it) == mission);
    let map = elsewhere.map_or(leg.map, |(_, map)| *map);
    let is_known = !mission.is_some_and(|it| GROUND_UNKNOWN.contains(&it));
    let ground = if is_known {
        world::ground(home, map)?
    } else {
        None
    };
    let on = if ground.is_none() {
        Some(0)
    } else {
        elsewhere.map(|(_, map)| *map)
    };
    let exits = ground.as_ref().map(|it| exits_of(it, MapId(map)));
    let way_in = match before {
        Some(before) => way_in(before, leg)
            .or_else(|| unlisted_way_in(before, *first, exits.as_deref().unwrap_or_default())),
        None => mission.and_then(|it| start_of_mission(home, it)),
    };
    let lines = match ground {
        Some(ground) => around_walls(&ground, exits.unwrap_or_default(), way_in, &places),
        // At least from the way in to the first place
        None => vec![way_in.into_iter().chain(places).collect()],
    };
    let rounded = |at: Position| (at.x.round() as i32, at.y.round() as i32);
    let lines = lines.into_iter().map(without_straight);
    let lines = lines.map(|line| line.into_iter().map(rounded).collect());
    Ok(Some(Walked {
        on,
        comes_in: way_in.is_some(),
        lines: lines.collect(),
    }))
}

fn exits_of(ground: &Ground, map: MapId) -> Vec<Position> {
    let on_ground = ground.exits.iter();
    let on_ground = on_ground.map(|&(x, y)| Position::new(x as f32, y as f32));
    let listed = connections::exits(map).map(|exit| exit.at);
    on_ground.chain(listed).collect()
}

/// From place to place. The walker keeps away from all exits but those that it wants to go through.
fn around_walls(
    ground: &Ground,
    mut exits: Vec<Position>,
    way_in: Option<Position>,
    places: &[Position],
) -> Vec<Vec<Position>> {
    let mut walkable = gw_simulate::walkable(ground);
    let is_used = |exit: &Position| {
        let mut used = way_in.iter().chain(places);
        used.any(|at| at.distance_to(*exit) < THROUGH)
    };
    exits.retain(|exit| !is_used(exit));
    let open = WalkMap::new(&walkable);
    walkable.exits = Some(exits);
    let closed = WalkMap::new(&walkable);

    let mut lines: Vec<Vec<Position>> = Vec::new();
    let mut last: Option<Position> = None;
    for &at in way_in.iter().chain(places) {
        let way =
            last.and_then(|from| between(&closed, from, at).or_else(|| between(&open, from, at)));
        match (way, lines.last_mut()) {
            (Some((way, stands)), Some(line)) => {
                line.extend(way);
                last = Some(stands);
            }
            _ => {
                lines.push(vec![at]);
                last = Some(at);
            }
        }
    }
    lines
}

/// The corners up to a place, and where the player stands then. `None` if there is no way.
fn between(ground: &WalkMap, from: Position, to: Position) -> Option<(Vec<Position>, Position)> {
    let start = ground.nearest_walkable(from, None, BEGINS)?;
    let search = ground.search_from(start);
    let near = |range| ground.nearest_reached(&search, to, range);
    let close = GoOptions::default().close_enough;
    let end: CellId = near(close).or_else(|| near(BESIDE))?;
    let way = ground.way_to(&search, end).into_iter();
    let mut way: Vec<_> = way.map(|it| it.position).collect();
    let stands = way.last().copied().unwrap_or(from);
    // The line ends at the place itself, and not in the middle of the square beside it
    if stands.distance_to(to) < close {
        way.pop();
        way.push(to);
    }
    Some((way, stands))
}

/// Without the points between two corners.
fn without_straight(line: Vec<Position>) -> Vec<Position> {
    let mut corners: Vec<Position> = Vec::new();
    for at in line {
        if corners
            .last()
            .is_some_and(|last| last.distance_to(at) < 1.0)
        {
            continue;
        }
        if let [.., first, middle] = corners[..]
            && is_between(first, middle, at)
        {
            corners.pop();
        }
        corners.push(at);
    }
    corners
}

fn is_between(first: Position, middle: Position, last: Position) -> bool {
    let long = first.distance_to(last);
    let (x, y) = (last.x - first.x, last.y - first.y);
    let (middle_x, middle_y) = (middle.x - first.x, middle.y - first.y);
    let ahead = middle_x * x + middle_y * y;
    long > 0.0
        && (0.0..=long * long).contains(&ahead)
        && (middle_x * y - middle_y * x).abs() / long < STRAIGHT
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]

    use super::*;

    fn home() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// A map, whether it is an outpost, and what is done where.
    type Told<'a> = (u32, bool, &'a [(&'a str, i32, i32)]);

    fn walked(file: &str, legs: &[Told]) -> Vec<Option<Walked>> {
        let leg = |&(map, town, parts): &Told| {
            let part = |&(doing, x, y): &(&str, i32, i32)| serde_json::json!({"do": doing, "points": [[x, y]]});
            let parts: Vec<_> = parts.iter().map(part).collect();
            serde_json::json!({"map": map, "town": town, "steps": [{"parts": parts}]})
        };
        let legs: Vec<_> = legs.iter().map(leg).collect();
        let route = serde_json::json!({"id": "test", "file": file, "legs": legs});
        of_route(&home(), &serde_json::from_value(route).unwrap()).unwrap()
    }

    /// From one corner to the next every 50 units, there has to be ground.
    fn is_on_ground(map: u32, line: &[(i32, i32)]) -> bool {
        let ground = world::ground(&home(), map).unwrap().unwrap();
        let ground = WalkMap::new(&gw_simulate::walkable(&ground));
        line.windows(2).all(|two| {
            let [from, to] = [two[0], two[1]].map(|(x, y)| Position::new(x as f32, y as f32));
            let steps = (from.distance_to(to) / 50.0).ceil().max(1.0);
            (0..=steps as u32).all(|step| {
                let part = step as f32 / steps;
                let at = Position::new(
                    from.x + (to.x - from.x) * part,
                    from.y + (to.y - from.y) * part,
                );
                ground.nearest_walkable(at, None, 1).is_some()
            })
        })
    }

    #[test]
    fn a_way_begins_at_the_exit_that_the_player_comes_in_through() {
        // bots/campaign: from Kaineng Center through Bukdek Byway to the tunnel. connections.txt: 194 3139 -4695 240 -6677 20382
        let legs = walked(
            "campaign/test",
            &[
                (194, true, &[("exit", 3243, -4911)]),
                (240, false, &[("talk", -10103, 16493)]),
            ],
        );
        let [_, Some(way)] = &legs[..] else {
            panic!("{legs:?}")
        };
        assert!(way.comes_in);
        assert_eq!(way.on, None);
        let [line] = &way.lines[..] else {
            panic!("{way:?}")
        };
        assert_eq!(line.first(), Some(&(-6677, 20382)));
        assert_eq!(line.last(), Some(&(-10103, 16493)));
        assert!(is_on_ground(240, line));
        // Straight ahead there is a wall
        assert!(!is_on_ground(240, &[line[0], line[line.len() - 1]]));
    }

    #[test]
    fn a_way_begins_at_its_first_place_if_nobody_knows_where_the_player_comes_in() {
        // Somebody in the middle of Kaineng Center brings the player there
        let legs = walked(
            "campaign/test",
            &[
                (194, true, &[("talk", 3747, -2174)]),
                (
                    240,
                    false,
                    &[("walk", -9326, 16685), ("talk", -10103, 16493)],
                ),
            ],
        );
        let way = legs[1].as_ref().unwrap();
        assert!(!way.comes_in);
        assert_eq!(way.lines[0][0], (-9326, 16685));
    }

    #[test]
    fn a_way_has_a_gap_where_the_game_takes_the_player_on() {
        // bots/missions/aurora_glade: from one part of the forest into the other through a henge
        let legs = walked(
            "missions/aurora_glade",
            &[(12, false, &[("use", 1647, 4648), ("walk", 6785, -12243)])],
        );
        let way = legs[0].as_ref().unwrap();
        assert_eq!(way.lines, [[(1647, 4648)], [(6785, -12243)]]);
    }

    #[test]
    fn a_mission_is_shown_on_the_ground_that_it_is_played_on() {
        let [first, last] = [("walk", -10646, -4565), ("walk", -10000, -4565)];
        let on = |file: &str| {
            walked(file, &[(428, false, &[first, last])])[0]
                .as_ref()
                .unwrap()
                .on
        };
        // Garden of Seborhin
        assert_eq!(on("missions/tihark_orchard"), Some(394));
        // Only its outpost is known
        assert_eq!(on("missions/ruins_of_morah"), Some(0));
    }

    #[test]
    fn a_line_only_has_its_corners() {
        let line = [
            (0.0, 0.0),
            (0.0, 0.0),
            (100.0, 1.0),
            (200.0, 0.0),
            (200.0, 300.0),
            (200.0, 100.0),
        ];
        let line = line.map(|(x, y)| Position::new(x, y)).to_vec();
        let corners: Vec<_> = without_straight(line)
            .iter()
            .map(|it| (it.x, it.y))
            .collect();
        // It goes back on the same line in the end
        assert_eq!(
            corners,
            [(0.0, 0.0), (200.0, 0.0), (200.0, 300.0), (200.0, 100.0)]
        );
    }
}
