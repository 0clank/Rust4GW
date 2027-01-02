//! Plays what a [`Mission`] does by itself.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use gw_core::{AgentId, DialogId, Position, QuestId, SkillId};

use super::act::follow_distance;
use super::{Happened, World};
use crate::fight::Dice;
use crate::mission::{Do, If, Joining, Member, Mission, Step};
use crate::ms;
use crate::scenario::{Foe, MapAlly};
use crate::stuff::Stuff;
use crate::unit::{Doing, Role, Stays, Unit};

/// How often a mission looks whether something is true by now. In a recording of Unwaking Waters it took less than 0.1 s from the last
/// hit until everybody was in the temple.
pub(super) const LOOKS: Duration = ms(100);
/// An ally that walks its way has reached a place of it when it is so close.
const REACHED: f32 = 100.0;
/// So far ahead on its way is the place that it guards meanwhile. Made up, but less than it follows foes.
const AHEAD: f32 = 500.0;
/// So long after its death an infected peasant is an Afflicted. Of 26 in a recording of Vizunah Square the first came after 1.3 s, the
/// last after 2.7 s.
const RISES_AFTER: Duration = ms(2_000);

/// A dead ally that comes again.
struct Fallen {
    body: AgentId,
    /// It came with this one.
    team: Option<Arc<str>>,
}

/// Where the mission of the current map is.
#[derive(Default)]
pub(super) struct Goals {
    mission: Option<Arc<Mission>>,
    /// It happens only because of this quest.
    quest: Option<QuestId>,
    /// Which line-up of each team plays.
    line_ups: Vec<usize>,
    /// When each step happens, once that is known.
    due: Vec<Option<Duration>>,
    happened: Vec<bool>,
    /// The goals of the party, and which are reached.
    shown: Vec<(String, bool)>,
    /// Those of [`If::Dead`] who have been on the map.
    met: Vec<String>,
    refills: Vec<Refill>,
    /// Allies who came along because the player asked them, by their names.
    joined: Vec<String>,
    /// What the ground does not do any more.
    ended_ground: Vec<SkillId>,
    flights: Vec<Flight>,
    walks: Vec<Walk>,
    /// People who fight for a quest: who they are meanwhile, and as whom they stand there before and after it.
    fighting: Vec<(AgentId, Unit)>,
    /// To whom the player has talked.
    talked_to: Vec<Arc<str>>,
    /// Which skills have been used to the end, by those with a name.
    used: Vec<(Arc<str>, SkillId)>,
    /// Which ones somebody still has to use.
    uses: Vec<(Arc<str>, SkillId)>,
    /// What the player can pick up by now, and what it has had in the hands.
    free: Vec<String>,
    taken: Vec<Arc<str>>,
    /// How many of its [`Mission::gives`] each has handed out, in their order.
    given: Vec<u32>,
    /// Allies who go along only while the player carries a thing.
    followers: Vec<(String, String)>,
    /// Foes that somebody becomes after death, and when.
    rising: Vec<(Duration, Foe)>,
    /// Dead foes that come again, from when on, and how close somebody of the party has to be.
    returning: Vec<(Duration, f32, Foe)>,
    /// Dead allies that do.
    allies_returning: Vec<(Duration, MapAlly, Fallen)>,
    /// How many of those whom the mission counts live.
    counted: Option<usize>,
    pub is_won: bool,
}

struct Refill {
    team: String,
    every: Duration,
    /// `None`: all of them come each time.
    most: Option<usize>,
    way: Vec<Position>,
    speed: f32,
    next: Duration,
}

struct Flight {
    who: Arc<str>,
    way: VecDeque<Position>,
    plane: u32,
    speed: f32,
}

struct Walk {
    who: Arc<str>,
    way: VecDeque<Position>,
    /// They fight nobody meanwhile.
    is_run: bool,
}

impl Goals {
    /// Whether this is something of the mission that the player cannot pick up yet.
    pub fn keeps(&self, thing: &str) -> bool {
        let things = self.mission.iter().flat_map(|it| &it.things);
        let mut names = things.filter_map(|(.., stuff)| stuff.name.as_deref());
        names.any(|it| it == thing) && !self.free.iter().any(|it| it == thing)
    }

    pub fn takes(&mut self, thing: Arc<str>) {
        if !self.taken.contains(&thing) {
            self.taken.push(thing);
        }
    }

    pub fn talks_to(&mut self, person: &Unit) {
        self.talked_to
            .extend(person.names.iter().flatten().cloned());
    }
}

