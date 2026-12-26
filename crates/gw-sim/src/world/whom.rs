//! Whom foes attack, and whom they use skills on.
//!
//! The wiki only says that foes like to attack weak targets, by health and armor, and has rules for single skills:
//! <https://wiki.guildwars.com/wiki/Foe>. How much each reason counts is fitted to 15,000 choices in recordings of 20 maps, and to what
//! simulated foes chose in the same way, until both gave the same numbers.

use std::time::Duration;

use gw_core::{Profession, SkillId, range};

use super::World;
use super::choose::{NEAR, SAME_FIGHT, goes_by_spirits, is_fighter};
use crate::fight::{AddedArmor, Condition, DamageKind, Deed, Does, OnlyIf, SkillKind, To};
use crate::scenario::SimSkill;
use crate::unit::Unit;

/// Each of these adds to how much a target is worth, and one that is worth 1 more is chosen e times as often.
struct Worth {
    /// For each unit of the way to somebody of the party, to a spirit and to a minion. In recordings foes who shoot went by it only for
    /// spirits and minions, on both halves of the maps. The wiki only says that foes like close targets.
    way: f32,
    way_to_spirit: f32,
    way_to_minion: f32,
    /// For each point of health that somebody of the party has now, and a spirit or minion.
    health: f32,
    health_of_summoned: f32,
    /// Without any health. With half of it, it is half as much. In 14,000 recorded choices foes went by the part that somebody of the
    /// party had lost much more than by the points that were left, and for spirits it was the other way round.
    wounds: f32,
    wounds_of_summoned: f32,
    /// A spirit or a minion instead of somebody of the party.
    spirit: f32,
    minion: f32,
    /// Another foe has attacked it within [`SAME_FIGHT`].
    company: f32,
    /// It is the one that this foe attacks now. Of the attacks after a skill 25 to 70% were on somebody else than the skill.
    last: f32,
    /// It is the one that its last skill was on, within [`SAME_AIM`].
    last_of_skill: f32,
}

/// To those who fight hand to hand somebody is worth less for each foe beside it but the first one. In 2,800 recorded choices it was
/// 0.8 less for an attack, 0.35 for an attack skill and 0.3 for a spell. The wiki does not say it.
const OF_EACH_MORE_BESIDE_IT: f32 = -0.8;

