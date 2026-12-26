//! How soon heroes renew what they keep up while no foe is in their reach.
//!
//! The wiki says that they keep such skills up in and out of fights (<https://wiki.guildwars.com/wiki/Hero_behavior>), but not how soon they
//! notice that one is missing. The numbers are from recordings of twelve maps: how often in a second a hero that did nothing else, and had
//! the skill ready, used it. Most were used at once or not for a long time, so there is one number for the first moments and one for
//! later.

use std::time::Duration;

use gw_core::ids::SkillId;

use super::act::GUARDED;
use super::choose::heals_all_minions;
use super::{THINK, World};
use crate::fight::SkillKind;
use crate::scenario::SimSkill;

/// Up to 300, 600 and 1,300 from the player and further away.
type ByDistance = [f32; 4];
/// So long after a foe was in reach.
type Later = &'static [(Duration, ByDistance)];

const fn seconds(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

const UP_TO: [f32; 3] = [300.0, 600.0, GUARDED];
/// So long a skill counts as just missing.
const AT_ONCE: Duration = seconds(3);

/// Life. Away from fights it was used within 4 s in 193 of 400 cases, and in 9 of 99 more than 1,300 from the player. For about 18 s after
/// a fight it was used as soon as it was ready, 100 of 120 times, wherever the player was. More than 30 s after one a hero within 300 of a
/// player that walks used it 50 times in a minute, no matter how long it had been ready, those up to 600 at first 8 times and then 2, and
/// those further away 2 to 6 times and then hardly ever.
const RITUALS: (ByDistance, Later) = (
    [3.0, 0.23, 0.2, 0.04],
    &[
        (seconds(18), [0.8, 0.8, 0.8, 0.02]),
        (seconds(30), [0.8, 0.25, 0.1, 0.02]),
        (seconds(70), [0.8, 0.06, 0.01, 0.003]),
        (Duration::MAX, [0.8, 0.035, 0.003, 0.003]),
    ],
);
/// Protective Was Kaolai: within 4 s 19 of 21 times next to the player, 27 of 64 at up to 600, 21 of 97 at up to 1,300 and 4 of 34 further
/// away.
const ITEMS: (ByDistance, Later) = (
    [1.0, 0.2, 0.08, 0.04],
    &[
        (seconds(70), [0.3, 0.11, 0.06, 0.008]),
        (Duration::MAX, [0.2, 0.05, 0.025, 0.004]),
    ],
);
/// Soul Twisting, which takes no time: 271 of 273 times.
const WITHOUT_CASTING: (ByDistance, Later) = (
    [3.0; 4],
    &[
        (seconds(70), [0.25; 4]),
        (Duration::MAX, [0.05, 0.05, 0.12, 0.03]),
    ],
);
/// Boon of Creation: 191 of 201 times up to 1,300 from the player, and never in 5 cases further away.
const BOON_OF_CREATION: SkillId = SkillId(1230);
const BOON: (ByDistance, Later) = ([3.0, 3.0, 1.0, 0.03], OTHERS.1);
/// Masochism: 20 of 20 times next to the player, 63 of 79 at up to 600, 94 of 136 at up to 1,300 and 8 of 47 further away.
const OTHERS: (ByDistance, Later) = (
    [1.0, 0.5, 0.4, 0.06],
    &[
        (seconds(70), [0.1, 0.08, 0.07, 0.007]),
        (Duration::MAX, [0.06, 0.035, 0.03, 0.003]),
    ],
);

/// Blood of the Master, once two minions are below half: the part of the heroes that uses it in that moment. In 23 recordings 21 of 34 up to
/// 300 from the player did within half a second, 80 of 131 up to 600 and 170 of 461 up to 1,300. Further away it was hardly ever used.
/// Some are busy or further away in that moment, so the part here is higher than that.
const HEALS_MINIONS_NOW: ByDistance = [0.65, 0.6, 0.6, 0.01];
/// How often in a second the others do later, when it has been possible for less than this. At 300 to 600 it was 30 times in 63 s before two
/// seconds were over and 20 times in 422 s after three, at up to 1,300 33 times in 280 s and 9 times in 1,011 s. Next to the player it did
/// not matter how long.
const HEALS_MINIONS: [(Duration, ByDistance); 3] = [
    (seconds(2), [0.6, 0.7, 0.17, 0.003]),
    (seconds(8), [0.6, 0.045, 0.02, 0.003]),
    (Duration::MAX, [0.6, 0.045, 0.005, 0.003]),
];

impl World {
    /// Whether a hero without a foe in reach thinks now of this skill, which it keeps up or heals its minions with.
    pub(super) fn renews_now(&mut self, index: usize, slot: usize, skill: &SimSkill) -> bool {
        let is_missing = self.use_for(index, skill, None).is_some();
        let now = self.now;
        let since = &mut self.units[index].skills[slot].missing_since;
        if !is_missing {
            *since = None;
            return false;
        }
        let is_new = since.is_none();
        let missing = now - *since.get_or_insert(now);
        if heals_all_minions(skill) {
            let step = self.step_from_player(index);
            let later = HEALS_MINIONS.iter().find(|it| missing < it.0);
            let often = later.map_or(0.0, |it| it.1[step] * THINK.as_secs_f32());
            return self.comes_true(if is_new {
                HEALS_MINIONS_NOW[step]
            } else {
                often
            });
        }
        let often = self.renews_in_calm(index, skill, missing);
        self.comes_true(often * THINK.as_secs_f32())
    }

    /// How often in a second it does so. It could have used the skill for this long.
    fn renews_in_calm(&self, index: usize, skill: &SimSkill, missing: Duration) -> f32 {
        let (at_once, later) = match skill.kind {
            SkillKind::Ritual => RITUALS,
            SkillKind::Item => ITEMS,
            _ if skill.data.activation.is_zero() => WITHOUT_CASTING,
            _ if skill.data.id == BOON_OF_CREATION => BOON,
            _ => OTHERS,
        };
        let step = self.step_from_player(index);
        let calm = self.units[index]
            .last_foe
            .map(|(at, _)| self.now.saturating_sub(at));
        let calm = calm.unwrap_or(Duration::MAX);
        let later = later.iter().find(|it| calm <= it.0);
        let later = later.map_or(0.0, |it| it.1[step]);
        match missing < AT_ONCE {
            true => later.max(at_once[step]),
            false => later,
        }
    }

    /// The place of its distance from the player in [`ByDistance`].
    fn step_from_player(&self, index: usize) -> usize {
        let away = self.units[0].distance_to(&self.units[index]);
        UP_TO.iter().filter(|&&to| away > to).count()
    }
}
