//! Room in the bags before a run, as far as the user permits it, and what would happen to each item.
//!
//! Selling and salvaging cannot be undone. So nothing is permitted at first, and what will be done stands in the log before it
//! begins, with time to press stop.

use std::time::Duration;

use gw_api::inventory::{ALL_BAGS, free_slots};
use gw_api::item_stats::{requirement, weapon_name};
use gw_core::{Error, Item, Result, Session};
use gw_data::{ITEM_TYPES, ITEMS, ItemType, RARITIES, Rarity};
use gw_engine::cinematics::wait_loaded;
use gw_engine::inventory_rules::{Action, Decision};
use gw_engine::inventory_run::{Planned, Report};
use gw_engine::{
    Clearing, InventoryOptions, InventoryRules, Permitted, manage_before_run, manage_mid_run,
    needs_kits, plan,
};
use serde::{Deserialize, Serialize};

use crate::setup::Choices;

/// What the user wants done with the items in the bags. The settings for each kind of item are in the file of the
/// [loot settings](crate::inventory).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ItemChoices {
    /// All is off at first.
    pub permitted: Permitted,
    /// Identify and salvage before every run, not only when the bags are full.
    // BotsHub.au3: run.farm_materials_mid_run
    pub every_run: bool,
    // BotsHub.au3: run.sort_items
    pub sort: bool,
    /// The first bags, 1 to 5. The others are not touched.
    // BotsHub.au3: run.bags_count
    pub bags: u8,
}

impl Default for ItemChoices {
    fn default() -> Self {
        Self {
            permitted: Permitted::default(),
            every_run: false,
            sort: false,
            bags: ALL_BAGS,
        }
    }
}

/// Time to press stop after the plan was shown.
const TIME_TO_READ: Duration = Duration::from_secs(10);
/// The equipment pack fills up first, although it does not take everything. So it does not count for the question whether
/// there is room.
// BotsHub.au3: RunFarmLoop
const BAGS_THAT_COUNT: u8 = 4;

/// Makes room in the bags.
#[derive(Clone, Debug)]
pub(crate) struct Cleaner {
    options: InventoryOptions,
    every_run: bool,
}

impl Cleaner {
    pub fn new(choices: &Choices) -> Self {
        let items = choices.items;
        Self {
            options: InventoryOptions {
                districts: choices.districts,
                bags: items.bags.clamp(1, ALL_BAGS),
                sort: items.sort,
                ..InventoryOptions::new(choices.item_rules.clone().permit(items.permitted))
            },
            every_run: items.every_run,
        }
    }

    pub fn may_do_anything(&self) -> bool {
        self.options.rules.permitted().is_anything()
    }

    /// Clears the bags if fewer slots are free than needed, and says how many are free then. The player may be somewhere else
    /// afterwards. What does not work is only a warning.
    // BotsHub.au3: RunFarmLoop
    pub fn clear(&self, session: &Session, needed: usize) -> Result<usize> {
        wait_loaded(session)?;
        // Bots that need no room are left alone, as in the original
        if needed > 0 && self.may_do_anything() {
            match self.try_to_clear(session, needed) {
                Err(error @ (Error::Stopped | Error::GameClosed | Error::Interrupted)) => {
                    return Err(error);
                }
                Err(error) => session.warn(format!("The bags could not be cleared: {error}")),
                Ok(()) => {}
            }
            wait_loaded(session)?;
        }
        self.free(session)
    }

    /// How many slots are free now.
    pub fn free(&self, session: &Session) -> Result<usize> {
        free_slots(session, self.options.bags)
    }

    fn try_to_clear(&self, session: &Session, needed: usize) -> Result<()> {
        let permitted = self.options.rules.permitted();
        if self.every_run && (permitted.identify || permitted.salvage) {
            let planned = if needs_kits(session, &self.options)? {
                plan(session, &self.options, Clearing::Full)?
            } else {
                let mut options = self.options.clone();
                options.rules = options.rules.permit(Permitted {
                    sell: false,
                    store: false,
                    ..permitted
                });
                plan(session, &options, Clearing::Usual)?
            };
            announce(session, &planned)?;
            tell(session, &manage_mid_run(session, &self.options)?);
        }
        let bags = self.options.bags.min(BAGS_THAT_COUNT);
        if free_slots(session, bags)? < needed {
            session.info("The bags are too full for the next run");
            announce(session, &plan(session, &self.options, Clearing::Full)?)?;
            let report = manage_before_run(session, &self.options, Clearing::Full)?;
            tell(session, &report);
        }
        Ok(())
    }
}

/// Says what will be done, and leaves time to stop it if something would be gone for good.
fn announce(session: &Session, planned: &[Planned]) -> Result<()> {
    let mut is_final = false;
    for Planned { place, decision } in planned {
        if let Decision::Do(action) = decision {
            session.info(format!(
                "{ITEM_PLANNED}{}, slot {}: {} will be {}",
                place.bag.number(),
                place.slot,
                describe(&place.item),
                done(*action)
            ));
            // What is identified is decided anew, and can be sold then
            is_final |= *action != Action::Store;
        }
    }
    if is_final {
        session.info(format!(
            "This begins in {} s. Press stop if something is not right",
            TIME_TO_READ.as_secs()
        ));
        session.sleep(TIME_TO_READ)?;
    }
    Ok(())
}

