//! The rest of what [`super::effects`] reads: things that happen because of others, that are counted, or that a place does.

use std::time::Duration;

use gw_core::range;
use gw_record::world::{Amount, Effect};
use gw_sim::fight::{
    Against, Aim, DamageKind, Deed, Does, Each, Gives, Immune, OnlyIf, Per, SkillKind, Stay, To,
    When, Which, Zone, ZoneFor,
};

use super::effects::{DRAINS_SPIRIT, HALF_RANGE, Reader, UNTIL_REMOVED, against, damage_kind, has};
use super::words::{self, Sense, condition};

/// More strikes than any skill needs.
const ALL_ADRENALINE: u32 = 100;
// https://wiki.guildwars.com/wiki/Knock_down
const LIES_FOR: Duration = Duration::from_secs(2);
const WHILE_USED: [&str; 2] = ["while using this skill", "while activating this skill"];
const GIVES_CONDITIONS: &str = "receives your transferred conditions";
const SPREADS_CONDITIONS: &str =
    "copies target's conditions, with remaining durations, to adjacent foes";
const SPIRIT_ATTACKS: [&str; 2] = ["spirit attack", "spirit's attack"];
const TAKES_CONDITIONS: &str = "the removed conditions move to you";
const DOUBLE_FAVOR: &str = "Health gain from Divine Favor is doubled for this spell";
const ITS_ALLIES: [&str; 2] = [
    "spell targets one of its allies",
    "next spell on an ally of it",
];
/// https://wiki.guildwars.com/wiki/Health_regeneration: at most 10 arrows
const MOST_PIPS: u32 = 10;
const OF_REVIVED: [&str; 2] = [
    "percent of Energy on resurrection",
    "percent energy the resurrected return with",
];
const OF_TIMES: [&str; 3] = [
    "after the listed number of attacks",
    "after the allowed number of Binding Rituals",
    "after damage from 10 attacks or spells",
];
/// Not only those of the skill itself.
const FASTER_ARROWS: &str = "your arrows move twice as fast";
/// Texts that tell something once more in other words, or that the kind of the skill does already.
const KNOWN: [&str; 40] = [
    "table: ",
    "easily interrupted",
    "sum of both heals",
    "sacrifices percent of",
    "this attack is easily interrupted",
    "this spell is easily interrupted",
    HALF_RANGE[0],
    HALF_RANGE[1],
    "arrow moves",
    "thrown spear flies",
    "most healing in total",
    "total damage on",
    "recharges only by a morale boost",
    "hexed; fire damage sets them on fire",
    "hex lasts until its end effect",
    "enchantment on allies lasts this long",
    // Read together with the healing or the removal
    DOUBLE_FAVOR,
    TAKES_CONDITIONS,
    "arrow flies",
    "exploits a fresh corpse",
    "exploit a fresh corpse",
    "only one flesh golem at a time",
    // Read together with the energy it gives, and with what it costs
    DRAINS_SPIRIT,
    "nearest spirit loses all energy",
    // Whoever has the skill has the animal
    "charms ",
    // The order of attacks with daggers is not looked at
    "counts as a lead attack",
    "counts as an off-hand attack",
    "trap skills are no longer easily interrupted",
    "trap stays this long; laying it is easily interrupted",
    "trap lasts 90 seconds; you are easily interrupted while activating it",
    // The same numbers once more, or added up
    "total lightning damage",
    "total healing from regeneration and end",
    "combined damage per skill use",
    "wiki helper column",
    "net energy gain within earshot",
    "health percent you must be below for the bonus",
    "dagger attacks cause Bleeding",
    "hex waits for the foe to drop below half health",
    "echo lasting on a non-spirit ally",
    // Bundles lie down when their time is over
    "holds the ashes, can be dropped",
];

/// Armor that somebody has only while using the skill.
pub fn is_while_used(effect: &Effect) -> bool {
    let text = effect.only_if.as_deref();
    effect.what == "armor" && text.is_some_and(|text| WHILE_USED.contains(&text))
}

/// Whether Divine Favor heals twice as much with this skill.
pub fn doubles_favor(effect: &Effect) -> bool {
    effect.text.as_deref() == Some(DOUBLE_FAVOR)
}

