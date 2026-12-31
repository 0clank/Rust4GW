//! What the server of the game tells about fights, message by message.

use std::time::Duration;

use crate::{AgentId, Position};

/// Messages that have come since the last question.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FightNews {
    /// How many have come in all. Belongs into the next question.
    pub count: u32,
    /// How many of them were lost, because nobody has asked for too long.
    pub missed: u32,
    /// The oldest first.
    pub all: Vec<FightMessage>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FightMessage {
    /// How long ago it has come.
    pub ago: Duration,
    /// What it is about, see [`FightMessage::name`]. 0 for those that are always about the same.
    pub id: u32,
    pub what: Told,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Told {
    /// Health was taken or given.
    Hit {
        target: AgentId,
        by: AgentId,
        /// Of the most health of the target. Below 0 is damage.
        part: f32,
    },
    /// Somebody did something. What the value means depends on the message, often a skill.
    Did { agent: AgentId, value: u32 },
    /// Somebody did something to somebody.
    DidTo {
        agent: AgentId,
        target: AgentId,
        value: u32,
    },
    /// Such as seconds on the ground.
    Number { agent: AgentId, value: f32 },
    /// An arrow, a spear, or what a skill or a wand throws has left somebody. It is only a hit if a hit comes later.
    Projectile {
        agent: AgentId,
        /// Where it flies to.
        to: Position,
        /// As the game has it. The second one holds the seconds of the flight as an `f32`: seen in a
        /// recorded run, where the hits came after just that time. The third one goes with the skill or weapon.
        kind: [u32; 4],
        /// Thrown by an attack with the weapon, and not by a skill.
        is_attack: bool,
    },
    /// Something is shown at a place, such as where a skill for an area lands.
    EffectAt {
        agent: AgentId,
        at: Position,
        plane: u32,
        /// Not the number of a skill.
        effect: u32,
        /// As the game has it. Not known what it means.
        more: [u32; 2],
    },
}

impl FightMessage {
    pub const ATTACK_STOPPED: u32 = 3;
    pub const ATTACK_STARTED: u32 = 4;
    pub const DAMAGE: u32 = 16;
    pub const CRITICAL: u32 = 17;
    /// An attack that was blocked or missed, or had something in its way. The value tells which of them, see [`Self::IN_THE_WAY`].
    // Not in any source. In a recorded run each of 320 attacks of foes was stopped, did damage or had this message
    pub const ATTACK_FAILED: u32 = 38;
    /// The value of [`Self::ATTACK_FAILED`] if a hill or a wall was in the way.
    // Not in any source. In three recorded runs 90% of these attacks had higher land between the two, and nearly none of the others
    pub const IN_THE_WAY: u32 = 4;
    pub const ARMOR_IGNORING: u32 = 55;
    /// Somebody has used a skill without casting time. The value is the number of the skill.
    pub const INSTANT_SKILL: u32 = 48;
    /// The value is the number of the skill, here and in the next one.
    pub const ATTACK_SKILL_STARTED: u32 = 50;
    /// Also a skill that is not an attack and takes time to cast.
    pub const SKILL_STARTED: u32 = 60;

    /// Whether health was changed. Energy comes as a hit too.
    pub fn is_health(&self) -> bool {
        [Self::DAMAGE, Self::CRITICAL, Self::ARMOR_IGNORING].contains(&self.id)
    }

    /// `None` if it is not known what the message means.
    // The numbers are from Py4GW_Reforged_Native, include/GW/common/stoc.h: GenericValueID
    pub fn name(&self) -> Option<&'static str> {
        Some(match self.id {
            1 => "attack_finished",
            Self::ATTACK_STOPPED => "attack_stopped",
            Self::ATTACK_STARTED => "attack_started",
            6 => "effect_added",
            7 => "effect_removed",
            8 => "disabled",
            10 => "skill_of_hit",
            Self::DAMAGE => "damage",
            Self::CRITICAL => "critical",
            20 => "effect_on_target",
            21 => "effect_on_agent",
            32 => "health_is_full",
            34 => "health",
            35 => "interrupted",
            // The next five were found by their values in a recorded run, where the most health and energy were known
            36 => "level",
            Self::ATTACK_FAILED => "attack_failed",
            41 => "max_energy",
            42 => "max_health",
            43 => "energy_regeneration",
            44 => "health_regeneration",
            46 => "attack_skill_finished",
            Self::INSTANT_SKILL => "instant_skill",
            49 => "attack_skill_stopped",
            Self::ATTACK_SKILL_STARTED => "attack_skill_started",
            52 => "energy_gained",
            // Also heals and life that is stolen
            Self::ARMOR_IGNORING => "armor_ignoring",
            58 => "skill_finished",
            59 => "skill_stopped",
            Self::SKILL_STARTED => "skill_started",
            61 => "cast_time",
            62 => "energy_spent",
            63 => "knocked_down",
            _ => return None,
        })
    }
}
