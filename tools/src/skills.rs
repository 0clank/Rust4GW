//! Puts the skills that were saved from the game into a table of `gw-sim`.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde_json::Value;

/// Made by `cargo run -p mcp -- skills`, which needs the game. Git ignores it.
pub const SOURCE: &str = "data/skills.json";
/// In the folder of `gw-sim`.
pub const TARGET: &str = "src/generated/skills.rs";

/// Name of the number in the file, and in the table.
const NUMBERS: [(&str, &str); 14] = [
    ("type_id", "kind"),
    ("energy", "energy"),
    ("adrenaline", "adrenaline"),
    ("sacrifice", "sacrifice"),
    ("overcast", "overcast"),
    ("recharge", "recharge"),
    ("weapon_bits", "weapon"),
    ("target_id", "target"),
    ("combo_id", "combo"),
    ("combo_needs_bits", "combo_needed"),
    ("condition_bits", "conditions"),
    ("inflicts_bits", "inflicts"),
    ("effect_bits", "effects"),
    ("special_bits", "special"),
];

pub fn convert(text: &str) -> Result<String, String> {
    let file: Value = serde_json::from_str(text).map_err(|error| format!("{SOURCE}: {error}"))?;
    if file["format"] != "Rust4GW skills" || file["version"] != 1 {
        return Err(format!("{SOURCE}: it is of another version"));
    }
    let skills = file["skills"].as_array().ok_or("there are no skills")?;
    let mut rows = BTreeMap::new();
    for skill in skills {
        let id = number(skill, "id")?;
        if rows.insert(id, row(id, skill)?).is_some() {
            return Err(format!("skill {id} is there twice"));
        }
    }
    let rows: String = rows.into_values().collect();
    Ok(format!(
        "// Made by `cargo run -p gw-tools -- skills` from the numbers in the game. Do not edit.\n\n\
         use gw_core::Profession::*;\n\nuse crate::skills::{{NONE, SkillNumbers}};\n\n\
         /// Sorted by ID.\n#[rustfmt::skip]\npub static SKILLS: &[SkillNumbers] = &[\n{rows}];\n"
    ))
}

/// Without what is 0 or empty.
fn row(id: u64, skill: &Value) -> Result<String, String> {
    let mut row = format!("    SkillNumbers {{ id: {id}");
    let mut add = |name: &str, value: String| {
        // Writing to a text cannot fail
        let _ = write!(row, ", {name}: {value}");
    };
    if let Some(name) = skill["name"].as_str() {
        add("name", format!("{name:?}"));
    }
    if skill["elite"] == true {
        add("elite", "true".into());
    }
    if let Some(name) = skill["profession"].as_str() {
        let (first, rest) = name.split_at_checked(1).ok_or("a profession has no name")?;
        add(
            "profession",
            format!("Some({}{rest})", first.to_uppercase()),
        );
    }
    if let Some(name) = skill["attribute"].as_str() {
        add("attribute", format!("{name:?}"));
    }
    for (from, to) in NUMBERS {
        match number(skill, from)? {
            0 => {}
            value => add(to, value.to_string()),
        }
    }
    for time in ["activation", "aftercast"] {
        let seconds = skill[time].as_f64().ok_or_else(|| missing(id, time))?;
        match (seconds * 1_000.0).round() as u64 {
            0 => {}
            value => add(time, value.to_string()),
        }
    }
    for pair in ["duration", "scale", "bonus"] {
        let value = &skill[pair];
        if value.is_null() {
            continue;
        }
        let (Some(low), Some(high)) = (value[0].as_u64(), value[1].as_u64()) else {
            return Err(missing(id, pair));
        };
        if (low, high) != (0, 0) {
            add(pair, format!("({low}, {high})"));
        }
    }
    if let Some(area) = skill["area"].as_f64().filter(|area| *area != 0.0) {
        add("area", format!("{:?}", area as f32));
    }
    row += ", ..NONE },\n";
    Ok(row)
}

fn number(skill: &Value, name: &str) -> Result<u64, String> {
    let id = skill["id"].as_u64().unwrap_or_default();
    skill[name].as_u64().ok_or_else(|| missing(id, name))
}

fn missing(id: u64, name: &str) -> String {
    format!("{SOURCE}: skill {id} has no {name}")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SKILL: &str = r#"{"id":ID,"name":"\"Shout!\"","elite":false,"profession":"monk","attribute":null,"type_id":5,"energy":0,"adrenaline":0,"sacrifice":0,"overcast":0,"activation":0.25,"aftercast":0.0,"recharge":8,"weapon_bits":0,"target_id":0,"combo_id":0,"combo_needs_bits":0,"condition_bits":0,"inflicts_bits":0,"effect_bits":0,"special_bits":0,"duration":[0,0],"scale":[15,60],"bonus":null,"area":312.0}"#;

    fn file(ids: &[&str]) -> String {
        let skills: Vec<_> = ids.iter().map(|id| SKILL.replace("ID", id)).collect();
        format!(
            r#"{{"format":"Rust4GW skills","version":1,"skills":[{}]}}"#,
            skills.join(",")
        )
    }

    #[test]
    fn a_row_has_only_what_is_not_empty_and_the_rows_are_sorted() {
        let table = convert(&file(&["20", "3"])).unwrap();
        let rows: Vec<_> = table.lines().filter(|line| line.contains("{ id")).collect();
        assert_eq!(
            rows[0].trim(),
            r#"SkillNumbers { id: 3, name: "\"Shout!\"", profession: Some(Monk), kind: 5, recharge: 8, activation: 250, scale: (15, 60), area: 312.0, ..NONE },"#
        );
        assert!(rows[1].contains("id: 20,"));
    }

    #[test]
    fn a_file_with_a_mistake_gives_no_table() {
        assert!(convert(&file(&["3", "3"])).is_err());
        assert!(convert(&file(&["3"]).replace(r#""energy":0,"#, "")).is_err());
        assert!(convert(&file(&["3"]).replace(r#""version":1"#, r#""version":2"#)).is_err());
    }
}
