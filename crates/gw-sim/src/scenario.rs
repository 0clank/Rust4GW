//! What there is in a simulated game, to be written down in a few lines.

use std::collections::VecDeque;
use std::f32::consts::TAU;
use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use gw_core::{
    AgentId, AreaInfo, AreaKind, AttributeId, BagIndex, Completion, Continent, DialogId, District,
    ExactDistrict, Faction, Factions, Gold, HeroBehaviour, HeroId, Instance, Item, MapEdges, MapId,
    ModelId, Position, Profession, Skill, SkillBook, SkillId, SkillSlot, Square, Strike, TitleId,
    WorldRectangle, range,
};

use crate::fight::{Aim, Deed, Does, Fighter, Gives, SkillKind, While, whole_seconds_of};
use crate::mission::Mission;
use crate::quest::Task;
use crate::sides::Side;
use crate::unit::WALKING_SPEED;
use crate::world::growth::{Maker, Sheet};
use crate::world::patrol::Round;
use crate::world::world_map::{Deeds, plain};
use crate::world::{GroundEffect, Plan, World};
use crate::{Ground, Sim, Stuff, Summoned, ms, skills};

/// Something an answer to an NPC changes.
pub(crate) type Answer = Arc<dyn Fn(&mut World) + Send + Sync>;

/// Everything about a map that is only needed once the player is there.
pub(crate) type MapReader = Arc<dyn Fn(MapId, Instance) -> Option<Map> + Send + Sync>;

/// Everything a simulated game starts with.
pub struct Scenario {
    pub(crate) maps: Vec<Map>,
    pub(crate) player: Character,
    pub(crate) heroes: Vec<(HeroId, Character)>,
    pub(crate) available: Vec<(HeroId, Character)>,
    pub(crate) known_skills: Vec<SimSkill>,
    /// See [`Scenario::lacks`].
    pub(crate) lacking: Vec<SkillId>,
    pub(crate) hard_mode: bool,
    pub(crate) factions: Factions,
    pub(crate) experience: u32,
    pub(crate) titles: Vec<(TitleId, u32)>,
    pub(crate) keeps_ids: bool,
    pub(crate) food_effects: Vec<(SkillId, crate::fight::Stay)>,
    pub(crate) begins_with: Vec<(bool, SimSkill)>,
    pub(crate) ghost: Option<SimSkill>,
    pub(crate) deeds: Deeds,
    pub(crate) ping: Duration,
    pub(crate) ping_varies: Duration,
    pub(crate) commands_take: Option<(Duration, Duration)>,
    pub(crate) sleeps_longer: Duration,
    pub(crate) shows_ready_after: Duration,
    pub(crate) loading: Duration,
    pub(crate) plans: Vec<Plan>,
    pub(crate) tasks: Vec<Task>,
    pub(crate) maker: Option<Maker>,
    pub(crate) reads_maps: Option<MapReader>,
    pub(crate) gold: Gold,
    /// `None`: the character knows all skills.
    pub(crate) skill_book: Option<SkillBook>,
    /// Number of slots by bag.
    pub(crate) bags: Vec<(BagIndex, usize)>,
    pub(crate) carried: Vec<Stuff>,
    pub(crate) stored: Vec<Stuff>,
    pub(crate) armor: Vec<Stuff>,
    pub(crate) bonus: Vec<Stuff>,
    pub(crate) login_number: u32,
    pub(crate) district: ExactDistrict,
    pub(crate) party_id: u32,
    pub(crate) invited_by: Option<u32>,
    pub(crate) friends: Vec<String>,
    pub(crate) seed: u64,
}

impl Scenario {
    /// The game starts on this map, already loaded.
    pub fn new(first: Map) -> Self {
        Self {
            maps: vec![first],
            player: Character::new(),
            heroes: Vec::new(),
            available: Vec::new(),
            known_skills: Vec::new(),
            lacking: Vec::new(),
            hard_mode: false,
            factions: Factions::default(),
            experience: 0,
            titles: Vec::new(),
            keeps_ids: false,
            food_effects: Vec::new(),
            begins_with: Vec::new(),
            ghost: None,
            deeds: Deeds::default(),
            ping: ms(50),
            ping_varies: Duration::ZERO,
            commands_take: None,
            sleeps_longer: Duration::ZERO,
            shows_ready_after: Duration::ZERO,
            loading: ms(3_000),
            plans: Vec::new(),
            tasks: Vec::new(),
            maker: None,
            reads_maps: None,
            gold: Gold::default(),
            skill_book: None,
            bags: [(1, 20), (8, 25)]
                .into_iter()
                .filter_map(|(bag, slots)| Some((BagIndex::new(bag)?, slots)))
                .collect(),
            carried: Vec::new(),
            stored: Vec::new(),
            armor: Vec::new(),
            bonus: Vec::new(),
            login_number: 1,
            district: ExactDistrict {
                region: District::English.region(),
                number: 1,
                language: District::English.language(),
            },
            party_id: 1,
            invited_by: None,
            friends: Vec::new(),
            seed: 0,
        }
    }

    /// Another map, reached by travel or an exit.
    pub fn map(mut self, map: Map) -> Self {
        self.maps.push(map);
        self
    }

    /// The player and the heroes have the same IDs on each map, so that the log tells who did something on all of them. In the game they
    /// have new ones, and a bot must not count on it.
    pub fn party_keeps_ids(mut self) -> Self {
        self.keeps_ids = true;
        self
    }

    pub fn player(mut self, player: Character) -> Self {
        self.player = player;
        self
    }

    /// The next hero of the party. More than 7 are left out.
    pub fn hero(mut self, id: HeroId, hero: Character) -> Self {
        if self.heroes.len() < 7 {
            self.heroes.push((id, hero));
        }
        self
    }

    /// A hero that is unlocked, but not in the party yet. All others cannot be added.
    pub fn available(mut self, id: HeroId, hero: Character) -> Self {
        self.available.push((id, hero));
        self
    }

    /// What a skill does that nobody has at the start, but that can be loaded with a build.
    pub fn knows(mut self, skill: SimSkill) -> Self {
        self.known_skills.push(skill);
        self
    }

    /// The same for everything on the bar of somebody who does not take part.
    pub fn knows_skills_of(mut self, character: Character) -> Self {
        self.known_skills.extend(character.skills);
        self
    }

    /// The account has not unlocked this skill, so no hero can have it in a build.
    // https://wiki.guildwars.com/wiki/Unlock
    pub fn lacks(mut self, skill: SkillId) -> Self {
        self.lacking.push(skill);
        self
    }

    /// Starts in hard mode. Otherwise the bot has to switch to it in an outpost.
    pub fn hard_mode(mut self) -> Self {
        self.hard_mode = true;
        self
    }

    pub fn factions(mut self, factions: Factions) -> Self {
        self.factions = factions;
        self
    }

    /// A quest that the player can take, do and be rewarded for.
    pub fn quest(mut self, task: Task) -> Self {
        self.tasks.push(task);
        self
    }

    /// Experience gives the player new levels, skill points and attribute points. Each time the party comes to an explorable area, this
    /// works out how the player and the heroes fight there, from what they have by then. `None` leaves somebody as it is.
    pub fn grows(
        mut self,
        fights: impl Fn(&Sheet) -> Option<Character> + Send + Sync + 'static,
    ) -> Self {
        self.maker = Some(Arc::new(fights));
        self
    }

    /// Where the rest of each [`Map::later`] comes from, every time the player goes there. `None` leaves it empty.
    pub fn reads_maps(
        mut self,
        map: impl Fn(MapId, Instance) -> Option<Map> + Send + Sync + 'static,
    ) -> Self {
        self.reads_maps = Some(Arc::new(map));
        self
    }

    /// What the character has at first. More comes from foes and [`World::gain_experience`](crate::World::gain_experience).
    pub fn experience(mut self, points: u32) -> Self {
        self.experience = points;
        self
    }

    /// The character knows only these skills. It has so many skill points left of those that it got.
    pub fn skill_book(
        mut self,
        knows: impl IntoIterator<Item = SkillId>,
        points: u32,
        earned: u32,
    ) -> Self {
        let mut book = SkillBook {
            known: Vec::new(),
            points,
            earned,
        };
        knows.into_iter().for_each(|skill| book.add(skill));
        self.skill_book = Some(book);
        self
    }

    /// What the player has on while this effect of something it ate lasts. See [`crate::Stuff::own_effect`].
    pub fn food_gives(mut self, effect: SkillId, stay: crate::fight::Stay) -> Self {
        self.food_effects.push((effect, stay));
        self
    }

    /// The player uses this on arrival and after each resurrection, for example the disguise of a quest. It costs nothing.
    pub fn player_begins_with(mut self, skill: SimSkill) -> Self {
        self.begins_with.push((false, skill));
        self
    }

    /// The whole party does.
    pub fn party_begins_with(mut self, skill: SimSkill) -> Self {
        self.begins_with.push((true, skill));
        self
    }

    /// What a member of the party becomes that dies with the highest death penalty in the fight against somebody with
    /// [`Fighter::needs_rest`].
    pub fn ghost(mut self, skill: SimSkill) -> Self {
        self.ghost = Some(skill);
        self
    }

    /// Points in a title. 0 in all others.
    pub fn title(mut self, title: TitleId, points: u32) -> Self {
        self.titles.push((title, points));
        self
    }

