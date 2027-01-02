//! Kinds of spirits. The game tells the kind of a spirit, but not who has made it.

use gw_core::{ModelId, SkillId};

/// A skill and the kinds of the spirits that it makes, all of them each time.
// Not in the AutoIt files. Counted in 78 recordings with 14,048 uses by the party: in 99% or more, exactly these appeared beside whoever had
// used the skill
const MADE_BY: [(SkillId, &[ModelId]); 9] = [
    // Union
    (SkillId(911), &[ModelId(4275)]),
    // Recuperation
    (SkillId(981), &[ModelId(4271)]),
    // Shelter
    (SkillId(982), &[ModelId(4274)]),
    // Signet of Spirits
    (
        SkillId(1239),
        &[ModelId(4280), ModelId(4281), ModelId(4282)],
    ),
    // Displacement
    (SkillId(1249), &[ModelId(4268)]),
    // Life
    (SkillId(1251), &[ModelId(4269)]),
    // Bloodsong
    (SkillId(1253), &[ModelId(4278)]),
    // Vampirism
    (SkillId(2110), &[ModelId(5774)]),
    // Rejuvenation
    (SkillId(2204), &[ModelId(5904)]),
];

/// The kinds of spirits that the skill makes, if they are known.
pub fn kinds_of(skill: SkillId) -> Option<&'static [ModelId]> {
    let found = MADE_BY.iter().find(|(id, _)| *id == skill);
    found.map(|(_, kinds)| *kinds)
}

/// Whether a spirit of this kind can come from the skill, as far as it is known.
pub fn can_be_of(kind: ModelId, skill: SkillId) -> bool {
    match kinds_of(skill) {
        Some(kinds) => kinds.contains(&kind),
        None => MADE_BY.iter().all(|(_, kinds)| !kinds.contains(&kind)),
    }
}
