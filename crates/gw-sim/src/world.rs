//! The rules of the simulated game: its state, time and map changes.

mod act;
pub(crate) mod arms;
mod blame;
pub(crate) mod bodies;
pub(crate) mod chain;
mod choose;
mod commands;
mod contagion;
mod eager;
mod fight;
mod figures;
mod fire;
pub(crate) mod flee;
mod forms;
mod goals;
pub(crate) mod growth;
mod hidden;
mod items;
mod learning;
mod mission;
pub(crate) mod morale;
pub(crate) mod patrol;
mod places;
mod prepare;
mod ranks;
mod read;
mod renew;
mod shots;
mod smoke;
mod spear;
mod straight;
mod summoned;
mod talk;
mod tasks;
mod team;
mod trade;
pub(crate) mod units;
mod urn;
mod usage;
mod whom;
pub(crate) mod world_map;

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::Duration;

use gw_core::{
    ActiveEffect, Agent, AgentId, Bag, Build, Command, ExactDistrict, Factions, Gold, HeroId,
    Instance, Maintained, MapId, MapState, ModelId, OnlineStatus, Party, Position, Quest, QuestId,
    Result, SkillBook, SkillId, Skillbar, TitleId, Told, Vanquish, WeaponSet, range,
};

use crate::fight::{Condition, Dice, Laid, Pending, SecondStrike};
use crate::scenario::{Character, Foe, Map, MapReader, Obstacle, Scenario, SimChest, SimSkill};
use crate::unit::{Role, Unit};
use crate::{Ground, Stuff, ms};
use act::follow_distance;
pub use blame::{ByArrows, HasOn, OnBar};
pub use figures::Figure;
pub use growth::Sheet;
pub use places::{GroundEffect, GroundFor};
use units::Mark;

/// Time passes in steps of this length.
pub const TICK: Duration = ms(10);
/// How often heroes and foes make up their mind.
const THINK: Duration = ms(100);

/// From the last death, or from resigning, to the defeat.
const DEFEAT_TIME: Duration = ms(1_000);
/// So long is the ping the same, see [`Scenario::ping_varies`]. An assumption.
const PING_STAYS: Duration = ms(5_000);
/// From the wipe to the revival at a shrine. The wiki only says that a timer runs, and in a recording it was 10.7 s.
const SHRINE_TIME: Duration = ms(10_000);
/// A mission does not begin if the party has changed this short a time before. It failed when a hero had joined 0.5 s before, and when hard
/// mode was switched on at most 1.3 s before. Where it ends is a guess: with parties that nobody had changed it always worked. In Vizunah Square
/// it worked 0.5 s after the last hero too, but there the game first looks for another party, for 4 s in that recording.
const PARTY_RESTS: Duration = ms(3_000);
/// How long the loading screen stays then. In the recording of Minister Cho's Estate of 2026-12-31, 14:16, it was 15 s.
const SENT_BACK: Duration = ms(15_000);
/// Between the end of loading and the agents being there.
const SETTLE_TIME: Duration = ms(300);

/// A cinematic cannot be skipped before it has played for this long.
// CampaignStory.au3: CampaignStorySkipCinematic waits 1.5 s
const CINEMATIC_START: Duration = ms(1_000);

const EXIT_SIZE: f32 = 100.0;
/// Close enough to talk.
// Utils.au3: GoNearestNPCToCoords
const TALK_RANGE: f32 = 250.0;

/// Something that happened, and when.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub at: Duration,
    pub what: Happened,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Happened {
    /// A command arrived. With `lost` nothing more will come of it.
    Received {
        command: Command,
        lost: bool,
    },
    /// A command was not possible when it should have taken effect.
    Refused {
        command: Command,
        reason: &'static str,
    },
    /// The player walked into an obstacle or a wall.
    Blocked(Position),
    /// The player has it in its hands now.
    TookWeaponSet(WeaponSet),
    /// Somebody begins to use a skill, which can still be stopped.
    SkillBegun {
        by: AgentId,
        skill: SkillId,
        target: AgentId,
    },
    SkillUsed {
        by: AgentId,
        skill: SkillId,
        target: AgentId,
    },
    /// The skill did nothing, because a hex let it fail or its target died.
    SkillFailed {
        by: AgentId,
        skill: SkillId,
        target: AgentId,
    },
    /// Its user has begun something else before it was done.
    SkillGivenUp {
        by: AgentId,
        skill: SkillId,
    },
    /// Somebody lost health in a fight by the rules of the game.
    Hurt {
        target: AgentId,
        who: Who,
        by: AgentId,
        points: f32,
        /// Also what is more than it had left. The game tells this number, and recordings have it.
        dealt: f32,
        /// Armor makes this kind of damage less.
        by_armor: bool,
        /// The game tells that this was a critical hit.
        critical: bool,
        /// Where it comes from. 0 if it is not from a skill.
        skill: SkillId,
    },
    /// Somebody got health, from healing, or as stolen or other health, also if it was more than it had room for. Not from arrows.
    Healed {
        target: AgentId,
        by: AgentId,
        /// Where it comes from. 0 if it is not from a skill.
        skill: SkillId,
        points: f32,
        /// Without what was more than it had room for.
        useful: f32,
    },
    /// Somebody got energy at once, not from arrows.
    Energised {
        target: AgentId,
        skill: SkillId,
        points: u32,
    },
    /// Somebody has paid for a skill that it begins.
    Paid {
        by: AgentId,
        skill: SkillId,
        energy: u32,
    },
    /// What a skill leaves on somebody begins, or begins anew. A condition has no kind of its own.
    EffectBegun {
        on: AgentId,
        by: AgentId,
        skill: SkillId,
        condition: Option<Condition>,
        lasts: Duration,
    },
    /// The skill or the attack of this one came to nothing.
    Interrupted {
        target: AgentId,
        by: AgentId,
        /// What it was using. 0 for an attack.
        skill: SkillId,
        /// What has stopped it. 0 if it is not from a skill.
        because: SkillId,
    },
    KnockedDown {
        target: AgentId,
        by: AgentId,
        lasts: Duration,
    },
    /// Somebody begins to attack, with the weapon or a skill.
    Attacks {
        by: AgentId,
        target: Option<AgentId>,
    },
    /// An arrow, a spear, or what a skill or a wand throws flies to this place.
    Shot {
        by: AgentId,
        target: AgentId,
        to: Position,
        flies: Duration,
        is_attack: bool,
    },
    /// It came down, and did nothing.
    ShotLost {
        by: AgentId,
        target: AgentId,
        why: Lost,
    },
    /// An item has called this ally.
    Summoned(AgentId),
    /// An ally of the map is there.
    JoinedByAlly(AgentId),
    Died(AgentId),
    Revived(AgentId),
    /// The player stands in front of an NPC, and its dialog is open.
    DialogOpened(AgentId),
    /// An NPC got an answer.
    Answered {
        npc: AgentId,
        dialog: gw_core::DialogId,
    },
    PickedUp(AgentId),
    ChestOpened(AgentId),
    BrazierLit(AgentId),
    /// A web or an egg.
    Burnt(AgentId),
    /// The player has captured this skeleton.
    Captured(AgentId),
    Defeated,
    /// The mission is lost, because this one had to live.
    LostByDeathOf(String),
    /// This one of a mission.
    Step(String),
    GoalAdded(String),
    GoalReached(String),
    /// So many live of those whom the mission counts, see [`crate::mission::Mission::counts`]: at first, and after each change.
    StillAlive(usize),
    /// The mission.
    Won,
    /// The whole party was dead, and is back at this shrine.
    BackAtShrine(Position),
    Left(MapId),
    Arrived(MapId),
    /// The player has this quest now, see [`crate::quest::Task`].
    QuestTaken(QuestId),
    /// So many parts of it are done.
    QuestGoesOn(QuestId, usize),
    /// What was to be done for it here has failed, and begins anew when the party comes back.
    QuestFailed(QuestId),
    /// The player has had its reward.
    QuestDone(QuestId),
    /// The player has this level now.
    NewLevel(u8),
}

