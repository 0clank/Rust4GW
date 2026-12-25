//! What is left of the skills of foes, by their names like in [`super::rare_effects`].

use std::time::Duration;

use gw_core::{Profession, SkillId, range};
use gw_record::world::Effect;
use gw_sim::fight::{
    Against, Attributes, Condition, Deed, Does, Each, Gives, Immune, OnlyIf, Per, SkillKind,
    Spirit, Stay, To, When, Which, While, ZoneFor,
};

use gw_sim::skills;

use super::effects::{Reader, UNTIL_REMOVED, damage_kind};
use super::minions::{self, Kind};
use super::more_effects::after;

/// Of Glyph of Swiftness.
const FASTER_SPELLS: &str = "projectiles of those spells move 200% faster";
const ALL: u32 = u32::MAX;
const ADJACENT: f32 = range::exact::ADJACENT;
const NEARBY: f32 = range::exact::NEARBY;
const AREA: f32 = range::exact::AREA;
const EARSHOT: f32 = range::exact::EARSHOT;
const SMITING: &str = "Smiting Prayers";
const ABADDONS_CHOSEN: SkillId = SkillId(1457);
/// Always in effect, so nobody uses them.
pub const ALWAYS: [&str; 8] = [
    "Natural Resistance",
    "Gloat",
    "False Death",
    "Plague Spring",
    "Rejuvenating Soul Explosion",
    "Shadowy Soul Explosion",
    "Skin of Stone",
    "Unbalancing Soul Explosion",
];

const fn off_hand_and_dual() -> [Which; 2] {
    [Which::Combo(2), Which::Combo(3)]
}

pub fn foes_around(range: f32, with_target: bool) -> To {
    To::FoesAround {
        range,
        with_target,
        most: None,
    }
}

pub fn foes_near(range: f32) -> To {
    To::FoesNear { range, most: None }
}

pub fn around_holder(range: f32, with_holder: bool) -> To {
    To::FoesAroundHolder { range, with_holder }
}