    /// The character has the last tier of this title.
    pub fn maxed(mut self, title: TitleId) -> Self {
        self.deeds.maxed.push(title);
        self
    }

    /// The character has done this before, such as vanquished an area. The map need not be in the scenario.
    pub fn done(mut self, what: Completion, map: MapId) -> Self {
        self.deeds.done.push((what, map));
        self
    }

    /// An outpost that the character cannot travel to before it has been there. All others are unlocked.
    pub fn locked(mut self, outpost: MapId) -> Self {
        self.deeds.locked.push(outpost);
        self
    }

    /// Squares of the world map that are uncovered already.
    pub fn uncovered(
        mut self,
        continent: Continent,
        squares: impl IntoIterator<Item = Square>,
    ) -> Self {
        let uncovered = self.deeds.uncovered.entry(continent).or_default();
        uncovered.extend(squares);
        self
    }

    pub fn gold(mut self, gold: Gold) -> Self {
        self.gold = gold;
        self
    }

    /// A bag with this many slots. Without any, there is a backpack with 20 and a storage pane with 25.
    pub fn bag(mut self, bag: BagIndex, slots: usize) -> Self {
        self.bags.retain(|(other, _)| *other != bag);
        self.bags.push((bag, slots));
        self.bags.sort();
        self
    }

    /// A piece of armor that the character has on. It changes nothing in a fight.
    pub fn wears(mut self, armor: Stuff) -> Self {
        self.armor.push(armor);
        self
    }

    /// Something in the bags of the character. What does not fit is left out.
    pub fn carries(mut self, stuff: Stuff) -> Self {
        self.carried.push(stuff);
        self
    }

    /// Something in the storage chest. What does not fit is left out.
    pub fn stores(mut self, stuff: Stuff) -> Self {
        self.stored.push(stuff);
        self
    }

    /// What the account gets with [`gw_core::Command::BonusItems`]. Without any, nothing.
    pub fn bonus(mut self, items: impl IntoIterator<Item = Stuff>) -> Self {
        self.bonus.extend(items);
        self
    }

    /// The number that tells the player from the others in the party. 1 if not set.
    pub fn login_number(mut self, number: u32) -> Self {
        self.login_number = number;
        self
    }

    /// Where the player is at the start. The first English district if not set.
    pub fn district(mut self, district: ExactDistrict) -> Self {
        self.district = district;
        self
    }

    /// The ID of the party of the player. 1 if not set.
    pub fn party_id(mut self, id: u32) -> Self {
        self.party_id = id;
        self
    }

    /// The party with this ID invites the player, over and over.
    pub fn invited_by(mut self, party: u32) -> Self {
        self.invited_by = Some(party);
        self
    }

    /// Another player in the same outpost, who joins the party when invited.
    pub fn friend(mut self, name: &str) -> Self {
        self.friends.push(name.to_owned());
        self
    }

    /// Another number gives other luck in fights by the rules of the game. 0 if not set.
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    /// The ping that a bot can read, and the time until a command takes effect. 50 ms if not set.
    pub fn ping(mut self, ping: Duration) -> Self {
        self.ping = ping;
        self
    }

    /// The ping is up to this much shorter or longer, and another one every few seconds.
    pub fn ping_varies(mut self, by: Duration) -> Self {
        self.ping_varies = by;
        self
    }

    /// Each command takes a time between these two to have an effect, instead of the ping.
    pub fn commands_take(mut self, least: Duration, most: Duration) -> Self {
        self.commands_take = Some((least, most.max(least)));
        self
    }

    /// A bot reads so long after the end of its recharge that a skill is ready. At once if not set.
    pub fn shows_ready_after(mut self, time: Duration) -> Self {
        self.shows_ready_after = time;
        self
    }

    /// Every sleep of a bot lasts up to this much longer than asked, as those of a real computer do. Exactly as long if not set.
    pub fn sleeps_longer(mut self, most: Duration) -> Self {
        self.sleeps_longer = most;
        self
    }

    /// Time a map needs to load. 3 s if not set.
    pub fn loading(mut self, time: Duration) -> Self {
        self.loading = time;
        self
    }

    /// Something that happens at this time after the start, such as pressing stop.
    pub fn at(mut self, time: Duration, happens: impl FnOnce(&mut World) + Send + 'static) -> Self {
        self.plans.push(Plan::new(time, happens));
        self
    }

    pub fn start(self) -> Sim {
        Sim::new(World::new(self), false)
    }

    /// The clock follows real time. Not for tests: they would really wait, and differ from run to run.
    pub fn start_in_real_time(self) -> Sim {
        Sim::new(World::new(self), true)
    }
}

pub struct Map {
    pub(crate) id: MapId,
    pub(crate) instance: Instance,
    pub(crate) entry: Position,
    pub(crate) exits: Vec<Exit>,
    pub(crate) closed_exits: Vec<Position>,
    pub(crate) foes: Vec<Foe>,
    pub(crate) npcs: Vec<Npc>,
    pub(crate) allies: Vec<MapAlly>,
    pub(crate) companions: Vec<Vec<Position>>,
    pub(crate) items: Vec<(Position, Stuff, Option<AgentId>)>,
    pub(crate) chests: Vec<SimChest>,
    pub(crate) fires: Vec<SimFire>,
    /// For each group of braziers, what happens when all of it burns.
    pub(crate) when_lit: Vec<Answer>,
    pub(crate) obstacles: Vec<Obstacle>,
    pub(crate) shrines: Vec<Shrine>,
    pub(crate) ground: Option<Ground>,
    pub(crate) ground_effects: Vec<Arc<GroundEffect>>,
    pub(crate) party_limit: u32,
    pub(crate) henchmen: Vec<(Arc<str>, Character)>,
    pub(crate) challenge: Option<MapId>,
    pub(crate) area: AreaInfo,
    pub(crate) edges: Option<MapEdges>,
    pub(crate) mission: Option<Arc<Mission>>,
    /// What titles give here.
    pub(crate) title_effects: Vec<(TitleId, SkillId, crate::fight::Stay)>,
    /// See [`Map::later`].
    pub(crate) is_later: bool,
    pub(crate) lifts: bool,
    groups: u32,
}

/// An ally that is on a map from the beginning.
#[derive(Clone, Debug)]
pub struct MapAlly {
    pub(crate) is: Summoned,
    pub(crate) at: Position,
    pub(crate) plane: u32,
    pub(crate) goes_along: bool,
    pub(crate) must_live: bool,
    pub(crate) fights: bool,
    pub(crate) patrol: VecDeque<Position>,
    pub(crate) patrol_speed: f32,
    pub(crate) follows_hurt: Option<f32>,
    pub(crate) speed: Option<f32>,
    pub(crate) name: Option<Arc<str>>,
    pub(crate) rises_as: Option<Box<Foe>>,
    pub(crate) turns_into: Option<Box<Foe>>,
    pub(crate) returns: Option<(Duration, Option<Arc<str>>)>,
    pub(crate) minds_player: bool,
}

impl MapAlly {
    /// It stays at this place, and fights the foes that come near.
    pub fn new(is: Summoned, at: Position) -> Self {
        Self {
            is,
            at,
            plane: 0,
            goes_along: false,
            must_live: false,
            fights: true,
            patrol: VecDeque::new(),
            patrol_speed: WALKING_SPEED,
            follows_hurt: None,
            speed: None,
            name: None,
            rises_as: None,
            turns_into: None,
            returns: None,
            minds_player: false,
        }
    }

    /// A foe that has become an ally, with the same skills. `None` if it does not fight by the rules.
    pub(crate) fn once_foe(foe: &Foe) -> Option<Self> {
        let is = Summoned::new(foe.fighter.clone()?, foe.health, foe.reach).model(foe.model);
        let is = foe.profession.into_iter().fold(is, Summoned::profession);
        let is = foe.skills.iter().cloned().fold(is, Summoned::skill);
        Some(Self::new(is, foe.position).plane(foe.plane))
    }

    pub fn plane(mut self, plane: u32) -> Self {
        self.plane = plane;
        self
    }

    /// So long after each death it lives again, at the place where it came to the map. With a name only if one of those lives then. Whoever
    /// went along with the player does so again.
    pub fn returns(mut self, after: Duration, while_lives: Option<&str>) -> Self {
        self.returns = Some((after, while_lives.map(Into::into)));
        self
    }

    /// When the player talks to it, it goes along, and when the player does so again, it stays where it is then.
    pub fn minds_player(mut self) -> Self {
        self.minds_player = true;
        self
    }

    /// It stays at its place, until a [`Mission`] sends it somewhere.
    pub fn stays(mut self) -> Self {
        self.goes_along = false;
        self
    }

    /// It follows the player.
    pub fn goes_along(mut self) -> Self {
        self.goes_along = true;
        self
    }

    /// It walks to these points again and again, as long as there is no foe. After a fight it goes on where it was.
    pub fn patrols(mut self, speed: f32, points: impl IntoIterator<Item = Position>) -> Self {
        self.patrol = points.into_iter().collect();
        self.patrol_speed = speed;
        self
    }

    /// It goes after hurt ones of the party, with this speed, until its skills reach them. It stays wherever that has led it.
    pub fn follows_hurt(mut self, speed: f32) -> Self {
        self.follows_hurt = Some(speed);
        self
    }

