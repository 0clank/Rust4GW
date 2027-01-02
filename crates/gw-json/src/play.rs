//! Plays the actions of a bot.
//!
//! [`Run`] decides what happens between the actions: where to begin, what a failed action, a death or another map means, and
//! when the run is given up. What an action does is in `action`.

mod action;
mod farm;
mod growing;
mod hunt;
mod marker;
pub(crate) mod party;
pub(crate) mod stage;
pub(crate) mod step;
pub(crate) mod talk;

use std::time::Duration;

use gw_api::travel::{resign_and_return, travel_to};
use gw_api::vanquish::{VanquishState, vanquish_state};
use gw_core::{Difficulty, Error, Event, Instance, MapId, MapState, Result, Session};
use gw_engine::{Ended, RunLimit, is_defeated_alive, is_party_wiped};

use crate::format::{Action, ActionKind, Bot, Mode, PartySetup, Play, Team};
use crate::setup::{Choices, Setup, tell_skill_rules};
use crate::{File, Mistake};
use stage::{Stage, Supplies, is_growing};

/// A bot file that can be played.
pub struct JsonBot {
    setup: Setup,
    max_duration: Duration,
    ends_with_death: bool,
    is_story: bool,
    actions: Vec<Action>,
}

impl JsonBot {
    /// Fails with everything in the file that this version cannot play, or if the chosen variant is not in it.
    pub fn new(file: &File, choices: Choices) -> std::result::Result<Self, Vec<Mistake>> {
        let bot = file.bot(choices.variant.as_deref())?;
        let missing = file.not_built_yet();
        if !missing.is_empty() {
            return Err(missing);
        }
        Self::of(bot, choices).ok_or_else(|| {
            let reason = "plays other bots, and has no actions of its own";
            vec![file.mistake("zaishen", reason)]
        })
    }

    /// `None` if the bot has no actions.
    pub(crate) fn of(bot: &Bot, choices: Choices) -> Option<Self> {
        let Play::Actions(actions) = &bot.play else {
            return None;
        };
        Some(Self {
            setup: Setup::new(bot, choices),
            max_duration: bot.max_duration,
            ends_with_death: bot.ends_with_death,
            is_story: bot.story.is_some(),
            actions: actions.clone(),
        })
    }

    /// The same for a party that is on the map of the bot already, with what it has: for simulated fights. Nothing is done that
    /// needs an outpost, and at the end it stays where it is.
    pub fn on_its_map(file: &File, choices: Choices) -> std::result::Result<Self, Vec<Mistake>> {
        let bot = file.bot(choices.variant.as_deref())?;
        let there = Bot {
            start: None,
            mode: Mode::User,
            title: None,
            faction: None,
            gold: None,
            free_slots: 0,
            player: Vec::new(),
            party: PartySetup {
                team: Team::Keep,
                ..PartySetup::default()
            },
            ..bot.clone()
        };
        Ok(Self {
            setup: Setup::new(&there, choices.clone()),
            ..Self::new(file, choices)?
        })
    }
}

impl JsonBot {
    /// The outpost in which it begins.
    pub(crate) fn start(&self) -> Option<MapId> {
        self.setup.start
    }

    /// One run that leaves the player where it ends, as the story goes on from there.
    pub(crate) fn play_through(&self, session: &Session, is_again: bool) -> Result<()> {
        let mut run = Run::new(self, session);
        run.is_again = is_again;
        run.play()
    }

    /// The same, but it ends as soon as there is enough of what it is played for, which is looked at before each action.
    pub(crate) fn play_until(
        &self,
        session: &Session,
        is_enough: &dyn Fn() -> Result<bool>,
    ) -> Result<()> {
        let mut run = Run::new(self, session);
        run.is_enough = Some(is_enough);
        run.play()
    }
}

