//! Skills that heroes and foes keep up outside of fights too, and do not begin only when they fight.

use gw_record::world::Skill;

/// From "Hero usage" on the pages of the skills, such as https://wiki.guildwars.com/wiki/Aura_of_Restoration. Elemental Attunement
/// has nothing there and goes by the other attunements. Foes do it like heroes: recorded ones had Water Attunement again every 68
/// seconds with nobody near.
///
/// Boon of Creation was in effect for about 80% of the recorded time without a fight, and Soul Twisting for 98%. In recordings of
/// four maps heroes used Masochism 124 times and Protective Was Kaolai 76 times while no foe was near.
const KEPT_UP: [&str; 21] = [
    "Air Attunement",
    "Anthem of Flame",
    "Anthem of Weariness",
    "Aura of Restoration",
    "Blessed Aura",
    "Blind Was Mingson",
    "Boon of Creation",
    "Divine Boon",
    "Earth Attunement",
    "Elemental Attunement",
    "Energy Boon",
    "Fire Attunement",
    "Heart of Holy Flame",
    "Masochism",
    "Protective Was Kaolai",
    "Soul Twisting",
    "\"They're on Fire!\"",
    "Tranquility",
    "Unyielding Aura",
    "Vow of Silence",
    "Water Attunement",
];
/// Preparations are kept up, but this one was begun outside of a fight only once in 59 recorded times.
const ONLY_IN_FIGHTS: [&str; 2] = ["Seeking Arrows", "Favorable Winds"];
/// Heroes keep up the spirits of these: https://wiki.guildwars.com/wiki/Hero_behavior
const OF_SPIRITS: [&str; 2] = ["Beast Mastery", "Wilderness Survival"];

/// Foes use it whenever it is ready, and heroes when the last one is gone: https://wiki.guildwars.com/wiki/Life
pub const RENEWED: &str = "Life";
/// Used again when it lasts less than so many more seconds, so that it makes itself stronger. That is from
/// https://wiki.guildwars.com/wiki/Masochism.
pub const RENEWED_EARLY: (&str, u64) = ("Masochism", 4);

/// Foes keep these up too, and heroes do not. The wiki says nothing about it. With nobody near, recorded ones had Song of the Mists, which
/// lasts 10 s, again every 10 to 11 s, and Mantra of Persistence every 61 s.
const OF_FOES: [&str; 3] = ["Hex Breaker", "Mantra of Persistence", "Song of the Mists"];

pub fn is_kept_up_by_foes(name: &str) -> bool {
    OF_FOES.contains(&name)
}

pub fn is_kept_up(skill: &Skill) -> bool {
    let is_kind = |kind: &str| skill.skill_type.to_lowercase().contains(kind);
    let attribute = skill.attribute.as_deref().unwrap_or_default();
    KEPT_UP.contains(&skill.name.as_str())
        || !ONLY_IN_FIGHTS.contains(&skill.name.as_str())
            && (is_kind("preparation")
                || is_kind("nature ritual") && OF_SPIRITS.contains(&attribute))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As the pages of these skills say, and recorded foes did.
    #[test]
    fn preparations_and_attunements_are_kept_up_and_other_enchantments_are_not() {
        let skill = |name: &str, kind: &str, attribute: &str| Skill {
            name: name.into(),
            skill_type: kind.into(),
            attribute: Some(attribute.into()),
            ..Skill::default()
        };
        for (name, kind, attribute) in [
            ("Kindle Arrows", "Preparation", "Wilderness Survival"),
            ("Water Attunement", "enchantment spell", "Water Magic"),
            ("Quickening Zephyr", "nature ritual", "Beast Mastery"),
            ("Masochism", "enchantment spell", "Soul Reaping"),
        ] {
            assert!(is_kept_up(&skill(name, kind, attribute)), "{name}");
        }
        for (name, kind, attribute) in [
            ("Seeking Arrows", "preparation", "Marksmanship"),
            ("Aegis", "enchantment spell", "Protection Prayers"),
            ("Union", "binding ritual", "Communing"),
            ("Favorable Winds", "nature ritual", "Marksmanship"),
        ] {
            assert!(!is_kept_up(&skill(name, kind, attribute)), "{name}");
        }
    }
}
