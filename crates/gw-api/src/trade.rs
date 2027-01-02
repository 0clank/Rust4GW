//! Buying from and selling to merchants and material traders. The player has to stand in front of them, with their window open:
//! see [`go_to_npc`](crate::npc::go_to_npc).
//!
//! What is sold is gone. So each function takes a [`Place`], and reads the slot again right before each command.

use std::time::Duration;

use gw_core::{
    AgentId, Command, Deal, Error, Gold, Item, ItemId, ModelId, Quote, Result, Session, ShopEvent,
    ShopKind,
};

use crate::inventory::{carried_bags, count_carried, free_slots};
use crate::kits::BAGS;
use crate::place::{Outcome, Place};
use crate::wait::{read_patiently, try_send};

const TRIES: u32 = 3;
const EFFECT_LIMIT: Duration = Duration::from_secs(2);
const LOOK_AGAIN: Duration = Duration::from_millis(100);

/// Waits for something to change. False after the time limit.
pub(crate) fn comes_true(
    session: &Session,
    what: &str,
    mut is_done: impl FnMut() -> Result<bool>,
) -> Result<bool> {
    let limit = EFFECT_LIMIT + 2 * session.ping().unwrap_or_default();
    match session.wait_until(what, limit, LOOK_AGAIN, &mut is_done) {
        Ok(()) => Ok(true),
        Err(Error::Timeout { .. }) => Ok(false),
        Err(error) => Err(error),
    }
}

pub(crate) fn carried_gold(session: &Session) -> Result<u32> {
    Ok(read_patiently(session, || session.gold())?.carried)
}

fn purse_is_full() -> Error {
    Error::Failed("the character cannot carry the gold for it".to_owned())
}

/// Waits for the window of a merchant. False if there is none, as in front of anyone else.
pub fn is_merchant_open(session: &Session) -> Result<bool> {
    comes_true(session, "the window of the merchant", || {
        Ok(!session.wares()?.is_empty())
    })
}

/// Sells an item to a merchant, with all its pieces. The gold for it has to fit into the purse.
// GWA2.au3: SellItem, which does not check whether it worked
pub fn sell_to_merchant(session: &Session, place: &Place) -> Result<Outcome> {
    let item = &place.item;
    let price = item.value.saturating_mul(item.quantity);
    if price == 0 {
        return Err(Error::Failed("no merchant wants this item".to_owned()));
    }
    if carried_gold(session)?.saturating_add(price) > Gold::MOST_CARRIED {
        return Err(purse_is_full());
    }
    let command = Command::SellItem {
        item: item.id,
        count: item.quantity,
        price,
    };
    let what = "selling an item";
    for attempt in 0..TRIES {
        if !place.is_unchanged(session)? {
            // An answer that came late is no other item
            let is_late = attempt > 0 && place.now(session)?.is_none();
            return Ok(if is_late {
                Outcome::Done
            } else {
                Outcome::Changed
            });
        }
        try_send(session, command.clone())?;
        if comes_true(session, what, || place.has_shrunk(session))? {
            return Ok(Outcome::Done);
        }
    }
    Err(Error::CommandLost(what.to_owned()))
}

/// Asks the trader for a price. `None` if it names none: it does not trade that, or it is no trader.
// GWA2.au3: TraderRequest, SellItemToTrader
fn ask(session: &Session, item: ItemId, deal: Deal) -> Result<Option<Quote>> {
    // The number of an older answer, so that it is not taken for this one
    let before = read_patiently(session, || session.quote())?.map(|quote| quote.number);
    if !try_send(session, Command::AskPrice { item, deal })? {
        return Ok(None);
    }
    let mut answer = None;
    comes_true(session, "the price of the trader", || {
        let quote = session.quote()?;
        answer = quote.filter(|quote| Some(quote.number) != before && quote.item == item);
        Ok(answer.is_some())
    })?;
    Ok(answer.filter(|quote| quote.price > 0))
}

