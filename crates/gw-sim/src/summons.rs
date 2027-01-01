//! Allies that an item calls, such as a summoning stone. https://wiki.guildwars.com/wiki/Summoning_stone

use std::sync::Arc;
use std::time::Duration;

use gw_core::{ModelId, Profession, SkillId};

use crate::fight::{Aim, Fighter};
use crate::scenario::SimSkill;

/// An ally that fights with its own skills. It is no minion, and does not belong to the party.
#[derive(Clone, Debug)]
pub struct Summoned {
    pub(crate) fighter: Box<Fighter>,
    pub(crate) health: u32,
    pub(crate) reach: f32,
    pub(crate) skills: Vec<SimSkill>,
    pub(crate) profession: Option<Profession>,
    pub(crate) model: ModelId,
    pub(crate) is_fleshy: bool,
    pub(crate) leaves_corpse: bool,
    pub(crate) counts_as_created: bool,
}

impl Summoned {
    /// Its level is that of the fighter.
    pub fn new(fighter: Fighter, health: u32, reach: f32) -> Self {
        Self {
            fighter: Box::new(fighter),
            health,
            reach,
            skills: Vec::new(),
            profession: None,
            model: ModelId(0),
            is_fleshy: true,
            leaves_corpse: true,
            counts_as_created: false,
        }
    }

    pub fn skill(mut self, skill: SimSkill) -> Self {
        self.skills.push(skill);
        self
    }

    pub fn profession(mut self, profession: Profession) -> Self {
        self.profession = Some(profession);
        self
    }

    /// Its kind, as the game has it.
    pub fn model(mut self, model: ModelId) -> Self {
        self.model = model;
        self
    }

    pub fn has_skill_for_foes(&self) -> bool {
        self.skills.iter().any(|it| it.aim == Aim::Foe)
    }

    pub fn has_pet(&self) -> bool {
        self.fighter.pet.is_some()
    }

    /// It cannot bleed, be poisoned or get a disease, and leaves no corpse.
    pub fn not_fleshy(mut self) -> Self {
        self.is_fleshy = false;
        self.without_corpse()
    }

    /// Nobody can use its corpse.
    pub fn without_corpse(mut self) -> Self {
        self.leaves_corpse = false;
        self
    }

    /// What happens when its master creates a creature happens for it too.
    pub fn counts_as_created(mut self) -> Self {
        self.counts_as_created = true;
        self
    }
}

/// Whom a skill calls. https://wiki.guildwars.com/wiki/Ebon_Vanguard_Assassin_Support
#[derive(Clone, Debug)]
pub struct CalledAlly {
    pub(crate) ally: Arc<Summoned>,
    pub(crate) lasts: Duration,
    pub(crate) is_only_one: bool,
}

impl CalledAlly {
    pub fn new(ally: Arc<Summoned>, lasts: Duration) -> Self {
        Self {
            ally,
            lasts,
            is_only_one: false,
        }
    }

    /// It takes the place of the last one like this of the same master.
    pub fn only_one(mut self) -> Self {
        self.is_only_one = true;
        self
    }
}

/// Whom one use of an item calls. All of its parts come.
#[derive(Clone, Debug)]
pub struct Summons {
    pub(crate) parts: Vec<Part>,
    pub(crate) lasts: Duration,
    /// The effect that keeps the player from the next one, and for how long.
    pub(crate) sickness: (SkillId, Duration),
    pub(crate) only_below: Option<u8>,
}

#[derive(Clone, Debug)]
pub(crate) struct Part {
    pub from: Vec<Summoned>,
    pub count: usize,
    /// All of them are the same one.
    pub is_same: bool,
}

/// Only the same one is equal: it is there for the items that have it.
impl PartialEq for Summons {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Summons {
    pub fn new(lasts: Duration, sickness: (SkillId, Duration)) -> Self {
        Self {
            parts: Vec::new(),
            lasts,
            sickness,
            only_below: None,
        }
    }

    /// One of these, whichever it is.
    pub fn one_of(self, from: impl IntoIterator<Item = Summoned>) -> Self {
        self.each_one_of(1, from)
    }

    /// So many, and each can be another one of these.
    pub fn each_one_of(self, count: usize, from: impl IntoIterator<Item = Summoned>) -> Self {
        self.part(count, false, from)
    }

    /// So many that are all the same one of these.
    pub fn same_of(self, count: usize, from: impl IntoIterator<Item = Summoned>) -> Self {
        self.part(count, true, from)
    }

    fn part(
        mut self,
        count: usize,
        is_same: bool,
        from: impl IntoIterator<Item = Summoned>,
    ) -> Self {
        self.parts.push(Part {
            from: from.into_iter().collect(),
            count,
            is_same,
        });
        self
    }

    /// Characters of this level and above cannot use it.
    pub fn only_below(mut self, level: u8) -> Self {
        self.only_below = Some(level);
        self
    }
}

pub(crate) type Called = Option<Arc<Summons>>;
