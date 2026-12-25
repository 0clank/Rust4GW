//! Talks with NPCs that are checked: whether a quest was taken, something was handed over, or a cinematic began.

use std::collections::HashSet;
use std::time::Duration;

use gw_api::npc::{NpcFilter, find_npcs, find_offer, go_to_npc, has_text};
use gw_api::quests::{QuestStep, quest_of};
use gw_core::{
    AgentId, Answer, Command, DialogId, DialogOffer, DialogWindow, Error, Instance, Position,
    QuestId, Result, Session,
};

use crate::cinematics::{is_cinematic, wait_loaded};
use crate::walker::{GoOptions, Walker};
use crate::watch::{self, Halt, Watch};

/// What a talk has to lead to, besides what its dialogs say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expect {
    /// Something to carry.
    Bundle,
    Cinematic,
}

#[derive(Clone, Copy, Debug)]
pub struct Talk<'a> {
    pub npc: NpcFilter,
    /// Given one after the other.
    pub answers: &'a [Answer],
    pub expect: Option<Expect>,
    /// Longest time for the NPC to come into sight.
    pub find_limit: Duration,
}

/// How a talk ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub enum Talked {
    Done,
    /// The player is on another map, or one is loading.
    MapChanged,
    /// The NPC was there, but nothing came of it, also after talking again.
    InVain,
}

// CampaignStory.au3: CAMPAIGN_STORY_TALKS, and 6 in CampaignStoryTalk
const TALKS: u32 = 3;
const TALKS_FOR_BUNDLE: u32 = 6;
/// Closer than this, the player goes straight to the NPC.
pub(crate) const APPROACH: f32 = 600.0;
/// This far from the point is close enough to do something there.
// CampaignStory.au3: CAMPAIGN_STORY_FIND_RANGE
pub(crate) const REACHED: f32 = 1_200.0;
/// Time for the quest log to change.
const LOG_LIMIT: Duration = Duration::from_secs(3);
// CampaignStory.au3: CampaignStoryTalkQuest
const MOST_PICKS: u32 = 6;

impl Walker {
    /// Goes to an NPC and gives the answers, again if they had no effect.
    ///
    /// The quest log tells it for quests and rewards. Of all others, what NPCs offer: see [`Command::WatchDialogs`]. Without
    /// that they count as done. Fails if the NPC is not there or cannot be reached.
    // CampaignStory.au3: CampaignStoryTalk, without the talks that the user has had by hand
    pub fn talk(&mut self, session: &Session, talk: &Talk) -> Result<Talked> {
        end(self
            .on_map(session)
            .and_then(|watch| self.talk_here(&watch, talk)))
    }

    /// Last resort if the answers of a talk do not work: chooses what looks like a quest among those that the NPC offers, the
    /// wanted one first, until something moves. [`Talked::InVain`] too if nobody watches the dialogs.
    // CampaignStory.au3: CampaignStoryTalkQuest
    pub fn look_for_quest(&mut self, session: &Session, talk: &Talk) -> Result<Talked> {
        end(self
            .on_map(session)
            .and_then(|watch| self.look_for_quest_here(&watch, talk)))
    }

    fn talk_here(&mut self, watch: &Watch, talk: &Talk) -> watch::Result<Talked> {
        let session = watch.session;
        if let Some(at) = talk.npc.at
            && watch.me()?.position.distance_to(at) > APPROACH
        {
            // NPCs far away cannot be seen
            self.reach(watch, at, true)?;
        }
        if has_text(talk.answers) {
            watch.send(Command::WatchDialogs)?;
        }
        let wants_bundle = talk.expect == Some(Expect::Bundle);
        let mut tried = HashSet::new();
        let talks = if wants_bundle {
            TALKS_FOR_BUNDLE
        } else {
            TALKS
        };
        for number in 1..=talks {
            self.wait_while_dead(watch)?;
            let limit = if number == 1 {
                talk.find_limit
            } else {
                Duration::ZERO
            };
            let is_free = |id| !tried.contains(&id) || (number == 2 && !wants_bundle);
            let Some(npc) = self.wait_for_npc(watch, &talk.npc, limit, is_free)? else {
                if number == 1 {
                    return Err(Error::Failed("the NPC is not there".into()).into());
                }
                if !wants_bundle {
                    // Nobody else to try
                    break;
                }
                // Everyone was asked: the first one again
                tried.clear();
                session.sleep(Duration::from_secs(2))?;
                continue;
            };
            tried.insert(npc);
            match self.go_and_answer(watch, npc, talk) {
                Ok(true) => return Ok(Talked::Done),
                Ok(false) => {}
                Err(Halt::Error(Error::Failed(why))) => {
                    watch.check_map()?;
                    // Another NPC around may give it, and the way can be free the next time
                    session.warn(format!("The talk failed: {why}"));
                }
                Err(halt) => return Err(halt),
            }
            if number < talks && !wants_bundle {
                session.info("The dialog did not work, talking again");
            }
            session.sleep(Duration::from_millis(1_500))?;
            watch.check_map()?;
        }
        Ok(Talked::InVain)
    }

