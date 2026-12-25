//! The pets of rangers and what skills do with them. https://wiki.guildwars.com/wiki/Pet

use std::time::Duration;

use gw_core::range;
use gw_record::world::{Effect, Skill};
use gw_sim::fight::{
    Against, DamageKind, Deed, Does, Fighter, Gives, Minion, OnlyIf, SkillKind, Stay, To, When,
};

use super::effects::{Reader, UNTIL_REMOVED};

pub const BEAST_MASTERY: &str = "Beast Mastery";
/// Without a critical hit, of an elder pet of level 20 with 12 ranks. The wiki has no numbers for other ranks and levels. The level
/// counts by itself, as for everybody.
const DAMAGE: (u32, u32) = (17, 29);
/// https://wiki.guildwars.com/wiki/Attack_speed. Four kinds of animals take a little less.
const HITS_EVERY: Duration = Duration::from_secs(2);
/// Outside of PvP they deal 33% more damage and take 33% less.
const STRONGER: u32 = 33;
const FASTER: u32 = 25;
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

pub fn pet(level: u32, beast_mastery: u32) -> Minion {
    let fighter = Fighter::new(level)
        .armor(3 * level as i32 + 20)
        .weapon(DAMAGE, DamageKind::Physical, HITS_EVERY)
        .criticals_of_pet(beast_mastery)
        // https://wiki.guildwars.com/wiki/Infusion: pets always are
        .infused(5);
    let stay = Stay::new(UNTIL_REMOVED)
        .gives(Gives::DealsPercent(STRONGER as i32))
        .gives(Gives::LessDamage(STRONGER))
        .gives(Gives::FasterMove(FASTER));
    // From 10 s without any rank to 1 s with 20
    let hurts_for = 10_000_u32.saturating_sub(450 * beast_mastery);
    Minion::new(fighter, 20 * level + 80, range::exact::TOUCH)
        .stays(stay)
        .as_pet(Duration::from_millis(hurts_for.into()))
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
