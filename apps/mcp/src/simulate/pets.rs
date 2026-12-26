//! The pets of rangers and what skills do with them. https://wiki.guildwars.com/wiki/Pet

use std::time::Duration;

use gw_core::{SkillId, range};
use gw_record::world::{Effect, Pets, Skill};
use gw_sim::fight::{
    Against, Deed, Does, Fighter, Gives, Minion, OnlyIf, SkillKind, Stay, To, When,
};

use super::Answer;
use super::effects::{self, Reader, UNTIL_REMOVED};

pub const BEAST_MASTERY: &str = "Beast Mastery";
/// Nobody knows which pets foes and recorded characters have. Most kinds are like a wolf, and elder ones are in the middle.
const USUAL: (&str, &str) = ("Wolf", "Elder");
/// Three attacks, and then the skill that some of them have.
const BEFORE_SKILL: u32 = 3;
/// Outside of PvP they deal 33% more damage and take 33% less.
const STRONGER: u32 = 33;
/// https://wiki.guildwars.com/wiki/Pet_attack
const ATTACK_WAITS: Duration = Duration::from_secs(10);

pub fn needs_pet(skill: &Skill) -> bool {
    skill.skill_type.contains("pet attack")
        || matches!(skill.name.as_str(), "Charm Animal" | "Charm Drake")
        || is_for_pet(skill)
}

/// It does something to the pet of its user.
pub fn is_for_pet(skill: &Skill) -> bool {
    let mut does = skill.does.iter();
    does.any(|it| it.to.as_deref() == Some("pet"))
}

/// A pet of this kind that has become this. The numbers are those of level 20, as the only ones that the wiki has: it is taken for
/// granted that others hit as hard, and are as much healthier or weaker.
pub fn pet(
    pets: &Pets,
    is: Option<&(String, String)>,
    level: u32,
    beast_mastery: u32,
) -> Answer<Minion> {
    let is = is.map_or(USUAL, |(kind, evolution)| (kind, evolution));
    let is_it = |name: &str, wanted: &str| name.eq_ignore_ascii_case(wanted);
    let animal = pets.animals.iter().find(|it| is_it(&it.name, is.0));
    let animal = animal.ok_or_else(|| format!("nobody can tame a {}", is.0))?;
    let evolution = pets.evolutions.iter().find(|it| is_it(&it.name, is.1));
    let evolution = evolution.ok_or_else(|| format!("no pet becomes {}", is.1))?;
    let kind = match is_it(&evolution.name, "Dire") {
        true => &animal.damage_type_if_dire,
        false => &animal.damage_type,
    };
    let kind = effects::damage_kind(kind);
    let mut fighter = Fighter::new(level)
        .armor(3 * level as i32 + 20)
        .weapon(evolution.damage, kind, animal.attack_time)
        .beast_mastery(beast_mastery)
        // https://wiki.guildwars.com/wiki/Infusion: pets always are
        .infused(5);
    if let Some((skill, takes)) = animal.each_fourth_attack {
        fighter = fighter.slow_attack(BEFORE_SKILL, SkillId(skill), takes);
    }
    let health = (20 * level + 80).saturating_add_signed(evolution.health);
    let stay = Stay::new(UNTIL_REMOVED)
        .gives(Gives::DealsPercent(STRONGER as i32))
        .gives(Gives::LessDamage(STRONGER))
        .gives(Gives::FasterMove(animal.faster_move));
    // From 10 s without any rank to 1 s with 20
    let hurts_for = 10_000_u32.saturating_sub(450 * beast_mastery);
    let pet = Minion::new(fighter, health.max(1), range::exact::TOUCH).stays(stay);
    Ok(pet.as_pet(Duration::from_millis(hurts_for.into())))
}

