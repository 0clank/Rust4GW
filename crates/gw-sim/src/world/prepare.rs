//! What heroes and foes do when nobody fights: they keep up some of their skills, and heal who is still hurt.

use std::time::Duration;

use gw_core::range;

use super::choose::Only;
use super::fight::is_nature_ritual;
use super::units::Mark;
use super::{THINK, World};
use crate::fight::{Does, SkillKind};
use crate::scenario::SimSkill;
use crate::unit::{Doing, Unit};

/// Foes without a fight decide this often. Recorded ones had Kindle Arrows, which lasts 24 seconds, again every 26.2 to 28.
const DECIDES: Duration = Duration::from_secs(1);
/// Not all do so at the same moment.
pub(super) const TURNS: usize = (DECIDES.as_millis() / THINK.as_millis()) as usize;

impl World {
    /// Whether it does something with a skill, although it fights nobody.
    pub(super) fn prepares(&mut self, index: usize) -> bool {
        let unit = &self.units[index];
        if unit.fighter.is_none() || unit.is_busy(self.now) {
            return false;
        }
        if matches!(unit.doing, Doing::Use(..)) {
            return true;
        }
        if !(self.turn() + index).is_multiple_of(TURNS) {
            return false;
        }
        // It does not walk far for it
        let at = self.units[index].agent.position;
        let is_near = |unit: &Unit, range| unit.agent.position.distance_to(at) <= range;
        let skill = self.wished_skill(index, None, Only::All, is_near);
        if let Some(skill) = skill {
            self.units[index].doing = skill;
        }
        skill.is_some()
    }

    /// How often everybody has thought until now.
    pub(super) fn turn(&self) -> usize {
        (self.now.as_millis() / THINK.as_millis()) as usize
    }

    /// Whether a skill that has no use of its own without a foe is one to keep up, and is not in effect.
    pub(super) fn has_to_renew(&self, index: usize, skill: &SimSkill) -> bool {
        let own = &self.units[index];
        let mut deeds = skill.deeds.iter();
        let is_there = if deeds.any(|deed| matches!(deed.what, Does::Summon(_))) {
            !own.renews(skill) && self.is_near_spirit_of(index, skill, own, range::SPIRIT)
        } else {
            self.has_long_enough(index, skill)
        };
        skill.is_kept_up && !is_there
    }

    /// Whether it has this skill in effect, and does not have to use it again yet.
    pub(super) fn has_long_enough(&self, index: usize, skill: &SimSkill) -> bool {
        let mut staying = self.units[index].staying.iter();
        let until = self.now + skill.renewed_before_end;
        staying.any(|it| it.skill == skill.data.id && it.until > until)
    }

    /// How many rituals somebody could use now of which no spirit is near.
    pub(super) fn missing_spirits(&self, index: usize) -> usize {
        let own = &self.units[index];
        let mut count = 0;
        for (slot, it) in own.skills.iter().enumerate() {
            let is_ritual = it.skill.kind == SkillKind::Ritual;
            let is_there = || self.is_near_spirit_of(index, &it.skill, own, range::SPIRIT);
            count += usize::from(is_ritual && own.is_ready(slot, self.now) && !is_there());
        }
        count
    }

    /// Whether a spirit that somebody made with this skill is still so near to somebody. To a hero that of an ally is as good: with the
    /// player using Signet of Spirits too, one did so 7 and 10 times in two recordings, and the player 39 times in the first.
    ///
    /// Of nature rituals any spirit counts, whoever made it, because a new one ends it: <https://wiki.guildwars.com/wiki/Spirit>. Recorded
    /// foes began 122 of 123 nature rituals only while no spirit of the same type was near.
    pub(super) fn is_near_spirit_of(
        &self,
        index: usize,
        skill: &SimSkill,
        whom: &Unit,
        range: f32,
    ) -> bool {
        let own = &self.units[index];
        let is_nature = is_nature_ritual(skill.data.id);
        let spirits = self.units.with(Mark::Spirit).map(|(_, unit)| unit);
        spirits.filter(|unit| unit.is_up()).any(|unit| {
            let state = unit.spirit.as_ref();
            state.is_some_and(|it| {
                let is_own = it.master == own.id();
                let is_as_good = is_nature || own.is_hero() && !unit.is_against(own);
                it.skill == skill.data.id && (is_own || is_as_good)
            }) && unit.distance_to(whom) <= range
        })
    }
}

impl Unit {
    /// Uses it although the last one is still there. https://wiki.guildwars.com/wiki/Life says so about heroes too, but it gave recorded
    /// parties 140 points 4,366 of 4,514 times, as after its whole 20 s. Used again as soon as it is ready, it would be 112.
    pub(super) fn renews(&self, skill: &SimSkill) -> bool {
        skill.is_renewed && self.is_foe()
    }
}
