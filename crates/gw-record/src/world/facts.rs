//! Short answers from the files, so that nobody has to read all of them.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use super::{
    Answer, Counts, FOLDER, Kind, KnownKind, MapFile, Numbers, PartyBuild, Spawn, World, distance,
};

/// How many values of a number are shown, the most frequent first.
const MOST_VALUES: usize = 3;
/// How many points of a patrol are shown.
const MOST_POINTS: usize = 6;

/// What somebody wants to know. With nothing in it, an overview of everything.
#[derive(Clone, Debug, Default)]
pub struct Question {
    /// Part of the name of a map, or its ID.
    pub map: Option<String>,
    /// Part of the name of a foe, or its model.
    pub foe: Option<String>,
    /// `player`, or part of the name of a hero.
    pub who: Option<String>,
    /// Only hard mode, or only normal mode.
    pub hard: Option<bool>,
}

/// Answers from the files in the folder `world`.
pub fn facts(home: &Path, question: &Question) -> Answer<String> {
    let world = World::open(&home.join(FOLDER))?;
    let mut maps = world.maps()?;
    if let Some(wanted) = &question.map {
        maps.retain(|map| fits(wanted, map.id, map.name.as_deref()));
        if maps.is_empty() {
            return Err(format!("no map fits {wanted}"));
        }
    }
    let is_mode = |hard: bool| question.hard.is_none_or(|wanted| wanted == hard);
    let mut out = String::new();
    if let Some(wanted) = &question.who {
        let builds = world.party.builds.iter();
        for build in builds.filter(|it| has_text(&it.who, wanted)) {
            show_build(&mut out, build);
        }
    }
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
    if question.who.is_some() || question.foe.is_some() {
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
    if question.map.is_none() {
        for build in &world.party.builds {
            let _ = writeln!(
                out,
                "Build of {}: {}, health {}, energy {}",
                build.who,
                build.professions.join("/"),
                build.stats.max_health,
                build.stats.max_energy
            );
        }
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

fn pairs(ranks: &BTreeMap<String, u32>) -> String {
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
        ("armor", &known.armor),
    ] {
        if !ranks.is_empty() {
            let _ = writeln!(out, "    {what}: {}", pairs(ranks));
        }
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

fn show_build(out: &mut String, build: &PartyBuild) {
    let stats = &build.stats;
    let _ = writeln!(
        out,
        "{}, level {} {}: health {}, energy {}, morale {}",
        build.who,
        build.level,
        build.professions.join("/"),
        stats.max_health,
        stats.max_energy,
        build.morale
    );
    let _ = writeln!(
        out,
        "  regeneration as the game has it: health {}, energy {}",
        stats.health_regeneration, stats.energy_regeneration
    );
    let _ = writeln!(out, "  attributes: {}", pairs(&build.attributes));
    let _ = writeln!(out, "  with runes: {}", pairs(&build.with_runes));
    let skills = build.skills.iter().zip(&build.skill_ids);
    let skills: Vec<_> = skills
        .filter(|(_, id)| **id != 0)
        .map(|(name, id)| format!("{} ({id})", name.as_deref().unwrap_or("?")))
        .collect();
    let _ = writeln!(out, "  skills: {}", skills.join(", "));
    for worn in &build.worn {
        let mut line = format!("  wears model {}, kind {}", worn.model, worn.kind);
        if let Some((least, most)) = worn.damage {
            line += &format!(", damage {least} to {most}");
        }
        if let Some(armor) = worn.shield {
            line += &format!(", shield {armor}");
        }
        if !worn.upgrades.is_empty() {
            line += &format!(", {}", worn.upgrades.join(", "));
        }
        let _ = writeln!(out, "{line}");
    }
    if !build.titles.is_empty() {
        let _ = writeln!(out, "  titles: {}", pairs(&build.titles));
    }
}
