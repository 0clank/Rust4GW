//! Which skill heroes and foes use when they fight by the rules, and whom foes attack.

use std::time::Duration;

use gw_core::range;

use super::World;
use crate::fight::{Aim, Deed, Does, Gives, OnlyIf, SkillKind, Staying, To, When};
use crate::ms;
use crate::scenario::SimSkill;
use crate::unit::{Doing, Unit};

/// Whom foes attack. Each of these adds to how much a target is worth, and one that is worth 1 more is chosen e times as often.
/// Fitted with 1,948 targets that foes chose in recordings of eight maps. Fitted without a map, it told what foes did there better
/// than any part of it alone, on each of the eight.
const WORTH_OF_SPIRIT: f32 = -2.1;
const WORTH_OF_MINION: f32 = -1.2;
const WORTH_OF_PLAYER: f32 = -1.4;
const WORTH_OF_DISTANCE: f32 = -0.0069;
/// Without any health. With half of it, it is half as much.
const WORTH_OF_WOUNDS: f32 = 4.5;
/// Another foe has the same target.
const WORTH_OF_COMPANY: f32 = 1.1;
/// Chance that a foe looks for a target anew when it makes up its mind, although its own is still there. In recordings of eight maps
/// 1,125 of 9,371 attacks were on another target than the one before while that one was alive. It often finds the same again.
const LOOKS_AGAIN: f32 = 0.15;
/// The part of the health below which others heal somebody. Tried out so that healers use their skills as often as in recordings.
const HURT: f32 = 0.9;
/// The usual health of all own minions below which a hero heals them. With Blood of the Master on three maps it was 65 to 78% in the
/// middle, and very often just below 75%.
const HURT_MINIONS: f32 = 0.75;
/// The part of the energy below which it uses skills that only give energy.
const LITTLE_ENERGY: f32 = 0.8;

/// Whom the spirits and minions of the party attack, with 1,813 and 2,001 new targets that they chose among several in nine
/// recordings. The foe that others of them attack already counts most, for up to three of them, and then how near it is. Whom their
/// master attacks tells less than that.
struct Liking {
    distance: f32,
    company: f32,
    wounds: f32,
    /// How often they turn to another one while the last is still there: 1,451 of 9,680 attacks of spirits, and 810 of 3,639 of
    /// minions.
    looks_again: f32,
}
const OF_SPIRITS: Liking = Liking {
    distance: -0.0019,
    company: 0.66,
    wounds: 0.59,
    looks_again: 0.15,
};
const OF_MINIONS: Liking = Liking {
    distance: -0.0028,
    company: 0.48,
    wounds: 2.27,
    looks_again: 0.22,
};
const MOST_COMPANY: usize = 3;

/// Skills that are ready again this soon are what foes fall back on.
const SOON_READY: Duration = ms(3_000);
/// How often foes used such a skill for each time that they used another one while both were ready. Counted on Sunqua Vale and
/// Panjiang Peninsula: 147 to 367. On Kinya Province and Minister Cho's Estate it was the same: 135 to 336.
const FALLS_BACK: f32 = 0.4;

/// Chance that a foe uses a skill next and does not attack, right after a skill and after an attack. Counted for foes with a skill
/// that is always ready, on Sunqua Vale and Panjiang Peninsula: 460 of 724, and 187 of 540. On Kinya Province and Minister Cho's
/// Estate it was about the same: 187 of 299, and 82 of 211.
const USES_SKILL: (f32, f32) = (0.64, 0.35);

