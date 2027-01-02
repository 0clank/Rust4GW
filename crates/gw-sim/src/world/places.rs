//! What the ground of a map does to those who are on it, such as ice, water or gas:
//! https://wiki.guildwars.com/wiki/Environment_effect

use std::sync::Arc;
use std::time::Duration;

use gw_core::{AgentId, Position, SkillId};

use super::fight::By;
use super::{THINK, World};
use crate::fight::{Deed, Immune, SkillKind, Stay};
use crate::ground::{Ground, Lake};
use crate::unit::Unit;

/// A condition that somebody has from the ground is given again when it has lasted for this long, and not all the time.
const CONDITION_AGAIN: Duration = Duration::from_secs(1);
/// The effect of ground that rests is shown again before this is over.
const SHOWN: Duration = Duration::from_secs(1);

/// Something that the ground of a map does in some places.
#[derive(Clone, Debug)]
pub struct GroundEffect {
    skill: SkillId,
    stays: Vec<Stay>,
    /// It ends when one leaves the place.
    ends_outside: bool,
    every: Option<Duration>,
    /// Then it comes again after any time between the two.
    every_at_most: Option<Duration>,
    /// So many of those who are there get it each time.
    percent: u32,
    /// It works for the first time, and then rests for the second one.
    rests: Option<(Duration, Duration)>,
    /// Happens to whoever comes there while it works, and to all who are there when it begins to work.
    at_first: Vec<Deed>,
    only_standing: bool,
    on_stepping: bool,
    is_deadly: bool,
    is_for: GroundFor,
    spots: Vec<Spot>,
}

/// A place that does something to those who step on it, with everybody who is there.
#[derive(Clone, Debug)]
pub(super) struct Trodden {
    effect: usize,
    spot: usize,
    /// When the first of them came, while it has not been empty since.
    since: Duration,
    by: Vec<AgentId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroundFor {
    /// But no spirits.
    All,
    Party,
    PartyAndPets,
    NoMinions,
    /// Also minions and allies.
    NoFoes,
}

#[derive(Clone, Debug)]
enum Spot {
    Circle {
        at: Position,
        radius: f32,
    },
    Heights {
        from: Option<Position>,
        low: f32,
        high: f32,
        /// Once the ground of the map is known.
        lake: Option<Lake>,
    },
}

impl GroundEffect {
    /// `skill` is the effect as the game numbers it.
    pub fn new(skill: SkillId, is_for: GroundFor) -> Self {
        Self {
            skill,
            stays: Vec::new(),
            ends_outside: false,
            every: None,
            every_at_most: None,
            percent: 100,
            rests: None,
            at_first: Vec::new(),
            only_standing: false,
            on_stepping: false,
            is_deadly: false,
            is_for,
            spots: Vec::new(),
        }
    }

    /// Whoever is there has it from itself in what is told about a run.
    pub fn skill(&self) -> SkillId {
        self.skill
    }

    /// Whoever is there has this on, for its time after it was given last.
    pub fn leaves(mut self, stay: Stay) -> Self {
        self.stays.push(stay);
        self
    }

    /// What it leaves ends on the way out, whatever its time is.
    pub fn ends_outside(mut self) -> Self {
        self.ends_outside = true;
        self
    }

    /// It comes only each time that so much time has passed.
    pub fn every(mut self, time: Duration) -> Self {
        self.every = Some(time);
        self
    }

    /// It comes at once, and again each time that any time between these two has passed, such as rocks that fall.
    pub fn now_and_then(mut self, least: Duration, most: Duration) -> Self {
        (self.every, self.every_at_most) = (Some(least), Some(most));
        self
    }

    /// Only so many percent of those who are there get it each time, by chance.
    pub fn hits(mut self, percent: u32) -> Self {
        self.percent = percent;
        self
    }

    /// It works for so long, does nothing for so long, and so on. Whoever is there still sees its effect meanwhile.
    pub fn rests(mut self, works: Duration, rests: Duration) -> Self {
        self.rests = Some((works, rests));
        self
    }

    /// This happens at once to whoever comes there, and not only after the first second.
    pub fn at_first(mut self, deed: Deed) -> Self {
        self.at_first.push(deed);
        self
    }

    /// Whether it does something so long after the party has come to the map.
    fn works_at(&self, since: Duration) -> bool {
        self.rests.is_none_or(|(works, rests)| {
            let round = (works + rests).as_millis().max(1);
            since.as_millis() % round < works.as_millis()
        })
    }

    /// Whoever moves at that moment does not get it.
    pub fn only_standing(mut self) -> Self {
        self.only_standing = true;
        self
    }

