//! Hard mode, and whether an area is vanquished.

use std::time::Duration;

use gw_core::{Command, Difficulty, Error, Instance, Result, Session};

use crate::wait::{read_patiently, try_send};

const SWITCH_LIMIT: Duration = Duration::from_secs(5);
const LOOK_AGAIN: Duration = Duration::from_millis(250);
const SWITCH_ATTEMPTS: u32 = 3;

/// Switches between normal and hard mode, and does nothing if it is set already. Only possible in outposts.
// GWA2.au3: SwitchMode, TitleTour.au3: TitleTourPrepareTown. That one sends it only once
pub fn set_difficulty(session: &Session, difficulty: Difficulty) -> Result<()> {
    let is_set = || Ok(session.party()?.hard_mode == (difficulty == Difficulty::Hard));
    if read_patiently(session, is_set)? {
        return Ok(());
    }
    if read_patiently(session, || session.map())?.instance != Instance::Outpost {
        return Err(Error::Failed(
            "normal and hard mode can only be switched in an outpost".into(),
        ));
    }
    for _ in 0..SWITCH_ATTEMPTS {
        try_send(session, Command::SetDifficulty(difficulty))?;
        match session.wait_until("switching the mode", SWITCH_LIMIT, LOOK_AGAIN, is_set) {
            Err(Error::Timeout { .. }) => {}
            result => return result,
        }
    }
    Err(match difficulty {
        Difficulty::Hard => Error::Failed(
            "could not switch to hard mode: this character may not have unlocked it".into(),
        ),
        Difficulty::Normal => Error::CommandLost("switching to normal mode".into()),
    })
}

/// How far the vanquish of the current area is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VanquishState {
    Vanquished,
    /// This many foes are left.
    FoesLeft(u32),
    /// The game counts no foes: in outposts, in normal mode, and for a moment after entering an area.
    NotCounted,
}

/// How far the vanquish is now. A value that cannot be read is an error and never a yes.
// ActionPlayback.au3: ActionPlaybackIsVanquished. GetAreaVanquished in GWA2.au3 looks only at the foes that are left
pub fn vanquish_state(session: &Session) -> Result<VanquishState> {
    if session.map()?.instance != Instance::Explorable || !session.party()?.hard_mode {
        return Ok(VanquishState::NotCounted);
    }
    let foes = session.vanquish()?;
    Ok(match (foes.killed, foes.left) {
        (0, 0) => VanquishState::NotCounted,
        (_, 0) => VanquishState::Vanquished,
        (_, left) => VanquishState::FoesLeft(left),
    })
}

/// Time for the count to follow the last foe.
const COUNT_LIMIT: Duration = Duration::from_secs(3);

