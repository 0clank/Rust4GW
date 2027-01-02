//! When attacks land, and what flies: arrows, spears, the shots of wands, staves and spirits, and spells with a projectile.
//!
//! https://wiki.guildwars.com/wiki/Projectile. The numbers are from about 40,000 shots and 1,000 blows in recordings.

use std::time::Duration;

use gw_core::{AgentId, FightMessage, Position, Told, math, range};

use super::{Happened, Lost, World};
use crate::fight::{Fighter, Gives, SkillKind};
use crate::ms;
use crate::scenario::{Flight, SimSkill};
use crate::unit::Unit;

/// An attack lands, or its arrow is gone, so long before half of its time is over. It was so for each weapon and each speed: after
/// 345 ms with a sword at 0.89 s, 600 ms with a staff at 1.4 s, and 1,212 ms with a minion at 2.63 s.
const BEFORE_HALF: Duration = ms(100);
/// Until the next attack of a spirit that was interrupted. Of 49 recorded ones 42 came after 0.95 to 1.2 s, whether the shot had left or
/// not. The wiki has nothing about it.
const SPIRIT_AFTER_INTERRUPT: Duration = ms(1_100);
/// Between the end of half of the time of an attack and the next one, after an interruption. The wiki only says that all attacks can be
/// interrupted. In recordings that was so at each moment of their time, also after they had landed. The next one of 520 foes, heroes and
/// minions began after half of its time and this: 0.6 s with 0.89 s for an attack, 0.8 s with 1.17 s, 0.9 s with 1.4 s, 1.05 s with 1.75 s.
const AFTER_STOPPED_ATTACK: (Duration, Duration) = (ms(100), ms(250));
/// Way per second of the shots of wands, staves and spirits, of nearly all that were recorded.
const USUAL_SPEED: f32 = 1_600.0;
/// The attribute of bows.
const BOW: &str = "Marksmanship";
/// Whoever is farther than this from where a shot comes down is not hit. Of recorded shots on somebody who walked, 38% did damage
/// when it was 40 to 80, 26% when it was 80 to 120, and 1% of 270 when it was 140 or more.
const DODGED_FROM: f32 = 110.0;
/// Somebody who shoots from so much higher does twice the damage, and from so much lower half of it.
// https://wiki.guildwars.com/wiki/Z-axis: up to twice as much, but not for wands and staves. There the recordings disagree: 6,399
// shots of wands and staves on targets of all heights fit 700 to 800, and 298 of bows fit that too
const TWICE_FROM: f32 = 750.0;
const MOST_FROM_ABOVE: f32 = 2.0;
/// What part of their usual reach all but wands and staves reach more for each unit that they are higher, and less for each that they
/// are lower.
// https://wiki.guildwars.com/wiki/Z-axis has no number. From how far recorded shots began at most: 25,000 of bone fiends from 740 on
// even land, 873 from 262 above, 982 from 467 above and 686 from 167 below. 1,000 with bows and 4,300 of creatures without a weapon
// from 1,498 on even land, 1,735 from 253 above, 1,956 from 488 above and 1,194 from 324 below. The 28,000 of wands and staves from
// 1,250 at every height. Of 20,000 attacks of spirits 99% began from 1,452 on even land, 1,374 from 125 below, 1,290 from 250 below and
// 1,245 from 350 below
const FARTHER_FROM_ABOVE: f32 = 0.000_65;

/// Something that flies.
#[derive(Clone, Debug)]
pub(super) struct Shot {
    by: AgentId,
    target: AgentId,
    at: Position,
    lands: Duration,
    /// A hill or a wall is in its way.
    is_stopped: bool,
    what: Load,
}

/// What a shot does when it comes down.
#[derive(Clone, Debug)]
pub(super) enum Load {
    Attack,
    OfSpirit,
    Skill(Box<SimSkill>),
}

/// How long after its beginning an attack that takes so long lands, or shoots.
pub(super) fn lands_after(time: Duration) -> Duration {
    (time / 2).saturating_sub(BEFORE_HALF)
}

