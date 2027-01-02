//! Quests, what NPCs offer, and what the player carries.

use std::collections::BTreeSet;

use gw_core::{
    AgentId, DialogAnswers, DialogId, DialogOffer, DialogWindow, ItemId, MapId, Named, Position,
    Quest, QuestId, Result, ShopEvent, ShopKind, ShopNews,
};

use super::{Value, World};
use crate::scenario::Shop;
use crate::unit::Role;

/// The dialog window, as a client sees it that was told to watch it.
#[derive(Default)]
pub(super) struct Talk {
    watched: bool,
    messages: u32,
    npc: Option<AgentId>,
    text: Option<String>,
    offers: Vec<DialogOffer>,
    answers: Vec<DialogId>,
    /// Names that were asked for.
    asked: BTreeSet<Named>,
    shops: Vec<ShopEvent>,
}

/// For the scenario and for tests.
impl World {
    /// The player gets a quest, which is the active one then.
    pub fn take_quest(&mut self, quest: QuestId) {
        if !self.quests().contains(&quest) {
            self.quests.push(Quest {
                id: quest,
                state: Quest::ACTIVE,
                marker: None,
            });
            self.make_active(quest);
        }
    }

    /// From now on the marker of the quest is here on this map, whether the quest is in the log or not.
    pub fn mark_quest(&mut self, quest: QuestId, map: MapId, at: Position) {
        self.quest_markers
            .retain(|(other, on, _)| (*other, *on) != (quest, map));
        self.quest_markers.push((quest, map, at));
        self.show_marker();
    }

    /// The game only keeps the marker of the active quest right.
    pub(super) fn show_marker(&mut self) {
        let here = self.maps[self.place].id;
        for quest in &mut self.quests {
            if Some(quest.id) == self.active_quest {
                let mut markers = self.quest_markers.iter();
                let marker = markers.find(|(of, map, _)| (*of, *map) == (quest.id, here));
                quest.marker = marker.map(|(_, _, at)| *at);
            }
        }
    }

    pub(super) fn make_active(&mut self, quest: QuestId) {
        self.active_quest = Some(quest);
        self.show_marker();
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
        self.active_quest = self.active_quest.filter(|active| *active != quest);
    }

    pub fn quests(&self) -> Vec<QuestId> {
        self.quests.iter().map(|quest| quest.id).collect()
    }