/// First targets in a fight, and all later ones, of attacks from afar.
const TO_COMING_SHOOTERS: Worth = Worth {
    way: -0.0045,
    way_to_spirit: -0.0061,
    way_to_minion: -0.0062,
    health: 0.0,
    health_of_summoned: -0.01,
    wounds: 9.0,
    wounds_of_summoned: 1.0,
    spirit: 6.2,
    minion: 7.5,
    company: 2.7,
    last: 0.0,
    last_of_skill: 0.0,
};
const TO_SHOOTERS: Worth = Worth {
    way: -0.0022,
    way_to_spirit: -0.004,
    way_to_minion: -0.0028,
    health: -0.005,
    health_of_summoned: -0.011,
    wounds: 2.5,
    wounds_of_summoned: -0.3,
    spirit: 2.95,
    minion: 3.8,
    company: 2.0,
    last: 0.0,
    last_of_skill: 0.0,
};
/// The same for those who have to stand next to their target. At the blow it is always one of the nearest, whomever they went for. So the
/// way counts here as it did two seconds before the first blow, in 930 recorded cases, and at the moment when their last target died, in
/// 310: 42% went for the nearest one then.
const TO_COMING_FIGHTERS: Worth = Worth {
    way: -0.007,
    way_to_spirit: -0.007,
    way_to_minion: -0.007,
    health: -0.008,
    health_of_summoned: -0.016,
    wounds: 4.0,
    wounds_of_summoned: 1.2,
    spirit: 1.05,
    minion: 3.85,
    company: 2.2,
    last: 0.0,
    last_of_skill: 0.0,
};
const TO_FIGHTERS: Worth = Worth {
    way: -0.013,
    way_to_spirit: -0.013,
    way_to_minion: -0.013,
    health: -0.008,
    health_of_summoned: -0.011,
    wounds: 2.0,
    wounds_of_summoned: 1.0,
    spirit: -0.55,
    minion: 2.05,
    company: 2.15,
    last: 0.0,
    last_of_skill: 0.0,
};
/// For attack skills.
const TO_SHOTS: Worth = Worth {
    way: -0.0015,
    way_to_spirit: -0.0035,
    way_to_minion: -0.0029,
    health: -0.008,
    health_of_summoned: -0.012,
    wounds: 3.5,
    wounds_of_summoned: 0.5,
    spirit: 2.4,
    minion: 4.4,
    company: 1.4,
    last: 1.7,
    last_of_skill: 0.0,
};
const TO_FIRST_BLOWS: Worth = Worth {
    way: -0.011,
    way_to_spirit: -0.011,
    way_to_minion: -0.011,
    health: -0.011,
    health_of_summoned: -0.014,
    wounds: 2.0,
    wounds_of_summoned: 0.0,
    spirit: 0.1,
    minion: 2.3,
    company: 1.7,
    last: 1.7,
    last_of_skill: 0.0,
};
const TO_BLOWS: Worth = Worth {
    way: -0.017,
    way_to_spirit: -0.017,
    way_to_minion: -0.017,
    health: -0.01,
    health_of_summoned: -0.012,
    wounds: 0.5,
    wounds_of_summoned: -0.5,
    spirit: -1.25,
    minion: 1.7,
    company: 1.2,
    last: 1.4,
    last_of_skill: 0.0,
};
/// For all other skills.
const TO_COMING_CASTERS: Worth = Worth {
    way: -0.0038,
    way_to_spirit: -0.0038,
    way_to_minion: -0.0038,
    health: -0.004,
    health_of_summoned: -0.008,
    wounds: 5.0,
    wounds_of_summoned: 2.5,
    spirit: 1.0,
    minion: 2.15,
    company: 0.9,
    last: 1.8,
    last_of_skill: 0.0,
};
const TO_CASTERS: Worth = Worth {
    way: -0.0068,
    way_to_spirit: -0.0068,
    way_to_minion: -0.0068,
    health: -0.01,
    health_of_summoned: -0.012,
    wounds: 4.0,
    wounds_of_summoned: 2.5,
    spirit: -0.2,
    minion: 1.85,
    company: 1.05,
    last: 0.5,
    last_of_skill: 1.7,
};
/// Of those who fight hand to hand.
const TO_CASTERS_BESIDE_THEM: Worth = Worth {
    last: 2.05,
    last_of_skill: 1.25,
    ..TO_CASTERS
};
/// More of the one that a foe attacks if it is a spirit, for its skills. The wiki says nothing about it.
const OF_ATTACKED_SPIRIT: f32 = 1.2;
/// So long a foe has the target of its last skill in mind for the next one. In 3,843 recorded skills from afar that counted for more than
/// whom it attacked between them.
const SAME_AIM: Duration = Duration::from_secs(8);

