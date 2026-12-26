//! Foes that do not behave like most others.

use std::path::Path;

use super::db::{self, Said};
use super::{Answer, KnownKind};

/// Foes that fight each other.
#[derive(Clone, Debug, PartialEq)]
pub struct Rivals {
    pub one: Whom,
    /// `None`: all others of the map.
    pub other: Option<Whom>,
}

/// A kind of creature, or what the names of some foes begin with.
#[derive(Clone, Debug, PartialEq)]
pub struct Whom(pub String);

impl Whom {
    pub fn fits(&self, name: &str, foe: Option<&KnownKind>) -> bool {
        let own = self.0.as_bytes();
        let begins = |name: &str| {
            let start = name.as_bytes().get(..own.len());
            start.is_some_and(|start| start.eq_ignore_ascii_case(own))
        };
        let creature = foe.and_then(|foe| foe.creature.as_deref());
        begins(name)
            || foe.is_some_and(|foe| begins(&foe.name))
            || creature.is_some_and(|it| it.eq_ignore_ascii_case(&self.0))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Habits {
    /// Fights only after it was attacked.
    pub is_passive: bool,
    /// Stays where it is, whatever happens.
    pub never_moves: bool,
    /// Moves only to get out of lasting area damage.
    pub only_flees: bool,
}

/// The foes of a map that fight each other in hard mode. If nobody has said anything about this map, they are those that do so
/// elsewhere: a guess, as the wiki says that it is not the same on all maps.
pub fn rivals(home: &Path, map: u32) -> Answer<Vec<Rivals>> {
    let db = db::read(home)?;
    let get = |row: &rusqlite::Row| {
        Ok(Rivals {
            one: Whom(row.get(0)?),
            other: row.get::<_, Option<String>>(1)?.map(Whom),
        })
    };
    let here = "SELECT one, other FROM foe_rival r JOIN map m ON m.location = r.location WHERE m.id = ? ORDER BY r.id";
    let here = db::all(&db, here, [map], get).said()?;
    if !here.is_empty() {
        return Ok(here);
    }
    let elsewhere = "SELECT one, other FROM foe_rival WHERE other IS NOT NULL GROUP BY one, other ORDER BY min(id)";
    db::all(&db, elsewhere, [], get).said()
}

/// The habits of the foe with this number in the database.
pub fn habits(home: &Path, foe: i64) -> Answer<Habits> {
    let sql = "SELECT habit FROM foe_habit WHERE foe = ?";
    let get = |row: &rusqlite::Row| row.get::<_, String>(0);
    let found = db::all(&*db::read(home)?, sql, [foe], get).said()?;
    let has = |habit: &str| found.iter().any(|it| it == habit);
    Ok(Habits {
        is_passive: has("passive"),
        never_moves: has("never_moves"),
        only_flees: has("only_flees"),
    })
}
