//! The tables about skills: what each one does and what it is strong against.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use rusqlite::{Connection, Params};

use super::Answer;
use super::db::{Said, Sql, all};

/// How many skills are shown completely. Of more, only the names.
const MOST_SKILLS: usize = 10;
/// How many foes with a weakness are named.
const MOST_FOES: usize = 12;

/// What is known about a skill. Times are in seconds.
#[derive(Clone, Debug, Default)]
pub struct Skill {
    /// More than one if the game has the same skill several times. Empty if it is not known.
    pub ids: Vec<u32>,
    pub name: String,
    /// A profession, `common` or `monster`.
    pub list: String,
    /// Skills of the game with this name, where it is not known which one it is.
    pub maybe_ids: Vec<u32>,
    pub elite: bool,
    pub pve_only: bool,
    /// An attribute or the rank of a title.
    pub attribute: Option<String>,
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
    pub needs: Vec<String>,
    /// The rank of the first number in `values`.
    pub first_rank: u32,
    /// Numbers that grow with the attribute, one for each rank.
    pub values: BTreeMap<String, Vec<f32>>,
    /// Values that grow with another attribute than `attribute`.
    pub values_by: BTreeMap<String, String>,
    pub does: Vec<Effect>,
    /// `weak to` a kind of damage, a kind of creature, or a state such as `burning`.
    pub strong_against: Vec<String>,
    pub source: String,
}

/// One thing that a skill does.
#[derive(Clone, Debug, Default)]
pub struct Effect {
    pub what: String,
    pub amount: Option<Amount>,
    /// The amount is taken away.
    pub less: bool,
    /// Which condition, attribute, creature and so on.
    pub of: Option<String>,
    /// The kind of damage.
    pub damage: Option<String>,
    pub ignores_armor: bool,
    /// The target of the skill if there is nothing.
    pub to: Option<String>,
    pub area: Option<String>,
    pub around: Option<String>,
    pub lasts: Option<Amount>,
    /// At once if there is nothing.
    pub on: Option<String>,
    pub only_if: Option<String>,
    /// Only for targets that are one of these.
    pub against: Vec<String>,
    pub chance: Option<Amount>,
    pub times: Option<Amount>,
    pub targets: Option<Amount>,
    pub level: Option<Amount>,
    pub text: Option<String>,
}

/// A number, or the name of one of the `values`.
#[derive(Clone, Debug, PartialEq)]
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

    fn show(&self, out: &mut String) {
        let ids: Vec<_> = self.ids.iter().map(u32::to_string).collect();
        let elite = if self.elite { "elite " } else { "" };
        let _ = write!(out, "{} ({}), ", self.name, ids.join(", "));
        let _ = write!(out, "{elite}{}", self.skill_type);
        let list = (self.list != "common").then_some(self.list.as_str());
        let from = [list, self.attribute.as_deref(), self.kind.as_deref()];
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

/// Those for which `which` is true.
pub(super) fn read(db: &Connection, which: &str, values: impl Params) -> Sql<Vec<Skill>> {
    let sql = format!("SELECT * FROM skill WHERE {which} ORDER BY list, id");
    let mut skills = all(db, &sql, values, |row| {
        let skill = Skill {
            name: row.get("name")?,
            list: row.get("list")?,
            elite: row.get("elite")?,
            pve_only: row.get("pve_only")?,
            attribute: row.get("attribute")?,
            skill_type: row.get("type")?,
            kind: row.get("kind")?,
            energy: row.get("energy")?,
            adrenaline: row.get("adrenaline")?,
            sacrifice: row.get("sacrifice")?,
            upkeep: row.get("upkeep")?,
            overcast: row.get("overcast")?,
            activation: row.get("activation")?,
            recharge: row.get("recharge")?,
            source: row.get("source")?,
            ..Skill::default()
        };
        Ok((row.get::<_, i64>("id")?, skill))
    })?;
    for (id, skill) in &mut skills {
        for (sure, ids) in [(true, &mut skill.ids), (false, &mut skill.maybe_ids)] {
            let sql =
                "SELECT game_skill FROM skill_game_id WHERE skill = ? AND sure = ? ORDER BY 1";
            *ids = all(db, sql, (*id, sure), |row| row.get(0))?;
        }
        // The game says of some that they are not those of players with the same name
        if skill.list == "monster" && skill.ids.is_empty() && skill.maybe_ids.is_empty() {
            let sql = "SELECT id FROM game_skill WHERE name = ? || ' (monster skill)'";
            skill.ids = all(db, sql, [&skill.name], |row| row.get(0))?;
        }
        let sql = "SELECT needs FROM skill_needs WHERE skill = ? ORDER BY 1";
        skill.needs = all(db, sql, [*id], |row| row.get(0))?;
        let sql = "SELECT name, attribute, rank, value FROM skill_scale JOIN skill_scale_value ON scale = id \
                   WHERE skill = ? ORDER BY rank";
        let values = all(db, sql, [*id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get(2)?,
                row.get(3)?,
            ))
        })?;
        skill.first_rank = values.first().map_or(0, |(_, _, rank, _)| *rank);
        for (name, attribute, _, value) in values {
            if let Some(attribute) = attribute {
                skill.values_by.insert(name.clone(), attribute);
            }
            skill.values.entry(name).or_default().push(value);
        }
        skill.does = effects(db, *id)?;
        let sql = "SELECT coalesce('weak to ' || weak_to, lower(creature), state) FROM skill_strong_against \
                   WHERE skill = ? ORDER BY place";
        skill.strong_against = all(db, sql, [*id], |row| row.get(0))?;
    }
    Ok(skills.into_iter().map(|(_, skill)| skill).collect())
}

