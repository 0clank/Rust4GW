//! What only skills of single missions do: mounts, disguises, Dhuum, fist fights, hiding, changing sides and the like.

use std::sync::Arc;
use std::time::Duration;

use gw_core::{Position, SkillId, range};

use super::World;
use super::fight::By;
use crate::fight::{Deed, Does, Gives, Immune, LaidWhat, SkillKind, Stay, To, When, Which};
use crate::ms;
use crate::scenario::SimSkill;
use crate::unit::{Doing, Role, Unit};

/// https://wiki.guildwars.com/wiki/STAND_UP!: "If you are not at full Energy within 10 seconds, you will pass out!"
const STAND_UP: &str = "STAND UP!";
const STAND_UP_SKILL: SkillId = SkillId(2343);
const PASSES_OUT: Duration = ms(10_000);
/// Points until somebody is at rest. A guess: the game counts 20 for each use of Dhuum's Rest, and 10 for each of a Reaper.
const AT_REST: u32 = 1_000;
/// https://wiki.guildwars.com/wiki/The_Nightman_Cometh: "below 25% health"
const TIRED: f32 = 0.25;
/// Damage of the attacks of a mount with an axe, a hammer, a sword or a spear, with a scythe, and with everything else.
// https://wiki.guildwars.com/wiki/Desert_Wurm_(disguise) and https://wiki.guildwars.com/wiki/Devourer_skill
const MOUNT_STRIKES: (f32, f32, f32) = (55.0, 35.0, 40.0);
/// Longer than anybody plays.
const FOR_GOOD: Duration = Duration::from_secs(1_000_000);
/// How finely places are tried around somebody who is thrown.
const THROW_STEP: f32 = 50.0;
const THROW_DIRECTIONS: usize = 16;

impl World {
    /// What the party has from the beginning on this map, also after a resurrection.
    pub(super) fn begin_here(&mut self, index: usize) {
        if !self.units[index].is_party() {
            return;
        }
        for (is_for_heroes, skill) in self.begins_with.clone() {
            if is_for_heroes || index == 0 {
                self.perform(index, index, &skill);
            }
        }
    }

    /// Who dies with the highest death penalty in a fight against somebody who has to be put to rest goes on as a ghost.
    // https://wiki.guildwars.com/wiki/The_Nightman_Cometh
    pub(super) fn becomes_ghost(&mut self, index: usize) {
        let needs_rest = |unit: &Unit| {
            let fighter = unit.fighter.as_ref();
            unit.is_foe() && unit.is_up() && fighter.is_some_and(|it| it.needs_rest)
        };
        let own = &self.units[index];
        if !own.is_party() || !own.has_worst_morale() || !self.units.iter().any(needs_rest) {
            return;
        }
        let Some(ghost) = self.ghost.clone() else {
            return;
        };
        self.revive(index);
        let unit = &mut self.units[index];
        unit.health = unit.max_health as f32;
        unit.energy = unit.max_energy as f32;
        self.perform(index, index, &ghost);
    }

    /// Whoever lies down at last although nobody could kill it before.
    pub(super) fn comes_to_rest(&mut self, index: usize) {
        let unit = &self.units[index];
        let needs_rest = unit.fighter.as_ref().is_some_and(|it| it.needs_rest);
        if needs_rest && unit.rest >= AT_REST && unit.health_part() < TIRED {
            self.fell(index);
        }
    }

    /// It has no health left. Returns whether something keeps it from dying of that.
    pub(super) fn stays_alive(&mut self, index: usize) -> bool {
        let unit = &mut self.units[index];
        let is_out = unit.has_from(STAND_UP_SKILL, None);
        if !is_out && unit.all_given().any(|it| it == Gives::KnocksOut) {
            self.knock_out(index);
            return true;
        }
        let needs_rest = unit.fighter.as_ref().is_some_and(|it| it.needs_rest);
        let cannot_die = is_out
            || needs_rest && unit.rest < AT_REST
            || unit.all_given().any(|it| it == Gives::CannotDie);
        if cannot_die {
            unit.health = 1.0;
        }
        cannot_die
    }

    // https://wiki.guildwars.com/wiki/Dwarven_Boxing: "Whenever your health drops to zero, your energy drops to zero"
    fn knock_out(&mut self, index: usize) {
        let unit = &mut self.units[index];
        (unit.health, unit.energy) = (1.0, 0.0);
        unit.stop();
        let passes_out = Deed::new(Does::Destroy, To::Holder);
        let stay = Stay::new(PASSES_OUT)
            .gives(Gives::Immune(Immune::Damage))
            .gives(Gives::Immune(Immune::HealthLoss))
            .gives(Gives::Rooted)
            .gives(Gives::NoAttacks)
            .gives(Gives::Cannot(Which::NotNamed(STAND_UP)))
            .on(When::RunsOut, passes_out);
        let by = By {
            index,
            cause: (STAND_UP_SKILL, SkillKind::Other),
            holder: None,
        };
        self.leave_on(by, index, &stay);
    }