/// One for each team, by chance.
fn line_ups(mission: &Mission, dice: &mut Dice) -> Vec<usize> {
    let mut chosen: Vec<usize> = Vec::new();
    for (name, all) in &mission.teams {
        // https://wiki.guildwars.com/wiki/Vizunah_Square: "four of the following will spawn"
        let is_unlike = |other: &str| {
            let mut those = mission.unlike.iter();
            those.any(|it| it.iter().any(|it| **it == **name) && it.iter().any(|it| *it == *other))
        };
        let earlier = mission.teams.iter().zip(&chosen);
        let taken = earlier.filter(|((other, _), _)| is_unlike(other));
        let taken: Vec<usize> = taken.map(|(_, which)| *which).collect();
        let free: Vec<usize> = (0..all.len()).filter(|it| !taken.contains(it)).collect();
        chosen.push(match free.len() {
            0 => 0,
            1 => free[0],
            count => free[(dice.roll() * count as f32) as usize],
        });
    }
    chosen
}

impl Unit {
    fn is_called(&self, name: &str) -> bool {
        self.names.iter().flatten().any(|it| **it == *name)
    }
}

/// For the scenario and for tests.
impl World {
    /// The goals of the mission so far, and whether the party has reached them.
    pub fn goals(&self) -> &[(String, bool)] {
        &self.goals.shown
    }

    pub fn is_won(&self) -> bool {
        self.goals.is_won
    }

    /// Everybody whom the mission calls that, or who came with the team of that name. Also the dead.
    pub fn those_called(&self, name: &str) -> Vec<gw_core::Agent> {
        self.shown(|unit| unit.is_called(name))
    }

    /// A team of the mission comes to this place, but only if none of it is alive on the map: whoever a bell calls, for example.
    pub fn call_team(&mut self, team: &str, to: Position, plane: u32) {
        if self.units.iter().any(|it| it.is_up() && it.is_called(team)) {
            return;
        }
        self.come(team, usize::MAX, Some((to, plane)));
    }
}

impl World {
    pub(super) fn begin_goals(&mut self) {
        let own = self.here().and_then(|map| map.mission.clone());
        let of_quest = match own {
            Some(_) => None,
            None => self.played_for_quest(self.map.id),
        };
        let (quest, of_quest) = of_quest.unzip();
        let mission = own.or(of_quest);
        let count = mission.as_ref().map_or(0, |it| it.steps.len());
        // https://wiki.guildwars.com/wiki/Unwaking_Waters: "the composition of the group will remain the same for the remainder of the
        // mission but will differ next time you play"
        let line_ups = match &mission {
            Some(mission) => line_ups(mission, &mut self.dice),
            None => Vec::new(),
        };
        self.goals = Goals {
            mission,
            quest,
            line_ups,
            due: vec![None; count],
            happened: vec![false; count],
            ..Goals::default()
        };
        let Some(mission) = self.goals.mission.clone() else {
            return;
        };
        self.goals.given = vec![0; mission.gifts.len()];
        for what in mission.steps.iter().flat_map(|step| &step.does) {
            if let Do::BeginGround(skill) = what {
                self.goals.ended_ground.push(*skill);
            }
        }
        for (at, plane, stuff) in &mission.things {
            self.drop_on(*at, *plane, stuff.clone());
        }
    }

    pub(super) fn follow_goals(&mut self) {
        let Some(mission) = self.goals.mission.clone() else {
            return;
        };
        if !self.map.loaded || self.defeated && !self.may_raise_party(&mission) {
            return;
        }
        if let Some(quest) = self.goals.quest.filter(|_| self.goals.is_won) {
            self.end_goals();
            self.part_is_done(quest);
            return;
        }
        if self.goals.is_won {
            if self.cinematic.is_none()
                && let Some(to) = mission.leads_to
            {
                self.change_map(to);
            }
            return;
        }
        self.meet(&mission);
        self.rise();
        self.come_back();
        self.allies_come_back();
        self.count_living(&mission);
        for (number, step) in mission.steps.iter().enumerate() {
            let is_off = step.unless.as_ref();
            if self.goals.happened[number]
                || is_off.is_some_and(|it| self.has_happened(&mission, it))
            {
                continue;
            }
            if self.goals.due[number].is_none() && self.are_true(&mission, step) {
                let more = match step.up_to.is_zero() {
                    true => step.up_to,
                    false => step.up_to.mul_f32(self.dice.roll()),
                };
                self.goals.due[number] = Some(self.now + step.later + more);
            }
            if self.goals.due[number].is_some_and(|at| at <= self.now) {
                self.goals.happened[number] = true;
                self.happened(Happened::Step(step.name.clone()));
                for what in &step.does {
                    self.carries_on(what);
                }
                // The quest has failed
                if !self.is_playing() {
                    return;
                }
            }
        }
        self.refill();
        self.use_skills();
        self.shoot_at_smoke();
        self.fly();
        self.follow_holder();
        self.walk_ahead();
    }

    /// Whether something happens here by itself at the moment.
    pub(super) fn is_playing(&self) -> bool {
        self.goals.mission.is_some()
    }

    /// Nothing more comes of it here. It begins anew when the party comes back.
    fn fail_quest(&mut self) {
        if let Some(quest) = self.goals.quest {
            self.end_goals();
            self.happened(Happened::QuestFailed(quest));
        }
    }

