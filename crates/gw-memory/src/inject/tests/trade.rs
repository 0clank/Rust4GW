//! The commands for merchants, traders and salvage, and the hook of the trader.

use gw_core::{AgentId, Command, Deal, ItemId, Quote};
use std::sync::atomic::Ordering;

use super::cpu::{Cpu, EBP, ESP};
use super::game::{
    ADDRESSES, FakeGame, MAIN_START, QUEUE, QUOTE_ITEM, QUOTE_NUMBER, QUOTE_PRICE, TRADER_START,
    TRADER_UNCHANGED, addresses, entry,
};
use crate::MemoryError;
use crate::inject::{Entry, Hook, InjectError};

const STACK: u32 = 0x0010_0000;
const TOP: u32 = STACK + 0x800;
/// What the game points to with `ebx` when a trader answers, and with `ebx+28`.
const ANSWER: u32 = 0x00E0_0000;
const VALUES: u32 = 0x00E0_0100;

const ITEM: ItemId = ItemId(0x77);
const KIT: ItemId = ItemId(0x88);

fn game() -> FakeGame {
    let game = FakeGame::new();
    game.add(STACK, &[0x11; 0x1000]);
    game.add(ANSWER, &[0; 0x200]);
    game.set(ANSWER + 0x28, VALUES);
    game
}

fn trader_code(game: &FakeGame) -> [u8; 5] {
    game.bytes(TRADER_START, 5).try_into().unwrap()
}

/// Lets the main loop take one command. Gives the function that was called and what is on the stack.
fn round(game: &FakeGame) -> (u32, [u32; 9], u32) {
    let before = Cpu {
        registers: [1, 2, 3, 4, TOP, 6, 7, 8],
        flags: 0x246,
        ip: MAIN_START,
        loaded: Vec::new(),
        calls: Vec::new(),
    };
    let mut cpu = before.clone();
    cpu.run(game, MAIN_START + 5, |_| {});
    // The arguments are off the stack again, and the game finds its registers as they were
    let mut registers = before.registers;
    registers[EBP] = TOP;
    assert_eq!(cpu.registers, registers);
    assert_eq!(cpu.flags, before.flags);
    let [call] = &cpu.calls[..] else {
        panic!("{:?}", cpu.calls);
    };
    (call.function, call.stack, call.ecx)
}

/// The trader answers with this item and price.
fn answer(game: &FakeGame, item: u32, price: u32) {
    game.set(VALUES, item);
    game.set(VALUES + 4, price);
    game.set(STACK + 0x90C, 0x5555);
    let mut cpu = Cpu {
        registers: [0xA0, 2, 3, ANSWER, TOP, STACK + 0x900, 7, 8],
        flags: 0,
        ip: TRADER_START,
        loaded: Vec::new(),
        calls: Vec::new(),
    };
    cpu.run(game, TRADER_START + 5, |_| {});
    // As `mov ebx,dword[ebp+C]` and `mov esi,eax` leave them
    let expected = [0xA0, 2, 3, 0x5555, TOP, STACK + 0x900, 0xA0, 8];
    assert_eq!(cpu.registers, expected);
    assert_eq!(cpu.registers[ESP], TOP);
}

fn send(game: &FakeGame, hook: &mut Hook, command: &Command) {
    hook.send(game, &entry(command)).unwrap();
}

