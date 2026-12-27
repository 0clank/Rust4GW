//! The minions of necromancers, with the numbers of the wiki.

use std::time::Duration;

use gw_core::range;
use gw_sim::fight::{
    Condition, DamageKind, Deed, Does, Each, Fighter, Minion, Per, Stay, To, When,
};

use super::effects::UNTIL_REMOVED;
use super::weapons::OWN_WEAPON;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    BoneFiend,
    BoneMinion,
    BoneHorror,
    ShamblingHorror,
    JaggedHorror,
    VampiricHorror,
    FleshGolem,
    CandyGolem,
    CelestialHorror,
}

/// Lowest and highest damage for each level from 1, against 60 armor. The highest is that of a critical hit. The wiki leaves out
/// level 9 of some, which is halfway between its neighbors here.
type Damage = [(u32, u32)];

// https://wiki.guildwars.com/wiki/Bone_Fiend
const OF_FIENDS: [(u32, u32); 23] = [
    (1, 1),
    (1, 3),
    (2, 4),
    (3, 5),
    (3, 9),
    (4, 11),
    (5, 13),
    (6, 16),
    (7, 19),
    (8, 22),
    (9, 24),
    (10, 28),
    (11, 30),
    (12, 35),
    (13, 36),
    (14, 41),
    (15, 44),
    (17, 49),
    (18, 52),
    (20, 56),
    (21, 59),
    (22, 65),
    (23, 69),
];
// https://wiki.guildwars.com/wiki/Bone_Minion, which has them by rank
const OF_BONE_MINIONS: [(u32, u32); 17] = [
    (1, 1),
    (1, 2),
    (1, 3),
    (2, 4),
    (2, 6),
    (3, 8),
    (3, 9),
    (4, 11),
    (5, 12),
    (6, 15),
    (6, 16),
    (7, 19),
    (7, 21),
    (8, 23),
    (9, 25),
    (10, 27),
    (11, 29),
];
// https://wiki.guildwars.com/wiki/Bone_horror
const OF_BONE_HORRORS: [(u32, u32); 23] = [
    (1, 1),
    (1, 2),
    (2, 5),
    (3, 7),
    (3, 9),
    (4, 11),
    (5, 12),
    (6, 15),
    (7, 18),
    (8, 22),
    (9, 23),
    (10, 27),
    (11, 31),
    (12, 34),
    (13, 35),
    (13, 41),
    (15, 43),
    (17, 49),
    (18, 52),
    (20, 56),
    (21, 59),
    (22, 65),
    (23, 69),
];
// https://wiki.guildwars.com/wiki/Shambling_Horror
const OF_SHAMBLING_HORRORS: [(u32, u32); 23] = [
    (1, 1),
    (1, 2),
    (1, 4),
    (2, 4),
    (3, 5),
    (3, 6),
    (4, 11),
    (5, 12),
    (5, 14),
    (6, 17),
    (7, 20),
    (8, 21),
    (10, 26),
    (11, 29),
    (12, 33),
    (13, 36),
    (15, 39),
    (16, 46),
    (18, 51),
    (19, 56),
    (21, 61),
    (22, 64),
    (24, 69),
];
// https://wiki.guildwars.com/wiki/Jagged_horror
const OF_JAGGED_HORRORS: [(u32, u32); 21] = [
    (1, 1),
    (1, 2),
    (2, 3),
    (2, 5),
    (3, 5),
    (4, 6),
    (4, 8),
    (4, 9),
    (6, 11),
    (6, 17),
    (7, 18),
    (8, 22),
    (9, 25),
    (10, 27),
    (11, 32),
    (13, 35),
    (14, 41),
    (16, 43),
    (17, 49),
    (21, 52),
    (22, 58),
];
// https://wiki.guildwars.com/wiki/Vampiric_horror
const OF_VAMPIRIC_HORRORS: [(u32, u32); 23] = [
    (1, 1),
    (1, 3),
    (2, 5),
    (3, 7),
    (3, 9),
    (4, 8),
    (5, 10),
    (7, 14),
    (7, 18),
    (8, 23),
    (9, 24),
    (11, 26),
    (11, 30),
    (12, 31),
    (13, 35),
    (15, 42),
    (15, 44),
    (17, 47),
    (19, 50),
    (21, 56),
    (21, 59),
    (22, 65),
    (23, 69),
];
// https://wiki.guildwars.com/wiki/Flesh_Golem. Its lowest level is 3, and with it come levels 5, 8, 11, 14, 17, 20, 23, 27, 30 and 33
// that no rank of Death Magic has. Those are halfway between their neighbors here
const OF_FLESH_GOLEMS: [(u32, u32); 34] = [
    (2, 4),
    (3, 7),
    (5, 10),
    (8, 16),
    (9, 18),
    (10, 19),
    (12, 27),
    (14, 31),
    (16, 34),
    (19, 42),
    (21, 44),
    (23, 46),
    (26, 50),
    (29, 60),
    (32, 69),
    (34, 74),
    (37, 82),
    (39, 89),
    (41, 96),
    (46, 101),
    (50, 105),
    (53, 110),
    (54, 117),
    (54, 124),
    (56, 126),
    (58, 131),
    (63, 138),
    (67, 144),
    (72, 153),
    (74, 156),
    (76, 158),
    (85, 171),
    (90, 178),
    (94, 184),
];
/// These have a single level each: https://wiki.guildwars.com/wiki/Candy_Golem and https://wiki.guildwars.com/wiki/Celestial_Horror
const OF_CANDY_GOLEM: (u32, u32) = (41, 105);
const OF_CELESTIAL_HORROR: (u32, u32) = (26, 69);
/// Health and energy that a hit of a celestial horror takes from its target, and that everybody of the party gains.
const STEALS: (u32, u32) = (25, 3);
/// Of 4,350 recorded hits of bone fiends, 572 were critical. That is as with 12 ranks against foes of their level or a little more.
/// The wiki has no number.
const RANK: u32 = 12;
/// Armor against the elements.
const LEAST_OF_FIENDS: i32 = 90;
/// How long the wounds of a jagged horror bleed: https://wiki.guildwars.com/wiki/Jagged_Horror
const BLEEDS_FOR: Duration = Duration::from_secs(25);
/// Of 2,435 recorded ones.
const SHOTS_OF_FIENDS: f32 = 1_200.0;
/// https://wiki.guildwars.com/wiki/Minion: it hits every 3.10 s, and a bone fiend every 1.86 s. That is in the middle. Every attack
/// begins up to 0.4 s late, and the shortest time between those of bone fiends in recordings was 1.74 s.
const HITS_EVERY: Duration = Duration::from_millis(2_970);
const FIEND_HITS_EVERY: Duration = Duration::from_millis(1_740);

