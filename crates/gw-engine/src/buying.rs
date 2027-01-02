//! Buying basic materials with the gold in the storage chest.
//!
//! This spends the gold of the user. So each purchase is checked before the next one, and it never costs more than was allowed.

use std::time::Duration;

use gw_api::gold::{deposit_gold, withdraw_gold};
use gw_api::inventory::{ALL_BAGS, bags, carried_bags, count_carried};
use gw_api::storage::FULL_STACK;
use gw_api::trade::{Traded, buy_from_trader};
use gw_api::travel::Districts;
use gw_core::{BagIndex, Command, Error, Gold, ModelId, Result, Session};
use gw_data::item_kinds::BASIC_MATERIALS;

use crate::trade_town::{Shop, TradeTown};

/// What to buy. All of it is a limit: nothing goes beyond it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Purchase {
    pub material: ModelId,
    /// How many pieces the character has in the end, with those it had before.
    pub amount: u32,
    /// The most gold to spend.
    pub gold: u32,
}

/// So many pieces cost one price.
// GWA2.au3: SellItemToTrader, BoneBuyer.au3: $BONE_BUYER_BATCH_SIZE
pub(crate) const BATCH: u32 = 10;
/// More than ten pieces of any basic material cost.
const LITTLE: u32 = 10_000;

const READ_LIMIT: Duration = Duration::from_secs(10);
const PAY_LIMIT: Duration = Duration::from_secs(2);
const LOOK_AGAIN: Duration = Duration::from_millis(100);

/// Bags in which materials are put. The equipment pack takes none.
const MATERIAL_BAGS: u8 = ALL_BAGS - 1;

/// Buys a basic material from the trader of the town in which the player is, until the character has the amount. Gives how many
/// pieces were bought. The gold for it comes from the storage chest, and what is left of it goes back.
///
/// [`Error::Refused`] if only the user can help: another town, no room, too little gold, or a price that is too high.
/// [`Error::Failed`] if the trader names no price. What was bought until then stays in the bags.
// BoneBuyer.au3: BoneBuyerFarm, and the others with the same code, BuyAll.au3: BuyAllFarm. The original spends all gold of the
// character, does not notice when that is gone or the bags are full, and does not look whether anything was bought
pub fn buy_material(session: &Session, purchase: &Purchase) -> Result<u32> {
    let name = BASIC_MATERIALS
        .name(purchase.material)
        .ok_or_else(|| Error::Refused("this is not a basic material".into()))?;
    let before = count_carried(session, purchase.material, ALL_BAGS)?;
    let missing = purchase.amount.saturating_sub(before);
    // Whole batches, and never more than wanted
    let wanted = missing - missing % BATCH;
    if wanted == 0 {
        session.info(format!("There are {before} {name} in the bags already"));
        return Ok(0);
    }
    let room = room_for(session, purchase.material)?;
    if room < wanted {
        return Err(Error::Refused(format!(
            "there is only room for {room} of {wanted} {name} in the bags"
        )));
    }
    let town = TradeTown::with_traders_here(session)?
        .ok_or_else(|| Error::Refused("no trader is known in this town".into()))?;
    town.go_to(session, Shop::BasicMaterials, Districts::default())?;

    session.info(format!(
        "Buying {wanted} {name} for {} gold at most",
        purchase.gold
    ));
    let own = purse(session)?.carried;
    let result = buy_batches(session, purchase, own, name, wanted);
    if !matches!(result, Err(Error::Stopped | Error::GameClosed)) {
        // The gold is safe with the character too, so this is no reason to fail
        match put_back(session, own) {
            Err(error @ (Error::Stopped | Error::GameClosed)) => return Err(error),
            Err(error) => session.warn(format!("The gold that is left was not put back: {error}")),
            Ok(()) => {}
        }
    }
    let bought = count_carried(session, purchase.material, ALL_BAGS)?.saturating_sub(before);
    session.info(format!("Bought {bought} {name}"));
    result.map(|()| bought)
}

/// `own` is the gold that the character had before.
fn buy_batches(
    session: &Session,
    purchase: &Purchase,
    own: u32,
    name: &str,
    wanted: u32,
) -> Result<()> {
    let count = || count_carried(session, purchase.material, ALL_BAGS);
    let goal = count()? + wanted;
    let mut left_to_spend = purchase.gold;
    let mut told = goal - wanted;
    while count()? + BATCH <= goal {
        let carried = fill_purse(session, own, left_to_spend)?;
        // What has to stay with the character, so that the price is never above the limit
        let keep = carried.saturating_sub(left_to_spend);
        match buy_from_trader(session, purchase.material, keep)? {
            Traded::Done(price) => {
                left_to_spend = left_to_spend.saturating_sub(price);
                wait_until_paid(session, carried.saturating_sub(price))?;
            }
            // One came that seemed to be lost
            Traded::Changed => {
                let spent = carried.saturating_sub(purse(session)?.carried);
                left_to_spend = left_to_spend.saturating_sub(spent);
            }
            Traded::NoPrice => {
                return Err(Error::Failed(format!(
                    "the trader names no price for {name}"
                )));
            }
            Traded::TooExpensive if carried < left_to_spend => {
                return Err(Error::Refused(format!(
                    "there is not enough gold left for more {name}, with the character and in the storage chest"
                )));
            }
            Traded::TooExpensive => {
                return Err(Error::Refused(format!(
                    "10 {name} cost more than the {left_to_spend} gold that may still be spent"
                )));
            }
        }
        let now = count()?;
        if now >= told + 100 {
            told = now;
            session.info(format!(
                "{} {name} are still missing",
                goal.saturating_sub(now)
            ));
        }
    }
    Ok(())
}

