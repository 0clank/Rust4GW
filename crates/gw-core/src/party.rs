//! The party.

use crate::{AgentId, HeroId, HeroIndex, Profession};

/// Someone whose skills and energy can be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Member {
    Player,
    Hero(HeroIndex),
}

/// A hero in the party.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartyHero {
    pub hero: HeroId,
    /// `None` when it is not on the map, for example in outposts far away.
    pub agent: Option<AgentId>,
}

/// A henchman in the party.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartyHenchman {
    /// In an outpost also the one of [`crate::Game::henchmen`].
    pub agent: AgentId,
    pub profession: Option<Profession>,
    pub level: u32,
}

/// The party as it was when it was read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Party {
    /// In party order. With other players in the party, theirs are in here too.
    pub heroes: Vec<PartyHero>,
    /// Players, with the own one.
    pub players: u32,
    /// In the order in which they joined. They come after the heroes, and their skills cannot be read.
    pub henchmen: Vec<PartyHenchman>,
    pub hard_mode: bool,
    /// The game says the party is defeated.
    pub defeated: bool,
}

impl Party {
    pub fn hero(&self, index: HeroIndex) -> Option<&PartyHero> {
        self.heroes.get(index.index())
    }

    /// Everyone in it.
    // GWA2.au3: GetPartySize
    pub fn size(&self) -> usize {
        self.heroes.len() + self.players as usize + self.henchmen.len()
    }
}
