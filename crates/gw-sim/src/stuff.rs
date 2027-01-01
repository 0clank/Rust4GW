//! Items of the simulated game.

use std::sync::Arc;
use std::time::Duration;

use gw_core::{Item, ItemId, ModelId, SkillId};

use crate::summons::{Called, Summons};

/// An item, or a stack of them, and what using it does here.
#[derive(Clone, Debug, PartialEq)]
pub struct Stuff {
    /// Its ID is given when it comes into the game.
    pub(crate) item: Item,
    pub(crate) effects: Vec<(SkillId, Duration)>,
    pub(crate) own_effects: Vec<(SkillId, Duration)>,
    pub(crate) morale: Option<Morale>,
    /// Points of alcohol.
    pub(crate) alcohol: u32,
    pub(crate) is_lasting: bool,
    pub(crate) is_bundle: bool,
    /// For a kit: how much of its value each use takes.
    pub(crate) per_use: Option<u32>,
    /// What comes of one piece when it is salvaged.
    pub(crate) materials: Vec<(ModelId, u32)>,
    pub(crate) summons: Called,
    pub(crate) tool: Option<Tool>,
    /// What it becomes when it has captured a skeleton.
    pub(crate) captures: Option<Box<Stuff>>,
    /// What a mission calls it.
    pub(crate) name: Option<Arc<str>>,
    /// Since it was put down the last time. For an urn: how much damage whoever carries it has taken. For a spear: how many have
    /// died near it.
    pub(crate) charge: f32,
    /// A spear that nobody has taken yet.
    pub(crate) strikes_party: bool,
}

/// What a bundle is good for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tool {
    Torch,
    FlameStaff,
    Urn,
    Spear,
    SmokeCanister,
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
            own_effects: Vec::new(),
            morale: None,
            alcohol: 0,
            is_lasting: false,
            is_bundle: false,
            per_use: None,
            materials: Vec::new(),
            summons: None,
            tool: None,
            captures: None,
            name: None,
            charge: 0.0,
            strikes_party: false,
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

    /// What a merchant pays for one piece. It asks for twice as much.
    pub fn value(mut self, value: u32) -> Self {
        self.item.value = value;
        self
    }

    /// Bits as the game has them, in addition to those that are set.
    pub fn interaction(mut self, bits: u32) -> Self {
        self.item.interaction |= bits;
        self
    }

    pub fn dye(mut self, dye: u32) -> Self {
        self.item.dye = dye;
        self
    }

    /// In a weapon set, or worn.
    pub fn equipped(mut self) -> Self {
        self.item.equipped = 1;
        self
    }

    pub fn customised(mut self) -> Self {
        self.item.is_customised = true;
        self
    }

    /// A kit to identify or to salvage. Each use takes this much of its value, and with the last one it is gone.
    pub fn kit(model: ModelId, uses: u32, per_use: u32) -> Self {
        let mut kit = Self::new(model).value(uses * per_use);
        kit.per_use = Some(per_use);
        kit
    }

    /// Salvaging one piece gives this many of a material.
    pub fn salvages_into(mut self, material: ModelId, count: u32) -> Self {
        self.item.has_materials = true;
        self.materials.push((material, count));
        self
    }

    /// Using it gives this effect to the player and the heroes.
    pub fn effect(mut self, skill: SkillId, time: Duration) -> Self {
        self.effects.push((skill, time));
        self
    }

    /// Using it gives this effect only to the player, until it dies.
    // https://wiki.guildwars.com/wiki/Death: all effects of consumables end then, except for those of consets and Lunar Fortunes
    pub fn own_effect(mut self, skill: SkillId, time: Duration) -> Self {
        self.own_effects.push((skill, time));
        self
    }

    /// Using it calls allies.
    pub fn summons(mut self, summons: Summons) -> Self {
        self.summons = Some(Arc::new(summons));
        self
    }

    /// Using it raises the morale, up to 10.
    pub fn raises_morale(mut self, percent: i32, for_party: bool) -> Self {
        self.morale = Some(Morale { percent, for_party });
        self
    }

    /// The player is drunk of it, a minute longer for each point.
    pub fn alcohol(mut self, points: u32) -> Self {
        self.alcohol = points;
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

    /// A bundle that lights the braziers of [`crate::Map::braziers`] while it burns itself.
    // https://wiki.guildwars.com/wiki/Torch
    pub fn torch(mut self) -> Self {
        self.tool = Some(Tool::Torch);
        self.bundle()
    }

    /// A bundle that burns [`crate::Map::web`], and spells of Fire Magic recharge in half the time.
    // https://wiki.guildwars.com/wiki/Asura_Flame_Staff
    pub fn flame_staff(mut self) -> Self {
        self.tool = Some(Tool::FlameStaff);
        self.bundle()
    }

    /// A bundle that damage to whoever carries it makes stronger. Once it is put down, it shields those who are near, and there is a new one.
    // https://wiki.guildwars.com/wiki/Urn_of_Saint_Viktor
    pub fn urn(mut self) -> Self {
        self.tool = Some(Tool::Urn);
        self.bundle()
    }

    /// A bundle that deaths near it make stronger, also while it lies on the ground. Once it is put down, it hurts the foes who are near,
    /// and there is a new one.
    // https://wiki.guildwars.com/wiki/Spear_of_Archemorus
    pub fn spear(mut self) -> Self {
        self.tool = Some(Tool::Spear);
        self.bundle()
    }

    /// A bundle that shows some allies where to shoot while it lies on the ground, see [`SimSkill::at_smoke`](crate::SimSkill::at_smoke).
    // https://wiki.guildwars.com/wiki/Smoke_Canister
    pub fn smoke_canister(mut self) -> Self {
        self.tool = Some(Tool::SmokeCanister);
        self.bundle()
    }

    /// Until the player has taken it for the first time, this spear strikes the party instead of its foes: once enough have died near it,
    /// and again and again if the party stays there although it could take it.
    // https://wiki.guildwars.com/wiki/Archemorus%27_Strike
    pub fn strikes_party(mut self) -> Self {
        self.strikes_party = true;
        self
    }

    /// What the steps of a [`crate::mission::Mission`] call it.
    pub fn named(mut self, name: &str) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Captures a nearly dead or dead skeleton near the player, and becomes this then.
    // https://wiki.guildwars.com/wiki/Everlasting_Mobstopper
    pub fn captures(mut self, captured: Self) -> Self {
        self.captures = Some(Box::new(captured));
        self
    }
}
