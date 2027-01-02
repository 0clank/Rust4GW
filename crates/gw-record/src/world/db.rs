//! `world/world.db`, one SQLite file with everything that is known about the game. The tables are in `schema.sql`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Display;
use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use gw_core::MapId;
use gw_data::outposts;
use rusqlite::{Connection, OpenFlags, OptionalExtension, Params, Row, ToSql};

use super::skills::{self, Skill};
use super::{Answer, FOLDER};

const FILE: &str = "world.db";
const TABLES: &str = include_str!("schema.sql");
/// The version that has only [`TABLES`].
const FIRST_VERSION: i64 = 2;
/// Tables that came later. Each one makes the next version.
const LATER: [&str; 45] = [
    include_str!("heights.sql"),
    include_str!("doors_and_wares.sql"),
    include_str!("bosses.sql"),
    include_str!("animals.sql"),
    include_str!("late_foes.sql"),
    include_str!("guesses.sql"),
    include_str!("party.sql"),
    include_str!("wiki_npcs.sql"),
    include_str!("waves.sql"),
    include_str!("ground_effects.sql"),
    include_str!("shrines.sql"),
    include_str!("foe_habits.sql"),
    include_str!("armor.sql"),
    include_str!("running_foes.sql"),
    include_str!("allies.sql"),
    include_str!("wiki_quests.sql"),
    include_str!("npc_ways.sql"),
    include_str!("npc_kinds.sql"),
    include_str!("foe_weapons.sql"),
    include_str!("foe_reaches.sql"),
    include_str!("foe_prey.sql"),
    include_str!("weapon_drops.sql"),
    include_str!("foe_equipment.sql"),
    include_str!("foe_items.sql"),
    include_str!("foe_damage_types.sql"),
    include_str!("spawn_speeds.sql"),
    include_str!("seen_usual.sql"),
    include_str!("numbers_only.sql"),
    include_str!("characters.sql"),
    include_str!("requirements.sql"),
    include_str!("foe_armies.sql"),
    include_str!("pets.sql"),
    include_str!("wiki_items.sql"),
    include_str!("wiki_pictures.sql"),
    include_str!("runs.sql"),
    include_str!("resting_ground.sql"),
    include_str!("raisu_palace.sql"),
    include_str!("blows.sql"),
    include_str!("icy_ground.sql"),
    include_str!("tahnnakai_temple.sql"),
    include_str!("spots.sql"),
    include_str!("sunjiang_district.sql"),
    include_str!("arborstone.sql"),
    include_str!("poisoned_water.sql"),
    include_str!("eternal_grove.sql"),
];
const VERSION: i64 = FIRST_VERSION + LATER.len() as i64;
/// Several clients can end their runs at the same time.
const WAIT: Duration = Duration::from_secs(60);
/// So many different questions are kept ready.
const STATEMENTS: usize = 128;

pub(super) type Sql<T> = rusqlite::Result<T>;

/// Turns an error of the database into words.
pub(super) trait Said<T> {
    fn said(self) -> Answer<T>;
}

impl<T> Said<T> for Sql<T> {
    fn said(self) -> Answer<T> {
        self.map_err(|error| format!("{FOLDER}/{FILE}: {error}"))
    }
}

fn path(home: &Path) -> PathBuf {
    home.join(FOLDER).join(FILE)
}

thread_local! {
    /// The database that [`keep_open`] has opened, and the folder that it is for.
    static OPEN: RefCell<Option<(PathBuf, Rc<Kept>)>> = const { RefCell::new(None) };
}

/// The database for one question, or the one that is kept open.
pub(super) enum Reading {
    Own(Connection),
    Kept(Rc<Kept>),
}

pub(super) struct Kept {
    db: Connection,
    /// The skills that somebody has asked for, by the question. There are many foes of the same kind on a map.
    skills: RefCell<BTreeMap<(String, String), Vec<Skill>>>,
}

impl Deref for Reading {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        match self {
            Self::Own(db) => db,
            Self::Kept(kept) => &kept.db,
        }
    }
}

impl Reading {
    /// The skills for which `which` is true with this value.
    pub fn skills(&self, which: &str, value: impl Display + ToSql) -> Answer<Vec<Skill>> {
        let ask = || skills::read(self, which, [&value]).said();
        let Self::Kept(kept) = self else {
            return ask();
        };
        let question = (which.to_owned(), value.to_string());
        if let Some(known) = kept.skills.borrow().get(&question) {
            return Ok(known.clone());
        }
        let found = ask()?;
        kept.skills.borrow_mut().insert(question, found.clone());
        Ok(found)
    }
}

