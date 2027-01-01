//! What attributes give besides stronger skills. That of the primary ones is from https://wiki.guildwars.com/wiki/Primary_attribute

use gw_core::{Profession, SkillId, math};
use gw_record::world::Skill;
use gw_sim::fight::{Deed, Does, Fighter, MoreArmor, SkillKind, To, While};
use gw_sim::{SimSkill, skills};

use super::effects::kind_of;

pub const DIVINE_FAVOR: &str = "Divine Favor";
pub const ENERGY_STORAGE: &str = "Energy Storage";
pub const SPAWNING_POWER: &str = "Spawning Power";
const CRITICAL_STRIKES: &str = "Critical Strikes";
pub const EXPERTISE: &str = "Expertise";
const FAST_CASTING: &str = "Fast Casting";
const LEADERSHIP: &str = "Leadership";
const MYSTICISM: &str = "Mysticism";
const SOUL_REAPING: &str = "Soul Reaping";
const STRENGTH: &str = "Strength";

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

pub fn of_fighter(fighter: Fighter, rank: impl Fn(&str) -> u32) -> Fighter {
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
        .criticals(critical, critical_energy)
        .energy_of_dead(rank(SOUL_REAPING))
        .more_armor(MoreArmor {
            when: While::Enchanted(1),
            against: Vec::new(),
            from: Vec::new(),
            piece: None,
            points: rank(MYSTICISM) as i32,
            is_bonus: false,
        })
        .spirits_stronger(4 * rank(SPAWNING_POWER))
}

/// For somebody with these ranks.
pub fn of_skill(id: u32, skill: SimSkill, known: &Skill, rank: impl Fn(&str) -> u32) -> SimSkill {
    let kind = kind_of(&known.skill_type);
    let is = |word| known.skill_type.contains(word);

    let fast = rank(FAST_CASTING) as f32;
    let faster = match kind {
        // The description says 3% for each rank with signets, but they follow the same formula: 0.4 s of 1 s with 15 and what makes it
        // 20% faster in recordings
        // https://wiki.guildwars.com/wiki/Fast_Casting
        kind if kind.is_spell() || kind == SkillKind::Signet => math::powf(0.5, fast / 15.0),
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
    let skill = skill.listed_energy(cost).takes(faster, sooner);
    let cost = cost as f32 * (1.0 - 0.04 * cheaper as f32).max(0.0);
    let skill = skill.energy(cost.round() as u32);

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
        // Signet of Clumsiness is faster by as much as a spell
        let signet = skill(1657, FAST_CASTING);
        assert!(signet.contains("casts_in: Some(0.62"), "{signet}");
        let surge = skill(39, FAST_CASTING);
        assert!(surge.contains("recharges_in: Some(0.7"), "{surge}");
    }
}
