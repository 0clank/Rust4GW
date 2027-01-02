//! Everybody on the map, and when something can happen to each of them next.
//!
//! Time passes in steps of 10 ms, and in most of them nothing happens to most of those on a map. So for everybody it is written down
//! when there is something to do, and that counts until somebody could have changed them: see [`Units::index_mut`].
//!
//! So a new rule needs nothing here if it is about somebody who has just been changed. But if time alone or somebody else can make it
//! true, [`Brief::of`] has to know about it. `tests/shortcuts.rs` finds what was forgotten there, once the rule is part of its fights.

use std::ops::{Deref, Index, IndexMut, Range};
use std::slice::SliceIndex;
use std::time::Duration;

use gw_core::{Agent, AgentId, AgentKind, Position};

use super::act::{CORPSE_TIME, FALL_TIME};
use super::contagion::spreads;
use super::fight::MOST_PIPS;
use super::prepare::TURNS;
use super::straight::{AHEAD, Straight, Strides};
use crate::fight::{Condition, Does, Gives, SkillKind, Stay, Staying, When, While};
use crate::unit::{Doing, Role, Slot, Unit};

/// What there is to do with somebody.
#[derive(Clone, Copy, Debug)]
pub(super) struct Brief {
    pub gait: Gait,
    pub mind: Mind,
    /// Its health and energy stay as they are, whatever time passes.
    pub is_well: bool,
    /// Something about it depends on how much of them it has.
    goes_by_health: bool,
    /// From then on something can happen to it in a fight,
    pub fights_at: Duration,
    /// and that would be it if there turns out to be nothing to do before.
    rests_until: Duration,
    /// or it does something as a spirit,
    pub haunts_at: Duration,
    /// or something ends that stays on it,
    pub ends_at: Duration,
    /// or does what it does each second.
    pub works_at: Duration,
    /// When it hears of somebody to fight. At once if it is using a skill, because that is noted at the same time.
    hears_at: Duration,
    /// When it is called dead, or its body goes.
    goes_at: Duration,
    /// See [`Due::Fade`].
    fades_at: Duration,
    marks: u32,
}

/// What somebody does in each step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Gait {
    Stands,
    /// It walks straight on: see [`super::straight`].
    Straight,
    /// It walks, does something or has just done so.
    Acts,
}

/// What somebody has to decide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mind {
    Rests,
    /// A foe that has noticed nobody and goes its way until this time: only now and then it looks for a skill to use. See
    /// [`super::prepare`].
    Dozes(Duration),
    Thinks,
}

/// Everything that is done with somebody at its time.
#[derive(Clone, Copy, Debug)]
#[repr(u8)]
pub(super) enum Due {
    /// See [`Brief::fights_at`] and [`Brief::haunts_at`].
    Fight,
    /// See [`Brief::ends_at`].
    End,
    /// See [`Brief::works_at`].
    Work,
    Hear,
    Go,
    /// An effect ends that the bot sees. Unlike the others, this goes by the time since the arrival on the map.
    Fade,
}

impl Due {
    const COUNT: usize = 6;
}

/// Of whom there is somebody.
#[derive(Clone, Copy, Debug)]
#[repr(u8)]
pub(super) enum Mark {
    /// The mission has failed with it.
    Failed,
    /// An ally that goes when its time is over.
    Called,
    LeftToKill,
    Spreads,
    Spirit,
    /// It has a pet, or had one.
    HasPet,
    /// The player or a hero.
    Party,
    AwakeFoe,
    Minion,
    /// A foe that is alive.
    LivingFoe,
    /// Something stays on it.
    Held,
    /// Something stays on it that brings or costs its maker something.
    KeptUp,
    Overcast,
    /// It uses a skill, or has done so.
    Casts,
}

impl Mark {
    const COUNT: usize = 14;

    const fn bit(self) -> u32 {
        1 << self as u8
    }
}

/// What others have to know to tell whether it stands in their way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Body {
    camp: u32,
    against: u32,
}

/// A group of foes, or others who are the same to everybody, and a rectangle in which they are and stay for a while.
#[derive(Clone, Copy, Debug)]
struct Crowd {
    body: Body,
    group: Option<u32>,
    low: Position,
    high: Position,
    /// Nobody they could fight is anywhere near, or comes near before [`Units::gather`] is called again.
    is_calm: bool,
}

/// So far away from a crowd are the sides of its rectangle.
pub(super) const ROOM: f32 = 60.0;

/// See [`Unit::staying`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct StayNote {
    /// They change whoever has them on: how much health it can have, which side it fights for and so on.
    changes_it: bool,
    /// And that can be different in the next step although nobody has done anything to it.
    is_restless: bool,
    /// Health and energy come and go because of them.
    is_felt: bool,
    /// They do more or less with little health or energy.
    goes_by_health: bool,
    works_each_second: bool,
    /// One of them brings or costs its maker something.
    is_kept_up: bool,
    /// What the client shows of it.
    shown: u32,
    spreads: bool,
}

/// See [`Unit::skills`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct SlotNote {
    has_copies: bool,
    /// One of them brings or costs something as long as it stays on others.
    is_kept_up: bool,
    has_adrenaline: bool,
}

pub(super) struct Units {
    all: Vec<Unit>,
    /// See [`super::World::leave_nobody_out`].
    is_careful: bool,
    /// The smallest number that somebody has, and where everybody is from that number on.
    first: u32,
    places: Vec<Option<u32>>,
    briefs: Vec<Brief>,
    /// How far away a foe notices others. Nothing if it does not, whoever comes.
    notices: Vec<Option<f32>>,
    /// The camps that each has noticed already: see [`Unit::at_war`].
    at_war: Vec<u32>,
    crowds: Vec<Crowd>,
    /// The crowds of each kind, for [`Self::gather`].
    kinds: Vec<(Body, Vec<usize>)>,
    /// Who is in each crowd, in no order.
    members: Vec<Vec<usize>>,
    /// The crowd of each one.
    crowd_of: Vec<usize>,
    /// Whether [`Crowd::is_calm`] is true, and how far away others do not count.
    is_gathered: bool,
    /// How many steps ago the rectangles of the crowds were made anew.
    gathered: u32,
    most_within: f32,
    /// The same as in the briefs, but one list for each thing, because every step goes through them. In milliseconds, and 0 for those
    /// whom somebody has changed.
    due: [Vec<u32>; Due::COUNT],
    /// In each of these lists nothing is earlier than this, except for those whom somebody has changed.
    soonest: [u32; Due::COUNT],
    gaits: Vec<Gait>,
    minds: Vec<Mind>,
    strides: Strides,
    /// Who has no speed at the moment only because it is about to take its next step.
    halted: Option<usize>,
    /// Those whom somebody has changed since the last look.
    touched: Vec<usize>,
    is_touched: Vec<bool>,
    counts: [usize; Mark::COUNT],
    marked: Marked,
}

