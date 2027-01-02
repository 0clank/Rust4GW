//! The daily quests of the Zaishen, from `zaishen.txt`. Its first lines say where the list comes from.

use std::sync::LazyLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gw_core::{MapId, Position, QuestId};

const LIST: &str = include_str!("zaishen.txt");

static ALL: LazyLock<Vec<ZaishenQuest>> = LazyLock::new(|| {
    let lines = LIST.lines().filter(|line| !line.starts_with('#'));
    lines.filter_map(quest).collect()
});

/// Which sign in the town has the quest. There are fights against other players too, which no bot takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ZaishenKind {
    Mission,
    /// One boss.
    Bounty,
    Vanquish,
}

impl ZaishenKind {
    pub const ALL: [Self; 3] = [Self::Mission, Self::Bounty, Self::Vanquish];

    /// In bot files.
    pub fn name(self) -> &'static str {
        match self {
            Self::Mission => "mission",
            Self::Bounty => "bounty",
            Self::Vanquish => "vanquish",
        }
    }

    /// A day since 1970 on which the first one of the list was there.
    fn first_day(self) -> u64 {
        match self {
            // 2011-03-03
            Self::Mission => 15_036,
            // 2009-06-11
            Self::Bounty => 14_406,
            // 2017-02-15
            Self::Vanquish => 17_212,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ZaishenQuest {
    pub kind: ZaishenKind,
    /// Nothing if its number is not known.
    pub id: Option<QuestId>,
    /// The area to be vanquished, or the one of the boss. Nothing for a mission, and for a boss in a dungeon or an elite area.
    pub map: Option<MapId>,
    /// Where the boss can be in there. Empty if that is not known.
    pub places: Vec<Position>,
    /// As the wiki has it, without what sets the quest apart from the mission.
    pub name: &'static str,
}

fn quest(line: &'static str) -> Option<ZaishenQuest> {
    let mut parts = line.split('\t');
    let mut next = || parts.next();
    let kind = next()?;
    Some(ZaishenQuest {
        kind: ZaishenKind::ALL.into_iter().find(|it| it.name() == kind)?,
        id: next()?.parse().ok().map(QuestId),
        map: next()?.parse().ok().map(MapId),
        name: next()?,
        places: next().map(places).unwrap_or_default(),
    })
}

/// Such as `24192,2592 25824,2592`.
fn places(text: &str) -> Vec<Position> {
    let place = |text: &str| {
        let (x, y) = text.split_once(',')?;
        Some(Position::new(x.parse().ok()?, y.parse().ok()?))
    };
    text.split(' ').filter_map(place).collect()
}

/// All of a kind, in the order in which they come.
pub fn all(kind: ZaishenKind) -> impl Iterator<Item = &'static ZaishenQuest> {
    ALL.iter().filter(move |it| it.kind == kind)
}

/// `None` also for the quests of the Zaishen that are not in the list.
pub fn by_id(id: QuestId) -> Option<&'static ZaishenQuest> {
    ALL.iter().find(|it| it.id == Some(id))
}

const HOUR: u64 = 60 * 60;
const DAY: u64 = 24 * HOUR;
/// New ones come at this hour in UTC, in summer as well.
// https://wiki.guildwars.com/wiki/Daily_activities
const CHANGE: u64 = 16 * HOUR;

/// Seconds since the change on the first day of 1970. Before that there is nothing to know.
fn since_change(now: SystemTime) -> u64 {
    let now = now.duration_since(UNIX_EPOCH).unwrap_or_default();
    now.as_secs().saturating_sub(CHANGE)
}

/// The one that is on the sign now.
pub fn at(kind: ZaishenKind, now: SystemTime) -> Option<&'static ZaishenQuest> {
    let quests: Vec<_> = all(kind).collect();
    let count = quests.len() as i64;
    let days = (since_change(now) / DAY) as i64 - kind.first_day() as i64;
    let place = days.checked_rem_euclid(count)?;
    quests.get(place as usize).copied()
}