impl World {
    /// It flies to where the target will be if that goes on as it does now, or to what is in the way. That only counts for where the
    /// target is now: https://wiki.guildwars.com/wiki/Line_of_sight has shots that stray because the target moves out of sight, but of
    /// 12 such recorded ones 8 hit.
    pub(super) fn shoot(&mut self, index: usize, target: usize, what: Load) {
        let stops = self.stops_shot(index, target);
        let (own, other) = (&self.units[index], &self.units[target]);
        let skill = match &what {
            Load::Skill(skill) => Some(skill.as_ref()),
            _ => None,
        };
        let time = own.distance_to(other) / own.shot_speed(skill);
        let (from, at, (x, y)) = (own.agent.position, other.agent.position, other.heading().1);
        let (time, to) = match stops {
            Some(part) => {
                let to = Position::new(
                    from.x + (at.x - from.x) * part,
                    from.y + (at.y - from.y) * part,
                );
                (time * part, to)
            }
            None => (time, Position::new(at.x + x * time, at.y + y * time)),
        };
        let flies = Duration::from_secs_f32(time);
        let (by, target) = (own.id(), other.id());
        self.happened(Happened::Shot {
            by,
            target,
            to,
            flies,
            is_attack: !matches!(&what, Load::Skill(skill) if skill.kind != SkillKind::Attack),
        });
        self.shots.push(Shot {
            by,
            target,
            at: to,
            lands: self.now + flies,
            is_stopped: stops.is_some(),
            what,
        });
    }

    /// Something was in the way of a shot. Recorded: it is told when it gets there, and not of the attacks of spirits.
    fn stopped(&mut self, shot: &Shot) {
        let (agent, target) = (shot.by, shot.target);
        if !matches!(shot.what, Load::OfSpirit) {
            let what = Told::DidTo {
                agent,
                target,
                value: FightMessage::IN_THE_WAY,
            };
            self.tells(FightMessage::ATTACK_FAILED, what);
        }
        self.happened(Happened::ShotLost {
            by: agent,
            target,
            why: Lost::InTheWay,
        });
    }

    /// Shots that come down now.
    pub(super) fn land_shots(&mut self) {
        let now = self.now;
        let landed: Vec<_> = self
            .shots
            .extract_if(.., |shot| shot.lands <= now)
            .collect();
        for shot in landed {
            let (Some(index), Some(target)) = (self.find(shot.by), self.find(shot.target)) else {
                continue;
            };
            if shot.is_stopped {
                if self.units[target].is_up() {
                    self.stopped(&shot);
                }
                continue;
            }
            self.wake(target, index);
            let unit = &self.units[target];
            if !unit.is_up() {
                continue;
            }
            if unit.agent.position.distance_to(shot.at) > DODGED_FROM {
                self.happened(Happened::ShotLost {
                    by: shot.by,
                    target: shot.target,
                    why: Lost::Dodged,
                });
                continue;
            }
            match shot.what {
                Load::Attack => {
                    self.strike_all(index, target);
                }
                Load::OfSpirit => self.spirit_hits(index, target),
                Load::Skill(skill) => self.perform(index, target, &skill),
            }
        }
    }

    /// An attack without a skill lands, or shoots.
    pub(super) fn let_go(&mut self, index: usize, target: usize) {
        if self.units[index].spirit.is_some() {
            self.shoot(index, target, Load::OfSpirit);
        } else if self.units[index].shoots() {
            self.shoot(index, target, Load::Attack);
        } else {
            self.strike_all(index, target);
        }
    }

    /// What a skill does to its target begins, or flies there first.
    pub(super) fn perform_or_shoot(&mut self, index: usize, target: usize, skill: SimSkill) {
        if self.units[index].is_shot(&skill) && index != target {
            self.shoot(index, target, Load::Skill(Box::new(skill)));
        } else {
            self.perform(index, target, &skill);
        }
    }

    /// How much higher one stands than the other.
    fn stands_higher(&self, one: usize, other: usize) -> f32 {
        let place = |it: usize| {
            let agent = &self.units[it].agent;
            (agent.position, agent.plane)
        };
        let ground = self.here().and_then(|map| map.ground.as_ref());
        ground.map_or(0.0, |it| it.climb(place(other), place(one)))
    }

    /// How far its attacks fly to this target. From above it is more, except with wands and staves, whose shots have no speed of
    /// their own.
    pub(super) fn reach_to(&self, index: usize, target: usize, range: f32) -> f32 {
        let unit = &self.units[index];
        let goes_by_height = |it: &Fighter| it.reach_goes_by_height;
        if !unit.shoots() || !unit.fighter.as_ref().is_some_and(goes_by_height) {
            return range;
        }
        self.flies_to(index, target, range)
    }

    /// How far something with this range flies from the one to the other: more from above, and less from below.
    pub(super) fn flies_to(&self, index: usize, target: usize, range: f32) -> f32 {
        let higher = self.stands_higher(index, target);
        range * (1.0 + higher * FARTHER_FROM_ABOVE).max(0.5)
    }

    /// Nothing with this range flies further from there, whoever it is for.
    pub(super) fn flies_at_most(&self, index: usize, range: f32) -> f32 {
        let agent = &self.units[index].agent;
        let ground = self.here().and_then(|map| map.ground.as_ref());
        let higher = ground.map_or(0.0, |it| it.most_climb(agent.position, agent.plane));
        range * (1.0 + higher * FARTHER_FROM_ABOVE)
    }