    /// One talk. True if everything came of it that had to.
    fn go_and_answer(&mut self, watch: &Watch, npc: AgentId, talk: &Talk) -> watch::Result<bool> {
        let session = watch.session;
        let before = window(watch)?.map(|window| window.messages);
        self.approach(watch, npc)?;
        if !talk.answers.is_empty() {
            wait_for_offers(watch, before, Duration::from_millis(1_500))?;
        }
        let wants_cinematic = talk.expect == Some(Expect::Cinematic);
        let mut is_done = true;
        let mut last_seen = before;
        for (index, wanted) in talk.answers.iter().enumerate() {
            if wants_cinematic && self.has_cinematic_begun(watch)? {
                break;
            }
            watch.check_map()?;
            let is_last = index + 1 == talk.answers.len();
            let dialog = match wanted {
                Answer::Id(id) => *id,
                Answer::Text(text) => {
                    let found = find_offer(session, text, last_seen);
                    watch.check_map()?;
                    let Some(id) = found? else {
                        is_done &= !is_last;
                        continue;
                    };
                    id
                }
            };
            last_seen = window(watch)?.map(|window| window.messages);
            // Quests taken and rewards all have to work. Of the others, those before the last one may already be done
            if !answer(watch, dialog, before)? && (is_last || changes_log(dialog)) {
                is_done = false;
            }
        }
        match talk.expect {
            None => Ok(is_done),
            Some(Expect::Bundle) => wait_for_bundle(watch, Duration::from_secs(3)),
            Some(Expect::Cinematic) => {
                self.wait_for_cinematic(watch, Duration::from_secs(5))?;
                let has_begun = self.has_cinematic_begun(watch)?;
                if has_begun {
                    wait_loaded(session)?;
                }
                Ok(has_begun)
            }
        }
    }

    fn look_for_quest_here(&mut self, watch: &Watch, talk: &Talk) -> watch::Result<Talked> {
        let session = watch.session;
        if window(watch)?.is_none() {
            return Ok(Talked::InVain);
        }
        session.warn("The dialogs do not work: looking for a quest among those offered");
        let wants_cinematic = talk.expect == Some(Expect::Cinematic);
        let mut chosen = HashSet::new();
        let mut has_moved = false;
        for _ in 0..TALKS {
            let Some(npc) = self.wait_for_npc(watch, &talk.npc, Duration::ZERO, |_| true)? else {
                break;
            };
            let mut before = window(watch)?.map(|window| window.messages);
            match self.approach(watch, npc) {
                Err(Halt::Error(Error::Failed(why))) => {
                    watch.check_map()?;
                    session.warn(why);
                    break;
                }
                result => result?,
            }
            wait_for_offers(watch, before, Duration::from_secs(4))?;
            let mut picks = 0;
            while picks < MOST_PICKS {
                let Some(now) = window(watch)? else { break };
                if Some(now.messages) == before {
                    break;
                }
                let wanted = wanted_of(&now, talk.answers);
                let Some(offer) = best_offer(&now.offers, &wanted, &chosen) else {
                    break;
                };
                picks += 1;
                chosen.insert(offer.id);
                session.info(format!("Trying {}", offer_text(offer)));
                let is_expected = wanted.contains(&offer.id);
                before = Some(now.messages);
                watch.send(Command::Dialog(offer.id))?;
                if wants_cinematic {
                    self.wait_for_cinematic(watch, Duration::from_secs(3))?;
                    if self.has_cinematic_begun(watch)? {
                        wait_loaded(session)?;
                        return Ok(Talked::Done);
                    }
                }
                let has_answered = wait_for_offers(watch, before, Duration::from_secs(3))?;
                has_moved |= match quest_of(offer.id) {
                    // Only questions about the quest: the answers are on the next page
                    Some((_, QuestStep::Ask | QuestStep::AskAgain | QuestStep::AskForReward)) => {
                        false
                    }
                    Some((quest, step @ (QuestStep::Take | QuestStep::TakeReward))) => {
                        wait_for_log(watch, quest, step)?
                    }
                    _ => has_answered || is_expected,
                };
                if has_moved && !wants_cinematic && (is_expected || is_log_done(watch, talk)?) {
                    return Ok(Talked::Done);
                }
            }
            if picks == 0 {
                // Nothing left to choose, also after talking again
                break;
            }
        }
        Ok(if has_moved && !wants_cinematic {
            Talked::Done
        } else {
            Talked::InVain
        })
    }

