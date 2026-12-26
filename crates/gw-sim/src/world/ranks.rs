//! Attributes that change during a fight, and skills that become other skills for a while.

use std::sync::Arc;
use std::time::Duration;

use gw_core::{SkillId, range};

use super::World;
use super::fight::is_one_of;
use crate::fight::{Aim, Condition, Gives, Unmet};
use crate::scenario::SimSkill;
use crate::skills;
use crate::unit::{Copied, OtherRanks, Slot, Unit};

/// https://wiki.guildwars.com/wiki/Seven_Weapons_Stance: "Attributes are still capped at rank 20"
const HIGHEST: u32 = 20;
/// Energy for each rank. https://wiki.guildwars.com/wiki/Primary_attribute
const ENERGY_STORAGE: (&str, i32) = ("Energy Storage", 3);
const SPAWNING_POWER: (&str, i32) = ("Spawning Power", 4);
/// The game numbers the kinds of skills. Echoes are 28.
/// Those are not copied. https://wiki.guildwars.com/wiki/Arcane_Mimicry
const FORM: u32 = 26;
const SHOUT_AND_CHANT: [u32; 2] = [15, 27];

impl Unit {
    /// The rank of an attribute at this moment.
    pub fn rank(&self, attribute: &str) -> u32 {
        self.rank_in(attribute, false)
    }

    /// Some things only raise the rank for the skills of the attribute, and not what it does besides that.
    fn rank_in(&self, attribute: &str, is_of_skill: bool) -> u32 {
        self.rank_with(attribute, is_of_skill, self.all_given())
    }

    /// The same if this is all that is given to it.
    fn rank_with(
        &self,
        attribute: &str,
        is_of_skill: bool,
        given: impl Iterator<Item = Gives>,
    ) -> u32 {
        let Some(fighter) = &self.fighter else {
            return 0;
        };
        let Some(&own) = fighter.ranks.get(attribute) else {
            return fighter.fixed_ranks.get(attribute).copied().unwrap_or(0);
        };
        let (mut set, mut more) = (own, 0);
        for gives in given {
            match gives {
                Gives::SetRanks(of, 0) if of.has(attribute) => return 0,
                Gives::SetRanks(of, rank) if of.has(attribute) => set = rank,
                Gives::MoreRanks(of, ranks) if of.has(attribute) => more += ranks,
                Gives::MoreRanksOfSkills(of, ranks) if is_of_skill && of.has(attribute) => {
                    more += ranks;
                }
                _ => {}
            }
        }
        // https://wiki.guildwars.com/wiki/Weakness: not those that are 0
        if own > 0 && self.has(Condition::Weakness) {
            more -= 1;
        }
        let highest = HIGHEST.max(own) as i32;
        (set as i32 + more).clamp(0, highest) as u32
    }

    /// By how much an attribute is higher or lower than usual.
    pub fn more_ranks(&self, attribute: &str) -> i32 {
        if !self.has_other_ranks() {
            return 0;
        }
        let fighter = self.fighter.as_ref();
        let own = fighter.and_then(|it| it.ranks.get(attribute));
        own.map_or(0, |own| self.rank(attribute) as i32 - *own as i32)
    }

    pub fn more_energy_by_ranks(&self) -> i32 {
        ENERGY_STORAGE.1 * self.more_ranks(ENERGY_STORAGE.0)
    }

    /// What it has more by what it holds than with the ranks it was counted with. Below 0 it is less.
    pub fn more_energy_of_held(&self) -> i32 {
        let needs = self.fighter.iter().flat_map(|it| &it.needs);
        let of_held = needs.map(|it| match it.unmet {
            Unmet::LessEnergy { points, is_counted } => {
                let is_met = self.rank(&it.attribute) >= it.rank;
                points as i32 * (i32::from(is_met) - i32::from(!is_counted))
            }
            _ => 0,
        });
        of_held.sum()
    }

    /// What it holds and does not have the rank for at this moment.
    pub fn unmet(&self) -> impl Iterator<Item = Unmet> {
        let needs = self.fighter.iter().flat_map(|it| &it.needs);
        let unmet = needs.filter(|it| self.rank(&it.attribute) < it.rank);
        unmet.map(|it| it.unmet)
    }

    /// Percent more health of what it summons.
    pub fn summons_stronger(&self) -> u32 {
        let own = self.fighter.as_ref().map_or(0, |it| it.spirits_stronger);
        let more = SPAWNING_POWER.1 * self.more_ranks(SPAWNING_POWER.0);
        (own as i32 + more).max(0) as u32
    }

    fn has_other_ranks(&self) -> bool {
        self.staying
            .iter()
            .any(|it| it.stay.condition == Some(Condition::Weakness))
            || self.all_given().any(|gives| {
                matches!(
                    gives,
                    Gives::SetRanks(..)
                        | Gives::MoreRanks(..)
                        | Gives::MoreRanksOfSkills(..)
                        | Gives::GoesBy(..)
                )
            })
    }

