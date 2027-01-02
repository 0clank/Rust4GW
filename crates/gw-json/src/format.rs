//! The fields of a file, as described in `docs/bot-format.md` and in `src/campaign/README.md` of BotsHub. Everything here has
//! been checked, and has its default where the file says nothing.

use std::path::PathBuf;
use std::time::Duration;

use gw_core::{
    Answer, DialogId, HeroIndex, MapId, ModelId, Position, Profession, QuestId, SkillId, SkillSlot,
    range,
};
use gw_data::{Hero, TitleId, ZaishenKind};
use gw_engine::{Defend, ItemFilter, MissionGoal};

use crate::equipment::Equipment;
use crate::template::Template;

/// What is in a file.
#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    Bot(Box<Bot>),
    Step(Step),
}

/// `"BotsHub bot"`
#[derive(Clone, Debug, PartialEq)]
pub struct Bot {
    pub name: String,
    pub category: String,
    /// What one farms with it, the main thing first.
    pub gives: Vec<Farmed>,
    /// Its place in the story, for a mission.
    pub story: Option<Story>,
    pub description: Option<String>,
    /// Average time for a run. Zero if it is not known, which is only possible for what cannot be played.
    pub duration: Duration,
    /// A run is given up after this time.
    pub max_duration: Duration,
    /// Empty inventory slots needed to start.
    pub free_slots: u32,
    /// `None`: the bot begins where the player stands, and stays there at the end.
    pub start: Option<MapId>,
    pub mode: Mode,
    pub title: Option<TitleId>,
    /// Points of this faction are handed in before they reach the limit.
    pub faction: Option<Faction>,
    /// Gold to carry.
    pub gold: Option<u32>,
    pub consumables: Consumables,
    /// What the character can be. Empty if any profession and build will do.
    pub player: Vec<Player>,
    pub party: PartySetup,
    /// Defaults for the actions, which have them already.
    pub fight: Fight,
    /// Each run is recorded, whatever the user has set.
    pub record: bool,
    /// The run fails as soon as the player is dead, as for farms where nobody can revive.
    pub ends_with_death: bool,
    pub variants: Vec<Variant>,
    pub play: Play,
}

/// `"BotsHub campaign step"`
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub name: Option<String>,
    pub note: Option<String>,
    /// The step is left out unless the user wants these.
    pub only_with: Option<Extra>,
    /// The story goes on without the step if it fails.
    pub can_fail: bool,
    /// A character below this level leaves it out.
    pub level: u8,
    /// Only characters of the campaign itself play the step, or only those of the others. `None`: all.
    pub only_for: Option<Origin>,
    /// All that the step is for: it is left out if the character has them already.
    pub gives_heroes: Vec<&'static Hero>,
    pub play: StepPlay,
}

/// What a campaign can do besides its story.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extra {
    SideQuests,
    Mercenaries,
    /// Heroes that do not take long to get.
    QuickHeroes,
}

/// Where a character comes from, as a campaign sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Native,
    /// It was made in another campaign, and came by ship.
    Guest,
}

/// The part of a story that only characters of its own campaign play.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FirstPart {
    pub name: String,
    /// An outpost of it in which all of them have been. Nobody else gets there.
    pub home: MapId,
    /// The index with which the others begin.
    pub guests_begin: u32,
}

/// How a campaign step is played.
#[derive(Clone, Debug, PartialEq)]
pub enum StepPlay {
    Written(Written),
    /// By the first of these that begins where the character has been. Never empty.
    Ways(Vec<Written>),
    /// The first part of the story is over. Here come the other campaigns that the user has chosen.
    FirstPart(FirstPart),
    /// By this bot, mostly that of a mission. The path begins in the folder of the step.
    Bot {
        bot: PathBuf,
        /// Another outpost to begin in than that of the bot: some missions have one for each side.
        start: Option<MapId>,
    },
    /// By this bot in normal mode and with the user's team, again and again until the character has so many faction points of its
    /// side that it has not spent.
    Points {
        bot: PathBuf,
        points: u32,
    },
    /// Quests and missions that no bot plays yet: the user does them. Never empty.
    ByHand(Vec<String>),
    /// What a character of the second profession plays at this index of the campaign, for a character that has none yet.
    AsSecondClass(u32),
    /// The steps of another campaign, from where the character is in it to this index. They are no part of the story: if they fail,
    /// it goes on without them.
    OfCampaign {
        name: String,
        last: u32,
    },
}

