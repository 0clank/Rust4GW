//! What the wiki says about NPCs: what they do and have, and on which maps. Where they stand is only known from recordings.

use std::fmt::Write as _;

use rusqlite::{Connection, Row};

use super::db::{Sql, all};

/// The one of the wiki that belongs to a recorded NPC: the same name on the same map.
pub(super) fn of(db: &Connection, map: u32, name: &str) -> Sql<Vec<i64>> {
    let sql = "SELECT DISTINCT wiki_npc FROM npc_of_wiki JOIN npc ON npc.id = npc WHERE map = ? AND npc.name = ?";
    all(db, sql, (map, name), |row| row.get(0))
}

/// All that have this in their name, in what they do, in what one gets from them or in one of their quests.
pub(super) fn find(db: &Connection, wanted: &str) -> Sql<Vec<i64>> {
    let sql = "SELECT id FROM wiki_npc WHERE instr(lower(name), lower(?1)) > 0 \
               OR id IN (SELECT npc FROM wiki_npc_service WHERE instr(lower(service), lower(?1)) > 0) \
               OR id IN (SELECT npc FROM wiki_npc_ware WHERE instr(lower(name), lower(?1)) > 0) \
               OR id IN (SELECT npc FROM wiki_npc_quest WHERE instr(lower(quest), lower(?1)) > 0) \
               ORDER BY name, id";
    all(db, sql, [wanted], |row| row.get(0))
}

/// Those that are on a map.
pub(super) fn on_map(db: &Connection, map: u32) -> Sql<Vec<i64>> {
    let sql = "SELECT DISTINCT wiki_npc.id FROM map \
               JOIN location_key AS here ON here.location = map.location \
               JOIN location_key AS there ON there.key = here.key \
               JOIN wiki_npc_location ON wiki_npc_location.location = there.location \
               JOIN wiki_npc ON wiki_npc.id = wiki_npc_location.npc \
               WHERE map.id = ? ORDER BY wiki_npc.name, wiki_npc.id";
    all(db, sql, [map], |row| row.get(0))
}

/// Those that are on a map and that no recording has there.
pub(super) fn not_recorded(db: &Connection, map: u32) -> Sql<Vec<i64>> {
    let sql = "SELECT wiki_npc FROM npc_of_wiki JOIN npc ON npc.id = npc WHERE map = ?";
    let recorded: Vec<i64> = all(db, sql, [map], |row| row.get(0))?;
    let mut left = on_map(db, map)?;
    left.retain(|id| !recorded.contains(id));
    Ok(left)
}

/// Who it is and what it does, in one line.
pub(super) fn line(db: &Connection, id: i64) -> Sql<String> {
    let sql = "SELECT name || coalesce(' (' || (SELECT group_concat(service, ', ') FROM wiki_npc_service WHERE npc = id) || ')', '') \
               FROM wiki_npc WHERE id = ?";
    Ok(all(db, sql, [id], first)?.concat())
}

/// Its maps, its quests and what one can get from it, one line for each.
pub(super) fn tell(db: &Connection, id: i64) -> Sql<String> {
    let mut out = String::new();
    let mut say = |what: &str, all: Vec<String>, between: &str| {
        if !all.is_empty() {
            let _ = writeln!(out, "  {what}: {}", all.join(between));
        }
    };
    let sql = "SELECT name || coalesce(' (' || only_if || ')', '') FROM wiki_npc_location \
               JOIN location ON location.id = location WHERE npc = ? ORDER BY name";
    say("on the maps", all(db, sql, [id], first)?, ", ");
    // With one line for each quest it gives, because who can do it and what comes next matters there
    let given: Vec<String> = all(
        db,
        "SELECT quest FROM wiki_npc_quest WHERE npc = ? AND gives = 1 ORDER BY quest",
        [id],
        first,
    )?;
    let given: Sql<Vec<String>> = given.iter().map(|name| quest(db, name)).collect();
    say("gives the quests", given?, "\n       ");
    let sql = "SELECT quest FROM wiki_npc_quest WHERE npc = ? AND gives = 0 ORDER BY quest";
    say("is part of the quests", all(db, sql, [id], first)?, ", ");
    let sql = "SELECT name FROM wiki_npc_ware WHERE npc = ? AND kind = 'skill' ORDER BY place";
    say("teaches", all(db, sql, [id], first)?, ", ");
    let sql = "SELECT name || coalesce(' [' || details || ']', '') || coalesce(' for ' || nullif(concat_ws(', ', \
                   (SELECT group_concat(amount || ' ' || item, ', ') FROM wiki_npc_ware_cost \
                    WHERE wiki_npc_ware_cost.npc = wiki_npc_ware.npc AND wiki_npc_ware_cost.place = wiki_npc_ware.place), \
                   gold || ' gold'), ''), '') \
               FROM wiki_npc_ware WHERE npc = ? AND kind <> 'skill' ORDER BY place";
    say("has", all(db, sql, [id], first)?, "\n       ");
    let sql = "SELECT source FROM wiki_npc WHERE id = ?";
    say("source", all(db, sql, [id], first)?, "");
    Ok(out)
}

/// A quest in one line: whether it is a main quest, what it takes, what comes before and after it, and the reward.
fn quest(db: &Connection, name: &str) -> Sql<String> {
    let mut parts = all(
        db,
        "SELECT concat_ws(', ', CASE kind WHEN 'Primary quest' THEN 'main quest' WHEN 'Secondary quest' THEN 'side quest' ELSE lower(kind) END, \
             CASE is_master WHEN 1 THEN 'difficult' END, CASE is_repeatable WHEN 1 THEN 'repeatable' END, \
             CASE is_alone WHEN 1 THEN 'without a party' END) FROM wiki_quest WHERE name = ?",
        [name],
        first,
    )?;
    let mut say = |what: &str, all: Vec<String>, between: &str| {
        if !all.is_empty() {
            parts.push(format!("{what} {}", all.join(between)));
        }
    };
    // Of several professions one is enough
    let sql = "SELECT group_concat(needs, ' or ') FROM wiki_quest_requirement WHERE quest = ? AND kind = 'profession' HAVING count(*) > 0 \
               UNION ALL SELECT needs FROM (SELECT needs FROM wiki_quest_requirement WHERE quest = ? AND kind <> 'profession' ORDER BY place)";
    say("needs", all(db, sql, [name, name], first)?, ", ");
    let sql = "SELECT quest FROM wiki_quest_next WHERE next = ? ORDER BY quest";
    say("after", all(db, sql, [name], first)?, ", ");
    let sql = "SELECT next FROM wiki_quest_next WHERE quest = ? ORDER BY next";
    say("then", all(db, sql, [name], first)?, ", ");
    let sql = "SELECT iif(amount = 1, '', amount || ' ') || reward || coalesce(' (' || only_if || ')', '') \
               FROM wiki_quest_reward WHERE quest = ? ORDER BY place";
    say("reward", all(db, sql, [name], first)?, ", ");
    parts.retain(|part| !part.is_empty());
    Ok(if parts.is_empty() {
        name.to_owned()
    } else {
        format!("{name} [{}]", parts.join("; "))
    })
}

fn first(row: &Row<'_>) -> Sql<String> {
    row.get(0)
}
