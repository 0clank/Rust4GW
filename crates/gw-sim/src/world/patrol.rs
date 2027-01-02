//! What foes do before they notice the party: https://wiki.guildwars.com/wiki/Foe, "They wander back and forth, either in a small area
//! or over a patrol range."
//!
//! Recorded in 320 stays of 115 groups: at each stop a group waits about 8 s, and each foe strolls about by itself. Then all set out
//! together, back to the middle if there is only one stop, and those who are far behind run.

use std::time::Duration;

use gw_core::Position;

use super::World;
use crate::ms;
use crate::scenario::Foe;
use crate::unit::{Doing, Role};

/// How far one walks in one go while it strolls. Recorded: a quarter of 1,187 walks was below 140, and a quarter above 300.
const STROLL: (u32, u32) = (80, 350);
/// A foe that has arrived stands for up to so long before it strolls. Recorded: half of them 1 s, a tenth more than 3 s.
const STANDS: Duration = ms(2_000);
/// After so many of the walks a foe stands until its group sets out. So it is 290 away after 8 s, and a tenth 630. Recorded: 240 and 710.
const STAYS_THERE: f32 = 0.13;
/// Who has to go so far back to the middle runs, and who has so much more to go to the next stop than the nearest one. Recorded: 8% with
/// 200 to 250 to the middle ran, 27% with 250 to 300, 68% with 300 to 350 and 87% with 400 to 500.
const IS_BEHIND: f32 = 300.0;

/// So often foes that wander about where a mission has sent them come together there again. As long as most groups wait at a stop.
const GATHERS: Duration = ms(8_000);
/// How often a group that begins its patrol in sight looks for the party.
const LOOKS_FOR_PARTY: Duration = ms(500);

/// Where a foe is on its patrol.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Round {
    /// The stop where it is, or on the way to.
    stop: usize,
    /// When its group sets out again. `None` before the first time.
    leaves: Option<Duration>,
    /// When it strolls again.
    strolls: Duration,
    /// Until when it runs to the others. 0 if it does not.
    runs_until: Duration,
    is_arriving: bool,
    /// Whether the party has been in sight, for those that begin only then.
    was_seen: bool,
    pub runs: bool,
    /// It stays at the last stop, and does not begin again.
    is_only_way: bool,
    /// And then it wanders about there, so fast.
    wanders: Option<f32>,
}

impl Foe {
    /// When it has to think of its patrol again, if nothing else happens to it.
    pub(super) fn patrols_at(&self, doing: Doing) -> Duration {
        let is_idle = doing == Doing::Nothing;
        let round = &self.round;
        if self.patrol.is_empty() || self.waits.is_none() && !is_idle {
            return Duration::MAX;
        }
        let Some(leaves) = round.leaves.filter(|_| self.waits.is_some()) else {
            return Duration::ZERO;
        };
        if self.begins_in_sight && !round.was_seen {
            return leaves;
        }
        let strolls = match round.is_arriving {
            _ if !is_idle => Duration::MAX,
            true => Duration::ZERO,
            false => round.strolls,
        };
        let changes_speed = match round.runs {
            true => round.runs_until,
            false if round.runs_until > Duration::ZERO => Duration::ZERO,
            false => Duration::MAX,
        };
        leaves.min(strolls).min(changes_speed)
    }
}

impl World {
    /// From now on a foe goes this way, once, unless it is in a fight. Then it goes there afterwards. It stands at the end of it, or it
    /// wanders about there.
    pub(super) fn sends(&mut self, index: usize, way: &[Position], speed: f32, wanders: bool) {
        let unit = &mut self.units[index];
        let Role::Foe { kind, awake } = &mut unit.role else {
            return;
        };
        kind.patrol = way.to_vec();
        let before = std::mem::replace(&mut kind.patrol_speed, speed);
        kind.waits = None;
        kind.round = Round {
            is_only_way: true,
            wanders: wanders.then_some(before),
            ..Round::default()
        };
        if !*awake {
            unit.stop();
        }
    }

