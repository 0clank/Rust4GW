//! Leaves out the films of the game. Nobody can walk or fight while one plays.

use std::cell::Cell;
use std::time::Duration;

use gw_core::{Command, Error, MapId, MapState, Result, Session};

/// Longest time a map may load, with the cinematics after it.
// CampaignStory.au3: CampaignStoryWaitLoaded
pub const LOADING_LIMIT: Duration = Duration::from_secs(90);
/// The game ignores a skip in the first moments of a cinematic.
const BEGIN: Duration = Duration::from_millis(1_500);
/// A skip can be lost, so it is sent again.
const ASK_AGAIN: Duration = Duration::from_secs(3);
const LOOK_AGAIN: Duration = Duration::from_millis(250);
/// After Raisu Palace, a scene plays on this map, which nothing in its name tells. It was recorded on 2026-12-31. The party is in the outpost
/// of Imperial Sanctum afterwards: https://wiki.guildwars.com/wiki/Raisu_Palace
const SCENE: MapId = MapId(271);

/// Whether one plays, in this map or in one that only exists for it.
// CampaignStory.au3: CampaignStoryIsInCinematic, CampaignStoryIsCinematicMap
pub fn is_cinematic(session: &Session) -> Result<bool> {
    let map = session.map()?;
    let name = gw_data::maps::display_name(map.id);
    if map.id == SCENE || name.is_some_and(|name| name.starts_with("Cinematic ")) {
        return Ok(true);
    }
    // While loading, there is only the one of the map before
    Ok(map.loaded && session.cinematic()?)
}

/// Waits for the end of loading screens, and skips cinematics.
// CampaignStory.au3: CampaignStoryWaitLoaded
pub fn wait_loaded(session: &Session) -> Result<MapState> {
    let cinematics = Cinematics::default();
    let mut has_waited = false;
    let mut found = None;
    session.wait_until("loading the map", LOADING_LIMIT, LOOK_AGAIN, || {
        let map = session.map()?;
        if map.loaded && !cinematics.skip(session)? {
            found = Some(map);
            return Ok(true);
        }
        has_waited = true;
        Ok(false)
    })?;
    if has_waited {
        session.sleep_about(Duration::from_secs(2))?;
    }
    found.ok_or(Error::NotLoaded)
}

/// Skips them during a walk or fight.
#[derive(Default)]
pub(crate) struct Cinematics {
    asked: Cell<Option<Duration>>,
    seen: Cell<bool>,
}

impl Cinematics {
    /// Whether there was one since the start.
    pub fn were_seen(&self) -> bool {
        self.seen.get()
    }

    /// Skips the one that plays, asking again every few seconds. False if none plays.
    // CampaignStory.au3: CampaignStorySkipCinematic
    pub fn skip(&self, session: &Session) -> Result<bool> {
        match is_cinematic(session) {
            Ok(true) => {}
            Err(error) if !error.is_passing() => return Err(error),
            Ok(false) | Err(_) => return Ok(false),
        }
        self.seen.set(true);
        let asked = self.asked.get();
        if asked.is_some_and(|asked| session.now().saturating_sub(asked) < ASK_AGAIN) {
            return Ok(true);
        }
        self.asked.set(Some(session.now()));
        session.info("Skipping the cinematic");
        session.sleep(BEGIN)?;
        match session.send(Command::SkipCinematic) {
            // It ends by itself too
            Err(Error::Failed(why)) => session.warn(format!("Cannot skip the cinematic: {why}")),
            Err(error) if error.is_passing() || matches!(error, Error::CommandLost(_)) => {}
            result => result?,
        }
        Ok(true)
    }
}
