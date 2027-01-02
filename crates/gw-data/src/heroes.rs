//! Heroes.

use gw_core::{HeroId, Profession};

pub use crate::generated::heroes::HEROES;

/// One hero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hero {
    pub id: HeroId,
    /// Such as `GENERAL_MORGAHN`.
    pub name: &'static str,
    /// Such as `General Morgahn`.
    pub display_name: &'static str,
    /// `None` for mercenary heroes: each account has its own.
    pub profession: Option<Profession>,
}

impl Hero {
    /// Another character of the account, who comes along as a hero.
    pub fn is_mercenary(&self) -> bool {
        self.name.starts_with("MERCENARY_HERO")
    }
}

/// Finds a hero by either name: bot files use the one that is shown.
pub fn by_name(name: &str) -> Option<&'static Hero> {
    HEROES
        .iter()
        .find(|hero| hero.name == name || hero.display_name == name)
}

pub fn by_id(id: HeroId) -> Option<&'static Hero> {
    HEROES.iter().find(|hero| hero.id == id)
}
