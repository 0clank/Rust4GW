//! Looks up skills and works with templates.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use gw_core::{Profession, SkillId};
use gw_data::{ATTRIBUTES, AttributeId, skills};
use gw_json::template::{self, Template};
use gw_record::skills::{self as saved, Saved};

type Answer = Result<String, String>;

/// Points a character of level 20 has, with those of the two quests.
// GWA2.au3: LoadAttributes. crates/gw-api/src/builds.rs works them out in its tests
const POINTS: u32 = 200;
/// What each rank costs more than the one before.
const COSTS: [u32; 12] = [1, 2, 3, 4, 5, 6, 7, 9, 11, 13, 16, 20];

/// What to look for. Everything that is given has to fit.
#[derive(Default)]
pub struct Wanted {
    /// Part of the name, or an ID.
    pub name: Option<String>,
    pub profession: Option<String>,
    pub attribute: Option<String>,
    pub elite: Option<bool>,
}

pub struct Skills {
    /// By ID. Empty if the game was never asked.
    saved: BTreeMap<u32, Saved>,
    data: std::path::PathBuf,
    problem: Option<String>,
}

impl Skills {
    pub fn load(home: &Path) -> Self {
        let read = fs::read_to_string(home.join(saved::FILE))
            .map_err(|error| error.to_string())
            .and_then(|text| saved::read(&text));
        let (skills, problem) = match read {
            Ok(skills) => (skills, None),
            Err(error) => (
                Vec::new(),
                Some(format!(
                    "The numbers of the skills are missing ({error}). The user can save them from the running game once with \
                     `mcp skills`."
                )),
            ),
        };
        Self {
            saved: skills.into_iter().map(|skill| (skill.id, skill)).collect(),
            data: home.join("data"),
            problem,
        }
    }

    pub fn find(&self, wanted: &Wanted) -> String {
        let is_like = |text: Option<&str>, part: &Option<String>| match part {
            Some(part) => {
                text.is_some_and(|text| text.to_lowercase().contains(&part.trim().to_lowercase()))
            }
            None => true,
        };
        let mut out = self.problem.clone().map(|it| it + "\n").unwrap_or_default();
        for id in saved::known() {
            let Some(info) = skills::info(id) else {
                continue;
            };
            let saved = self.saved.get(&id.0);
            let profession = info.profession.map(Profession::name);
            let is_id = wanted.name.as_deref() == Some(&*id.0.to_string());
            if (is_id || is_like(Some(info.name), &wanted.name))
                && is_like(profession, &wanted.profession)
                && is_like(
                    saved.and_then(|skill| skill.attribute.as_deref()),
                    &wanted.attribute,
                )
                && wanted.elite.is_none_or(|elite| elite == info.is_elite)
            {
                out += &self.line(id);
                out.push('\n');
            }
        }
        if out.is_empty() {
            out = "No skill fits.".into();
        }
        out
    }

    /// All about a skill in one line, and its description if the window has loaded it from the wiki.
    fn line(&self, id: SkillId) -> String {
        let Some(info) = skills::info(id) else {
            return format!("{id} (unknown)");
        };
        let mut out = format!("{id} {}", info.name);
        if info.is_elite {
            out += " [elite]";
        }
        if let Some(profession) = info.profession {
            let _ = write!(out, " | {}", profession.name());
        }
        if let Some(skill) = self.saved.get(&id.0) {
            if let Some(attribute) = &skill.attribute {
                let _ = write!(out, ", {attribute}");
            }
            let mut facts = Vec::new();
            let mut fact = |is_there: bool, text: String| {
                if is_there {
                    facts.push(text);
                }
            };
            fact(skill.energy > 0, format!("{} energy", skill.energy));
            fact(
                skill.adrenaline > 0,
                format!("{} adrenaline", skill.adrenaline),
            );
            fact(
                skill.sacrifice > 0,
                format!("{}% sacrifice", skill.sacrifice),
            );
            fact(skill.overcast > 0, format!("{} overcast", skill.overcast));
            fact(
                skill.activation > 0.0,
                format!("{} s cast", skill.activation),
            );
            fact(skill.recharge > 0, format!("{} s recharge", skill.recharge));
            let ranks = |name: &str, (low, high): (u32, u32)| format!("{name} {low}..{high}");
            fact(skill.duration != (0, 0), ranks("duration", skill.duration));
            let pair = |pair: Option<(u32, u32)>| pair.filter(|pair| *pair != (0, 0));
            facts.extend(pair(skill.scale).map(|it| ranks("scale", it)));
            facts.extend(pair(skill.bonus).map(|it| ranks("bonus", it)));
            let area = skill.area.filter(|area| *area > 0.0);
            facts.extend(area.map(|area| format!("area {area}")));
            let _ = write!(out, " | {}", facts.join(", "));
        }
        // apps/bot/src/wiki.rs keeps them there. The first line has the costs
        let file = self
            .data
            .join("skill_descriptions")
            .join(format!("{id}.txt"));
        if let Ok(text) = fs::read_to_string(file)
            && let Some((_, description)) = text.split_once('\n')
        {
            let _ = write!(out, " | {}", description.trim());
        }
        out
    }

