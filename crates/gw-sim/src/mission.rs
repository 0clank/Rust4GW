//! What a mission does by itself: its goals, gates and foes that come later, and how it is won or lost.
//!
//! A mission is a list of [`Step`]s. Each happens once, as soon as everything it waits for is true at the same moment.
// https://wiki.guildwars.com/wiki/Mission

use std::sync::Arc;
use std::time::Duration;

use gw_core::{DialogId, MapId, Position, SkillId};

use crate::scenario::{Foe, MapAlly, Npc};
use crate::stuff::Stuff;

/// What a step waits for. Somebody is called by the own name, or by that of the team it came with.
#[derive(Clone, Debug, PartialEq)]
pub enum If {
    /// The party has been on the map for so long.
    Passed(Duration),
    /// This step has happened.
    Happened(String),
    /// So many allies have come along because the player asked them, see [`Joining`].
    Joined(usize),
    /// This one has, and is alive.
    IsWith(String),
    /// All of them have been there and are dead or gone.
    Dead(String),
    /// One of them has at most this part of its health left.
    Below(String, f32),
    /// Somebody of the party is alive and this close to a place.
    Near(Position, f32),
    /// One of them is alive and this close to a place.
    There(String, Position, f32),
    /// None of them is alive. They need not have come.
    Gone(String),
    /// No foe is alive this close to a place.
    Clear(Position, f32),
    /// The player has talked to this person.
    TalkedTo(String),
    /// One of them has used this skill since a step last told it to, and nothing has stopped it.
    HasUsed(String, SkillId),
    /// The player has had this thing in the hands, see [`Mission::thing`].
    Taken(String),
    /// At least one of these is true.
    Any(Vec<If>),
}

impl If {
    /// Itself, or everything that it is made of.
    pub(crate) fn parts(&self) -> Vec<&Self> {
        match self {
            Self::Any(all) => all.iter().flat_map(Self::parts).collect(),
            one => vec![one],
        }
    }
}

/// What happens then.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// The party gets a goal.
    AddGoal(String),
    /// And has reached it.
    ReachGoal(String),
    /// A door of the ground, by its plane.
    Open(u32),
    Close(u32),
    /// A team comes to the map.
    Come(String),
    /// Every so often so many of a team come that it has this many again.
    Refill {
        team: String,
        every: Duration,
        most: usize,
    },
    /// The whole team comes now and every so often again, however many of it are left. If there is a way, foes run it with this speed as
    /// soon as they are there, and fight whomever they meet.
    ComeAgain {
        team: String,
        every: Duration,
        way: Vec<Position>,
        speed: f32,
    },
    /// No more of them come.
    EndRefill(String),
    /// From now on the ground does not do this any more.
    EndGround(SkillId),
    /// It only does this from now on, and not from the beginning.
    BeginGround(SkillId),
    /// The player can pick up this thing from now on, see [`Mission::thing`]. Before that nothing happens when it tries to.
    Free(String),
    /// It flies straight from place to place with this speed, over walls and gates, and does nothing else meanwhile. Then it is on this
    /// plane.
    Fly {
        who: String,
        way: Vec<Position>,
        plane: u32,
        speed: f32,
    },
    /// They walk from place to place, and fight whomever they meet. They stay at the last one. Foes set out with this speed, and
    /// allies and people always have their own.
    Walk {
        who: String,
        way: Vec<Position>,
        speed: f32,
        /// Foes wander about at the last place, and do not stand there.
        wanders: bool,
    },
    /// An ally does the same, but fights nobody on the way.
    Run {
        who: String,
        way: Vec<Position>,
    },
    /// Foes with [`Foe::heeds_nobody`] notice others from now on.
    Wake(String),
    /// Somebody uses one of the own skills on itself, such as a person who opens a door: see [`Npc::skill`] and [`If::HasUsed`]. An ally
    /// who is interrupted does it again.
    Use {
        who: String,
        skill: SkillId,
    },
    /// An ally goes along with the party from now on.
    GoAlong(String),
    /// From now on an ally goes along with the player only while this one carries the thing. Otherwise it stays where it is.
    GoAlongWith {
        who: String,
        thing: String,
    },
    /// They are gone, without having died.
    Leave(String),
    /// They die where they are.
    Kill(String),
    /// Allies are foes from now on: those with [`crate::MapAlly::turns_into`].
    Turn(String),
    /// Foes are allies from now on, and stay where they are. They keep their health.
    Befriend(String),
    /// The whole party and those who go along with it are somewhere else at once. Its spirits and minions stay where they are, and the
    /// minions come after it, or they are gone.
    Bring {
        to: Position,
        plane: u32,
        keeps_minions: bool,
    },
    /// They are somewhere else at once, as after a cutscene, and stay there.
    Put {
        who: String,
        at: Position,
        plane: u32,
    },
    /// The dead of the party stand up where they are, also if all of them are dead.
    RaiseParty,
    Cinematic(Duration),
    Win,
    Fail,
}

/// Something that happens once.
#[derive(Clone, Debug)]
pub struct Step {
    pub(crate) name: String,
    pub(crate) needs: Vec<If>,
    pub(crate) unless: Option<String>,
    pub(crate) later: Duration,
    pub(crate) up_to: Duration,
    pub(crate) does: Vec<Do>,
}

