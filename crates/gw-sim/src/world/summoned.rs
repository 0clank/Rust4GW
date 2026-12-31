//! Allies that are not in the party, from summoning stones or of the map: how they come, what they do and when they go.

use std::sync::Arc;

use gw_core::{AgentId, Instance, Position, SkillId, range};

use super::choose::Only;
use super::fight::{BESIDE, By};
use super::units::Mark;
use super::{Happened, World};
use crate::fight::When;
use crate::scenario::MapAlly;
use crate::summons::{CalledAlly, Summons};
use crate::unit::{CalledBy, Doing, Role, Stays, Unit};

/// Without a foe one that was called stays this close to its master, as minions do. Made up.
const FOLLOWS: f32 = 200.0;
/// One of the map walks to the player when farther away than the first number, until it is as close as the second one. As
/// Master Togo and Headmaster Vhang did in a recording of Zen Daijun: half of the time they were closer than 815, and seldom
/// closer than 300 or farther away than 1,500.
const GOES_ALONG: (f32, f32) = (1_000.0, 300.0);
/// It leaves a fight when the player is so much farther away than what makes it set out. In that recording 8 of the 121 skills of the
/// two were from more than 1,200 away. In Raisu Palace allies set out at about 600, and used 1 of 222 skills from more than 800 away,
/// though they had a foe near them in 210 looks from there, and in 1,570 from nearer.
// https://wiki.guildwars.com/wiki/Ally only says that they fight and heal by themselves
const LEAVES_FIGHT: f32 = 200.0;
/// One with a post does not follow foes farther than this. Recorded guards went up to 1,480.
const LEAVES_POST: f32 = 1_500.0;
/// A priest sets out to somebody hurt who is up to so far away, and follows until that one is further away than the second number. In
/// recordings of thirteen maps they set out when somebody hurt had just left the reach of their spells. While all who were hurt were
/// 1,500 to 4,000 away they did so in 15 of 631 half seconds. 6 of 10 that were outrun gave up at 1,810 to 2,200, and two followed for longer.
const GOES_TO_HURT: (f32, f32) = (1_500.0, 1_900.0);
/// So close it is at its post. Made up.
const AT_POST: f32 = 50.0;
/// Ground that does nothing to them.
// https://wiki.guildwars.com/wiki/Summoning_stone: "immune to the poisoned Swamp water in Kryta and Sulfurous Haze"
const HARMLESS: [SkillId; 2] = [SkillId(585), SkillId(1384)];

impl Unit {
    /// Called by an item, or an ally of the map. It is on the side of the party, but not in it.
    pub fn is_summoned(&self) -> bool {
        matches!(self.role, Role::Summoned { .. })
    }

    /// By an item, so that no other can be called.
    fn was_called(&self) -> bool {
        matches!(
            self.role,
            Role::Summoned {
                until: Some(_),
                by: None,
                ..
            }
        )
    }

    /// By a skill.
    pub(super) fn called_by(&self) -> Option<CalledBy> {
        match self.role {
            Role::Summoned { by, .. } => by,
            _ => None,
        }
    }

    /// Whether it goes after hurt ones to heal them, as priests do.
    pub fn follows_hurt(&self) -> bool {
        matches!(
            self.role,
            Role::Summoned {
                follows_hurt: true,
                ..
            }
        )
    }

    /// How far away somebody can be to get help from this one.
    pub(super) fn helps_within(&self) -> f32 {
        match self.follows_hurt() {
            true => GOES_TO_HURT.0,
            false => range::SPIRIT,
        }
    }

    /// The mission has failed, because this one had to live.
    pub fn fails_mission(&self) -> bool {
        self.agent.is_dead()
            && matches!(
                self.role,
                Role::Summoned {
                    must_live: true,
                    ..
                }
            )
    }

    /// Of the party, a foe, or an ally, and no spirit or minion of a hero.
    pub fn is_somebody(&self) -> bool {
        self.is_party() || self.is_foe() || self.is_summoned()
    }

