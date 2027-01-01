//! All towns and outposts, from `outposts.txt`. Its first lines say where the list comes from.

use std::sync::LazyLock;

use gw_core::MapId;

use crate::{connections, maps};

const LIST: &str = include_str!("outposts.txt");

static ALL: LazyLock<Vec<Outpost>> = LazyLock::new(|| {
    let lines = LIST.lines().filter(|line| !line.starts_with('#'));
    lines.filter_map(outpost).collect()
});

/// A town or an outpost, also one from which a mission begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outpost {
    /// Without a festival, see [`crate::maps::at_festival`].
    pub id: MapId,
    /// `town`, `outpost` or `mission`.
    pub kind: &'static str,
    /// Such as `Eye of the North`, or `Core` for those on the Battle Isles.
    pub campaign: &'static str,
    /// Such as `Shing Jea Island`.
    pub region: &'static str,
    /// The title of its page in the wiki.
    pub name: &'static str,
    /// So many can be in a party there. Nothing if nobody has looked it up yet.
    pub party: Option<usize>,
}

/// Sorted by campaign, and in each by region.
pub fn all() -> &'static [Outpost] {
    &ALL
}

fn outpost(line: &'static str) -> Option<Outpost> {
    let mut parts = line.split('\t');
    let mut next = || parts.next();
    Some(Outpost {
        id: MapId(next()?.parse().ok()?),
        kind: next()?,
        campaign: next()?,
        region: next()?,
        name: next()?,
        party: next()?.parse().ok(),
    })
}

/// How many can go to a map at most. That is up to the outpost from which they leave, so it is the largest party of all outposts that
/// have an exit to it. For the few areas without one, the next outposts on the way count. One can bring more people from further
/// away, but that is not how the area is usually played. Nothing if no way there is known.
// https://wiki.guildwars.com/wiki/Vanquisher: "The areas on the Western and Eastern halves of Shing Jea Island can only be vanquished
// with a maximum party size of 4 or 6, respectively"
pub fn largest_party(map: MapId) -> Option<usize> {
    let party_of = |map: MapId| all().iter().find(|it| it.id == map)?.party;
    let map = maps::without_festival(map);
    if let Some(party) = party_of(map) {
        return Some(party);
    }
    let mut seen = vec![map];
    let mut last = 0;
    while last < seen.len() {
        let first = last;
        last = seen.len();
        for at in first..last {
            for exit in connections::exits(seen[at]) {
                if !seen.contains(&exit.to) {
                    seen.push(exit.to);
                }
            }
        }
        let parties = seen[last..].iter().filter_map(|it| party_of(*it));
        if let Some(party) = parties.max() {
            return Some(party);
        }
    }
    None
}

/// The outposts from which a party can walk to a map, the nearest first, and through how many exits it has to go. Empty if no way
/// there is known. Not every way is open to every character.
pub fn around(map: MapId) -> Vec<(usize, &'static Outpost)> {
    let map = maps::without_festival(map);
    let mut seen = vec![(0, map)];
    let mut next = 0;
    while let Some(&(exits, at)) = seen.get(next) {
        next += 1;
        // Every exit leads back as well
        for exit in connections::exits(at) {
            if !seen.iter().any(|(_, it)| *it == exit.to) {
                seen.push((exits + 1, exit.to));
            }
        }
    }
    let outpost = |(exits, map)| {
        let found = all().iter().find(|it| it.id == map)?;
        Some((exits, found))
    };
    seen.into_iter().filter_map(outpost).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_of_the_list_can_be_read() {
        let lines = LIST.lines().filter(|line| !line.starts_with('#'));
        assert_eq!(all().len(), lines.count());
        let seitung = Outpost {
            id: MapId(250),
            kind: "outpost",
            campaign: "Factions",
            region: "Shing Jea Island",
            name: "Seitung Harbor",
            party: Some(6),
        };
        assert!(all().contains(&seitung));
    }

    // The exits and the party sizes are on the pages of the wiki
    #[test]
    fn the_largest_outpost_next_to_a_map_says_how_many_can_go_there() {
        let most = |map| largest_party(MapId(map));
        // Panjiang Peninsula, from Tsumei Village
        assert_eq!(most(235), Some(4));
        // Zen Daijun and Jaya Bluffs, from Seitung Harbor. The mission of Zen Daijun begins in its own outpost
        assert_eq!([246, 196, 213].map(most), [Some(6); 3]);
        // Archipelagos, from Cavalon and others
        assert_eq!(most(198), Some(8));
        // Diessa Lowlands, from Grendich Courthouse and the outpost of Nolani Academy
        assert_eq!(most(13), Some(4));
        // No outpost is next to Cursed Lands. The one behind it is the Temple of the Ages
        assert_eq!(most(56), Some(8));
        // The outpost itself, and somewhere without any way there
        assert_eq!([most(250), most(1)], [Some(6), None]);
    }
    #[test]
    fn the_outposts_around_an_area_come_with_their_way() {
        let first = |map: u32, count| -> Vec<_> {
            let found = around(MapId(map)).into_iter().take(count);
            found
                .map(|(exits, outpost)| (exits, outpost.name))
                .collect()
        };
        // https://wiki.guildwars.com/wiki/Cursed_Lands: exits only to The Black Curtain and Nebo Terrace, and the Temple of the
        // Ages is next to the first
        assert_eq!(first(56, 1), [(2, "Temple of the Ages")]);
        // https://wiki.guildwars.com/wiki/Panjiang_Peninsula
        assert_eq!(first(235, 1), [(1, "Tsumei Village")]);
        // The outpost itself, and somewhere without any way there
        assert_eq!(first(250, 1), [(0, "Seitung Harbor")]);
        assert_eq!(first(1, 1), []);
    }
}