pub(crate) fn purse(session: &Session) -> Result<Gold> {
    let mut gold = Gold::default();
    session.wait_until("reading the gold", READ_LIMIT, LOOK_AGAIN, || {
        gold = session.gold()?;
        Ok(true)
    })?;
    Ok(gold)
}

const MOVE_LIMIT: Duration = Duration::from_secs(2);
const MOVE_TRIES: u32 = 3;

/// Takes a material out of the storage chest until the character has this many pieces, with those it had before. Gives how many
/// came. They come in stacks, so there can be some more in the end. Ends early if the chest has no more, or the bags are full.
// ConsetBuyer.au3: WithdrawMaterialFromStorage, which does not check whether a stack came
pub fn take_from_storage(session: &Session, material: ModelId, amount: u32) -> Result<u32> {
    let count = || count_carried(session, material, ALL_BAGS);
    let before = count()?;
    let mut now = before;
    let mut lost = 0;
    while now < amount {
        // At most one stack comes out of the slot for a material, whatever it holds
        let panes = [BagIndex::MATERIALS].into_iter().chain(BagIndex::storage());
        let panes = bags(session, panes)?;
        let mut stored = panes.iter().flat_map(|pane| &pane.items);
        let Some((_, item)) = stored.find(|(_, item)| item.model == material) else {
            break;
        };
        let own = carried_bags(session, MATERIAL_BAGS)?;
        let mut free = own
            .iter()
            .filter_map(|bag| Some((bag.id, *bag.free.first()?)));
        let Some((bag, slot)) = free.next() else {
            session.warn("The bags have no room for more out of the storage chest");
            break;
        };
        let command = Command::MoveItem {
            item: item.id,
            bag,
            slot,
        };
        match session.send(command) {
            Err(error) if !error.is_passing() && !matches!(error, Error::CommandLost(_)) => {
                return Err(error);
            }
            _ => {}
        }
        let limit = MOVE_LIMIT + 2 * session.ping().unwrap_or_default();
        let has_come = || Ok(count()? > now);
        match session.wait_until("a stack", limit, LOOK_AGAIN, has_come) {
            Ok(()) => lost = 0,
            Err(Error::Timeout { .. }) => lost += 1,
            Err(error) => return Err(error),
        }
        if lost == MOVE_TRIES {
            let what = "taking materials out of the storage chest";
            return Err(Error::CommandLost(what.into()));
        }
        now = count()?;
    }
    Ok(now.saturating_sub(before))
}

/// The next price is compared with the gold that is left, so that has to be right.
pub(crate) fn wait_until_paid(session: &Session, left: u32) -> Result<()> {
    let is_paid = || Ok(session.gold()?.carried <= left);
    match session.wait_until("paying", PAY_LIMIT, LOOK_AGAIN, is_paid) {
        Err(Error::Timeout { .. }) => Ok(()),
        result => result,
    }
}

/// Takes gold for the next purchases out of the storage chest if the character has little left. It cannot hold as much as
/// some purchases cost. Gives how much it has then.
// BoneBuyer.au3: BoneBuyerFarm does it only once, at the beginning
pub(crate) fn fill_purse(session: &Session, own: u32, left_to_spend: u32) -> Result<u32> {
    let Gold { carried, stored } = purse(session)?;
    let full = own.saturating_add(left_to_spend).min(Gold::MOST_CARRIED);
    if stored == 0 || carried >= full.min(own.saturating_add(LITTLE)) {
        return Ok(carried);
    }
    withdraw_gold(session, Some((full - carried).min(stored)))?;
    Ok(purse(session)?.carried)
}

/// So that the character has as much as before, or less if it has paid with its own.
pub(crate) fn put_back(session: &Session, own: u32) -> Result<()> {
    let rest = purse(session)?.carried.saturating_sub(own);
    if rest > 0 {
        deposit_gold(session, Some(rest))?;
    }
    Ok(())
}

/// How many more pieces of a material fit into the bags.
fn room_for(session: &Session, material: ModelId) -> Result<u32> {
    let bags = carried_bags(session, MATERIAL_BAGS)?;
    let room = bags.iter().map(|bag| {
        let items = bag.items.iter();
        let same = items.filter(|(_, item)| item.model == material);
        let beside: u32 = same
            .map(|(_, item)| FULL_STACK.saturating_sub(item.quantity))
            .sum();
        beside + FULL_STACK * bag.free.len() as u32
    });
    Ok(room.sum())
}