impl Reader<'_> {
    /// What means something else than its words alone. `None` leaves it to the rest.
    pub fn changed(&mut self, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let only_if = effect.only_if.as_deref();
        let is_word = matches!(what, "other" | "cost");
        if self.of_casters(effect).is_some() {
            return Some(());
        }
        if effect.text.as_deref() == Some(FASTER_ARROWS) {
            let faster = Effect {
                what: "faster_arrows".into(),
                amount: Some(Amount::Number(100.0)),
                text: None,
                ..effect.clone()
            };
            return self.effect(&faster);
        }
        if let Some(text) = effect.text.as_deref()
            && is_word
            && KNOWN.iter().any(|known| text.starts_with(known))
        {
            let raises = |deed: &Deed| matches!(deed.what, Does::Raise(_));
            let is_for_raising = text.contains("corpse") && has(self.skill, "summon");
            return (!is_for_raising || self.deeds.iter().any(raises)).then_some(());
        }
        if is_while_used(effect) || self.of_pet(effect).is_some() {
            return Some(());
        }
        // Read together with the resurrection, or with how many times it works
        let is_of_revived = [only_if, effect.text.as_deref()]
            .into_iter()
            .flatten()
            .any(|it| OF_REVIVED.contains(&it));
        let is_of_times = what == "ends" && only_if.is_some_and(|it| OF_TIMES.contains(&it));
        if is_of_revived || is_of_times {
            return Some(());
        }
        // Read together with the minion
        if what == "heal" && effect.on.as_deref() == Some("vampiric horror deals damage") {
            return Some(());
        }
        if only_if == Some("for each enchantment and hex on the ally") {
            for of in [Per::EnchantmentOn, Per::HexOn] {
                let deed = Deed::new(self.more_does(effect)?, self.more_to(effect)?);
                let each = Each::Points(self.points(effect)?);
                self.deeds.push(deed.for_each(each, of, None));
            }
            return Some(());
        }
        if only_if.is_some_and(|it| it.starts_with("adjacent") && it.ends_with("allies and foes")) {
            let does = self.more_does(effect)?;
            let range = range_of(effect.area.as_deref()?)?;
            for to in [To::AlliesAround(range), To::FoesNear { range, most: None }] {
                self.deeds.push(Deed::new(does.clone(), to));
            }
            return Some(());
        }
        if self.of_one(effect).is_some()
            || self.of_last(effect).is_some()
            || self.of_rare(effect).is_some()
            || self.of_few(effect).is_some()
        {
            return Some(());
        }
        let how = match only_if {
            Some("ends prematurely") => Some(When::EndsEarly),
            Some("not ended early") => Some(When::RunsOut),
            _ => None,
        };
        if let Some(how) = how.filter(|_| effect.on.as_deref() == Some("end")) {
            let deed = Deed::new(self.more_does(effect)?, To::Holder);
            let lasts = self.stays_for(effect)?;
            let stay = self.stay(To::Target, lasts);
            *stay = stay.clone().on(how, deed);
            return Some(());
        }
        if what == "heal" && effect.on.as_deref() == Some("next fatal damage, which is negated") {
            let (points, lasts) = (self.points(effect)?, self.stays_for(effect)?);
            let stay = self.stay(To::Target, lasts);
            *stay = stay.clone().gives(Gives::Survives(points));
            return Some(());
        }
        if what == "recharge_skills" && effect.of.as_deref() == Some(self.skill.name.as_str()) {
            return self.do_when(effect, Does::Recharge(Which::This, 100));
        }
        if effect.text.as_deref() == Some(SPREADS_CONDITIONS) {
            let does = Does::SpreadConditions(range_of(effect.area.as_deref()?)?);
            self.deeds.push(Deed::new(does, To::Target));
            return Some(());
        }
        if what == "more_attack_damage" && self.kind != SkillKind::Attack {
            return self.more_of_some_hits(effect);
        }
        if only_if == Some("percent of the Health you lost") {
            // Half is lost, so as much is left as was lost
            let each = Each::Percent(self.points(effect)?);
            let deed = Deed::new(Does::Heal(0), To::Target);
            self.deeds.push(deed.for_each(each, Per::OwnHealth, None));
            return Some(());
        }
        // How much it is goes by the moment when the skill is used
        let is_each_pip = what == "health_regeneration" && effect.on.is_none();
        if is_each_pip
            && let Some(Sense::Count {
                each: None,
                of,
                most,
            }) = only_if.and_then(words::sense)
        {
            let (each, lasts) = (self.points(effect)?, self.lasts(effect)?);
            let is_less = effect.less || self.number(&effect.amount).is_some_and(|it| it < 0.0);
            let sign = if is_less { -1.0 } else { 1.0 };
            let does = Does::Leaves(Stay::new(lasts).gives(Gives::HealthPips(sign)));
            let deed = Deed::new(does, self.more_to(effect)?);
            let most = Some(most.unwrap_or(MOST_PIPS).min(MOST_PIPS));
            self.deeds.push(deed.for_each(Each::Points(each), of, most));
            return Some(());
        }
        // Foes and heroes with such a skill have more ranks than that
        let is_for_beginners =
            only_if.is_some_and(|it| it.ends_with(" or less") || it.contains(" below 5"));
        if what == "fail" && is_for_beginners {
            return Some(());
        }
        if self.kind == SkillKind::Trap {
            return self.of_trap(effect);
        }
        if matches!(self.kind, SkillKind::Well | SkillKind::Ward) && what != "ends" {
            return self.of_zone(effect);
        }
        let gives = |it: &Effect| it.text.as_deref() == Some(GIVES_CONDITIONS);
        if what == "remove_condition" && self.skill.does.iter().any(gives) {
            return Some(());
        }
        let takes = |it: &Effect| it.text.as_deref() == Some(TAKES_CONDITIONS);
        if what == "remove_condition" && self.skill.does.iter().any(takes) {
            self.deeds
                .push(Deed::new(Does::TakeConditions(u32::MAX), To::Target));
            return Some(());
        }
        // Not the usual damage of the weapon, but this
        if only_if == Some("replaces the attack's normal damage") {
            let does = self.more_does(effect)?;
            self.deeds
                .push(Deed::new(Does::StrikePercent(-100), To::Target));
            self.deeds.push(Deed::new(does, To::Target));
            return Some(());
        }
        // What happens to those in its range, and not what it does with its attacks
        let is_of_others = effect
            .on
            .as_deref()
            .is_some_and(|on| !SPIRIT_ATTACKS.contains(&on));
        if self.spirit.is_some() && is_of_others && what != "health_loss" {
            return self.more_of_spirit(effect);
        }
        let is_counted = matches!(only_if.and_then(words::sense), Some(Sense::Count { .. }));
        let can_be_counted = matches!(
            what,
            "damage"
                | "heal"
                | "energy_gain"
                | "life_stealing"
                | "adrenaline_gain"
                | "remove_condition"
        );
        if is_counted && can_be_counted && matches!(effect.on.as_deref(), None | Some("hit")) {
            let deed = Deed::new(self.more_does(effect)?, self.more_to(effect)?);
            let deed = self.counted(effect, deed)?.against(all_against(effect)?);
            self.deeds.push(deed);
            return Some(());
        }
        None
    }

    /// What only one or two skills do.
    fn of_few(&mut self, effect: &Effect) -> Option<()> {
        let on = effect.on.as_deref();
        let only_if = effect.only_if.as_deref();
        let points = self.points(effect);
        match (effect.what.as_str(), effect.text.as_deref()) {
            ("cost", Some("you lose 10 Energy per hex and condition removed")) => {
                let deed = Deed::new(Does::LoseEnergy(0), To::Own);
                let each = Each::Points(10);
                self.deeds.push(deed.for_each(each, Per::Removed, None));
            }
            ("cost", Some("you lose this much Health")) => {
                self.deeds
                    .push(Deed::new(Does::LoseHealth(points?), To::Own));
            }
            ("cost", Some("lose 2 Energy per block, or the stance ends")) => {
                self.on_own(When::Blocks, Deed::new(Does::LoseEnergy(2), To::Own))?;
            }
            ("cost", Some("lose 1 Energy each time the heal triggers")) => {
                let mut heals = self.skill.does.iter().filter(|it| it.what == "heal");
                let (whens, _) = words::when(heals.next()?.on.as_deref()?)?;
                for when in whens {
                    self.on_own(when, Deed::new(Does::LoseEnergy(1), To::Own))?;
                }
            }
            ("adrenaline_gain", _) if on == Some("ally hits the hexed foe") => {
                let deed = Deed::new(Does::GainAdrenaline(points?), To::Target);
                let lasts = self.lasts(effect)?;
                let stay = self.stay(To::Target, lasts);
                *stay = stay.clone().on(When::Struck, deed);
            }
            // The number is how many attack skills do it, and each takes one
            ("remove_condition", _) if on == Some("attack skill") => {
                let does = Does::RemoveCondition(1, None);
                let times = self.number(&effect.times)? as u32;
                let when = When::Uses(Which::Kind(SkillKind::Attack));
                let lasts = self.lasts(effect)?;
                let stay = self.stay(To::Own, lasts);
                *stay = stay.clone().on(when, Deed::new(does, To::Own));
                *stay = stay.clone().counted(times, when);
            }
            ("energy_gain", _)
                if only_if == Some("amount is percent of that spell's Energy cost") =>
            {
                let deed = Deed::new(Does::GainEnergy(0), To::Own);
                let deed = deed.for_each(Each::Percent(points?), Per::Cost, None);
                let lasts = self.lasts(effect)?;
                let when = When::Uses(Which::Spells);
                let stay = self.stay(To::Own, lasts);
                *stay = stay.clone().on(when, deed).counted(1, when);
            }
            ("interrupt", _) if only_if == Some("a spell") => {
                let does = Does::Interrupt { only_spells: true };
                self.deeds.push(Deed::new(does, To::Target));
            }
            ("interrupt", _) if only_if == Some("non-spell skills too") => {
                let deed = Deed::new(Does::Interrupt { only_spells: false }, To::Target);
                self.deeds.push(deed.against(all_against(effect)?));
            }
            ("damage", _) if only_if == Some("blocked target itself takes none of it") => {
                let range = range_of(effect.area.as_deref()?)?;
                let to = To::FoesAround {
                    range,
                    with_target: false,
                    most: None,
                };
                let deed = Deed::new(self.more_does(effect)?, to);
                self.deeds.push(deed.only_if(OnlyIf::Blocked));
            }
            // Nothing in the first second, once as much in the next, then twice and so on
            ("damage", _) if only_if == Some("added for each further second since casting") => {
                let (all, to) = (self.lasts(effect)?.as_secs(), self.more_to(effect)?);
                let does = self.more_does(effect)?;
                for second in 2..=all {
                    let does = match does {
                        Does::Damage(points, kind) => {
                            Does::Damage(points * (second - 1) as u32, kind)
                        }
                        _ => return None,
                    };
                    self.deeds.push(after(second, Deed::new(does, to)));
                }
            }
            ("other", Some("total damage of the whole spell")) => {}
            ("damage", _) if effect.against == ["conditioned and also hexed or enchanted"] => {
                let deed = Deed::new(self.more_does(effect)?, To::Target);
                self.deeds.push(deed.against([Against::SufferingAndMore]));
            }
            _ => return None,
        }
        Some(())
    }

    /// Something that happens to the user as long as it has on what this skill leaves on it.
    fn on_own(&mut self, when: When, deed: Deed) -> Option<()> {
        let holder = self.stays.first().map(|(to, _)| *to)?;
        let lasts = self.stays.first().map(|(_, stay)| stay.lasts())?;
        let stay = self.stay(holder, lasts);
        *stay = stay.clone().on(when, deed);
        Some(())
    }

    /// Hits take more only from some, or only the next one does. `None` leaves the plain ones to [`Self::effect`].
    fn more_of_some_hits(&mut self, effect: &Effect) -> Option<()> {
        let (when, times) = match effect.on.as_deref()? {
            "each hit" if !effect.against.is_empty() => (When::Hits, None),
            "next attack skill" => (When::HitsWithSkill, Some(1)),
            _ => return None,
        };
        let deed = Deed::new(Does::Damage(self.points(effect)?, None), To::Target);
        let deed = self.counted(effect, deed)?.against(all_against(effect)?);
        let lasts = self.stays_for(effect)?;
        let holder = match self.more_to(effect)? {
            To::Target if self.aim == Aim::Own => To::Own,
            holder => holder,
        };
        let stay = self.stay(holder, lasts);
        *stay = stay.clone().on(when, deed);
        if let Some(times) = times {
            *stay = stay.clone().counted(times, when);
        }
        Some(())
    }

    /// With the condition of the effect, or as often as it says.
    fn counted(&self, effect: &Effect, deed: Deed) -> Option<Deed> {
        match effect.only_if.as_deref() {
            Some("struck foe has a condition") => {
                return Some(deed.against([Against::AnyCondition]));
            }
            Some("foe above 50% health") => return Some(deed.against([Against::HealthAbove(50)])),
            // This is about the target, not about whoever uses the skill
            Some("ally is under a weapon spell") => {
                return Some(deed.against([Against::Has(SkillKind::Weapon)]));
            }
            Some("below 50% health") if deed.to == To::Target => {
                return Some(deed.against([Against::HealthBelow(50)]));
            }
            Some("same as damage prevented, at most this") => {
                let most = self.points(effect);
                return Some(deed.for_each(Each::Points(1), Per::DamageKeptOff, most));
            }
            // It says which skills or what kind of hit
            Some(_) if effect.what == "disable" && is_about_skills(effect) => return Some(deed),
            Some("hit by physical damage") => return Some(deed),
            _ => {}
        }
        let sense = match effect.only_if.as_deref() {
            None => Sense::Always,
            Some(text) => words::sense(text)?,
        };
        Some(match sense {
            Sense::Always => deed,
            Sense::If(only_if) => deed.only_if(only_if),
            Sense::While(when) => deed.only_if(OnlyIf::Own(when)),
            Sense::Count { each, of, most } => {
                let own = self.points(effect);
                let times = self.number(&effect.times).map(|it| it as u32);
                // `66% of attack damage, at most this`, where the times are those of the enchantment
                let most = match of {
                    Per::Damage if each.is_some() => own,
                    _ => most.or(times).or(own.filter(|_| each.is_some())),
                };
                let each = each
                    .or(own.map(Each::Points))
                    .or(match effect.what.as_str() {
                        "remove_condition" => Some(Each::Points(1)),
                        _ => None,
                    })?;
                deed.for_each(each, of, most)
            }
        })
    }

    /// Everything that a trap does waits until somebody walks into it.
    fn of_trap(&mut self, effect: &Effect) -> Option<()> {
        let deed = Deed::new(self.more_does(effect)?, self.more_to(effect)?);
        let deed = self.counted(effect, deed)?.against(all_against(effect)?);
        match effect.on.as_deref() {
            Some("trap triggered" | "trap triggers") | None => self.trap.push(deed),
            Some("each second after trap triggered") => {
                let times = self.number(&effect.times);
                let times = times.or(self.lasts(effect).map(|it| it.as_secs_f32()))?;
                // It goes off a second after somebody came. In recordings the first hit of Spike Trap comes together with that of
                // Viper's Nest, and the second one a second later
                self.trap.push(deed.clone());
                for second in 1..times as u64 {
                    self.trap.push(after(second, deed.clone()));
                }
            }
            Some(_) => return None,
        }
        Some(())
    }

    pub fn in_zone(&mut self, is_for: ZoneFor, lasts: Duration) -> &mut Stay {
        let place = match self.zones.iter().position(|(it, _)| *it == is_for) {
            Some(place) => place,
            None => {
                self.zones.push((is_for, Stay::new(lasts)));
                self.zones.len() - 1
            }
        };
        &mut self.zones[place].1
    }

    /// What a well or a ward gives those in it.
    fn of_zone(&mut self, effect: &Effect) -> Option<()> {
        if !effect.against.is_empty() || effect.on.is_some() {
            return None;
        }
        let is_for = zone_for(effect)?;
        let gives = self.more_gives(effect)?;
        let lasts = self.lasts(effect)?;
        let stay = self.in_zone(is_for, lasts);
        *stay = gives.into_iter().fold(stay.clone(), Stay::gives);
        Some(())
    }

    /// How long something stays that comes of this effect. Some do not say it themselves.
    pub fn stays_for(&self, effect: &Effect) -> Option<Duration> {
        // That of a condition is only for the condition
        let is_of_result =
            |it: &Effect| matches!(it.what.as_str(), "condition" | "disable" | "knock_down");
        let own = self.lasts(effect).filter(|_| !is_of_result(effect));
        let during = effect.on.as_deref().and_then(|on| {
            let on = on.strip_suffix(" or on death").unwrap_or(on);
            let words = ["during ", "within ", "after "];
            let (_, text) = words.iter().find_map(|word| on.split_once(word))?;
            let seconds = text.strip_suffix(" seconds")?.parse().ok()?;
            Some(Duration::from_secs(seconds))
        });
        let known = self.stays.iter().map(|(_, stay)| stay.lasts()).max();
        let others = self.skill.does.iter().filter(|it| !is_of_result(it));
        let others = others.filter_map(|it| self.lasts(it)).max();
        let is_kept = self.skill.upkeep.is_some_and(|pips| pips != 0.0)
            || matches!(
                self.kind,
                SkillKind::Enchantment | SkillKind::Weapon | SkillKind::Preparation
            )
            || self.is_always_there();
        own.or(during)
            .or(known)
            .or(others)
            .or(is_kept.then_some(UNTIL_REMOVED))
    }

    /// Some creatures have something all the time that the wiki calls a skill.
    fn is_always_there(&self) -> bool {
        self.kind == SkillKind::Other
            && self.skill.recharge.unwrap_or(0.0) == 0.0
            && self.skill.activation.unwrap_or(0.0) == 0.0
    }

    /// Whom an effect is for, with more words than [`Self::to`] knows.
    pub fn more_to(&self, effect: &Effect) -> Option<To> {
        let is_trap = self.kind == SkillKind::Trap;
        let reach = match effect.area.as_deref() {
            None => None,
            Some(area) => Some(range_of(area)?),
        };
        let most = self.number(&effect.targets).map(|count| count as usize);
        let is_around_self = match effect.around.as_deref() {
            Some(around) => around == "self",
            None => self.aim == Aim::Own,
        };
        let foes = |range| To::FoesNear { range, most };
        Some(match (effect.to.as_deref(), reach) {
            (Some("foes"), Some(range)) if is_trap => To::FoesAround {
                range,
                with_target: true,
                most,
            },
            (Some("foes"), Some(range)) if is_around_self => foes(range),
            (Some("foes"), None) if effect.only_if.as_deref() == Some("in range") => {
                foes(range::exact::NEARBY)
            }
            (Some("foes"), None) if effect.only_if.as_deref() == Some("nearest foe") => {
                To::NearestFoe(range::exact::EARSHOT)
            }
            (Some("allies" | "party"), Some(range)) if is_trap => To::AlliesAround(range),
            (Some("allies"), Some(range)) if effect.around.as_deref() == Some("target") => {
                To::AlliesAround(range)
            }
            (Some("allies"), Some(range)) => To::Allies(range),
            (Some("party"), Some(range)) => To::Party(range),
            (Some("party"), None) => To::Party(range::exact::PARTY),
            (Some("minions"), range) => To::Minions(range.unwrap_or(range::exact::SPIRIT)),
            _ => self.to(effect)?,
        })
    }

    /// Everything that [`Self::effect`] does not know.
    pub fn more(&mut self, effect: &Effect) -> Option<()> {
        let what = effect.what.as_str();
        let on = effect.on.as_deref();
        let only_if = effect.only_if.as_deref();
        if what == "ends" {
            self.ends = Some(words::ends_when(only_if?)?);
            return Some(());
        }
        if self.spirit.is_some() {
            return self.more_of_spirit(effect);
        }
        if [on, only_if]
            .iter()
            .flatten()
            .any(|it| ITS_ALLIES.contains(it))
        {
            return self.of_failing(effect);
        }
        let is_attack = self.kind == SkillKind::Attack;
        let is_at_once = effect.lasts.is_none() && matches!(on, None | Some("hit"));
        if is_at_once && let Some(does) = self.of_the_blow(effect, is_attack) {
            let deed = self.counted(effect, Deed::new(does, To::Target))?;
            self.deeds.push(deed.against(all_against(effect)?));
            return Some(());
        }
        if what == "damage_percent" && is_at_once && !effect.against.is_empty() {
            return self.more_damage_against(effect);
        }
        let is_while_it_stays = matches!(
            on,
            None | Some(
                "hit"
                    | "each hit"
                    | "next attack"
                    | "next attack skill"
                    | "next spell"
                    | "attack"
                    | "struck"
                    | "next knock down"
            )
        );
        if (!is_attack || !is_at_once)
            && is_while_it_stays
            && let Some(gives) = self.more_gives(effect)
        {
            return self.give(effect, &gives);
        }
        let does = self.more_does(effect)?;
        self.do_when(effect, does)
    }

    /// What is special about the damage of this skill itself.
    fn of_the_blow(&self, effect: &Effect, is_attack: bool) -> Option<Does> {
        let number = self.number(&effect.amount);
        Some(match effect.what.as_str() {
            "armor_penetration" => Does::Pierce(number? as u32),
            _ if !is_attack => return None,
            "unblockable" => Does::Unblockable,
            "critical_hit" => Does::Critical,
            "damage_percent" if effect.less => Does::StrikePercent(-number? as i32),
            "damage_percent" => Does::StrikePercent(number? as i32),
            "double_strike" => Does::Twice,
            "damage_type" => Does::StrikeAs(damage_kind(kind_named(effect)?)),
            _ => return None,
        })
    }

    /// The next spell of a foe on its own side comes to nothing.
    fn of_failing(&mut self, effect: &Effect) -> Option<()> {
        let lasts = self.stays_for(effect)?;
        if effect.what == "fail" {
            let stay = self.stay(To::Target, lasts);
            *stay = stay.clone().gives(Gives::SpellOnAllyFails);
            return Some(());
        }
        let deed = Deed::new(self.more_does(effect)?, self.more_to(effect)?);
        let stay = self.stay(To::Target, lasts);
        *stay = stay.clone().on(When::SpellFailed, deed);
        Some(())
    }

    /// Something that somebody has as long as it stays.
    fn give(&mut self, effect: &Effect, gives: &[Gives]) -> Option<()> {
        let only_if = effect.only_if.as_deref();
        let sense = match only_if {
            None => Sense::Always,
            Some(text) => match words::sense(text) {
                Some(sense @ (Sense::While(_) | Sense::Always)) => sense,
                Some(Sense::If(only_if)) => return self.give_if(effect, gives, only_if),
                Some(_) => return None,
                // What the gift itself is about
                None if words::which(text).is_some() || is_about_damage(text) => Sense::Always,
                None => return None,
            },
        };
        if !effect.against.is_empty() {
            let is_plain = sense == Sense::Always;
            return is_plain.then(|| self.give_if(effect, gives, OnlyIf::Always))?;
        }
        let next = match (effect.on.as_deref(), only_if) {
            (Some("next spell"), _) => Some(When::Uses(Which::Spells)),
            (Some("next attack" | "next attack skill"), _) => Some(When::Hits),
            (Some("next knock down"), _) => Some(When::KnockedDown),
            (_, Some(text)) if text.starts_with("next") || text.starts_with("your next") => {
                Some(When::Uses(words::which(text)?))
            }
            _ => None,
        };
        let times = self.number(&effect.times).map(|it| it as u32);
        let counts = match (times, next) {
            (None, None) => None,
            (times, next) => {
                let first = gives.first()?;
                Some((times.unwrap_or(1), next.unwrap_or(counted_by(first))))
            }
        };
        let lasts = self.stays_for(effect)?;
        let to = self.more_to(effect)?;
        let stay = self.stay(to, lasts);
        for gives in gives {
            *stay = match sense {
                Sense::While(when) => stay.clone().gives_while(when, *gives),
                _ => stay.clone().gives(*gives),
            };
        }
        if let Some((times, when)) = counts {
            *stay = stay.clone().counted(times, when);
        }
        Some(())
    }

    /// Something that stays only if the skill has done something or finds something so.
    fn give_if(&mut self, effect: &Effect, gives: &[Gives], only_if: OnlyIf) -> Option<()> {
        let to = self.more_to(effect)?;
        // The same skill leaves only one thing on somebody
        let is_alone = self.stays.iter().all(|(it, _)| *it != to);
        let lasts = self
            .lasts(effect)
            .filter(|_| is_alone && matches!(effect.on.as_deref(), None | Some("hit")))?;
        let stay = gives
            .iter()
            .fold(Stay::new(lasts), |stay, it| stay.gives(*it));
        let deed = Deed::new(Does::Leaves(stay), to);
        let deed = deed.only_if(only_if).against(all_against(effect)?);
        self.deeds.push(deed);
        Some(())
    }

    /// One thing, at once or each time that something happens.
    fn do_when(&mut self, effect: &Effect, does: Does) -> Option<()> {
        let is_attack = self.kind == SkillKind::Attack;
        let to = match effect.what.as_str() {
            "cost" => To::Own,
            _ => self.more_to(effect)?,
        };
        let deed = self
            .counted(effect, Deed::new(does, to))?
            .against(all_against(effect)?);
        let times = self.number(&effect.times).map(|it| it as u32);
        // Such as the next hit after a stance, and not the arrival of this skill
        let is_later_hit = times.is_some() && !is_attack;
        let on = effect.on.as_deref();
        let at_once = match on {
            None => Some(deed.clone()),
            Some("hit") if !is_later_hit => Some(deed.clone()),
            Some("block" | "this attack is blocked") if is_attack => {
                Some(deed.clone().only_if(OnlyIf::Blocked))
            }
            Some("critical hit") if is_attack => Some(deed.clone().only_if(OnlyIf::Critical)),
            Some("fails to hit" | "attack fails to hit" | "miss") if is_attack => {
                Some(deed.clone().only_if(OnlyIf::Fails))
            }
            Some("interrupt") => Some(match deed.only_if {
                OnlyIf::Always => deed.clone().only_if(OnlyIf::Interrupted),
                _ => deed.clone(),
            }),
            _ => None,
        };
        // Several of them fly at once
        if on == Some("each projectile hit") && self.kind.is_spell() {
            for _ in 0..times.unwrap_or(1) {
                self.deeds.push(deed.clone());
            }
            return Some(());
        }
        if let Some(deed) = at_once {
            self.deeds.push(deed);
            return Some(());
        }
        let on = on?;
        if let Some(step) = seconds_between(on) {
            let all = self.stays_for(effect).filter(|it| *it < UNTIL_REMOVED)?;
            self.does_each(effect, step, all, deed);
            return Some(());
        }
        let by_hit = effect.only_if.as_deref() == Some("hit by physical damage");
        let (whens, limit) = words::when(if by_hit { "hit by physical damage" } else { on })?;
        let lasts = self.stays_for(effect)?;
        let (holder, gets) = self.holder_of(effect, to, &deed.what, &whens);
        let deed = Deed { to: gets, ..deed };
        let first = *whens.first()?;
        let stay = self.stay(holder, lasts);
        for when in whens {
            *stay = stay.clone().on(when, deed.clone());
        }
        if let Some(times) = limit.or(times) {
            *stay = stay.clone().counted(times, first);
        }
        Some(())
    }

    /// Who has the thing on that waits for something, and who gets what comes of it.
    fn holder_of(&self, effect: &Effect, to: To, does: &Does, whens: &[When]) -> (To, To) {
        let is_hex = self.kind == SkillKind::Hex;
        let user = match self.aim {
            Aim::Own => To::Own,
            _ => To::Target,
        };
        // A hex on several, each of whom pays for what it does itself
        let is_own_doing = whens.iter().all(|when| {
            matches!(
                when,
                When::Attacks | When::HurtBy(_) | When::UsesSkill | When::Uses(_) | When::Fails
            )
        });
        // The attack of somebody hits, or somebody hits it
        let is_between_two = whens.iter().any(|when| {
            matches!(
                when,
                When::Hits
                    | When::HitsWithSkill
                    | When::HitsCritically
                    | When::HitByAttack
                    | When::Blocks
                    | When::IsBlocked
                    | When::Kills
                    | When::KeepsOffHex
                    | When::UsesOnFoe(_)
                    | When::UsesOnAlly(_)
            )
        });
        // Whatever it does, it is for the one that the skill was used on
        let is_for_target = whens
            .iter()
            .any(|when| matches!(when, When::UsesOnFoe(_) | When::UsesOnAlly(_)));
        match to {
            // https://wiki.guildwars.com/wiki/Depravity: "that foe and one nearby foe"
            To::FoesAround {
                range,
                most: Some(most),
                ..
            } if is_hex => (user, To::SomeAroundHolder { range, most }),
            To::FoesAround { .. } if is_hex && is_own_doing => (to, To::Holder),
            // Around the one that is hit
            To::FoesAround { range, most, .. } | To::FoesNear { range, most }
                if is_between_two && effect.around.as_deref() == Some("target") =>
            {
                let with_target = false;
                (
                    user,
                    To::FoesAround {
                        range,
                        with_target,
                        most,
                    },
                )
            }
            To::FoesAround { range, .. } | To::FoesNear { range, .. } => {
                let with_holder = is_hex;
                (user, To::FoesAroundHolder { range, with_holder })
            }
            to @ (To::Party(_) | To::Allies(_)) => (to, To::Holder),
            To::Target => {
                let is_for_other = effect.to.as_deref() == Some("attacker")
                    || is_for_target
                    || is_between_two && !is_hex && is_harmful(does);
                (user, if is_for_other { To::Target } else { To::Holder })
            }
            other => (user, other),
        }
    }

    /// The damage before it is so many percent more against some.
    fn more_damage_against(&mut self, effect: &Effect) -> Option<()> {
        let percent = self.number(&effect.amount).filter(|it| *it > 0.0)?;
        let last = self.deeds.last()?.clone();
        let Does::Damage(points, kind) = last.what else {
            return None;
        };
        let more = (points as f32 * percent / 100.0).round() as u32;
        let what = Does::Damage(more, kind);
        let deed = Deed { what, ..last }.against(all_against(effect)?);
        self.deeds.push(deed);
        Some(())
    }

    /// Everybody in the range of a spirit gets something, or something happens when it dies.
    fn more_of_spirit(&mut self, effect: &Effect) -> Option<()> {
        if !effect.against.is_empty() {
            return None;
        }
        let only_if = effect.only_if.as_deref();
        if effect.on.as_deref() == Some("spirit death") {
            let is_by_second = only_if.is_some_and(|it| it.starts_with("per second"));
            let most = only_if.and_then(|it| it.split_once("at most "));
            let most = most.and_then(|(_, it)| it.split(' ').next()?.parse().ok());
            let does = self.more_does(effect)?;
            let range = range_of(effect.area.as_deref()?)?;
            let to = match zone_for(effect)? {
                ZoneFor::Allies => To::AlliesAround(range),
                _ => To::FoesAround {
                    range,
                    with_target: true,
                    most: None,
                },
            };
            let spirit = self.spirit.take()?;
            let deed = match self.points(effect) {
                Some(points) if is_by_second => {
                    Deed::new(does, to).for_each(Each::Points(points), Per::SecondAlive, most)
                }
                _ => Deed::new(does, to),
            };
            self.spirit = Some(spirit.when_dies(deed));
            return Some(());
        }
        if let Some(on) = effect
            .on
            .as_deref()
            .filter(|on| SPIRIT_ATTACKS.contains(on))
        {
            let does = self
                .more_does(effect)
                .filter(|_| only_if.is_none() && !on.is_empty())?;
            let spirit = self.spirit.take()?;
            self.spirit = Some(spirit.attacks(does));
            return Some(());
        }
        let is_known = only_if.is_none_or(|text| {
            let is_plain = text.contains("spirit") || text.contains("in range");
            (is_plain || words::which(text).is_some()) && !text.contains("for each")
        });
        if !is_known {
            return None;
        }
        let is_for = zone_for(effect)?;
        let stay = Stay::new(UNTIL_REMOVED);
        let stay = match effect.on.as_deref() {
            Some(on) => {
                let (whens, _) = words::when(on)?;
                let deed = Deed::new(self.more_does(effect)?, To::Holder);
                let add = |stay: Stay, when: When| stay.on(when, deed.clone());
                whens.into_iter().fold(stay, add)
            }
            None => self.more_gives(effect)?.into_iter().fold(stay, Stay::gives),
        };
        let spirit = self.spirit.take()?;
        self.spirit = Some(spirit.zone(is_for, stay));
        Some(())
    }

    /// What it changes as long as it stays, with more words than [`Self::gives`] knows.
    pub fn more_gives(&self, effect: &Effect) -> Option<Vec<Gives>> {
        let number = self.number(&effect.amount);
        let signed = number.map(|it| if effect.less { -it.abs() } else { it });
        let points = signed.map(|it| it as i32);
        let percent = number.map(|it| it.abs() as u32);
        let of = effect.of.as_deref();
        let only_if = effect.only_if.as_deref();
        let which = || match of.or(only_if) {
            Some(text) => words::which(text),
            None => Some(Which::All),
        };
        let gives = match effect.what.as_str() {
            "armor" => armor_against(only_if, points?)?,
            "faster_move" => Gives::FasterMove(percent?),
            "faster_attack" => Gives::FasterAttack(percent?),
            "faster_casting" => Gives::FasterCast(which()?, percent?),
            "slower_casting" => Gives::SlowerCast(which()?, percent?),
            "faster_recharge" => Gives::FasterRecharge(which()?, percent?),
            "slower_recharge" => Gives::SlowerRecharge(which()?, percent?),
            // Below 0 it is more
            "cheaper_skills" if only_if.is_some_and(|it| it.contains("percent")) => {
                Gives::CheaperPercent(which()?, points?)
            }
            "cheaper_skills" => Gives::Cheaper(which()?, points?),
            "max_health" => Gives::Health(points?),
            "energy_regeneration" => Gives::EnergyPips(signed?),
            "fail" if only_if == Some("cannot cast spells") => Gives::Cannot(Which::Spells),
            "cost" if effect.text.as_deref() == Some("cannot attack") => Gives::NoAttacks,
            "cost" if effect.text.as_deref() == Some("you cannot cast spells") => {
                Gives::Cannot(Which::Spells)
            }
            "immune" => Gives::Immune(words::immune(of?)?),
            "miss" => Gives::Miss(percent?),
            "unblockable" => Gives::Unblockable,
            "armor_penetration" => Gives::Pierce(percent?),
            "critical_hit" => Gives::Critical(percent.unwrap_or(100)),
            "damage_percent" => match only_if {
                Some(text) if text.contains("attack") => Gives::StrikePercent(points?),
                None | Some("skills") => Gives::DealsPercent(points?),
                Some(_) => return None,
            },
            // Of the usual damage, so 200 is twice as much
            "damage_taken_percent" if only_if.is_none() => match percent? {
                part @ ..100 => Gives::LessDamage(100 - part),
                part => Gives::MoreDamage(part - 100),
            },
            "damage_limit" => Gives::Limit(percent?),
            "less_damage_taken" if only_if == Some("damage and life stealing") => {
                Gives::LessPointsAndStolen(percent?)
            }
            "less_damage_taken" => Gives::LessPoints(percent?),
            "less_damage_taken_percent" => {
                match only_if.and_then(|it| it.strip_suffix(" damage")) {
                    Some(name) => match damage_kind(name) {
                        DamageKind::Other => return None,
                        kind => Gives::LessDamageOf(kind, percent?),
                    },
                    None => Gives::LessDamage(percent?),
                }
            }
            "not_targeted_by_spells" => Gives::Immune(Immune::Spells),
            "damage_type" => Gives::StrikeAs(damage_kind(kind_named(effect)?)),
            "more_adrenaline" => Gives::MoreAdrenaline(points?),
            "longer_effects" => return longer(of?, points?),
            "shorter_effects" => return longer(of?, -points?.abs()),
            "other" => match effect.text.as_deref()? {
                "next damage or life steal becomes healing, up to this amount" => {
                    Gives::TurnsToHealth(percent?)
                }
                "foe cannot gain adrenaline" | "foes cannot gain adrenaline" => {
                    Gives::MoreAdrenaline(-100)
                }
                "your Healing Prayers spells heal for 50% more" => {
                    Gives::HealsMore("Healing Prayers", 50)
                }
                "cannot attack" => Gives::NoAttacks,
                "cannot block" => Gives::NoBlock,
                "cannot land critical hits" => Gives::NoCritical,
                "cannot be the target of enchantments" => Gives::Immune(Immune::Enchantments),
                "building adrenaline takes twice as long" => Gives::MoreAdrenaline(-50),
                "non-spirit creatures receive 20% less healing" => Gives::MoreHealing(-20),
                "cannot use shouts or chants" => Gives::Cannot(Which::Kind(SkillKind::Shout)),
                "gets 50 percent less benefit from healing" => Gives::MoreHealing(-50),
                "receives 20% less benefit from healing" => Gives::MoreHealing(-20),
                "receives 25% less benefit from healing" => Gives::MoreHealing(-25),
                "gains this percent more Health when healed"
                | "gains this percent more Health when healed, while maintained" => {
                    Gives::MoreHealing(points?)
                }
                "gains only two thirds health from healing skills" => Gives::MoreHealing(-33),
                "signets take twice as long to activate" => {
                    Gives::SlowerCast(Which::Kind(SkillKind::Signet), 100)
                }
                "you take this percentage of normal damage" => {
                    Gives::MoreDamage(percent?.saturating_sub(100))
                }
                _ => return None,
            },
            _ => self.gives(effect)?,
        };
        Some(vec![gives])
    }

    /// What it does at once, with more words than [`Self::does`] knows.
    pub fn more_does(&mut self, effect: &Effect) -> Option<Does> {
        let points = self.points(effect);
        let times = self.number(&effect.times).map(|it| it as u32);
        Some(match effect.what.as_str() {
            "knock_down" => {
                // Otherwise it is how long somebody can be knocked down by it
                let is_once = matches!(
                    effect.on.as_deref(),
                    None | Some("hit" | "end" | "trap triggered")
                );
                let lies = self.lasts(effect).filter(|_| is_once);
                Does::KnockDown(lies.unwrap_or(LIES_FOR))
            }
            // Without a number it is as much as a hit gives
            "adrenaline_gain" => Does::GainAdrenaline(points.unwrap_or(1)),
            "adrenaline_loss" => Does::LoseAdrenaline(points.unwrap_or(ALL_ADRENALINE)),
            "remove_stance" => Does::RemoveKind(SkillKind::Stance, 1),
            "remove_enchantment" if points.is_some_and(|count| count != 1) => {
                Does::RemoveKind(SkillKind::Enchantment, points?)
            }
            "remove_hex" if points.is_some_and(|count| count != 1) => {
                Does::RemoveKind(SkillKind::Hex, points?)
            }
            "remove_condition" => {
                let only = match effect.of.as_deref() {
                    Some(name) => Some(condition(name)?),
                    None => None,
                };
                Does::RemoveCondition(points.or(times).unwrap_or(u32::MAX), only)
            }
            "shadow_step" => {
                let is_there = match effect.only_if.as_deref() {
                    None => self.aim == Aim::Foe,
                    Some(text) => {
                        let to_it = ["the target", "target foe", "another targeted ally"];
                        !text.contains("away") && to_it.iter().any(|it| text.contains(it))
                    }
                };
                let is_own = effect.to.as_deref() == Some("self");
                return (is_there && is_own).then_some(Does::StepToTarget);
            }
            "disable" => Does::Disable(disabled(effect)?, self.lasts(effect)?),
            "recharge_skills" => Does::Recharge(words::which(effect.of.as_deref()?)?, 100),
            "faster_recharge" if effect.lasts.is_none() => Does::Recharge(Which::This, points?),
            "cost" => self.cost(effect)?,
            "other" => match effect.text.as_deref()? {
                GIVES_CONDITIONS => Does::GiveConditions(points.unwrap_or(u32::MAX)),
                "attack deals no damage" => Does::StrikePercent(-100),
                "attack strikes all adjacent foes" | "attacks all adjacent foes" => {
                    Does::StrikeAll(range::exact::ADJACENT)
                }
                _ => self.does(effect)?,
            },
            _ => self.does(effect)?,
        })
    }

    /// What somebody pays besides energy and adrenaline.
    fn cost(&self, effect: &Effect) -> Option<Does> {
        let points = self.points(effect);
        let text = effect.text.as_deref()?;
        if let Some(seconds) = text.strip_prefix("disables your signets for ") {
            let seconds = seconds.strip_suffix(" seconds")?.parse().ok()?;
            let signets = Which::Kind(SkillKind::Signet);
            return Some(Does::Disable(signets, Duration::from_secs(seconds)));
        }
        Some(match text {
            _ if text.starts_with("all adrenaline") || text.starts_with("lose all adrenaline") => {
                Does::LoseAdrenaline(ALL_ADRENALINE)
            }
            "removes one of your Dervish enchantments"
            | "lose one Dervish enchantment"
            | "removes one Dervish enchantment"
            | "removes a Dervish enchantment" => {
                Does::RemoveKindOf(SkillKind::Enchantment, 1, gw_core::Profession::Dervish)
            }
            "you lose all enchantments" => Does::RemoveKind(SkillKind::Enchantment, u32::MAX),
            "all your preparations are removed" => Does::RemoveKind(SkillKind::Preparation, 1),
            "you lose half your current Health" | "lose half your health" => Does::LosePart(50),
            "lose 1 energy each time" => Does::LoseEnergy(1),
            "lose health" => Does::LoseHealth(points?),
            "lose energy" => Does::LoseEnergy(points?),
            _ => return None,
        })
    }

    /// Of what a skill pays back of the energy that another one costs: attunements and the like.
    pub fn pays_back(&mut self, effect: &Effect) -> Option<()> {
        let text = effect.text.as_deref()?;
        let does = match text {
            "gain this percent of the skill's Energy cost as Energy"
            | "regain 30% of the skill's base Energy cost" => Does::GainEnergy(0),
            "heals this percent of the spell's Energy cost" => Does::Heal(0),
            _ => return None,
        };
        // It is in the text where it is no number
        let percent = self.points(effect).unwrap_or(30);
        let (whens, _) = words::when(effect.on.as_deref()?)?;
        let lasts = self.stays_for(effect)?;
        // https://wiki.guildwars.com/wiki/Air_Attunement: "The amount of energy regained is rounded", so 2 of 5 and 5 of 15 besides
        // the point that always comes. https://wiki.guildwars.com/wiki/Aura_of_Restoration: "considers only the base cost"
        let each = match does {
            Does::GainEnergy(_) => Each::Rounded(percent),
            _ => Each::Percent(percent),
        };
        let deed = Deed::new(does, To::Own).for_each(each, Per::BaseCost, None);
        let stay = self.stay(To::Own, lasts);
        for when in whens {
            *stay = stay.clone().on(when, deed.clone());
        }
        Some(())
    }

    /// What was put together from several effects.
    pub fn end_more(&mut self) {
        if !self.trap.is_empty() {
            let trap = std::mem::take(&mut self.trap);
            self.deeds.push(Deed::new(Does::Lay(trap), To::Own));
        }
        for (is_for, stay) in std::mem::take(&mut self.zones) {
            let zone = Zone {
                range: range::exact::AREA,
                lasts: stay.lasts(),
                is_for,
                stay,
            };
            // A well is where the corpse was, and a ward around whoever makes it
            let at = match self.kind {
                SkillKind::Well => To::Target,
                _ => To::Own,
            };
            self.deeds.push(Deed::new(Does::Place(zone), at));
        }
        let upkeep = self.skill.upkeep.unwrap_or(0.0).abs() as u32;
        for (_, stay) in &mut self.stays {
            if let Some((times, when)) = self.ends {
                *stay = stay.clone().counted(times, when);
            }
            *stay = stay.clone().upkeep(upkeep);
        }
    }
}