/// How each message begins that says what will be done with an item. When the first one comes, nothing is done yet.
pub const ITEM_PLANNED: &str = "Bag ";

/// How the message begins that says what was done with the items. By then all of it is done, so whoever counts items can count
/// from there.
pub const ITEMS_DONE: &str = "Items: ";

/// What did not work was said at once.
fn tell(session: &Session, report: &Report) {
    let counts = [
        ("identified", report.identified),
        ("salvaged", report.salvaged),
        ("sold", report.sold),
        ("portions of materials traded", report.traded),
        ("stored", report.stored),
    ];
    let counts = counts.into_iter().filter(|(_, count)| *count > 0);
    let mut parts: Vec<_> = counts
        .map(|(what, count)| format!("{count} {what}"))
        .collect();
    let bought = report.bought.iter();
    parts.extend(bought.map(|(model, count)| {
        let name = ITEMS.names(*model).next();
        format!("{count} {} bought", name.map_or("items".into(), readable))
    }));
    if !parts.is_empty() {
        session.info(format!("{ITEMS_DONE}{}", parts.join(", ")));
    }
    match report.problems.len() {
        0 => {}
        count => session.warn(format!(
            "Not everything worked with the items: {count} warnings above. They are still there"
        )),
    }
}

fn done(action: Action) -> &'static str {
    match action {
        Action::Identify => "identified, and then decided anew",
        Action::Salvage => "salvaged",
        Action::SellToTrader => "sold to a trader",
        Action::SellToMerchant => "sold to a merchant",
        Action::Store => "stored",
    }
}

/// What would happen to each item if the bags were too full now, one line each. Sends nothing to the game.
///
/// For what the settings want, but is not permitted, it says so.
pub fn dry_run(session: &Session, choices: &Choices) -> Result<Vec<String>> {
    wait_loaded(session)?;
    let options = Cleaner::new(choices).options;
    let mut free = options.clone();
    free.rules = choices.item_rules.clone();
    let planned = plan(session, &options, Clearing::Full)?;
    let wanted = plan(session, &free, Clearing::Full)?;
    let mut lines = Vec::new();
    for Planned { place, decision } in planned {
        let same = |other: &&Planned| other.place == place;
        let wanted = wanted
            .iter()
            .find(same)
            .map_or(&decision, |one| &one.decision);
        let what = match (&decision, wanted) {
            (Decision::Do(action), _) => format!("would be {}", done(*action)),
            (_, Decision::Do(action)) => {
                format!("stays. It would be {}, but that is off", done(*action))
            }
            (Decision::Keep(why), _) | (_, Decision::Keep(why)) => format!("stays: {why}"),
            (Decision::Leave, Decision::Leave) => "stays: no setting is about it".to_owned(),
        };
        lines.push(format!(
            "Bag {}, slot {}: {} {what}",
            place.bag.number(),
            place.slot,
            describe(&place.item)
        ));
    }
    if lines.is_empty() {
        lines.push("There are no items in these bags".to_owned());
    }
    lines.extend(about_gold(&options.rules));
    Ok(lines)
}

// Utils-Storage.au3: InventoryManagementBeforeRun
fn about_gold(rules: &InventoryRules) -> Vec<String> {
    let mut lines = Vec::new();
    if rules.has("Store items.Gold") {
        lines.push("Gold above 10000 would be stored, and what is missing taken out".to_owned());
    } else if rules.has_any("Buy items") {
        lines.push("Gold above 10000 would be spent on what the settings want to buy".to_owned());
    }
    let permitted = rules.permitted();
    if permitted.identify || permitted.salvage {
        lines.push("Kits would be bought if there are none".to_owned());
    }
    lines
}

/// Its name as far as it is known, and its number: names of weapons are not in the tables, and some items share a number.
fn describe(item: &Item) -> String {
    let rarity = item.rarity.and_then(|id| RARITIES.names(Rarity(id)).next());
    let rarity = rarity.map(|name| readable(name.trim_start_matches("RARITY_")));
    let kind = || ITEM_TYPES.names(ItemType(item.kind)).next();
    let name = if let Some(weapon) = weapon_name(item) {
        format!("{weapon} (requires {})", requirement(item))
    } else if let Some(name) = ITEMS.names(item.model).next() {
        readable(name)
    } else if let Some(kind) = kind() {
        readable(kind.trim_start_matches("TYPE_"))
    } else {
        "Item".to_owned()
    };
    let count = (item.quantity > 1).then(|| format!("{} x", item.quantity));
    // Most things are white
    let rarity = rarity.filter(|name| name != "White");
    let parts = [count, rarity, Some(name)].into_iter().flatten();
    let parts: Vec<_> = parts.collect();
    format!("{}, number {},", parts.join(" "), item.model.0)
}

/// `BOLT_OF_CLOTH` as `Bolt of cloth`.
fn readable(name: &str) -> String {
    let name = name.replace('_', " ").to_lowercase();
    let mut letters = name.chars();
    let first = letters.next().map(|first| first.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}