impl Units {
    pub fn new() -> Self {
        Self {
            all: Vec::new(),
            is_careful: false,
            first: 0,
            places: Vec::new(),
            briefs: Vec::new(),
            notices: Vec::new(),
            at_war: Vec::new(),
            crowds: Vec::new(),
            kinds: Vec::new(),
            members: Vec::new(),
            crowd_of: Vec::new(),
            is_gathered: false,
            gathered: 0,
            most_within: 0.0,
            due: [const { Vec::new() }; Due::COUNT],
            soonest: [0; Due::COUNT],
            gaits: Vec::new(),
            minds: Vec::new(),
            strides: Strides::default(),
            halted: None,
            touched: Vec::new(),
            is_touched: Vec::new(),
            counts: [0; Mark::COUNT],
            marked: Marked::default(),
        }
    }

    pub fn leave_nobody_out(&mut self) {
        self.is_careful = true;
        self.change(|_| ());
    }

    pub fn push(&mut self, unit: Unit) {
        self.change(|all| all.push(unit));
    }

    pub fn insert(&mut self, place: usize, unit: Unit) {
        self.change(|all| all.insert(place, unit));
    }

    pub fn remove(&mut self, place: usize) -> Unit {
        self.change(|all| all.remove(place))
    }

    pub fn clear(&mut self) {
        self.change(Vec::clear);
    }

    pub fn retain(&mut self, which: impl Fn(&Unit) -> bool) {
        if !self.all.iter().all(&which) {
            self.change(|all| all.retain(which));
        }
    }

