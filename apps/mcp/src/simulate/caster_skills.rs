//! Skills of elementalists, mesmers and necromancers that the general words read wrongly. All were compared with their pages on
//! <https://wiki.guildwars.com>, and the comments quote what decides.

use std::time::Duration;

use gw_core::{Profession, range};
use gw_record::world::Effect;
use gw_sim::fight::{
    Against, Condition, DamageKind, Deed, Does, Each, Gives, Goes, OnlyIf, Per, SkillKind, Stay,
    To, When, Which, While,
};

use super::effects::Reader;
use super::last_effects::{around_holder, foes_around};

const ADJACENT: f32 = range::exact::ADJACENT;
const NEARBY: f32 = range::exact::NEARBY;
const AREA: f32 = range::exact::AREA;
/// All that somebody has.
const ALL: u32 = u32::MAX;
/// Energy Surge: the target takes 7 for each point that it has lost, and the others three quarters of that.
const SURGE_OF_OTHERS: u32 = 7 * 75;
/// Between two foes that a swarm strikes.
const SWARM_FLIES: Duration = Duration::from_secs(1);
/// Those that it strikes after the first one.
const SWARM_MORE: usize = 2;
/// "If no corpse is available, the well will be created at the caster's location at the additional price of 66% of their health".
/// Recorded foes paid it for a Well of Blood and a Well of Weariness.
// https://wiki.guildwars.com/wiki/Well_spell
pub const WELL_WITHOUT_CORPSE: u32 = 66;