impl World {
    /// Chooses among those in range, as foes did in recordings.
    pub(super) fn whom_foes_attack(&mut self, index: usize, reach: f32) -> Option<usize> {
        let own = &self.units[index];
        let is_target = |unit: &Unit| {
            !unit.is_hostile()
                && (unit.is_party() || unit.spirit.is_some() || unit.minion.is_some())
                && unit.is_up()
                && unit.distance_to(own) <= reach
        };
        let others = self.units.iter().enumerate();
        let others = others.filter(|(other, unit)| *other != index && unit.is_awake_foe());
        let taken: Vec<_> = others.filter_map(|(_, unit)| unit.aim).collect();
        let worth = |(index, unit): (usize, &Unit)| {
            let mut worth = WORTH_OF_DISTANCE * unit.distance_to(own)
                + WORTH_OF_WOUNDS * (1.0 - unit.health_part());
            if unit.spirit.is_some() {
                worth += WORTH_OF_SPIRIT;
            } else if unit.minion.is_some() {
                worth += WORTH_OF_MINION;
            } else if index == 0 {
                worth += WORTH_OF_PLAYER;
            }
            if taken.contains(&unit.id()) {
                worth += WORTH_OF_COMPANY;
            }
            (index, worth)
        };
        let units = self.units.iter().enumerate();
        let targets: Vec<_> = units
            .filter(|(_, unit)| is_target(unit))
            .map(worth)
            .collect();
        self.one_of(&targets)
    }

    /// Whom a spirit or minion of the party attacks next, of those that it can. It mostly stays with the last one.
    pub(super) fn whom_summons_attack(
        &mut self,
        index: usize,
        can: impl Fn(&Unit) -> bool,
    ) -> Option<usize> {
        let own = &self.units[index];
        let is_minion = own.minion.is_some();
        let likes = if is_minion { OF_MINIONS } else { OF_SPIRITS };
        let last = own.aim.and_then(|id| self.find(id));
        let last = last.filter(|&it| can(&self.units[it]));
        if last.is_some() && self.dice.roll() >= likes.looks_again {
            return last;
        }
        let own = &self.units[index];
        let is_mate = |unit: &Unit| {
            let same = if is_minion {
                unit.minion.is_some()
            } else {
                unit.spirit.is_some()
            };
            same && unit.is_up() && !unit.is_hostile() && unit.id() != own.id()
        };
        let mates = self.units.iter().filter(|unit| is_mate(unit));
        let taken: Vec<_> = mates.filter_map(|unit| unit.aim).collect();
        let units = self.units.iter().enumerate();
        let targets: Vec<_> = units
            .filter(|(_, unit)| can(unit))
            .map(|(index, unit)| {
                let company = taken.iter().filter(|id| **id == unit.id()).count();
                let worth = likes.distance * unit.distance_to(own)
                    + likes.company * company.min(MOST_COMPANY) as f32
                    + likes.wounds * (1.0 - unit.health_part());
                (index, worth)
            })
            .collect();
        let chosen = self.one_of(&targets);
        self.units[index].aim = chosen.map(|it| self.units[it].id());
        chosen
    }

    /// One that is worth 1 more than another is chosen e times as often.
    fn one_of(&mut self, targets: &[(usize, f32)]) -> Option<usize> {
        let most = targets
            .iter()
            .fold(f32::MIN, |most, (_, worth)| most.max(*worth));
        let often = |(_, worth): &(usize, f32)| (worth - most).exp();
        let mut left = self.dice.roll() * targets.iter().map(often).sum::<f32>();
        let chosen = targets.iter().find(|target| {
            left -= often(target);
            left < 0.0
        });
        chosen.or(targets.last()).map(|(index, _)| *index)
    }

    /// What a foe that fights by the rules does next.
    pub(super) fn foe_by_rules(&mut self, index: usize) -> Doing {
        let now = self.now;
        let unit = &self.units[index];
        if unit.is_busy(now) {
            return unit.doing;
        }
        let looks_again = now >= unit.attacks_until && self.dice.roll() < LOOKS_AGAIN;
        let unit = &self.units[index];
        let aim = unit.aim.filter(|_| !looks_again);
        let aim = aim.and_then(|id| self.find(id)).filter(|&target| {
            let target = &self.units[target];
            target.is_up() && target.distance_to(unit) <= range::SPIRIT
        });
        let aim = match aim {
            Some(aim) => aim,
            None => match self.whom_foes_attack(index, range::SPIRIT) {
                Some(aim) => aim,
                None => return Doing::Nothing,
            },
        };
        let id = self.units[aim].id();
        self.units[index].aim = Some(id);
        // Healing does not wait. About everything else it makes up its mind after each skill and after each attack
        let unit = &self.units[index];
        let decides = now >= unit.attacks_until;
        let (after_skill, after_attack) = USES_SKILL;
        let chance = if unit.attacks_until > unit.free_at {
            after_attack
        } else {
            after_skill
        };
        let heals_only = !decides || self.dice.roll() >= chance;
        if let Some(skill) = self.wished_skill(index, Some(aim), heals_only, |_, _| true) {
            return skill;
        }
        if decides {
            let unit = &mut self.units[index];
            unit.attacks_until = now + unit.attack_time();
        }
        Doing::Attack(id)
    }