    /// The ally who came last may have stood here to talk to. Nobody is there twice.
    fn leave_as_person(&mut self) {
        let Some(ally) = self.units.last() else {
            return;
        };
        let (id, name) = (ally.id(), ally.names[0].clone());
        let is_same = |it: &Unit| matches!(&it.role, Role::Npc { name: own, .. } if own.as_deref() == name.as_deref());
        let person = self.units.iter().position(is_same);
        if let Some(person) = person.filter(|_| name.is_some()) {
            let person = self.units.remove(person);
            self.goals.fighting.push((id, person));
        }
    }

    /// Nothing happens here by itself any more. Whoever has come for it stays, and nobody has to live for it now.
    fn end_goals(&mut self) {
        let goals = std::mem::take(&mut self.goals);
        for (ally, mut person) in goals.fighting {
            let place = self.units.iter().position(|it| it.id() == ally);
            if let Some(ally) = place {
                // Nobody talks to the dead until the party comes back:
                // https://wiki.guildwars.com/wiki/To_the_Rescue_(Factions_quest)
                if !self.units[ally].is_up() {
                    continue;
                }
                let ally = self.units.remove(ally);
                person.agent.position = ally.agent.position;
                person.agent.plane = ally.agent.plane;
            }
            self.units.push(person);
        }
        for unit in self.units.iter_mut() {
            if let Role::Summoned { must_live, .. } = &mut unit.role {
                *must_live = false;
            }
        }
    }

    /// Somebody has died who had to live for a quest. False if it was not for one.
    pub(super) fn fails_quest(&mut self) -> bool {
        let is_for_quest = self.goals.quest.is_some();
        self.fail_quest();
        is_for_quest
    }

    /// A lost party is not the end yet if a step that is still to come makes it stand up.
    fn may_raise_party(&self, mission: &Mission) -> bool {
        let raises = |step: &Step| step.does.iter().any(|it| matches!(it, Do::RaiseParty));
        let mut steps = mission.steps.iter().zip(&self.goals.happened);
        steps.any(|(step, has_happened)| !has_happened && raises(step))
    }

    /// Whoever is not there yet is not dead.
    fn meet(&mut self, mission: &Mission) {
        let needs = mission.steps.iter().flat_map(|step| &step.needs);
        for need in needs.flat_map(If::parts) {
            if let If::Dead(name) = need
                && !self.goals.met.contains(name)
                && self.units.iter().any(|it| it.is_called(name))
            {
                self.goals.met.push(name.clone());
            }
        }
    }

    fn are_true(&self, mission: &Mission, step: &Step) -> bool {
        step.needs.iter().all(|it| self.is_true(mission, it))
    }

    fn has_happened(&self, mission: &Mission, name: &str) -> bool {
        let mut steps = mission.steps.iter().zip(&self.goals.happened);
        steps.any(|(step, happened)| step.name == *name && *happened)
    }

    fn is_true(&self, mission: &Mission, condition: &If) -> bool {
        match condition {
            If::Passed(time) => self.now - self.arrived_at >= *time,
            If::Happened(name) => self.has_happened(mission, name),
            If::Joined(count) => self.goals.joined.len() >= *count,
            If::IsWith(name) => {
                let mut those = self.units.iter().filter(|it| it.is_up());
                self.goals.joined.contains(name) && those.any(|it| it.is_called(name))
            }
            If::Dead(name) => {
                // Somebody without health left is dead only a moment later
                let lives = |unit: &Unit| !unit.agent.is_dead() && unit.is_called(name);
                self.goals.met.contains(name) && !self.units.iter().any(lives)
            }
            If::Below(name, part) => {
                let mut those = self.units.iter().filter(|it| it.is_called(name));
                those.any(|it| it.health_part() <= *part)
            }
            If::Near(place, within) => {
                let mut party = self.units.party().filter(|it| it.is_up());
                party.any(|it| it.agent.position.distance_to(*place) <= *within)
            }
            If::There(name, place, within) => self.units.iter().any(|it| {
                it.is_up() && it.is_called(name) && it.agent.position.distance_to(*place) <= *within
            }),
            If::Gone(name) => {
                let mut rising = self.goals.rising.iter();
                let lives = |unit: &Unit| !unit.agent.is_dead() && unit.is_called(name);
                !self.units.iter().any(lives)
                    && !rising.any(|(_, foe)| foe.name.as_deref() == Some(&**name))
            }
            If::Clear(place, within) => {
                let mut foes = self.units.iter().filter(|it| it.is_hostile() && it.is_up());
                !foes.any(|it| it.agent.position.distance_to(*place) <= *within)
            }
            If::TalkedTo(name) => self.goals.talked_to.iter().any(|it| **it == **name),
            If::HasUsed(name, skill) => {
                let mut used = self.goals.used.iter();
                used.any(|(who, it)| **who == **name && it == skill)
            }
            If::Taken(thing) => self.goals.taken.iter().any(|it| **it == **thing),
            If::Any(all) => all.iter().any(|it| self.is_true(mission, it)),
        }
    }

