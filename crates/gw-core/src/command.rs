//! What a bot can tell the game to do.

use crate::{
    AgentId, AttributeId, BuffId, DialogId, Faction, Gold, HeroBehaviour, HeroId, HeroIndex,
    ItemId, MapId, Member, Position, Profession, QuestId, SkillId, SkillSlot, TitleId, WeaponSet,
};

/// One command to the game. Grows with what the bots need.
///
/// Sending one is no proof that it happened: the game can throw it away. Check the result.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Walk to a point in a straight line, as a click on the ground does.
    Move(Position),
    /// Stop walking, attacking or using a skill.
    CancelAction,
    ChangeTarget(AgentId),
    /// Show the target to the party, so that the heroes attack it.
    CallTarget(AgentId),
    Attack(AgentId),
    UseSkill {
        slot: SkillSlot,
        /// `None`: the player.
        target: Option<AgentId>,
    },
    /// Go to an NPC and talk to it.
    TalkTo(AgentId),
    /// Walk behind another player, until the next command.
    FollowPlayer(AgentId),
    /// Choose an answer in the open dialog.
    Dialog(DialogId),
    /// Take a quest out of the log, wherever the player is.
    AbandonQuest(QuestId),
    /// Make a quest of the log the active one, whose marker the game shows.
    SetActiveQuest(QuestId),
    /// Send a hero to a point, or call it back with `None`.
    FlagHero {
        hero: HeroIndex,
        at: Option<Position>,
    },
    /// Send all heroes to a point, or take this flag back with `None`. The flags of single heroes stay.
    FlagParty(Option<Position>),
    /// Tell a hero to use a skill now.
    UseHeroSkill {
        hero: HeroIndex,
        slot: SkillSlot,
        /// `None`: the hero itself.
        target: Option<AgentId>,
    },
    /// Stop maintaining an enchantment, one of [`crate::Game::maintained`].
    DropBuff(BuffId),
    /// From now on [`crate::Game::dialog`] tells what NPCs offer. This changes the game, so only bots that need it ask for it.
    WatchDialogs,
    /// From now on [`crate::Game::whispers`] counts them. This changes the game, so it is only sent if the user wants it.
    WatchWhispers,
    /// From now on [`crate::Game::fight_news`] tells what the server says about fights. This changes the game, so it is only
    /// sent for a recording.
    WatchFights,
    /// What the friends of the player see. Nothing tells whether it worked.
    SetStatus(OnlineStatus),
    /// Open the window of the storage chest, wherever the player is. In explorable areas it can only be looked at.
    OpenStorage,
    /// Draw the game or not. It goes on without drawing, for clients that nobody looks at.
    SetRendering(bool),
    /// The game ignores it in the first moments of a cinematic.
    SkipCinematic,
    SetDifficulty(Difficulty),
    Travel {
        map: MapId,
        region: Region,
        /// Of the district among those with this region and language. 0: the game chooses.
        number: u32,
        language: Language,
    },
    /// Enter the challenge or mission of the outpost the player is in, as its button does.
    EnterChallenge,
    /// Go back to the outpost after the party was defeated.
    ReturnToOutpost,
    /// Give up. The party is defeated once everyone has done so.
    Resign,
    /// Ask the server where the player really is, with `/stuck`. It frees one that hangs somewhere. Too many of them can get
    /// an account banned, so only `gw_engine::farm::Unstuck` sends it.
    Stuck,
    /// Kneel, with `/kneel`. In front of the statue of a god, its champion appears then.
    Kneel,

    // Teams and builds. Most only work in outposts
    AddHero(HeroId),
    KickHero(HeroId),
    KickAllHeroes,
    /// One of [`crate::Game::henchmen`].
    AddHenchman(AgentId),
    /// One of [`crate::Party::henchmen`].
    KickHenchman(AgentId),
    /// Leave the other players and the henchmen.
    LeaveParty,
    /// Ask the player with this name to join the party, with `/invite`. Both have to be in the same outpost and district.
    Invite(String),
    /// Join the party with this ID, after an invitation from there. See [`crate::Game::party_id`].
    AcceptInvite(u32),
    SetHeroBehaviour {
        hero: HeroIndex,
        behaviour: HeroBehaviour,
    },
    /// Switch a skill off if the hero uses it by itself, and on if not. See [`crate::SkillbarSlot::disabled`].
    ToggleHeroSkill {
        hero: HeroIndex,
        slot: SkillSlot,
    },
    LoadSkillbar {
        of: Member,
        /// `None` leaves the slot empty.
        skills: [Option<SkillId>; 8],
    },
    ChangeSecondProfession {
        of: Member,
        to: Profession,
    },
    /// Raise an attribute by one rank.
    IncreaseAttribute {
        of: Member,
        attribute: AttributeId,
    },
    /// Lower an attribute by one rank.
    DecreaseAttribute {
        of: Member,
        attribute: AttributeId,
    },
    /// `None` hides the title.
    ShowTitle(Option<TitleId>),
    ChangeWeaponSet(WeaponSet),

    // Items, gold and chests
    /// As a double click does.
    UseItem(ItemId),
    /// Walk to an item on the ground and pick it up.
    PickUp(AgentId),
    DropItem {
        item: ItemId,
        count: u32,
    },
    MoveItem {
        item: ItemId,
        /// See [`crate::Bag::id`].
        bag: u32,
        /// Counted from 1.
        slot: u8,
    },
    EquipItem(ItemId),
    /// Move gold between the character and the storage chest. Both are what there should be afterwards.
    ChangeGold(Gold),
    /// Walk to a chest or signpost and use it.
    GoToObject(AgentId),
    /// Open the chest in front of the player, with a lockpick.
    OpenChest,
    /// Hand in [`Command::DONATION`] faction points. An NPC of that side has to be there, with its dialog open.
    DonateFaction(Faction),
    /// Put down what the player carries in both hands.
    DropBundle,
    /// Get the bonus items of the account, with `/bonus`. Nobody else sees it.
    BonusItems,

    // Kits, merchants and traders. Selling and salvaging cannot be undone
    IdentifyItem {
        item: ItemId,
        kit: ItemId,
    },
    /// Begin to salvage one piece. Nothing is lost before [`Command::SalvageMaterials`].
    StartSalvage {
        item: ItemId,
        kit: ItemId,
    },
    /// Turn the piece of the last [`Command::StartSalvage`] into materials.
    SalvageMaterials,
    /// Sell to a merchant, whose window has to be open.
    SellItem {
        item: ItemId,
        count: u32,
        /// For all pieces together.
        price: u32,
    },
    /// Buy one of [`crate::Game::wares`].
    BuyItem {
        ware: ItemId,
        count: u32,
        /// For all pieces together.
        price: u32,
    },
    /// Have a crafter, whose window has to be open, make one of [`crate::Game::wares`].
    CraftItem {
        ware: ItemId,
        /// Gold for it.
        price: u32,
        /// How many pieces of which stacks it is made of.
        materials: Vec<(ItemId, u32)>,
    },
    /// Ask a trader, whose window has to be open. The answer is [`crate::Game::quote`].
    AskPrice {
        item: ItemId,
        deal: Deal,
    },
    /// Buy or sell what the trader was asked for last, at the price it named.
    AcceptPrice(Deal),
}