/// Why a shot came to nothing: https://wiki.guildwars.com/wiki/Line_of_sight
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lost {
    /// Something stood between them.
    InTheWay,
    /// The target was somewhere else by then.
    Dodged,
}

/// The side of somebody who was hurt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Who {
    Party,
    Spirit,
    Minion,
    /// Called by an item, such as a summoning stone.
    Summoned,
    Foe,
    SpiritOfFoe,
    MinionOfFoe,
}

fn can_fight(unit: &Unit) -> bool {
    unit.is_up() && (unit.is_somebody() || unit.spirit.is_some() || unit.minion.is_some())
}

/// On which side somebody fights.
fn who(unit: &Unit) -> Who {
    match (unit.is_hostile(), unit.spirit.is_some()) {
        _ if unit.is_summoned() => Who::Summoned,
        (false, _) if unit.minion.is_some() => Who::Minion,
        (true, _) if unit.minion.is_some() => Who::MinionOfFoe,
        (false, false) => Who::Party,
        (false, true) => Who::Spirit,
        (true, false) => Who::Foe,
        (true, true) => Who::SpiritOfFoe,
    }
}

/// What can be made late or unreadable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    Ping,
    Map,
    /// The ID of the player's agent.
    Player,
    Agents,
    Target,
    Party,
    Skillbar,
    Skill,
    Vanquish,
    Factions,
    Experience,
    /// The points of titles, and which have the last tier.
    Titles,
    /// The descriptions of maps.
    Area,
    /// The maps with which the character has done something.
    Completion,
    /// The uncovered part of the world map.
    Explored,
    /// The walkable ground and its mark.
    Walkable,
    Build,
    PartyLimit,
    Cinematic,
    Quests,
    Dialog,
    Bags,
    ItemOnGround,
    Gold,
    /// What merchants and traders have.
    Wares,
    /// With the maintained enchantments.
    Effects,
    Morale,
    WeaponSet,
}

/// Something that happens at a given time.
pub(crate) struct Plan {
    at: Duration,
    happens: Box<dyn FnOnce(&mut World) + Send>,
}

impl Plan {
    pub fn new(at: Duration, happens: impl FnOnce(&mut World) + Send + 'static) -> Self {
        Self {
            at,
            happens: Box::new(happens),
        }
    }
}

/// Commands that will be lost.
struct Loss {
    left: u32,
    which: Box<dyn Fn(&Command) -> bool + Send>,
}

/// Who was still on a map when the party left it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftBehind {
    pub map: MapId,
    /// The map that the party went to.
    pub to: MapId,
    pub living_foes: Vec<AgentId>,
    pub dead_foes: usize,
    /// See [`World::hidden_foes`].
    pub hidden_foes: usize,
}

struct Loading {
    /// Its place in the list of maps.
    to: usize,
    arrive: Position,
    began: Duration,
    takes: Duration,
}

/// The connection hangs or is lost, and comes back to the same stay on the map.
struct Outage {
    end: Duration,
    /// The map as it was, if the game shows that it loads.
    before: Option<MapState>,
}

/// All that can be read, at one moment.
struct View {
    at: Duration,
    map: MapState,
    player: Result<AgentId>,
    agents: Vec<Agent>,
    target: Option<AgentId>,
    party: Result<Party>,
    skillbars: Vec<Skillbar>,
    builds: Vec<Result<Build>>,
    vanquish: Result<Vanquish>,
    factions: Factions,
    bags: Vec<Bag>,
    gold: Gold,
    effects: Vec<Vec<ActiveEffect>>,
    maintained: Vec<Vec<Maintained>>,
}

/// The inside of a [`crate::Sim`]: what scenarios and tests look at and change.
pub struct World {
    now: Duration,
    next_tick: Duration,

    maps: Vec<Map>,
    /// Place of the current map in this list. Several can have the same ID, such as an outpost and its mission.
    place: usize,
    reads_maps: Option<MapReader>,
    /// What stood in the list of maps instead of the current one, if that was read only now.
    read_for: Option<Map>,
    character: Character,
    hero_characters: Vec<(HeroId, Character)>,
    /// In the party, behind the heroes.
    henchmen: Vec<(Arc<str>, Character)>,
    /// The IDs of those who can be hired here, in the order of the map.
    for_hire: Vec<AgentId>,
    /// Unlocked, but not in the party.
    available_heroes: Vec<(HeroId, Character)>,
    /// Those that somebody had at the start, and those of the scenario. All others do nothing.
    known_skills: Vec<SimSkill>,
    lacking: Vec<SkillId>,
    title: Option<TitleId>,
    /// What the player has on while a title is shown.
    food_effects: Vec<(SkillId, crate::fight::Stay)>,
    /// What the player or the whole party uses on arrival.
    begins_with: Vec<(bool, SimSkill)>,
    ghost: Option<SimSkill>,
    weapon_set: Option<WeaponSet>,
    loading_time: Duration,