    /// Foes attack it, and it does nothing to them.
    pub fn does_not_fight(mut self) -> Self {
        self.fights = false;
        self
    }

    /// Not the usual one.
    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = Some(speed);
        self
    }

    /// What a [`Mission`] calls it.
    pub fn named(mut self, name: &str) -> Self {
        self.name = Some(name.into());
        self
    }

    /// It is this foe once the mission says so.
    pub fn turns_into(mut self, foe: Foe) -> Self {
        self.turns_into = Some(Box::new(foe));
        self
    }

    pub fn is_a(&self, model: ModelId) -> bool {
        self.is.model == model
    }

    /// Whether it is of this kind, and stands so close to a place.
    pub fn is_near(&self, model: ModelId, place: Position, within: f32) -> bool {
        self.is.model == model && self.at.distance_to(place) <= within
    }

    /// It has the plague, and is this foe a moment after its death, wherever that is.
    pub fn rises_as(mut self, foe: Foe) -> Self {
        self.rises_as = Some(Box::new(foe));
        self
    }

    /// Other than that of its level.
    pub fn health(mut self, health: u32) -> Self {
        self.is.health = health;
        self
    }

    /// It does not use this skill here, although it has it elsewhere.
    pub fn never_uses(mut self, skill: SkillId) -> Self {
        self.is.skills.retain(|it| it.data.id != skill);
        self
    }

    /// It only uses this one when a step of the mission tells it to, see [`crate::mission::Do::Use`].
    pub fn has_for_steps(mut self, skill: SimSkill) -> Self {
        self.is.skills.push(skill);
        self
    }

    /// It fights nobody, but shoots at smoke canisters with this skill, which has to be one [for them](SimSkill::at_smoke).
    pub fn shoots_at_smoke(mut self, skill: SimSkill) -> Self {
        self.is.skills.push(skill);
        self.does_not_fight()
    }

    /// It uses this skill on nobody else, although others could.
    pub fn only_for_itself(mut self, skill: SkillId) -> Self {
        let mut skills = self.is.skills.iter_mut();
        if let Some(skill) = skills.find(|it| it.data.id == skill) {
            skill.aim = Aim::Own;
        }
        self
    }

    /// The mission fails when it dies.
    pub fn must_live(mut self) -> Self {
        self.must_live = true;
        self
    }
}

#[derive(Clone)]
pub(crate) struct SimChest {
    pub at: Position,
    pub gadget: u32,
    pub inside: Vec<Stuff>,
    pub is_locked: bool,
    pub changes: Option<Answer>,
}

pub(crate) struct SimFire {
    pub at: Position,
    pub kind: FireKind,
}

pub(crate) enum FireKind {
    Burns,
    /// A brazier of this group.
    Dark(usize),
    Web(Answer),
}

pub(crate) struct Exit {
    pub at: Position,
    /// Where the player is taken.
    pub begins: Position,
    pub to: MapId,
    pub arrive: Position,
    /// Whether the client knows of it.
    pub has_portal: bool,
}

#[derive(Clone)]
pub(crate) struct Obstacle {
    pub center: Position,
    pub radius: f32,
}

/// A resurrection shrine.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shrine {
    pub at: Position,
    /// How close the party has to come before it is active. `None` if it always is.
    pub wakes: Option<f32>,
}

impl Map {
    /// `entry` is where the player arrives when travelling.
    pub fn outpost(id: MapId, entry: Position) -> Self {
        Self::new(id, Instance::Outpost, entry)
    }

    /// `entry` is where the player stands if the game starts here.
    pub fn explorable(id: MapId, entry: Position) -> Self {
        Self::new(id, Instance::Explorable, entry)
    }

    fn new(id: MapId, instance: Instance, entry: Position) -> Self {
        Self {
            id,
            instance,
            entry,
            exits: Vec::new(),
            closed_exits: Vec::new(),
            foes: Vec::new(),
            npcs: Vec::new(),
            allies: Vec::new(),
            companions: Vec::new(),
            items: Vec::new(),
            chests: Vec::new(),
            fires: Vec::new(),
            when_lit: Vec::new(),
            obstacles: Vec::new(),
            shrines: Vec::new(),
            ground: None,
            ground_effects: Vec::new(),
            party_limit: 8,
            henchmen: Vec::new(),
            challenge: None,
            area: plain(instance),
            edges: None,
            mission: None,
            title_effects: Vec::new(),
            is_later: false,
            lifts: false,
            groups: 0,
        }
    }

    /// Only what others have to know of it from afar, such as its place on the world map. Everything else is read when the player goes
    /// there, see [`Scenario::reads_maps`], and is gone when it leaves. So a game can have more maps than there is room for.
    pub fn later(mut self) -> Self {
        self.is_later = true;
        self
    }

    /// A player below level 20 fights here as if it had that level, but keeps its own. Heroes do not. The scenario has to
    /// [work that out](Sheet::is_lifted).
    // https://wiki.guildwars.com/wiki/Journey_to_the_North
    pub fn lifts(mut self) -> Self {
        self.lifts = true;
        self
    }

    /// What the player has on while this title is shown. Many titles only count in one region.
    pub fn title_gives(mut self, title: TitleId, skill: SkillId, stay: crate::fight::Stay) -> Self {
        self.title_effects.push((title, skill, stay));
        self
    }

    /// Walking to this point leads to a point on another map.
    pub fn exit(self, at: Position, to: MapId, arrive: Position) -> Self {
        self.early_exit(at, at, to, arrive)
    }

    /// The same, but the player is taken at another point than the one that the client has for the exit.
    pub fn early_exit(
        mut self,
        at: Position,
        begins: Position,
        to: MapId,
        arrive: Position,
    ) -> Self {
        self.exits.push(Exit {
            at,
            begins,
            to,
            arrive,
            has_portal: true,
        });
        self
    }

    /// An exit without a portal: it takes the player as any other, but the client does not tell of it.
    pub fn unmarked_exit(mut self, at: Position, to: MapId, arrive: Position) -> Self {
        self.exits.push(Exit {
            at,
            begins: at,
            to,
            arrive,
            has_portal: false,
        });
        self
    }

    /// An exit that takes nobody, as one that only a quest opens. The client tells of it all the same, so bots keep away.
    pub fn closed_exit(mut self, at: Position) -> Self {
        self.closed_exits.push(at);
        self
    }

    /// A foe on its own.
    pub fn foe(mut self, foe: Foe) -> Self {
        self.foes.push(foe);
        self
    }

    /// Several foes like this one in a small circle around its place. If one notices the party, all do.
    pub fn group(mut self, count: u32, foe: Foe) -> Self {
        self.groups += 1;
        for number in 0..count {
            let mut foe = foe.clone();
            let angle = TAU * number as f32 / count as f32;
            foe.position = foe.position.towards(angle, 100.0);
            foe.group = Some(self.groups);
            self.foes.push(foe);
        }
        self
    }

    /// Another player of the party, who begins at the first of these points, walks to the others one after the other, and
    /// stays at the last one. Nothing attacks this player.
    pub fn companion(mut self, way: impl IntoIterator<Item = Position>) -> Self {
        self.companions.push(way.into_iter().collect());
        self
    }

    pub fn npc(mut self, npc: Npc) -> Self {
        self.npcs.push(npc);
        self
    }

    /// Somebody who fights for the party without being in it.
    // https://wiki.guildwars.com/wiki/Ally
    pub fn ally(mut self, ally: MapAlly) -> Self {
        self.allies.push(ally);
        self
    }

    /// What happens here by itself, until it is won or lost. The game then knows the map as that of a mission.
    pub fn mission(mut self, mission: Mission) -> Self {
        self.area.kind = AreaKind::MISSION_OUTPOST;
        self.mission = Some(Arc::new(mission));
        self
    }

    /// Something on the ground that everyone can pick up.
    pub fn item(mut self, at: Position, stuff: Stuff) -> Self {
        self.items.push((at, stuff, None));
        self
    }

    /// Something on the ground that belongs to this agent.
    pub fn item_of(mut self, owner: AgentId, at: Position, stuff: Stuff) -> Self {
        self.items.push((at, stuff, Some(owner)));
        self
    }

    /// A locked chest and what falls out of it. `gadget` is its kind, as the game has it.
    pub fn chest(
        mut self,
        at: Position,
        gadget: u32,
        inside: impl IntoIterator<Item = Stuff>,
    ) -> Self {
        let inside = inside.into_iter().collect();
        self.chests.push(SimChest {
            at,
            gadget,
            inside,
            is_locked: true,
            changes: None,
        });
        self
    }

    /// The chest at the end of a dungeon. It opens when somebody uses it.
    pub fn end_chest(mut self, at: Position, inside: impl IntoIterator<Item = Stuff>) -> Self {
        self.chests.push(SimChest {
            at,
            gadget: 0,
            inside: inside.into_iter().collect(),
            is_locked: false,
            changes: None,
        });
        self
    }

    /// A lever, a door or anything else that does this whenever somebody uses it.
    pub fn object(
        mut self,
        at: Position,
        changes: impl Fn(&mut World) + Send + Sync + 'static,
    ) -> Self {
        self.chests.push(SimChest {
            at,
            gadget: 0,
            inside: Vec::new(),
            is_locked: false,
            changes: Some(Arc::new(changes)),
        });
        self
    }

