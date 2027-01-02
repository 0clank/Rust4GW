//! One agent: the player, a hero, a foe, an NPC, an item on the ground or a chest.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use gw_core::{
    ActiveEffect, Agent, AgentId, AgentKind, Allegiance, Faction, ItemId, Maintained, ModelId,
    Position, SkillId, Skillbar, SkillbarSlot,
};

use crate::Stuff;
use crate::fight::{Aim, Does, Fighter, Piece, SkillKind, Spirit, Stay, Staying, Which};
use crate::ground::Place;
use crate::ms;
use crate::noted::Noted;
use crate::scenario::{
    Answer, Character, Effect, FireKind, Foe, FormFor, MapAlly, Moves, Npc, Shop, SimChest,
    SimFire, SimSkill,
};
use crate::sides::Side;
use crate::summons::Summoned;
use crate::world::arms::Arms;
use crate::world::bodies::Around;
use crate::world::chain::Struck;
use crate::world::flee::Flight;
use crate::world::morale::Toll;
use crate::world::units::{SlotNote, StayNote};

/// Heroes react to some things only after a while.
#[derive(Clone, Copy, Debug, Default)]
pub struct Noticed {
    /// Somebody on its side has a hex,
    pub hex: bool,
    /// or a minion has one.
    pub hexed_minion: bool,
    /// A minion has little health.
    pub hurt_minion: bool,
}

/// Way per second.
pub(crate) const WALKING_SPEED: f32 = 290.0;
/// Time between two attacks, and for attack skills.
// Utils.au3: GetWeaponAttackTime, that of a sword
pub(crate) const ATTACK_TIME: Duration = ms(1_330);
/// They have energy without using it, but nobody wrote down how much. This is what every character has without armor.
// https://wiki.guildwars.com/wiki/Minion and https://wiki.guildwars.com/wiki/Energy
const ENERGY_OF_MINION: u32 = 20;
/// So long others know whom a foe has gone for. The recordings show that they do, see `OF_COMPANY_BEFORE`.
pub(crate) const REMEMBERED: Duration = ms(8_000);

