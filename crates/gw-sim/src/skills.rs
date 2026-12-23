//! The real numbers of all skills, read from the game. What a skill does is not among them: the game only has it as text.

use gw_core::{Profession, SkillId};

use crate::generated::skills::SKILLS;

/// Numbers whose meaning is not known for sure are as the game has them. Pairs are the values at the ranks 0 and 15.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkillNumbers {
    pub id: u32,
    pub name: &'static str,
    pub elite: bool,
    pub profession: Option<Profession>,
    pub attribute: &'static str,
    /// Kind of the skill, as the game has it.
    pub kind: u32,
    pub energy: u32,
    /// In points, 25 for each strike.
    pub adrenaline: u32,
    /// Percent of the health.
    pub sacrifice: u32,
    pub overcast: u32,
    /// Milliseconds. 0 for attacks, which take as long as the weapon needs.
    pub activation: u64,
    /// Milliseconds.
    pub aftercast: u64,
    /// Seconds.
    pub recharge: u64,
    pub weapon: u32,
    /// Whom it can be used on, as the game has it. 0 is the one who uses it, or nobody.
    pub target: u32,
    pub combo: u8,
    pub combo_needed: u32,
    pub conditions: u32,
    pub inflicts: u32,
    pub effects: u32,
    pub special: u32,
    /// Seconds.
    pub duration: (u32, u32),
    /// Mostly damage or healing. The text of the skill says what it is.
    pub scale: (u32, u32),
    /// A second value, if the skill has one.
    pub bonus: (u32, u32),
    /// Distance around the target.
    pub area: f32,
}

pub(crate) const NONE: SkillNumbers = SkillNumbers {
    id: 0,
    name: "",
    elite: false,
    profession: None,
    attribute: "",
    kind: 0,
    energy: 0,
    adrenaline: 0,
    sacrifice: 0,
    overcast: 0,
    activation: 0,
    aftercast: 0,
    recharge: 0,
    weapon: 0,
    target: 0,
    combo: 0,
    combo_needed: 0,
    conditions: 0,
    inflicts: 0,
    effects: 0,
    special: 0,
    duration: (0, 0),
    scale: (0, 0),
    bonus: (0, 0),
    area: 0.0,
};

/// `None` for a skill that the game did not have when they were saved.
pub fn numbers(skill: SkillId) -> Option<&'static SkillNumbers> {
    let place = SKILLS.binary_search_by_key(&skill.0, |it| it.id).ok()?;
    SKILLS.get(place)
}

/// The value at a rank. It grows evenly from rank 0 to 15 and goes on like that above, rounded to whole points.
pub fn at_rank((low, high): (u32, u32), rank: u32) -> u32 {
    let (low, high) = (f64::from(low), f64::from(high));
    (low + (high - low) * f64::from(rank) / 15.0)
        .round()
        .max(0.0) as u32
}
