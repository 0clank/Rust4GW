//! When foes use a skill, by the rules that the wiki has on the pages of some, and how eagerly.

use std::time::Duration;

use gw_core::{SkillId, range};

use super::World;
use super::choose::SAME_FIGHT;
use super::whom::SPIRIT_RIFT;
use crate::fight::{Against, Aim, Deed, Does, Gives, OnlyIf, SkillKind, Stay, To, When, ZoneFor};
use crate::scenario::SimSkill;
use crate::unit::Unit;

/// Foes heal themselves with these below this part of their health, and with all other skills below the usual one. Three quarters of 21
/// recorded Healing Signets were below 47%, 90% of 130 Shadow Refuges below 66% and of 27 Hearts of Shadow below 69%. Troll Unguent was
/// the next deed in 7% of 160 cases at 80 to 87%, and in 31% of 207 at 70 to 80%.
const HEALS_ITSELF_BELOW: [(SkillId, f32); 4] = [
    (SkillId(1), 0.55),
    (SkillId(814), 0.68),
    (SkillId(1032), 0.68),
    (SkillId(446), 0.8),
];
/// Below this part of its health a foe is so many times as eager to heal itself. With Healing Signet, Troll Unguent, Shadow Refuge or
/// Vampiric Gaze ready it was the next deed in 7 to 49% of the recorded cases at 60 to 70% of the health, and in 36 to 77% below that.
/// Without this it was 18 to 39% there. The wiki has nothing about it but for Vampiric Gaze.
const EAGER_TO_HEAL: (f32, f32) = (0.6, 8.0);
// Heaven's Delight and Divine Healing: "AI will use [it] when 2 party members are below 75% health or as a self heal when below 50%
// health", https://wiki.guildwars.com/wiki/Heaven%27s_Delight
const HEALS_THE_PARTY: [SkillId; 2] = [SkillId(1117), SkillId(279)];
/// It is for its own health: 90% of 43 recorded ones were below this part of it.
const ETHER_FEAST: (SkillId, f32) = (SkillId(40), 0.7);
/// Of 141 recorded ones 72% were used by somebody with less than half of the health or on such a one, and without this 27%.
const VAMPIRIC_GAZE: SkillId = SkillId(153);
/// So often it is used all the same.
const WITHOUT_WOUNDS: f32 = 0.07;
// "The AI will only use this skill if at least two foes are within range", https://wiki.guildwars.com/wiki/Signet_of_Agony
const SIGNET_OF_AGONY: SkillId = SkillId(145);
// "Monsters won't cast Migraine on you when at least five of your skills are recharging", https://wiki.guildwars.com/wiki/Migraine
const MIGRAINE: SkillId = SkillId(53);
// "AI seems to cast it on targets with at least one adrenaline skill", https://wiki.guildwars.com/wiki/Soothing_Images
const SOOTHING_IMAGES: SkillId = SkillId(56);
// "AI will have a very low priority in casting this spell when foes are within its range", https://wiki.guildwars.com/wiki/Heal_Area
const HEAL_AREA: SkillId = SkillId(280);
const SEVERAL: usize = 2;
/// So many others of the party beside the target, and the chance to use Spirit Rift all the same with fewer. With so many it was the next
/// deed in 88 of 128 recorded cases where it was ready, and with fewer in 16 of 162. The wiki has nothing about it.
const OTHERS_FOR_RIFT: (usize, f32) = (5, 0.35);
/// Chance to use an attack skill that does nothing more to the target as it is now. Recorded foes used Bull's Strike, Counter Blow and
/// Axe Rake 5 times near the party, and without this 45 times.
const WITHOUT_EFFECT: f32 = 0.1;
// Shadow Form, which protects from spells: all of 34 recorded ones came right after a wound, and of 11 Spell Shields 6. Of 33 the health
// of 31 was below this part, and of half of them at 20% or less. The wiki does not say when foes use it
const SHADOW_FORM: (SkillId, f32) = (SkillId(826), 0.4);

/// How much less often a foe lays a well over the party without a corpse, by how many of these are there already. It was the next deed of
/// recorded Mantid Drones with all of their health in 28 of 37 cases with none, in 16 of 33 with one or two and in 7 of 32 with more.
/// The wiki only says that monsters do it recklessly.
const WELLS_THERE: [f32; 4] = [1.0, 0.65, 0.65, 0.3];
/// The same with a corpse: 32 of 65, however many were there.
const WELL_WITH_CORPSE: f32 = 0.65;
/// The price is 66% of their health. With less than the first part of it none of 36 recorded cases was a well, and up to the second one 4
/// of 42, so then only this often.
const PAYS_FOR_WELL: (f32, f32, f32) = (0.75, 0.99, 0.35);

