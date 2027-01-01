//! What the ground of a map does to those who are on it, from the words of the database.

use std::time::Duration;

use gw_core::{MapId, Position, SkillId};
use gw_record::world::{self, GroundDoes, GroundPlace};
use gw_sim::fight::{Attributes, Condition, Deed, Does, Gives, OnlyIf, Stay, To, When, While};
use gw_sim::{GroundEffect, GroundFor, ms};

use super::{Answer, Loader};

/// What ends on the way out is given again before this is over.
const WHILE_THERE: Duration = ms(1_000);
const STEPPING: &str = "stepping on it";
const EACH_TIME: &str = "each time";

impl Loader<'_> {
    pub(super) fn ground_effects(&mut self, map: MapId) -> Answer<Vec<GroundEffect>> {
        for effect in world::missing_ground_effects(self.home, map.0)? {
            let what = format!("where {effect} is, or whether the map has it at all");
            let missing = self.missing.entry("The map".into()).or_default();
            missing.insert(what);
        }
        let known = world::ground_effects(self.home, map.0)?;
        let mut found = Vec::new();
        for effect in &known {
            let (read, missing) = read(effect);
            for what in missing {
                let of_this = self.missing.entry(effect.name.clone()).or_default();
                of_this.insert(what);
            }
            found.push(read);
        }
        Ok(found)
    }
}

/// The effect, and what of it cannot be simulated.
fn read(known: &world::GroundEffect) -> (GroundEffect, Vec<String>) {
    let is_for = match known.for_whom.as_str() {
        "party" => GroundFor::Party,
        "party and pets" => GroundFor::PartyAndPets,
        "no minions" => GroundFor::NoMinions,
        _ if known.spares_foes => GroundFor::NoFoes,
        _ => GroundFor::All,
    };
    let every = known.every.map(Duration::from_secs_f32);
    // Until it is given again, and a little longer
    let until_next = every.map_or(WHILE_THERE, |every| every + WHILE_THERE);
    let lasts = known.lasts.map(Duration::from_secs_f32);
    let mut stay = Stay::new(lasts.unwrap_or(until_next));
    let mut effect = GroundEffect::new(SkillId(known.effect), is_for);
    let mut missing = Vec::new();
    let mut has_any = false;
    let mut blows = Vec::new();
    for does in &known.does {
        if let Some(condition) = condition(does) {
            let lasts = Duration::from_secs_f32(does.amount);
            effect = effect.leaves(Stay::condition(condition, lasts));
            if does.starts_on.as_deref() == Some(STEPPING) {
                effect = effect.on_stepping();
            }
        } else if let Some(deed) = blow(does) {
            if does.starts_on.as_deref() == Some(STEPPING) {
                effect = effect.on_stepping();
            }
            blows.push(deed);
        } else if let Some(deed) = at_first(does) {
            effect = effect.at_first(deed);
        } else if does.what == "dies" {
            effect = effect.deadly();
            has_any = true;
        } else if let Some(more) = part(stay.clone(), does) {
            stay = more;
            has_any = true;
        } else {
            let of = does.of.as_deref().unwrap_or_default();
            missing.push(format!("{} {} {of}", does.what, does.amount).trim().into());
        }
    }
    if has_any {
        effect = effect.leaves(stay);
    }
    match known.after.map(Duration::from_secs_f32) {
        Some(after) if !blows.is_empty() => {
            effect = effect.at_first(Deed::new(Does::Later(after, blows), To::Target));
        }
        _ => effect = blows.into_iter().fold(effect, GroundEffect::at_first),
    }
    if known.lasts.is_none() {
        effect = effect.ends_outside();
    }
    let at_most = known.every_at_most.map(Duration::from_secs_f32);
    effect = match (every, at_most) {
        (Some(least), Some(most)) => effect.now_and_then(least, most),
        (Some(every), None) => effect.every(every),
        (None, _) => effect,
    };
    effect = effect.hits(known.percent);
    if let Some((works, rests)) = known.rests {
        let [works, rests] = [works, rests].map(Duration::from_secs_f32);
        effect = effect.rests(works, rests);
    }
    if known.only_standing {
        effect = effect.only_standing();
    }
    for place in &known.places {
        effect = match *place {
            GroundPlace::Circle { x, y, radius } => effect.circle(Position::new(x, y), radius),
            GroundPlace::Heights { from, low, high } => effect.heights(
                from.map(|(x, y)| Position::new(x, y)),
                low.unwrap_or(f32::NEG_INFINITY),
                high.unwrap_or(f32::INFINITY),
            ),
        };
    }
    (effect, missing)
}

