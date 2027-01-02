//! Death penalty and morale: what they change, what a death costs, and experience that takes the penalty off again.
//!
//! The rules are those of the wiki (Death Penalty, Morale Boost, Experience and Death). Two numbers of a recording of
//! Panjiang Peninsula fill in what it leaves open: how near a member has to be, and that heroes get no more in hard mode.

use std::time::Duration;

use gw_core::Faction;

use super::{Role, Unit, World};
use crate::fight::{Does, To, When};
use crate::ms;

/// What each death costs.
const DEATH_PENALTY: i32 = 15;
const WORST_MORALE: i32 = -60;
const BEST_MORALE: i32 = 10;
/// So much experience takes off one percent.
const EXPERIENCE_FOR_ONE: u32 = 75;
/// Whoever dies again so soon after a resurrection gets no penalty.
// https://wiki.guildwars.com/wiki/Death
const GRACE_TIME: Duration = ms(14_000);
/// Members further away from a dying foe get no experience and leave more for the others. The wiki only says "nearby". Recorded:
/// a member 1,450 away got its part, and one 1,725 away did not.
const SHARING_RANGE: f32 = 1_500.0;
/// The maximum energy of everybody without equipment.
// https://wiki.guildwars.com/wiki/Energy
const BASE_ENERGY: u32 = 20;

/// What death and morale have done to somebody.
#[derive(Clone, Copy, Default)]
pub(crate) struct Toll {
    /// In percent, below 0 is a death penalty.
    pub morale: i32,
    /// What that adds to the maximum health and energy now.
    most: (i32, i32),
    /// Experience on the way to the next percent.
    experience: u32,
    /// What it got for the last dead foe.
    last_earned: u32,
    pub revived_at: Option<Duration>,
    /// Its next death costs nothing if it comes soon after the resurrection.
    pub has_grace: bool,
    /// It dies from something that never costs morale.
    pub dies_free: bool,
    /// Damage that a foe took from the party, and from anybody else.
    taken: (f32, f32),
}

impl Toll {
    /// What is left of it on the next map.
    pub fn carried(self) -> Self {
        Self {
            morale: self.morale,
            experience: self.experience,
            ..Self::default()
        }
    }
}

impl Unit {
    /// So many points less each heal gives to a foe that the party has already done much damage to: one for each half of its health that
    /// it has lost to the party beyond the first whole, all together and also if it was healed since.
    ///
    /// The wiki does not know this. All of about 500 recorded heals of foes that had lost more than 1.5 times their health fit it exactly,
    /// such as Orison of Healing, Healing Burst, Healing Light, Healing Touch and Infuse Health. Stolen health, what costs the foe its
    /// own health, and heals of the party do not count.
    pub(super) fn less_healing_of_worn(&self) -> f32 {
        if !self.is_foe() {
            return 0.0;
        }
        let times = self.toll.taken.0 / self.max_health.max(1) as f32;
        ((2.0 * times).floor() - 2.0).max(0.0)
    }

    /// Whether morale means anything for it. Foes, spirits, minions and pets have none.
    fn has_morale(&self) -> bool {
        self.is_party() || self.is_companion()
    }

    /// Maximum health and energy that do not come from equipment, runes and effects. Only these change with morale.
    fn base(&self) -> (f32, f32) {
        // https://wiki.guildwars.com/wiki/Health: 100 at level 1, and 20 for each further one
        let health = 80 + 20 * self.agent.level as u32;
        let storage = self.fighter.as_ref().map_or(0, |it| it.stored_energy);
        (health as f32, (BASE_ENERGY + storage) as f32)
    }

    /// Changes the maximum health and energy apart from morale by so much. What is left of them changes with it, but nobody
    /// dies of that.
    pub fn change_most_by(&mut self, health: i32, energy: i32) {
        let old = (self.max_health as i32, self.max_energy as i32);
        (self.toll.most, self.max_health, self.max_energy) = self.most_with(health, energy);
        self.agent.max_health = self.max_health;
        self.agent.max_energy = self.max_energy;
        if self.is_up() {
            let (more_health, more_energy) = (
                self.max_health as i32 - old.0,
                self.max_energy as i32 - old.1,
            );
            let least = self.health.min(1.0);
            self.health = (self.health + more_health as f32).max(least);
            // https://wiki.guildwars.com/wiki/Energy: this can leave less than nothing
            self.energy += more_energy as f32;
        }
    }

    /// Whether [`Self::change_most_by`] nothing would change nothing.
    pub fn has_its_most(&self) -> bool {
        let agent = &self.agent;
        self.most_with(0, 0) == (self.toll.most, self.max_health, self.max_energy)
            && (agent.max_health, agent.max_energy) == (self.max_health, self.max_energy)
    }

