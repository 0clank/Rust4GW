//! Foes that change into something else, and those that come because of a skill.

use std::time::Duration;

use gw_core::{Agent, range};

use super::World;
use crate::fight::{Does, Gives, Staying};
use crate::scenario::{Effect, Foe, FormFor, SimSkill};
use crate::unit::{Doing, Role, Slot, Unit};

/// Somebody with less than this part of its health is hurt badly enough for another form or a duplicate. That of
/// https://wiki.guildwars.com/wiki/Call_to_the_Torment
const HALF_DEAD: f32 = 0.5;

impl World {
    /// The forms that somebody would take now, by their number.
    // https://wiki.guildwars.com/wiki/Graven_Monolith
    fn forms_for(&self, index: usize) -> Vec<usize> {
        let own = &self.units[index];
        let is_hurt = own.health_part() < HALF_DEAD;
        let mut others = self.units.iter();
        let has_company = others.any(|it| {
            it.is_foe()
                && it.is_up()
                && it.id() != own.id()
                && !it.is_against(own)
                && it.distance_to(own) <= range::exact::EARSHOT
        });
        let suits = |wanted: FormFor| match wanted {
            FormFor::Wounded => is_hurt,
            FormFor::Company => has_company && !is_hurt,
            FormFor::Any => true,
        };
        let forms = || own.forms.iter().enumerate();
        let has_wounded = is_hurt && forms().any(|(_, it)| it.is_for == FormFor::Wounded);
        let fitting = forms().filter(|(_, it)| match has_wounded {
            true => it.is_for == FormFor::Wounded,
            false => suits(it.is_for),
        });
        let numbers = fitting.map(|(number, _)| number);
        numbers.filter(|it| own.form != Some(*it)).collect()
    }

    pub(super) fn has_another_form(&self, index: usize) -> bool {
        !self.forms_for(index).is_empty()
    }

    /// It gets other skills, all its energy, and loses its overcast.
    // https://wiki.guildwars.com/wiki/Elemental_Shift: the skills are ready, but not the one that changes it if it was used
    // shortly before
    pub(super) fn change_form(&mut self, index: usize) {
        let forms = self.forms_for(index);
        if forms.is_empty() || !self.units[index].is_up() {
            return;
        }
        let place = (self.dice.roll() * forms.len() as f32) as usize;
        let chosen = forms[place.min(forms.len() - 1)];
        let now = self.now;
        let unit = &mut self.units[index];
        let new = std::mem::take(&mut unit.forms[chosen].slots);
        let old = std::mem::replace(&mut *unit.skills, new);
        if let Some(form) = unit.form {
            unit.forms[form].slots = old;
        }
        unit.form = Some(chosen);
        for slot in &mut unit.skills {
            if !changes_form(slot) {
                slot.ready_at = now;
            }
        }
        unit.energy = unit.max_energy as f32;
        unit.overcast = 0.0;
        (unit.last_used, unit.last_stopped) = (None, None);
        unit.other_ranks = None;
        unit.change_ranks();
    }

    /// It has other skills for a while, and all of them are ready but the one that ends this.
    // https://wiki.guildwars.com/wiki/Volfen_Blessing: "For the first 30 seconds, it's impossible to use Totem of Man as it is
    // recharging"
    pub(super) fn take_form(&mut self, index: usize, skills: &[SimSkill], fists: Option<Duration>) {
        let now = self.now;
        let unit = &mut self.units[index];
        let nothing = SimSkill::new(0, Effect::Nothing);
        // As many as before, because something may still go by the slot that was used
        let places = skills.len().max(unit.skills.len());
        let all = skills
            .iter()
            .chain(std::iter::repeat(&nothing))
            .take(places);
        let new = all.map(|skill| {
            let mut slot = Slot::new(skill);
            if skill
                .deeds
                .iter()
                .any(|it| matches!(it.what, Does::LeaveForm))
            {
                slot.ready_at = now + skill.data.recharge;
            }
            slot
        });
        let old = std::mem::replace(&mut *unit.skills, new.collect());
        if unit.own_skills.is_none() {
            unit.own_skills = Some(old);
            unit.form_slot = unit.last_used;
        }
        if let (Some(time), Some(fighter)) = (fists, &mut unit.fighter)
            && unit.own_arms.is_none()
        {
            let own = std::mem::replace(&mut fighter.attack_time, time);
            unit.own_arms = Some((unit.reach, own));
            unit.reach = range::exact::ADJACENT;
        }
        (unit.last_used, unit.last_stopped) = (None, None);
        unit.doing = Doing::Nothing;
        unit.other_ranks = None;
        unit.change_ranks();
    }

