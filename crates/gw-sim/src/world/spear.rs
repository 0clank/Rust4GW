//! The Spear of Archemorus: https://wiki.guildwars.com/wiki/Spear_of_Archemorus

use std::time::Duration;

use gw_core::{AgentId, Position, SkillId, range};

use super::World;
use super::fight::By;
use crate::fight::{Deed, Does, SkillKind, To};
use crate::ms;
use crate::stuff::{Stuff, Tool};
use crate::unit::{Role, Unit};

/// What the party has on while the player carries it, by how many have died near it since it was put down the last time. "Becomes more
/// powerful with each death that occurs within its range", https://wiki.guildwars.com/wiki/Boreas_Seabed, so each death is taken for a level.
pub(super) const LEVELS: [SkillId; 5] = [
    SkillId(966),
    SkillId(967),
    SkillId(968),
    SkillId(969),
    SkillId(970),
];
/// At the sixth level it has no effect that can be seen: https://wiki.guildwars.com/wiki/Spear_of_Archemorus_(skill)
const SUPREME: usize = LEVELS.len();
/// https://wiki.guildwars.com/wiki/Archemorus%27_Strike, which is what the sixth level does
const STRIKE: SkillId = SkillId(965);
const DAMAGE: [u32; SUPREME + 1] = [10, 25, 55, 115, 235, 300];
/// "The danger zone is approximately nearby range"
const DANGER_ZONE: f32 = range::exact::NEARBY;
/// The spirit of Archemorus comes out of it, and "shortly after" the damage. How long that is, is a guess.
const AFTER: Duration = ms(1_000);
/// A guess: as long as nearly everything that knocks down.
const KNOCKS_DOWN: Duration = ms(2_000);

fn level(charge: f32) -> usize {
    (charge as usize).min(SUPREME)
}

/// Its effect for whoever carries it.
pub(super) fn shown(charge: f32) -> Option<SkillId> {
    LEVELS.get(level(charge)).copied()
}

fn is_spear(stuff: &Stuff) -> bool {
    stuff.tool == Some(Tool::Spear)
}

impl World {
    /// Somebody has died there, of whatever side, also a minion or a spirit. It does not matter whether the spear is carried.
    pub(super) fn charge_spears(&mut self, at: Position) {
        let mut is_carried = false;
        for index in 0..self.units.len() {
            if self.units[index].agent.position.distance_to(at) > DANGER_ZONE {
                continue;
            }
            let unit = self.units.quietly(index);
            if let Some(spear) = unit.bundle.as_mut().filter(|it| is_spear(it)) {
                spear.charge += 1.0;
                is_carried = true;
            } else if let Role::Item { stuff } = &mut unit.role
                && is_spear(stuff)
            {
                stuff.charge += 1.0;
                self.spear_waits |= level(stuff.charge) == SUPREME;
            }
        }
        if is_carried {
            self.show_carried();
        }
    }

    /// What was in it comes out for the foes of `index` who are in its danger zone then.
    pub(super) fn strike_with_spear(&mut self, index: usize, at: Position, charge: f32) {
        let level = level(charge);
        let to = To::FoesAround {
            range: DANGER_ZONE,
            with_target: false,
            most: None,
        };
        let mut deeds = vec![Deed::new(Does::Damage(DAMAGE[level], None), to)];
        if level == SUPREME {
            deeds.push(Deed::new(Does::KnockDown(KNOCKS_DOWN), to));
        }
        let by = By {
            index,
            cause: (shown(charge).unwrap_or(STRIKE), SkillKind::Other),
            holder: None,
        };
        let later = Deed::new(Does::Later(AFTER, deeds), To::Own);
        self.perform_all(by, None, at, &[later]);
    }

    /// On the ground, a full one strikes by itself once a foe comes near: https://guildwiki.gamepedia.com/Spear_of_Archemorus_(effect)
    pub(super) fn tend_spears(&mut self) {
        if !self.spear_waits {
            return;
        }
        let full: Vec<(AgentId, Position)> = self.units.iter().filter_map(full_spear).collect();
        self.spear_waits = !full.is_empty();
        for (id, at) in full {
            let is_near = |foe: &Unit| {
                foe.is_hostile()
                    && foe.can_be_hurt()
                    && foe.agent.position.distance_to(at) <= DANGER_ZONE
            };
            if !self.units.iter().any(is_near) {
                continue;
            }
            let Some(index) = self.find(id) else {
                continue;
            };
            if let Role::Item { stuff } = &mut self.units[index].role {
                let charge = std::mem::take(&mut stuff.charge);
                self.strike_with_spear(0, at, charge);
            }
        }
    }
}

fn full_spear(unit: &Unit) -> Option<(AgentId, Position)> {
    match &unit.role {
        Role::Item { stuff } if is_spear(stuff) && level(stuff.charge) == SUPREME => {
            Some((unit.id(), unit.agent.position))
        }
        _ => None,
    }
}
