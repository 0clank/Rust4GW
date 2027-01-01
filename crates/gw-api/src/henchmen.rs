//! Henchmen: who can be taken along, and who of them comes.

use std::time::Duration;

use gw_core::{AgentId, Command, Error, Party, PartyHenchman, Profession, Result, Session};
use gw_memory::{Memory, MemoryError};

use crate::GameClient;
use crate::builds::{check_outpost, comes_true};
use crate::client::{MemoryResult, unreadable};
use crate::teams::MAX_LIMIT;
use crate::wait::{read_patiently, try_send};

// Not in the original, which only knows how many there are. From the public headers of GWCA, as Py4GW_Reforged_Native has them:
// include/GW/context/world.h, henchmen_agent_ids, and include/GW/context/party.h, HenchmanPartyMember
const OFFERED: u32 = 0x574;
const OFFERED_COUNT: u32 = 0x57C;
mod member {
    pub const SIZE: u32 = 0x34;
    pub const PROFESSION: u32 = 0x2C;
    pub const LEVEL: u32 = 0x30;
}

impl<M: Memory> GameClient<M> {
    pub(crate) fn read_henchmen(&self) -> Result<Vec<AgentId>> {
        self.check_loaded()?;
        let read = || -> MemoryResult<_> {
            let count = self.henchman_count(&[0, 0x18, 0x2C, OFFERED_COUNT])?;
            let id = |index| self.read_chain(&[0, 0x18, 0x2C, OFFERED, 4 * index]);
            (0..count).map(|index| id(index).map(AgentId)).collect()
        };
        read().map_err(unreadable("the henchmen of the outpost"))
    }

    // GWA2.au3: GetPartySize has the place of their number
    pub(crate) fn party_henchmen(&self) -> MemoryResult<Vec<PartyHenchman>> {
        let count = self.henchman_count(&[0, 0x18, 0x4C, 0x54, 0x1C])?;
        let one = |index| {
            let read = |offset| {
                self.read_chain(&[0, 0x18, 0x4C, 0x54, 0x14, member::SIZE * index + offset])
            };
            Ok(PartyHenchman {
                agent: AgentId(read(0)?),
                profession: Profession::from_id(read(member::PROFESSION)?),
                level: read(member::LEVEL)?,
            })
        };
        (0..count).map(one).collect()
    }

    fn henchman_count(&self, place: &[u32]) -> MemoryResult<u32> {
        let address = self.memory.follow(self.addresses.base_pointer, place)?;
        let count = self.memory.read_u32(address)?;
        if count > MAX_LIMIT {
            return Err(MemoryError::Read { address, size: 4 });
        }
        Ok(count)
    }
}

/// As long as for a hero.
// Utils-Party.au3: TEAM_HERO_JOIN_TIMEOUT_MS
const JOIN_LIMIT: Duration = Duration::from_millis(2_500);
const ATTEMPTS: u32 = 2;

/// Adds one of [`gw_core::Game::henchmen`] and waits until it is there. `None` if it does not join, as when the party is full.
pub fn add_henchman(session: &Session, henchman: AgentId) -> Result<Option<PartyHenchman>> {
    let find = || -> Result<Option<PartyHenchman>> {
        let henchmen = session.party()?.henchmen;
        Ok(henchmen.into_iter().find(|it| it.agent == henchman))
    };
    for _ in 0..ATTEMPTS {
        if let Some(there) = read_patiently(session, find)? {
            return Ok(Some(there));
        }
        try_send(session, Command::AddHenchman(henchman))?;
        comes_true(session, JOIN_LIMIT, || Ok(find()?.is_some()))?;
    }
    read_patiently(session, find)
}

/// Sends a henchman away and waits until it is gone.
pub fn kick_henchman(session: &Session, henchman: AgentId) -> Result<()> {
    let is_gone = || {
        let henchmen = session.party()?.henchmen;
        Ok(henchmen.iter().all(|it| it.agent != henchman))
    };
    for _ in 0..ATTEMPTS {
        if read_patiently(session, is_gone)? {
            return Ok(());
        }
        try_send(session, Command::KickHenchman(henchman))?;
        if comes_true(session, JOIN_LIMIT, is_gone)? {
            return Ok(());
        }
    }
    Err(Error::CommandLost("sending a henchman away".to_owned()))
}

