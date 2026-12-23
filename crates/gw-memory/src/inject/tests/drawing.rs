//! The hook that stops the drawing.

use super::cpu::{Cpu, ESP};
use super::game::{DRAWING_START, DRAWING_UNCHANGED, FakeGame, STOP_DRAWING};
use crate::inject::InjectError;

const STACK: u32 = 0x0010_0000;
const ZERO: u32 = 1 << 6;

fn code(game: &FakeGame) -> Vec<u8> {
    game.bytes(DRAWING_START, DRAWING_UNCHANGED.len())
}

/// Runs what the game does at this place. Whether its comparison came out as equal.
fn compares_equal(game: &FakeGame) -> bool {
    let registers = [1, 2, 3, 4, STACK, 6, 7, 8];
    let mut cpu = Cpu {
        registers,
        flags: 0,
        ip: DRAWING_START,
        loaded: Vec::new(),
        calls: Vec::new(),
    };
    cpu.run(game, DRAWING_START + 0xA, |_| {});
    let mut expected = registers;
    expected[ESP] += 4;
    assert_eq!(cpu.registers, expected);
    cpu.flags & ZERO != 0
}

#[test]
fn drawing_can_be_stopped_and_goes_on_again_also_after_a_restart() {
    let game = FakeGame::new();
    game.add(STACK, &[0; 0x10]);
    let hook = game.install().unwrap();
    // It draws already, so nothing is to be done
    hook.draw(&game, true).unwrap();
    assert_eq!(code(&game), DRAWING_UNCHANGED);

    hook.draw(&game, false).unwrap();
    assert_eq!(game.number(STOP_DRAWING), 1);
    assert!(compares_equal(&game));

    // Another start of this program finds the hook
    let again = game.install().unwrap();
    again.draw(&game, true).unwrap();
    assert_eq!(game.number(STOP_DRAWING), 0);
    assert!(!compares_equal(&game));
    again.draw(&game, false).unwrap();
    assert!(compares_equal(&game));
    // Only the jump differs, and what is behind it stays
    assert_eq!(code(&game)[5..], DRAWING_UNCHANGED[5..]);
}

#[test]
fn unknown_code_is_not_changed() {
    let game = FakeGame::new();
    let found = [0x83, 0xC4, 0x08, 0x83, 0x3D];
    game.memory.add(DRAWING_START, found);
    let hook = game.install().unwrap();
    let address = DRAWING_START;
    assert_eq!(
        hook.draw(&game, false),
        Err(InjectError::UnknownCode { address, found })
    );
    assert_eq!(game.bytes(DRAWING_START, 5), found);
}