/// For each point of armor more than [`USUAL_ARMOR`]. Everybody in the recorded parties had about the usual armor. Spirits have 6 for each
/// level, so foes choose those of high levels less.
const OF_ARMOR: f32 = -0.03;
const USUAL_ARMOR: i32 = 60;
/// More of a spirit for foes below this level who fight from afar. In recordings of ten maps those of level 22 and 23 chose spirits a
/// third as often as those of 24 to 30, also those of one kind on different maps. The wiki says nothing about it.
const LOW_LEVEL: u32 = 24;
const OF_SPIRIT_TO_LOW_LEVELS: f32 = -1.0;
/// More of it for the spirits of foes: in recordings only 28 of their 211 targets were spirits, where 97 would fit foes.
const OF_SPIRIT_TO_SPIRITS: f32 = -1.7;
/// More of them for spells that hurt everybody near the target. With one of the party, a spirit and a minion within 1,250 of the foe, 27%
/// of 550 recorded ones were on the party and 55% on minions, of single ones 33 and 58%. The wiki says nothing about it.
const OF_SPIRIT_TO_AREAS: f32 = -0.2;
const OF_MINION_TO_AREAS: f32 = -1.9;
/// More of them for spells that do more near a spirit. Of 60 recorded Spirit Burns 65% were on spirits and one on a minion.
const OF_SPIRIT_WHERE_IT_HELPS: f32 = 1.0;
const OF_MINION_WHERE_SPIRITS_HELP: f32 = -3.0;
/// More of it for all spells of ritualists. Of 306 recorded ones 52% were on spirits, simulated 23%, with Spirit Rift, Channeled
/// Strike and Spirit Burn alike, while their attacks went for spirits as often as those of others.
const OF_SPIRIT_TO_RITUALISTS: f32 = 1.5;
/// Each other one next to the target, for Spirit Rift. In 128 recorded casts it went where many stood, and no other spell did.
const OF_CROWD: f32 = 2.0;
// https://wiki.guildwars.com/wiki/Spirit_Rift
const SPIRIT_RIFT: SkillId = SkillId(910);

/// Skills that foes use more or less often on spirits and minions than others of their kind. The wiki does not say why. Those with 20
/// recorded uses or more that clearly differ.
const FOR_SUMMONED: [(SkillId, f32, f32); 7] = [
    // Binding Chains and Teinai's Prison: 84% of 98 on minions
    (SkillId(1236), 0.0, 2.5),
    (SkillId(1097), 0.0, 2.5),
    // Ether Feast: 69% of 36 on minions, and 19% on spirits
    (SkillId(40), 1.5, 2.3),
    // Spear of Light: 67% of 79 on minions
    (SkillId(1130), -0.7, 2.3),
    // Channeled Strike: 58% of 84 on spirits
    (SkillId(1225), 1.1, -0.6),
    // Blood Drinker: 84% of 71 on the party
    (SkillId(1076), -1.6, -1.5),
    // Consume Soul, which hurts everybody summoned near the target: none of 21 on the party
    (SkillId(914), 3.0, 3.0),
];
// "The AI uses Grenth's Balance properly, prioritizing high health targets", https://wiki.guildwars.com/wiki/Grenth%27s_Balance
const GRENTHS_BALANCE: SkillId = SkillId(86);
/// So much more for each point of health it is worth then.
const OF_HEALTH_TO_BALANCE: f32 = 0.02;
/// None of 51 recorded ones was on a minion. The wiki does not say so.
const FAINTHEARTEDNESS: SkillId = SkillId(135);

/// Whom foes heal: how much each of these is worth. In 711 recorded choices of foes with somebody else hurt it was not always the weakest,
/// and themselves much more often than any other. It was so for each of seven skills and on both halves of the maps. The wiki does not
/// say whom they heal.
const OF_LOST_HEALTH: f32 = 4.0;
const OF_WEAKEST: f32 = 1.5;
const OF_ITSELF: f32 = 2.1;
/// For each unit of the way.
const OF_WAY_TO_ALLY: f32 = -0.0008;

/// Whom foes use a skill on by its page in the wiki, where that is not everybody.
#[derive(Clone, Copy, PartialEq)]
enum Only {
    /// Who holds a weapon that is no wand and no staff.
    WithMartialWeapon,
    /// Who holds one, and in hard mode only somebody whose first profession fights with them.
    Fighters,
    /// In hard mode only those, and else everybody.
    FightersInHardMode,
    /// In normal mode who holds a wand or a staff.
    WithWandInNormalMode,
    /// Who holds a wand or a staff.
    WithWand,
    /// Who lies on the ground, in hard mode.
    DownInHardMode,
    /// Who has less than two thirds of the health.
    Wounded,
}