/// While somebody has this, all questions of this thread go to the same open database. See [`keep_open`].
#[must_use = "the database is closed when this is dropped"]
pub struct KeptOpen {
    /// Somebody else has opened it before, and closes it.
    is_others: bool,
    /// It belongs to the thread that made it.
    _thread: std::marker::PhantomData<Rc<()>>,
}

impl Drop for KeptOpen {
    fn drop(&mut self) {
        if !self.is_others {
            OPEN.with_borrow_mut(Option::take);
        }
    }
}

/// Opening the database takes longer than most questions, because SQLite reads all tables and views first. So whoever has many
/// questions keeps it open, but not for longer than that: on Windows nobody can replace the file meanwhile, as `git pull` does.
/// If this thread has it open already, it stays open for as long as it would have without this.
pub fn keep_open(home: &Path) -> Answer<KeptOpen> {
    let is_open = |it: &Option<(PathBuf, _)>| it.as_ref().is_some_and(|(of, _)| of == home);
    let is_others = OPEN.with_borrow(is_open);
    if !is_others {
        let kept = Rc::new(Kept {
            db: open(home)?,
            skills: RefCell::default(),
        });
        OPEN.with_borrow_mut(|it| *it = Some((home.to_owned(), kept)));
    }
    Ok(KeptOpen {
        is_others,
        _thread: std::marker::PhantomData,
    })
}

/// Only for questions. Without a file, all tables are empty.
pub(super) fn read(home: &Path) -> Answer<Reading> {
    let kept = OPEN.with_borrow(|it| {
        let (of, db) = it.as_ref()?;
        (of == home).then(|| db.clone())
    });
    match kept {
        Some(db) => Ok(Reading::Kept(db)),
        None => open(home).map(Reading::Own),
    }
}

/// As [`read`], but always a new one, for those who change how it works.
pub(super) fn open(home: &Path) -> Answer<Connection> {
    let path = path(home);
    let db = if path.exists() {
        // Not read only: after a crash the first one who opens it has to put it in order
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let db = Connection::open_with_flags(path, flags).said()?;
        prepare(&db).said()?;
        check(&db)?;
        db
    } else {
        let db = Connection::open_in_memory().said()?;
        db.execute_batch(TABLES).said()?;
        for tables in LATER {
            db.execute_batch(tables).said()?;
        }
        prepare(&db).said()?;
        db
    };
    db.pragma_update(None, "query_only", true).said()?;
    Ok(db)
}

/// Makes the file if there is none. Nobody else can change it until this is closed, and without [`keep`] nothing is changed.
pub(super) fn change(home: &Path) -> Answer<Connection> {
    let path = path(home);
    let folder = home.join(FOLDER);
    fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let db = Connection::open(path).said()?;
    prepare(&db).said()?;
    db.execute_batch("BEGIN IMMEDIATE").said()?;
    let tables: i64 = one(&db, "SELECT count(*) FROM sqlite_master", [])
        .said()?
        .unwrap_or_default();
    if tables == 0 {
        db.execute_batch(TABLES).said()?;
        db.pragma_update(None, "user_version", FIRST_VERSION)
            .said()?;
    }
    for (before, tables) in (FIRST_VERSION..).zip(LATER) {
        if version(&db)? == before {
            db.execute_batch(tables).said()?;
            db.pragma_update(None, "user_version", before + 1).said()?;
        }
    }
    check(&db)?;
    Ok(db)
}

/// Writes all changes at once.
pub(super) fn keep(db: &Connection) -> Answer<()> {
    db.execute_batch("COMMIT").said()
}

fn prepare(db: &Connection) -> Sql<()> {
    db.busy_timeout(WAIT)?;
    db.set_prepared_statement_cache_capacity(STATEMENTS);
    // SQLite only looks at the relations if it is told so each time
    db.pragma_update(None, "foreign_keys", true)
}

fn version(db: &Connection) -> Answer<i64> {
    let version = db.pragma_query_value(None, "user_version", |row| row.get(0));
    version.said()
}

fn check(db: &Connection) -> Answer<()> {
    match version(db)? {
        VERSION => Ok(()),
        _ => Err(format!(
            "{FOLDER}/{FILE} is of another version of this program"
        )),
    }
}

