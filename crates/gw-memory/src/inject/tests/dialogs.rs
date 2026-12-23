//! Lets a made-up game send messages to its interface, through the hook that listens to them.

use super::cpu::{Call, Cpu, ESP};
use super::game::{ADDRESSES, BLOCK, FakeGame, addresses};
use crate::Memory;
use crate::inject::{
    DialogAddresses, DialogHook, DialogMessage, DialogPart, DialogText, EncodedName, InjectError,
    ShopMessage,
};

const FUNCTION: u32 = ADDRESSES.ui_message;
const STACK: u32 = 0x0010_0000;
const TOP: u32 = STACK + 0x800;
const STRUCTURE: u32 = 0x0D00_0000;
const ENCODED: u32 = 0x0D00_0100;
const READABLE: u32 = 0x0D00_2000;
/// `push ebp`, `mov ebp,esp`, `sub esp,0x10`: six bytes, and the jump needs five.
const PROLOGUE: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x10];

// Utils-DialogCapture.au3: UI_MESSAGE_DIALOG_BUTTON, UI_MESSAGE_DIALOG_BODY
const BUTTON: u32 = 0x1000_00A3;
const BODY: u32 = 0x1000_00A6;

fn game() -> FakeGame {
    let game = FakeGame::new();
    game.add(STACK, &[0x11; 0x1000]);
    game.add(STRUCTURE, &[0; 0x4000]);
    let mut code = PROLOGUE.to_vec();
    code.resize(0x40, 0x90);
    game.add(FUNCTION, &code);
    game
}

fn write_text(game: &FakeGame, at: u32, text: &str) {
    let units = text.encode_utf16().chain([0]);
    let bytes: Vec<u8> = units.flat_map(u16::to_le_bytes).collect();
    game.memory.write(at, &bytes).unwrap();
}

/// Runs code until it comes to `end`, and checks that the caller notices nothing.
fn run(game: &FakeGame, from: u32, end: u32) -> Vec<Call> {
    let before = Cpu {
        registers: [1, 2, 3, 4, TOP, 6, 7, 8],
        flags: 0x246,
        ip: from,
        loaded: Vec::new(),
        calls: Vec::new(),
    };
    let mut after = before.clone();
    after.run(game, end, |_| {});
    assert_eq!(after.registers[ESP], TOP);
    assert_eq!(
        (&after.registers[3..], after.flags),
        (&before.registers[3..], before.flags)
    );
    assert_eq!(after.registers, before.registers);
    after.calls
}

/// The game sends a message with a structure of three fields. Ends where the instructions of the game would go on.
fn send(game: &FakeGame, message: u32, fields: [u32; 3]) -> Vec<Call> {
    for (offset, value) in (0..).step_by(4).zip(fields) {
        game.set(STRUCTURE + offset, value);
    }
    game.set(TOP, 0x0060_0000);
    game.set(TOP + 4, message);
    game.set(TOP + 8, STRUCTURE);
    run(game, FUNCTION, replaced_code(game))
}

/// Where the hook runs the instructions of the game that it replaced: right before its jump back.
fn replaced_code(game: &FakeGame) -> u32 {
    let code = game.bytes(BLOCK + 0x40, 0x200);
    let popad_popfd = [0x61, 0x9D];
    let mut wanted = popad_popfd.to_vec();
    wanted.extend(PROLOGUE);
    let at = code.windows(wanted.len()).position(|bytes| bytes == wanted);
    BLOCK + 0x40 + at.expect("the instructions of the game") as u32 + 2
}

/// The game gives the readable text, as it was asked to by this call.
fn give_text(game: &FakeGame, call: &Call, text: &str) {
    write_text(game, READABLE, text);
    let [_, callback, slot, ..] = call.stack;
    game.set(TOP - 4, 0x0060_0000);
    game.set(TOP, slot);
    game.set(TOP + 4, READABLE);
    let mut cpu = Cpu {
        registers: [1, 2, 3, 4, TOP - 4, 6, 7, 8],
        flags: 0x246,
        ip: callback,
        loaded: Vec::new(),
        calls: Vec::new(),
    };
    cpu.run(game, 0x0060_0000, |_| {});
    // `cdecl`: these belong to the caller
    assert_eq!(cpu.registers[3..], [4, TOP, 6, 7, 8]);
}

fn install(game: &FakeGame) -> DialogHook {
    DialogHook::install(game, &addresses().dialogs).unwrap()
}

fn option(id: u32, text: &str) -> DialogMessage {
    DialogMessage {
        what: DialogPart::Option { id },
        text: DialogText::Known(text.into()),
    }
}

