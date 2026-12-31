//! Where a group stops on its patrol. https://wiki.guildwars.com/wiki/Foe: "They wander back and forth, either in a small area or over a
//! patrol range."

use std::time::Duration;

use gw_core::Position;
use gw_record::world::Group;

/// Without a step for so many seconds, a group stands. Those that wander wait for 20 s at most.
const WATCHED: u32 = 30;
/// Who goes no farther from the middle only strolls there. Recorded: a tenth of all walks around one place ended more than 930 away.
const SMALL_AREA: f32 = 1_000.0;
/// So far beside the straight line between two stops is no other stop, but foes that stroll or a bend of the way.
const BESIDE: f32 = 300.0;
/// Closer together it is the same stop.
const SAME_STOP: f32 = 500.0;
/// So far from the middle, for each foe of the group, stands the last one after all came together. Recorded: 71 for 2, 118 for 3 and 163
/// for 4 foes. They were strolling when they were first seen, and so farther apart.
const APART: f32 = 40.0;
/// In seconds. Recorded in 320 stays: a tenth was shorter than 3, a quarter than 5, a half than 8 and three quarters than 14. A group
/// mostly waited for the same time again.
const WAITS: [u64; 8] = [3, 5, 7, 8, 8, 10, 14, 20];

type Point = (i32, i32);

/// All of its foes stand still. A quarter of the groups that were watched for long did.
pub fn stands(group: &Group) -> bool {
    group.speeds.is_empty() && group.watched >= WATCHED
}

/// How long a group stays at each stop.
pub fn waits(group: u32) -> Duration {
    Duration::from_secs(WAITS[group as usize % WAITS.len()])
}

fn position((x, y): Point) -> Position {
    Position::new(x as f32, y as f32)
}

fn middle(group: &Group) -> Position {
    let count = group.foes.len().max(1) as f32;
    let sum = |of: fn(&gw_record::world::Spawn) -> i32| -> f32 {
        group.foes.iter().map(|it| of(it) as f32).sum()
    };
    Position::new(sum(|it| it.x) / count, sum(|it| it.y) / count)
}

/// To the end of the recorded way and back, or in a circle if it ends where it began. The recorded way is that of one foe, also while it
/// strolls. Only one stop if it has not gone far.
pub fn stops(group: &Group) -> Vec<Position> {
    let middle = middle(group);
    let way: Vec<Position> = group.way.iter().copied().map(position).collect();
    if way.iter().all(|it| it.distance_to(middle) <= SMALL_AREA) {
        return vec![middle];
    }
    let mut stops = vec![middle];
    let last = way.last().copied().unwrap_or(middle);
    for stop in corners(&way) {
        if stops
            .last()
            .is_none_or(|it| it.distance_to(stop) > SAME_STOP)
        {
            stops.push(stop);
        }
    }
    if stops.len() > 3 && last.distance_to(middle) <= SAME_STOP {
        stops.pop();
        return stops;
    }
    let back = 1..stops.len().saturating_sub(1);
    let back: Vec<_> = back.rev().map(|it| stops[it]).collect();
    stops.extend(back);
    stops
}

/// The points where a way turns, and its ends.
// The way of Douglas and Peucker: https://en.wikipedia.org/wiki/Ramer%E2%80%93Douglas%E2%80%93Peucker_algorithm
fn corners(way: &[Position]) -> Vec<Position> {
    let ([first, .., last], true) = (way, way.len() > 2) else {
        return way.to_vec();
    };
    let away = way.iter().map(|it| beside_line(*first, *last, *it));
    let farthest = away
        .enumerate()
        .max_by(|(_, one), (_, other)| one.total_cmp(other));
    match farthest {
        Some((at, away)) if away > BESIDE => {
            let mut all = corners(&way[..=at]);
            all.pop();
            all.extend(corners(&way[at..]));
            all
        }
        _ => vec![*first, *last],
    }
}

/// Where a foe stands at each stop of a patrol that begins where it was recorded: as far beside it as there, but close to the others.
pub fn beside(stops: &[Position], at: Position) -> Vec<Position> {
    let first = stops.first().copied().unwrap_or(at);
    let closer = (2.0 * APART / at.distance_to(first).max(1.0)).min(1.0);
    let (x, y) = ((at.x - first.x) * closer, (at.y - first.y) * closer);
    let beside = |stop: &Position| Position::new(stop.x + x, stop.y + y);
    stops.iter().map(beside).collect()
}