impl World {
    /// Whether a foe thinks that it is the moment for the skill.
    pub(super) fn is_moment_for(&mut self, index: usize, skill: &SimSkill, target: usize) -> bool {
        let (own, unit) = (&self.units[index], &self.units[target]);
        let id = skill.data.id;
        let part = own.health_part();
        let is_recent = |at: Option<Duration>| at.is_some_and(|at| at + SAME_FIGHT > self.now);
        if !skill.is_kept_up && skill.aim == Aim::Own {
            let is_hurt = is_recent(own.hurt_at);
            if (id == SHADOW_FORM.0 || protects_itself(skill)) && !is_hurt {
                return false;
            }
            if id == SHADOW_FORM.0 && part >= SHADOW_FORM.1 {
                return false;
            }
            if helps_to_fight(skill) && !is_hurt && !is_recent(own.fought_at) {
                return false;
            }
        }
        if HEALS_THE_PARTY.contains(&id) {
            let hurt = self.units.iter().filter(|it| {
                it.is_somebody()
                    && it.is_up()
                    && !it.is_against(own)
                    && it.distance_to(own) <= range::EARSHOT
                    && it.health_part() < 0.75
            });
            return part < 0.5 || hurt.count() >= 2;
        }
        if heals_itself(skill) && !skill.is_kept_up {
            let mut those = HEALS_ITSELF_BELOW.iter();
            let its = those.find(|(of, _)| *of == id);
            return part < its.map_or(own.heals_below(), |(_, below)| *below);
        }
        if id == ETHER_FEAST.0 {
            return part < ETHER_FEAST.1;
        }
        if skill.kind == SkillKind::Well && skill.deeds.iter().any(harms_in_it) {
            let often = self.often_lays_well(index, skill);
            return self.dice.roll() < often;
        }
        let is_near = |it: &&Unit, far: f32| {
            it.can_be_hurt() && it.is_against(own) && it.distance_to(own) <= far
        };
        if id == SIGNET_OF_AGONY {
            let near = self.units.iter().filter(|it| is_near(it, range::NEARBY));
            return near.count() >= SEVERAL;
        }
        if id == MIGRAINE {
            let recharging = unit.skills.iter().filter(|it| it.ready_at > self.now);
            return recharging.count() < 5;
        }
        if id == SOOTHING_IMAGES {
            let mut slots = unit.skills.iter();
            return slots.any(|slot| slot.skill.data.adrenaline > 0);
        }
        let is_unlikely = match () {
            () if id == VAMPIRIC_GAZE => part >= 0.5 && unit.health_part() >= 0.5,
            () if id == HEAL_AREA => self
                .units
                .iter()
                .any(|it| is_near(&it, range::exact::ADJACENT)),
            () => false,
        };
        if is_unlikely {
            return self.dice.roll() < WITHOUT_WOUNDS;
        }
        if id == SPIRIT_RIFT {
            let others = self.others_beside(own, unit, range::exact::ADJACENT);
            return others >= OTHERS_FOR_RIFT.0 || self.dice.roll() < OTHERS_FOR_RIFT.1;
        }
        let needs_more = skill.kind == SkillKind::Attack
            && does_more(skill)
            && !skill
                .deeds
                .iter()
                .any(|deed| !is_plain(deed) && self.suits(index, target, deed));
        !needs_more || self.dice.roll() < WITHOUT_EFFECT
    }

    fn often_lays_well(&self, index: usize, skill: &SimSkill) -> f32 {
        if self.corpse_for(index).is_some() {
            return WELL_WITH_CORPSE;
        }
        let own = &self.units[index];
        let (at_least, unhurt, seldom) = PAYS_FOR_WELL;
        let pays = match own.health_part() {
            part if part < at_least => return 0.0,
            part if part < unhurt => seldom,
            _ => 1.0,
        };
        let against = self.units.iter().filter(|it| it.can_be_hurt());
        let nearest = against
            .filter(|it| it.is_against(own))
            .min_by(|a, b| a.distance_to(own).total_cmp(&b.distance_to(own)));
        let there = nearest.map_or(0, |unit| self.wells_over(unit, skill.data.id));
        pays * WELLS_THERE[there.min(WELLS_THERE.len() - 1)]
    }

    /// Whether a foe thinks of the skill at all now.
    pub(super) fn thinks_of(&mut self, index: usize, skill: &SimSkill) -> bool {
        let often = eagerness(&self.units[index], skill);
        often >= 1.0 || self.dice.roll() < often
    }

    /// Whether it thinks of the skill although it would only attack now. The more eager it is, the less often it waits: of 159 times that
    /// Song of the Mists was ready, it was the next deed in 89.
    pub(super) fn cannot_wait(&mut self, index: usize, skill: &SimSkill) -> bool {
        let often = eagerness(&self.units[index], skill);
        often > 1.0 && self.dice.roll() < 1.0 - 1.0 / often
    }
}