/// By the words of the database.
pub fn by_name(name: &str) -> Option<Kind> {
    Some(match name {
        "bone fiend" => Kind::BoneFiend,
        "bone minion" => Kind::BoneMinion,
        "bone horror" | "masterless bone horror" => Kind::BoneHorror,
        "shambling horror" => Kind::ShamblingHorror,
        "jagged horror, attacks cause Bleeding" => Kind::JaggedHorror,
        "vampiric horror" => Kind::VampiricHorror,
        "flesh golem" => Kind::FleshGolem,
        "Candy Golem" => Kind::CandyGolem,
        "celestial horror" => Kind::CelestialHorror,
        _ => return None,
    })
}

pub fn minion(kind: Kind, level: u32, death_magic: u32) -> Minion {
    let damage: &Damage = match kind {
        Kind::BoneFiend => &OF_FIENDS,
        Kind::BoneMinion => &OF_BONE_MINIONS,
        Kind::BoneHorror => &OF_BONE_HORRORS,
        Kind::FleshGolem => &OF_FLESH_GOLEMS,
        Kind::ShamblingHorror => &OF_SHAMBLING_HORRORS,
        Kind::JaggedHorror => &OF_JAGGED_HORRORS,
        Kind::VampiricHorror => &OF_VAMPIRIC_HORRORS,
        Kind::CandyGolem | Kind::CelestialHorror => &[],
    };
    let (least, most) = match damage.get((level as usize).wrapping_sub(1)) {
        _ if kind == Kind::CandyGolem => OF_CANDY_GOLEM,
        _ if kind == Kind::CelestialHorror => OF_CELESTIAL_HORROR,
        Some(damage) => *damage,
        None if level == 0 => (0, 0),
        None => last_for(damage, level),
    };
    // What it does without a critical hit
    let most = (most as f32 / std::f32::consts::SQRT_2).round() as u32;
    // https://wiki.guildwars.com/wiki/Minion. The pages of the bone fiend and the bone minion have less than the others
    let at = level as f32;
    let armor = match kind {
        Kind::BoneFiend => 2.84 * at + 3.1,
        Kind::BoneMinion => 2.9 * at + 1.25,
        _ => 3.75 * at + 5.0,
    };
    let armor = armor.round_ties_even() as i32;
    // The wiki has only one number. In recordings with Armor of Salvation, which gives 10, the same spells took exactly as much from bone
    // fiends of the levels 19, 20 and 21 as from spirits with 100 armor, and arrows more
    let against_elements = match kind {
        Kind::BoneFiend => armor.max(LEAST_OF_FIENDS),
        _ => armor,
    };
    // https://wiki.guildwars.com/wiki/Bone_Fiend
    let (every, reach, damage) = match kind {
        Kind::BoneFiend => (FIEND_HITS_EVERY, 715.0, DamageKind::Piercing),
        _ => (HITS_EVERY, range::exact::TOUCH, DamageKind::Physical),
    };
    let fighter = Fighter::new(level)
        .armor(armor)
        .weapon((least, most.max(least)), damage, every)
        // As strong as the armor that the damage was measured against, so its level is not counted twice
        .strike_level(60)
        .weapon_rank(OWN_WEAPON, RANK)
        .shot_speed(SHOTS_OF_FIENDS)
        .shoots_farther_from_above();
    let elements = DamageKind::ELEMENTS.into_iter();
    let fighter = elements.fold(fighter, |fighter, kind| {
        fighter.armor_against(kind, against_elements)
    });
    // https://wiki.guildwars.com/wiki/Minion: two, and one more for each two ranks
    let minion = Minion::new(fighter, 20 * level + 80, reach).most(2 + death_magic as usize / 2);
    let stay = || Stay::new(UNTIL_REMOVED);
    match kind {
        Kind::BoneFiend => minion.model(2281),
        Kind::JaggedHorror => {
            let bleeds = Does::Leaves(Stay::condition(Condition::Bleeding, BLEEDS_FOR));
            minion.stays(stay().on(When::Hits, Deed::new(bleeds, To::Target)))
        }
        // Its master gets as much health as it takes
        Kind::VampiricHorror => {
            let heals = Deed::new(Does::Heal(0), To::Own);
            let heals = heals.for_each(Each::Percent(100), Per::DamageDealt, None);
            minion.stays(stay().on(When::Hits, heals))
        }
        Kind::FleshGolem | Kind::CandyGolem => minion.only_one(),
        Kind::CelestialHorror => {
            let (health, energy) = STEALS;
            let party = To::Party(range::COMPASS);
            let steals = [
                Deed::new(Does::StealHealth(health), To::Target),
                Deed::new(Does::LoseEnergy(energy), To::Target),
                Deed::new(Does::GainHealth(health), party),
                Deed::new(Does::GainEnergy(energy), party),
            ];
            let stay = steals
                .into_iter()
                .fold(stay(), |stay, it| stay.on(When::Hits, it));
            minion.stays(stay).only_one()
        }
        Kind::BoneMinion | Kind::BoneHorror | Kind::ShamblingHorror => minion,
    }
}

