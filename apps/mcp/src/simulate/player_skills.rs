//! Skills that no foe has, only players and heroes, by their names like in [`super::rare_effects`].

use std::time::Duration;

use gw_core::{Profession, range};
use gw_record::world::Effect;
use gw_sim::fight::{
    Against, Attributes, Condition, DamageKind, Deed, Does, Each, Gives, Immune, OnlyIf, Per,
    SkillKind, Stay, To, When, Which, While, ZoneFor,
};

use super::bonuses::ENERGY_STORAGE;
use super::effects::{Reader, UNTIL_REMOVED};
use super::last_effects::{foes_around, foes_near};
use super::minions::{self, Kind};

const ALL: u32 = u32::MAX;
const ADJACENT: f32 = range::exact::ADJACENT;
const NEARBY: f32 = range::exact::NEARBY;
const AREA: f32 = range::exact::AREA;
const EARSHOT: f32 = range::exact::EARSHOT;
const PARTY: f32 = range::exact::PARTY;
const ILLUSION: &str = "Illusion Magic";
/// One of each profession.
// https://wiki.guildwars.com/wiki/Primary_attribute
const PRIMARY: &[&str] = &[
    "Strength",
    "Expertise",
    "Divine Favor",
    "Soul Reaping",
    "Fast Casting",
    "Energy Storage",
    "Critical Strikes",
    "Spawning Power",
    "Leadership",
    "Mysticism",
];

const fn dervish_enchantments() -> Which {
    Which::KindOf(SkillKind::Enchantment, Profession::Dervish)
}

/// It costs so much to keep something up that somebody cannot always pay.
fn pays(points: u32) -> [Deed; 2] {
    let is_empty = OnlyIf::Own(While::EnergyBelow(points));
    [
        Deed::new(Does::EndThis, To::Holder).only_if(is_empty),
        Deed::new(Does::LoseEnergy(points), To::Own),
    ]
}