    fn carries_on(&mut self, what: &Do) {
        match what {
            Do::AddGoal(goal) => {
                if !self.goals.shown.iter().any(|(it, _)| it == goal) {
                    self.goals.shown.push((goal.clone(), false));
                    self.happened(Happened::GoalAdded(goal.clone()));
                }
            }
            Do::ReachGoal(goal) => {
                let mut goals = self.goals.shown.iter_mut();
                if let Some((_, is_reached)) = goals.find(|(it, _)| it == goal) {
                    *is_reached = true;
                    self.happened(Happened::GoalReached(goal.clone()));
                }
            }
            Do::Open(plane) => self.open_door(*plane),
            Do::Close(plane) => self.close_door(*plane),
            Do::Come(team) => self.come(team, usize::MAX, None),
            Do::ComeAgain {
                team,
                every,
                way,
                speed,
            } => self.goals.refills.push(Refill {
                team: team.clone(),
                every: *every,
                most: None,
                way: way.clone(),
                speed: *speed,
                next: self.now,
            }),
            Do::EndGround(skill) => self.goals.ended_ground.push(*skill),
            Do::BeginGround(skill) => self.goals.ended_ground.retain(|it| it != skill),
            Do::Free(thing) => {
                self.goals.free.push(thing.clone());
                self.can_be_taken(thing);
            }
            Do::Refill { team, every, most } => {
                let next = self.now + *every;
                self.goals.refills.push(Refill {
                    team: team.clone(),
                    every: *every,
                    most: Some(*most),
                    way: Vec::new(),
                    speed: 0.0,
                    next,
                });
            }
            Do::EndRefill(team) => self.goals.refills.retain(|it| it.team != *team),
            Do::Fly {
                who,
                way,
                plane,
                speed,
            } => {
                self.goals.flights.retain(|it| *it.who != **who);
                self.goals.flights.push(Flight {
                    who: who.as_str().into(),
                    way: way.iter().copied().collect(),
                    plane: *plane,
                    speed: *speed,
                });
            }
            Do::Walk {
                who,
                way,
                speed,
                wanders,
            } => {
                let is_it = |unit: &Unit| unit.is_foe() && unit.is_called(who);
                let foes = (0..self.units.len()).filter(|&it| is_it(&self.units[it]));
                for index in foes.collect::<Vec<_>>() {
                    self.sends(index, way, *speed, *wanders);
                }
                self.set_out(who, way, false);
            }
            Do::Run { who, way } => self.set_out(who, way, true),
            Do::Wake(who) => {
                for index in 0..self.units.len() {
                    if self.units[index].is_called(who)
                        && let Role::Foe { kind, .. } = &mut self.units[index].role
                    {
                        kind.heeds_nobody = false;
                    }
                }
            }
            Do::Use { who, skill } => {
                let is_it = |(name, used): &(Arc<str>, SkillId)| **name == **who && used == skill;
                self.goals.used.retain(|it| !is_it(it));
                self.goals.uses.retain(|it| !is_it(it));
                self.goals.uses.push((who.as_str().into(), *skill));
            }
            Do::GoAlong(who) => {
                self.goals.walks.retain(|it| *it.who != **who);
                self.goals.followers.retain(|(it, _)| it != who);
                let Some(player) = self.units.first().map(Unit::id) else {
                    return;
                };
                self.stay(who, self.goes_along_with(player));
            }
            Do::GoAlongWith { who, thing } => {
                self.goals.walks.retain(|it| *it.who != **who);
                self.goals.followers.retain(|(it, _)| it != who);
                self.goals.followers.push((who.clone(), thing.clone()));
            }
            Do::Leave(who) => self.units.retain(|it| !it.is_called(who)),
            Do::Kill(who) => {
                for index in 0..self.units.len() {
                    if self.units[index].is_called(who) {
                        self.fell(index);
                    }
                }
            }
            Do::Turn(who) => {
                let turns =
                    |unit: &Unit| unit.is_up() && unit.is_called(who) && unit.turns_into.is_some();
                let mut new = Vec::new();
                for unit in self.units.iter().filter(|it| turns(it)) {
                    if let Some(foe) = &unit.turns_into {
                        let mut foe = (**foe).clone();
                        (foe.position, foe.plane) = (unit.agent.position, unit.agent.plane);
                        new.push(foe);
                    }
                }
                self.units.retain(|unit| !turns(unit));
                for foe in new {
                    self.add_foe(foe);
                }
            }
            Do::Befriend(who) => self.befriend(who),
            Do::Bring {
                to,
                plane,
                keeps_minions,
            } => self.bring_party(*to, *plane, *keeps_minions),
            Do::Put { who, at, plane } => self.put_all(who, *at, *plane),
            Do::RaiseParty => self.raise_party(),
            Do::Cinematic(time) => self.play_cinematic(*time),
            Do::Win => {
                self.goals.is_won = true;
                self.happened(Happened::Won);
            }
            Do::Fail if self.goals.quest.is_some() => self.fail_quest(),
            Do::Fail => self.defeat_at = Some(self.now),
        }
    }