pub fn after(seconds: u64, deed: Deed) -> Deed {
    let later = Does::Later(Duration::from_secs(seconds), vec![deed]);
    Deed::new(later, To::Target)
}

fn seconds_between(on: &str) -> Option<u64> {
    if on == "each second" {
        return Some(1);
    }
    let text = on.strip_prefix("every ")?.strip_suffix(" seconds")?;
    text.parse().ok().filter(|it| *it > 0)
}

/// `None` if one of them is not simulated.
pub fn all_against(effect: &Effect) -> Option<Vec<Against>> {
    effect.against.iter().map(|it| against(it)).collect()
}

fn range_of(area: &str) -> Option<f32> {
    Some(match area {
        "adjacent" => range::exact::ADJACENT,
        "nearby" => range::exact::NEARBY,
        "in the area" => range::exact::AREA,
        "earshot" => range::exact::EARSHOT,
        "spirit range" => range::exact::SPIRIT,
        _ => return None,
    })
}

fn zone_for(effect: &Effect) -> Option<ZoneFor> {
    Some(match effect.to.as_deref()? {
        "allies" | "party" => ZoneFor::Allies,
        "foes" => ZoneFor::Foes,
        "other" => ZoneFor::All,
        _ => return None,
    })
}

fn kind_named(effect: &Effect) -> Option<&str> {
    effect.of.as_deref().or(effect.damage.as_deref())
}

