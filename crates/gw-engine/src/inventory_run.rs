//! What happens with the items between runs, and in the middle of one: identify, salvage, sell, buy and store.
//!
//! [`plan`] tells what would happen and does nothing. Every step reads the bags anew for each item, asks the rules again, and
//! leaves what does not work: then the item stays, and the [`Report`] says so.

use std::collections::HashSet;
use std::time::Duration;

use gw_api::gold::{Balance, carry_gold};
use gw_api::inventory::{ALL_BAGS, count_carried, free_slots};
use gw_api::kits::{BAGS, KitUse, find_kits, identify, salvage_piece};
use gw_api::place::{Outcome, Place, places};
use gw_api::storage::{Stored, move_to_free, store};
use gw_api::trade::{Traded, batch, buy, buy_from_trader, sell_to_merchant, sell_to_trader};
use gw_api::travel::Districts;
use gw_core::{
    BagIndex, Command, Error, Gold, Instance, Item, ItemId, MapState, ModelId, Result, Session,
};
use gw_data::{ITEM_TYPES, ITEMS};

use crate::inventory_rules::{
    Action, Answer, Decision, Identified, InventoryRules, is_trophy_or_material,
};
use crate::sorting::sort_bags;
use crate::trade_town::{Shop, TradeTown};

/// What to do with the items, where, and in which bags.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InventoryOptions {
    pub rules: InventoryRules,
    pub town: TradeTown,
    pub districts: Districts,
    /// The first bags of the character, up to 5. Others are not touched.
    pub bags: u8,
    /// Whether to put the bags in order first.
    pub sort: bool,
}

impl InventoryOptions {
    // BotsHub.au3: the defaults of run.bags_count, run.sort_items and the trade town
    pub fn new(rules: InventoryRules) -> Self {
        Self {
            rules,
            town: TradeTown::default(),
            districts: Districts::default(),
            bags: ALL_BAGS,
            sort: false,
        }
    }
}

/// When the bags are cleared before a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clearing {
    /// As the settings say. The player only travels if there is something to do.
    Usual,
    /// The bags are too full for the next run: all unidentified items are identified, instead of stored or left alone.
    // Utils-Storage.au3: InventoryManagementBeforeRun, $forceFullClear
    Full,
}

impl Clearing {
    fn identified(self) -> Identified {
        match self {
            Self::Usual => Identified::Ticked,
            Self::Full => Identified::All,
        }
    }
}

/// What was done.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub identified: u32,
    /// Pieces.
    pub salvaged: u32,
    /// Items or whole stacks, to a merchant.
    pub sold: u32,
    /// Portions of ten or one, to a trader.
    pub traded: u32,
    pub stored: u32,
    pub bought: Vec<(ModelId, u32)>,
    /// The player is on another map than before. Then the team may have to be set up again.
    pub has_travelled: bool,
    /// What did not work. The items are still there.
    pub problems: Vec<String>,
}

/// An item and what would happen to it first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Planned {
    pub place: Place,
    pub decision: Decision,
}

/// A dry run: what [`manage_before_run`] would do with each item in the bags. Sends nothing to the game.
///
/// What comes after identifying, and what materials a salvage gives, shows only then.
pub fn plan(
    session: &Session,
    options: &InventoryOptions,
    clearing: Clearing,
) -> Result<Vec<Planned>> {
    let places = places(session, BagIndex::carried().take(options.bags.into()))?;
    let decide = |place: Place| Planned {
        decision: options.rules.decide(&place.item, clearing.identified()),
        place,
    };
    Ok(places.into_iter().map(decide).collect())
}

/// Clears the bags before a run: put away unidentified golds, identify, salvage, sell materials and items, share out the gold,
/// buy, and store. Travels to the town of the options if needed, and stays there.
// Utils-Storage.au3: InventoryManagementBeforeRun. Without the database, and without the waiting of ResetGWA2State
pub fn manage_before_run(
    session: &Session,
    options: &InventoryOptions,
    clearing: Clearing,
) -> Result<Report> {
    let mut run = Run::new(session, options, clearing.identified(), true)?;
    run.clear_bags(clearing)?;
    run.finish()
}