    /// What the skill of a slot is with the ranks of this moment.
    fn skill_now(&self, slot: &Slot) -> Option<SimSkill> {
        let skill = &slot.skill;
        let at_ranks = skill.at_ranks.as_ref()?;
        let has_none = slot.copied.as_ref().is_some_and(|it| it.has_no_rank);
        let other = self.all_given().find_map(|gives| match gives {
            Gives::GoesBy(which, other) if is_one_of(which, skill, SkillId(0)) => Some(other),
            _ => None,
        });
        let rank = |name: &str| {
            let is_of_skill = name == skill.attribute;
            match other {
                _ if has_none => 0,
                Some(other) if is_of_skill => self.rank(other),
                _ => self.rank_in(name, is_of_skill),
            }
        };
        (at_ranks.0)(&rank)
    }

    pub(super) fn set_skill_now(&mut self, slot: usize) {
        if let Some(own) = self.skills.get(slot)
            && let Some(skill) = self.skill_now(own)
        {
            self.skills[slot].skill = Arc::new(skill);
        }
    }

    /// Its skills do what they do at the ranks of this moment.
    pub fn change_ranks(&mut self) {
        if let Some(ranks) = self.new_ranks() {
            self.other_ranks = ranks;
            for slot in 0..self.skills.len() {
                self.set_skill_now(slot);
            }
        }
    }

    /// The ranks of this moment, see [`Self::other_ranks`]. `None` if they are what they were.
    pub(super) fn new_ranks(&self) -> Option<Option<OtherRanks>> {
        let changes = self.has_other_ranks();
        if !changes && self.other_ranks.is_none() {
            return None;
        }
        let ranks = changes.then(|| {
            let is_about_ranks = |gives: &Gives| {
                matches!(
                    gives,
                    Gives::SetRanks(..) | Gives::MoreRanks(..) | Gives::MoreRanksOfSkills(..)
                )
            };
            let given: Vec<_> = self.all_given().filter(is_about_ranks).collect();
            let rank = |name, is_of_skill| self.rank_with(name, is_of_skill, given.iter().copied());
            let names = self.fighter.iter().flat_map(|it| it.ranks.keys());
            let ranks = names.map(|name| (rank(name, false), rank(name, true)));
            let by = self.all_given().filter_map(|gives| match gives {
                Gives::GoesBy(which, other) => Some((which, other)),
                _ => None,
            });
            (ranks.collect(), by.last())
        });
        (ranks != self.other_ranks).then_some(ranks)
    }

    /// This slot has another skill for so long, and it can be used at once.
    pub(super) fn becomes(
        &mut self,
        slot: usize,
        skill: Arc<SimSkill>,
        until: Duration,
        now: Duration,
    ) {
        let Some(own) = self.skills.get_mut(slot) else {
            return;
        };
        let was = own.copied.take().map(|it| it.was);
        let copied = std::mem::replace(&mut own.skill, skill);
        own.copied = Some(Copied {
            was: was.unwrap_or(copied),
            until,
            has_no_rank: false,
        });
        (own.ready_at, own.adrenaline) = (now, 0);
        self.set_skill_now(slot);
    }

    /// Copied skills whose time is over become what they were, which has to recharge then.
    // https://wiki.guildwars.com/wiki/Arcane_Echo
    pub fn end_copies(&mut self, now: Duration) {
        if self.skills.iter().all(|slot| slot.copied.is_none()) {
            return;
        }
        let used = self.cast.map(|cast| cast.slot);
        for slot in 0..self.skills.len() {
            let own = &mut self.skills[slot];
            if let Some(copied) = own
                .copied
                .take_if(|it| it.until <= now && used != Some(slot))
            {
                (own.skill, own.adrenaline) = (copied.was, 0);
                self.set_skill_now(slot);
                self.skills[slot].ready_at = now + self.recharge_of(slot);
            }
        }
    }
}

impl World {
    /// Something of its own waited for this skill, such as Echo, and becomes it.
    pub(super) fn copy_used(&mut self, index: usize, slot: usize) {
        let now = self.now;
        let unit = &mut self.units[index];
        let waiting = unit.staying.iter().flat_map(|it| {
            let copies = it.stay.gives.iter().filter_map(|gives| match gives {
                Gives::CopiesNext(which, lasts) => Some((it.skill, *which, *lasts)),
                _ => None,
            });
            copies.collect::<Vec<_>>()
        });
        let waiting: Vec<_> = waiting.collect();
        if waiting.is_empty() {
            return;
        }
        for (copier, which, lasts) in waiting {
            let used = &unit.skills[slot].skill;
            let is_wanted = is_one_of(which, used, SkillId(0));
            let used = used.clone();
            unit.staying.retain(|it| it.skill != copier);
            let mut slots = 0..unit.skills.len();
            let place = slots.find(|&it| it != slot && unit.skills[it].skill.data.id == copier);
            if let Some(place) = place
                && is_wanted
            {
                unit.becomes(place, used, now + lasts, now);
            }
        }
        unit.show_staying();
    }

    /// The skill that was used last becomes that of the target which was interrupted.
    pub(super) fn copy_stopped(&mut self, index: usize, target: usize, lasts: Duration) {
        let from = self.units[target].last_stopped;
        self.copy_from(index, target, from, lasts);
    }