/// Time until the next ones come.
pub fn next_change(now: SystemTime) -> Duration {
    Duration::from_secs(DAY - since_change(now) % DAY)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outposts;
    use std::collections::BTreeSet;

    fn day(days: u64, hour: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(days * DAY + hour * HOUR)
    }

    fn name(kind: ZaishenKind, now: SystemTime) -> &'static str {
        at(kind, now).unwrap().name
    }

    // The days are from the tables of the wiki, see zaishen.txt. The list begins elsewhere
    #[test]
    fn the_wiki_has_the_same_quests_on_these_days() {
        use ZaishenKind::{Bounty, Mission, Vanquish};
        // 2022-09-10, 2022-11-17 and 2024-05-04
        assert_eq!(name(Mission, day(19_245, 20)), "Augury Rock");
        assert_eq!(name(Mission, day(19_313, 20)), "The Frost Gate");
        assert_eq!(name(Mission, day(19_847, 20)), "Arborstone");
        // 2024-12-21, 2024-12-25 and 2024-12-30
        assert_eq!(name(Bounty, day(20_078, 20)), "Ghial the Bone Dancer");
        assert_eq!(name(Bounty, day(20_082, 20)), "Droajam, Mage of the Sands");
        assert_eq!(name(Bounty, day(20_087, 20)), "Urgoz");
        // 2011-07-16, 2026-08-31, 2026-10-04 and 2026-10-07
        assert_eq!(name(Vanquish, day(15_171, 20)), "Grenth's Footprint");
        assert_eq!(name(Vanquish, day(20_696, 20)), "Mount Qinkai");
        assert_eq!(name(Vanquish, day(20_730, 20)), "Drazach Thicket");
        assert_eq!(name(Vanquish, day(20_733, 20)), "Ferndale");
    }

    #[test]
    fn new_ones_come_in_the_afternoon() {
        let mission = |hour| name(ZaishenKind::Mission, day(19_847, hour));
        assert_eq!([mission(15), mission(16)], ["G.O.L.E.M.", "Arborstone"]);
        assert_eq!(next_change(day(19_847, 15)), Duration::from_secs(HOUR));
        assert_eq!(next_change(day(19_847, 16)), Duration::from_secs(DAY));
    }

    #[test]
    fn every_line_of_the_list_can_be_read() {
        let lines = LIST.lines().filter(|line| !line.starts_with('#'));
        assert_eq!(ALL.len(), lines.count());
        // https://wiki.guildwars.com/wiki/Zaishen_Challenge_Quest: after so many days they come again
        assert_eq!(
            ZaishenKind::ALL.map(|kind| all(kind).count()),
            [69, 66, 136]
        );
        let ids: BTreeSet<_> = ALL.iter().filter_map(|it| it.id).collect();
        // Nobody has written down the number of Pogahn Passage
        assert_eq!(ids.len(), ALL.len() - 1);
        let areas = all(ZaishenKind::Vanquish).filter_map(|it| it.map);
        assert_eq!(areas.collect::<BTreeSet<_>>().len(), 136);
        let mission = by_id(QuestId(965)).unwrap();
        assert_eq!((mission.name, mission.map), ("Arborstone", None));
        let bounty = by_id(QuestId(1022)).unwrap();
        assert_eq!(bounty.name, "Harn and Maxine Coldstone");
        assert_eq!(bounty.map, Some(MapId(121)));
        let places = [
            Position::new(24_192.0, 2_592.0),
            Position::new(25_824.0, 2_592.0),
        ];
        assert_eq!(bounty.places, places);
    }

    /// A place without its comma, for example, would be left out without a word.
    #[test]
    fn every_boss_in_a_normal_area_has_a_place_but_three() {
        let areas = || all(ZaishenKind::Bounty).filter(|it| it.map.is_some());
        assert_eq!(areas().count(), 28);
        let unknown = areas().filter(|it| it.places.is_empty());
        let names: Vec<_> = unknown.map(|it| it.name).collect();
        assert_eq!(names, ["Baubao Wavewrath", "Chung, the Attuned", "Verata"]);
    }

    #[test]
    fn a_party_can_walk_to_nearly_every_area_from_an_outpost() {
        let is_far =
            |it: &&ZaishenQuest| it.map.is_some_and(|map| outposts::around(map).is_empty());
        let far = |kind| -> BTreeSet<_> {
            let far = all(kind).filter(is_far);
            far.map(|it| it.name).collect()
        };
        // connections.txt has no exit to these. The bot cannot walk there, and says so
        let known = [
            "Boreas Seabed",
            "Poisoned Outcrops",
            "Raisu Palace",
            "Sunjiang District",
            "Tahnnakai Temple",
            "The Hidden City of Ahdashim",
        ];
        assert_eq!(far(ZaishenKind::Vanquish), known.into());
        let bosses = ["Droajam, Mage of the Sands", "Quansong Spiritspeak"];
        assert_eq!(far(ZaishenKind::Bounty), bosses.into());
    }
}
