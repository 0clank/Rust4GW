//! Having armor and weapons made in a town, with gold out of the storage chest.
//!
//! There can be several crafters who make armor that is equally good out of other materials. What is cheapest changes with the
//! prices of the traders, so they are asked first.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::time::Duration;

use gw_api::crafting::{craft, wear};
use gw_api::inventory::{ALL_BAGS, carried_bags, count_carried, equip, is_armour};
use gw_api::item_stats::{armor, attribute, highest_damage, weapon_name};
use gw_api::trade::{Traded, buy_from_trader, price_of};
use gw_core::{AttributeId, Error, Gold, Item, ModelId, Position, Result, Session, WeaponSet};
use gw_data::item_kinds::{BASIC_MATERIALS, RARE_MATERIALS};

use crate::buying::{BATCH, fill_purse, purse, put_back, wait_until_paid};

/// One piece that a crafter makes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recipe {
    /// What sort of item it is, as in [`Item::kind`].
    pub kind: u32,
    /// The attribute that a weapon needs or a headpiece raises.
    pub attribute: Option<AttributeId>,
    /// Its armor or highest damage. Nothing is made that is not better than what the character has.
    pub worth: u32,
    pub gold: u32,
    pub materials: Vec<(ModelId, u32)>,
}

/// What one crafter makes.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub crafter: Position,
    /// The most important first. If the gold does not last, the last ones are left out.
    pub recipes: Vec<Recipe>,
}

/// What to get in the town in which the player is.
#[derive(Clone, Copy, Debug)]
pub struct Order<'a> {
    /// The character needs only one of them.
    pub offers: &'a [Offer],
    /// The trader for basic materials.
    pub basic: Position,
    /// The trader for rare materials.
    pub rare: Position,
    /// The most gold for everything.
    pub gold: u32,
}

/// What came of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Crafted {
    pub pieces: u32,
    /// For materials and crafters.
    pub gold: u32,
}

/// Until the window of a crafter has its wares. Before, they are those of the trader.
const WARES_LIMIT: Duration = Duration::from_secs(5);
const LOOK_AGAIN: Duration = Duration::from_millis(250);

/// Gold for one piece of a material, or for ten of a basic one. `None` if the trader has none.
type Prices = BTreeMap<ModelId, Option<u32>>;

/// Finds out which offer is the cheapest, buys the materials that the character does not carry, and has made and puts on all that
/// is better than what it has. The gold comes from the storage chest as long as there is some, and what is left goes back.
///
/// What is too expensive or cannot be had is left out with a message: the bot can go on without.
///
/// `visit` walks to somebody at a place and opens the window.
pub fn craft_cheapest(
    session: &Session,
    order: &Order,
    visit: &mut dyn FnMut(Position, &str) -> Result<()>,
) -> Result<Crafted> {
    put_on_what_is_there(session, order.offers)?;
    let missing = order
        .offers
        .iter()
        .map(|offer| missing(session, offer))
        .collect::<Result<Vec<_>>>()?;
    // All offers are equally good
    if missing.iter().any(|offer| offer.recipes.is_empty()) {
        session.info("The character has nothing worse than what is crafted here");
        return Ok(Crafted::default());
    }
    let before = purse(session)?;
    let result = craft_missing(session, order, &missing, before, visit);
    if !matches!(result, Err(Error::Stopped | Error::GameClosed)) {
        match put_back(session, before.carried) {
            Err(error @ (Error::Stopped | Error::GameClosed)) => return Err(error),
            Err(error) => session.warn(format!("The gold that is left was not put back: {error}")),
            Ok(()) => {}
        }
    }
    let pieces = result?;
    let gold = all(before).saturating_sub(all(purse(session)?));
    let all_pieces = match pieces {
        1 => "1 piece".to_owned(),
        _ => format!("{pieces} pieces"),
    };
    session.info(format!("Crafted {all_pieces} for {gold} gold in all"));
    Ok(Crafted { pieces, gold })
}

fn all(gold: Gold) -> u32 {
    gold.carried.saturating_add(gold.stored)
}

fn worth(item: &Item) -> u32 {
    if is_armour(item) {
        armor(item)
    } else {
        highest_damage(item)
    }
}

/// Whether an item does for a recipe.
fn does(item: &Item, recipe: &Recipe) -> bool {
    // A headpiece for another attribute is as good: it would cost as much again
    let is_right =
        is_armour(item) || recipe.attribute.is_none() || attribute(item) == recipe.attribute;
    item.kind == recipe.kind && is_right && worth(item) >= recipe.worth
}

/// What the character does not have on.
fn missing(session: &Session, offer: &Offer) -> Result<Offer> {
    let worn = session.worn_items()?;
    let needs = |recipe: &&Recipe| {
        let mut same = worn.iter().filter(|item| item.kind == recipe.kind);
        // Armor that cannot be read may be the best there is
        !same.any(|item| does(item, recipe) || is_armour(item) && armor(item) == 0)
    };
    Ok(Offer {
        crafter: offer.crafter,
        recipes: offer.recipes.iter().filter(needs).cloned().collect(),
    })
}

