//! Skills that do something that no other or only a few others do, by their names. The numbers are those of the database.

use std::time::Duration;

use gw_core::{Profession, range};
use gw_record::world::Effect;
use gw_sim::fight::{
    Against, Aim, Condition, DamageKind, Deed, Does, Each, Gives, Immune, OnlyIf, Per, SkillKind,
    Stay, To, When, Which, While,
};

use super::effects::{Reader, UNTIL_REMOVED};
use super::more_effects::{after, all_against};
use super::words::condition;

/// These are said to grow with the rank, as most numbers do: the first is for rank 0 and the last for rank 15.
const BILE_BY_RANK: (u32, u32) = (1, 6);
const DEMISE_BY_RANK: (u32, u32) = (1, 10);
/// All that somebody has.
const ALL: u32 = u32::MAX;
const EVERY_SECOND: Duration = Duration::from_secs(1);

impl Reader<'_> {
    /// `None` leaves it to the rest, which may know it.
    pub fn of_one(&mut self, effect: &Effect) -> Option<()> {
        let name = self.skill.name.trim_matches('"').to_owned();
        self.of_elementalists(&name, effect)
            .or_else(|| self.of_mesmers(&name, effect))
            .or_else(|| self.of_necromancers(&name, effect))
            .or_else(|| self.of_monks(&name, effect))
            .or_else(|| self.of_others(&name, effect))
            .or_else(|| self.of_attacks(&name, effect))
            .or_else(|| self.renews(&name, effect))
    }

    pub fn does_now(&mut self, what: Does, to: To) -> &mut Deed {
        self.deeds.push(Deed::new(what, to));
        let last = self.deeds.len() - 1;
        &mut self.deeds[last]
    }

    pub fn does_now_if(&mut self, what: Does, to: To, only_if: OnlyIf) {
        self.deeds.push(Deed::new(what, to).only_if(only_if));
    }

    /// `holder` gets something that does this each time.
    pub fn does_when(&mut self, holder: To, lasts: Duration, when: When, deed: Deed) {
        let stay = self.stay(holder, lasts);
        *stay = stay.clone().on(when, deed);
    }

    /// Something happens again each time so many seconds are over. What a hex, an enchantment or a stance does stops when it is
    /// removed, and is about whoever has it on. Everything else is for the place where it began.
    // https://wiki.guildwars.com/wiki/Duration
    pub fn does_each(&mut self, effect: &Effect, step: u64, lasts: Duration, deed: Deed) {
        use SkillKind::{Enchantment, Hex, Stance};
        let is_on_somebody = matches!(self.kind, Hex | Enchantment | Stance);
        let one = match self.aim {
            Aim::Own => To::Own,
            _ => To::Target,
        };
        let (holder, to) = match deed.to {
            To::Target | To::Own => (one, To::Holder),
            // All of them have it on
            to @ To::FoesAround { .. } if effect.to.is_none() => (to, To::Holder),
            To::FoesAround {
                range,
                with_target: with_holder,
                most: None,
            } => (one, To::FoesAroundHolder { range, with_holder }),
            to => (one, to),
        };
        if is_on_somebody {
            let when = match step {
                1 => When::EachSecond,
                step => When::Every(step as u32),
            };
            self.does_when(holder, lasts, when, Deed { to, ..deed });
            return;
        }
        for second in (step..=lasts.as_secs()).step_by(step as usize) {
            self.deeds.push(after(second, deed.clone()));
        }
    }

    pub fn gives_to(&mut self, holder: To, lasts: Duration, gives: Gives) {
        let stay = self.stay(holder, lasts);
        *stay = stay.clone().gives(gives);
    }

    /// How long the enchantment, hex or stance itself stays.
    pub fn own_time(&self) -> Duration {
        let mut lasting = self.skill.does.iter().filter(|it| it.what != "condition");
        lasting
            .find_map(|it| self.lasts(it))
            .unwrap_or(UNTIL_REMOVED)
    }

    fn of_elementalists(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let only_if = effect.only_if.as_deref();
        let points = self.points(effect);
        match (name, what) {
            // Wider while Overcast
            ("Whirlwind", _) => {
                if only_if == Some("you are Overcast") {
                    return Some(());
                }
                let does = self.more_does(effect)?;
                let against = all_against(effect)?;
                for (range, state) in [
                    (range::exact::ADJACENT, While::NotOvercast),
                    (range::exact::NEARBY, While::Overcast),
                ] {
                    let to = To::FoesNear { range, most: None };
                    let deed = Deed::new(does.clone(), to).only_if(OnlyIf::Own(state));
                    self.deeds.push(deed.against(against.clone()));
                }
            }
            ("Lava Font", "damage") => {
                let state = match only_if {
                    None => While::NotOvercast,
                    Some(_) => While::Overcast,
                };
                let (does, to) = (self.more_does(effect)?, self.more_to(effect)?);
                for second in 1..=self.lasts(effect)?.as_secs() {
                    let deed = after(second, Deed::new(does.clone(), to));
                    self.deeds.push(deed.only_if(OnlyIf::Own(state)));
                }
            }
            ("Rust", "interrupt") => {
                let does = Does::Interrupt { only_spells: false };
                let deed = Deed::new(does, self.more_to(effect)?)
                    .against([Against::Using(SkillKind::Signet)]);
                self.deeds.push(deed.only_if(OnlyIf::Own(While::Overcast)));
            }
            ("Rust", "disable") => {
                let does = Does::Disable(Which::Interrupted, self.lasts(effect)?);
                let to = self.more_to(effect)?;
                self.does_now_if(does, to, OnlyIf::Interrupted);
            }
            // It is the target that has to have such a hex, also for harm to those around it
            ("Freezing Gust" | "Icy Prism" | "Teinai's Crystals", _)
                if only_if.is_some_and(|it| it.contains("Water Magic")) =>
            {
                let is_without = only_if.is_some_and(|it| it.starts_with("no "));
                let does = match what {
                    "slower_move" => {
                        let stay = Stay::new(self.lasts(effect)?);
                        Does::Leaves(stay.gives(Gives::SlowerMove(points?)))
                    }
                    _ => self.more_does(effect)?,
                };
                let to = match (name, self.more_to(effect)?) {
                    ("Icy Prism", To::FoesAround { range, most, .. }) => To::FoesAround {
                        range,
                        most,
                        with_target: false,
                    },
                    (_, to) => to,
                };
                let of = "Water Magic";
                let only_if = match is_without {
                    true => OnlyIf::NoHexOf(of),
                    false => OnlyIf::HexOf(of),
                };
                self.does_now_if(does, to, only_if);
            }
            ("Iron Mist", "cost") => {
                self.does_now(Does::Overcast(2), To::Own);
            }
            ("Double Dragon", "damage") if only_if.is_none() => {
                let does = self.more_does(effect)?;
                let to = To::FoesAroundHolder {
                    range: range::exact::ADJACENT,
                    with_holder: false,
                };
                let lasts = self.lasts(effect)?;
                self.does_when(To::Own, lasts, When::EachSecond, Deed::new(does, to));
            }
            ("Sliver Armor", "damage") => {
                let to = To::FoesNear {
                    range: range::exact::NEARBY,
                    most: Some(1),
                };
                let deed = Deed::new(self.more_does(effect)?, to);
                let lasts = self.lasts(effect)?;
                self.does_when(To::Own, lasts, When::Targeted, deed);
            }
            ("Icy Shackles", "slower_move") => {
                let stay = Stay::new(self.lasts(effect)?).gives(Gives::SlowerMove(points?));
                let deed = Deed::new(Does::Leaves(stay), To::Target);
                // The second one takes the place of the first
                self.deeds.push(deed.against(all_against(effect)?));
            }
            _ => return None,
        }
        Some(())
    }

    fn of_mesmers(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let on = effect.on.as_deref();
        let points = self.points(effect);
        let of_mesmer = Profession::Mesmer;
        match (name, what) {
            ("Mind Wrack", "energy_loss") => {
                let when = When::GetsFromMaker(Which::NoHexOf(of_mesmer));
                let deed = Deed::new(Does::LoseEnergy(points?), To::Holder);
                let lasts = self.lasts(effect)?;
                self.does_when(To::Target, lasts, when, deed);
            }
            ("Mind Wrack", "damage") if on == Some("each point of Energy lost to this hex") => {
                let when = When::GetsFromMaker(Which::NoHexOf(of_mesmer));
                let deed = Deed::new(Does::Damage(0, None), To::Holder);
                let deed = deed.for_each(Each::Points(points?), Per::EnergyLost, None);
                let lasts = self.lasts(effect)?;
                self.does_when(To::Target, lasts, when, deed);
            }
            ("Mind Wrack" | "Malaise" | "Wither", "damage") => {
                let deed = Deed::new(Does::Damage(points?, None), To::Holder);
                let lasts = self.lasts(effect)?;
                self.does_when(To::Target, lasts, When::Drained, deed);
            }
            ("Shatter Delusions" | "Drain Delusions", "remove_hex") => {
                self.does_now(Does::RemoveHexOf(of_mesmer), To::Target);
            }
            ("Drain Delusions", "energy_gain") => {
                self.does_now_if(Does::GainEnergy(points?), To::Own, OnlyIf::Removed);
            }
            // As long as the foe uses no skill, each second takes more than the one before
            ("Wastrel's Demise", "damage") => {
                let each = by_rank(DEMISE_BY_RANK, self.rank);
                let to = match effect.area {
                    None => To::Holder,
                    Some(_) => To::FoesAroundHolder {
                        range: range::exact::ADJACENT,
                        with_holder: false,
                    },
                };
                let deed = Deed::new(Does::Damage(0, None), to);
                let deed = deed.for_each(Each::Points(each), Per::SecondOn, None);
                let lasts = self.lasts(effect)?;
                self.does_when(To::Target, lasts, When::EachSecond, deed);
            }
            ("Wastrel's Demise", "other") => {}
            ("Sympathetic Visage" | "Ancestor's Visage", _)
                if on == Some("ally hit by melee attack") =>
            {
                let does = match what {
                    "energy_loss" => Does::LoseEnergy(points?),
                    _ => Does::LoseAdrenaline(ALL),
                };
                let to = To::FoesAroundHolder {
                    range: range::exact::ADJACENT,
                    with_holder: false,
                };
                let lasts = self.lasts(effect)?;
                let when = When::StruckInMelee;
                self.does_when(To::Target, lasts, when, Deed::new(does, to));
            }
            ("Arcane Languor", "other") => {
                let when = When::Uses(Which::Spells);
                let deed = Deed::new(Does::Overcast(10), To::Holder);
                let lasts = self.lasts(effect)?;
                self.does_when(To::Target, lasts, when, deed);
            }
            ("Discharge Enchantment", "faster_recharge") => {
                let does = Does::Recharge(Which::This, points?);
                self.deeds
                    .push(Deed::new(does, To::Own).against([Against::Hexed]));
            }
            ("Waste Not, Want Not", "energy_gain") => {
                let deed = Deed::new(Does::GainEnergy(points?), To::Own);
                self.deeds.push(deed.against([Against::Idle]));
            }
            _ => return None,
        }
        Some(())
    }

    fn of_necromancers(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let points = self.points(effect);
        match (name, what) {
            ("Taste of Death", "life_stealing") => {
                self.does_now(Does::StealHealth(points?), To::NearestMinion);
            }
            ("Rising Bile", "damage") => {
                let each = by_rank(BILE_BY_RANK, self.rank);
                let to = To::FoesAroundHolder {
                    range: range::exact::AREA,
                    with_holder: true,
                };
                let deed = Deed::new(Does::Damage(0, None), to);
                let deed = deed.for_each(Each::Points(each), Per::SecondOn, None);
                let lasts = self.lasts(effect)?;
                self.does_when(To::Target, lasts, When::Ends, deed);
                // "Re-casting Rising Bile has no effect. It will still expire after the initial 20 seconds"
                let stay = self.stay(To::Target, lasts);
                *stay = stay.clone().never_anew();
            }
            ("Envenom Enchantments", "condition") => {
                let one = Stay::condition(Condition::Poison, self.lasts(effect)?);
                let deed = Deed::new(Does::LeavesFor(one), To::Target);
                let deed = deed.for_each(Each::Points(1), Per::EnchantmentOn, None);
                self.deeds.push(deed);
            }
            ("Dark Aura", "damage") => {
                let deed = Deed::new(self.more_does(effect)?, around_holder());
                let lasts = self.lasts(effect)?;
                self.does_when(To::Target, lasts, When::Sacrifices, deed);
            }
            ("Dark Aura", "cost") => {
                let deed = Deed::new(Does::LoseHealth(points?), To::Own);
                let lasts = self.own_time();
                self.does_when(To::Target, lasts, When::Sacrifices, deed);
            }
            ("Dark Bond", "less_damage_taken_percent") => {
                let lasts = self.lasts(effect)?;
                self.gives_to(To::Own, lasts, Gives::MinionTakes(points?));
            }
            ("Dark Bond", "other") => {}
            ("Plague Signet", "other") => {
                self.does_now(Does::GiveConditionsFor(points?), To::Target);
            }
            ("Rend Enchantments", "cost") => {
                let deed = Deed::new(Does::LoseHealth(0), To::Own);
                let of = Per::RemovedOf(Profession::Monk);
                self.deeds
                    .push(deed.for_each(Each::Points(points?), of, None));
            }
            ("Grenth's Balance", _) => {
                // All four of its effects are one
                if !self
                    .deeds
                    .iter()
                    .any(|it| matches!(it.what, Does::ShareHealth))
                {
                    self.does_now(Does::ShareHealth, To::Target);
                }
            }
            ("Foul Feast", "remove_condition") => {
                self.does_now(Does::TakeConditions(ALL), To::Target);
            }
            ("Foul Feast", "other") => {}
            ("Foul Feast", "heal" | "energy_gain") => {
                let deed = Deed::new(self.more_does(effect)?, To::Own);
                self.deeds
                    .push(deed.for_each(Each::Points(points?), Per::Removed, None));
            }
            ("Soul Taker", "cost") => {
                let deed = Deed::new(Does::LoseHealth(points?), To::Own);
                let lasts = self.lasts(effect)?;
                self.does_when(To::Own, lasts, When::Hits, deed);
            }
            _ => return None,
        }
        Some(())
    }

    fn of_monks(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let on = effect.on.as_deref();
        let points = self.points(effect);
        match (name, what) {
            // Of the damage of attacks, and what is left of that is made less once more
            ("Life Bond", "other") => {
                let mut less = self
                    .skill
                    .does
                    .iter()
                    .filter(|it| it.what == "less_damage_taken");
                let less = self.points(less.next()?)?;
                self.gives_to(To::Target, UNTIL_REMOVED, Gives::MakerTakes(50, less));
            }
            ("Life Bond", "less_damage_taken") => {}
            ("Shield of Absorption", "less_damage_taken") => {
                let lasts = self.lasts(effect)?;
                self.gives_to(To::Target, lasts, Gives::LessEachTime(points?));
            }
            ("Mark of Protection", "other") => {
                let lasts = self.lasts(effect)?;
                self.gives_to(To::Target, lasts, Gives::AllToHealth(points?));
            }
            ("Boon Signet", "heal") if on.is_some() => {
                let which = Which::SpellsOfEither("Healing Prayers", "Protection Prayers");
                let when = When::UsesOnAlly(which);
                let deed = Deed::new(Does::Heal(points?), To::Target);
                self.does_when(To::Own, UNTIL_REMOVED, when, deed);
                let stay = self.stay(To::Own, UNTIL_REMOVED);
                *stay = stay.clone().counted(1, when);
            }
            ("Reverse Hex", "less_damage_taken") => {
                let stay = Stay::new(self.lasts(effect)?).gives(Gives::LessPoints(points?));
                let does = Does::Leaves(stay.counted(1, When::Lessened));
                self.does_now_if(does, To::Target, OnlyIf::Removed);
            }
            ("Shield Guardian", "ends") => {}
            ("Martyr", "remove_condition") => {
                self.does_now(Does::TakeConditions(ALL), To::Party(range::exact::PARTY));
            }
            ("Martyr", "other") => {}
            ("Cautery Signet", "condition") => {
                let one = Stay::condition(Condition::Burning, EVERY_SECOND);
                let deed = Deed::new(Does::LeavesFor(one), To::Own);
                self.deeds
                    .push(deed.for_each(Each::Points(1), Per::Removed, None));
            }
            ("Release Enchantments", "heal") => {
                let deed = Deed::new(Does::Heal(0), self.more_to(effect)?);
                let of = Per::RemovedOf(Profession::Monk);
                self.deeds
                    .push(deed.for_each(Each::Points(points?), of, None));
            }
            ("Succor", "cost") => {
                let deed = Deed::new(Does::LoseEnergy(1), To::Own);
                let when = When::Uses(Which::Spells);
                self.does_when(To::Target, UNTIL_REMOVED, when, deed);
            }
            ("Essence Bond", "energy_gain") => {
                for kind in [
                    DamageKind::Physical,
                    DamageKind::Cold,
                    DamageKind::Earth,
                    DamageKind::Fire,
                    DamageKind::Lightning,
                ] {
                    let deed = Deed::new(Does::GainEnergy(points?), To::Own);
                    self.does_when(To::Target, UNTIL_REMOVED, When::HurtBy(kind), deed);
                }
            }
            ("Balthazar's Pendulum", "knock_down") => {
                let lies = Does::KnockDown(Duration::from_secs(2));
                let lasts = self.own_time();
                self.does_when(
                    To::Target,
                    lasts,
                    When::KeepsUp,
                    Deed::new(lies, To::Target),
                );
                let stay = self.stay(To::Target, lasts);
                *stay = stay.clone().counted(1, When::KeepsUp);
            }
            ("Signet of Disenchantment", "cost") => {
                self.does_now(Does::LoseEnergy(ALL), To::Own);
            }
            ("Word of Censure", "cost") => {
                let does = Does::Disable(Which::This, Duration::from_secs(20));
                self.deeds
                    .push(Deed::new(does, To::Own).against(all_against(effect)?));
            }
            ("Abaddon's Chosen", "immune") => {
                let lasts = self.lasts(effect)?;
                self.gives_to(To::Target, lasts, Gives::Immune(Immune::HealthLoss));
            }
            _ => return None,
        }
        Some(())
    }

    fn of_others(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let on = effect.on.as_deref();
        let points = self.points(effect);
        match (name, what) {
            ("I Will Avenge You!", _) => {
                let gives = match what {
                    "faster_attack" => Gives::FasterAttack(points?),
                    "health_regeneration" => Gives::HealthPips(points? as f32),
                    _ => return None,
                };
                let lasts = self.lasts(effect)?;
                let is_it = |deed: &Deed| matches!(deed.what, Does::LeavesFor(_));
                if let Some(place) = self.deeds.iter().position(is_it) {
                    if let Does::LeavesFor(stay) = &mut self.deeds[place].what {
                        *stay = stay.clone().gives(gives);
                    }
                    return Some(());
                }
                let deed = Deed::new(Does::LeavesFor(Stay::new(lasts).gives(gives)), To::Own);
                self.deeds
                    .push(deed.for_each(Each::Points(1), Per::DeadAlly, None));
            }
            ("Victory Is Mine!", "heal" | "energy_gain") => {
                let deed = Deed::new(self.more_does(effect)?, To::Own);
                self.deeds
                    .push(deed.for_each(Each::Points(points?), Per::ConditionOn, None));
            }
            ("Brace Yourself!", "damage") => {
                let to = To::FoesAroundHolder {
                    range: range::exact::NEARBY,
                    with_holder: false,
                };
                let deed = Deed::new(self.more_does(effect)?, to);
                let lasts = self.lasts(effect)?;
                self.does_when(To::Target, lasts, When::KnockedDown, deed);
                let stay = self.stay(To::Target, lasts);
                *stay = stay.clone().counted(1, When::KnockedDown);
            }
            ("Demonic Flesh" | "Whirling Charge", "damage") => {
                let (when, range) = match name {
                    "Demonic Flesh" => (When::UsesOnFoe(Which::All), range::exact::ADJACENT),
                    _ => (When::Hits, range::exact::NEARBY),
                };
                let deed = Deed::new(self.more_does(effect)?, To::OthersNear(range));
                let lasts = self.lasts(effect)?;
                self.does_when(To::Own, lasts, when, deed);
            }
            ("Explosive Growth", "damage") => {
                let to = To::FoesAround {
                    range: range::exact::NEARBY,
                    with_target: true,
                    most: Some(5),
                };
                let deed = Deed::new(self.more_does(effect)?, to);
                let lasts = self.lasts(effect)?;
                self.does_when(To::Own, lasts, When::Creates, deed);
            }
            ("Vow of Strength", "damage") => {
                let to = self.more_to(effect)?;
                let deed = Deed::new(self.more_does(effect)?, to);
                let lasts = self.lasts(effect)?;
                self.does_when(To::Own, lasts, When::Attacks, deed);
            }
            ("Spirit Light Weapon", "heal") => {
                let deed = Deed::new(Does::Heal(points?), To::Holder);
                let deed = match effect.only_if {
                    Some(_) => deed.against([Against::NearSpirit]),
                    None => deed,
                };
                let lasts = self.lasts(effect)?;
                self.does_when(To::Target, lasts, When::EachSecond, deed);
            }
            ("Leader's Zeal", "energy_gain") => {
                let does = Does::GainEnergy(0);
                let deed = Deed::new(does, To::Own);
                let most = self.most_of_all();
                self.deeds
                    .push(deed.for_each(Each::Points(points?), Per::AllyNear, most));
            }
            ("Make Your Time!", "adrenaline_gain") => {
                let deed = Deed::new(Does::GainAdrenaline(0), To::Own);
                let most = self.most_of_all();
                self.deeds
                    .push(deed.for_each(Each::Points(points?), Per::AllyNear, most));
            }
            ("Signet of Creation", "energy_gain") => {
                let deed = Deed::new(Does::GainEnergy(0), To::Own);
                let most = self.most_of_all();
                self.deeds
                    .push(deed.for_each(Each::Points(points?), Per::OwnSummoned, most));
            }
            ("Leader's Zeal" | "Make Your Time!" | "Signet of Creation", "other") => {}
            ("Berserk", "other") => {
                let all = ["Crippled", "Bleeding", "Deep Wound", "Weakness", "Dazed"];
                let one = self.one_condition(&all, self.lasts(effect)?)?;
                let when = When::UsesOnFoe(Which::All);
                self.does_when(To::Own, UNTIL_REMOVED, when, Deed::new(one, To::Target));
            }
            ("Signet of Pious Restraint", "faster_recharge") => {
                let does = Does::Recharge(Which::This, points?);
                self.does_now_if(does, To::Own, OnlyIf::Removed);
            }
            ("Ether Lord" | "Rebirth", "cost") => {
                self.does_now(Does::LoseEnergy(ALL), To::Own);
            }
            ("Marksman's Wager", "cost") => {
                let deed = Deed::new(Does::LoseEnergy(points?), To::Own);
                let lasts = self.lasts(effect)?;
                self.does_when(To::Own, lasts, When::Fails, deed);
            }
            ("Bull's Charge", "knock_down") => {
                let deed = Deed::new(Does::KnockDown(Duration::from_secs(2)), To::Target);
                let deed = deed.against([Against::Moving]);
                let lasts = self.lasts(effect)?;
                self.does_when(To::Own, lasts, When::Hits, deed);
            }
            ("Sight Beyond Sight", "remove_condition") => {
                let does = Does::RemoveCondition(1, Some(Condition::Blind));
                self.does_now(does, To::Own);
            }
            // The simulation lets Afflicted explode anyway, see `explodes`
            ("Afflicted Soul Explosion", "damage") if on == Some("death") => {}
            _ => return None,
        }
        Some(())
    }

    fn of_attacks(&mut self, name: &str, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let points = self.points(effect);
        match (name, what) {
            ("Spear of Lightning", "damage") => {
                let does = self.more_does(effect)?;
                self.does_now(does, To::FoesBetween);
            }
            ("Lightning Javelin", "damage") if effect.to.as_deref() == Some("foes") => {
                let does = self.more_does(effect)?;
                self.does_now(does, To::FoesBetween);
            }
            ("Wild Throw", "disable") => {
                let which = Which::AttacksNotOf("Spear Mastery");
                let lasts = self.lasts(effect)?;
                self.does_now(Does::Disable(which, lasts), To::Own);
            }
            ("Repeating Strike", "cost") => {
                let seconds = Duration::from_secs(points?.into());
                let does = Does::Disable(Which::This, seconds);
                self.does_now_if(does, To::Own, OnlyIf::Fails);
            }
            ("Golden Phoenix Strike", "more_attack_damage") => {
                let own = |state| OnlyIf::Own(state);
                let more = Does::StrikeHarder(points?);
                self.does_now_if(more, To::Target, own(While::Enchanted(1)));
                let nothing = Does::StrikePercent(-100);
                self.does_now_if(nothing, To::Target, own(While::NotEnchanted));
            }
            ("Radiant Scythe", "more_attack_damage") => {
                let deed = Deed::new(Does::StrikeHarder(0), To::Target);
                self.deeds
                    .push(deed.for_each(Each::Points(1), Per::OwnEnergy, points));
            }
            ("Exhausting Assault", "other") => {
                self.does_now_if(
                    Does::Overcast(points?),
                    To::Target,
                    OnlyIf::InterruptedSpell,
                );
            }
            ("Disarm", "disable") => {
                let which = Which::Kind(SkillKind::Attack);
                let lasts = self.lasts(effect)?;
                self.does_now_if(
                    Does::Disable(which, lasts),
                    To::Target,
                    OnlyIf::InterruptedAttack,
                );
            }
            // All four of them are one
            ("Desperation Blow" | "Drunken Blow", "condition") => {
                let is_there = |it: &Deed| matches!(it.what, Does::OneOf(_));
                if self.deeds.iter().any(is_there) {
                    return Some(());
                }
                let mut all = Vec::new();
                let conditions = self.skill.does.iter().filter(|it| it.what == "condition");
                for one in conditions {
                    let condition = condition(one.of.as_deref()?)?;
                    let stay = Stay::condition(condition, self.lasts(one)?);
                    all.push(Deed::new(Does::Leaves(stay), To::Target));
                }
                self.does_now(Does::OneOf(all), To::Target);
            }
            _ => return None,
        }
        Some(())
    }

    /// Something that begins anew each time.
    fn renews(&mut self, name: &str, effect: &Effect) -> Option<()> {
        if effect.what != "other" {
            return None;
        }
        let whens = match name {
            "Aggressive Refrain" | "Mending Refrain" | "Bladeturn Refrain" => {
                vec![When::ShoutEnds]
            }
            "Critical Defenses" => vec![When::HitsCritically],
            "Lyssa's Aura" => vec![When::UsesOnFoe(Which::Spells)],
            "Vow of Piety" => vec![When::EnchantmentEnds],
            "Vow of Revolution" => vec![When::Uses(Which::NotOfProfession(Profession::Dervish))],
            "Storm's Embrace" => [
                DamageKind::Cold,
                DamageKind::Earth,
                DamageKind::Fire,
                DamageKind::Lightning,
            ]
            .map(When::HurtBy)
            .to_vec(),
            _ => return None,
        };
        let lasts = self.own_time();
        let holder = self.stays.first().map_or(To::Target, |(to, _)| *to);
        for when in whens {
            let deed = Deed::new(Does::Renew(lasts), To::Holder);
            self.does_when(holder, lasts, when, deed);
        }
        Some(())
    }

    /// The number of an effect that only says how much another one can give at most.
    fn most_of_all(&self) -> Option<u32> {
        let mut others = self.skill.does.iter().filter(|it| {
            let text = it.text.as_deref();
            text.is_some_and(|text| text.starts_with("most "))
        });
        self.points(others.next()?)
    }

    fn one_condition(&self, names: &[&str], lasts: Duration) -> Option<Does> {
        let all: Option<Vec<_>> = names
            .iter()
            .map(|name| {
                let stay = Stay::condition(condition(name)?, lasts);
                Some(Deed::new(Does::Leaves(stay), To::Target))
            })
            .collect();
        Some(Does::OneOf(all?))
    }
}

fn around_holder() -> To {
    To::FoesAroundHolder {
        range: range::exact::ADJACENT,
        with_holder: false,
    }
}

fn by_rank((first, last): (u32, u32), rank: u32) -> u32 {
    let more = (last - first) as f32 * rank as f32 / 15.0;
    first + more.round() as u32
}
