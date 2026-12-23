//! Turns the ID files of BotsHub into the tables of `gw-data`.
//!
//! Which table a constant belongs to is decided by the `#Region` it stands in, see [`RULES`]. A constant in a region without a
//! rule is an error, so that nothing new in the source is lost without notice.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;

use crate::autoit::{self, Statement, Value};

const MAPS: &str = "GWA2_ID_Maps.au3";
const SKILLS: &str = "GWA2_ID_Skills.au3";
const ITEMS: &str = "GWA2_ID_Items.au3";
const QUESTS: &str = "GWA2_ID_Quests.au3";
const GENERAL: &str = "GWA2_ID.au3";
const MODS: &str = "Utils-Items_Modstructs.au3";
pub const FESTIVALS: &str = "Utils.au3";
/// Names, professions and elites of the skills.
pub const SKILL_LIST: &str = "BotsHub-Skills.tsv";

/// The files with IDs. All are in `lib`.
pub const ID_FILES: [&str; 6] = [GENERAL, MAPS, SKILLS, ITEMS, QUESTS, MODS];

/// Stands for "not known" in the source. GWA2_ID_Items.au3: region Anniversary Weapon skins
const PLACEHOLDER: i64 = 999_999;

/// Names that the source uses but never declares, with the one that is meant.
const CORRECTIONS: [(&str, &str); 1] = [
    // GWA2_ID_Maps.au3 sets $ID_LIONS_ARCH from it. TitleTour.au3, $TITLE_TOUR_FESTIVAL_MAPS, has the right name.
    (
        "ID_LIONS_ARCH_CANTHAN_NEW_YEAR",
        "ID_LIONS_ARCH_CANTHANS_NEW_YEAR",
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Table {
    Maps,
    Skills,
    Items,
    Foes,
    Heroes,
    Quests,
    Titles,
    Attributes,
    ItemTypes,
    Rarities,
    Dyes,
    Chests,
    Mods,
}

impl Table {
    /// Name of the static, type of the IDs, and where that type is from.
    fn rust(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Maps => ("MAPS", "MapId", "gw_core"),
            Self::Skills => ("SKILLS", "SkillId", "gw_core"),
            Self::Items => ("ITEMS", "ModelId", "gw_core"),
            Self::Foes => ("FOES", "ModelId", "gw_core"),
            Self::Heroes => ("HEROES", "HeroId", "gw_core"),
            Self::Quests => ("QUESTS", "QuestId", "crate"),
            Self::Titles => ("TITLES", "TitleId", "crate"),
            Self::Attributes => ("ATTRIBUTES", "AttributeId", "crate"),
            Self::ItemTypes => ("ITEM_TYPES", "ItemType", "crate"),
            Self::Rarities => ("RARITIES", "Rarity", "crate"),
            Self::Dyes => ("DYES", "DyeColor", "crate"),
            Self::Chests => ("CHESTS", "GadgetId", "crate"),
            Self::Mods => ("MODS", "ModStruct", "crate"),
        }
    }
}

enum Rule {
    Into(Table),
    LeaveOut(&'static str),
}

use Rule::{Into, LeaveOut};

const IN_CORE: &str = "written by hand in gw-core";
const STATE: &str =
    "a value read from the game, not an ID to look up. Belongs to the code that reads it";

/// File, region, and what happens to its constants. The innermost region with a rule counts.
const RULES: &[(&str, &str, Rule)] = &[
    (GENERAL, "Unknown IDs", Into(Table::Items)),
    (GENERAL, "Modes", LeaveOut(IN_CORE)),
    (GENERAL, "Districts and Regions", LeaveOut(IN_CORE)),
    (GENERAL, "Professions", LeaveOut(IN_CORE)),
    (
        GENERAL,
        "Team Sizes",
        LeaveOut("a number of players, not an ID"),
    ),
    (
        GENERAL,
        "Hero combat behaviour",
        LeaveOut("a setting of a command, not an ID to look up"),
    ),
    (GENERAL, "Agents Allegiance", LeaveOut(IN_CORE)),
    (GENERAL, "Agents Types", LeaveOut(IN_CORE)),
    (GENERAL, "Agents TypeMap Values", LeaveOut(STATE)),
    (GENERAL, "Profession Attributes", Into(Table::Attributes)),
    (GENERAL, "MapMarkers", Into(Table::Chests)),
    (GENERAL, "Hero IDs", Into(Table::Heroes)),
    (GENERAL, "Titles", Into(Table::Titles)),
    // Conditions are skills: GWA2_ID_Skills.au3 has the same numbers, commented out
    (GENERAL, "Conditions", Into(Table::Skills)),
    (GENERAL, "Mob IDs", Into(Table::Foes)),
    (MAPS, "MapTypes", LeaveOut(IN_CORE)),
    (MAPS, "Map Campaign", LeaveOut(STATE)),
    (MAPS, "Map Continent", LeaveOut(STATE)),
    (MAPS, "Region Type", LeaveOut(STATE)),
    (MAPS, "Region", LeaveOut(STATE)),
    (MAPS, "Map Location IDs", Into(Table::Maps)),
    (MAPS, "Varying Map Location IDs", Into(Table::Maps)),
    (SKILLS, "Skill Weapon Type", LeaveOut(STATE)),
    (SKILLS, "Skill IDs", Into(Table::Skills)),
    (ITEMS, "Item Type IDs", Into(Table::ItemTypes)),
    (ITEMS, "Dyes", Into(Table::Dyes)),
    (ITEMS, "Items", Into(Table::Items)),
    (QUESTS, "Quest States", LeaveOut(STATE)),
    (QUESTS, "Quest IDs", Into(Table::Quests)),
    (MODS, "Weapon mod IDs", Into(Table::Items)),
    (MODS, "Runes", Into(Table::Items)),
];

fn rule(file: &str, name: &str, regions: &[String]) -> Option<&'static Rule> {
    match name {
        // The item. The other constants of its region are colours
        "ID_DYES" => return Some(&Into(Table::Items)),
        _ if name.starts_with("RARITY_") => return Some(&Into(Table::Rarities)),
        _ if name.starts_with("STRUCT_") => return Some(&Into(Table::Mods)),
        _ => {}
    }
    regions.iter().rev().find_map(|region| {
        RULES
            .iter()
            .find(|(rule_file, rule_region, _)| *rule_file == file && rule_region == region)
            .map(|(_, _, rule)| rule)
    })
}

/// A constant or other statement that is in no table.
#[derive(Debug)]
pub struct LeftOut {
    pub file: &'static str,
    pub line: usize,
    pub text: String,
    pub reason: &'static str,
}

/// Everything the converter makes.
#[derive(Debug, Default)]
pub struct Output {
    /// Path inside `crates/gw-data`, and content.
    pub files: BTreeMap<String, String>,
    /// Constants in each table. Maps that change with the festivals are counted too.
    pub counts: BTreeMap<Table, usize>,
    pub left_out: Vec<LeftOut>,
}

struct Constant {
    file: &'static str,
    line: usize,
    name: String,
    value: Value,
}

struct Entry {
    name: String,
    /// As it is written in Rust, without the type: `42` or `"0500D822"`.
    value: String,
    number: i64,
}

/// Name for bots: `$ID_MOUNT_QINKAI` is `MOUNT_QINKAI`.
fn bot_name(constant: &str) -> &str {
    constant.strip_prefix("ID_").unwrap_or(constant)
}

/// Converts the sources, given as file name and content. An error lists everything that has to be looked at.
pub fn convert(sources: &HashMap<&'static str, String>) -> Result<Output, String> {
    let mut problems = Vec::new();
    let source = |file: &str| {
        sources
            .get(file)
            .map(String::as_str)
            .ok_or_else(|| format!("{file} is missing"))
    };

    let mut statements: Vec<(&'static str, Statement)> = Vec::new();
    for file in ID_FILES {
        statements.extend(
            autoit::statements(source(file)?)
                .into_iter()
                .map(|s| (file, s)),
        );
    }

    let mut constants = Constants::default();
    let mut tables: BTreeMap<Table, Vec<Entry>> = BTreeMap::new();
    let mut seasonal = Vec::new();
    let mut output = Output::default();
    let mut sorted = Vec::new();

    for (file, statement) in &statements {
        let (file, line) = (*file, statement.line);
        let mut leave_out = |reason| {
            output.left_out.push(LeftOut {
                file,
                line,
                text: statement.text.clone(),
                reason,
            });
        };
        let Some((name, value)) = autoit::declaration(&statement.text) else {
            leave_out("code, not a constant");
            continue;
        };
        let is_list = match &value {
            Value::Other => true,
            Value::Reference(name) => constants.lists.contains_key(name),
            _ => false,
        };
        if is_list {
            constants.lists.insert(name.clone(), statement.text.clone());
            if !DISPLAY_LISTS.contains(&name.as_str()) {
                leave_out("a list or map, not an ID");
            }
            continue;
        }
        match rule(file, &name, &statement.regions) {
            None => problems.push(format!(
                "{file}:{line}: no rule for ${name} in region {:?}",
                statement.regions
            )),
            Some(LeaveOut(reason)) => leave_out(reason),
            Some(Into(_)) if value == Value::Number(PLACEHOLDER) => {
                leave_out("placeholder, the ID is not known");
            }
            Some(Into(table)) => sorted.push((*table, constants.all.len())),
        }
        if constants
            .names
            .insert(name.clone(), constants.all.len())
            .is_some()
        {
            problems.push(format!("{file}:{line}: ${name} is declared twice"));
        }
        constants.all.push(Constant {
            file,
            line,
            name,
            value,
        });
    }

    for (table, index) in sorted {
        let constant = &constants.all[index];
        *output.counts.entry(table).or_default() += 1;
        if let Value::Choice(choices, otherwise) = &constant.value {
            seasonal.push((bot_name(&constant.name), choices, otherwise));
            continue;
        }
        match constants.entry(table, constant) {
            Ok(entry) => tables.entry(table).or_default().push(entry),
            Err(problem) => {
                problems.push(format!("{}:{}: {problem}", constant.file, constant.line))
            }
        }
    }

    for (table, entries) in &tables {
        let mut names = HashSet::new();
        for entry in entries {
            if !names.insert(&entry.name) {
                problems.push(format!("{table:?}: {} is there twice", entry.name));
            }
        }
    }
    let mut made = || -> Result<(), String> {
        for (table, entries) in &tables {
            let (name, _, _) = table.rust();
            let mut text = header();
            match table {
                Table::Heroes => text += &heroes(&constants, entries)?,
                _ => text += &table_source(*table, entries),
            }
            if *table == Table::Maps {
                text += &display_names(&constants, "MapId", "MAP_IDS", "MAP_NAMES")?;
                text += &seasonal_maps(&constants, &seasonal, source(FESTIVALS)?)?;
            }
            if *table == Table::Quests {
                text += &display_names(&constants, "QuestId", "QUEST_IDS", "QUEST_NAMES")?;
            }
            if *table == Table::Attributes {
                let list = "ATTRIBUTES_DOUBLE_ARRAY";
                text += &display_names(&constants, "AttributeId", list, list)?;
            }
            let path = format!("src/generated/{}.rs", name.to_ascii_lowercase());
            output.files.insert(path, text);
        }
        let skills = skill_info(source(SKILL_LIST)?)?;
        output
            .files
            .insert("src/generated/skill_info.rs".to_owned(), skills);
        Ok(())
    };
    if let Err(problem) = made() {
        problems.push(problem);
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    output
        .files
        .insert("left-out.txt".to_owned(), left_out_text(&output.left_out));
    Ok(output)
}

#[derive(Default)]
struct Constants {
    all: Vec<Constant>,
    /// Name to place in `all`.
    names: HashMap<String, usize>,
    /// Name to statement.
    lists: HashMap<String, String>,
}

impl Constants {
    /// Follows references to the number or text behind them.
    fn resolve(&self, name: &str) -> Result<&Value, String> {
        let mut name = name;
        // More steps than constants would be a circle
        for _ in 0..=self.all.len() {
            let index = self.names.get(name).or_else(|| {
                let (_, meant) = CORRECTIONS.iter().find(|(wrong, _)| *wrong == name)?;
                self.names.get(*meant)
            });
            match index.map(|index| &self.all[*index].value) {
                Some(Value::Reference(next)) => name = next,
                Some(value @ (Value::Number(_) | Value::Text(_))) => return Ok(value),
                Some(_) => return Err(format!("${name} is not a single value")),
                None => return Err(format!("${name} is not declared")),
            }
        }
        Err(format!("${name} refers to itself"))
    }

    fn number(&self, name: &str) -> Result<i64, String> {
        let number = match self.resolve(name)? {
            Value::Number(number) => Some(*number),
            // Runes have their IDs as texts
            Value::Text(text) => autoit::parse_number(text),
            _ => None,
        };
        number
            .filter(|number| u32::try_from(*number).is_ok())
            .ok_or_else(|| format!("${name} is not an ID"))
    }

    fn entry(&self, table: Table, constant: &Constant) -> Result<Entry, String> {
        let name = bot_name(&constant.name).to_owned();
        if table == Table::Mods {
            let Value::Text(text) = self.resolve(&constant.name)? else {
                return Err(format!("${} is not a text", constant.name));
            };
            return Ok(Entry {
                name,
                value: format!("{text:?}"),
                number: 0,
            });
        }
        let number = self.number(&constant.name)?;
        Ok(Entry {
            name,
            value: number.to_string(),
            number,
        })
    }

    fn list(&self, name: &str) -> Result<&str, String> {
        self.lists
            .get(name)
            .map(String::as_str)
            .ok_or_else(|| format!("the list ${name} is missing"))
    }
}

fn header() -> String {
    "// Made by `cargo run -p gw-tools -- ids`. Do not edit.\n\n".to_owned()
}

/// A table sorted by name and by ID. Names with the same ID stay in the order of the source.
fn table_source(table: Table, entries: &[Entry]) -> String {
    let (name, id, module) = table.rust();
    let mut text = match table {
        Table::Maps => {
            "use gw_core::MapId;\n\nuse crate::Table;\nuse crate::maps::{Festival, Seasonal};\n\n"
                .to_owned()
        }
        _ if module == "crate" => {
            let mut imports = [id, "Table"];
            imports.sort_unstable();
            format!("use crate::{{{}}};\n\n", imports.join(", "))
        }
        _ => format!("use {module}::{id};\n\nuse crate::Table;\n\n"),
    };
    let _ = write!(
        text,
        "#[rustfmt::skip]\npub static {name}: Table<{id}> = Table {{\n    by_name: &[\n"
    );
    let mut order: Vec<&Entry> = entries.iter().collect();
    order.sort_by(|a, b| a.name.cmp(&b.name));
    for entry in &order {
        let _ = writeln!(text, "        ({:?}, {id}({})),", entry.name, entry.value);
    }
    text += "    ],\n    by_id: &[\n";
    let mut order: Vec<&Entry> = entries.iter().collect();
    order.sort_by(|a, b| (a.number, &a.value).cmp(&(b.number, &b.value)));
    for entry in &order {
        let _ = writeln!(text, "        ({id}({}), {:?}),", entry.value, entry.name);
    }
    text += "    ],\n};\n";
    text
}

/// Lists that are read for display names and professions, and so are not left out.
const DISPLAY_LISTS: [&str; 8] = [
    "ATTRIBUTES_DOUBLE_ARRAY",
    "MAP_IDS",
    "MAP_NAMES",
    "QUEST_IDS",
    "QUEST_NAMES",
    "HERO_IDS",
    "HERO_NAMES",
    "HERO_PROFESSION_IDS",
];

/// Two lists with the same number of elements, as `MapFromArrays` in Utils.au3 takes them.
fn pairs(constants: &Constants, ids: &str, names: &str) -> Result<Vec<(String, String)>, String> {
    let id_list = autoit::references(constants.list(ids)?);
    let name_list = autoit::texts(constants.list(names)?);
    if id_list.len() != name_list.len() {
        return Err(format!(
            "${ids} has {} elements, ${names} has {}",
            id_list.len(),
            name_list.len()
        ));
    }
    Ok(id_list.into_iter().zip(name_list).collect())
}

/// Utils.au3: MapFromArrays. For an ID that is there twice, the last name counts.
fn display_names(
    constants: &Constants,
    id: &str,
    ids: &str,
    names: &str,
) -> Result<String, String> {
    let mut found = BTreeMap::new();
    for (constant, name) in pairs(constants, ids, names)? {
        found.insert(constants.number(&constant)?, name);
    }
    let mut text = format!("\n#[rustfmt::skip]\npub static DISPLAY_NAMES: &[({id}, &str)] = &[\n");
    for (number, name) in found {
        let _ = writeln!(text, "    ({id}({number}), {name:?}),");
    }
    text += "];\n";
    Ok(text)
}

fn heroes(constants: &Constants, entries: &[Entry]) -> Result<String, String> {
    let display: HashMap<_, _> = pairs(constants, "HERO_IDS", "HERO_NAMES")?
        .into_iter()
        .collect();
    let ids = autoit::references(constants.list("HERO_IDS")?);
    let professions = autoit::references(constants.list("HERO_PROFESSION_IDS")?);
    if ids.len() != professions.len() {
        return Err("$HERO_IDS and $HERO_PROFESSION_IDS differ in length".to_owned());
    }
    let professions: HashMap<_, _> = ids.into_iter().zip(professions).collect();

    let mut order: Vec<&Entry> = entries.iter().collect();
    order.sort_by_key(|entry| entry.number);
    let mut text = "use gw_core::{HeroId, Profession};\n\nuse crate::Hero;\n\n#[rustfmt::skip]\npub static HEROES: &[Hero] = &[\n".to_owned();
    for entry in order {
        let constant = format!("ID_{}", entry.name);
        let (Some(display), Some(profession)) =
            (display.get(&constant), professions.get(&constant))
        else {
            return Err(format!("${constant} is not in $HERO_IDS"));
        };
        let profession = match bot_name(profession) {
            // Mercenary heroes: differs between accounts
            "UNKNOWN" => "None".to_owned(),
            name => format!(
                "Some(Profession::{}{})",
                &name[..1],
                name[1..].to_ascii_lowercase()
            ),
        };
        let _ = writeln!(
            text,
            "    Hero {{ id: HeroId({}), name: {:?}, display_name: {display:?}, profession: {profession} }},",
            entry.value, entry.name
        );
    }
    text += "];\n";
    Ok(text)
}

/// BotsHub-Builds.au3: SkillDetails. Lines with an ID, a name, the ID of a profession or 0, and 1 for elites.
fn skill_info(list: &str) -> Result<String, String> {
    let mut found = BTreeMap::new();
    for (number, line) in (1..).zip(list.lines()) {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let wrong = || format!("{SKILL_LIST}:{number}: cannot be read: {line}");
        let fields: Vec<_> = line.split('\t').collect();
        let [id, name, profession, elite] = fields[..] else {
            return Err(wrong());
        };
        let id: u32 = id.parse().map_err(|_| wrong())?;
        let profession: u32 = profession.parse().map_err(|_| wrong())?;
        let is_elite = elite == "1";
        if found.insert(id, (name, profession, is_elite)).is_some() {
            return Err(format!("{SKILL_LIST}:{number}: skill {id} is there twice"));
        }
    }
    let mut text = header();
    text += "#[rustfmt::skip]\npub static SKILL_INFO: &[(u32, &str, u32, bool)] = &[\n";
    for (id, (name, profession, is_elite)) in found {
        let _ = writeln!(text, "    ({id}, {name:?}, {profession}, {is_elite}),");
    }
    text += "];\n";
    Ok(text)
}

type Choices = Vec<(Vec<String>, String)>;

/// Towns that are another map during festivals. GWA2_ID_Maps.au3: region Varying Map Location IDs
fn seasonal_maps(
    constants: &Constants,
    seasonal: &[(&str, &Choices, &String)],
    utils: &str,
) -> Result<String, String> {
    let mut order: Vec<_> = seasonal.iter().collect();
    order.sort_by_key(|(name, _, _)| *name);
    let mut functions = BTreeMap::new();
    let mut text = "\n#[rustfmt::skip]\npub static SEASONAL: &[Seasonal] = &[\n".to_owned();
    for (name, choices, otherwise) in order {
        let _ = writeln!(
            text,
            "    Seasonal {{\n        name: {name:?},\n        festivals: &["
        );
        for (conditions, map) in *choices {
            let map = constants.number(map)?;
            for function in conditions {
                let festival = constant_case(function);
                let _ = writeln!(text, "            (&{festival}, MapId({map})),");
                functions.insert(festival, festival_dates(utils, function)?);
            }
        }
        let otherwise = constants.number(otherwise)?;
        let _ = writeln!(
            text,
            "        ],\n        otherwise: MapId({otherwise}),\n    }},"
        );
    }
    text += "];\n";
    for (festival, (from, to)) in functions {
        let _ = write!(
            text,
            "\n#[rustfmt::skip]\nstatic {festival}: Festival = Festival {{ from: {from:?}, to: {to:?} }};\n"
        );
    }
    Ok(text)
}

/// `IsDragonFestival` is `DRAGON_FESTIVAL`.
fn constant_case(function: &str) -> String {
    let mut name = String::new();
    for c in function.strip_prefix("Is").unwrap_or(function).chars() {
        if c.is_ascii_uppercase() && !name.is_empty() {
            name.push('_');
        }
        name.push(c.to_ascii_uppercase());
    }
    name
}

type Date = [u8; 4];

/// First and last minute, as month, day, hour and minute. Reads
/// `Return IsWithinUtcWindow(GetUtcPacked(), PackUtc(12, 19, 20, 0), PackUtc(1, 2, 20, 0))`.
fn festival_dates(utils: &str, function: &str) -> Result<(Date, Date), String> {
    let error = || format!("{FESTIVALS}: the dates of {function} cannot be read");
    let mut lines = utils.lines().map(str::trim);
    lines
        .find(|line| *line == format!("Func {function}()"))
        .ok_or_else(error)?;
    let dates = lines
        .next()
        .and_then(|line| line.strip_prefix("Return IsWithinUtcWindow(GetUtcPacked(), PackUtc("))
        .and_then(|line| line.strip_suffix("))"))
        .ok_or_else(error)?;
    let (from, to) = dates.split_once("), PackUtc(").ok_or_else(error)?;
    let date = |text: &str| -> Option<Date> {
        let parts: Option<Vec<u8>> = text
            .split(',')
            .map(|part| part.trim().parse().ok())
            .collect();
        parts?.try_into().ok()
    };
    date(from).zip(date(to)).ok_or_else(error)
}

fn left_out_text(left_out: &[LeftOut]) -> String {
    let mut text = "\
Made by `cargo run -p gw-tools -- ids`. Do not edit.

Constants and other statements of the ID files that are in no table, with the reason.

"
    .to_owned();
    for LeftOut {
        file,
        line,
        text: statement,
        reason,
    } in left_out
    {
        // Long lists are shortened, they are found by their line
        let mut short: String = statement.split_whitespace().collect::<Vec<_>>().join(" ");
        if short.chars().count() > 90 {
            short = short.chars().take(87).chain("...".chars()).collect();
        }
        let _ = writeln!(text, "{file}:{line}: {short}\n\t{reason}");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All sources empty, except for one.
    fn convert_one(file: &'static str, text: &str) -> Result<Output, String> {
        let mut sources: HashMap<_, _> = ID_FILES.map(|name| (name, String::new())).into();
        sources.insert(FESTIVALS, String::new());
        sources.insert(SKILL_LIST, String::new());
        sources.insert(file, text.to_owned());
        convert(&sources)
    }

    #[test]
    fn keeps_every_name_of_an_id_and_leaves_out_placeholders() {
        let output = convert_one(
            ITEMS,
            "#Region Items
Global Const $ID_PUMPKIN_COOKIE = 28433
Global Const $ID_LUNAR_TOKENS = 28433
Global Const $ID_ANNIVERSARY_AXE_ENGRAVE = 999999
#EndRegion",
        )
        .unwrap();
        let items = &output.files["src/generated/items.rs"];
        assert!(items.contains("(\"LUNAR_TOKENS\", ModelId(28433))"));
        assert!(items.contains("(\"PUMPKIN_COOKIE\", ModelId(28433))"));
        assert!(!items.contains("ENGRAVE"));
        assert_eq!(output.left_out.len(), 1);
        assert!(output.files["left-out.txt"].contains("$ID_ANNIVERSARY_AXE_ENGRAVE = 999999"));
    }

    #[test]
    fn follows_a_reference_to_another_constant() {
        let output = convert_one(
            MODS,
            "Global Const $STRUCT_MOD_SWIFT = $STRUCT_MOD_HCT_10\nGlobal Const $STRUCT_MOD_HCT_10 = '000A0822'",
        )
        .unwrap();
        let mods = &output.files["src/generated/mods.rs"];
        assert!(mods.contains("(\"STRUCT_MOD_SWIFT\", ModStruct(\"000A0822\"))"));
    }

    #[test]
    fn refuses_what_it_does_not_understand() {
        let problem = |file, text| convert_one(file, text).unwrap_err();
        let error = problem(SKILLS, "#Region New skills\nGlobal Const $ID_NEW = 1");
        assert!(
            error.contains("GWA2_ID_Skills.au3:2: no rule for $ID_NEW"),
            "{error}"
        );

        let error = problem(
            SKILLS,
            "#Region Skill IDs\nGlobal Const $ID_BAMPH = 4\nGlobal Const $ID_Bamph = 5",
        );
        assert!(error.contains("$ID_BAMPH is declared twice"), "{error}");

        let error = problem(SKILLS, "#Region Skill IDs\nGlobal Const $ID_A = $ID_B");
        assert!(error.contains("$ID_B is not declared"), "{error}");
    }

    #[test]
    fn refuses_lists_that_do_not_fit_together() {
        let error = convert_one(
            QUESTS,
            "#Region Quest IDs
Global Const $ID_QUEST_A = 1
#EndRegion
Global Const $QUEST_IDS[] = [$ID_QUEST_A]
Global Const $QUEST_NAMES[] = ['A', 'B']",
        )
        .unwrap_err();
        assert!(
            error.contains("$QUEST_IDS has 1 elements, $QUEST_NAMES has 2"),
            "{error}"
        );
    }
}
