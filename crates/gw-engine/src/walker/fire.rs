//! Leads those who come along, such as Master Togo, out of the fire.
//!
//! They stand where a spell burns the ground until it is over, but they follow the player. So the player walks away for a moment.

use std::collections::{HashMap, VecDeque};
use std::time::Duration;

use gw_core::{Agent, AgentId, Position, range};

use super::{Stops, Walked, Walker};
use crate::pathing::{CellId, Search};
use crate::watch::{self, View, Watch};

/// Somebody burns who has lost this part of the health within this time. In simulated runs of Tahnnakai Temple one spell of a Temple
/// Guardian took 5 to 8% of Master Togo's health each second. With 0.08 instead of 0.12 the bot won 61 of 80 and not 57.
const LOST: f32 = 0.08;
const WITHIN: Duration = Duration::from_secs(3);
/// Only those this close to the player are led. The others do not come along, or stand somewhere else.
const COMES_ALONG: f32 = 500.0;
/// The player walks this far, so that they follow: in recordings they left a fight when the player was 480 to 800 away. In the recording of
/// that mission the user went from 210 to 550 away from the middle of the fire within 5 s, and Brother Mhenlo came after him.
const WAY: (f32, f32) = (500.0, 750.0);
/// So long the player stays there. The fire of the Temple Guardians burns for 5 and 7 seconds.
const STAYS: Duration = Duration::from_secs(3);
/// And so long nobody is led out again.
const PAUSE: Duration = Duration::from_secs(5);
/// The next fire falls on those who fight, so they are not close to the new place.
const CROWD: f32 = 350.0;

#[derive(Debug, Default)]
pub(super) struct Fires {
    /// When whom had how much health, the oldest first.
    notes: HashMap<AgentId, VecDeque<(Duration, f32)>>,
    burning: Option<AgentId>,
    led_at: Option<Duration>,
}

impl Fires {
    /// Whether somebody who comes along burns now.
    pub fn look(&mut self, view: &View, now: Duration) -> bool {
        let is_along =
            |agent: &&Agent| agent.is_npc() && agent.distance_to(&view.me) <= COMES_ALONG;
        let along: Vec<_> = view.agents.iter().filter(is_along).collect();
        self.notes
            .retain(|id, _| along.iter().any(|it| it.id == *id));
        let is_pause = self.led_at.is_some_and(|at| now.saturating_sub(at) < PAUSE);
        self.burning = None;
        for agent in along {
            let notes = self.notes.entry(agent.id).or_default();
            notes.push_back((now, agent.health));
            while notes
                .front()
                .is_some_and(|(at, _)| now.saturating_sub(*at) > WITHIN)
            {
                notes.pop_front();
            }
            let most = notes.iter().map(|(_, health)| *health).fold(0.0, f32::max);
            if !is_pause && most - agent.health >= LOST {
                self.burning = Some(agent.id);
            }
        }
        self.burning.is_some()
    }

    pub fn who(&self) -> Option<AgentId> {
        self.burning
    }
}

impl Walker {
    /// Walks to a place that is not much nearer to the foes and away from those who fight, and waits there for whoever follows.
    pub(super) fn lead_out(&mut self, watch: &Watch, who: AgentId) -> watch::Result<()> {
        let session = watch.session;
        self.fires.burning = None;
        self.fires.notes.clear();
        self.fires.led_at = Some(session.now());
        let view = watch.look()?;
        let Some(search) = self.search_from(&view.me) else {
            return Ok(());
        };
        let Some(led) = view.agents.iter().find(|agent| agent.id == who) else {
            return Ok(());
        };
        let Some(to) = self.place_out(&view, led.position, &search) else {
            return Ok(());
        };
        let at = self.ground.center(to);
        session.info(format!(
            "Leading somebody out of the fire to {:.0}, {:.0}",
            at.x, at.y
        ));
        if self.walk_way(watch, &search, to, Stops::default())? == Walked::Arrived {
            let begin = session.now();
            while session.now().saturating_sub(begin) < STAYS {
                session.sleep(Duration::from_millis(250))?;
                if watch.me()?.is_dead() {
                    break;
                }
            }
        }
        Ok(())
    }

    fn place_out(&self, view: &View, from: Position, search: &Search) -> Option<CellId> {
        let ground = &self.ground;
        let me = &view.me;
        let mine = ground.nearest_walkable(me.position, Some(me.plane), 3)?;
        let (near, far) = WAY;
        let steps = (2.0 * far / ground.square_size()).ceil() as u32;
        let foes: Vec<_> = view.agents.iter().filter(|it| it.is_enemy()).collect();
        let friends = view.agents.iter().filter(|it| {
            !it.is_enemy() && !it.is_dead() && !it.is_npc() && it.id != me.id && it.health > 0.0
        });
        let friends: Vec<_> = friends.collect();
        let nearest = |at: Position| {
            let far = foes.iter().map(|foe| foe.position.distance_to(at));
            far.fold(f32::MAX, f32::min)
        };
        let now = nearest(me.position);
        let cost = |cell: &CellId| {
            let at = ground.center(*cell);
            let length = search.length_to(*cell)?;
            if at.distance_to(from) < near || length > 2.0 * far {
                return None;
            }
            let foe = nearest(at);
            let calm = foes
                .iter()
                .filter(|it| !it.is_fighting() && it.position.distance_to(at) < range::MOB_AGGRO);
            let crowd = friends
                .iter()
                .filter(|it| it.position.distance_to(at) < CROWD);
            let closer = (now.min(range::MOB_AGGRO) - foe).max(0.0);
            let beyond = (foe - range::SPELLCAST).max(0.0);
            Some(
                2_000.0 * calm.count() as f32
                    + 100.0 * crowd.count() as f32
                    + 3.0 * closer
                    + 0.5 * beyond
                    + 0.3 * length,
            )
        };
        let cells = ground.cells_within(mine, steps, far).into_iter();
        let cells = cells.filter_map(|cell| Some((cell, cost(&cell)?)));
        let best = cells.min_by(|(_, a), (_, b)| a.total_cmp(b));
        best.map(|(cell, _)| cell)
    }
}
