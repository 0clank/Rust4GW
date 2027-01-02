//! Levels of foes in both modes, by the wiki.

use rusqlite::Connection;

use super::db::{Sql, all, one};

/// A level in hard mode, or in normal mode with `false`.
type Level = (u8, bool);

/// The columns of a level in its own mode and in the other one.
fn columns((_, is_hard): Level) -> [&'static str; 2] {
    match is_hard {
        true => ["hard", "normal"],
        false => ["normal", "hard"],
    }
}

/// That of most foes.
pub(super) fn usual_in_other_mode(db: &Connection, level: Level) -> Sql<Option<u8>> {
    let [own, other] = columns(level);
    let sql = format!(
        "SELECT {other} FROM foe_level WHERE {own} = ? AND {other} IS NOT NULL
         GROUP BY {other} ORDER BY count(*) DESC, {other} DESC LIMIT 1"
    );
    one(db, &sql, [level.0])
}

/// See [`super::levels_in_other_mode`].
pub(super) fn in_other_mode(
    db: &Connection,
    (map, is_mission): (u32, bool),
    foe: Option<i64>,
    level: Level,
) -> Sql<Vec<u8>> {
    let [own, other] = columns(level);
    let sql = format!(
        "SELECT DISTINCT l.{other} FROM area_foe_level l JOIN area_foe f ON f.id = l.area_foe JOIN area ON area.id = f.area
         JOIN map ON map.location = area.location
         WHERE map.id = ? AND f.foe = ? AND l.{own} = ? AND (area.type = 'Mission') = ? AND l.{other} IS NOT NULL ORDER BY 1"
    );
    for is_mission in [is_mission, !is_mission] {
        let here = all(db, &sql, (map, foe, level.0, is_mission), |row| row.get(0))?;
        if !here.is_empty() {
            return Ok(here);
        }
    }
    let sql = format!(
        "SELECT DISTINCT {other} FROM foe_level WHERE foe = ? AND {own} = ? AND {other} IS NOT NULL ORDER BY 1"
    );
    let anywhere: Vec<u8> = all(db, &sql, (foe, level.0), |row| row.get(0))?;
    // The wiki does not have the recorded level, or another one in its place. Bound Teinai has 24 there, or 24 (28), and was seen with
    // 30 in hard mode. 24 (30) is what most other bosses have
    if anywhere.is_empty() {
        let sql =
            format!("SELECT DISTINCT {other} FROM foe_level WHERE foe = ? AND {other} IS NOT NULL");
        let all: Vec<u8> = all(db, &sql, [foe], |row| row.get(0))?;
        if let [only] = all[..] {
            return Ok(vec![only]);
        }
    }
    let usual = usual_in_other_mode(db, level)?;
    let fits = usual.filter(|it| anywhere.is_empty() || anywhere.contains(it));
    Ok(fits.or(anywhere.last().copied()).into_iter().collect())
}
