//! Quests.

use crate::QuestId;
use crate::generated::quests::DISPLAY_NAMES;
pub use crate::generated::quests::QUESTS;

/// Name for the window, such as `Wayfarer's Reverie: Tyria`. Some quests have none.
// GWA2_ID_Quests.au3: $QUEST_NAMES_FROM_IDS
pub fn display_name(id: QuestId) -> Option<&'static str> {
    let index = DISPLAY_NAMES.binary_search_by_key(&id, |(id, _)| *id);
    index.ok().map(|index| DISPLAY_NAMES[index].1)
}
