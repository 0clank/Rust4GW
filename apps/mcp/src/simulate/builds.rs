//! Which of the skills that the wiki has for a kind of foe one of them really has. Many kinds have several builds, such as the
//! Afflicted, and each foe has one of those. Some can change what they are.

use std::collections::{BTreeMap, BTreeSet};

use gw_record::world::{KnownKind, Skill};
use gw_sim::FormFor;

const PROFESSIONS: [&str; 10] = [
    "warrior",
    "ranger",
    "monk",
    "necromancer",
    "mesmer",
    "elementalist",
    "assassin",
    "ritualist",
    "paragon",
    "dervish",
];
/// Who has it can become something else: https://wiki.guildwars.com/wiki/Reform_Carvings
const REFORM_CARVINGS: &str = "reform carvings";
/// and https://wiki.guildwars.com/wiki/Elemental_Shift
const ELEMENTAL_SHIFT: &str = "elemental shift";

/// What the Afflicted do at their death during Winds of Change alone, instead of Afflicted Soul Explosion. The wiki names those
/// builds only by their elites: https://wiki.guildwars.com/wiki/Afflicted_Ranger
const DURING_WINDS_OF_CHANGE: [&str; 8] = [
    "Chaotic Soul Explosion",
    "Dark Soul Explosion",
    "Ethereal Soul Explosion",
    "Fiery Soul Explosion",
    "Plague Spring",
    "Rejuvenating Soul Explosion",
    "Shadowy Soul Explosion",
    "Unbalancing Soul Explosion",
];

/// Names in small letters.
#[derive(Debug, Default)]
pub struct Skills {
    pub has: BTreeSet<String>,
    /// Those of other builds, which this one does not have.
    pub others: BTreeSet<String>,
    /// What it can have instead.
    pub forms: Vec<(FormFor, BTreeSet<String>)>,
    /// It is the first of them now.
    pub in_first_form: bool,
}

/// When a foe has a skill, by the words of the wiki.
#[derive(Clone, Debug, PartialEq)]
enum Row {
    /// Not in this mode, not at this level, not on this map, or only for a quest or an event.
    Never,
    Always,
    /// Because of its level.
    Level,
    /// With one of several builds, by the name of that.
    Build(String),
}

/// The ones that a foe of this level has, with `true` for a level in hard mode. `skills` are all that the wiki has for its kind, `places` what the map is
/// part of, and `seen` what others of its kind have used. `number` decides between builds that are as likely.
pub fn choose(
    foe: &KnownKind,
    skills: &[Skill],
    level: (u8, bool),
    places: &[String],
    seen: &BTreeSet<String>,
    number: usize,
) -> Skills {
    let mut always = BTreeSet::new();
    let mut builds: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for known in &foe.skills {
        let name = known.name.to_lowercase();
        let only = known.only.as_deref();
        // Elites of the same words, which name a build
        let mates = foe.skills.iter().filter(|it| it.only == known.only);
        let is_elite = |name: &str| skills.iter().any(|it| it.elite && same(&it.name, name));
        let mates = mates.map(|it| it.name.as_str());
        if only.is_some() && mates.clone().any(|it| DURING_WINDS_OF_CHANGE.contains(&it)) {
            continue;
        }
        let elites = mates.filter(|it| is_elite(it));
        let elites: Vec<_> = elites.map(str::to_lowercase).collect();
        match row(only, (level.0, level.1, &foe.levels), places, &elites) {
            Row::Never => {}
            Row::Always => {
                always.insert(name);
            }
            Row::Level => {
                builds.entry(String::new()).or_default().insert(name);
            }
            Row::Build(build) => {
                builds.entry(build).or_default().insert(name);
            }
        }
    }
    if always.contains(ELEMENTAL_SHIFT) {
        return by_element(&always, skills, number);
    }
    if builds.values().any(|it| it.contains(REFORM_CARVINGS)) {
        return by_carving(&always, &builds);
    }
    let is_of = |build: &str, name: &String| {
        let mut others = builds.iter().filter(|(other, _)| *other != build);
        !always.contains(name) && !others.any(|(_, skills)| skills.contains(name))
    };
    let was_seen = |(build, skills): &(&String, &BTreeSet<String>)| {
        let mut names = skills.iter().filter(|it| seen.contains(*it));
        names.any(|name| is_of(build, name))
    };
    let mut likely: Vec<_> = builds.iter().filter(was_seen).collect();
    if likely.is_empty() {
        // Those with a name are mostly from another part of the world than those with a level
        likely = match builds.get_key_value("") {
            Some(by_level) => vec![by_level],
            None => builds.iter().collect(),
        };
    }
    let mut has = always.clone();
    if !likely.is_empty() {
        let (_, own) = likely[number % likely.len()];
        has.extend(own.iter().cloned());
    }
    let all = builds.into_values().flatten();
    Skills {
        others: all.filter(|it| !has.contains(it)).collect(),
        has,
        ..Skills::default()
    }
}

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// It is of one element at any time.
fn by_element(always: &BTreeSet<String>, skills: &[Skill], number: usize) -> Skills {
    let mut forms: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for skill in skills {
        let name = skill.name.to_lowercase();
        if let Some(element) = skill
            .attribute
            .as_deref()
            .filter(|_| always.contains(&name))
        {
            forms.entry(element).or_default().insert(name);
        }
    }
    let mut forms: Vec<_> = forms.into_values().collect();
    if !forms.is_empty() {
        let first = number % forms.len();
        forms.rotate_left(first);
    }
    for form in &mut forms {
        form.insert(ELEMENTAL_SHIFT.into());
    }
    Skills {
        in_first_form: !forms.is_empty(),
        forms: forms.into_iter().map(|it| (FormFor::Any, it)).collect(),
        ..Skills::default()
    }
}