    map: MapState,
    loading: Option<Loading>,
    /// When a command last [unsettled the party](Command::unsettles_party).
    unsettled: Option<Duration>,
    left_behind: Vec<LeftBehind>,
    /// Those of the party, if it keeps them from map to map.
    kept_ids: Option<Vec<AgentId>>,
    outage: Option<Outage>,
    /// The last one, by its place in the list of maps.
    outpost: Option<usize>,
    /// While a map is loaded: the player, the heroes, then all others.
    units: units::Units,
    next_id: u32,
    next_buff: u32,
    /// The next of the things that spread.
    next_outbreak: u32,
    /// Made by [`World::block_player`], and gone once the player is away from the place.
    block: Option<(Obstacle, Position)>,
    is_blocked: bool,
    /// A point that the player has run past instead of stopping there, and where it turns round.
    past: Option<(Position, Position)>,
    /// The flag of all heroes, for those without one of their own.
    party_flag: Option<Position>,
    /// Since when a cinematic plays, and until when.
    cinematic: Option<(Duration, Duration)>,
    /// The piece of ground the player stands on. `None` off the ground, or without one.
    footing: Option<usize>,
    /// Since when the player walks, and when it did last.
    player_walks: Option<(Duration, Duration)>,
    /// When a hero last began with a foe.
    combat: Option<Duration>,
    /// Counts the changes of the ground, for its mark.
    ground_changes: u32,
    /// What was asked for last.
    heights: Option<Vec<Option<f32>>>,
    target: Option<AgentId>,
    called: Option<AgentId>,
    /// The foe that heroes take for the player's target.
    followed: Option<AgentId>,
    /// The foe that the player attacks, or attacked before its skills. Whoever is told to walk or to stop attacks nobody any more.
    attacked: Option<AgentId>,
    /// The foe that the player goes on attacking by itself after its last skill.
    next_foe: Option<AgentId>,
    talking_to: Option<AgentId>,
    talk: talk::Talk,
    quests: Vec<Quest>,
    active_quest: Option<QuestId>,
    quest_markers: Vec<(QuestId, MapId, Position)>,
    tasks: tasks::Tasks,
    /// `None`: experience gives no levels.
    maker: Option<growth::Maker>,

    hard_mode: bool,
    /// Death penalty and morale of the party on the way to the next map.
    tolls: Vec<morale::Toll>,
    /// A Spear of Archemorus on the ground is full, and strikes the next foe.
    spear_waits: bool,
    /// When one that nobody has taken yet strikes the party, if it is still near.
    spear_strikes_at: Option<Duration>,
    /// Killed foes are counted here.
    is_vanquish: bool,
    killed: u32,
    defeat_at: Option<Duration>,
    /// When the dead party comes back to life at the shrine.
    revival_at: Option<Duration>,
    /// The shrines of this map that are active, by their number.
    awake_shrines: Vec<usize>,
    defeated: bool,
    /// The player fights as if it had level 20, see [`Map::lifts`].
    is_lifted: bool,
    factions: Factions,
    /// Foes on this map that gave faction points.
    faction_kills: u32,
    experience: u32,
    title_points: Vec<(TitleId, u32)>,
    deeds: world_map::Deeds,

    gold: Gold,
    skill_book: Option<SkillBook>,
    bags: Vec<items::SimBag>,
    /// The armor that the character has on. It is in none of the bags.
    armor: Vec<Stuff>,
    next_item: u32,
    trade: trade::Trade,
    bonus: Vec<crate::Stuff>,
    /// The chest the player has walked up to.
    in_front_of: Option<AgentId>,
    /// When the current map had loaded.
    arrived_at: Duration,
    trodden: Vec<places::Trodden>,
    /// When the effects of the ground come again that come now and then, by their place in the map.
    falls_next: HashMap<usize, Duration>,

    ping: Duration,
    ping_varies: Duration,
    /// What the ping is at the moment, from 0 for the shortest to 1 for the longest.
    ping_now: f32,
    commands_take: Option<(Duration, Duration)>,
    sleeps_longer: Duration,
    shows_ready_after: Duration,
    /// Commands on their way, with the time they take effect.
    commands: VecDeque<(Duration, Command)>,
    plans: Vec<Plan>,
    losses: Vec<Loss>,
    closed: bool,
    unreadable: Vec<(Value, Duration)>,
    late: Vec<(Value, Duration)>,
    login_number: u32,
    district: ExactDistrict,
    party_id: u32,
    invited_by: Option<u32>,
    /// Those who are not in the party yet.
    friends: Vec<String>,
    is_drawn: bool,
    status: Option<OnlineStatus>,
    shows_storage: bool,
    /// `None` until somebody counts them.
    whispers: Option<u32>,
    /// When, which message and what. `None` until somebody wants to know.
    fights: Option<Vec<(Duration, u32, Told)>>,
    flashes: u32,
    dice: Dice,
    /// What skills do later.
    pending: Vec<Pending>,
    second_strikes: Vec<SecondStrike>,
    shots: Vec<shots::Shot>,
    /// Traps, wells and wards.
    laid: Vec<Laid>,
    /// Foes that are not there yet.
    hidden: Vec<hidden::Hidden>,
    goals: goals::Goals,
    /// How many things that happen have made each other happen, one inside of the other.
    depth: u32,
    /// The skill of what happens at this moment, 0 if there is none.
    because: SkillId,
    lost_to_arrows: blame::Shares,
    got_by_arrows: blame::Got,
    history: VecDeque<View>,
    log: Vec<Entry>,
}

/// For the scenario and for tests.
impl World {
    /// Time since the start.
    pub fn now(&self) -> Duration {
        self.now
    }

    /// The player's agent. `None` while a map loads.
    pub fn player(&self) -> Option<Agent> {
        self.units.first().map(|unit| unit.shown(self.now))
    }

    /// The agents of the heroes, in party order, and then those of the henchmen.
    pub fn heroes(&self) -> Vec<Agent> {
        self.shown(|unit| matches!(unit.role, Role::Hero { .. }))
    }

    /// All foes of the map, also those out of sight and the bodies of dead ones.
    pub fn foes(&self) -> Vec<Agent> {
        self.shown(Unit::is_foe)
    }

    /// The maps that the party left, for any other or for the same one again, one after the other.
    pub fn left_behind(&self) -> &[LeftBehind] {
        &self.left_behind
    }

    /// Everybody who can fight, with the health that is left.
    pub fn fighting(&self) -> Vec<(Who, bool, Agent, f32)> {
        self.fighting_near(Position::default(), f32::INFINITY)
    }

    /// Only those who are not further away from a place than this.
    pub fn fighting_near(&self, place: Position, within: f32) -> Vec<(Who, bool, Agent, f32)> {
        let those = self.units.iter().filter(|unit| can_fight(unit));
        let near = those.filter(|unit| unit.agent.position.distance_to(place) <= within);
        let near = near.map(|unit| {
            let shown = unit.shown(self.now);
            (who(unit), unit.is_awake_foe(), shown, unit.health)
        });
        near.collect()
    }