fn condition(does: &GroundDoes) -> Option<Condition> {
    if does.what != "condition" {
        return None;
    }
    match does.of.as_deref()? {
        "bleeding" => Some(Condition::Bleeding),
        "burning" => Some(Condition::Burning),
        "crippled" => Some(Condition::Crippled),
        "dazed" => Some(Condition::Dazed),
        "poison" => Some(Condition::Poison),
        _ => None,
    }
}

/// What hits whoever comes there, or all who are there each time. Armor does not help.
fn blow(does: &GroundDoes) -> Option<Deed> {
    if !matches!(does.starts_on.as_deref()?, STEPPING | EACH_TIME) {
        return None;
    }
    let what = match does.what.as_str() {
        "damage" => Does::Damage(does.amount as u32, None),
        "interrupt" => Does::Interrupt { only_spells: false },
        _ => return None,
    };
    Some(Deed::new(what, To::Target))
}

/// What happens at once to whoever comes there.
fn at_first(does: &GroundDoes) -> Option<Deed> {
    match (does.what.as_str(), does.starts_on.as_deref()?) {
        ("health_loss", STEPPING) => {
            let points = does.amount as u32;
            Some(Deed::new(Does::LoseHealth(points), To::Holder))
        }
        _ => None,
    }
}

/// `None` if it cannot be simulated.
fn part(stay: Stay, does: &GroundDoes) -> Option<Stay> {
    let (percent, points) = (does.amount as u32, does.amount as u32);
    let on_holder = |does| Deed::new(does, To::Holder);
    let gives = match (
        does.what.as_str(),
        does.of.as_deref(),
        does.starts_on.as_deref(),
    ) {
        ("slower_move", None, None) => Gives::SlowerMove(percent),
        ("faster_move", None, None) => Gives::FasterMove(percent),
        ("moves_at", None, None) => Gives::MovesAt(percent),
        ("health_regeneration", None, None) => Gives::HealthPips(does.amount),
        ("damage_percent", None, None) => Gives::DealsPercent(does.amount as i32),
        ("less_healing", None, None) => Gives::HealsPercent(-(does.amount as i32)),
        ("ranks", None, None) => Gives::MoreRanks(Attributes::All, does.amount as i32),
        ("longer_effects", Some("enchantments"), None) => {
            Gives::EnchantmentsLonger(does.amount as i32)
        }
        ("longer_effects", Some("conditions"), None) => Gives::ConditionsLonger(does.amount as i32),
        ("heal", None, Some("skill used")) => {
            return Some(stay.on(When::UsesSkill, on_holder(Does::Heal(points))));
        }
        ("health_loss", None, Some("skill used")) => {
            return Some(stay.on(When::UsesSkill, on_holder(Does::LoseHealth(points))));
        }
        ("health_loss", None, Some("each second")) => {
            return Some(stay.on(When::EachSecond, on_holder(Does::LoseHealth(points))));
        }
        ("health_loss", None, Some("each second while moving")) => {
            let deed = on_holder(Does::LoseHealth(points)).only_if(OnlyIf::Own(While::Moving));
            return Some(stay.on(When::EachSecond, deed));
        }
        ("energy_loss", None, Some("attack or skill used")) => {
            return Some(stay.on(When::Acts, on_holder(Does::LoseEnergy(points))));
        }
        _ => return None,
    };
    Some(stay.gives(gives))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn all_effects_of_the_ground_with_a_place_are_simulated() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut names = Vec::new();
        for map in [46, 196, 213, 218, 220, 222, 225, 237] {
            for effect in world::ground_effects(&home, map).unwrap() {
                let (_, missing) = read(&effect);
                assert!(missing.is_empty(), "{}: {missing:?}", effect.name);
                names.push(effect.name);
            }
        }
        let wanted = [
            "Fount Of Maguuma",
            "Icy Ground",
            "Miasma",
            "Cathedral Collapse",
            "Cathedral Collapse",
            "Blessed Water",
            // The traps of Sunjiang District only show the condition that they give
            "Bleeding",
            "Burning",
            "Poison",
            "Dazed",
            "Aura of the Grove",
            "Acid Trap",
            "Haiju Lagoon Water",
        ];
        assert_eq!(names, wanted);
    }

    /// https://wiki.guildwars.com/wiki/Stone_Spores
    #[test]
    fn spores_make_weaker_in_all_ways() {
        let does = |what: &str, amount| GroundDoes {
            what: what.into(),
            amount,
            of: None,
            starts_on: None,
        };
        let spores = [
            (does("damage_percent", -33.0), Gives::DealsPercent(-33)),
            (does("less_healing", 33.0), Gives::HealsPercent(-33)),
            (does("ranks", -2.0), Gives::MoreRanks(Attributes::All, -2)),
        ];
        for (does, gives) in spores {
            let stay = part(Stay::new(ms(10_000)), &does).unwrap();
            let stay = format!("{stay:?}");
            assert!(stay.contains(&format!("[{gives:?}]")), "{stay}");
        }
    }
}
