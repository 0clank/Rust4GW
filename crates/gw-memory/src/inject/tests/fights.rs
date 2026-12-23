//! Lets a made-up game get messages about fights, through the functions that keep them.

use super::cpu::{Cpu, ESP};
use super::game::{BLOCK, FakeGame, SERVER, addresses};
use crate::inject::{FightHook, FightPacket, FightPackets, InjectError};
use crate::{Memory, MemoryError};

const STACK: u32 = 0x0010_0000;
const TOP: u32 = STACK + 0x800;
const PACKET: u32 = 0x0D00_0000;
/// The functions of the game, one behind the other.
const FUNCTIONS: u32 = 0x0049_0000;
// What leads to the table, by hand from Py4GW_Reforged_Native, stoc.cpp: GameServer, StoCHandlerArray, StoCHandler
const GAME_SERVER: u32 = 0x0E00_0000;
const CODEC: u32 = 0x0E10_0000;
const TABLE: u32 = 0x0E20_0000;
const CLOCK: u32 = 0x7FFE_0008;

const KINDS: [u32; 6] = [0x9F, 0xA0, 0xA2, 0xA3, 0xA1, 0xA4];

/// Of the function for this kind of message.
fn place(header: u32) -> u32 {
    TABLE + header * 12 + 8
}

fn original(index: usize) -> u32 {
    FUNCTIONS + 0x20 * index as u32
}

fn game() -> FakeGame {
    let game = FakeGame::new();
    game.add(STACK, &[0x11; 0x1000]);
    game.add(PACKET, &[0; 0x40]);
    // `push ebp`, `mov ebp,esp`, `sub esp,0x10`
    let mut functions = [0x90; 0x100];
    for index in 0..6 {
        let start = 0x20 * index;
        functions[start..start + 6].copy_from_slice(&[0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x10]);
    }
    game.add(FUNCTIONS, &functions);
    game.add(SERVER, &GAME_SERVER.to_le_bytes());
    game.add(GAME_SERVER, &[0; 0x10]);
    game.set(GAME_SERVER + 8, CODEC);
    game.add(CODEC, &[0; 0x3C]);
    // Buffer, capacity and size
    game.set(CODEC + 0x2C, TABLE);
    game.set(CODEC + 0x30, 0x200);
    game.set(CODEC + 0x34, 0x1E8);
    game.add(TABLE, &[0x22; 0x1E8 * 12]);
    for (index, header) in KINDS.into_iter().enumerate() {
        game.set(place(header), original(index));
    }
    game.add(CLOCK, &[0; 4]);
    game
}

fn install(game: &FakeGame) -> Result<FightHook, InjectError> {
    FightHook::install(game, &addresses().server)
}

/// The game gets this message and calls the function in its table. Gives how the function of the game finds everything.
fn get(game: &FakeGame, header: u32, values: &[u32]) -> Cpu {
    game.set(PACKET, header);
    for (index, value) in values.iter().enumerate() {
        game.set(PACKET + 4 + 4 * index as u32, *value);
    }
    game.set(TOP, 0x0040_1234);
    game.set(TOP + 4, PACKET);
    let mut cpu = Cpu {
        registers: [1, 2, 3, 4, TOP, 6, 7, 8],
        flags: 0x246,
        ip: game.number(place(header)),
        loaded: Vec::new(),
        calls: Vec::new(),
    };
    let index = KINDS.iter().position(|kind| *kind == header).unwrap();
    cpu.run(game, original(index), |_| {});
    cpu
}

#[test]
fn each_message_is_kept_and_the_game_notices_nothing() {
    let game = game();
    let hook = install(&game).unwrap();
    let hit = [16, 0x33, 0x51, (-0.1_f32).to_bits()];
    let effect = [
        100.0_f32.to_bits(),
        (-200.0_f32).to_bits(),
        0,
        0x33,
        77,
        5,
        6,
    ];
    let arrow = [
        0x51,
        300.0_f32.to_bits(),
        400.0_f32.to_bits(),
        0,
        9,
        143,
        1,
        1,
    ];
    let sent: [(u32, &[u32]); 6] = [
        (0xA3, &hit),
        // Has only three values. What lies behind them is not a part of it
        (0x9F, &[35, 0x33, 0, 99]),
        (0xA0, &[4, 0x33, 0x51, 7]),
        (0xA2, &[63, 0x33, 2.0_f32.to_bits(), 99]),
        (0xA1, &effect),
        (0xA4, &arrow),
    ];
    // The clock turns over between the second and the third. 10_000 steps are a millisecond
    let clocks = [
        0xFFFF_0000,
        0xFFFF_FFFF,
        0x0000_2710,
        0x0001_86A0,
        0x0001_86A0,
        0x0002_49F0,
    ];
    for ((header, values), clock) in sent.into_iter().zip(clocks) {
        game.set(CLOCK, clock);
        let cpu = get(&game, header, values);
        assert_eq!(cpu.registers, [1, 2, 3, 4, TOP, 6, 7, 8]);
        assert_eq!(cpu.registers[ESP], TOP);
        assert_eq!(cpu.flags, 0x246);
        assert_eq!(game.number(TOP), 0x0040_1234);
        assert_eq!(game.number(TOP + 4), PACKET);
    }
    // 200_000
    game.set(CLOCK, 0x0003_0D40);
    let found = hook.read(&game, Some(0)).unwrap();
    let packet = |header, sent: &[u32], ago| {
        let mut values = [0; 8];
        values[..sent.len()].copy_from_slice(sent);
        FightPacket {
            header,
            values,
            ago,
        }
    };
    let expected = [
        // (200_000 + 65_536) / 10_000
        packet(0xA3, &hit, 26),
        packet(0x9F, &[35, 0x33, 0], 20),
        packet(0xA0, &[4, 0x33, 0x51, 7], 19),
        packet(0xA2, &[63, 0x33, 2.0_f32.to_bits()], 10),
        packet(0xA1, &effect, 10),
        // (200_000 - 150_000) / 10_000
        packet(0xA4, &arrow, 5),
    ];
    assert_eq!((found.count, found.missed), (6, 0));
    assert_eq!(found.packets, expected);
    // Only what is new
    let found = hook.read(&game, Some(5)).unwrap();
    assert_eq!(found.packets, expected[5..]);
    assert_eq!(hook.read(&game, Some(6)).unwrap().packets, []);
    let begin = hook.read(&game, None).unwrap();
    assert_eq!((begin.count, begin.packets.len()), (6, 0));
}