/// The wiki ends at a level, and it goes on by as much as before for each one.
fn last_for(damage: &Damage, level: u32) -> (u32, u32) {
    let count = damage.len() as u32;
    let (least, most) = damage.last().copied().unwrap_or_default();
    (least * level / count, most * level / count)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// https://wiki.guildwars.com/wiki/Flesh_Golem, https://wiki.guildwars.com/wiki/Bone_Minion and
    /// https://wiki.guildwars.com/wiki/Jagged_Horror, with 16 ranks of Death Magic. The highest damage is that of a critical hit, which
    /// is 1.414 times as much as another.
    #[test]
    fn minions_have_the_numbers_of_the_wiki() {
        for (kind, level, damage, armor, health) in [
            (Kind::FleshGolem, 26, "(58, 93)", 102, 600),
            (Kind::BoneMinion, 13, "(7, 15)", 39, 340),
            (Kind::JaggedHorror, 16, "(13, 25)", 65, 400),
            // https://wiki.guildwars.com/wiki/Candy_Golem and https://wiki.guildwars.com/wiki/Celestial_Horror
            (Kind::CandyGolem, 20, "(41, 74)", 80, 480),
            (Kind::CelestialHorror, 25, "(26, 49)", 99, 580),
        ] {
            let minion = format!("{:?}", minion(kind, level, 16));
            for wanted in [
                format!("weapon: {damage}"),
                format!("armor: {armor}"),
                format!("health: {health}"),
            ] {
                assert!(minion.contains(&wanted), "{wanted}: {minion}");
            }
        }
    }

    #[test]
    fn a_jagged_horror_makes_foes_bleed_for_25_seconds() {
        let horror = format!("{:?}", minion(Kind::JaggedHorror, 16, 16));
        assert!(horror.contains("lasts: 25s"), "{horror}");
    }
}