    pub(super) fn stand_up(&mut self, index: usize, points: u32) {
        let unit = &mut self.units[index];
        let mut staying = unit.staying.iter();
        let Some(place) = staying.position(|it| it.skill == STAND_UP_SKILL) else {
            return;
        };
        unit.energy = (unit.energy + points as f32).min(unit.max_energy as f32);
        if unit.energy >= unit.max_energy as f32 {
            unit.health = unit.most_health();
            unit.knock_outs += 1;
            self.take_off(index, place);
        }
    }

    /// Whoever capitulates belongs to the side of the one who made it do so, until that is over.
    // https://wiki.guildwars.com/wiki/The_Mad_King's_Influence
    pub(super) fn keep_side(&mut self, index: usize) {
        let unit = &self.units[index];
        let capitulates = |it: &&crate::fight::Staying| it.stay.gives.contains(&Gives::Capitulates);
        let to = unit.staying.iter().find(capitulates).map(|it| it.by);
        let new = match (to, unit.own_side) {
            (Some(by), None) => {
                let Some(by) = self.find(by).map(|it| &self.units[it]) else {
                    return;
                };
                let allegiance = match by.side.is_hostile() {
                    true => gw_core::Allegiance::Foe,
                    false => gw_core::Allegiance::Team,
                };
                (by.side, allegiance)
            }
            (None, Some(own)) => own,
            _ => return,
        };
        let unit = &mut self.units[index];
        let old = (unit.side, unit.agent.allegiance);
        unit.own_side = to.is_some().then_some(old);
        (unit.side, unit.agent.allegiance) = new;
        (unit.swing, unit.aim, unit.doing) = (None, None, Doing::Nothing);
        unit.fights_only(0);
        // Whoever was after it looks for somebody else
        let id = unit.id();
        for other in &mut self.units {
            if other.aim == Some(id) {
                (other.swing, other.aim, other.doing) = (None, None, Doing::Nothing);
            }
        }
    }

    pub(super) fn change_morale(&mut self, index: usize, percent: i32) {
        let unit = &mut self.units[index];
        unit.set_morale(unit.toll.morale + percent);
    }

    /// Others of its side who are this close.
    pub(super) fn company_of(&self, index: usize, range: f32) -> u32 {
        let own = &self.units[index];
        let near = self.units.iter().filter(|unit| {
            (unit.is_somebody() || unit.is_companion())
                && unit.spirit.is_none()
                && unit.is_up()
                && unit.id() != own.id()
                && !unit.is_against(own)
                && unit.distance_to(own) <= range
        });
        near.count() as u32
    }

    /// Those around it keep off a part of the damage in each second. Returns what is left.
    pub(super) fn spare(&mut self, index: usize, points: f32) -> f32 {
        let given = self.units[index].all_given().find_map(|gives| match gives {
            Gives::SpareEachSecond { points, range } => Some((points, range)),
            _ => None,
        });
        let Some((each, range)) = given else {
            return points;
        };
        let most = (each * self.company_of(index, range as f32)) as f32;
        let second = self.now.as_secs();
        let spared = &mut self.units[index].spared;
        if spared.0 != second {
            *spared = (second, 0.0);
        }
        let less = points.min((most - spared.1).max(0.0));
        spared.1 += less;
        points - less
    }

    /// Returns how many there were.
    pub(super) fn remove_named(&mut self, index: usize, name: &str) -> u32 {
        let is_it = |unit: &Unit| {
            let mut staying = unit.staying.iter();
            staying.position(|it| super::fight::is_named(it.skill, name))
        };
        let mut removed = 0;
        // The end of one can bring another
        for _ in 0..self.units[index].staying.len() {
            let Some(place) = is_it(&self.units[index]) else {
                break;
            };
            removed += 1;
            let skill = self.take_off(index, place);
            // Those of the ground are shown until they run out
            self.units[index].effects.retain(|it| it.skill != skill);
        }
        removed
    }

    // https://wiki.guildwars.com/wiki/Disarm_Trap
    pub(super) fn remove_traps(&mut self, index: usize, range: f32) {
        let own = &self.units[index];
        let at = own.agent.position;
        let others: Vec<_> = self.units.iter().filter(|it| it.is_against(own)).collect();
        let others: Vec<_> = others.iter().map(|it| it.id()).collect();
        self.laid.retain(|it| {
            !matches!(it.what, LaidWhat::Trap(_))
                || it.place.distance_to(at) > range
                || !others.contains(&it.by)
        });
    }