impl Reader<'_> {
    /// What has to do with a pet. `None` leaves it to the rest.
    pub fn of_pet(&mut self, effect: &Effect) -> Option<()> {
        if self.kind == SkillKind::PetAttack {
            return self.of_pet_attack(effect);
        }
        let only_if = effect.only_if.as_deref();
        let is_to_pet = effect.to.as_deref() == Some("pet");
        if effect.on.as_deref() == Some("each hit") && only_if == Some("pet's attacks") {
            // Only of those that say who gets it
            effect.to.as_ref()?;
            let deed = Deed::new(self.more_does(effect)?, To::Own);
            let lasts = self.lasts(effect)?;
            let stay = self.stay(To::Pet, lasts);
            *stay = stay.clone().on(When::Hits, deed);
            return Some(());
        }
        let is_known = matches!(only_if, None | Some("pet is alive" | "pet is dead"));
        if !is_to_pet || !is_known || effect.on.is_some() {
            return None;
        }
        let does = match effect.what.as_str() {
            "heal" => Does::Heal(self.points(effect)?),
            "resurrect" => Does::RevivePet(self.points(effect)?),
            _ => {
                let gives = self.more_gives(effect)?;
                let lasts = self.lasts(effect)?;
                let stay = self.stay(To::Pet, lasts);
                *stay = gives.into_iter().fold(stay.clone(), Stay::gives);
                return Some(());
            }
        };
        let to = match does {
            Does::RevivePet(_) => To::Own,
            _ => To::Pet,
        };
        self.deeds.push(Deed::new(does, to));
        Some(())
    }

    /// The next hit of the pet does all of it.
    fn of_pet_attack(&mut self, effect: &Effect) -> Option<()> {
        let does = match effect.what.as_str() {
            "more_attack_damage" | "damage" => {
                let points = self.points(effect)? * (100 + STRONGER);
                Does::Damage((points as f32 / 100.0).round() as u32, None)
            }
            _ => self.more_does(effect)?,
        };
        let to = match effect.to.as_deref() {
            Some("pet") => To::Holder,
            _ => self.more_to(effect)?,
        };
        let to = match to {
            // The user is not in the middle of it, but the target of the pet
            To::FoesNear { range, most } => To::FoesAround {
                range,
                with_target: true,
                most,
            },
            to => to,
        };
        let deed = Deed::new(does, to).against(super::more_effects::all_against(effect)?);
        let deed = match (effect.on.as_deref(), effect.only_if.as_deref()) {
            (None | Some("hit"), None | Some("pet's attack")) => deed,
            (Some("hit"), Some("below 50% health, pet's attack")) => {
                deed.against([Against::HealthBelow(50)])
            }
            (Some("interrupt"), Some(text)) if text.starts_with("the interrupted skill") => {
                deed.only_if(OnlyIf::Interrupted)
            }
            _ => return None,
        };
        let stay = self.stay(To::Pet, ATTACK_WAITS);
        *stay = stay.clone().on(When::Hits, deed).counted(1, When::Hits);
        Some(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::path::Path;

    use gw_record::world;

    use super::*;

    fn made(is: Option<(&str, &str)>) -> Answer<String> {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let is = is.map(|(kind, evolution)| (kind.to_owned(), evolution.to_owned()));
        let pet = pet(&world::pets(&home).unwrap(), is.as_ref(), 20, 14)?;
        Ok(format!("{pet:?}"))
    }

    /// https://wiki.guildwars.com/wiki/Animal_companion: a pet of level 20 has 480 health and hits for 17 to 29, and a dire one has 60
    /// less and hits for 20 to 32. The other numbers are on the pages of the animals.
    #[test]
    fn a_pet_is_what_its_kind_and_its_evolution_make_it() {
        let all = [
            (None, "(17, 29)", "Slashing", "2s", 480, 25),
            (
                Some(("Black Widow", "Hearty")),
                "(15, 25)",
                "Piercing",
                "2s",
                540,
                25,
            ),
            (
                Some(("racing beetle", "dire")),
                "(20, 32)",
                "Slashing",
                "1.33s",
                420,
                0,
            ),
            (
                Some(("Raven", "Elder")),
                "(17, 29)",
                "Piercing",
                "2s",
                480,
                25,
            ),
            (
                Some(("Raven", "Dire")),
                "(20, 32)",
                "Slashing",
                "2s",
                420,
                25,
            ),
            (
                Some(("Hound of Balthazar", "Playful")),
                "(17, 27)",
                "Fire",
                "2s",
                510,
                25,
            ),
        ];
        for (is, damage, kind, every, health, faster) in all {
            let made = made(is).unwrap();
            for part in [
                format!(" weapon: {damage},"),
                format!(" weapon_kind: {kind},"),
                format!(" attack_time: {every},"),
                format!(" health: {health},"),
                format!("FasterMove({faster})"),
                "armor: 80,".to_owned(),
                "beast_mastery: Some(14)".to_owned(),
                "slow_attack: None".to_owned(),
            ] {
                assert!(made.contains(&part), "{is:?}: {part}: {made}");
            }
        }
        let bear = made(Some(("Black Bear", "Elder"))).unwrap();
        let slow = "slow_attack: Some(SlowAttack { after: 3, skill: SkillId(511), time: 4s })";
        assert!(bear.contains(slow), "{bear}");
        assert!(made(Some(("Black Beer", "Elder"))).is_err());
        assert!(made(Some(("Black Bear", "Older"))).is_err());
    }
}
