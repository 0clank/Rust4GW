//! Plays one campaign step: it starts over when an action fails or the party is sent back to town, and goes on from the last
//! outpost it got to.

use std::collections::HashSet;
use std::time::Duration;

use gw_api::orders::call_all_back;
use gw_api::quests::{QuestStep, quest_of};
use gw_api::travel::Districts;
use gw_core::{Answer, Error, Event, Instance, MapId, QuestId, Result, Session};
use gw_engine::Ended;

use super::party::PartyPlan;
use super::stage::{Stage, StepStage, Supplies};
use super::{map_name, step_name};
use crate::format::{Action, ActionKind, Written};

// CampaignStory.au3: CAMPAIGN_STORY_ATTEMPTS
pub(crate) const ATTEMPTS: u32 = 3;
/// Nobody can travel there, so a step cannot go on from it.
// GWA2_ID_Maps.au3: ID_HALL_OF_MONUMENTS
const HALL_OF_MONUMENTS: MapId = MapId(646);

/// The action with which a step goes on, and the outpost where that is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Checkpoint {
    /// From 0.
    pub action: usize,
    pub map: MapId,
}

/// How a step ended that did not fail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Played {
    Done,
    /// Why this character does not need it, or cannot play it.
    LeftOut(String),
}

/// Plays the steps of a campaign, one after the other.
pub(crate) struct StepPlayer<'a> {
    stage: Stage<'a>,
    team: PartyPlan,
}

impl<'a> StepPlayer<'a> {
    pub fn new(
        session: &'a Session<'a>,
        districts: Districts,
        team: PartyPlan,
        supplies: Supplies,
    ) -> Self {
        let mut stage = Stage::new(session, districts, MapId(0), supplies);
        stage.step = Some(StepStage {
            team: team.clone(),
            talked: HashSet::new(),
            is_cancelled: false,
            is_stuck: false,
        });
        Self { stage, team }
    }

    pub fn session(&self) -> &'a Session<'a> {
        self.stage.session
    }

    /// Goes to an outpost on foot if the character has never been there.
    pub fn unlock(&mut self, outpost: MapId) -> Result<()> {
        self.stage.unlock(outpost)
    }

    /// `None` if the game does not say.
    pub fn has_unlocked(&self, outpost: MapId) -> Result<Option<bool>> {
        self.stage.has_unlocked(outpost)
    }

    /// Something else has played in between.
    pub fn forget_map(&mut self) {
        self.stage.forget_map();
    }

    /// Plays a step to its end. `save` gets every new checkpoint.
    // CampaignStory.au3: CampaignStoryPlayFile
    pub fn play(
        &mut self,
        step: &Written,
        mut from: Option<Checkpoint>,
        save: &dyn Fn(Checkpoint),
    ) -> Result<Played> {
        let session = self.stage.session;
        if let Some(opens) = step.opens
            && self.stage.has_unlocked(opens)? == Some(true)
        {
            let why = format!("{} is unlocked already", map_name(opens));
            return Ok(Played::LeftOut(why));
        }
        if let Some(stage) = &mut self.stage.step {
            stage.team = self.team.clone().with_needed(&step.needs);
        }
        let mut attempt = 1;
        loop {
            let is_last = attempt == ATTEMPTS;
            let was_stuck = self.stage.step.as_mut();
            let was_stuck = was_stuck.is_some_and(|it| std::mem::take(&mut it.is_stuck));
            let leaves = is_last || was_stuck;
            let error = match self.attempt(step, &mut from, leaves, save) {
                Ok(played) => return Ok(played),
                Err(error) if is_end(&error) => return Err(error),
                Err(error) => error,
            };
            if is_last || self.stage.is_cancelled() {
                return Err(error);
            }
            attempt += 1;
            session.warn(format!(
                "{error}. Starting the step over ({attempt}/{ATTEMPTS})"
            ));
            self.stage.forget_map();
            if self.stage.loaded_map()?.instance == Instance::Explorable {
                call_all_back(session)?;
            }
        }
    }

