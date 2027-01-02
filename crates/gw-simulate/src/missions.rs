//! What a mission does besides its foes, from `world/missions`: see `docs/missions.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

use gw_core::{DialogId, MapId, ModelId, Position, SkillId};
use gw_record::world;
use gw_sim::mission::{Do, If, Joining, Mission, Step};
use gw_sim::{Effect, Foe, MapAlly, Moves, Npc, SimSkill, Stuff};
use serde::Deserialize;
use serde_json::{Value, json};

use super::camps::Camp;
use super::{
    Answer, Loader, MOVES_FASTER_IN_HARD_MODE, PATROL_SPEED, Run, SPEED, creature_skills, effects,
};

const FOLDER: &str = "world/missions";
/// A recorded foe is so close to the place that the file has for it.
const SAME_PLACE: f32 = 300.0;
/// Nobody has more than 1 of its health.
const ALWAYS: f32 = 2.0;
/// Groups that only a mission has are far from the numbers of those from recordings.
const TEAMS: u32 = 1_000_000;
const PATROLS: u32 = 2_000_000;
const ALONE: u32 = 3_000_000;
/// More than any team has.
const MEMBERS: u32 = 1_000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    map: u32,
    name: String,
    /// Where all of it is from.
    #[serde(rename = "sources")]
    _sources: Vec<String>,
    /// Where the player begins.
    start: Place,
    leads_to: u32,
    /// Below so many seconds in hard mode it is the master's or the expert's reward,
    #[serde(default)]
    master_below: Option<u64>,
    #[serde(default)]
    expert_below: Option<u64>,
    /// and in normal mode, if that is not the same.
    #[serde(default)]
    in_normal_mode: Option<Rewards>,
    /// Instead of a time: the reward goes by how many of these live at the end, in both modes.
    #[serde(default)]
    lives: Option<Living>,
    /// The bot that plays it if no other is named.
    bot: String,
    /// Doors that recordings show closed, but which are open at the beginning.
    #[serde(default)]
    open: Vec<u32>,
    /// Whether the foes from recordings are left out, because the teams have them all.
    #[serde(default)]
    only_teams: bool,
    /// The foes of teams fight the other foes that the database has as their rivals.
    #[serde(default)]
    teams_have_rivals: bool,
    /// The levels of the teams are those of normal mode, and not those of hard mode.
    #[serde(default)]
    levels_of_normal_mode: bool,
    /// Recorded foes that a team has, so they do not stand there from the beginning.
    #[serde(default)]
    come_later: Vec<Around>,
    /// What the steps call all recorded foes of a place together.
    #[serde(default)]
    groups: Vec<Group>,
    #[serde(default)]
    joining: Option<Asked>,
    /// How far away the player is when those who go along set out, and when they stop, if recordings of the mission show it.
    #[serde(default)]
    allies_follow: Option<(f32, f32)>,
    /// The time for the reward begins with this step, and not at once.
    #[serde(default)]
    clock_starts: Option<String>,
    /// What is special about foes of these names.
    #[serde(default)]
    foes: Vec<Special>,
    /// The same for allies.
    #[serde(default)]
    allies: Vec<SpecialAlly>,
    #[serde(default)]
    teams: Vec<Team>,
    /// Teams with the same line-ups in the same order, of which no two have the same one.
    #[serde(default)]
    never_the_same: Vec<Vec<String>>,
    /// People with the plague, who do not fight.
    #[serde(default)]
    infected: Vec<Infected>,
    /// Those who are there from the beginning, such as somebody to talk to.
    #[serde(default)]
    people: Vec<Person>,
    #[serde(default)]
    bells: Vec<Bell>,
    /// What lies there from the beginning, and can only be picked up once a step frees it.
    #[serde(default)]
    things: Vec<Thing>,
    steps: Vec<FileStep>,
}

/// Something that the player can carry in both hands.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Thing {
    name: String,
    model: u32,
    at: Place,
    is: ThingIs,
    /// As long as nobody has had it, see [`Stuff::strikes_party`].
    #[serde(default)]
    strikes_party: bool,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ThingIs {
    /// It shields those around whoever puts it down, see [`Stuff::urn`].
    Urn,
    /// It hurts the foes around whoever puts it down, see [`Stuff::spear`].
    Spear,
    /// Siege turtles shoot at it, see [`Stuff::smoke_canister`].
    SmokeCanister,
    /// It does nothing, and somebody wants to have it.
    Bundle,
}

impl ThingIs {
    fn make(self, stuff: Stuff) -> Stuff {
        match self {
            Self::Urn => stuff.urn(),
            Self::Spear => stuff.spear(),
            Self::SmokeCanister => stuff.smoke_canister(),
            Self::Bundle => stuff.bundle(),
        }
    }
}

/// What an ally hands to the player who talks to it and carries nothing.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Gift {
    name: String,
    /// Left out if nobody knows it.
    #[serde(default)]
    model: u32,
    is: ThingIs,
    /// So many times.
    most: u32,
}

impl Thing {
    fn read(&self) -> Stuff {
        let stuff = Stuff::new(ModelId(self.model)).named(&self.name);
        let stuff = match self.strikes_party {
            true => stuff.strikes_party(),
            false => stuff,
        };
        self.is.make(stuff)
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Rewards {
    master_below: u64,
    expert_below: u64,
}

/// With so many of them it is the master's or the expert's reward. Fewer are enough to win.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Living {
    who: Vec<String>,
    master: usize,
    expert: usize,
}

/// Foes that a recording has first seen there.
#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Around {
    at: Place,
    within: f32,
    /// Only this kind.
    #[serde(default)]
    model: Option<u32>,
}

impl Around {
    fn has(&self, model: u32, at: Position) -> bool {
        self.model.is_none_or(|it| it == model) && self.at.at().distance_to(at) <= self.within
    }
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Group {
    name: String,
    at: Place,
    within: f32,
}

/// Allies of whom the player can take some along.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    who: Vec<String>,
    most: usize,
    /// The number of an answer in the game, and its text.
    asks: (u32, String),
    says: String,
    accepts: (u32, String),
    declines: (u32, String),
}

impl Asked {
    fn read(&self) -> Joining {
        let answer = |(id, text): &(u32, String)| (DialogId(*id), text.clone());
        Joining {
            who: self.who.clone(),
            most: self.most,
            asks: answer(&self.asks),
            says: self.says.clone(),
            accepts: answer(&self.accepts),
            declines: answer(&self.declines),
        }
    }
}

/// Whoever uses it calls a team, unless one of them is there already.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bell {
    at: Place,
    pub calls: String,
    /// Where they stand then.
    comes_to: Place,
}

impl Bell {
    pub fn place(&self) -> Position {
        self.at.at()
    }

    pub fn comes_to(&self) -> (Position, u32) {
        (self.comes_to.at(), self.comes_to.plane())
    }
}

/// x and y, and the plane if it is not 0.
#[derive(Clone, Copy, Deserialize)]
#[serde(untagged)]
enum Place {
    Ground([f32; 2]),
    Plane(f32, f32, u32),
}

impl Place {
    fn at(self) -> Position {
        match self {
            Self::Ground([x, y]) | Self::Plane(x, y, _) => Position::new(x, y),
        }
    }