/// Asks the trader whose window is open for the price of each of its wares, and buys nothing. False if it is no trader. The
/// answers are in [`gw_core::Game::shop_news`] too. Needs [`Command::WatchDialogs`], or nobody knows whether it is a trader.
///
/// `before` is the count of these news before the player talked to the NPC: the game does not say whose shop it opens.
pub fn ask_for_prices(session: &Session, npc: AgentId, before: u32) -> Result<bool> {
    let news = read_patiently(session, || session.shop_news(before))?.unwrap_or_default();
    let mut shops = news.all.iter().rev().filter_map(|event| match event {
        ShopEvent::Opened { npc, kind } => Some((*npc, *kind)),
        ShopEvent::Price { .. } | ShopEvent::Wares { .. } => None,
    });
    // Others are never asked: nobody knows what the game does then
    let is_trader = shops.next().is_some_and(|(whose, kind)| {
        whose.is_none_or(|whose| whose == npc) && kind == ShopKind::Trader
    });
    if !is_trader {
        return Ok(false);
    }
    let wares = read_patiently(session, || session.wares())?;
    if wares.is_empty() {
        return Err(Error::Failed("the trader shows no wares".to_owned()));
    }
    let mut silent = 0;
    for ware in wares {
        // Each time limit takes seconds
        if silent >= TRIES {
            return Err(Error::Failed("the trader names no prices".to_owned()));
        }
        silent = match ask(session, ware.id, Deal::Buy)? {
            Some(_) => 0,
            None => silent + 1,
        };
    }
    Ok(true)
}

/// What the trader whose window is open wants for a model: gold for one piece, or for ten of a basic material. `None` if it does
/// not have any.
pub fn price_of(session: &Session, model: ModelId) -> Result<Option<u32>> {
    let Some(ware) = read_patiently(session, || session.trader_ware(model))? else {
        return Ok(None);
    };
    for _ in 0..TRIES {
        if let Some(quote) = ask(session, ware.id, Deal::Buy)? {
            return Ok(Some(quote.price));
        }
    }
    Ok(None)
}

/// What came of a deal with a trader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use = "only `Done` means that something was bought or sold"]
pub enum Traded {
    /// At this price.
    Done(u32),
    /// The trader named no price, also after asking again. Nothing was bought or sold.
    NoPrice,
    /// Something else is in the slot now, or too little for the trader. Nothing was sent.
    Changed,
    /// It would cost more than the character may spend.
    TooExpensive,
}

/// How many pieces a trader takes at once.
// GWA2.au3: SellItemToTrader
pub fn batch(item: &Item) -> u32 {
    if item.interaction & Item::BASIC_MATERIAL != 0 {
        10
    } else {
        1
    }
}

/// Sells one [`batch`] of a stack to a trader. Read the slot again before the next one.
// GWA2.au3: SellItemToTrader, which sells all and does not check whether it worked
pub fn sell_to_trader(session: &Session, place: &Place) -> Result<Traded> {
    let what = "selling to a trader";
    let mut had_price = false;
    if place.item.quantity < batch(&place.item) {
        return Ok(Traded::Changed);
    }
    for _ in 0..TRIES {
        if !place.is_unchanged(session)? {
            return Ok(Traded::Changed);
        }
        let Some(quote) = ask(session, place.item.id, Deal::Sell)? else {
            continue;
        };
        had_price = true;
        if carried_gold(session)?.saturating_add(quote.price) > Gold::MOST_CARRIED {
            return Err(purse_is_full());
        }
        // The answer took a while
        if !place.is_unchanged(session)? {
            return Ok(Traded::Changed);
        }
        try_send(session, Command::AcceptPrice(Deal::Sell))?;
        if comes_true(session, what, || place.has_shrunk(session))? {
            return Ok(Traded::Done(quote.price));
        }
    }
    if had_price {
        Err(Error::CommandLost(what.to_owned()))
    } else {
        Ok(Traded::NoPrice)
    }
}

/// Buys one piece from a trader, unless the character would have less than `keep` gold after it. Needs room in the bags.
// GWA2.au3: TraderRequest and TraderBuy, Utils-Storage.au3: BuyRareMaterialFromMerchantUntilPoor. The original reads the gold
// only once and takes any later price
pub fn buy_from_trader(session: &Session, model: ModelId, keep: u32) -> Result<Traded> {
    let what = "buying from a trader";
    let before = count_carried(session, model, BAGS)?;
    let mut had_price = false;
    for _ in 0..TRIES {
        // One that arrived late is not bought twice
        if count_carried(session, model, BAGS)? != before {
            return Ok(Traded::Changed);
        }
        let ware = read_patiently(session, || session.trader_ware(model))?;
        let Some(ware) = ware else {
            return Ok(Traded::NoPrice);
        };
        let Some(quote) = ask(session, ware.id, Deal::Buy)? else {
            continue;
        };
        had_price = true;
        let left = carried_gold(session)?.checked_sub(quote.price);
        if left.is_none_or(|left| left < keep) {
            return Ok(Traded::TooExpensive);
        }
        try_send(session, Command::AcceptPrice(Deal::Buy))?;
        if comes_true(session, what, || {
            Ok(count_carried(session, model, BAGS)? > before)
        })? {
            return Ok(Traded::Done(quote.price));
        }
    }
    if had_price {
        Err(Error::CommandLost(what.to_owned()))
    } else {
        Ok(Traded::NoPrice)
    }
}

