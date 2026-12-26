//! Foes that are not there yet: those that hide until the party is near, and those that come after others of their group are dead.

use std::time::Duration;

use gw_core::{Position, range};

use super::World;
use super::contagion::is_human;
use super::units::Mark;
use crate::ms;
use crate::scenario::Foe;
use crate::unit::{Role, Unit};

/// A hidden foe comes out when somebody of the party is this close. The wiki says when they enter the aggro range:
/// https://wiki.guildwars.com/wiki/Popup. Recorded ones came out 143 to 1,601 from the player.
const COMES_OUT: f32 = range::exact::EARSHOT;
/// Those of one group begin to come out together after up to the first time, and each of them after up to the second one more. Of 214
/// recorded ones that came out near the party somebody had been that close for 1.6 s in the middle, and for 2.5 s in 10%. Others of the
/// group came up to 1.4 s after the first in 90%. The wiki does not know it.
const COMES_OUT_AFTER: (Duration, Duration) = (ms(1_600), ms(1_300));
/// From the death of the last one to the next wave. 21 recorded mantids of Sunqua Vale came after 0.5 to 1.9 s, and three after 3 to 4 s.
const NEXT_WAVE: Duration = ms(1_500);

/// It does nothing for so long after it came out, but can be hurt. Of 98 recorded Oni 90% began to walk or to use a skill 2 to 2.5 s after
/// they were seen and 3 of 14 mantids did so after 2 to 2.2 s, but 90% of 83 humans after more than 2.9 s.
const COMING_OUT: Duration = ms(2_500);
/// Humans come down on ropes, https://wiki.guildwars.com/wiki/Popup.
const COMING_DOWN: Duration = ms(3_500);

pub(super) struct Hidden {
    foe: Foe,
    /// When it comes, once that is known.
    at: Option<Duration>,
}

impl World {
    /// How many foes nobody has met yet, because they hide or wait for the death of others.
    pub fn hidden_foes(&self) -> usize {
        self.hidden.len()
    }

    pub(super) fn hide(&mut self, foe: Foe) {
        self.hidden.push(Hidden { foe, at: None });
    }

    pub(super) fn show_hidden(&mut self) {
        if self.hidden.is_empty() {
            return;
        }
        let now = self.now;
        let mut groups: Vec<(Option<u32>, Duration)> = Vec::new();
        for (index, is_due) in self.those_due().into_iter().enumerate() {
            let hidden = &self.hidden[index];
            if !is_due || hidden.at.is_some() {
                continue;
            }
            let (wave, group) = (hidden.foe.wave, hidden.foe.group);
            let waits = if wave > 0 {
                NEXT_WAVE
            } else {
                let known = groups
                    .iter()
                    .find(|(of, _)| group.is_some() && *of == group);
                let (all, each) = COMES_OUT_AFTER;
                let together = match known {
                    Some((_, together)) => *together,
                    None => all.mul_f32(self.dice.roll()),
                };
                groups.push((group, together));
                together + each.mul_f32(self.dice.roll())
            };
            self.hidden[index].at = Some(now + waits);
        }
        let is_there = |it: &mut Hidden| it.at.is_some_and(|at| at <= now);
        let there: Vec<Hidden> = self.hidden.extract_if(.., is_there).collect();
        for Hidden { foe, .. } in there {
            let fights = foe.wave > 0;
            let id = self.new_id();
            let mut unit = Unit::foe(id, foe);
            unit.free_at = now
                + if is_human(&unit) {
                    COMING_DOWN
                } else {
                    COMING_OUT
                };
            self.units.push(unit);
            // Whoever has killed the others is still near
            if fights {
                self.wake(self.units.len() - 1, 0);
            }
        }
    }

    /// Of each foe that hides, whether it comes now or soon.
    fn those_due(&self) -> Vec<bool> {
        let party = self.units.party().filter(|it| it.is_up());
        let party: Vec<Position> = party.map(|it| it.agent.position).collect();
        let is_met = |at: Position| party.iter().any(|it| it.distance_to(at) <= COMES_OUT);
        // All of them are this close to the first one
        let first = party.first().copied().unwrap_or_default();
        let spread = party.iter().map(|it| it.distance_to(first));
        let far = spread.fold(0.0, f32::max) + COMES_OUT;
        // Some hide around one that everybody sees
        let mut met = Vec::new();
        let hiding = self.hidden.iter().map(|it| &it.foe);
        let hiding = hiding.filter(|it| it.wave == 0);
        met.extend(hiding.filter(|it| is_met(it.position)).map(|it| it.group));
        let hiding = self.hidden.iter().map(|it| &it.foe);
        let hiding = hiding.filter(|it| it.wave == 0);
        let groups: Vec<_> = hiding.filter_map(|it| it.group).collect();
        let near = self.units.near(first, far).map(|(_, unit)| unit);
        for unit in near.filter(|it| it.is_up()) {
            if let Some(group) = unit.group()
                && groups.contains(&group)
                && is_met(unit.agent.position)
            {
                met.push(Some(group));
            }
        }
        let is_due = |foe: &Foe| match foe.wave {
            0 => is_met(foe.position) || foe.group.is_some() && met.contains(&foe.group),
            _ => !self.has_foe_before(foe),
        };
        self.hidden.iter().map(|it| is_due(&it.foe)).collect()
    }

    /// Whether somebody of an earlier wave of its group is still alive or has not come yet.
    fn has_foe_before(&self, foe: &Foe) -> bool {
        let is_before = |other: &Foe| {
            other.group.is_some() && other.group == foe.group && other.wave < foe.wave
        };
        let mut foes = self.units.with(Mark::LivingFoe);
        self.hidden.iter().any(|it| is_before(&it.foe))
            || foes.any(|(_, unit)| {
                unit.is_up() && matches!(&unit.role, Role::Foe { kind, .. } if is_before(kind))
            })
    }
}