impl Reader<'_> {
    /// `None` leaves it to the rest, which may know it.
    pub fn of_last(&mut self, effect: &Effect) -> Option<()> {
        let name = self.skill.name.trim_matches('"').to_owned();
        self.of_creatures(&name, effect)
            .or_else(|| self.of_players(&name, effect))
            .or_else(|| self.of_missions(&name, effect))
            .or_else(|| self.of_changed_skills(effect))
            .or_else(|| self.last_always(&name, effect))
            .or_else(|| self.last_summoners(&name, effect))
            .or_else(|| self.last_removers(&name, effect))
            .or_else(|| self.last_casters(&name, effect))
            .or_else(|| self.last_healers(&name, effect))
            .or_else(|| self.last_fighters(&name, effect))
    }

    pub fn holds_back(&mut self, holder: To, lasts: Duration, times: u32, when: When) {
        let stay = self.stay(holder, lasts);
        *stay = stay.clone().counted(times, when);
    }

    fn times(&self, effect: &Effect) -> Option<u32> {
        self.number(&effect.times).map(|it| it as u32)
    }

    /// The numbers of the game itself, for what goes by the level: the first one, the second one, and the time.
    fn by_level(&self) -> Option<(u32, u32, Duration)> {
        let numbers = skills::numbers(SkillId(*self.skill.ids.first()?))?;
        let now = |range| skills::at_rank(range, self.half_level);
        let time = Duration::from_secs(now(numbers.duration).into());
        Some((now(numbers.scale), now(numbers.bonus), time))
    }

    /// The time of this effect, or of the whole thing.
    pub fn while_of(&self, effect: &Effect) -> Duration {
        self.lasts(effect).unwrap_or_else(|| self.own_time())
    }

    fn last_always(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let points = self.points(effect);
        let creature = |deed: Deed, name| deed.against([Against::Creature(name)]);
        let allies = To::AlliesAroundHolder(AREA);
        let deed = match (name, what) {
            // https://wiki.guildwars.com/wiki/Natural_Resistance: hexes and conditions last half as long
            ("Natural Resistance", _) => {
                for gives in [Gives::HexesLonger(-50), Gives::ConditionsLonger(-50)] {
                    self.gives_to(To::Own, UNTIL_REMOVED, gives);
                }
                return Some(());
            }
            // https://wiki.guildwars.com/wiki/Skin_of_Stone: it still loses health in other ways
            ("Skin of Stone", _) => {
                self.gives_to(To::Own, UNTIL_REMOVED, Gives::Immune(Immune::Damage));
                return Some(());
            }
            ("Gloat", _) => {
                let does = match what {
                    "energy_gain" => Does::GainEnergy(points?),
                    _ => Does::GainAdrenaline(points?),
                };
                let deed = creature(Deed::new(does, To::Party(EARSHOT)), "Charr");
                self.does_when(To::Own, UNTIL_REMOVED, When::Kills, deed);
                return Some(());
            }
            ("False Death", _) => {
                // The wiki says "several seconds", and the game has 10 for it
                let (_, _, time) = self.by_level()?;
                let quarter = Does::Revive {
                    health: Some(25),
                    energy: 25,
                };
                let stands_up = after(time.as_secs(), Deed::new(quarter, To::Target));
                let nothing = Deed::new(Does::Heal(0), To::Target);
                let one_of_four = vec![stands_up, nothing.clone(), nothing.clone(), nothing];
                Deed::new(Does::OneOf(one_of_four), To::Target)
            }
            // The database has the numbers of one level alone
            ("Rejuvenating Soul Explosion" | "Shadowy Soul Explosion", "damage") => {
                let (first, second, _) = self.by_level()?;
                let points = if name.starts_with('S') { first } else { second };
                Deed::new(Does::Damage(points, None), around_holder(AREA, true))
            }
            ("Rejuvenating Soul Explosion", _) => {
                let does = match what {
                    "heal" => Does::Heal(self.by_level()?.0),
                    "remove_hex" => Does::RemoveHex,
                    "remove_condition" => Does::RemoveCondition(1, None),
                    _ => return None,
                };
                creature(Deed::new(does, allies), "Afflicted")
            }
            ("Shadowy Soul Explosion", _) => {
                let gives = match what {
                    "faster_move" => Gives::FasterMove(points?),
                    "faster_attack" => Gives::FasterAttack(points?),
                    _ => return None,
                };
                let time = Duration::from_secs(self.by_level()?.1.into());
                let stay = Stay::new(time).gives(gives);
                creature(Deed::new(Does::Leaves(stay), allies), "Afflicted")
            }
            ("Unbalancing Soul Explosion", _) => {
                let does = match what {
                    "damage" => {
                        let points = self.by_level()?.0;
                        Does::Damage(points, effect.damage.as_deref().map(damage_kind))
                    }
                    "knock_down" => Does::KnockDown(Duration::from_secs(2)),
                    "remove_stance" => Does::RemoveKind(SkillKind::Stance, 1),
                    _ => return None,
                };
                Deed::new(does, around_holder(NEARBY, true))
            }
            ("Plague Spring", "heal" | "damage") => {
                let points = self.by_level()?.0;
                for second in (2..=self.lasts(effect)?.as_secs()).step_by(2) {
                    let deed = match what {
                        "damage" => Deed::new(Does::Damage(points, None), foes_around(AREA, true)),
                        _ => {
                            let deed = Deed::new(Does::Heal(points), To::AlliesAround(NEARBY));
                            creature(deed, "Afflicted")
                        }
                    };
                    let deed = after(second, deed);
                    self.does_when(To::Own, UNTIL_REMOVED, When::Dies, deed);
                }
                return Some(());
            }
            ("Plague Spring", _) => return Some(()),
            _ => return None,
        };
        self.does_when(To::Own, UNTIL_REMOVED, When::Dies, deed);
        Some(())
    }

    /// Minions, spirits, pets and corpses.
    fn last_summoners(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let points = self.points(effect);
        let lasts = self.while_of(effect);
        let near_spirit = To::FoesAroundSpirit(NEARBY);
        match (name, what) {
            ("Aura of the Lich", "summon") => {
                let level = self.number(&effect.level)? as u32;
                let horror = minions::minion(Kind::BoneHorror, level, self.death_magic);
                self.does_now(Does::RaiseAll(horror), To::Own);
            }
            ("Aura of the Lich", "ranks") => {
                self.gives_to(
                    To::Own,
                    lasts,
                    Gives::MoreRanks(Attributes::One("Death Magic"), points? as i32),
                );
            }
            ("Aura of the Lich", _) => {}
            ("Jagged Bones", "summon") => {
                let level = self.number(&effect.level)? as u32;
                let horror = minions::minion(Kind::JaggedHorror, level, self.death_magic);
                let deed = Deed::new(Does::Spawn(horror), To::Holder);
                self.does_when(To::NearestMinion, lasts, When::Dies, deed);
            }
            ("Animate Flesh Golem", "other") if effect.on.is_some() => {
                let corpses = points?;
                let raises = |deed: &&mut Deed| matches!(deed.what, Does::Raise(_));
                let deed = self.deeds.iter_mut().find(raises)?;
                if let Does::Raise(golem) = &mut deed.what {
                    *golem = golem.clone().corpses(corpses);
                }
            }
            ("Putrid Flesh", "cost") => {
                // The minion has to be there for the disease, so it dies last
                let disease = self.other("condition")?;
                let does = self.condition_of(disease, Condition::Disease)?;
                self.does_now(does, To::FoesAroundMinion(NEARBY));
                self.does_now(Does::Destroy, To::NearestMinion);
            }
            ("Putrid Flesh", _) => {}
            ("Infuse Condition", _) => {
                let deed = Deed::new(Does::GiveConditions(1), To::NearestMinion);
                self.does_when(To::Own, lasts, When::GetsCondition, deed);
            }
            ("Order of Undeath", "cost") => {
                let deed = Deed::new(Does::LoseHealth(0), To::Own);
                let deed = deed.for_each(Each::Percent(points?), Per::MostHealth, None);
                self.does_when(To::Minions(f32::MAX), lasts, When::Hits, deed);
            }
            ("Gaze of Fury", "other") => {
                self.does_now(Does::Destroy, To::NearestSpirit);
            }
            ("Rupture Soul", "damage") => {
                let kind = effect.damage.as_deref().map(damage_kind);
                self.does_now(Does::Damage(points?, kind), near_spirit);
            }
            ("Rupture Soul", "condition") => {
                let does = self.condition_of(effect, Condition::Blind)?;
                self.does_now(does, near_spirit);
                self.does_now(Does::Destroy, To::NearestSpirit);
            }
            ("Rupture Soul", _) => {}
            ("Draw Spirit", _) => {
                self.does_now(Does::Come, To::NearestSpirit);
            }
            ("Swap", "shadow_step") => {
                if effect.to.as_deref() == Some("self") {
                    self.does_now(Does::SwapPlaces, To::NearestSpirit);
                }
            }
            ("Signet of Binding", "cost") => {
                self.does_now(Does::LoseHealth(points?), To::Own);
            }
            ("Signet of Binding", "other") => {
                self.does_now(Does::TakeOver, To::NearestFoeSpirit);
            }
            ("Reclaim Essence", "energy_gain" | "recharge_skills") => {
                let does = match what {
                    "energy_gain" => Does::GainEnergy(points?),
                    _ => Does::Recharge(Which::Kind(SkillKind::Ritual), 100),
                };
                self.does_now_if(does, To::Own, OnlyIf::Own(While::Spirits(1)));
                if what == "recharge_skills" {
                    self.does_now(Does::Destroy, To::Spirits(f32::MAX));
                }
            }
            ("Reclaim Essence", _) => {}
            ("Preservation", "heal") => {
                let spirit = self.spirit.take()?;
                self.spirit = Some(spirit.heals_ally(points?, Duration::from_secs(4)));
            }
            ("Empowerment", "max_health" | "max_energy") => {
                let gives = match what {
                    "max_health" => Gives::Health(points? as i32),
                    _ => Gives::Energy(points? as i32),
                };
                let stay = Stay::new(UNTIL_REMOVED).gives_while(While::Has(SkillKind::Item), gives);
                self.of_its_spirit(|spirit| spirit.zone(ZoneFor::Allies, stay))?;
            }
            ("Nature's Renewal", "other") => {
                let stay = Stay::new(UNTIL_REMOVED).gives(Gives::DoubleUpkeep);
                self.of_its_spirit(|spirit| spirit.zone(ZoneFor::All, stay))?;
            }
            ("Favorable Winds", "other") => {
                let stay = Stay::new(UNTIL_REMOVED).gives(Gives::ArrowsFaster(100));
                self.of_its_spirit(|spirit| spirit.zone(ZoneFor::All, stay))?;
            }
            ("Equinox", "other") => {
                // The 10 are in the text alone
                let stay = Stay::new(UNTIL_REMOVED).gives(Gives::MoreOvercast(10));
                self.of_its_spirit(|spirit| spirit.zone(ZoneFor::All, stay))?;
            }
            ("Purify Soul", "health_regeneration") => {
                let gives = Gives::HealthPips(points? as f32);
                self.gives_to(To::Spirits(EARSHOT), lasts, gives);
            }
            ("Purify Soul", "condition") => {
                let does = self.condition_of(effect, Condition::Burning)?;
                let deed = Deed::new(does, foes_near(EARSHOT)).against([Against::Spirit]);
                self.deeds.push(deed);
            }
            ("Heal as One", "life_stealing") => {
                let deeds = [
                    Deed::new(Does::LoseHealth(points?), To::Target),
                    Deed::new(Does::Heal(points?), To::Holder),
                ];
                for deed in deeds {
                    self.does_when(To::Pet, lasts, When::Hits, deed);
                }
            }
            ("Strike as One", "shadow_step") => {
                self.does_now(Does::GoToTarget, To::Pet);
            }
            ("Strike as One", "condition") => {
                let (holder, condition) = match effect.of.as_deref()? {
                    "Bleeding" => (To::Pet, Condition::Bleeding),
                    _ => (To::Own, Condition::Crippled),
                };
                let deed = Deed::new(self.condition_of(effect, condition)?, To::Target);
                self.does_when(holder, UNTIL_REMOVED, When::Hits, deed);
                self.holds_back(holder, UNTIL_REMOVED, 1, When::Hits);
            }
            ("Symbiotic Bond", "other") => {
                self.gives_to(To::Pet, lasts, Gives::MakerTakes(50, 0));
            }
            ("Nibble", "heal") => {
                let near = Against::NearCorpse(range::exact::TOUCH);
                let deed = Deed::new(Does::Heal(points?), To::Own).against([near]);
                self.deeds.push(deed);
            }
            _ => return None,
        }
        Some(())
    }

    pub fn of_its_spirit(&mut self, change: impl FnOnce(Spirit) -> Spirit) -> Option<()> {
        self.spirit = Some(change(self.spirit.take()?));
        Some(())
    }

    /// Of enchantments, hexes and conditions.
    fn last_removers(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let points = self.points(effect);
        let lasts = self.while_of(effect);
        match (name, what) {
            ("Grenth's Fingers", "remove_condition") => {
                let deed = Deed::new(Does::HandOutConditions(points?, NEARBY), To::Own);
                self.does_when(To::Own, self.own_time(), When::Ends, deed);
            }
            ("Grenth's Fingers", "other") => {}
            ("Grenth's Grasp", "remove_condition") => {
                let deed = Deed::new(Does::GiveConditions(points?), To::Target);
                self.does_when(To::Own, lasts, When::HitsWithSkill, deed);
            }
            ("Grenth's Grasp", "other") => {}
            ("Order of Apostasy", "cost") => {
                let deed = Deed::new(Does::LoseHealth(0), To::Own);
                let deed = deed.for_each(Each::Percent(points?), Per::MostHealth, None);
                let deed = deed.only_if(OnlyIf::RemovedOf(Profession::Monk));
                self.does_when(To::Party(range::exact::PARTY), lasts, When::Hits, deed);
            }
            ("Mirror of Disenchantment", "remove_enchantment")
                if effect.to.as_deref() == Some("other") =>
            {
                self.does_now(Does::RemoveSame, To::PartyOfTarget(range::exact::PARTY));
            }
            ("Hex Eater Signet", "remove_hex") if effect.to.is_none() => {
                self.does_now(Does::RemoveHex, To::Target);
            }
            ("Anthem of Purity", "remove_hex") => {
                self.does_now(Does::RemoveHex, To::Party(EARSHOT));
                // Before anything else is removed that would count
                self.does_now(Does::DrainAsMany(EARSHOT), To::Own);
            }
            ("Anthem of Purity", "remove_enchantment") => {}
            ("Purifying Prayer", _) => {
                let count = self.by_level()?.0;
                match what {
                    "remove_hex" => {
                        self.does_now(Does::RemoveKind(SkillKind::Hex, count), To::Target);
                        self.does_now(Does::DrainAsMany(NEARBY), To::Target);
                    }
                    "remove_condition" => {
                        self.does_now(Does::RemoveCondition(count, None), To::Target);
                    }
                    _ => {}
                }
            }
            ("Purify Energy", "other") => {
                let deed = Deed::new(Does::GainEnergy(0), To::Own);
                self.deeds
                    .push(deed.for_each(Each::Points(1), Per::Removed, None));
            }
            ("Winds of Disenchantment", "remove_enchantment" | "damage") => {
                let does = match what {
                    "damage" => Does::Damage(points?, effect.damage.as_deref().map(damage_kind)),
                    _ => Does::RemoveEnchantment,
                };
                let range = range::exact::NEARBY_OF_SOME;
                self.does_now_if(does, foes_near(range), OnlyIf::Removed);
            }
            ("Assault Enchantments", "remove_enchantment") => {
                self.does_now(Does::RemoveEnchantment, To::Target);
            }
            ("Strength of Purity", "remove_enchantment" | "remove_hex") => {
                let (does, to) = match what {
                    "remove_hex" => (Does::RemoveHex, To::Holder),
                    _ => (Does::RemoveEnchantment, To::Target),
                };
                self.does_when(To::Target, UNTIL_REMOVED, When::Fails, Deed::new(does, to));
            }
            ("Strength of Purity", "more_attack_damage") => {
                let gives = Gives::StrikeHarder(points? as i32);
                self.gives_to(To::Target, UNTIL_REMOVED, gives);
                let times = self.times(effect)?;
                self.holds_back(To::Target, UNTIL_REMOVED, times, When::Hits);
            }
            ("Way of the Pure", _) => {
                let lasts = self.by_level()?.2;
                match what {
                    "faster_attack" => self.gives_to(To::Own, lasts, Gives::FasterAttack(points?)),
                    "faster_move" => self.gives_to(To::Own, lasts, Gives::FasterMove(points?)),
                    _ => {
                        let deed = Deed::new(Does::RemoveEnchantment, To::Target);
                        self.does_when(To::Own, lasts, When::HitsCritically, deed);
                    }
                }
            }
            ("Pious Concentration", "cost") => {
                let dervish = Profession::Dervish;
                let removes = Does::RemoveKindOf(SkillKind::Enchantment, 1, dervish);
                let ends = Deed::new(Does::EndThis, To::Holder).only_if(OnlyIf::NothingRemoved);
                for deed in [Deed::new(removes, To::Holder), ends] {
                    self.does_when(To::Own, lasts, When::KeepsCasting, deed);
                }
            }
            _ => return None,
        }
        Some(())
    }

    fn last_casters(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let on = effect.on.as_deref();
        let points = self.points(effect);
        let lasts = self.while_of(effect);
        let is_at_ally = effect.around.as_deref() == Some("target");
        let ritualist_hexes = Which::KindOf(SkillKind::Hex, Profession::Ritualist);
        match (name, what) {
            ("Stone Sheath" | "Mirror of Ice" | "Gust", "damage") => {
                let does = Does::Damage(points?, effect.damage.as_deref().map(damage_kind));
                self.around_both(does, self.range_of_both(name), is_at_ally);
            }
            ("Stone Sheath", "condition") => {
                let does = self.condition_of(effect, Condition::Weakness)?;
                self.around_both(does, self.range_of_both(name), is_at_ally);
            }
            ("Stone Sheath", "armor" | "immune") => {
                let gives = match what {
                    "armor" => Gives::Armor(points? as i32),
                    _ => Gives::Immune(Immune::Critical),
                };
                self.gives_to(To::Own, lasts, gives);
                self.gives_to(To::Target, lasts, gives);
            }
            ("Mirror of Ice", "slower_move") => {
                let stay = Stay::new(lasts).gives(Gives::SlowerMove(points?));
                self.around_both(Does::Leaves(stay), NEARBY, is_at_ally);
            }
            ("Gust", "knock_down") => {
                // One of the two effects is for those who move and one for those who attack
                let is_at_ally = effect.against.iter().any(|it| it == "moving");
                let range = self.range_of_both(name);
                self.around_both(Does::KnockDown(Duration::from_secs(2)), range, is_at_ally);
                let deed = self.deeds.pop()?;
                let deed = deed.against([Against::Attacking, Against::Moving]);
                self.deeds.push(deed);
            }
            ("Double Dragon", "damage") if is_at_ally => {
                let does = Does::Damage(points?, effect.damage.as_deref().map(damage_kind));
                let mut stay = Stay::new(lasts);
                let burns = self.condition_of(self.other("condition")?, Condition::Burning)?;
                stay = stay
                    .on(
                        When::EachSecond,
                        Deed::new(does, around_holder(ADJACENT, false)),
                    )
                    .on(When::UsesOnFoe(Which::All), Deed::new(burns, To::Target));
                self.does_now_if(Does::Leaves(stay), To::Target, OnlyIf::OtherTarget);
            }
            ("Double Dragon", "condition") => {
                let does = self.condition_of(effect, Condition::Burning)?;
                let deed = Deed::new(does, To::Target);
                let lasts = self.own_time();
                self.does_when(To::Own, lasts, When::UsesOnFoe(Which::All), deed);
            }
            ("Double Dragon", "other") => {}
            // Goes by the hexes that were there before its own
            ("Mirror of Ice", "faster_recharge") => {
                let deed = Deed::new(Does::Recharge(Which::This, points?), To::Own);
                let hexed = OnlyIf::HexNear("Water Magic", NEARBY as u32);
                self.deeds.insert(0, deed.only_if(hexed));
            }
            ("Nature's Renewal", "slower_casting") => {
                let mut stay = Stay::new(UNTIL_REMOVED);
                for kind in [SkillKind::Enchantment, SkillKind::Hex] {
                    stay = stay.gives(Gives::SlowerCast(Which::Kind(kind), points?));
                }
                self.of_its_spirit(|spirit| spirit.zone(ZoneFor::All, stay))?;
            }
            ("Snaring Web", "condition") => {
                // https://wiki.guildwars.com/wiki/Snaring_Web: Crippled for as long as the hex lasts
                let time = self.lasts(self.other("slower_casting")?)?;
                let stay = Stay::condition(Condition::Crippled, time);
                self.does_now(Does::Leaves(stay), foes_around(NEARBY, true));
            }
            ("Soul Bind", "ends") => {
                let lasts = self.own_time();
                self.holds_back(To::Target, lasts, 1, When::GetsHexOf(SMITING));
            }
            ("Complicate", "interrupt") => {
                self.does_now(Does::Interrupt { only_spells: false }, To::Target);
            }
            ("Complicate", "disable") if effect.area.is_some() => {
                let does = Does::Disable(Which::LikeInterrupted, self.lasts(effect)?);
                self.does_now_if(does, foes_around(AREA, false), OnlyIf::Interrupted);
            }
            ("Lamentation", "damage") => {
                let deed = Deed::new(Does::Damage(points?, None), foes_around(NEARBY, true));
                let near = [
                    Against::NearAnySpirit(EARSHOT),
                    Against::NearCorpse(EARSHOT),
                ];
                self.deeds.push(deed.against(near));
            }
            ("Persistence of Memory", _) => {
                let deed = Deed::new(Does::Recharge(Which::Stopped, 100), To::Own);
                self.does_when(To::Own, lasts, When::SpellStopped, deed);
            }
            ("Recurring Insecurity" | "Enduring Toxin", "other") => {
                let again_if = match name {
                    // This one and another one
                    "Recurring Insecurity" => While::Hexes(2),
                    _ => While::Moving,
                };
                let lasts = self.own_time();
                let stay = self.stay(To::Target, lasts);
                *stay = stay.clone().again_if(again_if);
            }
            ("Scourge Sacrifice", _) => {
                self.gives_to(
                    foes_around(ADJACENT, true),
                    lasts,
                    Gives::MoreSacrifice(100),
                );
            }
            ("Signet of Sorrow", "recharge_skills") => {
                let deed = Deed::new(Does::Recharge(Which::This, 100), To::Own);
                let near = [Against::NearCorpse(NEARBY), Against::DeadPet];
                self.deeds.push(deed.against(near));
            }
            ("Signet of Suffering", "condition") if on.is_some() => {
                let does = self.condition_of(effect, Condition::Bleeding)?;
                let when = When::UsesOnFoe(Which::OfProfession(Profession::Necromancer));
                self.does_when(To::Own, UNTIL_REMOVED, when, Deed::new(does, To::Target));
                self.holds_back(To::Own, UNTIL_REMOVED, 1, when);
            }
            ("Siphon Strength", "critical_hit") => {
                self.gives_to(To::Target, lasts, Gives::CriticalByMaker(points?));
            }
            ("Shadowy Burden", "armor") => {
                let gives = Gives::SpecialArmor(-(points? as i32));
                let stay = self.stay(To::Target, lasts);
                *stay = stay.clone().gives_while(While::HexesBelow(2), gives);
            }
            ("Wurm Bile", "other") => {
                const ANY: [Condition; 10] = [
                    Condition::Bleeding,
                    Condition::Blind,
                    Condition::Burning,
                    Condition::CrackedArmor,
                    Condition::Crippled,
                    Condition::Dazed,
                    Condition::DeepWound,
                    Condition::Disease,
                    Condition::Poison,
                    Condition::Weakness,
                ];
                let time = self.lasts(effect)?;
                let deeds = ANY.map(|condition| {
                    let stay = Stay::condition(condition, time);
                    Deed::new(Does::Leaves(stay), To::Holder)
                });
                let lasts = self.lasts(self.other("damage")?)?;
                let deed = Deed::new(Does::OneOf(deeds.into()), To::Holder);
                self.does_when(To::Target, lasts, When::Ends, deed);
            }
            ("Glyph of Energy" | "Glyph of Swiftness" | "Glyph of Sacrifice", _) => {
                return self.of_glyph(name, effect);
            }
            ("Jaundiced Gaze", "other" | "cheaper_skills") => {
                if what == "other" {
                    let enchantments = Which::Kind(SkillKind::Enchantment);
                    let sooner = Duration::from_secs(points?.into());
                    let cheaper = self.points(self.other("cheaper_skills")?)?;
                    let stay = Stay::new(lasts)
                        .gives(Gives::CastSooner(enchantments, sooner))
                        .gives(Gives::Cheaper(enchantments, cheaper as i32))
                        .counted(1, When::Uses(enchantments));
                    self.does_now_if(Does::Leaves(stay), To::Own, OnlyIf::Removed);
                }
            }
            ("Deadly Haste", "faster_casting") => {
                self.gives_to(To::Own, lasts, Gives::FasterCast(Which::HalfRange, points?));
            }
            ("Deadly Haste", "faster_recharge") => {
                let gives = Gives::FasterRecharge(Which::HalfRange, points?);
                self.gives_to(To::Own, lasts, gives);
            }
            ("Renewing Memories", _) => {
                let stay = self.stay(To::Own, lasts);
                for kind in [SkillKind::Weapon, SkillKind::Item] {
                    let gives = Gives::CheaperPercent(Which::Kind(kind), points? as i32);
                    let holds = While::Has(SkillKind::Item);
                    *stay = stay.clone().gives_while(holds, gives);
                }
            }
            ("Anguished Was Lingwah", "recharge_skills") => {
                let deed = Deed::new(Does::Recharge(ritualist_hexes, 100), To::Own);
                self.does_when(To::Own, self.own_time(), When::Ends, deed);
            }
            ("Mighty Was Vorizun", "max_energy") => {
                self.gives_to(To::Own, lasts, Gives::Energy(points? as i32));
            }
            ("Defiant Was Xinrae", "damage_limit") => {
                self.gives_to(To::Own, lasts, Gives::Limit(points?));
            }
            // https://wiki.guildwars.com/wiki/Over_the_Limit: a point each second
            ("Over the Limit", "cost") => {
                let deed = Deed::new(Does::Overcast(1), To::Own);
                self.does_when(To::Own, lasts, When::EachSecond, deed);
            }
            ("Energy Boon", "max_health") => {
                let to = match effect.to.as_deref() {
                    Some("self") => To::Own,
                    _ => To::Target,
                };
                self.gives_to(to, lasts, Gives::HealthForEnergy(points?));
            }
            ("Energy Boon", "energy_gain") if effect.only_if.is_some() => {
                // Its own attribute is Energy Storage
                self.does_now(Does::GainEnergy(self.rank / 2), To::Own);
            }
            ("Energy Boon", "energy_gain") if effect.to.as_deref() == Some("allies") => {
                let does = Does::GainEnergy(points?);
                self.does_now_if(does, To::Target, OnlyIf::OtherTarget);
            }
            ("Mystic Sandstorm", "other") => {
                let mut longer = Vec::new();
                for effect in self.skill.does.iter().filter(|it| it.what == "damage") {
                    let kind = effect.damage.as_deref().map(damage_kind);
                    let deed = Deed::new(
                        Does::Damage(self.points(effect)?, kind),
                        foes_around(NEARBY, true),
                    );
                    let deed = match effect.against.is_empty() {
                        true => deed,
                        false => deed.against([Against::Attacking]),
                    };
                    let seconds = self.lasts(effect)?.as_secs();
                    let enchanted = OnlyIf::Own(While::Enchanted(1));
                    longer.extend(
                        (seconds + 1..=2 * seconds)
                            .map(|second| after(second, deed.clone()).only_if(enchanted)),
                    );
                }
                self.deeds.extend(longer);
            }
            ("Kirin's Wrath", "damage") => {
                let kind = effect.damage.as_deref().map(damage_kind);
                let deed = Deed::new(Does::Damage(points?, kind), foes_around(ADJACENT, true));
                let seconds = self.lasts(effect)?.as_secs();
                self.deeds
                    .extend((1..=seconds).map(|second| after(second, deed.clone())));
            }
            // The wiki shows how long that is with the other bonus already counted
            ("Mantra of Recovery", "other") => {}
            _ => return None,
        }
        Some(())
    }

    fn range_of_both(&self, name: &str) -> f32 {
        match name {
            "Gust" => ADJACENT,
            "Stone Sheath" => range::exact::NEARBY_OF_SOME,
            _ => NEARBY,
        }
    }

    /// Something around whoever uses the skill, or around the ally that it is used on, but not twice around the same one.
    fn around_both(&mut self, does: Does, range: f32, is_at_ally: bool) {
        if is_at_ally {
            self.does_now_if(does, foes_around(range, false), OnlyIf::OtherTarget);
        } else {
            self.does_now(does, foes_near(range));
        }
    }

    fn of_glyph(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let points = self.points(effect);
        let lasts = self.while_of(effect);
        let of_spells = When::Uses(Which::Spells);
        match (name, effect.what.as_str()) {
            ("Glyph of Energy", "cheaper_skills") => {
                let gives = Gives::Cheaper(Which::Spells, points? as i32);
                let times = self.times(effect)?;
                self.gives_to(To::Own, lasts, gives);
                self.holds_back(To::Own, lasts, times, of_spells);
            }
            ("Glyph of Energy", "other") => {
                self.gives_to(To::Own, lasts, Gives::NoOvercast(Which::Spells));
            }
            ("Glyph of Energy", _) => {
                for gives in self.more_gives(effect)? {
                    self.gives_to(To::Own, lasts, gives);
                }
            }
            ("Glyph of Swiftness", "faster_recharge") => {
                let gives = Gives::FasterRecharge(Which::Spells, points?);
                self.gives_to(To::Own, lasts, gives);
            }
            ("Glyph of Swiftness", _) => {
                if effect.text.as_deref() == Some(FASTER_SPELLS) {
                    self.gives_to(To::Own, lasts, Gives::SpellShotsFaster(200));
                } else if let Some(times) = points {
                    self.holds_back(To::Own, lasts, times, of_spells);
                }
            }
            ("Glyph of Sacrifice", "other") => {
                self.gives_to(To::Own, lasts, Gives::FasterCast(Which::Spells, 100));
                let half_a_minute = Duration::from_secs(30);
                let gives = Gives::RechargeLonger(Which::Spells, half_a_minute);
                self.gives_to(To::Own, lasts, gives);
                self.holds_back(To::Own, lasts, 1, When::Uses(Which::AllButThis));
            }
            _ => {}
        }
        Some(())
    }

    fn last_healers(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let only_if = effect.only_if.as_deref();
        let points = self.points(effect);
        let lasts = self.while_of(effect);
        match (name, what) {
            // It costs no health then, see `read`
            ("Spirit Light", "other") => {}
            ("Ghostmirror Light", "heal") if effect.to.as_deref() == Some("allies") => {
                self.does_now(Does::Heal(points?), To::Target);
            }
            ("Abaddon's Favor", _) => {
                let (does, to) = match what {
                    "heal" => (Does::Heal(points?), To::Target),
                    _ => (Does::LoseHealth(points?), foes_around(AREA, false)),
                };
                self.does_now_if(does, to, OnlyIf::TargetHas(ABADDONS_CHOSEN));
            }
            ("Signet of Return", "resurrect") => {
                let does = Does::ReviveByAllies {
                    health: points?,
                    energy: self.points(self.other("other")?)?,
                };
                self.does_now(does, To::Target);
            }
            ("Signet of Return", _) => {}
            ("Smiter's Boon", _) => {
                let deed = Deed::new(Does::Heal(points?), To::Target);
                let when = When::UsesOnAlly(Which::SpellsOf(SMITING));
                self.does_when(To::Own, lasts, when, deed);
            }
            ("Angelic Bond", "immune") => {}
            ("Angelic Bond", "heal") => {
                self.gives_to(To::Party(EARSHOT), lasts, Gives::Survives(points?));
            }
            ("Angelic Bond", _) => {}
            ("Life Barrier", "ends") => {
                let deed = Deed::new(Does::EndThis, To::Holder);
                let deed = deed.only_if(OnlyIf::HealthBelow(50));
                self.does_when(To::Target, UNTIL_REMOVED, When::Hurt, deed);
            }
            ("Rebirth", "shadow_step") => {
                self.does_now(Does::Come, To::Target);
            }
            ("Unyielding Aura", "other") => {
                for of in [
                    "Healing Prayers",
                    "Protection Prayers",
                    SMITING,
                    "Divine Favor",
                ] {
                    let gives = Gives::HealsMore(of, points? as i32);
                    self.gives_to(To::Own, UNTIL_REMOVED, gives);
                }
            }
            ("Unyielding Aura", "resurrect") => {
                let back = Does::ReviveOneHere {
                    health: 100,
                    energy: 100,
                };
                let deed = Deed::new(back, To::Own);
                self.does_when(To::Own, UNTIL_REMOVED, When::Ends, deed);
            }
            ("Unyielding Aura", _) => {}
            ("Lively Was Naomei", "resurrect") => {
                let does = Does::Revive {
                    health: points,
                    energy: 0,
                };
                let to = To::Dead(AREA);
                self.does_when(To::Own, self.own_time(), When::Ends, Deed::new(does, to));
            }
            ("Healing Ring", "heal") => {
                for to in [To::AlliesAround(ADJACENT), foes_near(ADJACENT)] {
                    self.does_now(Does::Heal(points?), to);
                }
            }
            ("Song of Concentration", "immune") => {
                let to = To::Party(EARSHOT);
                self.gives_to(to, lasts, Gives::Immune(Immune::Interrupt));
                self.holds_back(to, lasts, 1, When::UsesSkill);
            }
            ("Can't Touch This!", _) => {
                let (to, times) = (To::Party(EARSHOT), self.times(effect)?);
                self.gives_to(to, lasts, Gives::TouchFails);
                self.holds_back(to, lasts, times, When::Untouched);
            }
            ("They're on Fire!", _) => {
                let gives = Gives::LessDamageFrom(Condition::Burning, points?);
                self.gives_to(To::Party(EARSHOT), lasts, gives);
            }
            ("Protector's Defense", "ends") => {
                let deed = Deed::new(Does::EndThis, To::Party(range::exact::PARTY));
                let deed = deed.only_if(OnlyIf::Own(While::Moving));
                self.does_when(To::Own, self.own_time(), When::EachSecond, deed);
            }
            ("Balthazar's Spirit", "adrenaline_gain") => {
                let deed = Deed::new(Does::GainAdrenalinePoints(points?), To::Holder);
                self.does_when(To::Target, UNTIL_REMOVED, When::Struck, deed);
            }
            ("Aura of Displacement" | "Shadow Meld", "shadow_step")
                if only_if == Some("back to where you started") =>
            {
                let deed = Deed::new(Does::StepBack, To::Own);
                self.does_when(To::Own, UNTIL_REMOVED, When::Ends, deed);
            }
            _ => return None,
        }
        Some(())
    }

    fn last_fighters(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let points = self.points(effect);
        let lasts = self.while_of(effect);
        let two_seconds = Does::KnockDown(Duration::from_secs(2));
        match (name, what) {
            // The simulation lets those who have it start with it, see `Fighter::shell`
            ("Turtle Shell", _) => {}
            ("None Shall Pass!", "other") => {
                let second = Duration::from_secs(1);
                let deed = Deed::new(Does::RechargeBy(Which::This, second), To::Own);
                let each = Each::Points(points?);
                self.deeds
                    .push(deed.for_each(each, Per::KnockedDown, Some(25)));
            }
            ("Rage of the Ntouka", "other") => {
                let three = Duration::from_secs(3);
                self.gives_to(To::Own, lasts, Gives::RechargeLonger(Which::Adrenal, three));
            }
            ("Way of the Empty Palm", _) => {
                for which in off_hand_and_dual() {
                    let gives = match what {
                        "cheaper_skills" => Gives::CheaperPercent(which, points? as i32),
                        _ => Gives::FasterRecharge(which, points?),
                    };
                    self.gives_to(To::Own, lasts, gives);
                }
            }
            ("Mark of Instability", "knock_down") => {
                // Only for the attack of whoever has put it there
                let dual = When::HitByMaker(Which::Combo(3));
                self.does_when(To::Target, lasts, dual, Deed::new(two_seconds, To::Holder));
                self.holds_back(To::Target, lasts, 1, dual);
            }
            ("Dodge", "block") => {
                self.gives_to(To::Own, lasts, Gives::BlockShots(points?));
            }
            ("Expert Focus", "more_attack_damage") => {
                let which = Which::KindOfAttribute(SkillKind::Attack, "Marksmanship");
                self.gives_to(
                    To::Own,
                    lasts,
                    Gives::StrikeHarderWith(which, points? as i32),
                );
            }
            ("Grapple", "cost") => {
                self.does_now(Does::RemoveKind(SkillKind::Stance, ALL), To::Own);
            }
            // https://wiki.guildwars.com/wiki/Grenth%27s_Aura: "you deal less damage", with whatever
            ("Grenth's Aura", "damage_percent") => {
                self.gives_to(To::Own, lasts, Gives::DealsLess(points?));
            }
            ("Sand Shards", "damage") => {
                let kind = effect.damage.as_deref().map(damage_kind);
                let deed = Deed::new(Does::Damage(points?, kind), foes_around(ADJACENT, false));
                let times = self.times(effect)?;
                self.does_when(To::Own, lasts, When::Hits, deed);
                self.holds_back(To::Own, lasts, times, When::Hits);
            }
            ("Smoke Powder Defense", "condition") => {
                let does = self.condition_of(effect, Condition::Blind)?;
                let deed = Deed::new(does, around_holder(ADJACENT, false));
                self.does_when(To::Own, self.own_time(), When::Hurt, deed);
            }
            ("Smoke Powder Defense", "ends") => {
                self.holds_back(To::Own, self.own_time(), 1, When::Hurt);
            }
            ("Sundering Weapon", "condition") => {
                let does = self.condition_of(effect, Condition::CrackedArmor)?;
                let deed = Deed::new(does, To::Target);
                let mut others = self.skill.does.iter();
                let lasts = others.find(|it| it.what == "armor_penetration")?;
                let lasts = self.lasts(lasts)?;
                self.does_when(To::Target, lasts, When::Hits, deed);
            }
            _ => return None,
        }
        Some(())
    }
}