/// What a step does itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    pub start: MapId,
    /// The step is left out if its first talk does nothing, because some characters do not get its quest.
    pub optional: bool,
    /// All that the step is for: it is left out if the character can travel to this outpost already.
    pub opens: Option<MapId>,
    /// They have to be in the user's team. The quest asks for them.
    pub needs: Vec<&'static Hero>,
    /// Never empty.
    pub actions: Vec<Action>,
}

/// How a bot is played.
#[derive(Clone, Debug, PartialEq)]
pub enum Play {
    /// Never empty.
    Actions(Vec<Action>),
    /// Name of a Python file next to the JSON file.
    Script(String),
    /// By the bots for the quests that the Zaishen have on a day.
    Zaishen(Zaishen),
    /// Nothing yet: the file only says that the mission exists.
    Planned,
}

/// Which quests of the Zaishen are played, and by which bots. The paths begin in the folder of the file.
#[derive(Clone, Debug, PartialEq)]
pub struct Zaishen {
    /// Never empty.
    pub quests: Vec<ZaishenKind>,
    /// Where the quests are too, for a character who cannot travel to the `start` of the bot.
    pub other_town: Option<MapId>,
    /// A folder with the bots of the missions, or with folders that have them. They are found by their names.
    pub missions: PathBuf,
    /// The bot that clears the area in which the player is. It also hunts the bosses in such areas.
    pub vanquish: PathBuf,
    /// Bots for the bosses elsewhere. If there are several for one of them, the first one that the character can play counts.
    pub bounties: Vec<BountyBot>,
    /// The ones that use up a Passage Scroll are played too.
    pub scrolls: bool,
}

/// A bot that kills the boss of a bounty.
#[derive(Clone, Debug, PartialEq)]
pub struct BountyBot {
    /// As the wiki has it.
    pub name: String,
    pub bot: PathBuf,
    pub variant: Option<String>,
    /// The Passage Scroll that each run uses up.
    pub scroll: Option<ModelId>,
}

/// What one farms with a bot. Farms are listed in this order, and the website has the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Farmed {
    Titles,
    Weapons,
    Armor,
    Rare,
    Materials,
    Nicholas,
    Tomes,
    Chests,
    Loot,
}

impl Farmed {
    /// As in the files.
    pub const ALL: [(&'static str, Self); 9] = [
        ("titles", Self::Titles),
        ("weapons", Self::Weapons),
        ("armor", Self::Armor),
        ("rare", Self::Rare),
        ("materials", Self::Materials),
        ("nicholas", Self::Nicholas),
        ("tomes", Self::Tomes),
        ("chests", Self::Chests),
        ("loot", Self::Loot),
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Titles => "Titles",
            Self::Weapons => "Weapons",
            Self::Armor => "Hero armor",
            Self::Rare => "Ectos, shards and gems",
            Self::Materials => "Materials",
            Self::Nicholas => "Gifts for Nicholas",
            Self::Tomes => "Elite tomes",
            Self::Chests => "Chests",
            Self::Loot => "Gold and loot",
        }
    }
}

/// Missions are listed in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Story {
    pub campaign: StoryCampaign,
    /// Counted from 1.
    pub place: u8,
}

/// In the order in which they came out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StoryCampaign {
    Prophecies,
    Factions,
    Nightfall,
    EyeOfTheNorth,
}

