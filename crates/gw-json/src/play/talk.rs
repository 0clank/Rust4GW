//! Talks, and arriving in an outpost in the middle of a campaign step.

use std::time::Duration;

use gw_api::npc::NpcFilter;
use gw_api::quests::{QuestStep, find_quest, is_needless, quest_of};
use gw_api::travel::travel_to;
use gw_api::vanquish::set_difficulty;
use gw_core::{Answer, Completion, Difficulty, Error, Instance, MapId, Result, Session};
use gw_data::connections;
use gw_data::maps::without_festival;
use gw_engine::talk::offer_text;
use gw_engine::{Ended, Talk, Talked};

use super::stage::{Stage, TalkKey};
use super::{map_name, step_name};
use crate::format::{Action, ActionKind, Expect, Fight};

/// Longest time for the NPC to come into sight, and for one that may be missing.
// CampaignStory.au3: CAMPAIGN_STORY_FIND_MS, CampaignStoryTalk
const FIND_LIMIT: Duration = Duration::from_secs(20);
const FIND_LIMIT_OPTIONAL: Duration = Duration::from_secs(5);

impl Stage<'_> {
    /// Talks to an NPC. In a campaign step the quest goes on with it, so there more is tried before it fails.
    // CampaignStory.au3: CampaignStoryTalk
    pub fn talk(&mut self, action: &Action) -> Result<Ended> {
        let session = self.session;
        let (Some(talk), Some(key)) = (talk_of(action), self.key(action)?) else {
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
        let take_overs = session.take_overs();
        match self.walker()?.talk(session, &talk)? {
            Talked::Done => {
                self.remember(key);
                return Ok(Ended::Done);
            }
            Talked::MapChanged => return Ok(Ended::MapChanged),
            Talked::InVain => {}
        }
        let in_vain = Error::Failed("the talk did nothing".into());
        let Some(step) = &self.step else {
            return Err(in_vain);
        };
        if talk.expect == Some(gw_engine::Expect::Bundle) {
            return Err(in_vain);
        }
        if step.talked.contains(&key) {
            session.info("This talk was already done, going on");
            return Ok(Ended::Done);
        }
        // Neither says something about the quest: the step goes on without this talk, or the user was busy
        if action.optional || session.take_overs() != take_overs {
            return Err(in_vain);
        }
        match self.look_for_quest(action)? {
            Talked::Done => {
                self.remember(key);
                Ok(Ended::Done)
            }
            Talked::MapChanged => Ok(Ended::MapChanged),
            Talked::InVain => Err(self.cancel(action)),
        }
    }

    /// Last resort in a campaign step.
    pub fn look_for_quest(&mut self, action: &Action) -> Result<Talked> {
        let session = self.session;
        match talk_of(action) {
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

    fn remember(&mut self, key: TalkKey) {
        if let Some(step) = &mut self.step {
            step.talked.insert(key);
        }
    }

    fn key(&self, action: &Action) -> Result<Option<TalkKey>> {
        let ActionKind::Talk {
            at, model, dialogs, ..
        } = &action.kind
        else {
            return Ok(None);
        };
        Ok(Some(TalkKey {
            map: self.loaded_map()?.id,
            model: *model,
            at: at.map(|at| (at.x.to_bits(), at.y.to_bits())),
            dialogs: dialogs.clone(),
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
        if party.heroes.is_empty() {
            session.warn("There are no heroes in the party: make a team, or add them yourself");
        }
        Ok(())
    }
}

impl Stage<'_> {
    /// Walks to an outpost in which the character has never been, because nobody can travel there. Only in a campaign: the
    /// story leads through outposts for the first time. Does nothing if no way on foot is known, for example over the sea.
    pub fn unlock(&mut self, outpost: MapId) -> Result<()> {
        let session = self.session;
        let map = self.loaded_map()?;
        let to = without_festival(outpost);
        if self.step.is_none() || without_festival(map.id) == to {
            return Ok(());
        }
        let unlocked = match session.completion(Completion::Unlocked) {
            Ok(unlocked) => unlocked,
            Err(error @ (Error::Stopped | Error::GameClosed)) => return Err(error),
            // Travelling tells
            Err(_) => return Ok(()),
        };
        let is_known = |map| unlocked.contains(map);
        if unlocked.iter().next().is_none() || is_known(outpost) || is_known(to) {
            return Ok(());
        }
        if connections::way(map.id, None, to, &[]).is_none() {
            return Ok(());
        }
        let name = map_name(outpost);
        session.info(format!(
            "{name} is not unlocked yet, so the way there goes on foot"
        ));
        if map.instance == Instance::Outpost {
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

/// `None` for any other action.
fn talk_of(action: &Action) -> Option<Talk<'_>> {
    let ActionKind::Talk {
        at,
        model,
        dialogs,
        expect,
        ..
    } = &action.kind
    else {
        return None;
    };
    Some(Talk {
        npc: NpcFilter {
            at: *at,
            model: *model,
        },
        answers: dialogs,
        expect: expect.map(|expect| match expect {
            Expect::Bundle => gw_engine::Expect::Bundle,
            Expect::Cinematic => gw_engine::Expect::Cinematic,
        }),
        find_limit: if action.optional {
            FIND_LIMIT_OPTIONAL
        } else {
            FIND_LIMIT
        },
    })
}
