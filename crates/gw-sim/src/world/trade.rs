//! Kits, salvage, merchants and traders.

use std::result::Result;

use gw_core::{Command, Deal, Error, Gold, Item, ItemId, ModelId, Quote};

use super::items::{BIGGEST_STACK, take};
use super::{TALK_RANGE, Value, World};
use crate::Stuff;
use crate::scenario::Shop;
use crate::unit::Role;

/// Wares have IDs from here on, so that no other item has them.
const FIRST_WARE: u32 = 0x1000_0000;

#[derive(Default)]
pub(super) struct Trade {
    /// The item and the kit of a salvage that has begun.
    salvage: Option<(ItemId, ItemId)>,
    /// The last question to a trader that was answered.
    quote: Option<(Deal, Quote)>,
    answers: u32,
}

impl World {
    /// The wares and prices of the NPC the player talks to.
    fn shop(&self) -> &Shop {
        let npc = self.talking_to.and_then(|npc| self.find(npc));
        let npc = npc.filter(|&npc| self.units[0].distance_to(&self.units[npc]) <= TALK_RANGE);
        match npc.map(|npc| &self.units[npc].role) {
            Some(Role::Npc { shop, .. }) => shop,
            _ => &Shop::None,
        }
    }

    pub(super) fn trade(&mut self, command: &Command) -> Result<(), &'static str> {
        match *command {
            Command::IdentifyItem { item, kit } => {
                self.slot_of(item)?;
                self.use_kit(kit)?;
                if let Some(stuff) = self.slot_of(item)? {
                    stuff.item.interaction |= Item::IDENTIFIED;
                }
                Ok(())
            }
            Command::StartSalvage { item, kit } => {
                self.trade.salvage = None;
                let stuff = self.slot_of(item)?.clone();
                if !stuff.is_some_and(|stuff| stuff.item.has_materials) {
                    return Err("nothing can be salvaged from it");
                }
                self.kit(kit)?;
                self.trade.salvage = Some((item, kit));
                Ok(())
            }
            Command::SalvageMaterials => {
                let begun = self.trade.salvage.take();
                let (item, kit) = begun.ok_or("no salvage has begun")?;
                self.salvage(item, kit)
            }
            Command::SellItem { item, count, price } => {
                if !matches!(self.shop(), Shop::Merchant(_)) {
                    return Err("no merchant is there");
                }
                let slot = self.slot_of(item)?.clone();
                let sold = slot.ok_or("there is no such item in the bags")?.item;
                if sold.value == 0 || price != sold.value * count {
                    return Err("the price is not right");
                }
                self.earn(price)?;
                if take(self.slot_of(item)?, count).is_none() {
                    self.gold.carried -= price;
                    return Err("there are not that many");
                }
                Ok(())
            }
            Command::BuyItem { ware, count, price } => {
                let Shop::Merchant(wares) = self.shop() else {
                    return Err("no merchant is there");
                };
                let index = ware.0.checked_sub(FIRST_WARE);
                let bought = index.and_then(|index| wares.get(index as usize)).cloned();
                let bought = bought.ok_or("the merchant does not have it")?;
                if price != 2 * bought.item.value * count {
                    return Err("the price is not right");
                }
                self.pay(price)?;
                self.hand_over(bought, count).inspect_err(|_| {
                    self.gold.carried += price;
                })
            }
            Command::CraftItem {
                ware,
                price,
                ref materials,
            } => self.craft(ware, price, materials),
            Command::AskPrice { item, deal } => {
                let model = match deal {
                    Deal::Buy => ModelId(item.0.wrapping_sub(FIRST_WARE)),
                    Deal::Sell => self
                        .slot_of(item)?
                        .as_ref()
                        .map_or(ModelId(0), |stuff| stuff.item.model),
                };
                let price = self.price(model).ok_or("the trader does not trade it")?;
                self.trade.answers += 1;
                let quote = Quote {
                    number: self.trade.answers,
                    item,
                    price,
                };
                self.trade.quote = Some((deal, quote));
                self.note_price(item, price);
                Ok(())
            }
            Command::AcceptPrice(deal) => {
                let quote = self.trade.quote.take_if(|(asked, _)| *asked == deal);
                let (_, quote) = quote.ok_or("the trader has named no price")?;
                self.deal(deal, quote)
            }
            _ => Err("it is not about trade"),
        }
    }

    fn craft(
        &mut self,
        ware: ItemId,
        price: u32,
        stacks: &[(ItemId, u32)],
    ) -> Result<(), &'static str> {
        let Shop::Crafter(crafts) = self.shop() else {
            return Err("no crafter is there");
        };
        let index = ware.0.checked_sub(FIRST_WARE);
        let craft = index.and_then(|index| crafts.get(index as usize)).cloned();
        let craft = craft.ok_or("the crafter does not make it")?;
        if price != craft.gold {
            return Err("the price is not right");
        }
        let mut given: Vec<(ModelId, u32)> = Vec::new();
        for (place, (stack, pieces)) in stacks.iter().enumerate() {
            if stacks[..place].iter().any(|(other, _)| other == stack) {
                return Err("a stack is given twice");
            }
            let slot = self.slot_of(*stack)?;
            let item = slot.as_ref().map(|stuff| &stuff.item);
            let item = item.filter(|item| *pieces > 0 && item.quantity >= *pieces);
            let model = item.ok_or("there are not that many")?.model;
            match given.iter_mut().find(|(other, _)| *other == model) {
                Some((_, sum)) => *sum += pieces,
                None => given.push((model, *pieces)),
            }
        }
        let is_all = craft.materials.len() == given.len()
            && craft.materials.iter().all(|one| given.contains(one));
        if !is_all {
            return Err("these are not the materials for it");
        }
        self.pay(price)?;
        // It needs room before the materials are gone
        self.hand_over(craft.ware, 1).inspect_err(|_| {
            self.gold.carried += price;
        })?;
        for (stack, pieces) in stacks {
            take(self.slot_of(*stack)?, *pieces);
        }
        Ok(())
    }

    fn price(&self, model: ModelId) -> Option<u32> {
        let (Shop::Trader(prices) | Shop::MaterialTrader(prices)) = self.shop() else {
            return None;
        };
        let price = prices.iter().find(|(traded, _)| *traded == model);
        price.map(|(_, price)| *price)
    }

    fn deal(&mut self, deal: Deal, quote: Quote) -> Result<(), &'static str> {
        match deal {
            Deal::Sell => {
                let slot = self.slot_of(quote.item)?;
                let is_basic = slot
                    .as_ref()
                    .is_some_and(|stuff| stuff.item.interaction & Item::BASIC_MATERIAL != 0);
                take(slot, if is_basic { 10 } else { 1 }).ok_or("there are not enough")?;
                self.earn(quote.price)
            }
            Deal::Buy => {
                self.pay(quote.price)?;
                let model = ModelId(quote.item.0 - FIRST_WARE);
                let (stuff, count) = match self.shop() {
                    Shop::MaterialTrader(_) => {
                        (Stuff::new(model).interaction(Item::BASIC_MATERIAL), 10)
                    }
                    _ => (Stuff::new(model), 1),
                };
                self.hand_over(stuff.stack(1), count).inspect_err(|_| {
                    self.gold.carried += quote.price;
                })
            }
        }
    }

    fn earn(&mut self, price: u32) -> Result<(), &'static str> {
        if self.gold.carried + price > Gold::MOST_CARRIED {
            return Err("the purse is full");
        }
        self.gold.carried += price;
        Ok(())
    }

    /// The player gives this gold away for something, or nothing if it does not carry so much.
    pub fn pays_for(&mut self, price: u32) -> bool {
        self.pay(price).is_ok()
    }

    fn pay(&mut self, price: u32) -> Result<(), &'static str> {
        let left = self.gold.carried.checked_sub(price);
        self.gold.carried = left.ok_or("there is not enough gold")?;
        Ok(())
    }

    fn hand_over(&mut self, mut stuff: Stuff, count: u32) -> Result<(), &'static str> {
        stuff.item.id = ItemId(0);
        let mut left = count;
        while left > 0 {
            stuff.item.quantity = match stuff.item.is_stackable() {
                true => left.min(BIGGEST_STACK),
                false => 1,
            };
            left -= stuff.item.quantity;
            if !self.put_away(stuff.clone(), false) {
                return Err("the bags are full");
            }
        }
        Ok(())
    }

    fn kit(&mut self, kit: ItemId) -> Result<(&mut Option<Stuff>, u32), &'static str> {
        let slot = self.slot_of(kit)?;
        let per_use = slot.as_ref().and_then(|stuff| stuff.per_use);
        Ok((slot, per_use.ok_or("it is not a kit")?))
    }

    fn use_kit(&mut self, kit: ItemId) -> Result<(), &'static str> {
        let (slot, per_use) = self.kit(kit)?;
        if let Some(stuff) = slot {
            stuff.item.value = stuff.item.value.saturating_sub(per_use);
            if stuff.item.value == 0 {
                *slot = None;
            }
        }
        Ok(())
    }

    fn salvage(&mut self, item: ItemId, kit: ItemId) -> Result<(), &'static str> {
        self.kit(kit)?;
        // Room is needed before the piece is gone, as in the game
        let bags = self.bags.iter().filter(|(bag, _)| bag.number() <= 4);
        if !bags.clone().any(|(_, slots)| slots.contains(&None)) {
            return Err("the bags are full");
        }
        let slot = self.slot_of(item)?;
        let piece = take(slot, 1).ok_or("there is nothing left of it")?;
        self.use_kit(kit)?;
        for (material, count) in piece.materials {
            self.hand_over(Stuff::new(material).kind(11).stack(count), count)?;
        }
        Ok(())
    }
}

