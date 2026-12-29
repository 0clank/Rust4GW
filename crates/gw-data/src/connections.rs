//! Which exit leads to which map, and the way on foot from one map to another.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashSet};
use std::sync::LazyLock;

use gw_core::{MapId, Position};

use crate::maps;

const LIST: &str = include_str!("connections.txt");

static ALL: LazyLock<Vec<Connection>> = LazyLock::new(|| {
    let read = LIST.lines().filter_map(connection);
    let both = read.flat_map(|it| [it, it.back()]);
    // Which of its forms a town has is up to the calendar, so a way always leads to the usual one
    both.filter(|it| maps::without_festival(it.to) == it.to)
        .collect()
});

/// Exits that begin early. The list is by hand: where recordings of a player end on a map, compared with the exit that it left
/// through. At all others that were recorded so far, that was less than 200 before the exit.
const EARLY: [(MapId, EarlyExit); 2] = [
    // Bukdek Byway to The Marketplace, on 2026-12-26: at the mouth of an alley, 2,904 before the exit at its end
    (
        MapId(240),
        EarlyExit {
            at: Position::new(-14_071.0, -14_169.0),
            begins: Position::new(-13_837.0, -11_274.0),
        },
    ),
    // Joko's Domain to Bone Palace. Not recorded: the way in Py4GW ends there, 4,315 before the exit, and waits for the next map
    (
        MapId(437),
        EarlyExit {
            at: Position::new(-14_613.0, 3_400.0),
            begins: Position::new(-10_596.0, 4_977.0),
        },
    ),
];

/// An exit that takes the player to the next map long before the player is there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EarlyExit {
    /// Where the client has the exit.
    pub at: Position,
    /// Where the player is taken.
    pub begins: Position,
}

/// The exits of a map that begin early, as far as that is known.
pub fn early_exits(map: MapId) -> impl Iterator<Item = EarlyExit> {
    let of_map = EARLY.iter().filter(move |(id, _)| *id == map);
    of_map.map(|(_, exit)| *exit)
}

/// An exit and what is behind it. A town behind it is the one without a festival, also during one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Connection {
    pub from: MapId,
    /// The exit there.
    pub at: Position,
    pub to: MapId,
    /// The exit that leads back. The party comes in close to it.
    pub arrive: Position,
}

impl Connection {
    /// Where the player is taken to the next map. That is close to the exit, but for a few it is long before it.
    pub fn begins(&self) -> Position {
        let mut early = early_exits(self.from);
        let early = early.find(|early| early.at == self.at);
        early.map_or(self.at, |early| early.begins)
    }

    fn back(self) -> Self {
        Self {
            from: self.to,
            at: self.arrive,
            to: self.from,
            arrive: self.at,
        }
    }
}

fn connection(line: &str) -> Option<Connection> {
    let mut words = line.split(' ');
    let mut end = || {
        let map = MapId(words.next()?.parse().ok()?);
        let mut number = || words.next()?.parse().ok();
        Some((map, Position::new(number()?, number()?)))
    };
    let ((from, at), (to, arrive)) = (end()?, end()?);
    Some(Connection {
        from,
        at,
        to,
        arrive,
    })
}

/// The exits of a map whose other side is known. For a town during a festival they are those of the usual town if the list has none
/// of its own. Their places can then be some way off.
pub fn exits(map: MapId) -> impl Iterator<Item = &'static Connection> {
    let own = ALL.iter().any(|it| it.from == map);
    let map = if own {
        map
    } else {
        maps::without_festival(map)
    };
    ALL.iter().filter(move |it| it.from == map)
}

/// The exits to go through one after the other to get to a map: as few maps as possible, and of those ways the one with the
/// shortest straight lines between the exits. `start` is where the player is. Empty if it is there already, `None` if no way is
/// known.
///
/// Not every way is open to every character: a quest can be needed, or a door can be closed. `without` are those that turned out
/// not to work.
pub fn way(
    from: MapId,
    start: Option<Position>,
    to: MapId,
    without: &[Connection],
) -> Option<Vec<Connection>> {
    let to = maps::without_festival(to);
    if maps::without_festival(from) == to {
        return Some(Vec::new());
    }
    let mut open = BinaryHeap::new();
    // Every exit that was taken, and the place of the one before
    let mut taken: Vec<(&Connection, Option<usize>)> = Vec::new();
    let mut seen: HashSet<*const Connection> = HashSet::new();
    let push = |open: &mut BinaryHeap<Step>,
                map,
                place: Option<Position>,
                before: Option<usize>,
                maps: u32,
                distance: f32| {
        for exit in exits(map).filter(|exit| !without.contains(exit)) {
            let walked = place.map_or(0.0, |place| place.distance_to(exit.at));
            open.push(Step {
                maps: maps + 1,
                distance: distance + walked,
                exit,
                before,
            });
        }
    };
    push(&mut open, from, start, None, 0, 0.0);
    while let Some(step) = open.pop() {
        if !seen.insert(step.exit) {
            continue;
        }
        let exit = step.exit;
        taken.push((exit, step.before));
        let mut last = Some(taken.len() - 1);
        if exit.to == to {
            let mut way = Vec::new();
            while let Some((exit, before)) = last.map(|last| taken[last]) {
                way.push(*exit);
                last = before;
            }
            way.reverse();
            return Some(way);
        }
        push(
            &mut open,
            exit.to,
            Some(exit.arrive),
            last,
            step.maps,
            step.distance,
        );
    }
    None
}

