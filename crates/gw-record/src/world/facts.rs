//! Short answers from the database, for the usual questions.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use rusqlite::Connection;

use super::db::{self, Said};
use super::npcs::{Npc, NpcsOfMap, Page, Ware};
use super::{
    Answer, Counts, Group, Kind, KnownKind, MapSeen, Numbers, animals, areas, compare_level,
    fitting, foes, gears, maps, npcs, skills, wiki_npcs,
};

/// How many values of a number are shown, the most frequent first.
const MOST_VALUES: usize = 4;
/// How many points of a patrol are shown.
const MOST_POINTS: usize = 6;

/// What somebody wants to know. With nothing in it, an overview of everything.
#[derive(Clone, Debug, Default)]
pub struct Question {
    /// Part of the name of a map, or its ID.
    pub map: Option<String>,
    /// Part of the name of a foe, or its model.
    pub foe: Option<String>,
    /// Part of the name of an NPC, of what it does, of something it sells or of one of its quests, or its model.
    pub npc: Option<String>,
    /// Part of the name of armor, a weapon, a mod, a rune or an insignia.
    pub gear: Option<String>,
    /// Part of the name of a skill, or its ID.
    pub skill: Option<String>,
    /// A kind of damage, a creature or a state, to get the skills that are strong against it.
    pub against: Option<String>,
    /// Only hard mode, or only normal mode.
    pub hard: Option<bool>,
}

