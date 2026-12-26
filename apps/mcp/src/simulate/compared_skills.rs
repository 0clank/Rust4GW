//! Skills whose words in the database say less or something else than their pages on <https://wiki.guildwars.com>, found when all skills
//! of the recordings were compared with them once more.

use std::time::Duration;

use gw_core::{Profession, range};
use gw_record::world::Effect;
use gw_sim::fight::{
    Against, Condition, DamageKind, Deed, Does, Each, Gives, OnlyIf, Per, SkillKind, Stay, To,
    When, Which, ZoneFor,
};

use super::effects::{Reader, UNTIL_REMOVED};
use super::last_effects::foes_around;
use super::more_effects::after;

const ADJACENT: f32 = range::exact::ADJACENT;
const NEARBY: f32 = range::exact::NEARBY;
const EARSHOT: f32 = range::exact::EARSHOT;
/// All that somebody has.
const ALL: u32 = u32::MAX;
const KNOCKS_DOWN: Duration = Duration::from_secs(2);
/// "Removes all": the database has no number for these.
const REMOVE_ALL: [&str; 11] = [
    "\"Kilroy Stonekin\"",
    "\"Tango Down!\"",
    "Assault Enchantments",
    "Banish Enchantment",
    "Consume Torment",
    "Convert Hexes",
    "Ether Prodigy",
    "Impossible Odds",
    "Purge Signet",
    "Smash of the Titans",
    "Withdraw Hexes",
];

