//! What the NPC says that the player talks to.

use crate::{AgentId, DialogId, ItemId};

/// The dialog window of the game.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DialogWindow {
    /// Grows whenever the window is opened, closed or gets another option. A dialog after which it stays did nothing that could
    /// be seen.
    pub messages: u32,
    /// Who speaks. `None` if the window is closed.
    pub npc: Option<AgentId>,
    /// What the NPC says, in the language of the game. `None` if the window is closed or the text is not known. It can have the
    /// name of the character in it.
    pub text: Option<String>,
    /// What can be chosen now. Empty if the window is closed.
    pub offers: Vec<DialogOffer>,
    /// The game gives the texts a moment after the window: false while some are still to come.
    pub complete: bool,
}

/// Something the player can choose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DialogOffer {
    pub id: DialogId,
    /// In the language of the game. `None` if it is not known.
    pub text: Option<String>,
}

/// Something whose name the game can be asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Named {
    /// An NPC or a foe. Players have none here.
    Agent(AgentId),
    /// What sort of item it is, without its number of pieces.
    Item(ItemId),
}

/// What sort of deal an NPC offers.
// Py4GW_Reforged_Native: include/GW/common/constants/constants.h TransactionType
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopKind {
    /// Sells for twice the value of an item.
    Merchant,
    /// Gives an item for others.
    Collector,
    /// Makes an item out of materials and gold.
    Crafter,
    Weaponsmith,
    /// Its prices change. It has to be asked for each: see [`crate::Command::AskPrice`].
    Trader,
    /// As the game has it.
    Other(u32),
}

impl ShopKind {
    pub fn from_id(id: u32) -> Self {
        match id {
            0x1 | 0xB => Self::Merchant,
            0x2 => Self::Collector,
            0x3 => Self::Crafter,
            0x4 => Self::Weaponsmith,
            0xC | 0xD => Self::Trader,
            other => Self::Other(other),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopEvent {
    /// The wares come a moment later: see [`crate::Game::wares`].
    Opened {
        /// `None` if the game does not say whose it is. It is that of the NPC the player has talked to last.
        npc: Option<AgentId>,
        kind: ShopKind,
    },
    /// So many wares are in the shop.
    Wares { count: u32 },
    /// A trader has named the price for one piece, or for ten of a basic material, to whoever asked.
    Price { item: ItemId, price: u32 },
}

/// What the game has told about shops.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShopNews {
    /// How many there were since somebody has sent [`crate::Command::WatchDialogs`].
    pub count: u32,
    /// The new ones, the oldest first.
    pub all: Vec<ShopEvent>,
}

/// The answers that the user has clicked, for recording.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DialogAnswers {
    /// How many there were since somebody has sent [`crate::Command::WatchDialogs`], which may have been another program.
    pub count: u32,
    /// The last of them, the oldest first. Never more than `count`.
    pub last: Vec<DialogId>,
}