    /// A skill that would be of use now, with those that cannot wait before all others.
    pub(super) fn wished_skill(
        &mut self,
        index: usize,
        aim: Option<usize>,
        heals_only: bool,
        can_reach: impl Fn(&Unit, f32) -> bool,
    ) -> Option<Doing> {
        let now = self.now;
        let mut wishes = Vec::new();
        for slot in 0..self.units[index].skills.len() {
            let unit = &self.units[index];
            if unit.disabled[slot] || !unit.is_ready(slot, now) {
                continue;
            }
            let skill = unit.skills[slot].skill.clone();
            let heals = |deed: &Deed| matches!(deed.what, Does::Heal(_)) && skill.aim == Aim::Ally;
            // Foes spend time and energy on a skill too if nothing of what it does is simulated
            let is_idle = skill.deeds.is_empty() && !unit.is_foe();
            if is_idle || heals_only && !skill.deeds.iter().any(heals) {
                continue;
            }
            if let Some((urgency, target)) = self.use_for(index, &skill, aim)
                && can_reach(&self.units[target], skill.range)
            {
                wishes.push((urgency, slot, self.units[target].id()));
            }
        }
        // Those that are as urgent as each other come in no fixed order
        let first = wishes.iter().map(|(urgency, ..)| *urgency).min()?;
        wishes.retain(|(urgency, ..)| *urgency == first);
        let unit = &self.units[index];
        let often = |slot: usize| {
            if unit.is_foe() && unit.skills[slot].skill.data.recharge <= SOON_READY {
                FALLS_BACK
            } else {
                1.0
            }
        };
        let all = wishes.iter().map(|(_, slot, _)| often(*slot)).sum::<f32>();
        let mut left = self.dice.roll() * all;
        let chosen = wishes.iter().find(|(_, slot, _)| {
            left -= often(*slot);
            left < 0.0
        });
        let (_, slot, target) = *chosen.or(wishes.last())?;
        Some(Doing::Use(slot, target))
    }