    /// Others come, or somebody goes. Everything has to be found out again.
    fn change<T>(&mut self, how: impl FnOnce(&mut Vec<Unit>) -> T) -> T {
        let strides = self.all.iter_mut().filter(|it| it.step_from.is_some());
        strides.for_each(Unit::ends_strides);
        let done = how(&mut self.all);
        let count = self.all.len();
        let numbers = self.all.iter().map(|unit| unit.id().0);
        self.first = numbers.clone().min().unwrap_or(0);
        let most = numbers.max().unwrap_or(0) - self.first;
        self.places.clear();
        self.places.resize(most as usize + 1, None);
        // The first one if two had the same number
        for (place, unit) in self.all.iter().enumerate().rev() {
            self.places[(unit.id().0 - self.first) as usize] = Some(place as u32);
        }
        self.briefs.clear();
        self.briefs.resize(count, Brief::NOTHING);
        self.notices.clear();
        self.notices.resize(count, None);
        self.at_war.clear();
        self.at_war.resize(count, 0);
        self.crowds.clear();
        self.kinds.clear();
        self.members.clear();
        self.crowd_of.clear();
        self.crowd_of.resize(count, usize::MAX);
        self.is_gathered = false;
        for due in &mut self.due {
            due.clear();
            due.resize(count, 0);
            due.resize(whole_groups(count), u32::MAX);
        }
        self.gaits.clear();
        self.gaits.resize(count, Gait::Acts);
        self.minds.clear();
        self.minds.resize(count, Mind::Thinks);
        self.strides.clear(count);
        self.halted = None;
        self.counts = [0; Mark::COUNT];
        self.marked.clear(count);
        self.touched.clear();
        self.touched.extend(0..count);
        self.is_touched.clear();
        self.is_touched.resize(count, true);
        self.is_touched.resize(whole_groups(count), false);
        done
    }

    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, Unit> {
        (0..self.all.len()).for_each(|index| self.touch(index));
        self.all.iter_mut()
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut Unit> {
        (index < self.all.len()).then(|| &mut self[index])
    }

    pub fn first_mut(&mut self) -> Option<&mut Unit> {
        self.get_mut(0)
    }

    pub fn find(&self, id: AgentId) -> Option<usize> {
        if self.is_careful {
            return self.all.iter().position(|unit| unit.id() == id);
        }
        let place = self.places.get(id.0.checked_sub(self.first)? as usize)?;
        place.map(|place| place as usize)
    }

    fn touch(&mut self, index: usize) {
        if let Some(is_touched) = self.is_touched.get_mut(index)
            && !std::mem::replace(is_touched, true)
        {
            self.touched.push(index);
            if self.gaits[index] == Gait::Straight {
                self.all[index].ends_strides();
            }
            self.marked.touch(index);
            for due in &mut self.due {
                due[index] = 0;
            }
            self.gaits[index] = Gait::Acts;
            self.minds[index] = Mind::Thinks;
        }
    }

    /// It begins to act, and whoever does not walk then has no speed. Returns whether it had one: see [`Self::has_acted`].
    pub fn halts(&mut self, index: usize) -> bool {
        let was_moving = self.all[index].is_moving();
        if was_moving {
            self.all[index].agent.velocity = (0.0, 0.0);
            self.halted = Some(index);
        }
        was_moving
    }

    /// If it walked and still does, all that is written down about it stays as it was, unless somebody has looked at it in between.
    pub fn has_acted(&mut self, index: usize, was_moving: bool) {
        let is_known = self.halted.take() == Some(index);
        let is_moving = self.all.get(index).is_some_and(Unit::is_moving);
        if was_moving != is_moving || is_moving && !is_known {
            self.touch(index);
        }
    }

    /// It has gone elsewhere, on foot.
    pub fn has_moved(&mut self, index: usize) {
        if !self.is_touched[index] {
            let at = self.all[index].agent.position;
            self.strides.place(index, at);
            self.keeps_in_crowd(index, at);
        }
    }

    /// For changes that make no difference to anything that is written down here about it, now or in the next steps.
    pub fn quietly(&mut self, index: usize) -> &mut Unit {
        &mut self.all[index]
    }

    pub fn brief(&mut self, index: usize) -> Brief {
        if self.is_touched[index] {
            self.look_at(index);
            self.touched.retain(|it| *it != index);
        }
        self.briefs[index]
    }

    fn look_at_touched(&mut self) {
        while let Some(index) = self.touched.pop() {
            self.look_at(index);
        }
    }

    fn look_at(&mut self, index: usize) {
        self.is_touched[index] = false;
        self.halted.take_if(|it| *it == index);
        let unit = &self.all[index];
        let new = match self.is_careful {
            true => Brief::unsure(unit),
            false => Brief::of(unit),
        };
        let body = Body::of(unit);
        self.notices[index] = notices(unit);
        self.at_war[index] = unit.at_war;
        let at = unit.agent.position;
        self.strides.place(index, at);
        self.joins(index, body, unit.group(), at);
        self.gaits[index] = new.gait;
        self.minds[index] = new.mind;
        let times = [
            (Due::Fight, new.fights_at.min(new.haunts_at)),
            (Due::End, new.ends_at),
            (Due::Work, new.works_at),
            (Due::Hear, new.hears_at),
            (Due::Go, new.goes_at),
            (Due::Fade, new.fades_at),
        ];
        for (due, at) in times {
            let at = millis(at);
            self.due[due as usize][index] = at;
            self.soonest[due as usize] = self.soonest[due as usize].min(at);
        }
        let old = std::mem::replace(&mut self.briefs[index], new).marks;
        if !self.is_careful {
            self.marked.is_known(index);
        }
        let mut others = old ^ new.marks;
        while others != 0 {
            let mark = others.trailing_zeros();
            let count = &mut self.counts[mark as usize];
            let is_so = new.marks & 1 << mark != 0;
            if is_so {
                *count += 1;
            } else {
                *count -= 1;
            }
            self.marked.set(mark as usize, index, is_so);
            others &= others - 1;
        }
    }

    pub fn is_there(&mut self, mark: Mark) -> bool {
        self.look_at_touched();
        self.counts[mark as usize] > 0
    }

    /// Everybody with this mark, and perhaps some others. It is much faster than to look at everybody.
    pub fn with(&self, mark: Mark) -> impl Iterator<Item = (usize, &Unit)> {
        let those = self.marked.with(mark);
        those.map(|index| (index, &self.all[index]))
    }

    /// The same, but only those with places in this range.
    pub fn with_among(
        &self,
        mark: Mark,
        range: Range<usize>,
    ) -> impl Iterator<Item = (usize, &Unit)> {
        let those = self.marked.with_among(mark, range);
        those.map(|index| (index, &self.all[index]))
    }

    /// All of a group, in their order.
    pub fn of_group(&mut self, group: u32) -> Vec<usize> {
        self.look_at_touched();
        let crowds = self.crowds.iter().zip(&self.members);
        let of_it = crowds.filter(|(crowd, _)| crowd.group == Some(group));
        let mut those: Vec<_> = of_it.flat_map(|(_, members)| members).copied().collect();
        those.sort_unstable();
        those
    }

    pub fn party(&self) -> impl Iterator<Item = &Unit> {
        let party = self.with(Mark::Party).map(|(_, unit)| unit);
        party.filter(|unit| unit.is_party())
    }

    /// Everybody who is not further away than this, and perhaps some others. It is much faster than to look at everybody.
    pub fn near(&self, at: Position, within: f32) -> impl Iterator<Item = (usize, &Unit)> {
        // Rounding never makes it look further away than it is
        let within = if self.is_careful {
            f32::INFINITY
        } else {
            within + 1.0
        };
        let (places, _) = self.strides.places().as_chunks::<GROUP>();
        let (is_touched, _) = self.is_touched.as_chunks::<GROUP>();
        let groups = places
            .iter()
            .zip(is_touched)
            .map(move |(places, is_touched)| {
                let mut those = [false; GROUP];
                for ((is_one, it), is_touched) in those.iter_mut().zip(places).zip(is_touched) {
                    let is_near = ((it.x - at.x).abs() <= within) & ((it.y - at.y).abs() <= within);
                    *is_one = is_near | is_touched;
                }
                those
            });
        let all = groups
            .enumerate()
            .flat_map(|(group, those)| Each(bits(those)).map(move |place| GROUP * group + place));
        all.filter_map(|index| Some((index, self.all.get(index)?)))
    }

    /// The first one from this place on, and before `end`, for whom it is time. It is also somebody who was changed or for whom it is
    /// time in less than a millisecond, so it has to be looked at whether it is time.
    pub fn next(&mut self, due: Due, from: usize, end: usize, now: Duration) -> Option<usize> {
        let now = millis(now);
        if from == 0 && self.is_careful {
            (0..self.all.len()).for_each(|index| self.touch(index));
        }
        if from == 0 {
            self.look_at_touched();
            if self.soonest[due as usize] > now {
                return None;
            }
            let least = self.due[due as usize]
                .iter()
                .fold(u32::MAX, |least, at| least.min(*at));
            self.soonest[due as usize] = least;
            if least > now {
                return None;
            }
        }
        let (groups, _) = self.due[due as usize].as_chunks::<GROUP>();
        let first = from / GROUP;
        let mut groups = groups.iter().enumerate().skip(first);
        let next = groups.find_map(|(group, times)| {
            let mut those = [false; GROUP];
            for (is_one, at) in those.iter_mut().zip(times) {
                *is_one = *at <= now;
            }
            let before = if group == first { from % GROUP } else { 0 };
            let next = Each(bits(those) & u64::MAX << before).next()?;
            Some(GROUP * group + next)
        });
        next.filter(|index| *index < end.min(self.all.len()))
    }

    pub fn is_time(&mut self, due: Due, now: Duration) -> bool {
        self.look_at_touched();
        self.next(due, 0, self.all.len(), now).is_some()
    }

    /// The first one from this place on who has something to decide. Those who doze have it at one of `TURNS` times.
    pub fn next_mind(&self, from: usize, end: usize, turn: usize, now: Duration) -> Option<usize> {
        let end = end.min(self.minds.len());
        (from..end).find(|&index| match self.minds[index] {
            Mind::Rests => false,
            Mind::Dozes(until) => until <= now || (turn + index).is_multiple_of(TURNS),
            Mind::Thinks => true,
        })
    }

    /// It belongs to this crowd now.
    fn joins(&mut self, index: usize, body: Body, group: Option<u32>, at: Position) {
        let is_own = |it: &Crowd| it.body == body && it.group == group;
        if !self.crowds.get(self.crowd_of[index]).is_some_and(is_own) {
            if let Some(members) = self.members.get_mut(self.crowd_of[index]) {
                members.retain(|it| *it != index);
            }
            let known = self.crowds.iter().position(is_own);
            let crowd = known.unwrap_or_else(|| {
                self.crowds.push(Crowd::new(body, group, at));
                self.members.push(Vec::new());
                self.crowds.len() - 1
            });
            self.members[crowd].push(index);
            self.crowd_of[index] = crowd;
            // They are not that calm any more, nor is anybody else
            self.is_gathered = false;
        }
        self.keeps_in_crowd(index, at);
    }

    /// Whoever leaves the place of its crowd can come near others.
    fn keeps_in_crowd(&mut self, index: usize, at: Position) {
        let crowd = &mut self.crowds[self.crowd_of[index]];
        if !crowd.has(at) {
            crowd.reaches(at);
            self.is_gathered = false;
        }
    }

    /// Finds out which crowds are near each other. That counts until somebody leaves the place of its crowd, and everybody has room
    /// for a few steps.
    pub fn gather(&mut self) {
        self.look_at_touched();
        for crowd in &mut self.crowds {
            *crowd = Crowd {
                low: Position::new(f32::INFINITY, f32::INFINITY),
                high: Position::new(f32::NEG_INFINITY, f32::NEG_INFINITY),
                ..*crowd
            };
        }
        for (index, crowd) in self.crowd_of.iter().enumerate() {
            self.crowds[*crowd].reaches(self.strides.at(index));
        }
        let notices = self.notices.iter().copied().flatten();
        self.most_within = notices.fold(super::bodies::LOOKS, f32::max) + 1.0;
        // There are many crowds, but only a few kinds of them
        let kinds = &mut self.kinds;
        kinds.iter_mut().for_each(|(_, own)| own.clear());
        for (index, crowd) in self.crowds.iter().enumerate() {
            match kinds.iter_mut().find(|(body, _)| *body == crowd.body) {
                Some((_, own)) => own.push(index),
                None => kinds.push((crowd.body, vec![index])),
            }
        }
        for index in 0..self.crowds.len() {
            let own = self.crowds[index];
            let others = self
                .kinds
                .iter()
                .filter(|(body, _)| own.body.could_fight(*body));
            let mut others = others.flat_map(|(_, others)| others);
            let is_near =
                others.any(|it| self.crowds[*it].is_near(own.low, own.high, self.most_within));
            self.crowds[index].is_calm = !is_near;
        }
        self.is_gathered = true;
        self.gathered = 0;
    }

    /// Those whose crowd is not calm, in their order. All others notice nobody.
    pub fn not_calm(&self) -> Vec<usize> {
        let all = self.crowd_of.iter().enumerate();
        let is_calm = |crowd: usize| self.is_gathered && self.crowds[crowd].is_calm;
        let those = all.filter(|(_, crowd)| self.is_careful || !is_calm(**crowd));
        those.map(|(index, _)| index).collect()
    }

    /// Whether somebody whom a foe has not noticed yet is so close that it could do so.
    pub fn may_notice(&mut self, index: usize) -> bool {
        self.look_at_touched();
        let at_war = self.at_war[index];
        // Something more, because this is a square
        self.notices[index].is_some_and(|within| {
            self.is_careful || self.has_near(index, within + 1.0, |it| !it.is_among(at_war))
        })
    }

    /// Whether somebody is so close to this one that they could be in each other's way.
    fn has_near(&mut self, index: usize, within: f32, which: impl Fn(Body) -> bool) -> bool {
        self.look_at_touched();
        let is_calm = self.is_gathered && self.crowds[self.crowd_of[index]].is_calm;
        if is_calm && within <= self.most_within {
            return false;
        }
        let own = self.crowds[self.crowd_of[index]].body;
        let at = self.strides.at(index);
        let is_meant = |body: Body| own.could_fight(body) && which(body);
        let is_near = |crowd: usize| {
            self.crowds[crowd].is_near(at, at, within)
                && self.members[crowd]
                    .iter()
                    .any(|other| self.strides.is_near(*other, at, within))
        };
        if self.is_gathered {
            let mut kinds = self.kinds.iter().filter(|(body, _)| is_meant(*body));
            return kinds.any(|(_, crowds)| crowds.iter().any(|it| is_near(*it)));
        }
        let mut crowds = self.crowds.iter().enumerate();
        crowds.any(|(crowd, it)| is_meant(it.body) && is_near(crowd))
    }

    /// [`super::World::fight_on`] has looked at it. If that has changed nothing, there is no need to do so again soon.
    pub fn has_fought(&mut self, index: usize) {
        if self.is_touched.get(index) == Some(&false) {
            let brief = &mut self.briefs[index];
            brief.fights_at = brief.rests_until;
            self.due[Due::Fight as usize][index] = millis(brief.fights_at.min(brief.haunts_at));
        }
    }

    /// [`super::World::end_staying`] has looked at it. If nothing has ended, that can only be later than it was written down here.
    pub fn has_kept(&mut self, index: usize) {
        if self.is_touched.get(index) == Some(&false) && self.briefs[index].ends_at > Duration::ZERO
        {
            let unit = &self.all[index];
            let at = ends_at(unit, unit.stays());
            self.briefs[index].ends_at = at;
            let at = millis(at);
            self.due[Due::End as usize][index] = at;
            self.soonest[Due::End as usize] = self.soonest[Due::End as usize].min(at);
        }
    }

    /// Its health and energy change a bit, as they do all the time. To be followed by [`Self::has_recovered`].
    pub fn recovers(&mut self, index: usize) -> &mut Unit {
        if self.brief(index).goes_by_health {
            self.touch(index);
        }
        &mut self.all[index]
    }

    /// That matters only when it could be well now.
    pub fn has_recovered(&mut self, index: usize) {
        let unit = &self.all[index];
        if has_all(unit) && is_well(unit, unit.stays(), unit.slots()) {
            self.touch(index);
        }
    }

    /// For a foe without a fight, when only what it has in mind about its patrol changes. To be followed by [`Self::has_planned`].
    pub fn plans(&mut self, index: usize) -> &mut Unit {
        &mut self.all[index]
    }

    pub fn has_planned(&mut self, index: usize) {
        if !self.is_careful && self.is_touched.get(index) == Some(&false) {
            let mind = mind(&self.all[index], self.briefs[index].is_well);
            self.briefs[index].mind = mind;
            self.minds[index] = mind;
        }
    }

    /// Nothing on it does what it does each second before this time.
    pub fn works_again(&mut self, index: usize, at: Duration) {
        if !self.is_careful && self.is_touched.get(index) == Some(&false) {
            self.briefs[index].works_at = at;
            self.due[Due::Work as usize][index] = millis(at);
        }
    }

    /// It has taken an ordinary step, and takes the same ones as long as `straight` holds.
    pub fn goes_straight_on(&mut self, index: usize, straight: Straight) {
        if self.is_careful {
            return;
        }
        self.brief(index);
        self.gaits[index] = Gait::Straight;
        self.strides.begin(index, straight);
    }

    /// Everybody who walks straight on takes the next step, one after the other: see [`Self::next_act`].
    pub fn prepare_strides(&mut self) {
        self.gathered += 1;
        let gaits = self.gaits.iter().enumerate();
        let straight = gaits.filter(|(_, gait)| **gait == Gait::Straight);
        self.strides.prepare(straight.map(|(index, _)| index));
    }

    /// The first one from this place on who has something else to do than to walk straight on. All before it who do that take the next
    /// step. `looks` is how far away they see somebody in their way.
    pub fn next_act(
        &mut self,
        from: usize,
        end: usize,
        now: Duration,
        looks: f32,
    ) -> Option<usize> {
        // One fewer once the player has picked something up
        for index in from..end.min(self.all.len()) {
            let acts = match self.gaits[index] {
                Gait::Stands => false,
                Gait::Straight => {
                    let goes_on = self.stride(index, now, looks);
                    if !goes_on {
                        self.gaits[index] = Gait::Acts;
                        self.all[index].ends_strides();
                    }
                    !goes_on
                }
                Gait::Acts => self.brief(index).gait == Gait::Acts,
            };
            if acts {
                return Some(index);
            }
        }
        None
    }

    /// The next step of somebody who walks straight on. False if it has to look where it goes.
    fn stride(&mut self, index: usize, now: Duration, looks: f32) -> bool {
        let looks_now = self.strides.looks_at(index) <= now;
        if looks_now && self.has_near(index, looks, |_| true) {
            return false;
        }
        let from = self.strides.at(index);
        let Some(to) = self.strides.step(index) else {
            return false;
        };
        let unit = &mut self.all[index];
        unit.step_from = Some(from);
        unit.agent.position = to;
        if looks_now {
            unit.around.has_looked(now);
            self.strides.look_again(index, now);
        }
        // Nobody gets further than the room around everybody in a few steps
        if self.gathered > AHEAD || self.strides.is_fast(index) {
            self.keeps_in_crowd(index, to);
        }
        true
    }
}

impl Deref for Units {
    type Target = [Unit];