    /// A brazier that burns from the start, and lights a [`Stuff::torch`] for 30 seconds.
    pub fn fire(mut self, at: Position) -> Self {
        let kind = FireKind::Burns;
        self.fires.push(SimFire { at, kind });
        self
    }

    /// Dark braziers that a burning torch lights. This happens when all of them burn, for example a door opens.
    // https://wiki.guildwars.com/wiki/Flame_Brazier
    pub fn braziers(
        mut self,
        places: impl IntoIterator<Item = Position>,
        changes: impl Fn(&mut World) + Send + Sync + 'static,
    ) -> Self {
        let group = self.when_lit.len();
        self.when_lit.push(Arc::new(changes));
        let new = places.into_iter().map(|at| SimFire {
            at,
            kind: FireKind::Dark(group),
        });
        self.fires.extend(new);
        self
    }

    /// A spider web or a spider egg that only a [`Stuff::flame_staff`] burns, and what happens then: the way is free, or spiders
    /// come out.
    // https://wiki.guildwars.com/wiki/Spider_Eggs
    pub fn web(
        mut self,
        at: Position,
        changes: impl Fn(&mut World) + Send + Sync + 'static,
    ) -> Self {
        let kind = FireKind::Web(Arc::new(changes));
        self.fires.push(SimFire { at, kind });
        self
    }

    /// A dead party comes back to life here, instead of being defeated. This shrine is active from the start.
    pub fn shrine(mut self, at: Position) -> Self {
        self.shrines.push(Shrine { at, wakes: None });
        self
    }

    /// A shrine that does nothing until somebody of the party has been this close to it.
    pub fn sleeping_shrine(mut self, at: Position, wakes: f32) -> Self {
        let wakes = Some(wakes);
        self.shrines.push(Shrine { at, wakes });
        self
    }

    /// The walls and planes. Without it, all is open ground.
    pub fn ground(mut self, ground: Ground) -> Self {
        self.ground = Some(ground);
        self.find_lakes();
        self
    }

    /// Something that the ground does in some places, such as ice that makes slower.
    pub fn ground_effect(mut self, mut effect: GroundEffect) -> Self {
        effect.find_lakes(self.ground.as_ref());
        self.ground_effects.push(Arc::new(effect));
        self
    }

    pub(crate) fn find_lakes(&mut self) {
        for effect in &mut self.ground_effects {
            Arc::make_mut(effect).find_lakes(self.ground.as_ref());
        }
    }

    /// How many can be in a party, with the player. 8 if not set.
    pub fn party_limit(mut self, limit: u32) -> Self {
        self.party_limit = limit;
        self
    }

    /// Somebody who can be hired in this outpost, in the order of the game. Whoever is in the party and is not in the next outpost leaves,
    /// and the others are then as they are there.
    // https://wiki.guildwars.com/wiki/Henchman
    pub fn henchman(mut self, name: &str, is: Character) -> Self {
        self.henchmen.push((name.into(), is));
        self
    }

    /// What the game knows about the map, if it is not a plain outpost or an area that can be vanquished, both of the core
    /// campaign. The party limit in it does not count, see [`Map::party_limit`]. To be called before [`Map::on_world_map`].
    pub fn area(mut self, area: AreaInfo) -> Self {
        self.area = area;
        self
    }

    /// Where the map lies on the world map. Walking on it then uncovers squares. Without it, it has no place there.
    pub fn on_world_map(mut self, rectangle: WorldRectangle, edges: MapEdges) -> Self {
        self.area.rectangle = Some(rectangle);
        self.edges = Some(edges);
        self
    }

    /// Entering the challenge of this outpost leads to this map, which can have the same ID. Without it, there is none. The game knows
    /// both as one of a mission.
    pub fn challenge(mut self, to: MapId) -> Self {
        self.area.kind = AreaKind::MISSION_OUTPOST;
        self.challenge = Some(to);
        self
    }

    /// A circle the player cannot walk into. The walkable ground does not know of it.
    pub fn obstacle(mut self, center: Position, radius: f32) -> Self {
        self.obstacles.push(Obstacle { center, radius });
        self
    }
}

/// The player or a hero. The numbers it starts with are made up.
#[derive(Clone, Debug)]
pub struct Character {
    pub(crate) primary: Option<Profession>,
    pub(crate) secondary: Option<Profession>,
    pub(crate) level: u8,
    pub(crate) health: u32,
    pub(crate) energy: u32,
    pub(crate) damage: u32,
    pub(crate) reach: f32,
    pub(crate) skills: Vec<SimSkill>,
    pub(crate) attributes: Vec<(AttributeId, u32)>,
    pub(crate) points: u32,
    pub(crate) disabled: [bool; 8],
    pub(crate) behaviour: Option<HeroBehaviour>,
    pub(crate) wears: Vec<Item>,
    pub(crate) fighter: Option<Fighter>,
    pub(crate) other_sets: Vec<Self>,
}

impl Default for Character {
    fn default() -> Self {
        Self::new()
    }
}

impl Character {
    pub fn new() -> Self {
        Self {
            primary: None,
            secondary: None,
            level: 20,
            health: 480,
            energy: 40,
            damage: 30,
            reach: range::ADJACENT,
            skills: Vec::new(),
            attributes: Vec::new(),
            points: 200,
            disabled: [false; 8],
            wears: Vec::new(),
            behaviour: None,
            fighter: None,
            other_sets: Vec::new(),
        }
    }

    pub fn professions(mut self, primary: Profession, secondary: Option<Profession>) -> Self {
        self.primary = Some(primary);
        self.secondary = secondary;
        self
    }

    /// 20 if not set.
    pub fn level(mut self, level: u8) -> Self {
        self.level = level;
        self
    }

    /// Rank of an attribute at the start.
    pub fn attribute(mut self, attribute: AttributeId, rank: u32) -> Self {
        self.attributes.push((attribute, rank));
        self
    }

    /// Attribute points, with those that are spent. 200 if not set.
    pub fn points(mut self, points: u32) -> Self {
        self.points = points;
        self
    }

    pub fn health(mut self, points: u32) -> Self {
        self.health = points.max(1);
        self
    }

    pub fn energy(mut self, points: u32) -> Self {
        self.energy = points;
        self
    }

    /// Damage of one attack.
    pub fn damage(mut self, points: u32) -> Self {
        self.damage = points;
        self
    }

    /// Attacks from this far away.
    pub fn reach(mut self, reach: f32) -> Self {
        self.reach = reach;
        self
    }

    /// Fights by the rules of the game from now on. Its [`Character::damage`] does not count then.
    pub fn fighter(mut self, fighter: Fighter) -> Self {
        self.fighter = Some(fighter);
        self
    }

    /// The same character with its next weapon set in its hands, from the second one on. Its weapon, health, energy and skills are
    /// those of this one while the player wears it. All others keep their first set.
    pub fn weapon_set(mut self, other: Self) -> Self {
        self.other_sets.push(other);
        self
    }

    /// The hero does not use the skill in this place by itself, from 1 to 8.
    pub fn disabled(mut self, slot: SkillSlot) -> Self {
        self.disabled[slot.index()] = true;
        self
    }

    /// What a hero wears, the weapon first. It changes nothing in a fight.
    pub fn wears(mut self, items: Vec<Item>) -> Self {
        self.wears = items;
        self
    }

    /// The next skill on the bar. More than 8 are left out.
    pub fn skill(mut self, skill: SimSkill) -> Self {
        if self.skills.len() < 8 {
            self.skills.push(skill);
        }
        self
    }
}

/// What a skill does to its target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Nothing,
    /// Points of damage to a foe.
    Damage(u32),
    /// Points of health for one of the party.
    Heal(u32),
    /// Brings back a dead one of the party, with half its health and energy.
    Revive,
}

type MakeSkill = dyn Fn(&dyn Fn(&str) -> u32) -> Option<SimSkill> + Send + Sync;

/// See [`SimSkill::at_ranks`].
#[derive(Clone)]
pub(crate) struct AtRanks(pub Arc<MakeSkill>);

impl std::fmt::Debug for AtRanks {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("AtRanks")
    }
}

/// How fast something flies.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Flight {
    /// As other shots of the weapon, or as most spells.
    #[default]
    Usual,
    /// So many times as fast as usual.
    Times(f32),
    /// Way per second, whatever the weapon is.
    Exactly(f32),
}