fn is_harmful(does: &Does) -> bool {
    matches!(
        does,
        Does::Damage(..)
            | Does::StealHealth(_)
            | Does::LoseHealth(_)
            | Does::LoseEnergy(_)
            | Does::LoseAdrenaline(_)
            | Does::KnockDown(_)
            | Does::Interrupt { .. }
            | Does::RemoveEnchantment
            | Does::RemoveKind(..)
            | Does::Leaves(_)
    )
}

fn disabled(effect: &Effect) -> Option<Which> {
    let on = effect.on.as_deref().unwrap_or("");
    Some(match (effect.of.as_deref(), effect.only_if.as_deref()) {
        _ if on.starts_with("next skill use") || on == "skill use" || on == "next spell" => {
            Which::LastUsed
        }
        (Some("the interrupted skill"), _) => Which::Interrupted,
        (Some(of), _) => words::which(of)?,
        (None, Some(text)) if text.contains("interrupted") || text.starts_with("that skill") => {
            Which::Interrupted
        }
        (None, Some(text)) => words::which(text)?,
        (None, None) if on == "interrupt" => Which::Interrupted,
        (None, None) => Which::All,
    })
}

/// Whether what follows is only which skills are disabled.
fn is_about_skills(effect: &Effect) -> bool {
    let text = effect.only_if.as_deref();
    let is_after = |it: &str| it.contains("interrupted") || it.starts_with("that skill");
    disabled(effect).is_some() && text.is_some_and(|it| !is_after(it) && !it.contains("Overcast"))
}

