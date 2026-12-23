//! Asks a made-up game for the height of its ground.

use super::behaviour::{game, load_map, round_with};
use super::game::{FakeGame, HEIGHTS};
use crate::Memory;
use crate::inject::{HeightAsker, InjectError};

/// Ground everywhere on plane 0, 10 deep for each step to the east, and nowhere else.
fn play(game: &FakeGame) -> usize {
    let calls = round_with(game, |call| {
        assert_eq!(call.function, HEIGHTS);
        // include/GW/map/map.h of Py4GW_Reforged_Native: the point, how far to look, where the height goes, and the slope
        let [point, radius, height, slope, ..] = call.stack;
        assert_eq!((radius, slope), (5.0_f32.to_bits(), 0));
        let x = f32::from_bits(game.number(point));
        assert_eq!(game.number(point + 4), 7.0_f32.to_bits());
        if game.number(point + 8) == 0 {
            game.set(height, (10.0 * x).to_bits());
        }
    });
    calls.len()
}

#[test]
fn the_game_is_asked_for_many_heights_at_once_and_notices_nothing() {
    let game = game();
    load_map(&game, 5, 0);
    game.add(
        HEIGHTS,
        &[
            0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
    );
    let mut hook = game.install().unwrap();
    let mut asker = HeightAsker::install(&game, &hook, &Ok(HEIGHTS).into()).unwrap();
    assert_eq!(asker.answer(&game).unwrap(), None);

    let points = [(1.0, 7.0, 0), (-2.0, 7.0, 0)];
    asker.ask(&game, &mut hook, &points).unwrap();
    assert_eq!(asker.answer(&game).unwrap(), None);
    assert_eq!(play(&game), 2);
    let heights = [Some(-10.0), Some(20.0)];
    assert_eq!(asker.answer(&game).unwrap().unwrap(), heights);

    let many = vec![(3.0, 7.0, 0); 600];
    asker.ask(&game, &mut hook, &many).unwrap();
    assert_eq!(asker.answer(&game).unwrap(), None);
    assert_eq!(play(&game), 512);
    assert_eq!(asker.answer(&game).unwrap().unwrap(), [Some(-30.0); 512]);
}

#[test]
fn an_unknown_function_is_not_called() {
    let game = game();
    game.add(HEIGHTS, &[0x90; 16]);
    let hook = game.install().unwrap();
    let asker = HeightAsker::install(&game, &hook, &Ok(HEIGHTS).into());
    assert!(matches!(
        asker,
        Err(InjectError::UnknownFunction {
            address: HEIGHTS,
            ..
        })
    ));
    let mut code = [0; 5];
    game.read(HEIGHTS, &mut code).unwrap();
    assert_eq!(code, [0x90; 5]);
}
