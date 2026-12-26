//! When attacks land, and what flies: arrows, spears, the shots of wands, staves and spirits, and spells with a projectile.
//!
//! https://wiki.guildwars.com/wiki/Projectile. The numbers are from about 40,000 shots and 1,000 blows in recordings.

use std::time::Duration;

use gw_core::{AgentId, FightMessage, Position, Told, range};

use super::World;
use crate::fight::{Gives, SkillKind};
use crate::ms;
use crate::scenario::{Flight, SimSkill};
use crate::unit::Unit;

/// An attack lands, or its arrow is gone, so long before half of its time is over. It was so for each weapon and each speed: after
/// 345 ms with a sword at 0.89 s, 600 ms with a staff at 1.4 s, and 1,212 ms with a minion at 2.63 s.
const BEFORE_HALF: Duration = ms(100);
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
/// What bows and creatures without a weapon reach more for each unit that they are higher, and less for each unit that they are lower.
// From 5,492 recorded shots of bone fiends: 712 at the same height, 849 from 242 above, 975 from 427 above and 632 from 238 below.
// The shots of wands never went further than 1,270
const FURTHER_FROM_ABOVE: f32 = 0.55;
const LESS_FAR_FROM_BELOW: f32 = 0.33;

/// Something that flies.
#[derive(Clone, Debug)]
pub(super) struct Shot {
    by: AgentId,
    target: AgentId,
    at: Position,
    lands: Duration,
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
    /// It flies to where the target will be if that goes on as it does now.
    pub(super) fn shoot(&mut self, index: usize, target: usize, what: Load) {
        if self.is_hidden(index, target) {
            let (agent, target) = (self.units[index].id(), self.units[target].id());
            let value = FightMessage::IN_THE_WAY;
            if !matches!(what, Load::OfSpirit) {
                let what = Told::DidTo {
                    agent,
                    target,
                    value,
                };
                self.tells(FightMessage::ATTACK_FAILED, what);
            }
            return;
        }
        let (own, other) = (&self.units[index], &self.units[target]);
        let skill = match &what {
            Load::Skill(skill) => Some(skill.as_ref()),
            _ => None,
        };
        let time = own.distance_to(other) / own.shot_speed(skill);
        let (at, (x, y)) = (other.agent.position, other.agent.velocity);
        self.shots.push(Shot {
            by: own.id(),
            target: other.id(),
            at: Position::new(at.x + x * time, at.y + y * time),
            lands: self.now + Duration::from_secs_f32(time),
            what,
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
            self.wake(target, index);
            let unit = &self.units[target];
            if !unit.is_up() || unit.agent.position.distance_to(shot.at) > DODGED_FROM {
                continue;
            }
            match shot.what {
                Load::Attack => self.strike_all(index, target),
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

    /// How much higher one stands than the other. The heights of bridges are not known, so there it counts as the same.
    fn stands_higher(&self, one: usize, other: usize) -> f32 {
        let (one, other) = (&self.units[one].agent, &self.units[other].agent);
        let ground = self.here().and_then(|map| map.ground.as_ref());
        match ground {
            Some(ground) if one.plane == 0 && other.plane == 0 => {
                ground.climb(other.position, one.position)
            }
            _ => 0.0,
        }
    }

    /// How far its attacks fly to this target. From above it is more, except with wands and staves, whose shots have no speed of
    /// their own.
    pub(super) fn reach_to(&self, index: usize, target: usize, range: f32) -> f32 {
        let unit = &self.units[index];
        let own_speed = unit.fighter.as_ref().and_then(|it| it.shot_speed);
        if !unit.shoots() || own_speed.is_none() {
            return range;
        }
        let higher = self.stands_higher(index, target);
        let part = if higher > 0.0 {
            FURTHER_FROM_ABOVE
        } else {
            LESS_FAR_FROM_BELOW
        };
        (range + higher * part).max(range / 2.0)
    }

    /// What the damage of a shot is multiplied by for the height that it comes from.
    pub(super) fn part_by_height(&self, index: usize, target: usize) -> f32 {
        let higher = self.stands_higher(index, target);
        2f32.powf(higher / TWICE_FROM).min(MOST_FROM_ABOVE)
    }

    /// An attack that is neither a skill nor has left the hand comes to nothing.
    pub(super) fn stop_attack(&mut self, index: usize) -> bool {
        self.units[index].spirit.is_none() && self.units[index].swing.take().is_some()
    }
}

impl Unit {
    /// Its attacks fly.
    fn shoots(&self) -> bool {
        self.reach > range::exact::ADJACENT
    }

    /// What the skill does to its target flies there.
    pub(super) fn is_shot(&self, skill: &SimSkill) -> bool {
        let is_shot = skill.flies || skill.kind == SkillKind::Attack && self.shoots();
        is_shot && self.fighter.is_some()
    }

    fn shot_speed(&self, skill: Option<&SimSkill>) -> f32 {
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