/// Whether [`manage_mid_run`] would travel for new kits. Only what is permitted needs one.
// Utils-Storage.au3: InventoryManagementMidRun
pub fn needs_kits(session: &Session, options: &InventoryOptions) -> Result<bool> {
    // The original only counts these kits
    let has = |name: &str| -> Result<bool> {
        let model = ITEMS.id(name);
        Ok(match model {
            Some(model) => count_carried(session, model, BAGS)? > 0,
            None => false,
        })
    };
    let permitted = options.rules.permitted();
    Ok(permitted.identify && !has("SUPERIOR_IDENTIFICATION_KIT")?
        || permitted.salvage && !(has("SALVAGE_KIT")? || has("SALVAGE_KIT_2")?))
}

/// Makes room in the middle of a run: identifies and salvages where the player is.
///
/// Without a kit for either, it travels to town, clears the bags as with [`Clearing::Full`] and buys kits for the next runs.
/// [`Report::has_travelled`] tells.
// Utils-Storage.au3: InventoryManagementMidRun
pub fn manage_mid_run(session: &Session, options: &InventoryOptions) -> Result<Report> {
    if needs_kits(session, options)? {
        session.info("Going to town for new kits");
        let mut run = Run::new(session, options, Identified::All, true)?;
        run.clear_bags(Clearing::Full)?;
        run.buy_kits()?;
        return run.finish();
    }
    let mut run = Run::new(session, options, Identified::Ticked, false)?;
    run.sort()?;
    run.identify()?;
    run.salvage()?;
    run.finish()
}

/// Longest time for one step, such as selling everything.
const STEP_LIMIT: Duration = Duration::from_secs(10 * 60);
/// So many items in a row that did not work end a step.
const FAILURES: u32 = 3;
// Utils-Storage.au3: InventoryManagementBeforeRun
const MOST_GOLD: u32 = 60_000;
const USUAL_GOLD: u32 = 10_000;
/// Uses of the kits that are bought for the middle of a run.
// Utils-Storage.au3: BuyKitsForMidRun
const SALVAGE_USES: u32 = 300;
const IDENTIFY_USES: u32 = 400;
/// The most of one item that is bought at once: a full stack.
// Utils-Storage.au3: BuyInTown, which says that more does not work
const MOST_AT_ONCE: u32 = 250;

/// Something a merchant sells.
struct Ware {
    name: &'static str,
    price: u32,
    is_stackable: bool,
}

// Utils-Storage.au3: BuySuperiorIdentificationKitInTown, BuySalvageKitInTown, BuyLockpicksInTown
const IDENTIFICATION_KIT: Ware = Ware {
    name: "SUPERIOR_IDENTIFICATION_KIT",
    price: 500,
    is_stackable: false,
};
const SALVAGE_KIT: Ware = Ware {
    name: "SALVAGE_KIT",
    price: 100,
    is_stackable: false,
};
const LOCKPICK: Ware = Ware {
    name: "LOCKPICK",
    price: 1_500,
    is_stackable: true,
};

/// How a step goes on after an item.
enum Next {
    /// With another item: this one is done, or has changed.
    Other,
    /// This one may be looked at once more.
    Again,
    /// There is nothing more to be done in this step.
    End,
}

/// Reads something, for up to 10 s if it cannot be read for a moment.
fn patiently<T>(session: &Session, read: impl Fn() -> Result<T>) -> Result<T> {
    let mut value = read();
    let (limit, pause) = (Duration::from_secs(10), Duration::from_millis(100));
    let waited = session.wait_until("reading the game", limit, pause, || {
        if value.as_ref().is_err_and(Error::is_passing) {
            value = read();
        }
        Ok(!value.as_ref().is_err_and(Error::is_passing))
    });
    match waited {
        // Rather say what could not be read
        Ok(()) | Err(Error::Timeout { .. }) => value,
        Err(error) => Err(error),
    }
}

struct Run<'a, 'g> {
    session: &'a Session<'g>,
    options: &'a InventoryOptions,
    identified: Identified,
    /// Whether it may travel, buy, and use the storage chest.
    is_in_town: bool,
    start: MapState,
    /// Items that were put into the storage chest only to make room.
    parked: Vec<Place>,
    report: Report,
}

impl<'a, 'g> Run<'a, 'g> {
    fn new(
        session: &'a Session<'g>,
        options: &'a InventoryOptions,
        identified: Identified,
        is_in_town: bool,
    ) -> Result<Self> {
        Ok(Self {
            session,
            options,
            identified,
            is_in_town,
            start: patiently(session, || session.map())?,
            parked: Vec::new(),
            report: Report::default(),
        })
    }

    fn map(&self) -> Result<MapState> {
        patiently(self.session, || self.session.map())
    }

    fn gold(&self) -> Result<Gold> {
        patiently(self.session, || self.session.gold())
    }

