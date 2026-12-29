//! How far a run is: which of its maps the party has been to, where the player has gone, and which foes are still alive. Most runs are over
//! when the party leaves the map. A bot of a farm can go on through an exit.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gw_core::{AgentId, MapId, Position};
use gw_sim::{TICK, World};

use super::farms::{Leg, Way};
use super::{FASTEST, LOOK, Place};

/// Foes of all maps of a run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub killed: usize,
    pub left: usize,
    /// Those that never came out, because nobody was near.
    pub hidden: usize,
}

pub struct Journey {
    /// All maps that the bot wants to go to, one after the other. It can come to one of them twice.
    maps: Vec<MapId>,
    /// What a farm does on each of them. Without it, all foes count.
    legs: Option<Vec<Leg>>,
    /// The foes that count on each map, while the party has not been there yet.
    waiting: Vec<usize>,
    /// When the party came to those maps on which it has been.
    came: Vec<Duration>,
    /// The foes that the farm wants to kill, on all maps that it has come to.
    wanted: BTreeSet<AgentId>,
    places: Vec<(Duration, Position)>,
}

pub type Shared = Arc<Mutex<Journey>>;

impl Journey {
    /// `places` are the maps of the run, each once.
    pub fn new(way: Option<&Way>, places: &[Place]) -> Self {
        let legs = way.map(|way| way.legs.clone());
        let maps: Vec<_> = match &legs {
            Some(legs) => legs.iter().map(|leg| leg.map).collect(),
            None => places.first().iter().map(|place| place.id).collect(),
        };
        let foes_of = |leg: &Leg| {
            let place = places.iter().find(|place| place.id == leg.map);
            let foes = place.iter().flat_map(|place| &place.foes);
            let foes = foes.filter_map(gw_sim::Foe::begins_at);
            foes.filter(|at| leg.is_for(*at)).count()
        };
        let waiting = legs.iter().flatten().map(foes_of).collect();
        Self {
            maps,
            legs,
            waiting,
            came: Vec::new(),
            wanted: BTreeSet::new(),
            places: Vec::new(),
        }
    }

    /// The party has left the last map, or has gone somewhere else than the bot wanted.
    pub fn is_over(&self, world: &World) -> bool {
        let left = world.left_behind();
        let mut went = left.iter().zip(self.maps.iter().skip(1));
        left.len() >= self.maps.len().max(1) || went.any(|(left, next)| left.to != *next)
    }

    /// Whether it counts if this foe dies.
    pub fn wants(&self, foe: AgentId) -> bool {
        self.legs.is_none() || self.wanted.contains(&foe)
    }

    pub fn is_farm(&self) -> bool {
        self.legs.is_some()
    }

    /// When it came to which map.
    pub fn stays(&self) -> impl Iterator<Item = (Duration, MapId)> {
        self.came.iter().copied().zip(self.maps.iter().copied())
    }

    pub fn count(&self, world: &World) -> Count {
        let behind = world.left_behind();
        // Whoever is on another map now has nothing to do with the run
        let foes = if self.is_over(world) {
            Vec::new()
        } else {
            world.foes()
        };
        let (dead, living): (Vec<_>, Vec<_>) = foes.iter().partition(|foe| foe.is_dead());
        let before = behind.iter().take(self.maps.len().max(1));
        let living = living.iter().map(|foe| foe.id);
        let living = living.chain(before.clone().flat_map(|it| it.living_foes.clone()));
        let later: usize = self.waiting.iter().skip(self.came.len()).sum();
        let hidden = match (&self.legs, self.is_over(world)) {
            (Some(_), _) => 0,
            (None, true) => before.clone().map(|it| it.hidden_foes).sum(),
            (None, false) => world.hidden_foes(),
        };
        Count {
            killed: dead.len() + before.map(|it| it.dead_foes).sum::<usize>(),
            left: living.filter(|foe| self.wants(*foe)).count() + later,
            hidden,
        }
    }