pub(crate) struct Unit {
    /// Without health and energy: see [`Unit::shown`].
    pub agent: Agent,
    /// Where its last step began, while it walks straight on. Then `agent` still has the direction and the speed of an earlier step:
    /// see [`Unit::heading`].
    pub step_from: Option<Position>,
    pub role: Role,
    pub speed: f32,
    pub damage: u32,
    pub reach: f32,
    pub health: f32,
    pub max_health: u32,
    pub energy: f32,
    pub max_energy: u32,
    /// Arrows of health and energy that it had at the last thought.
    pub arrows: (f32, f32),
    /// Of the most health and energy, what is only there for now.
    pub for_now: (i32, i32),
    /// The ranks its skills go by at the moment, if they are not the usual ones, and the attribute that its elite skills go by.
    pub other_ranks: Option<OtherRanks>,
    /// What it can change into, and what it is now if it has done that.
    pub forms: Vec<Form>,
    pub form: Option<usize>,
    /// Its own skills, while it has those of a form.
    pub own_skills: Option<Vec<Slot>>,
    /// The slot of the skill that has given it the form.
    pub form_slot: Option<usize>,
    /// How far it reached and how long its attacks took before the form.
    pub own_arms: Option<(f32, Duration)>,
    /// What it is with each of its weapon sets, and which one it wears. Empty if it has only one.
    pub arms: Arc<[Arms]>,
    pub worn_set: usize,
    /// Its own side, while it fights for another one.
    pub own_side: Option<(Side, Allegiance)>,
    /// How often it has stood up again after being knocked out.
    pub knock_outs: u32,
    /// How far it is put to rest, of 1,000.
    pub rest: u32,
    pub kills: u32,
    /// Damage that others have kept off it in this second, and which one that is.
    pub spared: (u64, f32),
    /// It has made another one like it.
    pub has_duplicate: bool,
    /// Points of Overcast that are left.
    pub overcast: f32,
    pub skills: Noted<Vec<Slot>, SlotNote>,
    /// Slots that a hero does not use by itself.
    pub disabled: [bool; 8],
    pub doing: Doing,
    pub cast: Option<Cast>,
    /// End of the aftercast.
    pub free_at: Duration,
    /// Until then a foe that came out uses skills only for itself and its allies.
    pub turns_to_others_at: Duration,
    /// Until then it looks as if it were still casting its last skill.
    pub poses_until: Duration,
    pub next_hit: Duration,
    /// Until then a foe attacks, and does not look for a skill.
    pub attacks_until: Duration,
    /// How a foe begins its fight, `None` once it has done something in it.
    pub opening: Option<Opening>,
    /// Has used a skill since it began an attack.
    pub used_skill_last: bool,
    /// When it used its last shout.
    pub shouted_at: Option<Duration>,
    /// Its target has gone away since its last attack, and it goes after it.
    pub follows: bool,
    /// It was attacking when it began the last skill, and not in the middle of using skills.
    pub was_attacking: bool,
    /// What a hero has noticed while it did something else.
    pub noticed: Noticed,
    /// The last skill that it was busy with, and when it still was.
    pub last_cast: Option<(Cast, Duration)>,
    pub hurt_at: Option<Duration>,
    /// When it last attacked, or began to use a skill on somebody of the other side.
    pub fought_at: Option<Duration>,
    /// When it last attacked, with the weapon or a skill.
    pub attacked_at: Option<Duration>,
    /// What spirits think of it for now, and what minions do.
    pub favors: [Favor; 2],
    /// From how far away minions take a long leg towards it, and until when. All that set out together agree.
    pub far_from: Option<(Duration, f32)>,
    /// Since it died: when the minions that attacked it turn to somebody else.
    pub left_at: Option<Duration>,
    /// The last time that something kept its health from coming back by itself.
    pub stirred_at: Option<Duration>,
    /// When it last gained adrenaline or was hit, also by a hit that took nothing.
    pub raged_at: Option<Duration>,
    /// Health that a deep wound has taken, and that comes back when it ends.
    pub wound: f32,
    /// Until then it lies on the ground.
    pub down_until: Duration,
    /// Points of the last hit it took, and energy of the last skill it used.
    pub last_hit: f32,
    /// And what it took from somebody.
    pub last_dealt: f32,
    /// How long the thing has been on it that does something at the moment.
    pub last_on: Duration,
    /// Damage of the hardest hit since it was put on.
    pub hardest_hit: f32,
    /// Its pet is dead.
    pub lost_pet: bool,
    pub last_kept_off: f32,
    /// Whether its last attack was a critical hit.
    pub last_critical: bool,
    /// It is so for the hit that is being counted right now.
    pub strikes_critically: bool,
    /// Where the hit that is being counted right now strikes it.
    pub struck_piece: Option<Piece>,
    pub last_cost: u32,
    pub last_used: Option<usize>,
    pub last_stopped: Option<usize>,
    /// Where it was before a skill took it somewhere at once.
    pub came_from: Option<(Position, u32)>,
    /// Points of damage that it took within the last second, and when.
    pub hurts: Vec<(Duration, f32)>,
    /// How many its last attack skill has hit.
    pub last_struck: u32,
    /// Until then it is drunk.
    pub drunk_until: Duration,
    /// When it last got energy from somebody who died.
    pub reaped: Vec<Duration>,
    /// When its health reached 0. The game calls it dead a moment later.
    pub fell_at: Option<Duration>,
    pub effects: Vec<ActiveEffect>,
    /// Which of the effects are only shown as long as what the skill left stays.
    pub shown_staying: Vec<SkillId>,
    /// It is seen without a weapon, because it holds the ashes of an item spell.
    pub shows_ashes: bool,
    /// Which of the effects are of something it ate.
    pub ends_with_death: Vec<SkillId>,
    /// Enchantments it keeps up, on whomever.
    pub maintained: Vec<Maintained>,
    pub toll: Toll,
    /// What it carries in both hands.
    pub bundle: Option<Stuff>,
    /// If it fights by the rules of the game.
    pub fighter: Option<Fighter>,
    pub side: Side,
    /// The camps that a foe has noticed.
    pub at_war: u32,
    /// Whom a foe has heard of from others and will fight.
    pub told: Vec<ToldOf>,
    /// Where the fight is that a foe has heard of, until it is near somebody there.
    pub called_to: Option<Position>,
    /// What a mission calls it, by itself and with others: see [`crate::mission`].
    pub names: [Option<Arc<str>>; 2],
    /// It cannot have less than 1 health.
    pub is_deathless: bool,
    /// It is this foe a moment after its death.
    pub rises_as: Option<Box<Foe>>,
    /// An ally that will be this foe.
    pub turns_into: Option<Box<Foe>>,
    /// An ally that lives again after its death, as it came to the map.
    pub returns_as: Option<Box<MapAlly>>,
    /// An ally that goes along or stays when the player talks to it.
    pub minds_player: bool,
    /// How many interruptions a skill has withstood that takes more than one.
    pub withstood: u32,
    /// Which skill of whom has hit it at a place that is damaged again and again, and when.
    pub area_hits: Vec<(SkillId, AgentId, Duration)>,
    pub flight: Option<Flight>,
    /// When one that follows somebody last looked where to go, counted in turns, and the place.
    pub led: Option<(u128, Position)>,
    /// It stands until then: a minion or a foe for a moment on its way, or the player who has just picked something up.
    pub rests_until: Duration,
    /// A hero that goes back to the player and does nothing else until it is there.
    pub comes_back: bool,
    /// A hero that will do so after what it does now.
    pub wants_back: bool,
    /// What a hero that stands or walks begins with the next beat.
    pub plan: Option<Doing>,
    /// Whether a hero was so far from the player that it goes straight there, and is not back yet.
    pub is_left_behind: bool,
    /// When a foe was in the reach of a hero for the last time, and from when on the hero knows that none is.
    pub last_foe: Option<(Duration, Duration)>,
    /// The foe that a hero has chosen by itself while the player has none.
    pub own_foe: Option<AgentId>,
    /// Somebody whom a hero leaves alone up to this moment, because the way there leads too far away.
    pub too_far: Option<(AgentId, Duration)>,
    /// The last foe of a hero has died under its attack, and it has done nothing since.
    pub lost_foe: bool,
    /// How much further it goes although its target is in range.
    pub walks_on: Option<f32>,
    /// The corner of its way on which it stops, because a piece of it ends there.
    pub stops_at: Option<Position>,
    /// Until when a hero, minion or foe walks towards its target before it decides anew.
    pub leg: Option<Duration>,
    /// How far beside its target it walks to on this leg.
    pub goes_beside: (f32, f32),
    pub staying: Noted<Vec<Staying>, StayNote>,
    pub struck: Vec<Struck>,
    pub spirit: Option<SpiritState>,
    pub minion: Option<MinionState>,
    /// Dead, and its corpse can still be used.
    pub leaves_corpse: bool,
    /// And so many more lie at the same place.
    pub more_corpses: u32,
    pub is_fleshy: bool,
    /// An attack that has begun and not landed yet.
    pub swing: Option<Swing>,
    /// End of its last attack, with the weapon or a skill, which lands about halfway.
    pub attack_ends: Duration,
    /// Since the last one that was a skill, for those who use one by themselves.
    pub attacks_begun: u32,
    /// Whom a foe has chosen.
    pub aim: Option<AgentId>,
    /// Whom a foe used its last skill on that was no attack, and when.
    pub skill_aim: Option<(AgentId, Duration)>,
    /// Whom its last attack was on, with the weapon or a skill.
    pub attacked: Option<AgentId>,
    /// All it has gone for within [`REMEMBERED`], and when it last did.
    pub went_for: Vec<(AgentId, Duration)>,
    /// The way of all but the player.
    pub way: Option<Way>,
    pub around: Around,
    /// What it has had of all that spreads. It gets each only once.
    pub caught: Vec<u32>,
}