impl StoryCampaign {
    pub const ALL: [Self; 4] = [
        Self::Prophecies,
        Self::Factions,
        Self::Nightfall,
        Self::EyeOfTheNorth,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Prophecies => "Prophecies",
            Self::Factions => "Factions",
            Self::Nightfall => "Nightfall",
            Self::EyeOfTheNorth => "Eye of the North",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// What the user has set.
    #[default]
    User,
    Normal,
    Hard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faction {
    Luxon,
    Kurzick,
}

impl From<Faction> for gw_core::Faction {
    fn from(faction: Faction) -> Self {
        match faction {
            Faction::Luxon => Self::Luxon,
            Faction::Kurzick => Self::Kurzick,
        }
    }
}

/// Whether something is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    /// If the user settings permit it.
    Allowed,
    /// The bot does not start without it.
    Required,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Consumables {
    pub conset: Option<Permission>,
    pub summoning_stone: Option<Permission>,
    /// Items against the death penalty. Only scripts use them, at a moment they choose.
    pub morale: Option<Permission>,
    pub items: Vec<(ModelId, Permission)>,
}

/// The same bot with some fields changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Variant {
    pub name: String,
    /// The whole bot with the changes in it, and without variants. It keeps the name of the bot.
    pub bot: Bot,
}

/// A character that can play the bot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Player {
    /// `None`: any.
    pub profession: Option<Profession>,
    /// `None`: what the character has.
    pub build: Option<Build>,
    /// 1 to 4.
    pub weapon_set: Option<u8>,
    /// Only to be shown, and for simulated fights.
    pub equipment: Option<Equipment>,
}

/// A template code that can be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Build {
    pub code: String,
    pub template: Template,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PartySetup {
    pub team: Team,
    /// Everyone in it. `None`: any size that the outpost allows.
    pub size: Option<u8>,
    /// The user cannot choose another team.
    pub required: bool,
    /// They have to be in the user's team. The game asks for them.
    pub needs: Vec<&'static Hero>,
    /// In party order.
    pub heroes: Vec<HeroSetup>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Team {
    /// The user's team for this party size.
    #[default]
    User,
    /// The heroes of the bot.
    Bot,
    /// The player is alone.
    None,
    /// The party as it is.
    Keep,
}

/// A hero to take into the party. At least one of `heroes` and `profession` is there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeroSetup {
    /// The first of these that is available.
    pub heroes: Vec<&'static Hero>,
    /// Any hero of this profession, if none of `heroes` is available.
    pub profession: Option<Profession>,
    /// `None`: what the hero has.
    pub build: Option<Build>,
    pub behaviour: Option<Behaviour>,
    /// Slots that the hero does not use by itself.
    pub disabled_skills: Vec<SkillSlot>,
    /// Only when the player has this profession.
    pub with: Option<Profession>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Behaviour {
    Fight,
    Guard,
    Avoid,
}

/// How to fight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fight {
    /// Foes this close are fought.
    pub range: f32,
    /// A fight is given up after this time.
    pub timeout: Duration,
    /// Follow foes that run away.
    pub chase: bool,
    pub call_target: bool,
    /// Spread the heroes at the start of a fight.
    pub flag_heroes: bool,
    /// Stop at the edge of the group first.
    pub approach_first: bool,
    /// Lead allies who come along out of the fire.
    pub lead_out: bool,
    /// Pick up items.
    pub loot: bool,
    /// Open chests close to the way.
    pub chests: bool,
}

impl Default for Fight {
    // Utils.au3: default_move_aggro_kill_options
    fn default() -> Self {
        Self {
            range: range::WIDE_PLAYER_AGGRO,
            timeout: Duration::from_secs(5 * 60),
            chase: false,
            call_target: true,
            flag_heroes: false,
            approach_first: false,
            lead_out: false,
            loot: true,
            chests: true,
        }
    }
}

/// One thing to do.
#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    /// Shown to the user.
    pub note: Option<String>,
    /// The run goes on if it fails.
    pub optional: bool,
    /// If the character is in this map at the beginning, the run starts with this action.
    pub here: Option<MapId>,
    /// The defaults of the file with the changes of this action.
    pub fight: Fight,
    /// The place of a route, a talk or a hold is where the game points to for a quest.
    pub marker: Option<Marker>,
    pub kind: ActionKind,
}

