//! The lines of a recording.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One line. Agents have numbers, which mean somebody else on the next map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Milliseconds since the recording began.
    pub t: u64,
    #[serde(flatten)]
    pub what: What,
}

/// Points are in units of the game, health and energy in percent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum What {
    /// Always the first line.
    Start {
        format: String,
        version: u32,
        /// Milliseconds since 1970: recordings of several clients can be laid next to each other.
        clock: u64,
        /// The name of the bot. `None`: played by hand.
        bot: Option<String>,
        /// Its file.
        file: Option<String>,
    },
    /// All agents before it are gone.
    Map {
        id: u32,
        name: Option<String>,
        explorable: bool,
    },
    /// The player at place 0 and the own heroes, whenever something about them has changed.
    Party {
        hard_mode: bool,
        members: Vec<Playing>,
    },
    /// Somebody came into sight for the first time on this map.
    Seen {
        agent: u32,
        side: Side,
        /// The kind of a foe or NPC.
        model: u32,
        level: u8,
        profession: Option<String>,
        boss: bool,
    },
    /// Where everybody is whose place, health or energy has changed: the party at each look, all others once in a second.
    Places {
        all: Vec<Place>,
    },
    /// Out of sight.
    Gone {
        agents: Vec<u32>,
    },
    Died {
        agent: u32,
    },
    Revived {
        agent: u32,
    },
    /// Somebody has begun to use a skill. Those without a casting time can be missing.
    Casts {
        agent: u32,
        skill: u32,
        name: Option<String>,
    },
    /// A skill of the party recharges, so it was used up to its end, or interrupted.
    Recharges {
        agent: Option<u32>,
        /// Place in the party: 0 for the player.
        member: usize,
        slot: u8,
        skill: u32,
        name: Option<String>,
    },
    /// What the player aims at.
    Target {
        agent: Option<u32>,
    },
    /// An effect on somebody of the party has begun or ended.
    Effect {
        member: usize,
        skill: u32,
        name: Option<String>,
        on: bool,
    },
    /// The bot begins with one of its steps.
    Step {
        number: usize,
        total: usize,
        name: String,
    },
    Message {
        level: String,
        text: String,
    },
    /// An answer was sent to an NPC.
    Dialog {
        id: u32,
    },
    /// The bot has opened a chest.
    Chest,
    /// The user has taken over from the bot, or given back.
    User {
        plays: bool,
    },
    /// Always the last line. It is missing if the program was closed.
    End {
        /// Why the run has failed. `None`: it has not.
        error: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// The player.
    Me,
    /// An own hero.
    Hero,
    /// Other players, their heroes and henchmen.
    Party,
    Foe,
    /// Spirits and pets.
    Spirit,
    Minion,
    Npc,
}

/// Somebody at one moment. Short names, because there are very many of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub a: u32,
    pub x: i32,
    pub y: i32,
    pub hp: u8,
    /// Only for the player and the own heroes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub en: Option<u8>,
    /// Hexed, enchanted, bleeding, dead and so on: bits as the game has them. Left out if there are none.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fx: u32,
    /// Knocked down. Left out if not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kd: bool,
}

fn is_zero(bits: &u32) -> bool {
    *bits == 0
}

/// What a member of the party plays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playing {
    /// 0 for the player, 1 to 7 for the heroes.
    pub member: usize,
    pub agent: Option<u32>,
    /// `None` for the player.
    pub hero: Option<String>,
    pub professions: Vec<String>,
    /// Ranks without runes.
    pub attributes: BTreeMap<String, u32>,
    /// IDs, 0 for an empty slot.
    pub skills: Vec<u32>,
    pub skill_names: Vec<Option<String>>,
}
