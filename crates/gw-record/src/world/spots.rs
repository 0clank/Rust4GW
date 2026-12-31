//! The tables about where the party fought and died, and where loot lay. The website makes heatmaps of them.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::Connection;

use super::Point;
use super::db::{self, Sql, one, put};
use super::party::{CALM, is_harm};
use super::runs::{is_coins, name_of};
use crate::entry::{Side, What};

/// Sides of the squares in which the time of fights is counted.
const SQUARE: i32 = 250;

/// The middle of the square with this point.
fn square(at: Point) -> Point {
    let middle = |it: i32| it.div_euclid(SQUARE) * SQUARE + SQUARE / 2;
    (middle(at.0), middle(at.1))
}

/// The spots of one stay on a map.
#[derive(Default)]
pub(super) struct Spots {
    is_hard: bool,
    members: usize,
    me: Option<u32>,
    /// Of the party, with those who are no own heroes. `None`: not seen yet.
    party: BTreeMap<u32, Option<Point>>,
    foes: BTreeSet<u32>,
    last_hit: Option<u64>,
    /// When the time of the player was last counted.
    counted: u64,
    /// Since the last hit, in milliseconds. It belongs to the fight only if that goes on.
    lately: BTreeMap<Point, u64>,
    /// How many, or how many milliseconds.
    found: BTreeMap<(&'static str, Point), u64>,
}

impl Spots {
    pub fn hears(&mut self, t: u64, what: &What) {
        match what {
            What::Party { hard_mode, members } => {
                self.is_hard = *hard_mode;
                self.members = self.members.max(members.len());
            }
            What::Seen { agent, side, .. } => {
                // Its number can have belonged to somebody else
                self.foes.remove(agent);
                match side {
                    Side::Me | Side::Hero | Side::Party => {
                        self.party.entry(*agent).or_default();
                        if *side == Side::Me {
                            self.me = Some(*agent);
                        }
                    }
                    Side::Foe => {
                        self.foes.insert(*agent);
                    }
                    _ => {}
                }
            }
            What::Places { all } => {
                self.count(t);
                for place in all.iter().filter(|place| place.is_on_map()) {
                    if let Some(at) = self.party.get_mut(&place.a) {
                        *at = Some((place.x, place.y));
                    }
                }
            }
            // Whoever has no place yet was dead before
            What::Died { agent } => {
                if let Some(Some(at)) = self.party.get(agent) {
                    *self.found.entry(("death", *at)).or_default() += 1;
                }
            }
            What::Hit {
                agent,
                by,
                name,
                part,
                ..
            } if is_harm(name.as_deref(), *part)
                && self.foes.contains(agent) != self.foes.contains(by) =>
            {
                self.count(t);
                let last = self.last_hit.replace(t);
                let time = std::mem::take(&mut self.lately);
                if last.is_some_and(|last| t.saturating_sub(last) <= CALM) {
                    for (at, millis) in time {
                        *self.found.entry(("fight", at)).or_default() += millis;
                    }
                }
            }
            What::Dropped {
                kind, rarity, x, y, ..
            } => {
                let name = if is_coins(*kind) {
                    Some("coins")
                } else {
                    rarity.and_then(name_of)
                };
                if let Some(name) = name {
                    *self.found.entry((name, (*x, *y))).or_default() += 1;
                }
            }
            _ => {}
        }
    }

    /// The time since it was last counted belongs to where the player has been.
    fn count(&mut self, t: u64) {
        let time = t.saturating_sub(std::mem::replace(&mut self.counted, t));
        let me = self
            .me
            .and_then(|me| self.party.get(&me).copied().flatten());
        if let (Some(at), Some(_)) = (me, self.last_hit) {
            *self.lately.entry(square(at)).or_default() += time;
        }
    }

    /// Gives whether it is new. A stay that is in already is not added again, and one in which nothing happened is left out.
    pub fn add(self, db: &Connection, map: u32, name: Option<&str>, visit: &str) -> Sql<bool> {
        let sql = "SELECT 1 FROM seen_stay WHERE recording = ?";
        if self.found.is_empty() || one::<i64>(db, sql, [visit])?.is_some() {
            return Ok(false);
        }
        db::map(db, map, name)?;
        put(
            db,
            "INSERT INTO seen_stay VALUES (?, ?, ?, ?)",
            (visit, map, self.is_hard, self.members),
        )?;
        for ((what, (x, y)), amount) in self.found {
            let sql = "INSERT INTO seen_spot VALUES (?, ?, ?, ?, ?)";
            put(db, sql, (visit, what, x, y, amount as i64))?;
        }
        Ok(true)
    }
}
