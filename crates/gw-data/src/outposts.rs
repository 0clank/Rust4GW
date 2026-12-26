//! All towns and outposts, from `outposts.txt`. Its first lines say where the list comes from.

use std::sync::LazyLock;

use gw_core::MapId;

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
    })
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
        };
        assert!(all().contains(&seitung));
    }
}