    /// Goes to a point to do something there. Fails if the player is still too far away for that.
    // CampaignStory.au3: CampaignStoryReach
    pub(crate) fn reach(&mut self, watch: &Watch, to: Position, fight: bool) -> watch::Result<()> {
        let options = GoOptions {
            fight,
            ..GoOptions::default()
        };
        match self.go(watch, to, &options) {
            Ok(_) | Err(Halt::Error(Error::Failed(_) | Error::PartyWiped)) => {}
            Err(halt) => return Err(halt),
        }
        let me = watch.me()?;
        let away = me.position.distance_to(to);
        if me.is_dead() || away >= REACHED {
            let why = format!("did not get to {}, {}, still {away:.0} away", to.x, to.y);
            return Err(Error::Failed(why).into());
        }
        Ok(())
    }

    /// Goes to an NPC and opens its dialog.
    // CampaignStory.au3: CampaignStoryApproach, then GoToNPC
    fn approach(&mut self, watch: &Watch, npc: AgentId) -> watch::Result<()> {
        let session = watch.session;
        let gone = || Error::Failed("the NPC is gone".into());
        let agent = watch.read(|| session.agent(npc))?.ok_or_else(gone)?;
        if watch.me()?.distance_to(&agent) >= APPROACH {
            self.reach(watch, agent.position, true)?;
        }
        let result = go_to_npc(session, npc);
        watch.check_map_only()?;
        Ok(result?)
    }

    /// Waits for an NPC to come into sight, fighting meanwhile.
    // CampaignStory.au3: CampaignStoryWaitNPC
    pub(crate) fn wait_for_npc(
        &mut self,
        watch: &Watch,
        filter: &NpcFilter,
        limit: Duration,
        is_free: impl Fn(AgentId) -> bool,
    ) -> watch::Result<Option<AgentId>> {
        let session = watch.session;
        let start = session.now();
        loop {
            let found = watch.read(|| find_npcs(session, filter))?;
            if let Some(npc) = found.iter().find(|npc| is_free(npc.id)) {
                return Ok(Some(npc.id));
            }
            if session.now().saturating_sub(start) >= limit {
                return Ok(None);
            }
            self.fight_here(watch)?;
            session.sleep(Duration::from_millis(500))?;
        }
    }

    /// Ends when a cinematic begins, or after this time.
    // CampaignStory.au3: CampaignStoryWaitCinematic
    fn wait_for_cinematic(&self, watch: &Watch, limit: Duration) -> watch::Result<()> {
        let session = watch.session;
        let start = session.now();
        while session.now().saturating_sub(start) < limit && !self.has_cinematic_begun(watch)? {
            session.sleep(Duration::from_millis(100))?;
        }
        Ok(())
    }

    /// Here, or on a map made for it. It may have been skipped already.
    fn has_cinematic_begun(&self, watch: &Watch) -> watch::Result<bool> {
        let session = watch.session;
        let is_here = || -> Result<bool> {
            let map = session.map()?;
            Ok(map.id != watch.map || map.instance == Instance::Loading || is_cinematic(session)?)
        };
        match is_here() {
            Err(error) if !error.is_passing() => Err(error.into()),
            result => Ok(result.unwrap_or(false) || watch.cinematics.were_seen()),
        }
    }
}

