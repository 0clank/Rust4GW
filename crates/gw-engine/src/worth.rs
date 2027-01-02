//! How much the party gains by attacking a foe next, from what 61 recorded visits to maps show.

use gw_core::{Agent, Profession, range};
use gw_data::foes_in_fights::in_fights;

/// Each foe around the target is hit by skills for an area too. Recorded: 30 ± 2 points more in a second with the player's newest team,
/// and 25 ± 1 with all.
const CROWD: f32 = 27.0;
const MOST_IN_CROWD: usize = 5;
/// The party hits those without the armor of a warrior or ranger so much harder.
const SOFT: f32 = 15.0;
/// For a target further away than [`CLOSE`] the party does so much less for each [`FURTHER`], because some have to walk first.
const WAY: f32 = 48.0;
const CLOSE: f32 = 700.0;
const FURTHER: f32 = 500.0;
/// Whoever does not fight yet may bring others.
const PEACEFUL: f32 = 60.0;
/// What a foe takes from the party counts so much, if what it heals counts 1. Spirits and minions are made again.
const OF_PARTY: f32 = 1.0;
const OF_SUMMONED: f32 = 0.2;
/// A fight lasts about so many seconds for each foe, and for no more than [`MOST_LEFT`] of them it is sure enough what will happen.
const EACH_LASTS: f32 = 3.5;
const MOST_LEFT: usize = 12;
/// What the party takes from its target in a second.
const KILLS: f32 = 135.0;
const WALKS: f32 = 288.0;
/// What a player who fights hand to hand takes from foes in a second, but not on the way to one.
const BY_HAND: f32 = 150.0;
/// If the game does not tell it yet: those of level 26, and bosses of level 30.
const HEALTH: f32 = 720.0;
const HEALTH_OF_BOSS: f32 = 1_550.0;
/// A target is left alive only for one that is worth so much more.
pub(crate) const MUCH_MORE: f32 = 40.0;

/// The foes of a fight, to compare them with each other.
pub(crate) struct Foes<'a> {
    all: &'a [&'a Agent],
    /// How far the player has to walk to a foe.
    way: &'a dyn Fn(&Agent) -> f32,
    fights_by_hand: bool,
    /// Somebody of them has noticed the party.
    is_fight: bool,
    /// Seconds.
    left: f32,
}

impl<'a> Foes<'a> {
    pub fn new(all: &'a [&'a Agent], way: &'a dyn Fn(&Agent) -> f32, fights_by_hand: bool) -> Self {
        let counted = all.iter().filter(|foe| !foe.is_spirit()).count();
        Self {
            all,
            way,
            fights_by_hand,
            is_fight: all.iter().any(|foe| has_begun(foe)),
            left: counted.min(MOST_LEFT) as f32 * EACH_LASTS,
        }
    }

    /// Points of health for each second that the party attacks it: what it takes from the foes, and what it saves because this one can
    /// heal and hurt no more until the end of the fight.
    pub fn worth(&self, foe: &Agent) -> f32 {
        let away = (self.way)(foe);
        let is_beside =
            |other: &&&Agent| other.id != foe.id && other.distance_to(foe) <= range::exact::NEARBY;
        let crowd = self.all.iter().filter(is_beside).count().min(MOST_IN_CROWD);
        let mut worth = CROWD * crowd as f32;
        worth -= WAY * (away - CLOSE).max(0.0) / FURTHER;
        if !has_armor(foe) {
            worth += SOFT;
        }
        if self.is_fight && !has_begun(foe) {
            worth -= PEACEFUL;
        }
        let mut gains = harm(foe) * self.left;
        if self.fights_by_hand {
            gains -= BY_HAND * (away - range::exact::TOUCH).max(0.0) / WALKS;
        }
        worth + gains / self.dies_in(foe, away)
    }

    /// Seconds, once the party attacks it.
    fn dies_in(&self, foe: &Agent, away: f32) -> f32 {
        let most = match foe.max_health {
            0 if foe.is_boss() => HEALTH_OF_BOSS,
            0 => HEALTH,
            most => most as f32,
        };
        let walk = (away - range::exact::SPELL).max(0.0) / WALKS;
        (foe.health * most / KILLS + walk).max(1.0)
    }
}

/// What it heals and hurts in a second.
fn harm(foe: &Agent) -> f32 {
    let did = in_fights(foe.model, foe.primary, foe.is_boss());
    did.heals + OF_PARTY * did.hurts_party + OF_SUMMONED * did.hurts_summoned
}

fn has_begun(foe: &Agent) -> bool {
    foe.is_fighting() || foe.health < 1.0
}

fn has_armor(foe: &Agent) -> bool {
    use Profession::{Paragon, Ranger, Warrior};
    matches!(foe.primary, Some(Warrior | Ranger | Paragon))
}
