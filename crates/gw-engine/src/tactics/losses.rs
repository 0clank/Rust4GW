//! Guesses how soon a foe will be dead, from the health that it has lost while the player watched.

use std::collections::{HashMap, VecDeque};
use std::time::Duration;

use gw_core::{Agent, AgentId};

use crate::combat::is_living_foe;

/// Only what it lost in this time counts.
const WINDOW: Duration = Duration::from_secs(3);
/// Health is noted this often at most.
const NOTE_EVERY: Duration = Duration::from_millis(250);
/// What foes lost lately counts as much as this time of watching the one that is attacked.
const USUAL_COUNTS: f32 = 1.5;
/// So much of all health in a second, until some foes have died. In eight recorded vanquishes, 52% of those with 20 to 30% health were
/// dead 1.8 s later.
const FIRST_GUESS: f32 = 0.14;
/// How much the last foe that died changes what is usual.
const LAST_COUNTS: f32 = 0.25;
/// A boss has more health, so it loses a smaller part of it in the same time.
const BOSS_SLOWER: f32 = 3.0;

#[derive(Debug)]
struct Watched {
    /// When it had how much health, the oldest first.
    notes: VecDeque<(Duration, f32)>,
    /// When it was seen with all of its health for the last time.
    whole_at: Option<Duration>,
    is_boss: bool,
}

#[derive(Debug)]
pub(crate) struct Losses {
    foes: HashMap<AgentId, Watched>,
    /// The part of their health that foes lose in a second once the party attacks them.
    usual: f32,
}

impl Default for Losses {
    fn default() -> Self {
        Self {
            foes: HashMap::new(),
            usual: FIRST_GUESS,
        }
    }
}

impl Losses {
    pub fn look(&mut self, agents: &[Agent], now: Duration) {
        for agent in agents {
            if is_living_foe(agent) {
                let watched = self.foes.entry(agent.id).or_insert_with(|| Watched {
                    notes: VecDeque::new(),
                    whole_at: None,
                    is_boss: agent.is_boss(),
                });
                watched.note(agent.health, now);
            } else if agent.is_dead()
                && let Some(watched) = self.foes.remove(&agent.id)
                && !watched.is_boss
                && let Some(at) = watched.whole_at
            {
                let lived = now.saturating_sub(at).as_secs_f32().max(1.0);
                self.usual += (1.0 / lived - self.usual) * LAST_COUNTS;
            }
        }
        // Those that are gone, or that nobody has looked at for a while
        self.foes.retain(|_, watched| {
            let last = watched.notes.back();
            last.is_some_and(|(at, _)| now.saturating_sub(*at) <= 10 * WINDOW)
        });
    }

    /// `None` if nothing says that it will die. The party attacks the one that the player attacks.
    pub fn dies_in(&self, foe: &Agent, is_attacked: bool, now: Duration) -> Option<Duration> {
        let watched = self.foes.get(&foe.id);
        let (lost, time) = watched.map_or((0.0, 0.0), |it| it.lost(foe.health, now));
        let usual = match (is_attacked, foe.is_boss()) {
            (false, _) => 0.0,
            (true, false) => self.usual,
            (true, true) => self.usual / BOSS_SLOWER,
        };
        let each_second = (lost + usual * USUAL_COUNTS) / (time + USUAL_COUNTS);
        let seconds = foe.health / each_second;
        (each_second > 0.0).then(|| Duration::try_from_secs_f32(seconds).ok())?
    }
}

impl Watched {
    fn note(&mut self, health: f32, now: Duration) {
        if health >= 1.0 {
            self.whole_at = Some(now);
        }
        let last = self.notes.back();
        if last.is_some_and(|(at, _)| now.saturating_sub(*at) < NOTE_EVERY) {
            return;
        }
        self.notes.push_back((now, health));
        // The oldest one is from the beginning of the window
        while self
            .notes
            .get(1)
            .is_some_and(|(at, _)| now.saturating_sub(*at) >= WINDOW)
        {
            self.notes.pop_front();
        }
    }

    /// The part of its health that it lost in the window, and the seconds that were watched.
    fn lost(&self, health: f32, now: Duration) -> (f32, f32) {
        let first = self.notes.front();
        first.map_or((0.0, 0.0), |(at, before)| {
            let time = now.saturating_sub(*at).min(WINDOW);
            ((before - health).max(0.0), time.as_secs_f32())
        })
    }
}

#[cfg(test)]
mod tests {
    use gw_core::{AgentKind, Allegiance, Position};

    use super::*;

    const ONE: u32 = 1;

    fn foe(id: u32, health: f32) -> Agent {
        let place = Position::new(0.0, 0.0);
        let mut foe = Agent::new(AgentId(id), AgentKind::Living, Allegiance::Foe, place);
        foe.health = health;
        foe
    }

    /// Looks each half second at one that has this much health then.
    fn watch(losses: &mut Losses, from: u64, health: &[f32]) -> Duration {
        let mut now = Duration::from_secs(from);
        for health in health {
            losses.look(&[foe(ONE, *health)], now);
            now += Duration::from_millis(500);
        }
        now - Duration::from_millis(500)
    }

    fn seconds(time: Option<Duration>) -> f32 {
        time.map_or(f32::INFINITY, |time| time.as_secs_f32())
    }

    #[test]
    fn a_foe_dies_by_what_it_has_lost_in_the_last_seconds() {
        let mut losses = Losses::default();
        // Nothing for a while, and then a tenth in each second
        let health = [1.0, 1.0, 1.0, 1.0, 1.0, 0.95, 0.9, 0.85, 0.8, 0.75, 0.7];
        let now = watch(&mut losses, 10, &health);
        // (0.3 + 0.14 * 1.5) / (3 + 1.5) in a second
        let attacked = seconds(losses.dies_in(&foe(ONE, 0.7), true, now));
        assert!((attacked - 6.18).abs() < 0.05, "{attacked}");
        // Only the heroes hurt it: 0.3 / 4.5
        let other = seconds(losses.dies_in(&foe(ONE, 0.7), false, now));
        assert!((other - 10.5).abs() < 0.05, "{other}");
        assert_eq!(losses.dies_in(&foe(2, 1.0), false, now), None);
    }

    #[test]
    fn foes_that_died_tell_how_fast_the_party_kills() {
        let mut losses = Losses::default();
        let before = seconds(losses.dies_in(&foe(2, 1.0), true, Duration::ZERO));
        assert!((before - 7.14).abs() < 0.05, "{before}");
        let now = watch(&mut losses, 10, &[1.0, 0.8, 0.6, 0.4]) + Duration::from_millis(500);
        let mut dead = foe(ONE, 0.0);
        dead.effects = Agent::EFFECT_DEAD;
        // Seen twice, but it counts once: 0.14 + (0.5 - 0.14) / 4
        losses.look(&[dead.clone()], now);
        losses.look(&[dead], now);
        let after = seconds(losses.dies_in(&foe(2, 1.0), true, now));
        assert!((after - 4.35).abs() < 0.05, "{after}");
        let mut boss = foe(3, 1.0);
        boss.type_map = Agent::TYPE_BOSS;
        let boss = seconds(losses.dies_in(&boss, true, now));
        assert!((boss - 3.0 * 4.35).abs() < 0.1, "{boss}");
    }
}
