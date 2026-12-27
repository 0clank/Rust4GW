//! Heroes and foes run out of places that a skill damages again and again.
// https://wiki.guildwars.com/wiki/Scatter

use std::f32::consts::FRAC_PI_2;
use std::time::Duration;

use gw_core::{AgentId, Position, SkillId, math, range};

use super::fight::full_seconds;
use super::units::Mark;
use super::{THINK, World};
use crate::fight::{Deed, Does, To, When};
use crate::ms;
use crate::unit::{Doing, Unit};

/// Foes run when they were hit so often by the same skill of the same one within this time, in normal and in hard mode. The wiki
/// says that they do it sooner in hard mode, but no numbers. Players wrote of more than 2 hits within 3 seconds, which is taken for
/// normal mode, and the one for hard mode is made up.
const WITHIN: Duration = ms(3_000);
const HITS: usize = 3;
const HITS_IN_HARD_MODE: usize = 2;
/// Heroes do it equally in both modes. In recordings they stood 28 times in Breath of Fire or Churning Earth. 10 of them left, and
/// that fits a chance of 1 in 11 for each hit.
const CHANCE_OF_HERO: f32 = 1.0 / 11.0;
/// So far behind the edge they go. With it they run about as far as the recorded heroes, which ran 170 to 470.
const BEHIND_EDGE: (f32, f32) = (50.0, 250.0);
/// They give up after this time, as when something is in the way. Made up.
const LONGEST: Duration = ms(3_000);
/// Double Dragon, Glimmering Mark and Wastrel's Demise do damage every second, and nobody runs from them.
const NOBODY_FLEES: [SkillId; 3] = [SkillId(1091), SkillId(227), SkillId(1335)];
/// A hero that does nothing or only attacks steps back from a foe this close to it, and goes so far. The wiki only tells about
/// heroes that avoid combat, which do it "as needed": https://wiki.guildwars.com/wiki/Hero. In recordings those that guard the player
/// went 280 to 300 in a second, whatever the foe was. On sixteen maps 15 to 22% of 6,900 did so within a second, no matter whether
/// the foe touched them, and 2% of 4,300 with one at 250 to 330.
const STEPS_BACK: f32 = 300.0;
/// This part of the steps is shorter, at least so far. Of 1,463 recorded ones 10% went 150, 25% went 210, and half 280 to 300.
const SHORT_STEPS: f32 = 0.35;
const SHORTEST_STEP: f32 = 100.0;
const COMES_CLOSE: f32 = 250.0;
/// How often in a second, while it uses no skill.
const STEPS: f32 = 1.15;
/// Which part of these steps goes straight away from the foe, and which at a right angle to that. The others go anywhere in between, to
/// both sides. So did 750 steps on eleven maps. The wiki has nothing about it.
const STEPS_STRAIGHT: f32 = 0.2;
const STEPS_ASIDE: f32 = 0.22;
/// Where they look for a way out, from straight away from the middle.
const WAYS: [f32; 8] = [0.0, 45.0, -45.0, 90.0, -90.0, 135.0, -135.0, 180.0];

#[derive(Clone, Copy)]
pub(crate) struct Flight {
    to: Position,
    until: Duration,
    is_over: bool,
}

/// A place in which a skill does damage.
#[derive(Clone, Copy)]
struct Area {
    middle: Position,
    range: f32,
}

impl Area {
    fn has(self, at: Position) -> bool {
        self.middle.distance_to(at) <= self.range
    }
}

/// How far these deeds do damage around their place.
fn damages_around(deeds: &[Deed]) -> Option<f32> {
    let ranges = deeds.iter().filter_map(|deed| match (deed.to, &deed.what) {
        (
            To::FoesAround { range, .. }
            | To::FoesNear { range, .. }
            | To::OthersNear(range)
            | To::FoesAroundHolder { range, .. },
            Does::Damage(..),
        ) => Some(range),
        _ => None,
    });
    ranges.reduce(f32::max)
}

impl Unit {
    /// It runs out of such a place right now.
    pub fn flees(&self) -> bool {
        self.flight.is_some_and(|flight| !flight.is_over)
    }
}

impl World {
    /// Something that `holder` has on does what it does every second.
    pub(super) fn feel_each_second(&mut self, holder: usize) {
        let unit = &self.units[holder];
        let now = self.now;
        let due = unit.staying.iter();
        let due = due.filter(|it| full_seconds(it, now).is_some());
        let felt = due.filter_map(|it| {
            let deeds = it.stay.on.iter();
            let deeds = deeds.filter(|(when, _)| *when == When::EachSecond);
            let deeds: Vec<_> = deeds.map(|(_, deed)| deed.clone()).collect();
            Some((it.skill, it.by, damages_around(&deeds)?))
        });
        let felt: Vec<_> = felt.collect();
        let middle = unit.agent.position;
        for (skill, by, range) in felt {
            self.feel(skill, by, Area { middle, range }, Some(holder));
        }
    }

    /// Something that began before does damage at a place.
    pub(super) fn feel_at(&mut self, skill: SkillId, by: AgentId, at: Position, deeds: &[Deed]) {
        if let Some(range) = damages_around(deeds) {
            self.feel(skill, by, Area { middle: at, range }, None);
        }
    }