/// Answers from the database.
pub fn facts(home: &Path, question: &Question) -> Answer<String> {
    let db = db::read(home)?;
    if let Some(wanted) = &question.gear {
        return gears::show(&db, wanted.trim());
    }
    if let Some(wanted) = &question.against {
        return skills::against(&db, wanted);
    }
    if let Some(wanted) = &question.skill {
        return skills::show(&db, wanted);
    }
    // A number has to be the ID. Anything else is a part of the name
    let part = question.map.as_deref().unwrap_or_default().trim();
    let is_map = match part.parse::<u32>() {
        Ok(_) => "map.id = ?",
        Err(_) => "instr(lower(coalesce(name, '')), lower(?)) > 0",
    };
    let is_map = if part.is_empty() { "? = ''" } else { is_map };
    let maps = maps::read(&db, is_map, [part]).said()?;
    let npcs = npcs::read(&db, is_map, [part]).said()?;
    let mut areas = Vec::new();
    let mut animals = String::new();
    let mut found: Vec<(u32, String)> = Vec::new();
    if question.map.is_some() {
        let is_area = match part.parse::<u32>() {
            Ok(_) => "location.id IN (SELECT location FROM map WHERE id = ?)",
            Err(_) => "instr(lower(location.name), lower(?)) > 0",
        };
        areas = areas::read(&db, is_area, [part]).said()?;
        let sql = format!(
            "SELECT map.id, coalesce(name, '?') FROM map LEFT JOIN location ON location.id = location WHERE {is_map} ORDER BY 1"
        );
        found = db::all(&db, &sql, [part], |row| Ok((row.get(0)?, row.get(1)?))).said()?;
        for (id, name) in &found {
            let told = animals::tell(&db, *id).said()?;
            if !told.is_empty() {
                let _ = writeln!(animals, "{name} ({id})\n{told}");
            }
        }
        if maps.is_empty() && npcs.is_empty() && areas.is_empty() && animals.is_empty() {
            return Err(format!("no map fits {part}"));
        }
    }
    if let Some(wanted) = &question.npc {
        let mut out = String::new();
        let mut shown = BTreeSet::new();
        let mut left = wiki_npcs::find(&db, wanted.trim()).said()?;
        if question.map.is_some() {
            let mut here = BTreeSet::new();
            for (id, _) in &found {
                here.extend(wiki_npcs::on_map(&db, *id).said()?);
            }
            left.retain(|id| here.contains(id));
        }
        for file in &npcs {
            for npc in &file.npcs {
                let name = npc.name.as_deref().unwrap_or_default();
                let known = wiki_npcs::of(&db, file.id, name).said()?;
                if !is_wanted_npc(wanted, npc) && !known.iter().any(|id| left.contains(id)) {
                    continue;
                }
                show_npc(&mut out, file, npc);
                for id in known {
                    let _ = write!(out, "  The wiki:\n{}", wiki_npcs::tell(&db, id).said()?);
                    shown.insert(id);
                }
            }
        }
        for id in left.into_iter().filter(|id| !shown.contains(id)) {
            let line = wiki_npcs::line(&db, id).said()?;
            let told = wiki_npcs::tell(&db, id).said()?;
            let _ = write!(out, "{line}, by the wiki, not recorded\n{told}");
        }
        return match out.is_empty() {
            true => Err(format!("no NPC fits {wanted}")),
            false => Ok(out.trim().to_owned()),
        };
    }
    let is_mode = |hard: bool| question.hard.is_none_or(|wanted| wanted == hard);
    let mut out = String::new();
    if let Some(wanted) = &question.foe {
        let only: Option<BTreeSet<u32>> = question
            .map
            .as_ref()
            .map(|_| maps.iter().map(|map| map.id).collect());
        let is_wanted = |it: &&Numbers| {
            is_mode(it.hard) && only.as_ref().is_none_or(|ids| ids.contains(&it.map))
        };
        show_foes(&mut out, &db, wanted, is_wanted)?;
    }
    if question.foe.is_some() {
        return match out.is_empty() {
            true => Err("nothing is known about that".into()),
            false => Ok(out.trim().to_owned()),
        };
    }
    for map in &maps {
        match question.map {
            Some(_) => show_map(&mut out, &db, map, is_mode)?,
            None => show_in_short(&mut out, map, is_mode),
        }
    }
    for file in &npcs {
        let name = file.name.as_deref().unwrap_or("?");
        let _ = writeln!(out, "{name} ({}): {} NPCs", file.id, file.npcs.len());
        for npc in file.npcs.iter().filter(|_| question.map.is_some()) {
            let _ = writeln!(out, "  {}", npc_line(npc));
        }
    }
    for (id, name) in &found {
        let missing = wiki_npcs::not_recorded(&db, *id).said()?;
        if !missing.is_empty() {
            let _ = writeln!(
                out,
                "{name} ({id}): {} more NPCs by the wiki, not recorded",
                missing.len()
            );
        }
        for npc in missing {
            let _ = writeln!(out, "  {}", wiki_npcs::line(&db, npc).said()?);
        }
    }
    out += &animals;
    for area in &areas {
        area.show(&mut out, is_mode);
    }
    match out.is_empty() {
        true => Ok("Nothing is known yet.".into()),
        false => Ok(out.trim().to_owned()),
    }
}

/// A number has to be the ID. Anything else is a part of the name.
fn fits(wanted: &str, id: u32, name: Option<&str>) -> bool {
    match wanted.trim().parse::<u32>() {
        Ok(number) => number == id,
        Err(_) => name.is_some_and(|name| has_text(name, wanted)),
    }
}

fn has_text(text: &str, part: &str) -> bool {
    text.to_lowercase().contains(&part.trim().to_lowercase())
}

fn mode(hard: bool) -> &'static str {
    if hard { "hard mode" } else { "normal mode" }
}

fn name_of(name: Option<&str>, model: u32) -> String {
    match name {
        Some(name) => format!("{name} {model}"),
        None => format!("model {model}"),
    }
}

