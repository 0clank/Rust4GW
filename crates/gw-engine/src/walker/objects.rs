//! Levers, gates and other things that a player can use.

use std::time::Duration;

use gw_core::{Agent, AgentKind, Command, Error, Position, Result, Session};

use super::Walker;
use crate::Ended;
use crate::talk::REACHED;
use crate::watch::{self, Watch, finish};

/// Closer than this, the player goes straight to the object.
// CampaignStory.au3: CampaignStoryUse
const CLOSE: f32 = 400.0;
const FIND_LIMIT: Duration = Duration::from_secs(10);
// Utils.au3: GoToAgent
const NEXT_TO: f32 = 250.0;
const MOST_BLOCKED: u32 = 14;

impl Walker {
    /// Uses the lever, gate, chest or shrine nearest to a point. Whether that did something cannot be read.
    ///
    /// Fails if the player does not get near the point, or if there is nothing to use. With `times` it is used again, a second later
    /// each time, in case that a command gets lost.
    // CampaignStory.au3: CampaignStoryUse
    pub fn use_object(
        &mut self,
        session: &Session,
        at: Position,
        fight: bool,
        times: u32,
    ) -> Result<Ended> {
        finish((|| {
            let watch = self.on_map(session)?;
            self.use_here(&watch, at, fight, times)?;
            Ok(Ended::Done)
        })())
    }

    /// Uses it `times` times, a second apart.
    pub(crate) fn use_here(
        &mut self,
        watch: &Watch,
        at: Position,
        fight: bool,
        times: u32,
    ) -> watch::Result<()> {
        let session = watch.session;
        if watch.me()?.position.distance_to(at) > CLOSE {
            self.reach(watch, at, fight)?;
        }
        let distance = |agent: &Agent| agent.position.distance_to(at);
        let start = session.now();
        loop {
            let agents = watch.look()?.agents.into_iter();
            let objects = agents.filter(|agent| agent.kind == AgentKind::Static);
            let nearest = objects.min_by(|a, b| distance(a).total_cmp(&distance(b)));
            if let Some(object) = nearest.filter(|object| distance(object) < REACHED) {
                go_to_object(watch, &object)?;
                for time in 1..times.max(2) {
                    if time < times {
                        watch.send(Command::GoToObject(object.id))?;
                    }
                    session.sleep_about(Duration::from_secs(1))?;
                }
                return Ok(());
            }
            if session.now().saturating_sub(start) >= FIND_LIMIT {
                return Err(Error::Failed("the object to use is not there".into()).into());
            }
            session.sleep(Duration::from_millis(500))?;
        }
    }
}

/// Some are so large that the player cannot get next to their middle. The game uses them all the same.
// Utils.au3: GoToSignpost, GoToAgent
fn go_to_object(watch: &Watch, object: &Agent) -> watch::Result<()> {
    let session = watch.session;
    let pause = Duration::from_millis(100);
    let ask = || {
        watch.send(Command::Move(object.position))?;
        session.sleep_with_ping(pause)?;
        watch.send(Command::GoToObject(object.id))
    };
    ask()?;
    let mut blocked = 0;
    loop {
        session.sleep_with_ping(pause)?;
        let me = watch.me()?;
        if me.distance_to(object) <= NEXT_TO || blocked >= MOST_BLOCKED || me.has_no_health() {
            break;
        }
        if !me.is_moving() {
            blocked += 1;
            ask()?;
        }
    }
    Ok(session.sleep_about(Duration::from_secs(1))?)
}