    /// The sides and numbers of all those, in the same order.
    pub fn who_fights(&self) -> impl Iterator<Item = (Who, AgentId)> {
        let those = self.units.iter().filter(|unit| can_fight(unit));
        those.map(|unit| (who(unit), unit.id()))
    }

    /// Its arrows of health and of energy at the moment, and its conditions.
    pub fn arrows(&self, id: AgentId) -> Option<(f32, f32, Vec<Condition>)> {
        let unit = &self.units[self.find(id)?];
        let conditions = unit.staying.iter().filter_map(|it| it.stay.condition);
        Some((unit.arrows.0, unit.arrows.1, conditions.collect()))
    }

    /// The skill that made this spirit.
    pub fn made_with(&self, id: AgentId) -> Option<SkillId> {
        let unit = &self.units[self.find(id)?];
        unit.spirit.as_ref().map(|it| it.skill)
    }

    /// Also of those whose health the game does not tell.
    pub fn most_health(&self, id: AgentId) -> Option<u32> {
        let unit = &self.units[self.find(id)?];
        Some(unit.max_health)
    }

    /// Everything that it has on without conditions, also from spirits, wards and wells around it, of which the game tells the player.
    pub fn staying_on(&self, id: AgentId) -> Vec<SkillId> {
        let Some(index) = self.find(id) else {
            return Vec::new();
        };
        let staying = self.units[index].staying.iter();
        let staying = staying.filter(|it| it.stay.condition.is_none());
        let mut all: Vec<_> = staying.map(|it| it.skill).collect();
        all.extend(self.guarded_by(index));
        all.sort_unstable();
        all.dedup();
        all
    }

    /// Who made this spirit. The game tells what it does as something that this one does.
    pub fn master_of_spirit(&self, id: AgentId) -> Option<AgentId> {
        let unit = &self.units[self.find(id)?];
        unit.spirit.as_ref().map(|it| it.master)
    }

    pub fn log(&self) -> &[Entry] {
        &self.log
    }

    /// The log up to now, which begins anew. A game that goes on for many hours would need too much room for all of it.
    pub fn take_log(&mut self) -> Vec<Entry> {
        std::mem::take(&mut self.log)
    }

    /// Looks at everybody in every step from now on, also at those to whom nothing can happen. For tests: it takes much longer, and
    /// everything has to happen as it does without it.
    pub fn leave_nobody_out(&mut self) {
        self.units.leave_nobody_out();
    }

    /// Does something this long from now.
    pub fn after(&mut self, time: Duration, happens: impl FnOnce(&mut World) + Send + 'static) {
        self.plans.push(Plan::new(self.now + time, happens));
    }

    /// The next commands are lost.
    pub fn lose_next(&mut self, count: u32) {
        self.lose_next_of(count, |_| true);
    }

    /// The next commands of one kind are lost: `lose_next_of(2, |c| matches!(c, Command::Travel { .. }))`.
    pub fn lose_next_of(&mut self, count: u32, which: impl Fn(&Command) -> bool + Send + 'static) {
        self.losses.push(Loss {
            left: count,
            which: Box::new(which),
        });
    }

    /// From now on this value is read as it was this long ago. 0 ends it.
    ///
    /// Has no effect on the ping, on [`Value::Skill`] and [`Value::PartyLimit`], which do not change, and on
    /// [`Value::Experience`], [`Value::Titles`], [`Value::Area`], [`Value::Completion`], [`Value::Explored`], [`Value::Walkable`], [`Value::Cinematic`], [`Value::Quests`], [`Value::Dialog`], [`Value::ItemOnGround`] and
    /// [`Value::Morale`].
    pub fn delay(&mut self, value: Value, by: Duration) {
        self.late.retain(|(late, _)| *late != value);
        if !by.is_zero() {
            self.late.push((value, by));
        }
        if self.late.is_empty() {
            self.history.clear();
        } else if self.history.is_empty() {
            let view = self.view();
            self.history.push_back(view);
        }
    }

    /// This value cannot be read for a time.
    pub fn unreadable(&mut self, value: Value, time: Duration) {
        self.unreadable.push((value, self.now + time));
    }

    /// Something invisible stops the player from walking on, until it has gone elsewhere.
    pub fn block_player(&mut self) {
        let Some(player) = self.units.first() else {
            return;
        };
        let from = player.agent.position;
        let ((cos, sin), _) = player.heading();
        let radius = range::ADJACENT;
        let center = Position::new(from.x + radius * cos, from.y + radius * sin);
        self.block = Some((Obstacle { center, radius }, from));
    }

    /// Plays a cinematic for this long, or until it is skipped. Nobody does anything meanwhile.
    pub fn play_cinematic(&mut self, time: Duration) {
        if self.map.loaded {
            self.cinematic = Some((self.now, self.now + time));
        }
    }

    /// The connection hangs for this long: nobody gets on, although some still have a speed, and commands are lost.
    pub fn hang(&mut self, time: Duration) {
        let end = self.now + time;
        self.outage = Some(Outage { end, before: None });
    }

    /// The connection is lost. The map loads for this long, and then it is as before, with the same agents.
    pub fn reconnect(&mut self, time: Duration) {
        if self.map.loaded {
            let before = Some(self.map);
            let end = self.now + time;
            self.outage = Some(Outage { end, before });
            self.map.instance = Instance::Loading;
            self.map.loaded = false;
        }
    }

    /// Whether there is no connection at the moment.
    fn is_cut_off(&mut self) -> bool {
        let Some(outage) = &self.outage else {
            return false;
        };
        if self.now < outage.end {
            return true;
        }
        self.map = outage.before.unwrap_or(self.map);
        self.outage = None;
        false
    }

    /// The level that the experience of the player has given, also where it counts as level 20.
    pub fn level(&self) -> u8 {
        self.character.level
    }

    /// The player gets to this level, as by killing foes.
    pub fn set_level(&mut self, level: u8) {
        self.character.level = level;
        if let Some(player) = self.units.first_mut() {
            player.agent.level = level;
        }
    }

    /// What was chosen last. `None`: nobody has touched it.
    pub fn status(&self) -> Option<OnlineStatus> {
        self.status
    }

    /// Whether the window of the storage chest was opened.
    pub fn shows_storage(&self) -> bool {
        self.shows_storage
    }

    /// Somebody whispers to the player.
    pub fn whisper(&mut self) {
        if let Some(count) = &mut self.whispers {
            *count += 1;
        }
    }

    /// How often the button of the client was told to blink.
    pub fn flashes(&self) -> u32 {
        self.flashes
    }

