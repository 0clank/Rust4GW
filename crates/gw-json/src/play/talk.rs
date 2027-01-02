//! Talks, and arriving in an outpost in the middle of a campaign step.

use std::time::Duration;

use gw_api::npc::NpcFilter;
use gw_api::quests::{QuestStep, find_quest, is_needless, quest_of};
use gw_api::travel::travel_to;
use gw_api::vanquish::set_difficulty;
use gw_core::{
    Agent, AgentKind, Answer, Command, Completion, Difficulty, Error, Instance, MapId, Named,
    Position, Result, Session,
};
use gw_data::connections;
use gw_data::maps::without_festival;
use gw_engine::talk::offer_text;
use gw_engine::{Ended, GoOptions, Talk, Talked};

use super::stage::{Stage, TalkKey};
use super::{map_name, step_name};
use crate::format::{Action, ActionKind, Expect, Fight};

/// Longest time for the NPC to come into sight, and for one that may be missing.
// CampaignStory.au3: CAMPAIGN_STORY_FIND_MS, CampaignStoryTalk
const FIND_LIMIT: Duration = Duration::from_secs(20);
const FIND_LIMIT_OPTIONAL: Duration = Duration::from_secs(5);
/// Between two looks at the names of those in sight.
const NAME_INTERVAL: Duration = Duration::from_millis(250);

/// Whoever is this near is in sight for sure.
const IN_SIGHT: f32 = 2_500.0;

