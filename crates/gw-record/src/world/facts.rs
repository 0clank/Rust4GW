//! Short answers from the files, so that nobody has to read all of them.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use super::npcs::{Npc, NpcFile, Page, Ware};
use super::{
    Answer, Counts, FOES_FOLDER, FOLDER, Kind, KnownKind, MapFile, Numbers, Spawn, World, distance,
    skills,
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
    /// Part of the name of an NPC or of something it sells, or its model.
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

/// Answers from the files in the folder `world`.
pub fn facts(home: &Path, question: &Question) -> Answer<String> {
    if let Some(wanted) = &question.gear {
        let lines = gw_data::gears::find(wanted.trim());
        return match lines.is_empty() {
            true => Err(format!("no gear fits {wanted}")),
            false => Ok(lines.join("\n")),
        };
    }
    let folder = home.join(FOLDER);
    if let Some(wanted) = &question.against {
        return skills::against(&folder, wanted);
    }
    let world = World::open(&folder)?;
    if let Some(wanted) = &question.skill {
        return skills::show(&folder, wanted, |kind| world.weak_to(kind));
    }
    let mut maps = world.maps()?;
    let mut npcs = world.npcs.all()?;
    let mut areas = Vec::new();
    if let Some(wanted) = &question.map {
        maps.retain(|map| fits(wanted, map.id, map.name.as_deref()));
        npcs.retain(|map| fits(wanted, map.id, map.name.as_deref()));
        areas.clone_from(&world.areas);
        // Other maps are asked for by the number of the game, which these files do not have
        let names: Vec<_> = maps.iter().filter_map(|map| map.name.clone()).collect();
        areas.retain(|area| names.contains(&area.name) || has_text(&area.name, wanted));
        if maps.is_empty() && npcs.is_empty() && areas.is_empty() {
            return Err(format!("no map fits {wanted}"));
        }
    }
    if let Some(wanted) = &question.npc {
        let mut out = String::new();
        for file in &npcs {
            for npc in file.npcs.iter().filter(|npc| is_wanted_npc(wanted, npc)) {
                show_npc(&mut out, file, npc);
            }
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
        show_foes(&mut out, &world, wanted, is_wanted);
    }
    if question.foe.is_some() {
        return match out.is_empty() {
            true => Err("nothing is known about that".into()),
            false => Ok(out.trim().to_owned()),
        };
    }
    for map in &maps {
        match question.map {
            Some(_) => show_map(&mut out, &world, map, is_mode),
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
    for area in &areas {
        area.show(&mut out, is_mode, |file| world.known_in(file));
    }
    match out.is_empty() {
        true => Ok("Nothing is known yet.".into()),
        false => Ok(out.trim().to_owned()),
    }
}

impl World {
    /// What is known about the foe in this file of the folder `foes`.
    fn known_in(&self, file: &str) -> Option<&KnownKind> {
        let path = self.folder.join(FOES_FOLDER).join(file);
        let index = self.foes.known_paths.iter().position(|it| *it == path)?;
        self.foes.known.get(index)
    }

    /// The names of the foes that are weak to a kind of damage, or are this kind of creature.
    fn weak_to(&self, kind: &str) -> Vec<String> {
        let is_kind = |it: &str| it.eq_ignore_ascii_case(kind);
        let known = self.foes.known.iter().filter(|known| {
            known.weak_to.iter().any(|it| is_kind(it))
                || known.creature.as_deref().is_some_and(is_kind)
        });
        let names: BTreeSet<_> = known.map(|known| known.name.clone()).collect();
        names.into_iter().collect()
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

fn show_in_short(out: &mut String, map: &MapFile, is_mode: impl Fn(bool) -> bool) {
    let _ = write!(out, "{} ({})", map.name.as_deref().unwrap_or("?"), map.id);
    for hard in [false, true].into_iter().filter(|hard| is_mode(*hard)) {
        let visits = map.visits.iter().filter(|it| it.hard == hard).count();
        if visits > 0 {
            let foes = map.foes.iter().filter(|it| it.hard == hard);
            let groups: BTreeSet<_> = foes.map(|it| it.group).collect();
            let _ = write!(
                out,
                ", {}: {visits} visits, {} groups",
                mode(hard),
                groups.len()
            );
        }
    }
    if map.visits.is_empty() {
        out.push_str(", not recorded yet");
    }
    out.push('\n');
}

fn show_map(out: &mut String, world: &World, map: &MapFile, is_mode: impl Fn(bool) -> bool) {
    show_in_short(out, map, &is_mode);
    for place in &map.known {
        let _ = writeln!(
            out,
            "  From elsewhere: {} at {}, {}",
            place.what, place.x, place.y
        );
    }
    let mut groups: BTreeMap<(bool, u32), Vec<&Spawn>> = BTreeMap::new();
    for foe in map.foes.iter().filter(|it| is_mode(it.hard)) {
        groups.entry((foe.hard, foe.group)).or_default().push(foe);
    }
    for ((hard, number), foes) in groups {
        let _ = writeln!(out, "  Group {number}, {}: {}", mode(hard), group(&foes));
    }
    for kind in &world.foes.foes {
        for numbers in &kind.stats {
            if numbers.map == map.id && is_mode(numbers.hard) {
                let usual = world.usual_health(numbers).filter(|_| !kind.boss);
                let line = numbers.line(kind, usual);
                let _ = writeln!(out, "  {}: {line}", mode(numbers.hard));
            }
        }
    }
}

fn group(foes: &[&Spawn]) -> String {
    let count = foes.len() as i64;
    let middle = |read: fn(&Spawn) -> i32| {
        let sum: i64 = foes.iter().map(|it| i64::from(read(it))).sum();
        (sum / count.max(1)) as i32
    };
    let center = (middle(|it| it.x), middle(|it| it.y));
    let away = foes.iter().map(|it| distance((it.x, it.y), center));
    let away = away.max_by(f32::total_cmp).unwrap_or(0.0);
    // In each visit only some of the places have a foe
    let share = |foe: &Spawn| foe.seen as f32 / foe.of.max(1) as f32;
    let mut kinds: BTreeMap<String, f32> = BTreeMap::new();
    for foe in foes {
        let name = name_of(foe.name.as_deref(), foe.model);
        *kinds.entry(name).or_default() += share(foe);
    }
    let all: f32 = foes.iter().map(|it| share(it)).sum();
    let kinds: Vec<_> = kinds
        .iter()
        .map(|(name, count)| format!("{count:.1} {name}"))
        .collect();
    let mut text = format!(
        "{all:.1} foes in a visit, at {}, {} within {away:.0}: {}",
        center.0,
        center.1,
        kinds.join(", ")
    );
    if let Some(patrol) = foes.iter().max_by_key(|it| it.way.len())
        && !patrol.way.is_empty()
    {
        let every = patrol.way.len().div_ceil(MOST_POINTS);
        let points = patrol.way.iter().step_by(every);
        let points: Vec<_> = points.map(|(x, y)| format!("({x}, {y})")).collect();
        text += &format!(". Walks by {}", points.join(" "));
    }
    text
}

fn show_foes<'a>(
    out: &mut String,
    world: &'a World,
    wanted: &str,
    is_wanted: impl Fn(&&'a Numbers) -> bool,
) {
    let mut shown = BTreeSet::new();
    for kind in &world.foes.foes {
        if !fits(wanted, kind.model, kind.name.as_deref()) {
            continue;
        }
        let stats: Vec<_> = kind.stats.iter().filter(&is_wanted).collect();
        if stats.is_empty() {
            continue;
        }
        let boss = if kind.boss { ", boss" } else { "" };
        let _ = writeln!(
            out,
            "{}, {}{boss}",
            name_of(kind.name.as_deref(), kind.model),
            kind.profession.as_deref().unwrap_or("profession not known")
        );
        for numbers in stats {
            show_numbers(out, world, kind, numbers);
        }
        for known in world.foes.known.iter().filter(|known| known.is(kind)) {
            shown.insert(&known.source);
            show_known(out, known);
        }
    }
    // What was never met
    for known in &world.foes.known {
        if fits(wanted, known.model.unwrap_or(0), Some(&known.name)) && shown.insert(&known.source)
        {
            let _ = writeln!(out, "{}, not recorded", known.name);
            show_known(out, known);
        }
    }
}

fn show_numbers(out: &mut String, world: &World, kind: &Kind, numbers: &Numbers) {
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
    if let Some(compared) = world.compare_level(kind, numbers) {
        let _ = writeln!(out, "    {compared}");
    }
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

fn show_known(out: &mut String, known: &KnownKind) {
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

fn show_npc(out: &mut String, map: &NpcFile, npc: &Npc) {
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
