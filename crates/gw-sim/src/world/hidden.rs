//! Foes that are not there yet: those that hide until the party is near, and those that come after others of their group are dead.

use std::time::Duration;

use gw_core::{Position, range};

use super::World;
use super::contagion::{is_demon, is_plant};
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

/// It does nothing for so long after it came out, but can be hurt. 104 recorded humans, Naga, mantids, Kappa, Wardens and others began
/// with a skill for themselves or an ally, 90% of them 2.9 s after they were seen and later, and half of them before 3.4 s. The wiki has
/// no times: <https://wiki.guildwars.com/wiki/Popup>.
const COMING_OUT: Duration = ms(3_500);
/// The same for demons. Of 98 recorded Oni 90% began to walk or to use a skill 2 to 2.5 s after they were seen.
const DEMON_COMING_OUT: Duration = ms(2_500);
/// The same for plants, which turn to the others at once. 9 of 10 recorded Mountain Aloes began their first skill 2 to 2.5 s after they
/// were seen, 7 of these on the party.
const PLANT_COMING_OUT: Duration = ms(2_000);
/// After that it takes between these before it turns to somebody of the other side. Until then it can use skills for itself and its
/// allies: of 123 recorded ones that have one 104 began with it. The first deed of the others, 79 with those that have none, was after 5 s
/// in the middle and for 90% of them after 3.8 s and more, however close the party was and though it had attacked them for 3 s.
const TURNS_TO_OTHERS_AFTER: (Duration, Duration) = (ms(200), ms(2_800));
/// The same for demons, and how many of them turn to the others at once. Of 98 recorded Oni 59% began with a skill for themselves, 20%
/// with one on the party within 2.5 s after they were seen, and 20% with one on the party later, mostly up to 4 s after it.
const DEMON_TURNS_TO_OTHERS_AFTER: (Duration, Duration) = (ms(0), ms(2_000));
const DEMON_TURNS_AT_ONCE: f32 = 0.25;
/// So many of the other demons think of a skill for themselves before that.
const DEMON_THINKS_OF_ITSELF: f32 = 0.65;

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
            let (fights, comes_from_afar) = (foe.wave > 0, foe.comes_for.is_some());
            let id = self.new_id();
            let mut unit = Unit::foe(id, foe);
            let is_demon = is_demon(&unit);
            let (coming_out, turns_at_once, (least, most)) = if comes_from_afar {
                (Duration::ZERO, 1.0, (ms(0), ms(0)))
            } else if is_demon {
                let share = DEMON_TURNS_AT_ONCE;
                (DEMON_COMING_OUT, share, DEMON_TURNS_TO_OTHERS_AFTER)
            } else if is_plant(&unit) {
                (PLANT_COMING_OUT, 1.0, (ms(0), ms(0)))
            } else {
                (COMING_OUT, 0.0, TURNS_TO_OTHERS_AFTER)
            };
            unit.free_at = now + coming_out;
            if turns_at_once < 1.0 && self.dice.roll() >= turns_at_once {
                let waits = least + (most - least).mul_f32(self.dice.roll());
                unit.turns_to_others_at = unit.free_at + waits;
                if is_demon && self.dice.roll() >= DEMON_THINKS_OF_ITSELF {
                    unit.leaves_out_its_side();
                }
            }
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
        let place = |foe: &Foe| foe.comes_for.unwrap_or(foe.position);
        // Some hide around one that everybody sees
        let mut met = Vec::new();
        let hiding = self.hidden.iter().map(|it| &it.foe);
        let hiding = hiding.filter(|it| it.wave == 0);
        met.extend(hiding.filter(|it| is_met(place(it))).map(|it| it.group));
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
            0 => is_met(place(foe)) || foe.group.is_some() && met.contains(&foe.group),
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