    /// The one after what this skill has left on it before.
    // https://wiki.guildwars.com/wiki/HYAHHHHH!
    pub(super) fn next_of<'a>(
        &self,
        index: usize,
        skill: SkillId,
        stays: &'a [Stay],
    ) -> Option<&'a Stay> {
        let mut staying = self.units[index].staying.iter();
        let now = staying.find(|it| it.skill == skill);
        let place = now.and_then(|now| stays.iter().position(|it| it.gives == now.stay.gives));
        let next = place.map_or(0, |it| it + 1);
        stays.get(next).or(stays.last())
    }

    // https://wiki.guildwars.com/wiki/Junundu_Feast
    pub(super) fn become_one_of(&mut self, index: usize, skills: &[SimSkill], lasts: Duration) {
        let place = (self.dice.roll() * skills.len() as f32) as usize;
        let now = self.now;
        let own = &mut self.units[index];
        if let Some(skill) = skills.get(place.min(skills.len().saturating_sub(1)))
            && let Some(slot) = own.last_used
        {
            own.becomes(slot, Arc::new(skill.clone()), now + lasts, now);
        }
    }

    // https://wiki.guildwars.com/wiki/Signet_of_Capture
    pub(super) fn capture_elite(&mut self, index: usize) {
        let own = &self.units[index];
        let dead = self.units.iter().filter(|unit| {
            matches!(&unit.role, Role::Foe { kind, .. } if kind.boss)
                && !unit.is_up()
                && unit.agent.primary.is_some()
                && unit.agent.primary == own.agent.primary
                && unit.distance_to(own) <= range::exact::EARSHOT
        });
        let mut skills = dead.flat_map(|unit| &unit.skills);
        let elite = skills.find(|slot| slot.skill.is_elite);
        if let Some(elite) = elite.map(|it| it.skill.clone()) {
            self.become_one_of(index, std::slice::from_ref(&*elite), FOR_GOOD);
        }
    }

    /// `index` goes to where `to` is, and only then on its way.
    pub(super) fn fall_back(&mut self, index: usize, to: usize) {
        let at = self.units[to].agent.position;
        let unit = &mut self.units[index];
        if let Role::Companion { way } = &mut unit.role {
            // Where it was going to comes after that
            if let Doing::Walk(before) = unit.doing {
                way.push_front(before);
            }
            unit.doing = Doing::Walk(at);
        }
    }

    // https://wiki.guildwars.com/wiki/Annihilator_Toss: "It actually teleports the target into the lava pit"
    pub(super) fn throw_into(&mut self, index: usize, ground: &[u32]) {
        if let Some((at, plane)) = self.nearest_ground(index, ground) {
            self.be_at(index, at, plane);
        }
    }

    /// The nearest place in earshot where the ground does one of these.
    pub(super) fn nearest_ground(&self, index: usize, ground: &[u32]) -> Option<(Position, u32)> {
        let map = self.here()?;
        let effects = map.ground_effects.iter().filter(|it| it.is_of(ground));
        let effects: Vec<_> = effects.collect();
        if effects.is_empty() {
            return None;
        }
        let agent = &self.units[index].agent;
        let steps = (range::exact::EARSHOT / THROW_STEP) as usize;
        let mut places = (0..=steps).flat_map(|step| {
            let directions = if step == 0 { 1 } else { THROW_DIRECTIONS };
            (0..directions).map(move |direction| {
                let angle = std::f32::consts::TAU * direction as f32 / directions as f32;
                let far = step as f32 * THROW_STEP;
                agent.position.towards(angle, far)
            })
        });
        let found = places.find(|at| {
            let mut effects = effects.iter();
            effects.any(|it| it.is_at(map.ground.as_ref(), *at, agent.plane))
        });
        found.map(|at| (at, agent.plane))
    }
}

impl Unit {
    pub fn is_unseen(&self) -> bool {
        self.all_given().any(|it| it == Gives::Unseen)
    }

    /// Against damage. https://wiki.guildwars.com/wiki/Harbinger
    pub(super) fn is_invulnerable(&self) -> bool {
        let has = |gives| self.all_given().any(|it| it == gives);
        has(Gives::Invulnerable) && !has(Gives::Vulnerable)
    }

    /// What its attacks take if it sits on a mount.
    pub(super) fn strikes_as_mount(&self) -> Option<f32> {
        if !self.all_given().any(|it| it == Gives::StrikesAsMount) {
            return None;
        }
        let (heavy, scythe, other) = MOUNT_STRIKES;
        let fighter = self.fighter.as_ref()?;
        Some(match fighter.weapon_attribute.as_deref() {
            Some("Axe Mastery" | "Hammer Mastery" | "Swordsmanship" | "Spear Mastery") => heavy,
            Some("Scythe Mastery") => scythe,
            _ => other,
        })
    }
}