    /// Whether a skill is of use, how urgent that is, with 0 first, and on whom.
    fn use_for(
        &mut self,
        index: usize,
        skill: &SimSkill,
        aim: Option<usize>,
    ) -> Option<(u8, usize)> {
        let does = |wanted: fn(&Does) -> bool| skill.deeds.iter().any(|deed| wanted(&deed.what));
        let own = &self.units[index];
        let me = own.id();
        let is_ally = |unit: &Unit| {
            unit.is_hostile() == own.is_hostile()
                && unit.spirit.is_none()
                && (unit.is_party() || unit.is_foe())
                && unit.distance_to(own) <= range::SPIRIT
        };
        let has_it = |unit: &Unit| unit.has_from(skill.data.id, None);
        let hurt = |spirits: bool| {
            let those = self.units.iter().enumerate().filter(|(_, unit)| {
                unit.is_up()
                    && unit.health / unit.most_health() < HURT
                    && if spirits {
                        unit.spirit.as_ref().is_some_and(|it| it.master == me)
                    } else {
                        is_ally(unit)
                    }
            });
            those
                .min_by(|(_, a), (_, b)| a.health_part().total_cmp(&b.health_part()))
                .map(|(index, _)| index)
        };

        // In recordings of eight maps heroes used Spirit Light 437 times, and never on a minion. But they did so 78 of 606 times
        // with Mend Body and Soul, which removes conditions, and 29 of 98 times with Remove Hex
        let with_one = |wanted: fn(&Staying) -> bool| {
            self.units.iter().position(|unit| {
                let is_minion = unit.minion.is_some() && unit.is_hostile() == own.is_hostile();
                let is_near = is_ally(unit) || is_minion && unit.distance_to(own) <= range::SPIRIT;
                unit.is_up() && is_near && unit.staying.iter().any(wanted)
            })
        };

        if does(|does| matches!(does, Does::Revive { .. })) {
            let dead = |unit: &Unit| is_ally(unit) && unit.is_party() && unit.agent.is_dead();
            return Some((0, self.units.iter().position(dead)?));
        }
        if does(|does| matches!(does, Does::Interrupt { .. })) {
            return self
                .whom_to_interrupt(index, skill)
                .map(|target| (1, target));
        }
        if skill.aim == Aim::Ally {
            let has_spirit = self.units.iter().any(|unit| {
                unit.spirit.is_some() && unit.is_up() && unit.is_hostile() == own.is_hostile()
            });
            if does(|does| matches!(does, Does::Heal(_))) {
                let needs_spirit = skill.deeds.iter().any(|deed| deed.to == To::NearestSpirit);
                let hurt = hurt(false).filter(|_| has_spirit || !needs_spirit);
                if let Some(target) = hurt {
                    return Some((2, target));
                }
                if !does(|does| matches!(does, Does::RemoveConditions)) {
                    return None;
                }
            }
            let mut deeds = skill.deeds.iter();
            let removes = deeds.find(|deed| matches!(deed.what, Does::RemoveConditions));
            if let Some(deed) = removes {
                let ill = with_one(|it| it.stay.condition.is_some());
                return ill
                    .filter(|_| has_spirit || deed.only_if != OnlyIf::SpiritNear)
                    .map(|target| (3, target));
            }
            if does(|does| matches!(does, Does::RemoveHex)) {
                let hexed = with_one(|it| it.kind == SkillKind::Hex && it.stay.condition.is_none());
                return hexed.map(|target| (3, target));
            }
        }
        if does(|does| matches!(does, Does::Raise(_))) {
            return self.corpse_for(index).map(|_| (3, index));
        }
        // Everything else only in a fight
        let aim = aim?;
        if does(|does| matches!(does, Does::HealMinions(_))) {
            let minions = self.units.iter().filter(|unit| {
                unit.is_up() && unit.minion.as_ref().is_some_and(|it| it.master == me)
            });
            let health: Vec<_> = minions.map(Unit::health_part).collect();
            let usual = health.iter().sum::<f32>() / health.len().max(1) as f32;
            return (!health.is_empty() && usual < HURT_MINIONS).then_some((5, index));
        }
        if does(|does| matches!(does, Does::CallSpirits)) {
            let far = self.units.iter().any(|unit| {
                unit.spirit.as_ref().is_some_and(|it| it.master == me)
                    && unit.distance_to(own) > range::EARSHOT
            });
            return (far || hurt(true).is_some()).then_some((3, index));
        }
        if does(|does| matches!(does, Does::Summon(_))) {
            let mut spirits = self.units.iter().filter(|unit| unit.is_up());
            let is_there = spirits.any(|unit| {
                let state = unit.spirit.as_ref();
                state.is_some_and(|it| it.skill == skill.data.id && it.master == me)
                    && unit.distance_to(own) <= range::SPIRIT
            });
            return (!is_there).then_some((4, index));
        }
        let eases_rituals = does(
            |does| matches!(does, Does::Leaves(stay) if stay.gives.contains(&Gives::EasyRituals)),
        );
        if eases_rituals {
            return (!has_it(own)).then_some((3, index));
        }
        let stays_on = |to: fn(To) -> bool| {
            let mut deeds = skill.deeds.iter();
            deeds.any(|deed| to(deed.to) && matches!(deed.what, Does::Leaves(_)))
        };
        if stays_on(|to| matches!(to, To::Spirits(_))) {
            let mut units = self.units.iter();
            let some = units.any(|unit| {
                let is_mine = unit.spirit.as_ref().is_some_and(|it| it.master == me);
                is_mine && unit.is_up() && !has_it(unit)
            });
            return some.then_some((5, index));
        }
        let mut deeds = skill.deeds.iter();
        let only_energy =
            deeds.all(|deed| deed.to == To::Own && matches!(deed.what, Does::GainEnergy(_)));
        if only_energy && !skill.deeds.is_empty() {
            let part = own.energy / own.max_energy.max(1) as f32;
            let target = if skill.aim == Aim::Foe { aim } else { index };
            return (part < LITTLE_ENERGY).then_some((5, target));
        }
        match skill.aim {
            Aim::Own => (!has_it(own)).then_some((5, index)),
            Aim::Ally => {
                let mut units = self.units.iter();
                let is_weapon = skill.kind == SkillKind::Weapon;
                // Whoever was hurt last stands where the foes attack
                let without = units.position(|unit| {
                    let has_weapon =
                        is_weapon && unit.staying.iter().any(|it| it.kind == SkillKind::Weapon);
                    let is_attacked = unit.hurt_at.is_some_and(|at| self.now - at < ms(3_000));
                    is_ally(unit) && unit.is_up() && is_attacked && !has_it(unit) && !has_weapon
                });
                without.map(|target| (5, target))
            }
            Aim::DeadAlly => None,
            Aim::Foe => {
                let target = &self.units[aim];
                if does(|does| matches!(does, Does::RemoveEnchantment)) {
                    let mut staying = target.staying.iter();
                    let is_enchanted = staying.any(|it| it.kind == SkillKind::Enchantment);
                    return is_enchanted.then_some((5, aim));
                }
                if skill.kind == SkillKind::Hex && has_it(target) {
                    return None;
                }
                // In recordings heroes used Empathy 116 times, and only on warriors, rangers and assassins
                let mut stays = skill.deeds.iter().filter_map(|deed| match &deed.what {
                    Does::Leaves(stay) => Some(stay),
                    _ => None,
                });
                let mut waits = stays.by_ref().flat_map(|stay| &stay.on);
                // And Mistrust 366 times, and never on those
                let is_wrong = waits.any(|(when, _)| match when {
                    When::Attacks => !target.has_mastery(),
                    When::SpellFailed => target.has_mastery(),
                    _ => false,
                });
                if is_wrong && own.is_party() {
                    return None;
                }
                Some((5, aim))
            }
        }
    }

