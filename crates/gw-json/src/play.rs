//! Plays the actions of a bot.
//!
//! [`Run`] decides what happens between the actions: where to begin, what a failed action, a death or another map means, and
//! when the run is given up. What an action does is in `action`.

mod action;
mod party;

use std::time::Duration;

use gw_api::travel::{Districts, travel_to};
use gw_api::vanquish::set_difficulty;
use gw_core::{Difficulty, Error, Event, Instance, MapId, MapState, Result, Session};
use gw_engine::{Ended, RunLimit, is_party_wiped};

use crate::format::{Action, ActionKind, Content, Mode, Play};
use crate::teams::Teams;
use crate::{File, Mistake};
use party::{PartyPlan, Places};

/// What the user has chosen and a bot file leaves open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choices {
    pub districts: Districts,
    /// For bots with the mode `"user"`.
    pub mode: Difficulty,
    /// The user's own teams, for bots with the team `"user"`.
    pub teams: Teams,
}

/// A bot file that can be played.
pub struct JsonBot {
    start: MapId,
    mode: Difficulty,
    districts: Districts,
    party: PartyPlan,
    max_duration: Duration,
    actions: Vec<Action>,
}

impl JsonBot {
    /// Fails with everything in the file that this version cannot play.
    pub fn new(file: &File, choices: Choices) -> std::result::Result<Self, Vec<Mistake>> {
        let missing = file.not_built_yet();
        match &file.content {
            Content::Bot(bot) if missing.is_empty() => match &bot.play {
                Play::Actions(actions) => Ok(Self {
                    start: bot.start,
                    mode: match bot.mode {
                        Mode::User => choices.mode,
                        Mode::Normal => Difficulty::Normal,
                        Mode::Hard => Difficulty::Hard,
                    },
                    districts: choices.districts,
                    party: PartyPlan::new(bot, choices.teams),
                    max_duration: bot.max_duration,
                    actions: actions.clone(),
                }),
                Play::Script(_) => Err(missing),
            },
            _ => Err(missing),
        }
    }
}

impl gw_core::Bot for JsonBot {
    fn run(&self, session: &Session) -> Result<()> {
        let mut run = Run::new(self, session);
        let result = run.play();
        match &result {
            Err(Error::Stopped | Error::GameClosed) => return result,
            // Now, as going back takes a while
            Err(error) => session.warn(format!("The run failed: {error}")),
            Ok(()) => {}
        }
        match run.go_back() {
            Err(error @ (Error::Stopped | Error::GameClosed)) => Err(error),
            Err(error) => {
                // The next run travels there anyway
                session.warn(format!("The way back to the outpost failed: {error}"));
                result
            }
            Ok(()) => result,
        }
    }
}

// CampaignStory.au3: CampaignStoryWaitLoaded
const LOADING_LIMIT: Duration = Duration::from_secs(90);
const READ_LIMIT: Duration = Duration::from_secs(10);
const LOOK_AGAIN: Duration = Duration::from_millis(250);
/// Longest time to be revived by a hero or at a shrine.
// AutoSweep.au3: AUTO_SWEEP_DEAD_TIMEOUT_MS
const DEAD_LIMIT: Duration = Duration::from_secs(120);
/// One more ends the run.
// Utils-Agents.au3: IsRunFailed, AutoSweep.au3: AUTO_SWEEP_MAX_WIPES
const WIPES_ALLOWED: u32 = 5;

/// One run of a bot.
struct Run<'a> {
    bot: &'a JsonBot,
    session: &'a Session<'a>,
    began: Duration,
    limit: RunLimit,
    /// The last one the player was in: resigning leads there.
    outpost: MapId,
    wipes: u32,
    places: Places,
}

impl<'a> Run<'a> {
    fn new(bot: &'a JsonBot, session: &'a Session<'a>) -> Self {
        Self {
            bot,
            session,
            began: session.now(),
            limit: RunLimit::new(session, bot.max_duration),
            outpost: bot.start,
            wipes: 0,
            places: Places::default(),
        }
    }

    // CampaignStory.au3: CampaignStoryPlay
    fn play(&mut self) -> Result<()> {
        let mut index = self.begin()?;
        while let Some(action) = self.bot.actions.get(index) {
            self.session.report(Event::Step {
                number: index + 1,
                total: self.bot.actions.len(),
                name: text(action),
            });
            index = self.perform(index, action)?;
        }
        Ok(())
    }