fn show_in_short(out: &mut String, map: &MapSeen, is_mode: impl Fn(bool) -> bool) {
    let _ = write!(out, "{} ({})", map.name.as_deref().unwrap_or("?"), map.id);
    for hard in [false, true].into_iter().filter(|hard| is_mode(*hard)) {
        let visits = map.visits.iter().filter(|it| it.hard == hard).count();
        if visits > 0 {
            let groups = map.groups.iter().filter(|it| it.hard == hard);
            let sizes: Vec<_> = groups.map(|it| it.foes.len()).collect();
            let _ = write!(
                out,
                ", {}: {visits} visits, {} foes in {} groups",
                mode(hard),
                sizes.iter().sum::<usize>(),
                sizes.len()
            );
        }
    }
    if map.visits.is_empty() {
        out.push_str(", not recorded yet");
    }
    if let Some(part) = &map.only_part {
        let _ = write!(out, ". ONLY PARTLY SEEN: {part}");
    }
    out.push('\n');
}

fn show_map(
    out: &mut String,
    db: &Connection,
    map: &MapSeen,
    is_mode: impl Fn(bool) -> bool,
) -> Answer<()> {
    show_in_short(out, map, &is_mode);
    for place in &map.known {
        let _ = writeln!(
            out,
            "  From elsewhere: {} at {}, {}",
            place.what, place.x, place.y
        );
    }
    for it in map.groups.iter().filter(|it| is_mode(it.hard)) {
        let _ = writeln!(
            out,
            "  Group {}, {}: {}",
            it.number,
            mode(it.hard),
            group(it)
        );
    }
    let here = "model IN (SELECT seen_foe FROM seen_stats WHERE map = ?)";
    for kind in foes::seen(db, here, [map.id]).said()? {
        for numbers in &kind.stats {
            if numbers.map == map.id && is_mode(numbers.hard) {
                let usual = foes::usual_health(db, numbers).said()?;
                let line = numbers.line(&kind, usual.filter(|_| !kind.boss));
                let _ = writeln!(out, "  {}: {line}", mode(numbers.hard));
            }
        }
    }
    Ok(())
}

fn group(it: &Group) -> String {
    let kinds = it.kinds.iter().map(|((model, level), kind)| {
        let count = kind.count as f32 / it.seen.max(1) as f32;
        let name = name_of(kind.name.as_deref(), *model);
        format!("{count:.1} {name} of level {level}")
    });
    let kinds = kinds.collect::<Vec<_>>().join(", ");
    let mut text = format!(
        "{} foes at {:.0}, {:.0}, in {} of {} visits, {:.0} away on average. {kinds}",
        it.foes.len(),
        it.x,
        it.y,
        it.seen,
        it.of,
        it.varies
    );
    if it.sizes.len() > 1 {
        let sizes = it.sizes.iter();
        let sizes = sizes.map(|(size, visits)| format!("{size} in {visits}"));
        let sizes = sizes.collect::<Vec<_>>().join(", ");
        text += &format!(". Foes in visits: {sizes}");
    }
    if !it.way.is_empty() {
        let every = it.way.len().div_ceil(MOST_POINTS);
        let points = it.way.iter().step_by(every);
        let points: Vec<_> = points.map(|(x, y)| format!("({x}, {y})")).collect();
        text += &format!(". Walks by {}", points.join(" "));
    }
    let late = it.foes.iter().filter(|foe| foe.appeared).count();
    if late > 0 {
        text += &format!(". {late} only appeared when the player was near");
        let places: BTreeSet<_> = it.foes.iter().filter_map(|foe| foe.player).collect();
        let places = places.iter().map(|(x, y)| format!("({x}, {y})"));
        let places = places.collect::<Vec<_>>().join(" ");
        if !places.is_empty() {
            text += &format!(", who stood at {places}");
        }
    }
    text
}