    fn whom_to_interrupt(&self, index: usize, skill: &SimSkill) -> Option<usize> {
        let now = self.now;
        let own = &self.units[index];
        let only_spells = skill
            .deeds
            .iter()
            .any(|deed| matches!(deed.what, Does::Interrupt { only_spells: true }));
        self.units.iter().position(|unit| {
            let Some(cast) = unit
                .cast
                .filter(|cast| cast.done_at > now && cast.noticed_at <= now)
            else {
                return false;
            };
            let kind = unit.skills.get(cast.slot).map(|slot| slot.skill.kind);
            unit.is_hostile() != own.is_hostile()
                && unit.distance_to(own) <= skill.range + range::ADJACENT
                && kind.is_some_and(|kind| kind.is_spell() || !only_spells)
        })
    }

    /// Whether a skill that goes by the rules can be used on this one.
    pub(super) fn fits_aim(&self, own: usize, skill: &SimSkill, target: usize) -> bool {
        let unit = &self.units[target];
        let is_foe = unit.can_be_hurt() && self.are_foes(own, target);
        match skill.aim {
            // Whoever was the target, it is used on oneself
            Aim::Own => true,
            Aim::Foe => is_foe,
            Aim::Ally => unit.can_be_hurt() && !is_foe,
            Aim::DeadAlly => !unit.is_hostile() && unit.agent.is_dead(),
        }
    }
}