fn end(result: watch::Result<Talked>) -> Result<Talked> {
    match result {
        Ok(talked) => Ok(talked),
        // Only a walker is cut short
        Err(Halt::MapChanged | Halt::CutShort) => Ok(Talked::MapChanged),
        Err(Halt::Error(error)) => Err(error),
    }
}

/// `None` if nobody watches, and also if it cannot be read: then nothing is known of it.
fn window(watch: &Watch) -> watch::Result<Option<DialogWindow>> {
    match watch.session.dialog() {
        Ok(window) => Ok(window),
        Err(error) if error.is_passing() => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Waits until the window is complete. True if there was any message since `before`.
// Utils-DialogCapture.au3: DialogOffersWait
fn wait_for_offers(watch: &Watch, before: Option<u32>, limit: Duration) -> watch::Result<bool> {
    let session = watch.session;
    let start = session.now();
    let mut last = before;
    let mut quiet_since = start;
    while let Some(window) = window(watch)? {
        let now = session.now();
        if Some(window.messages) != last {
            last = Some(window.messages);
            quiet_since = now;
        }
        let quiet = now.saturating_sub(quiet_since);
        // The game gives the texts a moment later, or never
        let is_complete = window.complete || quiet > Duration::from_millis(500);
        let is_over = last != before && is_complete && quiet > Duration::from_millis(300);
        if is_over || now.saturating_sub(start) >= limit {
            break;
        }
        session.sleep(Duration::from_millis(50))?;
    }
    Ok(last != before)
}

fn changes_log(dialog: DialogId) -> bool {
    matches!(
        quest_of(dialog),
        Some((_, QuestStep::Take | QuestStep::TakeReward))
    )
}

/// Gives one answer. False if it did nothing. `opened` is the number of messages before the window was opened.
// CampaignStory.au3: CampaignStorySendDialog
fn answer(watch: &Watch, dialog: DialogId, opened: Option<u32>) -> watch::Result<bool> {
    let session = watch.session;
    let before = window(watch)?;
    watch.send(Command::Dialog(dialog))?;
    session.sleep_about(Duration::from_secs(1))?;
    if let Some((quest, step @ (QuestStep::Take | QuestStep::TakeReward))) = quest_of(dialog) {
        return wait_for_log(watch, quest, step);
    }
    let (Some(before), Some(after)) = (before, window(watch)?) else {
        // It cannot be known
        return Ok(true);
    };
    let was_offered =
        Some(before.messages) != opened && before.offers.iter().any(|offer| offer.id == dialog);
    if was_offered || after.messages != before.messages {
        return Ok(true);
    }
    // Leaving the map is an effect too
    watch.check_map()?;
    Ok(false)
}

/// Whether the log is as it should be after taking a quest or its reward. Gives the game some time for it.
// CampaignStory.au3: CampaignStoryQuestChanged, CampaignStoryQuestAsWanted
fn wait_for_log(watch: &Watch, quest: QuestId, step: QuestStep) -> watch::Result<bool> {
    let session = watch.session;
    let start = session.now();
    loop {
        let quests = watch.read(|| session.quests())?;
        if quests.contains(&quest) == (step == QuestStep::Take) {
            return Ok(true);
        }
        if session.now().saturating_sub(start) >= LOG_LIMIT {
            return Ok(false);
        }
        session.sleep(Duration::from_millis(250))?;
    }
}

/// The last answer takes a quest or its reward, and the log shows that it is done.
// CampaignStory.au3: CampaignStoryQuestDone
fn is_log_done(watch: &Watch, talk: &Talk) -> watch::Result<bool> {
    let last = match talk.answers.last() {
        Some(Answer::Id(id)) => quest_of(*id),
        _ => None,
    };
    match last {
        Some((quest, step @ (QuestStep::Take | QuestStep::TakeReward))) => {
            let quests = watch.read(|| watch.session.quests())?;
            Ok(quests.contains(&quest) == (step == QuestStep::Take))
        }
        _ => Ok(false),
    }
}

// CampaignStory.au3: CampaignStoryWaitBundle
pub(crate) fn wait_for_bundle(watch: &Watch, limit: Duration) -> watch::Result<bool> {
    let session = watch.session;
    let start = session.now();
    loop {
        if watch.me()?.weapon_type == 0 {
            return Ok(true);
        }
        if session.now().saturating_sub(start) >= limit {
            return Ok(false);
        }
        session.sleep(Duration::from_millis(150))?;
    }
}

/// The numbers of the answers. Of those with a text only the ones that are offered now, as the others are not known.
fn wanted_of(window: &DialogWindow, answers: &[Answer]) -> Vec<DialogId> {
    let ids = answers.iter().filter_map(|answer| match answer {
        Answer::Id(id) => Some(*id),
        Answer::Text(text) => match window.offers_with(text)[..] {
            [offer] => Some(offer.id),
            _ => None,
        },
    });
    ids.collect()
}

/// The most promising one that was not chosen yet. The first one if two are as good.
// CampaignStory.au3: CampaignStoryBestOffer
fn best_offer<'a>(
    offers: &'a [DialogOffer],
    wanted: &[DialogId],
    chosen: &HashSet<DialogId>,
) -> Option<&'a DialogOffer> {
    let wants_mission = wanted.last().is_some_and(|last| quest_of(*last).is_none());
    let rank = |offer: &DialogOffer| {
        let quest = quest_of(offer.id);
        let mut rank = match quest {
            Some((_, QuestStep::TakeReward)) => 9,
            Some((_, QuestStep::Take)) => 8,
            Some((_, QuestStep::GoOn)) => 7,
            Some((_, QuestStep::AskForReward)) => 6,
            Some((_, QuestStep::Ask)) => 5,
            Some((_, QuestStep::AskAgain)) => 0,
            // Missions and visions have small numbers. Merchants and the like have big ones
            None if wants_mission && (0x80..0x1000).contains(&offer.id.0) => 2,
            None => 0,
        };
        let is_expected = wanted.contains(&offer.id);
        if rank == 0 && !is_expected {
            return 0;
        }
        if is_expected {
            rank += 200;
        }
        let same_quest = |other: &DialogId| {
            quest.is_some_and(|(quest, _)| quest_of(*other).is_some_and(|(id, _)| id == quest))
        };
        if wanted.iter().any(same_quest) {
            rank += 100;
        }
        rank
    };
    let mut best = None;
    let mut best_rank = 0;
    for offer in offers.iter().filter(|offer| !chosen.contains(&offer.id)) {
        let rank = rank(offer);
        if rank > best_rank {
            (best, best_rank) = (Some(offer), rank);
        }
    }
    best
}

