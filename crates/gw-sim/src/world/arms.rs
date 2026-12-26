//! Weapon sets: what is different for the player with another one in its hands.

use std::sync::Arc;

use gw_core::WeaponSet;

use super::{Happened, World};
use crate::fight::Fighter;
use crate::scenario::{Character, SimSkill};
use crate::unit::Unit;

/// What a character is with one of its weapon sets.
pub(crate) struct Arms {
    fighter: Option<Fighter>,
    reach: f32,
    damage: u32,
    health: u32,
    energy: u32,
    /// What is held can change how fast they are and how long they last.
    skills: Vec<Arc<SimSkill>>,
}

impl Arms {
    fn new(character: &Character) -> Self {
        let skills = character.skills.iter();
        Self {
            fighter: character.fighter.clone(),
            reach: character.reach,
            damage: character.damage,
            health: character.health,
            energy: character.energy,
            skills: skills.map(|it| Arc::new(it.clone())).collect(),
        }
    }

    /// Of all its sets. Empty if it has only one.
    pub fn of(character: &Character) -> Vec<Self> {
        match character.other_sets.as_slice() {
            [] => Vec::new(),
            others => {
                let all = std::iter::once(character).chain(others);
                all.map(Self::new).collect()
            }
        }
    }
}

impl World {
    /// The set in the hands of the player. `None` if nobody has said what its sets are.
    pub fn worn_set(&self) -> Option<WeaponSet> {
        let player = self.units.first().filter(|it| !it.arms.is_empty())?;
        WeaponSet::new(player.worn_set as u8 + 1)
    }

    /// The player takes the set that was chosen in its hands as soon as it does nothing else.
    // https://wiki.guildwars.com/wiki/Weapon_swap: "Swaps are queued like other actions". Nothing says that it takes time
    pub(super) fn swap_arms(&mut self) {
        let Some(wanted) = self.weapon_set.map(|set| usize::from(set.number()) - 1) else {
            return;
        };
        let now = self.now;
        let Some(player) = self.units.first() else {
            return;
        };
        let is_free = player.is_up()
            && player.cast.is_none()
            && player.free_at <= now
            && player.down_until <= now;
        if wanted == player.worn_set || wanted >= player.arms.len() || !is_free {
            return;
        }
        // https://wiki.guildwars.com/wiki/Bundle: another set takes the place of what is carried
        self.drop_item(0);
        self.put_down(0);
        self.units[0].take_arms(wanted, now);
        self.change_most(0);
        if let Some(set) = WeaponSet::new(wanted as u8 + 1) {
            self.happened(Happened::TookWeaponSet(set));
        }
    }
}

impl Unit {
    fn take_arms(&mut self, wanted: usize, now: std::time::Duration) {
        let sets = Arc::clone(&self.arms);
        let (old, new) = (&sets[self.worn_set], &sets[wanted]);
        self.worn_set = wanted;
        let was = std::mem::replace(&mut self.fighter, new.fighter.clone());
        (self.reach, self.damage) = (new.reach, new.damage);
        // Without weapons it goes on fighting as before
        if let (Some(own), Some(fists), Some(fighter)) =
            (&mut self.own_arms, was, &mut self.fighter)
        {
            *own = (new.reach, fighter.attack_time);
            fighter.attack_time = fists.attack_time;
            self.reach = gw_core::range::exact::ADJACENT;
        }
        // An attack that has not landed yet is lost, and another one can begin
        if self.swing.take().is_some() {
            self.next_hit = now;
        }
        let slots = match &mut self.own_skills {
            Some(own) => own.iter_mut(),
            None => self.skills.iter_mut(),
        };
        for (slot, skill) in slots.zip(&new.skills) {
            let place = match &mut slot.copied {
                Some(copied) => &mut copied.was,
                None => &mut slot.skill,
            };
            *place = Arc::clone(skill);
        }
        self.other_ranks = None;
        self.change_ranks();
        // https://guildwars.fandom.com/wiki/Energy: with 15 of 40, 3 of 28 are left without a focus that gives 12, and it can be less than
        // nothing. That is how energy is hidden from foes: https://wiki.guildwars.com/wiki/Weapon_swap
        self.change_most_by(
            new.health as i32 - old.health as i32,
            new.energy as i32 - old.energy as i32,
        );
    }
}