    /// How far the player has walked, and how long it took.
    pub fn walked(&self) -> (f32, Duration) {
        let steps = self.places.windows(2);
        // Nobody walks so far in that time: a shrine brought them there. And nobody walks while a map loads
        let steps = steps.filter(|step| step[1].0 - step[0].0 <= LOOK);
        let steps = steps.map(|step| step[0].1.distance_to(step[1].1));
        let way = steps.filter(|step| *step <= FASTEST * LOOK.as_secs_f32());
        let last = self.places.last().map_or(Duration::ZERO, |it| it.0);
        (way.sum(), last)
    }

    /// The party has come to its next map, and the foes stand where they begin.
    fn arrive(&mut self, world: &World) {
        if let Some(leg) = self.legs.iter().flatten().nth(self.came.len()) {
            let foes = world.foes().into_iter();
            let foes = foes.filter(|foe| leg.is_for(foe.position));
            self.wanted.extend(foes.map(|foe| foe.id));
        }
        self.came.push(world.now());
    }
}

/// Notes where the player is, again and again, until the run is over.
pub fn follow(world: &mut World, journey: Shared) {
    let mut next = LOOK;
    if let Ok(mut journey) = journey.lock() {
        if journey.is_over(world) {
            return;
        }
        match world.player() {
            Some(player) => {
                if journey.came.len() == world.left_behind().len() {
                    journey.arrive(world);
                }
                journey.places.push((world.now(), player.position));
            }
            // It loads. Foes should not have gone anywhere when the party is there
            None => next = TICK,
        }
    }
    world.after(next, |world| follow(world, journey));
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use gw_core::{Command, Control, Session};
    use gw_sim::{Character, Foe, Map, Scenario};

    /// 1,000 to the first exit and 500 to the second one, and both lead 5,000 away from there.
    #[test]
    fn a_run_goes_on_until_the_party_leaves_its_last_map() {
        let at = |x: f32| Position::new(x, 0.0);
        let [first, second, behind] = [1, 2, 3].map(MapId);
        let foe = |x: f32| Foe::at(x, 0.0).notices(0.0);
        let one = Map::explorable(first, at(0.0)).foe(foe(-900.0));
        let two = Map::explorable(second, at(0.0)).foe(foe(9_000.0));
        let two = two.foe(foe(9_500.0)).exit(at(6_500.0), behind, at(0.0));
        let sim = Scenario::new(one.exit(at(1_000.0), second, at(6_000.0)))
            .map(two)
            .map(Map::explorable(behind, at(0.0)).foe(foe(-900.0)))
            .player(Character::new())
            .start();
        let journey = Arc::new(Mutex::new(Journey {
            maps: vec![first, second],
            ..Journey::new(None, &[])
        }));
        let own = journey.clone();
        sim.world(|world| follow(world, own));
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let walk = |x: f32| {
            session.send(Command::Move(at(x))).unwrap();
            session.sleep(Duration::from_secs(20)).unwrap();
        };
        let is_over = || sim.world(|world| journey.lock().unwrap().is_over(world));
        let count = || sim.world(|world| journey.lock().unwrap().count(world));

        walk(1_000.0);
        assert!(!is_over());
        assert_eq!((count().killed, count().left), (0, 3));
        walk(6_500.0);
        assert!(is_over());
        // The foe behind the last exit has nothing to do with it
        assert_eq!((count().killed, count().left), (0, 3));

        let journey = journey.lock().unwrap();
        let stays: Vec<_> = journey.stays().collect();
        assert_eq!(
            stays.iter().map(|it| it.1).collect::<Vec<_>>(),
            [first, second]
        );
        // 1,000 at 288 a second, and then it loads
        assert!(
            (3_400..15_000).contains(&stays[1].0.as_millis()),
            "{stays:?}"
        );
        let (way, lasted) = journey.walked();
        // It looks every half a second, and an exit takes the player a bit before it
        assert!((1_000.0..=1_500.0).contains(&way), "{way}");
        assert!((20..30).contains(&lasted.as_secs()), "{lasted:?}");
    }
}
