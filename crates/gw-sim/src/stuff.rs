//! Items of the simulated game.

use std::time::Duration;

use gw_core::{Item, ItemId, ModelId, SkillId};

/// An item, or a stack of them, and what using it does here.
#[derive(Clone, Debug, PartialEq)]
pub struct Stuff {
    /// Its ID is given when it comes into the game.
    pub(crate) item: Item,
    pub(crate) effects: Vec<(SkillId, Duration)>,
    pub(crate) morale: Option<Morale>,
    pub(crate) is_lasting: bool,
    pub(crate) is_bundle: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Morale {
    pub percent: i32,
    pub for_party: bool,
}

impl Stuff {
    // GWA2_ID_Items.au3: ID_MONEY
    pub(crate) const MONEY: ModelId = ModelId(2511);
    // GWA2_ID_Items.au3: ID_LOCKPICK
    pub(crate) const LOCKPICK: ModelId = ModelId(22751);

    /// One piece that does not stack and does nothing.
    pub fn new(model: ModelId) -> Self {
        Self {
            item: Item::new(ItemId(0), model),
            effects: Vec::new(),
            morale: None,
            is_lasting: false,
            is_bundle: false,
        }
    }

    /// Goes to the purse, not into a bag.
    pub fn gold(amount: u32) -> Self {
        let mut gold = Self::new(Self::MONEY);
        gold.item.quantity = amount;
        gold
    }

    pub fn lockpicks(count: u32) -> Self {
        Self::new(Self::LOCKPICK).stack(count)
    }

    /// A stack of this many. Stacks go together up to 250.
    pub fn stack(mut self, count: u32) -> Self {
        self.item.quantity = count;
        self.item.interaction |= Item::STACKABLE;
        self
    }

    /// The type, as the game has it.
    pub fn kind(mut self, kind: u32) -> Self {
        self.item.kind = kind;
        self
    }

    /// The number of the colour, as the game has it.
    pub fn rarity(mut self, rarity: u32) -> Self {
        self.item.rarity = Some(rarity);
        self
    }

    pub fn mods(mut self, mods: &[u8]) -> Self {
        self.item.mods = mods.to_vec();
        self
    }

    /// Using it gives this effect to the player and the heroes.
    pub fn effect(mut self, skill: SkillId, time: Duration) -> Self {
        self.effects.push((skill, time));
        self
    }

    /// Using it raises the morale, up to 10.
    pub fn raises_morale(mut self, percent: i32, for_party: bool) -> Self {
        self.morale = Some(Morale { percent, for_party });
        self
    }

    /// Stays when it is used.
    pub fn lasting(mut self) -> Self {
        self.is_lasting = true;
        self
    }

    /// Is carried in both hands, not in a bag.
    pub fn bundle(mut self) -> Self {
        self.is_bundle = true;
        self
    }
}