/// All rows.
pub(super) fn all<T>(
    db: &Connection,
    sql: &str,
    values: impl Params,
    read: impl FnMut(&Row<'_>) -> Sql<T>,
) -> Sql<Vec<T>> {
    db.prepare_cached(sql)?.query_map(values, read)?.collect()
}

/// The first value of the first row.
pub(super) fn one<T: rusqlite::types::FromSql>(
    db: &Connection,
    sql: &str,
    values: impl Params,
) -> Sql<Option<T>> {
    let mut statement = db.prepare_cached(sql)?;
    statement.query_row(values, |row| row.get(0)).optional()
}

/// Changes something and gives the number of the new row.
pub(super) fn put(db: &Connection, sql: &str, values: impl Params) -> Sql<i64> {
    db.prepare_cached(sql)?.execute(values)?;
    Ok(db.last_insert_rowid())
}

/// The number of a location, which is new if nothing was known about it.
pub(super) fn location(db: &Connection, name: &str) -> Sql<i64> {
    match one(db, "SELECT id FROM location WHERE name = ?", [name])? {
        Some(id) => Ok(id),
        None => put(db, "INSERT INTO location (name) VALUES (?)", [name]),
    }
}

/// Names of the game's list that the wiki spells in another way.
const OTHER_NAMES: [(&str, &str); 12] = [
    ("Archipelago", "Archipelagos"),
    ("Ascalon Footills", "Ascalon Foothills"),
    ("Chuurhir Fields", "Churrhir Fields"),
    ("Cliffs of Dojok", "Cliffs of Dohjok"),
    ("HoldingsOfChokhin", "Holdings of Chokhin"),
    ("Island of Shekhah", "Island of Shehkah"),
    ("Lahteda Bog", "Lahtenda Bog"),
    ("Melandus Hope", "Melandru's Hope"),
    ("Plain of Jarin", "Plains of Jarin"),
    ("Tahnakai Temple Explorable", "Tahnnakai Temple"),
    ("The Floodplain of Mahkelen", "The Floodplain of Mahnkelon"),
    ("The Masoleum", "The Mausoleum"),
];

/// The game's list has names such as "Minister Chos Estate Explorable" for what the wiki calls "Minister Cho's Estate", and
/// "Jade Flats Luxon" for "Jade Flats (Luxon)". Those of some outposts are further off, such as "Tahnakai Temple" for "Tahnnakai
/// Temple", but [`gw_data::outposts`] has the title of their page. A mission such as "Unwaking Waters Mission" has the name of its
/// area in the wiki, also if its outpost has the same number, as "Raisu Palace Mission".
fn location_of_map(db: &Connection, map: u32, name: &str) -> Sql<i64> {
    let other = OTHER_NAMES.into_iter().find(|(game, _)| *game == name);
    let name = other.map_or(name, |(_, wiki)| wiki);
    let known = "SELECT id FROM location WHERE name = ?1";
    if let Some(id) = one(db, known, [name])? {
        return Ok(id);
    }
    if let Some(name) = name.strip_suffix(" Explorable") {
        let same = "SELECT id FROM location WHERE replace(name, '''', '') IN (?1, ?1 || ' (explorable area)') \
                    ORDER BY length(name) DESC LIMIT 1";
        if let Some(id) = one(db, same, [name])? {
            return Ok(id);
        }
    }
    let same = "SELECT id FROM location WHERE \
                replace(replace(replace(replace(name, '''', ''), ',', ''), '(', ''), ')', '') = ?1 COLLATE NOCASE";
    if let Some(id) = one(db, same, [name])? {
        return Ok(id);
    }
    if let Some(name) = name.strip_suffix(" Mission") {
        let same = "SELECT location.id FROM location JOIN area ON area.location = location.id \
                    WHERE type = 'Mission' AND replace(replace(name, '''', ''), ',', '') = ?1 COLLATE NOCASE";
        if let Some(id) = one(db, same, [name])? {
            return Ok(id);
        }
    }
    let outpost = outposts::all().iter().find(|it| it.id == MapId(map));
    if let Some(outpost) = outpost
        && let Some(id) = one(db, known, [outpost.name])?
    {
        return Ok(id);
    }
    location(db, name)
}

/// Makes sure that a map is there.
pub(super) fn map(db: &Connection, id: u32, name: Option<&str>) -> Sql<()> {
    if one::<i64>(db, "SELECT id FROM map WHERE id = ?", [id])?.is_none() {
        let location = name.map(|name| location_of_map(db, id, name)).transpose()?;
        let sql = "INSERT INTO map (id, location) VALUES (?, ?)";
        put(db, sql, (id, location))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn the_database_stays_open_until_the_first_one_who_opened_it_is_done() {
        let home = Path::new("no folder");
        let is_kept = || matches!(read(home).unwrap(), Reading::Kept(_));
        let first = keep_open(home).unwrap();
        drop(keep_open(home).unwrap());
        assert!(is_kept());
        drop(first);
        assert!(!is_kept());
    }
}