#[test]
fn what_nobody_has_asked_for_in_time_is_counted_as_missed() {
    let game = game();
    let hook = install(&game).unwrap();
    for number in 0..2050 {
        get(&game, 0x9F, &[8, number, 1]);
    }
    let FightPackets {
        count,
        missed,
        packets,
    } = hook.read(&game, Some(0)).unwrap();
    // 2048 have room. The game could be writing over the oldest one just now
    assert_eq!((count, missed, packets.len()), (2050, 3, 2047));
    assert_eq!(packets[0].values[1], 3);
    assert_eq!(packets[2046].values[1], 2049);
}

#[test]
fn another_program_finds_the_functions_without_changing_anything() {
    let game = game();
    let server = addresses().server;
    let find = || FightHook::find(&game, &server);
    assert!(find().unwrap().is_none());
    install(&game).unwrap();
    get(&game, 0x9F, &[1, 2, 3]);
    let writes = game.writes.lock().unwrap().len();
    let count = |hook: FightHook| hook.read(&game, None).unwrap().count;
    assert_eq!(count(find().unwrap().unwrap()), 1);
    assert_eq!(count(install(&game).unwrap()), 1);
    assert_eq!(game.writes.lock().unwrap().len(), writes);
    assert_eq!(game.allocated.lock().unwrap().len(), 1);
    // Another version of this program
    game.set(BLOCK + 8, 99);
    assert!(matches!(install(&game), Err(InjectError::OtherVersion)));
    game.set(BLOCK + 8, 2);
    // Another program has put its own function there
    game.set(place(0xA0), original(1));
    assert!(find().unwrap().is_none());
}

#[test]
fn a_table_or_function_that_is_not_as_expected_is_left_alone() {
    let refused = |change: fn(&FakeGame)| {
        let game = game();
        change(&game);
        let table = game.bytes(TABLE, 0x1E8 * 12);
        let error = install(&game).unwrap_err();
        assert_eq!(game.bytes(TABLE, 0x1E8 * 12), table);
        assert_eq!(game.allocated.lock().unwrap().len(), 0);
        error
    };
    // An update of the game has one kind more
    let error = refused(|game| game.set(CODEC + 0x34, 0x1E9));
    assert_eq!(error, InjectError::UnknownTable { size: 0x1E9 });
    // The last one that is needed begins with a jump
    let error = refused(|game| game.memory.write(original(3), &[0xE9]).unwrap());
    assert!(
        matches!(error, InjectError::UnknownFunction { address, .. } if address == original(3))
    );
    // Not connected yet
    let error = refused(|game| game.set(SERVER, 0));
    assert!(matches!(error, InjectError::Memory(_)), "{error:?}");
    let missing = MemoryError::PatternNotFound("ServerMessages".to_owned());
    let error = FightHook::install(&game(), &Err(missing.clone()).into());
    assert_eq!(error.unwrap_err(), InjectError::Memory(missing));
}

/// Hits must not be lost because of projectiles.
#[test]
fn a_kind_that_is_not_needed_and_looks_different_is_left_out() {
    let game = game();
    game.memory.write(original(5), &[0xE9]).unwrap();
    install(&game).unwrap();
    assert_eq!(game.number(place(0xA4)), original(5));
    let hook = FightHook::find(&game, &addresses().server);
    let hook = hook.unwrap().unwrap();
    get(&game, 0xA1, &[1, 2, 3, 4, 5, 6, 7]);
    get(&game, 0xA3, &[16, 1, 2, 3]);
    assert_eq!(hook.read(&game, None).unwrap().count, 2);
}

/// All or nothing, so that no fight is recorded by half.
#[test]
fn a_lost_change_takes_back_the_ones_before_it() {
    let mut game = game();
    game.lose = Some(place(0xA2)..place(0xA2) + 4);
    assert!(install(&game).is_err());
    for (index, header) in KINDS.into_iter().enumerate() {
        assert_eq!(game.number(place(header)), original(index));
    }
}
