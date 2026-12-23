//! Lets a made-up game write lines into its chat, through the hook that counts whispers.

use super::cpu::{Cpu, EBP, ESP};
use super::game::{BLOCK, CHAT_LOG, FakeGame, addresses};
use crate::inject::{InjectError, WhisperHook};
use crate::{Memory, MemoryError};

const STACK: u32 = 0x0010_0000;
const TOP: u32 = STACK + 0x800;
/// The frame of the caller, for a function that has made none of its own yet.
const FRAME: u32 = STACK + 0x900;
const TEXT: u32 = 0x0D00_0000;
/// `push ebp`, `mov ebp,esp`, `sub esp,0x10`
const WITH_FRAME: [u8; 6] = [0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x10];
/// `push ebx`, `push esi`, `push edi`, `mov ebx,ecx`
const WITHOUT_FRAME: [u8; 5] = [0x53, 0x56, 0x57, 0x8B, 0xD9];

// GWA2_Assembly_Chatlog.au3: GetChannelName
const WHISPER: u32 = 14;
const TRADE: u32 = 12;

fn game(begin: &[u8]) -> FakeGame {
    let game = FakeGame::new();
    game.add(STACK, &[0x11; 0x1000]);
    game.add(TEXT, &[0; 0x1000]);
    let mut code = begin.to_vec();
    code.resize(0x40, 0x90);
    game.add(CHAT_LOG, &code);
    game
}

fn install(game: &FakeGame) -> Result<WhisperHook, InjectError> {
    WhisperHook::install(game, &addresses().chat_log)
}

/// The game writes this line. Both ways to its arguments lead to the same ones. Gives what the function goes on with.
fn write(game: &FakeGame, begin: &[u8], text: u32, channel: u32) -> Cpu {
    for at in [TOP + 4, FRAME + 8] {
        game.set(at, text);
        game.set(at + 4, channel);
    }
    let mut cpu = Cpu {
        registers: [1, 2, 3, 4, TOP, FRAME, 7, 8],
        flags: 0x246,
        ip: CHAT_LOG,
        loaded: Vec::new(),
        calls: Vec::new(),
    };
    cpu.run(game, CHAT_LOG + begin.len() as u32, |_| {});
    cpu
}

fn put_text(game: &FakeGame, text: &str) {
    let units = text.encode_utf16().chain([0]);
    let bytes: Vec<u8> = units.flat_map(u16::to_le_bytes).collect();
    game.memory.write(TEXT, &bytes).unwrap();
}

#[test]
fn only_whispers_are_counted_and_the_game_notices_nothing() {
    for begin in [&WITH_FRAME[..], &WITHOUT_FRAME] {
        // GWA2_Assembly_Chatlog.au3: ChatLogPollCallback. The separator is U+0108
        let whisper = "\u{76B}\u{107}Some One\u{108}\u{107}hello";
        let long = format!("{}\u{108}", "a".repeat(256));
        let game = game(begin);
        let hook = install(&game).unwrap();
        let mut unhooked = None;
        for (text, channel, count) in [
            (whisper, WHISPER, 1),
            (whisper, TRADE, 1),
            // The name of an area
            ("\u{8102}\u{1234}", WHISPER, 1),
            ("", WHISPER, 1),
            // Further than the original looks
            (&*long, WHISPER, 1),
            (whisper, WHISPER, 2),
        ] {
            put_text(&game, text);
            let after = write(&game, begin, TEXT, channel);
            assert_eq!(hook.count(&game), Ok(count), "{text:?}");
            // Always as after its own first instructions
            let expected = unhooked.get_or_insert(after.registers);
            assert_eq!(after.registers, *expected);
        }
        let frame = if begin == WITH_FRAME { TOP - 4 } else { FRAME };
        let registers = unhooked.unwrap();
        assert_eq!(registers[EBP], frame);
        let pushed = if begin == WITH_FRAME { 0x14 } else { 12 };
        assert_eq!(registers[ESP], TOP - pushed);
        // No line at all
        write(&game, begin, 0, WHISPER);
        assert_eq!(hook.count(&game), Ok(2));
    }
}

#[test]
fn nothing_of_a_whisper_is_kept() {
    let game = game(&WITH_FRAME);
    install(&game).unwrap();
    let block = || game.bytes(BLOCK, 0x1000);
    let mut expected = block();
    put_text(&game, "\u{107}Some One\u{108}secret");
    write(&game, &WITH_FRAME, TEXT, WHISPER);
    expected[0x800] = 1;
    assert_eq!(block(), expected);
}

#[test]
fn another_program_finds_the_hook_without_changing_anything() {
    let game = game(&WITH_FRAME);
    let chat_log = addresses().chat_log;
    let find = || WhisperHook::find(&game, &chat_log).unwrap();
    assert!(find().is_none());
    install(&game).unwrap();
    game.set(BLOCK + 0x800, 5);
    let writes = game.writes.lock().unwrap().len();
    assert_eq!(find().unwrap().count(&game), Ok(5));
    assert_eq!(install(&game).unwrap().count(&game), Ok(5));
    assert_eq!(game.writes.lock().unwrap().len(), writes);
    assert_eq!(game.allocated.lock().unwrap().len(), 1);
    // Another version of this program
    game.set(BLOCK + 8, 99);
    assert!(matches!(install(&game), Err(InjectError::OtherVersion)));
}

#[test]
fn a_function_that_begins_in_an_unknown_way_is_left_alone() {
    // `int3` between two functions, and the jump of another program
    let padding = [0xCC, 0x55, 0x8B, 0xEC, 0x51];
    let jump = [0xE9, 0x10, 0x00, 0x00, 0x00];
    for begin in [padding, jump] {
        let game = game(&begin);
        let error = install(&game).unwrap_err();
        assert!(
            matches!(error, InjectError::UnknownFunction { address, .. } if address == CHAT_LOG)
        );
        assert_eq!(game.bytes(CHAT_LOG, 5), begin);
        assert_eq!(game.allocated.lock().unwrap().len(), 0);
    }
    let missing = MemoryError::PatternNotFound("ChatLog".to_owned());
    let error = WhisperHook::install(&game(&WITH_FRAME), &Err(missing.clone()).into());
    assert_eq!(error.unwrap_err(), InjectError::Memory(missing));
}