    /// Or its elite skill.
    pub(super) fn copy_elite(&mut self, index: usize, target: usize, lasts: Duration) {
        let mut slots = self.units[target].skills.iter();
        let is_form = |skill: &SimSkill| {
            let kind = skills::numbers(skill.data.id).map(|it| it.kind);
            kind == Some(FORM)
        };
        let from = slots.position(|slot| slot.skill.is_elite && !is_form(&slot.skill));
        self.copy_from(index, target, from, lasts);
    }

    /// Or one that anybody near is using.
    // https://wiki.guildwars.com/wiki/Monkey_See,_Monkey_Do: without any rank if that is copied in the same way
    pub(super) fn copy_in_use(&mut self, index: usize, range: f32, lasts: Duration) {
        let own = &self.units[index];
        let Some(this) = own.last_used.map(|slot| own.skills[slot].skill.data.id) else {
            return;
        };
        let units = self.units.iter().enumerate();
        let near = units.filter(|(other, it)| {
            *other != index && it.is_up() && it.distance_to(own) <= range && !it.skills.is_empty()
        });
        let used: Vec<_> = near
            .filter_map(|(other, it)| Some((other, it.cast?.slot)))
            .collect();
        if used.is_empty() {
            return;
        }
        let chosen = (self.dice.roll() * used.len() as f32) as usize;
        let (from, slot) = used[chosen.min(used.len() - 1)];
        let source = self.units[from].skills.get(slot);
        let is_copy = source
            .and_then(|slot| slot.copied.as_ref())
            .is_some_and(|it| it.was.data.id == this);
        self.copy_from(index, from, Some(slot), lasts);
        let own = &mut self.units[index];
        if is_copy && let Some(slot) = own.last_used {
            if let Some(copied) = &mut own.skills[slot].copied {
                copied.has_no_rank = true;
            }
            own.set_skill_now(slot);
        }
    }

    /// One of the spells of the target, and it cannot use that for as long.
    // https://wiki.guildwars.com/wiki/Arcane_Thievery
    pub(super) fn steal_spell(&mut self, index: usize, target: usize, lasts: Duration) {
        let slots = self.units[target].skills.iter().enumerate();
        let spells = slots.filter(|(_, slot)| slot.skill.kind.is_spell());
        let spells: Vec<usize> = spells.map(|(slot, _)| slot).collect();
        if spells.is_empty() {
            return;
        }
        let place = (self.dice.roll() * spells.len() as f32) as usize;
        let chosen = spells[place.min(spells.len() - 1)];
        let now = self.now;
        let slot = &mut self.units[target].skills[chosen];
        slot.ready_at = slot.ready_at.max(now) + lasts;
        self.copy_from(index, target, Some(chosen), lasts);
    }

    /// The skill with this number, whoever has it.
    pub(super) fn copy_removed(&mut self, index: usize, id: SkillId, lasts: Duration) {
        let has_it = |unit: &Unit| {
            let mut slots = unit.skills.iter();
            slots.position(|slot| slot.skill.data.id == id)
        };
        let units = self.units.iter().enumerate();
        let found = units
            .filter_map(|(from, unit)| Some((from, has_it(unit)?)))
            .next();
        if let Some((from, slot)) = found {
            self.copy_from(index, from, Some(slot), lasts);
        }
    }

    fn copy_from(&mut self, index: usize, from: usize, slot: Option<usize>, lasts: Duration) {
        let skill = slot.and_then(|slot| self.units[from].skills.get(slot));
        let skill = skill.map(|slot| slot.skill.clone());
        let now = self.now;
        let own = &mut self.units[index];
        if let Some(skill) = skill
            && let Some(slot) = own.last_used
        {
            own.becomes(slot, skill, now + lasts, now);
        }
    }

    /// Those who repeat what they hear use a shout or chant too, at their own ranks.
    // https://wiki.guildwars.com/wiki/Tengu%27s_Mimicry
    pub(super) fn repeat_heard(&mut self, by: usize, skill: &SimSkill) {
        let kind = skills::numbers(skill.data.id).map(|it| it.kind);
        if !kind.is_some_and(|it| SHOUT_AND_CHANT.contains(&it)) {
            return;
        }
        for index in 0..self.units.len() {
            let own = &self.units[index];
            let hears = index != by
                && own.is_up()
                && own.all_given().any(|it| it == Gives::RepeatsHeard)
                && own.distance_to(&self.units[by]) <= range::exact::EARSHOT;
            if !hears || own.cannot_use(skill) {
                continue;
            }
            let heard = Slot::new(skill);
            let now = own.skill_now(&heard);
            let repeated = now.unwrap_or_else(|| SimSkill::clone(&heard.skill));
            let target = match repeated.aim {
                Aim::Foe => own.aim.and_then(|id| self.find(id)),
                _ => Some(index),
            };
            if let Some(target) = target.filter(|it| self.units[*it].is_up()) {
                self.perform(index, target, &repeated);
            }
        }
    }
}