impl Reader<'_> {
    /// `None` leaves it to the rest, which may know it.
    pub fn of_casters(&mut self, effect: &Effect) -> Option<()> {
        let name = self.skill.name.clone();
        self.casters_of_elements(&name, effect)
            .or_else(|| self.casters_of_illusions(&name, effect))
            .or_else(|| self.interrupters(&name, effect))
            .or_else(|| self.casters_of_curses(&name, effect))
            .or_else(|| self.casters_of_death(&name, effect))
    }

    fn casters_of_elements(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let points = self.points(effect);
        let only_if = effect.only_if.as_deref();
        match (name, effect.what.as_str()) {
            // "This skill checks the energy condition independently for each target hit"
            ("Mind Burn", "damage" | "condition") if only_if.is_some() => {
                let does = self.does(effect)?;
                let deed = Deed::new(does, foes_around(ADJACENT, true));
                self.deeds.push(deed.against([Against::LessEnergy]));
            }
            // As long as it has both, whichever came first
            ("Teinai's Prison", "health_regeneration") => {
                let pips = Gives::HealthPips(-(points? as f32));
                let stay = self.stay(To::Target, self.lasts(effect)?);
                *stay = stay
                    .clone()
                    .gives_while(While::Suffers(Condition::CrackedArmor), pips);
            }
            // Without Overcast there is no enchantment
            ("Ice Spear", "health_regeneration") => {
                let heals = Gives::HealthPips(points? as f32);
                let stay = Stay::new(self.lasts(effect)?).gives(heals);
                self.does_now_if(Does::Leaves(stay), To::Own, OnlyIf::Overcast);
            }
            // Those that it kills are hit too, so it counts them before
            ("Star Burst", "energy_gain") => {
                let hit = Per::FoeAtTarget(AREA as u32);
                let gain = Deed::new(Does::GainEnergy(0), To::Own);
                let gain = gain.for_each(Each::Points(points?), hit, None);
                self.deeds.insert(0, gain);
            }
            _ => return None,
        }
        Some(())
    }

    /// Mesmers, but not those that begin with an interrupt.
    fn casters_of_illusions(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let points = self.points(effect);
        let lasts = self.lasts(effect);
        match (name, effect.what.as_str()) {
            ("Energy Surge", "damage") if effect.area.is_some() => {
                // In recordings the others lose 57 where the target loses 77
                let most = self.last_damage * 3 / 4;
                let deed = Deed::new(Does::Damage(0, None), foes_around(NEARBY, false));
                let each = Each::Percent(SURGE_OF_OTHERS);
                self.deeds
                    .push(deed.for_each(each, Per::EnergyLost, Some(most)));
            }
            // "whenever interrupted. If a skill is interrupted, Frustration deals double damage"
            ("Frustration", "damage") if effect.only_if.is_none() => {
                for (when, times) in [(When::AttackInterrupted, 1), (When::SkillInterrupted, 2)] {
                    let deed = Deed::new(Does::Damage(times * points?, None), To::Holder);
                    self.does_when(To::Target, lasts?, when, deed);
                }
            }
            ("Frustration", "damage") => {}
            // "the next time you are the target of a hex"
            ("Hex Breaker", "damage") => {
                let deed = Deed::new(Does::Damage(points?, None), To::Target);
                self.does_when(To::Own, lasts?, When::KeepsOffHex, deed);
                self.holds_back(To::Own, lasts?, 1, When::KeepsOffHex);
            }
            // "all other nearby foes are interrupted"
            ("Panic", "interrupt") => {
                let does = Does::Interrupt { only_spells: false };
                let deed = Deed::new(does, foes_around(NEARBY, false));
                self.does_when(foes_around(NEARBY, true), lasts?, When::UsesSkill, deed);
            }
            // "Spells targeting these foes that are cast by you or your allies"
            ("Stolen Speed", "faster_casting") => {
                let gives = Gives::FasterSpellsOnIt(points?);
                self.gives_to(foes_around(ADJACENT, true), lasts?, gives);
            }
            // "Skills which prevent interruptions [...] will not prevent their target from being interrupted nor from taking damage"
            ("Wandering Eye", "interrupt") => {
                let stops = Deed::new(Does::InterruptSurely, To::Holder);
                self.does_when(To::Target, lasts?, When::Attacks, stops);
                self.holds_back(To::Target, lasts?, 1, When::Attacks);
            }
            ("Wandering Eye", "damage") => {
                let deed = Deed::new(Does::Damage(points?, None), around_holder(NEARBY, true));
                self.does_when(To::Target, lasts?, When::Attacks, deed);
            }
            _ => return None,
        }
        Some(())
    }

    /// What they do besides the interrupt goes by what the target was doing, "even if the interruption is prevented".
    fn interrupters(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let points = self.points(effect);
        match (name, effect.what.as_str()) {
            ("Power Spike", "damage") => {
                let deed = Deed::new(Does::Damage(points?, None), To::Target);
                self.deeds.push(deed.against([Against::CastingSpell]));
            }
            ("Power Drain" | "Leech Signet", "energy_gain") => {
                let deed = Deed::new(Does::GainEnergy(points?), To::Own);
                self.deeds.push(deed.against([Against::CastingSpell]));
            }
            ("Power Return", "energy_gain") => {
                let deed = Deed::new(Does::GainEnergy(points?), To::Target);
                self.deeds.push(deed.against([Against::CastingSpell]));
            }
            // "whenever that foe casts a spell, you steal up to 5...13...15 Energy from that foe"
            ("Power Leech", "energy_loss") => {
                let when = When::Uses(Which::Spells);
                let gain = Deed::new(Does::GainEnergy(0), To::Own);
                let stay = Stay::new(self.lasts(effect)?)
                    .on(when, Deed::new(Does::LoseEnergy(points?), To::Holder))
                    .on(when, gain.for_each(Each::Points(1), Per::EnergyLost, None));
                let deed = Deed::new(Does::Leaves(stay), To::Target);
                self.deeds.push(deed.against([Against::CastingSpell]));
            }
            ("Power Leech", "energy_gain") => {}
            // "If that foe is hexed, Signet of Disruption can interrupt any non-spell skills"
            ("Signet of Disruption", "interrupt") if effect.against == ["hexed"] => {
                let deed = Deed::new(Does::Interrupt { only_spells: false }, To::Target);
                self.deeds.push(deed.against([Against::HexedCasting]));
            }
            ("Signet of Disruption", "damage") => {
                let deed = Deed::new(Does::Damage(points?, None), To::Target);
                let against = [Against::CastingSpell, Against::HexedCasting];
                self.deeds.push(deed.against(against));
            }
            _ => return None,
        }
        Some(())
    }

    fn casters_of_curses(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let points = self.points(effect);
        let lasts = self.lasts(effect);
        match (name, effect.what.as_str()) {
            // Not one but all: "that foe loses all enchantments"
            ("Gaze of Contempt", "remove_enchantment") => {
                let does = Does::RemoveKind(SkillKind::Enchantment, ALL);
                let deed = Deed::new(does, To::Target);
                self.deeds.push(deed.against([Against::HealthAbove(50)]));
            }
            // "whenever a party member hits a foe with physical damage". Both are of one hit, and the price goes by what was removed
            ("Order of Apostasy", "remove_enchantment") => {
                let deed = Deed::new(Does::RemoveEnchantment, To::Target);
                self.does_when(PARTY, lasts?, When::HitsPhysically, deed);
            }
            ("Order of Apostasy", "cost") => {
                let price = Deed::new(Does::LoseHealth(0), To::Own)
                    .only_if(OnlyIf::RemovedOf(Profession::Monk))
                    .for_each(Each::Percent(points?), Per::MostHealth, None);
                self.does_when(PARTY, lasts?, When::HitsPhysically, price);
            }
            // "attacks or casts a spell on a creature with less Health", whether the attack hits or not. "This skill will trigger
            // when a healer casts a healing spell on an ally with less health"
            ("Spoil Victor", "health_loss") => {
                let loses = Deed::new(Does::LoseHealth(points?), To::Holder);
                let loses = loses.only_if(OnlyIf::HolderHealthier);
                for when in [
                    When::Strikes,
                    When::UsesOnFoe(Which::Spells),
                    When::UsesOnAlly(Which::Spells),
                ] {
                    self.does_when(To::Target, lasts?, when, loses.clone());
                }
            }
            _ => return None,
        }
        Some(())
    }

    fn casters_of_death(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let points = self.points(effect);
        let lasts = self.lasts(effect);
        match (name, effect.what.as_str()) {
            ("Masochism", "cost") => {
                let when = When::Uses(Which::Spells);
                let price = Deed::new(Does::Sacrifice(points?), To::Own);
                self.does_when(To::Own, lasts?, when, price);
            }
            ("Blood of the Master", "heal") => {
                self.does_now(Does::HealUndead(points?), To::Own);
            }
            ("Blood of the Master", "cost") => {
                let price = Deed::new(Does::Sacrifice(0), To::Own);
                let each = Each::Points(points?);
                self.deeds
                    .push(price.for_each(each, Per::AlliedMinion, None));
            }
            // "spirits will gain health when attacking foes hexed with this spell"
            ("Blood Bond", "heal") if effect.area.is_none() => {
                for when in [When::Struck, When::HitBySpirit] {
                    let heals = Deed::new(Does::GainHealth(points?), To::Target);
                    self.does_when(foes_around(ADJACENT, true), lasts?, when, heals);
                }
            }
            // The first one is struck a second after the spell
            ("Deathly Swarm", "damage") => {
                let swarm = swarm(Does::Damage(points?, Some(DamageKind::Cold)));
                let later = Does::Later(SWARM_FLIES, vec![swarm]);
                self.does_now(later, To::Target);
            }
            // and here at once: "The second and third life steal effects occur 1 and 2 seconds (respectively) after spell activation"
            ("Vampiric Swarm", "life_stealing") => {
                self.deeds.push(swarm(Does::StealHealth(points?)));
            }
            // "Multiple copies on different foes have cumulative health regeneration effect", and "if a hexed foe moves out of compass
            // range of the caster, Life Siphon will end"
            ("Life Siphon", "health_regeneration") if effect.to.is_some() => {
                self.gives_to(To::Target, lasts?, Gives::MakerPips(points? as f32));
                let far = When::Apart(range::exact::PARTY as u32);
                let ends = Deed::new(Does::EndThis, To::Holder);
                self.does_when(To::Target, lasts?, far, ends);
            }
            _ => return None,
        }
        Some(())
    }
}

