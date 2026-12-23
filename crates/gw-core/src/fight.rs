//! What the server of the game tells about fights, message by message.

use std::time::Duration;

use crate::AgentId;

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
    /// What it is about. Numbers mean the same in all messages, see [`FightMessage::name`].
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
}

impl FightMessage {
    pub const DAMAGE: u32 = 16;
    pub const CRITICAL: u32 = 17;
    pub const ARMOR_IGNORING: u32 = 55;

    /// `None` if it is not known what the message means.
    // The numbers are from Py4GW_Reforged_Native, include/GW/common/stoc.h: GenericValueID
    pub fn name(&self) -> Option<&'static str> {
        Some(match self.id {
            1 => "attack_finished",
            3 => "attack_stopped",
            4 => "attack_started",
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
            44 => "health_regeneration",
            46 => "attack_skill_finished",
            48 => "instant_skill",
            49 => "attack_skill_stopped",
            50 => "attack_skill_started",
            52 => "energy_gained",
            // Also heals and life that is stolen
            Self::ARMOR_IGNORING => "armor_ignoring",
            58 => "skill_finished",
            59 => "skill_stopped",
            60 => "skill_started",
            61 => "cast_time",
            62 => "energy_spent",
            63 => "knocked_down",
            _ => return None,
        })
    }
}