    pub(crate) fn flash(&mut self) {
        self.flashes += 1;
    }

    /// Whether the game draws itself.
    pub fn is_drawn(&self) -> bool {
        self.is_drawn
    }

    /// The other players of the party, those out of sight too.
    pub fn companions(&self) -> Vec<Agent> {
        self.shown(Unit::is_companion)
    }

    /// Another player of the party goes somewhere else, or is gone from the map without a point.
    pub fn send_companion(&mut self, id: AgentId, to: Option<Position>) {
        let Some(index) = self
            .find(id)
            .filter(|&index| self.units[index].is_companion())
        else {
            return;
        };
        match to {
            Some(to) => self.units[index].doing = crate::unit::Doing::Walk(to),
            None => {
                self.units.remove(index);
            }
        }
    }

    /// The game client ends: nothing can be read or sent any more.
    pub fn close_client(&mut self) {
        self.closed = true;
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn set_ping(&mut self, ping: Duration) {
        self.ping = ping;
    }

    pub fn factions(&self) -> Factions {
        self.factions
    }

    pub fn set_factions(&mut self, factions: Factions) {
        self.factions = factions;
    }

    pub fn kill_player(&mut self) {
        self.fell(0);
    }

    /// Kills a foe, a hero or the player.
    pub fn kill(&mut self, id: AgentId) {
        if let Some(index) = self.find(id) {
            self.fell(index);
        }
    }

    pub fn kill_party(&mut self) {
        for index in 0..self.party_size() {
            self.fell(index);
        }
    }

    /// The game gives the party up, as when somebody dies who has to live in a mission. The player may be alive.
    pub fn defeat_party(&mut self) {
        self.defeat_at = Some(self.now);
    }

    /// Puts the player somewhere else on the map at once, on the lowest plane that is there.
    pub fn put_player(&mut self, at: Position) {
        if let Some(player) = self.units.first_mut() {
            (player.agent.position, player.agent.plane) = (at, 0);
        }
        self.find_footing();
    }

    /// Puts anyone but the player somewhere else at once, such as an NPC that has walked on.
    pub fn put(&mut self, id: AgentId, at: Position) {
        if let Some(index) = self.find(id).filter(|index| *index > 0) {
            self.units[index].agent.position = at;
            self.units[index].way = None;
        }
    }

    /// Gives the player another skill bar, as a transformation does.
    pub fn change_skills(&mut self, skills: &[SimSkill]) {
        self.known_skills.extend_from_slice(skills);
        if let Some(player) = self.units.first_mut() {
            player.set_skills(skills);
            player.arms = Vec::new().into();
        }
    }

    /// Changes the ground of the current map: a door opens, or the map has loaded only now.
    pub fn change_ground(&mut self, ground: Ground) {
        if let Some(map) = self.maps.get_mut(self.place) {
            map.ground = Some(ground);
            map.find_lakes();
        }
        self.ground_changes += 1;
        self.find_footing();
        // They go by the pieces of the old one
        for unit in &mut self.units {
            unit.way = None;
        }
    }

    /// Opens a [`Ground::door`] of the current map.
    pub fn open_door(&mut self, plane: u32) {
        self.set_door(plane, false);
    }

    /// Closes the plane of a door. Who stands on it can still leave it.
    pub fn close_door(&mut self, plane: u32) {
        self.set_door(plane, true);
    }

    fn set_door(&mut self, plane: u32, is_closed: bool) {
        let map = self.maps.get_mut(self.place);
        if let Some(ground) = map.and_then(|map| map.ground.as_mut()) {
            ground.set_closed(plane, is_closed);
        }
    }

    /// A foe that was not there before, as in an ambush.
    /// One that somebody else of the party has made, where that one stands. It does nothing.
    pub fn add_spirit(&mut self, at: Position, kind: ModelId) -> AgentId {
        let id = self.new_id();
        self.units.push(Unit::spirit(id, at, kind));
        id
    }

    pub fn add_foe(&mut self, foe: Foe) {
        if self.map.loaded {
            let id = self.new_id();
            self.units.push(Unit::foe(id, foe));
        }
    }

    /// A chest that needs no lockpick appears, as at the end of a challenge. `gadget` is its kind, as the game has it.
    pub fn add_chest(
        &mut self,
        at: Position,
        gadget: u32,
        inside: impl IntoIterator<Item = Stuff>,
    ) {
        if self.map.loaded {
            let chest = SimChest {
                at,
                gadget,
                inside: inside.into_iter().collect(),
                is_locked: false,
                changes: None,
            };
            let id = self.new_id();
            self.units.push(Unit::chest(id, &chest));
        }
    }

    /// Loads another map, for example after an answer to an NPC. Nothing happens if the scenario has no such map. With the ID
    /// of the current one, it is another one with this ID if there is one: from an outpost into its mission, or into another
    /// part of a dungeon.
    pub fn change_map(&mut self, to: MapId) {
        if let Some(place) = self.next_map(to) {
            self.leave(place, self.maps[place].entry);
        }
    }

    /// The same, and the party arrives at a place of its own there.
    pub fn change_map_to(&mut self, to: MapId, at: Position) {
        if let Some(place) = self.next_map(to) {
            self.leave(place, at);
        }
    }

    /// Begins the mission of the current outpost: the explorable map with the same ID. Nothing happens if the scenario has none.
    pub fn begin_mission(&mut self) {
        let id = self.map.id;
        let is_it = |map: &Map| map.id == id && map.instance == Instance::Explorable;
        if let Some(place) = self.maps.iter().position(is_it) {
            self.leave(place, self.maps[place].entry);
        }
    }
}

/// Time and map changes.
impl World {
    pub(crate) fn new(scenario: Scenario) -> Self {
        let heroes = scenario.heroes.iter().chain(&scenario.available);
        let known_skills = std::iter::once(&scenario.player)
            .chain(heroes.map(|(_, hero)| hero))
            .flat_map(|character| character.skills.iter().cloned())
            .chain(scenario.known_skills)
            .collect();
        let mut world = Self {
            now: Duration::ZERO,
            next_tick: TICK,
            // `Scenario::new` takes a map, so there is always one
            map: MapState {
                id: scenario.maps[0].id,
                instance: Instance::Loading,
                loaded: false,
            },
            maps: scenario.maps,
            place: 0,
            reads_maps: scenario.reads_maps,
            read_for: None,
            character: scenario.player,
            hero_characters: scenario.heroes,
            henchmen: Vec::new(),
            for_hire: Vec::new(),
            available_heroes: scenario.available,
            known_skills,
            lacking: scenario.lacking,
            title: None,
            food_effects: scenario.food_effects,
            begins_with: scenario.begins_with,
            ghost: scenario.ghost,
            weapon_set: None,
            loading_time: scenario.loading,
            loading: None,
            unsettled: None,
            left_behind: Vec::new(),
            kept_ids: scenario.keeps_ids.then(Vec::new),
            outage: None,
            outpost: None,
            units: units::Units::new(),
            next_id: 1,
            next_buff: 1,
            next_outbreak: 1,
            block: None,
            is_blocked: false,
            past: None,
            party_flag: None,
            cinematic: None,
            footing: None,
            player_walks: None,
            combat: None,
            ground_changes: 0,
            heights: None,
            target: None,
            called: None,
            followed: None,
            attacked: None,
            next_foe: None,
            talking_to: None,
            talk: talk::Talk::default(),
            quests: Vec::new(),
            active_quest: None,
            quest_markers: Vec::new(),
            tasks: tasks::Tasks::new(scenario.tasks),
            maker: scenario.maker,
            hard_mode: scenario.hard_mode,
            tolls: Vec::new(),
            spear_waits: false,
            spear_strikes_at: None,
            is_vanquish: false,
            killed: 0,
            defeat_at: None,
            revival_at: None,
            awake_shrines: Vec::new(),
            defeated: false,
            is_lifted: false,
            factions: scenario.factions,
            faction_kills: 0,
            experience: scenario.experience,
            title_points: scenario.titles,
            deeds: scenario.deeds,
            gold: scenario.gold,
            skill_book: scenario.skill_book,
            armor: Vec::new(),
            bags: scenario
                .bags
                .into_iter()
                .map(|(bag, slots)| (bag, vec![None; slots]))
                .collect(),
            next_item: 0,
            trade: trade::Trade::default(),
            bonus: scenario.bonus,
            login_number: scenario.login_number,
            district: scenario.district,
            party_id: scenario.party_id,
            invited_by: scenario.invited_by,
            friends: scenario.friends,
            is_drawn: true,
            status: None,
            shows_storage: false,
            whispers: None,
            fights: None,
            flashes: 0,
            dice: Dice(scenario.seed),
            pending: Vec::new(),
            second_strikes: Vec::new(),
            shots: Vec::new(),
            laid: Vec::new(),
            hidden: Vec::new(),
            goals: goals::Goals::default(),
            depth: 0,
            in_front_of: None,
            arrived_at: Duration::ZERO,
            trodden: Vec::new(),
            falls_next: HashMap::new(),
            ping: scenario.ping,
            ping_varies: scenario.ping_varies,
            ping_now: 0.5,
            commands_take: scenario.commands_take,
            sleeps_longer: scenario.sleeps_longer,
            shows_ready_after: scenario.shows_ready_after,
            commands: VecDeque::new(),
            plans: scenario.plans,
            losses: Vec::new(),
            closed: false,
            unreadable: Vec::new(),
            late: Vec::new(),
            because: SkillId(0),
            lost_to_arrows: blame::Shares::new(),
            got_by_arrows: blame::Got::default(),
            history: VecDeque::new(),
            log: Vec::new(),
        };
        for mut stuff in scenario.armor {
            stuff.item.id = world.new_item();
            world.armor.push(stuff);
        }
        for stuff in scenario.carried {
            world.put_away(stuff, false);
        }
        for stuff in scenario.stored {
            world.put_away(stuff, true);
        }
        world.map.instance = world.maps[0].instance;
        world.read_later(0);
        world.arrive(world.maps[0].entry);
        world.run_plans();
        world
    }

