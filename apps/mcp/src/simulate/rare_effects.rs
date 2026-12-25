//! More skills by their names, like in [`super::few_effects`]: most of them belong to only a few foes.

use std::time::Duration;

use gw_core::{Profession, range};
use gw_record::world::Effect;
use gw_sim::fight::{
    Against, Condition, DamageKind, Deed, Does, Each, Gives, Immune, OnlyIf, Per, SkillKind, Stay,
    To, When, Which, While, ZoneFor,
};

use super::effects::{Reader, damage_kind};

const ALL: u32 = u32::MAX;
const ADJACENT: f32 = range::exact::ADJACENT;
const NEARBY: f32 = range::exact::NEARBY;
const AREA: f32 = range::exact::AREA;
const EARSHOT: f32 = range::exact::EARSHOT;
/// The number is said to grow with the rank in the text of the effect alone.
const FOR_EACH_ONE: Each = Each::Points(1);

const fn signets() -> Which {
    Which::Kind(SkillKind::Signet)
}

const fn enchantments_of(profession: Profession) -> Which {
    Which::KindOf(SkillKind::Enchantment, profession)
}

fn foes_around(range: f32, with_target: bool) -> To {
    To::FoesAround {
        range,
        with_target,
        most: None,
    }
}

fn foes_near(range: f32) -> To {
    To::FoesNear { range, most: None }
}

fn around_holder(range: f32, with_holder: bool) -> To {
    To::FoesAroundHolder { range, with_holder }
}