impl Stage<'_> {
    /// Talks to an NPC. In a campaign step and in a mission of the story the quest goes on with it, so there more is tried before it
    /// fails.
    // CampaignStory.au3: CampaignStoryTalk
    pub fn talk(&mut self, action: &Action) -> Result<Ended> {
        let session = self.session;
        // The same talk is about less when the step is played again
        let whole = self.key(action)?;
        let shortened = self.without_what_is_done(action)?;
        let action = shortened.as_ref().unwrap_or(action);
        if let ActionKind::Talk { dialogs, .. } = &action.kind
            && dialogs.is_empty()
            && shortened.is_some()
        {
            session.info("The quest log shows that this talk was done already, going on");
            return Ok(Ended::Done);
        }
        let Some(key) = self.key(action)? else {
            return Err(Error::Failed("this is not a talk".into()));
        };
        if let ActionKind::Talk {
            skip_if_done: true,
            dialogs,
            ..
        } = &action.kind
            && is_done(session, dialogs)?
        {
            session.info("The quest log shows that this talk is not needed");
            return Ok(Ended::Done);
        }
        match self.come_into_sight(action)? {
            Ended::Done => {}
            ended => return Ok(ended),
        }
        let Some(talk) = self.talk_of(action)? else {
            return Err(Error::Failed("this is not a talk".into()));
        };
        let take_overs = session.take_overs();
        match self.walker()?.talk(session, &talk)? {
            Talked::Done => {
                self.remember([Some(key), whole]);
                return Ok(Ended::Done);
            }
            Talked::MapChanged => return Ok(Ended::MapChanged),
            Talked::InVain => {}
        }
        let in_vain = Error::Failed("the talk did nothing".into());
        if self.step.is_none() && !self.is_story {
            return Err(in_vain);
        }
        if talk.expect == Some(gw_engine::Expect::Bundle) {
            return Err(in_vain);
        }
        let is_known = |key: &TalkKey| {
            let step = self.step.as_ref();
            step.is_some_and(|step| step.talked.contains(key))
        };
        if is_known(&key) || whole.as_ref().is_some_and(is_known) {
            session.info("This talk was already done, going on");
            return Ok(Ended::Done);
        }
        // Neither says something about the quest: the step goes on without this talk, or the user was busy
        if action.optional || session.take_overs() != take_overs {
            return Err(in_vain);
        }
        match self.look_for_quest(action)? {
            Talked::Done => {
                self.remember([Some(key), whole]);
                Ok(Ended::Done)
            }
            Talked::MapChanged => Ok(Ended::MapChanged),
            Talked::InVain if self.step.is_some() => Err(self.cancel(action)),
            Talked::InVain => Err(in_vain),
        }
    }

    /// A step that is played again finds some of its quests taken already, and the rewards of others had: then the talk is only about
    /// the rest. `None` if the log says nothing like that.
    fn without_what_is_done(&self, action: &Action) -> Result<Option<Action>> {
        let ActionKind::Talk { dialogs, .. } = &action.kind else {
            return Ok(None);
        };
        if self.step.is_none() {
            return Ok(None);
        }
        let log = self.read("the quest log", || self.session.quest_log())?;
        // For some moments after a map has loaded, it is empty
        if log.is_empty() {
            return Ok(None);
        }
        let is_done = |answer: &&Answer| {
            let Answer::Id(id) = answer else {
                return false;
            };
            let has = |quest| log.iter().any(|one| one.id == quest);
            match quest_of(*id) {
                Some((quest, QuestStep::Take)) => has(quest),
                Some((quest, QuestStep::TakeReward)) => !has(quest),
                _ => false,
            }
        };
        let left: Vec<_> = dialogs.iter().filter(|it| !is_done(it)).cloned().collect();
        if left.len() == dialogs.len() {
            return Ok(None);
        }
        let mut action = action.clone();
        if let ActionKind::Talk { dialogs, .. } = &mut action.kind {
            *dialogs = left;
        }
        Ok(Some(action))
    }

    /// Last resort.
    pub fn look_for_quest(&mut self, action: &Action) -> Result<Talked> {
        let session = self.session;
        match self.talk_of(action)? {
            Some(talk) => self.walker()?.look_for_quest(session, &talk),
            None => Ok(Talked::InVain),
        }
    }

    /// Ends the campaign: the quest cannot go on, so starting the step over would lead to the same place.
    // CampaignStory.au3: CampaignStoryCancel
    pub fn cancel(&mut self, action: &Action) -> Error {
        let session = self.session;
        if let Ok(Some(window)) = session.dialog() {
            let offers: Vec<_> = window.offers.iter().map(offer_text).collect();
            let offers = match offers.is_empty() {
                true => "nothing".into(),
                false => offers.join(", "),
            };
            session.warn(format!("Offered by the NPC: {offers}"));
        }
        session.warn("If this was already done, choose the next step and start again");
        if let Some(step) = &mut self.step {
            step.is_cancelled = true;
        }
        // CampaignStory.au3: $runtime_status = 'WILL_PAUSE'
        Error::Refused(format!("no dialog worked: {}", step_name(action)))
    }

    /// Whether a quest that this talk takes is in the log.
    pub fn has_quest_of(&self, action: &Action) -> Result<bool> {
        let ActionKind::Talk { dialogs, .. } = &action.kind else {
            return Ok(false);
        };
        for answer in dialogs {
            if let Answer::Id(id) = answer
                && let Some((quest, QuestStep::Take)) = quest_of(*id)
                && find_quest(self.session, quest)?.is_some()
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn remember(&mut self, keys: [Option<TalkKey>; 2]) {
        if let Some(step) = &mut self.step {
            step.talked.extend(keys.into_iter().flatten());
        }
    }

    fn key(&self, action: &Action) -> Result<Option<TalkKey>> {
        let ActionKind::Talk {
            at,
            model,
            name,
            dialogs,
            ..
        } = &action.kind
        else {
            return Ok(None);
        };
        Ok(Some(TalkKey {
            map: self.loaded_map()?.id,
            model: *model,
            name: name.clone(),
            at: at.map(|at| (at.x.to_bits(), at.y.to_bits())),
            dialogs: dialogs.clone(),
        }))
    }

    /// Names can only be read of those in sight, so whoever is known by name and place is walked to first. It matters when a step is
    /// played again from the beginning of the map.
    fn come_into_sight(&mut self, action: &Action) -> Result<Ended> {
        let session = self.session;
        let ActionKind::Talk {
            at: Some(at),
            name: Some(_),
            ..
        } = &action.kind
        else {
            return Ok(Ended::Done);
        };
        let me = self.read("the player", || Ok(session.player()?.position))?;
        if at.distance_to(me) < IN_SIGHT {
            return Ok(Ended::Done);
        }
        match self.walker()?.go_to(session, *at, &GoOptions::default()) {
            // Whoever is looked for may be in sight all the same
            Ok(Ended::TimeLimit) | Err(Error::Failed(_)) => Ok(Ended::Done),
            result => result,
        }
    }

    /// `None` for any other action. Somebody who is only known by name is looked for first.
    fn talk_of<'a>(&self, action: &'a Action) -> Result<Option<Talk<'a>>> {
        let ActionKind::Talk {
            at,
            model,
            name,
            dialogs,
            expect,
            ..
        } = &action.kind
        else {
            return Ok(None);
        };
        let find_limit = match action.optional {
            true => FIND_LIMIT_OPTIONAL,
            false => FIND_LIMIT,
        };
        let npc = match name {
            Some(name) => find_named(self.session, name, *at, find_limit)?,
            None => NpcFilter {
                at: *at,
                model: *model,
            },
        };
        Ok(Some(Talk {
            npc,
            answers: dialogs,
            expect: expect.map(|expect| match expect {
                Expect::Bundle => gw_engine::Expect::Bundle,
                Expect::Cinematic => gw_engine::Expect::Cinematic,
            }),
            find_limit,
        }))
    }

    /// Travels to an outpost if the player is not there, and gets the party ready there.
    // CampaignStory.au3: CampaignStoryTravel
    pub fn arrive_at(&mut self, outpost: MapId) -> Result<()> {
        let session = self.session;
        self.unlock(outpost)?;
        travel_to(session, outpost, self.districts)?;
        self.loaded_map()?;
        self.set_up_team()
    }

    /// The team and normal mode, in the outpost where the player is.
    fn set_up_team(&mut self) -> Result<()> {
        let session = self.session;
        set_difficulty(session, Difficulty::Normal)?;
        let Some(step) = &self.step else {
            return Ok(());
        };
        self.places = step.team.set_up(session)?;
        let party = self.read("reading the party", || session.party())?;
        if party.size() == 1 {
            session.warn("The player is alone: make a team, or add heroes yourself");
        }
        Ok(())
    }
}