#[test]
fn slots_for_merchants_traders_and_salvage() {
    let game = game();
    let mut hook = game.install().unwrap();
    let trade = hook.handlers.trade;
    let packet = hook.handlers.packet_send;
    // GWA2.au3: IdentifyItem, SalvageMaterials, SellItem, BuyItem, TraderRequest, SellItemToTrader, StartSalvageWithKit
    let entries: [(Entry, u32, &[u32]); 9] = [
        (
            entry(&Command::IdentifyItem {
                item: ITEM,
                kit: KIT,
            }),
            packet,
            &[0xC, 0x6C, 0x88, 0x77],
        ),
        (entry(&Command::SalvageMaterials), packet, &[0x4, 0x7A]),
        (
            entry(&Command::SellItem {
                item: ITEM,
                count: 3,
                price: 300,
            }),
            trade.sell,
            &[3, 0x77, 300],
        ),
        (
            entry(&Command::BuyItem {
                ware: ITEM,
                count: 2,
                price: 200,
            }),
            trade.buy,
            &[2, 0x77, 200],
        ),
        (ask(Deal::Buy), trade.ask_to_buy, &[0x77]),
        (ask(Deal::Sell), trade.ask_to_sell, &[0x77]),
        (
            entry(&Command::AcceptPrice(Deal::Buy)),
            trade.buy_from_trader,
            &[],
        ),
        (
            entry(&Command::AcceptPrice(Deal::Sell)),
            trade.sell_to_trader,
            &[],
        ),
        (
            Entry::start_salvage(ITEM, KIT, 9),
            trade.salvage,
            &[0x77, 0x88, 9],
        ),
    ];
    for (slot, (entry, handler, numbers)) in (0..).zip(entries) {
        hook.send(&game, &entry).unwrap();
        let at = QUEUE + 256 * slot;
        assert_eq!(game.number(at), handler);
        for (place, number) in (1..).zip(numbers) {
            assert_eq!(game.number(at + 4 * place), *number, "slot {slot}");
        }
    }
}

fn ask(deal: Deal) -> Entry {
    entry(&Command::AskPrice { item: ITEM, deal })
}

#[test]
fn a_command_that_would_do_something_else_is_an_error() {
    let new = |command: &Command| Entry::new(command, || Ok(AgentId(1)), |_| Ok(AgentId(1)));
    // The game takes 0 as all pieces
    let none = Command::SellItem {
        item: ITEM,
        count: 0,
        price: 0,
    };
    assert!(new(&none).is_err());
    // Without the number of the session
    let salvage = Command::StartSalvage {
        item: ITEM,
        kit: KIT,
    };
    assert!(new(&salvage).is_err());
}

#[test]
fn each_handler_gives_the_game_what_the_original_does() {
    let game = game();
    let mut hook = game.install().unwrap();
    let slot = |number: u32| QUEUE + 256 * number;

    let sell = Command::SellItem {
        item: ITEM,
        count: 3,
        price: 300,
    };
    send(&game, &mut hook, &sell);
    let (function, stack, _) = round(&game);
    assert_eq!(function, ADDRESSES.transaction);
    assert_eq!(stack, [0xB, 0, 1, slot(0) + 8, slot(0) + 4, 300, 0, 0, 0]);

    let buy = Command::BuyItem {
        ware: ITEM,
        count: 2,
        price: 200,
    };
    send(&game, &mut hook, &buy);
    let (function, stack, _) = round(&game);
    assert_eq!(function, ADDRESSES.transaction);
    assert_eq!(stack, [1, 200, 0, 0, 0, 0, 1, slot(1) + 8, slot(1) + 4]);

    // A question forgets the last answer
    game.set(QUOTE_ITEM, 5);
    game.set(QUOTE_PRICE, 6);
    hook.send(&game, &ask(Deal::Buy)).unwrap();
    let (function, stack, ecx) = round(&game);
    assert_eq!((function, ecx), (ADDRESSES.request_quote, 0));
    assert_eq!(stack[..8], [0xC, 0, 0, 0, 0, 0, 1, slot(2) + 4]);
    assert_eq!(hook.quote(&game).unwrap(), None);

    game.set(QUOTE_ITEM, 5);
    game.set(QUOTE_PRICE, 6);
    hook.send(&game, &ask(Deal::Sell)).unwrap();
    let (function, stack, _) = round(&game);
    assert_eq!(function, ADDRESSES.request_quote);
    assert_eq!(stack[..8], [0xD, 0, 0, 1, slot(3) + 4, 0, 0, 0]);
    assert_eq!(hook.quote(&game).unwrap(), None);

    // The answer is used once
    game.set(QUOTE_ITEM, 0x77);
    game.set(QUOTE_PRICE, 250);
    send(&game, &mut hook, &Command::AcceptPrice(Deal::Buy));
    let (function, stack, ecx) = round(&game);
    assert_eq!((function, ecx), (ADDRESSES.transaction, 0xC));
    assert_eq!(stack, [0xC, 250, 0, 0, 0, 0, 1, QUOTE_ITEM, 0]);
    assert_eq!(hook.quote(&game).unwrap(), None);

    game.set(QUOTE_ITEM, 0x77);
    game.set(QUOTE_PRICE, 250);
    send(&game, &mut hook, &Command::AcceptPrice(Deal::Sell));
    let (function, stack, ecx) = round(&game);
    assert_eq!((function, ecx), (ADDRESSES.transaction, 0xD));
    assert_eq!(stack, [0xD, 0, 1, QUOTE_ITEM, 0, 250, 0, 0, 0]);
    assert_eq!(hook.quote(&game).unwrap(), None);

    hook.send(&game, &Entry::start_salvage(ITEM, KIT, 9))
        .unwrap();
    let (function, stack, _) = round(&game);
    assert_eq!(function, ADDRESSES.salvage);
    assert_eq!(stack[..3], [9, 0x88, 0x77]);
    // The game also wants them here
    assert_eq!(game.number(ADDRESSES.salvage_global), 0x77);
    assert_eq!(game.number(ADDRESSES.salvage_global + 4), 0x88);
}