    /// As long as a sleep of this time really lasts.
    pub(crate) fn length_of_sleep(&mut self, time: Duration) -> Duration {
        match self.sleeps_longer.is_zero() {
            true => time,
            false => time + self.sleeps_longer.mul_f32(self.dice.roll()),
        }
    }

    pub(crate) fn pass_time_to(&mut self, time: Duration) {
        while self.next_tick <= time {
            self.now = self.next_tick;
            self.next_tick += TICK;
            self.tick();
        }
        self.now = self.now.max(time);
    }

    fn tick(&mut self) {
        // The game has ended, only the clock goes on
        if self.closed {
            return;
        }
        self.run_plans();
        let is_measured = self.now.as_millis().is_multiple_of(PING_STAYS.as_millis());
        if is_measured && !self.ping_varies.is_zero() {
            self.ping_now = self.dice.roll();
        }
        if self.is_cut_off() {
            self.commands.retain(|(at, _)| *at > self.now);
            self.remember();
            return;
        }
        while let Some((_, command)) = self.commands.pop_front_if(|(at, _)| *at <= self.now) {
            if let Err(reason) = self.carry_out(&command) {
                self.happened(Happened::Refused { command, reason });
            }
        }
        self.load();
        if self.cinematic.is_some_and(|(_, end)| end <= self.now) {
            self.cinematic = None;
        }
        if self.cinematic.is_none() {
            self.swap_arms();
            if self.now.as_millis().is_multiple_of(THINK.as_millis()) {
                self.show_hidden();
                self.think();
                self.tend_spears();
            }
            self.act_all();
            self.enters_combat();
            self.fight_on();
            self.tend_laid();
            self.tend_ground();
            self.spread();
            self.work_each_second();
            self.end_staying();
        }
        self.bury();
        self.end_summoned();
        self.end_old_effects();
        self.note_deeds();
        if self
            .now
            .as_millis()
            .is_multiple_of(goals::LOOKS.as_millis())
        {
            self.follow_goals();
            self.tend_tasks();
        }
        self.check_defeat();
        self.use_exits();
        self.remember();
    }

    fn run_plans(&mut self) {
        let now = self.now;
        if self.plans.iter().all(|plan| plan.at > now) {
            return;
        }
        let mut due: Vec<Plan> = self.plans.extract_if(.., |plan| plan.at <= now).collect();
        // Stable: plans for the same time stay in the order they were made
        due.sort_by_key(|plan| plan.at);
        for plan in due {
            (plan.happens)(self);
        }
    }

    fn leave(&mut self, to: usize, arrive: Position) {
        if self.loading.is_some() {
            return;
        }
        self.happened(Happened::Left(self.map.id));
        let (dead, living): (Vec<_>, Vec<_>) =
            self.foes().into_iter().partition(|foe| foe.is_dead());
        self.left_behind.push(LeftBehind {
            map: self.map.id,
            to: self.maps[to].id,
            living_foes: living.iter().map(|foe| foe.id).collect(),
            dead_foes: dead.len(),
            hidden_foes: self.hidden_foes(),
        });
        self.map.instance = Instance::Loading;
        self.map.loaded = false;
        self.tolls = self.units[..self.party_size()]
            .iter()
            .map(|unit| unit.toll.carried())
            .collect();
        self.units.clear();
        self.pending.clear();
        self.second_strikes.clear();
        self.shots.clear();
        self.laid.clear();
        self.hidden.clear();
        self.block = None;
        self.party_flag = None;
        self.cinematic = None;
        self.target = None;
        (self.called, self.followed) = (None, None);
        (self.attacked, self.next_foe) = (None, None);
        self.talking_to = None;
        self.in_front_of = None;
        self.defeat_at = None;
        self.revival_at = None;
        self.awake_shrines.clear();
        self.loading = Some(Loading {
            to,
            arrive,
            began: self.now,
            takes: self.loading_time,
        });
        self.part_ways();
    }

