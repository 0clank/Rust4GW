//! Playing a mission by its goals.

use std::cell::RefCell;
use std::time::Duration;

use gw_core::{Agent, ModelId, Position, Result, Session};

use super::Walker;
use super::sweep::Sweep;
use crate::Ended;

/// Something to do in a mission. It is reached as soon as one of `dead`, `below` and `reach` is true, also if that happens before
/// its turn. One that has none of them is never reached: the end of the mission ends it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MissionGoal {
    pub name: String,
    /// Where to go for it, one point after the other. The way may be closed at first.
    pub way: Vec<Position>,
    /// All of them have died.
    pub dead: Vec<MissionFoe>,
    /// It has at most this part of its health left.
    pub below: Option<(ModelId, f32)>,
    /// The player is there.
    pub reach: Option<Position>,
    /// Foes who are not named here are left alone, unless they notice the party or stand where it walks.
    pub passes_others: bool,
    /// Whom the player attacks before nearer foes, such as those whose spells hurt everybody.
    pub first: Vec<ModelId>,
    /// Somebody who has to live and goes along with the party. The player waits for it, and goes to the foes who fight it.
    /// Several can be of this kind, such as the young turtles of Gyala Hatchery.
    pub guarded: Option<ModelId>,
    /// It leads the way: the player goes where it goes and waits beside it while it stands, and not the other way round.
    pub is_led: bool,
    /// Who opens the door on the way. The player stays close to it until then.
    pub opener: Option<MissionOpener>,
    /// Something that the player carries in both hands, such as an urn. It takes it, also again after it was dropped, and `reach` only
    /// counts with it.
    pub carries: Option<ModelId>,
    /// So long it waits for that at `reach`, and goes on without it then. `None` if the mission cannot go on without it.
    pub waits: Option<Duration>,
    /// The foe whom it hurts most when it is put down. The player does that right beside it, and takes the next one for the next time.
    pub strikes: Option<ModelId>,
}

/// Somebody who opens a door once the party is there, such as a freed soul in Tahnnakai Temple.
// https://wiki.guildwars.com/wiki/Tahnnakai_Temple: "the bound spirits do not instantly open the gates when freed, but instead speak some
// lines of dialogue when you run over to them, and finally cast a spell to open the gates"
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MissionOpener {
    pub model: ModelId,
    /// Where it opens the door from. The player waits there as long as nobody sees it, and one of the same kind far away is another one.
    pub at: Option<Position>,
}

impl MissionOpener {
    /// Where the player waits for the door now.
    pub(super) fn place(&self, agents: &[Agent], me: &Agent) -> Option<Position> {
        let from = self.at.unwrap_or(me.position);
        let away = |agent: &Agent| agent.position.distance_to(from);
        let those = agents.iter().filter(|it| it.model == self.model);
        let those = those.filter(|it| !it.is_dead() && away(it) <= AROUND);
        let nearest = those.min_by(|one, other| away(one).total_cmp(&away(other)));
        nearest.map(|it| it.position).or(self.at)
    }
}

/// A foe that has to die.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MissionFoe {
    pub model: ModelId,
    /// Around this place, as another one of the same kind can be somewhere else.
    pub at: Option<Position>,
}

/// A foe that dies is so close to its place, however far it has followed the party.
const AROUND: f32 = 5_000.0;
/// The player is there from this distance.
const THERE: f32 = 600.0;

/// What has been seen of a goal.
#[derive(Default)]
struct Progress {
    dead: Vec<bool>,
    /// When the player came to the place for the first time since it is the turn of this goal.
    there_at: Option<Duration>,
    is_reached: bool,
}

impl MissionGoal {
    /// Otherwise only the end of the mission ends it.
    pub fn can_be_reached(&self) -> bool {
        !self.dead.is_empty() || self.below.is_some() || self.reach.is_some()
    }

