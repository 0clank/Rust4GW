//! Foes that change into something else, and those that come because of a skill.

use gw_core::{Agent, range};

use super::World;
use crate::fight::Does;
use crate::scenario::{Foe, FormFor};
use crate::unit::{Role, Slot, Unit};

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
        let old = std::mem::replace(&mut unit.skills, new);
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

fn changes_form(slot: &Slot) -> bool {
    let mut deeds = slot.skill.deeds.iter();
    deeds.any(|deed| match &deed.what {
        Does::ChangeForm => true,
        Does::Later(_, deeds) => deeds.iter().any(|it| matches!(it.what, Does::ChangeForm)),
        _ => false,
    })
}