impl Reader<'_> {
    /// Before all others. `None` leaves it to them.
    pub fn of_compared(&mut self, effect: &Effect) -> Option<()> {
        let name = self.skill.name.clone();
        // "Damage to creatures in its range whenever a creature of the same type dies. No damage to creatures above 90% Health"
        if name == "Edge of Extinction" && effect.what == "damage" {
            let hurts = Deed::new(Does::Damage(self.points(effect)?, None), To::LikeHolder);
            let hurts = hurts.against([Against::HealthBelow(90)]);
            let stay = Stay::new(UNTIL_REMOVED).on(When::Dies, hurts);
            let spirit = self.spirit.take()?;
            self.spirit = Some(spirit.zone(ZoneFor::All, stay));
            return Some(());
        }
        self.compared_spells(&name, effect)
            .or_else(|| self.compared_hexes(&name, effect))
            .or_else(|| self.compared_enchantments(&name, effect))
            .or_else(|| self.removes_all(&name, effect))
    }

    fn removes_all(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let kind = match effect.what.as_str() {
            "remove_hex" => SkillKind::Hex,
            "remove_enchantment" => SkillKind::Enchantment,
            _ => return None,
        };
        if !REMOVE_ALL.contains(&name) {
            return None;
        }
        let to = self.more_to(effect)?;
        self.does_now(Does::RemoveKind(kind, ALL), to);
        Some(())
    }

    fn compared_spells(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let points = self.points(effect);
        let is_first = self.is_first(effect);
        match (name, effect.what.as_str()) {
            // "Three projectiles"
            ("Dancing Daggers", "damage") => {
                for _ in 0..self.number(&effect.times)? as usize {
                    self.does_now(Does::Damage(points?, Some(DamageKind::Earth)), To::Target);
                }
            }
            // "This spell actually hits target foe's location one second after being activated"
            ("Meteor", what @ ("damage" | "knock_down")) => {
                let does = match what {
                    "damage" => Does::Damage(points?, Some(DamageKind::Fire)),
                    _ => Does::KnockDown(KNOCKS_DOWN),
                };
                let hits = Deed::new(does, foes_around(ADJACENT, true));
                self.deeds.push(after(1, hits));
            }
            // "The interruption takes effect before the additional damage", which "is not dealt in a separate packet"
            ("Teinai's Wind", _) if is_first => {
                let all = foes_around(ADJACENT, true);
                let more = self.points(self.for_some("damage", "burning")?)?;
                let burning = [Against::Condition(Condition::Burning)];
                let stops = Does::Interrupt { only_spells: false };
                self.deeds.push(Deed::new(stops, all).against(burning));
                self.does_now(Does::Damage(points?, Some(DamageKind::Cold)), all);
                let more = Does::Damage(more, Some(DamageKind::Cold));
                self.deeds
                    .push(Deed::new(more, all).against(burning).joins());
            }
            ("Teinai's Wind", _) => {}
            // "If target foe is attacking, all adjacent foes are also struck and this spell deals 50% more damage", not in a packet of
            // its own
            ("Blinding Surge", "damage") if is_first => {
                let half = points? / 2;
                let hurts = |points| Does::Damage(points, Some(DamageKind::Lightning));
                let others = foes_around(ADJACENT, false);
                self.does_now_if(hurts(points? + half), others, OnlyIf::TargetAttacks);
                self.does_now(hurts(points?), To::Target);
                let more = Deed::new(hurts(half), To::Target).only_if(OnlyIf::TargetAttacks);
                self.deeds.push(more.joins());
            }
            ("Blinding Surge", "damage" | "damage_percent") => {}
            // "Additional damage is not dealt in a separate packet"
            ("Sandstorm", _) if is_first => {
                let more = self.points(self.for_some("damage", "attacking")?)?;
                let hurts = |points| {
                    let does = Does::Damage(points, Some(DamageKind::Earth));
                    Deed::new(does, foes_around(NEARBY, true))
                };
                let more = hurts(more).against([Against::Attacking]).joins();
                let both = Does::All(vec![hurts(points?), more]);
                for second in 1..=self.lasts(effect)?.as_secs() {
                    self.deeds
                        .push(after(second, Deed::new(both.clone(), To::Target)));
                }
            }
            ("Sandstorm", _) => {}
            // "Inflicts Burning every second (5 seconds)": its number is how long that burns
            ("Ray of Judgment", "condition") => {
                let burns = Stay::condition(Condition::Burning, self.lasts(effect)?);
                let seconds = self.lasts(self.other("damage")?)?.as_secs();
                for second in 1..=seconds {
                    let all = foes_around(ADJACENT, true);
                    let deed = Deed::new(Does::Leaves(burns.clone()), all);
                    self.deeds.push(after(second, deed));
                }
            }
            // "Up to 2 additional allies near target ally"
            ("Healing Ribbon", "heal") if !is_first => {
                let most = self.number(&effect.targets)? as usize;
                let range = range::exact::NEARBY_OF_SOME;
                let others = To::SomeAlliesAround { range, most };
                self.does_now(Does::Heal(points?), others);
            }
            // "Convert Hexes only grants +10 armor, whether it removes one or more Necromancer hexes"
            ("Convert Hexes", "armor") => {
                let stay = Stay::new(self.lasts(effect)?).gives(Gives::Armor(1));
                let deed = Deed::new(Does::Leaves(stay), To::Target);
                let of = Per::RemovedOf(Profession::Necromancer);
                let deed = deed.for_each(Each::Points(points?), of, points);
                self.deeds.push(deed);
            }
            // "Knocks down foes using attack skills", whatever the others were doing that were interrupted
            ("Signet of Clumsiness", "knock_down") => {
                for to in [To::Target, foes_around(ADJACENT, false)] {
                    let falls = Deed::new(Does::KnockDown(KNOCKS_DOWN), to);
                    let falls = falls.only_if(OnlyIf::InterruptedAttack);
                    self.deeds
                        .push(falls.against([Against::Using(SkillKind::Attack)]));
                }
            }
            // "Target foe's spell is disabled for each signet you have equipped", this one too
            ("Signet of Distraction", "disable") => {
                let lasts = self.lasts(effect)?;
                let own = Deed::new(Does::Disable(Which::Interrupted, lasts), To::Target);
                let second = Does::Disable(Which::Interrupted, Duration::from_secs(1));
                let others = Per::OtherSkill(Which::Kind(SkillKind::Signet));
                let each = Each::Points(lasts.as_secs() as u32);
                self.deeds.push(own);
                self.deeds
                    .push(Deed::new(second, To::Target).for_each(each, others, None));
            }
            // "Removal effects: you gain Energy"
            (
                "Inspired Enchantment" | "Inspired Hex" | "Revealed Enchantment" | "Revealed Hex",
                "energy_gain",
            ) => self.does_now_if(Does::GainEnergy(points?), To::Own, OnlyIf::Removed),
            // "Removal effect: struck foes lose an enchantment"
            ("Rending Sweep", "remove_enchantment") => {
                self.does_now_if(Does::RemoveEnchantment, To::Target, OnlyIf::Removed);
            }
            _ => return None,
        }
        Some(())
    }

    fn compared_hexes(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let points = self.points(effect);
        let is_first = self.is_first(effect);
        match (name, effect.what.as_str()) {
            // "Also hexes foes adjacent to target. These foes take damage each time they gain or lose a condition"
            ("Fragility", _) if is_first => {
                let deed = Deed::new(Does::Damage(points?, None), To::Holder);
                let all = foes_around(ADJACENT, true);
                for when in [When::GetsCondition, When::LosesCondition] {
                    self.does_when(all, self.lasts(effect)?, when, deed.clone());
                }
            }
            ("Fragility", _) => {}
            // "Cracked armor is applied before the damage is dealt"
            ("Lightning Surge", "knock_down") => {
                let lasts = self.lasts(self.other("other")?)?;
                let cracks = self.other("condition")?;
                let cracks = self.condition_of(cracks, Condition::CrackedArmor)?;
                let hurts = self.points(self.other("damage")?)?;
                let pierces = self.points(self.other("armor_penetration")?)?;
                for does in [
                    Does::KnockDown(KNOCKS_DOWN),
                    cracks,
                    Does::Pierce(pierces),
                    Does::Damage(hurts, Some(DamageKind::Lightning)),
                ] {
                    let deed = Deed::new(does, To::Target);
                    self.does_when(To::Target, lasts, When::Ends, deed);
                }
            }
            ("Lightning Surge", _) => {}
            // "The caster gains regeneration for each hexed foe", and "the regeneration ends for you if the hex" does
            ("Life Transfer", "health_regeneration") => {
                let pips = points? as f32;
                let gives = match effect.to.as_deref() {
                    Some("self") => Gives::MakerPips(pips),
                    _ => Gives::HealthPips(-pips),
                };
                self.gives_to(foes_around(ADJACENT, true), self.own_time(), gives);
            }
            _ => return None,
        }
        Some(())
    }

    fn compared_enchantments(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let points = self.points(effect);
        let lasts = self.lasts(effect);
        let is_first = self.is_first(effect);
        match (name, effect.what.as_str()) {
            // "Target and adjacent allies gain health whenever this ally takes damage"
            ("Healing Seed", _) if is_first => {
                for to in [To::Holder, To::AlliesAroundHolder(ADJACENT)] {
                    let deed = Deed::new(Does::GainHealth(points?), to);
                    self.does_when(To::Target, lasts?, When::Hurt, deed);
                }
            }
            ("Healing Seed", _) => {}
            // "Foes who hit allies in the area in melee": minions are allies too
            ("Tainted Flesh", "condition") => {
                let deed = Deed::new(self.condition_of(effect, Condition::Disease)?, To::Target);
                let allies = To::Allies(range::exact::AREA);
                self.does_when(allies, self.own_time(), When::StruckInMelee, deed);
            }
            // "Healing is within earshot of the ally that blocked"
            ("Shield Guardian", "heal") => {
                let holders = To::Party(EARSHOT);
                for to in [To::Holder, To::AlliesAroundHolder(EARSHOT)] {
                    let deed = Deed::new(Does::Heal(points?), to);
                    self.does_when(holders, lasts?, When::Blocks, deed);
                }
                let stay = self.stay(holders, lasts?);
                *stay = stay.clone().counted(1, When::Blocks);
            }
            // "The armor bonus from this skill only applies to physical damage"
            ("Obsidian Flesh", "armor") => {
                let armor = Gives::ArmorAgainst(DamageKind::Physical, points? as i32);
                self.gives_to(To::Own, lasts?, armor);
            }
            // "Even though the skill range states nearby allies, it actually has compass range"
            ("Blessing of the Kirin", "remove_condition") => {
                let all = To::Allies(range::COMPASS);
                let miasma = Deed::new(Does::RemoveNamed("Miasma"), To::Holder);
                self.does_when(all, self.own_time(), When::UsesSkill, miasma);
                // "Miasma or one condition". Which one goes first is not on the wiki
                let condition = Deed::new(Does::RemoveCondition(1, None), To::Holder);
                let condition = condition.only_if(OnlyIf::NothingRemoved);
                self.does_when(all, self.own_time(), When::UsesSkill, condition);
                let stay = self.stay(all, self.own_time());
                *stay = stay.clone().counted(1, When::UsesSkill);
            }
            _ => return None,
        }
        Some(())
    }

    fn is_first(&self, effect: &Effect) -> bool {
        let first = self.skill.does.first();
        first.is_some_and(|it| std::ptr::eq(it, effect))
    }

    /// The effect that is only for those who are like this.
    fn for_some(&self, what: &str, against: &str) -> Option<&Effect> {
        let mut does = self.skill.does.iter();
        does.find(|it| it.what == what && it.against == [against])
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::path::Path;

    use gw_record::world;

    use super::super::effects;

    /// What the simulation gets from the database for a skill of rank 12, without what all deeds have in common.
    fn read(name: &str) -> String {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let known = world::skills_by_name(&home, name).unwrap().remove(0);
        let id = super::super::id_of(&known).unwrap();
        let read = effects::read(id, &known, |_| 12, 0.0).unwrap();
        assert!(read.missing.is_empty(), "{name}: {:?}", read.missing);
        format!("{:?}", read.skill)
    }

    fn count(name: &str, part: &str) -> usize {
        read(name).matches(part).count()
    }

    #[test]
    fn skills_do_what_their_pages_say() {
        for (name, parts) in [
            (
                "Fragility",
                vec![
                    "(GetsCondition, Deed { what: Damage(17, None), to: Holder",
                    "(LosesCondition, Deed { what: Damage(17, None), to: Holder",
                    "to: FoesAround { range: 166.0, with_target: true",
                ],
            ),
            (
                "Healing Seed",
                vec![
                    "(Hurt, Deed { what: GainHealth(25), to: Holder",
                    "(Hurt, Deed { what: GainHealth(25), to: AlliesAroundHolder(166.0)",
                ],
            ),
            ("Purge Signet", vec!["RemoveKind(Hex, 4294967295)"]),
            ("Divert Hexes", vec!["RemoveKind(Hex, 3)"]),
            (
                "Withdraw Hexes",
                vec!["RemoveKind(Hex, 4294967295), to: AlliesAround(166.0)"],
            ),
            ("Phoenix", vec!["Heal(68), to: AlliesAround(252.0)"]),
            // Only then the database has the minus in the number itself
            ("Ether Nightmare", vec!["gives: [HealthPips(-1.0)]"]),
            (
                "Healing Ribbon",
                vec!["Heal(82), to: SomeAlliesAround { range: 240.0, most: 2 }"],
            ),
            (
                "Life Transfer",
                vec!["gives: [HealthPips(-7.0), MakerPips(7.0)]"],
            ),
            ("Well of Blood", vec!["without_corpse: Some(66)"]),
            ("Well of Weariness", vec!["without_corpse: Some(66)"]),
            ("Taste of Pain", vec!["GainHealth(126)"]),
            ("Obsidian Flesh", vec!["ArmorAgainst(Physical, 20)"]),
            (
                "Blessing of the Kirin",
                vec![
                    "to: Allies(5000.0)",
                    "counts: Some(UsesSkill)",
                    "RemoveNamed(\"Miasma\")",
                    "RemoveCondition(1, None), to: Holder, only_if: NothingRemoved",
                ],
            ),
            (
                "Edge of Extinction",
                vec!["(Dies, Deed { what: Damage(43, None), to: LikeHolder"],
            ),
            (
                "Signet of Clumsiness",
                vec![
                    "KnockDown(2s), to: Target, only_if: InterruptedAttack, against: [Using(Attack)]",
                    "KnockDown(2s), to: FoesAround { range: 166.0, with_target: false",
                ],
            ),
            (
                "Signet of Distraction",
                vec![
                    "Disable(Interrupted, 4s), to: Target",
                    "Some(Count { each: Points(4), of: OtherSkill(Kind(Signet))",
                ],
            ),
            (
                "Inspired Hex",
                vec!["GainEnergy(9), to: Own, only_if: Removed"],
            ),
            (
                "Rending Sweep",
                vec!["RemoveEnchantment, to: Target, only_if: Removed"],
            ),
            // Together 106 for those who burn, as the database has it for the whole
            (
                "Teinai's Wind",
                vec![
                    "what: Damage(34, Some(Cold))",
                    "what: Damage(72, Some(Cold))",
                ],
            ),
        ] {
            let text = read(name);
            for part in parts {
                assert!(text.contains(part), "{name}: {part} is not in {text}");
            }
        }
    }

    /// Each of these hits everybody once with each packet, and the target too.
    #[test]
    fn skills_hit_as_often_as_their_pages_say() {
        assert_eq!(count("Dancing Daggers", "Damage(29, Some(Earth))"), 3);
        assert_eq!(count("Ray of Judgment", "Damage(42, Some(Holy))"), 5);
        assert_eq!(count("Ray of Judgment", "condition: Some(Burning)"), 5);
        assert_eq!(count("Sandstorm", "Damage(36, Some(Earth))"), 10);
        for (name, part) in [
            ("Teinai's Wind", "Damage(72, Some(Cold))"),
            ("Teinai's Wind", "Interrupt {"),
        ] {
            assert_eq!(count(name, part), 1, "{name}: {part}");
        }
        // Both come a second later
        for part in ["Damage(91, Some(Fire))", "KnockDown(2s)"] {
            let later = format!("Later(1s, [Deed {{ what: {part}");
            assert_eq!(count("Meteor", &later), 1, "{part}");
        }
        // The target and those beside it, and the target is not one of those
        for name in ["Ash Blast", "Psychic Instability"] {
            let text = read(name);
            assert!(text.contains("with_target: false"), "{name}: {text}");
            assert!(!text.contains("with_target: true"), "{name}: {text}");
        }
    }

    /// Whoever loses the hex or enchantment has peace, and what is there each second is not laid out for the place.
    #[test]
    fn what_hexes_and_enchantments_do_each_second_ends_with_them() {
        for name in [
            "Illusion of Pain",
            "Weaken Knees",
            "Shameful Fear",
            "Seeping Wound",
            "Winter's Embrace",
            "Balthazar's Aura",
        ] {
            let text = read(name);
            assert!(text.contains("(EachSecond, Deed {"), "{name}: {text}");
            assert!(!text.contains("Later("), "{name}: {text}");
        }
    }
}