/// Where the game points to, to go on with a quest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marker {
    pub quest: QuestId,
    /// The file has no other place for the action. Otherwise that one counts if the game points nowhere.
    pub is_only_place: bool,
}

/// What to do. Fights in it go by [`Action::fight`].
/// A skill that the player uses on the way, whenever it has lost too much health.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heal {
    pub slot: SkillSlot,
    /// Of its health, from 0 to 1.
    pub below: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ActionKind {
    /// Go to the points one after the other, fighting on the way.
    Route {
        points: Vec<Position>,
        /// Also kill the foes this close to each point.
        clear: Option<f32>,
        /// Item to pick up at the points.
        loot: Option<ModelId>,
    },
    /// Go to the points without fighting.
    Run {
        points: Vec<Position>,
        /// Send the heroes ahead.
        flag: bool,
    },
    /// Leave the map.
    Exit {
        at: Position,
        map: MapId,
        /// It leads into another part of the map, with the same ID.
        part: bool,
    },
    /// Wait to be in a map.
    WaitMap {
        map: MapId,
        timeout: Duration,
        /// Not in the outpost with the same ID.
        mission: bool,
    },
    /// Travel to an outpost.
    Travel { map: MapId },
    /// Talk to an NPC. At least one of `at`, `model` and `name` is there.
    Talk {
        at: Option<Position>,
        model: Option<ModelId>,
        /// Part of its name, for somebody whose place nobody has written down. Names that are the same in every language only.
        name: Option<String>,
        dialogs: Vec<Answer>,
        expect: Option<Expect>,
        /// Left out if the quest log shows that the quest is taken, or that there is no reward for it.
        skip_if_done: bool,
    },
    /// Use a lever, gate or chest.
    Use {
        at: Position,
        /// Go there without fighting.
        run: bool,
        /// Use it so many times, a second apart, in case that a command gets lost.
        times: u32,
    },
    /// Pick up an item, waiting for it to drop.
    Loot {
        /// By its model, its place, or both.
        item: ItemFilter,
        timeout: Duration,
    },
    /// Pick up everything around that the user wants. Only in bots.
    LootAll {
        /// How often it goes to what still lies there and looks again.
        rounds: u32,
    },
    /// Drop what is carried.
    Drop,
    /// Wait, fighting back.
    Wait { time: Duration },
    /// Stay around a point and kill the foes near it.
    Hold {
        at: Position,
        radius: f32,
        timeout: Duration,
        /// Done after this time without foes. `None`: stay until the time is up.
        quiet: Option<Duration>,
        /// Done as soon as an NPC of this model is at this place.
        until: Option<(ModelId, Position)>,
    },
    /// Send heroes to a point.
    Flag { at: Position, heroes: Heroes },
    /// Call heroes back.
    Unflag { heroes: Heroes },
    /// Kneel where the player stands. Some quests wait for it.
    Kneel,
    /// Go on with a quest as the game points the way, until its reward can be had.
    Quest {
        quest: QuestId,
        /// Or until the player is in this map.
        until: Option<MapId>,
        /// Foes this close to the marker are killed.
        radius: f32,
        timeout: Duration,
    },
    /// Choose the second profession, if there is none. Only in campaign steps, as the next one.
    SecondProfession {
        /// Who is asked for it.
        at: Position,
        /// It has its reward after the choice.
        quest: QuestId,
        /// The answer for each one.
        answers: Vec<(Profession, DialogId)>,
    },
    /// Learn skills for the build of the character from a trainer.
    Learn { at: Position },
    /// Have armor and weapons crafted that are better than those of the character, in the town where it is.
    Craft,
    /// Follow an NPC until near a point.
    Follow {
        model: ModelId,
        /// Where to look for the NPC. `None`: around the player.
        at: Option<Position>,
        until: Position,
        /// Done this close to `until`.
        radius: f32,
        /// Stay this close to the NPC.
        range: f32,
        timeout: Duration,
    },

    /// Ask the user to equip one of these skills.
    Skill { skills: Vec<SkillId> },
    /// Break the barricades on the way to a point in bear form.
    Bear { at: Position, timeout: Duration },
    /// Blow up a wall with a powder keg, and get past it.
    Blast {
        keeper: ModelId,
        at: Position,
        past: Position,
    },
    /// Kill a golem with an item that is charged and dropped next to it.
    GolemBomb {
        golem: ModelId,
        item: ModelId,
        charger: Position,
        /// Where the golem is until it is seen. `None` is (0, 0) in the original.
        at: Option<Position>,
        timeout: Duration,
    },
    /// Kill a boss whose armour is taken down with powder kegs.
    KegBoss {
        boss: ModelId,
        keeper: ModelId,
        kegs: u32,
        /// Where the boss is until it is seen. `None` is (0, 0) in the original.
        at: Option<Position>,
        timeout: Duration,
    },

    /// Go to a point and kill the foes within the fight range around it. Only in bots, as everything below.
    Clear { at: Position },
    /// Search the whole map, without a list of points.
    Sweep {
        /// For foes. Otherwise only to see all of it.
        hunt: bool,
        /// See all of it, from near, even if no foe seems to be left.
        whole_map: bool,
    },
    /// Go to a boss and kill it, and all foes around it.
    Hunt {
        /// It is over as soon as this one is done. Has to be in the log.
        quest: QuestId,
        /// The name of the boss, as the game or the quest has it.
        boss: Option<String>,
        /// Where it can be. Empty: the whole area is searched.
        at: Vec<Position>,
    },
    /// Start the mission of the outpost, as its button does.
    EnterMission {
        /// Where it is played. Can have the ID of the outpost.
        map: MapId,
        timeout: Duration,
    },
    /// Keep others alive who stay in one place, while foes come from several sides.
    Defend(Defend),
    /// Play a mission by its goals.
    Mission {
        goals: Vec<MissionGoal>,
        /// Where the player is once it is won. `None`: other actions follow the last goal.
        map: Option<MapId>,
        timeout: Duration,
    },
    /// Take the blessing of a shrine.
    Blessing { at: Position, faction: Faction },
    /// Fail if foes are left.
    CheckVanquished,
    /// Change to a weapon set, 1 to 4.
    Weapon { set: u8 },
    /// A hero uses a skill once.
    HeroSkill {
        hero: HeroIndex,
        slot: SkillSlot,
        target: HeroTarget,
        /// So long from now, while the bot goes on. Nobody looks whether the hero did it.
        after: Option<Duration>,
    },
    /// The player uses a skill at this moment.
    UseSkill {
        slot: SkillSlot,
        target: SkillTarget,
        /// The longest time to wait until it is recharged. `None`: nothing happens if it is not.
        wait: Option<Duration>,
        /// Again and again until it has worked, also while the energy is missing.
        force: bool,
    },
    /// Leave the outpost on foot, and once in again, so that the next runs begin at the exit.
    LeaveOutpost {
        way: Vec<Position>,
        map: MapId,
        /// From where the player arrives, back to the outpost.
        back: Vec<Position>,
    },
    /// Go straight past all foes. Where something is in the way, the bot goes on from there.
    RunPast {
        points: Vec<Position>,
        /// This close is there.
        precision: f32,
        heal: Option<Heal>,
    },
    /// Go into the middle of the group of foes that is nearest to a point.
    RunAmong { at: Position, range: f32 },
    /// Go towards a foe of the group around a point until it has noticed the player.
    Pull { at: Position, range: f32 },
    /// Stand still, also while foes attack.
    Pause {
        time: Duration,
        /// Done as soon as no foe is this close.
        while_foes: Option<f32>,
        /// Done as soon as all foes in earshot are this close, for foes that come together around the player.
        until_foes: Option<f32>,
    },
    /// Open the chests around, and pick up what falls out.
    OpenChests { range: f32 },
    /// Take a quest out of the log, if it is there.
    Abandon { quest: QuestId },
    /// Buy a basic material from the trader of the town.
    Buy {
        material: ModelId,
        /// The character has this many after it.
        amount: u32,
        /// The most gold to spend, taken out of the storage chest.
        gold: u32,
    },
    Behaviour {
        heroes: Vec<HeroIndex>,
        behaviour: Behaviour,
    },
    /// Walk to another map, through all that lie between.
    WalkTo { map: MapId },
    /// Give up and return to the outpost.
    Resign,
}