fn armor_against(only_if: Option<&str>, points: i32) -> Option<Gives> {
    let Some(text) = only_if else {
        return Some(Gives::Armor(points));
    };
    if text.contains("elemental damage") {
        return Some(Gives::ArmorAgainstElements(points));
    }
    if text.contains("physical") || text.contains("projectile") {
        return Some(Gives::ArmorAgainst(DamageKind::Physical, points));
    }
    match text.strip_prefix("against ") {
        Some(rest) => match damage_kind(rest.strip_suffix(" damage")?) {
            DamageKind::Other => None,
            kind => Some(Gives::ArmorAgainst(kind, points)),
        },
        None => Some(Gives::Armor(points)),
    }
}

/// Only for all conditions, hexes or enchantments, not for some of them.
fn longer(of: &str, percent: i32) -> Option<Vec<Gives>> {
    const SOME: [&str; 5] = ["Magic", "Ritualist", "Monk", "Dervish", "stances"];
    if SOME.iter().any(|word| of.contains(word)) {
        return None;
    }
    let all = [
        ("conditions", Gives::ConditionsLonger(percent)),
        ("hexes", Gives::HexesLonger(percent)),
        ("enchantments", Gives::EnchantmentsLonger(percent)),
    ];
    let those = all.into_iter().filter(|(name, _)| of.contains(name));
    let those: Vec<_> = those.map(|(_, gives)| gives).collect();
    (!those.is_empty()).then_some(those)
}

/// What uses up something that works only so often.
fn counted_by(gives: &Gives) -> When {
    match gives {
        Gives::LessPoints(_) | Gives::LessPointsAndStolen(_) => When::Lessened,
        Gives::LessDamage(_) | Gives::Limit(_) => When::Hurt,
        Gives::Block(_) => When::Blocks,
        Gives::Immune(_) => When::KnockedDown,
        Gives::FasterCast(which, _)
        | Gives::SlowerCast(which, _)
        | Gives::Cheaper(which, _)
        | Gives::CheaperPercent(which, _)
        | Gives::FasterRecharge(which, _) => When::Uses(*which),
        _ => When::Hits,
    }
}

/// Such as `against physical damage`: the gift is for that alone, and says so.
fn is_about_damage(text: &str) -> bool {
    text.starts_with("against elemental damage")
        || text.starts_with("against physical damage")
        || text.starts_with("against projectile attacks")
        || text.ends_with(" damage") && !text.contains("from")
        || matches!(
            text,
            "attacks" | "skills" | "percent of max Health per attack or spell"
        )
}
