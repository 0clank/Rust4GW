//! Single effects of the skills of monks and ritualists that the general rules would read wrongly, by their names like in
//! [`super::rare_effects`]. What each does is on its page in the wiki.

use gw_core::range;
use gw_record::world::Effect;
use gw_sim::fight::{
    Against, Deed, Does, Each, Gives, OnlyIf, Per, SkillKind, To, When, Which, While,
};

use super::effects::Reader;
use super::last_effects::foes_around;

const LIES_FOR: std::time::Duration = std::time::Duration::from_secs(2);

impl Reader<'_> {
    /// `None` leaves it to the rest.
    pub fn of_healers(&mut self, effect: &Effect) -> Option<()> {
        let name = self.skill.name.clone();
        let what = effect.what.as_str();
        // The spirit does these
        if self.spirit.is_some() {
            return self.of_spirits_that_pay(&name, effect);
        }
        let points = self.points(effect);
        let lasts = self.lasts(effect);
        match (name.as_str(), what) {
            // The health is that after losing half: https://wiki.guildwars.com/wiki/Flesh_of_My_Flesh
            ("Flesh of My Flesh", "resurrect") => {
                self.does_now(Does::LosePart(50), To::Own);
                let back = Does::Revive {
                    health: None,
                    energy: points?,
                };
                self.does_now(back, To::Target);
            }
            // Said with the resurrection
            ("Flesh of My Flesh", "cost") => {}
            ("Weapon of Quickening", "faster_recharge") => {
                for which in [Which::Spells, Which::Kind(SkillKind::Ritual)] {
                    let gives = Gives::FasterRecharge(which, points?);
                    self.gives_to(To::Target, lasts?, gives);
                }
            }
            ("Brutal Weapon", "more_attack_damage") => {
                let gives = Gives::StrikeHarder(points? as i32);
                let stay = self.stay(To::Target, lasts?);
                *stay = stay.clone().gives_while(While::NotEnchanted, gives);
            }
            // https://wiki.guildwars.com/wiki/Spirit_Transfer: the nearest one may be of a foe
            ("Spirit Transfer", "health_loss") => {
                self.does_now(Does::LoseHealth(points?), To::NearestAnySpirit);
            }
            ("Spirit Transfer", "heal") => {
                let heals = self.does_now(Does::Heal(0), To::Target);
                *heals = heals
                    .clone()
                    .for_each(Each::Points(5), Per::HealthLost, None);
            }
            // https://wiki.guildwars.com/wiki/Draw_Conditions: health gained, not healing
            ("Draw Conditions", "heal") => {
                let gains = self.does_now(Does::GainHealth(0), To::Own);
                *gains = gains
                    .clone()
                    .for_each(Each::Points(points?), Per::Removed, None);
            }
            // https://wiki.guildwars.com/wiki/Lamentation: near the one who uses it
            ("Lamentation", "damage") => {
                let hurts = Does::Damage(points?, None);
                let foes = foes_around(range::exact::NEARBY, true);
                self.does_now_if(hurts, foes, OnlyIf::SpiritOrCorpseNear);
            }
            // https://wiki.guildwars.com/wiki/Spirit_Bond: before the hit, by what it would do without any protection
            ("Spirit Bond", "heal") => {
                let heals = Deed::new(Does::Heal(points?), To::Holder);
                self.does_when(To::Target, lasts?, When::WouldTake(50), heals);
                let stay = self.stay(To::Target, lasts?);
                *stay = stay.clone().counted(10, When::WouldTake(50));
            }
            // Said with the healing
            ("Spirit Bond", "ends") => {}
            // https://wiki.guildwars.com/wiki/Vengeful_Weapon: before the damage
            ("Vengeful Weapon" | "Weapon of Remedy", _) => {
                let to = match what {
                    "life_stealing" => To::Target,
                    _ => To::Holder,
                };
                let deed = Deed::new(self.does(effect)?, to);
                let first = self.skill.does.first()?;
                let lasts = lasts.or(self.lasts(first));
                self.does_when(To::Target, lasts?, When::WouldLoseToFoe, deed);
                let stay = self.stay(To::Target, lasts?);
                *stay = stay.clone().counted(1, When::WouldLoseToFoe);
            }
            _ => return None,
        }
        Some(())
    }

    fn of_spirits_that_pay(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let points = self.points(effect);
        let spirit = self.spirit.clone()?;
        self.spirit = Some(match (name, effect.what.as_str()) {
            ("Rejuvenation", "heal") => spirit.heals_party(points?),
            // Said with the healing
            ("Rejuvenation", "health_loss") => spirit,
            // Said twice, for the foes and for the spirit itself
            ("Agony", "health_loss") => spirit.hurts_foes(points?),
            // It pays only if this attack has knocked somebody down
            ("Wanderlust", "knock_down") => {
                let pays = self.skill.does.iter().find(|it| it.what == "health_loss")?;
                let falls = Deed::new(Does::KnockDown(LIES_FOR), To::Target);
                let pays = Deed::new(Does::LoseHealth(0), To::Own).for_each(
                    Each::Points(self.points(pays)?),
                    Per::KnockedDown,
                    None,
                );
                let deeds = vec![falls.against([Against::Standing]), pays];
                spirit.attacks(Does::All(deeds))
            }
            ("Wanderlust", "health_loss") => spirit,
            _ => return None,
        });
        Some(())
    }
}
