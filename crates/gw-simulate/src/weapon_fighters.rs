//! Skills of warriors, rangers, assassins and paragons whose words in the database say less than the wiki does, by their names.

use gw_core::range;
use gw_record::world::Effect;
use gw_sim::fight::{
    Against, DamageKind, Deed, Does, Each, Gives, OnlyIf, Per, To, When, Which, While,
};

use super::effects::Reader;

/// Spells that reach half as far, which the database does not say of them.
// The page of each has it, and https://wiki.guildwars.com/wiki/Half_ranged too
pub const HALF_RANGE: [&str; 7] = [
    "Augury of Death",
    "Caltrops",
    "Crippling Dagger",
    "Dancing Daggers",
    "Disrupting Dagger",
    "Scorpion Wire",
    "Tongue Whip",
];

impl Reader<'_> {
    /// Before all others, because they would find something in the words that is not quite right.
    pub fn of_weapon_fighters(&mut self, effect: &Effect) -> Option<()> {
        let name = self.skill.name.trim_matches('"').to_owned();
        let points = self.points(effect);
        let lasts = self.stays_for(effect);
        match (name.as_str(), effect.what.as_str()) {
            // Added to the chance of the daggers, and of no use with another weapon
            ("Locust's Fury", "double_strike") => {
                self.gives_to(To::Own, lasts?, Gives::DaggersStrikeTwice(points?));
            }
            // A hit of its own, against which armor counts: recorded ones took 1, 8, 16 and 20 points
            ("Kindle Arrows", "more_attack_damage") => {
                let burns = Does::Damage(points?, Some(DamageKind::Fire));
                self.does_when(To::Own, lasts?, When::Hits, Deed::new(burns, To::Target));
            }
            // Those who moved out of the reach of the shout still have it, and it goes by their own steps
            ("Fall Back!" | "Incoming!", "heal") => {
                let heals = Deed::new(Does::Heal(points?), To::Holder)
                    .only_if(OnlyIf::HolderIs(While::Moving));
                let allies = To::Allies(range::exact::EARSHOT);
                self.does_when(allies, lasts?, When::EachSecond, heals);
            }
            ("Defensive Stance", "adrenaline_gain") => {
                let strikes = Deed::new(Does::GainAdrenaline(0), To::Own).for_each(
                    Each::Points(1),
                    Per::OtherSkill(Which::MeleeAttacks),
                    Some(self.number(&effect.times)? as u32),
                );
                self.does_when(To::Own, lasts?, When::Ends, strikes);
            }
            ("Shadow Form", "damage_limit") => {
                self.gives_to(To::Own, lasts?, Gives::DealsAtMost(points?));
            }
            ("Protector's Defense", "block") => {
                let gives = Gives::BlockAround {
                    percent: points?,
                    range: range::exact::ADJACENT,
                };
                self.gives_to(To::Own, lasts?, gives);
            }
            ("Protector's Defense", "ends") => {
                self.holds_back(To::Own, self.own_time(), 1, When::Moves);
            }
            // "If target foe is casting a spell that spell is interrupted"
            ("Broad Head Arrow" | "Concussion Shot" | "Temple Strike", "interrupt") => {
                self.does_now(Does::Interrupt { only_spells: true }, To::Target);
            }
            // Of spells only, and "even if spell interruption is prevented"
            // https://wiki.guildwars.com/wiki/Savage_Shot
            ("Savage Shot" | "Savage Slash", "more_attack_damage") => {
                let harder = Deed::new(Does::StrikeHarder(points?), To::Target);
                self.deeds.push(harder.against([Against::CastingSpell]));
            }
            _ => return None,
        }
        Some(())
    }
}