/// Minions count as fighters: of 53 recorded Throw Dirts 45 were on them, 8 on spirits, and none on somebody of the party, who all held
/// wands and staves.
fn only_on(skill: SkillId) -> Option<Only> {
    Some(match skill.0 {
        // Eruption, Signet of Midnight, Blurred Vision
        167 | 58 | 235 => Only::WithMartialWeapon,
        // Throw Dirt, Blinding Flash
        424 | 220 => Only::Fighters,
        // Empathy
        26 => Only::FightersInHardMode,
        // Chaos Storm
        77 => Only::WithWandInNormalMode,
        // Backfire. The page says it of normal mode, but in recordings of hard mode it was so for all 26 too
        28 => Only::WithWand,
        // Belly Smash
        350 => Only::DownInHardMode,
        // Illusion of Pain
        879 => Only::Wounded,
        _ => return None,
    })
}

/// Whether it hurts others near the target too.
fn hits_area(skill: &SimSkill) -> bool {
    let is_around = |deed: &Deed| {
        matches!(deed.to, To::FoesAround { .. }) || matches!(deed.what, Does::PassOn { .. })
    };
    skill.kind != SkillKind::Attack
        && skill.deeds.iter().any(|deed| match &deed.what {
            Does::Later(_, deeds) => deeds.iter().any(is_around),
            _ => is_around(deed),
        })
}

/// The conditions that it leaves, if it does nothing else.
fn only_conditions(skill: &SimSkill) -> Option<Vec<Condition>> {
    let of = |deed: &Deed| match &deed.what {
        Does::Leaves(stay) => stay.condition,
        _ => None,
    };
    let all = skill.deeds.iter().filter(|deed| deed.to != To::Own).map(of);
    let all: Option<Vec<_>> = all.collect();
    all.filter(|it| !it.is_empty())
}

/// https://wiki.guildwars.com/wiki/Spirit, https://wiki.guildwars.com/wiki/Fleshy_creature
fn can_suffer(unit: &Unit, condition: Condition) -> bool {
    let has_flesh = unit.is_fleshy && unit.minion.as_ref().is_none_or(|it| it.is_pet);
    match condition {
        Condition::Burning => true,
        _ if unit.spirit.is_some() => false,
        Condition::Bleeding | Condition::Poison | Condition::Disease => has_flesh,
        _ => true,
    }
}

impl World {
    /// Whether a foe thinks of using the skill on it.
    pub(super) fn can_be_target(&self, index: usize, skill: &SimSkill, target: usize) -> bool {
        let (own, unit) = (&self.units[index], &self.units[target]);
        let is_summoned = unit.spirit.is_some() || unit.minion.is_some();
        // https://wiki.guildwars.com/wiki/Spirit: hex and enchantment spells cannot target it
        if unit.spirit.is_some() && matches!(skill.kind, SkillKind::Hex | SkillKind::Enchantment) {
            return false;
        }
        if !own.is_foe() {
            return true;
        }
        if skill.kind == SkillKind::Hex && unit.has_from(skill.data.id, None) {
            return false;
        }
        // None of 77 recorded Broad Head Arrows was on a spirit or a minion, which use no spells. Quivering Blade, which only does it
        // to who moves, was on both
        let only_stops_spells = skill.deeds.iter().any(|deed| {
            deed.only_if == OnlyIf::Always
                && deed.against.is_empty()
                && matches!(&deed.what, Does::Leaves(stay) if stay.condition == Some(Condition::Dazed))
        });
        if is_summoned && (only_stops_spells || skill.data.id == FAINTHEARTEDNESS) {
            return false;
        }
        let has_weapon = unit.has_mastery() || unit.minion.is_some();
        let is_fighter = is_fighter(unit) || unit.minion.is_some();
        let is_hard = self.hard_mode;
        if let Some(only) = only_on(skill.data.id) {
            // https://wiki.guildwars.com/wiki/Throw_Dirt, https://wiki.guildwars.com/wiki/Signet_of_Midnight: also on spirits
            let is_spirit = unit.spirit.is_some();
            return match only {
                Only::WithMartialWeapon => is_spirit || has_weapon,
                Only::Fighters => is_spirit || has_weapon && (is_fighter || !is_hard),
                Only::FightersInHardMode => !is_hard || has_weapon && is_fighter,
                Only::WithWandInNormalMode => is_hard || !has_weapon && !is_spirit,
                Only::WithWand => !has_weapon && !is_spirit,
                Only::DownInHardMode => !is_hard || unit.agent.is_knocked_down(),
                Only::Wounded => unit.health_part() < 2.0 / 3.0,
            };
        }
        let gives_conditions = |deed: &Deed| matches!(deed.what, Does::GiveConditions(_));
        if unit.spirit.is_some() && skill.deeds.iter().any(gives_conditions) {
            return false;
        }
        // None of 44 recorded Barbed Signets was on a spirit or a minion, and none of 52 Plague Touches and Weaken Armors on a spirit
        only_conditions(skill).is_none_or(|all| all.into_iter().any(|it| can_suffer(unit, it)))
    }