/// Fails with the reason if the area is not vanquished.
// LuxonMountQinkai.au3: VanquishMountQinkai
pub fn check_vanquished(session: &Session) -> Result<()> {
    let is_done = || Ok(vanquish_state(session)? == VanquishState::Vanquished);
    match session.wait_until("the count of foes", COUNT_LIMIT, LOOK_AGAIN, is_done) {
        Err(Error::Timeout { .. }) => {}
        result => return result,
    }
    match read_patiently(session, || vanquish_state(session))? {
        VanquishState::Vanquished => Ok(()),
        VanquishState::FoesLeft(left) => Err(Error::Failed(format!(
            "the area is not vanquished: {left} foes are left"
        ))),
        VanquishState::NotCounted => Err(Error::Failed(
            "the area is not vanquished: foes are only counted in explorable areas in hard mode"
                .into(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wait::tests::{count, play};
    use gw_core::{MapId, Position};
    use gw_sim::{Foe, Map, Scenario, Sim, Value, ms};

    fn origin() -> Position {
        Position::new(0.0, 0.0)
    }

    fn outpost() -> Scenario {
        Scenario::new(Map::outpost(MapId(1), origin()))
    }

    fn is_switch(command: &Command) -> bool {
        matches!(command, Command::SetDifficulty(_))
    }

    #[test]
    fn sets_the_mode_only_if_needed() {
        let sim = outpost().start();
        let session = play(&sim);
        set_difficulty(&session, Difficulty::Normal).unwrap();
        assert_eq!(sim.commands(), []);
        set_difficulty(&session, Difficulty::Hard).unwrap();
        assert!(session.party().unwrap().hard_mode);
        set_difficulty(&session, Difficulty::Normal).unwrap();
        assert!(!session.party().unwrap().hard_mode);
    }

    #[test]
    fn a_lost_switch_is_sent_again() {
        let sim = outpost().start();
        sim.world(|world| world.lose_next(1));
        let session = play(&sim);
        set_difficulty(&session, Difficulty::Hard).unwrap();
        assert!(session.party().unwrap().hard_mode);
        assert_eq!(count(&sim, is_switch), 2);
    }

    #[test]
    fn a_character_without_hard_mode_gets_a_reason() {
        let sim = outpost().start();
        sim.world(|world| world.lose_next_of(u32::MAX, is_switch));
        let error = set_difficulty(&play(&sim), Difficulty::Hard).unwrap_err();
        assert!(matches!(error, Error::Failed(why) if why.contains("unlocked")));
    }

    #[test]
    fn the_mode_cannot_be_changed_outside() {
        let sim = field().start();
        assert!(set_difficulty(&play(&sim), Difficulty::Hard).is_err());
        assert_eq!(sim.commands(), []);
    }

    fn field() -> Scenario {
        // Out of reach, so that nobody fights
        let map = Map::explorable(MapId(2), origin());
        Scenario::new(map.group(2, Foe::at(4_000.0, 0.0)))
    }

    fn kill_foes(sim: &Sim, number: usize) {
        sim.world(|world| {
            for foe in world.foes().iter().take(number) {
                world.kill(foe.id);
            }
        });
        play(sim).sleep(ms(500)).unwrap();
    }

    #[test]
    fn an_area_is_vanquished_when_the_last_foe_is_dead() {
        let sim = field().hard_mode().start();
        let session = play(&sim);
        assert_eq!(vanquish_state(&session), Ok(VanquishState::FoesLeft(2)));
        kill_foes(&sim, 1);
        let error = check_vanquished(&session).unwrap_err();
        assert!(matches!(error, Error::Failed(why) if why.contains("1 foes are left")));
        kill_foes(&sim, 2);
        assert_eq!(vanquish_state(&session), Ok(VanquishState::Vanquished));
        assert_eq!(check_vanquished(&session), Ok(()));
    }

    #[test]
    fn a_late_count_does_not_spoil_the_run() {
        let sim = field().hard_mode().start();
        sim.world(|world| world.delay(Value::Vanquish, ms(2_000)));
        kill_foes(&sim, 2);
        assert_eq!(check_vanquished(&play(&sim)), Ok(()));
    }

    #[test]
    fn zero_foes_are_no_vanquish_in_normal_mode_or_without_a_count() {
        let sim = field().start();
        kill_foes(&sim, 2);
        assert_eq!(vanquish_state(&play(&sim)), Ok(VanquishState::NotCounted));
        assert!(check_vanquished(&play(&sim)).is_err());

        // Both counts are 0, as right after entering
        let sim = Scenario::new(Map::explorable(MapId(2), origin()));
        let sim = sim.hard_mode().start();
        assert_eq!(vanquish_state(&play(&sim)), Ok(VanquishState::NotCounted));

        let sim = outpost().hard_mode().start();
        assert_eq!(vanquish_state(&play(&sim)), Ok(VanquishState::NotCounted));
    }

    #[test]
    fn what_cannot_be_read_is_no_vanquish() {
        for value in [Value::Map, Value::Party, Value::Vanquish] {
            let sim = field().hard_mode().start();
            kill_foes(&sim, 2);
            sim.world(|world| world.unreadable(value, ms(60_000)));
            let session = play(&sim);
            assert!(vanquish_state(&session).unwrap_err().is_passing());
            assert!(check_vanquished(&session).unwrap_err().is_passing());
        }
    }
}