    /// The game cannot begin the mission: a long loading screen, and then the same outpost again, in normal mode.
    fn send_back(&mut self) {
        self.leave(self.place, self.maps[self.place].entry);
        if let Some(loading) = &mut self.loading {
            loading.takes = loading.takes.max(SENT_BACK);
        }
        self.hard_mode = false;
    }

    /// Not all values change at the same moment.
    // GWA2.au3: WaitMapLoading
    fn load(&mut self) {
        let Some(loading) = &self.loading else {
            return;
        };
        let (to, arrive) = (loading.to, loading.arrive);
        let passed = self.now - loading.began;
        let takes = loading.takes;
        if passed >= takes / 2 {
            self.map.id = self.maps[to].id;
        }
        if passed >= takes {
            self.map.instance = self.maps[to].instance;
        }
        if passed >= takes + SETTLE_TIME {
            self.read_later(to);
            self.place = to;
            self.loading = None;
            self.arrive(arrive);
        }
    }

    /// Before the player arrives on a map that is [`Map::later`]. The last one goes back to what it was.
    fn read_later(&mut self, to: usize) {
        if let Some(before) = self.read_for.take() {
            self.maps[self.place] = before;
        }
        let map = &self.maps[to];
        let reads = self.reads_maps.as_ref().filter(|_| map.is_later);
        if let Some(read) = reads.and_then(|read| read(map.id, map.instance)) {
            self.read_for = Some(std::mem::replace(&mut self.maps[to], read));
        }
    }

    fn arrive(&mut self, at: Position) {
        let id = self.map.id;
        self.map.loaded = true;
        self.arrived_at = self.now;
        self.faction_kills = 0;
        self.trodden.clear();
        self.falls_next.clear();
        self.is_blocked = false;
        self.defeated = false;
        let was_lifted = std::mem::take(&mut self.is_lifted);
        self.killed = 0;
        self.is_vanquish = self.hard_mode && self.map.instance == Instance::Explorable;
        self.show_marker();
        if self.map.instance == Instance::Outpost {
            self.outpost = Some(self.place);
            self.change_henchmen();
            self.send_surplus_away();
        }

        if self.map.instance == Instance::Explorable || was_lifted {
            self.make_party_anew();
        }

        let id_of_player = self.id_of_member(0);
        let mut player = Unit::character(id_of_player, Role::Player, at, &self.character);
        player.agent.login_number = self.login_number;
        if self.is_lifted {
            player.agent.level = growth::HIGHEST;
        }
        self.units.push(player);
        self.find_footing();
        for index in 0..self.hero_characters.len() {
            let id = self.id_of_member(index + 1);
            let place = at.towards(index as f32, follow_distance(index + 1));
            let hero = &self.hero_characters[index].1;
            let hero = Unit::character(id, Role::Hero { flag: None }, place, hero);
            self.units.push(hero);
        }
        self.bring_henchmen(at);
        self.stand_with_player();
        // Death penalty and morale stay from one area to the next, and end in an outpost
        let tolls = std::mem::take(&mut self.tolls);
        if self.map.instance != Instance::Outpost {
            for (unit, toll) in self.units.iter_mut().zip(tolls) {
                unit.toll = toll;
                unit.set_morale(toll.morale);
            }
        }
        let map = self.here();
        let (npcs, foes) =
            map.map_or_else(Default::default, |map| (map.npcs.clone(), map.foes.clone()));
        let companions = map.map_or_else(Vec::new, |map| map.companions.clone());
        let (items, chests) = map.map_or_else(Default::default, |map| {
            (map.items.clone(), map.chests.clone())
        });
        for npc in npcs {
            let id = self.new_id();
            self.units.push(Unit::npc(id, &npc));
        }
        let allies = self.here().map(|map| map.allies.clone());
        self.place_allies(allies.unwrap_or_default());
        for (number, way) in (2..).zip(companions) {
            let id = self.new_id();
            self.units.push(Unit::companion(id, number, &way));
        }
        for foe in foes {
            if foe.hides || foe.wave > 0 {
                self.hide(foe);
                continue;
            }
            let id = self.new_id();
            self.units.push(Unit::foe(id, foe));
        }
        for chest in chests {
            let id = self.new_id();
            self.units.push(Unit::chest(id, &chest));
        }
        let fires = self.here().map(|map| map.fires.len()).unwrap_or(0);
        for number in 0..fires {
            let id = self.new_id();
            let fire = self.here().and_then(|map| map.fires.get(number));
            let unit = fire.map(|fire| Unit::fire(id, fire));
            self.units.extend(unit);
        }
        for (at, stuff, owner) in items {
            self.drop_stuff(at, stuff, owner);
        }
        if self.map.instance != Instance::Outpost {
            for index in 0..self.party_size() {
                self.begin_here(index);
            }
        }
        self.happened(Happened::Arrived(id));
        self.begin_goals();
    }

    /// On the plane that it is on, or else on the lowest one there.
    fn find_footing(&mut self) {
        let Some(player) = self.units.first() else {
            return;
        };
        let (at, plane) = (player.agent.position, player.agent.plane);
        let ground = self.here().and_then(|map| map.ground.as_ref());
        let footing = ground.and_then(|ground| {
            let own = ground.find(at, |it| it.plane == plane);
            own.or_else(|| ground.find(at, |_| true))
        });
        let plane = ground
            .zip(footing)
            .map(|(ground, place)| ground.plane_of(place));
        self.footing = footing;
        self.units[0].agent.plane = plane.unwrap_or(0);
    }

    fn use_exits(&mut self) {
        let Some(player) = self.units.first() else {
            return;
        };
        if !player.agent.is_moving() {
            return;
        }
        let at = player.agent.position;
        let exit = self.here().and_then(|map| {
            let mut exits = map.exits.iter();
            exits.find(|exit| exit.begins.distance_to(at) <= EXIT_SIZE)
        });
        if let Some((to, arrive)) = exit.map(|exit| (exit.to, exit.arrive))
            && let Some(to) = self.next_map(to)
        {
            self.leave(to, arrive);
        }
    }