    /// What the damage of a shot is multiplied by for the height that it comes from.
    pub(super) fn part_by_height(&self, index: usize, target: usize) -> f32 {
        let higher = self.stands_higher(index, target);
        math::powf(2.0, higher / TWICE_FROM).min(MOST_FROM_ABOVE)
    }

    /// An attack that is not a skill comes to nothing, or only ends if it has landed already.
    pub(super) fn stop_attack(&mut self, index: usize) -> bool {
        let (now, late) = (self.now, self.dice.roll());
        let unit = &mut self.units[index];
        if unit.spirit.is_some() || !unit.is_mid_attack(now) {
            return false;
        }
        unit.breaks_off_attack();
        let (least, most) = AFTER_STOPPED_ATTACK;
        let half = Duration::from_secs_f32(unit.agent.attack_time / 2.0);
        unit.next_hit = now + half + least + (most - least).mul_f32(late);
        true
    }

    /// The attack of a spirit does, which is a skill. What has been shot already still arrives.
    pub(super) fn stop_shooting(&mut self, index: usize) -> bool {
        let now = self.now;
        let unit = &mut self.units[index];
        let state = unit.spirit.as_mut();
        let Some(state) = state.filter(|it| it.shoots_until > now) else {
            return false;
        };
        state.shoots_until = now;
        (unit.swing, unit.next_hit) = (None, now + SPIRIT_AFTER_INTERRUPT);
        true
    }
}

impl Unit {
    /// It is a spirit that uses its attack, which is a skill.
    pub(super) fn shoots_as_spirit(&self, now: Duration) -> bool {
        self.spirit.as_ref().is_some_and(|it| it.shoots_until > now)
    }

    pub(super) fn uses_skill(&self, now: Duration) -> bool {
        self.cast.is_some() || self.shoots_as_spirit(now)
    }

    /// Its attacks fly.
    fn shoots(&self) -> bool {
        self.reach > range::exact::ADJACENT
    }

    /// What the skill does to its target flies there.
    pub(super) fn is_shot(&self, skill: &SimSkill) -> bool {
        let is_shot = skill.flies || skill.kind == SkillKind::Attack && self.shoots();
        is_shot && self.fighter.is_some()
    }

    pub(super) fn shot_speed(&self, skill: Option<&SimSkill>) -> f32 {
        let own = self.fighter.as_ref().and_then(|it| it.shot_speed);
        let own = own.unwrap_or(USUAL_SPEED);
        let (own, is_attack) = match skill {
            Some(skill) => {
                let is_attack = skill.kind == SkillKind::Attack;
                let usual = if is_attack { own } else { USUAL_SPEED };
                let speed = match skill.flight {
                    Flight::Usual => usual,
                    Flight::Times(times) => usual * times,
                    Flight::Exactly(speed) => speed,
                };
                (speed, is_attack)
            }
            None => (own, true),
        };
        let is_bow = self
            .fighter
            .as_ref()
            .and_then(|it| it.weapon_attribute.as_deref())
            == Some(BOW);
        let faster = self.all_given().filter_map(|gives| match gives {
            Gives::ArrowsFaster(percent) if is_attack && is_bow => Some(percent),
            Gives::SpellShotsFaster(percent) if !is_attack => Some(percent),
            _ => None,
        });
        let faster = faster.max().unwrap_or(0);
        (own * (100 + faster) as f32 / 100.0).max(1.0)
    }

    /// How long an attack skill takes, with what makes attacks faster or slower.
    pub(super) fn time_of_attack(&self, skill: &SimSkill) -> Duration {
        let usual = self.fighter.as_ref().map(|it| it.attack_time);
        let (now, own) = (self.attack_time(), skill.data.activation);
        match usual {
            Some(usual) if !own.is_zero() && !usual.is_zero() => {
                own.mul_f32(now.as_secs_f32() / usual.as_secs_f32())
            }
            _ => now,
        }
    }

    /// How long after its beginning an attack skill lands, or shoots, for those who go by the rules. Nothing for other skills.
    pub(super) fn strikes_after(&self, skill: &SimSkill) -> Option<Duration> {
        let is_attack = self.fighter.is_some() && skill.kind == SkillKind::Attack;
        is_attack.then(|| lands_after(self.time_of_attack(skill)))
    }

    /// What is left to do after an attack skill has landed: the second half of an attack, or its own aftercast.
    // With Quick Shot and Melandru's Shot the next attack began 1.0 s after the arrow was gone, and with Staggering Blow half of an
    // attack after the blow
    pub(super) fn rest_of_attack(&self, skill: &SimSkill) -> Duration {
        match skill.data.aftercast {
            Duration::ZERO => self.attack_time() / 2 + BEFORE_HALF,
            aftercast => aftercast,
        }
    }
}