fn show_foes(
    out: &mut String,
    db: &Connection,
    wanted: &str,
    is_wanted: impl Fn(&&Numbers) -> bool,
) -> Answer<()> {
    let wanted = wanted.trim();
    let which = match wanted.parse::<u32>() {
        Ok(_) => "model = ?",
        Err(_) => "instr(lower(coalesce(name, '')), lower(?)) > 0",
    };
    let mut shown = BTreeSet::new();
    for kind in foes::seen(db, which, [wanted]).said()? {
        let stats: Vec<_> = kind.stats.iter().filter(&is_wanted).collect();
        if stats.is_empty() {
            continue;
        }
        let boss = if kind.boss { ", boss" } else { "" };
        let is_guess = kind.is_guess && kind.name.is_some();
        let guess = if is_guess { " (a guess)" } else { "" };
        let _ = writeln!(
            out,
            "{}{guess}, {}{boss}",
            name_of(kind.name.as_deref(), kind.model),
            kind.profession.as_deref().unwrap_or("profession not known")
        );
        for numbers in stats {
            show_numbers(out, db, &kind, numbers)?;
        }
        let known = match kind.foe {
            Some(foe) => foes::known(db, "id = ?", [foe]),
            None => fitting(db, &kind),
        };
        for known in known.said()? {
            shown.insert(known.id);
            show_known(out, db, &known)?;
        }
    }
    // What was never met
    for known in foes::known(db, which, [wanted]).said()? {
        if shown.insert(known.id) {
            let _ = writeln!(out, "{}, not recorded", known.name);
            show_known(out, db, &known)?;
        }
    }
    Ok(())
}

fn show_numbers(out: &mut String, db: &Connection, kind: &Kind, numbers: &Numbers) -> Answer<()> {
    let map = numbers.map_name.as_deref().unwrap_or("?");
    let _ = writeln!(
        out,
        "  {map} ({}), {}, level {}: {} seen, {} died",
        numbers.map,
        mode(numbers.hard),
        numbers.level,
        numbers.seen,
        numbers.died
    );
    for (what, counts) in [
        ("health", &numbers.max_health),
        ("attack time", &numbers.attack_time),
        ("attack time multiplied with", &numbers.attack_factor),
        ("speed in a fight", &numbers.speed),
        ("speed on patrol", &numbers.patrol_speed),
        ("notices at", &numbers.noticed_at),
        ("attacks ended with", &numbers.attacks),
        (
            "damage to spirits and minions, as if they had 60 armor",
            &numbers.plain_damage,
        ),
        ("damage", &numbers.damage),
        ("damage of critical hits", &numbers.critical_damage),
    ] {
        if !counts.is_empty() {
            let _ = writeln!(out, "    {what}: {}", values(counts));
        }
    }
    for (id, used) in &numbers.skills {
        let name = used.name.as_deref().unwrap_or("?");
        let again = used.again_after;
        let again = again.map_or(String::new(), |it| format!(", again after {it:.1} s"));
        let _ = writeln!(out, "    uses {name} ({id}) {} times{again}", used.times);
    }
    if let Some(compared) = compare_level(db, kind, numbers).said()? {
        let _ = writeln!(out, "    {compared}");
    }
    Ok(())
}

/// The most frequent ones, each with how often it was seen.
fn values(counts: &Counts) -> String {
    let mut all: Vec<_> = counts.iter().collect();
    all.sort_by_key(|(_, count)| std::cmp::Reverse(**count));
    let shown = all.iter().take(MOST_VALUES);
    let shown: Vec<_> = shown
        .map(|(value, count)| format!("{value} ({count}x)"))
        .collect();
    shown.join(", ")
}

fn pairs(ranks: &BTreeMap<String, impl std::fmt::Display>) -> String {
    let pairs: Vec<_> = ranks
        .iter()
        .map(|(name, rank)| format!("{name} {rank}"))
        .collect();
    pairs.join(", ")
}