/// Buys pieces of a model from a merchant at this price for each, all at once.
///
/// Gold, room and wares are checked first, and each lack is an [`Error::Failed`] that says what is missing. The character has
/// to carry the gold. If the game took the command, but not all pieces came, this is an error too.
// GWA2.au3: BuyItem, Utils-Storage.au3: BuyInTown. The original goes by the place in the window, not by the model
pub fn buy(session: &Session, model: ModelId, count: u32, price: u32) -> Result<()> {
    let failed = |why: &str| {
        Err(Error::Failed(format!(
            "item {} cannot be bought: {why}",
            model.0
        )))
    };
    if count == 0 {
        return Ok(());
    }
    let ware = read_patiently(session, || session.merchant_ware(model))?;
    let Some(ware) = ware else {
        return failed("the merchant does not have it");
    };
    let total = price.saturating_mul(count);
    let gold = carried_gold(session)?;
    if gold < total {
        return failed("there is not enough gold");
    }
    if !has_room(session, &ware, count)? {
        return failed("there is no room in the bags");
    }
    let command = Command::BuyItem {
        ware: ware.id,
        count,
        price: total,
    };
    let what = "buying from a merchant";
    let before = count_carried(session, model, BAGS)?;
    let has_come = || Ok(count_carried(session, model, BAGS)? >= before + count);
    for _ in 0..TRIES {
        try_send(session, command.clone())?;
        if comes_true(session, what, has_come)? {
            return Ok(());
        }
        // Never twice: a part of it came, or the gold is gone
        if count_carried(session, model, BAGS)? != before || carried_gold(session)? != gold {
            break;
        }
    }
    Err(Error::CommandLost(what.to_owned()))
}

