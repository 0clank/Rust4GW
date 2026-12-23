//! Everything in the skill table of the game, for looking at builds. Bots only need [`Skill`].

use crate::Skill;

/// Everything about a skill in the table of the game, for looking at builds. Numbers without an explanation are as the game has
/// them.
#[derive(Clone, Debug, PartialEq)]
pub struct SkillDetails {
    pub skill: Skill,
    pub campaign: u32,
    /// Spell, stance, attack and so on.
    pub kind: u32,
    pub special: u32,
    /// Place in a chain of attacks, and what has to come before it.
    pub combo: u8,
    pub combo_needs: u32,
    pub inflicts: u32,
    pub condition: u32,
    pub effects: u32,
    pub attribute: u8,
    pub title: u16,
    /// The other one of a skill that differs between PvE and PvP.
    pub pvp: u32,
    pub target: u8,
    pub overcast: u8,
    /// Health it costs.
    pub sacrifice: u8,
    /// At the ranks 0 and 15 of its attribute.
    pub duration: (u32, u32),
    /// `None` if this part of the table does not look as expected.
    pub scaling: Option<SkillScaling>,
}

/// What a skill does more of with a higher attribute, at the ranks 0 and 15.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkillScaling {
    pub scale: (u32, u32),
    pub bonus: (u32, u32),
    /// How far around it reaches.
    pub area: f32,
}