    /// At most so many of a team come. Those who come again are the ones who are not there. Allies come to `to` if it is given.
    fn come(&mut self, team: &str, most: usize, to: Option<(Position, u32)>) {
        let Some(mission) = self.goals.mission.clone() else {
            return;
        };
        let mut teams = mission.teams.iter().zip(&self.goals.line_ups);
        let Some(((name, line_ups), which)) = teams.find(|((name, _), _)| **name == *team) else {
            return;
        };
        let Some(members) = line_ups.get(*which) else {
            return;
        };
        for member in members.iter().take(most) {
            let count = self.units.len();
            match member {
                Member::Foe(foe) if foe.hides => {
                    let mut foe = (**foe).clone();
                    foe.team = Some(name.clone());
                    self.hide(foe);
                }
                Member::Foe(foe) => self.add_foe((**foe).clone()),
                Member::Ally(ally) => {
                    let mut ally = (**ally).clone();
                    (ally.at, ally.plane) = to.unwrap_or((ally.at, ally.plane));
                    self.place_allies(vec![ally]);
                    if self.goals.quest.is_some() {
                        self.leave_as_person();
                    }
                }
                Member::Person(person) => {
                    let id = self.new_id();
                    self.units.push(Unit::npc(id, person));
                }
            }
            for index in count..self.units.len() {
                self.units[index].names[1] = Some(name.clone());
            }
        }
    }

    // https://wiki.guildwars.com/wiki/Unwaking_Waters: "enough Afflicted reinforcements will spawn every two minutes (at the barrier) in
    // order to maintain a group size of seven"
    fn refill(&mut self) {
        let now = self.now;
        let mut due = Vec::new();
        for refill in &mut self.goals.refills {
            if refill.next <= now {
                refill.next += refill.every;
                let sent = (refill.way.clone(), refill.speed);
                due.push((refill.team.clone(), refill.most, sent));
            }
        }
        for (team, most, (way, speed)) in due {
            let those = self.units.iter();
            let living = those.filter(|it| it.is_up() && it.is_called(&team));
            let missing = most.map_or(usize::MAX, |most| most.saturating_sub(living.count()));
            let before = self.units.len();
            self.come(&team, missing, None);
            if !way.is_empty() {
                for index in before..self.units.len() {
                    self.sends(index, &way, speed, false);
                }
            }
        }
    }

    pub(super) fn has_ended_ground(&self, effect: SkillId) -> bool {
        self.goals.ended_ground.contains(&effect)
    }

    /// What an ally can be asked who would come along. `None` for all others, and once enough have come.
    pub(super) fn asks_to_join(&self, index: usize) -> Option<(&Joining, &str)> {
        let joining = self.goals.mission.as_ref()?.joining.as_ref()?;
        let unit = &self.units[index];
        let name = joining.who.iter().find(|it| unit.is_called(it))?;
        let may_join = unit.is_up()
            && self.goals.joined.len() < joining.most
            && !self.goals.joined.contains(name);
        may_join.then_some((joining, name.as_str()))
    }

    /// What an ally still has for the player, and its place in the list of the mission.
    // https://wiki.guildwars.com/wiki/Petras
    pub(super) fn gift_of(&self, index: usize) -> Option<(usize, Stuff)> {
        let mission = self.goals.mission.as_ref()?;
        let unit = self.units.get(index).filter(|it| it.is_up())?;
        let mut gifts = mission.gifts.iter().zip(&self.goals.given).enumerate();
        let gift =
            gifts.find(|(_, (gift, given))| unit.is_called(&gift.who) && **given < gift.most);
        gift.map(|(number, (gift, _))| (number, gift.stuff.clone()))
    }

    /// An ally hands that to the player, unless the player carries something already. False if it has nothing.
    pub(super) fn hands_over(&mut self, index: usize) -> bool {
        let Some((number, stuff)) = self.gift_of(index) else {
            return false;
        };
        if self.units[0].bundle.is_none() {
            self.goals.given[number] += 1;
            self.take_in_hands(stuff);
        }
        true
    }

    /// The player has given this answer to an ally.
    pub(super) fn answers_ally(&mut self, index: usize, answer: DialogId) {
        let Some((joining, name)) = self.asks_to_join(index) else {
            return;
        };
        let (asks, accepts) = (joining.asks.0, joining.accepts.0);
        if answer == asks {
            let (says, yes, no) = (
                joining.says.clone(),
                joining.accepts.clone(),
                joining.declines.clone(),
            );
            self.say(&says, &[(yes.0, &yes.1), (no.0, &no.1)]);
        } else if answer == accepts {
            let name = name.to_owned();
            self.close_dialog();
            self.carries_on(&Do::GoAlong(name.clone()));
            self.goals.joined.push(name);
        } else {
            self.close_dialog();
        }
    }