    fn deref(&self) -> &[Unit] {
        &self.all
    }
}

impl<I: SliceIndex<[Unit]>> Index<I> for Units {
    type Output = I::Output;

    fn index(&self, index: I) -> &I::Output {
        &self.all[index]
    }
}

impl IndexMut<usize> for Units {
    fn index_mut(&mut self, index: usize) -> &mut Unit {
        self.touch(index);
        &mut self.all[index]
    }
}

impl<'a> IntoIterator for &'a mut Units {
    type Item = &'a mut Unit;
    type IntoIter = std::slice::IterMut<'a, Unit>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl Extend<Unit> for Units {
    fn extend<T: IntoIterator<Item = Unit>>(&mut self, more: T) {
        self.change(|all| all.extend(more));
    }
}

impl Body {
    const NOBODY: Self = Self {
        camp: 0,
        against: 0,
    };

    fn of(unit: &Unit) -> Self {
        if !unit.is_up() || unit.agent.kind != AgentKind::Living {
            return Self::NOBODY;
        }
        match unit.role {
            // It depends on who comes
            Role::Npc { .. } => Self {
                camp: !0,
                against: !0,
            },
            _ => {
                let (camp, against) = unit.side.camps();
                Self { camp, against }
            }
        }
    }

    /// Whether everybody like this is certainly in one of these camps.
    fn is_among(self, camps: u32) -> bool {
        self.camp != !0 && self.camp & !camps == 0
    }

