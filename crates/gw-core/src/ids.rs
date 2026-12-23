//! IDs of the game, each with its own type so that they cannot be mixed up.

use std::fmt;

macro_rules! ids {
    ($($(#[$doc:meta])* $name:ident;)*) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub u32);

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    )*};
}

ids! {
    /// A map: outposts and explorable areas alike.
    MapId;
    /// An agent on the current map. Means something else after a map change.
    AgentId;
    /// The kind of a foe or NPC, or of an item.
    ModelId;
    /// A skill.
    SkillId;
    /// An item in the inventory or on the ground.
    ItemId;
    /// An answer in the dialog of an NPC.
    DialogId;
    /// A quest in the log.
    QuestId;
    /// A hero, such as Koss. The same in every party, unlike [`HeroIndex`].
    HeroId;
    /// An attribute, such as Fast Casting.
    AttributeId;
    /// A title track.
    TitleId;
    /// An enchantment that somebody maintains. Another one each time the skill is used.
    BuffId;
}

/// Place on a skill bar: 1 to 8, as players and bots count. The game counts from 0, see [`SkillSlot::index`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SkillSlot(u8);

impl SkillSlot {
    /// `None` unless it is 1 to 8.
    pub fn new(slot: u8) -> Option<Self> {
        (1..=8).contains(&slot).then_some(Self(slot))
    }

    /// All slots, from 1 to 8.
    pub fn all() -> impl Iterator<Item = Self> {
        (1..=8).map(Self)
    }

    /// 1 to 8.
    pub fn number(self) -> u8 {
        self.0
    }

    /// 0 to 7, as the game counts.
    pub fn index(self) -> usize {
        usize::from(self.0) - 1
    }
}

/// Place of a hero in the party: 1 to 7. The player would be 0 in the original and is [`crate::Member::Player`] here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HeroIndex(u8);

impl HeroIndex {
    /// `None` unless it is 1 to 7.
    pub fn new(index: u8) -> Option<Self> {
        (1..=7).contains(&index).then_some(Self(index))
    }

    /// 1 to 7.
    pub fn number(self) -> u8 {
        self.0
    }

    /// 0 to 6, for lists.
    pub fn index(self) -> usize {
        usize::from(self.0) - 1
    }
}

/// Profession. The numbers are those of the game.
// GWA2_ID.au3: region Professions
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Profession {
    Warrior = 1,
    Ranger = 2,
    Monk = 3,
    Necromancer = 4,
    Mesmer = 5,
    Elementalist = 6,
    Assassin = 7,
    Ritualist = 8,
    Paragon = 9,
    Dervish = 10,
}

impl Profession {
    pub const ALL: [Self; 10] = [
        Self::Warrior,
        Self::Ranger,
        Self::Monk,
        Self::Necromancer,
        Self::Mesmer,
        Self::Elementalist,
        Self::Assassin,
        Self::Ritualist,
        Self::Paragon,
        Self::Dervish,
    ];

    /// `None` for 0 (unknown to the game, or no second profession) and for anything else that is not a profession.
    pub fn from_id(id: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|p| *p as u32 == id)
    }

    /// Lower case, as in the bot files.
    pub fn name(self) -> &'static str {
        match self {
            Self::Warrior => "warrior",
            Self::Ranger => "ranger",
            Self::Monk => "monk",
            Self::Necromancer => "necromancer",
            Self::Mesmer => "mesmer",
            Self::Elementalist => "elementalist",
            Self::Assassin => "assassin",
            Self::Ritualist => "ritualist",
            Self::Paragon => "paragon",
            Self::Dervish => "dervish",
        }
    }

    /// Finds a profession by its name, in any case.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|p| p.name().eq_ignore_ascii_case(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_slots_are_1_to_8_for_bots_and_0_to_7_in_the_game() {
        assert_eq!(SkillSlot::new(0), None);
        assert_eq!(SkillSlot::new(9), None);
        assert_eq!(SkillSlot::new(1).map(SkillSlot::index), Some(0));
        assert_eq!(SkillSlot::all().last().map(SkillSlot::index), Some(7));
    }

    #[test]
    fn hero_places_are_1_to_7() {
        assert_eq!(HeroIndex::new(0), None);
        assert_eq!(HeroIndex::new(8), None);
        assert_eq!(HeroIndex::new(7).map(HeroIndex::index), Some(6));
    }

    #[test]
    fn professions_by_number_and_name() {
        assert_eq!(Profession::from_id(0), None);
        assert_eq!(Profession::from_id(11), None);
        assert_eq!(Profession::from_id(5), Some(Profession::Mesmer));
        assert_eq!(Profession::from_name("Dervish"), Some(Profession::Dervish));
        assert_eq!(Profession::from_name("any"), None);
    }
}
