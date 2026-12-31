//! The tables about recorded runs: how long they took, and what dropped.

use std::collections::BTreeMap;

use gw_data::{ITEM_TYPES, RARITIES};
use rusqlite::Connection;

use super::db::{self, Sql, one, put};
use crate::entry::What;

/// In the game, and here.
// GWA2_ID_Items.au3: RARITY_NAMES
const NAMES: [(&str, &str); 5] = [
    ("RARITY_WHITE", "white"),
    ("RARITY_BLUE", "blue"),
    ("RARITY_PURPLE", "purple"),
    ("RARITY_GOLD", "gold"),
    ("RARITY_GREEN", "green"),
];

pub(super) fn name_of(rarity: u32) -> Option<&'static str> {
    let is_it = |name: &str| RARITIES.id(name).is_some_and(|id| id.0 == rarity);
    let mut names = NAMES.iter();
    names.find(|(name, _)| is_it(name)).map(|(_, name)| *name)
}

pub(super) fn is_coins(kind: u32) -> bool {
    ITEM_TYPES
        .id("TYPE_MONEY")
        .is_some_and(|money| money.0 == kind)
}

/// What one stay on a map gave.
#[derive(Default)]
pub(super) struct Haul {
    party: usize,
    /// Dead and left at first, and in the end.
    first: Option<(u32, u32)>,
    last: (u32, u32),
    /// When the number of dead foes last changed.
    ended: u64,
    coins: u32,
    items: BTreeMap<&'static str, u32>,
}

impl Haul {
    /// `t` is the time since the player got to the map.
    pub fn hears(&mut self, t: u64, what: &What) {
        match what {
            What::Party { members, .. } => self.party = self.party.max(members.len()),
            What::Vanquish { killed, left } => {
                if self.first.is_some() && *killed != self.last.0 {
                    self.ended = t;
                }
                self.first.get_or_insert((*killed, *left));
                self.last = (*killed, *left);
            }
            What::Dropped {
                kind,
                rarity,
                quantity,
                ..
            } => {
                if is_coins(*kind) {
                    self.coins += quantity;
                } else if let Some(name) = rarity.and_then(name_of) {
                    *self.items.entry(name).or_default() += 1;
                }
            }
            _ => {}
        }
    }

    /// Gives whether it is new. A stay that is in already is not added again, and one in which nobody died is not a run.
    pub fn add(self, db: &Connection, map: u32, name: Option<&str>, visit: &str) -> Sql<bool> {
        let (before, _) = self.first.unwrap_or_default();
        let (dead, left) = self.last;
        let killed = dead.saturating_sub(before);
        let sql = "SELECT 1 FROM seen_run WHERE recording = ?";
        if killed == 0 || one::<i64>(db, sql, [visit])?.is_some() {
            return Ok(false);
        }
        db::map(db, map, name)?;
        let sql = "INSERT INTO seen_run (recording, map, party, seconds, dead_before, killed, still_left, coins) VALUES (?, ?, ?, ?, ?, ?, ?, ?)";
        let seconds = self.ended / 1_000;
        let values = (
            visit, map, self.party, seconds, before, killed, left, self.coins,
        );
        put(db, sql, values)?;
        for (rarity, count) in self.items {
            put(
                db,
                "INSERT INTO seen_run_drop VALUES (?, ?, ?)",
                (visit, rarity, count),
            )?;
        }
        Ok(true)
    }
}
