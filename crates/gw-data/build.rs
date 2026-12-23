//! Takes what runes, insignias and weapon mods do out of `world/world.db`, so that the programs have it without the file.

use std::error::Error;
use std::path::Path;
use std::{env, fs};

use rusqlite::{Connection, OpenFlags, Row};
use serde_json::{Map, Value, json};

const FILE: &str = "../../world/world.db";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed={FILE}");
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY;
    let db = Connection::open_with_flags(FILE, flags)?;
    let mut kinds = Map::new();
    let sql = "SELECT id, kind, name, profession, mod FROM upgrade ORDER BY id";
    let upgrades = all(&db, sql, 0, |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, Option<String>>(3)?,
            row.get::<_, String>(4)?,
        ))
    })?;
    for (id, kind, name, profession, mod_name) in upgrades {
        let mut upgrade = json!({ "name": name, "mod": mod_name, "gives": gives(&db, id)? });
        if ["runes", "insignias"].contains(&kind.as_str()) {
            upgrade["profession"] = profession.into();
        } else {
            let sql = "SELECT weapon_kind FROM upgrade_fits WHERE upgrade = ? ORDER BY place";
            upgrade["fits"] = texts(&db, sql, id)?.into();
        }
        let list = kinds.entry(kind).or_insert_with(|| json!([]));
        if let Value::Array(list) = list {
            list.push(upgrade);
        }
    }
    let to = Path::new(&env::var("OUT_DIR")?).join("upgrades.json");
    fs::write(to, Value::Object(kinds).to_string())?;
    Ok(())
}

fn gives(db: &Connection, upgrade: i64) -> rusqlite::Result<Vec<Value>> {
    let sql = "SELECT id, what, amount, against, only_if, chance, once, text FROM upgrade_effect \
               WHERE upgrade = ? ORDER BY place";
    let mut effects = all(db, sql, upgrade, |row| {
        let effect = json!({
            "what": row.get::<_, String>(1)?,
            "amount": row.get::<_, Option<i64>>(2)?.unwrap_or_default(),
            "against": row.get::<_, Option<String>>(3)?,
            "when": row.get::<_, Option<String>>(4)?,
            "chance": row.get::<_, Option<i64>>(5)?,
            "once": row.get::<_, bool>(6)?,
            "text": row.get::<_, Option<String>>(7)?,
        });
        Ok((row.get::<_, i64>(0)?, effect))
    })?;
    for (id, effect) in &mut effects {
        let sql = "SELECT of FROM upgrade_effect_of WHERE effect = ? ORDER BY place";
        effect["of"] = texts(db, sql, *id)?.into();
        let sql = "SELECT body_part, amount FROM upgrade_effect_piece WHERE effect = ?";
        let pieces = all(db, sql, *id, |row| {
            Ok((row.get::<_, String>(0)?, Value::from(row.get::<_, i64>(1)?)))
        })?;
        if !pieces.is_empty() {
            effect["by_piece"] = Value::Object(pieces.into_iter().collect());
        }
    }
    Ok(effects.into_iter().map(|(_, effect)| effect).collect())
}

fn texts(db: &Connection, sql: &str, id: i64) -> rusqlite::Result<Vec<String>> {
    all(db, sql, id, |row| row.get(0))
}

/// The rows for the thing with this number, if the question has a place for it.
fn all<T>(
    db: &Connection,
    sql: &str,
    id: i64,
    read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
) -> rusqlite::Result<Vec<T>> {
    let mut statement = db.prepare_cached(sql)?;
    match statement.parameter_count() {
        0 => statement.query_map([], read)?.collect(),
        _ => statement.query_map([id], read)?.collect(),
    }
}
