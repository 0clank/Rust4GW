//! Quests.

use crate::QuestId;
use crate::generated::quests::DISPLAY_NAMES;
pub use crate::generated::quests::QUESTS;

/// A quest by its name in the bot files, such as `MISSING_DAUGHTER`, or in the game, such as `Missing Daughter`. `None` also if
/// several have that name in the game.
pub fn by_name(name: &str) -> Option<QuestId> {
    if let Some(quest) = QUESTS.id(&format!("QUEST_{name}")) {
        return Some(quest);
    }
    let name = name.trim().replace('\u{2019}', "'");
    let mut named = DISPLAY_NAMES
        .iter()
        .filter(|(_, other)| other.eq_ignore_ascii_case(&name));
    let (quest, _) = named.next()?;
    named.next().is_none().then_some(*quest)
}

/// Name for the window, such as `Wayfarer's Reverie: Tyria`. Some quests have none.
// GWA2_ID_Quests.au3: $QUEST_NAMES_FROM_IDS
pub fn display_name(id: QuestId) -> Option<&'static str> {
    let index = DISPLAY_NAMES.binary_search_by_key(&id, |(id, _)| *id);
    index.ok().map(|index| DISPLAY_NAMES[index].1)
}
