//! The skills of the game in a file, for looking at builds while the game is closed.

use std::io::Write;

use gw_core::{Error, Result, SkillDetails, SkillId};
use gw_data::{AttributeId, SKILLS, skills};
use serde::Serialize;

/// In the folder of the program. Git ignores it.
pub const FILE: &str = "data/skills.json";

#[derive(Serialize)]
struct File {
    format: &'static str,
    version: u32,
    skills: Vec<Line>,
}

/// Fields that end in `_id` or `_bits` are as the game has them. Pairs are the values at the ranks 0 and 15 of the attribute.
#[derive(Serialize)]
struct Line {
    id: u32,
    name: Option<&'static str>,
    elite: bool,
    profession: Option<&'static str>,
    attribute: Option<&'static str>,
    campaign_id: u32,
    type_id: u32,
    energy: u32,
    /// In points, 25 for each strike.
    adrenaline: u32,
    sacrifice: u8,
    overcast: u8,
    /// Seconds.
    activation: f32,
    aftercast: f32,
    recharge: u64,
    weapon_bits: u32,
    target_id: u8,
    combo_id: u8,
    combo_needs_bits: u32,
    condition_bits: u32,
    inflicts_bits: u32,
    effect_bits: u32,
    special_bits: u32,
    title_id: u16,
    pvp_id: u32,
    duration: (u32, u32),
    scale: Option<(u32, u32)>,
    bonus: Option<(u32, u32)>,
    area: Option<f32>,
}

/// All skills that have a name here.
pub fn known() -> impl Iterator<Item = SkillId> {
    let ids: std::collections::BTreeSet<_> = SKILLS.iter().map(|(_, id)| id).collect();
    ids.into_iter()
}

pub fn write(table: &[SkillDetails], mut out: impl Write) -> Result<()> {
    let file = File {
        format: "Rust4GW skills",
        version: 1,
        skills: table.iter().map(line).collect(),
    };
    serde_json::to_writer(&mut out, &file)
        .map_err(|error| error.to_string())
        .and_then(|()| out.flush().map_err(|error| error.to_string()))
        .map_err(|error| Error::Failed(format!("the skills cannot be written: {error}")))
}

fn line(details: &SkillDetails) -> Line {
    let skill = &details.skill;
    let info = skills::info(skill.id);
    let scaling = details.scaling;
    // Without a profession the number 0 would look like Fast Casting
    let attribute = AttributeId(u32::from(details.attribute));
    Line {
        id: skill.id.0,
        name: info.map(|info| info.name),
        elite: info.is_some_and(|info| info.is_elite),
        profession: skill.profession.map(|profession| profession.name()),
        attribute: skill
            .profession
            .and_then(|_| skills::attribute_name(attribute)),
        campaign_id: details.campaign,
        type_id: details.kind,
        energy: skill.energy,
        adrenaline: skill.adrenaline,
        sacrifice: details.sacrifice,
        overcast: details.overcast,
        activation: skill.activation.as_secs_f32(),
        aftercast: skill.aftercast.as_secs_f32(),
        recharge: skill.recharge.as_secs(),
        weapon_bits: skill.weapon,
        target_id: details.target,
        combo_id: details.combo,
        combo_needs_bits: details.combo_needs,
        condition_bits: details.condition,
        inflicts_bits: details.inflicts,
        effect_bits: details.effects,
        special_bits: details.special,
        title_id: details.title,
        pvp_id: details.pvp,
        duration: details.duration,
        scale: scaling.map(|scaling| scaling.scale),
        bonus: scaling.map(|scaling| scaling.bonus),
        area: scaling.map(|scaling| scaling.area),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use gw_core::{Profession, Skill, SkillScaling};

    fn details(id: u32, profession: Option<Profession>) -> SkillDetails {
        SkillDetails {
            skill: Skill {
                id: SkillId(id),
                profession,
                activation: Duration::from_millis(1_500),
                aftercast: Duration::from_millis(750),
                recharge: Duration::from_secs(8),
                energy: 5,
                adrenaline: 0,
                weapon: 0,
            },
            campaign: 0,
            kind: 5,
            special: 0,
            combo: 0,
            combo_needs: 0,
            inflicts: 0,
            condition: 0,
            effects: 0,
            attribute: 0,
            title: 0,
            pvp: 0,
            target: 5,
            overcast: 0,
            sacrifice: 0,
            duration: (0, 0),
            scaling: Some(SkillScaling {
                scale: (20, 95),
                bonus: (0, 0),
                area: 0.0,
            }),
        }
    }

    #[test]
    fn only_skills_of_a_profession_have_an_attribute() {
        let mut out = Vec::new();
        // GWA2_ID_Skills.au3: ID_RESURRECTION_SIGNET
        let table = [details(1, Some(Profession::Mesmer)), details(2, None)];
        write(&table, &mut out).unwrap();
        let file: serde_json::Value = serde_json::from_slice(&out).unwrap();
        let skills = &file["skills"];
        assert_eq!(skills[0]["attribute"], "Fast Casting");
        assert_eq!(skills[0]["scale"], serde_json::json!([20, 95]));
        assert_eq!(skills[1]["name"], "Resurrection Signet");
        assert!(skills[1]["attribute"].is_null());
    }
}