impl Reader<'_> {
    /// `None` leaves it to the rest, which may know it.
    pub fn of_players(&mut self, name: &str, effect: &Effect) -> Option<()> {
        self.copiers(name, effect)
            .or_else(|| self.steppers(name, effect))
            .or_else(|| self.player_mesmers(name, effect))
            .or_else(|| self.player_necromancers(name, effect))
            .or_else(|| self.player_elementalists(name, effect))
            .or_else(|| self.player_monks(name, effect))
            .or_else(|| self.player_dervishes(name, effect))
            .or_else(|| self.player_ritualists(name, effect))
            .or_else(|| self.player_fighters(name, effect))
            .or_else(|| self.player_shouts(name, effect))
            .or_else(|| self.of_asura(name, effect))
            .or_else(|| self.of_dwarves(name, effect))
            .or_else(|| self.of_vanguard(name, effect))
            .or_else(|| self.of_other_titles(name, effect))
    }

    /// Skills that become others for a while.
    fn copiers(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let lasts = self.while_of(effect);
        match (name, effect.what.as_str()) {
            ("Arcane Thievery" | "Arcane Larceny" | "Smooth Criminal", "copy_skill") => {
                self.does_now(Does::StealSpell(lasts), To::Target);
            }
            // Said with the copy
            ("Arcane Thievery" | "Arcane Larceny" | "Smooth Criminal", "disable") => {}
            ("Arcane Mimicry", _) => {
                self.does_now(Does::CopyElite(lasts), To::Target);
            }
            (
                "Inspired Enchantment" | "Inspired Hex" | "Revealed Enchantment" | "Revealed Hex",
                "copy_skill",
            ) => {
                self.does_now_if(Does::CopyRemoved(lasts), To::Own, OnlyIf::Removed);
            }
            ("Mirrored Stance", _) => {
                let shares = Deed::new(Does::ShareStance, To::Target);
                let stance = When::Did(Which::Kind(SkillKind::Stance));
                self.does_when(To::Target, lasts, stance, shares);
            }
            _ => return None,
        }
        Some(())
    }

    /// Skills of assassins that go somewhere at once and back again, and others of theirs.
    fn steppers(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let lasts = self.while_of(effect);
        let is_at_end = effect.on.as_deref() == Some("end");
        let back = Deed::new(Does::StepBack, To::Own);
        match (name, what) {
            ("Shadow Fang", "shadow_step") if !is_at_end => {
                self.does_now(Does::StepToTarget, To::Own);
            }
            ("Shadow Fang", _) => {
                let lasts = self.lasts(self.other("other")?)?;
                match what {
                    "shadow_step" => self.does_when(To::Target, lasts, When::Ends, back),
                    "condition" => {
                        let wound = self.condition_of(effect, Condition::DeepWound)?;
                        let deed = Deed::new(wound, To::Holder);
                        self.does_when(To::Target, lasts, When::Ends, deed);
                    }
                    _ => {}
                }
            }
            ("Shadow of Haste", "shadow_step") => {
                self.does_now(Does::NotePlace, To::Own);
                self.does_when(To::Own, self.own_time(), When::Ends, back);
            }
            ("Shadow Walk", "shadow_step") if is_at_end => {
                self.does_when(To::Own, lasts, When::Ends, back);
            }
            ("Shadow Walk", "shadow_step") | ("Ebon Escape", "shadow_step") => {
                self.does_now(Does::StepToTarget, To::Own);
            }
            ("Shadow Walk", "disable") => {
                let kinds: &[_] = match effect.only_if.as_deref()? {
                    "your attack skills" => &[SkillKind::Attack],
                    _ => &[SkillKind::Stance, SkillKind::Enchantment],
                };
                for kind in kinds {
                    self.does_now(Does::Disable(Which::Kind(*kind), lasts), To::Own);
                }
            }
            ("Recall", _) => {
                let does = match what {
                    "disable" => Does::Disable(Which::All, self.lasts(effect)?),
                    _ => Does::StepToTarget,
                };
                let deed = Deed::new(does, To::Own);
                self.does_when(To::Target, UNTIL_REMOVED, When::Ends, deed);
            }
            ("Signet of Twilight", _) => {
                let removes = Does::RemoveKind(SkillKind::Enchantment, 0);
                let deed = Deed::new(removes, To::Target);
                let deed = deed.for_each(Each::Points(1), Per::HexOn, None);
                self.deeds.push(deed);
            }
            ("Expose Defenses" | "Asuran Scan", "unblockable") => {
                let never_misses = name == "Asuran Scan";
                self.gives_to(To::Target, lasts, Gives::SureHitByMaker { never_misses });
            }
            ("Way of the Lotus", _) => {
                let gains = Deed::new(Does::GainEnergy(self.points(effect)?), To::Own);
                let dual = When::HitsWith(Which::Combo(3));
                self.does_when(To::Own, lasts, dual, gains);
                self.holds_back(To::Own, lasts, 1, dual);
            }
            ("Critical Agility", "other") => {
                let lasts = self.own_time();
                let anew = Deed::new(Does::Renew(lasts), To::Own);
                self.does_when(To::Own, lasts, When::HitsCritically, anew);
            }
            _ => return None,
        }
        Some(())
    }

    fn player_mesmers(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let points = self.points(effect);
        let lasts = self.while_of(effect);
        match (name, what) {
            ("Price of Pride", "energy_loss") => {
                let elite = When::Uses(Which::Elite);
                let loses = Deed::new(Does::LoseEnergy(points?), To::Holder);
                self.does_when(To::Target, lasts, elite, loses);
                self.holds_back(To::Target, lasts, 1, elite);
            }
            ("Symbolic Celerity", _) => {
                let signets = Which::Kind(SkillKind::Signet);
                self.gives_to(To::Own, lasts, Gives::GoesBy(signets, "Fast Casting"));
            }
            ("Signet of Illusions", _) => {
                let others = Which::SpellsNotOf(ILLUSION);
                let times = self.number(&effect.times)? as u32;
                self.gives_to(To::Own, UNTIL_REMOVED, Gives::GoesBy(others, ILLUSION));
                self.holds_back(To::Own, UNTIL_REMOVED, times, When::Uses(others));
            }
            ("Calculated Risk", "damage") => {
                let gives = Gives::HitsItself {
                    percent: self.number(&effect.chance)? as u32,
                    most: points?,
                };
                self.gives_to(To::Target, lasts, gives);
            }
            ("Mantra of Resolve", "cost") => {
                for deed in pays(points?) {
                    self.does_when(To::Own, lasts, When::KeepsCasting, deed);
                }
            }
            // Said with the price
            ("Mantra of Resolve", "ends") => {}
            ("Cry of Pain", "damage" | "health_regeneration") => {
                let does = match what {
                    "damage" => Does::Damage(points?, None),
                    _ => Does::Leaves(Stay::new(lasts).gives(Gives::HealthPips(-(points? as f32)))),
                };
                let hexed = OnlyIf::HexOfProfession(Profession::Mesmer);
                self.does_now_if(does, foes_around(AREA, true), hexed);
            }
            ("Shatter Storm", "remove_enchantment") => {
                self.does_now(Does::RemoveKind(SkillKind::Enchantment, ALL), To::Target);
            }
            ("Shatter Storm", _) => {
                let disables = Does::Disable(Which::This, Duration::from_secs(1));
                let deed = Deed::new(disables, To::Own);
                let deed = deed.for_each(Each::Points(7), Per::Removed, None);
                self.deeds.push(deed);
            }
            _ => return None,
        }
        Some(())
    }

    fn player_necromancers(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let points = self.points(effect);
        let lasts = self.while_of(effect);
        match (name, what) {
            ("Signet of Corruption", "energy_gain") => {
                let deed = Deed::new(Does::GainEnergy(0), To::Own);
                let per = Per::SufferingAtTarget(NEARBY as u32);
                self.deeds.push(deed.for_each(Each::Points(2), per, points));
            }
            ("Awaken the Blood", "cost") => {
                self.gives_to(To::Own, lasts, Gives::MoreSacrifice(50));
            }
            ("Order of the Vampire", _) => {
                let others = Which::KindOf(SkillKind::Enchantment, Profession::Necromancer);
                let steals = [
                    Deed::new(Does::LoseHealth(points?), To::Target),
                    Deed::new(Does::GainHealth(points?), To::Holder),
                ];
                for deed in steals {
                    let deed = deed.only_if(OnlyIf::HolderHasNoOther(others));
                    self.does_when(To::Party(PARTY), lasts, When::HitsPhysically, deed);
                }
            }
            ("Atrophy", _) => {
                let none = Gives::SetRanks(Attributes::These(PRIMARY), 0);
                self.gives_to(To::Target, lasts, none);
            }
            ("Cacophony", _) => {
                let hurts = Deed::new(Does::Damage(points?, None), To::Holder);
                let shout = When::Uses(Which::Kind(SkillKind::Shout));
                self.does_when(To::Target, lasts, shout, hurts);
            }
            ("Shivers of Dread", "interrupt") => {
                let price = self.points(self.other("cost")?)?;
                let cold = When::HurtBy(DamageKind::Cold);
                let casts = |deed: Deed| deed.against([Against::Casting]);
                let is_empty = While::EnergyBelow(price);
                let ends = Deed::new(Does::EndThis, To::Holder).only_if(OnlyIf::Own(is_empty));
                let stops = Deed::new(Does::Interrupt { only_spells: false }, To::Holder);
                let pays = Deed::new(Does::LoseEnergy(price), To::Own);
                let deeds = [
                    casts(ends),
                    casts(stops.only_if(OnlyIf::OwnNot(is_empty))),
                    pays.only_if(OnlyIf::Interrupted),
                ];
                for deed in deeds {
                    self.does_when(To::Target, lasts, cold, deed);
                }
            }
            // Said with the interruption
            ("Shivers of Dread", _) => {}
            ("Well of Ruin", "condition") => {
                let cracks = self.condition_of(effect, Condition::CrackedArmor)?;
                let lasts = self.other_time("creates a well that lasts this long")?;
                let deed = Deed::new(cracks, To::Holder);
                let stay = self.in_zone(ZoneFor::Foes, lasts);
                *stay = stay.clone().on(When::HurtBy(DamageKind::Physical), deed);
            }
            ("Well of Ruin", "other") => {}
            // See SimSkill::without_corpse
            ("Well of Ruin", "cost") => {}
            ("Feast for the Dead", "cost") => {
                self.does_now(Does::Destroy, To::NearestMinion);
            }
            ("Star Servant", "summon") => {
                let level = self.number(&effect.level)? as u32;
                let mut stay = Stay::new(UNTIL_REMOVED);
                for (what, does) in [
                    ("heal", Does::Heal as fn(u32) -> Does),
                    ("energy_gain", Does::GainEnergy),
                ] {
                    let points = self.points(self.other(what)?)?;
                    let deed = Deed::new(does(points), To::Party(PARTY));
                    stay = stay.on(When::Hits, deed);
                }
                let horror = minions::minion(Kind::BoneHorror, level, self.death_magic);
                self.does_now(Does::Spawn(horror.stays(stay)), To::Own);
            }
            // Said with the horror
            ("Star Servant", _) => {}
            _ => return None,
        }
        Some(())
    }

    fn player_elementalists(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let points = self.points(effect);
        let lasts = self.while_of(effect);
        let casts = When::Uses(Which::Spells);
        match (name, what) {
            ("Storm Djinn's Haste", "cost") => {
                let loses = Deed::new(Does::LoseEnergy(1), To::Own);
                let loses = loses.only_if(OnlyIf::Own(While::Moving));
                self.does_when(To::Own, lasts, When::EachSecond, loses);
            }
            ("Elemental Lord", "energy_gain") => {
                let gains = points? * (self.rank_of)(ENERGY_STORAGE) / 10;
                let deed = Deed::new(Does::GainEnergy(gains), To::Own);
                self.does_when(To::Own, lasts, casts, deed);
            }
            ("Elemental Lord", "heal") => {
                let heals = Deed::new(Does::Heal(0), To::Own);
                let heals = heals.for_each(Each::Percent(points?), Per::Cost, None);
                self.does_when(To::Own, lasts, casts, heals);
            }
            ("Kinetic Armor", "other") => {
                let anew = Deed::new(Does::Renew(lasts), To::Own);
                self.does_when(To::Own, lasts, casts, anew);
            }
            ("Stone Striker", _) => {
                self.gives_to(To::Own, lasts, Gives::AllDamageAs(DamageKind::Earth));
            }
            ("Energy Blast", "damage") if effect.only_if.is_some() => {
                let deed = Deed::new(Does::Damage(0, None), To::Target);
                let deed = deed.for_each(Each::Points(points?), Per::OwnEnergy, Some(130));
                self.deeds.push(deed);
            }
            ("Intensity", _) => {
                let hurts = Deed::new(Does::Damage(0, None), foes_around(AREA, false));
                let hurts = hurts.for_each(Each::Percent(points?), Per::DamageDealt, None);
                self.does_when(To::Own, lasts, When::DealsElement, hurts);
                self.holds_back(To::Own, lasts, 1, When::DealsElement);
            }
            ("Glowing Ice", "energy_gain") => {
                let hexed = OnlyIf::HexOf("Water Magic");
                self.does_now_if(Does::GainEnergy(points?), To::Own, hexed);
            }
            ("Swirling Aura", _) => {
                let gives = match what {
                    "block" => Gives::BlockShots(points?),
                    _ => Gives::HealthPips(points? as f32),
                };
                match effect.to.as_deref() {
                    Some("self") => self.gives_if(To::Own, lasts, gives, OnlyIf::Always),
                    _ => self.gives_if(To::Others(EARSHOT), lasts, gives, OnlyIf::Overcast),
                }
            }
            ("Glyph of Essence", "faster_casting") => {
                self.gives_to(To::Own, lasts, Gives::FasterCast(Which::Spells, 100));
                let loses = Deed::new(Does::LoseEnergy(ALL), To::Own);
                self.does_when(To::Own, lasts, casts, loses);
                self.holds_back(To::Own, lasts, 1, casts);
            }
            // Said with the spell
            ("Glyph of Essence", _) => {}
            _ => return None,
        }
        Some(())
    }

    fn player_monks(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let points = self.points(effect);
        let lasts = self.while_of(effect);
        match (name, effect.what.as_str()) {
            ("Healer's Covenant", "other") => {
                let less = Gives::HealsMore("Healing Prayers", -20);
                self.gives_to(To::Own, UNTIL_REMOVED, less);
            }
            ("Defender's Zeal", _) => {
                let gains = Deed::new(Does::GainEnergy(points?), To::Own);
                self.does_when(To::Target, lasts, When::Hits, gains);
            }
            ("Scourge Enchantment", _) => {
                let hurts = Does::Damage(points?, Some(DamageKind::Holy));
                let deed = Deed::new(hurts, To::Target);
                self.does_when(To::Target, lasts, When::GetsEnchantment, deed);
            }
            ("Seed of Life", _) => {
                let deed = Deed::new(Does::Heal(points?), To::Party(PARTY));
                self.does_when(To::Target, lasts, When::Hurt, deed);
            }
            ("Star Shine", what) => {
                let does = match what {
                    // To the most that each has
                    "heal" => Does::Heal(100_000),
                    "remove_condition" => Does::RemoveConditions,
                    "remove_hex" => Does::RemoveKind(SkillKind::Hex, ALL),
                    // See effects::needs_morale
                    _ => return Some(()),
                };
                self.does_now(does, To::Party(PARTY));
            }
            _ => return None,
        }
        Some(())
    }

    fn player_dervishes(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let points = self.points(effect);
        let lasts = self.while_of(effect);
        match (name, what) {
            ("Eremite's Zeal", _) => {
                let deed = Deed::new(Does::GainEnergy(0), To::Own);
                let per = Per::FoeAround(EARSHOT as u32);
                let deed = deed.for_each(Each::Points(points?), per, Some(8));
                match effect.on.as_deref() {
                    Some(_) => {
                        // The time is only in the numbers of the game
                        let seconds = self.numbers_of_game()?.duration.0;
                        let lasts = Duration::from_secs(seconds.into());
                        self.does_when(To::Own, lasts, When::Ends, deed);
                    }
                    None => self.deeds.push(deed),
                }
            }
            ("Extend Enchantments", _) => {
                let longer = Gives::Longer(dervish_enchantments(), points? as i32);
                self.gives_to(To::Own, lasts, longer);
                let once = When::Did(dervish_enchantments());
                self.holds_back(To::Own, lasts, 1, once);
            }
            ("Imbue Health", _) => {
                let deed = Deed::new(Does::Heal(0), To::Target);
                let deed = deed.for_each(Each::Percent(points?), Per::OwnHealth, Some(300));
                self.deeds.push(deed);
            }
            ("Meditation", "energy_gain") => {
                let gains = Deed::new(Does::GainEnergy(points?), To::Own);
                self.does_when(To::Own, lasts, When::EnchantmentEnds, gains);
            }
            ("Watchful Intervention", _) => {
                let heals = Deed::new(Does::Heal(points?), To::Holder);
                self.does_when(To::Target, lasts, When::BelowQuarter, heals);
                self.holds_back(To::Target, lasts, 1, When::BelowQuarter);
            }
            ("Farmer's Scythe", "recharge_skills") => {
                let ready = Does::Recharge(Which::This, 100);
                self.does_now_if(ready, To::Own, OnlyIf::StruckSeveral);
            }
            ("Eternal Aura", "max_health") => {
                self.gives_to(To::Own, UNTIL_REMOVED, Gives::Health(points? as i32));
            }
            ("Eternal Aura", "resurrect") => {
                let part = |what| self.points(self.other(what)?);
                let back = Does::Revive {
                    health: Some(part("heal")?),
                    energy: part("energy_gain")?,
                };
                // Its end by the death of its user brings back that one too, a moment later
                let own = Does::Later(
                    Duration::from_secs(1),
                    vec![Deed::new(back.clone(), To::Target)],
                );
                let others = Deed::new(back, To::Dead(AREA));
                self.does_when(To::Own, UNTIL_REMOVED, When::Ends, others);
                let own = Deed::new(own, To::Holder);
                self.does_when(To::Own, UNTIL_REMOVED, When::Dies, own);
            }
            // Said with the resurrection
            ("Eternal Aura", _) => {}
            // See SimSkill::faster_while
            ("Natural Healing", "faster_casting") => {}
            ("Enchanted Haste", "remove_condition") => {
                let cures = Deed::new(Does::RemoveCondition(1, None), To::Own);
                self.does_when(To::Own, self.own_time(), When::EndsEarly, cures);
            }
            _ => return None,
        }
        Some(())
    }

    fn player_ritualists(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let points = self.points(effect);
        let lasts = self.while_of(effect);
        match (name, what) {
            // See SimSkill::spared_by_spirit
            ("Offering of Spirit", "other") => {}
            ("Ghostly Weapon", _) => {
                self.gives_to(To::Target, lasts, Gives::Unblockable);
                self.holds_back(To::Target, lasts, 1, When::Strikes);
            }
            ("Resilient Was Xiko", "health_regeneration") => {
                let pips = Gives::PipsForSuffering {
                    health: points? as f32,
                    energy: 0.0,
                };
                self.gives_to(To::Own, lasts, pips);
            }
            ("Spiritleech Aura", "more_attack_damage") => {
                self.gives_to(To::Spirits(EARSHOT), lasts, Gives::DealsLess(points?));
            }
            ("Spiritleech Aura", _) => {
                let steals = [
                    Deed::new(Does::LoseHealth(points?), To::Target),
                    Deed::new(Does::GainHealth(points?), To::Holder),
                ];
                for deed in steals {
                    self.does_when(To::Spirits(EARSHOT), lasts, When::Hits, deed);
                }
            }
            ("Xinrae's Weapon", "damage_limit") => {
                self.gives_to(To::Target, lasts, Gives::Limit(points?));
                self.holds_back(To::Target, lasts, 1, When::Hurt);
            }
            ("Xinrae's Weapon", _) => {
                let steals = [
                    Deed::new(Does::LoseHealth(points?), To::Target),
                    Deed::new(Does::GainHealth(points?), To::Holder),
                ];
                for deed in steals {
                    self.does_when(To::Target, lasts, When::Hurt, deed);
                }
            }
            ("Doom", _) => {
                let kind = Some(DamageKind::Lightning);
                let deed = Deed::new(Does::Damage(0, kind), To::Target);
                let rituals = Per::Recharging(Which::Kind(SkillKind::Ritual));
                self.deeds
                    .push(deed.for_each(Each::Points(points?), rituals, Some(135)));
            }
            ("Energetic Was Lee Sa", "energy_gain") => {
                let gains = Deed::new(Does::GainEnergy(points?), To::Own);
                let lasts = self.own_time();
                self.does_when(To::Own, lasts, When::Dropped, gains);
            }
            // The other numbers added up
            ("Energetic Was Lee Sa", "other") => {}
            ("Feast of Souls", "heal") => {
                let deed = Deed::new(Does::Heal(0), To::Party(PARTY));
                let spirits = Per::SpiritAround(NEARBY as u32);
                self.deeds
                    .push(deed.for_each(Each::Points(points?), spirits, None));
            }
            ("Feast of Souls", _) => {
                self.does_now(Does::Destroy, To::AllySpirits(NEARBY));
            }
            ("Spirit to Flesh", "heal") => {
                self.does_now(Does::Heal(points?), To::AlliesAround(NEARBY));
            }
            ("Spirit to Flesh", _) => {
                self.does_now(Does::Destroy, To::Target);
            }
            ("Weapon of Renewal", _) => {
                let gains = Deed::new(Does::GainEnergy(points?), To::Holder);
                self.does_when(To::Target, lasts, When::HitsWithSkill, gains);
                self.holds_back(To::Target, lasts, 1, When::HitsWithSkill);
            }
            ("Celestial Summoning", "damage") => {
                let most = Some(self.number(&effect.times)? as usize);
                // "Its range is less than the aggro bubble", so it is taken for that of a spell on foes around: earshot
                let to = To::FoesNear {
                    range: EARSHOT,
                    most,
                };
                self.does_now(Does::Damage(points?, None), to);
            }
            ("Celestial Summoning", "summon") => {
                // The shield of level 5 is split between the players, and heroes get none
                // https://wiki.guildwars.com/wiki/Shield_of_Saint_Viktor
                let seconds = self.numbers_of_game()?.duration.0;
                let lasts = Duration::from_secs(seconds.into());
                self.gives_to(To::Own, lasts, Gives::Absorbs(1_280));
            }
            // Said with the summons, and in effects::needs_morale
            ("Celestial Summoning", _) => {}
            _ => return None,
        }
        Some(())
    }

    /// Warriors and rangers.
    fn player_fighters(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let points = self.points(effect);
        let lasts = self.while_of(effect);
        match (name, effect.what.as_str()) {
            ("Signet of Stamina", "max_health") => {
                self.gives_to(To::Own, UNTIL_REMOVED, Gives::Health(points? as i32));
            }
            ("Storm of Swords", "damage") if effect.only_if.is_some() => {
                let around = To::FoesAroundAllies(ADJACENT, ADJACENT);
                let hurts = Deed::new(Does::Damage(points?, None), around);
                self.does_when(To::Own, lasts, When::EachSecond, hurts);
            }
            ("Storm of Swords", _) => {
                let hurts = Deed::new(Does::Damage(points?, None), foes_near(ADJACENT));
                self.does_when(To::Own, lasts, When::EachSecond, hurts);
            }
            ("Triple Shot", "other") => {
                self.does_now(Does::Thrice, To::Target);
            }
            ("Companionship", _) => {
                let (to, only_if) = match effect.to.as_deref()? {
                    "self" => (To::Own, OnlyIf::PetHealthier),
                    _ => (To::Pet, OnlyIf::HealthierThanPet),
                };
                self.does_now_if(Does::Heal(points?), to, only_if);
            }
            ("Revive Animal", _) => {
                self.does_now(Does::RevivePet(points?), To::Party(AREA));
            }
            ("Zojun's Haste", "block") => {
                self.gives_to(To::Own, lasts, Gives::BlockShots(points?));
            }
            ("Pestilence", "other") => {
                let spreads = Deed::new(Does::SpreadToSick(AREA), To::Holder);
                let stay = Stay::new(UNTIL_REMOVED).on(When::Dies, spreads);
                self.of_its_spirit(|spirit| spirit.zone(ZoneFor::All, stay))?;
            }
            _ => return None,
        }
        Some(())
    }

    fn player_shouts(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let points = self.points(effect);
        let lasts = self.while_of(effect);
        match (name, what) {
            ("Fall Back!" | "Make Haste!", "ends") => {
                self.ends = Some((1, When::Hits));
            }
            ("Lead the Way!", _) => {
                // So many seconds for each ally
                let seconds = lasts.as_secs() as u32;
                let stay = Stay::new(Duration::from_secs(1)).gives(Gives::FasterMove(points?));
                let deed = Deed::new(Does::LeavesFor(stay), To::Target);
                let deed = deed.for_each(Each::Points(seconds), Per::AllyNear, Some(30));
                self.deeds.push(deed);
            }
            ("Let's Get 'Em!", "adrenaline_gain") => {
                let deed = Deed::new(Does::GainAdrenaline(0), To::Own);
                self.deeds
                    .push(deed.for_each(Each::Points(points?), Per::AllyNear, None));
            }
            ("Retreat!", _) => {
                let runs = Does::Leaves(Stay::new(lasts).gives(Gives::FasterMove(points?)));
                self.does_now_if(runs, To::Party(EARSHOT), OnlyIf::DeadAllyNear);
            }
            ("Save Yourselves!", _) => {
                self.gives_to(To::Others(PARTY), lasts, Gives::Armor(points? as i32));
            }
            ("Angelic Protection", _) => {
                let heals = Deed::new(Does::Heal(0), To::Holder);
                let heals = heals.for_each(Each::Points(1), Per::HurtAbove(points?), None);
                self.does_when(To::Target, lasts, When::EachSecond, heals);
            }
            ("Burning Refrain", "condition") => {
                let lasts = self.lasts(self.other("other")?)?;
                let burns = self.condition_of(effect, Condition::Burning)?;
                let deed = Deed::new(burns, To::Target).only_if(OnlyIf::HolderWeaker);
                self.does_when(To::Target, lasts, When::Hits, deed);
            }
            ("Burning Refrain" | "Hasty Refrain", "other") => {
                let anew = Deed::new(Does::Renew(lasts), To::Holder);
                self.does_when(To::Target, lasts, When::ShoutEnds, anew);
            }
            ("Enduring Harmony", _) => {
                let shouts = Which::Kind(SkillKind::Shout);
                let longer = Gives::LongerOnIt(shouts, points? as i32);
                self.gives_to(To::Target, lasts, longer);
            }
            _ => return None,
        }
        Some(())
    }

    fn of_asura(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let points = self.points(effect);
        let lasts = self.while_of(effect);
        match (name, what) {
            // One of five things each time, with the chances that the wiki has for them: 30, 20, 20, 20 and 10%
            // https://wiki.guildwars.com/wiki/Air_of_Superiority
            ("Air of Superiority", "remove_condition") => {
                let health = self.points(self.other("heal")?)?;
                let energy = self.points(self.other("energy_gain")?)?;
                let chances = [
                    (Does::RemoveConditions, 3),
                    (Does::EarnAgain, 2),
                    (Does::Heal(health), 2),
                    (Does::GainEnergy(energy), 2),
                    (Does::Recharge(Which::All, 100), 1),
                ];
                let all = chances
                    .into_iter()
                    .flat_map(|(does, times)| std::iter::repeat_n(Deed::new(does, To::Own), times));
                let one = Deed::new(Does::OneOf(all.collect()), To::Own);
                self.does_when(To::Own, lasts, When::Earns, one);
            }
            ("Air of Superiority", _) => {}
            ("Asuran Scan", "other") => {
                let eases = Deed::new(Does::WorkOff(5), To::Own);
                self.does_when(To::Target, lasts, When::Dies, eases);
            }
            ("Mental Block", "other") => {
                let anew = Deed::new(Does::Renew(lasts), To::Holder);
                self.does_when(To::Own, lasts, When::Struck, anew);
            }
            ("Pain Inverter", "damage") => {
                // The database has the damage at which the limit is reached, and the game the limit itself
                let most = self.numbers_of_game()?.bonus.0;
                let hurts = Deed::new(Does::Damage(0, None), To::Holder);
                let hurts = hurts.for_each(Each::Percent(points?), Per::DamageDealt, Some(most));
                self.does_when(To::Target, lasts, When::Deals, hurts);
            }
            // Said with the damage
            ("Pain Inverter", _) => {}
            ("Technobabble", "condition") => {
                let dazes = self.condition_of(effect, Condition::Dazed)?;
                self.does_now_if(dazes, foes_around(ADJACENT, true), OnlyIf::NoBoss);
            }
            _ => return None,
        }
        Some(())
    }

    fn of_dwarves(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let points = self.points(effect);
        let lasts = self.while_of(effect);
        match (name, what) {
            ("By Ural's Hammer!", "resurrect") => {
                let stronger = self.other("damage_percent")?;
                let dies = Deed::new(Does::Destroy, To::Holder);
                let stay = Stay::new(self.lasts(stronger)?)
                    .gives(Gives::DealsPercent(self.points(stronger)? as i32))
                    .on(When::Ends, dies);
                let back = Does::ReviveWith {
                    health: 100,
                    energy: 100,
                    stay,
                };
                self.does_now(back, To::Dead(EARSHOT));
            }
            // Said with the resurrection
            ("By Ural's Hammer!", _) => {}
            ("Drunken Master" | "Dwarven Stability" | "Feel No Pain", _) => {
                let gives = match what {
                    "faster_move" => Gives::FasterMove(points?),
                    "faster_attack" => Gives::FasterAttack(points?),
                    "max_health" => Gives::Health(points? as i32),
                    "health_regeneration" => Gives::HealthPips(points? as f32),
                    "immune" => Gives::Immune(Immune::KnockDown),
                    "longer_effects" => {
                        Gives::Longer(Which::Kind(SkillKind::Stance), points? as i32)
                    }
                    _ => return None,
                };
                let whens: &[_] = match effect.only_if.as_deref() {
                    None => &[While::Drunk, While::Sober],
                    Some("drunk when activated") => &[While::Drunk],
                    Some("not drunk") => &[While::Sober],
                    Some(_) => return None,
                };
                for when in whens {
                    self.gives_if(To::Own, lasts, gives, OnlyIf::Own(*when));
                }
            }
            ("Great Dwarf Armor", "armor") if !effect.against.is_empty() => {
                let armor = Gives::ArmorAgainstCreature("Destroyer", points? as i32);
                self.gives_to(To::Target, lasts, armor);
            }
            ("Great Dwarf Weapon", "more_attack_damage") => {
                self.gives_to(To::Target, lasts, Gives::StrikeHarder(points? as i32));
            }
            ("Great Dwarf Weapon", _) => {
                let falls = Does::KnockDown(Duration::from_secs(2));
                let chance = self.number(&effect.chance)? as u32;
                let deed = Deed::new(falls, To::Target).chance(chance);
                self.does_when(To::Target, lasts, When::Hits, deed);
            }
            // Nothing is hidden here
            ("Light of Deldrimor", "other") => {}
            _ => return None,
        }
        Some(())
    }

    fn of_vanguard(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let points = self.points(effect);
        let lasts = self.while_of(effect);
        let is_against = !effect.against.is_empty();
        match (name, what) {
            ("Ebon Battle Standard of Courage", _) => {
                let armor = match is_against {
                    true => Gives::ArmorAgainstCreature("Charr", points? as i32),
                    false => Gives::Armor(points? as i32),
                };
                let stay = self.in_zone(ZoneFor::Allies, lasts);
                *stay = stay.clone().gives(armor);
            }
            ("Ebon Battle Standard of Honor", _) => {
                let harder = match is_against {
                    true => Gives::StrikeHarderAgainst("Charr", points? as i32),
                    false => Gives::StrikeHarder(points? as i32),
                };
                let stay = self.in_zone(ZoneFor::Allies, lasts);
                *stay = stay.clone().gives(harder);
            }
            ("Ebon Battle Standard of Wisdom", _) => {
                let chance = self.number(&effect.chance)? as u32;
                let stay = self.in_zone(ZoneFor::Allies, lasts);
                *stay = stay
                    .clone()
                    .gives(Gives::HalfRecharge(Which::Spells, chance));
            }
            ("Ebon Vanguard Sniper Support", "damage") if effect.chance.is_some() => {
                let hurts = Does::Damage(points?, Some(DamageKind::Physical));
                let against = match is_against {
                    true => Against::Creature("Charr"),
                    false => Against::NoCreature("Charr"),
                };
                let deed = Deed::new(hurts, To::Target).against([against]);
                self.deeds
                    .push(deed.chance(self.number(&effect.chance)? as u32));
            }
            ("Winds", "miss") => {
                let stay = Stay::new(UNTIL_REMOVED).gives(Gives::MissShots(points?));
                self.of_its_spirit(|spirit| spirit.zone(ZoneFor::Foes, stay))?;
            }
            _ => return None,
        }
        Some(())
    }

    /// Of the Norn, the Sunspears and the Lightbringers.
    fn of_other_titles(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let points = self.points(effect);
        let lasts = self.while_of(effect);
        let demon = Against::Creature("Demon");
        match (name, what) {
            ("A Touch of Guile", "other") => {
                let stay = Stay::new(lasts).gives(Gives::NoAttacks);
                let deed = Deed::new(Does::Leaves(stay), To::Target);
                self.deeds.push(deed.against([Against::KnockedDown]));
            }
            ("Club of a Thousand Bears", "more_attack_damage") => {
                let deed = Deed::new(Does::StrikeHarder(0), To::Target);
                let per = Per::FoeAround(ADJACENT as u32);
                self.deeds
                    .push(deed.for_each(Each::Points(points?), per, Some(60)));
            }
            ("Club of a Thousand Bears", _) => {
                let falls = Does::KnockDown(Duration::from_secs(2));
                let deed = Deed::new(falls, To::Target);
                self.deeds
                    .push(deed.against([Against::NoCreature("Human")]));
            }
            ("Sunspear Rebirth Signet", "resurrect") => {
                let energy = self.points(self.other("energy_gain")?)?.min(100);
                self.does_now(Does::Come, To::Target);
                let health = Some(100);
                self.does_now(Does::Revive { health, energy }, To::Target);
            }
            // Said with the resurrection, and in effects::needs_morale
            ("Sunspear Rebirth Signet", _) => {}
            ("Lightbringer Signet", "adrenaline_gain" | "energy_gain") => {
                let does = match what {
                    "energy_gain" => Does::GainEnergy(points?),
                    _ => Does::GainAdrenaline(points?),
                };
                let near = OnlyIf::CreatureNear("Demon", AREA as u32);
                self.does_now_if(does, To::Own, near);
            }
            ("Lightbringer's Gaze", "cost") => {
                let disables = Does::Disable(Which::This, Duration::from_secs(15));
                self.does_now(disables, To::Own);
            }
            ("Lightbringer's Gaze", _) => {
                let does = match what {
                    "interrupt" => Does::Interrupt { only_spells: false },
                    // https://wiki.guildwars.com/wiki/Holy_damage: one of the few with holy damage that armor protects from
                    _ => Does::Damage(points?, Some(DamageKind::Other)),
                };
                let to = match effect.area {
                    Some(_) => To::FoesAround {
                        range: AREA,
                        with_target: false,
                        most: Some(self.rank as usize),
                    },
                    None => To::Target,
                };
                self.deeds.push(Deed::new(does, to).against([demon]));
            }
            _ => return None,
        }
        Some(())
    }

    /// Everything of a skill that is there under the same condition has to be in one, because a second one would take the place
    /// of the first.
    fn gives_if(&mut self, to: To, lasts: Duration, gives: Gives, only_if: OnlyIf) {
        let known = self.deeds.iter_mut().find_map(|deed| match &mut deed.what {
            Does::Leaves(stay) if deed.to == to && deed.only_if == only_if => Some(stay),
            _ => None,
        });
        match known {
            Some(stay) => *stay = stay.clone().gives(gives),
            None => {
                self.does_now_if(Does::Leaves(Stay::new(lasts).gives(gives)), to, only_if);
            }
        }
    }

    /// The time of the effect with this text.
    fn other_time(&self, text: &str) -> Option<Duration> {
        let mut does = self.skill.does.iter();
        self.lasts(does.find(|it| it.text.as_deref() == Some(text))?)
    }
}