    /// What of them comes from morale, and the maximum health and energy, if they change by so much apart from that.
    fn most_with(&self, health: i32, energy: i32) -> ((i32, i32), u32, u32) {
        let old = (self.max_health as i32, self.max_energy as i32);
        let raw = (
            old.0 - self.toll.most.0 + health,
            old.1 - self.toll.most.1 + energy,
        );
        // Those without a fighter do not have the numbers of the game
        let most = match self.fighter.is_some() && self.has_morale() {
            true => {
                let part = |base: f32| (base * self.toll.morale as f32 / 100.0).round() as i32;
                let base = self.base();
                // At least 1 is always left
                (
                    part(base.0).max((1 - raw.0).min(0)),
                    part(base.1).max((1 - raw.1).min(0)),
                )
            }
            false => (0, 0),
        };
        let sum = |raw: i32, more: i32| (raw + more).max(0) as u32;
        (most, sum(raw.0, most.0), sum(raw.1, most.1))
    }

    pub fn has_worst_morale(&self) -> bool {
        self.toll.morale <= WORST_MORALE
    }

    pub fn set_morale(&mut self, percent: i32) {
        self.toll.morale = percent.clamp(WORST_MORALE, BEST_MORALE);
        self.change_most_by(0, 0);
    }

    /// Experience takes off a death penalty, but gives no morale above 0.
    fn work_off(&mut self, points: u32) {
        let all = self.toll.experience + points;
        self.toll.experience = all % EXPERIENCE_FOR_ONE;
        let percent = (all / EXPERIENCE_FOR_ONE) as i32;
        if percent > 0 && self.toll.morale < 0 {
            self.set_morale((self.toll.morale + percent).min(0));
        }
    }

    /// It dies in any case when something on it ends, as with Vengeance. Deaths before that cost nothing either.
    // https://guildwars.fandom.com/wiki/Vengeance
    pub fn is_doomed(&self) -> bool {
        let mut deeds = self.staying.iter().flat_map(|it| &it.stay.on);
        deeds.any(|(when, deed)| {
            *when == When::Ends && deed.to == To::Holder && matches!(deed.what, Does::Destroy)
        })
    }

    /// Its death costs morale, however soon after a resurrection that is.
    // https://wiki.guildwars.com/wiki/Sacrifice
    pub fn forget_resurrection(&mut self) {
        self.toll.has_grace = false;
    }

    /// The dead have no energy and no adrenaline left.
    // https://wiki.guildwars.com/wiki/Death
    pub fn is_drained_by_death(&mut self) {
        self.energy = 0.0;
        for slot in &mut self.skills {
            slot.adrenaline = 0;
        }
    }
}

impl World {
    /// Somebody of the party has died. Not every death costs something.
    pub(super) fn worsen_morale(&mut self, index: usize) {
        let now = self.now;
        let unit = &mut self.units[index];
        let is_free = std::mem::take(&mut unit.toll.dies_free);
        let is_soon = unit.toll.revived_at.is_some_and(|at| {
            let died_at = unit.fell_at.unwrap_or(now);
            died_at.saturating_sub(at) < GRACE_TIME
        });
        if unit.has_morale() && !is_free && !(is_soon && unit.toll.has_grace) {
            unit.set_morale(unit.toll.morale - DEATH_PENALTY);
        }
    }

    /// It dies from a skill that does nothing else, as at the end of Vengeance and from Death Pact Signet. That costs no morale.
    // https://guildwars.fandom.com/wiki/Death_penalty
    pub(super) fn dies_free(&mut self, index: usize) {
        if self.units[index].is_up() {
            self.units[index].toll.dies_free = true;
            self.fell(index);
        }
    }

    /// Damage counts for the experience: a foe that mostly died from others gives none.
    pub(super) fn note_damage(&mut self, target: usize, by: usize, points: f32) {
        let is_from_party = !self.units[by].is_hostile();
        let unit = &mut self.units[target];
        let points = points.min(unit.health.max(0.0));
        let taken = &mut unit.toll.taken;
        match is_from_party {
            true => taken.0 += points,
            false => taken.1 += points,
        }
    }

    /// Whether the party gets anything for this dead foe. It does not for a revived one, nor for one that came again after its
    /// death or lost most to others.
    // https://guildwars.fandom.com/wiki/Loot
    pub(super) fn is_earned(&self, foe: usize) -> bool {
        let foe = &self.units[foe];
        let toll = &foe.toll;
        toll.revived_at.is_none() && !foe.has_returned() && toll.taken.1 <= toll.taken.0
    }

    /// Everybody of the party who is near and alive gets a part of the experience for a dead foe.
    pub(super) fn share_experience(&mut self, foe: usize) {
        let is_earned = self.is_earned(foe);
        let foe = &self.units[foe];
        let is_real = foe.is_foe() && foe.spirit.is_none() && foe.minion.is_none();
        if !is_real || !is_earned {
            return;
        }
        let is_boss = matches!(&foe.role, Role::Foe { kind, .. } if kind.boss);
        let level = foe.agent.level as i32;
        let gets = |unit: &Unit| {
            unit.has_morale() && unit.is_up() && unit.distance_to(foe) <= SHARING_RANGE
        };
        let members: Vec<usize> = (0..self.units.len())
            .filter(|&index| gets(&self.units[index]))
            .collect();
        for &index in &members {
            let own = self.units[index].agent.level as i32;
            let mut points = experience_for(level, own, is_boss, members.len() as u32);
            // The wiki gives this to all members. In the recording only the player got it
            if self.hard_mode && !matches!(self.units[index].role, Role::Hero { .. }) {
                points += points / 2;
            }
            self.units[index].toll.last_earned = points;
            self.earn_again(index);
            if points > 0 {
                self.react(index, index, When::Earns);
            }
        }
    }