impl Step {
    /// Without a condition it happens as soon as the party is there.
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            needs: Vec::new(),
            unless: None,
            later: Duration::ZERO,
            up_to: Duration::ZERO,
            does: Vec::new(),
        }
    }

    pub fn needs(mut self, condition: If) -> Self {
        self.needs.push(condition);
        self
    }

    /// It does not happen any more once the step of this name has.
    pub fn unless(mut self, step: &str) -> Self {
        self.unless = Some(step.to_owned());
        self
    }

    /// It happens so long after everything was true for the first time.
    pub fn later(mut self, time: Duration) -> Self {
        self.later = time;
        self
    }

    /// Up to so much later still, with other luck in every run.
    pub fn up_to_more(mut self, time: Duration) -> Self {
        self.up_to = time;
        self
    }

    pub fn does(mut self, what: Do) -> Self {
        self.does.push(what);
        self
    }
}

/// Allies who stand there and come along if the player asks them, but not all of them. Nobody can revive one who dies.
// https://wiki.guildwars.com/wiki/Raisu_Palace: "you must choose two allies from among these heroes to accompany the party"
#[derive(Clone, Debug)]
pub struct Joining {
    pub who: Vec<String>,
    pub most: usize,
    /// What the player can answer first,
    pub asks: (DialogId, String),
    /// what the ally says to that,
    pub says: String,
    /// and the answer after which it comes along.
    pub accepts: (DialogId, String),
    pub declines: (DialogId, String),
}

/// An ally who hands a bundle to the player each time the player talks to it and carries nothing, until it has no more.
// https://wiki.guildwars.com/wiki/Petras
#[derive(Clone, Debug)]
pub(crate) struct Gift {
    pub who: String,
    pub stuff: Stuff,
    pub most: u32,
}

#[derive(Clone)]
pub(crate) enum Member {
    Foe(Box<Foe>),
    Ally(Box<MapAlly>),
    Person(Box<Npc>),
}

/// All of this happens on one map.
#[derive(Clone, Default)]
pub struct Mission {
    pub(crate) steps: Vec<Step>,
    /// Each has one or more line-ups, and one of them plays.
    pub(crate) teams: Vec<(Arc<str>, Vec<Vec<Member>>)>,
    /// Teams of which no two have the same line-up.
    pub(crate) unlike: Vec<Vec<String>>,
    pub(crate) joining: Option<Joining>,
    pub(crate) allies_follow: Option<(f32, f32)>,
    pub(crate) leads_to: Option<MapId>,
    /// What lies there from the beginning.
    pub(crate) things: Vec<(Position, u32, Stuff)>,
    /// Of whom it counts how many live.
    pub(crate) counted: Vec<String>,
    pub(crate) gifts: Vec<Gift>,
}

impl Mission {
    pub fn new() -> Self {
        Self::default()
    }

    /// Where the party is once it has won.
    pub fn leads_to(mut self, map: MapId) -> Self {
        self.leads_to = Some(map);
        self
    }

    pub fn step(mut self, step: Step) -> Self {
        self.steps.push(step);
        self
    }

    /// Something with a name lies there, and the player cannot pick it up before a step [frees](Do::Free) it.
    pub fn thing(mut self, at: Position, plane: u32, stuff: Stuff) -> Self {
        self.things.push((at, plane, stuff));
        self
    }

    /// How many of them live is known at any time, see [`crate::Happened::StillAlive`]: the reward of some missions goes by it.
    pub fn counts(mut self, who: impl IntoIterator<Item = String>) -> Self {
        self.counted.extend(who);
        self
    }

    /// This ally has so many of a bundle, and hands one to the player who talks to it and carries nothing.
    pub fn gives(mut self, who: &str, stuff: Stuff, most: u32) -> Self {
        self.gifts.push(Gift {
            who: who.to_owned(),
            stuff: stuff.bundle(),
            most,
        });
        self
    }

    pub fn joining(mut self, joining: Joining) -> Self {
        self.joining = Some(joining);
        self
    }

    /// Those who go along with the player set out when it is farther away than `far`, and stop when it is as close as `near`. Without this
    /// they do as in most missions.
    pub fn allies_follow(mut self, far: f32, near: f32) -> Self {
        self.allies_follow = Some((far, near));
        self
    }

    /// A foe that comes with this team, see [`Do::Come`].
    pub fn foe(self, team: &str, foe: Foe) -> Self {
        self.member(team, Member::Foe(Box::new(foe)))
    }

    /// The same for an ally.
    pub fn ally(self, team: &str, ally: MapAlly) -> Self {
        self.member(team, Member::Ally(Box::new(ally)))
    }

    /// The same for somebody whom nobody fights.
    pub fn person(self, team: &str, person: Npc) -> Self {
        self.member(team, Member::Person(Box::new(person)))
    }

    /// Whoever is added to this team from now on belongs to another line-up of it. Which one comes is up to chance, and stays the
    /// same until the mission ends.
    pub fn or(mut self, team: &str) -> Self {
        self.line_ups(team).push(Vec::new());
        self
    }

    /// Chance never gives two of these teams the line-up with the same number, as long as there are enough of them.
    pub fn unlike(mut self, teams: impl IntoIterator<Item = String>) -> Self {
        self.unlike.push(teams.into_iter().collect());
        self
    }

    fn member(mut self, team: &str, member: Member) -> Self {
        let line_ups = self.line_ups(team);
        match line_ups.last_mut() {
            Some(members) => members.push(member),
            None => line_ups.push(vec![member]),
        }
        self
    }

    fn line_ups(&mut self, team: &str) -> &mut Vec<Vec<Member>> {
        let known = self.teams.iter().position(|(name, _)| **name == *team);
        let at = known.unwrap_or_else(|| {
            self.teams.push((team.into(), Vec::new()));
            self.teams.len() - 1
        });
        &mut self.teams[at].1
    }
}
