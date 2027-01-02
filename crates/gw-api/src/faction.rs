//! Hands in faction points of the Kurzicks and Luxons before the character has as many as it can hold.

use std::time::Duration;

use gw_core::{Command, DialogId, Error, Faction, MapId, Position, Result, Session};

use crate::inventory::send_until;
use crate::npc::{NpcFilter, answer, talk};
use crate::travel::{Districts, travel_to};
use crate::wait::read_patiently;

/// What the points are given for.
// BotsHub.au3: run.donate_faction_points, run.buy_faction_resources, run.buy_faction_scrolls
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Exchange {
    /// To the alliance.
    #[default]
    Donation,
    /// Amber chunks or jadeite shards, for 5000 points each.
    Materials,
    /// Passage scrolls to Urgoz's Warren or The Deep, for 1000 points each.
    Scrolls,
}

/// Points are handed in once less than this fits.
// Utils.au3: ManageFactionPointsFarm
const ROOM: u32 = 25_000;
// GWA2_ID_Maps.au3: ID_CAVALON, ID_HOUSE_ZU_HELTZER
const CAVALON: MapId = MapId(193);
const HOUSE_ZU_HELTZER: MapId = MapId(77);
/// The dialog with what can be had for points.
const OFFERS: DialogId = DialogId(0x83);

/// The points that were not spent, and the most that the character can have.
pub fn points(session: &Session, faction: Faction) -> Result<(u32, u32)> {
    let factions = read_patiently(session, || session.factions())?;
    Ok(match faction {
        Faction::Kurzick => (factions.kurzick, factions.kurzick_max),
        Faction::Luxon => (factions.luxon, factions.luxon_max),
    })
}

/// Whether there is so little room left that points should be handed in.
// Utils.au3: ManageFactionPointsFarm
pub fn has_to_hand_in(session: &Session, faction: Faction) -> Result<bool> {
    let (points, most) = points(session, faction)?;
    Ok(points >= Command::DONATION && points >= most.saturating_sub(ROOM))
}

/// Travels to the town of that side and hands in the points, if there is little room for more. False if there still is: then
/// nothing happens.
///
/// The player is in that town afterwards. If the points do not get fewer, it is [`Error::CommandLost`].
// Utils.au3: ManageFactionPointsFarm
pub fn hand_in_faction(
    session: &Session,
    faction: Faction,
    exchange: Exchange,
    districts: Districts,
) -> Result<bool> {
    if !has_to_hand_in(session, faction)? {
        return Ok(false);
    }
    // Utils.au3: ManageFactionPointsKurzickFarm, ManageFactionPointsLuxonFarm
    let (town, x, y) = match faction {
        Faction::Kurzick => (HOUSE_ZU_HELTZER, 5390.0, 1524.0),
        Faction::Luxon => (CAVALON, 9076.0, -1111.0),
    };
    travel_to(session, town, districts)?;
    session.sleep_about(Duration::from_millis(200))?;
    let priest = NpcFilter {
        at: Some(Position::new(x, y)),
        model: None,
    };
    talk(session, &priest, &[])?;
    match exchange {
        Exchange::Donation => donate(session, faction)?,
        Exchange::Materials => buy(session, faction, 5_000, 0x80_0001)?,
        Exchange::Scrolls => buy(session, faction, 1_000, 0x80_0002)?,
    }
    Ok(true)
}

/// The dialog of the NPC has to be open.
// The original sends donations without end while there are points
fn donate(session: &Session, faction: Faction) -> Result<()> {
    session.info("Donating faction points");
    loop {
        let (before, _) = points(session, faction)?;
        if before < Command::DONATION {
            return Ok(());
        }
        let command = Command::DonateFaction(faction);
        send_until(session, "donating faction points", &command, || {
            Ok(points(session, faction)?.0 < before)
        })?;
        session.sleep_about(Duration::from_millis(500))?;
    }
}