    /// Perhaps, if this is true. Certainly not, if it is not.
    fn could_fight(self, other: Self) -> bool {
        (self.against & other.camp) | (other.against & self.camp) != 0
    }
}

impl Crowd {
    fn new(body: Body, group: Option<u32>, at: Position) -> Self {
        Self {
            body,
            group,
            low: at,
            high: at,
            is_calm: false,
        }
    }

    fn has(&self, at: Position) -> bool {
        (at.x >= self.low.x) & (at.x <= self.high.x) & (at.y >= self.low.y) & (at.y <= self.high.y)
    }

    /// Now also to there, with some room around it.
    fn reaches(&mut self, at: Position) {
        self.low.x = self.low.x.min(at.x - ROOM);
        self.low.y = self.low.y.min(at.y - ROOM);
        self.high.x = self.high.x.max(at.x + ROOM);
        self.high.y = self.high.y.max(at.y + ROOM);
    }

    /// Whether it comes this close to another rectangle, along both sides.
    fn is_near(&self, low: Position, high: Position, within: f32) -> bool {
        // Rounding never makes it look further away than it is
        let within = within + 1.0;
        (high.x > self.low.x - within)
            & (low.x < self.high.x + within)
            & (high.y > self.low.y - within)
            & (low.y < self.high.y + within)
    }
}

/// The computer looks at so many at once.
const GROUP: usize = 16;

/// All lists that are looked through in groups are filled up to whole ones.
pub(super) fn whole_groups(count: usize) -> usize {
    count.next_multiple_of(GROUP)
}

fn bits(those: [bool; GROUP]) -> u64 {
    let bytes = u128::from_le_bytes(those.map(u8::from));
    // Brings the lowest bits of all bytes together: those of each half in its highest byte
    let half = |bytes: u64| bytes.wrapping_mul(0x0102_0408_1020_4080) >> 56;
    half(bytes as u64) | half((bytes >> 64) as u64) << 8
}

/// The places of the bits that are set, one after the other.
struct Each(u64);

impl Iterator for Each {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        let next = self.0;
        self.0 &= next.wrapping_sub(1);
        (next != 0).then(|| next.trailing_zeros() as usize)
    }
}

/// Who has which marks, with one bit for each of them.
#[derive(Default)]
struct Marked {
    /// For 64 units each.
    marks: Vec<[u64; Mark::COUNT]>,
    /// Those whom somebody has changed. They could have any mark now.
    touched: Vec<u64>,
}

impl Marked {
    /// Nothing is known about any of so many.
    fn clear(&mut self, count: usize) {
        let words = count.div_ceil(64);
        self.marks.clear();
        self.marks.resize(words, [0; Mark::COUNT]);
        self.touched.clear();
        self.touched.resize(words, 0);
        (0..count).for_each(|index| self.touch(index));
    }

    fn touch(&mut self, index: usize) {
        self.touched[index / 64] |= 1 << (index % 64);
    }

    fn is_known(&mut self, index: usize) {
        self.touched[index / 64] &= !(1 << (index % 64));
    }

    fn set(&mut self, mark: usize, index: usize, is_so: bool) {
        let marks = &mut self.marks[index / 64][mark];
        let bit = 1 << (index % 64);
        *marks = if is_so { *marks | bit } else { *marks & !bit };
    }

    /// Those with this mark or with any, in their order.
    fn with(&self, mark: Mark) -> impl Iterator<Item = usize> {
        let words = self.marks.iter().zip(&self.touched).enumerate();
        words.flat_map(move |(word, (marks, touched))| {
            Each(marks[mark as usize] | touched).map(move |place| 64 * word + place)
        })
    }

    fn with_among(&self, mark: Mark, range: Range<usize>) -> impl Iterator<Item = usize> {
        let words = range.start / 64..range.end.div_ceil(64).min(self.marks.len());
        words.flat_map(move |word| {
            let before = range.start.saturating_sub(64 * word).min(63);
            let after = (64 * (word + 1)).saturating_sub(range.end).min(63);
            let all = u64::MAX << before & u64::MAX >> after;
            let those = (self.marks[word][mark as usize] | self.touched[word]) & all;
            Each(those).map(move |place| 64 * word + place)
        })
    }
}

