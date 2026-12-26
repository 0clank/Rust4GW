//! Which skill does what in a fight, for whoever wants to know afterwards what a build was good for.

use std::collections::BTreeMap;

use gw_core::{AgentId, SkillId};

use super::{Who, World, who};
use crate::fight::{Condition, Gives, SkillKind, Staying};

/// The points that arrows took from somebody of a side, by who had left the condition or the hex, and with which skill.
pub(super) type Worn = BTreeMap<(Who, AgentId, SkillId), f32>;

impl World {
    /// Who has called this spirit or raised this minion, and with which skill.
    pub fn made_by(&self, id: AgentId) -> Option<(AgentId, SkillId)> {
        let unit = self.units.iter().find(|unit| unit.id() == id)?;
        let spirit = unit.spirit.as_ref().map(|it| (it.master, it.skill));
        spirit.or(unit.minion.as_ref().map(|it| (it.master, it.skill)))
    }

    /// Health that is lost to arrows is not in the log, because it goes bit by bit.
    pub fn lost_to_arrows(&self) -> impl Iterator<Item = (Who, AgentId, SkillId, f32)> {
        let all = self.lost_to_arrows.iter();
        all.map(|(&(who, by, skill), &points)| (who, by, skill, points))
    }

    /// Everybody who is hurt by this is hurt by this skill.
    pub(super) fn because_of<T>(&mut self, skill: SkillId, does: impl FnOnce(&mut Self) -> T) -> T {
        let before = std::mem::replace(&mut self.because, skill);
        let done = does(self);
        self.because = before;
        done
    }

    /// Arrows took so many points, and everything that it has on has its part in them.
    pub(super) fn note_arrows(&mut self, index: usize, points: f32) {
        let unit = &self.units[index];
        let is_bad = |it: &Staying| it.kind == SkillKind::Hex || it.stay.condition.is_some();
        let suffers = unit.staying.iter().filter(|it| is_bad(it)).count() as f32;
        let pips = |it: &Staying| {
            let given = it.stay.gives.iter().map(|gives| match gives {
                Gives::HealthPips(pips) => *pips,
                Gives::PipsForSuffering { health, .. } => health * suffers,
                _ => 0.0,
            });
            let all = given.sum::<f32>() + it.stay.condition.map_or(0.0, Condition::pips);
            (-all).max(0.0)
        };
        let parts: Vec<_> = unit.staying.iter().map(|it| (it, pips(it))).collect();
        let all: f32 = parts.iter().map(|(_, pips)| pips).sum();
        let side = who(unit);
        for (it, pips) in parts.into_iter().filter(|(_, pips)| *pips > 0.0) {
            let lost = self.lost_to_arrows.entry((side, it.by, it.skill));
            *lost.or_default() += points * pips / all;
        }
    }
}
