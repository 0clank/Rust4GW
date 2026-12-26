//! How long somebody still looks as if it were casting after the end of a skill.
//!
//! The game shows it until the movement of the hands is over, and the bot only sends its next command then. The wiki has nothing about
//! it.

use std::time::Duration;

use gw_sim::fight::SkillKind;

/// By skill, in milliseconds. The means of 26,800 ends of skills of the player and heroes in 24 recordings, without those after which
/// something else began before that. Skills that look like it for all of their aftercast are not in here.
const POSES: [(u32, u64); 27] = [
    (1246, 570), // Ancestors' Rage
    (1253, 220), // Bloodsong
    (1230, 640), // Boon of Creation
    (57, 140),   // Cry of Frustration
    (1249, 270), // Displacement
    (26, 580),   // Empathy
    (39, 520),   // Energy Surge
    (61, 560),   // Leech Signet
    (1251, 240), // Life
    (979, 510),  // Mistrust
    (52, 360),   // Panic
    (25, 340),   // Power Drain
    (23, 140),   // Power Spike
    (981, 620),  // Recuperation
    (2204, 240), // Rejuvenation
    (69, 360),   // Shatter Enchantment
    (67, 370),   // Shatter Hex
    (982, 310),  // Shelter
    (1365, 570), // Signet of Lost Souls
    (1240, 220), // Soul Twisting
    (962, 560),  // Spirit Transfer
    (1228, 510), // Spirit Siphon
    (1336, 360), // Spiritual Pain
    (2100, 520), // Summon Spirits
    (911, 250),  // Union
    (934, 420),  // Unnatural Signet
    (2110, 220), // Vampirism
];

/// Of rituals that are not in the list. Of seven recorded ones six took 0.22 to 0.31 s.
const OF_RITUALS: Duration = Duration::from_millis(240);
/// The simulation ends it with the aftercast.
const ALL_OF_AFTERCAST: Duration = Duration::MAX;

/// How long the game still shows the movement of casting after the end of a skill.
pub fn of(skill: u32, kind: SkillKind) -> Duration {
    let found = POSES.iter().find(|(id, _)| *id == skill);
    match found {
        Some((_, pose)) => Duration::from_millis(*pose),
        None if kind == SkillKind::Ritual => OF_RITUALS,
        None => ALL_OF_AFTERCAST,
    }
}