/// A skill and what it does here. The numbers it starts with are made up.
#[derive(Clone, Debug)]
pub struct SimSkill {
    pub(crate) data: Skill,
    pub(crate) range: f32,
    pub(crate) effect: Effect,
    pub(crate) around: f32,
    pub(crate) not_nearer: f32,
    pub(crate) needs_down: bool,
    pub(crate) needs_own: While,
    pub(crate) hexes: bool,
    pub(crate) jumps: bool,
    pub(crate) lasts: Option<Duration>,
    pub(crate) strike: Option<(Strike, Option<Strike>)>,
    pub(crate) maintained: bool,
    pub(crate) summons: Option<ModelId>,
    pub(crate) deeds: Vec<Deed>,
    pub(crate) kind: SkillKind,
    pub(crate) aim: Aim,
    pub(crate) casts_in: Option<f32>,
    pub(crate) recharges_in: Option<f32>,
    pub(crate) halves: (u32, u32),
    pub(crate) sometimes: Option<(u32, Vec<Deed>)>,
    pub(crate) at_ranks: Option<AtRanks>,
    pub(crate) flies: bool,
    pub(crate) flight: Flight,
    pub(crate) is_easy_to_interrupt: bool,
    /// It takes so many interruptions until one of them stops it.
    pub(crate) withstands: u32,
    pub(crate) overcast: u32,
    /// Percent of the health.
    pub(crate) sacrifice: u32,
    pub(crate) attribute: &'static str,
    pub(crate) is_elite: bool,
    pub(crate) needs_corpse: bool,
    /// Percent of the health that it costs without a corpse.
    pub(crate) without_corpse: Option<u32>,
    /// It costs no health with a spirit in earshot.
    pub(crate) spared_by_spirit: bool,
    /// It heals only by the way, with Divine Favor, and is used for something else.
    pub(crate) heals_aside: bool,
    pub(crate) is_kept_up: bool,
    pub(crate) is_renewed: bool,
    /// Of foes: below 1 the part of the times that they think of it when it is ready, and above how much more often than another one
    /// they take it.
    pub(crate) eager: f32,
    /// Of foes: how much more often than an attack it is the first thing that they do in a fight.
    pub(crate) first: f32,
    /// So long before its end it is used again.
    pub(crate) renewed_before_end: Duration,
    /// Armor while it is being used.
    pub(crate) exposed: i32,
    /// It takes so many percent less time while something is so with its user.
    pub(crate) faster_while: Option<(While, u32)>,
    pub(crate) worn_faster: u32,
    pub(crate) listed_energy: Option<u32>,
    /// It is for the place of its target, and goes on there if that dies.
    pub(crate) is_for_place: bool,
    /// It is only used at a smoke canister.
    pub(crate) at_smoke: bool,
    pub(crate) keeps_recharge: bool,
    /// Its user waits while it has another part of its health than these.
    pub(crate) at_health: Range<f32>,
    /// Its user waits while it has one of these on.
    pub(crate) not_during: Vec<SkillId>,
    pub(crate) is_without_weapon: bool,
    /// How long its user still looks as if it were casting after the end.
    pub(crate) poses: Duration,
}

/// Without a number of its own a foe hardly ever begins a fight with an attack while it has a skill for the moment.
const BEGINS_WITH_SKILLS: f32 = 100.0;

/// Air of Superiority, Burning Shield, Feral Aggression, Inspirational Speech, Ursan Force and Asuran Scan: those that have a delay
/// although they take no time to cast.
const DELAY_WITHOUT_CASTING: [u32; 6] = [2416, 2208, 2142, 2207, 2378, 2415];

/// How long nothing else can be done after a skill.
///
/// The game's numbers give 0.75 s to some that take no time to cast, such as Soul Twisting. <https://wiki.guildwars.com/wiki/Aftercast_delay>:
/// "All skills without an activation time" have none, apart from [`DELAY_WITHOUT_CASTING`]. In recordings a quarter of the next skills
/// after Soul Twisting came within 0.5 s.
fn aftercast_of(numbers: &skills::SkillNumbers) -> Duration {
    // Attacks need the time of the weapon
    if numbers.activation > 0 || numbers.weapon != 0 {
        return ms(numbers.aftercast);
    }
    match DELAY_WITHOUT_CASTING.contains(&numbers.id) {
        true => ms(750),
        false => Duration::ZERO,
    }
}

impl SimSkill {
    pub fn new(id: u32, effect: Effect) -> Self {
        Self {
            data: Skill {
                id: SkillId(id),
                profession: None,
                activation: ms(1_000),
                aftercast: ms(750),
                recharge: ms(5_000),
                energy: 5,
                adrenaline: 0,
                weapon: 0,
                combo: 0,
                combo_needed: 0,
            },
            range: range::SPELLCAST,
            not_nearer: 0.0,
            needs_down: false,
            needs_own: While::Always,
            effect,
            around: 0.0,
            hexes: false,
            jumps: false,
            lasts: None,
            strike: None,
            maintained: false,
            summons: None,
            deeds: Vec::new(),
            kind: SkillKind::Other,
            aim: Aim::Own,
            casts_in: None,
            recharges_in: None,
            halves: (0, 0),
            sometimes: None,
            at_ranks: None,
            flies: false,
            flight: Flight::Usual,
            is_easy_to_interrupt: false,
            withstands: 1,
            overcast: 0,
            sacrifice: 0,
            attribute: "",
            is_elite: false,
            needs_corpse: false,
            without_corpse: None,
            spared_by_spirit: false,
            heals_aside: false,
            is_kept_up: false,
            is_renewed: false,
            eager: 1.0,
            first: BEGINS_WITH_SKILLS,
            renewed_before_end: Duration::ZERO,
            exposed: 0,
            faster_while: None,
            worn_faster: 0,
            listed_energy: None,
            is_for_place: false,
            at_smoke: false,
            keeps_recharge: false,
            at_health: 0.0..f32::INFINITY,
            not_during: Vec::new(),
            is_without_weapon: false,
            poses: Duration::ZERO,
        }
    }

    /// With the costs, times and area of the game, at this rank of its attribute. `None` if the game has no such skill. What it
    /// does and how far it reaches is not in the game's numbers.
    pub fn real(id: SkillId, rank: u32, effect: Effect) -> Option<Self> {
        let numbers = skills::numbers(id)?;
        let mut skill = Self::new(id.0, effect);
        skill.data = Skill {
            id,
            profession: numbers.profession,
            activation: ms(numbers.activation),
            aftercast: aftercast_of(numbers),
            recharge: Duration::from_secs(numbers.recharge),
            energy: numbers.energy,
            adrenaline: numbers.adrenaline,
            weapon: numbers.weapon,
            combo: numbers.combo,
            combo_needed: numbers.combo_needed,
        };
        if matches!(effect, Effect::Damage(_)) {
            skill.around = numbers.area;
        }
        skill.overcast = numbers.overcast;
        skill.sacrifice = numbers.sacrifice;
        (skill.attribute, skill.is_elite) = (numbers.attribute, numbers.elite);
        let duration = skills::at_rank(numbers.duration, rank);
        if numbers.target == 0 && duration > 0 {
            skill.lasts = Some(Duration::from_secs(duration.into()));
        }
        Some(skill)
    }

    pub fn damage(id: u32, points: u32) -> Self {
        Self::new(id, Effect::Damage(points))
    }

    pub fn heal(id: u32, points: u32) -> Self {
        Self::new(id, Effect::Heal(points))
    }

    pub fn revive(id: u32) -> Self {
        Self::new(id, Effect::Revive).activation(ms(4_000))
    }

    /// 0 takes no time, or that of an attack if the skill needs a weapon.
    pub fn activation(mut self, time: Duration) -> Self {
        self.data.activation = time;
        self
    }

    pub fn aftercast(mut self, time: Duration) -> Self {
        self.data.aftercast = time;
        self
    }

    pub fn recharge(mut self, time: Duration) -> Self {
        self.data.recharge = time;
        self
    }

    pub fn energy(mut self, points: u32) -> Self {
        self.data.energy = points;
        self
    }

    /// What the game says that it costs, if an attribute makes it cheaper for whoever has it. A bot only reads this one.
    pub fn listed_energy(mut self, points: u32) -> Self {
        self.listed_energy = Some(points);
        self
    }

    /// Weapon it needs, as the game has it.
    pub fn weapon(mut self, weapon: u32) -> Self {
        self.data.weapon = weapon;
        self
    }

    pub fn range(mut self, range: f32) -> Self {
        self.range = range;
        self
    }

    /// Adrenaline it needs. Each hit, given or taken, brings 25. Using the skill takes all of it.
    pub fn adrenaline(mut self, points: u32) -> Self {
        self.data.adrenaline = points;
        self
    }

    /// Hurts all foes this close to its target. It can be used on oneself.
    pub fn around(mut self, range: f32) -> Self {
        self.around = range;
        self
    }

    /// Puts a hex on its target, for as long as that lives.
    pub fn hexes(mut self) -> Self {
        self.hexes = true;
        self
    }

    /// Brings whoever uses it to the target at once.
    pub fn jumps(mut self) -> Self {
        self.jumps = true;
        self
    }

    /// A dagger attack: gives this combo point when it hits, and hits only if the one it needs is on the foe. A blind player
    /// never hits, nor does anybody hit a foe that blocks. It recharges all the same.
    pub fn strike(mut self, gives: Strike, needs: Option<Strike>) -> Self {
        self.strike = Some((gives, needs));
        self.data.weapon = 8;
        self.activation(ms(0))
            .aftercast(ms(0))
            .range(range::ADJACENT)
    }

    /// Its effect stays this long on whoever uses it. It changes nothing.
    pub fn lasts(mut self, time: Duration) -> Self {
        self.lasts = Some(time);
        self
    }

    /// Its effect stays on the target until whoever uses it ends it, one of them dies, or the map changes. It changes nothing
    /// and costs no energy.
    pub fn maintained(mut self) -> Self {
        self.maintained = true;
        self
    }

    /// Puts a spirit where the one who uses it stands. The spirit does nothing. `kind` is its number in the game.
    pub fn summons(mut self, kind: u32) -> Self {
        self.summons = Some(ModelId(kind));
        self
    }