fn harms_in_it(deed: &Deed) -> bool {
    matches!(&deed.what, Does::Place(zone) if zone.is_for == ZoneFor::Foes)
}

/// How eager somebody is to use the skill now, see [`EAGER_TO_HEAL`].
pub(super) fn eagerness(own: &Unit, skill: &SimSkill) -> f32 {
    let (below, times) = EAGER_TO_HEAL;
    let is_wounded = own.is_foe() && own.health_part() < below;
    let heals = || skill.data.id == VAMPIRIC_GAZE || heals_itself(skill);
    skill.eager * if is_wounded && heals() { times } else { 1.0 }
}

/// An attack like any other.
fn is_plain(deed: &Deed) -> bool {
    matches!(deed.what, Does::StrikeHarder(0))
}

/// All that it does besides an attack is only for some targets.
fn does_more(skill: &SimSkill) -> bool {
    let mut more = skill.deeds.iter().filter(|deed| !is_plain(deed)).peekable();
    let by_chance = |against: &Against| {
        matches!(
            against,
            Against::Moving | Against::Attacking | Against::Condition(_) | Against::KnockedDown
        )
    };
    more.peek().is_some()
        && more.all(|deed| !deed.against.is_empty() && deed.against.iter().all(by_chance))
}

/// Whether it is of use only against attacks and wounds. Recorded foes had been hurt within 4 s before 104 of 105 uses of Endure Pain, all 87
/// of Escape and 20 of 22 of Storm Chaser. The wiki does not say it.
pub(super) fn protects_itself(skill: &SimSkill) -> bool {
    lasting(skill).any(|stay| {
        let protects = |it: &Gives| match it {
            Gives::Block(chance) => *chance > 0,
            Gives::Health(points) => *points > 0,
            Gives::NoAttacks | Gives::Survives(_) => true,
            _ => false,
        };
        let mut whenever = stay.gives_while.iter().map(|(_, gives)| gives);
        let answers = |when: &When| {
            matches!(
                when,
                When::HitByAttack | When::HurtBy(_) | When::Targeted | When::Blocks
            )
        };
        stay.gives.iter().any(protects)
            || whenever.any(protects)
            || stay.on.iter().any(|(when, _)| answers(when))
    })
}

/// Whether it makes attacks better for a short time. Of 63 recorded Primal Rages 52 and of 106 Orders of Apostasy 101 were used by somebody
/// who had fought or been hurt within 4 s. An enchantment that also makes faster on foot is there to reach the fight: 9 of 10 recorded
/// Onslaughts were used before it, 960 to 2,090 away from the party.
fn helps_to_fight(skill: &SimSkill) -> bool {
    lasting(skill).any(|stay| {
        let runs = |it: &Gives| matches!(it, Gives::FasterMove(percent) if *percent > 0);
        if skill.kind == SkillKind::Enchantment && stay.gives.iter().any(runs) {
            return false;
        }
        let faster = |it: &Gives| matches!(it, Gives::FasterAttack(percent) if *percent > 0);
        let hits = |(when, _): &(When, Deed)| matches!(when, When::HitsPhysically);
        stay.gives.iter().any(faster) || stay.on.iter().any(hits)
    })
}

fn lasting(skill: &SimSkill) -> impl Iterator<Item = &Stay> {
    let of_own = skill.deeds.iter().filter(|deed| {
        matches!(deed.to, To::Own | To::Party(_) | To::Allies(_)) && deed.only_if == OnlyIf::Always
    });
    of_own.filter_map(|deed| match &deed.what {
        Does::Leaves(stay) => Some(stay),
        _ => None,
    })
}

/// Whether it is there to heal whoever uses it.
fn heals_itself(skill: &SimSkill) -> bool {
    let heals = |deed: &Deed| {
        deed.to == To::Own
            && match &deed.what {
                Does::Heal(_) | Does::GainHealth(_) => true,
                Does::Leaves(stay) => {
                    let gives = |it: &Gives| matches!(it, Gives::HealthPips(pips) if *pips > 0.0);
                    !stay.gives.is_empty() && stay.gives.iter().all(gives)
                }
                _ => false,
            }
    };
    // Divine Favor comes with every enchantment of a monk
    let is_all = skill.deeds.iter().all(|deed| {
        heals(deed)
            || matches!(
                deed.what,
                Does::Heal(_) | Does::StepAway(_) | Does::GainEnergy(_) | Does::RemoveKind(..)
            )
    });
    skill.aim == Aim::Own && is_all && skill.deeds.iter().any(heals)
}