fn effects(db: &Connection, skill: i64) -> Sql<Vec<Effect>> {
    let sql = "SELECT * FROM skill_effect WHERE skill = ? ORDER BY place";
    let mut effects = all(db, sql, [skill], |row| {
        let effect = Effect {
            what: row.get("what")?,
            less: row.get("less")?,
            of: row.get("of")?,
            damage: row.get("damage_type")?,
            ignores_armor: row.get("ignores_armor")?,
            to: row.get("target")?,
            area: row.get("area")?,
            around: row.get("around")?,
            on: row.get("starts_on")?,
            only_if: row.get("only_if")?,
            text: row.get("text")?,
            ..Effect::default()
        };
        Ok((row.get::<_, i64>("id")?, effect))
    })?;
    for (id, effect) in &mut effects {
        let sql = "SELECT skill_effect_number.name, value, skill_scale.name FROM skill_effect_number \
                   LEFT JOIN skill_scale ON skill_scale.id = scale WHERE effect = ?";
        let numbers = all(db, sql, [*id], |row| {
            let amount = match row.get(1)? {
                Some(number) => Amount::Number(number),
                None => Amount::Value(row.get(2)?),
            };
            Ok((row.get::<_, String>(0)?, amount))
        })?;
        for (name, amount) in numbers {
            let place = match name.as_str() {
                "amount" => &mut effect.amount,
                "lasts" => &mut effect.lasts,
                "chance" => &mut effect.chance,
                "times" => &mut effect.times,
                "targets" => &mut effect.targets,
                _ => &mut effect.level,
            };
            *place = Some(amount);
        }
        let sql = "SELECT against FROM skill_effect_against WHERE effect = ? ORDER BY place";
        effect.against = all(db, sql, [*id], |row| row.get(0))?;
    }
    Ok(effects.into_iter().map(|(_, effect)| effect).collect())
}

/// Skills with `wanted` in the name, or with this ID.
pub(super) fn show(db: &Connection, wanted: &str) -> Answer<String> {
    let wanted = wanted.trim();
    let which = "id IN (SELECT skill FROM skill_game_id WHERE game_skill = ?)";
    let mut found = match wanted.parse::<u32>() {
        Ok(id) => read(db, which, [id]),
        Err(_) => read(db, "instr(lower(name), lower(?)) > 0", [wanted]),
    }
    .said()?;
    // Who writes the whole name wants only that one
    if found.iter().any(|it| it.name.eq_ignore_ascii_case(wanted)) {
        found.retain(|it| it.name.eq_ignore_ascii_case(wanted));
    }
    if found.is_empty() {
        return Err(format!("no skill fits {wanted}"));
    }
    if found.len() > MOST_SKILLS {
        let names: Vec<_> = found.iter().map(|it| it.name.as_str()).collect();
        return Ok(format!("{} skills: {}", names.len(), names.join(", ")));
    }
    let mut out = String::new();
    for skill in &found {
        skill.show(&mut out);
        for against in &skill.strong_against {
            let kind = against.strip_prefix("weak to ").unwrap_or(against);
            let sql = "SELECT DISTINCT name FROM foe WHERE creature = ?1 COLLATE NOCASE OR id IN \
                       (SELECT foe FROM foe_weakness WHERE damage_type = ?1 COLLATE NOCASE AND NOT resists) \
                       ORDER BY name";
            let foes: Vec<String> = all(db, sql, [kind], |row| row.get(0)).said()?;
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
pub(super) fn against(db: &Connection, wanted: &str) -> Answer<String> {
    let wanted = wanted.trim();
    let wanted = wanted.strip_prefix("weak to ").unwrap_or(wanted);
    // Players have no use for the others
    let sql = "SELECT DISTINCT list, name FROM skill_strong_against JOIN skill ON skill.id = skill \
               WHERE kind IS NULL AND ?1 COLLATE NOCASE IN (weak_to, creature, state) ORDER BY list, skill.id";
    let found = all(db, sql, [wanted], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    });
    let mut names: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (list, name) in found.said()? {
        names.entry(list).or_default().push(name);
    }
    if names.is_empty() {
        let sql = "SELECT DISTINCT coalesce('weak to ' || weak_to, lower(creature), state) \
                   FROM skill_strong_against ORDER BY 1";
        let known: Vec<String> = all(db, sql, [], |row| row.get(0)).said()?;
        return Err(format!(
            "no skill is strong against {wanted}. There is: {}",
            known.join(", ")
        ));
    }
    let lines = names.iter();
    let lines = lines.map(|(list, names)| format!("{list}: {}", names.join(", ")));
    Ok(lines.collect::<Vec<_>>().join("\n"))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::world::db;

    fn ours() -> Vec<Skill> {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        read(&db::read(&home).unwrap(), "true", []).unwrap()
    }

    /// Written by hand and by machine, so a wrong name of a value or an ID that is there twice is easily made.
    #[test]
    fn our_skills_have_no_mistakes() {
        let skills = ours();
        let mut ids = std::collections::BTreeSet::new();
        for skill in &skills {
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
