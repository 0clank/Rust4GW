//! What a party does on a map besides going somewhere: waiting, holding a place, following somebody, and leaving.

use std::time::Duration;

use gw_api::npc::{NpcFilter, find_npc};
use gw_api::travel::{push_out, wait_for_exit, wait_for_map};
use gw_core::{Command, Error, MapId, ModelId, Position, Result, Session};

use super::{GoOptions, Walked, Walker};
use crate::Ended;
use crate::cinematics::{LOADING_LIMIT, wait_loaded};
use crate::tactics::fallen;
use crate::targets::{foes_around, nearest_enemy};
use crate::watch::{self, Around, Halt, Watch, finish};

/// How to stay around a point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold {
    pub at: Position,
    /// Foes this close to the point are gone to and killed.
    pub radius: f32,
    /// Done after this time without foes. `None`: stay until the time is up.
    pub quiet: Option<Duration>,
    /// Done as soon as an NPC of this model is at this place. If none comes, the player goes on when the time is up.
    pub until: Option<(ModelId, Position)>,
    pub limit: Duration,
}

/// How to follow somebody who walks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Follow {
    pub npc: NpcFilter,
    /// The end of the way.
    pub until: Position,
    /// Done this close to the end.
    pub radius: f32,
    /// Stay this close to the NPC.
    pub range: f32,
    pub limit: Duration,
}

/// Further away from the point, the player goes back to it.
// CampaignStory.au3: CampaignStoryHold
const AWAY: f32 = 700.0;
/// Whoever is waited for is there when it is this close to the place. In a recording Master Togo stopped within 10 of his places.
const THERE: f32 = 150.0;
/// An NPC that may be followed from this far can also be left for a moment, to fight with all skills. Closer ones protect the player.
const FIGHTS_BESIDE: f32 = 600.0;
/// Nobody who can be followed is out of sight for so long.
const GONE: Duration = Duration::from_secs(30);
/// The way to an exit ends up to this far from it, for example at the edge of the ground.
// TitleTour.au3: TITLE_TOUR_EXIT_FAR
const EXIT_FAR: f32 = 1_500.0;
/// The exit as the game has it can be this far from the point given for it.
// CampaignStory.au3: CAMPAIGN_STORY_EXIT_RANGE
const EXIT_RANGE: f32 = 2_500.0;
/// A place this close to an exit means the exit.
const AT_EXIT: f32 = 600.0;
// TitleTour.au3: TitleTourWalkOut
const PUSHES: u32 = 4;
// TitleTour.au3: TITLE_TOUR_MAX_STUCK
const EXIT_FAILURES: u32 = 10;

impl Walker {
    /// Waits, and fights the foes that come.
    // CampaignStory.au3: CampaignStoryWait
    pub fn wait(&mut self, session: &Session, time: Duration) -> Result<Ended> {
        finish((|| {
            let watch = self.on_map(session)?;
            self.wait_here(&watch, time)?;
            Ok(Ended::Done)
        })())
    }

    pub(crate) fn wait_here(&mut self, watch: &Watch, time: Duration) -> watch::Result<()> {
        let session = watch.session;
        let start = session.now();
        loop {
            self.wait_while_dead(watch)?;
            self.fight_here(watch)?;
            let left = time.saturating_sub(session.now().saturating_sub(start));
            if left.is_zero() {
                return Ok(());
            }
            session.sleep(left.min(Duration::from_millis(250)))?;
        }
    }

    /// Kills the foes that come close, wherever the player stands. False if there are none.
    pub(crate) fn fight_here(&mut self, watch: &Watch) -> watch::Result<bool> {
        let view = watch.look()?;
        let mut foes = foes_around(&view.agents, &view.me, self.fights.range, None);
        // Most of the time there are none, and looking for the ways takes a while
        if foes.all(|foe| self.unkilled.contains_key(&foe.id))
            && fallen(&view, &self.left_dead).is_empty()
        {
            return Ok(false);
        }
        self.look_at_doors(watch.session)?;
        let search = self.search_from(&view.me);
        self.fight(watch, search.as_ref())
    }

