//! What foes do with their weapons, apart from what their spells do.

use gw_core::FightMessage;

use super::{Stay, count};

/// An attack of a foe that did not arrive yet.
pub(super) struct Blow {
    target: u32,
    /// Not of a skill.
    is_plain: bool,
}

/// A spirit or a minion, as far as nobody tells more about it.
pub(super) struct Summoned {
    health: f32,
    armor: f32,
}

impl Summoned {
    /// 20 health for each level and 4% more for each rank of Spawning Power: https://wiki.guildwars.com/wiki/Spirit. The recorded ones
    /// of ritualists had about 12 ranks. Their armor is measured: 6 for each level.
    pub(super) fn spirit(level: u8) -> Self {
        let level = f32::from(level);
        Self {
            health: 30.0 * level,
            armor: 6.0 * level,
        }
    }

    /// https://wiki.guildwars.com/wiki/Minion: 2.84 to 3.75 armor for each level.
    pub(super) fn minion(level: u8) -> Self {
        let level = f32::from(level);
        Self {
            health: 80.0 + 20.0 * level,
            armor: 3.0 * level,
        }
    }

    /// What a hit would have done to 60 armor: https://wiki.guildwars.com/wiki/Damage_calculation.
    fn on_usual_armor(&self, part: f32, points: Option<i32>) -> i32 {
        let points = points.map_or(-part * self.health, |points| -points as f32);
        (points * ((self.armor - 60.0) / 40.0).exp2()).round() as i32
    }
}

impl Stay {
    /// A foe begins an attack, or does something else, without a target.
    pub(super) fn begins(&mut self, foe: u32, target: Option<u32>, is_plain: bool) {
        if let Some(foe) = self.in_sight.get_mut(&foe) {
            foe.blow = target.map(|target| Blow { target, is_plain });
        }
    }

    /// Only the first hit on the target of an attack is that of the weapon. Spells that go by armor are told in the same way, and most
    /// foes have more hits of those. They are never critical, so they made fighters look like those who are not.
    pub(super) fn hears_hit(
        &mut self,
        (agent, by): (u32, u32),
        id: u32,
        part: f32,
        points: Option<i32>,
    ) {
        let is_critical = id == FightMessage::CRITICAL;
        if !is_critical && id != FightMessage::DAMAGE {
            return;
        }
        let Some(foe) = self.in_sight.get_mut(&by) else {
            return;
        };
        let Some(blow) = foe.blow.take_if(|blow| blow.target == agent) else {
            return;
        };
        let kind = foe.kind;
        let on_summoned = self.summoned.get(&agent);
        let on_summoned = on_summoned.map(|it| it.on_usual_armor(part, points));
        let is_me = self.me == Some(agent);
        let numbers = self.numbers(kind);
        count(
            &mut numbers.attacks,
            if is_critical { "critical" } else { "hit" },
        );
        if let Some(points) = on_summoned.filter(|_| blow.is_plain && !is_critical) {
            count(&mut numbers.plain_damage, points);
        }
        if let Some(points) = points.filter(|_| is_me) {
            let damage = match is_critical {
                true => &mut numbers.critical_damage,
                false => &mut numbers.damage,
            };
            count(damage, -points);
        }
    }

    pub(super) fn ends_attack(&mut self, foe: u32, how: &str) {
        let Some(foe) = self.in_sight.get_mut(&foe) else {
            return;
        };
        foe.blow = None;
        let kind = foe.kind;
        count(&mut self.numbers(kind).attacks, how);
    }
}
