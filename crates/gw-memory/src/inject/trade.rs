//! Merchants, traders and salvage: the handlers, and the hook that reads the answers of a trader.
//!
//! The code of the hook is part of the block from the beginning. The code of the game is only changed when a trader is asked
//! for the first time, by the same rules as the main loop.

use gw_core::{Command, Deal, Error, ItemId, Quote, Result};
use iced_x86::IcedError;
use iced_x86::code_asm::{CodeAssembler, CodeLabel, dword_ptr, eax, ebx, ecx, edx, esi, esp};

use super::code::Places;
use super::{CodeMemory, Entry, Hook, InjectError, jump, redirect};
use crate::scan::{Address, CommandAddresses};
use crate::{Memory, MemoryError};

// GWA2_Headers.au3
const ITEM_IDENTIFY: u32 = 0x6C;
const SALVAGE_MATERIALS: u32 = 0x7A;

// GWA2_Assembly.au3: what the handlers tell the game to do. None of them has a name there
const BUY_FROM_MERCHANT: u32 = 0x1;
const SELL_TO_MERCHANT: u32 = 0xB;
const CRAFT: u32 = 0x3;
const BUY_FROM_TRADER: u32 = 0xC;
const SELL_TO_TRADER: u32 = 0xD;

/// What the game has at the place of the trader hook: `mov ebx,dword[ebp+C]` and `mov esi,eax`. The hook does the same.
// GWA2_Assembly.au3: AssemblerCreateTrader
pub(super) const TRADER_ORIGINAL: [u8; 5] = [0x8B, 0x5D, 0x0C, 0x8B, 0xF0];
/// More stacks for one piece do not fit into a slot.
const MOST_STACKS: usize = 30;

/// The number of the answer begins again here.
// GWA2_Assembly.au3: AssemblerCreateTrader
const QUOTE_NUMBERS: u32 = 0x200;

/// What only these commands need to know of the game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TradeAddresses {
    pub transaction: Address,
    pub request_quote: Address,
    pub salvage: Address,
    pub salvage_global: Address,
    pub trader_start: Address,
    pub trader_return: Address,
}

impl TradeAddresses {
    pub(super) fn new(commands: &CommandAddresses) -> Self {
        Self {
            transaction: commands.transaction.clone(),
            request_quote: commands.request_quote.clone(),
            salvage: commands.salvage.clone(),
            salvage_global: commands.salvage_global.clone(),
            trader_start: commands.trader_start.clone(),
            trader_return: commands.trader_return.clone(),
        }
    }

    pub(super) fn all(&self) -> [&Address; 6] {
        [
            &self.transaction,
            &self.request_quote,
            &self.salvage,
            &self.salvage_global,
            &self.trader_start,
            &self.trader_return,
        ]
    }