/// Pieces from an earlier visit that were never put on.
fn put_on_what_is_there(session: &Session, offers: &[Offer]) -> Result<()> {
    for offer in offers {
        for recipe in missing(session, offer)?.recipes {
            let bags = carried_bags(session, ALL_BAGS)?;
            let mut items = bags.iter().flat_map(|bag| &bag.items);
            if let Some((_, item)) = items.find(|(_, item)| does(item, &recipe)) {
                put_on(session, item)?;
            }
        }
    }
    Ok(())
}

fn put_on(session: &Session, item: &Item) -> Result<()> {
    let result = if is_armour(item) {
        wear(session, item.id)
    } else {
        equip(session, item.model, WeaponSet::FIRST).map(drop)
    };
    match result {
        Err(Error::CommandLost(_)) => {
            session.warn(format!("The {} cannot be put on", name(item.kind)));
            Ok(())
        }
        result => result,
    }
}

/// How to call a sort of item in a message.
fn name(kind: u32) -> &'static str {
    // GWA2_ID_Items.au3: region Item Type IDs
    match kind {
        4 => "boots",
        7 => "chest piece",
        13 => "gloves",
        16 => "headpiece",
        19 => "leggings",
        24 => "shield",
        _ => "weapon",
    }
}

fn is_rare(material: ModelId) -> bool {
    BASIC_MATERIALS.name(material).is_none()
}

fn material_name(material: ModelId) -> &'static str {
    let name = BASIC_MATERIALS.name(material);
    name.or_else(|| RARE_MATERIALS.name(material))
        .unwrap_or("of a material")
}

/// How many pieces of each material these take.
fn sum(recipes: &[Recipe]) -> BTreeMap<ModelId, u32> {
    let mut all = BTreeMap::new();
    for (material, pieces) in recipes.iter().flat_map(|recipe| &recipe.materials) {
        *all.entry(*material).or_default() += pieces;
    }
    all
}

/// The materials that are missing for these, with how many the character has to carry in the end.
fn to_buy(session: &Session, recipes: &[Recipe]) -> Result<Vec<(ModelId, u32)>> {
    let mut missing = Vec::new();
    for (material, pieces) in sum(recipes) {
        if count_carried(session, material, ALL_BAGS)? < pieces {
            missing.push((material, pieces));
        }
    }
    Ok(missing)
}

/// Gives how many pieces were made.
fn craft_missing(
    session: &Session,
    order: &Order,
    offers: &[Offer],
    before: Gold,
    visit: &mut dyn FnMut(Position, &str) -> Result<()>,
) -> Result<u32> {
    let mut prices = Prices::new();
    for (trader, rare) in [(order.basic, false), (order.rare, true)] {
        let mut asked = Vec::new();
        for offer in offers {
            asked.extend(to_buy(session, &offer.recipes)?);
        }
        asked.retain(|(material, _)| is_rare(*material) == rare);
        if asked.is_empty() {
            continue;
        }
        visit(trader, trader_name(rare))?;
        for (material, _) in asked {
            if let Entry::Vacant(new) = prices.entry(material) {
                new.insert(price_of(session, material)?);
            }
        }
    }
    let limit = order.gold.min(all(before));
    let mut best: Option<(Offer, u32)> = None;
    for offer in offers {
        let (recipes, cost) = affordable(session, &offer.recipes, &prices, limit)?;
        let is_better = best.as_ref().is_none_or(|(best, best_cost)| {
            (recipes.len(), best_cost) > (best.recipes.len(), &cost)
        });
        if is_better {
            let crafter = offer.crafter;
            best = Some((Offer { crafter, recipes }, cost));
        }
    }
    let Some((chosen, cost)) = best.filter(|(chosen, _)| !chosen.recipes.is_empty()) else {
        session.info(format!(
            "Nothing is crafted here: it costs more than {limit} gold, or the traders do not have the materials"
        ));
        return Ok(0);
    };
    session.info(format!(
        "Crafting {} pieces for about {cost} gold",
        chosen.recipes.len()
    ));
    let spending = Spending { before, limit };
    let materials = to_buy(session, &chosen.recipes)?;
    // The player stands in front of the trader for rare ones
    for (trader, rare) in [(order.rare, true), (order.basic, false)] {
        let mut wanted = materials.clone();
        wanted.retain(|(material, _)| is_rare(*material) == rare);
        if wanted.is_empty() {
            continue;
        }
        visit(trader, trader_name(rare))?;
        for (material, pieces) in wanted {
            spending.buy(session, material, pieces)?;
        }
    }
    visit(chosen.crafter, "the crafter")?;
    let mut made = 0;
    for recipe in &chosen.recipes {
        made += u32::from(spending.craft(session, recipe)?);
    }
    Ok(made)
}

