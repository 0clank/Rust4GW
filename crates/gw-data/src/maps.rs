//! Maps. Some towns are another map during festivals, so looking up a map takes the time.

use std::time::{SystemTime, UNIX_EPOCH};

use gw_core::MapId;

use crate::generated::maps::{DISPLAY_NAMES, MAPS, SEASONAL};

/// The map with exactly this name. A town that is decorated during festivals, such as `LIONS_ARCH`, is the version open at
/// `now`; each version also has a name of its own, such as `LIONS_ARCH_WINTERSDAY`.
// GWA2_ID_Maps.au3: region Varying Map Location IDs. AutoIt decides once when it starts, here it is decided at each call.
pub fn by_name(name: &str, now: SystemTime) -> Option<MapId> {
    let seasonal = SEASONAL.iter().find(|town| town.name == name);
    seasonal
        .map(|town| town.at(utc(now)))
        .or_else(|| MAPS.id(name))
}

/// The map with this number or name, as somebody types it: names are taken as in the bots, and as the game shows them.
pub fn by_text(text: &str, now: SystemTime) -> Option<MapId> {
    if let Ok(number) = text.parse() {
        return Some(MapId(number));
    }
    let letters = text.chars().filter(|letter| *letter != '\'');
    let name: String = letters
        .map(|letter| match letter {
            ' ' | '-' => '_',
            letter => letter.to_ascii_uppercase(),
        })
        .collect();
    by_name(&name, now)
}

/// All names of a map, without those that change with the festivals.
pub fn names(id: MapId) -> impl Iterator<Item = &'static str> {
    MAPS.names(id)
}

/// Every name that [`by_name`] knows, those that change with the festivals last.
pub fn all_names() -> impl Iterator<Item = &'static str> {
    let seasonal = SEASONAL.iter().map(|town| town.name);
    MAPS.iter().map(|(name, _)| name).chain(seasonal)
}

/// Name for the window, such as `Mount Qinkai`. A few maps have none.
// GWA2_ID_Maps.au3: $MAP_NAMES_FROM_IDS
pub fn display_name(id: MapId) -> Option<&'static str> {
    let index = DISPLAY_NAMES.binary_search_by_key(&id, |(id, _)| *id);
    index.ok().map(|index| DISPLAY_NAMES[index].1)
}

/// The map that a town is when no festival is on. Any other map is itself.
pub fn without_festival(id: MapId) -> MapId {
    let town = SEASONAL.iter().find(|town| {
        let mut decorated = town.festivals.iter();
        decorated.any(|(_, map)| *map == id)
    });
    town.map_or(id, |town| town.otherwise)
}

/// The map that a town is at `now`: another one if it is decorated for a festival. Any other map is itself.
pub fn at_festival(id: MapId, now: SystemTime) -> MapId {
    let town = SEASONAL.iter().find(|town| town.otherwise == id);
    town.map_or(id, |town| town.at(utc(now)))
}

/// Month, day, hour and minute in UTC.
type Date = [u8; 4];

/// A time of the year.
pub(crate) struct Festival {
    pub from: Date,
    /// The last minute that still belongs to it. Before `from` if the festival goes on into the new year.
    pub to: Date,
}

impl Festival {
    // Utils.au3: IsWithinUtcWindow
    fn is_on(&self, date: Date) -> bool {
        if self.from <= self.to {
            self.from <= date && date <= self.to
        } else {
            self.from <= date || date <= self.to
        }
    }
}

/// A town that is another map during festivals.
pub(crate) struct Seasonal {
    pub name: &'static str,
    /// The first festival that is on counts.
    pub festivals: &'static [(&'static Festival, MapId)],
    pub otherwise: MapId,
}

impl Seasonal {
    fn at(&self, date: Date) -> MapId {
        self.festivals
            .iter()
            .find(|(festival, _)| festival.is_on(date))
            .map_or(self.otherwise, |(_, map)| *map)
    }
}

