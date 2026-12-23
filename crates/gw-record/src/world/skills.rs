//! The files in `world/skills`: what each skill does and what it is strong against.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use serde::Deserialize;

use super::{Answer, at, check, read};

const FOLDER: &str = "skills";
const FORMAT: &str = "Rust4GW skills";
/// How many skills are shown completely. Of more, only the names.
const MOST_SKILLS: usize = 10;
/// How many foes with a weakness are named.
const MOST_FOES: usize = 12;

/// One file: the skills of a profession.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillsFile {
    format: String,
    version: u32,
    /// Not for common skills and those of monsters.
    profession: Option<String>,
    skills: Vec<Skill>,
}

/// What is known about a skill. Times are in seconds.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Skill {
    /// More than one if the game has the same skill several times. Empty if it is not known.
    pub ids: Vec<u32>,
    pub name: String,
    /// Skills of the game with this name, where it is not known which one it is.
    #[serde(default)]
    pub maybe_ids: Vec<u32>,
    #[serde(default)]
    pub elite: bool,
    #[serde(default)]
    pub pve_only: bool,
    /// An attribute or the rank of a title.
    pub attribute: Option<String>,
    #[serde(rename = "type")]
    pub skill_type: String,
    /// Where it is from if players cannot learn it, such as `monster skill`.
    pub kind: Option<String>,
    pub energy: Option<f32>,
    pub adrenaline: Option<f32>,
    /// Percent of the health.
    pub sacrifice: Option<f32>,
    /// Pips of energy.
    pub upkeep: Option<f32>,
    pub overcast: Option<f32>,
    pub activation: Option<f32>,
    pub recharge: Option<f32>,
    /// What has to come before, such as `lead attack`.
    #[serde(default)]
    pub needs: Vec<String>,
    /// The rank of the first number in `values`.
    #[serde(default)]
    pub first_rank: u32,
    /// Numbers that grow with the attribute, one for each rank.
    #[serde(default)]
    pub values: BTreeMap<String, Vec<f32>>,
    /// Values that grow with another attribute than `attribute`.
    #[serde(default)]
    pub values_by: BTreeMap<String, String>,
    pub does: Vec<Effect>,
    /// `weak to` a kind of damage, a kind of creature, or a state such as `burning`.
    #[serde(default)]
    pub strong_against: Vec<String>,
    pub source: String,
}

/// One thing that a skill does.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    pub what: String,
    pub amount: Option<Amount>,
    /// The amount is taken away.
    #[serde(default)]
    pub less: bool,
    /// Which condition, attribute, creature and so on.
    pub of: Option<String>,
    /// The kind of damage.
    #[serde(rename = "type")]
    pub damage: Option<String>,
    #[serde(default)]
    pub ignores_armor: bool,
    /// The target of the skill if there is nothing.
    pub to: Option<String>,
    pub area: Option<String>,
    pub around: Option<String>,
    #[serde(rename = "for")]
    pub lasts: Option<Amount>,
    /// At once if there is nothing.
    pub on: Option<String>,
    #[serde(rename = "if")]
    pub only_if: Option<String>,
    /// Only for targets that are one of these.
    #[serde(default)]
    pub against: Vec<String>,
    pub chance: Option<Amount>,
    pub times: Option<Amount>,
    pub targets: Option<Amount>,
    pub level: Option<Amount>,
    pub text: Option<String>,
}

/// A number, or the name of one of the `values`.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Amount {
    Number(f32),
    Value(String),
}

impl Skill {
    /// The number at a rank. Above the highest rank it stays the same.
    pub fn at_rank(&self, amount: &Amount, rank: u32) -> Option<f32> {
        match amount {
            Amount::Number(number) => Some(*number),
            Amount::Value(name) => {
                let values = self.values.get(name)?;
                let place = rank.saturating_sub(self.first_rank) as usize;
                values.get(place).or(values.last()).copied()
            }
        }
    }