/// Rounded down, so that nobody is late. 49 days are enough for any run.
fn millis(at: Duration) -> u32 {
    let more = at.as_secs().saturating_mul(1_000);
    let millis = more.saturating_add(at.subsec_millis().into());
    u32::try_from(millis).unwrap_or(u32::MAX)
}

/// How far away a foe that is up notices somebody.
fn notices(unit: &Unit) -> Option<f32> {
    match &unit.role {
        Role::Foe { kind, .. } if unit.is_up() && !unit.is_passive() => Some(kind.notices),
        _ => None,
    }
}

impl Brief {
    const NOTHING: Self = Self {
        gait: Gait::Acts,
        mind: Mind::Thinks,
        is_well: false,
        goes_by_health: true,
        fights_at: Duration::ZERO,
        rests_until: Duration::ZERO,
        haunts_at: Duration::ZERO,
        ends_at: Duration::ZERO,
        works_at: Duration::ZERO,
        hears_at: Duration::ZERO,
        goes_at: Duration::ZERO,
        fades_at: Duration::ZERO,
        marks: 0,
    };

    /// Everything could happen to it now, except that nothing does to the dead in a fight, and that nothing ends if nothing is there.
    fn unsure(unit: &Unit) -> Self {
        let fights_at = match unit.is_up() {
            true => Duration::ZERO,
            false => Duration::MAX,
        };
        Self {
            fights_at,
            haunts_at: fights_at,
            works_at: match unit.fighter.is_some() {
                true => fights_at,
                false => Duration::MAX,
            },
            ends_at: match unit.staying.is_empty() {
                true => Duration::MAX,
                false => Duration::ZERO,
            },
            marks: Self::of(unit).marks,
            ..Self::NOTHING
        }
    }

    fn of(unit: &Unit) -> Self {
        let stays = unit.stays();
        let slots = unit.slots();
        let is_up = unit.is_up();
        let does_something = unit.cast.is_some() || unit.doing != Doing::Nothing;
        let rests_until = match is_up {
            true => rests_until(unit, stays, slots),
            false => Duration::MAX,
        };
        let is_well = is_well(unit, stays, slots);
        let acts = unit.agent.velocity != (0.0, 0.0) || is_up && does_something;
        let told = unit.told.iter().map(|it| it.at).min();
        Self {
            gait: if acts { Gait::Acts } else { Gait::Stands },
            mind: mind(unit, is_well),
            is_well,
            goes_by_health: stays.goes_by_health
                || unit.fighter.as_ref().is_some_and(|it| {
                    let mut all = it.more_health.iter().chain(&it.more_energy);
                    it.needs_rest || all.any(|(when, _)| goes_by_health(*when))
                }),
            fights_at: match changes(unit, stays) && is_up {
                true => Duration::ZERO,
                false => rests_until,
            },
            rests_until,
            haunts_at: haunts_at(unit).filter(|_| is_up).unwrap_or(Duration::MAX),
            ends_at: ends_at(unit, stays),
            // At first it only has to be found out when
            works_at: match stays.works_each_second && is_up && unit.fighter.is_some() {
                true => Duration::ZERO,
                false => Duration::MAX,
            },
            hears_at: match unit.cast {
                Some(_) => Duration::ZERO,
                None => told.unwrap_or(Duration::MAX),
            },
            goes_at: goes_at(unit),
            fades_at: fades_at(unit),
            marks: marks(unit, stays),
        }
    }
}

fn mind(unit: &Unit, is_well: bool) -> Mind {
    if !unit.is_up() {
        return Mind::Rests;
    }
    if !is_well {
        return Mind::Thinks;
    }
    match &unit.role {
        Role::Foe { kind, awake: false } => match unit.doing {
            Doing::Walk(_) | Doing::Nothing => Mind::Dozes(kind.patrols_at(unit.doing)),
            _ => Mind::Thinks,
        },
        Role::Hero { .. } | Role::Foe { .. } | Role::Companion { .. } | Role::Summoned { .. } => {
            Mind::Thinks
        }
        Role::Player
        | Role::Npc { .. }
        | Role::Item { .. }
        | Role::Chest { .. }
        | Role::Object(_)
        | Role::Brazier { .. }
        | Role::Web(_) => Mind::Rests,
    }
}

/// When something ends that stays on it, or something has to be done about what the client shows of it.
fn ends_at(unit: &Unit, stays: StayNote) -> Duration {
    if unit.staying.is_empty() {
        return Duration::MAX;
    }
    if unit.agent.effects != unit.effects_shown(stays.shown) {
        return Duration::ZERO;
    }
    let ends = unit.staying.iter().map(|it| match it.stay.only_while {
        Some(_) => Duration::ZERO,
        None => it.until,
    });
    ends.min().unwrap_or(Duration::MAX)
}

/// When it is called dead, or its body goes.
fn goes_at(unit: &Unit) -> Duration {
    let is_dead = unit.agent.is_dead();
    if is_dead && unit.leaves_nothing() {
        return Duration::ZERO;
    }
    let Some(fell_at) = unit.fell_at else {
        return Duration::MAX;
    };
    match () {
        () if !is_dead => fell_at + FALL_TIME,
        () if unit.stays_dead() => Duration::MAX,
        () => fell_at + CORPSE_TIME,
    }
}

fn fades_at(unit: &Unit) -> Duration {
    let ends = unit
        .effects
        .iter()
        .filter_map(|it| Some(it.began + it.duration?));
    ends.min().unwrap_or(Duration::MAX)
}

fn marks(unit: &Unit, stays: StayNote) -> u32 {
    [
        (Mark::Failed, unit.fails_mission()),
        (
            Mark::Called,
            matches!(unit.role, Role::Summoned { until: Some(_), .. }),
        ),
        (Mark::LeftToKill, unit.is_left_to_kill()),
        (Mark::Spreads, stays.spreads),
        (Mark::Spirit, unit.spirit.is_some()),
        (
            Mark::HasPet,
            unit.fighter.as_ref().is_some_and(|it| it.pet.is_some()),
        ),
        (Mark::Party, unit.is_party()),
        (Mark::AwakeFoe, unit.is_awake_foe()),
        (Mark::Minion, unit.minion.is_some()),
        (Mark::LivingFoe, unit.is_foe() && unit.is_up()),
        (Mark::Held, !unit.staying.is_empty()),
        (Mark::KeptUp, stays.is_kept_up),
        (Mark::Overcast, unit.overcast > 0.0),
        (Mark::Casts, unit.cast.is_some() || unit.last_cast.is_some()),
    ]
    .into_iter()
    .fold(0, |all, (mark, is_so)| {
        all | if is_so { mark.bit() } else { 0 }
    })
}

