//! Moves gold between the character and the storage chest. Only in outposts.

use gw_core::{Command, Error, Gold, Instance, Result, Session};

use crate::inventory::send_until;
use crate::wait::read_patiently;

/// Which way gold may go when the character should carry a certain amount.
// Utils-Storage.au3: the mode of BalanceCharacterGold
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Balance {
    Both,
    OnlyWithdraw,
    OnlyDeposit,
}

fn read(session: &Session) -> Result<Gold> {
    read_patiently(session, || session.gold())
}

/// Sets how the gold is shared, and checks it.
// GWA2.au3: ChangeGold, which does not check whether it worked
fn change(session: &Session, goal: Gold) -> Result<()> {
    if read(session)? == goal {
        return Ok(());
    }
    let map = read_patiently(session, || session.map())?;
    if map.instance != Instance::Outpost {
        return Err(Error::Failed(
            "gold can only be moved in outposts".to_owned(),
        ));
    }
    send_until(session, "moving gold", &Command::ChangeGold(goal), || {
        Ok(session.gold()? == goal)
    })
}

/// Puts gold into the storage chest, as much as fits. All of it with `None`, or if the character has less. Returns how much.
// Utils-Storage.au3: DepositGold
pub fn deposit_gold(session: &Session, amount: Option<u32>) -> Result<u32> {
    let Gold { carried, stored } = read(session)?;
    let amount = amount
        .filter(|amount| *amount <= carried)
        .unwrap_or(carried);
    let amount = amount.min(Gold::MOST_STORED.saturating_sub(stored));
    let goal = Gold {
        carried: carried - amount,
        stored: stored + amount,
    };
    change(session, goal).map(|()| amount)
}

/// Takes gold out of the storage chest, as much as the character can hold. All of it with `None`, or if there is less.
/// Returns how much.
// Utils-Storage.au3: WithdrawGold
pub fn withdraw_gold(session: &Session, amount: Option<u32>) -> Result<u32> {
    let Gold { carried, stored } = read(session)?;
    let amount = amount.filter(|amount| *amount <= stored).unwrap_or(stored);
    let amount = amount.min(Gold::MOST_CARRIED.saturating_sub(carried));
    let goal = Gold {
        carried: carried + amount,
        stored: stored - amount,
    };
    change(session, goal).map(|()| amount)
}

/// Lets the character carry this much. False, with nothing moved, if there is too little in the storage chest or no room for
/// the rest, or if that way is not allowed.
// Utils-Storage.au3: BalanceCharacterGold
pub fn carry_gold(session: &Session, goal: u32, ways: Balance) -> Result<bool> {
    let gold = read(session)?;
    if gold.carried > goal && ways != Balance::OnlyWithdraw {
        let rest = gold.carried - goal;
        if gold.stored + rest > Gold::MOST_STORED {
            session.warn("There is no room for more gold in the storage chest");
            return Ok(false);
        }
        deposit_gold(session, Some(rest))?;
    } else if gold.carried < goal && ways != Balance::OnlyDeposit {
        let missing = goal - gold.carried;
        if goal > Gold::MOST_CARRIED || gold.stored < missing {
            session.warn(format!(
                "The character cannot carry {goal} gold: there is not enough, or it is too much"
            ));
            return Ok(false);
        }
        withdraw_gold(session, Some(missing))?;
    }
    Ok(read(session)?.carried == goal)
}