    /// The NPC that the player talks to goes on with this text and these options. For answers, whose window is closed before.
    pub fn say(&mut self, text: &str, offers: &[(DialogId, &str)]) {
        self.talk.npc = self.talking_to;
        self.talk.text = Some(text.to_owned());
        let offers = offers.iter().map(|(id, text)| DialogOffer {
            id: *id,
            text: Some((*text).to_owned()),
        });
        self.talk.offers = offers.collect();
        self.talk.messages += 1 + self.talk.offers.len() as u32;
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

    /// Something more that the player can answer.
    pub(super) fn offers(&mut self, id: DialogId, text: &str) {
        self.talk.offers.push(DialogOffer {
            id,
            text: Some(text.to_owned()),
        });
        self.talk.messages += 1;
    }

    pub(super) fn is_offered(&self, answer: DialogId) -> bool {
        self.talk.offers.iter().any(|it| it.id == answer)
    }

    /// Everything the NPC answers to is offered.
    pub(super) fn open_dialog(&mut self, npc: usize) {
        if let Some((joining, _)) = self.asks_to_join(npc) {
            let (id, text) = joining.asks.clone();
            self.say("", &[(id, &text)]);
            return;
        }
        if self.hands_over(npc) {
            return;
        }
        let Role::Npc {
            answers,
            later,
            texts,
            gives,
            says,
            shop,
            ..
        } = &self.units[npc].role
        else {
            return;
        };
        let opens = match shop {
            Shop::None => None,
            Shop::Merchant(wares) => Some((ShopKind::Merchant, wares.len())),
            Shop::Crafter(crafts) => Some((ShopKind::Crafter, crafts.len())),
            Shop::Trader(wares) | Shop::MaterialTrader(wares) => {
                Some((ShopKind::Trader, wares.len()))
            }
        };
        if let Some((kind, wares)) = opens.filter(|_| self.talk.watched) {
            // As in the game, which does not say whose shop it is
            let npc = None;
            self.talk.shops.push(ShopEvent::Opened { npc, kind });
            let count = wares as u32;
            self.talk.shops.push(ShopEvent::Wares { count });
            // The page of the window for selling
            self.talk.shops.push(ShopEvent::Opened { npc, kind });
        }
        let gift = gives.clone();
        let offer = |id: &DialogId| DialogOffer {
            id: *id,
            text: texts
                .iter()
                .find(|(named, _)| named == id)
                .map(|(_, text)| text.clone()),
        };
        self.talk.npc = Some(self.units[npc].id());
        self.talk.text = says.clone();
        let first = answers.iter().filter(|(id, _)| !later.contains(id));
        self.talk.offers = first.map(|(id, _)| offer(id)).collect();
        self.talk.messages += 1 + self.talk.offers.len() as u32;
        if let Some(gift) = gift.filter(|_| self.units[0].bundle.is_none()) {
            self.take_in_hands(gift);
        }
        self.offer_quests(npc);
    }

    pub(super) fn note_price(&mut self, item: ItemId, price: u32) {
        if self.talk.watched {
            self.talk.shops.push(ShopEvent::Price { item, price });
        }
    }

    pub(crate) fn read_shop_news(&self, after: u32) -> Result<Option<ShopNews>> {
        self.check(Value::Dialog)?;
        let new = self.talk.shops.iter().skip(after as usize);
        Ok(self.talk.watched.then(|| ShopNews {
            count: self.talk.shops.len() as u32,
            all: new.copied().collect(),
        }))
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
        self.talk.npc = None;
        self.talk.text = None;
        self.talk.offers.clear();
        self.talk.messages += 1;
    }

    pub(crate) fn read_quests(&self) -> Result<Vec<Quest>> {
        self.check(Value::Quests)?;
        self.check_loaded(None)?;
        Ok(self.quests.clone())
    }

    pub(crate) fn read_active_quest(&self) -> Result<Option<QuestId>> {
        self.check(Value::Quests)?;
        self.check_loaded(None)?;
        Ok(self.active_quest)
    }

    pub(crate) fn read_dialog(&self) -> Result<Option<DialogWindow>> {
        self.check(Value::Dialog)?;
        Ok(self.talk.watched.then(|| DialogWindow {
            messages: self.talk.messages,
            npc: self.talk.npc,
            text: self.talk.text.clone(),
            offers: self.talk.offers.clone(),
            complete: true,
        }))
    }

    /// As in the game, a name comes a moment after it was asked for: here at the second call.
    pub(crate) fn read_name(&mut self, of: Named) -> Result<Option<String>> {
        self.check(Value::Dialog)?;
        if !self.talk.watched || self.talk.asked.insert(of) {
            return Ok(None);
        }
        let agent = match of {
            Named::Agent(agent) => agent,
            // Made up, so that it can be told from others
            Named::Item(item) => return Ok(Some(format!("Item {item}"))),
        };
        let unit = self.units.iter().find(|unit| unit.id() == agent);
        Ok(unit.and_then(|unit| match &unit.role {
            Role::Npc { name, .. } => name.clone(),
            Role::Foe { .. } => {
                let name = unit.names[0].as_deref().map(str::to_owned);
                // Made up as well
                Some(name.unwrap_or_else(|| format!("Foe {}", unit.agent.model)))
            }
            Role::Summoned { .. } => unit.names[0].as_deref().map(str::to_owned),
            _ => None,
        }))
    }
}