    pub fn read_build(&self, code: &str) -> Answer {
        let build = template::read(code.trim())?;
        Ok(self.describe(&build))
    }

    fn describe(&self, build: &Template) -> String {
        let second = build.secondary.map_or("none", Profession::name);
        let mut out = format!("{} / {second}\n", build.primary.name());
        let ranks = build.attributes.iter().map(|(id, rank)| {
            let name = skills::attribute_name(*id).unwrap_or("(unknown)");
            format!("{name} {rank}")
        });
        let _ = writeln!(out, "{}", ranks.collect::<Vec<_>>().join(", "));
        for (slot, skill) in build.skills.iter().enumerate() {
            let line = skill.map_or("(empty)".into(), |id| self.line(id));
            let _ = writeln!(out, "{}. {line}", slot + 1);
        }
        for problem in problems(build) {
            let _ = writeln!(out, "Problem: {problem}");
        }
        out
    }

    /// The code of a build. Refuses one that the game would not load.
    pub fn write_build(
        &self,
        primary: &str,
        secondary: Option<&str>,
        attributes: &BTreeMap<String, u32>,
        names: &[String],
    ) -> Answer {
        let profession = |name: &str| {
            Profession::from_name(name.trim()).ok_or(format!("there is no profession {name:?}"))
        };
        if names.len() > 8 {
            return Err("a build has 8 skills at most".into());
        }
        let mut bar = [None; 8];
        for (place, name) in bar.iter_mut().zip(names) {
            *place = match name.trim() {
                "" => None,
                name => Some(skill(name)?),
            };
        }
        let ranks = attributes.iter().map(|(name, rank)| {
            let id = attribute(name).ok_or(format!("there is no attribute {name:?}"))?;
            Ok((id, *rank))
        });
        let build = Template {
            primary: profession(primary)?,
            secondary: secondary.map(profession).transpose()?,
            attributes: ranks.collect::<Result<_, String>>()?,
            skills: bar,
        };
        let problems = problems(&build);
        if !problems.is_empty() {
            return Err(problems.join("\n"));
        }
        let left = POINTS - points(&build);
        let code = template::write(&build);
        Ok(format!(
            "{code}\n{left} attribute points left\n{}",
            self.describe(&build)
        ))
    }
}

fn attribute(name: &str) -> Option<AttributeId> {
    let wanted = name.trim();
    ATTRIBUTES
        .iter()
        .map(|(_, id)| id)
        .find(|id| skills::attribute_name(*id).is_some_and(|it| it.eq_ignore_ascii_case(wanted)))
}

/// By its ID or its whole name. Of several with the same name, the first one counts.
fn skill(name: &str) -> Result<SkillId, String> {
    let is_plain = |letter: &char| letter.is_alphanumeric() || *letter == ' ';
    let plain = |text: &str| -> String {
        let letters = text.chars().filter(is_plain).flat_map(char::to_lowercase);
        letters.collect()
    };
    let wanted = plain(name);
    let id = name.parse().ok().map(SkillId);
    saved::known()
        .find(|known| match id {
            Some(id) => *known == id,
            None => skills::info(*known).is_some_and(|info| plain(info.name) == wanted),
        })
        .ok_or(format!("there is no skill {name:?}"))
}

fn points(build: &Template) -> u32 {
    let cost = |rank: u32| COSTS.iter().take(rank as usize).sum::<u32>();
    build.attributes.iter().map(|(_, rank)| cost(*rank)).sum()
}

