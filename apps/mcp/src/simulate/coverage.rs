//! How much of what the skills of foes do is simulated.

use std::fmt::Write as _;
use std::path::Path;

use gw_core::range;
use gw_record::world;

use super::effects;

/// Only the numbers depend on it, not what is simulated.
const RANK: u32 = 12;

/// How a skill is simulated.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    All,
    Some,
    None,
}

/// How many skills of foes are simulated, and what is missing of the `most` that most foes have.
pub fn report(home: &Path, most: usize) -> Result<String, String> {
    let mut out = String::new();
    let mut missing = Vec::new();
    let mut parts = Vec::new();
    for (skill, foes) in world::skills_of_foes(home)? {
        let read = skill
            .ids
            .first()
            .or(skill.maybe_ids.first())
            .and_then(|id| effects::read(*id, &skill, |_| RANK, range::exact::LONGBOW));
        let left = match &read {
            Some(read) => read.missing.clone(),
            None => vec!["the game has no such skill, or its number is not known".into()],
        };
        let part = match left.len() {
            0 if !skill.does.is_empty() => Part::All,
            count if read.is_some() && count < skill.does.len() => Part::Some,
            _ => Part::None,
        };
        parts.push((part, foes));
        if part != Part::All {
            missing.push((foes, skill.name, left));
        }
    }
    let all: u32 = parts.iter().map(|(_, foes)| foes).sum();
    for (part, name) in [
        (Part::All, "completely"),
        (Part::Some, "in part"),
        (Part::None, "not at all"),
    ] {
        let those = parts.iter().filter(|(it, _)| *it == part);
        let uses: u32 = those.clone().map(|(_, foes)| foes).sum();
        let percent = 100.0 * uses as f32 / all.max(1) as f32;
        let count = those.count();
        let _ = writeln!(
            out,
            "{count} skills {name}, {percent:.0}% of all that foes have"
        );
    }
    missing.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for (foes, name, left) in missing.iter().take(most) {
        let _ = writeln!(out, "  {foes} foes, {name}: {}", left.join("; "));
    }
    Ok(out)
}
