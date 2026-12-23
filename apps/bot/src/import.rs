//! Reads the party of a client, to make it one of the user's teams. Sends nothing to the game.

use std::time::Duration;

use gw_core::{Build, Error, HeroIndex, MapId, Member, Result, Session};
use gw_json::template;

/// The party as it is in the game, with its builds as template codes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imported {
    pub player_build: String,
    /// Name and build of the heroes that fit, in party order.
    pub heroes: Vec<(&'static str, String)>,
    /// All heroes in the party, also those that do not fit.
    pub count: usize,
    /// Heroes that this program does not know.
    pub unknown: usize,
    /// Their heroes are in the party too, and look the same.
    pub has_other_players: bool,
}

/// Reads the player and as many heroes as there are places.
// Utils-Party.au3: ImportPartyToTeam. Left out: a build that cannot be read becomes an empty one there
pub fn read_party(session: &Session, places: usize) -> Result<Imported> {
    let map = patiently(session, || session.map())?;
    if map.id == MapId(0) {
        return Err(Error::Failed("no character is in the game".into()));
    }
    let party = patiently(session, || session.party())?;
    if party.heroes.is_empty() {
        return Err(Error::Failed(
            "there are no heroes in it. Add them in the game, then import".into(),
        ));
    }
    let code = |of| patiently(session, || session.build(of)).map(|build: Build| write(&build));
    let mut imported = Imported {
        player_build: code(Member::Player)?,
        heroes: Vec::new(),
        count: party.heroes.len(),
        unknown: 0,
        has_other_players: party.players > 1,
    };
    for (number, hero) in (1..).zip(&party.heroes) {
        let index = HeroIndex::new(number).filter(|_| imported.heroes.len() < places);
        let Some(index) = index else {
            break;
        };
        match gw_data::heroes::by_id(hero.hero) {
            Some(known) => {
                let build = code(Member::Hero(index))?;
                imported.heroes.push((known.display_name, build));
            }
            None => imported.unknown += 1,
        }
    }
    Ok(imported)
}

// Utils-Party.au3: PartyBuildCode
fn write(build: &Build) -> String {
    template::write(&build.into())
}

/// Reads again for a while if it fails for a moment, as when a map loads.
fn patiently<T>(session: &Session, read: impl Fn() -> Result<T>) -> Result<T> {
    const LIMIT: Duration = Duration::from_secs(10);
    let start = session.now();
    loop {
        match read() {
            Err(error) if error.is_passing() && session.now().saturating_sub(start) < LIMIT => {
                session.sleep(Duration::from_millis(100))?;
            }
            result => return result,
        }
    }
}
