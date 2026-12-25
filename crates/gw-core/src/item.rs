//! Items, the bags they are in, gold, and effects.

use std::time::Duration;

use crate::{AgentId, ItemId, ModelId, SkillId};

/// An item as it was when it was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: ItemId,
    /// Only while it lies on the ground.
    pub agent: Option<AgentId>,
    /// What it is. A few items share one.
    pub model: ModelId,
    /// What sort of item it is, as the game has it.
    // GWA2_ID_Items.au3: region Item Type IDs
    pub kind: u32,
    /// The number of the colour of its name, as the game has it. `None` if it has no name yet.
    // GWA2.au3: GetRarity
    pub rarity: Option<u32>,
    /// Colour of a dye, as the game has it.
    pub dye: u32,
    /// Bits as the game has them: see the constants of [`Item`].
    pub interaction: u32,
    pub quantity: u32,
    /// Its modifiers, such as damage, requirement and upgrades. 4 bytes each, as the game has them.
    // GWA2.au3: GetModStruct
    pub mods: Vec<u8>,
    /// What a merchant pays for one piece. For a kit it says how often it can still be used.
    pub value: u32,
    /// Not 0 if it is in a weapon set or worn. In the material storage it counts 256 pieces each.
    // Utils-Storage.au3: CheckStoreWeapon, StoreItemInXunlaiStorage
    pub equipped: u32,
    /// Made to fit one character.
    pub is_customised: bool,
    /// Whether it can be salvaged for materials.
    pub has_materials: bool,
}

impl Item {
    // GWA2.au3: IsStackable
    pub const STACKABLE: u32 = 0x80000;
    // GWA2.au3: IsBasicMaterial
    pub const BASIC_MATERIAL: u32 = 0x20;
    // GWA2.au3: IsIdentified
    pub const IDENTIFIED: u32 = 0x1;
    // Utils-Storage.au3: IsInscribable
    pub const INSCRIBABLE: u32 = 0x0800_0000;

    /// One piece with nothing known but these. Tests and `gw-sim` set the rest.
    pub fn new(id: ItemId, model: ModelId) -> Self {
        Self {
            id,
            agent: None,
            model,
            kind: 0,
            rarity: None,
            dye: 0,
            interaction: 0,
            quantity: 1,
            mods: Vec::new(),
            value: 0,
            equipped: 0,
            is_customised: false,
            has_materials: false,
        }
    }

    pub fn is_stackable(&self) -> bool {
        self.interaction & Self::STACKABLE != 0
    }

    /// Items that never have anything to find out count as unidentified in the game too.
    pub fn is_identified(&self) -> bool {
        self.interaction & Self::IDENTIFIED != 0
    }

    pub fn is_inscribable(&self) -> bool {
        self.interaction & Self::INSCRIBABLE != 0
    }
}

/// What a hero or somebody else wears and holds, as far as the game tells.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeroItems {
    /// The items in its hands. They can be missing in `items` if the game does not have them.
    pub weapon: Option<ItemId>,
    pub offhand: Option<ItemId>,
    pub items: Vec<Item>,
}

/// Number of a bag: 1 to 21, as players and bots count.
// Utils-Storage.au3: the bags that are passed to GetBag
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BagIndex(u8);

impl BagIndex {
    /// Only takes weapons and armour.
    pub const EQUIPMENT_PACK: Self = Self(5);
    /// The part of the storage chest with one slot for each material.
    // GWA2.au3: GetBag
    pub const MATERIALS: Self = Self(6);

    /// `None` unless it is 1 to 21.
    pub fn new(index: u8) -> Option<Self> {
        (1..=21).contains(&index).then_some(Self(index))
    }

    /// What the character carries: the backpack, the belt pouch, two bags and the equipment pack.
    pub fn carried() -> impl DoubleEndedIterator<Item = Self> {
        (1..=5).map(Self)
    }

    /// The panes of the storage chest.
    pub fn storage() -> impl DoubleEndedIterator<Item = Self> {
        (8..=21).map(Self)
    }

    /// 1 to 21.
    pub fn number(self) -> u8 {
        self.0
    }
}

/// A bag and what is in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bag {
    pub index: BagIndex,
    /// How the game calls it in commands.
    pub id: u32,
    /// Number of slots.
    pub size: usize,
    /// The slots without an item, counted from 1.
    pub free: Vec<u8>,
    /// Each with its slot, counted from 1. A slot whose item could not be read is missing here and in `free`.
    pub items: Vec<(u8, Item)>,
}

impl Bag {
    /// Whether every slot could be read. If not, an item that is not found may still be there.
    pub fn is_complete(&self) -> bool {
        self.free.len() + self.items.len() == self.size
    }
}

/// Gold of the character and in the storage chest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gold {
    pub carried: u32,
    pub stored: u32,
}

impl Gold {
    // Utils-Storage.au3: WithdrawGold
    pub const MOST_CARRIED: u32 = 100_000;
    // Utils-Storage.au3: DepositGold
    pub const MOST_STORED: u32 = 1_000_000;
}

/// The answer of a trader to [`crate::Command::AskPrice`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quote {
    /// Another one means that there was a new answer.
    pub number: u32,
    /// The item it is for.
    pub item: ItemId,
    /// Gold for one piece, or for ten of a basic material.
    pub price: u32,
}

/// An effect on the player or a hero, such as that of a skill or a cupcake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActiveEffect {
    /// The skill it comes from. Items have one too.
    pub skill: SkillId,
    /// How long it lasts in all. `None` if the game has no time there.
    pub duration: Option<Duration>,
    /// When it began, as [`crate::Game::instance_time`] counts.
    pub began: Duration,
}