/// The original also knows 2, do not disturb, and 3, away.
// GWA2.au3: SetPlayerStatus
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnlineStatus {
    Offline = 0,
    Online = 1,
}

/// From the side of the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deal {
    Buy,
    Sell,
}

impl Command {
    // GWA2.au3: DonateFaction
    pub const DONATION: u32 = 5_000;

    /// Whether the game needs a moment for the party afterwards: it changes who is in it, what they can do, their mode or their outpost.
    pub fn unsettles_party(&self) -> bool {
        matches!(
            self,
            Self::SetDifficulty(_)
                | Self::Travel { .. }
                | Self::AddHero(_)
                | Self::KickHero(_)
                | Self::KickAllHeroes
                | Self::AddHenchman(_)
                | Self::KickHenchman(_)
                | Self::LeaveParty
                | Self::Invite(_)
                | Self::AcceptInvite(_)
                | Self::SetHeroBehaviour { .. }
                | Self::ToggleHeroSkill { .. }
                | Self::LoadSkillbar { .. }
                | Self::ChangeSecondProfession { .. }
                | Self::IncreaseAttribute { .. }
                | Self::DecreaseAttribute { .. }
        )
    }
}

// GWA2_ID.au3: region Modes
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Normal = 0,
    Hard = 1,
}

/// Part of the world a district belongs to, as the game has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region(pub i32);

/// Language of a district, as the game has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Language(pub u32);

/// The district a player is in, among all of its outpost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExactDistrict {
    pub region: Region,
    pub number: u32,
    pub language: Language,
}

/// District the user wants to travel to.
// GWA2_ID.au3: DISTRICT_NAMES and DISTRICT_AND_REGION_IDS
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum District {
    English,
    French,
    German,
    Italian,
    Polish,
    Russian,
    Spanish,
    America,
    China,
    Japan,
    Korea,
    International,
}

impl District {
    /// In the order of the original. Its random districts are parts of this list.
    // Utils.au3: RandomDistrictTravel. Europe is 0 to 6, America with International 7 and 8, Asia 9 to 11
    pub const ALL: [Self; 12] = [
        Self::English,
        Self::French,
        Self::German,
        Self::Italian,
        Self::Spanish,
        Self::Polish,
        Self::Russian,
        Self::America,
        Self::International,
        Self::China,
        Self::Japan,
        Self::Korea,
    ];

    pub fn region(self) -> Region {
        Region(match self {
            Self::America => 0,
            Self::Korea => 1,
            Self::English
            | Self::French
            | Self::German
            | Self::Italian
            | Self::Polish
            | Self::Russian
            | Self::Spanish => 2,
            Self::China => 3,
            Self::Japan => 4,
            Self::International => -2,
        })
    }

    pub fn language(self) -> Language {
        Language(match self {
            Self::French => 2,
            Self::German => 3,
            Self::Italian => 4,
            Self::Spanish => 5,
            Self::Polish => 9,
            Self::Russian => 10,
            Self::English
            | Self::America
            | Self::China
            | Self::Japan
            | Self::Korea
            | Self::International => 0,
        })
    }
}