    // https://wiki.guildwars.com/wiki/Vizunah_Square: "You will have to fight some of the Canthan civilians, who have been infected by the
    // plague. On dying, they will spawn an Afflicted creature"
    pub(super) fn rises_later(&mut self, index: usize) {
        let unit = &mut self.units[index];
        if let Some(foe) = unit.rises_as.take() {
            let mut foe = *foe;
            (foe.position, foe.plane) = (unit.agent.position, unit.agent.plane);
            self.goals.rising.push((self.now + RISES_AFTER, foe));
        }
    }

    fn rise(&mut self) {
        let now = self.now;
        let due = self.goals.rising.extract_if(.., |(at, _)| *at <= now);
        for (_, foe) in due.collect::<Vec<_>>() {
            self.add_foe(foe);
        }
    }

    // https://wiki.guildwars.com/wiki/Celestial_Essence: "after a short period of time, essences will respawn upon returning to their
    // original locations". https://wiki.guildwars.com/wiki/Nahpui_Quarter has the time, and that these give no experience and no loot
    pub(super) fn returns_later(&mut self, index: usize) {
        let unit = &self.units[index];
        if let Some(ally) = &unit.returns_as
            && let Some((after, _)) = ally.returns
        {
            let mut ally = (**ally).clone();
            ally.goes_along = matches!(
                unit.role,
                Role::Summoned {
                    stays: Stays::With(..),
                    ..
                }
            );
            let fallen = Fallen {
                body: unit.id(),
                team: unit.names[1].clone(),
            };
            (self.goals.allies_returning).push((self.now + after, ally, fallen));
            return;
        }
        let Role::Foe { kind, .. } = &unit.role else {
            return;
        };
        if let Some((after, within)) = kind.returns
            && self.goals.mission.is_some()
        {
            let mut foe = (**kind).clone();
            foe.team = unit.names[1].clone();
            foe.has_returned = true;
            (self.goals.returning).push((self.now + after, within, foe));
        }
    }

    // https://wiki.guildwars.com/wiki/Eternal_Grove: a dead Juggernaut revives at its tree if one of the Tree Singers of that tree lives
    fn allies_come_back(&mut self) {
        let now = self.now;
        let due = self
            .goals
            .allies_returning
            .extract_if(.., |(at, ..)| *at <= now);
        for (_, ally, fallen) in due.collect::<Vec<_>>() {
            let needs = ally
                .returns
                .as_ref()
                .and_then(|(_, needs)| needs.as_deref());
            let lives = |name: &str| self.units.iter().any(|it| it.is_up() && it.is_called(name));
            if needs.is_some_and(|name| !lives(name)) {
                continue;
            }
            self.units.retain(|unit| unit.id() != fallen.body);
            let count = self.units.len();
            self.place_allies(vec![ally]);
            for index in count..self.units.len() {
                self.units[index].names[1] = fallen.team.clone();
            }
        }
    }

    fn count_living(&mut self, mission: &Mission) {
        if mission.counted.is_empty() {
            return;
        }
        let is_counted = |unit: &&Unit| {
            let mut names = mission.counted.iter();
            !unit.agent.is_dead() && names.any(|name| unit.is_called(name))
        };
        let count = self.units.iter().filter(is_counted).count();
        // Before they have come nobody is missing
        if self.goals.counted.is_none() && count == 0 || self.goals.counted == Some(count) {
            return;
        }
        self.goals.counted = Some(count);
        self.happened(Happened::StillAlive(count));
    }

    /// The player has talked to an ally that goes along or stays as it is told.
    // https://wiki.guildwars.com/wiki/Eternal_Grove: talking to a Juggernaut lets it follow, and talking to it again lets it defend its spot
    pub(super) fn minds_player(&mut self, index: usize) {
        let Some(player) = self.units.first().map(Unit::id) else {
            return;
        };
        let along = self.goes_along_with(player);
        let unit = &mut self.units[index];
        if !unit.minds_player {
            return;
        }
        let at = unit.agent.position;
        if let Role::Summoned { stays, .. } = &mut unit.role {
            *stays = match stays {
                Stays::With(..) => Stays::At(at),
                _ => along,
            };
        }
    }

    // https://wiki.guildwars.com/wiki/Eternal_Grove: the last Luxons on the hills help against the Afflicted
    fn befriend(&mut self, who: &str) {
        let mut new = Vec::new();
        for unit in self
            .units
            .iter()
            .filter(|it| it.is_up() && it.is_called(who))
        {
            if let Role::Foe { kind, .. } = &unit.role
                && let Some(ally) = MapAlly::once_foe(kind)
            {
                let place = (unit.agent.position, unit.agent.plane);
                new.push((ally, place, unit.health, unit.names.clone()));
            }
        }
        self.units
            .retain(|unit| !(unit.is_foe() && unit.is_up() && unit.is_called(who)));
        for (mut ally, (at, plane), health, names) in new {
            (ally.at, ally.plane) = (at, plane);
            let count = self.units.len();
            self.place_allies(vec![ally]);
            for index in count..self.units.len() {
                let unit = &mut self.units[index];
                (unit.health, unit.names) = (health, names.clone());
            }
        }
    }

