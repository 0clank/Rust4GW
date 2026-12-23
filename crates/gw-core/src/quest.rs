//! The quests in the log.

use crate::QuestId;

/// A quest in the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quest {
    pub id: QuestId,
    /// How far it is, as the game has it: bits such as [`Quest::REWARD`].
    pub state: u32,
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