/// A tablet that becomes one of three professions.
// https://wiki.guildwars.com/wiki/Graven_Monolith: mostly a mesmer, a dervish when its health is low, and sometimes a paragon if
// others are near
fn by_carving(always: &BTreeSet<String>, builds: &BTreeMap<String, BTreeSet<String>>) -> Skills {
    let form = |(name, skills): (&String, &BTreeSet<String>)| {
        let is_for = match name.as_str() {
            "mesmer" => FormFor::Any,
            "dervish" => FormFor::Wounded,
            "paragon" => FormFor::Company,
            _ => return None,
        };
        Some((is_for, skills.union(always).cloned().collect()))
    };
    let mut has = always.clone();
    has.insert(REFORM_CARVINGS.into());
    Skills {
        has,
        forms: builds.iter().filter_map(form).collect(),
        ..Skills::default()
    }
}

/// The level of a foe, whether that is one in hard mode, and those that its kind has in normal and in hard mode.
type Levels<'a> = (u8, bool, &'a [(u8, Option<u8>)]);

fn row(only: Option<&str>, level: Levels, places: &[String], elites: &[String]) -> Row {
    let mut row = Row::Always;
    let mut parts = Vec::new();
    for part in only.iter().flat_map(|it| it.split(';')) {
        // Levels can have commas between them
        match by_level(&part.to_lowercase(), level) {
            Some(_) => parts.push(part),
            None => parts.extend(part.split(',')),
        }
    }
    for part in parts {
        let part = part.replace("(elite)", "").to_lowercase();
        let part = part.trim().trim_end_matches('/').trim();
        let build = part.strip_suffix(" version").unwrap_or(part);
        let place = part.strip_prefix("in ").unwrap_or(part);
        if part.is_empty() {
            continue;
        }
        if let Some((fits, has_level)) = by_level(part, level) {
            if !fits {
                return Row::Never;
            }
            if has_level && row == Row::Always {
                row = Row::Level;
            }
        } else if places.iter().any(|it| same(it, place)) {
        } else if is_build(build, elites) {
            row = Row::Build(build.to_owned());
        } else {
            return Row::Never;
        }
    }
    row
}

/// Whether the words name one of several builds.
fn is_build(words: &str, elites: &[String]) -> bool {
    let weapon = words.strip_suffix(" wielding");
    let weapon = weapon.or(words.strip_suffix(" wielder"));
    let weapon = weapon.or(words.strip_suffix("-wielder"));
    let form = words == "tablet form";
    let is_named = |it: &String| it == words || it.strip_suffix('s') == Some(words);
    form || weapon.is_some_and(|it| !it.contains(' '))
        || words == "no elite"
        || PROFESSIONS.contains(&words)
        || elites.iter().any(is_named)
}