#[test]
fn a_window_and_its_options_are_read_with_their_texts() {
    let game = game();
    let hook = install(&game);
    assert_eq!(hook.read(&game).unwrap().count, 0);

    write_text(&game, ENCODED, "body");
    let calls = send(&game, BODY, [7, 0x51, ENCODED]);
    // void ValidateAsyncDecodeStr(encoded text, callback, parameter)
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].function, ADDRESSES.decode);
    let copy = calls[0].stack[0];
    assert_eq!(game.bytes(copy, 10), game.bytes(ENCODED, 10));
    assert_eq!(
        hook.read(&game).unwrap().last,
        [DialogMessage {
            what: DialogPart::Opened { agent: 0x51 },
            text: DialogText::Pending
        }]
    );
    give_text(&game, &calls[0], "Will you help?");

    write_text(&game, ENCODED, "button");
    let calls = send(&game, BUTTON, [0, ENCODED, 0x0083_3E01]);
    give_text(&game, &calls[0], "Gewiß!");

    let read = hook.read(&game).unwrap();
    assert_eq!(read.count, 2);
    let body = DialogMessage {
        what: DialogPart::Opened { agent: 0x51 },
        text: DialogText::Known("Will you help?".into()),
    };
    assert_eq!(read.last, [body, option(0x0083_3E01, "Gewiß!")]);

    // The structure of a window that closes has no text
    assert_eq!(send(&game, BODY, [7, 0x51, 0]), []);
    let read = hook.read(&game).unwrap();
    assert_eq!(read.count, 3);
    assert_eq!(read.last.len(), 1);
    assert_eq!(read.last[0].what, DialogPart::Closed);
}

#[test]
fn other_messages_are_left_alone() {
    let game = game();
    let hook = install(&game);
    assert_eq!(send(&game, 0x1000_00A4, [1, ENCODED, 3]), []);
    // Many messages have a number instead of a structure, and it can be 0
    game.set(TOP + 4, BUTTON);
    game.set(TOP + 8, 0);
    assert_eq!(run(&game, FUNCTION, replaced_code(&game)), []);
    assert_eq!(hook.read(&game).unwrap().count, 0);
}

#[test]
fn a_text_that_is_too_long_is_not_given_to_the_game() {
    let game = game();
    let hook = install(&game);
    write_text(&game, ENCODED, &"x".repeat(249));
    assert_eq!(send(&game, BUTTON, [0, ENCODED, 1]).len(), 1);
    write_text(&game, ENCODED, &"x".repeat(250));
    assert_eq!(send(&game, BUTTON, [0, ENCODED, 2]), []);
    let last = hook.read(&game).unwrap().last;
    assert_eq!(last[1].what, DialogPart::Option { id: 2 });
    assert_eq!(last[1].text, DialogText::Unknown);
}

#[test]
fn a_very_long_readable_text_is_cut_at_the_end_of_its_place() {
    let game = game();
    let hook = install(&game);
    write_text(&game, ENCODED, "a");
    let calls = send(&game, BUTTON, [0, ENCODED, 1]);
    give_text(&game, &calls[0], &"y".repeat(3000));
    let last = hook.read(&game).unwrap().last;
    assert_eq!(last, [option(1, &"y".repeat(1700))]);
    // The next slot is still empty
    assert_eq!(game.number(BLOCK + 0x2000), 0);
}

#[test]
fn after_64_messages_the_oldest_are_forgotten() {
    let game = game();
    let hook = install(&game);
    for id in 0..70 {
        send(&game, BUTTON, [0, 0, id]);
    }
    let read = hook.read(&game).unwrap();
    assert_eq!((read.count, read.last.len()), (70, 64));
    assert_eq!(read.last[0].what, DialogPart::Option { id: 6 });
    assert_eq!(read.last[63].what, DialogPart::Option { id: 69 });
}

#[test]
fn the_replaced_instructions_run_and_the_game_goes_on_behind_them() {
    let game = game();
    install(&game);
    let code = replaced_code(&game);
    let mut end = game.bytes(code + 6, 5);
    assert_eq!(end.remove(0), 0xE9);
    let distance = u32::from_le_bytes(end.try_into().unwrap());
    assert_eq!((code + 11).wrapping_add(distance), FUNCTION + 6);
    // No half instruction is left behind the jump
    assert_eq!(game.bytes(FUNCTION, 7)[5..], [0x90, 0x90]);
}

