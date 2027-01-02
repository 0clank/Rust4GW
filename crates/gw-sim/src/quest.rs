//! Quests from the first word to the reward: who gives one, what there is to do for it, and what one gets, see [`Task`].
//!
//! Whoever has something to say about a quest offers it in the dialog window by itself, as in the game, and the marker of the active
//! quest shows where it goes on.
// https://wiki.guildwars.com/wiki/Quest

use std::ops::RangeInclusive;
use std::sync::Arc;

use gw_core::{DialogId, Faction, HeroId, MapId, ModelId, Position, QuestId, SkillId};

use crate::mission::Mission;
use crate::scenario::Character;

/// What the player can say about a quest. The number of the quest stands before these.
// GWA2_ID_Quests.au3 and Utils.au3: QuestDialog
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    Take = 0x01,
    Ask = 0x03,
    GoOn = 0x04,
    AskForReward = 0x06,
    Reward = 0x07,
}

impl Word {
    pub fn about(self, quest: QuestId) -> DialogId {
        DialogId(0x0080_0000 | quest.0 << 8 | self as u32)
    }
}

/// Somebody of this name on this map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub map: MapId,
    pub name: String,
}

/// Something to do for a quest, or something that comes by itself once everything before it is done.
#[derive(Clone)]
pub enum Part {
    /// The player tells this person to go on.
    Talk(Person),
    /// The same, with this bundle in the hands, which the person takes. It is a [thing](Mission::thing) of what was to do before, and that
    /// begins anew if it is lost: on another map it is gone.
    Hand { to: Person, what: Arc<str> },
    /// All of this happens on a map while it is the next thing to do, until the party has won it. If the party leaves before that, it
    /// begins anew the next time.
    Play { map: MapId, mission: Arc<Mission> },
    /// The party comes to this map.
    Reach(MapId),
    /// The player has so many faction points. It keeps them.
    Points(Faction, u32),
    /// The player has so many of an item. The reward takes them away.
    Bring {
        what: ModelId,
        count: u32,
        /// Each foe with this in its name leaves one until there are enough.
        from: Option<String>,
    },
    /// So many others are in the party.
    Company(usize),
    /// The player gets this hero.
    Hero(HeroId, Arc<Character>),
    /// Another quest is in the log from now on.
    Begins(QuestId),
    /// The quest ends, and nobody has to be asked for the reward.
    Ends,
}

/// What one gets for a quest.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reward {
    pub experience: u32,
    pub gold: u32,
    pub skill_points: u32,
    pub attribute_points: u32,
    pub points: Option<(Faction, u32)>,
    pub skills: Vec<SkillId>,
}

/// Where the marker of a quest is on each map, as long as one thing is the next to do. On other maps than the one where it is done,
/// this is the exit that leads there.
pub type Marks = Vec<(MapId, Position)>;

/// A quest that the player can do.
#[derive(Clone)]
pub struct Task {
    pub id: QuestId,
    pub name: String,
    /// `None` if it only comes by itself.
    pub from: Option<Person>,
    /// Quests that have to be done before.
    pub needs: Vec<QuestId>,
    /// Skills that the player learns as soon as it takes the quest, mostly because they help with it.
    pub teaches: Vec<SkillId>,
    /// One after the other.
    pub parts: Vec<(Part, Marks)>,
    /// Somebody goes along with the party during these parts, and not to another map. If the party leaves before the last of them is
    /// done, it has to begin again with the first.
    pub together: Option<RangeInclusive<usize>>,
    /// Who has the reward, when all of it is done. `None` if it ends by itself.
    pub to: Option<(Person, Marks)>,
    pub gives: Reward,
}
