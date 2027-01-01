//! The quests in the log.

use crate::{Position, QuestId};

/// A quest in the log.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quest {
    pub id: QuestId,
    /// How far it is, as the game has it: bits such as [`Quest::REWARD`].
    pub state: u32,
    /// Where the game points to on the map, to go on with it. Only right for the active quest: that of another one is from when it was
    /// the active one. `None` if there is none.
    pub marker: Option<Position>,
}

impl Quest {
    // GWA2_ID_Quests.au3: ID_QUEST_ACTIVE
    pub const ACTIVE: u32 = 0x1;
    /// Done, and somebody waits with the reward.
    // GWA2_ID_Quests.au3: ID_QUEST_REWARD
    pub const REWARD: u32 = 0x2;

    // Utils.au3: IsQuestReward
    pub fn has_reward(&self) -> bool {
        self.state & Self::REWARD != 0
    }
}
