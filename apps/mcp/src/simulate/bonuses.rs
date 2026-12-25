//! What attributes give besides stronger skills. That of the primary ones is from https://wiki.guildwars.com/wiki/Primary_attribute

use gw_core::{Profession, SkillId};
use gw_record::world::Skill;
use gw_sim::fight::{Deed, Does, Fighter, MoreArmor, SkillKind, To, While};
use gw_sim::{SimSkill, skills};

use super::effects::kind_of;

pub const DIVINE_FAVOR: &str = "Divine Favor";
pub const ENERGY_STORAGE: &str = "Energy Storage";
pub const SPAWNING_POWER: &str = "Spawning Power";
const CRITICAL_STRIKES: &str = "Critical Strikes";
const EXPERTISE: &str = "Expertise";
const FAST_CASTING: &str = "Fast Casting";
const LEADERSHIP: &str = "Leadership";
const MYSTICISM: &str = "Mysticism";
const SOUL_REAPING: &str = "Soul Reaping";
const STRENGTH: &str = "Strength";
/// Percent for wands and staves, for which the wiki has no number: 107 of 5,074 hits on Panjiang Peninsula.
const CRITICALS: u32 = 2;

/// Only the own profession can have it.
pub fn primary_of(profession: Profession) -> &'static str {
    match profession {
        Profession::Warrior => STRENGTH,
        Profession::Ranger => EXPERTISE,
        Profession::Monk => DIVINE_FAVOR,
        Profession::Necromancer => SOUL_REAPING,
        Profession::Mesmer => FAST_CASTING,
        Profession::Elementalist => ENERGY_STORAGE,
        Profession::Assassin => CRITICAL_STRIKES,
        Profession::Ritualist => SPAWNING_POWER,
        Profession::Paragon => LEADERSHIP,
        Profession::Dervish => MYSTICISM,
    }
}

/// Those of both professions, but of the second one not the primary attribute.
pub fn can_have(first: Option<Profession>, second: Option<Profession>, attribute: &str) -> bool {
    let has = |of: Profession| {
        let mut all = of.attributes();
        all.any(|it| gw_data::skills::attribute_name(gw_data::AttributeId(it.0)) == Some(attribute))
    };
    first.is_some_and(has) || !is_primary(attribute) && second.is_some_and(has)
}

pub fn is_primary(attribute: &str) -> bool {
    Profession::ALL
        .into_iter()
        .any(|it| primary_of(it) == attribute)
}

/// Of the weapon that foes of this profession are given.
pub fn mastery_of(profession: Profession) -> Option<&'static str> {
    Some(match profession {
        Profession::Warrior => "Swordsmanship",
        Profession::Ranger => "Marksmanship",
        Profession::Assassin => "Dagger Mastery",
        Profession::Paragon => "Spear Mastery",
        Profession::Dervish => "Scythe Mastery",
        _ => return None,
    })
}

/// 5 for each rank up to a limit, and 2 for each above. The limit is half of the level and 2, so 12 at level 20.
/// https://wiki.guildwars.com/wiki/Damage_calculation
pub fn strike_level(level: u32, mastery: u32) -> u32 {
    let limit = level / 2 + 2;
    5 * mastery.min(limit) + 2 * mastery.saturating_sub(limit)
}

/// How many percent of the attacks are critical. With a weapon of a fighter it is about the rank in its mastery against somebody
/// of level 20 or more, and Critical Strikes has a chance of its own: https://wiki.guildwars.com/wiki/Critical_hit
fn criticals(mastery: Option<u32>, critical_strikes: u32) -> u32 {
    let of_weapon = mastery.unwrap_or(CRITICALS).min(100);
    let own = critical_strikes.min(100);
    100 - (100 - of_weapon) * (100 - own) / 100
}

/// `mastery` is the rank with the weapon it fights with, or nothing for wands and staves.
pub fn of_fighter(fighter: Fighter, mastery: Option<u32>, rank: impl Fn(&str) -> u32) -> Fighter {
    let critical = rank(CRITICAL_STRIKES);
    // https://wiki.guildwars.com/wiki/Critical_Strikes
    let critical_energy = match critical {
        0..=2 => 0,
        3..=7 => 1,
        8..=12 => 2,
        13..=17 => 3,
        _ => 4,
    };
    fighter
        .pierces(rank(STRENGTH))
        .criticals(criticals(mastery, critical), critical_energy)
        .energy_of_dead(rank(SOUL_REAPING))
        .more_armor(MoreArmor {
            when: While::Enchanted(1),
            against: Vec::new(),
            from: Vec::new(),
            points: rank(MYSTICISM) as i32,
        })
        .spirits_stronger(4 * rank(SPAWNING_POWER))
}