    /// What it does by the rules of the game, for those who have a [`Fighter`]. Then its [`Effect`] should be nothing.
    pub fn does(
        mut self,
        kind: SkillKind,
        aim: Aim,
        deeds: impl IntoIterator<Item = Deed>,
    ) -> Self {
        (self.kind, self.aim) = (kind, aim);
        self.deeds = deeds.into_iter().collect();
        self
    }

    /// A projectile, which stops at what blocks the view. Attack skills always do.
    pub fn flies(mut self) -> Self {
        self.flies = true;
        self
    }

    /// How fast that is, or the arrow of an attack skill.
    pub fn flight(mut self, flight: Flight) -> Self {
        self.flight = flight;
        self
    }

    /// Any hit of an attack interrupts it.
    pub fn is_easy_to_interrupt(mut self) -> Self {
        self.is_easy_to_interrupt = true;
        self
    }

    /// Only every so many-th interruption stops it, also if the others were earlier uses.
    #[must_use]
    pub fn stopped_by_each(mut self, number: u32) -> Self {
        self.withstands = number.max(1);
        self
    }

    /// What it gives of armor counts as [`Gives::SpecialArmor`].
    pub fn with_special_armor(mut self) -> Self {
        let change = |gives: &mut Gives| {
            if let Gives::Armor(points) = *gives {
                *gives = Gives::SpecialArmor(points);
            }
        };
        for deed in &mut self.deeds {
            if let Does::Leaves(stay) = &mut deed.what {
                stay.gives.iter_mut().for_each(change);
                stay.gives_while.iter_mut().for_each(|(_, it)| change(it));
            }
        }
        self
    }

    /// Its user goes on when the target dies, and what it does happens where that was.
    // https://wiki.guildwars.com/wiki/Fail
    pub fn for_place(mut self) -> Self {
        self.is_for_place = true;
        self
    }

    /// Its user aims it at a [smoke canister](Stuff::smoke_canister) that lies in its range, as soon as it can, and at nothing else. It
    /// flies there, and what it does happens around that place.
    // https://wiki.guildwars.com/wiki/Smoke_Canister
    pub fn at_smoke(mut self) -> Self {
        self.at_smoke = true;
        self.for_place()
    }

    /// Nothing makes it recharge faster or slower than it does by itself, or disables it.
    pub fn keeps_recharge(mut self) -> Self {
        self.keeps_recharge = true;
        self
    }

    /// Foes use it only while they have from so many to less than so many percent of their health.
    pub fn at_health(mut self, percent: Range<u32>) -> Self {
        self.at_health = percent.start as f32 / 100.0..percent.end as f32 / 100.0;
        self
    }

    /// Foes do not use it while they have one of these on.
    pub fn not_during(mut self, skills: impl IntoIterator<Item = SkillId>) -> Self {
        self.not_during.extend(skills);
        self
    }

    /// An attack skill that takes the time of an attack and flies like one, but only does what it says: it strikes nobody with the
    /// weapon, and so it is neither blocked nor misses.
    pub fn without_weapon(mut self) -> Self {
        self.is_without_weapon = true;
        self
    }

    /// It works only with a corpse near, and uses that up. What it does to a place happens there.
    pub fn needs_corpse(mut self) -> Self {
        self.needs_corpse = true;
        self
    }

    /// So much armor more while it is being used, mostly below 0.
    pub fn exposes(mut self, armor: i32) -> Self {
        self.exposed = armor;
        self
    }

    /// It works without a corpse too, for so many percent of the health.
    pub fn without_corpse(mut self, percent: u32) -> Self {
        self.without_corpse = Some(percent);
        self
    }

    /// Its activation takes so many percent less time while this is so with whoever uses it.
    pub fn faster_while(mut self, when: While, percent: u32) -> Self {
        self.faster_while = Some((when, percent));
        self
    }

    /// Percent of the health of whoever uses it.
    pub fn sacrifices(mut self, percent: u32) -> Self {
        self.sacrifice = percent;
        self
    }

    /// Heroes and foes see to it that it is always in effect, also when they fight nobody. All others need a fight, except for those
    /// that heal, revive or remove something.
    pub fn kept_up(mut self) -> Self {
        self.is_kept_up = true;
        self
    }

    /// The same, but foes use it whenever they can, although the last one is still there.
    pub fn renewed(mut self) -> Self {
        self.is_renewed = true;
        self.kept_up()
    }

    /// They keep it up, and use it again when it lasts no longer than this.
    pub fn renewed_before_end(mut self, left: Duration) -> Self {
        self.renewed_before_end = left;
        self.kept_up()
    }

    /// Foes take it so much more often than others that are ready, or if it is less than 1, think of it at only this part of their chances.
    pub fn eager(mut self, often: f32) -> Self {
        self.eager = often.max(0.0);
        self
    }

    /// Foes begin a fight with it so much more often than with an attack.
    pub fn begins_fights(mut self, often: f32) -> Self {
        self.first = often.max(0.0);
        self
    }

    /// It heals only by the way, with Divine Favor. Nobody uses it for that.
    pub fn heals_aside(mut self) -> Self {
        self.heals_aside = true;
        self
    }

    /// It costs no health with a spirit in earshot.
    pub fn spared_by_spirit(mut self) -> Self {
        self.spared_by_spirit = true;
        self
    }

    /// An attack that misses everybody who is not knocked down.
    pub fn needs_knock_down(mut self) -> Self {
        self.needs_down = true;
        self
    }

    /// An attack that misses unless whoever uses it is like this.
    pub fn needs(mut self, own: While) -> Self {
        self.needs_own = own;
        self
    }

    /// A dagger attack for those who fight by the rules: 1 is a lead attack, 2 an off-hand attack and 3 a dual attack.
    pub fn combo(mut self, combo: u8, needed: u32) -> Self {
        (self.data.combo, self.data.combo_needed) = (combo, needed);
        self
    }

    /// It cannot be used on somebody nearer than this.
    pub fn not_nearer(mut self, range: f32) -> Self {
        self.not_nearer = range;
        self
    }

    /// What it leaves on its user, for one that is always in effect.
    pub fn left_on_user(&self) -> impl Iterator<Item = &crate::fight::Stay> {
        self.deeds.iter().filter_map(|deed| match &deed.what {
            crate::fight::Does::Leaves(stay) if deed.to == crate::fight::To::Own => Some(stay),
            _ => None,
        })
    }

    /// What it leaves on whomever.
    pub fn leaves(&self) -> impl Iterator<Item = &crate::fight::Stay> {
        self.deeds.iter().filter_map(|deed| match &deed.what {
            crate::fight::Does::Leaves(stay) => Some(stay),
            _ => None,
        })
    }

    /// How to make it for somebody with the ranks that are given by the names of the attributes. Without this it stays the same when
    /// ranks change in a fight, or when somebody else copies it.
    pub fn at_ranks(
        mut self,
        make: impl Fn(&dyn Fn(&str) -> u32) -> Option<Self> + Send + Sync + 'static,
    ) -> Self {
        self.at_ranks = Some(AtRanks(Arc::new(make)));
        self
    }

    /// The attribute it belongs to, as the game names it.
    pub fn of(mut self, attribute: &'static str) -> Self {
        self.attribute = attribute;
        self
    }

    /// It does this before everything else.
    pub fn first(mut self, deed: Deed) -> Self {
        self.deeds.insert(0, deed);
        self
    }

    /// Something more that it does by the rules, after everything else.
    pub fn also(mut self, deed: Deed) -> Self {
        self.deeds.push(deed);
        self
    }

    /// The parts of the usual times for casting and recharging that this one takes, on top of those of the [`Fighter`].
    pub fn takes(mut self, casts_in: f32, recharges_in: f32) -> Self {
        (self.casts_in, self.recharges_in) = (Some(casts_in), Some(recharges_in));
        self
    }

    /// So long after its end the game still shows the movement of casting, but never for longer than the aftercast.
    pub fn poses(mut self, time: Duration) -> Self {
        self.poses = time;
        self
    }

    /// The game shows it only for skills with a casting time. Attacks look different.
    pub(crate) fn pose(&self) -> Duration {
        if self.kind == SkillKind::Attack || self.data.activation.is_zero() {
            return Duration::ZERO;
        }
        self.poses.min(self.data.aftercast)
    }

    /// How often its casting takes only half of the time, and how often its recharge does, in percent.
    pub fn halves(mut self, casting: u32, recharge: u32) -> Self {
        self.halves = (casting, recharge);
        self
    }

    /// So many percent of the times it does what `other` does instead, as with one rank more.
    pub fn sometimes(mut self, percent: u32, other: SimSkill) -> Self {
        self.sometimes = Some((percent, other.deeds));
        self
    }

    /// What whoever uses it wears makes casting it so many percent faster, within the limit for all such things.
    pub fn worn_faster(mut self, percent: u32) -> Self {
        self.worn_faster = percent;
        self
    }

    /// What it leaves on somebody stays so many percent longer. For enchantments.
    // https://wiki.guildwars.com/wiki/Of_Enchanting: "It increases the duration by at least one second"
    pub fn leaves_longer(mut self, percent: u32) -> Self {
        let least = Duration::from_secs(1);
        let others = self.sometimes.iter_mut().flat_map(|(_, deeds)| deeds);
        for deed in self.deeds.iter_mut().chain(others) {
            if let Does::Leaves(stay) = &mut deed.what {
                stay.lasts += whole_seconds_of(stay.lasts, percent).max(least);
            }
        }
        self
    }