    fn come_back(&mut self) {
        let now = self.now;
        if self.goals.returning.iter().all(|(at, ..)| *at > now) {
            return;
        }
        let party = self.units.party().filter(|it| it.is_up());
        let party: Vec<_> = party.map(|it| it.agent.position).collect();
        let is_due = |(at, within, foe): &mut (Duration, f32, Foe)| {
            let mut near = party.iter();
            *at <= now && near.any(|it| it.distance_to(foe.position) <= *within)
        };
        let due = self.goals.returning.extract_if(.., is_due);
        for (_, _, foe) in due.collect::<Vec<_>>() {
            self.add_foe(foe);
        }
    }

    fn fly(&mut self) {
        let mut flights = std::mem::take(&mut self.goals.flights);
        flights.retain_mut(|flight| {
            let is_it = |unit: &Unit| unit.is_up() && unit.is_called(&flight.who);
            let Some(index) = (0..self.units.len()).find(|&it| is_it(&self.units[it])) else {
                return false;
            };
            let free_at = self.now + LOOKS + LOOKS;
            let unit = &mut self.units[index];
            if unit.cast.is_some() || unit.doing != Doing::Nothing {
                unit.stop();
            }
            unit.free_at = free_at;
            unit.way = None;
            let mut left = flight.speed * LOOKS.as_secs_f32();
            while let Some(&to) = flight.way.front() {
                let at = unit.agent.position;
                let far = at.distance_to(to);
                if far > left {
                    let part = left / far;
                    let (x, y) = ((to.x - at.x) * part, (to.y - at.y) * part);
                    unit.agent.position = Position::new(at.x + x, at.y + y);
                    let each = 1.0 / LOOKS.as_secs_f32();
                    unit.agent.velocity = (x * each, y * each);
                    return true;
                }
                unit.agent.position = to;
                left -= far;
                flight.way.pop_front();
            }
            unit.agent.velocity = (0.0, 0.0);
            unit.agent.plane = flight.plane;
            false
        });
        self.goals.flights = flights;
    }

    fn set_out(&mut self, who: &str, way: &[Position], is_run: bool) {
        self.goals.followers.retain(|(it, _)| it != who);
        self.goals.walks.retain(|it| *it.who != *who);
        self.goals.walks.push(Walk {
            who: who.into(),
            way: way.iter().copied().collect(),
            is_run,
        });
    }

    /// Remembers what those with a name have done, for [`If::HasUsed`].
    pub(super) fn has_used(&mut self, index: usize, skill: SkillId) {
        if self.goals.mission.is_none() {
            return;
        }
        for name in self.units[index].names.iter().flatten() {
            let used = (name.clone(), skill);
            if !self.goals.used.contains(&used) {
                self.goals.used.push(used);
            }
        }
    }

    /// Whoever has to use a skill does so as soon as it can, and again if it was interrupted.
    // https://wiki.guildwars.com/wiki/Arborstone: Danika opens the last door once she can finish her spell without an interruption
    fn use_skills(&mut self) {
        for (who, skill) in self.goals.uses.clone() {
            if self.goals.used.contains(&(who.clone(), skill)) {
                self.goals.uses.retain(|it| *it != (who.clone(), skill));
                continue;
            }
            for index in 0..self.units.len() {
                let unit = &self.units[index];
                let is_free = unit.is_up()
                    && unit.cast.is_none()
                    && unit.free_at <= self.now
                    && unit.down_until <= self.now;
                if !is_free || !unit.is_called(&who) {
                    continue;
                }
                let mut slots = unit.skills.iter();
                if let Some(slot) = slots.position(|slot| slot.skill.data.id == skill) {
                    let id = unit.id();
                    self.units[index].stop();
                    self.begin_cast(index, slot, id);
                }
            }
        }
    }

    // https://wiki.guildwars.com/wiki/Danika: "Danika will not follow you unless you are carrying the Urn"
    fn follow_holder(&mut self) {
        let Some(player) = self.units.first() else {
            return;
        };
        let carried = player.bundle.as_ref().and_then(|it| it.name.clone());
        let along = self.goes_along_with(player.id());
        for (who, thing) in self.goals.followers.clone() {
            let is_carried = carried.as_deref() == Some(&*thing);
            for index in 0..self.units.len() {
                if !self.units[index].is_called(&who) {
                    continue;
                }
                let at = self.units[index].agent.position;
                if let Role::Summoned { stays, .. } = &self.units[index].role {
                    let is_along = matches!(stays, Stays::With(..));
                    let new = match is_carried {
                        true => along,
                        false => Stays::At(at),
                    };
                    if is_along != is_carried
                        && let Role::Summoned { stays, .. } = &mut self.units[index].role
                    {
                        *stays = new;
                    }
                }
            }
        }
    }