impl gw_core::Bot for JsonBot {
    fn run(&self, session: &Session) -> Result<()> {
        let mut run = Run::new(self, session);
        let result = run.play();
        match &result {
            Err(Error::Stopped | Error::GameClosed | Error::Refused(_)) => return result,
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

pub(crate) const READ_LIMIT: Duration = Duration::from_secs(10);
const LOOK_AGAIN: Duration = Duration::from_millis(250);
/// Longest time to be revived by a hero or at a shrine.
// AutoSweep.au3: AUTO_SWEEP_DEAD_TIMEOUT_MS
const DEAD_LIMIT: Duration = Duration::from_secs(120);
/// One more ends the run.
// Utils-Agents.au3: IsRunFailed, AutoSweep.au3: AUTO_SWEEP_MAX_WIPES
const WIPES_ALLOWED: u32 = 5;
/// So many times longer a mission may take for a character below level 20: its party kills more slowly, and rests after each fight. The
/// duration in the file of a bot is that of a party with good builds.
const PATIENCE_WHILE_GROWING: u32 = 2;

/// One run of a bot.
struct Run<'a> {
    bot: &'a JsonBot,
    session: &'a Session<'a>,
    /// The try before it failed, and the player may still be where that was.
    is_again: bool,
    is_enough: Option<&'a dyn Fn() -> Result<bool>>,
    limit: RunLimit,
    wipes: u32,
    stage: Stage<'a>,
}

impl<'a> Run<'a> {
    fn new(bot: &'a JsonBot, session: &'a Session<'a>) -> Self {
        let setup = &bot.setup;
        let supplies = Supplies {
            looter: setup.looter(),
            consumables: setup.consumables(),
            skill_rules: setup.skill_rules.clone(),
            known_foes: setup.known_foes.clone(),
        };
        // Without an outpost, no action asks for it
        let outpost = setup.start.unwrap_or(MapId(0));
        let mut stage = Stage::new(session, setup.districts, outpost, supplies);
        // If it cannot be read, the run fails for that soon
        let is_slow = bot.is_story && is_growing(session).unwrap_or(false);
        let factor = if is_slow { PATIENCE_WHILE_GROWING } else { 1 };
        let max_duration = bot.max_duration * factor;
        stage.limit = Some((session.now(), max_duration));
        stage.is_story = bot.is_story;
        Self {
            bot,
            session,
            is_again: false,
            is_enough: None,
            limit: RunLimit::new(session, max_duration),
            wipes: 0,
            stage,
        }
    }

    // CampaignStory.au3: CampaignStoryPlay
    fn play(&mut self) -> Result<()> {
        let mut index = self.begin()?;
        tell_skill_rules(self.session, self.bot.setup.skill_rules.as_ref())?;
        while let Some(action) = self.bot.actions.get(index) {
            if let Some(is_enough) = self.is_enough
                && is_enough()?
            {
                return Ok(());
            }
            self.session.report(Event::Step {
                number: index + 1,
                total: self.bot.actions.len(),
                name: step_name(action),
            });
            index = self.perform(index, action)?;
            self.stage.previous = Some(action.clone());
        }
        if self.stage.bought == Some(0) {
            // Repeated, it would spend gold again as soon as the materials are put away
            // BoneBuyer.au3: BoneBuyerFarm returns $PAUSE
            return Err(Error::Refused(
                "the character carries all of it already, so nothing was bought".into(),
            ));
        }
        Ok(())
    }

    /// Goes to where the bot starts, and gives the index of the first action.
    // CampaignStory.au3: CampaignStoryBegin, LuxonMountQinkai.au3: LuxonMountQinkaiSetup
    fn begin(&mut self) -> Result<usize> {
        // Nobody should travel for nothing
        self.bot.setup.check(self.session)?;
        self.bot.setup.make_room(self.session)?;
        self.bot.setup.apply_general(self.session)?;
        if self.bot.setup.start.is_none() {
            self.begin_as_it_is()?;
            return Ok(0);
        }
        if let Some(index) = self.begin_here()? {
            return Ok(index);
        }
        self.stage.places = self.bot.setup.prepare(self.session)?;
        Ok(0)
    }

    /// The bot is about the map where the player is, in the mode it is in.
    // AutoVanquish.au3: AutoVanquishFarm
    fn begin_as_it_is(&mut self) -> Result<()> {
        let session = self.session;
        let actions = &self.bot.actions;
        let hunts = |action: &Action| matches!(action.kind, ActionKind::Sweep { hunt: true, .. });
        if actions.first().is_some_and(hunts) {
            let look = || vanquish_state(session);
            if self.stage.read("the count of foes", look)? == VanquishState::Vanquished {
                // Repeating the bot ends here
                return Err(Error::Refused(
                    "this area is vanquished already, so go to another one first".into(),
                ));
            }
        }
        self.stage.places = self.bot.setup.prepare(session)?;
        let party = self.stage.read("reading the party", || session.party())?;
        if party.hard_mode {
            self.stage.consumables = self.bot.setup.consumables_in(Difficulty::Hard);
        }
        Ok(())
    }

    /// The action to begin with where the player is, if there is one.
    fn begin_here(&mut self) -> Result<Option<usize>> {
        let map = self.stage.loaded_map()?;
        let mut actions = self.bot.actions.iter();
        let is_here = |action: &Action| action.here == Some(map.id);
        let Some(index) = actions
            .position(is_here)
            .filter(|_| map.instance == Instance::Explorable)
        else {
            return Ok(None);
        };
        // Nobody knows which goals of a mission are reached, and there may be no way back to the first ones, or to whom it talks first
        let is_mission = |it: &Action| matches!(it.kind, ActionKind::Mission { .. });
        if self.is_again && self.bot.actions[index..].iter().any(is_mission) {
            return Ok(None);
        }
        let party = self
            .stage
            .read("reading the party", || self.session.party())?;
        // It is lost: nothing goes on here, and the dead stay dead
        if party.defeated {
            return Ok(None);
        }
        if self.stage.is_dead()? {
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
        let party = self
            .stage
            .read("reading the party", || self.session.party())?;
        if party.hard_mode != (self.bot.setup.mode == Difficulty::Hard) {
            return Ok(None);
        }
        let Some(places) = self.bot.setup.party.take_over(self.session)? else {
            return Ok(None);
        };
        self.stage.places = places;
        let name = map_name(map.id);
        self.session
            .info(format!("Already in {name}, going on from there"));
        Ok(Some(index))
    }

    /// Plays an action, again after each death, and gives the index of the next one.
    fn perform(&mut self, index: usize, action: &Action) -> Result<usize> {
        let place = format!("action {} ({})", index + 1, step_name(action));
        let mut before = self.stage.loaded_map()?;
        loop {
            let wipes = self.wipes;
            // LuxonMountQinkai.au3: CheckStuck before every point
            self.limit.check(self.session, &place)?;
            self.stage.keep_up()?;
            self.stage.do_what_is_due()?;
            let error = match self.stage.act(action) {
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

            if self.bot.ends_with_death && self.stage.is_dead()? {
                return Err(Error::Failed(format!("{place} failed: the player died")));
            }
            // Also if that made something else fail first
            if error.is_some() && self.is_lost()? {
                return Err(lost_at(&place));
            }
            // The map where it failed counts. Nobody knows before where a quest leads to
            let is_quest = matches!(action.kind, ActionKind::Quest { .. });
            if action.kind.goes_through_maps() && (error.is_some() || is_quest) {
                before = self.stage.loaded_map()?;
            }
            let mut is_revived = false;
            // A search has waited for that itself, and its end is the end
            let has_waited = matches!(
                action.kind,
                ActionKind::Sweep { .. } | ActionKind::Hunt { .. } | ActionKind::Mission { .. }
            );
            if self.stage.loaded_map()? == before && error.is_some() && !has_waited {
                let is_wiped = error == Some(Error::PartyWiped);
                if is_wiped || self.stage.is_dead()? {
                    self.wait_for_revival(&place, is_wiped)?;
                    is_revived = true;
                }
            }
            let now = self.stage.loaded_map()?;
            if now != before {
                let was_wiped = self.wipes > wipes || self.stage.was_wiped();
                self.stage.forget_map();
                return self.go_on_in(&before, &now, was_wiped, index, action);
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
                // The user has to do something first, so it is not tried again
                Some(Error::Refused(why)) => Err(Error::Refused(format!("{place} failed: {why}"))),
                Some(error) => Err(Error::Failed(format!("{place} failed: {error}"))),
            };
        }
    }

    /// The next action after the map has changed. Fine if the bot goes there anyway: what was left to do before is over.
    // CampaignStory.au3: CampaignStoryPlay, CampaignStoryNextArrival
    fn go_on_in(
        &mut self,
        before: &MapState,
        now: &MapState,
        was_wiped: bool,
        index: usize,
        action: &Action,
    ) -> Result<usize> {
        let map = now.id;
        let place = || format!("action {} ({})", index + 1, step_name(action));
        let from = self.stage.outpost;
        self.stage.remember_outpost()?;
        let is_back = matches!(action.kind, ActionKind::Resign) && map == from;
        if is_back {
            return Ok(index + 1);
        }
        // Missions can lead to the same town when they are won and when they are lost
        let waits = matches!(
            action.kind,
            ActionKind::WaitMap { .. } | ActionKind::Mission { .. }
        );
        let is_sent = waits || action.kind.leads_to() != Some(map);
        if was_wiped && is_sent {
            let why = format!("{} failed: the party was wiped", place());
            return Err(Error::Failed(why));
        }
        // Only the next change of the map counts: any later one would leave out a part of the bot
        let rest = self.bot.actions.iter().enumerate().skip(index);
        let next = rest
            .filter_map(|(index, action)| Some((index, action.kind.leads_to()?)))
            .next();
        match next {
            Some((next, to)) if to == map => Ok(next + 1),
            // The user can take the way back too, to an outpost that mostly has the same ID
            _ if map == before.id && now.instance == Instance::Outpost => Err(lost_at(&place())),
            _ => Err(Error::Failed(format!(
                "the player came to {} during {}",
                map_name(map),
                place()
            ))),
        }
    }

    /// The game has given the party up although the player lives. No if it cannot be read, as on the way to another map.
    fn is_lost(&self) -> Result<bool> {
        match is_defeated_alive(self.session) {
            Err(error) if error.is_passing() => Ok(false),
            result => result,
        }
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
        while self.stage.is_dead()? {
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

    /// The original leaves the player where the run ended, and travels when the next one begins.
    fn go_back(&self) -> Result<()> {
        let Some(start) = self.bot.setup.start else {
            return Ok(());
        };
        if self.stage.loaded_map()?.instance == Instance::Outpost {
            return Ok(());
        }
        if self.stage.resigns {
            // All farms in src/farms: ResignAndReturnToOutpost
            match resign_and_return(self.session, start) {
                Err(error @ (Error::Stopped | Error::GameClosed)) => return Err(error),
                Err(error) => self
                    .session
                    .warn(format!("Resigning did not work, so we travel: {error}")),
                Ok(()) => return Ok(()),
            }
        }
        travel_to(self.session, start, self.bot.setup.districts)
    }
}

/// Reads something, again and again if it fails for a moment.
pub(crate) fn read<T>(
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

fn lost_at(place: &str) -> Error {
    Error::Failed(format!("{place} failed: {}", Error::Defeated))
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
/// What an action is called when the bot reports it as a step.
pub fn step_name(action: &Action) -> String {
    let text = action.note.as_deref().unwrap_or(action.kind.name());
    match action.kind.leads_to() {
        Some(map) => format!("{text}, {}", map_name(map)),
        None => text.into(),
    }
}

pub(crate) fn map_name(id: MapId) -> String {
    gw_data::maps::display_name(id).map_or_else(|| format!("map {id}"), str::to_owned)
}
