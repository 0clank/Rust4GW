//! How skills and attributes are shown.

use gw_core::{Profession, SkillId};

use crate::AttributeId;
use crate::generated::attributes::DISPLAY_NAMES;
use crate::generated::skill_info::SKILL_INFO;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkillInfo {
    /// Such as `Shadow Form`.
    pub name: &'static str,
    /// `None` for common skills and those of monsters.
    pub profession: Option<Profession>,
    pub is_elite: bool,
}

// BotsHub-Builds.au3: SkillDetails
pub fn info(id: SkillId) -> Option<SkillInfo> {
    let place = SKILL_INFO
        .binary_search_by_key(&id.0, |(id, ..)| *id)
        .ok()?;
    let (_, name, profession, is_elite) = SKILL_INFO[place];
    Some(SkillInfo {
        name,
        profession: Profession::from_id(profession),
        is_elite,
    })
}

/// Such as `Shadow Arts`.
pub fn attribute_name(id: AttributeId) -> Option<&'static str> {
    let place = DISPLAY_NAMES
        .binary_search_by_key(&id, |(id, _)| *id)
        .ok()?;
    Some(DISPLAY_NAMES[place].1)
}

#[cfg(test)]
mod tests {
    use super::*;

    // BotsHub-Skills.tsv, and GWA2_ID.au3: ATTRIBUTES_DOUBLE_ARRAY
    #[test]
    fn finds_what_is_shown_of_a_skill_and_an_attribute() {
        let form = info(crate::SKILLS.id("SHADOW_FORM").unwrap()).unwrap();
        assert_eq!(
            form,
            SkillInfo {
                name: "Shadow Form",
                profession: Some(Profession::Assassin),
                is_elite: true,
            }
        );
        let common = info(SkillId(2)).unwrap();
        assert_eq!(
            (common.name, common.profession),
            ("Resurrection Signet", None)
        );
        assert_eq!(info(SkillId(999_999)), None);
        let beasts = crate::ATTRIBUTES.id("BEASTMASTERY").unwrap();
        assert_eq!(attribute_name(beasts), Some("Beast Mastery"));
    }
}
