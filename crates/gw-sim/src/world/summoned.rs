//! Allies from summoning stones: how they come, what they do and when they go.

use std::sync::Arc;

use gw_core::{Instance, SkillId, range};

use super::choose::Only;
use super::{Happened, World};
use crate::fight::When;
use crate::summons::Summons;
use crate::unit::{Doing, Role, Unit};

/// Without a foe it stays this close to its master, as minions do. Made up.
const FOLLOWS: f32 = 200.0;
/// Ground that does nothing to them.
// https://wiki.guildwars.com/wiki/Summoning_stone: "immune to the poisoned Swamp water in Kryta and Sulfurous Haze"
const HARMLESS: [SkillId; 2] = [SkillId(585), SkillId(1384)];

impl Unit {
    /// Called by an item. It is on the side of the party, but not in it.
    pub fn is_summoned(&self) -> bool {
        matches!(self.role, Role::Summoned { .. })
    }

    /// Of the party, a foe, or called by the player, and no spirit or minion of a hero.
    pub fn is_somebody(&self) -> bool {
        self.is_party() || self.is_foe() || self.is_summoned()
    }

    pub fn withstands_ground(&self, effect: SkillId) -> bool {
        self.is_summoned() && HARMLESS.contains(&effect)
    }
}

impl World {
    /// Why the player cannot use it now.
    pub(super) fn may_summon(&self, summons: &Summons) -> Result<(), &'static str> {
        let player = self.units.first().ok_or("there is no player")?;
        if self.map.instance != Instance::Explorable {
            return Err("allies can only be summoned in explorable areas");
        }
        let (sickness, _) = summons.sickness;
        if player.effects.iter().any(|it| it.skill == sickness) {
            return Err("the player has Summoning Sickness");
        }
        if self.units.iter().any(|it| it.is_summoned() && it.is_up()) {
            return Err("there is a summoned ally already");
        }
        match summons.only_below {
            Some(level) if player.agent.level >= level => {
                Err("the level of the player is too high")
            }
            _ => Ok(()),
        }
    }

    pub(super) fn call_allies(&mut self, summons: &Arc<Summons>) {
        let (sickness, time) = summons.sickness;
        self.affect(0, sickness, time);
        let own = &self.units[0];
        let (master, at, plane) = (own.id(), own.agent.position, own.agent.plane);
        let until = self.now + summons.lasts;
        for part in &summons.parts {
            let mut chosen = None;
            for _ in 0..part.count {
                let again = chosen.filter(|_| part.is_same);
                let place = again.unwrap_or_else(|| {
                    let place = self.dice.roll() * part.from.len() as f32;
                    place as usize
                });
                chosen = Some(place);
                let Some(ally) = part.from.get(place) else {
                    continue;
                };
                let id = self.new_id();
                let mut unit = Unit::summoned(id, at, ally, master, until);
                unit.agent.plane = plane;
                self.units.push(unit);
                self.happened(Happened::Summoned(id));
                if ally.counts_as_created {
                    self.react(0, self.units.len() - 1, When::Creates);
                }
            }
        }
    }

    /// Fights like a foe, for the party. Without a foe near it, it looks after itself and follows its master.
    pub(super) fn summoned_decision(&mut self, index: usize) {
        let unit = &self.units[index];
        let Role::Summoned { master, .. } = unit.role else {
            return;
        };
        let has_foe = |foe: &Unit| foe.can_be_hurt() && unit.may_fight(foe);
        if self.units.iter().any(has_foe) {
            let doing = self.foe_by_rules(index);
            if doing != Doing::Nothing {
                self.units[index].doing = doing;
                return;
            }
        }
        if self.units[index].is_busy(self.now) {
            return;
        }
        self.units[index].aim = None;
        let near = |unit: &Unit, range: f32, at: gw_core::Position| {
            unit.agent.position.distance_to(at) <= range
        };
        let at = self.units[index].agent.position;
        let wish = self.wished_skill(index, None, Only::All, |unit, range| near(unit, range, at));
        let unit = &self.units[index];
        let master = self.find(master).map(|it| &self.units[it]);
        let doing = wish.unwrap_or(match master {
            Some(master) if master.distance_to(unit) > FOLLOWS => {
                Doing::Walk(master.agent.position)
            }
            _ => Doing::Nothing,
        });
        self.units[index].doing = doing;
    }

    /// Their time is over.
    pub(super) fn end_summoned(&mut self) {
        let now = self.now;
        self.units
            .retain(|unit| !matches!(unit.role, Role::Summoned { until, .. } if until <= now));
    }
}

impl Unit {
    /// Whether a summoned ally attacks this one: whoever fights the party, and others that come near, as minions do.
    pub fn may_fight(&self, other: &Self) -> bool {
        let away = other.distance_to(self);
        self.is_against(other)
            && !other.is_unseen()
            && (away <= range::EARSHOT || other.is_fought() && away <= range::SPIRIT)
    }
}
