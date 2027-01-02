//! Which skill does what in a fight, for whoever wants to know afterwards what a build was good for.

use std::collections::BTreeMap;
use std::time::Duration;

use gw_core::{AgentId, SkillId};

use super::{Who, World, who};
use crate::fight::{Condition, Gives, SkillKind, Staying};
use crate::unit::Unit;

/// Points by who has lost or got them and its side, by whom they come, and with which skill.
pub(super) type Shares = BTreeMap<(AgentId, Who, AgentId, SkillId), f32>;

/// What arrows gave, and to the party also as energy.
#[derive(Default)]
pub(super) struct Got {
    health: Shares,
    energy: Shares,
}

/// What somebody has lost or got bit by bit since the start, by one skill of somebody.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ByArrows {
    pub target: AgentId,
    pub who: Who,
    /// The target itself, if it comes back without a skill.
    pub by: AgentId,
    /// 0 if it is not from a skill.
    pub skill: SkillId,
    pub points: f32,
}

/// Something that somebody has on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HasOn {
    pub on: AgentId,
    /// Whoever has left it there, or the spirit that gives it.
    pub by: AgentId,
    pub skill: SkillId,
    /// Then the skill is only what has brought it.
    pub condition: Option<Condition>,
}

/// A skill on the bar of a member of the party at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnBar {
    pub skill: SkillId,
    /// It is recharging until then, if that is later than now.
    pub ready_at: Duration,
    /// There is enough energy and adrenaline for it.
    pub is_paid: bool,
}

fn all(shares: &Shares) -> impl Iterator<Item = ByArrows> {
    let all = shares.iter();
    all.map(|(&(target, who, by, skill), &points)| ByArrows {
        target,
        who,
        by,
        skill,
        points,
    })
}

impl World {
    /// Who has called this spirit or ally or raised this minion, and with which skill.
    pub fn made_by(&self, id: AgentId) -> Option<(AgentId, SkillId)> {
        let unit = self.units.iter().find(|unit| unit.id() == id)?;
        let spirit = unit.spirit.as_ref().map(|it| (it.master, it.skill));
        let minion = unit.minion.as_ref().map(|it| (it.master, it.skill));
        let called = unit.called_by().map(|it| (it.master, it.skill));
        spirit.or(minion).or(called)
    }

    /// Health that is lost to arrows is not in the log, because it goes bit by bit.
    pub fn lost_to_arrows(&self) -> impl Iterator<Item = ByArrows> {
        all(&self.lost_to_arrows)
    }

    /// Health that came back by arrows. What only made others weaker is not in it.
    pub fn healed_by_arrows(&self) -> impl Iterator<Item = ByArrows> {
        all(&self.got_by_arrows.health)
    }

    /// Energy that the party got by arrows.
    pub fn energised_by_arrows(&self) -> impl Iterator<Item = ByArrows> {
        all(&self.got_by_arrows.energy)
    }

    /// The foes that have noticed somebody and are alive.
    pub fn awake_foes(&self) -> impl Iterator<Item = AgentId> {
        let foes = self.units.iter().filter(|unit| unit.is_awake_foe());
        foes.map(Unit::id)
    }

    /// Everything that the party and foes who are awake have on, also from spirits that protect the party.
    pub fn all_on(&self) -> Vec<HasOn> {
        let mut all = Vec::new();
        for (index, unit) in self.units.iter().enumerate() {
            let is_party = unit.is_party() && unit.is_up();
            if !is_party && !unit.is_awake_foe() {
                continue;
            }
            let on = unit.id();
            all.extend(unit.staying.iter().map(|it| HasOn {
                on,
                by: it.by,
                skill: it.skill,
                condition: it.stay.condition,
            }));
            let guards = is_party.then(|| self.guards_of(index));
            all.extend(guards.into_iter().flatten().map(|(by, skill)| HasOn {
                on,
                by,
                skill,
                condition: None,
            }));
        }
        all
    }

    /// The skills of a member of the party, in their order. Nobody else has any here, and neither has a dead one.
    pub fn bar_of(&self, id: AgentId) -> Vec<OnBar> {
        let unit = self.find(id).map(|index| &self.units[index]);
        let Some(unit) = unit.filter(|it| it.is_party() && it.is_up()) else {
            return Vec::new();
        };
        let slots = unit.skills.iter().enumerate();
        let slots = slots.map(|(place, slot)| OnBar {
            skill: slot.skill.data.id,
            ready_at: slot.ready_at,
            is_paid: unit.can_pay(place),
        });
        slots.collect()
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
        let (id, side) = (unit.id(), who(unit));
        for (it, pips) in parts.into_iter().filter(|(_, pips)| *pips > 0.0) {
            let lost = self.lost_to_arrows.entry((id, side, it.by, it.skill));
            *lost.or_default() += points * pips / all;
        }
    }

    /// The same for so many points of health and of energy that it got. `own` are the arrows that it has without a skill.
    pub(super) fn note_what_arrows_gave(
        &mut self,
        index: usize,
        (health, energy): (f32, f32),
        own: (f32, f32),
    ) {
        let unit = &self.units[index];
        let (id, side) = (unit.id(), who(unit));
        let got = &mut self.got_by_arrows;
        if !unit.has_arrows_on() {
            let energy = if unit.is_party() { energy } else { 0.0 };
            let all = [
                (&mut got.health, health, own.0),
                (&mut got.energy, energy, own.1),
            ];
            for (shares, points, own) in all {
                if points > 0.0 && own > 0.0 {
                    let all = shares.entry((id, side, id, SkillId(0))).or_default();
                    // Rounded as if there were more parts
                    *all += own * (points / own);
                }
            }
            return;
        }
        let is_bad = |it: &Staying| it.kind == SkillKind::Hex || it.stay.condition.is_some();
        let suffers = unit.staying.iter().filter(|it| is_bad(it)).count() as f32;
        let share = |points: f32, own: f32, pips: &dyn Fn(Gives) -> f32| {
            let of_skills = unit.staying.iter().map(|it| {
                let pips: f32 = unit.given_by(it).map(pips).sum();
                (it.by, it.skill, pips)
            });
            let parts = of_skills.chain([(id, SkillId(0), own)]);
            let mut parts: Vec<_> = parts.filter(|(.., pips)| *pips > 0.0).collect();
            let all: f32 = parts.iter().map(|(.., pips)| pips).sum();
            parts.iter_mut().for_each(|it| it.2 *= points / all);
            parts
        };
        let healed = (health > 0.0).then(|| {
            share(health, own.0, &|gives| match gives {
                Gives::HealthPips(pips) => pips,
                Gives::PipsForSuffering { health, .. } => health * suffers,
                _ => 0.0,
            })
        });
        let energised = (energy > 0.0 && unit.is_party()).then(|| {
            share(energy, own.1, &|gives| match gives {
                Gives::EnergyPips(pips) => pips,
                Gives::PipsForSuffering { energy, .. } => energy * suffers,
                _ => 0.0,
            })
        });
        let all = [(&mut got.health, healed), (&mut got.energy, energised)];
        for (shares, parts) in all {
            for (by, skill, points) in parts.into_iter().flatten() {
                *shares.entry((id, side, by, skill)).or_default() += points;
            }
        }
    }
}