fn trader_name(rare: bool) -> &'static str {
    if rare {
        "the trader for rare materials"
    } else {
        "the trader for materials"
    }
}

/// The recipes for which the gold lasts and whose materials can be had, and what they cost.
fn affordable(
    session: &Session,
    recipes: &[Recipe],
    prices: &Prices,
    limit: u32,
) -> Result<(Vec<Recipe>, u32)> {
    let mut chosen = Vec::new();
    let mut total = 0;
    for recipe in recipes {
        chosen.push(recipe.clone());
        match cost(session, &chosen, prices)? {
            Some(cost) if cost <= limit => total = cost,
            _ => {
                chosen.pop();
            }
        }
    }
    Ok((chosen, total))
}

/// `None` if a trader does not have a material for it.
fn cost(session: &Session, recipes: &[Recipe], prices: &Prices) -> Result<Option<u32>> {
    let mut total: u32 = recipes.iter().map(|recipe| recipe.gold).sum();
    for (material, pieces) in to_buy(session, recipes)? {
        let Some(price) = prices.get(&material).copied().flatten() else {
            return Ok(None);
        };
        let missing = pieces.saturating_sub(count_carried(session, material, ALL_BAGS)?);
        let times = if is_rare(material) {
            missing
        } else {
            missing.div_ceil(BATCH)
        };
        total = total.saturating_add(price.saturating_mul(times));
    }
    Ok(Some(total))
}

/// Keeps the gold below the limit.
struct Spending {
    /// What there was at the beginning, with that in the storage chest.
    before: Gold,
    limit: u32,
}

impl Spending {
    /// What may still be spent.
    fn left(&self, session: &Session) -> Result<u32> {
        let spent = all(self.before).saturating_sub(all(purse(session)?));
        Ok(self.limit.saturating_sub(spent))
    }

    /// Buys until the character carries so many pieces, as long as the gold lasts.
    fn buy(&self, session: &Session, material: ModelId, pieces: u32) -> Result<()> {
        let name = material_name(material);
        while count_carried(session, material, ALL_BAGS)? < pieces {
            let left = self.left(session)?;
            let carried = fill_purse(session, self.before.carried, left)?;
            match buy_from_trader(session, material, carried.saturating_sub(left))? {
                Traded::Done(price) => wait_until_paid(session, carried.saturating_sub(price))?,
                Traded::Changed => {}
                Traded::NoPrice => {
                    session.warn(format!("The trader has no more {name}"));
                    break;
                }
                Traded::TooExpensive => {
                    session.warn(format!("The gold does not last for all {name}"));
                    break;
                }
            }
        }
        Ok(())
    }

    /// Has a piece made and puts it on. False if that did not work.
    fn craft(&self, session: &Session, recipe: &Recipe) -> Result<bool> {
        let what = name(recipe.kind);
        let Some(ware) = find_ware(session, recipe)? else {
            session.warn(format!("The crafter makes no {what} for this character"));
            return Ok(false);
        };
        let left = self.left(session)?;
        if left < recipe.gold {
            session.warn(format!("The gold does not last for the {what}"));
            return Ok(false);
        }
        fill_purse(session, self.before.carried, left)?;
        match craft(session, &ware, recipe.gold, &recipe.materials) {
            Ok(made) => {
                let what = weapon_name(&made).unwrap_or(what);
                session.info(format!("Crafted: {what}"));
                put_on(session, &made)?;
                Ok(true)
            }
            // The story can go on without it
            Err(error @ (Error::Failed(_) | Error::CommandLost(_))) => {
                session.warn(format!("The {what} was not crafted: {error}"));
                Ok(false)
            }
            Err(error) => Err(error),
        }
    }
}

/// The best ware of the crafter for a recipe, and the first of several that are equally good.
fn find_ware(session: &Session, recipe: &Recipe) -> Result<Option<Item>> {
    let is_right = |ware: &Item| recipe.attribute.is_none() || attribute(ware) == recipe.attribute;
    // Of headpieces any is better than none
    let fits = |ware: &Item| ware.kind == recipe.kind && (is_armour(ware) || is_right(ware));
    let rank = |ware: &Item| (is_right(ware), worth(ware));
    let mut found: Option<Item> = None;
    let result = session.wait_until("the wares of the crafter", WARES_LIMIT, LOOK_AGAIN, || {
        let wares = session.wares()?.into_iter().filter(fits);
        found = wares.reduce(|best, ware| {
            if rank(&ware) > rank(&best) {
                ware
            } else {
                best
            }
        });
        Ok(found.is_some())
    });
    match result {
        Err(Error::Timeout { .. }) => Ok(None),
        result => result.map(|()| found),
    }
}