    /// Goes to where the bot starts, and gives the index of the first action.
    // CampaignStory.au3: CampaignStoryBegin, LuxonMountQinkai.au3: LuxonMountQinkaiSetup
    fn begin(&mut self) -> Result<usize> {
        self.loaded_map()?;
        // Nobody should travel for nothing
        self.bot.party.check_character(self.session)?;
        if let Some(index) = self.begin_here()? {
            return Ok(index);
        }
        travel_to(self.session, self.bot.start, self.bot.districts)?;
        set_difficulty(self.session, self.bot.mode)?;
        self.places = self.bot.party.set_up(self.session)?;
        Ok(0)
    }

    /// The action to begin with where the player is, if there is one.
    fn begin_here(&mut self) -> Result<Option<usize>> {
        let map = self.loaded_map()?;
        let mut actions = self.bot.actions.iter();
        let is_here = |action: &Action| action.here == Some(map.id);
        let Some(index) = actions
            .position(is_here)
            .filter(|_| map.instance == Instance::Explorable)
        else {
            return Ok(None);
        };
        if self.is_dead()? {
            match self.wait_for_revival("the beginning", false) {
                Err(error) if ends_run(&error) => return Err(error),
                Err(error) => {
                    self.session.warn(error.to_string());
                    return Ok(None);
                }
                Ok(()) => {}
            }
        }
        // It cannot be switched out here
        let party = self.read("reading the party", || self.session.party())?;
        if party.hard_mode != (self.bot.mode == Difficulty::Hard) {
            return Ok(None);
        }
        let Some(places) = self.bot.party.take_over(self.session)? else {
            return Ok(None);
        };
        self.places = places;
        let name = map_name(map.id);
        self.session
            .info(format!("Already in {name}, going on from there"));
        Ok(Some(index))
    }

    /// Plays an action, again after each death, and gives the index of the next one.
    fn perform(&mut self, index: usize, action: &Action) -> Result<usize> {
        let place = format!("action {} ({})", index + 1, text(action));
        let before = self.loaded_map()?;
        loop {
            // LuxonMountQinkai.au3: CheckStuck before every point
            self.limit.check(self.session, &place)?;
            let error = match self.act(action) {
                Ok(Ended::PartyWiped) => Some(Error::PartyWiped),
                Ok(Ended::TimeLimit) => {
                    self.limit.check(self.session, &place)?;
                    // The original leaves out the rest of the way too. The engine has warned
                    None
                }
                Ok(Ended::Done | Ended::MapChanged) => None,
                Err(error) if ends_run(&error) => return Err(error),
                Err(error) => Some(error),
            };

            let mut is_revived = false;
            if self.loaded_map()? == before && error.is_some() {
                let is_wiped = error == Some(Error::PartyWiped);
                if is_wiped || self.is_dead()? {
                    self.wait_for_revival(&place, is_wiped)?;
                    is_revived = true;
                }
            }
            let now = self.loaded_map()?;
            if now != before {
                return self.go_on_in(now.id, index, action);
            }
            if is_revived {
                // The original goes on with the next points, and leaves the foes here behind
                self.session.info(format!("Alive again: back to {place}"));
                continue;
            }
            return match error {
                None => Ok(index + 1),
                Some(error) if action.optional => {
                    self.session
                        .warn(format!("{place} failed, but is optional: {error}"));
                    Ok(index + 1)
                }
                Some(error) => Err(Error::Failed(format!("{place} failed: {error}"))),
            };
        }
    }

    /// The next action after the map has changed. Fine if the bot goes there anyway: what was left to do before is over.
    // CampaignStory.au3: CampaignStoryPlay, CampaignStoryNextArrival
    fn go_on_in(&mut self, map: MapId, index: usize, action: &Action) -> Result<usize> {
        let from = self.outpost;
        self.remember_outpost()?;
        let is_back = matches!(action.kind, ActionKind::Resign) && map == from;
        if is_back {
            return Ok(index + 1);
        }
        // Only the next change of the map counts: any later one would leave out a part of the bot
        let rest = self.bot.actions.iter().enumerate().skip(index);
        let next = rest
            .filter_map(|(index, action)| Some((index, action.kind.leads_to()?)))
            .next();
        match next {
            Some((next, to)) if to == map => Ok(next + 1),
            _ => Err(Error::Failed(format!(
                "the player came to {} during action {} ({})",
                map_name(map),
                index + 1,
                text(action)
            ))),
        }
    }