impl Reader<'_> {
    /// `None` leaves it to the rest, which may know it.
    pub fn of_rare(&mut self, effect: &Effect) -> Option<()> {
        let name = self.skill.name.trim_matches('"').to_owned();
        self.rare_casters(&name, effect)
            .or_else(|| self.rare_healers(&name, effect))
            .or_else(|| self.rare_fighters(&name, effect))
            .or_else(|| self.rare_spirits(&name, effect))
            .or_else(|| self.longer_or_faster(&name, effect))
    }

    /// The time of this effect, or of the whole thing.
    fn time_of(&self, effect: &Effect) -> Duration {
        self.lasts(effect).unwrap_or_else(|| self.own_time())
    }

    /// Something that somebody gets once or each time while the thing stays on `holder`.
    fn once(&mut self, holder: To, effect: &Effect, when: When, deeds: impl Into<Vec<Deed>>) {
        let lasts = self.time_of(effect);
        for deed in deeds.into() {
            self.does_when(holder, lasts, when, deed);
        }
        let stay = self.stay(holder, lasts);
        *stay = stay.clone().counted(1, when);
    }

    /// A condition with the time that the effect has.
    pub fn condition_of(&self, effect: &Effect, condition: Condition) -> Option<Does> {
        let stay = Stay::condition(condition, self.lasts(effect)?);
        Some(Does::Leaves(stay))
    }

    fn rare_casters(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let on = effect.on.as_deref();
        let only_if = effect.only_if.as_deref();
        let points = self.points(effect);
        let lasts = self.time_of(effect);
        let enchantment_removed = When::LosesEnchantment;
        match (name, what) {
            ("Scourge Healing" | "Soul Bind", "damage") => {
                let does = Does::Damage(points?, effect.damage.as_deref().map(damage_kind));
                self.does_when(To::Target, lasts, When::Healed, Deed::new(does, To::Target));
            }
            ("Churning Earth", "knock_down") => {
                let does = Does::KnockDown(Duration::from_secs(2));
                for second in 1..=lasts.as_secs() {
                    let deed = Deed::new(does.clone(), foes_around(NEARBY, true));
                    let deed = deed.against([Against::Faster]);
                    self.deeds.push(super::more_effects::after(second, deed));
                }
            }
            ("Heart of Shadow" | "Viper's Defense", "shadow_step") => {
                self.does_now(Does::StepAway(NEARBY), To::Target);
            }
            // "Would drop below half" is taken as the hit that does
            ("Augury of Death", "condition") => {
                let does = self.condition_of(effect, Condition::DeepWound)?;
                let deeds = [
                    Deed::new(does, To::Holder),
                    Deed::new(Does::StepToTarget, To::Holder),
                ];
                let lasts = self.skill.does.iter().find(|it| it.what == "other");
                let lasts = lasts.and_then(|it| self.lasts(it))?;
                for deed in deeds {
                    self.does_when(To::Target, lasts, When::BelowHalf, deed);
                }
                let stay = self.stay(To::Target, lasts);
                *stay = stay.clone().counted(1, When::BelowHalf);
            }
            ("Augury of Death", _) => {}
            ("Spoil Victor", "health_loss") => {
                let deed = Deed::new(Does::LoseHealth(points?), To::Holder);
                let deed = deed.only_if(OnlyIf::HolderHealthier);
                for when in [When::Hits, When::UsesOnFoe(Which::Spells)] {
                    self.does_when(To::Target, lasts, when, deed.clone());
                }
            }
            ("Contagion", "other") => {
                let deed = Deed::new(Does::CopyConditions, foes_near(AREA));
                self.does_when(To::Own, lasts, When::GetsCondition, deed);
                let each = Each::Percent(self.points(self.other("cost")?)?);
                let deed = Deed::new(Does::LoseHealth(0), To::Own);
                let deed = deed.for_each(each, Per::MostHealth, None);
                self.does_when(To::Own, lasts, When::GetsCondition, deed);
            }
            ("Life Transfer", "health_regeneration") if only_if.is_some() => {
                let stay = Stay::new(lasts).gives(Gives::HealthPips(1.0));
                let each = Each::Points(points?);
                let deed = Deed::new(Does::Leaves(stay), To::Own);
                let of = Per::FoeAtTarget(ADJACENT as u32);
                self.deeds.push(deed.for_each(each, of, None));
            }
            ("Star Burst", "energy_gain") => {
                let each = Each::Points(points?);
                let deed = Deed::new(Does::GainEnergy(0), To::Own);
                let of = Per::FoeAtTarget(AREA as u32);
                self.deeds.push(deed.for_each(each, of, None));
            }
            ("Expunge Enchantments", "remove_enchantment") if only_if.is_some() => {
                let deed = Deed::new(Does::RemoveKind(SkillKind::Enchantment, 0), To::Target);
                let of = Per::OtherSkill(Which::NotKind(SkillKind::Attack));
                self.deeds.push(deed.for_each(FOR_EACH_ONE, of, None));
            }
            ("Extend Conditions", "other") => {}
            ("Extend Conditions", "longer_effects") => {
                self.does_now(Does::SpreadConditionsFor(NEARBY, points?), To::Target);
            }
            ("Fevered Dreams", "other") => {
                let deed = Deed::new(Does::SpreadConditions(AREA), To::Holder);
                self.does_when(To::Target, lasts, When::GetsCondition, deed);
            }
            ("Fevered Dreams", "condition") => {
                let does = self.condition_of(effect, Condition::Dazed)?;
                let deed = Deed::new(does, To::Target).against([Against::TwoConditions]);
                self.deeds.push(deed);
            }
            ("Foul Feast", "faster_recharge") => {
                let deed = Deed::new(Does::Recharge(Which::This, points?), To::Own);
                let deed = deed.against([Against::Condition(Condition::Disease)]);
                self.deeds.push(deed);
            }
            // The preparation of the damage is there already, and this is for a while afterwards
            ("Smoldering Embers", "damage") if on == Some("each second") => {
                let kind = effect.damage.as_deref().map(damage_kind);
                let deed = Deed::new(Does::Damage(points?, kind), To::Holder);
                let stay = Stay::new(lasts).on(When::EachSecond, deed);
                let own = OnlyIf::Own(While::Overcast);
                self.does_now_if(Does::Leaves(stay), To::Target, own);
            }
            ("Visions of Regret", "damage") => {
                let only_if = match only_if {
                    None => OnlyIf::Always,
                    Some(_) => OnlyIf::LastHexOf(Profession::Mesmer),
                };
                let to = foes_around(ADJACENT, true);
                // The target of what somebody does with a skill is the one with the hex
                let deed = Deed::new(Does::Damage(points?, None), To::Holder).only_if(only_if);
                self.does_when(to, lasts, When::UsesSkill, deed);
            }
            ("Visions of Regret", "other") => {}
            ("Aneurysm", "damage") => {
                let deed = Deed::new(Does::Damage(0, None), To::Target);
                let each = Each::Points(points?);
                self.deeds
                    .push(deed.for_each(each, Per::EnergyMissing, None));
            }
            ("Aneurysm", "energy_loss") => {
                let limit = |it: &&Effect| {
                    let text = it.text.as_deref();
                    text.is_some_and(|text| text.starts_with("most Energy"))
                };
                let most = self.skill.does.iter().find(limit);
                let most = most.and_then(|it| self.points(it));
                let deed = Deed::new(Does::LoseEnergy(0), foes_around(ADJACENT, false));
                self.deeds
                    .push(deed.for_each(FOR_EACH_ONE, Per::EnergyMissing, most));
                // Only after all that goes by how much was missing
                self.does_now(Does::GainEnergy(ALL), To::Target);
            }
            ("Aneurysm", _) => {}
            ("Ether Prodigy", "health_loss") => {
                let deed = Deed::new(Does::LoseHealth(0), To::Own);
                let deed = deed.for_each(Each::Points(points?), Per::OwnEnergy, None);
                self.does_when(To::Own, lasts, When::Ends, deed);
            }
            ("Glimmering Mark", "condition") => {
                let does = self.condition_of(effect, Condition::Blind)?;
                let deed = Deed::new(does, around_holder(ADJACENT, true));
                let deed = deed.against([Against::Using(SkillKind::Attack)]);
                let lasts = self.own_time();
                self.does_when(To::Target, lasts, When::EachSecond, deed);
            }
            ("Glimmering Mark", "ends") => {
                let when = When::GetsFromMaker(Which::All);
                let stay = self.stay(To::Target, lasts);
                *stay = stay.clone().counted(1, when);
            }
            ("Hypochondria", "remove_condition") => {
                self.does_now(Does::TakeConditions(ALL), foes_around(AREA, true));
            }
            ("Hypochondria", "other") => {}
            ("Lyssa's Balance", "remove_enchantment") => {
                let does = Does::RemoveEnchantment;
                self.does_now_if(does, To::Target, OnlyIf::NoFewerEnchantments);
            }
            ("Test of Faith", "condition") => {
                let does = self.condition_of(effect, Condition::Dazed)?;
                self.does_now_if(does, To::Target, OnlyIf::NothingRemoved);
            }
            ("Tease", "interrupt") if only_if.is_some() => {
                let does = Does::Interrupt { only_spells: false };
                self.does_now_if(does, foes_around(AREA, false), OnlyIf::Interrupted);
            }
            ("Tease", "energy_loss") => {
                let does = Does::LoseEnergy(points?);
                self.does_now_if(does, foes_around(AREA, true), OnlyIf::Interrupted);
            }
            ("Tease", "energy_gain") => {
                let deed = Deed::new(Does::GainEnergy(0), To::Own).only_if(OnlyIf::Interrupted);
                let of = Per::FoeAtTarget(AREA as u32);
                self.deeds
                    .push(deed.for_each(Each::Points(points?), of, None));
            }
            ("Spinal Shivers", "interrupt") => {
                let deeds = [
                    Deed::new(Does::Interrupt { only_spells: false }, To::Holder),
                    self.price(self.other("cost")?)?
                        .only_if(OnlyIf::Interrupted),
                ];
                for deed in deeds {
                    self.does_when(To::Target, lasts, When::HurtBy(DamageKind::Cold), deed);
                }
            }
            ("Spinal Shivers", _) => {}
            ("Teinai's Prison", "health_regeneration") => {
                let stay = Stay::new(lasts).gives(Gives::HealthPips(-(points? as f32)));
                let deed = Deed::new(Does::Leaves(stay), To::Target);
                let cracked = Against::Condition(Condition::CrackedArmor);
                self.deeds.push(deed.against([cracked]));
            }
            ("Teinai's Heat", "slower_attack") => {
                let weak = While::Suffers(Condition::Weakness);
                let gives = Gives::SlowerAttack(points?);
                let stay = self.in_zone(ZoneFor::Foes, lasts);
                *stay = stay.clone().gives_while(weak, gives);
            }
            ("Well of Darkness", "miss") => {
                let gives = Gives::Miss(points?);
                let stay = self.in_zone(ZoneFor::Foes, lasts);
                *stay = stay.clone().gives_while(While::Hexed, gives);
            }
            ("Well of the Profane", "remove_enchantment") => {
                let does = Does::RemoveKind(SkillKind::Enchantment, ALL);
                let stay = self.in_zone(ZoneFor::Foes, lasts);
                *stay = stay
                    .clone()
                    .gives(Gives::Immune(Immune::Enchantments))
                    .on(When::EachSecond, Deed::new(does, To::Holder));
            }
            ("Well of the Profane", "other") if only_if.is_some() => {}
            ("Ward of Weakness", "condition") => {
                let does = self.condition_of(effect, Condition::Weakness)?;
                let lasts = self.zone_time()?;
                let stay = self.in_zone(ZoneFor::Foes, lasts);
                let elements = [
                    DamageKind::Cold,
                    DamageKind::Earth,
                    DamageKind::Fire,
                    DamageKind::Lightning,
                ];
                *stay = elements.into_iter().fold(stay.clone(), |stay, kind| {
                    stay.on(When::HurtBy(kind), Deed::new(does.clone(), To::Holder))
                });
            }
            ("Ward of Weakness", "other") => {}
            ("Siphon Speed", "faster_recharge") => {
                let deed = Deed::new(Does::Recharge(Which::This, points?), To::Own);
                self.deeds.push(deed.against([Against::Moving]));
            }
            ("Avatar of Lyssa", "energy_loss") => {
                let deed = Deed::new(Does::LoseEnergy(points?), foes_near(NEARBY));
                self.does_when(To::Own, lasts, enchantment_removed, deed);
            }
            ("Avatar of Lyssa", "energy_gain") => {
                let deed = Deed::new(Does::GainEnergy(0), To::Own);
                let of = Per::FoeAround(NEARBY as u32);
                let deed = deed.for_each(Each::Points(points?), of, None);
                self.does_when(To::Own, lasts, enchantment_removed, deed);
            }
            ("Avatar of Dwayna", "remove_hex") => {
                let deed = Deed::new(Does::RemoveHex, To::Own);
                self.does_when(To::Own, lasts, When::HitsWithSkill, deed);
            }
            ("Elemental Flame", "condition") => {
                let does = self.condition_of(effect, Condition::Burning)?;
                let when = When::UsesOnFoe(Which::HexesOfElements);
                let lasts = self.zone_time()?;
                self.does_when(To::Own, lasts, when, Deed::new(does, To::Target));
            }
            ("Elemental Flame", "other") => {}
            ("Second Wind", "energy_gain" | "heal") => {
                let does = match what {
                    "heal" => Does::Heal(0),
                    _ => Does::GainEnergy(0),
                };
                let each = Each::Points(points?);
                let deed = Deed::new(does, To::Own);
                self.deeds.push(deed.for_each(each, Per::OwnOvercast, None));
            }
            ("Second Wind", "cost") => {
                let does = Does::RemoveKind(SkillKind::Enchantment, ALL);
                self.does_now(does, To::Own);
            }
            ("Ether Signet", "energy_gain") => {
                let text = "Energy gain only below this much Energy";
                let mut others = self.skill.does.iter();
                let limit = others.find(|it| it.text.as_deref() == Some(text))?;
                let limit = While::EnergyBelow(self.points(limit)?);
                let own = OnlyIf::Own(limit);
                self.does_now_if(Does::GainEnergy(points?), To::Own, own);
            }
            ("Ether Signet", "other") => {}
            ("Air of Disenchantment", "shorter_effects") => {
                // Twice as fast is half of the time
                let less = 100 - 10_000 / (100 + points? as i32);
                let to = foes_around(NEARBY, true);
                self.gives_to(to, lasts, Gives::EnchantmentsLonger(-less));
            }
            _ => return None,
        }
        Some(())
    }

    /// The first one that does this.
    pub fn other(&self, what: &str) -> Option<&Effect> {
        self.skill.does.iter().find(|it| it.what == what)
    }

    /// Whoever made it loses energy.
    fn price(&self, effect: &Effect) -> Option<Deed> {
        Some(Deed::new(Does::LoseEnergy(self.points(effect)?), To::Own))
    }

    /// How long something is there whose first effects are only about what it does to others.
    fn zone_time(&self) -> Option<Duration> {
        let mut others = self.skill.does.iter().filter(|it| it.what == "other");
        others.find_map(|it| self.lasts(it))
    }

    fn rare_healers(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let only_if = effect.only_if.as_deref();
        let points = self.points(effect);
        let lasts = self.time_of(effect);
        match (name, what) {
            // The health goes to the ally whose skill it was
            ("Song of the Mists", "life_stealing") => {
                let nearest = To::FoesNear {
                    range: EARSHOT,
                    most: Some(1),
                };
                let deeds = [
                    Deed::new(Does::LoseHealth(points?), nearest),
                    Deed::new(Does::Heal(points?), To::Holder),
                ];
                self.once(To::Party(NEARBY), effect, When::UsesSkill, deeds);
            }
            ("Song of the Mists", "energy_regeneration") => {
                self.gives_to(To::Party(NEARBY), lasts, Gives::EnergyPips(points? as f32));
            }
            ("Song of the Mists", "ends") => {}
            ("Vengeance", "resurrect") => {
                let health = Some(100);
                self.does_now(
                    Does::Revive {
                        health,
                        energy: 100,
                    },
                    To::Target,
                );
            }
            ("Death Pact Signet", "resurrect") => {
                let does = Does::Revive {
                    health: None,
                    energy: points?,
                };
                self.does_now(does, To::Target);
            }
            ("Vengeance", "damage_percent") => {
                self.gives_to(To::Target, lasts, Gives::DealsPercent(points? as i32));
            }
            ("Vengeance", "other") => {
                let deed = Deed::new(Does::Destroy, To::Holder);
                let lasts = self.own_time();
                self.does_when(To::Target, lasts, When::Ends, deed);
            }
            // Whoever dies with it on gets no death penalty in any case
            ("Vengeance", "immune") => {}
            ("Blessing of the Kirin", "remove_condition") => {
                let deed = Deed::new(Does::RemoveCondition(1, None), To::Holder);
                self.once(To::Party(NEARBY), effect, When::UsesSkill, [deed]);
            }
            ("Blessing of the Kirin", "ends") => {}
            ("Death's Retreat", "shadow_step") => {
                self.does_now(Does::StepToTarget, To::Target);
            }
            ("Return", "shadow_step") => {
                self.does_now(Does::StepToTarget, To::Target);
            }
            ("Dwayna's Sorrow", "heal") => {
                let deed = Deed::new(Does::Heal(points?), To::Party(range::exact::PARTY));
                for holder in [To::Target, To::AlliesAround(NEARBY)] {
                    self.does_when(holder, lasts, When::Dies, deed.clone());
                }
            }
            ("Dwayna's Sorrow", "other") => {}
            ("Magnetic Aura", _) if only_if.is_some() => {
                // The one for the party is there only while Overcast
                if what == "damage" {
                    return Some(());
                }
                let mut others = self.skill.does.iter().filter(|it| it.what == "damage");
                let points = others.next().and_then(|it| self.points(it))?;
                let deed = Deed::new(Does::Damage(points, None), To::Target);
                let stay = Stay::new(lasts)
                    .gives(Gives::Block(100))
                    .on(When::Blocks, deed)
                    .counted(1, When::Blocks);
                let own = OnlyIf::Own(While::Overcast);
                self.does_now_if(Does::Leaves(stay), To::Party(EARSHOT), own);
                let stay = self.stay(To::Own, lasts);
                *stay = stay.clone().counted(1, When::Blocks);
            }
            ("Protective Bond", "cost") => {
                let deed = self.price(effect)?;
                let lasts = self.own_time();
                self.does_when(To::Target, lasts, When::Limited, deed);
            }
            ("Verata's Sacrifice", "remove_condition") => {
                let to = To::Minions(range::exact::SPIRIT);
                self.does_now(Does::TakeConditions(ALL), to);
            }
            ("Verata's Sacrifice", "other") => {}
            ("Verata's Sacrifice", "recharge_skills") => {
                let few = OnlyIf::Own(While::MinionsBelow(4));
                self.does_now_if(Does::Recharge(Which::This, 100), To::Own, few);
            }
            ("Blood Bond", "heal") if effect.on.as_deref() == Some("death") => {
                let deed = Deed::new(Does::Heal(points?), To::AlliesAroundHolder(ADJACENT));
                let to = foes_around(ADJACENT, true);
                self.does_when(to, lasts, When::Dies, deed);
            }
            ("Death Pact Signet", "other") => {
                let deed = Deed::new(Does::Destroy, To::Own);
                self.does_when(To::Target, lasts, When::Dies, deed);
            }
            ("Deny Hexes", "remove_hex") if only_if.is_some() => {
                let deed = Deed::new(Does::RemoveKind(SkillKind::Hex, 0), To::Target);
                let of = Per::Recharging(Which::Of("Divine Favor"));
                self.deeds.push(deed.for_each(FOR_EACH_ONE, of, None));
            }
            ("Withdraw Hexes", "cost") => {
                let second = Duration::from_secs(1);
                let deed = Deed::new(Does::Disable(Which::This, second), To::Own);
                self.deeds
                    .push(deed.for_each(Each::Points(2), Per::Removed, None));
            }
            ("Wielder's Remedy", "remove_condition") => {
                let deed = Deed::new(Does::RemoveCondition(points?, None), To::Target);
                let when = When::UsesOnAlly(Which::Kind(SkillKind::Weapon));
                self.does_when(To::Own, lasts, when, deed);
            }
            ("Consume Corpse", "shadow_step") => {
                self.does_now(Does::StepToCorpse, To::Own);
            }
            ("Mystic Healing", "heal") if only_if.is_some() => {
                let to = To::Party(range::exact::PARTY);
                let deed = Deed::new(Does::Heal(points?), to);
                self.deeds.push(deed.against([Against::Enchanted]));
            }
            ("Live Vicariously", "heal") => {
                let deed = Deed::new(Does::Heal(points?), To::Own);
                let lasts = self.own_time();
                self.does_when(To::Target, lasts, When::Hits, deed);
            }
            ("Plague Sending", "remove_condition") => {
                let deed = Deed::new(Does::GiveConditions(points?), To::Target);
                self.deeds.push(deed);
                self.does_now(Does::SpreadConditions(ADJACENT), To::Target);
            }
            ("Plague Sending", "other") => {}
            ("Never Give Up!", "energy_gain") => {
                let deed = Deed::new(Does::GainEnergy(points?), To::Party(EARSHOT));
                self.deeds.push(deed.against([Against::HealthBelow(75)]));
            }
            ("Judge's Intervention", "immune") => {
                let does =
                    Does::Damage(self.points(self.other("damage")?)?, Some(DamageKind::Holy));
                let to = around_holder(NEARBY, false);
                self.gives_to(To::Target, lasts, Gives::Survives(0));
                self.does_when(To::Target, lasts, When::Survives, Deed::new(does, to));
            }
            ("Judge's Intervention", "damage") => {}
            ("Order of Apostasy", "remove_enchantment") => {
                let deed = Deed::new(Does::RemoveEnchantment, To::Target);
                self.does_when(To::Party(range::exact::PARTY), lasts, When::Hits, deed);
            }
            _ => return None,
        }
        Some(())
    }

    fn rare_fighters(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let on = effect.on.as_deref();
        let points = self.points(effect);
        let lasts = self.time_of(effect);
        match (name, what) {
            ("Zealous Renewal", "energy_gain") if on == Some("ends prematurely") => {
                let deed = Deed::new(Does::GainEnergy(points?), To::Own);
                self.does_when(To::Own, self.own_time(), When::EndsEarly, deed);
            }
            ("Warmonger's Weapon", "interrupt") => {
                let deed = Deed::new(Does::Interrupt { only_spells: false }, To::Target);
                let deed = deed.against([Against::UsingNoAttack]);
                self.does_when(To::Target, lasts, When::Hits, deed);
            }
            ("Balthazar's Pendulum", "immune") => {
                self.gives_to(To::Target, lasts, Gives::Immune(Immune::KnockDown));
            }
            ("Blades of Steel", "more_attack_damage") => {
                let deed = Deed::new(Does::StrikeHarder(0), To::Target);
                let of =
                    Per::Recharging(Which::KindOfAttribute(SkillKind::Attack, "Dagger Mastery"));
                self.deeds
                    .push(deed.for_each(Each::Points(points?), of, Some(60)));
            }
            ("Dark Apostasy", "remove_enchantment") => {
                let mut costs = self.skill.does.iter().filter(|it| it.what == "cost");
                let price = self.price(costs.next()?)?.only_if(OnlyIf::Removed);
                // Both are of one hit, and the price only goes by what was removed
                let deed = Deed::new(Does::RemoveEnchantment, To::Target);
                self.does_when(To::Own, lasts, When::HitsCritically, deed);
                self.does_when(To::Own, lasts, When::HitsCritically, price);
                let stay = self.stay(To::Own, lasts);
                *stay = stay.clone().counted(1, When::Drained);
            }
            ("Dark Apostasy", _) => {}
            ("Forked Arrow", "double_strike") => {
                let own = OnlyIf::Own(While::NeitherHexedNorEnchanted);
                self.does_now_if(Does::Twice, To::Target, own);
            }
            ("Shadow Form", "less_damage_taken") => {
                let gives = Gives::LessForEnchantments(points?, Profession::Assassin);
                self.gives_to(To::Own, lasts, gives);
            }
            ("Find Their Weakness!", "condition") => {
                let does = self.condition_of(effect, Condition::DeepWound)?;
                let deed = Deed::new(does, To::Target);
                self.does_when(To::Target, self.own_time(), When::Hits, deed);
            }
            ("On Your Knees!", "faster_recharge") => {
                let which = Which::Kind(SkillKind::Stance);
                let deed = Deed::new(Does::Recharge(which, 100), To::Own);
                self.deeds.push(deed.against([Against::KnockedDown]));
            }
            ("Anthem of Weariness", "condition") => {
                let does = self.condition_of(effect, Condition::Weakness)?;
                let deed = Deed::new(does, To::Target);
                let eight = Duration::from_secs(8);
                self.does_when(To::Party(EARSHOT), eight, When::HitsWithSkill, deed);
                let stay = self.stay(To::Party(EARSHOT), eight);
                *stay = stay.clone().counted(1, When::HitsWithSkill);
            }
            ("Anthem of Disruption", "interrupt") => {
                let deed = Deed::new(Does::Interrupt { only_spells: false }, To::Target);
                self.once(To::Party(EARSHOT), effect, When::HitsWithSkill, [deed]);
            }
            ("Charging Strike", "more_attack_damage") => {
                self.gives_to(To::Own, lasts, Gives::StrikeHarder(points? as i32));
                let stay = self.stay(To::Own, lasts);
                *stay = stay.clone().counted(1, When::Hits);
            }
            ("Charging Strike", "ends") => {}
            ("Decapitate", "condition") if on == Some("kill") => {
                let does = self.condition_of(effect, Condition::Weakness)?;
                self.does_now_if(does, foes_around(NEARBY, false), OnlyIf::Killed);
            }
            ("Flourish", "recharge_skills") => {
                let which = Which::Kind(SkillKind::Attack);
                let gain = self.other("energy_gain")?;
                let each = Each::Points(self.points(gain)?);
                let deed = Deed::new(Does::GainEnergy(0), To::Own);
                self.deeds
                    .push(deed.for_each(each, Per::Recharging(which), None));
                self.does_now(Does::Recharge(which, 100), To::Own);
            }
            ("Flourish", "energy_gain") => {}
            // The attack itself does nothing, and its damage comes instead
            ("Illusionary Weaponry", "damage") => {
                self.gives_to(To::Own, lasts, Gives::Miss(100));
                let deed = Deed::new(Does::Damage(points?, None), To::Target);
                self.does_when(To::Own, lasts, When::Fails, deed);
            }
            ("Illusionary Weaponry", "other") => {}
            ("Keystone Signet", "damage" | "interrupt") => {
                let does = match what {
                    "damage" => Does::Damage(points?, None),
                    _ => Does::Interrupt { only_spells: false },
                };
                let when = When::UsesOnFoe(signets());
                let deed = Deed::new(does, foes_around(ADJACENT, false));
                self.does_when(To::Own, lasts, when, deed);
                let times = self.number(&effect.times)? as u32;
                let stay = self.stay(To::Own, lasts);
                *stay = stay.clone().counted(times, when);
            }
            ("Mystic Corruption", "other") => {
                let twice = self.other("condition")?;
                let stay = Stay::condition(Condition::Disease, self.lasts(twice)? * 2);
                let own = OnlyIf::Own(While::Enchanted(1));
                self.does_now_if(Does::Leaves(stay), foes_near(ADJACENT), own);
            }
            ("Pious Fury", "faster_attack") => {
                let gives = Gives::FasterAttack(points?);
                for (times, only_if) in [(1, OnlyIf::NothingRemoved), (2, OnlyIf::Removed)] {
                    let stay = Stay::new(lasts * times).gives(gives);
                    self.does_now_if(Does::Leaves(stay), To::Own, only_if);
                }
            }
            ("Pious Fury", "other") => {}
            ("Warrior's Endurance", "energy_gain") => {
                let mut others = self.skill.does.iter().filter(|it| it.what == "other");
                let limit = others.next().and_then(|it| self.points(it))?;
                let deed = Deed::new(Does::GainEnergy(points?), To::Own);
                let deed = deed.only_if(OnlyIf::Own(While::EnergyBelow(limit)));
                self.does_when(To::Own, lasts, When::Hits, deed);
            }
            ("Warrior's Endurance", "other") => {}
            ("Harrier's Grasp", "ends") => {
                let text = self.skill.does.iter().find(|it| it.times.is_some())?;
                let times = self.number(&text.times)? as u32;
                let lasts = self.lasts(effect)?;
                let stay = self.stay(To::Target, lasts);
                *stay = stay.clone().counted(times, When::Hits);
            }
            ("Withering Aura", "condition") => {
                let does = self.condition_of(effect, Condition::Weakness)?;
                let lasts = self.zone_time()?;
                self.does_when(To::Target, lasts, When::Hits, Deed::new(does, To::Target));
            }
            ("Withering Aura", "other") => {}
            ("Weapon of Shadow", "condition") if on == Some("each hit") => {
                let does = self.condition_of(effect, Condition::Blind)?;
                let mut ends = self.skill.does.iter().filter(|it| it.what == "ends");
                let lasts = ends.next().and_then(|it| self.lasts(it))?;
                self.does_when(To::Target, lasts, When::Hits, Deed::new(does, To::Target));
                let times = self.number(&effect.times)? as u32;
                let stay = self.stay(To::Target, lasts);
                *stay = stay.clone().counted(times, When::Hits);
            }
            ("Weapon of Shadow", "condition") => {
                let does = self.condition_of(effect, Condition::Blind)?;
                let mut ends = self.skill.does.iter().filter(|it| it.what == "ends");
                let lasts = ends.next().and_then(|it| self.lasts(it))?;
                self.does_when(To::Target, lasts, When::Struck, Deed::new(does, To::Target));
            }
            ("Weapon of Shadow", "ends") => {}
            ("Burning Shield", "condition") => {
                let does = self.condition_of(effect, Condition::Burning)?;
                let deed = Deed::new(does, To::Target);
                self.does_when(To::Own, self.own_time(), When::BlocksMelee, deed);
            }
            ("Burning Shield", "block") => {
                self.gives_to(To::Own, lasts, Gives::Block(100));
                let stay = self.stay(To::Own, lasts);
                *stay = stay.clone().counted(1, When::Blocks);
            }
            ("Aura of Purity", "more_attack_damage") => {
                self.gives_to(To::Own, lasts, Gives::StrikeAs(DamageKind::Holy));
            }
            ("Melandru's Resilience", "health_regeneration" | "energy_regeneration") => {
                let pips = points? as f32;
                let (health, energy) = match what {
                    "health_regeneration" => (pips, 0.0),
                    _ => (0.0, pips),
                };
                self.gives_to(To::Own, lasts, Gives::PipsForSuffering { health, energy });
            }
            ("Together as One!", _) => {
                let gives = match what {
                    "health_regeneration" => Gives::HealthPips(points? as f32),
                    "more_attack_damage" => Gives::StrikeHarder(points? as i32),
                    _ => return None,
                };
                self.gives_to(To::Party(EARSHOT), lasts, gives);
            }
            ("There's not enough time!!", _) => {
                let gives = match what {
                    "faster_attack" => Gives::FasterAttack(points?),
                    "faster_move" => Gives::FasterMove(points?),
                    "faster_casting" => Gives::FasterCast(Which::All, points? / 2),
                    _ => return None,
                };
                self.gives_to(To::Party(EARSHOT), lasts, gives);
                self.gives_to(foes_near(EARSHOT), lasts, gives);
            }
            ("I Meant to Do That!", "adrenaline_gain") => {
                let deed = Deed::new(Does::GainAdrenaline(points?), To::Own);
                self.deeds.push(deed.only_if(OnlyIf::Own(While::Down)));
            }
            _ => return None,
        }
        Some(())
    }

    fn rare_spirits(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let points = self.points(effect);
        let forever = super::effects::UNTIL_REMOVED;
        let stay = || Stay::new(forever);
        let (is_for, stay) = match (name, what) {
            ("Toxicity" | "Lacerate", "health_regeneration") => {
                let condition = match name {
                    "Toxicity" => Condition::Poison,
                    _ => Condition::Bleeding,
                };
                let pips = Gives::HealthPips(-(points? as f32));
                let mut stay = stay().gives_while(While::Suffers(condition), pips);
                if name == "Toxicity" {
                    stay = stay.gives_while(While::Suffers(Condition::Disease), pips);
                }
                (ZoneFor::All, stay)
            }
            ("Lacerate", "condition") => {
                let does = self.condition_of(effect, Condition::Bleeding)?;
                let spirit = self.spirit.take()?;
                let mut spirit = spirit;
                // On both sides
                for to in [
                    foes_around(range::exact::SPIRIT, true),
                    To::AlliesAround(range::exact::SPIRIT),
                ] {
                    let deed = Deed::new(does.clone(), to).against([Against::HealthBelow(90)]);
                    spirit = spirit.when_dies(deed);
                }
                self.spirit = Some(spirit);
                return Some(());
            }
            ("Wanderlust", "knock_down") => {
                let does = Does::KnockDown(Duration::from_secs(2));
                let deed = Deed::new(does, To::Target).against([Against::Standing]);
                let spirit = self.spirit.take()?;
                self.spirit = Some(spirit.attacks(Does::OneOf(vec![deed])));
                return Some(());
            }
            ("Wanderlust", "health_loss") => {
                let deed = Deed::new(Does::LoseHealth(points?), To::Own);
                let spirit = self.spirit.take()?;
                let deed = deed.against([Against::KnockedDown]);
                self.spirit = Some(spirit.attacks(Does::OneOf(vec![deed])));
                return Some(());
            }
            ("Muddy Terrain", "other") => (ZoneFor::All, stay().gives(Gives::NoFasterMove)),
            ("Earthbind", "other") => {
                let three = Duration::from_secs(3);
                (ZoneFor::Foes, stay().gives(Gives::LiesFor(three)))
            }
            ("Earthbind", "health_loss") => {
                let deed = Deed::new(Does::LoseHealth(points?), To::Own);
                (ZoneFor::Foes, stay().on(When::KnockedDown, deed))
            }
            ("Frozen Soil", "other") => {
                let gives = Gives::Cannot(Which::Revives);
                (ZoneFor::All, stay().gives(gives))
            }
            ("Primal Echoes", "other") => {
                let gives = Gives::Cheaper(signets(), -10);
                (ZoneFor::All, stay().gives(gives))
            }
            ("Symbiosis", "max_health") => {
                let gives = Gives::HealthForEnchantments(points?);
                (ZoneFor::All, stay().gives(gives))
            }
            _ => return None,
        };
        let spirit = self.spirit.take()?;
        self.spirit = Some(spirit.zone(is_for, stay));
        Some(())
    }

    /// What only changes how long, how fast or how dear some skills are.
    fn longer_or_faster(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let points = self.points(effect)?;
        let lasts = self.time_of(effect);
        let percent = points as i32;
        let (to, gives) = match (name, what) {
            ("Mantra of Persistence", "longer_effects") => {
                let which = Which::KindOfAttribute(SkillKind::Hex, "Illusion Magic");
                (To::Own, Gives::Longer(which, percent))
            }
            ("Vocal Was Sogolon", "longer_effects") => {
                let which = Which::Kind(SkillKind::Shout);
                (To::Own, Gives::Longer(which, percent))
            }
            ("Practiced Stance", "longer_effects") => {
                let which = Which::Kind(SkillKind::Preparation);
                (To::Own, Gives::Longer(which, percent))
            }
            ("Blessed Aura", "longer_effects") => (
                To::Own,
                Gives::Longer(enchantments_of(Profession::Monk), percent),
            ),
            ("Anguished Was Lingwah", "longer_effects") => {
                let which = Which::KindOf(SkillKind::Hex, Profession::Ritualist);
                (To::Own, Gives::Longer(which, percent))
            }
            ("Anguished Was Lingwah", "cheaper_skills") => {
                let which = Which::KindOf(SkillKind::Hex, Profession::Ritualist);
                (To::Own, Gives::Cheaper(which, percent))
            }
            ("Mark of Insecurity", "shorter_effects") => {
                let stances = Which::Kind(SkillKind::Stance);
                self.gives_to(To::Target, lasts, Gives::LongerOnIt(stances, -percent));
                (To::Target, Gives::EnchantmentsLonger(-percent))
            }
            ("Chilling Winds", "longer_effects") => {
                let water = "Water Magic";
                let which = Which::KindOfAttribute(SkillKind::Hex, water);
                let to = foes_around(ADJACENT, true);
                self.gives_to(to, lasts, Gives::LongerOnIt(which, percent));
                let stay = self.stay(to, lasts);
                *stay = stay.clone().counted(1, When::GetsHexOf(water));
                return Some(());
            }
            ("Lyssa's Haste" | "Avatar of Lyssa", "faster_recharge") => {
                let which = enchantments_of(Profession::Dervish);
                (To::Own, Gives::FasterRecharge(which, points))
            }
            ("Expert Focus", "cheaper_skills") => {
                let which = Which::KindOfAttribute(SkillKind::Attack, "Marksmanship");
                (To::Own, Gives::Cheaper(which, percent))
            }
            _ => return None,
        };
        self.gives_to(to, lasts, gives);
        Some(())
    }
}