/// Who of these comes along, and how many of them because of their profession: one for each wanted one, in this order, and then the
/// first of those that are left. A profession that nobody has is skipped.
fn choose(
    known: &[PartyHenchman],
    wanted: &[Profession],
    room: usize,
) -> (Vec<PartyHenchman>, usize) {
    let mut left = known.to_vec();
    let mut chosen = Vec::new();
    for profession in wanted {
        if chosen.len() == room {
            break;
        }
        let place = left
            .iter()
            .position(|it| it.profession == Some(*profession));
        chosen.extend(place.map(|place| left.remove(place)));
    }
    let as_wanted = chosen.len();
    left.truncate(room - as_wanted);
    chosen.extend(left);
    (chosen, as_wanted)
}

/// Nobody else could be better.
fn is_best(chosen: &[PartyHenchman], wanted: &[Profession], room: usize) -> bool {
    let is = chosen.iter().map(|it| it.profession);
    chosen.len() == room && is.zip(wanted).all(|(is, wanted)| is == Some(*wanted))
}

/// Fills the party up to `size` members with henchmen, and gives who they are. Only in outposts. `wanted` are their professions, the most
/// important first. Where the outpost has nobody of one, somebody else comes.
///
/// The game tells the profession of those who stand close by and of those in the party. The others are tried one after the other,
/// until the best are known.
pub fn hire(session: &Session, size: usize, wanted: &[Profession]) -> Result<Vec<PartyHenchman>> {
    check_outpost(session, "the party")?;
    let offered = read_patiently(session, || session.henchmen())?;
    let party = read_patiently(session, || session.party())?;
    let others = party.size() - party.henchmen.len();
    let room = size.saturating_sub(others).min(offered.len());
    let mut known = party.henchmen;
    let mut unknown = Vec::new();
    for agent in offered {
        if known.iter().any(|it| it.agent == agent) {
            continue;
        }
        let seen = read_patiently(session, || session.agent(agent))?;
        match seen.filter(|seen| seen.primary.is_some()) {
            Some(seen) => known.push(PartyHenchman {
                agent,
                profession: seen.primary,
                level: seen.level.into(),
            }),
            None => unknown.push(agent),
        }
    }
    unknown.reverse();
    loop {
        let (chosen, as_wanted) = choose(&known, wanted, room);
        let next = unknown.pop().filter(|_| !is_best(&chosen, wanted, room));
        let Some(next) = next else {
            return bring(session, &chosen, room);
        };
        make_room(session, &chosen[..as_wanted], room)?;
        // Those who do not join are left out
        known.extend(add_henchman(session, next)?);
    }
}

/// There is a place for one more henchman. Whoever is wanted stays, if possible.
fn make_room(session: &Session, wanted: &[PartyHenchman], room: usize) -> Result<()> {
    let there = read_patiently(session, || session.party())?.henchmen;
    if there.len() < room {
        return Ok(());
    }
    let is_wanted = |it: &&PartyHenchman| wanted.iter().any(|one| one.agent == it.agent);
    let goes = there.iter().find(|it| !is_wanted(it)).or(there.last());
    goes.map_or(Ok(()), |it| kick_henchman(session, it.agent))
}