/// Gold for a blessing, 100, and for a bribe, 50.
///
/// Like the original, it takes only 100 out of the storage chest, which is too little for both if the character has less than
/// 50. [`carry_gold`] can do better.
// Utils.au3: GetGoldForShrineBenediction
pub fn get_gold_for_blessing(session: &Session) -> Result<()> {
    let gold = read(session)?;
    if gold.carried < 150 && gold.stored > 150 {
        session.info("Taking gold for the blessing out of the storage chest");
        withdraw_gold(session, Some(100))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wait::tests::{count, play};
    use gw_core::{MapId, Position};
    use gw_sim::{Map, Scenario, Sim};

    fn gold(carried: u32, stored: u32) -> Gold {
        Gold { carried, stored }
    }

    fn town(gold: Gold) -> Sim {
        let town = Map::outpost(MapId(1), Position::new(0.0, 0.0));
        Scenario::new(town).gold(gold).start()
    }

    fn is_change(command: &Command) -> bool {
        matches!(command, Command::ChangeGold(_))
    }

    #[test]
    fn deposits_and_withdraws_up_to_the_limits() {
        type Move = fn(&Session, Option<u32>) -> Result<u32>;
        let cases: [(Move, Option<u32>, Gold, Gold); 7] = [
            (deposit_gold, Some(400), gold(1_000, 0), gold(600, 400)),
            (deposit_gold, None, gold(1_000, 5), gold(0, 1_005)),
            // More than there is means all
            (deposit_gold, Some(2_000), gold(1_000, 0), gold(0, 1_000)),
            (
                deposit_gold,
                None,
                gold(1_000, 999_700),
                gold(700, 1_000_000),
            ),
            (withdraw_gold, Some(400), gold(0, 1_000), gold(400, 600)),
            (withdraw_gold, Some(2_000), gold(0, 1_000), gold(1_000, 0)),
            (
                withdraw_gold,
                None,
                gold(99_000, 5_000),
                gold(100_000, 4_000),
            ),
        ];
        for (number, (change, amount, before, after)) in cases.into_iter().enumerate() {
            let sim = town(before);
            let moved = change(&play(&sim), amount).unwrap();
            assert_eq!(sim.world(|world| world.gold()), after, "case {number}");
            assert_eq!(moved, before.stored.abs_diff(after.stored), "case {number}");
        }
    }

    #[test]
    fn nothing_is_sent_if_nothing_can_be_moved() {
        let sim = town(gold(100_000, 1_000_000));
        let session = play(&sim);
        assert_eq!(deposit_gold(&session, None), Ok(0));
        assert_eq!(withdraw_gold(&session, None), Ok(0));
        assert_eq!(count(&sim, is_change), 0);
    }

    #[test]
    fn the_character_carries_what_was_asked_for() {
        use Balance::*;
        for (before, goal, ways, done, after) in [
            (gold(100, 1_000), 500, Both, true, gold(500, 600)),
            (gold(900, 1_000), 500, Both, true, gold(500, 1_400)),
            (gold(500, 0), 500, Both, true, gold(500, 0)),
            (gold(900, 1_000), 500, OnlyWithdraw, false, gold(900, 1_000)),
            (gold(100, 1_000), 500, OnlyDeposit, false, gold(100, 1_000)),
            // Too little, too much
            (gold(100, 399), 500, Both, false, gold(100, 399)),
            (gold(900, 999_601), 500, Both, false, gold(900, 999_601)),
            (gold(0, 500_000), 100_001, Both, false, gold(0, 500_000)),
        ] {
            let sim = town(before);
            assert_eq!(carry_gold(&play(&sim), goal, ways), Ok(done), "{before:?}");
            assert_eq!(sim.world(|world| world.gold()), after);
        }
    }

    // As in the original, which wants 150 and takes 100
    #[test]
    fn gold_for_a_blessing_is_always_100() {
        for (before, after) in [
            (gold(0, 151), gold(100, 51)),
            (gold(149, 151), gold(249, 51)),
            (gold(0, 150), gold(0, 150)),
            (gold(150, 1_000), gold(150, 1_000)),
        ] {
            let sim = town(before);
            get_gold_for_blessing(&play(&sim)).unwrap();
            assert_eq!(sim.world(|world| world.gold()), after);
        }
    }

    #[test]
    fn a_lost_change_is_sent_again_and_one_that_never_works_is_an_error() {
        let sim = town(gold(1_000, 0));
        sim.world(|world| world.lose_next(2));
        assert_eq!(deposit_gold(&play(&sim), None), Ok(1_000));
        assert_eq!(count(&sim, is_change), 3);

        sim.world(|world| world.lose_next(99));
        let lost = withdraw_gold(&play(&sim), None);
        assert!(matches!(lost, Err(Error::CommandLost(_))), "{lost:?}");
    }

    #[test]
    fn outside_an_outpost_it_is_an_error() {
        let field = Map::explorable(MapId(2), Position::new(0.0, 0.0));
        let sim = Scenario::new(field).gold(gold(10, 0)).start();
        let failed = deposit_gold(&play(&sim), None);
        assert!(matches!(failed, Err(Error::Failed(_))), "{failed:?}");
        assert_eq!(count(&sim, is_change), 0);
    }
}