    /// Counts the hit for everybody in it, and whoever has enough runs. The foes in it run together.
    fn feel(&mut self, skill: SkillId, by: AgentId, area: Area, holder: Option<usize>) {
        if NOBODY_FLEES.contains(&skill) {
            return;
        }
        let Some(maker) = self.find(by) else {
            return;
        };
        let (now, side) = (self.now, self.units[maker].side);
        let most = match self.hard_mode {
            true => HITS_IN_HARD_MODE,
            false => HITS,
        };
        let is_in = |unit: &Unit| {
            unit.is_up()
                && unit.fighter.is_some()
                && (unit.is_foe() || unit.is_hero())
                && unit.side.is_against(side)
                && area.has(unit.agent.position)
        };
        let all = 0..self.units.len();
        // Nobody can run from what it has on itself
        let inside = all.filter(|&it| Some(it) != holder && is_in(&self.units[it]));
        let inside: Vec<_> = inside.collect();
        let mut has_enough = false;
        for &index in &inside {
            let hits = &mut self.units[index].area_hits;
            hits.retain(|(_, _, at)| now - *at <= WITHIN);
            hits.push((skill, by, now));
            let count = hits.iter().filter(|it| (it.0, it.1) == (skill, by)).count();
            has_enough |= self.units[index].is_foe() && count >= most;
        }
        for index in inside {
            let unit = &self.units[index];
            let runs = if unit.is_foe() {
                has_enough
            } else {
                self.dice.roll() < CHANCE_OF_HERO
            };
            let unit = &self.units[index];
            if runs && !unit.never_moves() && !unit.flees() {
                self.flee(index, area);
            }
        }
    }

    fn flee(&mut self, index: usize, area: Area) {
        let at = self.units[index].agent.position;
        let (x, y) = (at.x - area.middle.x, at.y - area.middle.y);
        let away = if math::hypot(x, y) < 1.0 {
            self.dice.roll() * std::f32::consts::TAU
        } else {
            math::atan2(y, x)
        };
        let (least, most) = BEHIND_EDGE;
        let far = area.range + least + (most - least) * self.dice.roll();
        let others = self.areas_against(index);
        let places = WAYS.map(|turn| area.middle.towards(away + turn.to_radians(), far));
        let free = places
            .into_iter()
            .find(|place| !others.iter().any(|other| other.has(*place)));
        let unit = &mut self.units[index];
        unit.flight = Some(Flight {
            to: free.unwrap_or(places[0]),
            until: self.now + LONGEST,
            is_over: false,
        });
        // Recorded heroes ended their skill first, and the wiki says that foes stop everything
        if unit.is_foe() {
            unit.stop();
        }
    }

    /// A hero goes away from a foe that has come close to it.
    pub(super) fn steps_back(&mut self, index: usize) {
        let own = &self.units[index];
        if !own.is_hero() || own.fighter.is_none() || own.reach <= range::NEARBY || own.flees() {
            return;
        }
        let foes = self.units.with(Mark::AwakeFoe).map(|(_, it)| it);
        let foes = foes.filter(|it| it.is_awake_foe() && it.fights(own));
        let nearest = foes
            .map(|it| (it.distance_to(own), it.agent.position))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((away, from)) = nearest else {
            return;
        };
        if away > COMES_CLOSE || self.dice.roll() >= STEPS * THINK.as_secs_f32() {
            return;
        }
        let kind = self.dice.roll();
        let aside = if kind < STEPS_STRAIGHT {
            0.0
        } else if kind < STEPS_STRAIGHT + STEPS_ASIDE {
            FRAC_PI_2
        } else {
            self.dice.roll() * FRAC_PI_2
        };
        let side = if self.dice.roll() < 0.5 { -1.0 } else { 1.0 };
        let far = match self.comes_true(SHORT_STEPS) {
            true => SHORTEST_STEP + (STEPS_BACK - SHORTEST_STEP) * self.dice.roll(),
            false => STEPS_BACK,
        };
        let unit = &mut self.units[index];
        let at = unit.agent.position;
        let way = math::atan2(at.y - from.y, at.x - from.x) + side * aside;
        unit.flight = Some(Flight {
            to: at.towards(way, far),
            until: self.now + Duration::from_secs_f32(far / unit.speed_now().max(1.0)),
            is_over: false,
        });
    }

    /// Where it is still running to.
    pub(super) fn flight(&mut self, index: usize) -> Option<Doing> {
        let now = self.now;
        let flight = self.units[index].flight?;
        if flight.is_over {
            if self.areas_against(index).is_empty() {
                self.units[index].flight = None;
            }
            return None;
        }
        let unit = &mut self.units[index];
        if unit.agent.position.distance_to(flight.to) <= 10.0 || now >= flight.until {
            unit.flight = Some(Flight {
                is_over: true,
                ..flight
            });
            return None;
        }
        Some(Doing::Walk(flight.to))
    }

    /// A hero that has run out of such a place does not walk back into one. No recorded one did.
    pub(super) fn stays_out(&self, index: usize, doing: Doing) -> bool {
        let Doing::Walk(to) = doing else {
            return false;
        };
        self.units[index].flight.is_some()
            && self.areas_against(index).iter().any(|area| area.has(to))
    }

    /// Where skills of the other side will still do damage.
    fn areas_against(&self, index: usize) -> Vec<Area> {
        let own = &self.units[index];
        let pending = self.pending.iter().filter_map(|it| {
            let range = damages_around(&it.deeds)?;
            let by = self.find(it.by)?;
            let area = Area {
                middle: it.place,
                range,
            };
            own.is_against(&self.units[by]).then_some(area)
        });
        pending.collect()
    }
}