/// The party has just these henchmen afterwards.
fn bring(session: &Session, chosen: &[PartyHenchman], room: usize) -> Result<Vec<PartyHenchman>> {
    let is_chosen = |it: &PartyHenchman| chosen.iter().any(|one| one.agent == it.agent);
    for henchman in read_patiently(session, || session.party())?.henchmen {
        if !is_chosen(&henchman) {
            kick_henchman(session, henchman.agent)?;
        }
    }
    for henchman in chosen {
        if add_henchman(session, henchman.agent)?.is_none() {
            session.warn("A henchman did not join the party");
        }
    }
    let Party { henchmen, .. } = read_patiently(session, || session.party())?;
    if henchmen.len() < room {
        session.warn(format!(
            "The party has {} henchmen, and room for {room}",
            henchmen.len()
        ));
    }
    Ok(henchmen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::FakeGame;
    use crate::wait::tests::{count, play};
    use gw_core::Profession::{Assassin, Elementalist, Monk, Ritualist, Warrior};
    use gw_core::{Game, MapId, Position};
    use gw_sim::{Character, Map, Scenario, Sim};

    #[test]
    fn henchmen_are_read_with_their_profession_and_level() {
        let game = FakeGame::new();
        assert_eq!(game.client().henchmen(), Ok(vec![]));
        let offered = [5u32, 6, 9];
        let bytes: Vec<u8> = offered.iter().flat_map(|id| id.to_le_bytes()).collect();
        game.add(0x9_0000, &bytes);
        game.set(FakeGame::WORLD + 0x574, 0x9_0000);
        game.set(FakeGame::WORLD + 0x57C, 3);
        assert_eq!(game.client().henchmen(), Ok(offered.map(AgentId).to_vec()));
        game.set(FakeGame::WORLD + 0x57C, u32::MAX);
        assert!(game.client().henchmen().unwrap_err().is_passing());
    }

    const TOWN: MapId = MapId(194);

    /// An outpost for parties of this size, with henchmen of these professions.
    fn town(limit: u32, professions: &[Profession]) -> Sim {
        let map = Map::outpost(TOWN, Position::default()).party_limit(limit);
        let map = professions.iter().zip(0..).fold(map, |map, (one, number)| {
            let character = Character::new().professions(*one, None).level(15);
            map.henchman(&format!("Number {number}"), character)
        });
        Scenario::new(map).start()
    }

    fn professions(henchmen: &[PartyHenchman]) -> Vec<Profession> {
        henchmen.iter().filter_map(|it| it.profession).collect()
    }

    #[test]
    fn the_most_important_professions_come_first_and_others_fill_the_party() {
        let sim = town(4, &[Warrior, Assassin, Monk, Elementalist, Monk]);
        let session = play(&sim);
        let hired = hire(&session, 4, &[Monk, Ritualist, Monk]).unwrap();
        assert_eq!(professions(&hired), [Monk, Monk, Warrior]);
        assert!(hired.iter().all(|it| it.level == 15));
        let party = session.party().unwrap();
        assert_eq!((party.size(), &party.henchmen), (4, &hired));

        // They are there already
        let sent = sim.commands().len();
        let again = hire(&session, 4, &[Monk, Monk]).unwrap();
        assert_eq!(professions(&again), [Monk, Monk, Warrior]);
        assert_eq!(sim.commands().len(), sent);
    }

    #[test]
    fn nobody_is_tried_once_the_best_are_there() {
        let sim = town(3, &[Monk, Warrior, Assassin, Assassin, Assassin]);
        let hired = hire(&play(&sim), 3, &[Warrior, Monk]).unwrap();
        assert_eq!(professions(&hired).len(), 2);
        assert_eq!(count(&sim, |it| matches!(it, Command::AddHenchman(_))), 2);
    }

    #[test]
    fn a_lost_command_is_sent_again() {
        let sim = town(3, &[Assassin, Monk, Warrior]);
        sim.world(|world| {
            world.lose_next_of(1, |it| matches!(it, Command::AddHenchman(_)));
            world.lose_next_of(1, |it| matches!(it, Command::KickHenchman(_)));
        });
        let hired = hire(&play(&sim), 3, &[Warrior, Monk]).unwrap();
        let mut found = professions(&hired);
        found.sort_by_key(|it| *it as u32);
        assert_eq!(found, [Warrior, Monk]);
    }

    #[test]
    fn an_outpost_without_henchmen_or_room_has_nobody_to_hire() {
        let sim = town(8, &[]);
        assert_eq!(hire(&play(&sim), 8, &[Monk]), Ok(vec![]));
        let sim = town(1, &[Monk]);
        assert_eq!(hire(&play(&sim), 1, &[Monk]), Ok(vec![]));
        assert_eq!(sim.commands().len(), 0);
    }

    #[test]
    fn they_cannot_be_hired_outside_of_an_outpost() {
        let sim = Scenario::new(Map::explorable(TOWN, Position::default())).start();
        assert!(matches!(
            hire(&play(&sim), 4, &[Monk]),
            Err(Error::Refused(_) | Error::Failed(_))
        ));
    }
}
