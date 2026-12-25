//! Chooses foes among the agents, and says how far they are followed.

use gw_core::{Agent, AgentKind, Allegiance, Position, range};

/// Foes further away than this from the path are left alone, on top of the range in which foes are fought.
// Utils.au3: MOVE_LEASH_MARGIN
const MARGIN: f32 = 500.0;

/// Foes outside this circle are left alone, so that those that run away are not chased.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leash {
    pub center: Position,
    pub range: f32,
}

impl Leash {
    pub fn holds(&self, agent: &Agent) -> bool {
        self.center.distance_to(agent.position) <= self.range
    }
}

/// True without a leash.
// Utils.au3: IsWithinLeash
pub(crate) fn is_within(leash: Option<Leash>, agent: &Agent) -> bool {
    leash.is_none_or(|leash| leash.holds(agent))
}

/// The straight way from one point to another, and how much of it is done.
pub(crate) struct Path {
    start: Position,
    end: Position,
    /// From 0 to 1. Never goes down: a foe that runs back along the path is not followed.
    progress: f32,
}

impl Path {
    pub fn new(start: Position, end: Position) -> Self {
        Self {
            start,
            end,
            progress: 0.0,
        }
    }

    /// The leash around the point of the path that the player has reached.
    // Utils.au3: ComputePathLeash
    pub fn leash(&mut self, me: Position, fight_range: f32) -> Leash {
        let (x, y) = (self.end.x - self.start.x, self.end.y - self.start.y);
        let squared_length = x * x + y * y;
        if squared_length > 0.0 {
            let done = (me.x - self.start.x) * x + (me.y - self.start.y) * y;
            self.progress = self.progress.max(done / squared_length).min(1.0);
        }
        let reached = Position::new(
            self.start.x + self.progress * x,
            self.start.y + self.progress * y,
        );
        let range = fight_range + MARGIN;
        // Far away from the path, after a long way around or being revived elsewhere: fight around the player
        let is_far = me.distance_to(reached) > range + fight_range;
        Leash {
            center: if is_far { me } else { reached },
            range,
        }
    }
}

/// The nearest living foe within the leash that the compass shows.
// Utils-Agents.au3: GetNearestAgentToAgent with EnemyAgentFilter, Utils.au3: IsEnemyWithinFightLeash
pub(crate) fn nearest_enemy<'a>(
    agents: &'a [Agent],
    me: &Agent,
    leash: Option<Leash>,
) -> Option<&'a Agent> {
    enemies(agents, me, leash).into_iter().next()
}

/// The same, all of them, the nearest first.
pub(crate) fn enemies<'a>(agents: &'a [Agent], me: &Agent, leash: Option<Leash>) -> Vec<&'a Agent> {
    let is_one = |agent: &&Agent| {
        agent.kind == AgentKind::Living
            && agent.is_enemy()
            && is_within(leash, agent)
            && agent.distance_to(me) <= range::exact::PARTY
    };
    let mut enemies: Vec<_> = agents.iter().filter(is_one).collect();
    enemies.sort_by(|a, b| a.distance_to(me).total_cmp(&b.distance_to(me)));
    enemies
}

/// Number of living foes around the player and within the leash.
///
/// Not quite those of [`nearest_enemy`]: spirits do not count here.
// Utils-Agents.au3: CountNPCsInRangeOfCoords
pub(crate) fn count_foes(agents: &[Agent], me: &Agent, range: f32, leash: Option<Leash>) -> usize {
    foes_around(agents, me, range, leash).count()
}

/// Those that [`count_foes`] counts.
pub(crate) fn foes_around<'a>(
    agents: &'a [Agent],
    me: &Agent,
    range: f32,
    leash: Option<Leash>,
) -> impl Iterator<Item = &'a Agent> {
    agents
        .iter()
        .filter(|agent| agent.kind == AgentKind::Living && agent.allegiance == Allegiance::Foe)
        .filter(|agent| !agent.has_no_health() && !agent.is_dead() && !agent.is_spirit())
        .filter(move |agent| is_within(leash, agent) && agent.distance_to(me) <= range)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gw_core::AgentId;

    fn at(x: f32, y: f32) -> Position {
        Position::new(x, y)
    }

    fn agent(id: u32, x: f32, allegiance: Allegiance) -> Agent {
        Agent::new(AgentId(id), AgentKind::Living, allegiance, at(x, 0.0))
    }

    #[test]
    fn the_leash_moves_along_the_path_but_not_back() {
        let mut path = Path::new(at(0.0, 0.0), at(4_000.0, 0.0));
        let leash = path.leash(at(1_000.0, 300.0), 1_500.0);
        assert_eq!(leash.center, at(1_000.0, 0.0));
        assert_eq!(leash.range, 2_000.0);

        assert_eq!(path.leash(at(500.0, 0.0), 1_500.0).center, at(1_000.0, 0.0));
        // Past the end it stays there
        assert_eq!(
            path.leash(at(5_000.0, 0.0), 1_500.0).center,
            at(4_000.0, 0.0)
        );
    }

    #[test]
    fn far_from_the_path_the_leash_is_around_the_player() {
        let mut path = Path::new(at(0.0, 0.0), at(4_000.0, 0.0));
        // Up to 2000 + 1500 away it stays on the path
        let near = path.leash(at(0.0, 3_500.0), 1_500.0);
        assert_eq!(near.center, at(0.0, 0.0));
        let far = path.leash(at(0.0, 3_501.0), 1_500.0);
        assert_eq!(far.center, at(0.0, 3_501.0));
    }

    #[test]
    fn a_path_without_length_has_its_leash_at_the_start() {
        let mut path = Path::new(at(5.0, 5.0), at(5.0, 5.0));
        assert_eq!(path.leash(at(0.0, 0.0), 1_500.0).center, at(5.0, 5.0));
    }

    #[test]
    fn the_nearest_enemy_is_alive_and_a_foe_within_the_leash() {
        let me = agent(1, 0.0, Allegiance::Team);
        let mut dead = agent(2, 100.0, Allegiance::Foe);
        dead.effects = Agent::EFFECT_DEAD;
        let npc = agent(3, 200.0, Allegiance::Npc);
        let behind = agent(4, -300.0, Allegiance::Foe);
        let ahead = agent(5, 400.0, Allegiance::Foe);
        let agents = [me.clone(), dead, npc, ahead, behind];

        let nearest = |leash| nearest_enemy(&agents, &me, leash).map(|foe| foe.id);
        assert_eq!(nearest(None), Some(AgentId(4)));
        let leash = Leash {
            center: at(500.0, 0.0),
            range: 500.0,
        };
        assert_eq!(nearest(Some(leash)), Some(AgentId(5)));
    }

    // Spirits are fought when they are nearest, but no fight lasts because of them
    #[test]
    fn spirits_are_targets_but_do_not_count() {
        let me = agent(1, 0.0, Allegiance::Team);
        let mut spirit = agent(2, 100.0, Allegiance::Foe);
        spirit.type_map = 0x44000;
        let agents = [spirit];
        assert!(nearest_enemy(&agents, &me, None).is_some());
        assert_eq!(count_foes(&agents, &me, 1_500.0, None), 0);
    }
}