impl ActionKind {
    /// What the file has as `do`.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Route { .. } => "route",
            Self::Run { .. } => "run",
            Self::Exit { .. } => "exit",
            Self::WaitMap { .. } => "wait_map",
            Self::WalkTo { .. } => "walk_to",
            Self::Travel { .. } => "travel",
            Self::Talk { .. } => "talk",
            Self::Use { .. } => "use",
            Self::Loot { .. } | Self::LootAll { .. } => "loot",
            Self::Drop => "drop",
            Self::Wait { .. } => "wait",
            Self::Hold { .. } => "hold",
            Self::Defend(_) => "defend",
            Self::Flag { .. } => "flag",
            Self::Unflag { .. } => "unflag",
            Self::Kneel => "kneel",
            Self::Quest { .. } => "quest",
            Self::SecondProfession { .. } => "second_profession",
            Self::Learn { .. } => "learn",
            Self::Craft => "craft",
            Self::Follow { .. } => "follow",
            Self::Skill { .. } => "skill",
            Self::Bear { .. } => "bear",
            Self::Blast { .. } => "blast",
            Self::GolemBomb { .. } => "golem_bomb",
            Self::KegBoss { .. } => "keg_boss",
            Self::Clear { .. } => "clear",
            Self::Sweep { .. } => "sweep",
            Self::Hunt { .. } => "hunt",
            Self::EnterMission { .. } => "enter_mission",
            Self::Mission { .. } => "mission",
            Self::Blessing { .. } => "blessing",
            Self::CheckVanquished => "check_vanquished",
            Self::Weapon { .. } => "weapon",
            Self::HeroSkill { .. } => "hero_skill",
            Self::UseSkill { .. } => "use_skill",
            Self::LeaveOutpost { .. } => "leave_outpost",
            Self::RunPast { .. } => "run_past",
            Self::RunAmong { .. } => "run_among",
            Self::Pull { .. } => "pull",
            Self::Pause { .. } => "pause",
            Self::OpenChests { .. } => "open_chests",
            Self::Abandon { .. } => "abandon",
            Self::Buy { .. } => "buy",
            Self::Behaviour { .. } => "behaviour",
            Self::Resign => "resign",
        }
    }

    /// Whether it goes through several maps by itself. Where it failed or ended says more than where it began.
    pub fn goes_through_maps(&self) -> bool {
        matches!(self, Self::WalkTo { .. } | Self::Quest { .. })
    }

    /// The map in which the player is after it, if it leads to another one.
    pub fn leads_to(&self) -> Option<MapId> {
        match self {
            Self::Exit { map, .. }
            | Self::WaitMap { map, .. }
            | Self::WalkTo { map }
            | Self::EnterMission { map, .. }
            | Self::LeaveOutpost { map, .. }
            | Self::Travel { map } => Some(*map),
            Self::Mission { map, .. } | Self::Quest { until: map, .. } => *map,
            _ => None,
        }
    }
}

/// What a talk leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expect {
    /// Something to carry.
    Bundle,
    Cinematic,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heroes {
    All,
    /// Never empty. May name more than are in the party: those are left out.
    Some(Vec<HeroIndex>),
}

/// Who the player uses a skill on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SkillTarget {
    Player,
    /// The foe nearest to a point. The skill is left out if there is none.
    FoeNear(Position),
}

/// Who a hero uses a skill on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeroTarget {
    /// The hero itself.
    // GWA2.au3: UseHeroSkill without a target
    Hero,
    Player,
}
