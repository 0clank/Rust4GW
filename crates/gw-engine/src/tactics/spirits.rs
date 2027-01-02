//! Which spirits the player has made. The game tells of what kind a spirit is, but not whether a hero has made it.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use gw_core::{Agent, AgentId, Allegiance, Position, SkillId, range};
use gw_data::spirits::can_be_of;

use crate::combat::is_living_foe;

/// A spirit is there so long after its skill at the latest.
const APPEARS_WITHIN: Duration = Duration::from_millis(1_500);

/// On the way to the next foes, spirits this far away are brought along. `Summon Spirits` reaches up to 5000, and the player
/// walks about 300 in a second.
const CALLED_FROM: f32 = 4_000.0;
/// With a foe this close they are needed soon, and `Summon Spirits` should be ready then. So they are only called before that if they would
/// be out of its range otherwise.
const FIGHT_NEAR: f32 = 2_500.0;
const LAST_CALL: f32 = 4_700.0;

/// The spirits of one skill.
#[derive(Debug)]
pub(super) struct Made {
    /// Empty as long as none was seen.
    pub ids: Vec<AgentId>,
    /// How far they attack or help.
    pub reach: f32,
    at: Duration,
    /// Where the player stood.
    place: Position,
    /// Spirits that were there before.
    others: HashSet<AgentId>,
}

#[derive(Debug, Default)]
pub(super) struct Spirits {
    made: HashMap<SkillId, Made>,
}

fn is_spirit(agent: &Agent) -> bool {
    agent.allegiance == Allegiance::Spirit && !agent.is_dead()
}

/// One that can come from the skill has appeared where the player stands.
pub(super) fn has_new_spirit(skill: SkillId, before: &[Agent], now: &[Agent], me: &Agent) -> bool {
    now.iter().any(|agent| {
        is_spirit(agent)
            && can_be_of(agent.model, skill)
            && agent.distance_to(me) <= range::exact::NEARBY
            && !before.iter().any(|old| old.id == agent.id)
    })
}

impl Spirits {
    pub fn made(&self) -> &HashMap<SkillId, Made> {
        &self.made
    }

    /// The player has just used a skill that makes spirits. `me` and `agents` are from before that.
    pub fn called(
        &mut self,
        skill: SkillId,
        reach: f32,
        me: &Agent,
        agents: &[Agent],
        now: Duration,
    ) {
        let spirits = agents.iter().filter(|agent| is_spirit(agent));
        let made = Made {
            ids: Vec::new(),
            reach,
            at: now,
            place: me.position,
            others: spirits.map(|agent| agent.id).collect(),
        };
        self.made.insert(skill, made);
    }

    /// Some that live are so far from the player that they will soon be out of range of what brings them back.
    pub fn are_leaving(&self, me: &Agent, agents: &[Agent]) -> bool {
        let ids = || self.made.values().flat_map(|made| &made.ids);
        let mut foes = agents.iter().filter(|agent| is_living_foe(agent));
        let is_fight_near = foes.any(|foe| foe.distance_to(me) <= FIGHT_NEAR);
        let from = if is_fight_near {
            LAST_CALL
        } else {
            CALLED_FROM
        };
        agents.iter().any(|agent| {
            (from..=range::exact::PARTY).contains(&agent.distance_to(me))
                && is_spirit(agent)
                && ids().any(|id| *id == agent.id)
        })
    }

    /// Finds those that have appeared where the player stood. Dead ones stay in the list, so that it can be seen that one is missing.
    pub fn look(&mut self, agents: &[Agent], now: Duration) {
        let known = self.made.values().flat_map(|made| &made.ids);
        let known: HashSet<AgentId> = known.copied().collect();
        for (skill, made) in &mut self.made {
            if !made.ids.is_empty() || now.saturating_sub(made.at) > APPEARS_WITHIN {
                continue;
            }
            let new = agents.iter().filter(|agent| {
                is_spirit(agent)
                    // Those of a hero who stands beside the player appear there too
                    && can_be_of(agent.model, *skill)
                    && !made.others.contains(&agent.id)
                    && !known.contains(&agent.id)
                    && agent.position.distance_to(made.place) <= range::exact::NEARBY
            });
            made.ids = new.map(|agent| agent.id).collect();
        }
    }
}
