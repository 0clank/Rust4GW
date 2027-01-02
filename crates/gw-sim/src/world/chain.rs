//! Attacks with daggers: many of them only work after another one has hit the same target.
// https://wiki.guildwars.com/wiki/Dagger_attack

use std::time::Duration;

use gw_core::{AgentId, Strike};

use super::World;
use crate::fight::While;
use crate::scenario::SimSkill;
use crate::unit::Unit;

/// How long the last attack counts.
const LASTS: Duration = Duration::from_secs(15);

/// The last attack with daggers that has hit somebody, of each attacker by itself.
#[derive(Clone, Copy)]
pub(crate) struct Struck {
    pub by: AgentId,
    /// 1 for a lead attack, 2 for an off-hand attack and 3 for a dual attack.
    combo: u8,
    until: Duration,
}

/// The number of an attack in `combo_needed` of a skill. The game has these: Wild Strike, which follows a lead attack, has 2, Death
/// Blossom, which follows an off-hand attack, 4, and Moebius Strike, which follows a dual attack, 1.
fn needed(combo: u8) -> u32 {
    match combo {
        1 => 2,
        2 => 4,
        3 => 1,
        _ => 0,
    }
}

impl Unit {
    fn combo_of(&self, by: AgentId) -> u8 {
        let mut struck = self.struck.iter();
        struck.find(|it| it.by == by).map_or(0, |it| it.combo)
    }
}

impl World {
    /// Whether an attack or another skill fails because the one that has to come before it is missing, or the state of the target or
    /// of its user that it needs.
    pub(super) fn breaks_chain(&self, index: usize, skill: &SimSkill, target: usize) -> bool {
        let (own, foe) = (&self.units[index], &self.units[target]);
        let follows = skill.data.combo_needed & (1 | 2 | 4);
        let is_in_order = follows == 0 || follows & needed(foe.combo_of(own.id())) != 0;
        let needs_hex = skill.data.combo_needed & 16 != 0;
        !is_in_order
            || needs_hex && !self.holds(foe, While::Hexed)
            || skill.needs_down && !foe.agent.is_knocked_down()
            || !self.holds(own, skill.needs_own)
    }

    /// Whether it would take the place of an attack that another skill waits for and could follow now. Foes do not care: they used a lead
    /// attack 142 times on whom they had just used one, and an off-hand attack 121 times.
    pub(super) fn spoils_chain(&self, index: usize, skill: &SimSkill, target: usize) -> bool {
        let own = &self.units[index];
        let there = needed(self.units[target].combo_of(own.id()));
        let follows = |slot: usize| own.skills[slot].skill.data.combo_needed & there != 0;
        let mut slots = 0..own.skills.len();
        !own.is_foe()
            && skill.data.combo != 0
            && there != 0
            && skill.data.combo_needed & there == 0
            && slots.any(|slot| follows(slot) && own.is_ready(slot, self.now))
    }

    /// One that counts for the next has hit.
    pub(super) fn go_on_with_chain(&mut self, index: usize, skill: &SimSkill, target: usize) {
        let combo = skill.data.combo;
        if combo == 0 {
            return;
        }
        let struck = Struck {
            by: self.units[index].id(),
            combo,
            until: self.now + LASTS,
        };
        let foe = &mut self.units[target];
        foe.struck.retain(|it| it.by != struck.by);
        foe.struck.push(struck);
        // Only the player sees the own ones
        if index == 0 {
            foe.agent.last_strike = Strike::from_id(combo);
        }
    }

    /// Nothing can follow any more what was too long ago, or was done by somebody who has died since.
    pub(super) fn end_chains(&mut self, index: usize) {
        if self.units[index].struck.is_empty() {
            return;
        }
        let now = self.now;
        let is_up = |id| self.find(id).is_some_and(|it| self.units[it].is_up());
        let struck = self.units[index].struck.iter();
        let left = struck.filter(|it| it.until > now && is_up(it.by)).copied();
        let left: Vec<_> = left.collect();
        if left.len() == self.units[index].struck.len() {
            return;
        }
        let is_of_player = |it: &Struck| it.by == self.units[0].id();
        let is_shown = left.iter().any(is_of_player);
        let was_shown = self.units[index].struck.iter().any(is_of_player);
        let foe = &mut self.units[index];
        foe.struck = left;
        if was_shown && !is_shown {
            foe.agent.last_strike = None;
        }
    }
}