    /// Only whoever steps on it gets it, and not who stays there, such as from a trap. With [`GroundEffect::every`], all who
    /// are there get it again each time that so much time has passed since the first of them came.
    pub fn on_stepping(mut self) -> Self {
        self.on_stepping = true;
        self
    }

    /// Whoever still has it on when it comes again dies.
    pub fn deadly(mut self) -> Self {
        self.is_deadly = true;
        self
    }

    pub fn circle(mut self, at: Position, radius: f32) -> Self {
        self.spots.push(Spot::Circle { at, radius });
        self
    }

    /// All terrain between these heights, see [`Ground::terrain`], and only what can be reached from a point without leaving
    /// them, if there is one.
    pub fn heights(mut self, from: Option<Position>, low: f32, high: f32) -> Self {
        self.spots.push(Spot::Heights {
            from,
            low,
            high,
            lake: None,
        });
        self
    }

    pub(crate) fn find_lakes(&mut self, ground: Option<&Ground>) {
        for spot in &mut self.spots {
            if let Spot::Heights {
                from,
                low,
                high,
                lake,
            } = spot
            {
                *lake = ground.and_then(|it| it.lake(*from, *low, *high));
            }
        }
    }

    pub(super) fn is_of(&self, skills: &[u32]) -> bool {
        skills.contains(&self.skill.0)
    }

    pub(super) fn is_at(&self, ground: Option<&Ground>, position: Position, plane: u32) -> bool {
        let mut spots = self.spots.iter();
        spots.any(|spot| spot.has(ground, position, plane))
    }

    fn is_meant(&self, unit: &Unit) -> bool {
        let minion = unit.minion.as_ref();
        unit.can_be_hurt()
            && unit.spirit.is_none()
            && !(self.is_deadly && unit.is_immune(Immune::DeadlyGround))
            && !unit.withstands_ground(self.skill)
            && match self.is_for {
                GroundFor::All => true,
                GroundFor::Party => unit.is_party(),
                GroundFor::PartyAndPets => {
                    unit.is_party() || !unit.is_hostile() && minion.is_some_and(|it| it.is_pet)
                }
                GroundFor::NoMinions => minion.is_none_or(|it| it.is_pet),
                GroundFor::NoFoes => !unit.is_hostile(),
            }
    }
}

impl Spot {
    fn has(&self, ground: Option<&Ground>, position: Position, plane: u32) -> bool {
        match self {
            Spot::Circle { at, radius } => position.distance_to(*at) <= *radius,
            Spot::Heights { lake, .. } => ground
                .zip(lake.as_ref())
                .is_some_and(|(ground, lake)| ground.is_in(lake, position, plane)),
        }
    }
}

impl World {
    /// Gives the effects of the ground to those who are there, and takes them from those who have left.
    pub(super) fn tend_ground(&mut self) {
        if !self.now.as_millis().is_multiple_of(THINK.as_millis()) {
            return;
        }
        let fallen = self.ground_that_falls();
        let Some(map) = self.here().filter(|map| !map.ground_effects.is_empty()) else {
            return;
        };
        let on_map = self.now.saturating_sub(self.arrived_at);
        let since = on_map.as_millis();
        let mut given = Vec::new();
        let mut left = Vec::new();
        let mut resting = Vec::new();
        let (stepped, trodden) = self.stepped_on(&map.ground_effects, map.ground.as_ref());
        given.extend(stepped);
        for (place, effect) in map.ground_effects.iter().enumerate() {
            if effect.on_stepping {
                continue;
            }
            let is_time = match (effect.every, effect.every_at_most) {
                (Some(_), Some(_)) => fallen.contains(&place),
                (every, _) => {
                    every.is_none_or(|every| since.is_multiple_of(every.as_millis().max(1)))
                }
            };
            let has_ended = self.has_ended_ground(effect.skill);
            let works = effect.works_at(on_map);
            for (index, unit) in self.units.iter().enumerate() {
                if !effect.is_meant(unit) {
                    continue;
                }
                let agent = &unit.agent;
                let is_there =
                    !has_ended && effect.is_at(map.ground.as_ref(), agent.position, agent.plane);
                if is_there && !works {
                    resting.push((index, effect.skill));
                } else if is_there && is_time && !(effect.only_standing && unit.is_moving()) {
                    given.push((index, place));
                } else if !is_there && effect.ends_outside {
                    left.push((index, effect.skill));
                }
            }
        }
        self.trodden = trodden;
        for (index, skill) in left {
            self.end_ground_effect(index, skill);
        }
        for (index, skill) in resting {
            self.end_ground_effect(index, skill);
            if self.units[index].is_party() {
                self.affect(index, skill, SHOWN);
            }
        }
        for (index, place) in given {
            let effect = self.here().and_then(|map| map.ground_effects.get(place));
            if let Some(effect) = effect.cloned()
                && (effect.percent >= 100 || self.dice.roll() * 100.0 < effect.percent as f32)
            {
                self.give_ground_effect(index, &effect);
            }
        }
    }