/// For somebody with these ranks.
pub fn of_skill(id: u32, skill: SimSkill, known: &Skill, rank: impl Fn(&str) -> u32) -> SimSkill {
    let kind = kind_of(&known.skill_type);
    let is = |word| known.skill_type.contains(word);

    let fast = rank(FAST_CASTING) as f32;
    let faster = match kind {
        SkillKind::Signet => 1.0 - 0.03 * fast,
        kind if kind.is_spell() => 0.5f32.powf(fast / 15.0),
        _ => 1.0,
    };
    let sooner = if kind.is_spell() && known.list == "mesmer" {
        1.0 - 0.03 * fast
    } else {
        1.0
    };

    let by_expertise = known.list == "ranger" || is("attack") || is("ritual") || is("touch");
    let cheaper = if by_expertise { rank(EXPERTISE) } else { 0 };
    let cheaper = match kind {
        SkillKind::Enchantment if known.list == "dervish" => cheaper.max(rank(MYSTICISM)),
        _ => cheaper,
    };
    let cost = skills::numbers(SkillId(id)).map_or(0, |it| it.energy);
    let cost = cost as f32 * (1.0 - 0.04 * cheaper as f32).max(0.0);
    let skill = skill.energy(cost.round() as u32).takes(faster, sooner);

    let leads = rank(LEADERSHIP) / 2;
    if leads > 0 && (is("shout") || is("chant")) {
        let gains = Does::GainEnergyPerAlly {
            each: 2,
            most: leads,
        };
        return skill.also(Deed::new(gains, To::Own));
    }
    skill
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::path::Path;

    use super::*;
    use gw_core::range;
    use gw_record::world;

    /// What becomes of a skill for somebody who has 10 in one attribute, and nothing else.
    fn skill(id: u32, attribute: &str) -> String {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let found = world::skills_by_id(&home, &[id]).unwrap();
        let rank = |name: &str| if name == attribute { 10 } else { 0 };
        let read = super::super::effects::read(id, &found[0], rank, range::exact::LONGBOW).unwrap();
        format!("{:?}", of_skill(id, read.skill, &found[0], rank))
    }

    /// 4% for each rank: at 10 a skill of 5 energy costs 3. Called Shot is of rangers, Energy Surge is not.
    #[test]
    fn expertise_makes_only_some_skills_cheaper() {
        assert!(skill(403, EXPERTISE).contains("energy: 3,"));
        assert!(skill(39, EXPERTISE).contains("energy: 5,"));
    }

    /// Orison of Healing is of monks: Fast Casting only makes the casting faster. Energy Surge is also ready 30% sooner.
    #[test]
    fn fast_casting_makes_skills_of_mesmers_ready_sooner() {
        let orison = skill(281, FAST_CASTING);
        assert!(orison.contains("casts_in: Some(0.62"), "{orison}");
        assert!(orison.contains("recharges_in: Some(1.0)"), "{orison}");
        let surge = skill(39, FAST_CASTING);
        assert!(surge.contains("recharges_in: Some(0.7"), "{surge}");
    }

    /// The example of the wiki: 64 with 14 Hammer Mastery.
    #[test]
    fn ranks_above_12_make_attacks_less_stronger() {
        assert_eq!(strike_level(20, 14), 64);
        assert_eq!(strike_level(20, 12), 60);
        // 14 ranks count fully at level 24: 5 x 14 + 2 x 4
        assert_eq!(strike_level(24, 18), 78);
    }

    #[test]
    fn the_rank_with_the_weapon_decides_how_many_attacks_are_critical() {
        assert_eq!(criticals(Some(18), 0), 18);
        // Of the 82 that are not critical already, 20 in 100: 82 * 80 / 100 = 65 stay normal
        assert_eq!(criticals(Some(18), 20), 35);
    }
}