/// If the words are only about levels and the mode: whether they fit, and whether there is a level among them. The wiki mostly
/// has the level of normal mode there: Afflicted of level 14 are of level 24 in hard mode.
fn by_level(words: &str, (level, is_hard, all): Levels) -> Option<(bool, bool)> {
    let mut levels = Vec::new();
    let mut and_above = false;
    let mut is_not = false;
    // Without the word mode, normal is what some are who have another version elsewhere
    let is_said_for_normal_mode = words.contains("normal mode");
    for word in words.split(|it: char| !it.is_alphanumeric()) {
        match (word.parse::<u8>(), word) {
            (Ok(number), _) => levels.push(number),
            (_, "above") => and_above = true,
            (_, "not") => is_not = true,
            (_, "normal") if is_said_for_normal_mode => {}
            (
                _,
                "" | "at" | "in" | "hard" | "mode" | "elite" | "level" | "levels" | "and" | "only",
            ) => {}
            _ => return None,
        }
    }
    let is_said_for_hard_mode = words.contains("hard");
    if is_said_for_hard_mode && !is_hard || is_said_for_normal_mode && is_hard {
        return Some((false, false));
    }
    let fits = |it: &u8| {
        let same = all.iter().filter(|(normal, _)| normal == it);
        let mut known = same.filter_map(|(_, hard)| *hard).peekable();
        let is_same = if !is_hard || is_said_for_hard_mode || known.peek().is_none() {
            *it == level
        } else {
            known.any(|hard| hard == level)
        };
        is_same || and_above && *it < level
    };
    Some((
        levels.is_empty() || levels.iter().any(fits) != is_not,
        !levels.is_empty(),
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::path::Path;

    use gw_record::world;

    use super::*;

    fn chosen(name: &str, level: u8, seen: &[&str], number: usize) -> Skills {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let foe = world::known_foes(&home, name).unwrap().remove(0);
        let skills = world::skills_of_foe(&home, foe.id).unwrap();
        let seen = seen.iter().map(|it| (*it).to_owned()).collect();
        choose(&foe, &skills, (level, true), &[], &seen, number)
    }

    #[test]
    fn a_skill_can_be_for_some_levels_and_places_alone() {
        let fits = |only, level| row(only, (level, true, &[]), &["Nightfall".into()], &[]);
        for only in ["hard mode", "elite; hard mode", "Nightfall; hard mode"] {
            assert_eq!(fits(Some(only), 24), Row::Always, "{only}");
        }
        assert_eq!(fits(None, 24), Row::Always);
        let of_levels = Some("levels 25, 28, and 30 only");
        assert_eq!(fits(of_levels, 28), Row::Level);
        assert_eq!(fits(of_levels, 24), Row::Never);
        assert_eq!(fits(Some("level 20 and above"), 24), Row::Level);
        for only in [
            "during A Favor Returned",
            "during hard mode Titan quests",
            "Prophecies",
            "normal mode, level 15",
        ] {
            assert_eq!(fits(Some(only), 15), Row::Never, "{only}");
        }
    }

    /// https://wiki.guildwars.com/wiki/Afflicted_Ranger: of level 24 in hard mode are those that have level 14 in normal mode, and
    /// of level 26 those that have 20 or 24.
    #[test]
    fn afflicted_have_the_skills_of_their_level_and_none_of_winds_of_change() {
        for number in 0..4 {
            let has = |level| chosen("Afflicted Ranger", level, &["kindle arrows"], number).has;
            assert!(!has(24).contains("marauder's shot") && has(24).contains("throw dirt"));
            assert!(has(26).contains("marauder's shot"));
            for level in [24, 26] {
                assert!(has(level).contains("afflicted soul explosion"));
                assert!(!has(level).contains("plague spring"));
            }
            assert!(
                !chosen("Afflicted Mesmer", 26, &[], number)
                    .has
                    .contains("chaotic soul explosion")
            );
        }
    }

    /// https://wiki.guildwars.com/wiki/Ascalonian_Warrior
    #[test]
    fn a_foe_has_one_build_of_its_kind() {
        let sword = chosen("Ascalonian Warrior", 24, &["gash"], 0);
        let axe = chosen("Ascalonian Warrior", 24, &["eviscerate"], 0);
        for (own, other, build) in [
            ("hundred blades", "eviscerate", &sword),
            ("eviscerate", "hundred blades", &axe),
        ] {
            assert!(build.has.contains(own) && build.has.contains("hammer bash"));
            assert!(!build.has.contains(other) && build.others.contains(other));
            // Both have it
            assert!(!build.others.contains("healing signet"));
        }
        // Nobody has seen any, so they are of all sorts
        let one = |number| chosen("Ascalonian Warrior", 24, &[], number).has;
        let all: BTreeSet<_> = (0..6).map(one).collect();
        assert!(all.len() > 1);
    }

    /// https://wiki.guildwars.com/wiki/Graven_Monolith and https://wiki.guildwars.com/wiki/Chromatic_Drake
    #[test]
    fn some_foes_have_forms() {
        let monolith = chosen("Graven Monolith", 24, &[], 0);
        assert_eq!(monolith.has, BTreeSet::from(["reform carvings".into()]));
        let wounded = |(is_for, _): &&(FormFor, BTreeSet<String>)| *is_for == FormFor::Wounded;
        let (_, dervish) = monolith.forms.iter().find(wounded).unwrap();
        assert!(dervish.contains("dust cloak") && !dervish.contains("clumsiness"));
        assert_eq!(monolith.forms.len(), 3);

        let drake = chosen("Chromatic Drake", 24, &[], 1);
        assert_eq!(drake.forms.len(), 4);
        for (_, skills) in &drake.forms {
            assert!(skills.contains("elemental shift"));
            assert!(!(skills.contains("mind burn") && skills.contains("mind freeze")));
        }
    }
}