    /// Stances, shouts and others without a time to cast or a delay after them. They can be used in the delay after another skill.
    pub(crate) fn is_instant(&self) -> bool {
        self.data.activation.is_zero() && self.data.aftercast.is_zero() && self.data.weapon == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moves {
    Always,
    /// Only out of places that are damaged again and again.
    OnlyFlees,
    /// Only on the way that a mission sends it, also while it fights. It goes to nobody.
    OnlyItsWay,
    Never,
}

/// A foe. The numbers it starts with are made up.
#[derive(Clone, Debug)]
pub struct Foe {
    pub(crate) position: Position,
    pub(crate) plane: u32,
    pub(crate) model: ModelId,
    pub(crate) boss: bool,
    pub(crate) holds: Vec<Item>,
    pub(crate) profession: Option<Profession>,
    pub(crate) enchanted: bool,
    pub(crate) leaves_minions: bool,
    pub(crate) blocks: bool,
    pub(crate) health: u32,
    pub(crate) damage: u32,
    pub(crate) reach: f32,
    pub(crate) speed: f32,
    pub(crate) notices: f32,
    pub(crate) heals: f32,
    pub(crate) flees_below: f32,
    pub(crate) uses: Option<SkillId>,
    pub(crate) group: Option<u32>,
    pub(crate) drops: Vec<Stuff>,
    /// It leaves one of these at most, each with its chance.
    pub(crate) may_drop: Vec<(f32, Stuff)>,
    pub(crate) fighter: Option<Fighter>,
    pub(crate) skills: Vec<SimSkill>,
    pub(crate) patrol: Vec<Position>,
    pub(crate) patrol_speed: f32,
    /// How long its group stays at each of the points.
    pub(crate) waits: Option<Duration>,
    pub(crate) begins_in_sight: bool,
    pub(crate) round: Round,
    pub(crate) leaves_corpse: bool,
    /// A spirit, and how hard it hits.
    pub(crate) is_spirit: Option<u32>,
    pub(crate) hides: bool,
    /// It comes once the party is near this place, and not near its own.
    pub(crate) comes_for: Option<Position>,
    pub(crate) wave: u32,
    pub(crate) side: Side,
    pub(crate) is_passive: bool,
    pub(crate) heeds_nobody: bool,
    pub(crate) hears_nobody: bool,
    pub(crate) calls_nobody: bool,
    pub(crate) forms: Vec<(FormFor, Vec<SimSkill>)>,
    pub(crate) has_form: bool,
    pub(crate) others: Vec<Foe>,
    pub(crate) moves: Moves,
    pub(crate) name: Option<Arc<str>>,
    pub(crate) is_deathless: bool,
    pub(crate) rises_as: Option<Box<Foe>>,
    pub(crate) returns: Option<(Duration, f32)>,
    pub(crate) has_returned: bool,
    pub(crate) team: Option<Arc<str>>,
}

/// When a foe takes one of its forms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormFor {
    Any,
    /// With little health, and then only such a one.
    Wounded,
    /// With others near.
    Company,
}

impl Foe {
    pub fn at(x: f32, y: f32) -> Self {
        Self {
            position: Position::new(x, y),
            plane: 0,
            model: ModelId(0),
            boss: false,
            holds: Vec::new(),
            profession: None,
            enchanted: false,
            leaves_minions: false,
            blocks: false,
            health: 300,
            damage: 10,
            reach: range::ADJACENT,
            speed: WALKING_SPEED,
            notices: range::MOB_AGGRO,
            heals: 0.0,
            flees_below: 0.0,
            uses: None,
            group: None,
            drops: Vec::new(),
            may_drop: Vec::new(),
            fighter: None,
            skills: Vec::new(),
            patrol: Vec::new(),
            patrol_speed: WALKING_SPEED,
            waits: None,
            begins_in_sight: false,
            round: Round::default(),
            leaves_corpse: true,
            is_spirit: None,
            hides: false,
            comes_for: None,
            wave: 0,
            side: Side::FOES,
            is_passive: false,
            heeds_nobody: false,
            hears_nobody: false,
            calls_nobody: false,
            forms: Vec::new(),
            has_form: false,
            others: Vec::new(),
            moves: Moves::Always,
            name: None,
            is_deathless: false,
            rises_as: None,
            returns: None,
            has_returned: false,
            team: None,
        }
    }

    /// It can have these skills instead of its own, see [`crate::fight::Does::ChangeForm`].
    pub fn form(mut self, is_for: FormFor, skills: Vec<SimSkill>) -> Self {
        self.forms.push((is_for, skills));
        self
    }

    /// It has the first of its forms already.
    pub fn in_first_form(mut self) -> Self {
        self.has_form = true;
        self
    }

    /// It can call this one, or become it.
    pub fn other(mut self, foe: Foe) -> Self {
        self.others.push(foe);
        self
    }

    pub fn model(mut self, model: ModelId) -> Self {
        self.model = model;
        self
    }

    /// The plane it stands on, and stays on wherever it goes. 0 if not set.
    pub fn plane(mut self, plane: u32) -> Self {
        self.plane = plane;
        self
    }

    /// What a [`Mission`] calls it.
    pub fn named(mut self, name: &str) -> Self {
        self.name = Some(name.into());
        self
    }

    /// What a [`Mission`] calls it together with others, as if they had come as one of its teams.
    pub fn of_team(mut self, team: &str) -> Self {
        self.team = Some(team.into());
        self
    }

    /// It is never dead, however much it loses. What happens then is up to the mission.
    pub fn never_dies(mut self) -> Self {
        self.is_deathless = true;
        self
    }

    /// The items in its hands, the weapon first. They change nothing in a fight.
    pub fn holds(mut self, items: Vec<Item>) -> Self {
        self.holds = items;
        self
    }

    pub fn boss(mut self) -> Self {
        self.boss = true;
        self
    }

    pub fn profession(mut self, profession: Profession) -> Self {
        self.profession = Some(profession);
        self
    }

    /// Dagger attacks never hit it. All others do.
    pub fn blocks(mut self) -> Self {
        self.blocks = true;
        self
    }

    /// There is an enchantment on it. It changes nothing.
    pub fn enchanted(mut self) -> Self {
        self.enchanted = true;
        self
    }

    pub fn health(mut self, points: u32) -> Self {
        self.health = points.max(1);
        self
    }

    /// Damage of one attack.
    pub fn damage(mut self, points: u32) -> Self {
        self.damage = points;
        self
    }

    /// It walks and fights as before, but the first hit kills it, and it hurts nobody. So a run shows how somebody walks, and not how well
    /// they fight.
    pub fn harmless(mut self) -> Self {
        (self.health, self.damage, self.heals) = (1, 0, 0.0);
        (self.fighter, self.uses, self.rises_as) = (None, None, None);
        self.skills.clear();
        self.forms.clear();
        self.others.clear();
        self
    }

    /// Attacks from this far away.
    pub fn reach(mut self, reach: f32) -> Self {
        self.reach = reach;
        self
    }

    /// Way per second. 290 if not set, as fast as the player.
    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }

    /// Notices the party this close.
    pub fn notices(mut self, range: f32) -> Self {
        self.notices = range;
        self
    }

    /// Attacks minions less than others do, if it does so from afar.
    pub fn leaves_minions(mut self) -> Self {
        self.leaves_minions = true;
        self
    }

    /// No minion can be made of it.
    pub fn no_corpse(mut self) -> Self {
        self.leaves_corpse = false;
        self
    }

    /// It is a spirit that nobody has made and that stays until somebody destroys it, such as a Spirit of Portals. Its attacks take this
    /// many points, whatever armor somebody has.
    pub fn spirit(mut self, points: u32) -> Self {
        self.is_spirit = Some(points);
        self.leaves_corpse = false;
        self
    }

    /// Heals itself by this many points per second.
    pub fn heals(mut self, points: f32) -> Self {
        self.heals = points;
        self
    }

    /// Fights by the rules of the game. Its damage and speed are those of the fighter then.
    pub fn fighter(mut self, fighter: Fighter) -> Self {
        self.fighter = Some(fighter);
        self
    }

    /// Only used by a foe with a [`Fighter`].
    pub fn skill(mut self, skill: SimSkill) -> Self {
        if self.skills.len() < 8 {
            self.skills.push(skill);
        }
        self
    }

    /// Walks to these points one after the other, and again from the first, until it notices the party. What makes it faster or slower
    /// changes this speed too.
    pub fn patrols(mut self, speed: f32, points: impl IntoIterator<Item = Position>) -> Self {
        self.patrol = points.into_iter().collect();
        self.patrol_speed = speed;
        self
    }

    /// Its group stays at each of the points for so long, and every foe strolls about there. Then all set out together. One point is
    /// enough: they come together there again and again.
    pub fn waits(mut self, time: Duration) -> Self {
        self.waits = Some(time);
        self
    }

    /// Its group stands still until the party first comes into sight, and only then begins to walk. For a way of which only that part is
    /// known that somebody has seen: nobody knows where the group was before.
    pub fn begins_in_sight(mut self) -> Self {
        self.begins_in_sight = true;
        self
    }

    /// Those with the same number notice the party together.
    pub fn in_group(mut self, group: u32) -> Self {
        self.group = Some(group);
        self
    }