    pub(super) fn patrol(&mut self, index: usize) {
        let now = self.now;
        let unit = &self.units[index];
        let is_due = |kind: &Foe| kind.patrols_at(unit.doing) <= now;
        if !matches!(&unit.role, Role::Foe { kind, .. } if is_due(kind)) {
            return;
        }
        let Role::Foe { kind, .. } = &unit.role else {
            return;
        };
        let has_begun = kind.round.was_seen || !kind.begins_in_sight;
        if kind.waits.is_some() && !has_begun && !self.sees_party(index) {
            return;
        }
        let unit = &mut self.units[index];
        let Role::Foe { kind, .. } = &mut unit.role else {
            return;
        };
        let Some(waits) = kind.waits else {
            if kind.round.is_only_way && kind.round.stop >= kind.patrol.len() {
                let last = kind.patrol.len() - 1;
                kind.patrol.drain(..last);
                if let Some(speed) = kind.round.wanders {
                    kind.waits = Some(GATHERS);
                    kind.patrol_speed = speed;
                } else {
                    kind.patrol.clear();
                }
                kind.round = Round::default();
            } else if unit.doing == Doing::Nothing {
                unit.doing = Doing::Walk(kind.patrol[kind.round.stop % kind.patrol.len()]);
                kind.round.stop += 1;
            }
            return;
        };
        let leaves = kind.round.leaves;
        if !has_begun || leaves.is_none_or(|leaves| leaves <= now) {
            self.sets_out(index, waits);
        }
        let unit = &mut self.units[index];
        let Role::Foe { kind, .. } = &mut unit.role else {
            return;
        };
        let round = &mut kind.round;
        round.runs = now < round.runs_until;
        if !round.runs {
            round.runs_until = Duration::ZERO;
        }
        if unit.doing != Doing::Nothing {
            return;
        }
        if round.is_arriving {
            round.is_arriving = false;
            round.strolls = now + STANDS.mul_f32(self.dice.roll());
        } else if round.strolls <= now {
            if self.dice.roll() < STAYS_THERE {
                round.strolls = round.leaves.unwrap_or(now);
                return;
            }
            let (at, plane) = (unit.agent.position, unit.agent.plane);
            let way = self.dice.between(STROLL);
            let to = at.towards(self.dice.roll() * std::f32::consts::TAU, way);
            let ground = self.here().and_then(|map| map.ground.as_ref());
            let to = ground.map_or(to, |ground| ground.before_wall(at, plane, to));
            self.units[index].doing = Doing::Walk(to);
        }
    }

    /// It and all others of its group.
    fn mates(&mut self, index: usize) -> Vec<usize> {
        match self.units[index].group() {
            Some(group) => self.units.of_group(group),
            None => vec![index],
        }
    }

    /// Whether one of its group and the party are in sight of each other now. Otherwise they look again a little later.
    fn sees_party(&mut self, index: usize) -> bool {
        let mut mates = self.mates(index);
        mates.retain(|&it| it == index || self.units[it].is_foe());
        let mut near = mates.iter().map(|&it| &self.units[it]);
        let is_seen = near.any(|unit| unit.is_up() && self.is_in_sight_of_party(unit));
        let looks_again = self.now + LOOKS_FOR_PARTY;
        for it in mates {
            if let Role::Foe { kind, .. } = &mut self.units.plans(it).role {
                kind.round.was_seen = is_seen;
                kind.round.leaves = (!is_seen).then_some(looks_again);
            }
            self.units.has_planned(it);
        }
        is_seen
    }

    /// It goes on to the next stop, together with those of its group that are in peace too, unless one of them has to wait for longer.
    fn sets_out(&mut self, index: usize, waits: Duration) {
        let mut mates = self.mates(index);
        mates.retain(|&it| {
            let unit = &self.units[it];
            it == index || unit.is_up() && unit.waits_on_patrol()
        });
        let round = |world: &Self, it: usize| match &world.units[it].role {
            Role::Foe { kind, .. } => kind.round,
            _ => Round::default(),
        };
        let latest = mates.iter().filter_map(|&it| round(self, it).leaves).max();
        let now = self.now;
        if latest.is_some_and(|leaves| leaves > now) {
            return;
        }
        // Groups do not begin all at the same time
        let begins = now + waits.mul_f32(self.dice.roll());
        let stop = round(self, index).stop + usize::from(latest.is_some());
        let mut ways = Vec::new();
        for &it in &mates {
            let unit = &mut self.units[it];
            let speed = unit.speed;
            let at = unit.agent.position;
            let Role::Foe { kind, .. } = &mut unit.role else {
                continue;
            };
            kind.round.stop = stop;
            if latest.is_none() {
                kind.round.leaves = Some(begins);
                continue;
            }
            let to = kind.patrol[stop % kind.patrol.len()];
            let is_back = kind.patrol.len() == 1;
            ways.push((it, at.distance_to(to), is_back, speed - kind.patrol_speed));
            kind.round.is_arriving = true;
            unit.doing = Doing::Walk(to);
        }
        let speed = |world: &Self, it: usize| world.units[it].speed_now().max(1.0);
        let nearest = ways
            .iter()
            .map(|(_, way, ..)| *way)
            .fold(f32::MAX, f32::min);
        let takes = ways.iter().map(|(it, ..)| nearest / speed(self, *it));
        let takes = takes.fold(0.0, f32::max);
        let leaves = now + Duration::from_secs_f32(takes.min(1_000.0)) + waits;
        for (it, way, is_back, faster) in ways {
            let behind = if is_back { way } else { way - nearest };
            if let Role::Foe { kind, .. } = &mut self.units[it].role {
                kind.round.leaves = Some(leaves);
                kind.round.runs_until = if behind > IS_BEHIND && faster > 1.0 {
                    now + Duration::from_secs_f32((behind / faster).min(100.0))
                } else {
                    Duration::ZERO
                };
            }
        }
    }
}