/// How far a point is from the line between two others.
fn beside_line(from: Position, to: Position, at: Position) -> f32 {
    let (x, y) = (to.x - from.x, to.y - from.y);
    let length = (x * x + y * y).max(1.0);
    let part = ((at.x - from.x) * x + (at.y - from.y) * y) / length;
    let part = part.clamp(0.0, 1.0);
    at.distance_to(Position::new(from.x + part * x, from.y + part * y))
}

/// Where a foe stands at each stop: beside the others as it was first seen, but closer together.
pub fn places(group: &Group, stops: &[Position], at: Position) -> Vec<Position> {
    let middle = middle(group);
    let away = |(x, y): Point| position((x, y)).distance_to(middle);
    let farthest = group.foes.iter().map(|it| away((it.x, it.y)));
    let farthest = farthest.fold(1.0, f32::max);
    let closer = (APART * group.foes.len() as f32 / farthest).min(1.0);
    let (x, y) = ((at.x - middle.x) * closer, (at.y - middle.y) * closer);
    let beside = |stop: &Position| Position::new(stop.x + x, stop.y + y);
    stops.iter().map(beside).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use gw_record::world::Spawn;

    use super::*;

    fn group(foes: &[Point], way: &[Point]) -> Group {
        let foes = foes.iter().map(|&(x, y)| Spawn {
            model: 5,
            name: None,
            level: 24,
            x,
            y,
            plane: 0,
            looks: 0,
            walking: false,
            appeared: false,
            player: None,
            wave: 0,
        });
        Group {
            number: 1,
            hard: true,
            x: 0.0,
            y: 0.0,
            varies: 0.0,
            seen: 1,
            of: 1,
            sizes: BTreeMap::new(),
            kinds: BTreeMap::new(),
            way: way.to_vec(),
            speeds: BTreeMap::new(),
            watched: 0,
            foes: foes.collect(),
        }
    }

    fn stops_of(way: &[Point]) -> Vec<(i32, i32)> {
        let stops = stops(&group(&[(-50, 0), (50, 0)], way));
        stops.iter().map(|it| (it.x as i32, it.y as i32)).collect()
    }

    #[test]
    fn a_group_stops_where_its_way_turns() {
        assert_eq!(stops_of(&[]), [(0, 0)]);
        assert_eq!(stops_of(&[(50, 0), (300, 200), (100, 700)]), [(0, 0)]);
        // Along a street with a bend, once with a foe that strolls at its end
        let way = [(50, 0), (1_000, 100), (2_000, 0), (2_000, 1_500)];
        let there_and_back = [(0, 0), (2_000, 0), (2_000, 1_500), (2_000, 0)];
        assert_eq!(stops_of(&way), there_and_back);
        let strolls = [&way[..], &[(2_200, 1_700), (1_900, 1_600)]].concat();
        let farthest = [(0, 0), (2_000, 0), (2_200, 1_700), (2_000, 0)];
        assert_eq!(stops_of(&strolls), farthest);
        // Around a block of houses
        let around = [(50, 0), (2_000, 0), (2_000, 2_000), (0, 2_000), (100, 200)];
        let corners = [(0, 0), (2_000, 0), (2_000, 2_000), (0, 2_000)];
        assert_eq!(stops_of(&around), corners);
    }

    #[test]
    fn foes_stand_closer_together_at_a_stop_than_while_they_strolled() {
        let foes = [(-400, 0), (0, 0), (0, 0), (400, 0)];
        let group = group(&foes, &[]);
        let place = |x| {
            places(
                &group,
                &[Position::new(1_000.0, 0.0)],
                Position::new(x, 0.0),
            )
        };
        assert_eq!(place(-400.0), [Position::new(840.0, 0.0)]);
        assert_eq!(place(0.0), [Position::new(1_000.0, 0.0)]);
    }

    #[test]
    fn foes_with_a_told_patrol_go_beside_each_other() {
        let stops = [Position::new(0.0, 0.0), Position::new(1_000.0, 0.0)];
        let ends = |x, y| beside(&stops, Position::new(x, y))[1];
        assert_eq!(ends(0.0, 200.0), Position::new(1_000.0, 80.0));
        assert_eq!(ends(-30.0, 0.0), Position::new(970.0, 0.0));
    }

    #[test]
    fn a_group_stands_only_if_it_was_watched_for_long() {
        let seen = |speeds: &[(&str, u32)], watched| {
            let speeds = speeds.iter().map(|(at, times)| (at.to_string(), *times));
            let speeds = speeds.collect();
            stands(&Group {
                speeds,
                watched,
                ..group(&[(0, 0)], &[])
            })
        };
        assert!(seen(&[], 300));
        assert!(!seen(&[], 12));
        assert!(!seen(&[("130", 4)], 300));
    }
}