    /// Stays around a point and kills the foes near it. [`Ended::TimeLimit`] if there are still some at the end.
    // CampaignStory.au3: CampaignStoryHold
    pub fn hold(&mut self, session: &Session, hold: &Hold) -> Result<Ended> {
        finish((|| {
            let watch = self.on_map(session)?;
            let start = session.now();
            let mut quiet_since = start;
            let mut around = Around::new(session);
            while session.now().saturating_sub(start) < hold.limit {
                self.wait_while_dead(&watch)?;
                if let Some((model, at)) = hold.until {
                    let npc = NpcFilter {
                        at: Some(at),
                        model: Some(model),
                    };
                    let found = watch.read(|| find_npc(session, &npc))?;
                    if found.is_some_and(|it| it.position.distance_to(at) <= THERE) {
                        return Ok(Ended::Done);
                    }
                }
                if self.fight_here(&watch)? {
                    quiet_since = session.now();
                    continue;
                }
                let view = watch.look()?;
                let foes = view.agents.iter().filter(|agent| {
                    agent.is_enemy()
                        && !self.is_given_up(agent)
                        && agent.position.distance_to(hold.at) < hold.radius
                });
                let distance = |agent: &gw_core::Agent| agent.position.distance_to(hold.at);
                let foe = foes.min_by(|a, b| distance(a).total_cmp(&distance(b)));
                if let Some(foe) = foe {
                    match self.walk_once(&watch, foe.position, &mut around)? {
                        Walked::Stuck => {
                            session.info(format!("Giving up foe {}: no way to it", foe.id));
                            self.given_up.insert(foe.id, foe.position);
                        }
                        _ => quiet_since = session.now(),
                    }
                    continue;
                }
                let quiet = session.now().saturating_sub(quiet_since);
                if hold.quiet.is_some_and(|wanted| quiet > wanted) {
                    return Ok(Ended::Done);
                }
                if view.me.position.distance_to(hold.at) > AWAY {
                    self.walk_once(&watch, hold.at, &mut around)?;
                }
                session.sleep(Duration::from_millis(500))?;
            }
            if hold.until.is_some() {
                session.warn("Nobody came to the place to wait for, going on");
                return Ok(Ended::Done);
            }
            if hold.quiet.is_none() {
                return Ok(Ended::Done);
            }
            session.warn("There are still foes around, going on");
            Ok(Ended::TimeLimit)
        })())
    }

    /// Stays next to an NPC that walks, until it has brought the player near a point.
    ///
    /// Fails if it is dead or gone, because it does not come back before the map is entered again. It walks on by itself, so also a
    /// [careful](Walker::be_careful) party neither draws foes away from it nor rests.
    // CampaignStory.au3: CampaignStoryFollow, which waits for it until the time is over and only attacks
    pub fn follow(&mut self, session: &Session, follow: &Follow) -> Result<Ended> {
        let is_careful = std::mem::take(&mut self.is_careful);
        let ended = self.stay_beside(session, follow);
        self.is_careful = is_careful;
        ended
    }

    fn stay_beside(&mut self, session: &Session, follow: &Follow) -> Result<Ended> {
        finish((|| {
            let watch = self.on_map(session)?;
            let start = session.now();
            let mut around = Around::new(session);
            // Where the NPC was last, and when
            let (mut last, mut seen_at) = (None, start);
            while session.now().saturating_sub(start) < follow.limit {
                self.wait_while_dead(&watch)?;
                let view = watch.look()?;
                let me = &view.me;
                if me.position.distance_to(follow.until) < follow.radius {
                    return Ok(Ended::Done);
                }
                if let Some(npc) = watch.read(|| find_npc(session, &follow.npc))? {
                    (last, seen_at) = (Some(npc.position), session.now());
                    if npc.distance_to(me) > follow.range {
                        let next = self.next_step_to(me, &npc).unwrap_or(npc.position);
                        watch.send(Command::Move(next))?;
                    } else if follow.range >= FIGHTS_BESIDE {
                        self.fight_here(&watch)?;
                        seen_at = session.now();
                    } else {
                        // The heroes fight, and the player helps without leaving the NPC
                        let foe = nearest_enemy(&view.agents, me, None);
                        if let Some(foe) = foe.filter(|foe| foe.distance_to(me) < follow.range) {
                            watch.send(Command::Attack(foe.id))?;
                        }
                    }
                } else if self.fight_here(&watch)? {
                    seen_at = session.now();
                } else if let Some(last) = last.filter(|at| me.position.distance_to(*at) > THERE)
                    && self.walk_once(&watch, last, &mut around)? != Walked::Stuck
                {
                    // Back from a shrine, or from a fight
                    seen_at = session.now();
                } else if session.now().saturating_sub(seen_at) > GONE {
                    let gone = "the one to follow is dead or gone";
                    return Err(Error::Failed(gone.into()).into());
                }
                session.sleep(Duration::from_millis(400))?;
            }
            Err(Error::Timeout {
                what: "following the NPC".into(),
                limit: follow.limit,
            }
            .into())
        })())
    }