/// The way until an exit was taken. The best one is the greatest.
struct Step {
    maps: u32,
    distance: f32,
    exit: &'static Connection,
    before: Option<usize>,
}

impl Ord for Step {
    fn cmp(&self, other: &Self) -> Ordering {
        let by_maps = other.maps.cmp(&self.maps);
        by_maps.then(other.distance.total_cmp(&self.distance))
    }
}

impl PartialOrd for Step {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Step {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Step {}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, y: f32) -> Position {
        Position::new(x, y)
    }

    fn maps_on(way: &[Connection]) -> Vec<u32> {
        way.iter().map(|exit| exit.to.0).collect()
    }

    // The expected values are lines of the list

    #[test]
    fn every_line_is_read() {
        let lines = LIST.lines().filter(|line| !line.starts_with('#')).count();
        // Four of them lead to Kaineng Center during a festival, and count only from there
        assert_eq!(ALL.len(), 2 * lines - 4);
    }

    #[test]
    fn an_exit_leads_there_and_back() {
        // 216 -21656 13762 239 9064 -20030
        let (nahpui, wajjun) = (MapId(216), MapId(239));
        let there = Connection {
            from: nahpui,
            at: at(-21656., 13762.),
            to: wajjun,
            arrive: at(9064., -20030.),
        };
        assert_eq!(exits(nahpui).collect::<Vec<_>>(), [&there]);
        assert_eq!(way(nahpui, None, wajjun, &[]), Some(vec![there]));
        assert_eq!(way(wajjun, None, nahpui, &[]), Some(vec![there.back()]));
    }

    #[test]
    fn exits_that_begin_early_are_exits_of_their_map() {
        for (map, early) in &EARLY {
            assert!(exits(*map).any(|exit| exit.at == early.at), "{map:?}");
            assert_eq!(early_exits(*map).filter(|it| it == early).count(), 1);
        }
        // Bukdek Byway: to The Marketplace, and to Kaineng Center
        let begins = |to| exits(MapId(240)).find(|exit| exit.to == MapId(to));
        assert_eq!(begins(303).unwrap().begins(), at(-13837., -11274.));
        assert_eq!(begins(194).unwrap().begins(), at(-6677., 20382.));
    }

    #[test]
    fn a_way_leads_through_other_maps() {
        // From Nahpui Quarter to Bukdek Byway. Wajjun Bazaar is between them, and from there it is either Xaquang Skyway,
        // 26604 + 11683, or The Marketplace, 35507 + 6558
        let way = way(MapId(216), None, MapId(240), &[]).unwrap();
        assert_eq!(maps_on(&way), [239, 31, 240]);
        // If the door to the first one is closed, it is the other one
        let way = super::way(MapId(216), None, MapId(240), &way[1..2]).unwrap();
        assert_eq!(maps_on(&way), [239, 303, 240]);
        for pair in way.windows(2) {
            assert_eq!(pair[0].to, pair[1].from);
        }
    }

    #[test]
    fn of_two_exits_to_the_same_map_the_nearer_one_is_taken() {
        let from = |map: MapId| exits(map).collect::<Vec<_>>();
        let (one, other) = ALL
            .iter()
            .find_map(|one| {
                let same =
                    |it: &&&Connection| it.to == one.to && it.at.distance_to(one.at) > 5_000.;
                Some((*one, **from(one.from).iter().find(same)?))
            })
            .expect("two maps are joined twice");
        for exit in [one, other] {
            assert_eq!(
                way(exit.from, Some(exit.at), exit.to, &[]),
                Some(vec![exit])
            );
        }
    }

    #[test]
    fn a_town_is_the_same_during_a_festival() {
        let first = |from, to| way(MapId(from), None, MapId(to), &[]).unwrap()[0].at;
        // Lion's Arch, as it is in winter and otherwise
        assert_eq!(first(809, 58), at(253., 12387.));
        assert_eq!(first(55, 58), at(253., 12387.));
        // Kaineng Center has another place for the same exit
        assert_eq!(first(817, 240), at(5611., -7266.));
        assert_eq!(first(194, 240), at(3139., -4695.));
        // A way into the town is the same in both cases, and none is needed inside of it
        assert_eq!(first(240, 817), first(240, 194));
        assert_eq!(way(MapId(817), None, MapId(194), &[]), Some(Vec::new()));
    }

    #[test]
    fn without_a_known_way_there_is_none() {
        // Kaineng Center and Ascalon City are on two continents
        assert_eq!(way(MapId(194), None, MapId(81), &[]), None);
        // Not on foot from anywhere
        assert_eq!(way(MapId(194), None, MapId(999_999), &[]), None);
    }
}