/// 3 is what the public headers of Py4GW call buying from a crafter.
#[test]
fn a_crafter_gets_the_gold_and_the_pieces_of_each_stack() {
    let game = game();
    let mut hook = game.install().unwrap();
    let craft = Command::CraftItem {
        ware: ITEM,
        price: 1_000,
        materials: vec![(ItemId(0x91), 50), (ItemId(0x92), 25), (ItemId(0x93), 12)],
    };
    send(&game, &mut hook, &craft);
    let (function, stack, _) = round(&game);
    assert_eq!(function, ADDRESSES.transaction);
    let [3, 1_000, 3, stacks, pieces, 0, 1, ware, 0] = stack else {
        panic!("{stack:?}");
    };
    let three = |at| [0, 4, 8].map(|place| game.number(at + place));
    assert_eq!(three(stacks), [0x91, 0x92, 0x93]);
    assert_eq!(three(pieces), [50, 25, 12]);
    assert_eq!(game.number(ware), ITEM.0);

    // Nothing may be written behind the slot
    for count in [0, 31] {
        let craft = Command::CraftItem {
            ware: ITEM,
            price: 20,
            materials: vec![(ItemId(0x91), 1); count],
        };
        let new = Entry::new(&craft, || Ok(AgentId(1)), |_| Ok(AgentId(1)));
        assert!(new.is_err(), "{count} stacks");
    }
}

#[test]
fn the_trader_hook_notes_each_answer_and_changes_nothing_else() {
    let game = game();
    let hook = game.install().unwrap();
    // Not before it is needed
    assert_eq!(trader_code(&game), TRADER_UNCHANGED);
    hook.watch_trader(&game).unwrap();
    let code = trader_code(&game);
    assert_eq!(code[0], 0xE9);
    assert_eq!(hook.quote(&game).unwrap(), None);

    answer(&game, 0x77, 250);
    let quote = |number, item, price| {
        Some(Quote {
            number,
            item: ItemId(item),
            price,
        })
    };
    assert_eq!(hook.quote(&game).unwrap(), quote(1, 0x77, 250));
    // The same answer again is a new one
    answer(&game, 0x77, 250);
    assert_eq!(hook.quote(&game).unwrap(), quote(2, 0x77, 250));
    game.set(QUOTE_NUMBER, 0x1FF);
    answer(&game, 0x78, 90);
    assert_eq!(hook.quote(&game).unwrap(), quote(0, 0x78, 90));
}