    /// Everything that it was given, and the enchantments that it keeps up on others.
    pub(super) fn lose_effects(&mut self, index: usize) {
        let always = self.units[index].fighter.iter().flat_map(|it| &it.always);
        let always: Vec<_> = always.map(|(skill, _)| *skill).collect();
        let me = self.units[index].id();
        // The end of one can bring another, which stays
        for _ in 0..self.units[index].staying.len() {
            let mut staying = self.units[index].staying.iter();
            let Some(place) = staying.position(|it| !always.contains(&it.skill)) else {
                break;
            };
            self.take_off(index, place);
        }
        for other in 0..self.units.len() {
            let kept = |it: &Staying| it.by == me && it.stay.upkeep > 0;
            while let Some(place) = self.units[other].staying.iter().position(kept) {
                self.take_off(other, place);
            }
        }
    }

    pub(super) fn leave_form(&mut self, index: usize) {
        let gives_it = |it: &Staying| gives_form(it);
        if let Some(place) = self.units[index].staying.iter().position(gives_it) {
            self.take_off(index, place);
        }
    }

    /// Whoever has no form any more gets its own skills back, and the one that gave the form recharges.
    // https://wiki.guildwars.com/wiki/Volfen_Blessing
    pub(super) fn end_form(&mut self, index: usize) {
        let now = self.now;
        let unit = &self.units[index];
        if unit.own_skills.is_none() || unit.staying.iter().any(gives_form) {
            return;
        }
        let unit = &mut self.units[index];
        // A skill of the form that is still on its way is lost with it
        unit.stop_cast();
        if let Some(own) = unit.own_skills.take() {
            unit.skills = own.into();
        }
        if let (Some((reach, time)), Some(fighter)) = (unit.own_arms.take(), &mut unit.fighter) {
            (unit.reach, fighter.attack_time) = (reach, time);
        }
        unit.knock_outs = 0;
        (unit.last_used, unit.last_stopped) = (None, None);
        unit.doing = Doing::Nothing;
        for slot in 0..unit.skills.len() {
            unit.set_skill_now(slot);
        }
        if let Some(slot) = unit.form_slot.take()
            && slot < unit.skills.len()
        {
            unit.skills[slot].ready_at = now + unit.recharge_of(slot);
        }
    }

    /// Another one like it stands beside it, with all its health.
    // https://wiki.guildwars.com/wiki/Call_to_the_Torment
    pub(super) fn duplicate(&mut self, index: usize) {
        let unit = &mut self.units[index];
        unit.has_duplicate = true;
        if let Role::Foe { kind, .. } = &unit.role {
            let foe = (**kind).clone();
            self.bring(index, foe);
        }
    }

    pub(super) fn needs_duplicate(&self, index: usize) -> bool {
        let own = &self.units[index];
        !own.has_duplicate && own.health_part() < HALF_DEAD
    }

    /// One of those that it can call.
    pub(super) fn call_other(&mut self, index: usize) {
        let Role::Foe { kind, .. } = &self.units[index].role else {
            return;
        };
        let place = (self.dice.roll() * kind.others.len() as f32) as usize;
        let others = &kind.others;
        if let Some(foe) = others.get(place.min(others.len().saturating_sub(1))) {
            let foe = foe.clone();
            self.bring(index, foe);
        }
    }

    /// It disappears without a corpse, and one of the others is there. It comes too if this one is dead by then.
    // https://wiki.guildwars.com/wiki/Metamorphosis
    pub(super) fn become_other(&mut self, index: usize) {
        self.call_other(index);
        if self.units[index].is_up() {
            self.fell(index);
            self.units[index].leaves_corpse = false;
        }
    }

    fn bring(&mut self, beside: usize, mut foe: Foe) {
        let own = &self.units[beside];
        (foe.position, foe.plane, foe.side) = (own.agent.position, own.agent.plane, own.side);
        let at_war = own.at_war;
        // It does not belong to the group of the one that brought it
        foe.group = None;
        let id = self.new_id();
        let mut unit = Unit::foe(id, foe);
        unit.fights_only(at_war);
        unit.agent.animation += 1;
        unit.agent.type_map |= Agent::TYPE_ATTACK_STANCE;
        self.units.push(unit);
    }
}

fn gives_form(staying: &Staying) -> bool {
    let mut given = staying.stay.gives.iter();
    given.any(|it| matches!(it, Gives::InForm { .. }))
}

fn changes_form(slot: &Slot) -> bool {
    let mut deeds = slot.skill.deeds.iter();
    deeds.any(|deed| match &deed.what {
        Does::ChangeForm => true,
        Does::Later(_, deeds) => deeds.iter().any(|it| matches!(it.what, Does::ChangeForm)),
        _ => false,
    })
}
