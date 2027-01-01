//! Builds: professions, attribute points and skills, and how heroes behave.

use crate::{AttributeId, Profession, SkillId};

/// What a member of the party plays, or shall play.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Build {
    pub primary: Profession,
    /// `None`: it has none, or any will do.
    pub secondary: Option<Profession>,
    /// Attributes and their ranks without runes. One that is not in here has rank 0, or any will do.
    pub attributes: Vec<(AttributeId, u32)>,
    /// `None` for an empty slot.
    pub skills: [Option<SkillId>; 8],
}

impl Build {
    /// Highest rank that points can give.
    // GWA2.au3: LoadAttributes
    pub const MAX_RANK: u32 = 12;

    /// Rank of an attribute without runes.
    pub fn rank(&self, attribute: AttributeId) -> u32 {
        self.attributes
            .iter()
            .find(|(id, _)| *id == attribute)
            .map_or(0, |(_, rank)| *rank)
    }
}

/// The skills that the character has learned, for itself, and the points for more. Heroes play what the account has unlocked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SkillBook {
    /// One bit for each ID, as the game keeps them.
    pub known: Vec<u32>,
    /// Each skill of a trainer costs one.
    pub points: u32,
    /// All that the character has ever got.
    pub earned: u32,
}

impl SkillBook {
    pub fn knows(&self, skill: SkillId) -> bool {
        let word = self.known.get(skill.0 as usize / 32);
        word.is_some_and(|word| word >> (skill.0 % 32) & 1 != 0)
    }

    pub fn add(&mut self, skill: SkillId) {
        let place = skill.0 as usize / 32;
        if self.known.len() <= place {
            self.known.resize(place + 1, 0);
        }
        if let Some(word) = self.known.get_mut(place) {
            *word |= 1 << (skill.0 % 32);
        }
    }
}

/// What a hero does by itself.
// GWA2_ID.au3: ID_HERO_FIGHTING and the ones after it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeroBehaviour {
    Fight = 0,
    Guard = 1,
    Avoid = 2,
}

/// One of the four weapon sets: 1 to 4.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeaponSet(u8);

impl WeaponSet {
    pub const FIRST: Self = Self(1);

    /// `None` unless it is 1 to 4.
    pub fn new(set: u8) -> Option<Self> {
        (1..=4).contains(&set).then_some(Self(set))
    }

    /// 1 to 4.
    pub fn number(self) -> u8 {
        self.0
    }
}

impl Profession {
    /// The attribute that only this profession has as its first one.
    // GWA2.au3: GetProfPrimaryAttribute
    pub fn primary_attribute(self) -> AttributeId {
        AttributeId(match self {
            Self::Warrior => 17,
            Self::Ranger => 23,
            Self::Monk => 16,
            Self::Necromancer => 6,
            Self::Mesmer => 0,
            Self::Elementalist => 12,
            Self::Assassin => 35,
            Self::Ritualist => 36,
            Self::Paragon => 40,
            Self::Dervish => 44,
        })
    }

    /// All its attributes, with the primary one.
    // GWA2_ID.au3: ATTRIBUTES_BY_PROFESSION_MAP
    pub fn attributes(self) -> impl Iterator<Item = AttributeId> {
        let ids: &[u32] = match self {
            Self::Warrior => &[17, 18, 19, 20, 21],
            Self::Ranger => &[22, 23, 24, 25],
            Self::Monk => &[13, 14, 15, 16],
            Self::Necromancer => &[4, 5, 6, 7],
            Self::Mesmer => &[0, 1, 2, 3],
            Self::Elementalist => &[8, 9, 10, 11, 12],
            Self::Assassin => &[29, 30, 31, 35],
            Self::Ritualist => &[32, 33, 34, 36],
            Self::Paragon => &[37, 38, 39, 40],
            Self::Dervish => &[41, 42, 43, 44],
        };
        ids.iter().copied().map(AttributeId)
    }
}
