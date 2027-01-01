//! The Spear of Archemorus: https://wiki.guildwars.com/wiki/Spear_of_Archemorus

use std::time::Duration;

use gw_core::{ModelId, Position, SkillId, range};

use super::World;
use super::fight::By;
use crate::fight::{Against, Deed, Does, SkillKind, To};
use crate::ms;
use crate::stuff::{Stuff, Tool};
use crate::unit::{Role, Unit};

/// What the party has on while the player carries it, by how many have died near it since it was put down the last time. "Becomes more
/// powerful with each death that occurs within its range", https://wiki.guildwars.com/wiki/Boreas_Seabed.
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
/// "From 450 at level 1 to 1,900 at level 5": https://wiki.guildwars.com/wiki/Zhu_Hanuku. The levels between are a guess, and the sixth is
/// taken for the fifth.
const ZHU_HANUKU: ModelId = ModelId(3148);
const DAMAGE_TO_HIM: [u32; SUPREME + 1] = [450, 812, 1_175, 1_537, 1_900, 1_900];
/// "The danger zone is approximately nearby range"
const DANGER_ZONE: f32 = range::exact::NEARBY;
/// In a recording of Boreas Seabed the levels came with the 2nd, 4th, 6th and 8th death within 873 of it, and those from 1,028 on did not
/// count. The dead were foes, minions, and one spirit before anybody had taken it. By the official wiki it would be the danger zone, and by
/// https://guildwars.fandom.com/wiki/Spear_of_Archemorus "about the size of the aggro circle".
const CHARGED_FROM: f32 = range::exact::EARSHOT;
const DEATHS_EACH: f32 = 2.0;
/// "If your party lingers near it after the cutscene without picking it up, it strikes at intervals". How long they are is a guess: the
/// party of the recording had it 11.4 s after the cutscene, and nothing had happened until then.
const LINGERS: Duration = ms(30_000);
/// The spirit of Archemorus comes out of it, and "shortly after" the damage. How long that is, is a guess.
const AFTER: Duration = ms(1_000);
/// A guess: as long as nearly everything that knocks down.
const KNOCKS_DOWN: Duration = ms(2_000);

fn level(charge: f32) -> usize {
    ((charge / DEATHS_EACH) as usize).min(SUPREME)
}

/// Its effect for whoever takes it up.
pub(super) fn shown(charge: f32) -> Option<SkillId> {
    LEVELS.get(level(charge)).copied()
}

fn is_spear(stuff: &Stuff) -> bool {
    stuff.tool == Some(Tool::Spear)
}

impl World {
    /// Somebody has died there, of whatever side, also a minion or a spirit. It does not matter whether the spear is carried.
    pub(super) fn charge_spears(&mut self, at: Position) {
        let mut is_stronger = false;
        for index in 0..self.units.len() {
            if self.units[index].agent.position.distance_to(at) > CHARGED_FROM {
                continue;
            }
            let unit = self.units.quietly(index);
            if let Some(spear) = unit.bundle.as_mut().filter(|it| is_spear(it)) {
                let before = level(spear.charge);
                spear.charge += 1.0;
                let now = level(spear.charge);
                // In a recording the effect of the fifth level stayed, however many died after it
                is_stronger = now != before && now != SUPREME;
            } else if let Role::Item { stuff } = &mut unit.role
                && is_spear(stuff)
            {
                stuff.charge += 1.0;
                self.spear_waits |= level(stuff.charge) == SUPREME;
            }
        }
        if is_stronger {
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
        let damage = |points| Deed::new(Does::Damage(points, None), to);
        let mut deeds = vec![
            damage(DAMAGE[level]).against([Against::OtherThan(ZHU_HANUKU)]),
            damage(DAMAGE_TO_HIM[level]).against([Against::Model(ZHU_HANUKU)]),
        ];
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

    /// As long as nobody has had it, it strikes the party and its allies instead.
    // https://wiki.guildwars.com/wiki/Archemorus%27_Strike
    fn strike_party(&mut self, at: Position) {
        let struck = [
            Deed::new(Does::Damage(DAMAGE[SUPREME], None), To::Target),
            Deed::new(Does::KnockDown(KNOCKS_DOWN), To::Target),
        ];
        for index in 0..self.units.len() {
            if is_in_danger(&self.units[index], at, false) {
                let by = By {
                    index,
                    cause: (STRIKE, SkillKind::Other),
                    holder: None,
                };
                self.perform_all(by, Some(index), at, &struck);
            }
        }
    }

    /// A step of the mission lets the player take this thing from now on.
    pub(super) fn can_be_taken(&mut self, thing: &str) {
        let is_it = |unit: &Unit| match &unit.role {
            Role::Item { stuff } => stuff.strikes_party && stuff.name.as_deref() == Some(thing),
            _ => false,
        };
        if self.units.iter().any(is_it) {
            self.spear_strikes_at = Some(self.now + LINGERS);
        }
    }

    /// On the ground, a full one strikes by itself once a foe comes near: https://guildwiki.gamepedia.com/Spear_of_Archemorus_(effect)
    pub(super) fn tend_spears(&mut self) {
        let has_lingered = self.spear_strikes_at.is_some_and(|at| at <= self.now);
        if !self.spear_waits && !has_lingered {
            return;
        }
        let all = self.units.iter().filter_map(|unit| match &unit.role {
            Role::Item { stuff } if is_spear(stuff) => {
                let is_full = level(stuff.charge) == SUPREME;
                let strikes = is_full || has_lingered && stuff.strikes_party;
                strikes.then_some((unit.id(), unit.agent.position, stuff.strikes_party, is_full))
            }
            _ => None,
        });
        let all: Vec<_> = all.collect();
        self.spear_waits = all.iter().any(|(.., is_full)| *is_full);
        if has_lingered {
            let is_still_there = all.iter().any(|(_, _, strikes_party, _)| *strikes_party);
            self.spear_strikes_at = is_still_there.then(|| self.now + LINGERS);
        }
        for (id, at, strikes_party, _) in all {
            let is_near = |unit: &Unit| is_in_danger(unit, at, !strikes_party);
            if !self.units.iter().any(is_near) {
                continue;
            }
            let Some(index) = self.find(id) else {
                continue;
            };
            let Role::Item { stuff } = &mut self.units[index].role else {
                continue;
            };
            let charge = std::mem::take(&mut stuff.charge);
            match strikes_party {
                true => self.strike_party(at),
                false => self.strike_with_spear(0, at, charge),
            }
        }
    }
}

fn is_in_danger(unit: &Unit, at: Position, is_hostile: bool) -> bool {
    unit.is_hostile() == is_hostile
        && unit.can_be_hurt()
        && unit.agent.position.distance_to(at) <= DANGER_ZONE
}
