//! The tables about armor, weapons and what can be put on them.

use rusqlite::types::Value;
use rusqlite::{Connection, Params};

use super::Answer;
use super::db::{Said, Sql, all};

/// One line for each weapon, upgrade and armor of a profession with `wanted` in the name.
pub(super) fn show(db: &Connection, wanted: &str) -> Answer<String> {
    let found = || -> Sql<Vec<String>> {
        let named = "instr(lower(name), lower(?)) > 0";
        let mut lines = with_names(
            db,
            &format!("SELECT 'armor' AS '', name, armor FROM profession WHERE {named}"),
            [wanted],
        )?;
        let pieces = "SELECT 'armor' AS '', profession AS name, body_part, health, energy, energy_regeneration \
                      FROM armor_piece WHERE instr(lower(profession), lower(?)) > 0 \
                      AND (health <> 0 OR energy <> 0 OR energy_regeneration <> 0)";
        lines.extend(with_names(db, pieces, [wanted])?);
        let weapons = format!(
            "SELECT 'weapon' AS '', *, (SELECT group_concat(damage_type, ' or ') FROM weapon_damage_type \
             WHERE weapon = name) AS damage_type FROM weapon WHERE {named}"
        );
        lines.extend(with_names(db, &weapons, [wanted])?);
        let sql =
            format!("SELECT id, kind, name, profession FROM upgrade WHERE {named} ORDER BY id");
        let upgrades = all(db, &sql, [wanted], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })?;
        for (id, kind, name, profession) in upgrades {
            let mut line = format!("{kind}: {name}");
            if let Some(profession) = profession {
                line += &format!(", {profession}");
            }
            let sql = "SELECT weapon_kind FROM upgrade_fits WHERE upgrade = ? ORDER BY place";
            let fits: Vec<String> = all(db, sql, [id], |row| row.get(0))?;
            if !fits.is_empty() {
                line += &format!(", for {}", fits.join(", "));
            }
            let sql = "SELECT what AS '', amount AS '', \
                       (SELECT group_concat(body_part || ' ' || amount, ', ') FROM upgrade_effect_piece WHERE effect = id) \
                       AS by_piece, \
                       (SELECT group_concat(of, ', ') FROM upgrade_effect_of WHERE effect = id) AS of, \
                       against, only_if AS '', chance, nullif(once, 0) AS once, text AS '' \
                       FROM upgrade_effect WHERE upgrade = ? ORDER BY place";
            line += &format!(". {}", with_names(db, sql, [id])?.join("; "));
            lines.push(line);
        }
        Ok(lines)
    };
    let lines = found().said()?;
    match lines.is_empty() {
        true => Err(format!("no gear fits {wanted}")),
        false => Ok(lines.join("\n")),
    }
}

/// A text for each row: what is in it, each with the name of its column.
fn with_names(db: &Connection, sql: &str, values: impl Params) -> Sql<Vec<String>> {
    let mut statement = db.prepare_cached(sql)?;
    let names: Vec<_> = statement
        .column_names()
        .map(|it| it.replace('_', " "))
        .collect();
    let rows = statement.query_map(values, |row| {
        let mut parts = Vec::new();
        for (place, name) in names.iter().enumerate() {
            let value = match row.get(place)? {
                Value::Null | Value::Blob(_) => continue,
                Value::Integer(number) => number.to_string(),
                Value::Real(number) => number.to_string(),
                Value::Text(text) => text,
            };
            parts.push(format!("{name} {value}").trim().to_owned());
        }
        Ok(parts.join(", "))
    })?;
    rows.collect()
}
