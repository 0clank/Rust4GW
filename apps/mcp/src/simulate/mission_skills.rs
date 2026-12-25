//! Forms, titles, and skills of missions and of things that are carried, by their names like in [`super::rare_effects`].

use gw_core::range;
use gw_record::world::Effect;
use gw_sim::fight::{
    Against, Attributes, Condition, DamageKind, Deed, Does, Gives, Stay, To, When, Which,
};

use super::effects::{Reader, UNTIL_REMOVED};
use super::last_effects::foes_near;

const ADJACENT: f32 = range::exact::ADJACENT;
const NEARBY: f32 = range::exact::NEARBY;
const EARSHOT: f32 = range::exact::EARSHOT;
/// What the player gets back for each hit in the first form of the bear. A guess: the wiki does not say how much it is.
// https://wiki.guildwars.com/wiki/Ursan_Aura
const ENERGY_OF_HITS: u32 = 1;
/// The skills of each form in their order, by their numbers in the game, and of which kind they are in the database. The game
/// has the same numbers for those of a quest.
// https://wiki.guildwars.com/wiki/Norn_Blessing_skill
pub const FORMS: [(&str, &[u32], &str); 4] = [
    (
        "Ursan Blessing",
        &[2375, 2376, 2377, 2378, 2389],
        "norn Blessing skill",
    ),
    (
        "Volfen Blessing",
        &[2380, 2381, 2382, 2383, 2389],
        "norn Blessing skill",
    ),
    (
        "Raven Blessing",
        &[2385, 2386, 2387, 2388, 2389],
        "norn Blessing skill",
    ),
    (
        "Ursan Aura",
        &[2375, 2376, 2377, 2378],
        "blood Washes Blood skill",
    ),
];
/// Titles that do something as long as they are shown: the number of the skill, and the only region where they do.
// https://wiki.guildwars.com/wiki/Heart_of_the_Norn: "Norn territory is the Far Shiverpeaks region"
pub const TITLES: [(&str, u32, Option<&str>); 5] = [
    ("LIGHTBRINGER_TITLE", 1813, None),
    ("ASURA_TITLE", 2372, Some("Tarnished Coast")),
    ("NORN_TITLE", 2373, Some("Far Shiverpeaks")),
    ("DWARF_TITLE", 2424, None),
    ("EBON_VANGUARD_TITLE", 2427, None),
];