    fn look(
        &self,
        progress: &mut Progress,
        me: Option<&Agent>,
        agents: &[Agent],
        turn: Option<Duration>,
    ) {
        if progress.is_reached {
            return;
        }
        progress.dead.resize(self.dead.len(), false);
        for (prey, is_dead) in self.dead.iter().zip(&mut progress.dead) {
            *is_dead |= agents.iter().any(|agent| {
                let is_there = prey
                    .at
                    .is_none_or(|at| at.distance_to(agent.position) <= AROUND);
                agent.model == prey.model && agent.is_dead() && is_there
            });
        }
        let are_dead = !self.dead.is_empty() && progress.dead.iter().all(|it| *it);
        let is_weak = self.below.is_some_and(|(model, health)| {
            let mut those = agents.iter().filter(|agent| agent.model == model);
            those.any(|agent| agent.health <= health)
        });
        let near = self.reach.zip(me);
        let near = near.filter(|(to, me)| to.distance_to(me.position) <= THERE);
        let is_there = near.is_some_and(|(_, me)| {
            let has_waited = turn.zip(self.waits).is_some_and(|(now, limit)| {
                let there_at = *progress.there_at.get_or_insert(now);
                now.saturating_sub(there_at) >= limit
            });
            self.carries.is_none() || me.weapon_type == 0 || has_waited
        });
        progress.is_reached = are_dead || is_weak || is_there;
    }

    pub(super) fn wanted(&self) -> Vec<ModelId> {
        let below = self.below.map(|(model, _)| model);
        self.dead.iter().map(|it| it.model).chain(below).collect()
    }
}

impl Walker {
    /// Goes for one goal after the other, kills the foes on the way, and searches the map for what is left. A mission that is won or
    /// lost leads to another map, so it ends with [`Ended::MapChanged`]. [`Walker::was_wiped`] tells whether the party died.
    ///
    /// Waits for being revived, and fails when the time is over, as [`Walker::sweep`] does.
    pub fn mission(
        &mut self,
        session: &Session,
        goals: &[MissionGoal],
        limit: Duration,
        between: &mut dyn FnMut() -> Result<()>,
    ) -> Result<Ended> {
        let began = session.now();
        let ended = self.reach_goals(session, goals, limit, between)?;
        if ended != Ended::Done {
            return Ok(ended);
        }
        let rest = Sweep {
            timeout: limit.saturating_sub(session.now().saturating_sub(began)),
            ..Sweep::MISSION
        };
        self.sweep_until(session, &rest, &[], between, None)
    }

    /// The same, but it is done with the last goal, and something else follows.
    pub fn reach_goals(
        &mut self,
        session: &Session,
        goals: &[MissionGoal],
        limit: Duration,
        between: &mut dyn FnMut() -> Result<()>,
    ) -> Result<Ended> {
        let progress: Vec<_> = goals.iter().map(|_| Progress::default()).collect();
        let progress = RefCell::new(progress);
        let is_reached = |number: usize| {
            let Ok(agents) = session.agents() else {
                return false;
            };
            let id = session.player_id().ok();
            let me = agents.iter().find(|agent| Some(agent.id) == id);
            let mut progress = progress.borrow_mut();
            for (place, (goal, progress)) in goals.iter().zip(progress.iter_mut()).enumerate() {
                let turn = (place == number).then(|| session.now());
                goal.look(progress, me, &agents, turn);
            }
            progress.get(number).is_some_and(|it| it.is_reached)
        };
        let began = session.now();
        let left = || Sweep {
            timeout: limit.saturating_sub(session.now().saturating_sub(began)),
            ..Sweep::MISSION
        };
        for (number, goal) in goals.iter().enumerate() {
            if is_reached(number) {
                continue;
            }
            session.info(format!("Next goal: {}", goal.name));
            self.turn_to(goal);
            let until = || is_reached(number);
            let ended = self.sweep_until(session, &left(), &goal.way, between, Some(&until))?;
            if ended != Ended::Done {
                return Ok(ended);
            }
            session.info(format!("Reached: {}", goal.name));
        }
        self.turn_to(&MissionGoal::default());
        Ok(Ended::Done)
    }
}