    /// The place that an ally guards moves on before it, so that it goes there whenever there is nobody to fight. A person has nothing
    /// else to do.
    fn walk_ahead(&mut self) {
        let mut walks = std::mem::take(&mut self.goals.walks);
        walks.retain_mut(|walk| {
            let is_it = |unit: &&Unit| unit.is_up() && unit.is_called(&walk.who);
            let Some(unit) = self.units.iter().find(is_it) else {
                return false;
            };
            let at = unit.agent.position;
            while walk
                .way
                .front()
                .is_some_and(|to| at.distance_to(*to) <= REACHED)
            {
                let last = walk.way.pop_front();
                if walk.way.is_empty() {
                    self.stay(&walk.who, Stays::At(last.unwrap_or(at)));
                    return false;
                }
            }
            let Some(&to) = walk.way.front() else {
                return false;
            };
            if matches!(unit.role, Role::Npc { .. }) {
                if unit.doing != Doing::Walk(to) {
                    self.send_people(&walk.who, to);
                }
                return true;
            }
            let is_ahead = |post: Position| at.distance_to(post) > AHEAD / 2.0;
            let Role::Summoned { stays, .. } = unit.role else {
                return false;
            };
            let goes_on = match stays {
                Stays::Runs(post) if walk.is_run => post == to || is_ahead(post),
                Stays::At(post) if !walk.is_run => post == to || is_ahead(post),
                _ => false,
            };
            if !goes_on {
                // Not straight ahead: behind a wall can be ground to which only a long way around leads
                let ground = self.here().and_then(|map| map.ground.as_ref());
                let ahead = ground.and_then(|it| it.ahead((at, unit.agent.plane), to, AHEAD));
                let next = ahead.unwrap_or_else(|| {
                    let part = (AHEAD / at.distance_to(to).max(1.0)).min(1.0);
                    Position::new(at.x + (to.x - at.x) * part, at.y + (to.y - at.y) * part)
                });
                let on = match walk.is_run {
                    true => Stays::Runs(next),
                    false => Stays::At(next),
                };
                self.stay(&walk.who, on);
            }
            true
        });
        self.goals.walks = walks;
    }

    fn send_people(&mut self, who: &str, to: Position) {
        for index in 0..self.units.len() {
            let unit = &self.units[index];
            if unit.is_called(who) && matches!(unit.role, Role::Npc { .. }) {
                self.units[index].doing = Doing::Walk(to);
            }
        }
    }

    fn stay(&mut self, who: &str, place: Stays) {
        let those = (0..self.units.len()).filter(|&it| self.units[it].is_called(who));
        for index in those.collect::<Vec<_>>() {
            if let Role::Summoned { stays, .. } = &mut self.units[index].role {
                *stays = place;
            }
        }
    }

    fn put_all(&mut self, who: &str, at: Position, plane: u32) {
        self.goals.walks.retain(|it| *it.who != *who);
        self.goals.flights.retain(|it| *it.who != *who);
        for index in 0..self.units.len() {
            let unit = &mut self.units[index];
            if unit.is_up() && unit.is_called(who) {
                unit.stop();
                unit.way = None;
                unit.doing = Doing::Nothing;
                (unit.agent.position, unit.agent.plane) = (at, plane);
            }
        }
        self.stay(who, Stays::At(at));
    }

    /// Nobody of them comes back with less than all health and energy, as at a shrine.
    // https://wiki.guildwars.com/wiki/Boreas_Seabed: "the party will be resurrected after the mid-mission cinematic"
    fn raise_party(&mut self) {
        for index in 0..self.party_size().min(self.units.len()) {
            if self.units[index].agent.is_dead() {
                self.revive(index);
                let unit = &mut self.units[index];
                unit.health = unit.max_health as f32;
                unit.energy = unit.most_energy();
            }
        }
        (self.defeated, self.defeat_at) = (false, None);
    }

    /// Spirits and minions were gone in a recording of Unwaking Waters, and stayed where they were in one of Raisu Palace.
    fn bring_party(&mut self, to: Position, plane: u32, keeps_minions: bool) {
        let Some(player) = self.units.first().map(Unit::id) else {
            return;
        };
        self.units.retain(|it| {
            let is_made = it.spirit.is_some() || it.minion.is_some();
            keeps_minions || it.is_hostile() || !is_made
        });
        let goes = |unit: &Unit| {
            unit.is_party()
                || matches!(unit.role, Role::Summoned { stays: Stays::With(master, ..), .. } if master == player)
        };
        let those = (0..self.units.len()).filter(|&it| goes(&self.units[it]));
        for (number, index) in those.collect::<Vec<_>>().into_iter().enumerate() {
            let unit = &mut self.units[index];
            unit.stop();
            unit.way = None;
            unit.agent.position = match number {
                0 => to,
                _ => to.towards(number as f32, follow_distance(number)),
            };
            unit.agent.plane = plane;
        }
        self.find_footing();
        (self.target, self.attacked, self.next_foe) = (None, None, None);
    }
}