    pub(super) fn needed(&self, handler: Handler) -> Vec<&Address> {
        let trader = [&self.trader_start, &self.trader_return];
        match handler {
            Handler::Sell | Handler::Buy | Handler::Craft => vec![&self.transaction],
            Handler::Ask(_) => [&self.request_quote].into_iter().chain(trader).collect(),
            Handler::Accept(_) => [&self.transaction].into_iter().chain(trader).collect(),
            Handler::Salvage => vec![&self.salvage, &self.salvage_global],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Handler {
    Sell,
    Buy,
    Craft,
    Ask(Deal),
    Accept(Deal),
    Salvage,
}

impl Handler {
    pub fn address(self, handlers: &Handlers) -> u32 {
        match self {
            Self::Sell => handlers.sell,
            Self::Buy => handlers.buy,
            Self::Craft => handlers.craft,
            Self::Ask(Deal::Buy) => handlers.ask_to_buy,
            Self::Ask(Deal::Sell) => handlers.ask_to_sell,
            Self::Accept(Deal::Buy) => handlers.buy_from_trader,
            Self::Accept(Deal::Sell) => handlers.sell_to_trader,
            Self::Salvage => handlers.salvage,
        }
    }

    /// Whether it does nothing useful without the answers of the trader.
    pub fn needs_trader(self) -> bool {
        matches!(self, Self::Ask(_) | Self::Accept(_))
    }
}

/// The addresses of the code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Handlers {
    pub sell: u32,
    pub buy: u32,
    pub ask_to_buy: u32,
    pub ask_to_sell: u32,
    pub buy_from_trader: u32,
    pub sell_to_trader: u32,
    pub salvage: u32,
    pub craft: u32,
    /// Not a handler: the hook of the trader leads here.
    pub trader: u32,
}

/// Where each of them begins, in the order of [`Handlers`].
pub(super) type Labels = [CodeLabel; 9];

/// Adds all code of this file. Where an address is missing, it does nothing: no command goes there.
pub(super) fn assemble(
    a: &mut CodeAssembler,
    places: &Places,
    game: &TradeAddresses,
    end: CodeLabel,
) -> std::result::Result<Labels, IcedError> {
    let transaction = game.transaction.get().ok();
    let request = game.request_quote.get().ok();
    let mut labels = std::array::from_fn(|_| a.create_label());
    a.set_label(&mut labels[0])?;
    sell(a, transaction, end)?;
    a.set_label(&mut labels[1])?;
    buy(a, transaction, end)?;
    a.set_label(&mut labels[2])?;
    ask_to_buy(a, places, request, end)?;
    a.set_label(&mut labels[3])?;
    ask_to_sell(a, places, request, end)?;
    a.set_label(&mut labels[4])?;
    buy_from_trader(a, places, transaction, end)?;
    a.set_label(&mut labels[5])?;
    sell_to_trader(a, places, transaction, end)?;
    a.set_label(&mut labels[6])?;
    salvage(a, game, end)?;
    a.set_label(&mut labels[7])?;
    craft(a, transaction, end)?;
    a.set_label(&mut labels[8])?;
    note_quote(a, places, game, end)?;
    Ok(labels)
}

/// Slot: `+4` count, `+8` item, `+0xC` gold for all of it.
// GWA2_Assembly.au3: AssemblerCreateSellItemCommand
fn sell(
    a: &mut CodeAssembler,
    transaction: Option<u32>,
    end: CodeLabel,
) -> std::result::Result<(), IcedError> {
    let Some(transaction) = transaction else {
        return a.jmp(end);
    };
    let mut all = a.create_label();
    let mut go_on = a.create_label();
    a.push(0)?;
    a.push(0)?;
    a.push(0)?;
    a.push(dword_ptr(eax + 0xC))?;
    a.add(eax, 4)?;
    a.mov(ecx, dword_ptr(eax))?;
    a.test(ecx, ecx)?;
    a.jz(all)?;
    a.push(eax)?;
    a.jmp(go_on)?;
    a.set_label(&mut all)?;
    a.push(0)?;
    a.set_label(&mut go_on)?;
    a.add(eax, 4)?;
    a.push(eax)?;
    a.push(1)?;
    a.push(0)?;
    a.push(SELL_TO_MERCHANT)?;
    a.call(u64::from(transaction))?;
    a.add(esp, 0x24)?;
    a.jmp(end)
}

/// Slot: `+4` count, `+8` item, `+0xC` gold for all of it. The original also puts a value at `+0x10`, that the code only points
/// to with `esi`.
// GWA2_Assembly.au3: AssemblerCreateBuyItemCommand
fn buy(
    a: &mut CodeAssembler,
    transaction: Option<u32>,
    end: CodeLabel,
) -> std::result::Result<(), IcedError> {
    let Some(transaction) = transaction else {
        return a.jmp(end);
    };
    a.mov(esi, eax)?;
    a.add(esi, 0x10)?;
    a.mov(ecx, eax)?;
    a.add(ecx, 4)?;
    a.push(ecx)?;
    a.mov(edx, eax)?;
    a.add(edx, 8)?;
    a.push(edx)?;
    a.push(1)?;
    for _ in 0..4 {
        a.push(0)?;
    }
    a.mov(eax, dword_ptr(eax + 0xC))?;
    a.push(eax)?;
    a.push(BUY_FROM_MERCHANT)?;
    a.call(u64::from(transaction))?;
    a.add(esp, 0x24)?;
    a.jmp(end)
}

fn forget_quote(a: &mut CodeAssembler, places: &Places) -> std::result::Result<(), IcedError> {
    a.mov(dword_ptr(places.quote_item), 0)?;
    a.mov(dword_ptr(places.quote_price), 0)
}

/// Slot: `+4` item.
// GWA2_Assembly.au3: AssemblerCreateRequestQuoteCommand
fn ask_to_buy(
    a: &mut CodeAssembler,
    places: &Places,
    request: Option<u32>,
    end: CodeLabel,
) -> std::result::Result<(), IcedError> {
    let Some(request) = request else {
        return a.jmp(end);
    };
    forget_quote(a, places)?;
    a.mov(esi, eax)?;
    a.add(esi, 4)?;
    a.push(esi)?;
    a.push(1)?;
    for _ in 0..5 {
        a.push(0)?;
    }
    a.push(BUY_FROM_TRADER)?;
    a.mov(ecx, 0)?;
    a.mov(edx, 2)?;
    a.call(u64::from(request))?;
    a.add(esp, 0x20)?;
    a.jmp(end)
}

/// Slot: `+4` item.
// GWA2_Assembly.au3: AssemblerCreateRequestQuoteSellCommand
fn ask_to_sell(
    a: &mut CodeAssembler,
    places: &Places,
    request: Option<u32>,
    end: CodeLabel,
) -> std::result::Result<(), IcedError> {
    let Some(request) = request else {
        return a.jmp(end);
    };
    forget_quote(a, places)?;
    a.push(0)?;
    a.push(0)?;
    a.push(0)?;
    a.add(eax, 4)?;
    a.push(eax)?;
    a.push(1)?;
    a.push(0)?;
    a.push(0)?;
    a.push(SELL_TO_TRADER)?;
    a.xor(edx, edx)?;
    a.call(u64::from(request))?;
    a.add(esp, 0x20)?;
    a.jmp(end)
}

/// Uses the last answer of the trader, not the slot.
// GWA2_Assembly.au3: AssemblerCreateTraderBuyCommand
fn buy_from_trader(
    a: &mut CodeAssembler,
    places: &Places,
    transaction: Option<u32>,
    end: CodeLabel,
) -> std::result::Result<(), IcedError> {
    let Some(transaction) = transaction else {
        return a.jmp(end);
    };
    a.push(0)?;
    a.push(places.quote_item)?;
    a.push(1)?;
    for _ in 0..4 {
        a.push(0)?;
    }
    a.mov(edx, dword_ptr(places.quote_price))?;
    a.push(edx)?;
    a.push(BUY_FROM_TRADER)?;
    a.mov(ecx, BUY_FROM_TRADER)?;
    a.call(u64::from(transaction))?;
    a.add(esp, 0x24)?;
    forget_quote(a, places)?;
    a.jmp(end)
}

/// Uses the last answer of the trader, not the slot.
// GWA2_Assembly.au3: AssemblerCreateTraderSellCommand
fn sell_to_trader(
    a: &mut CodeAssembler,
    places: &Places,
    transaction: Option<u32>,
    end: CodeLabel,
) -> std::result::Result<(), IcedError> {
    let Some(transaction) = transaction else {
        return a.jmp(end);
    };
    a.push(0)?;
    a.push(0)?;
    a.push(0)?;
    a.push(dword_ptr(places.quote_price))?;
    a.push(0)?;
    a.push(places.quote_item)?;
    a.push(1)?;
    a.push(0)?;
    a.push(SELL_TO_TRADER)?;
    a.mov(ecx, SELL_TO_TRADER)?;
    a.xor(edx, edx)?;
    a.call(u64::from(transaction))?;
    a.add(esp, 0x24)?;
    forget_quote(a, places)?;
    a.jmp(end)
}

/// Slot: `+4` item, `+8` kit, `+0xC` number of the salvage session.
// GWA2_Assembly.au3: AssemblerCreateSalvageCommand
fn salvage(
    a: &mut CodeAssembler,
    game: &TradeAddresses,
    end: CodeLabel,
) -> std::result::Result<(), IcedError> {
    let (Ok(function), Ok(global)) = (game.salvage.get(), game.salvage_global.get()) else {
        return a.jmp(end);
    };
    a.mov(ebx, global)?;
    a.mov(ecx, dword_ptr(eax + 4))?;
    a.mov(dword_ptr(ebx), ecx)?;
    a.add(ebx, 4)?;
    a.mov(ecx, dword_ptr(eax + 8))?;
    a.mov(dword_ptr(ebx), ecx)?;
    for place in [4, 8, 0xC] {
        a.mov(ebx, dword_ptr(eax + place))?;
        a.push(ebx)?;
    }
    a.call(u64::from(function))?;
    a.add(esp, 0xC)?;
    a.jmp(end)
}

/// Slot: `+4` gold, `+8` ware, `+0xC` number of stacks, `+0x10` the stacks, and behind them how many pieces of each.
///
/// The original hands over no stacks and no pieces that are right, and no bot of it uses that. What the game wants instead is
/// as in `CrafterBuyItems` of Py4GW.
// GWA2_Assembly.au3: AssemblerCreateCraftItemCommand
fn craft(
    a: &mut CodeAssembler,
    transaction: Option<u32>,
    end: CodeLabel,
) -> std::result::Result<(), IcedError> {
    let Some(transaction) = transaction else {
        return a.jmp(end);
    };
    a.push(0)?;
    a.lea(ecx, dword_ptr(eax + 8))?;
    a.push(ecx)?;
    a.push(1)?;
    a.push(0)?;
    a.mov(edx, dword_ptr(eax + 0xC))?;
    a.lea(ecx, dword_ptr(eax + edx * 4 + 0x10))?;
    a.push(ecx)?;
    a.lea(ecx, dword_ptr(eax + 0x10))?;
    a.push(ecx)?;
    a.push(edx)?;
    a.push(dword_ptr(eax + 4))?;
    a.push(CRAFT)?;
    a.call(u64::from(transaction))?;
    a.add(esp, 0x24)?;
    a.jmp(end)
}

/// Runs where the game gets the answer of a trader. Like the original, it changes the flags of the processor.
// GWA2_Assembly.au3: AssemblerCreateTrader
fn note_quote(
    a: &mut CodeAssembler,
    places: &Places,
    game: &TradeAddresses,
    end: CodeLabel,
) -> std::result::Result<(), IcedError> {
    let Ok(back) = game.trader_return.get() else {
        return a.jmp(end);
    };
    let mut skip_reset = a.create_label();
    a.push(eax)?;
    a.mov(eax, dword_ptr(ebx + 0x28))?;
    a.mov(eax, dword_ptr(eax))?;
    a.mov(dword_ptr(places.quote_item), eax)?;
    a.mov(eax, dword_ptr(ebx + 0x28))?;
    a.mov(eax, dword_ptr(eax + 4))?;
    a.mov(dword_ptr(places.quote_price), eax)?;
    a.pop(eax)?;
    a.db(&TRADER_ORIGINAL)?;
    a.push(eax)?;
    a.mov(eax, dword_ptr(places.quote_number))?;
    a.inc(eax)?;
    a.cmp(eax, QUOTE_NUMBERS)?;
    a.jnz(skip_reset)?;
    a.xor(eax, eax)?;
    a.set_label(&mut skip_reset)?;
    a.mov(dword_ptr(places.quote_number), eax)?;
    a.pop(eax)?;
    a.jmp(u64::from(back))
}

/// The commands of this file. Others are an error.
pub(super) fn entry(command: &Command) -> Result<Entry> {
    let numbers =
        |handler, numbers: &[u32]| Entry::numbers(super::entry::Handler::Trade(handler), numbers);
    Ok(match *command {
        // GWA2.au3: IdentifyItem
        Command::IdentifyItem { item, kit } => {
            super::entry::packet(0xC, ITEM_IDENTIFY, &[kit.0, item.0])
        }
        // GWA2.au3: SalvageMaterials
        Command::SalvageMaterials => super::entry::packet(0x4, SALVAGE_MATERIALS, &[]),
        // GWA2.au3: SellItem
        Command::SellItem { item, count, price } => {
            // 0 would sell the whole stack
            if count == 0 {
                return Err(Error::Failed("0 pieces cannot be sold".to_owned()));
            }
            numbers(Handler::Sell, &[count, item.0, price])
        }
        // GWA2.au3: BuyItem
        Command::BuyItem { ware, count, price } => {
            numbers(Handler::Buy, &[count, ware.0, price, 0])
        }
        // GWA2.au3: CraftItem
        Command::CraftItem {
            ware,
            price,
            ref materials,
        } => {
            if materials.is_empty() || materials.len() > MOST_STACKS {
                return Err(Error::Failed(format!(
                    "nothing can be crafted from {} stacks",
                    materials.len()
                )));
            }
            let mut slot = vec![price, ware.0, materials.len() as u32];
            slot.extend(materials.iter().map(|(stack, _)| stack.0));
            slot.extend(materials.iter().map(|(_, pieces)| *pieces));
            numbers(Handler::Craft, &slot)
        }
        // GWA2.au3: TraderRequest, SellItemToTrader
        Command::AskPrice { item, deal } => numbers(Handler::Ask(deal), &[item.0]),
        // GWA2.au3: TraderBuy, SellItemToTrader
        Command::AcceptPrice(deal) => numbers(Handler::Accept(deal), &[]),
        _ => {
            return Err(Error::Failed(format!(
                "{command:?} needs more than the command says"
            )));
        }
    })
}

impl Entry {
    /// [`Command::StartSalvage`], with the number of the salvage session as the game has it.
    // GWA2.au3: StartSalvageWithKit
    pub fn start_salvage(item: ItemId, kit: ItemId, session: u32) -> Self {
        let handler = super::entry::Handler::Trade(Handler::Salvage);
        Self::numbers(handler, &[item.0, kit.0, session])
    }
}

impl Hook {
    /// Lets the game note the answers of traders, if it does not do so yet.
    // GWA2_Assembly.au3: ModifyMemory with WriteDetour
    pub fn watch_trader(&self, game: &dyn CodeMemory) -> std::result::Result<(), InjectError> {
        let place = self.addresses.trade.trader_start.get()?;
        self.addresses.trade.trader_return.get()?;
        let ours = jump(place, self.handlers.trade.trader);
        let mut found = [0; TRADER_ORIGINAL.len()];
        game.read(place, &mut found)?;
        if found == ours {
            return Ok(());
        }
        // Checks for unknown code itself
        redirect(game, place, &TRADER_ORIGINAL, &ours)
    }

    /// The last answer of a trader. `None` if there is none for the last question.
    // GWA2.au3: GetTraderCostID, GetTraderCostValue
    pub fn quote(&self, memory: &dyn Memory) -> std::result::Result<Option<Quote>, MemoryError> {
        let places = Places::of(self.block);
        let number = memory.read_u32(places.quote_number)?;
        let item = memory.read_u32(places.quote_item)?;
        let price = memory.read_u32(places.quote_price)?;
        // The game writes them one after the other, and the number last
        let is_whole = number == memory.read_u32(places.quote_number)?;
        let is_there = is_whole && item != 0 && price != 0;
        Ok(is_there.then_some(Quote {
            number,
            item: ItemId(item),
            price,
        }))
    }
}
