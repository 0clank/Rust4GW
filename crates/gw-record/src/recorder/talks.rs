//! What NPCs are called, say and sell. For this the game is asked to tell about its dialogs.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use gw_api::trade::batch;
use gw_core::{
    AgentId, Command, DialogId, Error, Game, Item, ItemId, ModelId, Named, Result, ShopEvent,
    ShopKind,
};

use super::{digits, read};
use crate::entry::{Offer, Ware, What};

/// A page that changes no more is written. The game gives its options one after the other.
const SETTLED: Duration = Duration::from_millis(200);
/// Texts that have not come by now do not come any more.
const TEXTS: Duration = Duration::from_secs(2);
/// A page this long after an answer has nothing to do with it.
const ANSWERED: Duration = Duration::from_secs(4);
/// The wares come after the window. Those of the shop before can still be there until then.
const WARES: Duration = Duration::from_secs(1);
/// There can be many wares, and the game tells few names at a time.
const WARE_NAMES: Duration = Duration::from_secs(15);
/// So many shops can wait for the names of their wares, also when their window is closed.
const OPEN_SHOPS: usize = 8;
/// So many seconds. Some have no name.
const NAME_TRIES: u32 = 30;
/// The game is asked for the names of so many kinds of foes in one look. A map has many, and looks have to stay short.
const FOES_AT_ONCE: usize = 4;

#[derive(Default)]
pub(super) struct Talks {
    asked: bool,
    failed: bool,
    /// NPCs whose name is not known yet, and for how many seconds.
    nameless: BTreeMap<AgentId, u32>,
    /// The same for each kind of foe, with one of them. All of a kind have the same name.
    nameless_foes: BTreeMap<ModelId, (AgentId, u32)>,
    named_foes: BTreeSet<ModelId>,
    page: Page,
    /// The last answer.
    answer: Option<(Duration, DialogId)>,
    /// So many clicks and messages about shops have been read.
    clicks: Option<u32>,
    news: Option<u32>,
    /// Those that are not written yet. The window of the last one can still be open.
    shops: Vec<Shop>,
    /// How many wares the game has said that there are, before it has opened a shop.
    counts: Vec<u32>,
}

/// The page of the dialog window that is open.
#[derive(Default)]
struct Page {
    messages: u32,
    since: Duration,
    is_written: bool,
    /// Who spoke last.
    npc: Option<AgentId>,
}

/// A shop that was just opened.
struct Shop {
    npc: AgentId,
    kind: ShopKind,
    since: Duration,
    /// How many wares the game has said that there are.
    counts: Vec<u32>,
    wares: Vec<Item>,
    names: BTreeMap<ItemId, String>,
}

impl Talks {
    /// The map has changed.
    pub fn forget(&mut self) {
        self.nameless.clear();
        self.nameless_foes.clear();
        self.answer = None;
        self.shops.clear();
        self.counts.clear();
        self.page.npc = None;
        self.page.is_written = true;
    }

    /// An NPC came into sight.
    pub fn meets(&mut self, npc: AgentId) {
        self.nameless.insert(npc, 0);
    }

    /// A foe came into sight.
    pub fn meets_foe(&mut self, foe: AgentId, kind: ModelId) {
        if !self.named_foes.contains(&kind) {
            // The one before can be out of sight by now
            self.nameless_foes.insert(kind, (foe, 0));
        }
    }

    pub fn answered(&mut self, now: Duration, answer: DialogId) {
        self.answer = Some((now, answer));
    }

    /// What is new. Says once if the game does not tell about dialogs, and then the recording goes on without them.
    pub fn look(&mut self, game: &dyn Game, now: Duration, is_seldom: bool) -> Result<Vec<What>> {
        let mut news = Vec::new();
        if self.failed {
            return Ok(news);
        }
        if !self.asked {
            match game.send(&Command::WatchDialogs) {
                Ok(()) => self.asked = true,
                Err(Error::GameClosed) => return Err(Error::GameClosed),
                // The map may still be loading
                Err(error) if error.is_passing() => return Ok(news),
                Err(error) => {
                    self.failed = true;
                    let level = "warning".into();
                    let text =
                        format!("NPCs and foes are recorded without names and dialogs: {error}");
                    return Ok(vec![What::Message { level, text }]);
                }
            }
        }
        self.look_at_names(game, is_seldom, &mut news)?;
        self.look_at_page(game, now, &mut news)?;
        self.look_at_shop(game, now, &mut news)?;
        Ok(news)
    }

    /// The game answers to one at a time, so each look counts.
    fn look_at_names(
        &mut self,
        game: &dyn Game,
        is_seldom: bool,
        news: &mut Vec<What>,
    ) -> Result<()> {
        let mut named = Vec::new();
        for (npc, tries) in &mut self.nameless {
            *tries += u32::from(is_seldom);
            if let Some(name) = read(game.name(Named::Agent(*npc)))?.flatten() {
                named.push(*npc);
                news.push(What::Name { agent: npc.0, name });
            }
        }
        self.nameless
            .retain(|npc, tries| *tries < NAME_TRIES && !named.contains(npc));
        for (kind, (foe, tries)) in self.nameless_foes.iter_mut().take(FOES_AT_ONCE) {
            *tries += u32::from(is_seldom);
            if let Some(name) = read(game.name(Named::Agent(*foe)))?.flatten() {
                self.named_foes.insert(*kind);
                news.push(What::Name { agent: foe.0, name });
            }
        }
        let named = &self.named_foes;
        self.nameless_foes
            .retain(|kind, (_, tries)| *tries < NAME_TRIES && !named.contains(kind));
        Ok(())
    }