    /// One of those who are hurt.
    pub(super) fn whom_to_heal(&mut self, index: usize, those: &[usize]) -> Option<usize> {
        let part = |it: &usize| self.units[*it].health_part();
        let weakest = those.iter().min_by(|a, b| part(a).total_cmp(&part(b)));
        let weakest = *weakest?;
        let own = &self.units[index];
        if !own.is_foe() {
            return Some(weakest);
        }
        let worth = |&it: &usize| {
            let unit = &self.units[it];
            let of_weakest = if it == weakest { OF_WEAKEST } else { 0.0 };
            let of_itself = if it == index { OF_ITSELF } else { 0.0 };
            let of_lost = OF_LOST_HEALTH * (1.0 - unit.health_part());
            (
                it,
                of_lost + of_weakest + of_itself + OF_WAY_TO_ALLY * unit.distance_to(own),
            )
        };
        let those: Vec<_> = those.iter().map(worth).collect();
        self.one_of(&those)
    }

    /// Chooses among those in range, as foes did in recordings.
    pub(super) fn whom_foes_attack(&mut self, index: usize, reach: f32) -> Option<usize> {
        self.whom_foes_choose(index, reach, None)
    }

    /// The target of a foe's attacks, or of this skill. Each skill has its own, and the attacks go on with theirs.
    pub(super) fn whom_foes_choose(
        &mut self,
        index: usize,
        reach: f32,
        skill: Option<&SimSkill>,
    ) -> Option<usize> {
        let own = &self.units[index];
        let is_near = own.reach <= NEAR;
        // One that has not fought yet runs past others to its first target
        let comes = own.fought_at.is_none_or(|at| at + SAME_FIGHT < self.now);
        let of = match (skill.map(|it| it.kind), is_near, comes) {
            (None, false, true) => TO_COMING_SHOOTERS,
            (None, false, false) => TO_SHOOTERS,
            (None, true, true) => TO_COMING_FIGHTERS,
            (None, true, false) => TO_FIGHTERS,
            (Some(SkillKind::Attack), false, _) => TO_SHOTS,
            (Some(SkillKind::Attack), true, true) => TO_FIRST_BLOWS,
            (Some(SkillKind::Attack), true, false) => TO_BLOWS,
            (Some(_), _, true) => TO_COMING_CASTERS,
            (Some(_), false, false) => TO_CASTERS,
            (Some(_), true, false) => TO_CASTERS_BESIDE_THEM,
        };
        let mut of_spirit = of.spirit;
        let mut of_minion = of.minion;
        if !is_near && own.level() < LOW_LEVEL && own.is_foe() {
            of_spirit += OF_SPIRIT_TO_LOW_LEVELS;
        }
        if own.spirit.is_some() {
            of_spirit += OF_SPIRIT_TO_SPIRITS;
        }
        let mut likes_crowds = false;
        let likes_health = skill.is_some_and(|it| it.data.id == GRENTHS_BALANCE);
        if let Some(skill) = skill {
            likes_crowds = skill.data.id == SPIRIT_RIFT;
            if hits_area(skill) {
                of_spirit += OF_SPIRIT_TO_AREAS;
                of_minion += OF_MINION_TO_AREAS;
            }
            if skill.kind.is_spell() && own.agent.primary == Some(Profession::Ritualist) {
                of_spirit += OF_SPIRIT_TO_RITUALISTS;
            }
            if skill.deeds.iter().any(goes_by_spirits) {
                of_spirit += OF_SPIRIT_WHERE_IT_HELPS;
                of_minion += OF_MINION_WHERE_SPIRITS_HELP;
            }
            let single = FOR_SUMMONED.iter().find(|(id, ..)| *id == skill.data.id);
            if let Some((_, spirit, minion)) = single {
                of_spirit += spirit;
                of_minion += minion;
            }
        }
        let of_last = if likes_crowds { 0.0 } else { of.last };
        let is_no_attack = skill.is_some_and(|it| it.kind != SkillKind::Attack);
        let last_of_skill = own.skill_aim.filter(|(_, at)| *at + SAME_AIM > self.now);
        let last_of_skill = last_of_skill.map(|(id, _)| id).filter(|_| !likes_crowds);
        let is_target = |other: usize, unit: &Unit| {
            own.fights(unit)
                && (!own.is_summoned() || own.may_fight(unit))
                && unit.can_be_hurt()
                && unit.distance_to(own) <= reach
                && skill.is_none_or(|skill| self.can_be_target(index, skill, other))
        };
        let others = self.units.iter().enumerate();
        let others = others.filter(|(other, unit)| {
            let attacks = unit.fought_at.is_some_and(|at| at + SAME_FIGHT > self.now);
            *other != index && attacks && unit.is_awake_foe() && !unit.is_against(own)
        });
        let others: Vec<_> = others.map(|(_, unit)| unit).collect();
        let taken: Vec<_> = others.iter().filter_map(|unit| unit.aim).collect();
        let beside = |id| {
            let fights_it = |unit: &&&Unit| unit.reach <= NEAR && unit.aim == Some(id);
            match is_near {
                true => others.iter().filter(fights_it).count(),
                false => 0,
            }
        };
        let worth = |(index, unit): (usize, &Unit)| {
            let armor = unit.armor(DamageKind::Physical, AddedArmor::default()) - USUAL_ARMOR;
            let of_way = match () {
                () if unit.spirit.is_some() => of.way_to_spirit,
                () if unit.minion.is_some() => of.way_to_minion,
                () => of.way,
            };
            let is_summoned = unit.spirit.is_some() || unit.minion.is_some();
            let (of_health, of_wounds) = match is_summoned {
                true => (of.health_of_summoned, of.wounds_of_summoned),
                false => (of.health, of.wounds),
            };
            let mut worth = of_way * unit.distance_to(own)
                + of_health * unit.health
                + of_wounds * (1.0 - unit.health_part())
                + OF_ARMOR * armor as f32;
            if unit.spirit.is_some() {
                worth += of_spirit;
            } else if unit.minion.is_some() {
                worth += of_minion;
            }
            if taken.contains(&unit.id()) {
                worth += of.company;
            }
            worth += OF_EACH_MORE_BESIDE_IT * beside(unit.id()).saturating_sub(1) as f32;
            if own.aim == Some(unit.id()) {
                worth += of_last;
                if is_no_attack && unit.spirit.is_some() {
                    worth += OF_ATTACKED_SPIRIT;
                }
            }
            if last_of_skill == Some(unit.id()) {
                worth += of.last_of_skill;
            }
            if likes_health {
                worth += OF_HEALTH_TO_BALANCE * unit.health;
            }
            if likes_crowds {
                let is_near = |it: &&Unit| {
                    own.fights(it)
                        && it.is_up()
                        && it.id() != unit.id()
                        && it.distance_to(unit) <= range::exact::ADJACENT
                };
                worth += OF_CROWD * self.units.iter().filter(is_near).count() as f32;
            }
            (index, worth)
        };
        let units = self.units.iter().enumerate();
        let targets: Vec<_> = units
            .filter(|(other, unit)| is_target(*other, unit))
            .map(worth)
            .collect();
        self.one_of(&targets)
    }
}