    pub fn withstands_ground(&self, effect: SkillId) -> bool {
        self.was_called() && HARMLESS.contains(&effect)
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
        if self.units.iter().any(|it| it.was_called() && it.is_up()) {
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
        let until = Some(self.now + summons.lasts);
        let stays = Stays::With(master, FOLLOWS, FOLLOWS);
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
                let mut unit = Unit::summoned(id, at, ally, stays, until);
                unit.agent.plane = plane;
                self.units.push(unit);
                self.happened(Happened::Summoned(id));
                if ally.counts_as_created {
                    self.react(0, self.units.len() - 1, When::Creates);
                }
            }
        }
    }

    /// The ally that a skill calls. Without a target it appears beside its master.
    pub(super) fn call_ally(&mut self, by: By, target: Option<usize>, called: &CalledAlly) {
        let own = &self.units[by.index];
        let (master, side) = (own.id(), own.side);
        let (from, beside) = (own.agent.position, target.unwrap_or(by.index));
        let beside = &self.units[beside].agent;
        let (at, plane) = (beside.position, beside.plane);
        let part = (BESIDE / at.distance_to(from).max(1.0)).min(1.0);
        let at = Position::new(at.x + (from.x - at.x) * part, at.y + (from.y - at.y) * part);
        if called.is_only_one {
            let now = self.now;
            for index in 0..self.units.len() {
                let last = self.units[index].called_by();
                if last.is_some_and(|it| it.master == master && it.is_only_one)
                    && let Role::Summoned { until, .. } = &mut self.units[index].role
                {
                    *until = Some(now);
                }
            }
        }
        let id = self.new_id();
        let until = Some(self.now + called.lasts);
        let stays = Stays::With(master, FOLLOWS, FOLLOWS);
        let mut unit = Unit::summoned(id, at, &called.ally, stays, until);
        unit.agent.plane = plane;
        unit.side = side;
        if let Role::Summoned { by: caller, .. } = &mut unit.role {
            *caller = Some(CalledBy {
                master,
                skill: by.cause.0,
                is_only_one: called.is_only_one,
            });
        }
        // https://wiki.guildwars.com/wiki/Ebon_Vanguard_Assassin_Support: "targets the foe closest to its creation point"
        let foes = self.units.near(at, range::EARSHOT);
        let foes = foes.filter(|(_, foe)| foe.can_be_hurt() && unit.may_fight(foe));
        let nearest = foes.min_by(|(_, one), (_, other)| {
            let away = |foe: &Unit| foe.agent.position.distance_to(at);
            away(one).total_cmp(&away(other))
        });
        unit.aim = nearest.map(|(_, foe)| foe.id());
        self.units.push(unit);
        self.happened(Happened::Summoned(id));
        if called.ally.counts_as_created {
            self.react(by.index, self.units.len() - 1, When::Creates);
        }
    }

    pub(super) fn goes_along_with(&self, player: AgentId) -> Stays {
        let mission = self.here().and_then(|map| map.mission.as_ref());
        let (far, near) = mission
            .and_then(|it| it.allies_follow)
            .unwrap_or(GOES_ALONG);
        Stays::With(player, far, near)
    }

    /// The allies that are on the map from the beginning.
    pub(super) fn place_allies(&mut self, allies: Vec<MapAlly>) {
        let Some(player) = self.units.first().map(Unit::id) else {
            return;
        };
        for ally in allies {
            let stays = match ally.goes_along {
                true => self.goes_along_with(player),
                false => Stays::At(ally.at),
            };
            let id = self.new_id();
            let mut unit = Unit::summoned(id, ally.at, &ally.is, stays, None);
            unit.agent.plane = ally.plane;
            unit.speed = ally.follows_hurt.or(ally.speed).unwrap_or(unit.speed);
            unit.names[0] = ally.name;
            unit.rises_as = ally.rises_as;
            unit.turns_into = ally.turns_into;
            if let Role::Summoned {
                must_live,
                fights,
                follows_hurt,
                patrol,
                ..
            } = &mut unit.role
            {
                *follows_hurt = ally.follows_hurt.is_some();
                *fights = ally.fights;
                *must_live = ally.must_live;
                patrol.points = ally.patrol;
                patrol.speed = ally.patrol_speed;
            }
            self.units.push(unit);
            self.happened(Happened::JoinedByAlly(id));
        }
    }

    /// Fights like a foe, for the party. Without a foe near it, it looks after itself and goes where it stays.
    pub(super) fn summoned_decision(&mut self, index: usize) {
        let unit = &self.units[index];
        let Role::Summoned { stays, fights, .. } = unit.role else {
            return;
        };
        let fights = fights && !matches!(stays, Stays::Runs(_));
        let follows_hurt = unit.follows_hurt();
        // Nobody fights where nobody of the party can see it, as with foes that fight each other. It still walks where it has to be
        let is_seen = self.is_in_sight_of_party(unit);
        if !is_seen && self.goes_on_patrol(index) {
            return;
        }
        let unit = &self.units[index];
        if let Some(place) = self.is_left_behind(unit) {
            self.units[index].breaks_off_attack();
            self.units[index].aim = None;
            self.does(index, Doing::Walk(place));
            return;
        }
        let has_foe = || {
            let mut near = self.units.near(unit.agent.position, range::SPIRIT);
            near.any(|(_, foe)| foe.can_be_hurt() && unit.may_fight(foe))
        };
        if is_seen && fights && has_foe() {
            let doing = self.foe_by_rules(index);
            if doing != Doing::Nothing {
                self.leaves_patrol(index);
                self.units[index].doing = doing;
                return;
            }
        }
        if follows_hurt && self.is_outrun(index) {
            self.units[index].doing = Doing::Nothing;
        }
        if self.units[index].is_busy(self.now) {
            return;
        }
        if self.units[index].aim.is_some() {
            self.units[index].aim = None;
        }
        let near = |unit: &Unit, range: f32, at: gw_core::Position| {
            unit.agent.position.distance_to(at) <= range
        };
        let at = self.units[index].agent.position;
        let mut wish = None;
        if is_seen {
            wish = self.wished_skill(index, None, Only::All, |unit, range| near(unit, range, at));
            if wish.is_none() && follows_hurt {
                wish = self.goes_to_hurt(index);
            }
        }
        if wish.is_some() {
            self.leaves_patrol(index);
        } else if self.goes_on_patrol(index) {
            return;
        }
        let unit = &self.units[index];
        let goal = match stays {
            Stays::With(master, far, near) => {
                let walks = matches!(unit.doing, Doing::Walk(_));
                let most = if walks { near } else { far };
                let master = self.find(master).map(|it| self.units[it].agent.position);
                master.map(|at| (at, most))
            }
            Stays::At(_) if follows_hurt => None,
            Stays::At(post) | Stays::Runs(post) => Some((post, AT_POST)),
        };
        let away = goal.filter(|(at, most)| unit.agent.position.distance_to(*at) > *most);
        let doing = wish.unwrap_or(match away {
            Some((at, _)) => Doing::Walk(at),
            None => Doing::Nothing,
        });
        self.does(index, doing);
    }

    /// Where the player is that it goes along with, if that one is too far away to go on fighting. Once it has set out it does not fight on
    /// its way either.
    fn is_left_behind(&self, unit: &Unit) -> Option<Position> {
        let is_of_map = matches!(
            unit.role,
            Role::Summoned {
                by: None,
                until: None,
                ..
            }
        );
        let Role::Summoned {
            stays: Stays::With(player, far, near),
            ..
        } = unit.role
        else {
            return None;
        };
        if !is_of_map || unit.cast.is_some() || unit.free_at > self.now {
            return None;
        }
        let most = match unit.doing {
            Doing::Walk(_) => near,
            _ => far + LEAVES_FIGHT,
        };
        let player = &self.units[self.find(player)?];
        let place = player.agent.position;
        (player.is_up() && unit.agent.position.distance_to(place) > most).then_some(place)
    }

    /// The skill for somebody out of its range, whom it goes to for it. Then it stays where it is.
    // https://wiki.guildwars.com/wiki/Kurzick_Priest and https://wiki.guildwars.com/wiki/Luxon_Priest: "They tend to follow allies if any of
    // them need to be healed, especially minions". They have nothing about how far, or whether they go back. Recorded ones did not
    fn goes_to_hurt(&mut self, index: usize) -> Option<Doing> {
        let id = self.units[index].id();
        self.wished_skill(index, None, Only::All, |other, _| other.id() != id)
    }

    /// Whether the one that it goes to for a skill is too far away by now.
    fn is_outrun(&self, index: usize) -> bool {
        let unit = &self.units[index];
        let Doing::Use(_, id) = unit.doing else {
            return false;
        };
        let target = self.find(id).filter(|_| unit.cast.is_none());
        target.is_some_and(|it| self.units[it].distance_to(unit) > GOES_TO_HURT.1)
    }

    /// Whether it has one. It guards the place where it is at the moment, and not that where the patrol began.
    fn goes_on_patrol(&mut self, index: usize) -> bool {
        let unit = &self.units[index];
        let Role::Summoned { patrol, .. } = &unit.role else {
            return false;
        };
        if patrol.points.is_empty() {
            return false;
        }
        let has_arrived = unit.doing == Doing::Nothing;
        let goes_on = patrol.is_walking && !has_arrived;
        // While it goes on, nothing else changes about it
        let unit = match goes_on {
            true => self.units.quietly(index),
            false => &mut self.units[index],
        };
        let at = unit.agent.position;
        let Role::Summoned { stays, patrol, .. } = &mut unit.role else {
            return false;
        };
        *stays = Stays::At(at);
        if patrol.is_walking && has_arrived {
            patrol.points.rotate_left(1);
        }
        if !goes_on && let Some(next) = patrol.points.front() {
            unit.doing = Doing::Walk(*next);
        }
        patrol.is_walking = true;
        true
    }

    fn leaves_patrol(&mut self, index: usize) {
        let walks =
            matches!(&self.units[index].role, Role::Summoned { patrol, .. } if patrol.is_walking);
        if walks && let Role::Summoned { patrol, .. } = &mut self.units[index].role {
            patrol.is_walking = false;
        }
    }

    /// Their time is over.
    pub(super) fn end_summoned(&mut self) {
        if !self.units.is_there(Mark::Called) {
            return;
        }
        let now = self.now;
        self.units.retain(
            |unit| !matches!(unit.role, Role::Summoned { until: Some(until), .. } if until <= now),
        );
    }
}

impl Unit {
    /// Whether an ally attacks this one: whoever fights the party, and others that come near, as minions do. One with a post
    /// stays near it.
    pub fn may_fight(&self, other: &Self) -> bool {
        let away = other.distance_to(self);
        let is_too_far = match self.role {
            Role::Summoned {
                stays: Stays::At(post),
                ..
            } => other.agent.position.distance_to(post) > LEAVES_POST,
            _ => false,
        };
        self.is_against(other)
            && !is_too_far
            && !other.is_unseen()
            && (away <= range::EARSHOT || other.is_fought() && away <= range::SPIRIT)
    }
}