    fn look_at_page(&mut self, game: &dyn Game, now: Duration, news: &mut Vec<What>) -> Result<()> {
        // First, because the page can be the result of one
        if let Some(answers) = read(game.answers())?.flatten() {
            let is_new = self.clicks.is_some_and(|before| answers.count > before);
            if let Some(answer) = answers.last.last().filter(|_| is_new) {
                self.answered(now, *answer);
            }
            self.clicks = Some(answers.count);
        }
        let Some(window) = read(game.dialog())?.flatten() else {
            return Ok(());
        };
        let page = &mut self.page;
        if window.messages != page.messages {
            page.messages = window.messages;
            page.since = now;
            page.is_written = false;
        }
        let Some(npc) = window.npc else {
            return Ok(());
        };
        let wait = if window.complete { SETTLED } else { TEXTS };
        if page.is_written || now < page.since + wait {
            return Ok(());
        }
        page.is_written = true;
        let led_here = |(at, _): &mut (Duration, DialogId)| *at <= page.since;
        let answer = self.answer.take_if(led_here);
        let is_recent = |(at, _): &(Duration, DialogId)| page.since < *at + ANSWERED;
        let after = answer.filter(|answer| is_recent(answer) && page.npc == Some(npc));
        page.npc = Some(npc);
        let offers = window.offers.into_iter().map(|offer| Offer {
            id: offer.id.0,
            text: offer.text,
        });
        news.push(What::Talk {
            agent: npc.0,
            after: after.map(|(_, answer)| answer.0),
            text: window.text,
            offers: offers.collect(),
        });
        Ok(())
    }

    fn look_at_shop(&mut self, game: &dyn Game, now: Duration, news: &mut Vec<What>) -> Result<()> {
        let told = read(game.shop_news(self.news.unwrap_or_default()))?.flatten();
        let told = told.unwrap_or_default();
        // What was told before the recording began is over
        let is_first = self.news.replace(told.count).is_none();
        for event in told.all.into_iter().filter(|_| !is_first) {
            match event {
                ShopEvent::Opened { npc, kind } => {
                    // The window has a page for buying, and others for selling and for customising, told right behind it
                    let is_other_page = |shop: &Shop| now < shop.since + WARES;
                    if self.shops.last().is_some_and(is_other_page) {
                        continue;
                    }
                    if self.shops.len() >= OPEN_SHOPS {
                        news.push(self.shops.remove(0).close());
                    }
                    // Who is talked to is the target too
                    let npc = npc.or(read(game.target())?.flatten());
                    self.shops.push(Shop {
                        npc: npc.unwrap_or(AgentId(0)),
                        kind,
                        since: now,
                        counts: std::mem::take(&mut self.counts),
                        wares: Vec::new(),
                        names: BTreeMap::new(),
                    });
                }
                ShopEvent::Wares { count } => {
                    let last = self.shops.last_mut();
                    let open = last.filter(|shop| now < shop.since + WARES);
                    open.map_or(&mut self.counts, |shop| &mut shop.counts)
                        .push(count);
                }
                ShopEvent::Price { item, price } => news.push(What::Price {
                    item: item.0,
                    price,
                }),
            }
        }
        if let Some(shop) = self.shops.last_mut()
            && now >= shop.since + WARES
            && let Some(wares) = read(game.wares())?.filter(|wares| !wares.is_empty())
        {
            shop.wares = wares;
        }
        for shop in &mut self.shops {
            for ware in &shop.wares {
                if !shop.names.contains_key(&ware.id)
                    && let Some(name) = read(game.name(Named::Item(ware.id)))?.flatten()
                {
                    shop.names.insert(ware.id, name);
                }
            }
        }
        let done = self.shops.extract_if(.., |shop| {
            let is_known = |ware: &Item| shop.names.contains_key(&ware.id);
            let is_done = !shop.wares.is_empty() && shop.wares.iter().all(is_known);
            is_done || now >= shop.since + WARE_NAMES
        });
        news.extend(done.map(Shop::close));
        Ok(())
    }
}

impl Shop {
    /// Also without wares: then the recording shows that they could not be read.
    fn close(mut self) -> What {
        let ware = |ware: &Item| Ware {
            item: ware.id.0,
            model: ware.model.0,
            name: self.names.remove(&ware.id),
            kind: ware.kind,
            value: ware.value,
            pieces: batch(ware),
            mods: digits(&ware.mods),
        };
        let wares: Vec<_> = self.wares.iter().map(ware).collect();
        let kind = match self.kind {
            ShopKind::Merchant => "merchant".into(),
            ShopKind::Collector => "collector".into(),
            ShopKind::Crafter => "crafter".into(),
            ShopKind::Weaponsmith => "weaponsmith".into(),
            ShopKind::Trader => "trader".into(),
            ShopKind::Other(number) => format!("other {number}"),
        };
        What::Shop {
            agent: self.npc.0,
            kind,
            counts: self.counts,
            wares,
        }
    }
}