/// Whether [`super::World::fight_on`] has to find out what is true for it now.
fn changes(unit: &Unit, stays: StayNote) -> bool {
    let fighter = unit.fighter.as_ref();
    stays.changes_it
        || unit.own_skills.is_some()
        || unit.own_side.is_some()
        || unit.other_ranks.is_some()
        || unit.more_energy_of_held() != 0
        || unit.for_now != (0, 0)
        || unit.wound > 0.0
        || fighter.is_some_and(|it| it.needs_rest || !it.more_health.is_empty())
}

/// When something happens to it in a fight, if nobody does anything to it before. At once if that depends on others.
fn rests_until(unit: &Unit, stays: StayNote, slots: SlotNote) -> Duration {
    let depends = |all: &[(While, u32)]| all.iter().any(|(when, _)| !is_steady(*when));
    let fighter = unit.fighter.as_ref();
    let is_restless = slots.has_copies
        || stays.is_restless
        || !unit.struck.is_empty()
        || fighter.is_some_and(|it| depends(&it.more_health) || depends(&it.more_energy));
    if is_restless {
        return Duration::ZERO;
    }
    let stands_up = Some(unit.down_until).filter(|at| *at > Duration::ZERO);
    let lands = unit.swing.map(|it| it.lands);
    let next = [stands_up, lands].into_iter().flatten().min();
    next.unwrap_or(Duration::MAX)
}

/// When it does something as a spirit.
fn haunts_at(unit: &Unit) -> Option<Duration> {
    let state = unit.spirit.as_ref()?;
    let is = &state.is;
    let does = is.heals_ally.is_some()
        || is.heals_party.is_some()
        || is.hurts_foes.is_some()
        || !is.attacks.is_empty();
    Some(match does {
        true => state.until.min(unit.next_hit),
        false => state.until,
    })
}

fn has_all(unit: &Unit) -> bool {
    unit.health == unit.max_health as f32 && unit.energy == unit.max_energy as f32
}

/// Whether [`super::World::recover`] changes nothing about it, now and later.
fn is_well(unit: &Unit, stays: StayNote, slots: SlotNote) -> bool {
    let has_all = has_all(unit);
    let Some(fighter) = &unit.fighter else {
        let heals = match &unit.role {
            Role::Foe { kind, .. } => kind.heals >= 0.0,
            _ => true,
        };
        return has_all && heals;
    };
    let usual = |pips: f32| pips.clamp(-MOST_PIPS, MOST_PIPS);
    has_all
        && unit.max_health > 0
        && fighter.health_pips >= 0.0
        && fighter.energy_pips >= 0.0
        && unit.minion.is_none()
        && unit.overcast == 0.0
        && !stays.is_felt
        && !slots.is_kept_up
        && !slots.has_adrenaline
        && unit.arrows == (usual(fighter.health_pips), usual(fighter.energy_pips))
}

/// Whether this can only become different when somebody does something to whoever it is about.
fn is_steady(when: While) -> bool {
    match when {
        While::Always
        | While::Enchanted(_)
        | While::NotEnchanted
        | While::Hexed
        | While::Suffering
        | While::Has(_)
        | While::HasHeard
        | While::Attacking
        | While::UsingSkill
        | While::HealthBelow(_)
        | While::HealthAbove(_)
        | While::Overcast
        | While::Without(_)
        | While::NotOvercast
        | While::HexedOrSuffering
        | While::Suffers(_)
        | While::NeitherHexedNorEnchanted
        | While::EnergyBelow(_)
        | While::Hexes(_)
        | While::HexesBelow(_)
        | While::Never => true,
        While::Spirits(_)
        | While::Minions(_)
        | While::MinionsBelow(_)
        | While::Pet
        | While::Recharging(_)
        | While::Moving
        | While::Standing
        | While::Down
        | While::Drunk
        | While::Sober
        | While::HasKilled(_) => false,
    }
}

fn goes_by_health(when: While) -> bool {
    matches!(
        when,
        While::HealthBelow(_) | While::HealthAbove(_) | While::EnergyBelow(_)
    )
}

/// Whether it changes whoever has it on, and whether its health and energy come and go because of it. All else only counts when
/// something else happens.
fn what_it_does(gives: &Gives) -> (bool, bool) {
    match gives {
        Gives::Capitulates
        | Gives::SetRanks(..)
        | Gives::MoreRanks(..)
        | Gives::MoreRanksOfSkills(..)
        | Gives::GoesBy(..)
        | Gives::Health(_)
        | Gives::HealthForEnchantments(_)
        | Gives::HealthForEnergy(_)
        | Gives::Energy(_)
        | Gives::InForm { .. } => (true, false),
        Gives::FormEnergy { .. } => (true, true),
        Gives::HealthPips(_)
        | Gives::MakerPips(_)
        | Gives::EnergyPips(_)
        | Gives::PipsForSuffering { .. }
        | Gives::DoubleUpkeep => (false, true),
        Gives::SlowerMove(_)
        | Gives::MovesAt(_)
        | Gives::SlowerAttack(_)
        | Gives::Armor(_)
        | Gives::SpecialArmor(_)
        | Gives::ArmorStanding(_)
        | Gives::Block(_)
        | Gives::LessDamage(_)
        | Gives::StrikeHarder(_)
        | Gives::StrikeTwice(_)
        | Gives::DaggersStrikeTwice(_)
        | Gives::ArrowsFaster(_)
        | Gives::SpellShotsFaster(_)
        | Gives::StrikesMore { .. }
        | Gives::StrikesAround(_)
        | Gives::EasyRituals
        | Gives::SpellFails
        | Gives::SpellOnAllyFails
        | Gives::FasterMove(_)
        | Gives::FasterAttack(_)
        | Gives::FasterCast(..)
        | Gives::SlowerCast(..)
        | Gives::FasterSpellsOnIt(_)
        | Gives::FasterRecharge(..)
        | Gives::SlowerRecharge(..)
        | Gives::HalfRecharge(..)
        | Gives::Cheaper(..)
        | Gives::CheaperPercent(..)
        | Gives::CopiesNext(..)
        | Gives::Rooted
        | Gives::RepeatsHeard
        | Gives::HealsMore(..)
        | Gives::HealsPercent(_)
        | Gives::Survives(_)
        | Gives::Cannot(_)
        | Gives::NoAttacks
        | Gives::ArmorAgainst(..)
        | Gives::ArmorAgainstElements(_)
        | Gives::Immune(_)
        | Gives::LessPoints(_)
        | Gives::LessPointsAndStolen(_)
        | Gives::Limit(_)
        | Gives::MoreDamage(_)
        | Gives::LessDamageOf(..)
        | Gives::TurnsToHealth(_)
        | Gives::AllToHealth(_)
        | Gives::LessEachTime(_)
        | Gives::MakerTakes(..)
        | Gives::MinionTakes(_)
        | Gives::NoBlock
        | Gives::NoCritical
        | Gives::Miss(_)
        | Gives::Unblockable
        | Gives::UnblockableFor(_)
        | Gives::Pierce(_)
        | Gives::Critical(_)
        | Gives::StrikePercent(_)
        | Gives::DealsPercent(_)
        | Gives::StrikeAs(_)
        | Gives::MoreAdrenaline(_)
        | Gives::MoreHealing(_)
        | Gives::ConditionsLonger(_)
        | Gives::HexesLonger(_)
        | Gives::EnchantmentsLonger(_)
        | Gives::Longer(..)
        | Gives::LongerOnIt(..)
        | Gives::NoFasterMove
        | Gives::LiesFor(_)
        | Gives::LessForEnchantments(..)
        | Gives::RechargeLonger(..)
        | Gives::CastSooner(..)
        | Gives::StrikeHarderWith(..)
        | Gives::DealsLess(_)
        | Gives::DealsAtMost(_)
        | Gives::BlockAround { .. }
        | Gives::CriticalByMaker(_)
        | Gives::LessDamageFrom(..)
        | Gives::BlockShots(_)
        | Gives::TouchFails
        | Gives::MoreOvercast(_)
        | Gives::NoOvercast(_)
        | Gives::MoreSacrifice(_)
        | Gives::SureHitByMaker { .. }
        | Gives::AllDamageAs(_)
        | Gives::HitsItself { .. }
        | Gives::MissShots(_)
        | Gives::Absorbs(_)
        | Gives::DealsPercentAgainst(..)
        | Gives::LessFromCreature(..)
        | Gives::MoreAdrenalineFrom(..)
        | Gives::ArmorAgainstCreature(..)
        | Gives::StrikeHarderAgainst(..)
        | Gives::StrikesAsMount
        | Gives::Unseen
        | Gives::CannotDie
        | Gives::Invulnerable
        | Gives::Vulnerable
        | Gives::KnocksOut
        | Gives::OnOwnInitiative
        | Gives::ElementsPierce(_)
        | Gives::HealedMoreAlone { .. }
        | Gives::SpareEachSecond { .. } => (false, false),
    }
}

