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

impl DialogWindow {
    /// The options with this text, whatever their case. If none has it, those that have it somewhere in them. So there is more
    /// than one only if it does not say which is meant.
    pub fn offers_with(&self, text: &str) -> Vec<&DialogOffer> {
        let wanted = plain(text);
        let find = |fits: &dyn Fn(&str) -> bool| -> Vec<&DialogOffer> {
            let text_of = |offer: &DialogOffer| offer.text.as_deref().map(plain);
            let all = self.offers.iter();
            all.filter(|offer| text_of(offer).is_some_and(|text| fits(&text)))
                .collect()
        };
        let exact = find(&|text| text == wanted);
        if exact.is_empty() {
            find(&|text| text.contains(&wanted))
        } else {
            exact
        }
    }
}

/// For comparing: one kind of apostrophe, one space between words, and no capitals.
fn plain(text: &str) -> String {
    let words: Vec<_> = text.split_whitespace().collect();
    words
        .join(" ")
        .replace(['\u{2018}', '\u{2019}'], "'")
        .to_lowercase()
}

/// What a bot answers to an NPC.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Answer {
    Id(DialogId),
    /// What the window shows for it, in the language of the game, or a part of that: see [`DialogWindow::offers_with`]. Only
    /// known after somebody has sent [`crate::Command::WatchDialogs`].
    Text(String),
}

impl Answer {
    /// As it is written in a bot: `0x84`, or the text of the answer. `None` if it is neither, such as `84`, which is easily
    /// taken for a number of the first kind.
    pub fn read(text: &str) -> Option<Self> {
        if let Some(digits) = text.strip_prefix("0x") {
            let id = u32::from_str_radix(digits, 16).ok()?;
            return Some(Self::Id(DialogId(id)));
        }
        let is_text = text.chars().any(char::is_alphabetic);
        is_text.then(|| Self::Text(text.to_owned()))
    }
}

impl From<DialogId> for Answer {
    fn from(id: DialogId) -> Self {
        Self::Id(id)
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers of the options that this text means.
    fn meant(text: &str) -> Vec<u32> {
        // Seen in recordings, except the last
        let offers = [
            (3461, Some("Make me a Grasping Mask. (Pay 10 gold.)")),
            (6277, Some("Make me a Rudi Mask. (Pay 10 gold.)")),
            (128, Some("I\u{2019}ll be on  my way.")),
            (0, Some("Let's talk about something else.")),
            (1, Some("Make me a Rudi Mask")),
            (2, None),
        ];
        let window = DialogWindow {
            offers: offers
                .map(|(id, text)| DialogOffer {
                    id: DialogId(id),
                    text: text.map(str::to_owned),
                })
                .to_vec(),
            ..DialogWindow::default()
        };
        let found = window.offers_with(text).into_iter();
        found.map(|offer| offer.id.0).collect()
    }

    #[test]
    fn an_answer_is_found_by_its_text_or_a_part_of_it() {
        assert_eq!(meant("I'll be on my way."), [128]);
        assert_eq!(meant("grasping mask"), [3461]);
        assert_eq!(meant("Make me a Rudi Mask"), [1], "all of it, not a part");
        assert_eq!(meant("Pay 10 gold"), [3461, 6277]);
        assert_eq!(meant("Yes"), [0; 0]);
    }

    #[test]
    fn an_answer_is_a_number_or_a_text() {
        assert_eq!(Answer::read("0x84"), Some(Answer::Id(DialogId(0x84))));
        assert_eq!(Answer::read("Yes"), Some(Answer::Text("Yes".into())));
        for wrong in ["84", "0xyz", "", " ?"] {
            assert_eq!(Answer::read(wrong), None, "{wrong:?}");
        }
    }
}
