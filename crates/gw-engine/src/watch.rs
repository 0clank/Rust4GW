//! Reading and sending with what every loop needs: patience with values that cannot be read for a moment, and an eye on the map.

use std::cell::Cell;
use std::f32::consts::FRAC_PI_4;
use std::time::Duration;

use gw_core::{Agent, Command, Error, Instance, MapId, Position, Session};

use crate::Ended;
use crate::cinematics::{Cinematics, LOADING_LIMIT};
use crate::survival::is_defeated_alive;

/// Longest time a value may be unreadable before the walk or fight ends with an error.
const READ_LIMIT: Duration = Duration::from_secs(10);
const READ_AGAIN: Duration = Duration::from_millis(50);
const LOAD_AGAIN: Duration = Duration::from_millis(250);
/// After a map has loaded, not everything is there at once.
const SETTLE: Duration = Duration::from_secs(2);
/// So often it looks whether the party is defeated.
const DEFEAT_PAUSE: Duration = Duration::from_secs(1);
/// The clocks of the game and of this program can be so far apart after a lost connection.
const CLOCK_ERROR: Duration = Duration::from_secs(10);

/// Why a walk or fight cannot go on.
pub(crate) enum Halt {
    MapChanged,
    /// The caller wants it to end now, see [`Watch::until`].
    CutShort,
    Error(Error),
}

impl From<Error> for Halt {
    fn from(error: Error) -> Self {
        Self::Error(error)
    }
}

pub(crate) type Result<T> = std::result::Result<T, Halt>;

/// The result for the caller.
pub(crate) fn finish(result: Result<Ended>) -> gw_core::Result<Ended> {
    match result {
        Ok(ended) => Ok(ended),
        Err(Halt::MapChanged) => Ok(Ended::MapChanged),
        Err(Halt::CutShort) => Ok(Ended::Done),
        Err(Halt::Error(error)) => Err(error),
    }
}

/// The player and all agents, read at the same moment.
pub(crate) struct View {
    pub me: Agent,
    pub agents: Vec<Agent>,
}

impl View {
    pub fn read(session: &Session) -> gw_core::Result<Self> {
        let id = session.player_id()?;
        let agents = session.agents()?;
        let me = agents.iter().find(|agent| agent.id == id).cloned();
        let me = me.ok_or(Error::NotLoaded)?;
        Ok(Self { me, agents })
    }
}

/// A session, and the map on which the walk or fight began.
pub(crate) struct Watch<'a> {
    pub session: &'a Session<'a>,
    pub map: MapId,
    /// The time now and the time of the game on this map, at the start.
    began: Option<(Duration, Duration)>,
    /// When it last looked whether the party is defeated.
    defeat_looked_at: Cell<Option<Duration>>,
    pub cinematics: Cinematics,
    /// Once it says yes, a [`Walker`](crate::Walker) ends its way or search.
    pub until: Option<&'a dyn Fn() -> bool>,
}

impl<'a> Watch<'a> {
    pub fn start(session: &'a Session<'a>) -> Result<Self> {
        let map = patiently(session, || {
            let map = session.map()?;
            if map.instance == Instance::Loading {
                return Err(Error::NotLoaded.into());
            }
            Ok(map.id)
        })?;
        let cinematics = Cinematics::default();
        Ok(Self {
            session,
            map,
            began: session
                .instance_time()
                .ok()
                .map(|time| (session.now(), time)),
            defeat_looked_at: Cell::new(None),
            cinematics,
            until: None,
        })
    }

    /// Ends with [`Halt::CutShort`] once `until` says yes.
    pub fn check_until(&self) -> Result<()> {
        match self.until {
            Some(until) if until() => Err(Halt::CutShort),
            _ => Ok(()),
        }
    }

    /// Reads something, again and again if it fails for a moment.
    pub fn read<T>(&self, read: impl Fn() -> gw_core::Result<T>) -> Result<T> {
        patiently(self.session, || {
            self.check_map()?;
            Ok(read()?)
        })
    }

    pub fn look(&self) -> Result<View> {
        self.read(|| View::read(self.session))
    }