impl Stage<'_> {
    /// Whether the character can travel to an outpost. `None` if the game does not tell.
    pub fn has_unlocked(&self, outpost: MapId) -> Result<Option<bool>> {
        let unlocked = match self.session.completion(Completion::Unlocked) {
            Ok(unlocked) => unlocked,
            Err(error @ (Error::Stopped | Error::GameClosed)) => return Err(error),
            Err(_) => return Ok(None),
        };
        if unlocked.iter().next().is_none() {
            return Ok(None);
        }
        let is_known = |map| unlocked.contains(map);
        Ok(Some(
            is_known(outpost) || is_known(without_festival(outpost)),
        ))
    }

    /// The unlocked outpost with the shortest way, by the number of maps that `way` gives.
    fn nearest_unlocked(
        &self,
        way: impl Fn(MapId) -> Option<usize>,
    ) -> Result<Option<(MapId, usize)>> {
        let unlocked = self.session.completion(Completion::Unlocked)?;
        let ways = unlocked.iter().filter_map(|from| Some((from, way(from)?)));
        Ok(ways.min_by_key(|(from, maps)| (*maps, from.0)))
    }

    /// Walks to an outpost in which the character has never been, because nobody can travel there, and sets out from the nearest one
    /// to which it can. Only in a campaign: the story leads through outposts for the first time. Does nothing if no way on foot is
    /// known, for example over the sea.
    pub fn unlock(&mut self, outpost: MapId) -> Result<()> {
        let session = self.session;
        let map = self.loaded_map()?;
        let to = without_festival(outpost);
        if self.step.is_none() || without_festival(map.id) == to {
            return Ok(());
        }
        // If nobody knows, travelling tells
        if self.has_unlocked(outpost)? != Some(false) {
            return Ok(());
        }
        let way = |from| connections::way(from, None, to, &[]).map(|way| way.len());
        let nearest = self.nearest_unlocked(way)?;
        // A mission has no way out on foot, and a party that lost goes nowhere
        let is_outside = map.instance == Instance::Explorable;
        let is_stuck = is_outside
            && (self.has_unlocked(map.id)? == Some(true)
                || self.read("reading the party", || session.party())?.defeated);
        let here = way(map.id).filter(|_| !is_stuck);
        let first = match (here, nearest) {
            (None, None) => return Ok(()),
            (Some(here), Some((from, maps))) => (maps < here).then_some(from),
            (_, nearest) => nearest.map(|(from, _)| from),
        };
        let name = map_name(outpost);
        session.info(format!(
            "{name} is not unlocked yet, so the way there goes on foot"
        ));
        if let Some(first) = first {
            travel_to(session, first, self.districts)?;
            self.forget_map();
        }
        if self.loaded_map()?.instance == Instance::Outpost {
            self.set_up_team()?;
        }
        match self.walk_to(outpost, &Fight::default())? {
            Ended::Done => Ok(()),
            Ended::PartyWiped => Err(Error::PartyWiped),
            _ => Err(Error::Failed(format!(
                "the way to {name} was not walked to its end"
            ))),
        }
    }
}