/// Buys as many as there are points for, in one go. The number is in the bits of the answer above the last 8.
fn buy(session: &Session, faction: Faction, price: u32, answer_for_none: u32) -> Result<()> {
    session.info("Buying something for the faction points");
    let (before, _) = points(session, faction)?;
    answer(session, &[OFFERS.into()])?;
    let choice = DialogId(answer_for_none + 0x100 * (before / price));
    answer(session, &[choice.into()])?;
    let limit = Duration::from_secs(5);
    let look = || Ok(points(session, faction)?.0 < before);
    match session.wait_until("buying", limit, Duration::from_millis(100), look) {
        Err(Error::Timeout { .. }) => Err(Error::CommandLost(
            "buying something for faction points".to_owned(),
        )),
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wait::tests::{count, play};
    use gw_core::Factions;
    use gw_sim::{Map, Npc, Scenario, Sim, World};

    fn game(factions: Factions) -> Sim {
        let near = |x, y| Position::new(x, y);
        let take = |price: u32, count: u32| {
            move |world: &mut World| {
                let mut left = factions;
                left.luxon -= price * count;
                world.set_factions(left);
            }
        };
        let luxon = Npc::at(9_100.0, -1_100.0)
            .takes(Faction::Luxon)
            // 7 and 39
            .answer(DialogId(0x80_0701), take(5_000, 7))
            .answer(DialogId(0x80_2702), take(1_000, 39));
        let kurzick = Npc::at(5_400.0, 1_500.0).takes(Faction::Kurzick);
        Scenario::new(Map::outpost(MapId(1), near(0.0, 0.0)))
            .map(Map::outpost(CAVALON, near(8_500.0, -1_100.0)).npc(luxon))
            .map(Map::outpost(HOUSE_ZU_HELTZER, near(5_000.0, 1_500.0)).npc(kurzick))
            .factions(factions)
            .start()
    }

    fn with_luxon(luxon: u32) -> Factions {
        Factions {
            kurzick: 12_000,
            kurzick_max: 20_000,
            luxon,
            luxon_max: 60_000,
        }
    }

    fn hand_in(sim: &Sim, faction: Faction, exchange: Exchange) -> Result<bool> {
        hand_in_faction(&play(sim), faction, exchange, Districts::Any)
    }

    fn is_donation(command: &Command) -> bool {
        matches!(command, Command::DonateFaction(_))
    }

    #[test]
    fn points_are_kept_while_there_is_room_for_more() {
        for (points, handed_in) in [(34_999, false), (35_000, true)] {
            let sim = game(with_luxon(points));
            let done = hand_in(&sim, Faction::Luxon, Exchange::Donation);
            assert_eq!(done, Ok(handed_in));
            let is_there = play(&sim).map().unwrap().id == CAVALON;
            assert_eq!(is_there, handed_in);
        }
        // Little room, but not enough points for once
        let factions = Factions {
            luxon: 4_999,
            luxon_max: 5_000,
            ..Factions::default()
        };
        assert_eq!(
            has_to_hand_in(&play(&game(factions)), Faction::Luxon),
            Ok(false)
        );
    }

    #[test]
    fn all_points_that_make_a_donation_are_handed_in() {
        let sim = game(with_luxon(39_500));
        assert_eq!(hand_in(&sim, Faction::Luxon, Exchange::Donation), Ok(true));
        let left = play(&sim).factions().unwrap();
        assert_eq!((left.luxon, left.kurzick), (4_500, 12_000));
        assert_eq!(count(&sim, is_donation), 7);

        // The other side, in its own town
        assert_eq!(
            hand_in(&sim, Faction::Kurzick, Exchange::Donation),
            Ok(true)
        );
        assert_eq!(play(&sim).factions().unwrap().kurzick, 2_000);
        assert_eq!(play(&sim).map().unwrap().id, HOUSE_ZU_HELTZER);
    }

    #[test]
    fn a_lost_donation_is_sent_again_and_a_refused_one_is_an_error() {
        let sim = game(with_luxon(39_500));
        sim.world(|world| world.lose_next_of(2, is_donation));
        assert_eq!(hand_in(&sim, Faction::Luxon, Exchange::Donation), Ok(true));
        assert_eq!(count(&sim, is_donation), 9);

        let sim = game(with_luxon(39_500));
        sim.world(|world| world.lose_next_of(99, is_donation));
        let refused = hand_in(&sim, Faction::Luxon, Exchange::Donation);
        assert!(matches!(refused, Err(Error::CommandLost(_))), "{refused:?}");
        assert_eq!(count(&sim, is_donation), 3);
    }

    #[test]
    fn as_much_as_possible_is_bought_in_one_go() {
        for (exchange, left) in [(Exchange::Materials, 4_500), (Exchange::Scrolls, 500)] {
            let sim = game(with_luxon(39_500));
            assert_eq!(hand_in(&sim, Faction::Luxon, exchange), Ok(true));
            assert_eq!(play(&sim).factions().unwrap().luxon, left);
        }
        // Points that this answer does not take
        let sim = game(with_luxon(45_000));
        let refused = hand_in(&sim, Faction::Luxon, Exchange::Scrolls);
        assert!(matches!(refused, Err(Error::CommandLost(_))), "{refused:?}");
    }
}