const PARTY: To = To::Party(range::exact::PARTY);

/// Each one after the first is in the area of the one before.
fn swarm(does: Does) -> Deed {
    let does = Does::PassOn {
        deeds: vec![Deed::new(does, To::Target)],
        more: SWARM_MORE,
        range: AREA,
        after: SWARM_FLIES,
        goes: Goes::FromOneToNext,
        struck: Vec::new(),
    };
    Deed::new(does, To::Target)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::path::Path;

    use gw_record::world;

    use super::super::effects;

    /// Numbers of the wiki at rank 12, by the name of the skill.
    #[test]
    fn skills_of_casters_do_what_the_wiki_says() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for (name, parts) in [
            (
                "Teinai's Prison",
                vec!["gives_while: [(Suffers(CrackedArmor), HealthPips(-8.0))]"],
            ),
            (
                "Mind Burn",
                vec![
                    "Damage(51, Some(Fire)), to: FoesAround { range: 166.0, with_target: true, most: None }, only_if: Always, against: [LessEnergy]",
                    "lasts: 8s, condition: Some(Burning)",
                ],
            ),
            (
                "Ice Spear",
                vec!["gives: [HealthPips(3.0)]", "to: Own, only_if: Overcast"],
            ),
            (
                "Star Burst",
                vec![
                    "deeds: [Deed { what: GainEnergy(0)",
                    "each: Points(2), of: FoeAtTarget(322)",
                    "lasts: 3s, condition: Some(Burning)",
                ],
            ),
            (
                "Frustration",
                vec![
                    "(AttackInterrupted, Deed { what: Damage(41,",
                    "(SkillInterrupted, Deed { what: Damage(82,",
                ],
            ),
            (
                "Hex Breaker",
                vec![
                    "(KeepsOffHex, Deed { what: Damage(39, None), to: Target",
                    "times: Some(1), counts: Some(KeepsOffHex)",
                ],
            ),
            (
                "Panic",
                vec![
                    "(UsesSkill, Deed { what: Interrupt { only_spells: false }, to: FoesAround { range: 252.0, with_target: false",
                    "lasts: 8s",
                ],
            ),
            (
                "Stolen Speed",
                vec![
                    "SlowerCast(Spells, 100)",
                    "FasterSpellsOnIt(50)",
                    "FoesAround { range: 166.0, with_target: true",
                ],
            ),
            (
                "Wandering Eye",
                vec![
                    "(Attacks, Deed { what: InterruptSurely",
                    "(Attacks, Deed { what: Damage(94, None), to: FoesAroundHolder { range: 252.0, with_holder: true }",
                ],
            ),
            (
                "Power Spike",
                vec!["Damage(102, None), to: Target, only_if: Always, against: [CastingSpell]"],
            ),
            (
                "Power Return",
                vec!["GainEnergy(6), to: Target, only_if: Always, against: [CastingSpell]"],
            ),
            (
                "Power Leech",
                vec![
                    "(Uses(Spells), Deed { what: LoseEnergy(13)",
                    "each: Points(1), of: EnergyLost",
                    "against: [CastingSpell]",
                ],
            ),
            (
                "Leech Signet",
                vec![
                    "Interrupt { only_spells: false }",
                    "GainEnergy(13), to: Own, only_if: Always, against: [CastingSpell]",
                ],
            ),
            (
                "Signet of Disruption",
                vec![
                    "Damage(43, None), to: Target, only_if: Always, against: [CastingSpell, HexedCasting]",
                ],
            ),
            (
                "Gaze of Contempt",
                vec!["RemoveKind(Enchantment, ", "against: [HealthAbove(50)]"],
            ),
            (
                "Order of Apostasy",
                vec![
                    "(HitsPhysically, Deed { what: RemoveEnchantment, to: Target",
                    "only_if: RemovedOf(Monk)",
                    "each: Percent(4), of: MostHealth",
                ],
            ),
            (
                "Spoil Victor",
                vec![
                    "(Strikes, Deed { what: LoseHealth(85), to: Holder, only_if: HolderHealthier",
                    "(UsesOnFoe(Spells), ",
                    "(UsesOnAlly(Spells), ",
                ],
            ),
            (
                "Masochism",
                vec!["(Uses(Spells), Deed { what: Sacrifice(3), to: Own"],
            ),
            (
                "Blood of the Master",
                vec![
                    "HealUndead(99)",
                    "each: Points(2), of: AlliedMinion",
                    "sacrifice: 5",
                ],
            ),
            (
                "Blood Bond",
                vec![
                    "(Struck, Deed { what: GainHealth(17), to: Target",
                    "(HitBySpirit, Deed { what: GainHealth(17), to: Target",
                    "(Dies, Deed { what: Heal(84), to: AlliesAroundHolder(166.0)",
                ],
            ),
            (
                "Deathly Swarm",
                vec![
                    "Later(1s",
                    "Damage(78, Some(Cold)), to: Target",
                    "more: 2, range: 322.0, after: 1s",
                ],
            ),
            (
                "Vampiric Swarm",
                vec![
                    "StealHealth(51), to: Target",
                    "more: 2, range: 322.0, after: 1s",
                ],
            ),
            (
                "Life Siphon",
                vec![
                    "HealthPips(-3.0), MakerPips(3.0)",
                    "(Apart(5020), Deed { what: EndThis",
                ],
            ),
            ("Well of Power", vec!["without_corpse: Some(66)"]),
            ("Expel Hexes", vec!["RemoveKind(Hex, 2)"]),
            (
                "Air Attunement",
                vec![
                    "(Uses(Of(\"Air Magic\")), Deed { what: GainEnergy(1)",
                    "each: Rounded(30), of: BaseCost",
                ],
            ),
            (
                "Aura of Restoration",
                vec!["each: Percent(440), of: BaseCost"],
            ),
            (
                "Incendiary Bonds",
                vec![
                    "(RunsOut, Deed { what: Damage(68, Some(Fire))",
                    "(Dies, Deed { what: Damage(68, Some(Fire))",
                ],
            ),
            (
                "Rising Bile",
                vec!["each: Points(5), of: SecondOn", "never_anew: true"],
            ),
        ] {
            let known = world::skills_by_name(&home, name).unwrap().remove(0);
            let id = super::super::id_of(&known).unwrap();
            let read = effects::read(id, &known, |_| 12, 0.0).unwrap();
            let text = format!("{:?}", read.skill);
            for part in parts {
                assert!(text.contains(part), "{name}: {part} is not in {text}");
            }
        }
    }
}
