//! Skills and skill bars.

use std::time::Duration;

use crate::{Profession, SkillId, SkillSlot};

/// What the game knows about a skill.
#[derive(Clone, Debug, PartialEq)]
pub struct Skill {
    pub id: SkillId,
    pub profession: Option<Profession>,
    /// Time to use it. 0 for attacks, which take as long as the weapon needs.
    pub activation: Duration,
    /// Time after it in which nothing else can be done.
    pub aftercast: Duration,
    pub recharge: Duration,
    /// Points of energy.
    pub energy: u32,
    pub adrenaline: u32,
    /// Weapon it needs, as the game has it. 0 for none.
    // GWA2_ID_Skills.au3: ID_SKILL_AXE and the ones after it
    pub weapon: u32,
}

/// One place on a skill bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SkillbarSlot {
    /// `None` if the place is empty.
    pub skill: Option<SkillId>,
    pub recharged: bool,
    pub adrenaline: u32,
    /// Switched off by the player. Only for heroes.
    pub disabled: bool,
}

/// The skill bar of the player or a hero.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Skillbar {
    pub slots: [SkillbarSlot; 8],
}

impl Skillbar {
    pub fn slot(&self, slot: SkillSlot) -> &SkillbarSlot {
        &self.slots[slot.index()]
    }
}