fn show_known(out: &mut String, db: &Connection, known: &KnownKind) -> Answer<()> {
    let levels = known.levels.iter().map(|(normal, hard)| match hard {
        Some(hard) => format!("{normal} (hard mode {hard})"),
        None => normal.to_string(),
    });
    let levels: Vec<_> = levels.collect();
    let _ = writeln!(out, "  From {}: level {}", known.source, levels.join(", "));
    for (what, ranks) in [
        ("attributes", &known.attributes),
        ("attributes in hard mode", &known.hard_attributes),
    ] {
        if !ranks.is_empty() {
            let _ = writeln!(out, "    {what}: {}", pairs(ranks));
        }
    }
    if !known.armor.is_empty() {
        let _ = writeln!(out, "    armor: {}", pairs(&known.armor));
    }
    for (what, kinds) in [("weak to", &known.weak_to), ("resists", &known.resists)] {
        if !kinds.is_empty() {
            let _ = writeln!(out, "    {what}: {}", kinds.join(", "));
        }
    }
    for (what, text) in [("creature", &known.creature), ("note", &known.note)] {
        if let Some(text) = text {
            let _ = writeln!(out, "    {what}: {text}");
        }
    }
    if known.boss {
        out.push_str("    boss\n");
    }
    if known.fleshy == Some(false) {
        out.push_str("    not fleshy: no bleeding, poison or disease, and no corpse to use\n");
    }
    let skills = known.skills.iter().map(|skill| match &skill.only {
        Some(only) => format!("{} ({only})", skill.name),
        None => skill.name.clone(),
    });
    let skills: Vec<_> = skills.collect();
    if !skills.is_empty() {
        let _ = writeln!(out, "    skills: {}", skills.join(", "));
    }
    let sql = "SELECT name || coalesce(' (' || nullif(concat_ws(', ', kind, only_if, note), '') || ')', '') \
               FROM wiki_drop JOIN wiki_item ON wiki_item.id = item WHERE foe = ? ORDER BY name";
    let drops: Vec<String> = db::all(db, sql, [known.id], |row| row.get(0)).said()?;
    if !drops.is_empty() {
        let _ = writeln!(out, "    drops: {}", drops.join(", "));
    }
    Ok(())
}

fn is_wanted_npc(wanted: &str, npc: &Npc) -> bool {
    let mut wares = npc.wares.iter().filter_map(|ware| ware.name.as_deref());
    fits(wanted, npc.model, npc.name.as_deref()) || wares.any(|name| has_text(name, wanted))
}

fn npc_line(npc: &Npc) -> String {
    let mut line = format!(
        "{}, level {}, at {}, {}",
        name_of(npc.name.as_deref(), npc.model),
        npc.level,
        npc.x,
        npc.y
    );
    if let Some(shop) = &npc.shop {
        line += &format!(", {shop} with {} wares", npc.wares.len());
    }
    if !npc.pages.is_empty() {
        line += &format!(", {} pages of dialog", npc.pages.len());
    }
    line
}

fn show_npc(out: &mut String, map: &NpcsOfMap, npc: &Npc) {
    let name = map.name.as_deref().unwrap_or("?");
    let _ = writeln!(out, "{}, in {name} ({})", npc_line(npc), map.id);
    for Page {
        after,
        text,
        offers,
    } in &npc.pages
    {
        let when = after.map_or("First".into(), |answer| format!("After {answer:#x}"));
        let text = text.as_deref().unwrap_or("text not known");
        let _ = writeln!(out, "  {when}: {}", text.replace('\n', " "));
        for offer in offers {
            let text = offer.text.as_deref().unwrap_or("text not known");
            let quest = offer.quest.map_or(String::new(), |id| {
                let name = offer.quest_name.as_deref().unwrap_or("quest");
                format!(" ({name} {id})")
            });
            let _ = writeln!(out, "    {:#x}: {text}{quest}", offer.id);
        }
    }
    for ware in &npc.wares {
        let _ = writeln!(out, "  sells {}", ware_line(ware));
    }
}

fn ware_line(ware: &Ware) -> String {
    let name = name_of(ware.name.as_deref(), ware.model);
    let name = match ware.pieces {
        1 => name,
        pieces => format!("{pieces} {name}"),
    };
    match ware.price {
        Some((low, high)) if low == high => format!("{name} for {low} gold"),
        Some((low, high)) => format!("{name} for {low} to {high} gold"),
        None => format!("{name}, price not known"),
    }
}