#[test]
fn the_trader_hook_is_written_once_also_after_a_restart() {
    let game = game();
    game.install().unwrap().watch_trader(&game).unwrap();
    let code = trader_code(&game);
    let writes = game.writes.lock().unwrap().len();
    let again = game.install().unwrap();
    again.watch_trader(&game).unwrap();
    assert_eq!(trader_code(&game), code);
    assert_eq!(game.writes.lock().unwrap().len(), writes);
    assert_eq!(game.stopped.load(Ordering::SeqCst), 0);
}

#[test]
fn unknown_code_at_the_trader_is_refused() {
    // One byte differs, and a jump of someone else
    for code in [[0x8B, 0x5D, 0x0C, 0x8B, 0xF1], [0xE9, 1, 2, 3, 4]] {
        let game = game();
        game.memory.add(TRADER_START, code);
        let hook = game.install().unwrap();
        let refused = hook.watch_trader(&game).unwrap_err();
        let address = TRADER_START;
        assert_eq!(
            refused,
            InjectError::UnknownCode {
                address,
                found: code
            }
        );
        assert_eq!(trader_code(&game), code);
    }
}

#[test]
fn the_trader_is_not_changed_under_a_thread_that_is_in_it() {
    let game = game();
    let hook = game.install().unwrap();
    let pauses = game.pauses.load(Ordering::SeqCst);
    *game.threads.lock().unwrap() = vec![vec![TRADER_START + 3], vec![TRADER_START]];
    hook.watch_trader(&game).unwrap();
    assert_eq!(game.pauses.load(Ordering::SeqCst) - pauses, 2);

    let game = self::game();
    let hook = game.install().unwrap();
    *game.threads.lock().unwrap() = vec![vec![TRADER_START + 3]; 100];
    assert_eq!(hook.watch_trader(&game).unwrap_err(), InjectError::Busy);
    assert_eq!(trader_code(&game), TRADER_UNCHANGED);
}

#[test]
fn a_change_by_half_is_undone() {
    let mut game = game();
    game.lose = Some(TRADER_START..TRADER_START + 1);
    let hook = game.install().unwrap();
    assert!(hook.watch_trader(&game).is_err());
    assert_eq!(trader_code(&game), TRADER_UNCHANGED);
    assert_eq!(game.stopped.load(Ordering::SeqCst), 0);
}

#[test]
fn a_missing_address_stops_only_what_needs_it() {
    let sell = entry(&Command::SellItem {
        item: ITEM,
        count: 1,
        price: 1,
    });
    let accept = entry(&Command::AcceptPrice(Deal::Sell));
    let salvage = Entry::start_salvage(ITEM, KIT, 9);
    let target = entry(&Command::ChangeTarget(AgentId(1)));
    let missing = || Err(MemoryError::PatternNotFound("Gone".to_owned())).into();
    type Change = fn(&mut crate::inject::TradeAddresses, crate::scan::Address);
    let cases: [(Change, [bool; 4]); 6] = [
        // Which of sell, ask, accept and salvage still work
        (|a, no| a.transaction = no, [false, true, false, true]),
        (|a, no| a.request_quote = no, [true, false, true, true]),
        (|a, no| a.trader_start = no, [true, false, false, true]),
        (|a, no| a.trader_return = no, [true, false, false, true]),
        (|a, no| a.salvage = no, [true, true, true, false]),
        (|a, no| a.salvage_global = no, [true, true, true, false]),
    ];
    for (number, (change, works)) in cases.into_iter().enumerate() {
        let game = game();
        let mut addresses = addresses();
        change(&mut addresses.trade, missing());
        assert_eq!(addresses.missing().len(), 1);
        let mut hook = Hook::install(&game, super::game::MODULE, &addresses).unwrap();
        let entries = [&sell, &ask(Deal::Sell), &accept, &salvage];
        for (entry, works) in entries.into_iter().zip(works) {
            let sent = hook.send(&game, entry);
            assert_eq!(sent.is_ok(), works, "case {number}: {entry:?}");
        }
        hook.send(&game, &target).unwrap();
    }
}