/// A way around walls.
#[derive(Clone)]
pub(crate) struct Way {
    /// Where it leads to.
    pub to: Position,
    /// The point of the ground that is nearest to it.
    pub end: Position,
    /// The points that are left, the next one first. Empty if it cannot get nearer.
    pub points: VecDeque<Place>,
    /// The piece of ground it stands on now.
    pub piece: usize,
    pub looked_at: Duration,
    /// It had to go around somebody, so the next point may be behind a wall now.
    pub is_left: bool,
    /// How fast the last step was, per second.
    pub speed: f32,
}

impl Way {
    /// It can go on like this to get there.
    pub fn leads_on_to(&self, to: Position) -> bool {
        !self.is_left && self.to.distance_to(to) <= GOAL_MOVED && !self.points.is_empty()
    }

    /// Where it turns next. `None` if it leads straight to the end.
    pub fn next_corner(&self) -> Option<Position> {
        let next = self.points.front().filter(|_| self.points.len() > 1);
        next.map(|place| place.at)
    }

    pub fn length_from(&self, start: Position) -> f32 {
        let add = |(length, last): (f32, Position), next: &Place| {
            (length + last.distance_to(next.at), next.at)
        };
        self.points.iter().fold((0.0, start), add).0
    }
}

/// What a foe has in mind before the first thing that it does in a fight.
#[derive(Clone, Copy, Default)]
pub(crate) struct Opening {
    /// The slots of the skills that it has already thought about. It rather begins with an attack than with these.
    pub weighed: [bool; 8],
}

pub(crate) struct SpiritState {
    pub is: Spirit,
    pub master: AgentId,
    /// It came from this one.
    pub skill: SkillId,
    /// Which of those that came at once. Two with the same one are of the same type.
    pub number: u32,
    pub made: Duration,
    pub until: Duration,
    /// It died because it protected somebody.
    pub wore_out: bool,
    /// Its attack is a skill that takes until then, also after the shot has left.
    pub shoots_until: Duration,
}

pub(crate) struct MinionState {
    pub master: AgentId,
    /// It was raised with this one.
    pub skill: SkillId,
    pub born: Duration,
    /// Its master can have only one like it.
    pub is_only_one: bool,
    pub is_pet: bool,
    /// How long its master can use no skill when it dies.
    pub hurts_for: Duration,
    /// Whether it has made up its mind about whom to attack next, since its last attack began.
    pub has_chosen: bool,
    /// When it looks around once more, although its attack has begun already.
    pub looks_at: Option<Duration>,
    /// While it follows its master.
    pub follows: Option<Follows>,
    /// How many corpses it leaves.
    pub corpses: u32,
}

/// How a minion follows its master.
#[derive(Clone, Copy)]
pub(crate) struct Follows {
    /// Which place behind it the minion has.
    pub number: usize,
    /// Where that was when it last looked.
    pub to: Position,
    pub looks_at: Duration,
    /// It has nothing to walk until then.
    pub is_there: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct Swing {
    pub target: AgentId,
    pub lands: Duration,
    /// What it does instead of an attack with the weapon alone.
    pub skill: Option<SkillId>,
}

pub(crate) enum Role {
    Player,
    Hero {
        flag: Option<Position>,
    },
    /// Another player of the party, and the points this one still goes to.
    Companion {
        way: VecDeque<Position>,
    },
    Npc {
        answers: Vec<(gw_core::DialogId, Answer)>,
        /// Those of them that are only offered after another one.
        later: Vec<gw_core::DialogId>,
        texts: Vec<(gw_core::DialogId, String)>,
        name: Option<String>,
        says: Option<String>,
        /// The points that can be handed in here.
        takes: Option<Faction>,
        gives: Option<Stuff>,
        shop: Shop,
        teaches: Vec<SkillId>,
    },
    Foe {
        kind: Box<Foe>,
        awake: bool,
    },
    Item {
        stuff: Stuff,
    },
    Chest {
        /// `None` once it is open.
        inside: Option<Vec<Stuff>>,
        is_locked: bool,
    },
    /// An ally that fights with its own skills and is not in the party.
    Summoned {
        stays: Stays,
        /// When its time is over, if an item or a skill has called it. The others belong to the map.
        until: Option<Duration>,
        by: Option<CalledBy>,
        leaves_corpse: bool,
        /// The mission fails when it dies.
        must_live: bool,
        fights: bool,
        /// Whether it goes after hurt ones to heal them.
        follows_hurt: bool,
        patrol: Patrol,
    },
    /// What happens when somebody uses it.
    Object(Answer),
    /// Its group is a place in [`crate::Map`], for what happens when all of them burn.
    Brazier {
        burns: bool,
        group: Option<usize>,
    },
    /// A spider web or an egg, and what happens when it burns.
    Web(Answer),
}

/// Points that an ally goes to without a foe, again and again. The first one is next.
#[derive(Clone, Debug, Default)]
pub struct Patrol {
    pub points: VecDeque<Position>,
    pub speed: f32,
    /// It walks to the first point, and does not fight.
    pub is_walking: bool,
}

/// The skill that called an ally, and whose it was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalledBy {
    pub master: AgentId,
    pub skill: SkillId,
    /// The next one like this takes its place.
    pub is_only_one: bool,
}

/// Where an ally is without a foe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stays {
    /// It goes to its master when it is farther away than the first number, until it is as close as the second one.
    With(AgentId, f32, f32),
    At(Position),
    /// It goes there, and fights nobody on the way.
    Runs(Position),
}