#[test]
fn a_restarted_program_uses_the_hook_that_is_there() {
    let game = game();
    install(&game);
    send(&game, BUTTON, [0, 0, 9]);
    let hook = install(&game);
    assert_eq!(hook.read(&game).unwrap().count, 1);
    assert_eq!(game.allocated.lock().unwrap().len(), 1);

    // Its code is not what this version would put there
    game.set(BLOCK + 0x48, 0);
    let error = DialogHook::install(&game, &addresses().dialogs).unwrap_err();
    assert_eq!(error, InjectError::OtherVersion);
}

#[test]
fn a_jump_of_another_program_is_kept() {
    let game = game();
    // To 0x0070_0000
    let distance = 0x0070_0000 - (FUNCTION + 5);
    let mut other = vec![0xE9];
    other.extend(distance.to_le_bytes());
    game.memory.write(FUNCTION, &other).unwrap();
    let hook = install(&game);

    game.set(TOP + 4, BUTTON);
    game.set(TOP + 8, STRUCTURE);
    run(&game, FUNCTION, 0x0070_0000);
    assert_eq!(hook.read(&game).unwrap().count, 1);
    install(&game);
    assert_eq!(game.allocated.lock().unwrap().len(), 1);
}

#[test]
fn an_unknown_begin_of_the_function_is_left_as_it_is() {
    let game = game();
    // `call` works only where it is
    game.memory
        .write(FUNCTION, &[0x55, 0xE8, 1, 2, 3, 4])
        .unwrap();
    let error = DialogHook::install(&game, &addresses().dialogs).unwrap_err();
    assert!(matches!(error, InjectError::UnknownFunction { .. }));
    assert_eq!(game.bytes(FUNCTION, 2), [0x55, 0xE8]);
    assert!(game.allocated.lock().unwrap().is_empty());
}

#[test]
fn without_the_function_for_texts_the_options_are_still_read() {
    let game = game();
    let missing = crate::MemoryError::Other("not found".into());
    let hook = DialogHook::install(
        &game,
        &DialogAddresses {
            validate_async_decode_str: Err(missing).into(),
            ..addresses().dialogs
        },
    )
    .unwrap();
    write_text(&game, ENCODED, "a");
    assert_eq!(send(&game, BUTTON, [0, ENCODED, 5]), []);
    let last = hook.read(&game).unwrap().last;
    assert_eq!(last[0].what, DialogPart::Option { id: 5 });
    assert_eq!(last[0].text, DialogText::Unknown);
}

/// The user clicks an answer. The message has its number where others have a structure.
fn click(game: &FakeGame, id: u32) {
    // Utils-DialogCapture.au3: UI_MESSAGE_SEND_DIALOG
    game.set(TOP + 4, 0x3000_0016);
    game.set(TOP + 8, id);
    assert_eq!(run(game, FUNCTION, replaced_code(game)), []);
}

#[test]
fn the_answers_of_the_user_are_noted_apart_from_the_window() {
    let game = game();
    let hook = install(&game);
    assert_eq!(hook.answers(&game).unwrap().count, 0);
    send(&game, BUTTON, [0, 0, 0x84]);
    // 0 is a number like any other
    for id in [0x0083_3E01, 0, 0x84] {
        click(&game, id);
    }
    let answers = hook.answers(&game).unwrap();
    assert_eq!(answers.count, 3);
    assert_eq!(answers.last, [0x0083_3E01, 0, 0x84]);
    // What is offered is still there
    let read = hook.read(&game).unwrap();
    assert_eq!((read.count, read.last.len()), (1, 1));

    for id in 100..120 {
        click(&game, id);
    }
    let answers = hook.answers(&game).unwrap();
    assert_eq!(answers.count, 23);
    assert_eq!(answers.last, (104..120).collect::<Vec<_>>());
    assert_eq!(hook.read(&game).unwrap().count, 1);
}

/// A message that has nothing to do with dialogs.
fn send_other(game: &FakeGame) -> Vec<Call> {
    send(game, 0x1000_00A4, [1, 2, 3])
}

#[test]
fn a_name_is_asked_for_at_the_next_message_and_only_once() {
    let game = game();
    let hook = install(&game);
    write_text(&game, ENCODED, "code");
    let name = EncodedName::read(&game, ENCODED).unwrap().unwrap();
    let asked = hook.ask(&game, &name).unwrap().unwrap();
    // The game has not taken the first one yet
    assert_eq!(hook.ask(&game, &name).unwrap(), None);
    assert_eq!(
        hook.answer(&game, &name, asked).unwrap(),
        DialogText::Pending
    );

    let calls = send_other(&game);
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].function, ADDRESSES.decode);
    assert_eq!(game.bytes(calls[0].stack[0], 10), game.bytes(ENCODED, 10));
    assert_eq!(send_other(&game), []);
    give_text(&game, &calls[0], "Hai Jii");
    let known = DialogText::Known("Hai Jii".into());
    assert_eq!(hook.answer(&game, &name, asked).unwrap(), known);
    // It is no message about a dialog
    assert_eq!(hook.read(&game).unwrap().count, 0);
}

