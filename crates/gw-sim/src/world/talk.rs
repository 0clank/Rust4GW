//! Quests, what NPCs offer, and what the player carries.

use gw_core::{DialogAnswers, DialogId, DialogOffer, DialogWindow, Quest, QuestId, Result};

use super::{Value, World};
use crate::unit::Role;

/// The dialog window, as a client sees it that was told to watch it.
#[derive(Default)]
pub(super) struct Talk {
    watched: bool,
    messages: u32,
    offers: Vec<DialogOffer>,
    answers: Vec<DialogId>,
}

/// For the scenario and for tests.
impl World {
    /// The player gets a quest.
    pub fn take_quest(&mut self, quest: QuestId) {
        if !self.quests().contains(&quest) {
            let state = Quest::ACTIVE;
            self.quests.push(Quest { id: quest, state });
        }
    }

    /// Everything for the quest is done, and its reward can be had.
    pub fn finish_quest(&mut self, quest: QuestId) {
        for one in self.quests.iter_mut().filter(|one| one.id == quest) {
            one.state |= Quest::REWARD;
        }
    }

    /// The quest leaves the log, as after its reward.
    pub fn end_quest(&mut self, quest: QuestId) {
        self.quests.retain(|one| one.id != quest);
    }

    pub fn quests(&self) -> Vec<QuestId> {
        self.quests.iter().map(|quest| quest.id).collect()
    }

    /// The player gets something to carry, or loses it. Another map takes it away.
    pub fn carry(&mut self, something: bool) {
        if let Some(player) = self.units.first_mut() {
            player.agent.weapon_type = u32::from(!something);
        }
    }
}

impl World {
    pub(super) fn watch_dialogs(&mut self) {
        self.talk.watched = true;
    }

    /// Everything the NPC answers to is offered.
    pub(super) fn open_dialog(&mut self, npc: usize) {
        let Role::Npc {
            answers,
            texts,
            gives,
            ..
        } = &self.units[npc].role
        else {
            return;
        };
        let gift = gives.clone();
        let offer = |id: &DialogId| DialogOffer {
            id: *id,
            text: texts
                .iter()
                .find(|(named, _)| named == id)
                .map(|(_, text)| text.clone()),
        };
        self.talk.offers = answers.iter().map(|(id, _)| offer(id)).collect();
        self.talk.messages += 1 + self.talk.offers.len() as u32;
        if gift.is_some() && self.units[0].bundle.is_none() {
            self.units[0].agent.weapon_type = 0;
            self.units[0].bundle = gift;
        }
    }

    /// Whoever sends commands is the user here.
    pub(super) fn note_answer(&mut self, answer: DialogId) {
        if self.talk.watched {
            self.talk.answers.push(answer);
        }
    }

    pub(crate) fn read_answers(&self) -> Result<Option<DialogAnswers>> {
        self.check(Value::Dialog)?;
        Ok(self.talk.watched.then(|| DialogAnswers {
            count: self.talk.answers.len() as u32,
            last: self.talk.answers.clone(),
        }))
    }

    pub(super) fn close_dialog(&mut self) {
        self.talk.offers.clear();
        self.talk.messages += 1;
    }

    pub(crate) fn read_quests(&self) -> Result<Vec<Quest>> {
        self.check(Value::Quests)?;
        self.check_loaded(None)?;
        Ok(self.quests.clone())
    }

    pub(crate) fn read_dialog(&self) -> Result<Option<DialogWindow>> {
        self.check(Value::Dialog)?;
        Ok(self.talk.watched.then(|| DialogWindow {
            messages: self.talk.messages,
            offers: self.talk.offers.clone(),
            complete: true,
        }))
    }
}
