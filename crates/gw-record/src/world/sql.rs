//! Any question to the database, and changes by hand.

use std::path::Path;
use std::time::{Duration, Instant};

use rusqlite::fallible_iterator::FallibleIterator;
use rusqlite::limits::Limit;
use rusqlite::types::ValueRef;
use rusqlite::{Batch, Connection, Statement};

use super::Answer;
use super::db::{self, Said, Sql, all};

/// How many rows are shown.
const MOST_ROWS: usize = 200;
/// A question that takes longer has a mistake, such as tables that are not joined.
const TIME: Duration = Duration::from_secs(10);
/// After so many steps of SQLite the time is looked at.
const STEPS: i32 = 10_000;

/// Runs SQL and gives the rows as text, with tabs between the columns. `.schema` gives all tables with their notes, and
/// `.schema NAME` one of them. Changes are refused unless `is_change`, and then either all or none of them are kept.
pub fn sql(home: &Path, text: &str, is_change: bool) -> Answer<String> {
    let mut db = match is_change {
        true => db::change(home)?,
        false => db::open(home)?,
    };
    if let Some(name) = text.trim().strip_prefix(".schema") {
        return schema(&db, name.trim());
    }
    // No other file is read or written
    db.set_limit(Limit::SQLITE_LIMIT_ATTACHED, 0).said()?;
    let start = Instant::now();
    db.progress_handler(STEPS, Some(move || start.elapsed() > TIME))
        .said()?;
    let before = db.total_changes();
    let mut parts = Vec::new();
    let mut batch = Batch::new(&db, text);
    while let Some(mut statement) = batch.next().said()? {
        if !is_change && !statement.readonly() {
            return Err("this changes the database, which has to be asked for".into());
        }
        if statement.column_count() == 0 {
            statement.raw_execute().said()?;
        } else {
            parts.push(rows(&mut statement).said()?);
        }
    }
    if is_change {
        let count = db.total_changes() - before;
        db::keep(&db)?;
        parts.push(format!("{count} rows changed"));
    }
    Ok(parts.join("\n\n"))
}

fn schema(db: &Connection, name: &str) -> Answer<String> {
    let sql = "SELECT sql FROM sqlite_master WHERE type IN ('table', 'view') AND sql IS NOT NULL AND ?1 IN ('', name) \
               ORDER BY rowid";
    let found: Vec<String> = all(db, sql, [name], |row| row.get(0)).said()?;
    match found.is_empty() {
        true => Err(format!("there is no table {name}")),
        false => Ok(found.join(";\n\n")),
    }
}

fn rows(statement: &mut Statement<'_>) -> Sql<String> {
    let mut lines = vec![statement.column_names().collect::<Vec<_>>().join("\t")];
    let columns = statement.column_count();
    let mut rows = statement.raw_query();
    while let Some(row) = rows.next()? {
        if lines.len() > MOST_ROWS {
            lines.push(format!(
                "Only the first {MOST_ROWS} rows. Add a WHERE, or a LIMIT with an OFFSET"
            ));
            break;
        }
        let mut values = Vec::new();
        for column in 0..columns {
            values.push(match row.get_ref(column)? {
                ValueRef::Null => String::new(),
                ValueRef::Integer(number) => number.to_string(),
                ValueRef::Real(number) => number.to_string(),
                ValueRef::Text(text) => String::from_utf8_lossy(text).replace(['\t', '\n'], " "),
                ValueRef::Blob(_) => "?".into(),
            });
        }
        lines.push(values.join("\t"));
    }
    Ok(lines.join("\n"))
}