// Utils.au3: GetUtcPacked
fn utc(time: SystemTime) -> Date {
    // A clock before 1970 is wrong anyway
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let minutes = seconds / 60;
    // Counted from 1 March of the year 0, so that the leap day is the last day of a year
    let days = minutes / (24 * 60) + 719_468;
    // 400 years always have the same number of days
    let day = days % 146_097;
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    // From March, months have 31, 30, 31, 30 and 31 days, again and again
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    [month, day, minutes / 60 % 24, minutes % 60].map(|part| part as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const DAY: u64 = 24 * 60 * 60;

    /// Days from 1 January 1970 to 1 January 2026: 56 years, 14 of them leap years.
    const YEAR_2026: u64 = 56 * 365 + 14;

    /// `day` is counted from 0 on 1 January 2026.
    fn at(day: u64, hour: u64, minute: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs((YEAR_2026 + day) * DAY + hour * 3600 + minute * 60)
    }

    #[test]
    fn a_time_becomes_month_day_hour_and_minute() {
        assert_eq!(utc(UNIX_EPOCH), [1, 1, 0, 0]);
        assert_eq!(utc(at(0, 0, 0)), [1, 1, 0, 0]);
        assert_eq!(utc(at(58, 23, 59)), [2, 28, 23, 59]);
        assert_eq!(utc(at(59, 0, 0)), [3, 1, 0, 0]);
        assert_eq!(utc(at(364, 12, 30)), [12, 31, 12, 30]);
        // 2028 is a leap year: 365 + 365 days later, then 31 of January and 28 of February
        assert_eq!(utc(at(730 + 59, 0, 0)), [2, 29, 0, 0]);
        assert_eq!(utc(at(730 + 60, 0, 0)), [3, 1, 0, 0]);
    }

    #[test]
    fn finds_maps_by_name() {
        let now = at(100, 0, 0);
        assert_eq!(by_name("MOUNT_QINKAI", now), Some(MapId(200)));
        // Declared as another constant
        assert_eq!(
            by_name("KAINENG_CENTER_CANTHAN_NEW_YEAR", now),
            Some(MapId(817))
        );
        assert_eq!(by_name("ID_MOUNT_QINKAI", now), None);
        assert_eq!(by_name("", now), None);
    }

    #[test]
    fn a_decorated_town_is_another_map_during_the_festival() {
        let lions_arch = |time| by_name("LIONS_ARCH", time).map(|map| map.0);
        // 1 June. Then Wintersday, 19 December 20:00 to 2 January 20:00
        assert_eq!(lions_arch(at(151, 0, 0)), Some(55));
        assert_eq!(lions_arch(at(352, 19, 59)), Some(55));
        assert_eq!(lions_arch(at(352, 20, 0)), Some(809));
        assert_eq!(lions_arch(at(365, 0, 0)), Some(809));
        assert_eq!(lions_arch(at(1, 20, 0)), Some(809));
        assert_eq!(lions_arch(at(1, 20, 1)), Some(55));
        // 25 October, and 3 February: the name used there is not declared in AutoIt
        assert_eq!(lions_arch(at(297, 0, 0)), Some(808));
        assert_eq!(lions_arch(at(33, 0, 0)), Some(810));
    }

    #[test]
    fn a_festival_changes_only_its_towns() {
        // 1 July, Dragon Festival
        let now = at(181, 0, 0);
        assert_eq!(by_name("KAINENG_CENTER", now), Some(MapId(817)));
        assert_eq!(by_name("SHING_JEA_MONASTERY", now), Some(MapId(815)));
        assert_eq!(by_name("LIONS_ARCH", now), Some(MapId(55)));
    }

    #[test]
    fn a_town_is_found_by_its_usual_number_during_a_festival() {
        // 26 December, Wintersday, and 1 June
        let (festival, june) = (at(359, 0, 0), at(151, 0, 0));
        assert_eq!(at_festival(MapId(55), festival), MapId(809));
        assert_eq!(at_festival(MapId(55), june), MapId(55));
        // Not decorated at Wintersday
        assert_eq!(at_festival(MapId(194), festival), MapId(194));
        assert_eq!(at_festival(MapId(200), festival), MapId(200));
    }

    #[test]
    fn display_names_are_those_of_the_last_list_entry() {
        assert_eq!(display_name(MapId(200)), Some("Mount Qinkai"));
        // $ID_RAISU_PALACE and $ID_RAISU_PALACE_MISSION are both 225
        assert_eq!(display_name(MapId(225)), Some("Raisu Palace Mission"));
        // $ID_TIHARK_ORCHARD_MISSION is not in $MAP_IDS
        assert_eq!(display_name(MapId(518)), None);
    }
}