    /// Keeps views for as long as a late value needs them.
    fn remember(&mut self) {
        let Some(longest) = self.late.iter().map(|(_, by)| *by).max() else {
            return;
        };
        let oldest = self.now.saturating_sub(longest);
        while self.history.get(1).is_some_and(|view| view.at <= oldest) {
            self.history.pop_front();
        }
        let view = self.view();
        self.history.push_back(view);
    }

    /// Shrines become active when the party comes near.
    // https://wiki.guildwars.com/wiki/Resurrection_Shrine
    fn wake_shrines(&mut self) {
        let Some(map) = self.here() else {
            return;
        };
        let asleep = (0..map.shrines.len()).filter(|number| !self.awake_shrines.contains(number));
        let party = &self.units[..self.party_size().min(self.units.len())];
        let wakes = asleep.filter(|&number| {
            let shrine = map.shrines[number];
            shrine.wakes.is_none_or(|within| {
                let mut living = party.iter().filter(|unit| !unit.agent.is_dead());
                living.any(|unit| unit.agent.position.distance_to(shrine.at) <= within)
            })
        });
        let wakes: Vec<_> = wakes.collect();
        self.awake_shrines.extend(wakes);
    }

    /// All players are dead, and no living hero could resurrect them.
    // https://wiki.guildwars.com/wiki/Death
    fn is_wiped(&self) -> bool {
        self.units.iter().all(|unit| {
            unit.agent.is_dead()
                || !(unit.is_party() || unit.is_companion())
                || matches!(unit.role, Role::Hero { .. }) && !unit.can_revive()
        })
    }

    /// The active shrine that is the nearest to the party on average. `None` if there is none, or if none works any more: in
    /// hard mode that is so once the whole party has the highest death penalty.
    // https://wiki.guildwars.com/wiki/Resurrection_Shrine and https://wiki.guildwars.com/wiki/Death_Penalty
    fn shrine_for_party(&self) -> Option<Position> {
        let party = &self.units[..self.party_size().min(self.units.len())];
        if self.hard_mode && party.iter().all(|unit| unit.has_worst_morale()) {
            return None;
        }
        let map = self.here()?;
        let awake = self.awake_shrines.iter();
        let awake = awake.filter_map(|&number| map.shrines.get(number));
        let far = |at: Position| -> f32 {
            let all = party.iter();
            all.map(|unit| unit.agent.position.distance_to(at)).sum()
        };
        awake
            .map(|shrine| shrine.at)
            .min_by(|one, other| far(*one).total_cmp(&far(*other)))
    }

    fn check_defeat(&mut self) {
        if self.defeated
            || self.goals.is_won
            || self.map.instance != Instance::Explorable
            || !self.map.loaded
        {
            return;
        }
        self.wake_shrines();
        if self.units.is_there(Mark::Failed) {
            let mut had_to_live = self.units.iter().filter(|it| it.fails_mission());
            let name = had_to_live.find_map(|unit| unit.names.iter().flatten().next());
            let name = name.map_or_else(|| "an ally".to_owned(), |it| it.to_string());
            self.happened(Happened::LostByDeathOf(name));
            if !self.fails_quest() {
                self.defeat_at = Some(self.now);
            }
        }
        if !self.is_wiped() {
            self.revival_at = None;
        } else if self.defeat_at.is_none() {
            match self.shrine_for_party() {
                Some(shrine) => self.wait_at_shrine(shrine),
                None => self.defeat_at = Some(self.now + DEFEAT_TIME),
            }
        }
        if self.defeat_at.is_some_and(|at| at <= self.now) {
            self.defeated = true;
            self.happened(Happened::Defeated);
        }
    }

    /// The dead come back with all their health and energy, and the living keep what they have.
    // https://wiki.guildwars.com/wiki/Death
    fn wait_at_shrine(&mut self, shrine: Position) {
        let at = *self.revival_at.get_or_insert(self.now + SHRINE_TIME);
        if at > self.now {
            return;
        }
        self.revival_at = None;
        self.happened(Happened::BackAtShrine(shrine));
        for index in 0..self.party_size() {
            let is_dead = self.units[index].agent.is_dead();
            if is_dead {
                self.revive(index);
            }
            let unit = &mut self.units[index];
            unit.stop();
            (unit.agent.position, unit.agent.plane) = (shrine, 0);
            unit.way = None;
            if is_dead {
                unit.health = unit.max_health as f32;
                unit.energy = unit.most_energy();
                self.make_untouchable(index);
            }
        }
        self.find_footing();
        self.stand_with_player();
    }

    /// Heroes that came in with the player or were revived beside it are on its plane, and not on the ground below a bridge.
    fn stand_with_player(&mut self) {
        let plane = self.units.first().map_or(0, |player| player.agent.plane);
        for index in 1..self.party_size() {
            self.units[index].agent.plane = plane;
        }
    }

    fn happened(&mut self, what: Happened) {
        self.log.push(Entry { at: self.now, what });
    }

    /// For somebody of the party who comes to a map: the player has the number 0. In the game everybody is new there.
    fn id_of_member(&mut self, number: usize) -> AgentId {
        let kept = self.kept_ids.as_ref().and_then(|ids| ids.get(number));
        if let Some(id) = kept {
            return *id;
        }
        let id = self.new_id();
        if let Some(ids) = &mut self.kept_ids {
            ids.push(id);
        }
        id
    }

    fn new_id(&mut self) -> AgentId {
        let id = AgentId(self.next_id);
        self.next_id += 1;
        id
    }

    fn find(&self, id: AgentId) -> Option<usize> {
        self.units.find(id)
    }

    /// The current map, or the last one while the next loads.
    fn here(&self) -> Option<&Map> {
        self.maps.get(self.place)
    }

    fn find_map(&self, id: MapId) -> Option<&Map> {
        self.maps.iter().find(|map| map.id == id)
    }

    /// See [`World::change_map`].
    fn next_map(&self, id: MapId) -> Option<usize> {
        let places = || (0..self.maps.len()).filter(|&place| self.maps[place].id == id);
        let other = places().find(|&place| place != self.place && id == self.map.id);
        other.or_else(|| places().next())
    }

    /// The player, the heroes and the henchmen, 0 while a map loads.
    fn party_size(&self) -> usize {
        let henchmen = self.henchmen.len();
        self.units
            .len()
            .min(1 + self.hero_characters.len() + henchmen)
    }

    /// Those whose skills can be read and who take orders: the player and the heroes, 0 while a map loads.
    fn commanded(&self) -> usize {
        self.units.len().min(1 + self.hero_characters.len())
    }
}