    fn remember_outpost(&mut self) -> Result<()> {
        let map = self.loaded_map()?;
        if map.instance == Instance::Outpost {
            self.outpost = map.id;
        }
        Ok(())
    }

    /// Waits for a hero or a shrine. A wipe is counted once, and too many of them end the run.
    ///
    /// The vanquishes of the original count wipes but never look at the count: a wiped party goes through all points that are
    /// left while foes stand around it, or fails at once. This is what its other bots do.
    // AutoSweep.au3: AutoSweepWaitWhileDead
    fn wait_for_revival(&mut self, place: &str, mut is_wiped: bool) -> Result<()> {
        let session = self.session;
        if is_wiped {
            self.count_wipe(place)?;
        }
        session.warn("The player is dead, waiting to be revived");
        let start = session.now();
        while self.is_dead()? {
            if !is_wiped {
                is_wiped = match is_party_wiped(session) {
                    Err(error) if !error.is_passing() => return Err(error),
                    result => result.unwrap_or(false),
                };
                if is_wiped {
                    self.count_wipe(place)?;
                }
            }
            self.limit.check(session, place)?;
            if session.now().saturating_sub(start) > DEAD_LIMIT {
                return Err(Error::Failed(format!(
                    "the player stayed dead for {} s at {place}",
                    DEAD_LIMIT.as_secs()
                )));
            }
            session.sleep(Duration::from_millis(500))?;
        }
        session.sleep_about(Duration::from_millis(1_500))
    }

    fn count_wipe(&mut self, place: &str) -> Result<()> {
        self.wipes += 1;
        if self.wipes > WIPES_ALLOWED {
            return Err(Error::Failed(format!(
                "the party was wiped {} times, the last time at {place}",
                self.wipes
            )));
        }
        self.session.warn(format!(
            "The party was wiped at {place}: {} of {WIPES_ALLOWED} times before the run is given up",
            self.wipes
        ));
        Ok(())
    }

    /// False while a map loads.
    fn is_dead(&self) -> Result<bool> {
        match self.session.player() {
            Ok(me) => Ok(me.is_dead() || me.has_no_health()),
            Err(error) if error.is_passing() => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// The original leaves the player where the run ended, and travels when the next one begins.
    fn go_back(&self) -> Result<()> {
        if self.loaded_map()?.instance == Instance::Outpost {
            return Ok(());
        }
        travel_to(self.session, self.bot.start, self.bot.districts)
    }

    fn time_left(&self) -> Duration {
        let passed = self.session.now().saturating_sub(self.began);
        self.bot.max_duration.saturating_sub(passed)
    }

    fn loaded_map(&self) -> Result<MapState> {
        let look = || {
            let map = self.session.map()?;
            match map.loaded {
                true => Ok(map),
                false => Err(Error::NotLoaded),
            }
        };
        read(self.session, "loading the map", LOADING_LIMIT, look)
    }

    fn read<T>(&self, what: &str, look: impl Fn() -> Result<T>) -> Result<T> {
        read(self.session, what, READ_LIMIT, look)
    }
}

/// Reads something, again and again if it fails for a moment.
fn read<T>(
    session: &Session,
    what: &str,
    limit: Duration,
    look: impl Fn() -> Result<T>,
) -> Result<T> {
    let mut found = None;
    session.wait_until(what, limit, LOOK_AGAIN, || {
        found = Some(look()?);
        Ok(true)
    })?;
    found.ok_or_else(|| Error::Unreadable(what.into()))
}

/// Errors that no `optional` can leave out: the user or the game ended it.
fn ends_run(error: &Error) -> bool {
    matches!(
        error,
        Error::Stopped | Error::Interrupted | Error::GameClosed
    )
}

/// The action as the user sees it.
// CampaignStory.au3: CampaignStoryActionText
fn text(action: &Action) -> String {
    let text = action.note.as_deref().unwrap_or(action.kind.name());
    match action.kind.leads_to() {
        Some(map) => format!("{text}, {}", map_name(map)),
        None => text.into(),
    }
}

fn map_name(id: MapId) -> String {
    gw_data::maps::display_name(id).map_or_else(|| format!("map {id}"), str::to_owned)
}