/// Whether all quests and rewards of a talk are taken, or are not there to be taken.
fn is_done(session: &Session, answers: &[Answer]) -> Result<bool> {
    let ids = answers.iter().filter_map(|answer| match answer {
        Answer::Id(id) => Some(id),
        Answer::Text(_) => None,
    });
    for dialog in ids {
        let changes_log = matches!(
            quest_of(*dialog),
            Some((_, QuestStep::Take | QuestStep::TakeReward))
        );
        if changes_log && !is_needless(session, *dialog)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The nearest NPC in sight whose name has this in it, as soon as there is one.
pub(crate) fn find_named(
    session: &Session,
    name: &str,
    near: Option<Position>,
    limit: Duration,
) -> Result<NpcFilter> {
    session.send(Command::WatchDialogs)?;
    let mut found = None;
    let what = format!("somebody called {name}");
    session.wait_until(&what, limit, NAME_INTERVAL, || {
        found = named_in_sight(session, name, near)?;
        Ok(found.is_some())
    })?;
    found.ok_or_else(|| Error::Failed(format!("{what} is not here")))
}

/// The same, if its name is known already. The game tells names only a moment after it was asked for them, and only if somebody
/// watches the dialogs.
pub(crate) fn named_in_sight(
    session: &Session,
    name: &str,
    near: Option<Position>,
) -> Result<Option<NpcFilter>> {
    let wanted = name.to_lowercase();
    let near = match near {
        Some(near) => near,
        None => session.player()?.position,
    };
    let mut people = session.agents()?;
    people.retain(|agent| agent.is_npc() && agent.kind == AgentKind::Living);
    people.sort_by(|a, b| {
        let distance = |agent: &Agent| agent.position.distance_to(near);
        distance(a).total_cmp(&distance(b))
    });
    let mut found = None;
    // Asks for all of them at once, or each would cost a moment
    for agent in people {
        let name = session.name(Named::Agent(agent.id))?;
        if found.is_none() && name.is_some_and(|name| name.to_lowercase().contains(&wanted)) {
            found = Some(NpcFilter {
                at: Some(agent.position),
                model: Some(agent.model),
            });
        }
    }
    Ok(found)
}