    fn show(&self, out: &mut String, profession: Option<&str>) {
        let ids: Vec<_> = self.ids.iter().map(u32::to_string).collect();
        let elite = if self.elite { "elite " } else { "" };
        let _ = write!(out, "{} ({}), ", self.name, ids.join(", "));
        let _ = write!(out, "{elite}{}", self.skill_type);
        let from = [profession, self.attribute.as_deref(), self.kind.as_deref()];
        for text in from.into_iter().flatten() {
            let _ = write!(out, ", {text}");
        }
        for (what, number) in [
            ("energy", self.energy),
            ("adrenaline", self.adrenaline),
            ("sacrifice %", self.sacrifice),
            ("upkeep", self.upkeep),
            ("overcast", self.overcast),
            ("activation", self.activation),
            ("recharge", self.recharge),
        ] {
            if let Some(number) = number {
                let _ = write!(out, ", {what} {number}");
            }
        }
        out.push('\n');
        for effect in &self.does {
            let _ = writeln!(out, "  {}", self.line(effect));
        }
        if !self.strong_against.is_empty() {
            let _ = writeln!(out, "  strong against: {}", self.strong_against.join(", "));
        }
    }

    fn line(&self, effect: &Effect) -> String {
        let mut line = effect.what.replace('_', " ");
        let mut add = |before: &str, text: Option<String>| {
            if let Some(text) = text {
                let _ = write!(line, " {before}{text}");
            }
        };
        let number = |amount: &Option<Amount>| amount.as_ref().map(|it| self.numbers(it));
        let less = if effect.less { "-" } else { "" };
        add(less, number(&effect.amount));
        add("", effect.damage.clone());
        add("of ", effect.of.clone());
        add("of level ", number(&effect.level));
        add("", effect.ignores_armor.then(|| "ignoring armor".into()));
        add("to ", effect.to.clone());
        add("", effect.area.clone());
        add("around ", effect.around.clone());
        add("at most targets ", number(&effect.targets));
        add("for s ", number(&effect.lasts));
        add("times ", number(&effect.times));
        add("chance % ", number(&effect.chance));
        add("on ", effect.on.clone());
        add("if ", effect.only_if.clone());
        let against = &effect.against;
        add(
            "against ",
            (!against.is_empty()).then(|| against.join(" or ")),
        );
        add("", effect.text.clone());
        line
    }

    /// The number, or those at rank 0, 12 and 15.
    fn numbers(&self, amount: &Amount) -> String {
        if let Amount::Number(number) = amount {
            return number.to_string();
        }
        let ranks = [0, 12, 15].map(|rank| self.at_rank(amount, rank));
        let ranks: Vec<_> = ranks.iter().flatten().map(f32::to_string).collect();
        ranks.join("...")
    }
}

/// All skills, each with its profession.
fn all(world: &Path) -> Answer<Vec<(Option<String>, Skill)>> {
    let folder = world.join(FOLDER);
    let files = fs::read_dir(&folder).map_err(|error| at(&folder, error))?;
    let mut paths = Vec::new();
    for file in files {
        let path = file.map_err(|error| at(&folder, error))?.path();
        if path.extension().is_some_and(|it| it == "json") {
            paths.push(path);
        }
    }
    paths.sort();
    let mut skills = Vec::new();
    for path in paths {
        if let Some(file) = read::<SkillsFile>(&path)? {
            check(&path, (&file.format, file.version), FORMAT)?;
            let of = |skill| (file.profession.clone(), skill);
            skills.extend(file.skills.into_iter().map(of));
        }
    }
    Ok(skills)
}

/// Skills with `wanted` in the name, or with this ID. `weak` gives the foes that are weak to a kind of damage.
pub(super) fn show(
    world: &Path,
    wanted: &str,
    weak: impl Fn(&str) -> Vec<String>,
) -> Answer<String> {
    let mut found = all(world)?;
    let wanted = wanted.trim().to_lowercase();
    match wanted.parse::<u32>() {
        Ok(id) => found.retain(|(_, it)| it.ids.contains(&id) || it.maybe_ids.contains(&id)),
        Err(_) => found.retain(|(_, it)| it.name.to_lowercase().contains(&wanted)),
    }
    // Who writes the whole name wants only that one
    if found.iter().any(|(_, it)| it.name.to_lowercase() == wanted) {
        found.retain(|(_, it)| it.name.to_lowercase() == wanted);
    }
    if found.is_empty() {
        return Err(format!("no skill fits {wanted}"));
    }
    if found.len() > MOST_SKILLS {
        let names: Vec<_> = found.iter().map(|(_, it)| it.name.as_str()).collect();
        return Ok(format!("{} skills: {}", names.len(), names.join(", ")));
    }
    let mut out = String::new();
    for (profession, skill) in &found {
        skill.show(&mut out, profession.as_deref());
        for against in &skill.strong_against {
            let kind = against.strip_prefix("weak to ").unwrap_or(against);
            let foes = weak(kind);
            if !foes.is_empty() {
                let shown = foes.iter().take(MOST_FOES).cloned().collect::<Vec<_>>();
                let _ = write!(out, "  {against}: {}", shown.join(", "));
                if foes.len() > MOST_FOES {
                    let _ = write!(out, " and {} more", foes.len() - MOST_FOES);
                }
                out.push('\n');
            }
        }
    }
    Ok(out.trim_end().to_owned())
}