/// Why the game would not take a build.
fn problems(build: &Template) -> Vec<String> {
    let mut problems = Vec::new();
    if build.secondary == Some(build.primary) {
        problems.push("both professions are the same".into());
    }
    for (id, rank) in &build.attributes {
        let name = skills::attribute_name(*id).unwrap_or("(unknown attribute)");
        let core = gw_core::AttributeId(id.0);
        let of_second = build.secondary.is_some_and(|second| {
            second.attributes().any(|it| it == core) && second.primary_attribute() != core
        });
        if !of_second && !build.primary.attributes().any(|it| it == core) {
            problems.push(format!("{name} does not belong to these professions"));
        }
        if *rank > 12 {
            problems.push(format!(
                "{name} {rank}: points give 12 at most, the rest comes from runes"
            ));
        }
    }
    let points = points(build);
    if points > POINTS {
        problems.push(format!(
            "the attributes cost {points} points, but there are only {POINTS}"
        ));
    }
    let bar: Vec<_> = build.skills.iter().flatten().collect();
    for (place, id) in bar.iter().enumerate() {
        let info = skills::info(**id);
        let name = info.map_or(id.to_string(), |info| info.name.into());
        if bar[..place].contains(id) {
            problems.push(format!("{name} is there twice"));
        }
        if let Some(profession) = info.and_then(|info| info.profession)
            && profession != build.primary
            && Some(profession) != build.secondary
        {
            problems.push(format!("{name} is a skill of a {}", profession.name()));
        }
    }
    let elites = bar
        .iter()
        .filter(|id| skills::info(***id).is_some_and(|info| info.is_elite));
    if elites.count() > 1 {
        problems.push("there is more than one elite skill".into());
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skills() -> Skills {
        Skills::load(Path::new("/there/is/no/such/folder"))
    }

    fn write(primary: &str, attributes: &[(&str, u32)], names: &[&str]) -> Answer {
        let attributes = attributes
            .iter()
            .map(|(name, rank)| ((*name).into(), *rank));
        let names: Vec<_> = names.iter().map(|name| (*name).into()).collect();
        skills().write_build(primary, Some("monk"), &attributes.collect(), &names)
    }

    // Warden.au3: WARDEN_PLAYER_SKILLBAR
    #[test]
    fn a_build_of_the_original_gets_the_same_code() {
        let names = [
            "Protective Spirit",
            "Shield of Absorption",
            "Shielding Hands",
            "Ebon Battle Standard of Honor",
            "hundred blades",
            "I Am Unstoppable!",
            "Whirlwind Attack",
            "Balthazar's Spirit",
        ];
        let attributes = [
            ("Swordsmanship", 12),
            ("Strength", 3),
            ("protection prayers", 12),
        ];
        // 97 + 6 + 97
        let answer = write("Warrior", &attributes, &names).unwrap();
        assert!(answer.contains("\n0 attribute points left\n"), "{answer}");
        assert!(answer.starts_with("OQMT844QZqe4ualIXsvgmcHUeA"), "{answer}");
    }

    #[test]
    fn what_the_game_would_refuse_is_said_at_once() {
        let many = [("Swordsmanship", 12), ("Strength", 9), ("Tactics", 9)];
        // 97 + 48 + 48 fits, and one more rank does not
        assert!(write("warrior", &many, &[]).is_ok());
        let reason = write("warrior", &[many[0], ("Strength", 10), many[2]], &[]).unwrap_err();
        assert_eq!(
            reason,
            "the attributes cost 206 points, but there are only 200"
        );

        let reason =
            |attributes: &[_], names: &[_]| write("warrior", attributes, names).unwrap_err();
        // Only a monk has it, not somebody with monk as the second one
        assert!(reason(&[("Divine Favor", 3)], &[]).contains("does not belong"));
        assert!(reason(&[], &["Flare"]).contains("elementalist"));
        assert!(reason(&[], &["Hundred Blades", "Hundred Blades"]).contains("twice"));
        let elites = ["Hundred Blades", "Shield of Judgment"];
        assert!(reason(&[], &elites).contains("more than one elite"));
        assert!(reason(&[], &["Flair"]).contains("no skill \"Flair\""));
    }

    #[test]
    fn skills_are_found_without_the_file_but_with_a_hint() {
        let wanted = Wanted {
            name: Some("shadow form".into()),
            ..Wanted::default()
        };
        let found = skills().find(&wanted);
        assert!(found.contains("mcp skills"), "{found}");
        assert!(
            found.contains("826 Shadow Form [elite] | assassin"),
            "{found}"
        );
    }
}