/// Of each attribute, by itself and for its skills.
pub(crate) type OtherRanks = (Vec<(u32, u32)>, Option<(Which, &'static str)>);

pub(crate) struct Slot {
    /// Shared, because whoever thinks about using it takes a copy.
    pub skill: Arc<SimSkill>,
    pub ready_at: Duration,
    pub adrenaline: u32,
    /// It is the skill of somebody else, or another one of its own, for a while.
    pub copied: Option<Copied>,
    /// From when on a hero without a foe could have renewed what it keeps up with this.
    pub missing_since: Option<Duration>,
}

impl Slot {
    pub fn new(skill: &SimSkill) -> Self {
        Self {
            skill: Arc::new(skill.clone()),
            ready_at: Duration::ZERO,
            adrenaline: 0,
            copied: None,
            missing_since: None,
        }
    }
}

pub(crate) struct Form {
    pub is_for: FormFor,
    /// Empty while it has this form.
    pub slots: Vec<Slot>,
}

pub(crate) struct Copied {
    /// What is in the slot otherwise.
    pub was: Arc<SimSkill>,
    pub until: Duration,
    /// It works as with rank 0.
    pub has_no_rank: bool,
}

/// A side that a foe begins to fight at this time.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ToldOf {
    pub side: Side,
    pub at: Duration,
    pub from: Position,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Doing {
    Nothing,
    Walk(Position),
    Attack(AgentId),
    /// Walk up to the target and use a skill, given by its index.
    Use(usize, AgentId),
    TalkTo(AgentId),
    /// Walk behind another player.
    Follow(AgentId),
    PickUp(AgentId),
    /// Stand beside an item and have it at this time.
    BendDown(AgentId, Duration),
    /// Walk up to a chest.
    GoTo(AgentId),
}

impl Doing {
    /// Whom it attacks or uses a skill on.
    pub fn aims_at(self) -> Option<AgentId> {
        match self {
            Doing::Attack(id) | Doing::Use(_, id) => Some(id),
            _ => None,
        }
    }
}

/// A skill being used.
#[derive(Clone, Copy)]
pub(crate) struct Cast {
    pub slot: usize,
    pub target: AgentId,
    /// Where the target was last.
    pub at: Position,
    pub begun_at: Duration,
    pub done_at: Duration,
}

/// Somebody looks for a new way when the goal is this far from where it was.
pub(crate) const GOAL_MOVED: f32 = 50.0;

// Utils-Agents.au3: GetIsEnchanted
const EFFECT_ENCHANTED: u32 = 0x80;

/// What most spirits, or most minions, think of a foe for a while. So those beside each other choose the same.
#[derive(Clone, Copy, Debug, Default)]
pub struct Favor {
    pub until: Duration,
    /// How much they like it.
    pub worth: f32,
}

impl Unit {
    fn new(agent: Agent, role: Role, health: u32) -> Self {
        Self {
            agent,
            step_from: None,
            role,
            speed: WALKING_SPEED,
            damage: 0,
            reach: 0.0,
            health: health as f32,
            max_health: health,
            energy: 0.0,
            max_energy: 0,
            arrows: (0.0, 0.0),
            for_now: (0, 0),
            other_ranks: None,
            forms: Vec::new(),
            form: None,
            own_skills: None,
            form_slot: None,
            own_arms: None,
            arms: Vec::new().into(),
            worn_set: 0,
            own_side: None,
            knock_outs: 0,
            rest: 0,
            kills: 0,
            spared: (0, 0.0),
            has_duplicate: false,
            overcast: 0.0,
            skills: Vec::new().into(),
            disabled: [false; 8],
            doing: Doing::Nothing,
            cast: None,
            free_at: Duration::ZERO,
            turns_to_others_at: Duration::ZERO,
            poses_until: Duration::ZERO,
            next_hit: Duration::ZERO,
            attacks_until: Duration::ZERO,
            opening: Some(Opening::default()),
            used_skill_last: false,
            shouted_at: None,
            follows: false,
            was_attacking: false,
            noticed: Noticed::default(),
            last_cast: None,
            hurt_at: None,
            fought_at: None,
            attacked_at: None,
            favors: Default::default(),
            far_from: None,
            left_at: None,
            stirred_at: None,
            raged_at: None,
            wound: 0.0,
            down_until: Duration::ZERO,
            last_hit: 0.0,
            last_dealt: 0.0,
            last_on: Duration::ZERO,
            hardest_hit: 0.0,
            lost_pet: false,
            last_kept_off: 0.0,
            last_critical: false,
            strikes_critically: false,
            struck_piece: None,
            last_stopped: None,
            came_from: None,
            last_cost: 0,
            last_used: None,
            hurts: Vec::new(),
            last_struck: 0,
            drunk_until: Duration::ZERO,
            reaped: Vec::new(),
            fell_at: None,
            effects: Vec::new(),
            shown_staying: Vec::new(),
            shows_ashes: false,
            ends_with_death: Vec::new(),
            maintained: Vec::new(),
            toll: Toll::default(),
            bundle: None,
            fighter: None,
            side: Side::PARTY,
            at_war: 0,
            told: Vec::new(),
            called_to: None,
            names: [None, None],
            is_deathless: false,
            rises_as: None,
            turns_into: None,
            returns_as: None,
            minds_player: false,
            withstood: 0,
            area_hits: Vec::new(),
            flight: None,
            led: None,
            rests_until: Duration::ZERO,
            comes_back: false,
            wants_back: false,
            plan: None,
            is_left_behind: false,
            last_foe: None,
            own_foe: None,
            too_far: None,
            lost_foe: false,
            walks_on: None,
            stops_at: None,
            leg: None,
            goes_beside: (0.0, 0.0),
            staying: Vec::new().into(),
            struck: Vec::new(),
            spirit: None,
            minion: None,
            leaves_corpse: false,
            more_corpses: 0,
            is_fleshy: true,
            swing: None,
            attack_ends: Duration::ZERO,
            attacks_begun: 0,
            aim: None,
            skill_aim: None,
            attacked: None,
            went_for: Vec::new(),
            way: None,
            around: Around::default(),
            caught: Vec::new(),
        }
    }

    pub fn character(id: AgentId, role: Role, at: Position, character: &Character) -> Self {
        let mut agent = Agent::new(id, AgentKind::Living, Allegiance::Team, at);
        agent.primary = character.primary;
        agent.secondary = character.secondary;
        agent.level = character.level;
        agent.max_health = character.health;
        agent.max_energy = character.energy;
        agent.type_map = Agent::TYPE_PARTY;
        agent.login_number = u32::from(matches!(role, Role::Player));
        agent.weapon_type = 1;
        let mut unit = Self {
            damage: character.damage,
            reach: character.reach,
            energy: character.energy as f32,
            max_energy: character.energy,
            disabled: character.disabled,
            speed: speed_of(&character.fighter, WALKING_SPEED),
            fighter: character.fighter.clone(),
            arms: Arms::of(character).into(),
            ..Self::new(agent, role, character.health)
        };
        unit.set_skills(&character.skills);
        unit.get_always();
        unit
    }

    /// `number` tells the players apart.
    pub fn companion(id: AgentId, number: u32, way: &[Position]) -> Self {
        let mut way: VecDeque<_> = way.iter().copied().collect();
        let at = way.pop_front().unwrap_or_default();
        let mut agent = Agent::new(id, AgentKind::Living, Allegiance::Team, at);
        agent.level = 20;
        agent.type_map = Agent::TYPE_PARTY;
        agent.login_number = number;
        Self::new(agent, Role::Companion { way }, 480)
    }

    /// Another skill bar. A skill that is not in the same place any more is stopped and forgotten.
    pub fn set_skills(&mut self, skills: &[SimSkill]) {
        let is_still_there = |slot: &usize| {
            let ids = (self.skills.get(*slot), skills.get(*slot));
            matches!(ids, (Some(old), Some(new)) if old.skill.data.id == new.data.id)
        };
        let last_used = self.last_used.filter(is_still_there);
        let last_stopped = self.last_stopped.filter(is_still_there);
        let form_slot = self.form_slot.filter(is_still_there);
        let is_stopped = self
            .cast
            .as_ref()
            .is_some_and(|cast| !is_still_there(&cast.slot));
        if is_stopped {
            self.stop_cast();
        }
        (self.last_used, self.last_stopped, self.form_slot) = (last_used, last_stopped, form_slot);
        self.skills = skills.iter().map(Slot::new).collect::<Vec<_>>().into();
    }

    pub fn foe(id: AgentId, foe: Foe) -> Self {
        let mut agent = Agent::new(id, AgentKind::Living, Allegiance::Foe, foe.position);
        agent.primary = foe.profession;
        agent.model = foe.model;
        agent.plane = foe.plane;
        agent.level = level_of(&foe.fighter);
        // Read in the game: idle foes of Wajjun Bazaar have the type that the original gives to the spirits of rangers
        agent.type_map = Agent::TYPE_IDLE_MINION;
        if foe.boss {
            agent.type_map |= Agent::TYPE_BOSS;
        }
        if foe.enchanted {
            agent.effects |= EFFECT_ENCHANTED;
        }
        let energy = foe.fighter.as_ref().and_then(|it| it.energy).unwrap_or(0);
        let mut unit = Self {
            speed: speed_of(&foe.fighter, foe.speed),
            fighter: foe.fighter.clone(),
            energy: energy as f32,
            max_energy: energy,
            damage: foe.damage,
            reach: foe.reach,
            side: foe.side,
            leaves_corpse: foe.leaves_corpse,
            is_fleshy: foe.leaves_corpse,
            names: [foe.name.clone(), foe.team.clone()],
            is_deathless: foe.is_deathless,
            rises_as: foe.rises_as.clone(),
            ..Self::new(
                agent,
                Role::Foe {
                    kind: Box::new(foe.clone()),
                    awake: false,
                },
                foe.health,
            )
        };
        unit.spirit = foe.is_spirit.map(|points| SpiritState {
            is: Spirit::new(unit.agent.level.into(), Duration::MAX)
                .attacks(Does::Damage(points, None)),
            master: id,
            skill: SkillId(0),
            number: 0,
            made: Duration::ZERO,
            until: Duration::MAX,
            wore_out: false,
            shoots_until: Duration::ZERO,
        });
        unit.set_skills(&foe.skills);
        let forms = foe.forms.iter().map(|(is_for, skills)| Form {
            is_for: *is_for,
            slots: skills.iter().map(Slot::new).collect(),
        });
        unit.forms = forms.collect();
        if let Some(first) = unit.forms.first_mut().filter(|_| foe.has_form) {
            unit.skills = std::mem::take(&mut first.slots).into();
            unit.form = Some(0);
        }
        unit.get_always();
        unit
    }

    /// Has on what is always in effect.
    pub fn get_always(&mut self) {
        let by = self.id();
        let always = self.fighter.iter().flat_map(|it| &it.always);
        let always = always.map(|(skill, stay)| always_on(by, *skill, stay));
        self.staying.extend(always.collect::<Vec<_>>());
    }

    pub fn npc(id: AgentId, npc: &Npc) -> Self {
        let side = match npc.is_animal {
            true => Allegiance::Animal,
            false => Allegiance::Npc,
        };
        let mut agent = Agent::new(id, AgentKind::Living, side, npc.position);
        agent.model = npc.model;
        agent.plane = npc.plane;
        agent.level = 20;
        let (answers, texts) = (npc.answers.clone(), npc.texts.clone());
        let takes = npc.takes;
        let role = Role::Npc {
            answers,
            later: npc.later.clone(),
            texts,
            name: npc.name.clone(),
            says: npc.says.clone(),
            takes,
            gives: npc.gives.clone(),
            shop: npc.shop.clone(),
            teaches: npc.teaches.clone(),
        };
        let mut unit = Self::new(agent, role, 480);
        unit.names[0] = npc.name.as_deref().map(Into::into);
        unit.speed = npc.speed.unwrap_or(unit.speed);
        unit.set_skills(&npc.skills);
        unit
    }

    /// A spirit of the party that does nothing.
    pub fn spirit(id: AgentId, at: Position, kind: ModelId) -> Self {
        let mut unit = Self::npc(id, &Npc::at(at.x, at.y));
        unit.agent.allegiance = Allegiance::Spirit;
        unit.agent.model = kind;
        // GWA2_ID.au3: ID_TYPEMAP_AGGROED_MINION, spirits of ritualists. They keep it when nobody fights: the first bot, which only
        // knew Agent::TYPES_SPIRIT, called its spirits in recordings although some stood next to it, 24 times in six maps more than
        // 12 seconds after a fight. Skills that need a spirit it used only 10 times in all of them
        unit.agent.type_map = Agent::TYPE_IDLE_MINION | Agent::TYPE_ATTACK_STANCE;
        unit
    }

    /// A spirit that attacks or protects.
    pub fn fighting_spirit(
        id: AgentId,
        at: Position,
        side: Side,
        state: SpiritState,
        fighter: Fighter,
        health: u32,
    ) -> Self {
        let kind = state.is.kinds.get(state.number as usize);
        let kind = ModelId(*kind.unwrap_or(&state.is.model));
        let mut unit = Self::spirit(id, at, kind);
        unit.side = side;
        if side.is_hostile() {
            unit.agent.allegiance = Allegiance::Foe;
        }
        unit.agent.level = level_of(&Some(fighter.clone()));
        (unit.health, unit.max_health) = (health as f32, health);
        (unit.fighter, unit.spirit) = (Some(fighter), Some(state));
        unit
    }

    pub fn minion(
        id: AgentId,
        at: Position,
        side: Side,
        state: MinionState,
        minion: &crate::fight::Minion,
        health: u32,
    ) -> Self {
        let mut unit = Self::npc(id, &Npc::at(at.x, at.y));
        unit.side = side;
        unit.agent.allegiance = match side.is_hostile() {
            true => Allegiance::Foe,
            false => Allegiance::Minion,
        };
        unit.agent.model = gw_core::ModelId(minion.model);
        let fighter = Some((*minion.fighter).clone());
        unit.agent.level = level_of(&fighter);
        (unit.health, unit.max_health) = (health as f32, health);
        (unit.speed, unit.reach) = (speed_of(&fighter, unit.speed), minion.reach);
        (unit.fighter, unit.minion) = (fighter, Some(state));
        // https://wiki.guildwars.com/wiki/Minion: "Minions are not fleshy, except Flesh Golems", which leave corpses
        unit.is_fleshy = minion.is_pet || minion.corpses > 0;
        (unit.energy, unit.max_energy) = (ENERGY_OF_MINION as f32, ENERGY_OF_MINION);
        unit
    }

    /// The game has given it to the party for the mission, and nobody has called it.
    pub fn is_ally_of_mission(&self) -> bool {
        let is_there_for_good = matches!(self.role, Role::Summoned { until: None, .. });
        is_there_for_good && self.side == Side::PARTY
    }

    pub fn summoned(
        id: AgentId,
        at: Position,
        ally: &Summoned,
        stays: Stays,
        until: Option<Duration>,
    ) -> Self {
        let mut agent = Agent::new(id, AgentKind::Living, Allegiance::Npc, at);
        agent.primary = ally.profession;
        agent.model = ally.model;
        let fighter = Some((*ally.fighter).clone());
        agent.level = level_of(&fighter);
        let energy = ally.fighter.energy.unwrap_or(0);
        let role = Role::Summoned {
            stays,
            until,
            by: None,
            leaves_corpse: ally.leaves_corpse,
            must_live: false,
            fights: true,
            follows_hurt: false,
            patrol: Patrol::default(),
        };
        let mut unit = Self {
            speed: speed_of(&fighter, WALKING_SPEED),
            fighter,
            energy: energy as f32,
            max_energy: energy,
            reach: ally.reach,
            is_fleshy: ally.is_fleshy,
            ..Self::new(agent, role, ally.health)
        };
        unit.set_skills(&ally.skills);
        unit.get_always();
        unit
    }

    pub fn item(
        id: AgentId,
        item: ItemId,
        at: Position,
        mut stuff: Stuff,
        owner: Option<AgentId>,
    ) -> Self {
        let mut agent = Agent::new(id, AgentKind::Item, Allegiance::Other(0), at);
        stuff.item.id = item;
        stuff.item.agent = Some(id);
        agent.item = Some(item);
        agent.owner = owner;
        Self::new(agent, Role::Item { stuff }, 1)
    }

    pub fn fire(id: AgentId, fire: &SimFire) -> Self {
        let agent = Agent::new(id, AgentKind::Static, Allegiance::Other(0), fire.at);
        let role = match &fire.kind {
            FireKind::Burns => Role::Brazier {
                burns: true,
                group: None,
            },
            FireKind::Dark(group) => Role::Brazier {
                burns: false,
                group: Some(*group),
            },
            FireKind::Web(changes) => Role::Web(changes.clone()),
        };
        Self::new(agent, role, 1)
    }

    pub fn chest(id: AgentId, chest: &SimChest) -> Self {
        let mut agent = Agent::new(id, AgentKind::Static, Allegiance::Other(0), chest.at);
        agent.gadget = chest.gadget;
        if let Some(changes) = &chest.changes {
            return Self::new(agent, Role::Object(changes.clone()), 1);
        }
        let inside = Some(chest.inside.clone());
        let is_locked = chest.is_locked;
        Self::new(agent, Role::Chest { inside, is_locked }, 1)
    }

    pub fn id(&self) -> AgentId {
        self.agent.id
    }

    /// Whether it fights with weapons rather than spells.
    pub fn has_mastery(&self) -> bool {
        self.weapon_rank().is_some()
    }

    /// Its rank with the weapon it holds. Wands and staves have none.
    pub fn weapon_rank(&self) -> Option<u32> {
        let of = self.fighter.as_ref()?.weapon_attribute.as_deref()?;
        Some(self.rank(of))
    }

    pub fn is_party(&self) -> bool {
        matches!(self.role, Role::Player | Role::Hero { .. })
    }

    /// Somebody uses its corpse.
    pub fn lose_corpse(&mut self) {
        match self.more_corpses {
            0 => self.leaves_corpse = false,
            _ => self.more_corpses -= 1,
        }
    }

    /// Its corpse can be used, once for each time it dies. That of a player can too, and does not keep anybody from reviving them.
    // https://wiki.guildwars.com/wiki/Corpse
    pub fn is_of_flesh(&self) -> bool {
        match &self.role {
            _ if self.minion.is_some() => self.minion.as_ref().is_some_and(|it| it.corpses > 0),
            Role::Foe { kind, .. } => kind.leaves_corpse,
            Role::Summoned { leaves_corpse, .. } => *leaves_corpse,
            _ => self.is_party() || self.is_companion(),
        }
    }

    /// Its corpse does not disappear.
    // https://wiki.guildwars.com/wiki/Corpse
    pub fn stays_dead(&self) -> bool {
        match &self.role {
            Role::Foe { kind, .. } => kind.boss,
            _ => self.is_party() || self.is_companion(),
        }
    }

    pub fn is_companion(&self) -> bool {
        matches!(self.role, Role::Companion { .. })
    }

    /// It is alive, and a vanquish is not over without its death. Those that were revived do not count.
    // https://wiki.guildwars.com/wiki/Vanquisher
    pub fn is_left_to_kill(&self) -> bool {
        self.is_foe() && self.toll.revived_at.is_none() && !self.agent.is_dead()
    }

    pub fn is_hero(&self) -> bool {
        matches!(self.role, Role::Hero { .. })
    }

    /// Not even from damage.
    pub fn never_moves(&self) -> bool {
        matches!(&self.role, Role::Foe { kind, .. } if kind.moves == Moves::Never)
    }

    /// It does not go to those it fights.
    pub fn stands_still(&self) -> bool {
        matches!(&self.role, Role::Foe { kind, .. } if kind.moves != Moves::Always)
    }

    /// It was there without anybody of the party having called it.
    pub fn is_ally_of_map(&self) -> bool {
        matches!(
            self.role,
            Role::Summoned {
                by: None,
                until: None,
                ..
            }
        )
    }

    /// It goes on with its way while it fights, and leaves it for nobody.
    pub fn keeps_to_its_way(&self) -> bool {
        matches!(&self.role, Role::Foe { kind, .. } if kind.moves == Moves::OnlyItsWay)
    }

    /// The furthest that it can fight from where it stands.
    pub fn reach_from_here(&self) -> f32 {
        let skills = self.skills.iter().filter(|it| it.skill.aim == Aim::Foe);
        skills.fold(self.reach, |most, it| most.max(it.skill.range))
    }

    pub fn is_foe(&self) -> bool {
        matches!(self.role, Role::Foe { .. })
    }

    /// Somebody made it, and it is gone when it dies: of minions only flesh golems leave something behind. The body of a Spirit of Portals,
    /// which nobody made, lay there for 46 s in a recording.
    pub fn leaves_nothing(&self) -> bool {
        let is_made = self.spirit.is_some() && !self.is_foe() || self.minion.is_some();
        is_made && !self.leaves_corpse
    }

    /// Has health left.
    pub fn is_up(&self) -> bool {
        self.fell_at.is_none()
    }

    /// Whether it is about to hit with a skill.
    pub fn uses_attack_skill(&self) -> bool {
        let used = self.cast.and_then(|cast| self.skills.get(cast.slot));
        used.is_some_and(|it| it.skill.kind == SkillKind::Attack)
    }

    pub fn is_awake_foe(&self) -> bool {
        self.is_up() && matches!(self.role, Role::Foe { awake: true, .. })
    }

    /// An attack or a skill on this one begins.
    pub fn goes_for(&mut self, target: AgentId, now: Duration) {
        self.went_for
            .retain(|(id, at)| *id != target && *at + REMEMBERED > now);
        self.went_for.push((target, now));
    }

    /// A foe in peace whose group stops now and then.
    pub fn waits_on_patrol(&self) -> bool {
        matches!(&self.role, Role::Foe { kind, awake: false } if kind.waits.is_some() && !kind.patrol.is_empty())
    }

    /// Somebody with a deep wound can be at full health too.
    // https://wiki.guildwars.com/wiki/Deep_Wound#Notes. Recorded: 342 of 540 were 78%
    pub fn health_part(&self) -> f32 {
        self.health / self.most_health()
    }

    pub fn energy_part(&self) -> f32 {
        self.energy / self.max_energy.max(1) as f32
    }

    /// Overcast takes away from the most energy, even below 0.
    // https://wiki.guildwars.com/wiki/Overcast
    pub fn most_energy(&self) -> f32 {
        self.max_energy as f32 - self.overcast.ceil()
    }

    /// Changes the energy, but never above the most. Below 0 it only gets by losing some of the most.
    // https://wiki.guildwars.com/wiki/Energy#Regeneration_and_degeneration
    pub fn change_energy(&mut self, points: f32) {
        let least = self.energy.min(0.0);
        self.energy = (self.energy + points).max(least).min(self.most_energy());
    }

    /// Its health does not come back by itself for a while.
    pub fn stir(&mut self, now: Duration) {
        self.stirred_at = Some(now);
    }

    pub fn distance_to(&self, other: &Unit) -> f32 {
        self.agent.distance_to(&other.agent)
    }

    /// Whether the skill can be used now, apart from its target.
    pub fn is_ready(&self, place: usize, now: Duration) -> bool {
        self.skills.get(place).is_some_and(|slot| {
            slot.ready_at <= now && !self.cannot_use(&slot.skill) && self.can_pay(place)
        })
    }

    /// Whether it has the energy and the adrenaline for the skill.
    pub fn can_pay(&self, place: usize) -> bool {
        self.skills.get(place).is_some_and(|slot| {
            // Energy can be below 0 after changing weapons. The wiki does not say whether a skill that takes none can be used then, and
            // here it can
            let cost = self.cost_of(place);
            slot.adrenaline >= slot.skill.data.adrenaline
                && (cost == 0 || self.energy >= cost as f32)
        })
    }

    /// It has hit or was hit: a strike.
    pub fn gain_adrenaline(&mut self, now: Duration) {
        let part = self.part_of_adrenaline(true);
        self.gain_points(25.0 * part, now);
    }

    /// Points of adrenaline that a skill gives. A strike is 25.
    pub fn gain_adrenaline_of_skill(&mut self, points: f32, now: Duration) {
        let part = self.part_of_adrenaline(false);
        self.gain_points(points * part, now);
    }

    /// It was hit, by the rules: a point for each percent of its most health, before anything makes the damage less.
    // https://wiki.guildwars.com/wiki/Adrenaline#Taking_damage
    pub fn gain_from_wounds(&mut self, points: f32, now: Duration) {
        // Also a hit that takes nothing keeps the adrenaline
        self.raged_at = Some(now);
        let percent = (points * 100.0 / self.most_health().max(1.0)).floor();
        let part = self.part_of_adrenaline(false);
        self.gain_points(percent * part, now);
    }

    fn gain_points(&mut self, points: f32, now: Duration) {
        if points < 1.0 {
            return;
        }
        self.raged_at = Some(now);
        for slot in &mut self.skills {
            let all = slot.skill.data.adrenaline;
            // https://wiki.guildwars.com/wiki/Adrenaline: "if an adrenal skill is disabled or recharging, it will lose all adrenaline
            // and cannot gain adrenaline"
            slot.adrenaline = match slot.ready_at > now {
                true => 0,
                false => all.min(slot.adrenaline + points as u32),
            };
        }
    }

    /// First skill with such an effect that can be used now.
    pub fn ready_skill(&self, now: Duration, wanted: fn(Effect) -> bool) -> Option<usize> {
        (0..self.skills.len())
            .filter(|&slot| !self.disabled[slot])
            .find(|&slot| wanted(self.skills[slot].skill.effect) && self.is_ready(slot, now))
    }

    /// Stops whatever it does.
    pub fn stop(&mut self) {
        self.doing = Doing::Nothing;
        self.stop_cast();
        self.breaks_off_attack();
        self.agent.velocity = (0.0, 0.0);
    }

    /// It can bleed, and leaves a corpse that can be used.
    // https://wiki.guildwars.com/wiki/Fleshy, https://wiki.guildwars.com/wiki/Spirit
    pub fn has_flesh(&self) -> bool {
        self.is_fleshy && self.spirit.is_none()
    }

    /// The attack is over, whether it has landed or not.
    pub fn breaks_off_attack(&mut self) {
        self.swing = None;
        self.attack_ends = Duration::ZERO;
    }

    /// It is in the middle of an attack with the weapon, before or after that has landed, or after a skill that is an attack has landed.
    pub fn is_mid_attack(&self, now: Duration) -> bool {
        let is_free = self.cast.is_none() && self.down_until <= now && !self.is_moving();
        self.swing.is_some() || is_free && self.attack_ends > now
    }

    pub fn stop_cast(&mut self) {
        self.cast = None;
        self.agent.skill = None;
        self.agent.model_state = 0;
    }

    /// The direction it looks in, and its speed in both directions, as in [`Agent`].
    pub fn heading(&self) -> ((f32, f32), (f32, f32)) {
        let known = (self.agent.rotation, self.agent.velocity);
        let step = self.step_from.zip(self.way.as_ref());
        step.map_or(known, |(from, way)| {
            let to = self.agent.position;
            let gone = from.distance_to(to);
            let (cos, sin) = ((to.x - from.x) / gone, (to.y - from.y) / gone);
            ((cos, sin), (way.speed * cos, way.speed * sin))
        })
    }

    /// Its next step can be another one than those before.
    pub fn ends_strides(&mut self) {
        (self.agent.rotation, self.agent.velocity) = self.heading();
        self.step_from = None;
    }

    /// As it is read from outside.
    pub fn shown(&self, now: Duration) -> Agent {
        let mut agent = self.agent.clone();
        if agent.model_state == 0 && self.is_up() {
            // From the beginning of an attack to its end, but not on the way to the target
            let attacks = matches!(self.doing, Doing::Attack(_)) && now < self.next_hit;
            agent.model_state = match now < self.poses_until {
                true => Agent::STATES_CASTING[0],
                false if attacks && agent.velocity == (0.0, 0.0) => Agent::STATES_ATTACKING[0],
                false => 0,
            };
        }
        (agent.rotation, agent.velocity) = self.heading();
        agent.health = self.health_part().max(0.0);
        // Recorded: 540 became 440 with a deep wound
        agent.max_health = match agent.max_health {
            0 => 0,
            _ => self.most_health() as u32,
        };
        if self.max_energy > 0 && !self.is_foe() {
            agent.energy = self.energy.max(0.0) / self.max_energy as f32;
        }
        if self.is_awake_foe() {
            agent.type_map |= Agent::TYPE_ATTACK_STANCE;
        }
        if let Role::Foe { kind, awake: true } = &self.role
            && self.is_up()
            && kind.uses.is_some()
        {
            agent.skill = kind.uses;
        }
        agent
    }

    pub fn skillbar(&self, now: Duration) -> Skillbar {
        let mut bar = Skillbar::default();
        let slots = self.skills.iter().zip(self.disabled);
        for (shown, (slot, disabled)) in bar.slots.iter_mut().zip(slots) {
            *shown = SkillbarSlot {
                skill: Some(slot.skill.data.id).filter(|id| id.0 != 0),
                recharged: slot.ready_at <= now,
                adrenaline: slot.adrenaline,
                disabled,
            };
        }
        bar
    }
}

/// Something that stays until somebody takes it off again, whoever has it on is its maker.
pub(crate) fn always_on(by: AgentId, skill: SkillId, stay: &Stay) -> Staying {
    Staying {
        skill,
        kind: SkillKind::Other,
        by,
        since: Duration::ZERO,
        until: Duration::MAX,
        times: None,
        used: 0,
        hardest_hit: 0.0,
        outbreak: None,
        stay: stay.clone(),
    }
}

fn level_of(fighter: &Option<Fighter>) -> u8 {
    let level = fighter.as_ref().map_or(20, |fighter| fighter.level);
    u8::try_from(level).unwrap_or(u8::MAX)
}

fn speed_of(fighter: &Option<Fighter>, without: f32) -> f32 {
    fighter.as_ref().map_or(without, |fighter| fighter.speed)
}
