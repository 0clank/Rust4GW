//! The rules for using skills, from the folder `skills`: see `docs/skill-rules.md`.
//!
//! `common.json` has the skills without a profession, and what holds for whole types of skills. Every other file there is about
//! one profession. The files in `builds` change some rules for skill bars with certain skills.
//!
//! Something wrong in one rule only leaves out that rule: the others still work.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use gw_core::{Profession, SkillId};
use gw_data::skills;
use gw_engine::tactics::{BuildRules, RuleBook, SkillRule};
use serde::Deserialize;
use serde_json::{Map, Value};

/// Next to the folder `bots`.
pub const FOLDER: &str = "skills";
const BUILDS: &str = "builds";
const COMMON: &str = "common.json";
const VERSION: u32 = 1;

type Object = Map<String, Value>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleFile {
    format: String,
    version: u32,
    /// Such as `assassin`. Not in `common.json`.
    profession: Option<String>,
    /// For whoever reads the file.
    #[serde(default, rename = "description")]
    _description: Option<String>,
    /// Only in `common.json`. Holds for all skills of a type. `attack` holds for the three dagger attacks too.
    #[serde(default)]
    types: HashMap<String, Object>,
    #[serde(default)]
    skills: Object,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BuildFile {
    format: String,
    version: u32,
    name: String,
    #[serde(default, rename = "description")]
    _description: Option<String>,
    /// The file is used when all these skills are on the bar.
    when: Vec<String>,
    #[serde(default)]
    skills: Object,
}

/// Reads all files in the folder. The texts say what is wrong in them.
pub fn load(folder: &Path) -> (RuleBook, Vec<String>) {
    let mut problems = Vec::new();
    if !folder.is_dir() {
        problems.push(format!(
            "There are no rules for skills in {}: they are used from 1 to 8",
            folder.display()
        ));
        return (RuleBook::default(), problems);
    }
    let mut reader = Reader {
        types: HashMap::new(),
        texts: HashMap::new(),
        problems,
    };
    let common_file = folder.join(COMMON);
    let mut common = HashMap::new();
    if let Some(file) = reader.rule_file(&common_file) {
        if file.profession.is_some() {
            reader.wrong(&common_file, "has no \"profession\"");
        }
        reader.types = file.types;
        common = reader.rules(&common_file, file.skills);
    }
    let mut classes = HashMap::new();
    for path in reader.files(folder) {
        if path == common_file {
            continue;
        }
        let Some(file) = reader.rule_file(&path) else {
            continue;
        };
        if !file.types.is_empty() {
            reader.wrong(&path, "\"types\" are only read from common.json");
        }
        let profession = file.profession.as_deref().unwrap_or_default();
        if !Profession::ALL.iter().any(|one| one.name() == profession) {
            reader.wrong(&path, &format!("no profession \"{profession}\""));
            continue;
        }
        let rules = reader.rules(&path, file.skills);
        classes.extend(rules);
    }
    let builds = folder.join(BUILDS);
    let builds = if builds.is_dir() {
        reader.files(&builds)
    } else {
        Vec::new()
    };
    let builds = builds.iter().filter_map(|path| reader.build(path));
    let builds = builds.collect();
    (RuleBook::new(common, classes, builds), reader.problems)
}

struct Reader {
    types: HashMap<String, Object>,
    /// What the files say about each skill, before the types are added. A build changes this.
    texts: HashMap<String, Object>,
    problems: Vec<String>,
}

impl Reader {
    fn wrong(&mut self, file: &Path, what: &str) {
        self.problems.push(format!("{}: {what}", file.display()));
    }

    /// The JSON files in a folder, sorted.
    fn files(&mut self, folder: &Path) -> Vec<PathBuf> {
        let entries = match fs::read_dir(folder) {
            Ok(entries) => entries,
            Err(error) => {
                self.wrong(folder, &error.to_string());
                return Vec::new();
            }
        };
        let paths = entries.filter_map(|entry| Some(entry.ok()?.path()));
        let is_json = |path: &PathBuf| path.extension().is_some_and(|end| end == "json");
        let mut paths: Vec<_> = paths.filter(is_json).collect();
        paths.sort();
        paths
    }

    fn file<T: serde::de::DeserializeOwned>(&mut self, path: &Path) -> Option<T> {
        let text = fs::read_to_string(path).map_err(|error| error.to_string());
        // Editors on Windows may put a mark at the beginning
        let read = text.and_then(|text| {
            let text = text.trim_start_matches('\u{feff}');
            serde_json::from_str(text).map_err(|error| error.to_string())
        });
        read.map_err(|why| self.wrong(path, &format!("not used: {why}")))
            .ok()
    }

    fn is_known(&mut self, path: &Path, format: &str, wanted: &str, version: u32) -> bool {
        let is_known = format == wanted && version == VERSION;
        if !is_known {
            let what = format!("not used: it has to be \"{wanted}\", version {VERSION}");
            self.wrong(path, &what);
        }
        is_known
    }

    fn rule_file(&mut self, path: &Path) -> Option<RuleFile> {
        let file: RuleFile = self.file(path)?;
        self.is_known(path, &file.format, "Rust4GW skills", file.version)
            .then_some(file)
    }

    fn rules(&mut self, path: &Path, texts: Object) -> HashMap<SkillId, SkillRule> {
        let mut rules = HashMap::new();
        for (name, text) in texts {
            let Value::Object(text) = text else {
                self.wrong(path, &format!("{name}: not used: it has to be an object"));
                continue;
            };
            if let Some((ids, rule)) = self.rule(path, &name, &text) {
                rules.extend(ids.into_iter().map(|id| (id, rule.clone())));
                self.texts.insert(name, text);
            }
        }
        rules
    }

    fn rule(
        &mut self,
        path: &Path,
        name: &str,
        text: &Object,
    ) -> Option<(Vec<SkillId>, SkillRule)> {
        let ids: Vec<_> = skills::by_name(name).collect();
        let read = || {
            if ids.is_empty() {
                return Err("there is no skill with this name".to_owned());
            }
            let full = Value::Object(self.with_types(text));
            let rule: SkillRule =
                serde_json::from_value(full).map_err(|error| error.to_string())?;
            rule.check().map(|()| rule)
        };
        match read() {
            Ok(rule) => Some((ids, rule)),
            Err(why) => {
                self.wrong(path, &format!("{name}: not used: {why}"));
                None
            }
        }
    }

    /// Adds what holds for the type of a skill.
    fn with_types(&self, text: &Object) -> Object {
        let kind = text.get("type").and_then(Value::as_str).unwrap_or_default();
        let is_dagger = matches!(kind, "lead" | "off_hand" | "dual");
        let kinds = is_dagger.then_some("attack").into_iter().chain([kind]);
        let mut full = Object::new();
        for shared in kinds.filter_map(|kind| self.types.get(kind)) {
            merge(&mut full, shared, true);
        }
        merge(&mut full, text, true);
        full
    }

    fn build(&mut self, path: &Path) -> Option<BuildRules> {
        let file: BuildFile = self.file(path)?;
        if !self.is_known(path, &file.format, "Rust4GW build", file.version) {
            return None;
        }
        let needs: Vec<Vec<_>> = file
            .when
            .iter()
            .map(|name| skills::by_name(name).collect())
            .collect();
        if needs.is_empty() || needs.iter().any(Vec::is_empty) {
            self.wrong(path, "not used: \"when\" needs names of skills that exist");
            return None;
        }
        let mut rules = HashMap::new();
        for (name, change) in file.skills {
            let Value::Object(change) = change else {
                self.wrong(path, &format!("{name}: not used: it has to be an object"));
                continue;
            };
            let mut text = self.texts.get(&name).cloned().unwrap_or_default();
            merge(&mut text, &change, false);
            if let Some((ids, rule)) = self.rule(path, &name, &text) {
                rules.extend(ids.into_iter().map(|id| (id, rule.clone())));
            }
        }
        Some(BuildRules {
            name: file.name,
            needs,
            rules,
        })
    }
}

/// Puts the fields of `over` into `base`, those of objects one by one. `null` takes a field out.
///
/// With `adds`, lists of conditions become one: what is forbidden for all attacks stays forbidden for one that forbids more.
fn merge(base: &mut Object, over: &Object, adds: bool) {
    for (name, value) in over {
        match (base.get_mut(name), value) {
            (_, Value::Null) => {
                base.remove(name);
            }
            (Some(Value::Object(inner)), Value::Object(value)) => {
                merge_conditions(inner, value, adds);
            }
            _ => {
                base.insert(name.clone(), value.clone());
            }
        }
    }
}

fn merge_conditions(base: &mut Object, over: &Object, adds: bool) {
    for (name, value) in over {
        let before = base.get(name).filter(|_| adds && !value.is_null());
        let is_text = |value: &Value| value.is_string() || value.is_array();
        if value.is_null() {
            base.remove(name);
        } else if let Some(before) = before.filter(|before| is_text(before) && is_text(value)) {
            let list = |value: &Value| match value {
                Value::Array(values) => values.clone(),
                value => vec![value.clone()],
            };
            let both = [list(before), list(value)].concat();
            base.insert(name.clone(), Value::Array(both));
        } else {
            base.insert(name.clone(), value.clone());
        }
    }
}