#[test]
fn a_name_and_a_dialog_can_come_with_the_same_message() {
    let game = game();
    let hook = install(&game);
    write_text(&game, ENCODED, "code");
    let name = EncodedName::read(&game, ENCODED).unwrap().unwrap();
    let asked = hook.ask(&game, &name).unwrap().unwrap();
    write_text(&game, ENCODED, "body");
    let calls = send(&game, BODY, [7, 0x51, ENCODED]);
    assert_eq!(calls.len(), 2);
    give_text(&game, &calls[1], "Hello");
    give_text(&game, &calls[0], "Hai Jii");
    let text = DialogText::Known("Hello".into());
    assert_eq!(hook.read(&game).unwrap().last[0].text, text);
    let text = DialogText::Known("Hai Jii".into());
    assert_eq!(hook.answer(&game, &name, asked).unwrap(), text);
}

#[test]
fn names_that_the_game_never_answers_do_not_block_the_others() {
    let game = game();
    let hook = install(&game);
    let mut first = None;
    for number in 0..16 {
        write_text(&game, ENCODED, &format!("name {number}"));
        let name = EncodedName::read(&game, ENCODED).unwrap().unwrap();
        let asked = hook.ask(&game, &name).unwrap().unwrap();
        let calls = send_other(&game);
        first.get_or_insert((name, asked, calls));
    }
    write_text(&game, ENCODED, "one more");
    let name = EncodedName::read(&game, ENCODED).unwrap().unwrap();
    assert_eq!(hook.ask(&game, &name).unwrap(), None);
    // The first answer comes at last, and its place is free for another name
    let (old, asked, calls) = first.unwrap();
    give_text(&game, &calls[0], "Zero");
    assert_eq!(hook.ask(&game, &name).unwrap(), Some(asked));
    let text = hook.answer(&game, &old, asked).unwrap();
    assert_eq!(text, DialogText::Unknown);
}

#[test]
fn nothing_is_asked_without_a_whole_name_or_the_function_for_texts() {
    let game = game();
    write_text(&game, ENCODED, "");
    assert_eq!(EncodedName::read(&game, ENCODED).unwrap(), None);
    write_text(&game, ENCODED, &"x".repeat(250));
    assert_eq!(EncodedName::read(&game, ENCODED).unwrap(), None);
    write_text(&game, ENCODED, &"x".repeat(249));
    let name = EncodedName::read(&game, ENCODED).unwrap().unwrap();
    let addresses = DialogAddresses {
        validate_async_decode_str: Err(crate::MemoryError::Other("not found".into())).into(),
        ..addresses().dialogs
    };
    let hook = DialogHook::install(&game, &addresses).unwrap();
    assert_eq!(hook.ask(&game, &name).unwrap(), None);
}

#[test]
fn shops_and_prices_are_noted_apart_from_the_dialogs() {
    let game = game();
    let hook = install(&game);
    // include/GW/context/ui.h of Py4GW_Reforged_Native: TransactionType::TraderBuy, then the agent as the third field
    assert_eq!(send(&game, 0x1000_00B5, [0xC, 1, 0x51]), []);
    let first = hook.shops(&game, 0).unwrap();
    let opened = ShopMessage::Opened {
        agent: 0x51,
        kind: 0xC,
    };
    assert_eq!((first.count, first.last), (1, vec![opened]));
    // 25 wares
    send(&game, 0x1000_00B9, [0xC, 25, STRUCTURE]);
    let wares = hook.shops(&game, 1).unwrap();
    let told = ShopMessage::Wares {
        count: 25,
        kind: 0xC,
    };
    assert_eq!(wares.last, [told]);
    for price in 0..70 {
        send(&game, 0x1000_00BD, [9, price, 0]);
    }
    let price = |price| ShopMessage::Price { item: 9, price };
    let all = hook.shops(&game, 2).unwrap();
    assert_eq!((all.count, all.last.len()), (72, 64));
    assert_eq!(all.last[0], price(6));
    let last = hook.shops(&game, 71).unwrap();
    assert_eq!(last.last, [price(69)]);
    assert_eq!(hook.shops(&game, 72).unwrap().last, []);
    assert_eq!(hook.read(&game).unwrap().count, 0);
}