/// The names of the skills that are strong against something, such as `fire` for foes weak to it, or `burning`.
pub(super) fn against(world: &Path, wanted: &str) -> Answer<String> {
    let wanted = wanted.trim().to_lowercase();
    let is_it = |it: &String| {
        it.eq_ignore_ascii_case(&wanted)
            || it
                .strip_prefix("weak to ")
                .is_some_and(|kind| kind == wanted)
    };
    let mut names: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let skills = all(world)?;
    // Players have no use for the others
    let learnt = skills.iter().filter(|(_, it)| it.kind.is_none());
    for (profession, skill) in learnt {
        if skill.strong_against.iter().any(is_it) {
            let profession = profession.clone().unwrap_or("common".into());
            names
                .entry(profession)
                .or_default()
                .push(skill.name.clone());
        }
    }
    if names.is_empty() {
        let mut known: Vec<_> = skills
            .iter()
            .flat_map(|(_, it)| &it.strong_against)
            .collect();
        known.sort();
        known.dedup();
        let known: Vec<_> = known.into_iter().map(String::as_str).collect();
        return Err(format!(
            "no skill is strong against {wanted}. There is: {}",
            known.join(", ")
        ));
    }
    let lines = names.iter();
    let lines = lines.map(|(profession, names)| format!("{profession}: {}", names.join(", ")));
    Ok(lines.collect::<Vec<_>>().join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ours() -> Vec<(Option<String>, Skill)> {
        let world = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../world");
        all(&world).unwrap()
    }

    /// Written by hand and by machine, so a wrong name of a value or an ID that is there twice is easily made.
    #[test]
    fn our_files_have_no_mistakes() {
        let skills = ours();
        let mut ids = std::collections::BTreeSet::new();
        for (_, skill) in &skills {
            for id in &skill.ids {
                assert!(ids.insert(*id), "{id} is there twice");
            }
            assert!(!skill.does.is_empty(), "{} does nothing", skill.name);
            for effect in &skill.does {
                let amounts = [
                    &effect.amount,
                    &effect.lasts,
                    &effect.chance,
                    &effect.times,
                    &effect.targets,
                    &effect.level,
                ];
                for amount in amounts.into_iter().flatten() {
                    let number = skill.at_rank(amount, 12);
                    assert!(number.is_some(), "{}: {amount:?}", skill.name);
                }
            }
            for strong in &skill.strong_against {
                let mut effects = skill.does.iter();
                let has_reason = effects.any(|it| match strong.strip_prefix("weak to ") {
                    Some(kind) => it.damage.as_deref() == Some(kind),
                    None => it.against.contains(strong),
                });
                assert!(has_reason, "{}: {strong}", skill.name);
            }
        }
    }

    #[test]
    fn a_value_is_read_at_the_rank_of_the_attribute() {
        let skill = Skill {
            first_rank: 2,
            values: [("Damage".into(), vec![10.0, 20.0, 30.0])].into(),
            ..Skill::default()
        };
        let at = |rank| skill.at_rank(&Amount::Value("Damage".into()), rank);
        assert_eq!(at(3), Some(20.0));
        assert_eq!(at(0), Some(10.0));
        assert_eq!(at(20), Some(30.0));
        assert_eq!(skill.at_rank(&Amount::Value("Healing".into()), 3), None);
    }
}