    pub fn me(&self) -> Result<Agent> {
        self.read(|| self.session.player())
    }

    /// Skips cinematics too, as nothing gets on while one plays.
    // CampaignStory.au3: CampaignStoryHasLeft
    pub fn check_map(&self) -> Result<()> {
        self.check_map_only()?;
        if self.cinematics.skip(self.session)? {
            self.check_map_only()?;
        }
        Ok(())
    }

    pub fn check_map_only(&self) -> Result<()> {
        match self.session.map() {
            Ok(map) if map.id != self.map => Err(Halt::MapChanged),
            Ok(map) if map.instance == Instance::Loading => self.wait_for_return(),
            Err(error) if !error.is_passing() => Err(error.into()),
            _ => self.check_defeat(),
        }
    }

    /// Fails once a mission is lost. A dead player waits to be revived as always.
    fn check_defeat(&self) -> Result<()> {
        let now = self.session.now();
        let is_recent = |at| now.saturating_sub(at) < DEFEAT_PAUSE;
        if self.defeat_looked_at.get().is_some_and(is_recent) {
            return Ok(());
        }
        self.defeat_looked_at.set(Some(now));
        match is_defeated_alive(self.session) {
            Ok(true) => Err(Error::Defeated.into()),
            Err(error) if !error.is_passing() => Err(error.into()),
            _ => Ok(()),
        }
    }

    /// After a lost connection, the game loads the same map again, and everything there is as before. Then a walk or fight goes on.
    /// On another map, or if the same one began anew, it ends.
    fn wait_for_return(&self) -> Result<()> {
        let session = self.session;
        let start = session.now();
        loop {
            match session.map() {
                Ok(map) if map.id != self.map => return Err(Halt::MapChanged),
                Ok(map) if map.loaded && map.instance != Instance::Loading => break,
                Err(error) if !error.is_passing() => return Err(error.into()),
                _ => {}
            }
            if session.now().saturating_sub(start) >= LOADING_LIMIT {
                return Err(Halt::MapChanged);
            }
            session.sleep(LOAD_AGAIN)?;
        }
        if !self.is_same_stay() {
            return Err(Halt::MapChanged);
        }
        session.warn("The connection was lost for a moment. Going on, as the map is the same");
        session.sleep(SETTLE)?;
        Ok(())
    }

    /// The time of the game on a map begins anew with each stay.
    fn is_same_stay(&self) -> bool {
        let (Some((began, before)), Ok(now)) = (self.began, self.session.instance_time()) else {
            return false;
        };
        let passed = self.session.now().saturating_sub(began);
        // Shortly after the start, the time of a new stay is not that far away
        now + CLOCK_ERROR.min(passed / 2) >= before + passed
    }

    /// A command that could not be handed over counts as lost: every loop here looks at what happened, and sends it again.
    pub fn send(&self, command: Command) -> Result<()> {
        match self.session.send(command) {
            Err(error) if !error.is_passing() && !matches!(error, Error::CommandLost(_)) => {
                Err(error.into())
            }
            _ => Ok(()),
        }
    }
}

fn patiently<T>(session: &Session, read: impl Fn() -> Result<T>) -> Result<T> {
    let start = session.now();
    loop {
        match read() {
            Err(Halt::Error(error))
                if error.is_passing() && session.now().saturating_sub(start) < READ_LIMIT =>
            {
                session.sleep(READ_AGAIN)?;
            }
            result => return result,
        }
    }
}

/// Points around a point, in another of eight directions each time.
// GWA2.au3: MoveRadial
#[derive(Clone, Copy)]
pub(crate) struct Around {
    direction: u8,
}

impl Around {
    pub fn new(session: &Session) -> Self {
        Self {
            direction: (session.random() * 8.0) as u8,
        }
    }

    pub fn next(&mut self, center: Position, distance: f32) -> Position {
        let angle = f32::from(self.direction) * FRAC_PI_4;
        self.direction = (self.direction + 1) % 8;
        center.towards(angle, distance)
    }
}