    // CampaignStory.au3: CampaignStoryPlay
    fn attempt(
        &mut self,
        step: &Written,
        from: &mut Option<Checkpoint>,
        leaves: bool,
        save: &dyn Fn(Checkpoint),
    ) -> Result<Played> {
        let session = self.stage.session;
        let count = step.actions.len();
        // A blessing on the way says nothing about the quest
        let has_to_work = |it: &Action| matches!(it.kind, ActionKind::Talk { .. }) && !it.optional;
        let first_talk = step.actions.iter().position(has_to_work);
        let mut index = match self.begin(step, *from, leaves) {
            Ok(index) => index,
            Err(error) if is_end(&error) => return Err(error),
            // A side quest in another part of the world is not worth stopping for
            Err(error) => {
                return match step.optional && self.stage.has_unlocked(step.start)? == Some(false) {
                    true => {
                        let name = map_name(step.start);
                        Ok(Played::LeftOut(format!("{name} is not unlocked")))
                    }
                    false => Err(error),
                };
            }
        };
        self.stage.previous = index
            .checked_sub(1)
            .map(|before| step.actions[before].clone());
        while let Some(action) = step.actions.get(index) {
            let take_overs = session.take_overs();
            // As soon as the player is there, so that a map without ground is noticed first
            self.stage.walker()?;
            let before = self.stage.loaded_map()?;
            // CampaignStory.au3: CampaignStoryGoTo
            self.stage.keep_up_always()?;
            session.report(Event::Step {
                number: index + 1,
                total: count,
                name: step_name(action),
            });
            let decides = step.optional && first_talk == Some(index);
            // Then nothing else is tried with the NPC
            let as_optional = decides.then(|| Action {
                optional: true,
                ..action.clone()
            });
            let mut result = match self.stage.act(as_optional.as_ref().unwrap_or(action)) {
                Ok(Ended::PartyWiped) => Err(Error::PartyWiped),
                Ok(_) => Ok(()),
                Err(error) if is_end(&error) => return Err(error),
                Err(error) => Err(error),
            };
            let now = self.stage.loaded_map()?;
            // It goes through several maps, so what stopped it says more than where the player is
            let has_failed_on_the_way = result.is_err() && action.kind.goes_through_maps();
            let has_left = now != before && !has_failed_on_the_way;
            // Nobody knows before where a quest leads to
            let is_expected = action.kind.leads_to() == Some(now.id)
                || matches!(action.kind, ActionKind::Quest { .. });
            if has_left && !is_expected {
                // Missions lead to the same town when they are done and when they are lost
                if self.stage.was_wiped() {
                    let name = map_name(now.id);
                    let why = format!("the party was wiped and sent back to {name}");
                    return Err(Error::Failed(why));
                }
                index = next_arrival(&step.actions, index, now.id).ok_or_else(|| {
                    Error::Failed(format!("the player was sent back to {}", map_name(now.id)))
                })?;
                result = Ok(());
            } else if has_left && matches!(action.kind, ActionKind::Quest { .. }) {
                // The quest also took the player through the next gate of the step
                index = next_arrival(&step.actions, index, now.id).unwrap_or(index);
            }
            if let Err(error) = &result
                && decides
            {
                if !self.stage.has_quest_of(action)? {
                    session.info(format!("{}: {error}", step_name(action)));
                    let why = "this character does not get its quest";
                    return Ok(Played::LeftOut(why.into()));
                }
                session.info("The quest is in the log already");
                result = Ok(());
            }
            if let Err(error) = result {
                // Not where the bot left things, or out of time: that says nothing about the action
                let was_disturbed = session.take_overs() != take_overs;
                if was_disturbed && !has_left && !self.stage.is_cancelled() {
                    session.info("You took over during that action: doing it again");
                    continue;
                }
                let place = format!("action {} ({})", index + 1, step_name(action));
                if !action.optional {
                    return Err(Error::Failed(format!("{place} failed: {error}")));
                }
                session.info(format!("{place} failed, but is optional: {error}"));
            }
            self.stage.previous = step.actions.get(index).cloned();
            index += 1;
            if has_left {
                self.stage.forget_map();
                let is_town = now.instance == Instance::Outpost && now.id != HALL_OF_MONUMENTS;
                if is_town && index < count {
                    // The quests so far may have taught skills, and given levels
                    self.team.load_own_build(session)?;
                    let reached = Checkpoint {
                        action: index,
                        map: now.id,
                    };
                    save(reached);
                    *from = Some(reached);
                }
            }
        }
        Ok(Played::Done)
    }

