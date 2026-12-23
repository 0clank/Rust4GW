//! Who is around.

use gw_core::{Agent, AgentKind, Allegiance, Instance, Position, Result, Session};

use super::here;
use crate::watch::View;

/// Living foes this close to a point, the nearest first. Without a range all that the compass shows, and without a point
/// those around the player.
///
/// The original has two filters: one counts spirits but not idle minions, the other one the reverse. Here spirits do not
/// count. Idle minions do, because idle foes have the same type.
// Utils-Agents.au3: GetFoesInRangeOfAgent, CountFoesInRangeOfAgent, GetNearestEnemyToAgent
pub fn foes(session: &Session, range: Option<f32>, around: Option<Position>) -> Result<Vec<Agent>> {
    here(session, |watch| {
        let view = watch.look()?;
        let center = around.unwrap_or(view.me.position);
        Ok(foes_among(view.agents, range, center))
    })
}

pub(super) fn foes_among(
    mut agents: Vec<Agent>,
    range: Option<f32>,
    center: Position,
) -> Vec<Agent> {
    let distance = |agent: &Agent| agent.position.distance_to(center);
    let range = range.unwrap_or(f32::INFINITY);
    agents.retain(|agent| {
        agent.kind == AgentKind::Living
            && agent.is_enemy()
            && !agent.is_spirit()
            && distance(agent) <= range
    });
    agents.sort_by(|a, b| distance(a).total_cmp(&distance(b)));
    agents
}

/// The other players of the party that are in sight, in the order in which the game has them. Only in explorable areas: in
/// outposts, the game shows all players as one party, so there it is empty.
// Follower.au3: FollowerResolveLeaderID, Utils-Agents.au3: GetParty
pub fn other_players(session: &Session) -> Result<Vec<Agent>> {
    here(session, |watch| {
        if watch.read(|| session.map())?.instance != Instance::Explorable {
            return Ok(Vec::new());
        }
        let View { me, mut agents } = watch.look()?;
        agents.retain(|agent| {
            agent.kind == AgentKind::Living
                && agent.allegiance == Allegiance::Team
                && agent.type_map & Agent::TYPE_PARTY != 0
                && agent.login_number > 0
                && agent.login_number != me.login_number
        });
        Ok(agents)
    })
}

/// The middle of a group: of the foe that is nearest to a point, and of all within this range of it. `None` without foes.
// Utils-Agents.au3: FindMiddleOfFoes. Without foes it gives 0, 0, and the bots then walk there
pub fn middle_of_foes(session: &Session, around: Position, range: f32) -> Result<Option<Position>> {
    let agents = foes(session, None, Some(around))?;
    let Some(nearest) = agents.first().map(|foe| foe.position) else {
        return Ok(None);
    };
    let group = foes_among(agents, Some(range), nearest);
    let sum = group.iter().fold((0.0, 0.0), |(x, y), foe| {
        (x + foe.position.x, y + foe.position.y)
    });
    let count = group.len() as f32;
    Ok(Some(Position::new(sum.0 / count, sum.1 / count)))
}

// Utils-Agents.au3: GetHasHex
const EFFECT_HEX: u32 = 0x800;

// Utils-Agents.au3: GetIsEnchanted
const EFFECT_ENCHANTED: u32 = 0x80;

/// Whether there is an enchantment on it.
pub fn is_enchanted(agent: &Agent) -> bool {
    agent.effects & EFFECT_ENCHANTED != 0
}

// Utils-Agents.au3: GetHasCondition
const EFFECT_CONDITION: u32 = 0x2;

/// Whether it suffers from a condition, such as bleeding.
pub fn has_condition(agent: &Agent) -> bool {
    agent.effects & EFFECT_CONDITION != 0
}

/// Whether there is a hex on it.
pub fn is_hexed(agent: &Agent) -> bool {
    agent.effects & EFFECT_HEX != 0
}