    fn plane(self) -> u32 {
        match self {
            Self::Ground(_) => 0,
            Self::Plane(_, _, plane) => plane,
        }
    }
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Special {
    name: String,
    /// Which one of the foes from recordings it is, if they have another name there: two can have the same model.
    #[serde(default)]
    model: Option<u32>,
    #[serde(default)]
    at: Option<Place>,
    /// So close to that place, if others of its kind are near.
    #[serde(default)]
    within: Option<f32>,
    #[serde(default)]
    never_dies: bool,
    /// It stays where it is, unless a step sends it away.
    #[serde(default)]
    stands: bool,
    /// It only goes where a step sends it, also while it fights, and never to somebody it fights.
    #[serde(default)]
    keeps_to_its_way: bool,
    /// It fights nobody until a step wakes it.
    #[serde(default)]
    heeds_nobody: bool,
    /// Its animal is not there, although it has skills for one.
    #[serde(default)]
    without_pet: bool,
    /// Other groups do not bring it into their fights.
    #[serde(default)]
    hears_nobody: bool,
    /// Where it stops on its patrol, again and again from the first one, which is where it stands. All with this name go together, and
    /// not with those they were recorded with.
    #[serde(default)]
    patrol: Vec<Place>,
    /// All with this name are a group of their own, and not with those they were recorded with. They stand where they were seen.
    #[serde(default)]
    apart: bool,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct SpecialAlly {
    name: String,
    /// Which of the recorded ones it is, if they have another name there.
    #[serde(default)]
    model: Option<u32>,
    /// Only the one at this place, or so close to it.
    #[serde(default)]
    at: Option<Place>,
    #[serde(default)]
    within: Option<f32>,
    /// It does not follow the party from the beginning, although it did later in recordings.
    #[serde(default)]
    waits: bool,
    #[serde(default)]
    goes_along: bool,
    /// It neither fights nor is attacked, although it has skills elsewhere.
    #[serde(default)]
    only_talks: bool,
    /// Foes attack it, but it does not fight back.
    #[serde(default)]
    never_fights: bool,
    /// The same, but it shoots at smoke canisters, as the siege turtles of Gyala Hatchery do.
    #[serde(default)]
    shoots_at_smoke: bool,
    #[serde(default)]
    gives: Option<Gift>,
    #[serde(default)]
    speed: Option<f32>,
    /// If it is not that of its level.
    #[serde(default)]
    health: Option<u32>,
    /// The same in hard mode. Without it, it is that of its level there.
    #[serde(default)]
    health_in_hard_mode: Option<u32>,
    /// It lives again after each death.
    #[serde(default)]
    returns: Option<Revived>,
    /// It goes along when the player talks to it, and stays where it is when the player does so again.
    #[serde(default)]
    minds_player: bool,
    /// It goes with this speed to those who are hurt, to heal them, and fights nobody.
    #[serde(default)]
    follows_hurt: Option<f32>,
    /// Skills that could be for others, but it uses them only on itself.
    #[serde(default)]
    only_for_itself: Vec<String>,
    /// Skills that the wiki has for it, but that it was never seen to use here.
    #[serde(default)]
    never_uses: Vec<String>,
    /// What a step can let it use, such as a spell that opens a door. It never does so by itself.
    #[serde(default)]
    for_steps: Vec<String>,
    /// Only for one whom the database does not know the skills of here.
    #[serde(default)]
    fights: Option<Fights>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Revived {
    /// Seconds after its death, at its first place.
    after: f32,
    /// Only if one with this name lives then.
    #[serde(default)]
    while_lives: Option<String>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fights {
    model: u32,
    level: u8,
    /// If it is not the same there.
    #[serde(default)]
    level_in_hard_mode: Option<u8>,
    profession: String,
    at: Place,
    skills: Vec<String>,
    #[serde(default)]
    ranks: BTreeMap<String, u32>,
    /// Those that are others there.
    #[serde(default)]
    ranks_in_hard_mode: BTreeMap<String, u32>,
    /// The mission fails when it dies.
    #[serde(default)]
    must_live: bool,
}

impl SpecialAlly {
    /// As if it were in the database.
    fn known(&self, is_hard: bool) -> Option<world::Ally> {
        let is = self.fights.clone()?;
        let at = is.at.at();
        let mut ranks = is.ranks;
        if is_hard {
            ranks.extend(is.ranks_in_hard_mode);
        }
        Some(world::Ally {
            name: self.name.clone(),
            model: is.model,
            level: is
                .level_in_hard_mode
                .filter(|_| is_hard)
                .unwrap_or(is.level),
            profession: Some(is.profession),
            x: at.x as i32,
            y: at.y as i32,
            plane: is.at.plane(),
            goes_along: false,
            way: Vec::new(),
            patrol_speed: None,
            must_live: is.must_live,
            is_prey: false,
            skills: is.skills,
            ranks,
        })
    }
}

/// Somebody whom nobody fights.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Person {
    name: String,
    model: u32,
    at: Place,
    #[serde(default)]
    speed: Option<f32>,
    /// What a step can let it use, such as a spell that opens a door.
    #[serde(default)]
    skills: Vec<String>,
}

/// Somebody whom foes attack, and who is one of them after death.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Infected {
    /// Several can have the same.
    name: String,
    model: u32,
    level: u8,
    at: Place,
    rises_as: Risen,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Risen {
    model: u32,
    /// In hard mode.
    level: u8,
    #[serde(default)]
    name: Option<String>,
    /// It does nothing but run away from the party.
    #[serde(default)]
    only_flees: bool,
}

impl Infected {
    fn known(&self) -> world::Ally {
        let at = self.at.at();
        world::Ally {
            name: self.name.clone(),
            model: self.model,
            level: self.level,
            profession: None,
            x: at.x as i32,
            y: at.y as i32,
            plane: self.at.plane(),
            goes_along: false,
            way: Vec::new(),
            patrol_speed: None,
            must_live: false,
            is_prey: true,
            skills: Vec::new(),
            ranks: BTreeMap::new(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Team {
    name: String,
    #[serde(default)]
    foes: Vec<Member>,
    /// Other line-ups that were recorded for this group. One of them comes.
    #[serde(default)]
    or: Vec<Vec<Member>>,
    /// Allies from recordings, who only come with this team.
    #[serde(default)]
    allies: Vec<String>,
    /// The same for foes.
    #[serde(default)]
    recorded: Vec<String>,
    /// People who only come with this team.
    #[serde(default)]
    people: Vec<Person>,
    /// Each of its foes fights only whom it notices itself, and brings nobody.
    #[serde(default)]
    alone: bool,
    /// Its foes come again after each death.
    #[serde(default)]
    returns: Option<Returns>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Returns {
    /// Seconds after its death.
    after: f32,
    /// But only once somebody of the party is so close to its place.
    within: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Member {
    /// Its number in the game,
    #[serde(default)]
    model: Option<u32>,
    /// or its name in the wiki if nobody has recorded it.
    #[serde(default)]
    kind: Option<String>,
    /// In hard mode.
    level: u8,
    at: Place,
    /// What the steps call it.
    #[serde(default)]
    name: Option<String>,
    /// It walks there first.
    #[serde(default)]
    goes_to: Option<Place>,
    /// It has the plague.
    #[serde(default)]
    rises_as: Option<Risen>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileStep {
    name: String,
    #[serde(default)]
    needs: Vec<Need>,
    /// It does not happen any more once this step has.
    #[serde(default)]
    unless: Option<String>,
    #[serde(default)]
    later: Later,
    does: Vec<Deed>,
}

/// Seconds, or from the first to the second number of them with other luck in every run.
#[derive(Clone, Copy, Deserialize)]
#[serde(untagged)]
enum Later {
    Always(f32),
    Between(f32, f32),
}

impl Default for Later {
    fn default() -> Self {
        Self::Always(0.0)
    }
}

impl Later {
    /// The shortest time, and how much longer it can take.
    fn least_and_more(self) -> (Duration, Duration) {
        let seconds = |it: f32| Duration::from_secs_f32(it.max(0.0));
        match self {
            Self::Always(time) => (seconds(time), Duration::ZERO),
            Self::Between(least, most) => (seconds(least), seconds(most - least)),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Need {
    Passed(f32),
    Step(String),
    /// So many allies have come along because the player asked them.
    Joined(usize),
    /// This one has, and is alive.
    IsWith(String),
    Dead(String),
    Below {
        who: String,
        health: f32,
    },
    Near {
        at: Place,
        within: f32,
    },
    There {
        who: String,
        at: Place,
        within: f32,
    },
    Gone(String),
    Clear {
        at: Place,
        within: f32,
    },
    TalkedTo(String),
    /// One of the people or allies has used this skill to the end since a step last told it to.
    HasUsed {
        who: String,
        skill: String,
    },
    /// The player has had this thing in the hands.
    Taken(String),
    Any(Vec<Need>),
}

/// Those who are there from the beginning, and what happens then.
pub(super) struct Everybody {
    pub foes: Vec<Foe>,
    pub allies: Vec<MapAlly>,
    pub people: Vec<Npc>,
    pub mission: Mission,
}

impl File {
    /// All whom nobody fights, also those who come with a team.
    fn everybody(&self) -> impl Iterator<Item = &Person> {
        let with_teams = self.teams.iter().flat_map(|it| &it.people);
        self.people.iter().chain(with_teams)
    }

    /// Who has which skills that only steps let them use.
    fn for_steps(&self) -> impl Iterator<Item = (&str, &[String])> {
        let people = self.everybody().map(|it| (&*it.name, &*it.skills));
        let allies = self.allies.iter();
        people.chain(allies.map(|it| (&*it.name, &*it.for_steps)))
    }
}

/// The skills of the people, by their names in the wiki.
type Skills = BTreeMap<String, SkillId>;

fn skill_in(skills: &Skills, name: &str) -> SkillId {
    // The names were checked before
    skills.get(name).copied().unwrap_or(SkillId(0))
}

impl Need {
    fn read(&self, skills: &Skills) -> If {
        match self {
            Self::Passed(time) => If::Passed(Duration::from_secs_f32(*time)),
            Self::Step(name) => If::Happened(name.clone()),
            Self::Joined(count) => If::Joined(*count),
            Self::IsWith(name) => If::IsWith(name.clone()),
            Self::Dead(name) => If::Dead(name.clone()),
            Self::Below { who, health } => If::Below(who.clone(), *health),
            Self::Near { at, within } => If::Near(at.at(), *within),
            Self::There { who, at, within } => If::There(who.clone(), at.at(), *within),
            Self::Gone(name) => If::Gone(name.clone()),
            Self::Clear { at, within } => If::Clear(at.at(), *within),
            Self::TalkedTo(name) => If::TalkedTo(name.clone()),
            Self::HasUsed { who, skill } => If::HasUsed(who.clone(), skill_in(skills, skill)),
            Self::Taken(thing) => If::Taken(thing.clone()),
            Self::Any(all) => If::Any(all.iter().map(|it| it.read(skills)).collect()),
        }
    }

    /// Itself, or everything that it is made of.
    fn parts(&self) -> Vec<&Self> {
        match self {
            Self::Any(all) => all.iter().flat_map(Self::parts).collect(),
            one => vec![one],
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Deed {
    AddGoal(String),
    ReachGoal(String),
    Open(u32),
    Close(u32),
    Come(String),
    Refill {
        team: String,
        every: f32,
        most: usize,
    },
    EndRefill(String),
    ComeAgain {
        team: String,
        every: f32,
        #[serde(default)]
        way: Vec<Place>,
        /// In hard mode.
        #[serde(default)]
        speed: Option<f32>,
    },
    /// By the number of its effect.
    EndGround(u32),
    /// It is not there from the beginning, but from now on.
    BeginGround(u32),
    /// The player can pick up a thing from now on.
    Free(String),
    Fly {
        who: String,
        way: Vec<Place>,
        /// In hard mode.
        speed: f32,
    },
    Walk {
        who: String,
        way: Vec<Place>,
        /// Only for foes, in hard mode.
        #[serde(default)]
        speed: Option<f32>,
        #[serde(default)]
        wanders: bool,
    },
    Run {
        who: String,
        way: Vec<Place>,
    },
    Wake(String),
    /// One of the people or allies uses a skill, and again if it is interrupted.
    Use {
        who: String,
        skill: String,
    },
    GoAlong(String),
    /// But only while the player carries this thing.
    GoAlongWith {
        who: String,
        thing: String,
    },
    Leave(String),
    Kill(String),
    Turn(String),
    /// Foes are allies from now on.
    Befriend(String),
    Bring(Place),
    /// The spirits and minions of the party stay where they are.
    BringAhead(Place),
    /// They are somewhere else at once, as after a cutscene.
    Put {
        who: String,
        at: Place,
    },
    /// The dead of the party live again, also if all of them are dead.
    RaiseParty,
    Cinematic(f32),
    Win,
    Fail,
}

impl Deed {
    fn read(&self, is_hard: bool, skills: &Skills) -> Do {
        let of_mode = |speed: f32| match is_hard {
            true => speed,
            false => speed * 100.0 / (100 + MOVES_FASTER_IN_HARD_MODE) as f32,
        };
        let all = |way: &[Place]| way.iter().map(|it| it.at()).collect();
        match self {
            Self::AddGoal(goal) => Do::AddGoal(goal.clone()),
            Self::ReachGoal(goal) => Do::ReachGoal(goal.clone()),
            Self::Open(plane) => Do::Open(*plane),
            Self::Close(plane) => Do::Close(*plane),
            Self::Come(team) => Do::Come(team.clone()),
            Self::Refill { team, every, most } => Do::Refill {
                team: team.clone(),
                every: Duration::from_secs_f32(*every),
                most: *most,
            },
            Self::EndRefill(team) => Do::EndRefill(team.clone()),
            Self::ComeAgain {
                team,
                every,
                way,
                speed,
            } => Do::ComeAgain {
                team: team.clone(),
                every: Duration::from_secs_f32(*every),
                way: all(way),
                speed: speed.map_or(SPEED, of_mode),
            },
            Self::EndGround(effect) => Do::EndGround(SkillId(*effect)),
            Self::BeginGround(effect) => Do::BeginGround(SkillId(*effect)),
            Self::Free(thing) => Do::Free(thing.clone()),
            Self::Fly { who, way, speed } => Do::Fly {
                who: who.clone(),
                way: all(way),
                plane: way.last().map_or(0, |it| it.plane()),
                speed: of_mode(*speed),
            },
            Self::Walk {
                who,
                way,
                speed,
                wanders,
            } => Do::Walk {
                who: who.clone(),
                way: all(way),
                speed: speed.map_or(SPEED, of_mode),
                wanders: *wanders,
            },
            Self::Run { who, way } => Do::Run {
                who: who.clone(),
                way: all(way),
            },
            Self::Wake(who) => Do::Wake(who.clone()),
            Self::Use { who, skill } => Do::Use {
                who: who.clone(),
                skill: skill_in(skills, skill),
            },
            Self::GoAlong(who) => Do::GoAlong(who.clone()),
            Self::GoAlongWith { who, thing } => Do::GoAlongWith {
                who: who.clone(),
                thing: thing.clone(),
            },
            Self::Leave(who) => Do::Leave(who.clone()),
            Self::Kill(who) => Do::Kill(who.clone()),
            Self::Turn(who) => Do::Turn(who.clone()),
            Self::Befriend(who) => Do::Befriend(who.clone()),
            Self::Bring(place) | Self::BringAhead(place) => Do::Bring {
                to: place.at(),
                plane: place.plane(),
                keeps_minions: matches!(self, Self::BringAhead(_)),
            },
            Self::Put { who, at } => Do::Put {
                who: who.clone(),
                at: at.at(),
                plane: at.plane(),
            },
            Self::RaiseParty => Do::RaiseParty,
            Self::Cinematic(time) => Do::Cinematic(Duration::from_secs_f32(*time)),
            Self::Win => Do::Win,
            Self::Fail => Do::Fail,
        }
    }
}

/// How a mission is told in the results.
#[derive(Clone)]
pub struct Told {
    pub name: String,
    pub bot: String,
    pub leads_to: MapId,
    rewards: RewardFor,
    clock_starts: Option<String>,
    /// What people and allies only do because a step tells them to, such as opening a door.
    skills_of_people: BTreeSet<String>,
}

/// What the reward goes by.
#[derive(Clone)]
enum RewardFor {
    /// The time has to be below the first one for the master's reward, and below the second one for the expert's.
    Time(Duration, Duration),
    Living(Living),
}

const REWARDS: [&str; 3] = ["Master's reward", "Expert's reward", "Standard reward"];

impl Told {
    pub fn is_of_people(&self, skill: &str) -> bool {
        self.skills_of_people.contains(skill)
    }

    /// `None` if it was not won.
    // https://wiki.guildwars.com/wiki/Mission#Rewards: Factions counts the time, but for a few missions
    pub fn reward(&self, run: &Run) -> Option<&'static str> {
        let time = self.time(run)?;
        let living = run.still_alive.unwrap_or_default();
        let (is_master, is_expert) = match &self.rewards {
            RewardFor::Time(master, expert) => (time < *master, time < *expert),
            RewardFor::Living(all) => (living >= all.master, living >= all.expert),
        };
        let [master, expert, standard] = REWARDS;
        Some(match () {
            () if is_master => master,
            () if is_expert => expert,
            () => standard,
        })
    }

    /// The time that counts for the reward, if the mission was won.
    pub fn time(&self, run: &Run) -> Option<Duration> {
        let is_it = |step: &&(String, Duration)| Some(&step.0) == self.clock_starts.as_ref();
        let began = run.steps.iter().find(is_it).map(|(_, at)| *at);
        let won = run.won?;
        Some(won.saturating_sub(began.unwrap_or_default()))
    }

    /// The goals, and how it ended.
    pub fn result(&self, run: &Run) -> String {
        let goals = run.goals.iter().map(|(goal, reached)| match reached {
            Some(at) => format!("{goal}: {}", minutes(*at)),
            None => format!("{goal}: not reached"),
        });
        let end = match run.won {
            Some(at) => {
                let time = self.time(run).unwrap_or(at);
                let counted = match time == at {
                    true => String::new(),
                    false => format!(" ({} of them count)", minutes(time)),
                };
                let reward = self.reward(run).unwrap_or_default();
                let living = match (&self.rewards, run.still_alive) {
                    (RewardFor::Living(_), Some(living)) => format!(" with {living} alive"),
                    _ => String::new(),
                };
                format!("Won after {}{counted}{living}, {reward}", minutes(at))
            }
            None => match &run.lost {
                Some((at, why)) => format!("Lost after {}, because {why}", minutes(*at)),
                None => "Not won".to_owned(),
            },
        };
        let mut all: Vec<_> = goals.collect();
        all.push(end);
        let steps = run.steps.iter();
        let steps = steps.map(|(step, at)| format!("{step} {}", minutes(*at)));
        let steps: Vec<_> = steps.collect();
        format!(
            "{}. {}. Steps: {}",
            self.name,
            all.join(". "),
            steps.join(", ")
        )
    }

    /// The same for a program. Times are in seconds.
    pub fn numbers(&self, run: &Run) -> Value {
        let goals = run.goals.iter().map(
            |(goal, reached)| json!({ "name": goal, "reached": reached.map(|it| it.as_secs()) }),
        );
        let steps = run.steps.iter();
        let steps = steps.map(|(step, at)| json!({ "name": step, "at": at.as_secs() }));
        json!({
            "won": run.won.map(|it| it.as_secs()),
            "reward": self.reward(run),
            "still_alive": run.still_alive,
            "lost": run.lost.as_ref().map(|(at, why)| json!({ "at": at.as_secs(), "why": why })),
            "goals": goals.collect::<Vec<_>>(),
            "steps": steps.collect::<Vec<_>>(),
        })
    }

    /// Below how many seconds, or with how many that live, which reward is given.
    pub fn rewards(&self) -> Value {
        match &self.rewards {
            RewardFor::Time(master, expert) => json!({
                "master_below": master.as_secs(),
                "expert_below": expert.as_secs(),
            }),
            RewardFor::Living(all) => json!({
                "master_alive": all.master,
                "expert_alive": all.expert,
            }),
        }
    }

    pub fn all(&self, runs: &[Run]) -> String {
        let mut won: Vec<_> = runs.iter().filter_map(|run| run.won).collect();
        won.sort_unstable();
        let mut all = format!(
            "{} was won in {} of {} runs",
            self.name,
            won.len(),
            runs.len()
        );
        if let (Some(first), Some(last)) = (won.first(), won.last()) {
            let middle = won[won.len() / 2];
            let [first, middle, last] = [*first, middle, *last].map(minutes);
            all.push_str(&format!(
                ", after {first} to {last}, in the middle {middle}"
            ));
            for reward in REWARDS {
                let those = runs.iter().filter(|run| self.reward(run) == Some(reward));
                match those.count() {
                    0 => {}
                    count => all.push_str(&format!(", {count} with the {reward}")),
                }
            }
        }
        if let RewardFor::Living(_) = self.rewards {
            let mut living: Vec<_> = runs.iter().filter_map(|run| run.still_alive).collect();
            living.sort_unstable();
            let living: Vec<_> = living.iter().map(usize::to_string).collect();
            all.push_str(&format!(". Alive at the end: {}", living.join(", ")));
        }
        all
    }
}

fn minutes(time: Duration) -> String {
    let seconds = time.as_secs();
    format!("{}:{:02} min", seconds / 60, seconds % 60)
}

/// A mission before a run, with its foes and allies.
pub struct Known {
    file: File,
    pub told: Told,
}

impl Known {
    pub fn map(&self) -> MapId {
        MapId(self.file.map)
    }

    fn new(file: File, rewards: RewardFor) -> Self {
        let skills_of_people = file.for_steps().flat_map(|(_, skills)| skills.to_vec());
        Self {
            told: Told {
                name: file.name.clone(),
                bot: file.bot.clone(),
                leads_to: MapId(file.leads_to),
                rewards,
                clock_starts: file.clock_starts.clone(),
                skills_of_people: skills_of_people.collect(),
            },
            file,
        }
    }

    pub fn start(&self) -> (Position, u32) {
        (self.file.start.at(), self.file.start.plane())
    }

    /// Those of the doors that are closed when the party comes.
    pub fn closed(&self, mut doors: Vec<u32>) -> Vec<u32> {
        doors.retain(|plane| !self.file.open.contains(plane));
        doors
    }

    pub fn bells(&self) -> Vec<Bell> {
        self.file.bells.clone()
    }

    pub fn has_only_teams(&self) -> bool {
        self.file.only_teams
    }

    /// The models of all who come later, each as often as they are in the first line-up of a team.
    pub fn models_of_teams(&self) -> impl Iterator<Item = u32> {
        let foes = self.file.teams.iter().flat_map(|team| &team.foes);
        foes.filter_map(|foe| foe.model)
    }

    /// Whether a recorded foe is not there at first.
    pub fn comes_later(&self, model: u32, at: Position) -> bool {
        self.file.come_later.iter().any(|it| it.has(model, at))
    }

    /// What the steps call a recorded foe together with those around it.
    pub fn group_of(&self, at: Position) -> Option<&str> {
        let mut those = self.file.groups.iter();
        let group = those.find(|it| it.at.at().distance_to(at) <= it.within);
        group.map(|it| it.name.as_str())
    }

    /// The name of a recorded foe, if the mission has another one for it than the recordings.
    pub fn name_of(&self, model: u32, at: Position) -> Option<String> {
        let is_it = |it: &&Special| {
            let within = it.within.unwrap_or(SAME_PLACE);
            let is_near = |place: Place| place.at().distance_to(at) <= within;
            it.model == Some(model) && it.at.is_none_or(is_near)
        };
        let mut those = self.file.foes.iter();
        those.find(is_it).map(|it| it.name.clone())
    }

    /// The group and the stops of those with this name, if the mission says how they patrol or that they are apart from others.
    pub fn patrol(&self, name: &str) -> Option<(u32, Vec<Position>)> {
        let mut those = self.file.foes.iter().enumerate();
        let is_it = |it: &Special| it.name == name && (it.apart || !it.patrol.is_empty());
        let (number, is) = those.find(|(_, it)| is_it(it))?;
        let stops = is.patrol.iter().map(|it| it.at()).collect();
        Some((PATROLS + number as u32, stops))
    }

    fn special(&self, name: &str, foe: Foe) -> Foe {
        let foe = foe.named(name);
        let mut those = self.file.foes.iter();
        let Some(is) = those.find(|it| it.name == name) else {
            return foe;
        };
        let foe = if is.never_dies { foe.never_dies() } else { foe };
        let foe = if is.heeds_nobody {
            foe.heeds_nobody()
        } else {
            foe
        };
        let foe = if is.hears_nobody {
            foe.hears_nobody()
        } else {
            foe
        };
        let foe = if is.without_pet {
            foe.without_pet()
        } else {
            foe
        };
        match () {
            () if is.stands => foe.moves(Moves::Never),
            () if is.keeps_to_its_way => foe.moves(Moves::OnlyItsWay),
            () => foe,
        }
    }
}

/// Every file of the folder can be read, or it says which cannot.
fn files(home: &Path) -> Answer<Vec<File>> {
    let folder = home.join(FOLDER);
    let entries = std::fs::read_dir(&folder).map_err(|it| format!("{FOLDER}: {it}"))?;
    let mut files = Vec::new();
    for entry in entries {
        let path = entry.map_err(|it| it.to_string())?.path();
        if path.extension().is_none_or(|it| it != "json") {
            continue;
        }
        let wrong = |it: &dyn std::fmt::Display| format!("{}: {it}", path.display());
        let text = std::fs::read_to_string(&path).map_err(|it| wrong(&it))?;
        files.push(serde_json::from_str(&text).map_err(|it| wrong(&it))?);
    }
    Ok(files)
}

/// The map of the mission with this name. Some names, such as Unwaking Waters, belong to more than one map.
pub fn named(home: &Path, name: &str) -> Answer<Option<MapId>> {
    let mut files = files(home)?.into_iter();
    let file = files.find(|it| it.name.eq_ignore_ascii_case(name));
    Ok(file.map(|it| MapId(it.map)))
}

/// What happens for a quest, written as the file of a mission without what only a mission has, such as its rewards.
pub fn of_quest(quest: &str, map: MapId, played: &Value) -> Answer<Known> {
    let mut all = json!({
        "map": map.0,
        "name": quest,
        "sources": [],
        "start": [0, 0],
        "leads_to": map.0,
        "master_below": 0,
        "expert_below": 0,
        "levels_of_normal_mode": true,
        "bot": "",
    });
    if let (Some(all), Some(own)) = (all.as_object_mut(), played.as_object()) {
        all.extend(own.clone());
    }
    let file = serde_json::from_value(all).map_err(|it| format!("{quest}: {it}"))?;
    Ok(Known::new(
        file,
        RewardFor::Time(Duration::ZERO, Duration::ZERO),
    ))
}

/// `None` if there is no file about this map.
pub fn of_map(home: &Path, map: MapId, is_hard: bool) -> Answer<Option<Known>> {
    let file = files(home)?.into_iter().find(|it| it.map == map.0);
    file.map(|file| known(file, is_hard)).transpose()
}

pub fn all(home: &Path, is_hard: bool) -> Answer<Vec<Known>> {
    let files = files(home)?.into_iter();
    files.map(|file| known(file, is_hard)).collect()
}

fn known(file: File, is_hard: bool) -> Answer<Known> {
    let seconds = Duration::from_secs;
    let rewards = match (&file.lives, file.master_below, file.expert_below) {
        (Some(living), None, None) => RewardFor::Living(living.clone()),
        (None, Some(master), Some(expert)) => {
            let other = file.in_normal_mode.filter(|_| !is_hard);
            match other {
                Some(it) => RewardFor::Time(seconds(it.master_below), seconds(it.expert_below)),
                None => RewardFor::Time(seconds(master), seconds(expert)),
            }
        }
        _ => {
            let name = &file.name;
            let why = "needs either the times for its rewards, or who has to live for them";
            return Err(format!("the mission {name} {why}"));
        }
    };
    Ok(Known::new(file, rewards))
}

impl Loader<'_> {
    /// Gives the foes and allies of the map their names, takes those away who come later, and puts all that happens together.
    pub(super) fn mission(
        &mut self,
        known: &Known,
        foes: Vec<(Option<String>, Foe)>,
        mut allies: Vec<(String, MapAlly)>,
    ) -> Answer<Everybody> {
        let file = &known.file;
        let is_hard = self.is_hard;
        for ally in file.allies.iter().filter_map(|it| it.known(is_hard)) {
            allies.retain(|(name, _)| *name != ally.name);
            if let Some(is) = self.known_ally(&ally, true)? {
                allies.push((ally.name, is));
            }
        }
        // They have been recorded too, and are not there twice
        allies.retain(|(_, ally)| {
            let mut those = file.infected.iter();
            !those.any(|it| ally.is_near(ModelId(it.model), it.at.at(), SAME_PLACE))
        });
        for (name, ally) in &mut allies {
            let mut those = file.allies.iter();
            let is_it = |it: &&SpecialAlly| {
                let (model, within) = (it.model.map(ModelId), it.within.unwrap_or(SAME_PLACE));
                model.is_some_and(|model| {
                    ally.is_a(model) && it.at.is_none_or(|at| ally.is_near(model, at.at(), within))
                })
            };
            if let Some(is) = those.find(is_it) {
                name.clone_from(&is.name);
            }
        }
        let mut mission = Mission::new().leads_to(known.told.leads_to);
        if let Some(asked) = &file.joining {
            mission = mission.joining(asked.read());
        }
        if let Some((far, near)) = file.allies_follow {
            mission = mission.allies_follow(far, near);
        }
        if let Some(living) = &file.lives {
            mission = mission.counts(living.who.iter().cloned());
        }
        let camps = self.camps_of_teams(file)?;
        let mut names: BTreeSet<String> = foes.iter().filter_map(|(it, _)| it.clone()).collect();
        names.extend(allies.iter().map(|(name, _)| name.clone()));
        names.extend(file.people.iter().map(|it| it.name.clone()));
        let mut foes_there = Vec::new();
        for (name, foe) in foes {
            let Some(name) = name else {
                foes_there.push(foe);
                continue;
            };
            let foe = known.special(&name, foe);
            match file.teams.iter().find(|it| it.recorded.contains(&name)) {
                Some(team) => mission = mission.foe(&team.name, foe),
                None => foes_there.push(foe),
            }
        }
        for thing in &file.things {
            mission = mission.thing(thing.at.at(), thing.at.plane(), thing.read());
        }
        let mut skills = Skills::new();
        let mut there = Vec::new();
        for (name, ally) in allies {
            let ally = ally.named(&name);
            let mut those = file.allies.iter();
            let ally = match those.find(|it| it.name == name) {
                Some(is) if is.only_talks => continue,
                Some(is) => {
                    let ally = if is.waits { ally.stays() } else { ally };
                    let ally = if is.goes_along {
                        ally.goes_along()
                    } else {
                        ally
                    };
                    let ally = is.speed.into_iter().fold(ally, MapAlly::speed);
                    let health = match is_hard {
                        true => is.health_in_hard_mode,
                        false => is.health,
                    };
                    let mut ally = health.into_iter().fold(ally, MapAlly::health);
                    if let Some(it) = &is.returns {
                        let after = Duration::from_secs_f32(it.after);
                        ally = ally.returns(after, it.while_lives.as_deref());
                    }
                    if is.minds_player {
                        ally = ally.minds_player();
                    }
                    if is.never_fights {
                        ally = ally.does_not_fight();
                    }
                    if is.shoots_at_smoke {
                        ally = ally.shoots_at_smoke(self.at_smoke()?);
                    }
                    if let Some(gift) = &is.gives {
                        let stuff = Stuff::new(ModelId(gift.model)).named(&gift.name);
                        mission = mission.gives(&name, gift.is.make(stuff), gift.most);
                    }
                    if let Some(speed) = is.follows_hurt {
                        ally = ally.does_not_fight().follows_hurt(speed);
                    }
                    for name in &is.only_for_itself {
                        ally = ally.only_for_itself(self.skill_called(name)?);
                    }
                    for name in &is.never_uses {
                        ally = ally.never_uses(self.skill_called(name)?);
                    }
                    for name in &is.for_steps {
                        ally = ally.has_for_steps(self.for_step(name, &mut skills)?);
                    }
                    ally
                }
                None => ally,
            };
            match file.teams.iter().find(|it| it.allies.contains(&name)) {
                Some(team) => mission = mission.ally(&team.name, ally),
                None => there.push(ally),
            }
        }
        let map = MapId(file.map);
        for infected in &file.infected {
            if let Some(ally) = self.known_ally(&infected.known(), false)? {
                let risen = self.risen(known, map, &infected.rises_as, infected.at)?;
                let level = (infected.level, !file.levels_of_normal_mode);
                let hostile = self.foe(map, infected.model, level, infected.at.at())?;
                let hostile = hostile.named(&infected.name).rises_as(risen.clone());
                let ally = ally.named(&infected.name).rises_as(risen);
                there.push(ally.turns_into(hostile));
            }
            names.insert(infected.name.clone());
            names.extend(infected.rises_as.name.clone());
        }
        for (number, team) in file.teams.iter().enumerate() {
            for (line_up, members) in [&team.foes].into_iter().chain(&team.or).enumerate() {
                if line_up > 0 {
                    mission = mission.or(&team.name);
                }
                for (place, member) in members.iter().enumerate() {
                    let at = member.at.at();
                    let level = (member.level, !file.levels_of_normal_mode);
                    let foe = match (member.model, &member.kind) {
                        (Some(model), None) => Some(self.foe(map, model, level, at)?),
                        (None, Some(kind)) => self.other(map, kind, level, at)?,
                        _ => None,
                    };
                    let foe = foe.ok_or_else(|| {
                        format!("somebody of the team {:?} is nobody known", team.name)
                    })?;
                    let foe = foe.plane(member.at.plane());
                    let number = number as u32;
                    let foe = match team.alone {
                        true => foe
                            .in_group(ALONE + number * MEMBERS + place as u32)
                            .alone(),
                        false => foe.in_group(TEAMS + number),
                    };
                    let foe = match team.returns {
                        Some(it) => foe.returns(Duration::from_secs_f32(it.after), it.within),
                        None => foe,
                    };
                    let foe = match member.model.and_then(|it| camps.get(&it)) {
                        Some(camp) => foe.camp(camp.number, camp.fights.iter().copied()),
                        None => foe,
                    };
                    let own_name = member.model.and_then(|it| self.name_of(it));
                    let own_name = own_name.or_else(|| member.kind.clone());
                    let name = member.name.clone().or(own_name);
                    names.extend(name.clone());
                    let mut foe = known.special(name.as_deref().unwrap_or_default(), foe);
                    if let Some(risen) = &member.rises_as {
                        foe = foe.rises_as(self.risen(known, map, risen, member.at)?);
                        names.extend(risen.name.clone());
                    }
                    let speed = member.model.map(|it| self.speed_on_patrol(it, false));
                    let speed = speed.unwrap_or(PATROL_SPEED);
                    let to = member.goes_to.map(Place::at);
                    mission = mission.foe(&team.name, foe.patrols(speed, to));
                }
            }
        }
        // What they do is up to the steps, so it is not missing
        let of_people = known.told.skills_of_people.iter();
        of_people.for_each(|name| drop(self.missing.remove(name)));
        let people = file.people.iter();
        let people = people.map(|it| self.person(it, &mut skills));
        let people = people.collect::<Answer<_>>()?;
        for team in &file.teams {
            for person in &team.people {
                names.insert(person.name.clone());
                mission = mission.person(&team.name, self.person(person, &mut skills)?);
            }
        }
        for teams in &file.never_the_same {
            mission = mission.unlike(teams.iter().cloned());
        }
        for step in &file.steps {
            let (least, more) = step.later.least_and_more();
            let new = Step::new(&step.name).later(least).up_to_more(more);
            let needs = step.needs.iter().map(|it| it.read(&skills));
            let new = needs.fold(new, Step::needs);
            let new = step.unless.iter().fold(new, |new, it| new.unless(it));
            let does = step.does.iter().map(|it| it.read(is_hard, &skills));
            mission = mission.step(does.fold(new, Step::does));
        }
        check(file, &mut names)?;
        Ok(Everybody {
            foes: foes_there,
            allies: there,
            people,
            mission,
        })
    }

    /// By model, which foes of the teams fight each other. Nobody if the mission does not say that they do.
    fn camps_of_teams(&self, file: &File) -> Answer<BTreeMap<u32, Camp>> {
        if !file.teams_have_rivals {
            return Ok(BTreeMap::new());
        }
        let line_ups = file.teams.iter();
        let line_ups = line_ups.flat_map(|team| [&team.foes].into_iter().chain(&team.or));
        let models = line_ups.flatten().filter_map(|it| it.model);
        self.camps(MapId(file.map), &models.collect())
    }

    /// Adds what it can use to the skills.
    fn person(&self, is: &Person, skills: &mut Skills) -> Answer<Npc> {
        let at = is.at.at();
        let person = Npc::at(at.x, at.y).model(ModelId(is.model));
        let person = person.name(&is.name).plane(is.at.plane());
        let mut person = is.speed.into_iter().fold(person, Npc::speed);
        for name in &is.skills {
            person = person.skill(self.for_step(name, skills)?);
        }
        Ok(person)
    }

    /// A skill that does nothing by itself, because all that comes of it is up to the steps.
    fn for_step(&self, name: &str, skills: &mut Skills) -> Answer<SimSkill> {
        let id = self.skill_called(name)?;
        let skill = SimSkill::real(id, 0, Effect::Nothing);
        let skill = skill.ok_or_else(|| format!("nobody knows how long {name:?} takes"))?;
        skills.insert(name.to_owned(), id);
        Ok(skill)
    }

    /// The attack of the siege turtles of Gyala Hatchery.
    // https://wiki.guildwars.com/wiki/Siege_Turtle_Attack_(Gyala_Hatchery)
    fn at_smoke(&self) -> Answer<SimSkill> {
        let id = creature_skills::TURTLES_OF_GYALA;
        let known = world::skills_by_id(self.home, &[id])?;
        let read = (known.first()).and_then(|it| effects::read(id, it, |_| 0, 0.0));
        let read = read.ok_or("the database does not have the attack of siege turtles")?;
        Ok(read.skill)
    }

    fn skill_called(&self, name: &str) -> Answer<SkillId> {
        let known = world::skills_by_name(self.home, name)?;
        let id = known.iter().find_map(super::id_of);
        let id = id.ok_or_else(|| format!("nobody knows the skill {name:?}"))?;
        Ok(SkillId(id))
    }

    // https://wiki.guildwars.com/wiki/Vizunah_Square: "On dying, they will spawn an Afflicted creature"
    fn risen(&mut self, known: &Known, map: MapId, is: &Risen, at: Place) -> Answer<Foe> {
        let is_hard = !known.file.levels_of_normal_mode;
        let foe = self.foe(map, is.model, (is.level, is_hard), at.at())?;
        let name = is.name.clone().or_else(|| self.name_of(is.model));
        let foe = known.special(name.as_deref().unwrap_or_default(), foe);
        Ok(match is.only_flees {
            true => foe.flees_below(ALWAYS),
            false => foe,
        })
    }
}

/// A name that nobody has would never be noticed: the step would wait for ever. `names` are those of all foes and allies.
fn check(file: &File, names: &mut BTreeSet<String>) -> Answer<()> {
    let wrong = |what: &str, name: &str| {
        let mission = &file.name;
        Err(format!("the mission {mission} has no {what} {name:?}"))
    };
    let foes = file.foes.iter().map(|it| &it.name);
    let allies = file.allies.iter().map(|it| &it.name);
    let with_teams = file.teams.iter();
    let with_teams = with_teams.flat_map(|it| it.allies.iter().chain(&it.recorded));
    let asked: Vec<_> = file.joining.iter().flat_map(|it| &it.who).collect();
    let counted = file.lives.iter().flat_map(|it| &it.who);
    let revives = file.allies.iter().filter_map(|it| it.returns.as_ref());
    let counted = counted.chain(revives.filter_map(|it| it.while_lives.as_ref()));
    let asked_or_counted = asked.iter().copied().chain(counted);
    for name in foes.chain(allies).chain(with_teams).chain(asked_or_counted) {
        if !names.contains(name) {
            return wrong("foe or ally", name);
        }
    }
    for name in file.never_the_same.iter().flatten() {
        if !file.teams.iter().any(|it| it.name == *name) {
            return wrong("team", name);
        }
    }
    names.extend(file.groups.iter().map(|it| it.name.clone()));
    let teams: BTreeSet<&str> = file.teams.iter().map(|it| &*it.name).collect();
    names.extend(teams.iter().map(|it| (*it).to_owned()));
    let steps: BTreeSet<&str> = file.steps.iter().map(|it| &*it.name).collect();
    let does = || file.steps.iter().flat_map(|it| &it.does);
    let goals: BTreeSet<&str> = does()
        .filter_map(|it| match it {
            Deed::AddGoal(goal) => Some(&**goal),
            _ => None,
        })
        .collect();
    let has_skill = |who: &str, skill: &String| {
        let mut all = file.for_steps();
        all.any(|(name, skills)| name == who && skills.contains(skill))
    };
    let has_thing = |name: &String| {
        let gifts = file.allies.iter().filter_map(|it| it.gives.as_ref());
        let mut things = file.things.iter().map(|it| &it.name);
        things.any(|it| it == name) || gifts.into_iter().any(|it| it.name == *name)
    };
    let needs = file.steps.iter().flat_map(|it| &it.needs);
    for need in needs.flat_map(Need::parts) {
        match need {
            Need::Step(name) if !steps.contains(&**name) => return wrong("step", name),
            Need::Dead(who)
            | Need::Gone(who)
            | Need::TalkedTo(who)
            | Need::Below { who, .. }
            | Need::There { who, .. }
                if !names.contains(who) =>
            {
                return wrong("foe or ally", who);
            }
            Need::HasUsed { who, skill } if !has_skill(who, skill) => {
                return wrong("person or ally with the skill for its steps", skill);
            }
            Need::Taken(thing) if !has_thing(thing) => return wrong("thing", thing),
            Need::IsWith(who) if !asked.contains(&who) => {
                return wrong("ally whom the player can ask", who);
            }
            _ => {}
        }
    }
    let unless = file.steps.iter().filter_map(|it| it.unless.as_ref());
    for name in unless.chain(&file.clock_starts) {
        if !steps.contains(&**name) {
            return wrong("step", name);
        }
    }
    let is_mixed = |it: &&Team| {
        let has_more = !it.allies.is_empty() || !it.recorded.is_empty() || !it.people.is_empty();
        has_more && !it.or.is_empty()
    };
    if let Some(team) = file.teams.iter().find(is_mixed) {
        return wrong("other line-up of the others in", &team.name);
    }
    for bell in &file.bells {
        if !teams.contains(&*bell.calls) {
            return wrong("team", &bell.calls);
        }
    }
    for does in does() {
        match does {
            Deed::Come(team)
            | Deed::Refill { team, .. }
            | Deed::ComeAgain { team, .. }
            | Deed::EndRefill(team)
                if !teams.contains(&**team) =>
            {
                return wrong("team", team);
            }
            Deed::Fly { who, .. }
            | Deed::Walk { who, .. }
            | Deed::Run { who, .. }
            | Deed::Put { who, .. }
            | Deed::Wake(who)
            | Deed::GoAlong(who)
            | Deed::GoAlongWith { who, .. }
            | Deed::Leave(who)
            | Deed::Kill(who)
            | Deed::Turn(who)
            | Deed::Befriend(who)
                if !names.contains(who) =>
            {
                return wrong("foe or ally", who);
            }
            Deed::Free(thing) | Deed::GoAlongWith { thing, .. } if !has_thing(thing) => {
                return wrong("thing", thing);
            }
            Deed::Use { who, skill } if !has_skill(who, skill) => {
                return wrong("person or ally with the skill for its steps", skill);
            }
            Deed::ReachGoal(goal) if !goals.contains(&**goal) => return wrong("goal", goal),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::time::SystemTime;

    use gw_json::format::Play;
    use gw_json::{Content, read_file};

    use super::*;

    fn home() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// With the foes and allies of the database, so every name in the files is somebody's.
    #[test]
    fn every_mission_can_be_loaded_and_has_its_bot() {
        let home = home();
        let mut loader = Loader::new(&home).unwrap();
        let files = files(&home).unwrap();
        assert!(files.len() >= 3);
        for file in files {
            let place = loader.map(MapId(file.map), None);
            let place = place.unwrap_or_else(|error| panic!("{}: {error}", file.name));
            let (told, _) = place.mission.unwrap();
            assert_eq!(told.name, file.name);
            let bot = read_file(&home.join(&file.bot), SystemTime::now()).unwrap();
            let Content::Bot(bot) = bot.content else {
                panic!("{} is no bot", file.bot);
            };
            let Play::Actions(actions) = bot.play else {
                panic!("{} has no actions", file.bot);
            };
            let mut leads_to = actions.iter().filter_map(|it| it.kind.leads_to());
            assert_eq!(leads_to.next_back(), Some(told.leads_to), "{}", file.name);
        }
    }

    #[test]
    fn those_who_patrol_apart_are_groups_of_their_own() {
        let cho = of_map(&home(), MapId(214), true).unwrap().unwrap();
        let of = |x, y| {
            let name = cho.name_of(3825, Position::new(x, y)).unwrap();
            cho.patrol(&name).unwrap()
        };
        let (first, stops) = of(-1_386.0, -3_139.0);
        assert_eq!(of(-1_303.0, -2_727.0).0, first);
        assert_eq!(stops.len(), 3);
        assert_ne!(of(-1_515.0, -2_789.0).0, first);
        assert_eq!(cho.patrol("the guards in the garden"), None);
    }

    /// In the recording those on the other bridges of the last room stood there until the end of the fight.
    #[test]
    fn those_who_stand_apart_are_groups_of_their_own() {
        let temple = of_map(&home(), MapId(217), true).unwrap().unwrap();
        let of = |x, y| {
            let name = temple.name_of(4221, Position::new(x, y)).unwrap();
            temple.patrol(&name).unwrap()
        };
        let (east, stops) = of(5_131.0, -9_344.0);
        assert_eq!(stops, []);
        assert_eq!(of(5_137.0, -9_707.0).0, east);
        assert_ne!(of(3_044.0, -11_856.0).0, east);
        assert_ne!(of(2_997.0, -7_250.0).0, east);
    }

    #[test]
    fn a_name_that_nobody_has_is_a_mistake() {
        let read = |steps: &str| {
            let text = format!(
                r#"{{"map": 1, "name": "Test", "sources": [], "start": [0, 0], "leads_to": 2,
                "master_below": 1, "expert_below": 2, "bot": "", "teams": [{{"name": "first"}}, {{"name": "soul",
                    "people": [{{"name": "Kitah", "model": 3258, "at": [0, 0], "skills": ["Passage"]}}]}}],
                "groups": [{{"name": "guards", "at": [0, 0], "within": 350}}],
                "allies": [{{"name": "Danika", "for_steps": ["Blood"]}}],
                "things": [{{"name": "the urn", "model": 6104, "at": [0, 0], "is": "urn"}}],
                "joining": {{"who": ["Danika"], "most": 1, "asks": [132, "Come?"], "says": "Shall I?",
                    "accepts": [133, "Accept"], "declines": [134, "Decline"]}},
                "steps": [{{"name": "begins", "does": [{{"add_goal": "Win"}}]}}, {steps}]}}"#
            );
            let file: File = serde_json::from_str(&text).unwrap();
            check(
                &file,
                &mut BTreeSet::from(["Shiro", "Danika", "Kitah"].map(str::to_owned)),
            )
        };
        let right = r#"{"name": "all", "needs": [{"step": "begins"}, {"dead": "Shiro"}, {"dead": "first"}],
            "does": [{"come": "first"}, {"reach_goal": "Win"}, "win"]}"#;
        assert_eq!(read(right), Ok(()));
        let right = r#"{"name": "all", "needs": [{"joined": 1}, {"is_with": "Danika"}, {"dead": "guards"}],
            "does": [{"come_again": {"team": "first", "every": 20}}, {"end_ground": 1105},
                {"walk": {"who": "guards", "way": [[1, 2]], "speed": 383, "wanders": true}},
                {"kill": "Danika"}, {"end_refill": "first"}]}"#;
        assert_eq!(read(right), Ok(()));
        let right = r#"{"name": "all", "does": [{"befriend": "soul"}]}"#;
        assert_eq!(read(right), Ok(()));
        let right = r#"{"name": "all", "needs": [{"has_used": {"who": "Kitah", "skill": "Passage"}}],
            "does": [{"use": {"who": "Kitah", "skill": "Passage"}}, {"come": "soul"}]}"#;
        assert_eq!(read(right), Ok(()));
        let right = r#"{"name": "all", "needs": [{"has_used": {"who": "Danika", "skill": "Blood"}}, {"taken": "the urn"}],
            "does": [{"free": "the urn"}, {"go_along_with": {"who": "Danika", "thing": "the urn"}}, {"begin_ground": 1103},
                {"use": {"who": "Danika", "skill": "Blood"}}]}"#;
        assert_eq!(read(right), Ok(()));
        for (wrong, missing) in [
            // Danika cannot do what Kitah can
            (
                r#"{"name": "a", "does": [{"use": {"who": "Danika", "skill": "Passage"}}]}"#,
                "Passage",
            ),
            (
                r#"{"name": "a", "needs": [{"taken": "the vase"}], "does": []}"#,
                "vase",
            ),
            (
                r#"{"name": "a", "does": [{"go_along_with": {"who": "Danika", "thing": "the vase"}}]}"#,
                "vase",
            ),
            // Shiro does not have it, and nobody has the other one
            (
                r#"{"name": "a", "does": [{"use": {"who": "Shiro", "skill": "Passage"}}]}"#,
                "Passage",
            ),
            (
                r#"{"name": "a", "needs": [{"has_used": {"who": "Kitah", "skill": "Way"}}], "does": []}"#,
                "Way",
            ),
            (
                r#"{"name": "a", "needs": [{"step": "began"}], "does": []}"#,
                "began",
            ),
            (
                r#"{"name": "a", "needs": [{"dead": "Shirro"}], "does": []}"#,
                "Shirro",
            ),
            (r#"{"name": "a", "unless": "began", "does": []}"#, "began"),
            // The player cannot ask him to come along
            (
                r#"{"name": "a", "needs": [{"is_with": "Shiro"}], "does": []}"#,
                "Shiro",
            ),
            (
                r#"{"name": "a", "does": [{"come_again": {"team": "third", "every": 20}}]}"#,
                "third",
            ),
            (r#"{"name": "a", "does": [{"come": "second"}]}"#, "second"),
            (r#"{"name": "a", "does": [{"go_along": "Togo"}]}"#, "Togo"),
            (r#"{"name": "a", "does": [{"kill": "peasant"}]}"#, "peasant"),
            (r#"{"name": "a", "does": [{"wake": "guard"}]}"#, "guard"),
            (r#"{"name": "a", "does": [{"befriend": "Luxon"}]}"#, "Luxon"),
            (
                r#"{"name": "a", "needs": [{"talked_to": "Cho"}], "does": []}"#,
                "Cho",
            ),
            (r#"{"name": "a", "does": [{"reach_goal": "Lose"}]}"#, "Lose"),
            (
                r#"{"name": "a", "needs": [{"any": [{"dead": "Shiro"}, {"dead": "Kam"}]}], "does": []}"#,
                "Kam",
            ),
        ] {
            let error = read(wrong).unwrap_err();
            assert!(error.contains(missing), "{error}");
        }
    }

    #[test]
    fn a_step_says_when_it_happens_at_the_earliest_and_at_the_latest() {
        let read = |later: &str| {
            let text = format!(r#"{{"name": "wave", {later} "does": []}}"#);
            let step: FileStep = serde_json::from_str(&text).unwrap();
            let (least, more) = step.later.least_and_more();
            (least.as_secs_f32(), more.as_secs_f32())
        };
        assert_eq!(read(""), (0.0, 0.0));
        assert_eq!(read(r#""later": 38,"#), (38.0, 0.0));
        assert_eq!(read(r#""later": [98, 121],"#), (98.0, 23.0));
    }

    /// Nobody could ever get the reward for somebody who is not there
    #[test]
    fn whoever_has_to_live_for_a_reward_has_to_be_there() {
        let read = |who: &str, tree: &str| {
            let text = format!(
                r#"{{"map": 1, "name": "Test", "sources": [], "start": [0, 0], "leads_to": 2, "bot": "", "steps": [],
                "lives": {{"who": ["{who}"], "master": 2, "expert": 1}},
                "allies": [{{"name": "Klaus", "returns": {{"after": 5, "while_lives": "{tree}"}}}}]}}"#
            );
            let file: File = serde_json::from_str(&text).unwrap();
            let names = ["Klaus", "singer"].map(str::to_owned);
            check(&file, &mut BTreeSet::from(names))
        };
        assert_eq!(read("singer", "singer"), Ok(()));
        assert!(read("singers", "singer").unwrap_err().contains("singers"));
        assert!(read("singer", "tree").unwrap_err().contains("tree"));
    }

    /// https://wiki.guildwars.com/wiki/Imperial_Sanctum: 3 and 6 minutes in hard mode, 2:30 and 5 in normal mode.
    /// https://wiki.guildwars.com/wiki/Zen_Daijun: 20 and 25 minutes in both
    /// The outposts are 297 and 298, and the mission itself is 204
    #[test]
    fn a_mission_is_found_by_the_name_that_players_know() {
        let map = |name| named(&home(), name).unwrap();
        assert_eq!(map("unwaking waters"), Some(MapId(204)));
        assert_eq!(map("Wajjun Bazaar"), None);
    }

    #[test]
    fn the_reward_depends_on_the_time_and_the_mode() {
        let rewards = |map, is_hard, times: [u64; 3]| {
            let known = of_map(&home(), MapId(map), is_hard).unwrap().unwrap();
            times.map(|seconds| {
                let won = Some(Duration::from_secs(seconds));
                let run = Run {
                    won,
                    ..Run::default()
                };
                known.told.reward(&run).unwrap()
            })
        };
        let all = ["Master's reward", "Expert's reward", "Standard reward"];
        assert_eq!(rewards(226, true, [179, 181, 361]), all);
        assert_eq!(rewards(226, false, [149, 151, 301]), all);
        assert_eq!(rewards(213, false, [1_199, 1_201, 1_501]), all);
    }

    /// https://wiki.guildwars.com/wiki/Eternal_Grove: 12 Tree Singers for the master's reward and 6 for the expert's, whatever the time
    #[test]
    fn the_reward_can_depend_on_how_many_live() {
        let told = Told {
            name: "The Eternal Grove".into(),
            bot: String::new(),
            leads_to: MapId(130),
            rewards: RewardFor::Living(Living {
                who: vec!["singer".into()],
                master: 12,
                expert: 6,
            }),
            clock_starts: None,
            skills_of_people: BTreeSet::new(),
        };
        let run = |minutes: u64, still_alive| Run {
            won: Some(Duration::from_secs(60 * minutes)),
            still_alive: Some(still_alive),
            ..Run::default()
        };
        let runs = [run(90, 12), run(1, 11), run(1, 6), run(1, 5)];
        let [master, expert, standard] = REWARDS;
        let rewards: Vec<_> = runs.iter().filter_map(|run| told.reward(run)).collect();
        assert_eq!(rewards, [master, expert, expert, standard]);
        let lost = Run {
            still_alive: Some(12),
            ..Run::default()
        };
        assert_eq!(told.reward(&lost), None);
        let all = told.all(&runs);
        assert!(all.contains("2 with the Expert's reward"), "{all}");
    }

    /// https://wiki.guildwars.com/wiki/Raisu_Palace: the time only begins once the leader has chosen two allies and has walked through the
    /// gate that opens then. In other missions it begins at once
    #[test]
    fn the_time_for_the_reward_can_begin_with_a_step() {
        let seconds = Duration::from_secs;
        let run = Run {
            won: Some(seconds(700)),
            steps: vec![
                ("the first gate opens".to_owned(), seconds(20)),
                ("through the first gate".to_owned(), seconds(30)),
            ],
            ..Run::default()
        };
        let counted = |map| {
            let known = of_map(&home(), MapId(map), true).unwrap().unwrap();
            known.told.time(&run)
        };
        assert_eq!(counted(225), Some(seconds(670)));
        assert_eq!(counted(213), Some(seconds(700)));
    }
}
