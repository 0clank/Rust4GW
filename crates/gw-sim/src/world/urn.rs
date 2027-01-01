//! The Urn of Saint Viktor: https://wiki.guildwars.com/wiki/Urn_of_Saint_Viktor

use gw_core::{ActiveEffect, SkillId, range};

use super::fight::By;
use super::{World, spear};
use crate::fight::{Deed, Does, SkillKind, To};
use crate::ms;
use crate::stuff::Tool;

/// What the party has on while the player carries it, by its level.
const LEVELS: [SkillId; 5] = [
    SkillId(1107),
    SkillId(1108),
    SkillId(1109),
    SkillId(1110),
    SkillId(1111),
];
/// Damage until the next level. In a recording of Arborstone the player had taken 30 to 104, 194 to 209, 260 to 308 and 338 to 424 points
/// before and after the hits that brought the four levels. The wiki has no number.
const EACH_LEVEL: f32 = 100.0;
/// https://wiki.guildwars.com/wiki/Shield_of_Saint_Viktor
const SHIELD: SkillId = SkillId(1106);
const ABSORBS: [u32; 5] = [80, 160, 240, 480, 1_280];
/// The wiki knows no end of it. Longer than any mission.
const LASTS: std::time::Duration = ms(100_000_000);

fn level(charge: f32) -> usize {
    ((charge / EACH_LEVEL) as usize).min(LEVELS.len() - 1)
}

impl World {
    /// Somebody has taken so much damage.
    pub(super) fn charge_urn(&mut self, index: usize, points: f32) {
        let bundle = self.units[index].bundle.as_mut();
        let Some(urn) = bundle.filter(|it| it.tool == Some(Tool::Urn)) else {
            return;
        };
        let before = level(urn.charge);
        urn.charge += points;
        if level(urn.charge) != before {
            self.show_carried();
        }
    }

    /// The whole party has the effect of the urn that the player carries, and nobody one without it. The same is assumed of the Spear of
    /// Archemorus.
    pub(super) fn show_carried(&mut self) {
        let began = self.now.saturating_sub(self.arrived_at);
        let bundle = self.units.first().and_then(|it| it.bundle.as_ref());
        let now = bundle.and_then(|it| match it.tool? {
            Tool::Urn => Some(LEVELS[level(it.charge)]),
            Tool::Spear => spear::shown(it.charge),
            Tool::Torch | Tool::FlameStaff | Tool::SmokeCanister => None,
        });
        for index in 0..self.party_size() {
            let effects = &mut self.units[index].effects;
            effects.retain(|it| !LEVELS.contains(&it.skill) && !spear::LEVELS.contains(&it.skill));
            effects.extend(now.map(|skill| ActiveEffect {
                skill,
                duration: None,
                began,
            }));
        }
    }

    /// Whoever lays it down shares its shield with the others there.
    pub(super) fn shield_from_urn(&mut self, index: usize, charge: f32) {
        let shares = Does::ShareShield {
            points: ABSORBS[level(charge)],
            lasts: LASTS,
        };
        let by = By {
            index,
            cause: (SHIELD, SkillKind::Other),
            holder: None,
        };
        let at = self.units[index].agent.position;
        let deed = Deed::new(shares, To::Allies(range::exact::AREA));
        self.perform_all(by, Some(index), at, &[deed]);
    }
}