impl Reader<'_> {
    /// `None` leaves it to the rest, which may know it.
    pub fn of_missions(&mut self, name: &str, effect: &Effect) -> Option<()> {
        self.of_forms(name, effect)
            .or_else(|| self.of_titles(name, effect))
            .or_else(|| self.of_carried(name, effect))
    }

    fn of_forms(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let points = self.points(effect);
        let lasts = self.while_of(effect);
        match (name, what) {
            ("Ursan Blessing" | "Volfen Blessing" | "Raven Blessing", "other") => {
                let most = self.points(self.other("max_health")?)?;
                let gives = Gives::InForm {
                    armor: Some(if name == "Ursan Blessing" { 100 } else { 80 }),
                    health: Some(most),
                };
                self.gives_to(To::Own, lasts, gives);
                self.gives_to(To::Own, lasts, Gives::SetRanks(Attributes::All, 0));
            }
            // Said with the form, and see Does::TakeForm
            ("Ursan Blessing" | "Volfen Blessing" | "Raven Blessing", "cost" | "max_health") => {}
            ("Totem of Man", _) => {
                self.does_now(Does::LeaveForm, To::Own);
            }
            ("Ursan Aura", "energy_gain") if effect.on.is_none() => {
                self.does_now(Does::GainEnergy(1_000), To::Own);
            }
            ("Ursan Aura", "energy_gain") => {
                let gains = Deed::new(Does::GainEnergy(ENERGY_OF_HITS), To::Own);
                for when in [When::Hurt, When::Deals] {
                    self.does_when(To::Own, UNTIL_REMOVED, when, gains.clone());
                }
            }
            ("Ursan Aura", "ends") => {
                let ends = Deed::new(Does::EndThis, To::Holder);
                self.does_when(To::Own, UNTIL_REMOVED, When::Drained, ends);
            }
            ("Ursan Aura", _) => {
                let gives = match what {
                    "energy_regeneration" => Gives::EnergyPips(-(points? as f32)),
                    "armor" => Gives::Armor(points? as i32),
                    "max_health" => Gives::Health(points? as i32),
                    _ => Gives::InForm {
                        armor: None,
                        health: None,
                    },
                };
                self.gives_to(To::Own, UNTIL_REMOVED, gives);
            }
            // Nothing of a fight
            ("Ursan Force", "other") => {}
            ("Volfen Pounce", "damage") => {
                let hurts = Deed::new(Does::Damage(points?, None), foes_near(ADJACENT));
                self.does_when(To::Own, lasts, When::EachSecond, hurts);
                self.holds_back(To::Own, lasts, 1, When::Deals);
            }
            // Said with the damage
            ("Volfen Pounce", "ends") => {}
            _ => return None,
        }
        Some(())
    }

    /// See [`TITLES`]. Where they work is not looked at here.
    fn of_titles(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let points = self.points(effect);
        let gives = match (name, effect.what.as_str()) {
            ("Edification", "max_energy") => Gives::Energy(points? as i32),
            ("Heart of the Norn", "max_health") => Gives::Health(points? as i32),
            ("Lightbringer", "damage_percent") => {
                Gives::DealsPercentAgainst("Demon", points? as i32)
            }
            ("Lightbringer", _) => Gives::LessFromCreature("Demon", points?),
            ("Rebel Yell", "armor") => Gives::ArmorAgainstCreature("Charr", points? as i32),
            ("Rebel Yell", "more_adrenaline") => Gives::MoreAdrenalineFrom("Charr", points? as i32),
            ("Stout-Hearted", what) => {
                let (does, to) = match what {
                    "damage" => (Does::Damage(points?, None), To::Target),
                    _ => (Does::Heal(points?), To::Own),
                };
                let deed = Deed::new(does, to).against([Against::Creature("Destroyer")]);
                self.does_when(To::Own, UNTIL_REMOVED, When::Uses(Which::All), deed);
                return Some(());
            }
            _ => return None,
        };
        self.gives_to(To::Own, UNTIL_REMOVED, gives);
        Some(())
    }

    /// Things that are carried do it when they are dropped or explode, which is what these skills are.
    fn of_carried(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let points = self.points(effect);
        let lasts = self.while_of(effect);
        match (name, what) {
            // The energy that it costs is that of the skill, see SimSkill::spared_by_spirit
            ("Offering of Spirit (Togo)", "cost") => {}
            ("Healing Salve" | "Invigorating Mist", _) => {
                let does = match what {
                    "heal" => Does::Heal(points?),
                    _ => Does::GainEnergy(points?),
                };
                let to = match effect.to.as_deref() {
                    Some("self") => To::Own,
                    _ => To::AlliesAround(ADJACENT),
                };
                self.does_now(does, to);
            }
            ("Courageous Was Saidra", "max_energy") => {
                self.gives_to(To::Own, lasts, Gives::Energy(points? as i32));
            }
            ("Courageous Was Saidra", "heal") => {
                let heals = Deed::new(Does::Heal(points?), To::Party(EARSHOT));
                let lasts = self.lasts(self.other("max_energy")?)?;
                self.does_when(To::Own, lasts, When::Dropped, heals);
            }
            ("Firebomb Explosion" | "Gelatinous Material Explosion", "damage") => {
                let kind = effect.damage.as_ref().map(|_| DamageKind::Fire);
                self.does_now(Does::Damage(points?, kind), foes_near(NEARBY));
            }
            ("Firebomb Explosion", "condition") => {
                let burns = self.condition_of(effect, Condition::Burning)?;
                self.does_now(burns, foes_near(NEARBY));
            }
            ("Volatile Charr Crystal", "damage") => {
                self.does_now(Does::Damage(points?, None), foes_near(NEARBY));
            }
            ("Phase Shield", "other") if effect.lasts.is_some() => {
                // It takes Spectral Agony off too, which the shield keeps from doing anything
                if effect.text.as_deref()?.starts_with("shield prevents") {
                    let shield = Does::Leaves(Stay::new(lasts).gives(Gives::Absorbs(250)));
                    self.does_now(shield.clone(), To::Own);
                    self.does_now(shield, To::AlliesAround(NEARBY));
                } else {
                    return None;
                }
            }
            ("Spiritual Healing", "heal") => {
                self.does_now(Does::Heal(points?), To::Target);
            }
            ("Riot Shield" | "Ice Fort", "ends") => {
                self.ends = Some((1, When::Moves));
            }
            ("Rain of Arrows", _) => {
                self.does_now(Does::StrikeHarder(points?), To::Target);
                let most = self.number(&effect.targets)? as usize - 1;
                let range = NEARBY;
                self.does_now(Does::StrikeMore { most, range }, To::Target);
            }
            ("Splinter Shot", "other") => {
                let most = self.number(&effect.targets)? as usize;
                let range = NEARBY;
                self.does_now(Does::StrikeMore { most, range }, To::Target);
            }
            ("Sweeping Strikes", "other") => {
                let more = Gives::StrikesMore {
                    most: 2,
                    range: ADJACENT,
                };
                self.gives_to(To::Own, UNTIL_REMOVED, more);
            }
            _ => return None,
        }
        Some(())
    }
}
