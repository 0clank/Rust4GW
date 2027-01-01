//! Smoke canisters, which show Siege Turtles where to shoot: https://wiki.guildwars.com/wiki/Smoke_Canister

use std::time::Duration;

use gw_core::{AgentId, Position};

use super::World;
use super::fight::By;
use crate::fight::{Deed, Does, To};
use crate::scenario::SimSkill;
use crate::stuff::Tool;
use crate::unit::{Role, Unit};

fn is_smoke(unit: &Unit) -> bool {
    matches!(&unit.role, Role::Item { stuff } if stuff.tool == Some(Tool::SmokeCanister))
}

impl World {
    /// Whoever has a skill for it shoots at a canister in its reach whenever it can, whether or not a foe is there. With several canisters,
    /// it is up to chance which one. Both are guesses: the wiki only says that Siege Turtles "automatically aim at the spots where the
    /// canisters land", and that whoever takes only one has all of them shoot at the same spot.
    pub(super) fn shoot_at_smoke(&mut self) {
        let lie = self.units.iter().filter(|it| is_smoke(it));
        let lie: Vec<(AgentId, Position)> = lie.map(|it| (it.id(), it.agent.position)).collect();
        if lie.is_empty() {
            return;
        }
        for index in 0..self.units.len() {
            let unit = &self.units[index];
            let is_free = unit.is_summoned()
                && unit.is_up()
                && unit.cast.is_none()
                && unit.free_at <= self.now
                && unit.down_until <= self.now;
            let mut slots = unit.skills.iter();
            let slot = slots.position(|it| it.skill.at_smoke && it.ready_at <= self.now);
            let Some(slot) = slot.filter(|_| is_free) else {
                continue;
            };
            if unit.energy < unit.cost_of(slot) as f32 {
                continue;
            }
            let (at, range) = (unit.agent.position, unit.skills[slot].skill.range);
            let near = lie.iter().filter(|(_, it)| it.distance_to(at) <= range);
            let near: Vec<AgentId> = near.map(|(id, _)| *id).collect();
            let chosen = self.dice.roll() * near.len() as f32;
            if let Some(&canister) = near.get(chosen as usize) {
                self.units[index].stop();
                self.begin_cast(index, slot, canister);
            }
        }
    }

    /// It comes down where the canister lay when the skill began, also if somebody has taken it meanwhile.
    pub(super) fn shoot_to(&mut self, index: usize, at: Position, skill: &SimSkill) {
        let unit = &self.units[index];
        let away = unit.agent.position.distance_to(at);
        let flies = Duration::from_secs_f32(away / unit.shot_speed(Some(skill)));
        let later = Deed::new(Does::Later(flies, skill.deeds.clone()), To::Own);
        let by = By {
            index,
            cause: (skill.data.id, skill.kind),
            holder: None,
        };
        self.perform_all(by, None, at, &[later]);
    }
}