fn has_room(session: &Session, ware: &Item, count: u32) -> Result<bool> {
    let free = free_slots(session, BAGS)?;
    if !ware.is_stackable() {
        return Ok(free >= count as usize);
    }
    let bags = carried_bags(session, BAGS)?;
    let mut items = bags.iter().flat_map(|bag| &bag.items);
    let fits = items.any(|(_, item)| {
        item.model == ware.model && item.quantity + count <= crate::storage::FULL_STACK
    });
    Ok(fits || free > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::{NpcFilter, find_npc, go_to_npc};
    use crate::place::places;
    use crate::wait::tests::{count, play};
    use gw_core::{BagIndex, Control, Game, MapId, Position};
    use gw_sim::{Map, Npc, Scenario, Sim, Stuff, ms};

    const SWORD: ModelId = ModelId(399);
    const KIT: ModelId = ModelId(2992);
    const IRON: ModelId = ModelId(948);
    const ECTO: ModelId = ModelId(930);

    /// In front of a merchant with kits for 100, or of a trader.
    fn town(npc: Npc, gold: u32, stuff: Vec<Stuff>) -> Sim {
        let mut town = Scenario::new(Map::outpost(MapId(1), Position::default()).npc(npc));
        for stuff in stuff {
            town = town.carries(stuff);
        }
        let gold = Gold {
            carried: gold,
            stored: 0,
        };
        let sim = town.gold(gold).start();
        let session = play(&sim);
        let npc = find_npc(&session, &NpcFilter::default()).unwrap().unwrap();
        go_to_npc(&session, npc.id).unwrap();
        drop(session);
        sim
    }

    fn merchant() -> Npc {
        Npc::at(50.0, 0.0).merchant([Stuff::kit(KIT, 25, 2), Stuff::lockpicks(1).value(750)])
    }

    fn trader(price: u32) -> Npc {
        Npc::at(50.0, 0.0).trader([(IRON, price), (ECTO, price)])
    }

    fn first(sim: &Sim) -> Place {
        let places = places(&play(sim), BagIndex::carried());
        places.unwrap().remove(0)
    }

    fn iron(count: u32) -> Stuff {
        let iron = Stuff::new(IRON).stack(count);
        iron.interaction(Item::BASIC_MATERIAL)
    }

    fn gold(sim: &Sim) -> u32 {
        sim.world(|world| world.gold().carried)
    }

    fn carried(sim: &Sim, model: ModelId) -> u32 {
        sim.world(|world| world.carried(model))
    }

    fn is_deal(command: &Command) -> bool {
        use Command::{AcceptPrice, BuyItem, SellItem};
        matches!(command, SellItem { .. } | BuyItem { .. } | AcceptPrice(_))
    }

    #[test]
    fn sells_a_whole_stack_once() {
        for lost in [0, 2] {
            let sim = town(merchant(), 5, vec![Stuff::new(SWORD).stack(3).value(40)]);
            sim.world(|world| world.lose_next(lost));
            let sold = sell_to_merchant(&play(&sim), &first(&sim));
            assert_eq!(sold, Ok(Outcome::Done));
            assert_eq!((gold(&sim), carried(&sim, SWORD)), (125, 0));
        }
    }

    #[test]
    fn a_sale_that_never_works_is_an_error() {
        let sim = town(merchant(), 0, vec![Stuff::new(SWORD).value(40)]);
        sim.world(|world| world.lose_next(99));
        let sold = sell_to_merchant(&play(&sim), &first(&sim));
        assert!(matches!(sold, Err(Error::CommandLost(_))), "{sold:?}");
        assert_eq!(carried(&sim, SWORD), 1);
    }

    #[test]
    fn only_the_item_that_was_seen_is_sold() {
        let sword = || Stuff::new(SWORD).value(40);
        type Change = fn(Stuff) -> Stuff;
        // Another one that looks the same, and the same with something more in it
        let changes: [Change; 2] = [|new| new, |new| new.mods(&[1, 2, 3, 4])];
        for change in changes {
            let sim = town(merchant(), 0, vec![sword()]);
            let old = first(&sim);
            sim.world(|world| world.replace_item(old.item.id, change(sword())));
            let sold = sell_to_merchant(&play(&sim), &old);
            assert_eq!(sold, Ok(Outcome::Changed));
            assert_eq!(count(&sim, is_deal), 0);
        }
    }

    #[test]
    fn gold_that_does_not_fit_and_items_without_value_are_not_sold() {
        for (carried, value) in [(99_961, 40), (0, 0)] {
            let sim = town(merchant(), carried, vec![Stuff::new(SWORD).value(value)]);
            let sold = sell_to_merchant(&play(&sim), &first(&sim));
            assert!(matches!(sold, Err(Error::Failed(_))), "{sold:?}");
            assert_eq!(count(&sim, is_deal), 0);
        }
    }

    #[test]
    fn a_trader_takes_ten_of_a_basic_material_and_one_of_a_rare_one() {
        for (stuff, model, left) in [(iron(25), IRON, 15), (Stuff::new(ECTO).stack(3), ECTO, 2)] {
            for lost in [0, 1] {
                let sim = town(trader(70), 0, vec![stuff.clone()]);
                // Either the question or the answer to the price
                sim.world(|world| world.lose_next(lost));
                sim.world(|world| world.lose_next_of(lost, is_deal));
                let sold = sell_to_trader(&play(&sim), &first(&sim));
                assert_eq!(sold, Ok(Traded::Done(70)));
                assert_eq!((gold(&sim), carried(&sim, model)), (70, left));
            }
        }
        let sim = town(trader(70), 0, vec![iron(9)]);
        let sold = sell_to_trader(&play(&sim), &first(&sim));
        assert_eq!(sold, Ok(Traded::Changed));
    }

    #[test]
    fn without_a_price_nothing_is_sold_or_bought() {
        for npc in [merchant(), Npc::at(50.0, 0.0).trader([(SWORD, 5)])] {
            let sim = town(npc, 50_000, vec![iron(25)]);
            let session = play(&sim);
            let sold = sell_to_trader(&session, &first(&sim));
            assert_eq!(sold, Ok(Traded::NoPrice));
            let bought = buy_from_trader(&session, ECTO, 0);
            assert_eq!(bought, Ok(Traded::NoPrice));
            assert_eq!(count(&sim, is_deal), 0);
        }
    }

    #[test]
    fn an_item_that_changes_while_the_trader_thinks_is_not_sold() {
        let sim = town(trader(70), 0, vec![iron(20)]);
        let old = first(&sim);
        let id = old.item.id;
        sim.world(|world| {
            world.after(ms(60), move |world| {
                world.replace_item(id, Stuff::new(SWORD));
            });
        });
        let sold = sell_to_trader(&play(&sim), &old);
        assert_eq!(sold, Ok(Traded::Changed));
        assert_eq!(count(&sim, is_deal), 0);
        assert_eq!(carried(&sim, SWORD), 1);
    }

    #[test]
    fn buys_from_a_trader_only_what_leaves_enough_gold() {
        let sim = town(trader(7_000), 24_000, vec![]);
        let session = play(&sim);
        let buy = || buy_from_trader(&session, ECTO, 10_000);
        assert_eq!(buy(), Ok(Traded::Done(7_000)));
        assert_eq!(buy(), Ok(Traded::Done(7_000)));
        assert_eq!(buy(), Ok(Traded::TooExpensive));
        assert_eq!((gold(&sim), carried(&sim, ECTO)), (10_000, 2));
    }

    #[test]
    fn buys_all_at_once_or_says_what_is_missing() {
        let sim = town(merchant(), 1_000, vec![]);
        sim.world(|world| world.lose_next(1));
        let session = play(&sim);
        buy(&session, KIT, 3, 100).unwrap();
        assert_eq!((gold(&sim), carried(&sim, KIT)), (700, 3));

        let why = |result: Result<()>| result.unwrap_err().to_string();
        assert!(why(buy(&session, KIT, 8, 100)).contains("gold"));
        assert!(why(buy(&session, ECTO, 1, 1)).contains("does not have it"));
        sim.world(|world| {
            world.set_gold(Gold {
                carried: 90_000,
                stored: 0,
            })
        });
        assert!(why(buy(&session, KIT, 18, 100)).contains("room"));
        // A stack needs one slot
        buy(&session, ModelId(22751), 30, 1_500).unwrap();
        assert_eq!(carried(&sim, ModelId(22751)), 30);
    }

    #[test]
    fn a_purchase_that_never_works_is_an_error_and_stop_ends_it() {
        let sim = town(merchant(), 1_000, vec![]);
        sim.world(|world| world.lose_next(99));
        let bought = buy(&play(&sim), KIT, 1, 100);
        assert!(matches!(bought, Err(Error::CommandLost(_))), "{bought:?}");

        let control = Control::new();
        let button = control.clone();
        sim.world(|world| world.after(ms(500), move |_| button.stop()));
        let session = Session::new(&sim, control, 1, |_| {});
        assert_eq!(buy(&session, KIT, 1, 100), Err(Error::Stopped));
    }

    #[test]
    fn a_trader_is_asked_for_all_its_prices_and_nothing_is_bought() {
        let ask = |npc: Npc, lost| {
            let town = Map::outpost(MapId(1), Position::default()).npc(npc);
            let sim = Scenario::new(town).start();
            let session = play(&sim);
            session.send(Command::WatchDialogs).unwrap();
            let npc = find_npc(&session, &NpcFilter::default()).unwrap().unwrap();
            go_to_npc(&session, npc.id).unwrap();
            sim.world(|world| world.lose_next(lost));
            let asked = ask_for_prices(&session, npc.id, 0);
            // Nothing was opened since
            let count_now = sim.shop_news(0).unwrap().unwrap().count;
            let later = ask_for_prices(&session, npc.id, count_now);
            assert_eq!(later, Ok(false));
            assert_eq!(count(&sim, is_deal), 0);
            let news = sim.shop_news(0).unwrap().unwrap();
            let prices = news.all.iter().filter_map(|event| match event {
                ShopEvent::Price { price, .. } => Some(*price),
                ShopEvent::Opened { .. } | ShopEvent::Wares { .. } => None,
            });
            (asked, prices.collect::<Vec<_>>())
        };
        let with_two = || Npc::at(50.0, 0.0).trader([(IRON, 90), (ECTO, 7_000)]);
        assert_eq!(ask(with_two(), 0), (Ok(true), vec![90, 7_000]));
        // Not the same as having asked for all
        let nothing = Error::Failed("the trader shows no wares".to_owned());
        let empty = Npc::at(50.0, 0.0).trader([]);
        assert_eq!(ask(empty, 0), (Err(nothing), vec![]));
        // One without an answer is left out
        assert_eq!(ask(with_two(), 1), (Ok(true), vec![7_000]));
        assert_eq!(ask(merchant(), 0), (Ok(false), vec![]));
        assert_eq!(ask(Npc::at(50.0, 0.0), 0), (Ok(false), vec![]));
    }
}