/// What can be read.
impl World {
    pub(crate) fn read_wares(&self) -> gw_core::Result<Vec<Item>> {
        self.check(Value::Wares)?;
        self.check_loaded(None)?;
        let wares = match self.shop() {
            Shop::None => return Ok(Vec::new()),
            Shop::Merchant(wares) => wares.clone(),
            Shop::Crafter(crafts) => crafts.iter().map(|craft| craft.ware.clone()).collect(),
            Shop::Trader(prices) | Shop::MaterialTrader(prices) => {
                let ware = |model: &ModelId| Item::new(ItemId(FIRST_WARE + model.0), *model);
                return Ok(prices.iter().map(|(model, _)| ware(model)).collect());
            }
        };
        let wares = (FIRST_WARE..).zip(wares).map(|(id, stuff)| Item {
            id: ItemId(id),
            ..stuff.item
        });
        Ok(wares.collect())
    }

    pub(crate) fn read_merchant_ware(&self, model: ModelId) -> gw_core::Result<Option<Item>> {
        let mut wares = self.read_wares()?.into_iter();
        Ok(wares.find(|ware| ware.model == model))
    }

    pub(crate) fn read_trader_ware(&self, model: ModelId) -> gw_core::Result<Option<Item>> {
        self.check(Value::Wares)?;
        self.check_loaded(None)?;
        let ware = || Item::new(ItemId(FIRST_WARE + model.0), model);
        Ok(self.price(model).map(|_| ware()))
    }

    pub(crate) fn read_quote(&self) -> gw_core::Result<Option<Quote>> {
        if self.closed {
            return Err(Error::GameClosed);
        }
        Ok(self.trade.quote.map(|(_, quote)| quote))
    }
}