    /// The player gets faction points, and not more than it can have.
    pub fn gain_points(&mut self, side: Faction, more: u32) {
        let all = &mut self.factions;
        let (points, most) = match side {
            Faction::Kurzick => (&mut all.kurzick, all.kurzick_max),
            Faction::Luxon => (&mut all.luxon, all.luxon_max),
        };
        *points = (*points + more).min(most.max(*points));
    }

    /// The player gets faction points for a dead foe while it has the blessing of a priest.
    // https://wiki.guildwars.com/wiki/Blessing_of_the_Kurzicks and .../Blessing_of_the_Luxons
    pub(super) fn earn_faction(&mut self, foe: usize) {
        let unit = &self.units[foe];
        let is_real = unit.is_foe() && unit.spirit.is_none() && unit.minion.is_none();
        if !is_real || unit.agent.level < 20 {
            return;
        }
        let is_boss = matches!(&unit.role, Role::Foe { kind, .. } if kind.boss);
        self.faction_kills += 1;
        let (each, boss) = match self.hard_mode {
            true => (20, 250),
            false => (10, 125),
        };
        let earned = match is_boss {
            true => boss.min(each * self.faction_kills),
            false => each,
        };
        let player = &self.units[0];
        let is_blessed = |by: [u32; 2]| {
            let mut effects = player.effects.iter();
            effects.any(|effect| by.contains(&effect.skill.0))
        };
        let of = (is_blessed(KURZICK_BLESSING), is_blessed(LUXON_BLESSING));
        for (is_blessed, side) in [(of.0, Faction::Kurzick), (of.1, Faction::Luxon)] {
            if is_blessed {
                self.gain_points(side, earned);
            }
        }
    }

    /// As much experience as for the last dead foe.
    pub(super) fn earn_again(&mut self, index: usize) {
        let points = self.units[index].toll.last_earned;
        match index {
            0 => self.gain_experience(points),
            _ => self.units[index].work_off(points),
        }
    }

    /// Takes so many percent off a death penalty.
    pub(super) fn less_penalty(&mut self, index: usize, percent: u32) {
        let unit = &mut self.units[index];
        if unit.toll.morale < 0 {
            unit.set_morale((unit.toll.morale + percent as i32).min(0));
        }
    }

    /// All that the player ever got.
    pub fn experience(&self) -> u32 {
        self.experience
    }

    /// As for a foe or a quest. It also takes off the player's death penalty.
    pub fn gain_experience(&mut self, points: u32) {
        let before = self.experience;
        self.experience += points;
        self.get_levels(before);
        if let Some(player) = self.units.first_mut() {
            player.work_off(points);
        }
    }
}

/// Blessing of the Kurzicks and of the Luxons, each in hard mode and in normal mode.
// GWA2_ID_Skills.au3, and the numbers of the skills in the game
const KURZICK_BLESSING: [u32; 2] = [593, 912];
const LUXON_BLESSING: [u32; 2] = [1946, 1947];

/// What one of `members` gets for a foe.
// https://wiki.guildwars.com/wiki/Experience and https://guildwars.fandom.com/wiki/Experience
fn experience_for(foe: i32, own: i32, is_boss: bool, members: u32) -> u32 {
    let all = match foe - own {
        _ if foe == 0 => 30 - 5 * own,
        0 => 100,
        more @ 1.. => (104 + 16 * more).min(280),
        less => 96 + 16 * less,
    };
    let all = all.max(0) as u32 * if is_boss { 2 } else { 1 };
    // To the nearest, and halves down
    (2 * all + members - 1) / (2 * members)
}

#[cfg(test)]
mod tests {
    use super::experience_for;

    #[test]
    fn experience_goes_by_the_table_of_the_wiki() {
        // Monster minus character, and what one alone gets
        let table = [
            (15, 280),
            (11, 280),
            (10, 264),
            (5, 184),
            (1, 120),
            (0, 100),
            (-1, 80),
            (-5, 16),
            (-6, 0),
            (-19, 0),
        ];
        for (more, points) in table {
            assert_eq!(experience_for(20 + more, 20, false, 1), points, "{more}");
        }
        assert_eq!(experience_for(0, 1, false, 1), 25);
        assert_eq!(experience_for(0, 20, false, 1), 0);
    }

    #[test]
    fn experience_is_split_and_halves_are_rounded_down() {
        assert_eq!(experience_for(22, 20, false, 4), 34);
        // 100 / 8 = 12.5, and 100 / 6 = 16.7
        assert_eq!(experience_for(20, 20, false, 8), 12);
        assert_eq!(experience_for(20, 20, false, 6), 17);
        // A boss doubles it before it is split
        assert_eq!(experience_for(20, 20, true, 8), 25);
    }
}