    /// Which effects that come now and then do so now. Each begins as soon as the mission has it.
    fn ground_that_falls(&mut self) -> Vec<usize> {
        let Some(map) = self.here() else {
            return Vec::new();
        };
        let effects = map.ground_effects.iter().enumerate();
        let times = effects.filter_map(|(place, it)| Some((place, it.every?, it.every_at_most?)));
        let times: Vec<_> = times
            .filter(|(place, ..)| !self.has_ended_ground(map.ground_effects[*place].skill))
            .collect();
        let mut fallen = Vec::new();
        for (place, least, most) in times {
            if self.falls_next.get(&place).is_none_or(|at| *at <= self.now) {
                let waits = least + most.saturating_sub(least).mul_f32(self.dice.roll());
                self.falls_next.insert(place, self.now + waits);
                fallen.push(place);
            }
        }
        fallen
    }

    /// Who gets which effect now from ground that only works on stepping on it, and who is on it.
    fn stepped_on(
        &self,
        effects: &[Arc<GroundEffect>],
        ground: Option<&Ground>,
    ) -> (Vec<(usize, usize)>, Vec<Trodden>) {
        let mut given = Vec::new();
        let mut trodden = Vec::new();
        let on_stepping = effects.iter().enumerate().filter(|(_, it)| it.on_stepping);
        for (place, effect) in on_stepping {
            if self.has_ended_ground(effect.skill) {
                continue;
            }
            for (number, spot) in effect.spots.iter().enumerate() {
                let here = self.units.iter().enumerate().filter(|(_, unit)| {
                    let agent = &unit.agent;
                    effect.is_meant(unit) && spot.has(ground, agent.position, agent.plane)
                });
                let here: Vec<_> = here.map(|(index, unit)| (index, unit.id())).collect();
                if here.is_empty() {
                    continue;
                }
                let mut before = self.trodden.iter();
                let before = before.find(|it| (it.effect, it.spot) == (place, number));
                let since = before.map_or(self.now, |it| it.since);
                let passed = (self.now - since).as_millis();
                let is_time = effect
                    .every
                    .is_some_and(|every| passed.is_multiple_of(every.as_millis().max(1)));
                let is_new = |id| before.is_none_or(|it| !it.by.contains(id));
                let gets = here.iter().filter(|(_, id)| is_time || is_new(id));
                given.extend(gets.map(|(index, _)| (*index, place)));
                trodden.push(Trodden {
                    effect: place,
                    spot: number,
                    since,
                    by: here.into_iter().map(|(_, id)| id).collect(),
                });
            }
        }
        (given, trodden)
    }

    fn give_ground_effect(&mut self, index: usize, effect: &GroundEffect) {
        let now = self.now;
        let skill = effect.skill;
        let is_ours = |unit: &Unit| unit.staying.iter().any(|it| it.skill == skill);
        if effect.is_deadly && is_ours(&self.units[index]) {
            // https://wiki.guildwars.com/wiki/Death_Penalty: no penalty for it
            self.dies_free(index);
            return;
        }
        let is_new = !is_ours(&self.units[index]);
        let by = By {
            index,
            // Nobody can remove it
            cause: (skill, SkillKind::Other),
            holder: None,
        };
        for stay in &effect.stays {
            if stay.condition.is_none() {
                self.leave_in_zone(by, index, stay, stay.lasts);
                if self.units[index].is_party() {
                    self.affect(index, skill, stay.lasts);
                }
                continue;
            }
            let has_it = self.units[index].staying.iter().any(|it| {
                it.stay.condition == stay.condition && it.until + CONDITION_AGAIN > now + stay.lasts
            });
            if !has_it {
                self.leave_on(by, index, stay);
            }
        }
        if is_new && !effect.at_first.is_empty() {
            let by = By {
                holder: Some(index),
                ..by
            };
            let at = self.units[index].agent.position;
            self.perform_all(by, Some(index), at, &effect.at_first);
        }
    }

    /// Conditions stay.
    fn end_ground_effect(&mut self, index: usize, skill: SkillId) {
        let unit = &mut self.units[index];
        let before = unit.staying.len();
        let is_it = |it: &crate::fight::Staying| {
            it.skill == skill && it.kind == SkillKind::Other && it.stay.condition.is_none()
        };
        unit.staying.retain(|it| !is_it(it));
        if unit.staying.len() < before {
            unit.effects.retain(|it| it.skill != skill);
        }
    }
}