/// An offer as a message shows it: `0x833E01 "I will help"`.
// CampaignStory.au3: CampaignStoryDialogText
pub fn offer_text(offer: &DialogOffer) -> String {
    let text = offer.text.as_deref().unwrap_or("text unknown");
    format!("0x{:X} \"{text}\"", offer.id.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn best(offers: &[u32], wanted: &[u32], chosen: &[u32]) -> Option<u32> {
        let offers: Vec<_> = offers
            .iter()
            .map(|id| DialogOffer {
                id: DialogId(*id),
                text: None,
            })
            .collect();
        let wanted: Vec<_> = wanted.iter().copied().map(DialogId).collect();
        let chosen = chosen.iter().copied().map(DialogId).collect();
        best_offer(&offers, &wanted, &chosen).map(|offer| offer.id.0)
    }

    #[test]
    fn the_quest_that_is_wanted_comes_first() {
        // Another quest's reward ranks above a question, but this question is about the wanted quest
        let offers = [0x7F, 0x83_4007, 0x83_3E03];
        assert_eq!(best(&offers, &[0x83_3E01], &[]), Some(0x83_3E03));
        assert_eq!(best(&offers, &[0x83_3E01], &[0x83_3E03]), Some(0x83_4007));
        assert_eq!(
            best(&offers, &[0x83_3E01], &[0x83_3E03, 0x83_4007]),
            None,
            "0x7F is no quest"
        );
    }

    #[test]
    fn mission_dialogs_only_count_for_a_mission() {
        assert_eq!(best(&[0x84], &[0x83_3E01], &[]), None);
        assert_eq!(best(&[0x1000, 0x84, 0x85], &[0x86], &[]), Some(0x84));
        // Named in the file, so it is wanted whatever it looks like
        assert_eq!(best(&[0x84, 0x1000], &[0x1000], &[]), Some(0x1000));
    }
}