    /// Walks out of the map through the exit near a point, fighting on the way, and waits for the next map.
    ///
    /// [`Ended::MapChanged`] if the player left before it was near the exit.
    // CampaignStory.au3: CampaignStoryExit, TitleTour.au3: TitleTourWalkOut
    pub fn exit(&mut self, session: &Session, at: Position, to: MapId) -> Result<Ended> {
        self.leave(session, at, &|exit| wait_for_exit(session, exit, to))
    }

    /// The same wherever the exit leads. The map behind it has loaded then. An exit into another part of the same map does not
    /// count.
    // TitleTour.au3: TitleTourTakeExit
    pub fn exit_anywhere(&mut self, session: &Session, at: Position) -> Result<Ended> {
        let from = (self.map.id, self.map.instance);
        self.leave(session, at, &|_| {
            let what = "loading the map behind the exit";
            session.wait_until(what, LOADING_LIMIT, Duration::from_millis(250), || {
                let now = session.map()?;
                Ok(now.loaded && (now.id, now.instance) != from)
            })?;
            let map = wait_loaded(session)?;
            wait_for_map(session, map.id, LOADING_LIMIT)
        })
    }

    /// Whether an exit out of this map is right there. The ground tells it.
    pub fn has_exit_at(&self, at: Position) -> bool {
        let exits = self.ground.closed_exits();
        exits.iter().any(|exit| exit.distance_to(at) < AT_EXIT)
    }

    /// `arrive` waits for the next map. It gets the place of the exit.
    fn leave(
        &mut self,
        session: &Session,
        at: Position,
        arrive: &dyn Fn(Position) -> Result<()>,
    ) -> Result<Ended> {
        finish((|| {
            let watch = self.on_map(session)?;
            let from = watch.read(|| session.map())?;
            // As the game has it: only the ground around that one is opened
            let known = self.ground.closed_exits().iter().copied();
            let near = known.filter(|exit| exit.distance_to(at) < EXIT_RANGE);
            let exit = near
                .min_by(|a, b| a.distance_to(at).total_cmp(&b.distance_to(at)))
                .unwrap_or(at);
            // A few exits take the player before it is there
            let ends = [Some(exit), self.ground.early_place_of(exit)];
            self.unblock_all();
            self.ground.open_exit(exit);
            let options = GoOptions {
                failures: EXIT_FAILURES,
                close_enough: EXIT_FAR,
                ..GoOptions::default()
            };
            let mut around = Around::new(session);
            for _ in 0..PUSHES {
                match self.go(&watch, exit, &options) {
                    // The way often ends in the exit. From elsewhere, the party was sent away
                    Err(Halt::MapChanged) => return self.has_left_through(exit, &ends, arrive),
                    result => {
                        if let ended @ (Ended::TimeLimit | Ended::PartyWiped) = result? {
                            return Ok(ended);
                        }
                    }
                }
                if push_out(session, exit, &from)? {
                    return Ok(arrive(exit).map(|()| Ended::Done)?);
                }
                let me = watch.me()?;
                watch.send(Command::Move(around.next(me.position, 400.0)))?;
                session.sleep(Duration::from_secs(1))?;
            }
            Err(Error::Failed(format!(
                "the player did not get out through the exit at {}, {}",
                at.x, at.y
            ))
            .into())
        })())
    }

    fn has_left_through(
        &self,
        exit: Position,
        ends: &[Option<Position>],
        arrive: &dyn Fn(Position) -> Result<()>,
    ) -> watch::Result<Ended> {
        let mut ends = ends.iter().flatten();
        let was_near = ends.any(|end| self.last_seen.distance_to(*end) < 2.0 * EXIT_FAR);
        if self.was_wiped() || !was_near {
            return Err(Halt::MapChanged);
        }
        Ok(arrive(exit).map(|()| Ended::Done)?)
    }
}