    fn rules(&self) -> &'a InventoryRules {
        &self.options.rules
    }

    fn bags(&self) -> u8 {
        self.options.bags.min(ALL_BAGS)
    }

    fn problem(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.session.warn(text.clone());
        self.report.problems.push(text);
    }

    /// Goes on after what is a problem of this step alone. `None` then.
    fn unless_failed<T>(&mut self, what: &str, result: Result<T>) -> Result<Option<T>> {
        match result {
            Ok(value) => Ok(Some(value)),
            Err(error @ (Error::Failed(_) | Error::CommandLost(_) | Error::Timeout { .. })) => {
                self.problem(format!("{what}: {error}"));
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    fn clear_bags(&mut self, clearing: Clearing) -> Result<()> {
        if clearing == Clearing::Full {
            let options = self.options;
            let travelled = options.town.travel(self.session, options.districts);
            if self
                .unless_failed("Travelling to trade", travelled)?
                .is_none()
            {
                return Ok(());
            }
        } else {
            self.store("unidentified golds", |rules, item| {
                rules.stores_unidentified(item)
            })?;
        }
        self.sort()?;
        self.identify()?;
        self.salvage()?;
        self.sell_materials(Shop::BasicMaterials)?;
        self.sell_materials(Shop::RareMaterials)?;
        self.sell()?;
        self.share_gold()?;
        self.buy()?;
        self.store("items", InventoryRules::stores)
    }

    fn finish(mut self) -> Result<Report> {
        self.bring_back()?;
        // Closes the windows
        // Utils-Storage.au3: ResetGWA2State
        if self.is_in_town {
            let cancelled = self.session.send(Command::CancelAction);
            self.unless_failed("Closing the windows", cancelled)?;
            self.session.sleep_about(Duration::from_millis(500))?;
        }
        let map = self.map()?;
        self.report.has_travelled = (map.id, map.instance) != (self.start.id, self.start.instance);
        Ok(self.report)
    }

    /// The items that are wanted for something now.
    fn wanted(&self, bags: u8, wants: &dyn Fn(&Item) -> bool) -> Result<Vec<Place>> {
        let mut places = places(self.session, BagIndex::carried().take(bags.into()))?;
        places.retain(|place| wants(&place.item));
        Ok(places)
    }

    /// Does something with one wanted item after the other. For each one, all is read and asked again.
    fn each(
        &mut self,
        what: &str,
        bags: u8,
        wants: &dyn Fn(&Item) -> bool,
        mut act: impl FnMut(&mut Self, &Place) -> Result<Next>,
    ) -> Result<()> {
        let start = self.session.now();
        let mut done: HashSet<ItemId> = HashSet::new();
        let mut failures = 0;
        loop {
            self.session.check_stop()?;
            if self.session.now().saturating_sub(start) > STEP_LIMIT {
                self.problem(format!("{what} takes too long, the rest is left"));
                return Ok(());
            }
            let mut wanted = self.wanted(bags, wants)?;
            wanted.retain(|place| !done.contains(&place.item.id));
            // Trophies and materials come last, because they give the most new items
            // Utils-Storage.au3: SalvageItems
            let next = wanted
                .into_iter()
                .min_by_key(|place| is_trophy_or_material(&place.item));
            let Some(place) = next else {
                return Ok(());
            };
            match act(self, &place) {
                Ok(Next::End) => return Ok(()),
                Ok(Next::Again) => failures = 0,
                Ok(Next::Other) => {
                    failures = 0;
                    done.insert(place.item.id);
                }
                Err(error @ (Error::Failed(_) | Error::CommandLost(_))) => {
                    done.insert(place.item.id);
                    let (bag, slot) = (place.bag.number(), place.slot);
                    let model = place.item.model.0;
                    self.problem(format!(
                        "{what}: item {model} in bag {bag}, slot {slot} is left: {error}"
                    ));
                    failures += 1;
                    if failures == FAILURES {
                        self.problem(format!("{what} does not work, the rest is left"));
                        return Ok(());
                    }
                }
                Err(error) => return Err(error),
            }
        }
    }

    fn sort(&mut self) -> Result<()> {
        if self.options.sort {
            sort_bags(self.session, self.bags())?;
        }
        Ok(())
    }

    // Utils-Storage.au3: IdentifyItems, IdentifyAllLootItems
    fn identify(&mut self) -> Result<()> {
        let (rules, which) = (self.rules(), self.identified);
        let wants = |item: &Item| rules.identifies(item, which);
        self.each("Identifying", self.bags(), &wants, |run, place| {
            let Some(kit) = find_kits(run.session, KitUse::Identify)?.first().copied() else {
                return run.new_kit(&IDENTIFICATION_KIT);
            };
            if identify(run.session, place, kit.item)? == Outcome::Done {
                run.report.identified += 1;
            }
            Ok(Next::Other)
        })
    }

    // Utils-Storage.au3: SalvageItems, MoveItemsOutOfEquipmentBag
    fn salvage(&mut self) -> Result<()> {
        let rules = self.rules();
        let wants = |item: &Item| rules.salvages(item) == Answer::Yes;
        self.each("Salvaging", self.bags(), &wants, |run, place| {
            let session = run.session;
            let Some(kit) = find_kits(session, KitUse::Salvage)?.first().copied() else {
                return run.new_kit(&SALVAGE_KIT);
            };
            let is_packed = place.bag == BagIndex::EQUIPMENT_PACK;
            if !run.make_room(if is_packed { 2 } else { 1 })? {
                run.problem("Salvaging: there is no room for materials");
                return Ok(Next::End);
            }
            let mut place = place.clone();
            if is_packed {
                let bags = BagIndex::carried().take(BAGS.into());
                match move_to_free(session, &place, bags)? {
                    Some(moved) => place = moved,
                    None => return Ok(Next::Other),
                }
            }
            match salvage_piece(session, &place, kit.item)? {
                Outcome::Done => run.report.salvaged += 1,
                Outcome::Changed => return Ok(Next::Other),
            }
            let is_more = place.item.quantity > 1;
            Ok(if is_more { Next::Again } else { Next::Other })
        })
    }

    fn new_kit(&mut self, kit: &Ware) -> Result<Next> {
        if !self.is_in_town {
            self.problem("There is no kit left");
            return Ok(Next::End);
        }
        let is_there = self.shop(kit, 1)?;
        Ok(if is_there { Next::Again } else { Next::End })
    }

    // Utils-Storage.au3: SellBasicMaterialsToMerchant, SellRareMaterialsToMerchant
    fn sell_materials(&mut self, shop: Shop) -> Result<()> {
        let rules = self.rules();
        let is_basic = shop == Shop::BasicMaterials;
        let wants =
            |item: &Item| (batch(item) > 1) == is_basic && rules.trades(item) == Answer::Yes;
        let bags = self.bags().min(BAGS);
        if self.wanted(bags, &wants)?.is_empty() || !self.go_to(shop)? {
            return Ok(());
        }
        self.each("Selling materials", bags, &wants, |run, place| {
            run.empty_purse()?;
            match sell_to_trader(run.session, place)? {
                Traded::Done(_) => {
                    run.report.traded += 1;
                    Ok(Next::Again)
                }
                Traded::NoPrice => Err(Error::Failed("the trader names no price".to_owned())),
                Traded::Changed | Traded::TooExpensive => Ok(Next::Other),
            }
        })
    }

    // Utils-Storage.au3: SellItemsToMerchant
    fn sell(&mut self) -> Result<()> {
        let rules = self.rules();
        let wants = |item: &Item| rules.sells(item) == Answer::Yes;
        if self.wanted(self.bags(), &wants)?.is_empty() || !self.go_to(Shop::Merchant)? {
            return Ok(());
        }
        self.each("Selling", self.bags(), &wants, |run, place| {
            run.empty_purse()?;
            if sell_to_merchant(run.session, place)? == Outcome::Done {
                run.report.sold += 1;
            }
            Ok(Next::Other)
        })
    }

    /// Too much gold in the purse, and nothing more can be sold.
    // Utils-Storage.au3: InventoryManagementBeforeRun, which looks only once, before it sells
    fn empty_purse(&mut self) -> Result<()> {
        if self.gold()?.carried > MOST_GOLD {
            carry_gold(self.session, USUAL_GOLD, Balance::OnlyDeposit)?;
        }
        Ok(())
    }

    fn share_gold(&mut self) -> Result<()> {
        if !self.rules().has("Store items.Gold")
            || self.gold()?.carried == USUAL_GOLD
            || !self.reach_storage()?
        {
            return Ok(());
        }
        let shared = carry_gold(self.session, USUAL_GOLD, Balance::Both);
        self.unless_failed("Sharing out the gold", shared)?;
        Ok(())
    }

    // Utils-Storage.au3: InventoryManagementBeforeRun
    fn buy(&mut self) -> Result<()> {
        let rules = self.rules();
        let spare = self.gold()?.carried.saturating_sub(USUAL_GOLD);
        let (obsidian, ecto) = ("OBSIDIAN_SHARD", "GLOB_OF_ECTOPLASM");
        if spare == 0 {
            Ok(())
        } else if rules.has("Buy items.Lockpicks") {
            let count = (spare / LOCKPICK.price).min(MOST_AT_ONCE);
            if count > 0 {
                self.shop(&LOCKPICK, count)?;
            }
            Ok(())
        } else if rules.has("Buy items.Rare Materials.Obsidian Shard") {
            self.buy_material(obsidian, ecto)
        } else if rules.has("Buy items.Rare Materials.Glob of Ectoplasm") {
            self.buy_material(ecto, obsidian)
        } else {
            Ok(())
        }
    }

    /// Buys as many as the spare gold is enough for. The other one only if the trader has no price for the first.
    // Utils-Storage.au3: BuyRareMaterialFromMerchantUntilPoor
    fn buy_material(&mut self, first: &str, instead: &str) -> Result<()> {
        if !self.go_to(Shop::RareMaterials)? {
            return Ok(());
        }
        for name in [first, instead] {
            let Some(model) = ITEMS.id(name) else {
                continue;
            };
            let start = self.session.now();
            let mut count = 0;
            let mut has_price = true;
            while self.session.now().saturating_sub(start) < STEP_LIMIT {
                if free_slots(self.session, BAGS)? == 0 {
                    self.problem("Buying materials: there is no room in the bags");
                    break;
                }
                let bought = buy_from_trader(self.session, model, USUAL_GOLD);
                match self.unless_failed("Buying materials", bought)? {
                    Some(Traded::Done(_)) => count += 1,
                    Some(Traded::NoPrice) => {
                        has_price = false;
                        break;
                    }
                    _ => break,
                }
            }
            if count > 0 {
                self.report.bought.push((model, count));
            }
            if has_price || count > 0 {
                return Ok(());
            }
        }
        self.problem("Buying materials: the trader names no price");
        Ok(())
    }

    // Utils-Storage.au3: StoreItemsInXunlaiStorage
    fn store(&mut self, what: &str, wants: fn(&InventoryRules, &Item) -> bool) -> Result<()> {
        let rules = self.rules();
        let wants = |item: &Item| wants(rules, item);
        if self.wanted(self.bags(), &wants)?.is_empty() || !self.reach_storage()? {
            return Ok(());
        }
        let what = format!("Storing {what}");
        self.each(&what, self.bags(), &wants, |run, place| {
            match store(run.session, place)? {
                Stored::Done => {
                    run.report.stored += 1;
                    Ok(Next::Other)
                }
                Stored::Changed => Ok(Next::Other),
                Stored::Full => {
                    run.problem("The storage chest is full");
                    Ok(Next::End)
                }
            }
        })
    }

    /// The storage chest can be used in every outpost.
    fn reach_storage(&mut self) -> Result<bool> {
        if self.map()?.instance == Instance::Outpost {
            return Ok(true);
        }
        let options = self.options;
        let travelled = options.town.travel(self.session, options.districts);
        let travelled = self.unless_failed("Travelling to the storage chest", travelled)?;
        Ok(travelled.is_some())
    }

    fn go_to(&mut self, shop: Shop) -> Result<bool> {
        let options = self.options;
        let gone = options.town.go_to(self.session, shop, options.districts);
        Ok(self.unless_failed("Trading", gone)?.is_some())
    }

    /// Buys something from the merchant. False if it did not work.
    // Utils-Storage.au3: BuyInTown
    fn shop(&mut self, ware: &Ware, count: u32) -> Result<bool> {
        let Some(model) = ITEMS.id(ware.name) else {
            return Ok(false);
        };
        // With several kits the original buys ten at once
        let portion = if ware.is_stackable { count } else { 10 };
        let mut left = count;
        while left > 0 {
            let portion = portion.min(left);
            if !self.go_to(Shop::Merchant)? {
                return Ok(false);
            }
            let slots = if ware.is_stackable {
                1
            } else {
                portion as usize
            };
            let result = self.pay_and_buy(model, portion, ware.price, slots);
            if self.unless_failed("Buying", result)?.is_none() {
                return Ok(false);
            }
            self.report.bought.push((model, portion));
            left -= portion;
        }
        Ok(true)
    }

    fn pay_and_buy(&mut self, model: ModelId, count: u32, price: u32, slots: usize) -> Result<()> {
        let gold = self.gold()?;
        let total = count * price;
        if gold.carried < total && gold.stored >= total {
            gw_api::gold::withdraw_gold(self.session, Some(total))?;
        } else if gold.carried < total {
            return Err(Error::Failed(format!(
                "there is not enough gold for {count} of item {}",
                model.0
            )));
        }
        // Without room, the purchase says so itself
        self.make_room(slots)?;
        buy(self.session, model, count, price)
    }

    // Utils-Storage.au3: BuyKitsForMidRun
    fn buy_kits(&mut self) -> Result<()> {
        let permitted = self.rules().permitted();
        for (ware, what_for, uses, per_kit) in [
            (SALVAGE_KIT, KitUse::Salvage, SALVAGE_USES, 25),
            (IDENTIFICATION_KIT, KitUse::Identify, IDENTIFY_USES, 100),
        ] {
            let is_needed = match what_for {
                KitUse::Salvage => permitted.salvage,
                KitUse::Identify => permitted.identify,
            };
            if !is_needed {
                continue;
            }
            let kits = find_kits(self.session, what_for)?;
            let kits = kits
                .iter()
                .filter(|kit| ITEMS.id(ware.name) == Some(kit.model));
            let there: u32 = kits.map(|kit| kit.uses).sum();
            // CountRemainingKitUses reckons with a use for each 2 of the value, although it is 2.5 for this kit
            let there = match what_for {
                KitUse::Salvage => there,
                KitUse::Identify => there * 5 / 4,
            };
            let missing = uses.saturating_sub(there).div_ceil(per_kit);
            if missing > 0 {
                self.shop(&ware, missing)?;
            }
        }
        Ok(())
    }

    /// Puts items into the storage chest until so many slots in the bags are empty. Not outside of town, and only if storing is
    /// permitted. False if there is no way.
    // Utils-Storage.au3: SalvageItems and BuyInTown. The original takes any item, also a kit, and BuyInTown leaves it there
    fn make_room(&mut self, slots: usize) -> Result<bool> {
        loop {
            if free_slots(self.session, BAGS)? >= slots {
                return Ok(true);
            }
            let may_store = self.is_in_town && self.rules().permitted().store;
            if !may_store || self.map()?.instance != Instance::Outpost {
                return Ok(false);
            }
            let rules = self.rules();
            let kit = ITEM_TYPES.id("TYPE_KIT").map(|kind| kind.0);
            let places = places(self.session, BagIndex::carried().take(BAGS.into()))?;
            let is_kit = |item: &Item| {
                let names = [
                    "IDENTIFICATION_KIT",
                    IDENTIFICATION_KIT.name,
                    SALVAGE_KIT.name,
                    "SALVAGE_KIT_2",
                ];
                Some(item.kind) == kit
                    || names.iter().any(|name| ITEMS.id(name) == Some(item.model))
            };
            let movable = places
                .into_iter()
                .rev()
                .filter(|place| place.item.equipped == 0 && !place.item.is_customised)
                .filter(|place| !is_kit(&place.item));
            // Rather one that is not to be sold or salvaged
            let place = movable.min_by_key(|place| {
                let decision = rules.decide(&place.item, self.identified);
                match decision {
                    Decision::Do(Action::Store) => 0,
                    Decision::Do(_) => 2,
                    _ => 1,
                }
            });
            let Some(place) = place else {
                return Ok(false);
            };
            match move_to_free(self.session, &place, BagIndex::storage()) {
                Ok(Some(parked)) => {
                    self.session.info(format!(
                        "Item {} goes to the storage chest to make room",
                        place.item.model.0
                    ));
                    self.parked.push(parked);
                }
                Ok(None) => return Ok(false),
                Err(Error::Failed(_) | Error::CommandLost(_)) => return Ok(false),
                Err(error) => return Err(error),
            }
        }
    }

    /// Takes the items back that were only put away to make room, as far as there is some now.
    fn bring_back(&mut self) -> Result<()> {
        for place in std::mem::take(&mut self.parked) {
            if self.rules().stores(&place.item) {
                continue;
            }
            if free_slots(self.session, BAGS)? == 0 {
                self.problem(format!(
                    "Item {} stays in the storage chest: there is no room for it",
                    place.item.model.0
                ));
                continue;
            }
            let bags = BagIndex::carried().take(BAGS.into());
            let moved = move_to_free(self.session, &place, bags);
            self.unless_failed("Taking an item back", moved)?;
        }
        Ok(())
    }
}