    /// It belongs to this camp and also fights the foes of the others, which fight back. Those that name no camp are in camp 1, and
    /// fight only the party. The numbers go up to 30.
    // https://wiki.guildwars.com/wiki/Foe
    pub fn camp(mut self, camp: u32, fights: impl IntoIterator<Item = u32>) -> Self {
        self.side = Side::of_camp(camp, fights);
        self
    }

    /// One that does not go to those it fights: it attacks only what comes into its reach.
    pub fn moves(mut self, moves: Moves) -> Self {
        self.moves = moves;
        self
    }

    /// It fights only after somebody has hurt it or used a skill on it, also if others of its group fight already.
    // https://wiki.guildwars.com/wiki/Passive_foe
    pub fn passive(mut self) -> Self {
        self.is_passive = true;
        self
    }

    /// The animal that it has for its skills is not there. They do what they can without one.
    pub fn without_pet(mut self) -> Self {
        if let Some(fighter) = &mut self.fighter {
            fighter.pet = None;
        }
        self.skills.retain(|it| it.kind != SkillKind::PetAttack);
        self
    }

    /// It does not even fight those who hurt it, until a mission wakes it: see [`crate::mission::Do::Wake`].
    // https://wiki.guildwars.com/wiki/Minister_Cho's_Estate: "Since they will not attack until Togo is in range, they can easily be killed
    // without fear of reprisal."
    pub fn heeds_nobody(mut self) -> Self {
        self.heeds_nobody = true;
        self
    }

    /// Other groups close to it do not bring it into their fights. It begins one when it notices somebody itself, or when its own group
    /// does.
    pub fn hears_nobody(mut self) -> Self {
        self.hears_nobody = true;
        self
    }

    /// The same, and it does not bring other groups into its own fights either.
    pub fn alone(mut self) -> Self {
        (self.hears_nobody, self.calls_nobody) = (true, true);
        self
    }

    /// Nobody sees it, and it does not count for a vanquish, until somebody of the party comes near. Then all of its group come out.
    // https://wiki.guildwars.com/wiki/Popup
    pub fn hides(mut self) -> Self {
        self.hides = true;
        self
    }

    /// The same, but it only comes once somebody of the party is near this place, which can be far from its own. It did not wait below
    /// the ground, and can walk and fight at once.
    // https://wiki.guildwars.com/wiki/Song_and_Stone: "two or three groups of Luxons will spawn nearby"
    pub fn hides_until_near(mut self, place: Position) -> Self {
        self.comes_for = Some(place);
        self.hides()
    }

    /// Where it stands when the party comes to the map. `None` if it only comes later.
    pub fn begins_at(&self) -> Option<Position> {
        (!self.hides && self.wave == 0).then_some(self.position)
    }

    /// Comes only when all of its group with a lower number are dead. 0 is there from the beginning, if it does not hide.
    pub fn wave(mut self, wave: u32) -> Self {
        self.wave = wave;
        self
    }

    /// Leaves this on the ground when it dies, for the player.
    pub fn drops(mut self, stuff: Stuff) -> Self {
        self.drops.push(stuff);
        self
    }

    /// Drops this for somebody of the party with this chance, but only one of all that it may drop. Each member is as likely to get
    /// it, and here only what the player gets lies there.
    // https://wiki.guildwars.com/wiki/Assign
    pub fn may_drop(mut self, chance: f32, stuff: Stuff) -> Self {
        self.may_drop.push((chance, stuff));
        self
    }

    /// While it fights, it is always seen using this skill, which does nothing.
    pub fn uses(mut self, skill: SkillId) -> Self {
        self.uses = Some(skill);
        self
    }

    /// It has the plague, and is this foe a moment after its death, wherever that is.
    pub fn rises_as(mut self, foe: Self) -> Self {
        self.rises_as = Some(Box::new(foe));
        self
    }

    /// So long after each death it stands at its place again, as soon as somebody of the party is this close to that. The party gets
    /// nothing for it any more then. Only on the map of a mission.
    pub fn returns(mut self, after: Duration, within: f32) -> Self {
        self.returns = Some((after, within));
        self
    }

    /// Runs away while its health is below this part of 1. With more than 1 it never fights.
    pub fn flees_below(mut self, health: f32) -> Self {
        self.flees_below = health;
        self
    }
}

#[derive(Clone)]
pub struct Npc {
    pub(crate) position: Position,
    pub(crate) model: ModelId,
    pub(crate) answers: Vec<(DialogId, Answer)>,
    /// Those of them that the first window does not offer.
    pub(crate) later: Vec<DialogId>,
    pub(crate) texts: Vec<(DialogId, String)>,
    pub(crate) name: Option<String>,
    pub(crate) says: Option<String>,
    pub(crate) takes: Option<Faction>,
    pub(crate) gives: Option<Stuff>,
    pub(crate) shop: Shop,
    pub(crate) teaches: Vec<SkillId>,
    pub(crate) is_animal: bool,
    pub(crate) plane: u32,
    pub(crate) speed: Option<f32>,
    pub(crate) skills: Vec<SimSkill>,
}

/// What an NPC buys and sells.
#[derive(Clone, Default)]
pub(crate) enum Shop {
    #[default]
    None,
    Merchant(Vec<Stuff>),
    /// The price of one piece, or of ten of a basic material, by its model.
    Trader(Vec<(ModelId, u32)>),
    /// The price of ten pieces of a basic material.
    MaterialTrader(Vec<(ModelId, u32)>),
    Crafter(Vec<Craft>),
}

/// What a crafter makes, and what it wants for it.
#[derive(Clone)]
pub struct Craft {
    pub ware: Stuff,
    pub gold: u32,
    pub materials: Vec<(ModelId, u32)>,
}

impl Npc {
    pub fn at(x: f32, y: f32) -> Self {
        Self {
            position: Position::new(x, y),
            model: ModelId(0),
            answers: Vec::new(),
            later: Vec::new(),
            texts: Vec::new(),
            name: None,
            says: None,
            takes: None,
            gives: None,
            shop: Shop::None,
            teaches: Vec::new(),
            is_animal: false,
            plane: 0,
            speed: None,
            skills: Vec::new(),
        }
    }

    pub fn model(mut self, model: ModelId) -> Self {
        self.model = model;
        self
    }

    /// The plane it stands on. 0 if not set.
    pub fn plane(mut self, plane: u32) -> Self {
        self.plane = plane;
        self
    }

    /// How fast it walks if a mission sends it somewhere.
    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = Some(speed);
        self
    }

    /// It uses this only when a mission says so, see [`crate::mission::Do::Use`].
    pub fn skill(mut self, skill: SimSkill) -> Self {
        self.skills.push(skill);
        self
    }

    /// An animal that somebody can tame, instead of a person.
    pub fn animal(mut self) -> Self {
        self.is_animal = true;
        self
    }

    pub fn name(mut self, name: &str) -> Self {
        self.name = Some(name.to_owned());
        self
    }

    /// The text of its first dialog window.
    pub fn says(mut self, text: &str) -> Self {
        self.says = Some(text.to_owned());
        self
    }

    /// How the dialog window shows an answer. Without it, its text is not known.
    pub fn text(mut self, dialog: DialogId, text: &str) -> Self {
        self.texts.push((dialog, text.to_owned()));
        self
    }

    /// Faction points of this side can be handed in here.
    pub fn takes(mut self, faction: Faction) -> Self {
        self.takes = Some(faction);
        self
    }

    /// Hands this to everyone who talks to it and carries nothing yet, such as a powder keg.
    pub fn gives(mut self, bundle: Stuff) -> Self {
        self.gives = Some(bundle);
        self
    }

    /// Buys all that has a value, and sells this at twice its value, in this order.
    pub fn merchant(mut self, wares: impl IntoIterator<Item = Stuff>) -> Self {
        self.shop = Shop::Merchant(wares.into_iter().collect());
        self
    }

    /// Buys and sells these at this price: one piece, or ten of a basic material.
    pub fn trader(mut self, prices: impl IntoIterator<Item = (ModelId, u32)>) -> Self {
        self.shop = Shop::Trader(prices.into_iter().collect());
        self
    }

    /// Buys and sells ten of each of these basic materials at this price.
    pub fn material_trader(mut self, prices: impl IntoIterator<Item = (ModelId, u32)>) -> Self {
        self.shop = Shop::MaterialTrader(prices.into_iter().collect());
        self
    }

    /// Makes these for gold and materials, in this order.
    pub fn crafter(mut self, crafts: impl IntoIterator<Item = Craft>) -> Self {
        self.shop = Shop::Crafter(crafts.into_iter().collect());
        self
    }

    /// A skill trainer, for a [`Scenario::skill_book`].
    pub fn teaches(mut self, skills: impl IntoIterator<Item = SkillId>) -> Self {
        self.teaches = skills.into_iter().collect();
        self
    }

    /// What this answer changes. It is offered in the dialog window, which it closes. All others are only recorded.
    pub fn answer(
        mut self,
        dialog: DialogId,
        changes: impl Fn(&mut World) + Send + Sync + 'static,
    ) -> Self {
        self.answers.push((dialog, Arc::new(changes)));
        self
    }

    /// The same for an answer that is only offered after another one, by [`World::say`].
    pub fn answer_later(
        mut self,
        dialog: DialogId,
        changes: impl Fn(&mut World) + Send + Sync + 'static,
    ) -> Self {
        self.later.push(dialog);
        self.answer(dialog, changes)
    }
}