impl StayNote {
    fn of(all: &[Staying]) -> Self {
        let mut note = Self {
            changes_it: false,
            is_restless: false,
            is_felt: false,
            goes_by_health: false,
            works_each_second: false,
            is_kept_up: false,
            shown: 0,
            spreads: false,
        };
        for it in all {
            let stay = &it.stay;
            let on = stay.on.iter().map(|(when, _)| *when);
            for when in on.chain(stay.counts) {
                note.is_restless |= matches!(when, When::Moves | When::Apart(_));
            }
            note.works_each_second |= stay.works_each_second();
            note.is_kept_up |= is_kept_up(stay);
            let always = stay.gives.iter().map(|gives| (While::Always, gives));
            let sometimes = stay.gives_while.iter().map(|(when, gives)| (*when, gives));
            for (when, gives) in always.chain(sometimes) {
                let (changes_it, is_felt) = what_it_does(gives);
                note.changes_it |= changes_it;
                note.goes_by_health |= goes_by_health(when);
                // Such as only as long as it walks
                note.is_restless |= changes_it && !is_steady(when);
                note.is_felt |= is_felt;
            }
            // Weakness changes ranks, a deep wound the most health, and whoever holds something has no weapon in its hands
            note.changes_it |= stay.condition.is_some() || it.kind == SkillKind::Item;
            // What is used up goes as soon as it is felt
            note.is_felt |= stay.condition.is_some() || it.times == Some(0);
            note.shown |= shown_of(it);
            note.spreads |= spreads(stay);
        }
        note
    }
}

/// The bits that the client shows for it.
pub(super) fn shown_of(staying: &Staying) -> u32 {
    match (staying.stay.condition, staying.kind) {
        (Some(Condition::Bleeding), _) => Agent::EFFECT_CONDITION | Agent::EFFECT_BLEEDING,
        (Some(Condition::DeepWound), _) => Agent::EFFECT_CONDITION | Agent::EFFECT_DEEP_WOUND,
        (Some(Condition::Poison), _) => Agent::EFFECT_CONDITION | Agent::EFFECT_POISONED,
        (Some(_), _) => Agent::EFFECT_CONDITION,
        (None, SkillKind::Hex) => Agent::EFFECT_HEX,
        (None, SkillKind::Enchantment) => Agent::EFFECT_ENCHANTED,
        _ => 0,
    }
}

/// Whether it brings or costs its maker something as long as it stays.
fn is_kept_up(stay: &Stay) -> bool {
    let mut gives = stay.gives.iter();
    stay.upkeep > 0 || gives.any(|it| matches!(it, Gives::MakerPips(_)))
}

impl SlotNote {
    fn of(all: &[Slot]) -> Self {
        let mut deeds = all.iter().flat_map(|slot| &slot.skill.deeds);
        Self {
            has_copies: all.iter().any(|slot| slot.copied.is_some()),
            is_kept_up: deeds
                .any(|deed| matches!(&deed.what, Does::Leaves(stay) if is_kept_up(stay))),
            has_adrenaline: all.iter().any(|slot| slot.adrenaline > 0),
        }
    }
}

impl Unit {
    fn stays(&self) -> StayNote {
        self.staying.note(|staying| StayNote::of(staying))
    }

    fn slots(&self) -> SlotNote {
        self.skills.note(|slots| SlotNote::of(slots))
    }

    /// Whether anything that stays on it has to do with arrows of health or energy.
    pub(super) fn has_arrows_on(&self) -> bool {
        self.stays().is_felt
    }

    /// Whether one of its skills brings or costs something as long as it stays on others.
    pub(super) fn has_to_keep_up(&self) -> bool {
        self.slots().is_kept_up
    }

    /// What the client shows of the effects on it, if these stay on it.
    pub(super) fn effects_shown(&self, of_staying: u32) -> u32 {
        const SHOWN: u32 = Agent::EFFECT_BLEEDING
            | Agent::EFFECT_CONDITION
            | Agent::EFFECT_DEEP_WOUND
            | Agent::EFFECT_POISONED
            | Agent::EFFECT_HEX;
        let keeps_enchantment = matches!(&self.role, Role::Foe { kind, .. } if kind.enchanted);
        let goes = match keeps_enchantment {
            true => SHOWN,
            false => SHOWN | Agent::EFFECT_ENCHANTED,
        };
        self.agent.effects & !goes | of_staying
    }
}