    /// Goes to where the step starts, and gives the index of the first action: after the last outpost it got to, or the one
    /// made for the area in which the player is. After many defeats some foes are dead, and the party goes on with the rest. Only for
    /// the last try, or if its quest does not go on there, it `leaves` for the outpost, where it loses its death penalty and meets all of
    /// them again.
    // CampaignStory.au3: CampaignStoryBegin
    fn begin(&mut self, step: &Written, from: Option<Checkpoint>, leaves: bool) -> Result<usize> {
        let session = self.stage.session;
        let from = from.filter(|from| from.action < step.actions.len());
        let first = from.map_or(0, |from| from.action);
        let map = self.stage.loaded_map()?;
        let is_here = |action: &Action| action.here == Some(map.id);
        let here = (first..step.actions.len()).find(|index| is_here(&step.actions[*index]));
        if let Some(index) = here.filter(|_| map.instance == Instance::Explorable && !leaves)
            && self.has_begun(&step.actions, index)?
            && self.is_alive_here()?
        {
            let name = map_name(map.id);
            session.info(format!("Already in {name}, going on from there"));
            return Ok(index);
        }
        if let Some(from) = from {
            session.info(format!("Going on from {}", map_name(from.map)));
        }
        self.stage
            .arrive_at(from.map_or(step.start, |from| from.map))?;
        Ok(first)
    }

    /// The player can be in the area of a later action because the step before ended there. A step that takes quests first has only come
    /// that far if one of those that it is about from there on is in the log, or one that it has taken if nobody is asked about one later.
    // Not in CampaignStoryBegin
    fn has_begun(&self, actions: &[Action], index: usize) -> Result<bool> {
        let (before, rest) = actions.split_at(index);
        let taken = before.iter().flat_map(quests_in);
        let taken: Vec<_> = taken.filter(|(_, what)| *what == QuestStep::Take).collect();
        if taken.is_empty() {
            return Ok(true);
        }
        let mut quests: Vec<_> = rest.iter().flat_map(quests_in).collect();
        if quests.is_empty() {
            quests = taken;
        }
        let session = self.stage.session;
        let log = self.stage.read("the quest log", || session.quest_log())?;
        Ok(quests
            .iter()
            .any(|(id, _)| log.iter().any(|it| it.id == *id)))
    }

    /// Waits to be revived first. False if the player ends up somewhere else, or stays dead.
    fn is_alive_here(&mut self) -> Result<bool> {
        let session = self.stage.session;
        if !self.stage.is_dead()? {
            return Ok(true);
        }
        match self.stage.walker()?.wait(session, Duration::ZERO) {
            Ok(ended) => Ok(ended == Ended::Done),
            Err(error) if is_end(&error) => Err(error),
            Err(error) => {
                session.warn(error.to_string());
                Ok(false)
            }
        }
    }
}

/// What a talk does with which quests.
fn quests_in(action: &Action) -> impl Iterator<Item = (QuestId, QuestStep)> + '_ {
    let dialogs = match &action.kind {
        ActionKind::Talk { dialogs, .. } => dialogs.as_slice(),
        _ => &[],
    };
    dialogs.iter().filter_map(|answer| match answer {
        Answer::Id(id) => quest_of(*id),
        _ => None,
    })
}

/// The next action that leads to another map, if that is the one where the player is now. Any later one would leave out a
/// part of the step.
// CampaignStory.au3: CampaignStoryNextArrival
fn next_arrival(actions: &[Action], index: usize, map: MapId) -> Option<usize> {
    let mut rest = actions.iter().enumerate().skip(index);
    let (next, to) = rest.find_map(|(index, action)| Some((index, action.kind.leads_to()?)))?;
    (to == map).then_some(next)
}

/// The user or the game ended it. A take over that led to another map is not among them: the step may go there next.
pub(crate) fn is_end(error: &Error) -> bool {
    matches!(error, Error::Stopped | Error::GameClosed)
}
