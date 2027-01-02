//! Fighting by the rules of the game, for those who have a [`crate::fight::Fighter`].

use std::f32::consts::TAU;
use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use gw_core::{Agent, AgentId, FightMessage, Position, Told, math, range};

use super::choose::{Looked, SAME_FIGHT, begins_to_attack, is_hex};
use super::contagion::is_of_same_kind;
use super::shots::lands_after;
use super::units::{Due, Mark, shown_of};
use super::{Happened, THINK, TICK, World};
use crate::fight::{
    AddedArmor, Against, Condition, DamageKind, Deed, Does, ELEMENTS, Each, Fighter, Gives, Goes,
    Guard, Immune, Laid, LaidWhat, LaidZone, Minion, OnlyIf, Pending, Per, Piece, SecondStrike,
    SkillKind, Spirit, Stay, Staying, To, Trap, Unmet, When, Which, While, ZoneFor,
    whole_seconds_of,
};
use crate::ms;
use crate::scenario::{Effect, SimSkill};
use crate::sides::Side;
use crate::skills;
use crate::stuff::Tool;
use crate::unit::{Doing, MinionState, Role, SpiritState, Swing, Unit};

/// What a shrine gives those it brings back: https://wiki.guildwars.com/wiki/Untouchable
const UNTOUCHABLE: gw_core::SkillId = gw_core::SkillId(1704);
/// Between two attacks of a spirit, and how long it aims.
// Measured with 11,911 attacks in recordings of five maps. All five gave nearly the same time. It shot 0.82 s
// after the beginning in the middle of 15,653
const SPIRIT_ATTACK_TIME: Duration = ms(2_000);
/// How long a spirit takes to appear: https://wiki.guildwars.com/wiki/Binding_ritual.
const SPIRIT_APPEARS: Duration = ms(1_000);
/// How long after it was made a spirit can attack. The wiki has nothing about it, and recorded ones began after 2.1 to 2.4 s.
const SPIRIT_WAITS: Duration = ms(2_100);
/// A spirit without a target looks for one this often, and finds it with this chance. The wiki has nothing about it. In
/// recordings of six maps, 1,180 attacks followed after the last target had died: 40% on time, and the others 0.5, 1 or 1.5 s
/// late. 4,591 attacks on the same target as before were on time.
const SPIRIT_LOOKS: (Duration, f32) = (ms(500), 0.45);
const SPIRIT_AIMS: Duration = ms(820);
/// Of the attacks of spirits. The wiki says that they can be critical, but not how often. Recorded are 123 of 2,343 on Kappas, which
/// were hit as if they had no shell.
const CRITICALS_OF_SPIRITS: f32 = 0.05;
/// More arrows than this do not count.
pub(super) const MOST_PIPS: f32 = 10.0;
/// What takes armor away does not go below this.
const LEAST_BY_LESS_ARMOR: i32 = 60;
/// https://wiki.guildwars.com/wiki/Cracked_Armor
const CRACKED: i32 = 20;
/// From whoever has the scythe to those that it strikes besides the target.
const REACH_OF_SCYTHES: f32 = 180.0;
/// However many skills, consumables and parts of weapons give armor.
const MOST_BONUS_ARMOR: i32 = 25;
/// Attacks get at most so many percent faster. https://wiki.guildwars.com/wiki/Attack_speed
const MOST_FASTER_ATTACK: f32 = 0.67;
const MOST_SLOWER_ATTACK: f32 = 1.5;
/// A single skill can go beyond each of these, but several together cannot.
// https://wiki.guildwars.com/wiki/Effect_stacking, Speed_boost, Activation_time and Recharge_time
const MOST_FASTER_MOVE: f32 = 1.34;
const MOST_SLOWER_MOVE: f32 = 0.5;
const LEAST_HEALING: f32 = 0.6;
const ADRENALINE: (f32, f32) = (0.5, 2.0);
const MOST_FASTER_CAST: f32 = 0.75;
const MOST_SLOWER_CAST: f32 = 2.5;
const MOST_FASTER_RECHARGE: f32 = 0.5;
/// "Its effects will trigger if a foe walks in adjacent range of where it is placed". https://wiki.guildwars.com/wiki/Trap has also
/// "slightly smaller than nearby range", but recorded traps did nothing about those who stood 185 to 280 away.
const SETS_OFF_TRAP: f32 = range::exact::ADJACENT;
/// So long after the last one has come that near. In recordings 26 of 32 groups that walked over traps were hit 0.95 to 1.12 s after the
/// last of them had come, however long the first one had been there. The wiki does not know this.
const TRAP_WAITS: Duration = ms(1_000);
/// Those who are raised or summoned do not count earlier than this. 22 of 24 recorded traps under them went off 1.8 to 1.9 s after that.
const COUNTS_FOR_TRAPS: Duration = ms(900);
const TRAP_LASTS: Duration = Duration::from_secs(90);
/// Whoever steps to somebody at once stands this far from it. https://wiki.guildwars.com/wiki/Shadow_step has no number. After 31 of
/// 39 recorded steps of foes, with Death's Charge, Ride the Lightning and Dark Prison, it was 91 to 105.
pub(super) const BESIDE: f32 = 100.0;
/// What happens can make something else happen, such as damage for damage, but not forever.
const DEEPEST: u32 = 4;
/// Without fighting for so long, all adrenaline is gone. https://wiki.guildwars.com/wiki/Adrenaline
const LOSES_ADRENALINE: Duration = ms(25_000);
/// How near a foe has to be for a spirit to attack it, if both stand at the same height.
// https://wiki.guildwars.com/wiki/Attack_spirit: the range of a longbow
const SPIRITS_SHOOT: f32 = range::exact::LONGBOW;
/// So many of the party need less than this part of their health before a hero drops ashes that heal.
// https://wiki.guildwars.com/wiki/Protective_Was_Kaolai#Hero_Usage: "once three or more party members need healing". It has no number.
// With the third most wounded below 83% recorded heroes dropped them in 18 of 63 half seconds, and at 83 to 87% in 4 of 151
const DROPS_FOR: (usize, f32) = (3, 0.8);
/// These hexes do something for whoever has made them, and end when that one dies. Others that do so stay, such as Arcane Conundrum.
// https://wiki.guildwars.com/wiki/Death#Hexes_that_are_automatically_removed_when_the_caster_dies
const END_WITH_MAKER: [&str; 10] = [
    "Expose Defenses",
    "Insidious Parasite",
    "Life Siphon",
    "Life Transfer",
    "Mind Wrack",
    "Parasitic Bond",
    "Shivers of Dread",
    "Siphon Speed",
    "Siphon Strength",
    "Spinal Shivers",
];
/// No other skill takes so long to recharge.
const ONLY_BY_MORALE: Duration = Duration::from_secs(3_600);
/// For what does not come from a skill.
const NO_SKILL: gw_core::SkillId = gw_core::SkillId(0);
/// Boss morale. https://wiki.guildwars.com/wiki/Morale_Boost
const MORALE_OF_BOSS: i32 = 2;

/// What a skill has done so far while it does its deeds.
#[derive(Default)]
struct Done {
    /// The target was using one when this began.
    used_skill: bool,
    interrupted: bool,
    interrupted_spell: bool,
    /// Whose skill, and which.
    interrupted_skill: Option<(AgentId, usize)>,
    /// So many.
    removed: u32,
    /// By which skills that was there, without conditions.
    removed_skills: Vec<gw_core::SkillId>,
    interrupted_attack: bool,
    energy_lost: u32,
    health_lost: f32,
    /// What it does now takes the health of a spirit for something else.
    is_price: bool,
    /// So many.
    knocked_down: u32,
    blocked: bool,
    /// Percent of the armor that its damage does not count.
    pierces: u32,
}

impl Done {
    fn note(&mut self, removed: Option<gw_core::SkillId>) {
        self.removed += u32::from(removed.is_some());
        self.removed_skills.extend(removed);
    }
}

/// An attack that arrives, and what is special about it.
#[derive(Default)]
struct Blow {
    /// `None` for the weapon alone.
    skill: Option<gw_core::SkillId>,
    more: u32,
    percent: i32,
    pierces: u32,
    unblockable: bool,
    critical: bool,
    /// So many more hits.
    again: u32,
    /// It hits all that are this close.
    around: Option<f32>,
    /// It hits up to so many more this close to the target.
    beside: Option<(usize, f32)>,
    kind: Option<DamageKind>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Lands {
    Hits,
    Blocked,
    Misses,
}

/// The second hit of a double strike or a dual attack comes so much later: the 238 recorded ones of foes did after 300 to 390 ms.
const SECOND_DAGGER: Duration = ms(330);
// https://wiki.guildwars.com/wiki/Patient_Spirit
const PATIENT_SPIRIT: gw_core::SkillId = gw_core::SkillId(2061);
const GRAPPLE: gw_core::SkillId = gw_core::SkillId(2011);
/// By how much Stonefist Insignias make a knock down longer, and up to what: https://wiki.guildwars.com/wiki/Stonefist_Insignia
const LONGER_KNOCK_DOWNS: (Duration, Duration) = (ms(1_000), ms(3_000));

/// How health is taken.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Way {
    /// With the kind of damage that armor protects from.
    Damage(Option<DamageKind>),
    /// Of a skill. Armor does not protect from it: https://wiki.guildwars.com/wiki/Holy_damage
    HolyOfSkill,
    /// Only what is said to lessen stolen health does so: https://wiki.guildwars.com/wiki/Life_stealing
    Steal,
    /// Nothing makes it less.
    Lose,
    /// The same as the price of something else, such as what Spirit Transfer takes from a spirit. The game does not tell it: none of 540
    /// recorded ones, only the healing.
    Pay,
}

impl Way {
    fn is_loss(self) -> bool {
        matches!(self, Self::Lose | Self::Pay)
    }

    fn is_damage(self) -> bool {
        matches!(self, Self::Damage(_) | Self::HolyOfSkill)
    }

    fn kind(self) -> Option<DamageKind> {
        match self {
            Self::Damage(kind) => kind,
            Self::HolyOfSkill => Some(DamageKind::Holy),
            Self::Steal | Self::Lose | Self::Pay => None,
        }
    }
}

/// Which side and who does something, with the skill it comes from.
#[derive(Clone, Copy)]
pub(super) struct By {
    pub index: usize,
    pub cause: (gw_core::SkillId, SkillKind),
    /// Who has the thing on that this comes from.
    pub holder: Option<usize>,
}

impl By {
    /// Who takes the health. With a weapon spell it is whoever holds the weapon, and not the one that cast it: 89 recorded blows of foes with
    /// Splinter Weapon came from the holder, and with Nightmare Weapon and Vengeful Weapon the holder was healed in 336 recorded cases.
    fn hurts_as(self) -> usize {
        let holder = self.holder.filter(|_| self.cause.1 == SkillKind::Weapon);
        holder.unwrap_or(self.index)
    }
}

/// A minion does nothing for this time after it was raised, and up to so much longer. Recorded on four maps.
const RISES: (Duration, Duration) = (ms(2_000), ms(400));

/// So much for each level. https://wiki.guildwars.com/wiki/Talk:Spirit has 38 at level 6 and 50 at level 8 as guesses. In recordings
/// the greatest hits of weapons on spirits of the levels 12 to 16 and 20 fit exactly this.
const ARMOR_OF_SPIRITS: i32 = 6;
/// At least so much against the elements. The same page has it for the levels 9, 12 and 13 in hard mode. In recordings each spell of a
/// foe did the same damage to the spirits of the levels 12 to 16, and less to those of level 18 and 20. But critical hits with chaos,
/// dark and holy damage did as much more to those of a lower level as physical ones.
const LEAST_ARMOR_OF_SPIRITS: i32 = 100;
/// Heroes begin nothing for so long after a skill of theirs was interrupted, and foes without rules.
const AFTER_INTERRUPT: Duration = ms(600);
/// Foes do not look for the next skill earlier than this after one was interrupted. The wiki has nothing about it. In recordings of 21
/// maps none of 1,060 that used one skill after the other did, and 80% of their next skills began 1.0, 1.5, 2.0 or 2.5 s after the
/// beginning of the one that was interrupted.
const FOES_AFTER_INTERRUPT: Duration = ms(500);
/// Chance that they leave out the first half second after that: the next skill came 0.5 to 0.95 s after the interruption in 48% of 830
/// recorded cases, and 0.95 to 1.45 s after it in 28%.
const LOOKS_LATER_AFTER_INTERRUPT: f32 = 0.25;
/// So long after an interrupted skill a foe thinks of its attacks again, each as often as the others. Of 1,178 recorded ones 33% attacked
/// at once, 17% after 0.1 s, 27% after 0.2 s and 11% after 0.4 s, and up to 0.1 s of that passes until it thinks.
const ATTACKS_AFTER_INTERRUPT: [Duration; 10] = [
    Duration::ZERO,
    Duration::ZERO,
    Duration::ZERO,
    Duration::ZERO,
    ms(100),
    ms(200),
    ms(200),
    ms(200),
    ms(300),
    ms(500),
];
/// Of the party, and of foes in hard mode. The four arrows of everybody bring it back. https://wiki.guildwars.com/wiki/Spirit has 31 and
/// 41, and https://wiki.guildwars.com/wiki/Spirit_Siphon 30 for full energy. Recorded: that spell took 20 with 68% and 19 with 64%, in
/// 90% of 1,600 uses. That fits 30.
const ENERGY_OF_SPIRITS: (u32, u32) = (30, 41);
/// How far several spirits of one skill stand from who made them, each anywhere around. Of 1,764 recorded spirits of Signet of Spirits
/// 80% stood 51 to 97 away, as many at each distance and on each side.
const AROUND_MAKER: Range<f32> = 45.0..105.0;
/// Called spirits stand so far away, each this angle further on around the caller than the one before. Where the first one stands was
/// different each time. From 139 recorded calls of five spirits and 25 of two: 72 away and 31.4 degrees from one to the next, three
/// quarters of them within a degree of that.
const CALLED_AROUND: f32 = 72.0;
const CALLED_APART: f32 = 0.548;
/// After its first attack in a fight a foe thinks of its skills only when this part of it is over, or later, and so often only after the
/// next one. Of 2,025 recorded ones from afar 34% came before a skill, and 1.0 s before it, where it is 40% and 0.7 s for later attacks.
/// The wiki has nothing about it.
const AFTER_FIRST_ATTACK: (f32, f32) = (0.5, 0.35);
/// How late foes, heroes and minions begin their next attack, each as often as the others. In recordings of eight maps the time
/// between 5,660 attacks of foes, 4,557 of heroes and 2,273 of bone fiends was what the wiki says and one of these more. That of
/// 1,353 attacks of the player was always the same.
const BEGINS_LATE: [Duration; 10] = [
    Duration::ZERO,
    Duration::ZERO,
    Duration::ZERO,
    ms(140),
    ms(140),
    ms(140),
    ms(150),
    ms(230),
    ms(330),
    ms(380),
];
/// A hero that had done nothing for 4 s and begins with an attack thinks of a skill so long after it, this often, and else at any time in the
/// attack. Of 677 recorded skills after such attacks 21% began within 0.75 s, 57% from there to 1.2 s, and 22% in the 0.8 s after that. After
/// other attacks each time is as likely as the next. The wiki has nothing about it.
const FIRST_ATTACK_GOES_ON: (f32, Duration, Duration) = (0.45, ms(750), ms(400));
/// So long after it was made does a spirit begin to block attacks.
// https://wiki.guildwars.com/wiki/Displacement says 2 to 3 s. In 22 recordings the party got its effect 2.0 s after the spirit in 96%
// of 955 cases, all members at once. Until then 72% of the attacks by hand hit, and then 25%
const BLOCKS_AFTER: Duration = ms(2_000);

impl World {
    /// Whether the two would fight each other.
    pub(super) fn are_foes(&self, one: usize, other: usize) -> bool {
        self.units[one].is_against(&self.units[other])
    }

    /// Begins an attack by hand. It lands after nearly half of its time, unless something stops it.
    pub(super) fn swing(&mut self, index: usize, target: usize) {
        let unit = &self.units[index];
        if unit.cannot_attack() || unit.all_given().any(|it| it == Gives::NoAttacks) {
            return;
        }
        let now = self.now;
        let aim = self.units[target].id();
        let late = if index == 0 || self.units[index].spirit.is_some() {
            Duration::ZERO
        } else {
            let place = (self.dice.roll() * BEGINS_LATE.len() as f32) as usize;
            BEGINS_LATE[place.min(BEGINS_LATE.len() - 1)]
        };
        let (part, waits) = AFTER_FIRST_ATTACK;
        let part = part + (1.0 - part) * self.dice.roll();
        let thinks_late = self.dice.roll() < waits;
        let part = part + f32::from(u8::from(thinks_late));
        let unit = &mut self.units[index];
        let (time, skill) = unit.next_attack();
        // The player begins each attack exactly at the end of the last one, which can be between two steps of time
        let begins = match index == 0 && unit.next_hit + TICK > now {
            true => unit.next_hit.min(now),
            false => now,
        };
        unit.next_hit = begins + time + late;
        unit.attack_ends = begins + time;
        if unit.is_foe() && begins_to_attack(unit, now) && !unit.used_skill_last {
            unit.attacks_until = now + time.mul_f32(part);
        }
        unit.used_skill_last = false;
        unit.lost_foe = false;
        unit.swing = Some(Swing {
            target: aim,
            lands: now + lands_after(time),
            skill,
        });
        unit.agent.attack_time = time.as_secs_f32();
        unit.agent.attack_factor = 1.0;
        self.begins_attack(index);
    }

    /// With the weapon or a skill. Heroes turn to a new foe of the player only now, and not as soon as it is on its way there: 2 of 23
    /// recorded attacks of heroes were on the new one after the player had walked there and used a skill on it, but had not attacked it yet.
    pub(super) fn begins_attack(&mut self, index: usize) {
        let now = self.now;
        self.drop_item(index);
        if self.units[index].is_hero() {
            self.goes_on_with_first_attack(index);
        }
        self.units[index].fought_at = Some(now);
        self.units[index].attacked_at = Some(now);
        self.units[index].opening = None;
        self.units[index].follows = false;
        self.units[index].stir(now);
        let unit = &self.units[index];
        let (by, target) = (unit.id(), unit.swing.map(|it| it.target));
        let target = target.or(unit.cast.map(|cast| cast.target));
        self.units[index].attacked = target;
        if index == 0 {
            self.followed = target;
        }
        if let Some(target) = target {
            self.units[index].goes_for(target, now);
        }
        self.happened(Happened::Attacks { by, target });
        self.react_if(index, index, |on| matches!(on, When::Attacks | When::Acts));
    }

    /// See [`FIRST_ATTACK_GOES_ON`].
    fn goes_on_with_first_attack(&mut self, index: usize) {
        let now = self.now;
        let hero = &self.units[index];
        let is_long_ago = |at: Duration| at + SAME_FIGHT < now;
        let has_rested = hero.fought_at.is_none_or(is_long_ago) && is_long_ago(hero.free_at);
        if hero.fighter.is_none() || hero.swing.is_none() || !has_rested {
            return;
        }
        let (often, least, more) = FIRST_ATTACK_GOES_ON;
        let time = match self.comes_true(often) {
            true => least + more.mul_f32(self.dice.roll()),
            false => {
                let time = self.units[index].attack_time();
                time.mul_f32(self.dice.roll())
            }
        };
        self.units[index].attacks_until = now + time;
    }

    /// Attacks that land now, spirits, what ends, and what was to happen later.
    pub(super) fn fight_on(&mut self) {
        let now = self.now;
        let end = self.units.len();
        let mut from = 0;
        loop {
            let is_other_title = from == 0 && end > 0 && !self.shows_title_and_food();
            let next = match is_other_title {
                true => Some(0),
                false => self.units.next(Due::Fight, from, end, now),
            };
            let Some(index) = next else {
                break;
            };
            from = index + 1;
            let brief = self.units.brief(index);
            if brief.fights_at > now && !is_other_title {
                if brief.haunts_at <= now {
                    self.act_as_spirit(index);
                }
                continue;
            }
            if self.units[index]
                .skills
                .iter()
                .any(|it| it.copied.is_some())
            {
                self.units[index].end_copies(now);
            }
            self.end_form(index);
            self.keep_side(index);
            self.comes_to_rest(index);
            self.show_title_and_food(index);
            if self.units[index].is_moving() {
                self.count_down(index, When::Moves);
            }
            if self.units[index].new_ranks().is_some() {
                self.units[index].change_ranks();
            }
            self.change_most(index);
            self.tell_apart(index);
            self.end_chains(index);
            let unit = &self.units[index];
            if unit.down_until > Duration::ZERO && unit.down_until <= now {
                let unit = &mut self.units[index];
                unit.down_until = Duration::ZERO;
                if unit.agent.is_knocked_down() {
                    unit.agent.model_state = 0;
                }
            }
            let swing = self.units[index].swing.filter(|it| it.lands <= now);
            if let Some(swing) = swing {
                self.units[index].swing = None;
                let target = self.find(swing.target);
                match (target.filter(|it| self.units[*it].is_up()), swing.skill) {
                    (Some(target), None) => self.let_go(index, target),
                    (Some(target), skill) => {
                        let blow = Blow {
                            skill,
                            ..Blow::default()
                        };
                        self.strike(index, target, &blow);
                    }
                    (None, _) => {}
                }
            }
            self.act_as_spirit(index);
            self.units.has_fought(index);
        }
        self.land_shots();
        self.land_second_strikes();
        let due: Vec<_> = self
            .pending
            .extract_if(.., |pending| pending.at <= now)
            .collect();
        for pending in due {
            if let Some(index) = self.find(pending.by) {
                let by = By {
                    index,
                    cause: pending.cause,
                    holder: None,
                };
                let target = pending.target.and_then(|id| self.find(id));
                self.perform_all(by, target, pending.place, &pending.deeds);
                self.feel_at(pending.cause.0, pending.by, pending.place, &pending.deeds);
            }
        }
    }

    /// An attack without a skill arrives, at everybody that the weapon reaches. Whether it hits the target.
    pub(super) fn strike_all(&mut self, index: usize, target: usize) -> bool {
        let unit = &self.units[index];
        // https://wiki.guildwars.com/wiki/Double_strike
        let by_weapon = unit.fighter.as_ref().map_or(0, |it| it.strikes_twice);
        // https://wiki.guildwars.com/wiki/Locust's_Fury: it is added to the chance of the daggers
        let more = unit.sum(|gives| match gives {
            Gives::DaggersStrikeTwice(percent) => Some(percent as i32),
            _ => None,
        });
        let by_weapon = match by_weapon {
            0 => 0,
            percent => percent.saturating_add_signed(more),
        };
        let twice = unit.chance(by_weapon, |gives| match gives {
            Gives::StrikeTwice(percent) => Some(percent),
            _ => None,
        });
        let around = unit.all_given().find_map(|gives| match gives {
            Gives::StrikesAround(range) => Some(range),
            _ => None,
        });
        let others = match around {
            Some(range) => {
                let own = &self.units[index];
                let is_near = |&it: &usize| {
                    let unit = &self.units[it];
                    unit.can_be_hurt() && self.are_foes(index, it) && unit.distance_to(own) <= range
                };
                (0..self.units.len()).filter(is_near).collect()
            }
            None => self.others_in_reach(index, target, None),
        };
        let mut is_hit = false;
        for other in std::iter::once(target).chain(others) {
            // The target is among those around
            if other == target && !self.units[other].is_up() {
                continue;
            }
            let lands = self.strike(index, other, &Blow::default());
            is_hit |= other == target && lands == Lands::Hits;
            if lands == Lands::Hits && self.comes_true(twice) && self.units[other].is_up() {
                self.strikes_again(index, other, None);
            }
        }
        is_hit
    }

    /// The other dagger follows, with everything that this skill does.
    fn strikes_again(&mut self, index: usize, target: usize, skill: Option<SimSkill>) {
        self.second_strikes.push(SecondStrike {
            at: self.now + SECOND_DAGGER,
            by: self.units[index].id(),
            target: self.units[target].id(),
            skill,
        });
    }

    fn land_second_strikes(&mut self) {
        let now = self.now;
        let due: Vec<_> = self
            .second_strikes
            .extract_if(.., |second| second.at <= now)
            .collect();
        for second in due {
            let (Some(index), Some(target)) = (self.find(second.by), self.find(second.target))
            else {
                continue;
            };
            if !self.units[index].is_up() || !self.units[target].is_up() {
                continue;
            }
            match &second.skill {
                Some(skill) => self.perform_once(index, target, skill),
                None => {
                    self.strike(index, target, &Blow::default());
                }
            }
        }
    }

    /// Whom its weapon strikes besides the target.
    // https://wiki.guildwars.com/wiki/Scythe: two more, which are near the target and "within 180 gwinches of the player"
    fn others_in_reach(
        &self,
        index: usize,
        target: usize,
        beside: Option<(usize, f32)>,
    ) -> Vec<usize> {
        let own = &self.units[index];
        let by_skill = own.all_given().find_map(|gives| match gives {
            Gives::StrikesMore { most, range } => Some((most, range)),
            _ => None,
        });
        let by_skill = beside.or(by_skill);
        let by_weapon = own.fighter.as_ref().map_or(0, |it| it.strikes_more);
        if by_weapon == 0 && by_skill.is_none() {
            return Vec::new();
        }
        let away = |from: usize, other: &usize| self.units[from].distance_to(&self.units[*other]);
        // By their numbers, see Self::those
        let first = |most: usize, is_one: &dyn Fn(&usize) -> bool| -> Vec<usize> {
            let others = (0..self.units.len()).filter(|&it| it != target && it != index);
            let others =
                others.filter(|&it| self.units[it].can_be_hurt() && self.are_foes(index, it));
            others.filter(is_one).take(most).collect()
        };
        let mut others = first(by_weapon, &|other| {
            away(target, other) <= range::exact::TOUCH && away(index, other) <= REACH_OF_SCYTHES
        });
        if let Some((most, range)) = by_skill {
            let more = first(most, &|other| {
                away(target, other) <= range && !others.contains(other)
            });
            others.extend(more);
        }
        others
    }

    /// Does not use up luck for what never happens, so that nothing else changes because of it.
    pub(super) fn happens(&mut self, percent: u32) -> bool {
        percent > 0 && self.dice.roll() * 100.0 < percent as f32
    }

    /// The same with a part of 1.
    pub(super) fn comes_true(&mut self, chance: f32) -> bool {
        chance > 0.0 && self.dice.roll() < chance
    }

    /// An attack with the weapon arrives.
    fn strike(&mut self, index: usize, target: usize, blow: &Blow) -> Lands {
        let skill = blow.skill.unwrap_or(NO_SKILL);
        self.because_of(skill, |world| world.strike_with(index, target, blow))
    }

    /// The rank that its attacks go by. Those of pets go by that of their master, also while something raises or lowers it.
    fn rank_of_attacks(&self, index: usize) -> Option<u32> {
        let unit = &self.units[index];
        let Some(own) = unit.fighter.as_ref().and_then(|it| it.beast_mastery) else {
            return unit.weapon_rank();
        };
        let master = unit.minion.as_ref().and_then(|it| self.find(it.master));
        let more = master.map_or(0, |it| self.units[it].more_ranks("Beast Mastery"));
        Some(own.saturating_add_signed(more))
    }

    fn strike_with(&mut self, index: usize, target: usize, blow: &Blow) -> Lands {
        let Some(fighter) = self.units[index].fighter.clone() else {
            return Lands::Misses;
        };
        if blow.skill.is_none() && self.are_foes(index, target) {
            self.react(target, index, When::Targeted);
            if !self.units[target].is_up() {
                return Lands::Misses;
            }
        }
        let is_melee = self.units[index].reach <= range::exact::ADJACENT;
        let attacker = &self.units[index];
        let blind = if attacker.has(Condition::Blind) {
            90
        } else {
            0
        };
        let misses = attacker.chance(blind, |gives| match gives {
            Gives::Miss(percent) => Some(percent),
            Gives::MissShots(percent) if !is_melee => Some(percent),
            _ => None,
        });
        let me = attacker.id();
        let by_me = self.units[target].staying.iter().filter(|it| it.by == me);
        let mut by_me = by_me.flat_map(|it| &it.stay.gives);
        let is_sure = by_me
            .clone()
            .any(|it| matches!(it, Gives::SureHitByMaker { .. }));
        let never_misses =
            by_me.any(|it| matches!(it, Gives::SureHitByMaker { never_misses: true }));
        let misses = self.comes_true(misses) && !never_misses;
        let unblockable = blow.unblockable
            || is_sure
            || self.units[index].all_given().any(|it| match it {
                Gives::Unblockable => true,
                Gives::UnblockableFor(it) => self.units[target].is_character_of(it),
                _ => false,
            });
        self.react(index, target, When::Strikes);
        let is_blocked = !misses && !unblockable && self.is_blocked(target, is_melee);
        if misses || is_blocked {
            self.tells(
                FightMessage::ATTACK_FAILED,
                Told::Did {
                    agent: self.units[index].id(),
                    value: 0,
                },
            );
            // https://wiki.guildwars.com/wiki/Hostile: an attack is enough, also one that takes nothing
            self.wake(target, index);
            self.react(index, target, When::Fails);
            if is_blocked {
                self.react(index, target, When::IsBlocked);
                self.react(target, index, When::Blocks);
                if is_melee {
                    self.react(target, index, When::BlocksMelee);
                }
                return Lands::Blocked;
            }
            return Lands::Misses;
        }
        self.react(target, index, When::Struck);
        if is_melee {
            self.react(target, index, When::StruckInMelee);
        }
        let attacker = &self.units[index];
        // https://wiki.guildwars.com/wiki/Weakness
        let part = if attacker.has(Condition::Weakness) {
            0.34
        } else {
            1.0
        };
        let more = blow.more as i32
            + attacker.sum(|gives| match gives {
                Gives::StrikeHarder(points) => Some(points),
                Gives::StrikeHarderAgainst(name, points) if self.is_a(target, name) => Some(points),
                _ => None,
            });
        // rule in world.db: critical_hit
        let more_critical = attacker.sum(|gives| match gives {
            Gives::Critical(percent) => Some(percent as i32),
            _ => None,
        });
        let me = attacker.id();
        let by_mark = self.units[target].staying.iter();
        let by_mark = by_mark
            .filter(|it| it.by == me)
            .flat_map(|it| &it.stay.gives);
        let by_mark = by_mark.filter_map(|gives| match gives {
            Gives::CriticalByMaker(percent) => Some(*percent),
            _ => None,
        });
        let rank = self.rank_of_attacks(index);
        // Those of skills are added up, and what is not critical by itself can be so by them
        // https://wiki.guildwars.com/wiki/Critical_hit
        let by_skills = (more_critical as f32 + by_mark.sum::<u32>() as f32) / 100.0;
        let target_unit = &self.units[target];
        // Without Critical Strikes of its own, nothing adds ranks to it
        let by_attribute = fighter
            .criticals
            .saturating_add_signed(attacker.more_ranks("Critical Strikes"));
        let by_itself = fighter.part_critical(rank, target_unit.agent.level.into(), by_attribute);
        let criticals = 1.0 - (1.0 - by_itself) * (1.0 - by_skills.clamp(0.0, 1.0));
        let is_from_behind = is_melee && target_unit.moves_away_from(&self.units[index]);
        let avoids = target_unit
            .fighter
            .as_ref()
            .map_or(0, |it| it.avoids_criticals);
        let is_critical = (self.dice.roll() < criticals || blow.critical || is_from_behind)
            && !self.happens(avoids)
            && !self.units[target].is_immune(Immune::Critical)
            && !self.units[index]
                .all_given()
                .any(|it| it == Gives::NoCritical);
        self.units[index].last_critical = is_critical;
        let base = if is_critical {
            self.gain_energy(index, fighter.critical_energy, NO_SKILL);
            // https://wiki.guildwars.com/wiki/Minion: "Critical hits do not cause minions to hit for maximum damage"
            let points = match self.units[index].minion {
                None if !fighter.criticals_vary => fighter.weapon.1 as f32,
                _ => fighter.rolls(&mut self.dice),
            };
            points * fighter.critical_factor
        } else {
            fighter.rolls(&mut self.dice)
        };
        // https://wiki.guildwars.com/wiki/Requirement
        let base = self.units[index].unmet().fold(base, |base, it| match it {
            Unmet::WeakerWeapon(by) => base / by.max(1) as f32,
            _ => base,
        });
        // To count less armor is the same as to strike harder
        let strength = self.units[index].more_ranks("Strength");
        let strike = fighter.strength(rank) + fighter.ignores as f32;
        let by_strength = fighter.pierces.saturating_add_signed(strength);
        let by_strength = if blow.skill.is_some() { by_strength } else { 0 };
        let (chance, by_weapon) = fighter.upgrades.pierces;
        let bonus = fighter.weapon_pierces + if self.happens(chance) { by_weapon } else { 0 };
        let own = &self.units[index];
        // Of what is said by attack skills and weapon spells only the most counts, and all else is added to it
        // https://wiki.guildwars.com/wiki/Armor_penetration
        let by = |is_weapon_spell: bool| {
            let those = own.staying.iter();
            let those = those.filter(move |it| (it.kind == SkillKind::Weapon) == is_weapon_spell);
            those
                .flat_map(|it| &it.stay.gives)
                .filter_map(|gives| match gives {
                    Gives::Pierce(percent) => Some(*percent),
                    _ => None,
                })
        };
        let by_skill = by(true).chain([by_strength, blow.pierces]).max();
        let pierces = (by_skill.unwrap_or(0) + bonus + by(false).sum::<u32>()).min(100);
        let changed = own.all_given().find_map(|gives| match gives {
            Gives::StrikeAs(kind) => Some(kind),
            _ => None,
        });
        let kind = blow.kind.or(changed).unwrap_or(fighter.weapon_kind);
        let kind = self.kind_between(index, target, kind);
        let by_skills = own.times(|gives| match gives {
            Gives::StrikePercent(percent) => Some(percent),
            _ => None,
        });
        let stronger = fighter.upgrades.stronger.iter();
        let stronger = stronger.filter(|(when, _)| self.holds(own, *when));
        let mut stronger: i32 = stronger.map(|(_, percent)| percent).sum();
        let slays = fighter.upgrades.slays.iter();
        let slays = slays.filter(|(creatures, _)| self.is_creature(target, creatures));
        stronger += slays.map(|(_, percent)| percent).sum::<i32>();
        if self.holds(&self.units[target], While::Hexed) {
            stronger += fighter.upgrades.against_hexed;
        }
        // What is worn is added up, and skills multiply: https://wiki.guildwars.com/wiki/Effect_stacking
        let part_of = |percent: i32| (100 + percent).max(0) as f32 / 100.0;
        // https://wiki.guildwars.com/wiki/Damage_calculation: "increases Base Damage by 20%, or a 1.20 multiplier"
        let stronger = part_of(fighter.upgrades.more_base) * part_of(stronger);
        let stronger = stronger * by_skills * part_of(blow.percent);
        let by_height = if is_melee {
            1.0
        } else {
            self.part_by_height(index, target)
        };
        let damage = self.after_armor(
            (index, target),
            base * part * stronger * by_height,
            kind,
            strike,
            pierces,
        );
        let all = (damage + more as f32).max(0.0);
        // https://wiki.guildwars.com/wiki/Desert_Wurm_(disguise): damage without a type that ignores armor
        let as_mount = self.units[index].strikes_as_mount();
        let all = as_mount.unwrap_or(all);
        let way = Way::Damage(as_mount.is_none().then_some(kind));
        let all = self.share(target, index, all);
        self.units[index].strikes_critically = is_critical;
        let itself = self.units[index].all_given().find_map(|gives| match gives {
            Gives::HitsItself { percent, most } => Some((percent, most)),
            _ => None,
        });
        // https://wiki.guildwars.com/wiki/Calculated_Risk
        match itself.filter(|(percent, _)| self.happens(*percent)) {
            Some((_, most)) => {
                self.harm(index, index, all.min(most as f32), way);
            }
            None => self.harm(target, index, all, way),
        }
        self.units[index].strikes_critically = false;
        self.disturb(target, index);
        self.units[index].gain_adrenaline(self.now);
        let more = self.units[index].sum(|gives| match gives {
            Gives::MoreAdrenalineFrom(name, percent) if self.is_a(target, name) => Some(percent),
            _ => None,
        });
        if more > 0 {
            self.units[index].gain_adrenaline_of_skill(more as f32 / 4.0, self.now);
        }
        if self.happens(fighter.upgrades.doubles_adrenaline) {
            self.units[index].gain_adrenaline(self.now);
        }
        let (steals, gains) = (
            fighter.upgrades.steals_health,
            fighter.upgrades.gains_energy,
        );
        if steals > 0 && self.units[target].is_up() {
            // https://wiki.guildwars.com/wiki/Life_Draining: "making it function more like Health loss and gain"
            self.harm(target, index, steals as f32, Way::Lose);
            self.gain_health(index, index, steals as f32, NO_SKILL);
        }
        self.gain_energy(index, gains, NO_SKILL);
        self.react(index, target, When::Hits);
        if kind.is_physical() {
            self.react(index, target, When::HitsPhysically);
        }
        if blow.skill.is_some() {
            self.react(index, target, When::HitsWithSkill);
        }
        if is_critical {
            self.react(index, target, When::HitsCritically);
        }
        self.react(target, index, When::HitByAttack);
        Lands::Hits
    }

    /// Any hit of an attack stops the spells of somebody who is dazed, and the setting of a trap.
    // https://wiki.guildwars.com/wiki/Dazed and https://wiki.guildwars.com/wiki/Trap
    fn disturb(&mut self, index: usize, by: usize) {
        let unit = &self.units[index];
        let kind = unit
            .cast
            .and_then(|cast| unit.skills.get(cast.slot))
            .map(|slot| slot.skill.kind);
        let is_easy_skill = unit
            .cast
            .and_then(|cast| unit.skills.get(cast.slot))
            .is_some_and(|slot| slot.skill.is_easy_to_interrupt);
        let is_easy = match kind {
            Some(SkillKind::Trap) => true,
            Some(_) if is_easy_skill => true,
            Some(kind) => kind.is_spell() && unit.has(Condition::Dazed),
            None => false,
        };
        if is_easy {
            self.interrupt(index, (by, self.because), false, false);
        }
    }

    /// Which part of the way a shot between two flies who are not side by side, until something stops it.
    pub(super) fn stops_shot(&self, from: usize, to: usize) -> Option<f32> {
        let (from, to) = (&self.units[from], &self.units[to]);
        let ground = self.here()?.ground.as_ref()?;
        let place = |unit: &Unit| (unit.agent.position, unit.agent.plane);
        let is_far = from.distance_to(to) > range::NEARBY;
        is_far.then(|| ground.stops(place(from), place(to)))?
    }

    /// Whoever protects somebody takes a part of the damage of an attack. Returns what is left.
    fn share(&mut self, target: usize, by: usize, points: f32) -> f32 {
        let shares = self.units[target].staying.iter().find_map(|it| {
            it.stay.gives.iter().find_map(|gives| match gives {
                Gives::MakerTakes(percent, less) => Some((it.by, *percent, *less)),
                _ => None,
            })
        });
        let Some((maker, percent, less)) = shares else {
            return points;
        };
        let maker = self.find(maker).filter(|&it| it != target);
        let Some(maker) = maker.filter(|&it| self.units[it].is_up()) else {
            return points;
        };
        let part = points * percent as f32 / 100.0;
        self.harm(maker, by, (part - less as f32).max(0.0), Way::Lose);
        points - part
    }

    fn is_blocked(&mut self, target: usize, is_melee: bool) -> bool {
        if self.units[target]
            .all_given()
            .any(|it| it == Gives::NoBlock)
        {
            return false;
        }
        let chance = self.units[target].chance(0, |gives| match gives {
            Gives::Block(percent) => Some(percent),
            Gives::BlockShots(percent) if !is_melee => Some(percent),
            _ => None,
        });
        let chance = 1.0 - (1.0 - chance) * (1.0 - self.block_around(target));
        let is_blocked = self.comes_true(chance);
        let guard = self.guard(target, |guard| matches!(guard, Guard::Block { .. }));
        // The spirit pays also when something else has blocked: https://wiki.guildwars.com/wiki/Displacement
        if let Some((spirit, Guard::Block { percent, costs })) = guard
            && (is_blocked || self.dice.roll() * 100.0 < percent as f32)
        {
            self.wear_out(spirit, costs);
            return true;
        }
        is_blocked
    }

    /// The chance to block that somebody next to it gives it, as a part of 1.
    // https://wiki.guildwars.com/wiki/Protector's_Defense: whoever is adjacent at the moment, spirits too
    fn block_around(&self, target: usize) -> f32 {
        let unit = &self.units[target];
        let near = self.units.iter().filter(|it| it.is_up());
        let chances = near.flat_map(|it| {
            it.all_given().filter_map(move |gives| match gives {
                Gives::BlockAround { percent, range }
                    if !it.is_against(unit) && it.distance_to(unit) <= range =>
                {
                    Some(percent)
                }
                _ => None,
            })
        });
        chances.max().unwrap_or(0).min(100) as f32 / 100.0
    }

    /// A living spirit that protects this one.
    fn guard(&self, target: usize, which: impl Fn(Guard) -> bool) -> Option<(usize, Guard)> {
        let unit = &self.units[target];
        if unit.spirit.is_some() {
            return None;
        }
        let mut spirits = self.units.with(Mark::Spirit);
        spirits.find_map(|(index, spirit)| {
            let state = spirit.spirit.as_ref()?;
            let guard = state.is.guards?;
            // https://wiki.guildwars.com/wiki/Displacement: its effect comes with a delay
            let blocks = matches!(guard, Guard::Block { .. });
            // https://wiki.guildwars.com/wiki/Shelter: it persists briefly after the hit that kills it
            let limits = matches!(guard, Guard::Limit { .. });
            let holds = (spirit.is_up() || limits && state.wore_out)
                && (!blocks || self.now >= state.made + BLOCKS_AFTER)
                && !spirit.is_against(unit)
                && spirit.distance_to(unit) <= range::exact::SPIRIT
                && which(guard);
            holds.then_some((index, guard))
        })
    }

    /// By which skills the spirits are there that protect this one.
    pub(super) fn guarded_by(&self, target: usize) -> impl Iterator<Item = gw_core::SkillId> {
        self.guards_of(target).map(|(_, skill)| skill)
    }

    /// The same, with the spirits.
    pub(super) fn guards_of(
        &self,
        target: usize,
    ) -> impl Iterator<Item = (gw_core::AgentId, gw_core::SkillId)> {
        let kinds: [fn(Guard) -> bool; 3] = [
            |guard| matches!(guard, Guard::Block { .. }),
            |guard| matches!(guard, Guard::Limit { .. }),
            |guard| matches!(guard, Guard::Less(_)),
        ];
        kinds.into_iter().filter_map(move |kind| {
            let (spirit, _) = self.guard(target, kind)?;
            let spirit = &self.units[spirit];
            let state = spirit.spirit.as_ref()?;
            Some((spirit.id(), state.skill))
        })
    }

    /// What spirits that protect somebody leave of this. Union also works on what is stolen, and Shelter only on damage.
    // https://wiki.guildwars.com/wiki/Shelter: Shelter and Union work in the order in which they were made
    fn guarded(&mut self, target: usize, mut points: f32, way: Way) -> f32 {
        let limits = self.guard(target, |guard| matches!(guard, Guard::Limit { .. }));
        let limits = limits.filter(|_| way != Way::Steal);
        let lessens = self.guard(target, |guard| matches!(guard, Guard::Less(_)));
        let mut guards: Vec<_> = limits.into_iter().chain(lessens).collect();
        // The units stand in the order in which they came
        guards.sort_by_key(|(spirit, _)| *spirit);
        let most = self.units[target].max_health as f32;
        for (spirit, guard) in guards {
            match guard {
                Guard::Limit { percent, costs } => {
                    let limit = most * percent as f32 / 100.0;
                    if points > limit {
                        points = limit;
                        self.wear_out(spirit, costs);
                    }
                }
                Guard::Less(less) => {
                    let less = points.min(less as f32);
                    points -= less;
                    self.wear_out(spirit, less as u32);
                }
                Guard::Block { .. } => {}
            }
        }
        points
    }

    /// A spirit loses health for having protected somebody. Armor of Unfeeling makes that less too.
    fn wear_out(&mut self, spirit: usize, points: u32) {
        if !self.units[spirit].is_up() {
            return;
        }
        let points = points as f32 * self.units[spirit].part_of_damage();
        self.units[spirit].hurt_at = Some(self.now);
        self.lose(spirit, points);
        let is_up = self.units[spirit].is_up();
        if let Some(state) = &mut self.units[spirit].spirit {
            state.wore_out = !is_up;
        }
    }

    /// What everything but itself adds to its armor against this kind of damage at this moment, without skills that are for hits of
    /// everybody.
    // https://wiki.guildwars.com/wiki/Armor_calculation
    fn more_armor(&self, by: usize, index: usize, kind: DamageKind) -> AddedArmor {
        let own = &self.units[index];
        let worn = own.fighter.iter().flat_map(|it| &it.more_armor);
        let worn = worn
            .filter(|it| it.against.is_empty() || it.against.iter().any(|it| it.covers(kind)))
            .filter(|it| it.from.is_empty() || self.is_creature(by, &it.from))
            .filter(|it| it.piece.is_none() || it.piece == own.struck_piece)
            .filter(|it| self.holds(own, it.when))
            .map(|it| (it.is_bonus, it.points));
        let by_skills = own.all_given().filter_map(|gives| match gives {
            Gives::ArmorAgainstCreature(name, points) if self.is_a(by, name) => {
                Some((true, points))
            }
            _ => None,
        });
        let by_ranks = match own.is_enchanted() {
            true => own.more_ranks("Mysticism"),
            false => 0,
        };
        let start = AddedArmor {
            core: by_ranks,
            ..AddedArmor::default()
        };
        worn.chain(by_skills)
            .fold(start, |sum, (is_bonus, points)| match is_bonus {
                true => AddedArmor {
                    bonus: sum.bonus + points,
                    most: sum.most.max(points),
                    ..sum
                },
                false => AddedArmor {
                    core: sum.core + points,
                    ..sum
                },
            })
    }

    fn is_a(&self, index: usize, creature: &str) -> bool {
        let fighter = self.units[index].fighter.as_ref();
        let words =
            |it: &Fighter| [it.creature.as_deref(), it.name.as_deref()].contains(&Some(creature));
        fighter.is_some_and(words)
    }

    /// What kind the damage is when it arrives.
    // https://wiki.guildwars.com/wiki/Stone_Striker
    fn kind_between(&self, by: usize, target: usize, kind: DamageKind) -> DamageKind {
        if !is_element(kind) && !kind.is_physical() {
            return kind;
        }
        let mut given = self.units[by]
            .all_given()
            .chain(self.units[target].all_given());
        let other = given.find_map(|gives| match gives {
            Gives::AllDamageAs(other) => Some(other),
            _ => None,
        });
        other.unwrap_or(kind)
    }

    pub(super) fn is_creature(&self, index: usize, creatures: &[String]) -> bool {
        let fighter = self.units[index].fighter.as_ref();
        let creature = fighter.and_then(|it| it.creature.as_ref());
        creature.is_some_and(|it| creatures.contains(it))
    }

    /// The most health and energy change with what is true for now. What is left of them changes with it.
    pub(super) fn change_most(&mut self, index: usize) {
        if self.units[index].wound_now().is_some() {
            self.units[index].change_wound();
        }
        let own = &self.units[index];
        let Some(fighter) = own.fighter.as_ref() else {
            return;
        };
        let by_skills = own.sum(|gives| match gives {
            Gives::Health(points) => Some(points),
            Gives::HealthForEnchantments(points) => {
                let staying = own.staying.iter();
                let those = staying.filter(|it| it.kind == SkillKind::Enchantment);
                Some((those.count() as u32 * points) as i32)
            }
            Gives::HealthForEnergy(points) => Some((own.max_energy * points) as i32),
            _ => None,
        });
        let more_energy = own.sum(|gives| match gives {
            Gives::Energy(points) => Some(points),
            _ => None,
        });
        let mut more_energy = more_energy + own.more_energy_by_ranks();
        // https://wiki.guildwars.com/wiki/Aurora_Glade: "As with any bundle, [...] you do not gain the benefit of any of your weapon mods"
        if self.holds(own, While::Has(SkillKind::Item)) {
            more_energy -= fighter.energy_of_weapon;
        } else {
            more_energy += own.more_energy_of_held();
        }
        let is_of_form = |it| matches!(it, Gives::InForm { .. } | Gives::FormEnergy { .. });
        let is_in_form = own.all_given().any(is_of_form);
        let nothing =
            !is_in_form && fighter.more_health.is_empty() && by_skills == 0 && more_energy == 0;
        if nothing && own.for_now == (0, 0) {
            return;
        }
        let sum = |all: &[(While, u32)]| -> u32 {
            let now = all.iter().filter(|(when, _)| self.holds(own, *when));
            now.map(|(_, points)| points).sum()
        };
        let (health, energy) = (sum(&fighter.more_health), sum(&fighter.more_energy));
        // Something is always left
        let usual = |most: u32, now: i32| 1 - (most as i32 - now);
        let in_form = own.all_given().find_map(|gives| match gives {
            Gives::InForm { health, .. } => health,
            _ => None,
        });
        let health = match in_form {
            // Just so much, whatever else there is
            Some(most) => most as i32 - (own.max_health as i32 - own.for_now.0),
            None => (health as i32 + by_skills).max(usual(own.max_health, own.for_now.0)),
        };
        let in_form = own.all_given().find_map(|gives| match gives {
            // https://wiki.guildwars.com/wiki/STAND_UP!: "every time you recover, your maximum energy increases by 5"
            Gives::FormEnergy { most, .. } => Some(most + 5 * own.knock_outs),
            _ => None,
        });
        let energy = match in_form {
            Some(most) => most as i32 - (own.max_energy as i32 - own.for_now.1),
            None => (energy as i32 + more_energy).max(usual(own.max_energy, own.for_now.1).min(0)),
        };
        if own.for_now == (health, energy) && own.has_its_most() {
            return;
        }
        let unit = &mut self.units[index];
        let old = std::mem::replace(&mut unit.for_now, (health, energy));
        unit.change_most_by(health - old.0, energy - old.1);
    }

    pub(super) fn holds(&self, own: &Unit, when: While) -> bool {
        let me = own.id();
        let up = || self.units.iter().filter(|unit| unit.is_up());
        match when {
            While::Spirits(count) => {
                let mine = |unit: &&Unit| unit.spirit.as_ref().is_some_and(|it| it.master == me);
                up().filter(mine).count() >= count
            }
            While::Minions(count) => {
                let mine = |unit: &&Unit| {
                    let state = unit.minion.as_ref();
                    state.is_some_and(|it| it.master == me && !it.is_pet)
                };
                up().filter(mine).count() >= count
            }
            While::Down => own.down_until > self.now,
            While::Drunk => own.drunk_until > self.now,
            While::Sober => own.drunk_until <= self.now,
            While::HasKilled(count) => own.kills >= count,
            While::MinionsBelow(count) => !self.holds(own, While::Minions(count)),
            While::Pet => {
                let mut up = up();
                up.any(|unit| unit.is_pet_of(me))
            }
            While::Recharging(count) => {
                let slots = own.skills.iter();
                slots.filter(|slot| slot.ready_at > self.now).count() >= count
            }
            other => own.is_so(other),
        }
    }

    /// Which piece the next hit strikes, if that makes a difference for `target`.
    fn strikes_piece(&mut self, target: usize) -> Option<Piece> {
        let fighter = self.units[target].fighter.as_ref()?;
        let matters = fighter.more_armor.iter().any(|it| it.piece.is_some())
            || fighter.less_from.iter().any(|it| it.piece.is_some());
        matters.then(|| Piece::struck(self.dice.roll()))
    }

    // rule in world.db: damage
    /// `pierces` is the percent of the armor that does not count.
    fn after_armor(
        &mut self,
        (by, target): (usize, usize),
        points: f32,
        kind: DamageKind,
        strike: f32,
        pierces: u32,
    ) -> f32 {
        self.units[target].struck_piece = self.strikes_piece(target);
        let armor = self.units[target].armor(kind, self.more_armor(by, target, kind));
        let special = self.units[target].sum(|gives| match gives {
            Gives::SpecialArmor(points) => Some(points),
            _ => None,
        });
        let armor = armor as f32 * (1.0 - pierces as f32 / 100.0) + special as f32;
        let through = self.units[by].most(|gives| match gives {
            Gives::ElementsPierce(percent) if is_element(kind) => Some(percent),
            _ => None,
        });
        let through = through as f32 / 100.0;
        points * (through + (1.0 - through) * math::powf(2.0, (strike - armor) / 40.0))
    }

    /// Takes health, with all that makes it less. The armor has been counted already.
    fn harm(&mut self, target: usize, by: usize, points: f32, way: Way) {
        let mut points = points;
        let mut is_limited = false;
        let mut deals_at_most = None;
        // Damage that ignores armor has not chosen a piece yet
        let struck = self.units[target].struck_piece.take();
        let struck = match way.kind() {
            Some(_) if struck.is_none() => self.strikes_piece(target),
            _ => struck,
        };
        let unit = &self.units[target];
        let is_immune = match way {
            Way::Lose | Way::Pay => unit.is_immune(Immune::HealthLoss),
            // https://wiki.guildwars.com/wiki/Invulnerability: "It does not prevent Life stealing"
            Way::Steal => false,
            Way::Damage(_) | Way::HolyOfSkill => {
                unit.is_invulnerable() || unit.is_immune(Immune::Damage)
            }
        };
        if !unit.is_up() || is_immune {
            return;
        }
        if way.is_damage() {
            points *= self.units[by].times(|gives| match gives {
                Gives::DealsPercent(percent) => Some(percent),
                Gives::DealsPercentAgainst(name, percent) if self.is_a(target, name) => {
                    Some(percent)
                }
                _ => None,
            });
        }
        if way.is_damage()
            && let Some(fighter) = &self.units[by].fighter
        {
            points *= fighter.deals;
        }
        if way.is_damage() {
            let less = self.units[by].sum(|gives| match gives {
                Gives::DealsLess(points) => Some(points as i32),
                _ => None,
            });
            points = (points - less as f32).max(0.0);
            let limits = self.units[by].all_given().filter_map(|gives| match gives {
                Gives::DealsAtMost(points) => Some(points),
                _ => None,
            });
            deals_at_most = limits.min().map(|it| it as f32);
        }
        // https://wiki.guildwars.com/wiki/Minion
        if unit.minion.as_ref().is_some_and(|it| !it.is_pet) && way.kind() == Some(DamageKind::Holy)
        {
            points *= 2.0;
        }
        let without_help = points;
        if let Some(kind) = way.kind() {
            let less = unit.fighter.iter().flat_map(|it| &it.less_from);
            let less = less.filter(|it| it.from.covers(kind) && self.holds(unit, it.when));
            let less = less.filter(|it| it.piece.is_none() || it.piece == struck);
            let less: Vec<_> = less.map(|it| (it.points, it.chance)).collect();
            for (less, chance) in less {
                if self.happens(chance) {
                    points = (points - less as f32).max(0.0);
                }
            }
        }
        if points > 0.0 && !way.is_loss() {
            self.react_before(target, by, points, way);
            if !self.units[target].is_up() {
                return;
            }
        }
        let unit = &self.units[target];
        let most = unit.max_health as f32;
        if let Some(fighter) = &unit.fighter
            && !way.is_loss()
        {
            // https://wiki.guildwars.com/wiki/Armor_of_Salvation_(skill): before all skills, but after armor. Damage that ignores armor
            // was less too in recordings: 90 of 95 by Overload, and 63 of 68 by Energy Surge
            if way.is_damage() {
                points = (points - fighter.less_damage as f32).max(0.0);
            }
            // https://wiki.guildwars.com/wiki/Turtle_Shell: not against critical hits
            let is_soft = self.units[by].strikes_critically;
            // https://wiki.guildwars.com/wiki/Juggernaut_Toss: it lies on its back
            let is_flipped = unit.down_until > self.now;
            if way.is_damage() && fighter.shell > 0 && !is_soft && !is_flipped {
                points = (points - fighter.shell as f32).max(points.min(1.0));
            }
        }
        if way == Way::Steal {
            let less = unit.sum(|gives| match gives {
                Gives::LessPointsAndStolen(points) => Some(points as i32),
                _ => None,
            });
            let less = points.min(less.max(0) as f32);
            points -= less;
            self.units[target].last_kept_off = less;
            points = self.turn_to_health(target, points);
            points = self.guarded(target, points, way);
            // The last point is the one that kills
            points = points.min(self.units[target].health.max(0.0) + 1.0);
        } else if way.is_damage() {
            points *= unit.part_of_damage_of(way.kind());
            points *= unit.times(|gives| match gives {
                Gives::LessDamageFrom(condition, percent) if self.units[by].has(condition) => {
                    Some(-(percent as i32))
                }
                _ => None,
            });
            let less = unit.sum(|gives| match gives {
                Gives::LessPoints(points) | Gives::LessPointsAndStolen(points) => {
                    Some(points as i32)
                }
                Gives::LessFromCreature(name, points) if self.is_a(by, name) => Some(points as i32),
                _ => None,
            });
            let of_enchantments = unit.sum(|gives| match gives {
                Gives::LessForEnchantments(points, of) => {
                    let which = Which::KindOf(SkillKind::Enchantment, of);
                    let staying = unit.staying.iter();
                    let those = staying.filter(|it| is_left_by(which, it.kind, it.skill));
                    Some((those.count() as u32 * points) as i32)
                }
                _ => None,
            });
            let less = less + of_enchantments;
            let less = match points > 0.0 {
                true => less + self.units[target].wears_off(),
                false => less,
            };
            let unit = &self.units[target];
            let less = points.min(less.max(0) as f32);
            points -= less;
            let limit = unit.all_given().filter_map(|gives| match gives {
                Gives::Limit(percent) => Some(percent),
                _ => None,
            });
            let limit = limit.min().map(|percent| most * percent as f32 / 100.0);
            if let Some(limit) = limit.filter(|it| *it < points) {
                points = limit;
                is_limited = true;
            }
            if let Some(limit) = deals_at_most {
                points = points.min(limit);
            }
            self.units[target].last_kept_off = less;
            if less > 0.0 {
                self.react(target, by, When::Lessened);
            }
            points = self.absorb(target, points);
            points = self.spare(target, points);
            points = self.turn_to_health(target, points);
            points = self.minion_takes(target, by, points);
            points = self.guarded(target, points, way);
        }
        if points >= self.units[target].health && self.survives(target) {
            return;
        }
        if way != Way::Pay {
            self.log_hurt(target, by, points, matches!(way, Way::Damage(Some(_))));
        }
        let (now, id) = (self.now, self.units[by].id());
        let unit = &mut self.units[target];
        let told = Told::Hit {
            target: unit.id(),
            by: id,
            part: -points / unit.most_health(),
        };
        unit.hurt_at = Some(now);
        unit.agent.max_health = unit.max_health;
        if way.is_damage() {
            unit.gain_from_wounds(without_help, now);
        }
        if way.is_damage() {
            self.charge_urn(target, points);
        }
        let message = match way {
            Way::Damage(Some(_)) => FightMessage::DAMAGE,
            _ => FightMessage::ARMOR_IGNORING,
        };
        if way != Way::Pay {
            self.tells(message, told);
        }
        self.lose(target, points);
        self.wake(target, by);
        self.units[target].last_hit = points;
        self.units[by].last_dealt = points;
        if way.is_damage() && points > 0.0 {
            let hurts = &mut self.units[target].hurts;
            hurts.retain(|(at, _)| now - *at < ms(1_000));
            hurts.push((now, points));
            for staying in &mut self.units[target].staying {
                staying.hardest_hit = staying.hardest_hit.max(points);
            }
            self.react(by, target, When::Deals);
        }
        if !self.units[target].is_up() {
            self.units[by].kills += 1;
            self.react(by, target, When::Kills);
        } else if points > 0.0 && !way.is_loss() {
            self.react(target, by, When::Hurt);
            if is_limited {
                self.react(target, by, When::Limited);
            }
            if let Some(kind) = way.kind() {
                self.react_if(
                    target,
                    by,
                    |on| matches!(on, When::HurtBy(of) if of.covers(kind)),
                );
            }
        }
    }

    /// What happens before somebody takes a hit, whatever makes that hit less afterwards.
    // https://wiki.guildwars.com/wiki/Spirit_Bond and https://wiki.guildwars.com/wiki/Vengeful_Weapon
    fn react_before(&mut self, target: usize, by: usize, points: f32, way: Way) {
        if way.is_damage() {
            self.react_if(target, by, |on| match on {
                When::WouldTake(most) => points > most as f32,
                _ => false,
            });
        }
        if self.are_foes(target, by) {
            let master = self.units[by].minion.as_ref().map(|it| it.master);
            let master = master.and_then(|it| self.find(it));
            let from = master.filter(|&it| self.units[it].is_up()).unwrap_or(by);
            self.react(target, from, When::WouldLoseToFoe);
        }
    }

    /// Whoever steals gets what the other one has lost, and one more if that one dies.
    // https://wiki.guildwars.com/wiki/Life_stealing
    fn steal(&mut self, target: usize, by: usize, points: f32, skill: gw_core::SkillId) {
        let before = self.units[target].health;
        self.harm(target, by, points, Way::Steal);
        let unit = &self.units[target];
        let lost = match unit.is_up() {
            true => before - unit.health,
            false => before + 1.0,
        };
        self.gain_health(by, by, lost.clamp(0.0, points), skill);
    }

    /// Health that is no healing.
    // https://wiki.guildwars.com/wiki/Heal
    fn gain_health(&mut self, index: usize, by: usize, points: f32, skill: gw_core::SkillId) {
        let unit = &mut self.units[index];
        if unit.is_up() {
            let before = unit.health;
            unit.health = unit.most_health().min(unit.health + points);
            let useful = unit.health - before;
            self.log_healed((index, by), points, useful, skill);
            self.falls_in_spite_of_that(index);
        }
    }

    fn log_healed(
        &mut self,
        (target, by): (usize, usize),
        points: f32,
        useful: f32,
        skill: gw_core::SkillId,
    ) {
        if points > 0.0 {
            self.happened(Happened::Healed {
                target: self.units[target].id(),
                by: self.units[by].id(),
                skill,
                points,
                useful: useful.max(0.0),
            });
        }
    }

    /// A deep wound alone kills nobody, but whoever has no health left with it dies as soon as it gets or loses some. That it gets less
    /// than it needs does not save it.
    // https://wiki.guildwars.com/wiki/Deep_Wound#Notes
    fn falls_in_spite_of_that(&mut self, index: usize) {
        if self.units[index].health <= 0.0 && !self.stays_alive(index) {
            self.fell(index);
        }
    }

    /// What is left of a hit.
    // https://wiki.guildwars.com/wiki/Shield_of_Saint_Viktor
    fn absorb(&mut self, target: usize, points: f32) -> f32 {
        let mut left = points;
        for staying in &mut self.units[target].staying {
            let mut given = staying.stay.gives.iter();
            let most = given.find_map(|gives| match gives {
                Gives::Absorbs(most) => Some(*most),
                _ => None,
            });
            if let Some(most) = most {
                let takes = left.min(most.saturating_sub(staying.used) as f32);
                staying.used += takes.ceil() as u32;
                left -= takes;
                if staying.used >= most {
                    staying.until = self.now;
                }
            }
        }
        left
    }

    /// Whether something keeps it alive now. That works once, and heals.
    fn survives(&mut self, target: usize) -> bool {
        let heals = |it: &Staying| {
            it.stay.gives.iter().find_map(|gives| match gives {
                Gives::Survives(points) => Some(*points),
                _ => None,
            })
        };
        let staying = &mut self.units[target].staying;
        let Some(place) = staying.iter().position(|it| heals(it).is_some()) else {
            return false;
        };
        let gone = staying.remove(place);
        self.units[target].show_staying();
        self.heal(target, target, heals(&gone).unwrap_or(0) as f32, gone.skill);
        // Angelic Bond: once for all those who got it from the same use
        for unit in &mut self.units {
            let is_same =
                |it: &Staying| (it.skill, it.by, it.until) == (gone.skill, gone.by, gone.until);
            unit.staying
                .retain(|it| it.stay.condition.is_some() || !is_same(it));
            unit.show_staying();
        }
        let deeds = gone.stay.on.iter().filter(|(on, _)| *on == When::Survives);
        let deeds: Vec<_> = deeds.map(|(_, deed)| deed.clone()).collect();
        let by = By {
            index: self.find(gone.by).unwrap_or(target),
            cause: (gone.skill, gone.kind),
            holder: Some(target),
        };
        let at = self.units[target].agent.position;
        self.perform_all(by, Some(target), at, &deeds);
        true
    }

    /// The next hit heals instead, up to a limit. Returns what is left of the hit.
    fn turn_to_health(&mut self, target: usize, points: f32) -> f32 {
        let turns = |it: &Staying| {
            let mut gives = it.stay.gives.iter();
            gives.find_map(|gives| match gives {
                Gives::TurnsToHealth(most) => Some(*most as f32),
                _ => None,
            })
        };
        let each_time = self.units[target].most(|gives| match gives {
            Gives::AllToHealth(most) => Some(most),
            _ => None,
        }) as f32;
        if each_time > 0.0 && points > 0.0 {
            self.heal(target, target, points.min(each_time), NO_SKILL);
            return (points - each_time).max(0.0);
        }
        let staying = &mut self.units[target].staying;
        let place = staying.iter().position(|it| turns(it).is_some());
        let Some(place) = place.filter(|_| points > 0.0) else {
            return points;
        };
        let turned = staying.remove(place);
        let most = turns(&turned).unwrap_or(0.0);
        self.heal(target, target, points.min(most), turned.skill);
        (points - most).max(0.0)
    }

    /// The nearest own minion takes a part. Returns what is left.
    fn minion_takes(&mut self, target: usize, by: usize, points: f32) -> f32 {
        let percent = self.units[target].most(|gives| match gives {
            Gives::MinionTakes(percent) => Some(percent),
            _ => None,
        });
        let Some(minion) = self.nearest_minion(target).filter(|_| percent > 0) else {
            return points;
        };
        let part = points * percent as f32 / 100.0;
        self.harm(minion, by, part, Way::Lose);
        points - part
    }

    pub(super) fn nearest_minion(&self, index: usize) -> Option<usize> {
        let own = &self.units[index];
        let away = |it: usize| self.units[it].distance_to(own);
        let minions = self.minions_of(index).into_iter();
        minions.min_by(|&a, &b| away(a).total_cmp(&away(b)))
    }

    /// Health that whoever uses a skill pays for it.
    // https://wiki.guildwars.com/wiki/Sacrifice: a part of the most health, and nothing makes it less
    pub(super) fn sacrifice(&mut self, index: usize, percent: u32) {
        let more = self.units[index].sum(|gives| match gives {
            Gives::MoreSacrifice(percent) => Some(percent as i32),
            _ => None,
        });
        let part = percent as f32 * (100 + more) as f32 / 10_000.0;
        // Less with a deep wound: "you can reduce sacrifice costs by lowering your maximum health"
        let points = self.units[index].most_health() * part;
        self.lose(index, points);
        if !self.units[index].is_up() {
            self.units[index].forget_resurrection();
        }
        self.react(index, index, When::Sacrifices);
    }

    /// How long a knock down of this time is with the insignias of whoever did it.
    fn lies_for(&self, by: By, target: usize, time: Duration) -> Duration {
        let own = &self.units[by.index];
        let is_longer = own.fighter.as_ref().is_some_and(|it| it.longer_knock_downs);
        // Of what a skill does to its own user only this one: https://wiki.guildwars.com/wiki/Stonefist_Insignia
        let counts = self.units[target].is_against(own) || by.cause.0 == GRAPPLE;
        let (more, most) = LONGER_KNOCK_DOWNS;
        match is_longer && counts {
            true => time.max((time + more).min(most)),
            false => time,
        }
    }

    /// Lies on the ground, and whatever it did is stopped. Somebody who lies there already does not fall again.
    // https://wiki.guildwars.com/wiki/Knock_down
    fn knock_down(&mut self, index: usize, by: usize, time: Duration) {
        let now = self.now;
        let unit = &self.units[index];
        if unit.down_until > now {
            return;
        }
        if unit.is_immune(Immune::KnockDown) {
            self.react(index, by, When::KeepsUp);
            self.count_down(index, When::KnockedDown);
            return;
        }
        self.topple(index, by, time);
    }

    fn topple(&mut self, index: usize, by: usize, time: Duration) {
        let now = self.now;
        let at_least = |unit: &Unit| {
            let times = unit.all_given().filter_map(|gives| match gives {
                Gives::LiesFor(time) => Some(time),
                _ => None,
            });
            times.max().unwrap_or_default()
        };
        let time = time.max(at_least(&self.units[index]));
        self.stop_skill(index);
        let unit = &mut self.units[index];
        unit.breaks_off_attack();
        unit.agent.velocity = (0.0, 0.0);
        unit.down_until = now + time;
        unit.free_at = unit.free_at.max(unit.down_until);
        if unit.spirit.is_some() {
            unit.next_hit = unit.next_hit.max(unit.down_until);
        }
        unit.agent.model_state = Agent::STATE_KNOCKED_DOWN;
        self.happened(Happened::KnockedDown {
            target: self.units[index].id(),
            by: self.units[by].id(),
            lasts: time,
        });
        self.react(index, by, When::KnockedDown);
    }

    /// A boss is dead: the party has more morale, and all its skills are ready.
    // https://wiki.guildwars.com/wiki/Morale_Boost
    pub(super) fn rejoice(&mut self) {
        let now = self.now;
        for unit in self.units.iter_mut().filter(|unit| unit.is_party()) {
            unit.set_morale(unit.toll.morale + MORALE_OF_BOSS);
            for slot in unit.skills.iter_mut().filter(|_| unit.fell_at.is_none()) {
                slot.ready_at = slot.ready_at.min(now);
            }
        }
    }

    /// What was to happen at its death does. It has no health any more, but still has everything on.
    pub(super) fn dies(&mut self, index: usize) {
        // Everybody dies only once, so this always comes to an end. Edge of Extinction killed up to 12 mantids at the same moment and all
        // others just after them in four recordings, also those that had lost much less
        let depth = std::mem::take(&mut self.depth);
        self.react(index, index, When::Dies);
        self.depth = depth;
        let Some(state) = &self.units[index].spirit else {
            return;
        };
        let deeds = state.is.when_dies.clone();
        if deeds.is_empty() {
            return;
        }
        let by = By {
            index,
            cause: (state.skill, SkillKind::Other),
            holder: Some(index),
        };
        let at = self.units[index].agent.position;
        self.perform_all(by, Some(index), at, &deeds);
    }

    /// What some foes do to those around them when they die.
    pub(super) fn explode(&mut self, index: usize) {
        let own = &self.units[index];
        let explodes = own.fighter.as_ref().and_then(|it| it.explodes);
        let Some((points, range)) = explodes else {
            return;
        };
        let around = To::FoesAround {
            range,
            with_target: false,
            most: None,
        };
        let at = own.agent.position;
        let by = By {
            index,
            cause: (gw_core::SkillId(0), SkillKind::Other),
            holder: None,
        };
        for target in self.those(by, None, at, around) {
            self.because_of(NO_SKILL, |world| {
                world.harm(target, index, points as f32, Way::Damage(None));
            });
        }
    }

    fn log_hurt(&mut self, target: usize, by: usize, points: f32, by_armor: bool) {
        self.note_damage(target, by, points);
        let unit = &self.units[target];
        let who = super::who(unit);
        let what = Happened::Hurt {
            target: unit.id(),
            who,
            by: self.units[by].id(),
            points: points.min(unit.health.max(0.0)),
            dealt: points,
            by_armor,
            critical: by_armor && self.units[by].strikes_critically,
            skill: self.because,
        };
        self.happened(what);
    }

    fn lose(&mut self, index: usize, points: f32) {
        if points <= 0.0 {
            return;
        }
        let now = self.now;
        let unit = &mut self.units[index];
        let (before, most) = (unit.health, unit.most_health());
        unit.stir(now);
        unit.health -= points;
        let now = unit.health;
        if now <= 0.0 {
            if !self.stays_alive(index) {
                self.fell(index);
            }
            return;
        }
        let falls_below = |part: f32| before >= most * part && now < most * part;
        if falls_below(0.5) {
            self.react(index, index, When::BelowHalf);
        }
        if falls_below(0.25) {
            self.react(index, index, When::BelowQuarter);
        }
    }

    /// Whether somebody has got away from whoever has put something on it that waits for that.
    fn tell_apart(&mut self, index: usize) {
        let own = &self.units[index];
        let waits = own.staying.iter().filter_map(|it| {
            let mut whens = it.stay.on.iter();
            let far = whens.find_map(|(on, _)| match on {
                When::Apart(far) => Some(*far),
                _ => None,
            })?;
            let maker = &self.units[self.find(it.by)?];
            (maker.is_up() && maker.distance_to(own) > far as f32).then_some((it.by, far))
        });
        for (by, far) in waits.collect::<Vec<_>>() {
            self.react_to(index, index, |it, on| it.by == by && on == When::Apart(far));
        }
    }

    /// Something that stays on `index` does what it does at such a moment. `other` is the one it happens to.
    pub(super) fn react(&mut self, index: usize, other: usize, when: When) {
        self.react_if(index, other, |on| on == when);
    }

    fn react_if(&mut self, index: usize, other: usize, is_now: impl Fn(When) -> bool) {
        self.react_to(index, other, |_, on| is_now(on));
    }

    /// Only what `is_now` says of each thing that it has on.
    fn react_to(&mut self, index: usize, other: usize, is_now: impl Fn(&Staying, When) -> bool) {
        if self.depth >= DEEPEST || self.units[index].staying.is_empty() {
            return;
        }
        let counts = |staying: &Staying| match staying.stay.counts {
            Some(counts) => is_now(staying, counts),
            None => {
                let mut on = staying.stay.on.iter();
                is_now(staying, When::Hits) && on.any(|(on, _)| is_now(staying, *on))
            }
        };
        let mut found = Vec::new();
        let now = self.now;
        for staying in &mut self.units[index].staying {
            let since = (staying.stay.lasts + now).saturating_sub(staying.until);
            let deeds = staying.stay.on.iter();
            let deeds = deeds.filter(|(on, _)| is_now(staying, *on));
            let deeds: Vec<_> = deeds.map(|(_, deed)| deed.clone()).collect();
            if !deeds.is_empty() {
                let cause = (staying.skill, staying.kind);
                found.push((staying.by, cause, since, staying.hardest_hit, deeds));
            }
            if counts(staying)
                && let Some(times) = &mut staying.times
            {
                *times = times.saturating_sub(1);
                if *times == 0 {
                    staying.until = self.now;
                }
            }
        }
        self.depth += 1;
        for (by, cause, since, hardest_hit, deeds) in found {
            self.units[index].last_on = since;
            self.units[index].hardest_hit = hardest_hit;
            let by = By {
                index: self.find(by).unwrap_or(index),
                cause,
                holder: Some(index),
            };
            let at = self.units[other].agent.position;
            self.perform_all(by, Some(other), at, &deeds);
        }
        self.depth -= 1;
        // What has no times left does not work once more before the end of this moment
        let now = self.now;
        let used_up = |it: &mut Staying| it.until <= now && it.times == Some(0);
        let gone: Vec<_> = self.units[index].staying.extract_if(.., used_up).collect();
        if !gone.is_empty() {
            self.units[index].show_staying();
        }
        for staying in gone {
            self.end_of(index, &staying, true);
        }
    }

    /// Something was avoided because of what somebody has on.
    fn count_down(&mut self, index: usize, when: When) {
        let mut staying = self.units[index].staying.iter();
        if !staying.any(|it| it.stay.counts == Some(when)) {
            return;
        }
        let now = self.now;
        for staying in &mut self.units[index].staying {
            if staying.stay.counts == Some(when)
                && let Some(times) = &mut staying.times
            {
                *times = times.saturating_sub(1);
                if *times == 0 {
                    staying.until = now;
                }
            }
        }
    }

    /// A skill has been used.
    pub(super) fn perform(&mut self, index: usize, target: usize, skill: &SimSkill) {
        // Both hits of a dual attack do everything, and each can miss by itself
        // https://wiki.guildwars.com/wiki/Dual_attack
        let is_dual = skill.kind == SkillKind::Attack && skill.data.combo == 3;
        if is_dual {
            self.strikes_again(index, target, Some(skill.clone()));
        }
        self.perform_once(index, target, skill);
    }

    /// What a skill does to a place, whose target has died.
    pub(super) fn perform_at(&mut self, index: usize, at: Position, skill: &SimSkill) {
        let by = By {
            index,
            cause: (skill.data.id, skill.kind),
            holder: None,
        };
        self.perform_all(by, None, at, &skill.deeds);
    }

    fn perform_once(&mut self, index: usize, target: usize, skill: &SimSkill) {
        let by = By {
            index,
            cause: (skill.data.id, skill.kind),
            holder: None,
        };
        if skill.kind == SkillKind::Attack && !skill.is_without_weapon {
            let blow = self.blow_of(by, target, skill);
            let mut lands = self.strike(index, target, &blow);
            // Each of several arrows can miss or be blocked by itself
            // https://wiki.guildwars.com/wiki/Dual_Shot: "there are likely 2 hits"
            for _ in 0..blow.again {
                if self.units[target].is_up() && self.strike(index, target, &blow) == Lands::Hits {
                    lands = Lands::Hits;
                }
            }
            let mut struck = u32::from(lands == Lands::Hits);
            if let Some(range) = blow.around {
                let to = To::FoesNear { range, most: None };
                let at = self.units[index].agent.position;
                for other in self.those(by, None, at, to) {
                    if other != target {
                        let its = self.strike(index, other, &blow);
                        struck += u32::from(its == Lands::Hits);
                    }
                }
            } else {
                for other in self.others_in_reach(index, target, blow.beside) {
                    let its = self.strike_beside(by, other, skill);
                    struck += u32::from(its == Lands::Hits);
                }
            }
            self.units[index].last_struck = struck;
            if lands == Lands::Hits {
                let me = self.units[index].id();
                self.react_to(target, index, |it, on| match on {
                    When::HitByMaker(which) if it.by == me => {
                        is_one_of(which, skill, skill.data.id)
                    }
                    _ => false,
                });
                self.react_if(index, target, |on| match on {
                    When::HitsWith(which) => is_one_of(which, skill, skill.data.id),
                    _ => false,
                });
            }
            if lands != Lands::Hits {
                self.after_failed_attack(by, target, skill, lands);
                return;
            }
        }
        self.go_on_with_chain(index, skill, target);
        let mut at = self.units[target].agent.position;
        if skill.needs_corpse {
            match (self.corpse_for(index), skill.without_corpse) {
                (Some(corpse), _) => {
                    self.units[corpse].lose_corpse();
                    at = self.units[corpse].agent.position;
                }
                (None, Some(percent)) => {
                    self.sacrifice(index, percent);
                    at = self.units[index].agent.position;
                }
                (None, None) => return,
            }
        }
        if by.cause.1 == SkillKind::Ritual {
            self.count_ritual(index);
        }
        self.perform_all(by, Some(target), at, &skill.deeds);
        self.react_if(index, target, |on| match on {
            When::Did(which) => is_one_of(which, skill, skill.data.id),
            _ => false,
        });
    }

    /// An attack skill with a scythe does to the others what it does to its target.
    fn strike_beside(&mut self, by: By, other: usize, skill: &SimSkill) -> Lands {
        let blow = self.blow_of(by, other, skill);
        let lands = self.strike(by.index, other, &blow);
        if lands == Lands::Hits && self.units[other].is_up() {
            // What whoever does it loses for that is lost once, with the hit on the target
            let own = skill.deeds.iter().filter(|deed| deed.to == To::Own);
            let done = self.expected(by.index, other, own);
            let deeds = skill.deeds.iter().filter(|deed| deed.to == To::Target);
            let deeds: Vec<_> = deeds.cloned().collect();
            let at = self.units[other].agent.position;
            self.perform_with(by, Some(other), at, &deeds, done);
        }
        lands
    }

    /// The attack that a skill is.
    fn blow_of(&self, by: By, target: usize, skill: &SimSkill) -> Blow {
        let mut blow = Blow {
            skill: Some(by.cause.0),
            ..Blow::default()
        };
        let more = self.units[by.index].sum(|gives| match gives {
            Gives::StrikeHarderWith(which, points) if is_one_of(which, skill, skill.data.id) => {
                Some(points)
            }
            _ => None,
        });
        blow.more += more.max(0) as u32;
        let nothing = self.expected(by.index, target, &skill.deeds);
        for deed in &skill.deeds {
            if !self.applies(by, Some(target), deed, &nothing)
                || !self.suits(by.index, target, deed)
            {
                continue;
            }
            let count = deed.count;
            let points = count.map(|it| self.points_for(by, Some(target), it, &nothing));
            match deed.what {
                Does::StrikeHarder(own) => blow.more += points.unwrap_or(own),
                Does::StrikePercent(percent) => blow.percent += percent,
                Does::Pierce(percent) => blow.pierces += percent,
                Does::Unblockable => blow.unblockable = true,
                Does::Critical => blow.critical = true,
                Does::Twice => blow.again = 1,
                Does::Thrice => blow.again = 2,
                Does::StrikeMore { most, range } => blow.beside = Some((most, range)),
                Does::StrikeAll(range) => blow.around = Some(range),
                Does::StrikeAs(kind) => blow.kind = Some(kind),
                _ => {}
            }
        }
        blow
    }

    /// What an attack skill will have interrupted and removed once it has hit, because its damage goes by that.
    fn expected<'a>(
        &self,
        index: usize,
        target: usize,
        deeds: impl IntoIterator<Item = &'a Deed>,
    ) -> Done {
        let mut done = Done::default();
        let unit = &self.units[target];
        let cast = unit.cast.and_then(|cast| unit.skills.get(cast.slot));
        let can_be_stopped = !unit.is_immune(Immune::Interrupt);
        for deed in deeds {
            match deed.what {
                Does::Interrupt { only_spells } => {
                    if let Some(kind) = cast.map(|slot| slot.skill.kind)
                        && can_be_stopped
                        && (kind.is_spell() || !only_spells)
                    {
                        (done.interrupted, done.interrupted_spell) = (true, kind.is_spell());
                    } else if !only_spells && can_be_stopped {
                        done.interrupted |= unit.shoots_as_spirit(self.now);
                    }
                }
                Does::RemoveKind(SkillKind::Enchantment, _) | Does::RemoveEnchantment => {
                    let from = if deed.to == To::Own { index } else { target };
                    done.removed += u32::from(self.units[from].is_enchanted());
                }
                Does::RemoveKindOf(SkillKind::Enchantment, _, of) => {
                    let from = if deed.to == To::Own { index } else { target };
                    let which = Which::KindOf(SkillKind::Enchantment, of);
                    let mut staying = self.units[from].staying.iter();
                    let has_one = staying.any(|it| is_left_by(which, it.kind, it.skill));
                    done.removed += u32::from(has_one);
                }
                _ => {}
            }
        }
        done
    }

    /// Less armor, or more, as long as a skill is being used.
    pub(super) fn expose(
        &mut self,
        index: usize,
        skill: gw_core::SkillId,
        armor: i32,
        time: Duration,
    ) {
        let by = self.units[index].id();
        self.units[index].staying.push(Staying {
            skill,
            kind: SkillKind::Other,
            by,
            since: self.now,
            until: self.now + time,
            times: None,
            used: 0,
            hardest_hit: 0.0,
            outbreak: None,
            stay: Stay::new(time).gives(Gives::SpecialArmor(armor)),
        });
    }

    /// For a moment after a shrine, nothing can take health from it, and no condition or hex gets on it.
    // https://wiki.guildwars.com/wiki/Untouchable
    pub(super) fn make_untouchable(&mut self, index: usize) {
        let time = ms(5_000);
        let immune = [
            Immune::Damage,
            Immune::HealthLoss,
            Immune::Conditions,
            Immune::Hexes,
        ];
        let stay = immune
            .into_iter()
            .fold(Stay::new(time), |stay, to| stay.gives(Gives::Immune(to)));
        let by = self.units[index].id();
        self.units[index].staying.push(Staying {
            skill: UNTOUCHABLE,
            kind: SkillKind::Other,
            by,
            since: self.now,
            until: self.now + time,
            times: None,
            used: 0,
            hardest_hit: 0.0,
            outbreak: None,
            stay,
        });
    }

    /// Some attack skills do something when they are blocked.
    fn after_failed_attack(&mut self, by: By, target: usize, skill: &SimSkill, lands: Lands) {
        let deeds: Vec<_> = skill
            .deeds
            .iter()
            .filter(|deed| match deed.only_if {
                OnlyIf::Blocked => lands == Lands::Blocked,
                OnlyIf::Fails => true,
                _ => false,
            })
            .cloned()
            .collect();
        let at = self.units[target].agent.position;
        let done = Done {
            blocked: true,
            ..Done::default()
        };
        self.perform_with(by, Some(target), at, &deeds, done);
    }

    /// One of the rituals that Soul Twisting makes easy is used up.
    fn count_ritual(&mut self, index: usize) {
        let now = self.now;
        let staying = self.units[index].staying.iter_mut();
        for staying in staying.filter(|it| it.stay.gives.contains(&Gives::EasyRituals)) {
            if let Some(times) = &mut staying.times {
                *times = times.saturating_sub(1);
                if *times == 0 {
                    staying.until = now;
                }
            }
        }
    }

    fn applies(&self, by: By, target: Option<usize>, deed: &Deed, done: &Done) -> bool {
        let own = &self.units[by.index];
        let hexes = |unit: &Unit| {
            let staying = unit.staying.iter();
            staying.filter(|it| it.kind == SkillKind::Hex).count()
        };
        let is_spirit_near = || self.has_spirit_near(by.index);
        match deed.only_if {
            OnlyIf::Always => true,
            OnlyIf::Interrupted => done.interrupted,
            OnlyIf::UsedSkill => done.used_skill,
            OnlyIf::OwnNot(when) => !self.holds(own, when),
            OnlyIf::InterruptedSpell => done.interrupted_spell,
            OnlyIf::Removed => done.removed > 0,
            OnlyIf::HexOf(of) => target.is_some_and(|it| self.units[it].has_hex_of(of)),
            OnlyIf::NoHexOf(of) => target.is_some_and(|it| !self.units[it].has_hex_of(of)),
            OnlyIf::NothingRemoved => done.removed == 0,
            OnlyIf::TargetAttacks => target.is_some_and(|it| self.is_attacking(&self.units[it])),
            OnlyIf::InterruptedAttack => done.interrupted_attack,
            OnlyIf::LessHealth => target.is_some_and(|it| own.health < self.units[it].health),
            OnlyIf::Critical => own.last_critical,
            OnlyIf::HitForMore(points) => {
                let hit = by.holder.map_or(0.0, |it| self.units[it].last_hit);
                hit > points as f32
            }
            OnlyIf::Blocked | OnlyIf::Fails => done.blocked,
            OnlyIf::Own(when) => self.holds(own, when),
            OnlyIf::MoreHealth => target.is_some_and(|it| own.health > self.units[it].health),
            OnlyIf::HexOrEnchantment => target.is_some_and(|target| {
                let mut staying = self.units[target].staying.iter();
                staying.any(|it| matches!(it.kind, SkillKind::Hex | SkillKind::Enchantment))
            }),
            OnlyIf::Hexes(count) => target.is_some_and(|it| hexes(&self.units[it]) >= count),
            OnlyIf::HealthBelow(percent) => own.health_part() * 100.0 < percent as f32,
            OnlyIf::SpiritNear => is_spirit_near(),
            OnlyIf::SpiritOrCorpseNear => {
                let mut units = self.units.iter();
                is_spirit_near()
                    || units.any(|it| {
                        it.agent.is_dead()
                            && it.leaves_corpse
                            && it.distance_to(own) <= range::exact::EARSHOT
                    })
            }
            OnlyIf::SpiritNearOrItem => {
                self.holds(own, While::Has(SkillKind::Item)) || is_spirit_near()
            }
            OnlyIf::Overcast => own.overcast > 0.0,
            OnlyIf::MoreEnergy => target.is_some_and(|it| own.energy > self.units[it].energy),
            OnlyIf::Enchanted => target.is_some_and(|it| self.units[it].is_enchanted()),
            OnlyIf::NotEnchanted => target.is_some_and(|it| !self.units[it].is_enchanted()),
            OnlyIf::LastHexOf(profession) => target.is_some_and(|it| {
                let staying = self.units[it].staying.iter();
                let which = Which::KindOf(SkillKind::Hex, profession);
                let those = staying.filter(|it| is_left_by(which, it.kind, it.skill));
                those.count() <= 1
            }),
            OnlyIf::NoFewerEnchantments => target.is_some_and(|it| {
                let count = |unit: &Unit| {
                    let staying = unit.staying.iter();
                    staying
                        .filter(|it| it.kind == SkillKind::Enchantment)
                        .count()
                };
                count(&self.units[it]) >= count(own)
            }),
            OnlyIf::Killed => target.is_some_and(|it| !self.units[it].is_up()),
            OnlyIf::WorstMorale => target.is_some_and(|it| self.units[it].has_worst_morale()),
            OnlyIf::HolderHealthier => target.zip(by.holder).is_some_and(|(target, holder)| {
                self.units[holder].health > self.units[target].health
            }),
            OnlyIf::OtherTarget => target.is_some_and(|it| it != by.index),
            OnlyIf::TargetHas(skill) => {
                target.is_some_and(|it| self.units[it].has_from(skill, None))
            }
            OnlyIf::HexNear(attribute, range) => self.units.iter().any(|unit| {
                let near = |it: usize| unit.distance_to(&self.units[it]) <= range as f32;
                unit.can_be_hurt()
                    && unit.is_against(own)
                    && unit.has_hex_of(attribute)
                    && (near(by.index) || target.is_some_and(near))
            }),
            OnlyIf::RemovedOf(profession) => {
                let mut removed = done.removed_skills.iter();
                removed.any(|it| is_of_profession(*it, profession))
            }
            OnlyIf::StruckSeveral => own.last_struck > 1,
            OnlyIf::NoBoss => target.is_some_and(
                |it| !matches!(&self.units[it].role, Role::Foe { kind, .. } if kind.boss),
            ),
            OnlyIf::HexOfProfession(profession) => target.is_some_and(|it| {
                let which = Which::KindOf(SkillKind::Hex, profession);
                let mut staying = self.units[it].staying.iter();
                staying.any(|it| is_left_by(which, it.kind, it.skill))
            }),
            OnlyIf::PetHealthier => self
                .pet_of(by.index)
                .is_some_and(|pet| self.units[pet].health > own.health),
            OnlyIf::HealthierThanPet => self
                .pet_of(by.index)
                .is_some_and(|pet| self.units[pet].health < own.health),
            OnlyIf::DeadAllyNear => {
                let dead = To::Dead(range::exact::EARSHOT);
                !self.those(by, target, own.agent.position, dead).is_empty()
            }
            OnlyIf::HolderWeaker => target.zip(by.holder).is_some_and(|(target, holder)| {
                self.units[holder].health < self.units[target].health
            }),
            OnlyIf::HolderHasNoOther(which) => by.holder.is_some_and(|holder| {
                let mut staying = self.units[holder].staying.iter();
                !staying.any(|it| it.skill != by.cause.0 && is_left_by(which, it.kind, it.skill))
            }),
            OnlyIf::HolderIs(when) => {
                let holder = by.holder.map(|it| &self.units[it]);
                holder.is_some_and(|it| self.holds(it, when))
            }
            OnlyIf::NoFoeNear(range) => !self.has_near(by.index, range as f32, true),
            OnlyIf::CreatureNear(name, range) => (0..self.units.len()).any(|it| {
                let unit = &self.units[it];
                unit.can_be_hurt()
                    && unit.is_against(own)
                    && unit.distance_to(own) <= range as f32
                    && self.is_a(it, name)
            }),
        }
    }

    /// Whether somebody else of the other side or of its own is this close.
    fn has_near(&self, index: usize, range: f32, is_enemy: bool) -> bool {
        let own = &self.units[index];
        self.units.iter().enumerate().any(|(other, unit)| {
            other != index
                && unit.can_be_hurt()
                && unit.is_against(own) == is_enemy
                && unit.distance_to(own) <= range
        })
    }

    pub(super) fn is_attacking(&self, unit: &Unit) -> bool {
        matches!(unit.doing, Doing::Attack(_)) && unit.next_hit > self.now
            || unit.uses_attack_skill()
    }

    /// Whether somebody is one of those that a deed is against.
    pub(super) fn suits(&self, own: usize, target: usize, deed: &Deed) -> bool {
        let (own, unit) = (&self.units[own], &self.units[target]);
        let has_kind = |kind| unit.staying.iter().any(|it| it.kind == kind);
        let is = |against: &Against| match *against {
            Against::Casting => unit.uses_skill(self.now),
            Against::Attacking => self.is_attacking(unit),
            Against::Moving => unit.is_moving(),
            Against::NearCorpse(range) => self
                .units
                .iter()
                .any(|it| it.agent.is_dead() && it.leaves_corpse && it.distance_to(unit) <= range),
            Against::NearAnySpirit(range) => self
                .units
                .iter()
                .any(|it| it.spirit.is_some() && it.is_up() && it.distance_to(unit) <= range),
            Against::NotHexed => !has_kind(SkillKind::Hex),
            Against::Spirit => unit.spirit.is_some(),
            Against::Model(model) => unit.agent.model == model,
            Against::OtherThan(model) => unit.agent.model != model,
            Against::Character(profession) => unit.is_character_of(profession),
            Against::NoSpirit => unit.spirit.is_none(),
            Against::Minion => unit.minion.as_ref().is_some_and(|it| !it.is_pet),
            Against::DeadPet => unit.lost_pet,
            Against::Hexed => has_kind(SkillKind::Hex),
            Against::Enchanted => unit.is_enchanted(),
            Against::SufferingAndMore => {
                let has_more = has_kind(SkillKind::Hex) || unit.is_enchanted();
                has_more && unit.staying.iter().any(|it| it.stay.condition.is_some())
            }
            Against::Using(kind) => unit.used_kind() == Some(kind),
            Against::NotUsingSkill => unit.cast.is_none(),
            Against::CastingSpell => unit.used_kind().is_some_and(SkillKind::is_spell),
            Against::HexedCasting => unit.cast.is_some() && has_kind(SkillKind::Hex),
            Against::LessEnergy => unit.energy < own.energy,
            Against::Idle => {
                let attacks = matches!(unit.doing, Doing::Attack(_)) && unit.next_hit > self.now;
                let used = unit.used_kind();
                !attacks && used.is_none_or(|it| !it.is_spell() && it != SkillKind::Attack)
            }
            Against::NearSpirit => self
                .nearest_spirit(target)
                .is_some_and(|it| self.units[it].distance_to(unit) <= range::exact::EARSHOT),
            Against::Within(range) => unit.distance_to(own) <= range,
            // https://wiki.guildwars.com/wiki/Churning_Earth: that of foes in hard mode counts too
            Against::Faster => unit.is_so(While::Moving) && unit.part_of_speed() > 1.0,
            Against::TwoConditions => {
                let staying = unit.staying.iter();
                staying.filter(|it| it.stay.condition.is_some()).count() >= 2
            }
            Against::UsingNoAttack => unit.used_kind().is_some_and(|it| it != SkillKind::Attack),
            Against::AnyCondition => unit.staying.iter().any(|it| it.stay.condition.is_some()),
            Against::Condition(condition) => unit.has(condition),
            Against::Summoned => {
                let state = unit.minion.as_ref();
                unit.spirit.is_some() || state.is_some_and(|it| !it.is_pet)
            }
            Against::HealthBelow(percent) => unit.health_part() * 100.0 < percent as f32,
            Against::HealthAbove(percent) => unit.health_part() * 100.0 > percent as f32,
            Against::MoreHealth => unit.health > own.health,
            Against::LessHealth => unit.health < own.health,
            Against::KnockedDown => unit.down_until > self.now,
            Against::Standing => !unit.is_moving(),
            Against::Mastery => unit.has_mastery(),
            Against::Has(kind) => has_kind(kind),
            Against::NearEnemy(range) => self.has_near(target, range, true),
            Against::Alone(range) => !self.has_near(target, range, false),
            Against::Creature(name) => self.is_a(target, name),
            Against::NoCreature(name) => !self.is_a(target, name),
        };
        deed.against.is_empty() || deed.against.iter().any(is)
    }

    pub(super) fn nearest_spirit(&self, index: usize) -> Option<usize> {
        let own = &self.units[index];
        let spirits = self.units.with(Mark::Spirit);
        let spirits = spirits
            .filter(|(_, unit)| unit.spirit.is_some() && unit.is_up() && !unit.is_against(own));
        spirits
            .min_by(|(_, a), (_, b)| a.distance_to(own).total_cmp(&b.distance_to(own)))
            .map(|(index, _)| index)
    }

    /// The nearest spirit, whoever made it.
    pub(super) fn spirit_to_drain(&self, index: usize) -> Option<usize> {
        let own = &self.units[index];
        let units = self.units.with(Mark::Spirit);
        let spirits = units.filter(|(_, it)| it.spirit.is_some() && it.is_up());
        spirits
            .map(|(index, it)| (index, it.distance_to(own)))
            .filter(|(_, away)| *away <= range::exact::SPELL)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(index, _)| index)
    }

    /// Adds up what a deed counts, at the moment.
    fn points_for(
        &self,
        by: By,
        target: Option<usize>,
        count: crate::fight::Count,
        done: &Done,
    ) -> u32 {
        let own = &self.units[by.index];
        let kinds = |unit: &Unit, kind| {
            let staying = unit.staying.iter();
            staying.filter(|it| it.kind == kind).count() as u32
        };
        let conditions = |unit: &Unit| {
            let staying = unit.staying.iter();
            staying.filter(|it| it.stay.condition.is_some()).count() as u32
        };
        let of_target = |what: &dyn Fn(&Unit) -> u32| target.map_or(0, |it| what(&self.units[it]));
        let holder = &self.units[by.holder.unwrap_or(by.index)];
        let count_near = |which: &dyn Fn(&Unit) -> bool, range: f32| {
            let units = self.units.iter();
            let near = units.filter(|unit| which(unit) && unit.distance_to(own) <= range);
            near.count() as u32
        };
        let most = count.most.unwrap_or(u32::MAX);
        // https://wiki.guildwars.com/wiki/Second_Wind: "takes fractional points of overcast into account"
        if let (Per::OwnOvercast, Each::Points(points)) = (count.of, count.each) {
            return ((own.overcast.max(0.0) * points as f32) as u32).min(most);
        }
        let number = match count.of {
            Per::EnergyLost => done.energy_lost,
            Per::Removed => done.removed,
            Per::HexOn => of_target(&|it| kinds(it, SkillKind::Hex)),
            Per::EnchantmentOn => of_target(&|it| kinds(it, SkillKind::Enchantment)),
            Per::ConditionOn => of_target(&conditions),
            Per::AdrenalineSkillOn => of_target(&|it| {
                let skills = it.skills.iter();
                skills.filter(|it| it.skill.data.adrenaline > 0).count() as u32
            }),
            Per::OwnEnchantment => kinds(own, SkillKind::Enchantment),
            Per::OwnCondition => conditions(own),
            Per::SpiritNear => count_near(
                &|it| it.spirit.is_some() && it.is_up(),
                range::exact::EARSHOT,
            ),
            Per::HealthLost => done.health_lost.round() as u32,
            Per::SecondAlive => {
                let made = own
                    .spirit
                    .as_ref()
                    .map(|it| self.now.saturating_sub(it.made));
                made.unwrap_or_default().as_secs() as u32
            }
            Per::AllyNear => count_near(
                &|it| is_member(it) && it.is_up() && !it.is_against(own),
                range::exact::EARSHOT,
            ),
            Per::FoeAround(range) => {
                count_near(&|it| it.can_be_hurt() && it.is_against(own), range as f32)
            }
            Per::DeadAlly => count_near(
                &|it| is_member(it) && !it.is_up() && !it.is_against(own),
                range::exact::EARSHOT,
            ),
            Per::DeadFoe => count_near(
                &|it| is_member(it) && !it.is_up() && it.is_against(own),
                range::exact::EARSHOT,
            ),
            Per::Damage => holder.last_hit as u32,
            Per::DamageDealt => holder.last_dealt as u32,
            Per::DamageKeptOff => holder.last_kept_off as u32,
            Per::Cost => holder.last_cost,
            Per::BaseCost => {
                let used = holder.last_used.and_then(|slot| holder.skills.get(slot));
                used.map_or(0, |slot| slot.skill.data.energy)
            }
            Per::AlliedMinion => self.undead_beside(by.index).len() as u32,
            Per::MostHealth => own.most_health() as u32,
            Per::OwnHealth => own.health.max(0.0) as u32,
            Per::OwnEnergy => own.energy.max(0.0) as u32,
            Per::SecondOn => holder.last_on.as_secs() as u32,
            Per::BegunSecondOn => holder.last_on.as_millis().div_ceil(1_000) as u32,
            Per::HardestHit => holder.hardest_hit as u32,
            Per::RemovedOf(profession) => {
                let of = |id: &&gw_core::SkillId| is_of_profession(**id, profession);
                done.removed_skills.iter().filter(of).count() as u32
            }
            Per::OwnSummoned => {
                let me = own.id();
                count_near(
                    &|it| {
                        let spirit = it.spirit.as_ref().map(|it| it.master);
                        let minion = it.minion.as_ref().map(|it| it.master);
                        it.is_up() && spirit.or(minion) == Some(me)
                    },
                    range::exact::EARSHOT,
                )
            }
            Per::Recharging(which) => {
                let slots = own.skills.iter().filter(|slot| slot.ready_at > self.now);
                slots
                    .filter(|it| is_one_of(which, &it.skill, by.cause.0))
                    .count() as u32
            }
            Per::OtherSkill(which) => {
                let slots = own
                    .skills
                    .iter()
                    .filter(|it| it.skill.data.id != by.cause.0);
                slots
                    .filter(|it| is_one_of(which, &it.skill, by.cause.0))
                    .count() as u32
            }
            Per::FoeAtTarget(range) => target.map_or(0, |target| {
                let target = &self.units[target];
                let near = self.units.iter().filter(|unit| {
                    unit.can_be_hurt()
                        && unit.is_against(own)
                        && unit.distance_to(target) <= range as f32
                });
                near.count() as u32
            }),
            Per::EnergyMissing => of_target(&|it| (it.max_energy as f32 - it.energy) as u32),
            Per::SpiritAround(range) => count_near(
                &|it| it.spirit.is_some() && it.is_up() && !it.is_against(own),
                range as f32,
            ),
            Per::SufferingAtTarget(range) => target.map_or(0, |target| {
                let target = &self.units[target];
                let near = self.units.iter().filter(|unit| {
                    unit.can_be_hurt()
                        && unit.is_against(own)
                        && unit.distance_to(target) <= range as f32
                        && unit.is_so(While::HexedOrSuffering)
                });
                near.count() as u32
            }),
            Per::HurtAbove(least) => {
                let hurts = holder.hurts.iter();
                let new = hurts.filter(|(at, _)| self.now - *at < ms(1_000));
                let all: f32 = new.map(|(_, points)| points).sum();
                (all as u32).saturating_sub(least)
            }
            Per::OwnOvercast => own.overcast.max(0.0) as u32,
            Per::KnockedDown => done.knocked_down,
            Per::Maintained => {
                let staying = self.units.iter().flat_map(|unit| &unit.staying);
                let own = staying.filter(|it| it.by == own.id() && it.stay.upkeep > 0);
                own.count() as u32
            }
        };
        let points = match count.each {
            Each::Percent(percent) => number * percent / 100,
            Each::Rounded(percent) => (number * percent + 50) / 100,
            Each::Points(points) => number * points,
        };
        points.min(most)
    }

    pub(super) fn perform_all(
        &mut self,
        by: By,
        target: Option<usize>,
        at: Position,
        deeds: &[Deed],
    ) {
        self.perform_with(by, target, at, deeds, Done::default());
    }

    fn perform_with(
        &mut self,
        by: By,
        target: Option<usize>,
        at: Position,
        deeds: &[Deed],
        done: Done,
    ) {
        self.because_of(by.cause.0, |world| {
            world.do_all(by, target, at, deeds, done);
        });
    }

    fn do_all(
        &mut self,
        by: By,
        target: Option<usize>,
        at: Position,
        deeds: &[Deed],
        mut done: Done,
    ) {
        done.used_skill |= target.is_some_and(|it| self.units[it].uses_skill(self.now));
        for deed in deeds {
            if let Does::Pierce(percent) = deed.what
                && self.applies(by, target, deed, &done)
            {
                done.pierces += percent;
            }
        }
        // As it was before the skill interrupted or removed anything
        let all_suited: Vec<Option<Vec<usize>>> = deeds
            .iter()
            .map(|deed| {
                let all = (0..self.units.len()).filter(|&one| self.suits(by.index, one, deed));
                (!deed.against.is_empty()).then(|| all.collect())
            })
            .collect();
        for (place, (deed, suited)) in deeds.iter().zip(&all_suited).enumerate() {
            if deed.joins
                || !self.applies(by, target, deed, &done)
                || deed.chance < 100 && !self.happens(deed.chance)
            {
                continue;
            }
            let suits = |one: usize| match (suited, deed.to, target) {
                (None, ..) => true,
                (Some(suited), To::Own, Some(target)) => suited.contains(&target),
                (Some(suited), ..) => suited.contains(&one),
            };
            let counted = deed
                .count
                .map(|count| self.points_for(by, target, count, &done));
            if counted == Some(0) {
                continue;
            }
            let what = counted.map(|points| deed.what.with_points(points));
            match what.as_ref().unwrap_or(&deed.what) {
                Does::Summon(spirit) => self.summon(by, (target, at), spirit),
                Does::CallAlly(called) => self.call_ally(by, target, called),
                Does::Later(time, deeds) => self.pending.push(Pending {
                    at: self.now + *time,
                    place: at,
                    target: target.map(|it| self.units[it].id()),
                    by: self.units[by.index].id(),
                    cause: by.cause,
                    deeds: deeds.clone(),
                }),
                Does::InTurn {
                    deeds,
                    after,
                    every,
                } => {
                    let mut those = self.those(by, target, at, deed.to);
                    let mut time = self.now + *after;
                    while !those.is_empty() {
                        let place = (self.dice.roll() * those.len() as f32) as usize;
                        let one = those.swap_remove(place.min(those.len() - 1));
                        self.pending.push(Pending {
                            at: time,
                            place: self.units[one].agent.position,
                            target: Some(self.units[one].id()),
                            by: self.units[by.index].id(),
                            cause: by.cause,
                            deeds: deeds.clone(),
                        });
                        time += *every;
                    }
                }
                Does::OneOf(all) => {
                    let place = (self.dice.roll() * all.len() as f32) as usize;
                    if let Some(deed) = all.get(place.min(all.len().saturating_sub(1))) {
                        self.perform_all(by, target, at, std::slice::from_ref(deed));
                    }
                }
                Does::All(all) => self.perform_all(by, target, at, all),
                Does::Place(zone) => {
                    let at = match deed.to {
                        To::Own => self.units[by.index].agent.position,
                        _ => at,
                    };
                    let laid = LaidZone {
                        range: zone.range,
                        is_for: zone.is_for,
                        stay: Arc::new(zone.stay.clone()),
                    };
                    self.lay(by, at, zone.lasts, LaidWhat::Zone(laid));
                }
                Does::Lay(deeds) => {
                    let at = self.units[by.index].agent.position;
                    let trap = Trap {
                        deeds: deeds.clone(),
                        near: Vec::new(),
                        goes_off: None,
                    };
                    self.lay(by, at, TRAP_LASTS, LaidWhat::Trap(trap));
                }
                Does::CallSpirits => self.call_spirits(by.index),
                Does::NotePlace => self.note_place(by.index),
                Does::RemoveTraps(range) => self.remove_traps(by.index, *range),
                Does::Becomes { skills, lasts } => self.become_one_of(by.index, skills, *lasts),
                Does::CaptureElite => self.capture_elite(by.index),
                Does::ShareShield { points, lasts } => {
                    let mut those = self.those(by, target, at, deed.to);
                    // https://wiki.guildwars.com/wiki/Shield_of_Saint_Viktor: "excluding heroes, minions, and spirits, rounding up"
                    those
                        .retain(|&it| !self.units[it].is_hero() && self.units[it].minion.is_none());
                    let each = points.div_ceil(those.len().max(1) as u32);
                    let stay = Stay::new(*lasts).gives(Gives::Absorbs(each));
                    for one in those {
                        self.leave_on(by, one, &stay);
                    }
                }
                Does::StepToTarget => {
                    if let Some(to) = target.map(|it| &self.units[it].agent) {
                        let (at, plane) = (to.position, to.plane);
                        self.note_place(by.index);
                        self.step_to(by.index, at, plane);
                    }
                }
                Does::Strike(deeds) => {
                    let own = &self.units[by.index];
                    let is_able = own.is_up()
                        && own.down_until <= self.now
                        && !own.cannot_attack()
                        && !own.all_given().any(|it| it == Gives::NoAttacks);
                    if let Some(target) = target.filter(|&it| is_able && self.units[it].is_up())
                        && self.strike_all(by.index, target)
                    {
                        self.perform_all(by, Some(target), at, deeds);
                    }
                }
                Does::StepBack => {
                    let own = &mut self.units[by.index];
                    if let Some((at, plane)) = own.came_from.take().filter(|_| own.is_up()) {
                        self.leaves_by_step(by.index);
                        self.be_at(by.index, at, plane);
                    }
                }
                Does::DrainAsMany(range) => {
                    let around = To::FoesAround {
                        range: *range,
                        with_target: true,
                        most: None,
                    };
                    let mut those = self.those(by, target, at, around);
                    those.retain(|&it| self.units[it].is_enchanted());
                    those.truncate(done.removed as usize);
                    for one in those {
                        self.remove(one, SkillKind::Enchantment, None);
                    }
                }
                Does::RaiseAll(minion) => self.raise_all(by, minion),
                Does::ReviveOneHere { health, energy } => {
                    let mut dead = self.those(by, None, at, To::Dead(f32::MAX));
                    dead.retain(|&it| self.units[by.index].may_revive(&self.units[it]));
                    let place = (self.dice.roll() * dead.len() as f32) as usize;
                    if let Some(&one) = dead.get(place) {
                        let back = Does::Revive {
                            health: Some(*health),
                            energy: *energy,
                        };
                        for does in [Does::Come, back] {
                            self.perform_one(by, one, &does, &mut done);
                        }
                    }
                }
                Does::GoToTarget => {
                    if let Some(to) = target.map(|it| &self.units[it].agent) {
                        let (there, plane) = (to.position, to.plane);
                        for one in self.those(by, target, at, deed.to) {
                            self.step_to(one, there, plane);
                        }
                    }
                }
                Does::StepAway(far) => {
                    // Who uses it on oneself goes away from the nearest foe
                    let nearest = To::NearestFoe(range::exact::SPELL);
                    let target = target.filter(|it| *it != by.index);
                    let target =
                        target.or_else(|| self.those(by, None, at, nearest).first().copied());
                    if let Some(target) = target {
                        self.step_away(by.index, target, *far);
                    }
                }
                Does::StepToCorpse => {
                    let plane = target.map_or(0, |it| self.units[it].agent.plane);
                    self.step_to(by.index, at, plane);
                }
                Does::Raise(minion) => self.raise(by, minion),
                Does::Spawn(minion) => {
                    if self.units[by.index].is_up() || minion.is_free {
                        let plane = target.map_or(0, |it| self.units[it].agent.plane);
                        self.add_minion(by, minion, at, plane);
                    }
                }
                Does::HealMinions(points) => {
                    for one in self.minions_of(by.index) {
                        self.heal(one, by.index, *points as f32, by.cause.0);
                    }
                }
                Does::HealUndead(points) => {
                    for one in self.undead_beside(by.index) {
                        self.heal(one, by.index, *points as f32, by.cause.0);
                    }
                }
                Does::PassOn { .. } => {
                    self.goes_on_to(by, target, at, what.as_ref().unwrap_or(&deed.what));
                }
                what => {
                    let mut those = self.those(by, target, at, deed.to);
                    those.retain(|&one| suits(one));
                    let more = deeds.iter().zip(&all_suited).skip(place + 1);
                    let more = more.take_while(|(it, _)| it.joins);
                    let more: Vec<_> = more
                        .filter(|(it, _)| self.applies(by, target, it, &done))
                        .collect();
                    done.is_price = deed.to == To::NearestAnySpirit;
                    for one in those {
                        let is_for = |suited: &Option<Vec<usize>>| match suited {
                            Some(suited) => suited.contains(&one),
                            None => true,
                        };
                        let more = more.iter().filter(|(_, suited)| is_for(suited));
                        let what = more.fold(what.clone(), |all, (it, _)| all.and(&it.what));
                        self.perform_one(by, one, &what, &mut done);
                    }
                }
            }
        }
    }

    /// What goes from one to the next does something to one of them, and then waits for the next one.
    // https://wiki.guildwars.com/wiki/Deathly_Swarm: "2 seconds after spell activation, the spell triggers on a second foe in the area
    // of the primary target", and a second later on a third one in the area of that one
    fn goes_on_to(&mut self, by: By, before: Option<usize>, at: Position, does: &Does) {
        let Does::PassOn {
            deeds,
            more,
            range,
            after,
            goes,
            struck,
        } = does
        else {
            return;
        };
        let at = before.map_or(at, |it| self.units[it].agent.position);
        let one = if struck.is_empty() {
            before
        } else {
            let around = To::FoesAround {
                range: *range,
                with_target: true,
                most: None,
            };
            let center = match goes {
                Goes::AroundFirst { first, .. } => first.unwrap_or(at),
                Goes::FromOneToNext => at,
            };
            let near = self.those(by, None, center, around).into_iter();
            let mut new = near.filter(|&it| {
                let unit = &self.units[it];
                unit.is_up() && !struck.contains(&unit.id())
            });
            let away = |it: &usize| self.units[*it].agent.position.distance_to(at);
            match goes {
                Goes::FromOneToNext => new.next(),
                Goes::AroundFirst { .. } => new.min_by(|a, b| away(a).total_cmp(&away(b))),
            }
        };
        let Some(one) = one else {
            return;
        };
        let (id, place) = (self.units[one].id(), self.units[one].agent.position);
        self.perform_all(by, Some(one), place, deeds);
        if *more == 0 {
            return;
        }
        let mut deeds = deeds.clone();
        let mut goes = *goes;
        if let Goes::AroundFirst { fades, first } = &mut goes {
            first.get_or_insert(place);
            for deed in &mut deeds {
                if let Does::Damage(points, _) = &mut deed.what {
                    *points = points.saturating_sub(*fades);
                }
            }
        }
        let next = Does::PassOn {
            deeds,
            more: more - 1,
            range: *range,
            after: *after,
            goes,
            struck: struck.iter().copied().chain([id]).collect(),
        };
        self.pending.push(Pending {
            at: self.now + *after,
            place,
            target: Some(id),
            by: self.units[by.index].id(),
            cause: by.cause,
            deeds: vec![Deed::new(next, To::Target)],
        });
    }

    /// Whom a deed is for.
    fn those(&self, by: By, target: Option<usize>, at: Position, to: To) -> Vec<usize> {
        let own = by.index;
        // In the order of their numbers, by which the game chooses if a skill is for at most so many. The wiki only says that Lava
        // Arrows always goes to the same foes, https://wiki.guildwars.com/wiki/Lava_Arrows, and Hex Eater Signet goes by the party
        // window. Recorded: 51 of 52 whom Unholy Feast hit and 54 of 54 beside a foe struck with Splinter Weapon had the lowest
        // numbers of those in reach. By how near they are it would be 26 and 16
        let around = |at: Position, range: f32| -> Vec<usize> {
            let is_near = |unit: &Unit| unit.agent.position.distance_to(at) <= range;
            let near = (0..self.units.len()).filter(move |&index| {
                let unit = &self.units[index];
                unit.can_be_hurt() && self.are_foes(own, index) && is_near(unit)
            });
            near.collect()
        };
        let nearest = |of: Vec<usize>| {
            let away = |it: &usize| self.units[*it].distance_to(&self.units[own]);
            of.into_iter().min_by(|a, b| away(a).total_cmp(&away(b)))
        };
        match to {
            To::Holder => by.holder.into_iter().collect(),
            To::Pet => self.pet_of(own).into_iter().collect(),
            To::FoesAroundSpirit(range) => {
                let spirit = self.nearest_spirit(own);
                spirit.map_or_else(Vec::new, |it| around(self.units[it].agent.position, range))
            }
            To::FoesAroundMinion(range) => {
                let minion = self.nearest_minion(own);
                minion.map_or_else(Vec::new, |it| around(self.units[it].agent.position, range))
            }
            To::NearestFoeSpirit => {
                let mut near = around(self.units[own].agent.position, range::exact::SPELL);
                near.retain(|&it| self.units[it].spirit.is_some());
                nearest(near).into_iter().collect()
            }
            To::PartyOfTarget(range) => target.map_or_else(Vec::new, |target| {
                let its = &self.units[target];
                let is_mate = |unit: &Unit| {
                    is_member(unit)
                        && unit.is_in_party_of(its)
                        && unit.is_up()
                        && !unit.is_against(its)
                        && unit.distance_to(its) <= range
                };
                let all = 0..self.units.len();
                all.filter(|&it| it != target && is_mate(&self.units[it]))
                    .collect()
            }),
            To::Dead(range) => {
                let me = &self.units[own];
                let is_it = |unit: &Unit| {
                    is_member(unit)
                        && unit.is_in_party_of(me)
                        && !unit.is_up()
                        && !unit.is_against(me)
                        && unit.distance_to(me) <= range
                };
                let all = 0..self.units.len();
                all.filter(|&it| it != own && is_it(&self.units[it]))
                    .collect()
            }
            To::Others(range) => {
                let mut party = self.those(by, target, at, To::Party(range));
                party.retain(|&it| it != own);
                party
            }
            To::FoesAroundAllies(allies, range) => {
                let allies = self.those(by, target, at, To::Others(allies));
                let near = |it: usize| around(self.units[it].agent.position, range);
                allies.into_iter().flat_map(near).collect()
            }
            To::AllySpirits(range) => {
                let me = &self.units[own];
                let near = self.units.iter().enumerate().filter(|(_, unit)| {
                    unit.spirit.is_some()
                        && unit.is_up()
                        && !unit.is_against(me)
                        && unit.distance_to(me) <= range
                });
                near.map(|(index, _)| index).collect()
            }
            To::NearestMinion => self.nearest_minion(own).into_iter().collect(),
            To::OthersNear(range) => {
                let mut near = around(self.units[own].agent.position, range);
                near.retain(|&it| Some(it) != target);
                near
            }
            To::FoesBetween => {
                let Some(target) = target else {
                    return Vec::new();
                };
                let (from, to) = (
                    self.units[own].agent.position,
                    self.units[target].agent.position,
                );
                let mut near = around(from, from.distance_to(to));
                near.retain(|&it| {
                    it != target && is_between(self.units[it].agent.position, from, to)
                });
                near
            }
            To::Minions(range) => {
                let mut minions = self.minions_of(own);
                minions.retain(|&it| self.units[it].distance_to(&self.units[own]) <= range);
                minions
            }
            To::NearestFoe(range) => {
                let near = around(self.units[own].agent.position, range);
                nearest(near).into_iter().collect()
            }
            To::FoesNear { range, most } => {
                let mut near = around(self.units[own].agent.position, range);
                near.truncate(most.unwrap_or(usize::MAX));
                near
            }
            To::FoesAroundHolder { range, with_holder } => {
                let Some(holder) = by.holder else {
                    return Vec::new();
                };
                let mut near = around(self.units[holder].agent.position, range);
                near.retain(|&it| with_holder || it != holder);
                near
            }
            To::SomeAroundHolder { range, most } => {
                let with_holder = false;
                let near = To::FoesAroundHolder { range, with_holder };
                let mut near = self.those(by, target, at, near);
                near.truncate(most);
                near
            }
            To::AlliesAroundHolder(range) => {
                let Some(holder) = by.holder else {
                    return Vec::new();
                };
                let at = self.units[holder].agent.position;
                let near = self.units.iter().enumerate().filter(|(index, unit)| {
                    *index != holder
                        && unit.is_somebody()
                        && unit.is_up()
                        && !unit.is_against(&self.units[own])
                        && unit.agent.position.distance_to(at) <= range
                });
                near.map(|(index, _)| index).collect()
            }
            To::LikeHolder => {
                let Some(holder) = by.holder else {
                    return Vec::new();
                };
                let has_it = |unit: &Unit| {
                    let mut staying = unit.staying.iter();
                    staying.any(|it| it.skill == by.cause.0 && it.stay.condition.is_none())
                };
                let others = (0..self.units.len()).filter(|&it| it != holder);
                let up = others.filter(|&it| self.units[it].is_up() && has_it(&self.units[it]));
                up.filter(|&it| is_of_same_kind(&self.units[it], &self.units[holder]))
                    .collect()
            }
            To::FoesInRing { from, to } => {
                let mut near = around(at, to);
                // Whoever stands right at the target is in the innermost one
                near.retain(|&it| {
                    let far = self.units[it].agent.position.distance_to(at);
                    far > from || from <= 0.0
                });
                near
            }
            To::Companions(range) => {
                let me = &self.units[own];
                let near = self.units.iter().enumerate();
                let near = near.filter(|(_, unit)| {
                    unit.is_companion() && unit.is_up() && unit.distance_to(me) <= range
                });
                near.map(|(index, _)| index).collect()
            }
            To::Target => target.into_iter().collect(),
            To::Own => vec![own],
            To::NearestSpirit => self.nearest_spirit(own).into_iter().collect(),
            To::NearestAnySpirit => self.spirit_to_drain(own).into_iter().collect(),
            To::Spirits(range) => {
                let me = &self.units[own];
                let near = self.units.iter().enumerate().filter(|(_, unit)| {
                    let state = unit.spirit.as_ref();
                    state.is_some_and(|it| it.master == me.id())
                        && unit.is_up()
                        && unit.distance_to(me) <= range
                });
                near.map(|(index, _)| index).collect()
            }
            To::Party(range) => {
                let me = &self.units[own];
                let near = self.units.iter().enumerate().filter(|(_, unit)| {
                    // https://wiki.guildwars.com/wiki/Imperial_Guard_Ally: summoned allies are not part of the party
                    let is_member = (unit.is_party() || unit.is_foe()) && !me.is_summoned();
                    (is_member && unit.is_in_party_of(me)
                        || unit.id() == me.id() && me.minion.is_none())
                        && unit.spirit.is_none()
                        && unit.is_up()
                        && !unit.is_against(me)
                        && unit.distance_to(me) <= range
                });
                near.map(|(index, _)| index).collect()
            }
            To::HexedOfParty { range, most } => {
                let mut near = self.those(by, target, at, To::Party(range));
                near.retain(|&it| self.units[it].staying.iter().any(is_hex));
                near.truncate(most);
                near
            }
            To::Allies(range) => {
                let me = &self.units[own];
                // https://wiki.guildwars.com/wiki/Spirit: they are affected by shouts and chants, but not by what else is for allies
                let is_heard = by.cause.1.is_heard();
                let near = self.units.iter().enumerate().filter(|(_, unit)| {
                    (unit.spirit.is_none() || is_heard)
                        && unit.can_be_hurt()
                        && !unit.is_against(me)
                        && unit.distance_to(me) <= range
                });
                near.map(|(index, _)| index).collect()
            }
            To::SomeAlliesAround { range, most } => {
                let mut near = self.those(by, target, at, To::AlliesAround(range));
                near.truncate(most);
                near
            }
            To::AlliesAround(range) => {
                let me = &self.units[own];
                let near = self.units.iter().enumerate().filter(|(index, unit)| {
                    Some(*index) != target
                        // Spirits and minions are allies too. Recorded ones were healed by Spirit's Gift
                        && unit.can_be_hurt()
                        && !unit.is_against(me)
                        && unit.agent.position.distance_to(at) <= range
                });
                near.map(|(index, _)| index).collect()
            }
            To::FoesAround {
                range,
                with_target,
                most,
            } => {
                let mut near = around(at, range);
                near.retain(|&it| with_target || Some(it) != target);
                near.truncate(most.unwrap_or(usize::MAX));
                near
            }
        }
    }

    fn perform_one(&mut self, by: By, target: usize, does: &Does, done: &mut Done) {
        let own = by.index;
        let is_dead = !self.units[target].is_up();
        let is_for_dead = matches!(
            does,
            Does::SpreadToSick(_)
                | Does::Revive { .. }
                | Does::ReviveByAllies { .. }
                | Does::ReviveWith { .. }
                | Does::Come
                | Does::BecomeOther
        );
        if is_dead && !is_for_dead {
            return;
        }
        match does {
            Does::Damage(points, kind) => {
                let points = *points as f32;
                let points = match kind {
                    // https://wiki.guildwars.com/wiki/Holy_damage: only that of attacks does not ignore armor
                    Some(DamageKind::Holy) | None => points,
                    Some(kind) => {
                        let kind = &self.kind_between(own, target, *kind);
                        // rule in world.db: strike_level_of_skills
                        let strike = 3.0 * self.units[own].level() as f32;
                        self.after_armor((own, target), points, *kind, strike, done.pierces)
                    }
                };
                let kind = kind.map(|kind| self.kind_between(own, target, kind));
                let way = match kind {
                    Some(DamageKind::Holy) => Way::HolyOfSkill,
                    _ => Way::Damage(kind),
                };
                self.harm(target, by.hurts_as(), points, way);
                if kind.is_some_and(is_element) && by.cause.1.is_spell() && by.holder.is_none() {
                    self.react(own, target, When::DealsElement);
                }
            }
            Does::StealHealth(points) => {
                self.steal(target, by.hurts_as(), *points as f32, by.cause.0);
            }
            Does::Sacrifice(percent) => self.sacrifice(target, *percent),
            Does::LoseHealth(points) => {
                let before = self.units[target].health.max(0.0);
                let way = if done.is_price { Way::Pay } else { Way::Lose };
                self.harm(target, by.hurts_as(), *points as f32, way);
                let left = self.units[target].health.max(0.0);
                done.health_lost += (before - left).max(0.0);
            }
            Does::GainHealth(points) => self.gain_health(target, own, *points as f32, by.cause.0),
            Does::Heal(points) => {
                let (skill, _) = by.cause;
                let unit = &self.units[own];
                let mut slots = unit.skills.iter();
                let used = slots.find(|slot| slot.skill.data.id == skill);
                let attribute = used.map(|slot| slot.skill.attribute);
                // https://wiki.guildwars.com/wiki/Healer's_Boon: what enchantments heal later is not made more, except with
                // Patient Spirit
                let is_indirect = by.holder.is_some() && skill != PATIENT_SPIRIT;
                let more = unit.sum(|gives| match gives {
                    Gives::HealsMore(of, percent) if attribute == Some(of) => Some(percent),
                    Gives::HealsPercent(percent) => Some(percent),
                    _ => None,
                });
                let more = if is_indirect { 0 } else { more };
                let points = (points * (100 + more).max(0) as u32) as f32 / 100.0;
                self.heal(target, own, points, skill);
                self.react(target, own, When::Healed);
            }
            Does::RevivePet(percent) => {
                self.units[target].lost_pet = false;
                self.call_pet(target, *percent);
            }
            Does::LosePart(percent) => {
                let points = self.units[target].health * *percent as f32 / 100.0;
                self.lose(target, points);
            }
            Does::GainEnergy(points) => self.gain_energy(target, *points, by.cause.0),
            Does::GainEnergyPerAlly { each, most } => {
                let me = &self.units[own];
                let allies = self.units.iter().filter(|unit| {
                    unit.is_up()
                        && unit.spirit.is_none()
                        && unit.is_somebody()
                        && !unit.is_against(me)
                        && unit.distance_to(me) <= range::exact::EARSHOT
                });
                let points = (each * allies.count() as u32).min(*most);
                self.gain_energy(own, points, by.cause.0);
            }
            Does::DrainSpirit(percent) => {
                if let Some(spirit) = self.spirit_to_drain(own) {
                    let energy = std::mem::take(&mut self.units[spirit].energy);
                    let points = (energy * *percent as f32 / 100.0) as u32;
                    self.gain_energy(target, points, by.cause.0);
                }
            }
            Does::LoseEnergy(points) => {
                let unit = &mut self.units[target];
                let lost = unit.energy.min(*points as f32);
                unit.energy -= lost;
                done.energy_lost += lost as u32;
                if lost > 0.0 && unit.energy <= 0.0 {
                    self.react(target, target, When::Drained);
                }
            }
            Does::InterruptSurely => {
                self.interrupt(target, (by.index, by.cause.0), false, true);
            }
            Does::Interrupt { only_spells } => {
                let slot = self.units[target].cast.map(|cast| cast.slot);
                let cause = (by.index, by.cause.0);
                if let Some(kind) = self.interrupt(target, cause, *only_spells, false) {
                    done.interrupted = true;
                    done.interrupted_spell |= kind.is_spell();
                    done.interrupted_attack |= kind == SkillKind::Attack;
                    done.interrupted_skill = slot.map(|slot| (self.units[target].id(), slot));
                } else if !only_spells
                    && slot.is_none()
                    && !self.units[target].is_immune(Immune::Interrupt)
                {
                    self.units[target].swing = None;
                }
            }
            Does::RemoveHex => done.note(self.remove(target, SkillKind::Hex, None)),
            Does::RemoveHexOf(of) => {
                done.note(self.remove(target, SkillKind::Hex, Some(*of)));
            }
            Does::RemoveEnchantment => {
                done.note(self.remove(target, SkillKind::Enchantment, None));
            }
            Does::RemoveKind(kind, count) => {
                for _ in 0..*count {
                    let removed = self.remove(target, *kind, None);
                    if removed.is_none() {
                        break;
                    }
                    done.note(removed);
                }
            }
            Does::RemoveConditions => {
                done.removed += self.take_conditions(target, u32::MAX, None).len() as u32;
            }
            Does::RemoveCondition(count, only) => {
                done.removed += self.take_conditions(target, *count, *only).len() as u32;
            }
            Does::GiveConditions(count) => {
                for stay in self.take_conditions(own, *count, None) {
                    done.removed += 1;
                    self.leave_on(by, target, &stay);
                }
            }
            Does::GiveConditionsFor(percent) => {
                for stay in self.take_conditions(own, u32::MAX, None) {
                    done.removed += 1;
                    let lasts = stay.lasts * *percent / 100;
                    self.leave_on(by, target, &stay.lasting(lasts));
                }
            }
            Does::Renew(lasts) => {
                let until = self.now + *lasts;
                for staying in &mut self.units[target].staying {
                    if staying.skill == by.cause.0 && staying.stay.condition.is_none() {
                        staying.until = staying.until.max(until);
                    }
                }
                self.units[target].show_staying();
            }
            Does::Overcast(points) => self.units[target].overcast += *points as f32,
            // Nothing makes it less, and nobody dies of it
            // https://wiki.guildwars.com/wiki/Grenth%27s_Balance
            Does::ShareHealth => {
                let half = (self.units[target].health - self.units[own].health) / 2.0;
                let (from, to) = if half > 0.0 {
                    (target, own)
                } else {
                    (own, target)
                };
                self.lose(from, half.abs());
                let to = &mut self.units[to];
                to.health = to.most_health().min(to.health + half.abs());
            }
            Does::CopyConditions => {
                for stay in self.conditions_of(own) {
                    self.leave_on(by, target, &stay);
                }
            }
            Does::Destroy => {
                self.dies_free(target);
            }
            Does::SpreadToSick(range) => {
                let conditions = self.conditions_of(target);
                let from = &self.units[target];
                let is_sick = |unit: &Unit| {
                    unit.can_be_hurt()
                        && unit.spirit.is_none()
                        && unit.is_so(While::Suffering)
                        && unit.distance_to(from) <= *range
                };
                let all = (0..self.units.len()).filter(|it| *it != target);
                let near: Vec<_> = all.filter(|&it| is_sick(&self.units[it])).collect();
                for other in near {
                    for stay in &conditions {
                        self.leave_on(by, other, stay);
                    }
                }
            }
            Does::SpreadConditions(range) | Does::SpreadConditionsFor(range, _) => {
                let from = &self.units[target];
                let mut conditions = self.conditions_of(target);
                if let Does::SpreadConditionsFor(_, percent) = does {
                    for stay in &mut conditions {
                        let longer = stay.lasts * (100 + percent) / 100;
                        stay.lasts = longer.min(ms(30_000)).max(stay.lasts);
                    }
                }
                let near: Vec<_> = (0..self.units.len())
                    .filter(|&other| {
                        let unit = &self.units[other];
                        other != target
                            && unit.can_be_hurt()
                            && !unit.is_against(from)
                            && unit.distance_to(from) <= *range
                    })
                    .collect();
                for other in near {
                    for stay in &conditions {
                        self.leave_on(by, other, stay);
                    }
                }
            }
            Does::TakeConditions(count) => {
                for stay in self.take_conditions(target, *count, None) {
                    done.removed += 1;
                    self.leave_on(by, own, &stay);
                }
            }
            Does::KnockDown(time) | Does::Topple(time) => {
                let was_down = self.units[target].down_until > self.now;
                let time = self.lies_for(by, target, *time);
                match does {
                    Does::Topple(_) if !was_down => self.topple(target, own, time),
                    _ => self.knock_down(target, own, time),
                }
                let is_down = self.units[target].down_until > self.now;
                done.knocked_down += u32::from(is_down && !was_down);
            }
            Does::HandOutConditions(count, range) => {
                let handed = self.take_conditions(target, *count, None);
                let to = To::FoesNear {
                    range: *range,
                    most: None,
                };
                let at = self.units[target].agent.position;
                for one in self.those(by, None, at, to) {
                    for stay in &handed {
                        self.leave_on(by, one, stay);
                    }
                }
            }
            Does::RemoveSame => {
                let staying = &mut self.units[target].staying;
                let is_same = |it: &Staying| {
                    it.kind == SkillKind::Enchantment && done.removed_skills.contains(&it.skill)
                };
                if let Some(place) = staying.iter().rposition(is_same) {
                    self.take_off(target, place);
                }
            }
            Does::RemoveKindOf(kind, count, of) => {
                for _ in 0..*count {
                    let removed = self.remove(target, *kind, Some(*of));
                    if removed.is_none() {
                        break;
                    }
                    done.note(removed);
                }
            }
            Does::EndThis => {
                let me = self.units[own].id();
                for staying in &mut self.units[target].staying {
                    if (staying.skill, staying.by) == (by.cause.0, me)
                        && staying.stay.condition.is_none()
                    {
                        staying.until = self.now;
                    }
                }
            }
            Does::StealSpell(lasts) => self.steal_spell(own, target, *lasts),
            Does::CopyRemoved(lasts) => {
                if let Some(id) = done.removed_skills.last() {
                    self.copy_removed(own, *id, *lasts);
                }
            }
            // https://wiki.guildwars.com/wiki/Mirrored_Stance: at the rank of the other one, and without what it does at once
            Does::ShareStance => {
                let staying = self.units[target].staying.iter();
                let stance = staying.rev().find(|it| it.kind == SkillKind::Stance);
                if let Some((skill, stay)) = stance.map(|it| (it.skill, it.stay.clone())) {
                    let by = By {
                        cause: (skill, SkillKind::Stance),
                        ..by
                    };
                    self.leave_on(by, own, &stay);
                }
            }
            Does::TakeForm {
                skills,
                loses_effects,
                fists,
            } => {
                if *loses_effects {
                    self.lose_effects(own);
                }
                self.take_form(own, skills, *fists);
            }
            Does::ChangeMorale(percent) => self.change_morale(target, *percent),
            Does::HealPart {
                percent,
                less_for_each,
            } => {
                let less = less_for_each * self.company_of(target, range::exact::EARSHOT);
                let percent = percent.saturating_sub(less);
                let points = self.units[target].most_health() * percent as f32 / 100.0;
                self.heal(target, own, points, by.cause.0);
            }
            Does::PutToRest(points) => self.units[target].rest += points,
            Does::RemoveNamed(name) => done.removed += self.remove_named(target, name),
            Does::LeavesNext(stays) => {
                if let Some(stay) = self.next_of(target, by.cause.0, stays) {
                    self.leave_on(by, target, stay);
                }
            }
            Does::StandUp(points) => self.stand_up(target, *points),
            Does::FallBack => self.fall_back(target, own),
            Does::ThrowInto(ground) => self.throw_into(target, ground),
            Does::LeaveForm => self.leave_form(own),
            Does::WorkOff(percent) => self.less_penalty(target, *percent),
            Does::EarnAgain => self.earn_again(target),
            Does::ReviveWith {
                health,
                energy,
                stay,
            } => {
                if is_dead {
                    let back = Does::Revive {
                        health: Some(*health),
                        energy: *energy,
                    };
                    self.perform_one(by, target, &back, done);
                    self.leave_on(by, target, stay);
                }
            }
            Does::CopyStopped(lasts) => self.copy_stopped(own, target, *lasts),
            Does::CopyElite(lasts) => self.copy_elite(own, target, *lasts),
            Does::CopyInUse { range, lasts } => self.copy_in_use(own, *range, *lasts),
            Does::Come => {
                let to = &self.units[own].agent;
                let (at, plane) = (to.position, to.plane);
                self.step_to(target, at, plane);
            }
            Does::SwapPlaces => {
                let place = |unit: &Unit| (unit.agent.position, unit.agent.plane);
                let (mine, its) = (place(&self.units[own]), place(&self.units[target]));
                self.leaves_by_step(own);
                self.leaves_by_step(target);
                self.be_at(own, its.0, its.1);
                self.be_at(target, mine.0, mine.1);
            }
            Does::GainAdrenalinePoints(points) => {
                let now = self.now;
                self.units[target].gain_adrenaline_of_skill(*points as f32, now);
            }
            Does::RechargeBy(which, time) => {
                let now = self.now;
                for slot in self.slots_of(target, *which, by, done) {
                    let slot = &mut self.units[target].skills[slot];
                    slot.ready_at = slot
                        .ready_at
                        .saturating_sub(*time)
                        .max(now.min(slot.ready_at));
                }
            }
            Does::ReviveByAllies { health, energy } => {
                let me = &self.units[own];
                let allies = self.units.iter().filter(|it| {
                    is_member(it)
                        && it.is_up()
                        && !it.is_against(me)
                        && it.distance_to(me) <= range::exact::EARSHOT
                });
                let count = allies.count() as u32;
                let does = Does::Revive {
                    health: Some((count * health).min(100)),
                    energy: (count * energy).min(100),
                };
                self.perform_one(by, target, &does, done);
            }
            Does::TakeOver => self.take_over(own, target),
            Does::ChangeForm => self.change_form(target),
            Does::BecomeOther => self.become_other(target),
            Does::CallOther => self.call_other(target),
            Does::Duplicate => self.duplicate(target),
            Does::LeavesByInfusion(stays) => {
                let fighter = self.units[target].fighter.as_ref();
                let infused = fighter.map_or(0, |it| it.infused) as usize;
                if let Some(stay) = stays.get(infused).or(stays.last()) {
                    self.leave_on(by, target, stay);
                }
            }
            Does::LeavesOneOf(stays) => {
                let place = (self.dice.roll() * stays.len() as f32) as usize;
                if let Some(stay) = stays.get(place.min(stays.len().saturating_sub(1))) {
                    self.leave_on(by, target, stay);
                }
            }
            Does::SiegeDamage(points, kind) => {
                let points = self.after_armor((own, target), *points as f32, *kind, 0.0, 0);
                self.harm(target, own, points, Way::Damage(Some(*kind)));
            }
            Does::FreeMinions => {
                for minion in self.minions_of(target) {
                    self.free(minion);
                }
            }
            Does::FreeOrTakeOver { heals } => {
                let state = self.units[target].minion.as_ref();
                match state.map(|_| self.units[target].side.is_free()) {
                    Some(true) => {
                        self.take_over(own, target);
                        self.heal(target, own, *heals as f32, by.cause.0);
                    }
                    Some(false) => self.free(target),
                    None => {}
                }
            }
            Does::GainAdrenaline(strikes) => {
                let now = self.now;
                self.units[target].gain_adrenaline_of_skill(25.0 * *strikes as f32, now);
            }
            Does::LoseAdrenaline(strikes) => {
                for slot in &mut self.units[target].skills {
                    slot.adrenaline = slot.adrenaline.saturating_sub(strikes.saturating_mul(25));
                }
            }
            Does::Disable(which, time) => {
                let now = self.now;
                for slot in self.slots_of(target, *which, by, done) {
                    let slot = &mut self.units[target].skills[slot];
                    if slot.skill.keeps_recharge {
                        continue;
                    }
                    slot.adrenaline = 0;
                    slot.ready_at = match which.is_disabled_longer() {
                        true => slot.ready_at.max(now) + *time,
                        false => slot.ready_at.max(now + *time),
                    };
                }
            }
            Does::Recharge(which, percent) => {
                let now = self.now;
                for slot in self.slots_of(target, *which, by, done) {
                    let slot = &mut self.units[target].skills[slot];
                    // Only a morale boost does that for them
                    // https://wiki.guildwars.com/wiki/Air_of_Superiority
                    if slot.skill.data.recharge >= ONLY_BY_MORALE {
                        continue;
                    }
                    let left = slot.ready_at.saturating_sub(now);
                    slot.ready_at = now + left * 100u32.saturating_sub(*percent) / 100;
                }
            }
            Does::Leaves(stay) | Does::LeavesFor(stay) => self.leave_on(by, target, stay),
            Does::Revive { health, energy } => {
                if is_dead {
                    let most = self.units[target].max_health as f32;
                    let health = match health {
                        Some(percent) => most * *percent as f32 / 100.0,
                        None => self.units[own].health,
                    };
                    self.revive(target);
                    let unit = &mut self.units[target];
                    unit.health = health.min(unit.max_health as f32);
                    let energy = unit.max_energy as f32 * *energy as f32 / 100.0;
                    unit.energy = energy.min(unit.most_energy());
                }
            }
            // The attack has counted these, and the others are not for single ones
            Does::StrikeHarder(_)
            | Does::StrikePercent(_)
            | Does::Pierce(_)
            | Does::Unblockable
            | Does::Critical
            | Does::Twice
            | Does::Thrice
            | Does::StrikeMore { .. }
            | Does::NotePlace
            | Does::RemoveTraps(_)
            | Does::Becomes { .. }
            | Does::CaptureElite
            | Does::ShareShield { .. }
            | Does::StrikeAll(_)
            | Does::StrikeAs(_)
            | Does::Place(_)
            | Does::Lay(_)
            | Does::Later(..)
            | Does::InTurn { .. }
            | Does::OneOf(_)
            | Does::All(_)
            | Does::Summon(_)
            | Does::CallAlly(_)
            | Does::CallSpirits
            | Does::StepToTarget
            | Does::Strike(_)
            | Does::StepAway(_)
            | Does::StepToCorpse
            | Does::StepBack
            | Does::GoToTarget
            | Does::DrainAsMany(_)
            | Does::RaiseAll(_)
            | Does::ReviveOneHere { .. }
            | Does::Raise(_)
            | Does::Spawn(_)
            | Does::HealMinions(_)
            | Does::HealUndead(_)
            | Does::PassOn { .. } => {}
        }
    }

    /// All that it has, for the time that they have left.
    fn conditions_of(&self, index: usize) -> Vec<Stay> {
        let staying = self.units[index].staying.iter();
        let conditions = staying.filter(|it| it.stay.condition.is_some());
        let left = |it: &Staying| it.stay.clone().lasting(it.until.saturating_sub(self.now));
        conditions.map(left).collect()
    }

    /// Something may bring it back to where it is now.
    fn note_place(&mut self, index: usize) {
        let agent = &self.units[index].agent;
        let place = (agent.position, agent.plane);
        self.units[index].came_from = Some(place);
    }

    /// Is at once at this point, where somebody has stood before.
    pub(super) fn be_at(&mut self, index: usize, at: Position, plane: u32) {
        let me = &mut self.units[index].agent;
        (me.position, me.plane) = (at, plane);
        self.units[index].way = None;
        if index == 0 {
            self.find_footing();
        }
    }

    /// Just before a shadow step.
    // https://wiki.guildwars.com/wiki/Shadow_step: "You always drop bundles when you shadow step", and "Shadow stepping while activating a
    // skill cancels the skill, e.g. if a stance such as Shadow Walk ends while casting". https://wiki.guildwars.com/wiki/Bundle: "The
    // bundle is dropped before, not after, the step"
    fn leaves_by_step(&mut self, index: usize) {
        self.drop_item(index);
        self.lay_down(index);
        if let Some(cast) = self.units[index].cast {
            self.fail(index, cast);
        }
    }

    /// Is at once beside this point, not on it.
    fn step_to(&mut self, index: usize, at: Position, plane: u32) {
        self.leaves_by_step(index);
        let me = &mut self.units[index].agent;
        let away = me.position.distance_to(at).max(1.0);
        let part = (BESIDE / away).min(1.0);
        me.position = Position::new(
            at.x + (me.position.x - at.x) * part,
            at.y + (me.position.y - at.y) * part,
        );
        me.plane = plane;
        self.units[index].way = None;
        if index == 0 {
            self.find_footing();
        }
    }

    /// Is at once so far from where it was, on the side away from somebody. Stays where it is if one cannot walk there.
    fn step_away(&mut self, index: usize, from: usize, far: f32) {
        let own = self.units[index].agent.position;
        let from = self.units[from].agent.position;
        let away = own.distance_to(from);
        if away < 1.0 {
            return;
        }
        let part = far / away;
        let to = Position::new(
            own.x + (own.x - from.x) * part,
            own.y + (own.y - from.y) * part,
        );
        let has_ground = self.here().is_some_and(|map| map.ground.is_some());
        let mut plane = self.units[index].agent.plane;
        let mut at = to;
        if has_ground {
            let Some((there, its_plane)) = self.spot_near(index, to, far) else {
                return;
            };
            (at, plane) = (there, its_plane);
        }
        self.leaves_by_step(index);
        let me = &mut self.units[index].agent;
        (me.position, me.plane) = (at, plane);
        self.units[index].way = None;
        if index == 0 {
            self.find_footing();
        }
    }

    fn gain_energy(&mut self, index: usize, points: u32, skill: gw_core::SkillId) {
        if points == 0 {
            return;
        }
        let unit = &mut self.units[index];
        let target = unit.id();
        unit.change_energy(points as f32);
        self.happened(Happened::Energised {
            target,
            skill,
            points,
        });
    }

    /// Necromancers get energy from those who die nearby.
    // https://wiki.guildwars.com/wiki/Soul_Reaping: up to spirit range, three times in 15 seconds, and not with full energy
    pub(super) fn reap(&mut self, dead: usize) {
        if self.units[dead].spirit.is_some() {
            return;
        }
        let now = self.now;
        for index in 0..self.units.len() {
            let unit = &self.units[index];
            let gives = unit.fighter.as_ref().map_or(0, |it| it.energy_of_dead);
            let gives = gives.saturating_add_signed(unit.more_ranks("Soul Reaping"));
            if gives == 0
                || !unit.is_up()
                || unit.energy >= unit.most_energy()
                || unit.distance_to(&self.units[dead]) > range::exact::SOUL_REAPING
            {
                continue;
            }
            let unit = &mut self.units[index];
            unit.reaped.retain(|at| now - *at < ms(15_000));
            if unit.reaped.len() < 3 {
                unit.reaped.push(now);
                self.gain_energy(index, gives, NO_SKILL);
            }
        }
    }

    /// Takes effect with what changes healing. Stolen health and the like is [`World::gain_health`].
    pub(super) fn heal(&mut self, index: usize, by: usize, points: f32, skill: gw_core::SkillId) {
        // https://wiki.guildwars.com/wiki/Spirit: they are immune to healing, but not to what gives health in other ways
        if self.units[index].spirit.is_some() {
            return;
        }
        let company = self.company_of(index, range::exact::EARSHOT) as i32;
        let unit = &mut self.units[index];
        let mut all = unit.factors(|gives| match gives {
            Gives::MoreHealing(percent) => Some(percent),
            Gives::HealedMoreAlone {
                percent,
                less_for_each,
            } => Some((percent - less_for_each * company).max(0)),
            _ => None,
        });
        // https://wiki.guildwars.com/wiki/Deep_Wound: "Healing reduction from multiple sources stacks up to -40%"
        if unit.has(Condition::DeepWound) {
            all.push(0.8);
        }
        let (less, more): (Vec<f32>, Vec<f32>) = all.into_iter().partition(|part| *part < 1.0);
        let part = within(LEAST_HEALING, &less) * more.iter().product::<f32>();
        let points = (points * part - unit.less_healing_of_worn()).max(0.0);
        let before = unit.health;
        unit.health = unit.most_health().min(unit.health + points);
        let useful = unit.health - before;
        self.log_healed((index, by), points, useful, skill);
        self.falls_in_spite_of_that(index);
    }

    /// The kind of the skill that was stopped. If it `is_sure`, nothing keeps it off.
    fn interrupt(
        &mut self,
        index: usize,
        (by, because): (usize, gw_core::SkillId),
        only_spells: bool,
        is_sure: bool,
    ) -> Option<SkillKind> {
        let unit = &self.units[index];
        let (target, by) = (unit.id(), self.units[by].id());
        let stops = |skill| Happened::Interrupted {
            target,
            by,
            skill,
            because,
        };
        let is_kept_off = unit.is_immune(Immune::Interrupt) && !is_sure;
        let Some(cast) = unit.cast else {
            // https://wiki.guildwars.com/wiki/Interrupt: "any skill with an activation time and all attacks"
            let is_mid_attack = unit.is_mid_attack(self.now) || unit.shoots_as_spirit(self.now);
            let attacks = !only_spells && is_mid_attack;
            let can_stop = attacks && !is_kept_off;
            let is_stopped = can_stop && (self.stop_attack(index) || self.stop_shooting(index));
            if is_stopped {
                self.happened(stops(NO_SKILL));
            }
            if attacks {
                self.react(index, index, When::AttackInterrupted);
            }
            return is_stopped.then_some(SkillKind::Attack);
        };
        let used = &unit.skills.get(cast.slot)?.skill;
        let (kind, skill, withstands) = (used.kind, used.data.id, used.withstands);
        if only_spells && !kind.is_spell() {
            return None;
        }
        if unit.is_immune(Immune::Interrupt) {
            self.react(index, index, When::KeepsCasting);
        }
        if is_kept_off {
            // https://wiki.guildwars.com/wiki/Frustration: "even if an effect prevents interruption"
            self.react(index, index, When::SkillInterrupted);
            return None;
        }
        // https://wiki.guildwars.com/wiki/Siege_Turtle_Attack_(The_Eternal_Grove): only every third one stops it
        if withstands > 1 && !is_sure {
            let unit = &mut self.units[index];
            unit.withstood = (unit.withstood + 1) % withstands;
            if unit.withstood != 0 {
                return None;
            }
        }
        let stopped = self.stop_skill(index);
        self.happened(stops(skill));
        if kind.is_spell() {
            self.react(index, index, When::SpellStopped);
        }
        self.react(index, index, When::SkillInterrupted);
        stopped
    }

    /// The skill that it uses at the moment comes to nothing, and has to recharge.
    fn stop_skill(&mut self, index: usize) -> Option<SkillKind> {
        let now = self.now;
        let unit = &mut self.units[index];
        let cast = unit.cast?;
        let recharge = unit.recharge_of(cast.slot);
        unit.last_stopped = Some(cast.slot);
        let slot = unit.skills.get_mut(cast.slot)?;
        slot.ready_at = now + recharge;
        let kind = slot.skill.kind;
        unit.stop_cast();
        if !matches!(unit.role, Role::Player) {
            unit.free_at = now + AFTER_INTERRUPT;
            // Then it decides anew. In recordings 23% of 172 interrupted Ice Spears, which are ready at once, were followed by another
            if matches!(unit.doing, Doing::Use(slot, _) if slot == cast.slot) {
                unit.doing = Doing::Nothing;
            }
            if unit.is_foe() && unit.fighter.is_some() {
                self.foe_goes_on(index, cast.begun_at, kind);
            }
        }
        Some(kind)
    }

    /// When a foe attacks and looks for a skill again whose skill has been stopped.
    fn foe_goes_on(&mut self, index: usize, begun_at: Duration, kind: SkillKind) {
        let now = self.now;
        let place = (self.dice.roll() * ATTACKS_AFTER_INTERRUPT.len() as f32) as usize;
        let late = ATTACKS_AFTER_INTERRUPT[place.min(ATTACKS_AFTER_INTERRUPT.len() - 1)];
        let waits = match self.dice.roll() < LOOKS_LATER_AFTER_INTERRUPT {
            true => 2 * FOES_AFTER_INTERRUPT,
            false => FOES_AFTER_INTERRUPT,
        };
        let looks_at = self.looks_after(&Looked {
            begun_at,
            busy: now.saturating_sub(begun_at) + waits,
            attacks: kind == SkillKind::Attack || self.units[index].was_attacking,
            looks_at_once: 0.0,
        });
        let unit = &mut self.units[index];
        unit.free_at = now + late;
        // The spell broke off its last attack, so that does not have to end first
        unit.next_hit = unit.next_hit.min(unit.free_at);
        unit.attacks_until = looks_at;
    }

    /// Which skills of `target` a deed means.
    fn slots_of(&self, target: usize, which: Which, by: By, done: &Done) -> Vec<usize> {
        let unit = &self.units[target];
        let interrupted = done.interrupted_skill;
        let interrupted = interrupted.filter(|(id, _)| *id == unit.id());
        let slots = unit.skills.iter().enumerate();
        let slots = slots.filter(|(slot, it)| match which {
            Which::Interrupted => interrupted.is_some_and(|(_, stopped)| stopped == *slot),
            Which::LastUsed => unit.last_used == Some(*slot),
            Which::Stopped => unit.last_stopped == Some(*slot),
            Which::LikeInterrupted => {
                let stopped = done.interrupted_skill.and_then(|(id, slot)| {
                    let unit = &self.units[self.find(id)?];
                    unit.skills.get(slot).map(|it| it.skill.data.id)
                });
                stopped == Some(it.skill.data.id)
            }
            which => is_one_of(which, &it.skill, by.cause.0),
        });
        slots.map(|(slot, _)| slot).collect()
    }

    /// The last ones go first. The wiki has no order, but so it was in 33 of 36 recorded cases.
    fn take_conditions(&mut self, index: usize, most: u32, only: Option<Condition>) -> Vec<Stay> {
        let now = self.now;
        let staying = &mut self.units[index].staying;
        let mut taken = Vec::new();
        while taken.len() < most as usize {
            let is_it = |it: &Staying| match only {
                Some(_) => it.stay.condition == only,
                None => it.stay.condition.is_some(),
            };
            let Some(place) = staying.iter().rposition(is_it) else {
                break;
            };
            let one = staying.remove(place);
            taken.push(one.stay.lasting(one.until.saturating_sub(now)));
        }
        if !taken.is_empty() {
            self.units[index].show_staying();
        }
        for _ in &taken {
            self.react(index, index, When::LosesCondition);
        }
        taken
    }

    /// Only what comes from a skill of this profession, if there is one. Returns the skill that has left it.
    fn remove(
        &mut self,
        index: usize,
        kind: SkillKind,
        of: Option<gw_core::Profession>,
    ) -> Option<gw_core::SkillId> {
        let is_of = |it: &Staying| {
            of.is_none() || skills::numbers(it.skill).is_some_and(|it| it.profession == of)
        };
        let staying = &self.units[index].staying;
        // The last one goes first
        let place = staying
            .iter()
            .rposition(|it| it.kind == kind && is_of(it))?;
        Some(self.take_off(index, place))
    }

    /// Somebody removes this, and whatever waits for that happens.
    pub(super) fn take_off(&mut self, index: usize, place: usize) -> gw_core::SkillId {
        let removed = self.units[index].staying.remove(place);
        let kind = removed.kind;
        self.units[index].show_staying();
        self.end_of(index, &removed, true);
        if kind == SkillKind::Enchantment {
            self.react(index, index, When::LosesEnchantment);
        }
        removed.skill
    }

    /// Whoever holds the ashes of a spirit drops them when enough of the party can use the healing that this brings.
    pub(super) fn drop_ashes(&mut self, index: usize) {
        let own = &self.units[index];
        let mut all = own.staying.iter().enumerate();
        let heals = all.find_map(|(place, it)| Some((place, it.stay.heals_when_dropped()?)));
        let Some((place, within)) = heals else {
            return;
        };
        let (least, below) = DROPS_FOR;
        let is_hurt = |unit: &&Unit| {
            is_member(unit)
                && unit.is_up()
                && !unit.is_against(own)
                && unit.distance_to(own) <= within
                && unit.health / unit.most_health() < below
        };
        if self.units.iter().filter(is_hurt).count() < least {
            return;
        }
        self.take_off(index, place);
    }

    /// Whoever holds the ashes of a spirit puts them down.
    // https://wiki.guildwars.com/wiki/Bundle: "Your weapons are disabled: you cannot use them to attack (nor use attack skills)". So foes
    // have to drop them first. They stole health with Vengeful Was Khanhei after 185 of 339 recorded blows that they took before their
    // next attack, and after 3 of 213 since then
    /// Returns whether it had any.
    pub(super) fn drop_item(&mut self, index: usize) -> bool {
        let mut staying = self.units[index].staying.iter();
        let Some(place) = staying.position(|it| it.kind == SkillKind::Item) else {
            return false;
        };
        self.take_off(index, place);
        true
    }

    /// Something is gone from `index`, and does what it does then.
    fn end_of(&mut self, index: usize, staying: &Staying, is_early: bool) {
        if !self.units[index].is_up() || self.depth >= DEEPEST {
            return;
        }
        match staying.kind {
            _ if staying.stay.condition.is_some() => {
                self.react(index, index, When::LosesCondition);
            }
            SkillKind::Shout => self.react(index, index, When::ShoutEnds),
            SkillKind::Enchantment => self.react(index, index, When::EnchantmentEnds),
            _ => {}
        }
        let how = match is_early {
            true => When::EndsEarly,
            false => When::RunsOut,
        };
        self.do_at_end(index, staying, how);
    }

    /// Everything that is on somebody ends with its death, and does what it does then.
    // https://wiki.guildwars.com/wiki/Ancestors%27_Rage: "Similar to other skills with an end effect, if the target dies before this skill
    // ends, the end effect will trigger upon death". Balthazar's Rage, Shatterstone and Kitah's Burden have the same on their pages
    pub(super) fn end_at_death(&mut self, index: usize) {
        let staying = std::mem::take(&mut *self.units[index].staying);
        if self.depth >= DEEPEST {
            return;
        }
        for staying in &staying {
            self.do_at_end(index, staying, When::Ends);
        }
    }

    /// `how` is one more moment than [`When::Ends`] that this end is.
    fn do_at_end(&mut self, index: usize, staying: &Staying, how: When) {
        let since = (staying.stay.lasts + self.now).saturating_sub(staying.until);
        // What is used up ends before its time
        let since = since.min(self.now.saturating_sub(staying.since));
        self.units[index].last_on = since;
        self.units[index].hardest_hit = staying.hardest_hit;
        let deeds = staying.stay.on.iter();
        // https://wiki.guildwars.com/wiki/End_effect: an item is dropped "deliberately or due to the ending of a skill's duration"
        let ends = |on: When| matches!(on, When::Ends | When::Dropped) || on == how;
        let deeds = deeds.filter(|(on, _)| ends(*on));
        let deeds: Vec<_> = deeds.map(|(_, deed)| deed.clone()).collect();
        if deeds.is_empty() {
            return;
        }
        let by = By {
            index: self.find(staying.by).unwrap_or(index),
            cause: (staying.skill, staying.kind),
            holder: Some(index),
        };
        let at = self.units[index].agent.position;
        self.depth += 1;
        self.perform_all(by, Some(index), at, &deeds);
        self.depth -= 1;
    }

    pub(super) fn leave_on(&mut self, by: By, target: usize, stay: &Stay) {
        self.leave_stay(by, target, stay, None);
    }

    /// As [`Self::leave_on`], but who has made it does not make it longer once more. Returns whether the other one has it now.
    pub(super) fn leave_passed_on(
        &mut self,
        by: By,
        target: usize,
        stay: &Stay,
        outbreak: u32,
    ) -> bool {
        self.leave_stay(by, target, stay, Some(outbreak));
        let mut staying = self.units[target].staying.iter();
        staying.any(|it| it.outbreak == Some(outbreak))
    }

    fn leave_stay(&mut self, by: By, target: usize, stay: &Stay, passed_on: Option<u32>) {
        let now = self.now;
        let (skill, cause) = by.cause;
        let kind = match stay.condition {
            Some(_) => SkillKind::Other,
            None => cause,
        };
        let from = self.units[by.index].id();
        let causes = self.units[by.index].fighter.as_ref();
        let longer = causes.map(|it| &it.upgrades.longer_conditions);
        let mut stay = stay.clone();
        stay.unchanged = stay.lasts;
        // Percent more and less that it stays
        let mut changes = Vec::new();
        if let (Some(longer), Some(it)) = (longer, stay.condition)
            && longer.contains(&it)
            && passed_on.is_none()
        {
            changes.push(33);
        }
        let is_immune = |immune| self.units[target].is_immune(immune);
        let unit = &self.units[target];
        let has_flesh = unit.has_flesh();
        let is_kept_off = match (stay.condition, kind) {
            // https://wiki.guildwars.com/wiki/Spirit
            (Some(it), _) if unit.spirit.is_some() && it != Condition::Burning => true,
            (None, SkillKind::Hex | SkillKind::Enchantment | SkillKind::Weapon)
                if unit.spirit.is_some() =>
            {
                true
            }
            // https://wiki.guildwars.com/wiki/Fleshy_creature
            (Some(Condition::Bleeding | Condition::Poison | Condition::Disease), _)
                if !has_flesh =>
            {
                true
            }
            (Some(it), _) => is_immune(Immune::Conditions) || is_immune(Immune::Condition(it)),
            (None, SkillKind::Hex) => is_immune(Immune::Hexes),
            (None, SkillKind::Enchantment) => is_immune(Immune::Enchantments),
            _ => false,
        };
        if is_kept_off {
            if kind == SkillKind::Hex {
                self.react(target, by.index, When::KeepsOffHex);
                self.count_down(target, When::LosesEnchantment);
            }
            return;
        }
        let mut staying = self.units[target].staying.iter();
        if stay.never_anew
            && staying.any(|it| it.skill == skill && it.stay.never_anew && it.until > now)
        {
            return;
        }
        let unit = &self.units[by.index];
        if passed_on.is_none() {
            changes.extend(unit.longer(stay.condition, kind, true));
            changes.extend(unit.all_given().filter_map(|gives| match gives {
                Gives::Longer(which, percent) if is_left_by(which, kind, skill) => Some(percent),
                _ => None,
            }));
        }
        let unit = &mut self.units[target];
        changes.extend(unit.longer(stay.condition, kind, false));
        changes.extend(unit.all_given().filter_map(|gives| match gives {
            Gives::LongerOnIt(which, percent) if is_left_by(which, kind, skill) => Some(percent),
            _ => None,
        }));
        if let Some(fighter) = &unit.fighter {
            match stay.condition {
                Some(it) if fighter.shorter_conditions.contains(&it) => changes.push(-20),
                None if kind == SkillKind::Hex => changes.push(-(fighter.shorter_hexes as i32)),
                _ => {}
            }
        }
        stay.lasts = changed_time(stay.lasts, &changes, kind);
        // What one use of a skill leaves on somebody is one thing, in how many parts it may come
        let same = unit.staying.iter_mut().find(|it| {
            stay.condition.is_none()
                && it.stay.condition.is_none()
                && (it.skill, it.kind, it.by) == (skill, kind, from)
                && it.until == now + it.stay.lasts
        });
        if let Some(same) = same {
            same.stay = same.stay.clone().and(stay);
            same.until = now + same.stay.lasts;
            same.times = same.stay.times;
            unit.show_staying();
            return;
        }
        // "If the current attribute rank would lower the values, the enchantment will continue at the higher values"
        // https://wiki.guildwars.com/wiki/Enchantment_spell
        let is_enchantment = stay.condition.is_none() && kind == SkillKind::Enchantment;
        let is_better = |old: &Staying| {
            (old.skill, old.kind) == (skill, kind) && old.stay.unchanged > stay.unchanged
        };
        if is_enchantment && unit.staying.iter().any(is_better) {
            return;
        }
        // Another one of its kind takes its place, and what it does at its end happens then. Whoever takes up another item drops the
        // first one, also if it is the same. https://wiki.guildwars.com/wiki/Effect_stacking, https://wiki.guildwars.com/wiki/Stance
        let is_replaced = |old: &mut Staying| {
            let is_other = old.skill != skill || kind == SkillKind::Item;
            is_other && old.kind == kind && old.stay.condition.is_none()
        };
        if stay.condition.is_none() && kind.is_only_one() {
            let replaced: Vec<_> = unit.staying.extract_if(.., is_replaced).collect();
            for old in &replaced {
                self.end_of(target, old, true);
            }
        }
        let unit = &mut self.units[target];
        // https://wiki.guildwars.com/wiki/Parasitic_Bond: on somebody who has it from an ally already, "you will gain two packets of
        // healing. One for when theirs would have normally ended, and one when yours ends"
        let waits = |it: &Staying| {
            let mut whens = it.stay.on.iter();
            (it.kind, it.skill) == (SkillKind::Hex, skill)
                && it.by != from
                && whens.any(|(when, _)| *when == When::Ends)
        };
        let is_hex = stay.condition.is_none() && kind == SkillKind::Hex;
        let is_anew = !stay.condition.is_some_and(|condition| unit.has(condition));
        for old in unit
            .staying
            .iter_mut()
            .filter(|it| is_hex && waits(it) && it.stay.condition.is_none())
        {
            old.stay.gives.clear();
            old.stay.gives_while.clear();
            old.stay.on.retain(|(when, _)| *when == When::Ends);
        }
        unit.staying.retain(|it| match (stay.condition, kind) {
            // The longer one stays
            (Some(condition), _) => {
                it.stay.condition != Some(condition) || it.until > now + stay.lasts
            }
            (None, kind) if kind.is_only_one() => it.kind != kind,
            _ => it.skill != skill || it.stay.condition.is_some() || is_hex && waits(it),
        });
        if stay.condition.is_some_and(|condition| unit.has(condition)) {
            return;
        }
        // Before it is there itself, so that it does not wait for its own arrival
        if stay.condition.is_none() && matches!(kind, SkillKind::Hex | SkillKind::Enchantment) {
            let gets = |which| is_left_by(which, kind, skill);
            self.react_if(target, by.index, |on| match on {
                When::GetsHexOrEnchantment => true,
                When::GetsEnchantment => kind == SkillKind::Enchantment,
                When::GetsHexOf(attribute) => {
                    gets(Which::KindOfAttribute(SkillKind::Hex, attribute))
                }
                _ => false,
            });
        }
        let unit = &mut self.units[target];
        if !unit.is_up() {
            return;
        }
        unit.staying.push(Staying {
            skill,
            kind,
            by: from,
            since: now,
            until: now + stay.lasts,
            times: stay.times,
            used: 0,
            hardest_hit: 0.0,
            outbreak: passed_on,
            stay: stay.clone(),
        });
        let is_party = unit.is_party();
        unit.show_staying();
        self.happened(Happened::EffectBegun {
            on: self.units[target].id(),
            by: from,
            skill,
            condition: stay.condition,
            lasts: stay.lasts,
        });
        if stay.condition.is_some() && is_anew {
            self.react(target, by.index, When::GetsCondition);
        }
        // https://wiki.guildwars.com/wiki/Interrupt: "The dazed condition interrupts the target's spells on application"
        if stay.condition == Some(Condition::Dazed) {
            self.interrupt(target, (by.index, skill), true, false);
        }
        if is_party && stay.condition.is_none() {
            self.affect(target, skill, stay.lasts);
            let shown = &mut self.units[target].shown_staying;
            if !shown.contains(&skill) {
                shown.push(skill);
            }
        }
    }

    fn summon(&mut self, by: By, (target, there): (Option<usize>, Position), spirit: &Spirit) {
        let master = self.units[by.index].id();
        // The new ones take the place of the old ones of any ally near them. Those further away stay. "Similarly, Nature Rituals will kill
        // existing allied and enemy spirits of the same type".
        // https://wiki.guildwars.com/wiki/Spirit and https://wiki.guildwars.com/wiki/Effect_stacking
        let is_nature = is_nature_ritual(by.cause.0);
        for index in 0..self.units.len() {
            let (own, unit) = (&self.units[by.index], &self.units[index]);
            let is_near = unit.distance_to(own) <= range::exact::SPIRIT;
            let is_near = is_near && (is_nature || !unit.is_against(own));
            let state = unit.spirit.as_ref();
            let is_same = is_near && state.is_some_and(|it| it.skill == by.cause.0);
            if is_same && unit.is_up() {
                self.fell(index);
            }
        }
        let own = &self.units[by.index];
        let more = own.summons_stronger();
        let side = own.side;
        let (at, plane) = match spirit.around_target {
            Some(_) => {
                let on = target.map_or(&own.agent, |it| &self.units[it].agent);
                (there, on.plane)
            }
            None => (own.agent.position, own.agent.plane),
        };
        // Those of foes in hard mode attack as much faster as the foes do: recorded ones took 1.4 s instead of 2 s. Those of the
        // party get nothing from its consumables: recorded ones took 2 s with Essence of Celerity
        let maker = own.fighter.as_ref().filter(|_| own.is_foe());
        let faster = maker.map_or(0, |it| it.attacks_faster);
        let waits = if spirit.attacks.is_empty() {
            SPIRIT_APPEARS
        } else {
            SPIRIT_WAITS
        };
        for number in 0..spirit.count {
            let id = self.new_id();
            // https://wiki.guildwars.com/wiki/Shelter: at the user's location. Several stand around it
            let place = if let Some(range) = spirit.around_target {
                let (turn, away) = (self.dice.roll() * TAU, self.dice.roll() * range);
                at.towards(turn, away)
            } else if spirit.count == 1 {
                at
            } else {
                let away = AROUND_MAKER.end - AROUND_MAKER.start;
                let away = AROUND_MAKER.start + self.dice.roll() * away;
                at.towards(self.dice.roll() * TAU, away)
            };
            let state = SpiritState {
                is: spirit.clone(),
                master,
                skill: by.cause.0,
                number,
                made: self.now,
                until: self.now + spirit.lasts,
                wore_out: false,
                shoots_until: Duration::ZERO,
            };
            let armor = ARMOR_OF_SPIRITS * spirit.level as i32;
            let mut fighter = Fighter::new(spirit.level)
                .armor(armor)
                .attacks_faster(faster);
            for element in DamageKind::ELEMENTS {
                fighter = fighter.armor_against(element, armor.max(LEAST_ARMOR_OF_SPIRITS));
            }
            fighter.attack_time = SPIRIT_ATTACK_TIME;
            let health = spirit.health(more);
            let mut spirit = Unit::fighting_spirit(id, place, side, state, fighter, health);
            spirit.agent.plane = plane;
            let energy = if side.is_hostile() {
                ENERGY_OF_SPIRITS.1
            } else {
                ENERGY_OF_SPIRITS.0
            };
            (spirit.energy, spirit.max_energy) = (energy as f32, energy);
            spirit.next_hit = self.now + waits;
            self.units.push(spirit);
            self.react(by.index, self.units.len() - 1, When::Creates);
        }
    }

    fn call_spirits(&mut self, index: usize) {
        let (master, at) = (self.units[index].id(), self.units[index].agent.position);
        let plane = self.units[index].agent.plane;
        let away = |unit: &Unit| unit.agent.position.distance_to(at);
        let own = self.units.iter().enumerate().filter_map(|(index, unit)| {
            let state = unit.spirit.as_ref().filter(|it| it.master == master)?;
            let is_near = unit.is_up() && away(unit) <= range::exact::PARTY;
            is_near.then_some((index, away(unit), (state.skill, state.number)))
        });
        let mut own: Vec<_> = own.collect();
        own.sort_by(|a, b| a.1.total_cmp(&b.1));
        // Of several of one type only the nearest comes, and the others are destroyed
        // https://wiki.guildwars.com/wiki/Summon_Spirits
        let mut came = Vec::new();
        let first = self.dice.roll() * TAU;
        for (index, _, of_type) in own {
            if came.contains(&of_type) {
                self.fell(index);
                continue;
            }
            let unit = &mut self.units[index];
            unit.agent.position =
                at.towards(first + came.len() as f32 * CALLED_APART, CALLED_AROUND);
            unit.agent.plane = plane;
            came.push(of_type);
        }
    }

    /// All minions of its side, whoever made them.
    // https://wiki.guildwars.com/wiki/Blood_of_the_Master: "heals all allied minions, including those in separate parties"
    pub(super) fn undead_beside(&self, index: usize) -> Vec<usize> {
        let own = &self.units[index];
        let is_one = |unit: &Unit| {
            unit.minion.as_ref().is_some_and(|it| !it.is_pet)
                && unit.is_up()
                && !unit.is_against(own)
        };
        let all = 0..self.units.len();
        all.filter(|&it| is_one(&self.units[it])).collect()
    }

    /// Living ones, the oldest first.
    fn minions_of(&self, index: usize) -> Vec<usize> {
        let me = self.units[index].id();
        let mine = |unit: &Unit| {
            let state = unit.minion.as_ref();
            state.is_some_and(|it| it.master == me && !it.is_pet)
        };
        let units = self.units.iter().enumerate();
        let own = units.filter(|(_, unit)| mine(unit) && unit.is_up());
        own.map(|(index, _)| index).collect()
    }

    /// The nearest corpse that nobody has used yet, on whatever side it was.
    pub(super) fn corpse_for(&self, index: usize) -> Option<usize> {
        let own = &self.units[index];
        let corpses = self.units.iter().enumerate().filter(|(_, unit)| {
            unit.agent.is_dead()
                && unit.leaves_corpse
                && unit.distance_to(own) <= range::exact::SPELL
        });
        let nearest =
            corpses.min_by(|(_, a), (_, b)| a.distance_to(own).total_cmp(&b.distance_to(own)));
        nearest.map(|(index, _)| index)
    }

    fn raise(&mut self, by: By, minion: &Minion) {
        let Some(corpse) = self.corpse_for(by.index) else {
            return;
        };
        let corpse = &mut self.units[corpse];
        corpse.lose_corpse();
        let (at, plane) = (corpse.agent.position, corpse.agent.plane);
        for _ in 0..minion.count {
            self.add_minion(by, minion, at, plane);
        }
    }

    /// A spirit or minion fights for somebody else from now on.
    fn take_over(&mut self, by: usize, index: usize) {
        let own = &self.units[by];
        let (master, side) = (own.id(), own.side);
        let taken = &mut self.units[index];
        if let Some(state) = &mut taken.spirit {
            state.master = master;
        } else if let Some(state) = &mut taken.minion {
            (state.master, state.follows) = (master, None);
        } else {
            return;
        }
        taken.side = side;
        taken.agent.allegiance = match (side.is_hostile(), taken.spirit.is_some()) {
            (true, _) => gw_core::Allegiance::Foe,
            (false, true) => gw_core::Allegiance::Spirit,
            (false, false) => gw_core::Allegiance::Minion,
        };
        (taken.swing, taken.aim, taken.doing) = (None, None, Doing::Nothing);
        // https://wiki.guildwars.com/wiki/Minion: two, and one more for each two ranks, checked whenever somebody gets another one
        let most = 2 + self.units[by].rank("Death Magic") as usize / 2;
        let mine = self.minions_of(by);
        let too_many = mine.len().saturating_sub(most);
        for oldest in mine.into_iter().filter(|&it| it != index).take(too_many) {
            self.fell(oldest);
        }
    }

    /// A minion loses its master, and fights everybody. It keeps what it has on.
    // https://wiki.guildwars.com/wiki/Minion
    pub(super) fn free(&mut self, index: usize) {
        let now = self.now;
        let minion = &mut self.units[index];
        let can_be_free = minion.minion.as_ref().is_some_and(|it| !it.is_pet);
        if can_be_free && !minion.side.is_free() {
            minion.side = Side::free(now);
            minion.agent.allegiance = gw_core::Allegiance::Foe;
            (minion.swing, minion.aim, minion.doing) = (None, None, Doing::Nothing);
        }
    }

    /// All corpses in earshot become minions, and there is one more.
    fn raise_all(&mut self, by: By, minion: &Minion) {
        let own = &self.units[by.index].agent;
        let mut places = vec![(own.position, own.plane)];
        for corpse in 0..self.units.len() {
            let is_near =
                self.units[corpse].distance_to(&self.units[by.index]) <= range::exact::EARSHOT;
            let corpse = &mut self.units[corpse];
            if is_near && corpse.agent.is_dead() && corpse.leaves_corpse {
                corpse.lose_corpse();
                places.push((corpse.agent.position, corpse.agent.plane));
            }
        }
        for (at, plane) in places {
            self.add_minion(by, minion, at, plane);
        }
    }

    fn add_minion(&mut self, by: By, minion: &Minion, at: Position, plane: u32) {
        let index = by.index;
        let mine = match minion.is_free {
            true => Vec::new(),
            false => self.minions_of(index),
        };
        if minion.is_only_one {
            let is_same = |it: &&usize| {
                let state = self.units[**it].minion.as_ref();
                state.is_some_and(|state| state.is_only_one)
            };
            let same = mine.iter().find(is_same).copied();
            if let Some(same) = same {
                self.fell(same);
            }
        }
        let mine = self.minions_of(index);
        let has_master = !minion.is_pet && !minion.is_free;
        let too_many = match has_master {
            false => 0,
            true => (mine.len() + 1).saturating_sub(minion.most),
        };
        for oldest in mine.into_iter().take(too_many) {
            self.fell(oldest);
        }
        let own = &self.units[index];
        // https://wiki.guildwars.com/wiki/Spawning_Power: "creatures you create (or animate)", and nobody makes a pet.
        // https://wiki.guildwars.com/wiki/Malign_Intervention: "It also does not gain extra max health from Spawning Power"
        let more = if has_master {
            own.summons_stronger()
        } else {
            0
        };
        // Recorded bone fiends had 600 health at level 21, 576 at 20 and 552 at 19: 20% more, and nothing from consumables. But they
        // lost less from hits than their own armor explains
        let armor = own.fighter.as_ref().map_or(0, |it| it.lent_armor);
        let health = minion.health * (100 + more) / 100;
        let side = own.side;
        let state = MinionState {
            master: own.id(),
            skill: by.cause.0,
            born: self.now,
            is_only_one: minion.is_only_one,
            is_pet: minion.is_pet,
            hurts_for: minion.hurts_for,
            corpses: minion.corpses,
            has_chosen: true,
            looks_at: None,
            follows: None,
        };
        let id = self.new_id();
        let mut unit = Unit::minion(id, at, side, state, minion, health);
        if !minion.is_pet {
            let (least, more) = RISES;
            unit.free_at = self.now + least + more.mul_f32(self.dice.roll());
        }
        if let Some(fighter) = &mut unit.fighter {
            fighter.lent_armor += armor;
        }
        unit.agent.plane = plane;
        self.units.push(unit);
        let new = self.units.len() - 1;
        if let Some(stay) = &minion.stay {
            self.leave_on(by, new, stay);
        }
        // The same page: "it will not trigger skills that depend on summoned creature creation"
        if has_master {
            self.react(index, new, When::Creates);
        }
        if minion.is_free {
            self.free(new);
        }
    }

    pub(super) fn pet_of(&self, index: usize) -> Option<usize> {
        let me = self.units[index].id();
        self.units
            .iter()
            .position(|unit| unit.is_up() && unit.is_pet_of(me))
    }

    /// Those who fight have their pets beside them, except when they are dead.
    pub(super) fn call_pets(&mut self) {
        if !self.units.is_there(Mark::HasPet) {
            return;
        }
        for index in 0..self.units.len() {
            let unit = &self.units[index];
            let has_one = unit.fighter.as_ref().is_some_and(|it| it.pet.is_some());
            let has_come = unit.is_party() || unit.is_awake_foe() || unit.is_ally_of_map();
            let is_there = unit.is_up() && has_come;
            if has_one && is_there && !unit.lost_pet && self.pet_of(index).is_none() {
                self.call_pet(index, 100);
            }
        }
    }

    fn call_pet(&mut self, index: usize, percent: u32) {
        let own = &self.units[index];
        let pet = own.fighter.as_ref().and_then(|it| it.pet.clone());
        let Some(pet) = pet.filter(|_| self.pet_of(index).is_none()) else {
            return;
        };
        let (at, plane) = (own.agent.position, own.agent.plane);
        let by = By {
            index,
            cause: (gw_core::SkillId(0), SkillKind::Other),
            holder: None,
        };
        self.add_minion(by, &pet, at, plane);
        if let Some(pet) = self.pet_of(index) {
            let pet = &mut self.units[pet];
            pet.health = pet.max_health as f32 * percent as f32 / 100.0;
            // It does not get health by itself right away
            pet.hurt_at = Some(self.now);
            pet.stir(self.now);
        }
    }

    /// The death of a pet keeps its master from using skills for a while.
    // https://wiki.guildwars.com/wiki/Pet
    pub(super) fn mourn(&mut self, pet: usize) {
        let state = self.units[pet].minion.as_ref().filter(|it| it.is_pet);
        let Some((master, time)) = state.map(|it| (it.master, it.hurts_for)) else {
            return;
        };
        let now = self.now;
        if let Some(master) = self.find(master) {
            let master = &mut self.units[master];
            master.lost_pet = true;
            for slot in &mut master.skills {
                slot.ready_at = slot.ready_at.max(now + time);
            }
        }
    }

    /// Whether a hex lets this spell fail, and what comes of it.
    pub(super) fn fails_spell(&mut self, index: usize, target: usize) -> bool {
        let fails = if self.are_foes(index, target) {
            Gives::SpellFails
        } else {
            Gives::SpellOnAllyFails
        };
        let hex = self.units[index]
            .staying
            .iter()
            .position(|it| it.stay.gives.contains(&fails));
        let Some(hex) = hex else {
            return false;
        };
        let staying = self.units[index].staying.remove(hex);
        self.units[index].show_staying();
        let by = By {
            index: self.find(staying.by).unwrap_or(index),
            cause: (staying.skill, staying.kind),
            holder: Some(index),
        };
        let at = self.units[index].agent.position;
        for (when, deed) in &staying.stay.on {
            if *when == When::SpellFailed {
                self.perform_all(by, Some(index), at, std::slice::from_ref(deed));
            }
        }
        true
    }

    pub(super) fn has_spirit_near(&self, index: usize) -> bool {
        // "If any spirits are within earshot": https://wiki.guildwars.com/wiki/Spirit_Light and others
        let own = &self.units[index];
        self.units.iter().any(|unit| {
            unit.spirit.is_some() && unit.is_up() && unit.distance_to(own) <= range::exact::EARSHOT
        })
    }

    /// Something keeps off skills that need a touch.
    pub(super) fn touches_nothing(
        &mut self,
        index: usize,
        skill: &SimSkill,
        target: usize,
    ) -> bool {
        let fails = skill.range <= range::exact::TOUCH
            && skill.kind != SkillKind::Attack
            && skill.aim != crate::fight::Aim::Own
            && self.are_foes(index, target)
            && self.units[target]
                .all_given()
                .any(|it| it == Gives::TouchFails);
        if fails {
            self.react(target, index, When::Untouched);
        }
        fails
    }

    /// What waits for a skill to be used.
    pub(super) fn after_skill(&mut self, index: usize, skill: &SimSkill, target: Option<usize>) {
        let is = |which| is_one_of(which, skill, gw_core::SkillId(0));
        self.react_if(index, index, |on| match on {
            When::UsesSkill => true,
            // An attack skill has begun as an attack
            When::Acts => skill.kind != SkillKind::Attack,
            When::Uses(which) => is(which),
            _ => false,
        });
        let Some(target) = target.filter(|&it| self.units[it].is_up()) else {
            return;
        };
        let is_at_foe = self.are_foes(index, target);
        let me = self.units[index].id();
        self.react_to(target, index, |it, on| match on {
            When::GetsFromMaker(which) if it.by == me => is(which),
            _ => false,
        });
        if is_at_foe && (skill.kind.is_spell() || skill.kind == SkillKind::Attack) {
            self.react(target, index, When::Targeted);
        }
        self.react_if(index, target, |on| match on {
            When::UsesOnFoe(which) => is_at_foe && is(which),
            When::UsesOnAlly(which) => skill.aim.is_ally() && !is_at_foe && is(which),
            _ => false,
        });
    }

    /// Puts a trap, well or ward somewhere.
    fn lay(&mut self, by: By, place: Position, lasts: Duration, what: LaidWhat) {
        let id = self.units[by.index].id();
        self.laid.push(Laid {
            until: self.now + lasts,
            place,
            by: id,
            cause: by.cause,
            what,
        });
    }

    /// Whether a well or ward that this one has made is still there.
    pub(super) fn has_laid(&self, index: usize, skill: gw_core::SkillId) -> bool {
        let id = self.units[index].id();
        let mut laid = self.laid.iter();
        laid.any(|it| it.by == id && it.cause.0 == skill && matches!(it.what, LaidWhat::Zone(_)))
    }

    /// How many wells of this skill from its foes somebody is in, with those that others beside it have begun.
    pub(super) fn wells_over(&self, unit: &Unit, skill: gw_core::SkillId) -> usize {
        let at = unit.agent.position;
        let is_over = |it: &&Laid| match &it.what {
            LaidWhat::Zone(zone) => {
                let by = self.find(it.by).map(|by| &self.units[by]);
                it.cause.0 == skill
                    && it.place.distance_to(at) <= zone.range
                    && by.is_some_and(|by| by.is_against(unit))
            }
            LaidWhat::Trap(_) => false,
        };
        let begins = |by: &Unit| {
            let cast = by.cast.filter(|cast| cast.begun_at < self.now);
            let slot = cast.and_then(|cast| by.skills.get(cast.slot));
            slot.is_some_and(|it| it.skill.data.id == skill)
        };
        let begun = self.units.near(at, range::exact::AREA);
        let begun = begun.filter(|(_, by)| by.is_against(unit) && begins(by));
        self.laid.iter().filter(is_over).count() + begun.count()
    }

    /// Each foe that comes near lets a trap wait anew.
    fn tend_trap(&mut self, place: usize, owner: usize) {
        let now = self.now;
        let at = self.laid[place].place;
        let sets_off = |index: &usize| {
            let unit = &self.units[*index];
            let minion = unit.minion.as_ref().map(|it| it.born);
            let made = minion.or(unit.spirit.as_ref().map(|it| it.made));
            unit.agent.position.distance_to(at) <= SETS_OFF_TRAP
                && unit.can_be_hurt()
                && self.are_foes(owner, *index)
                && made.is_none_or(|at| now >= at + COUNTS_FOR_TRAPS)
        };
        let near = self.units.near(at, SETS_OFF_TRAP);
        let near = near.map(|(index, _)| index).filter(sets_off);
        let near: Vec<_> = near.map(|it| self.units[it].id()).collect();
        if let LaidWhat::Trap(trap) = &mut self.laid[place].what {
            if near.iter().any(|it| !trap.near.contains(it)) {
                trap.goes_off = Some(now + TRAP_WAITS);
            }
            trap.near = near;
        }
    }

    /// Traps that somebody walks into, and what stays on those who are in a well, in a ward or near a spirit.
    pub(super) fn tend_laid(&mut self) {
        let now = self.now;
        for place in 0..self.laid.len() {
            let laid = &self.laid[place];
            if matches!(laid.what, LaidWhat::Trap(_))
                && let Some(owner) = self.find(laid.by)
            {
                self.tend_trap(place, owner);
            }
        }
        // "a trap always lasts for 90 seconds, and will automatically trigger themselves once that time has passed"
        // https://wiki.guildwars.com/wiki/Trap
        let is_due = |laid: &mut Laid| {
            let goes_off = match &laid.what {
                LaidWhat::Trap(trap) => trap.goes_off,
                LaidWhat::Zone(_) => return false,
            };
            laid.until <= now || goes_off.is_some_and(|at| at <= now)
        };
        for laid in self.laid.extract_if(.., is_due).collect::<Vec<_>>() {
            if let (LaidWhat::Trap(trap), Some(index)) = (laid.what, self.find(laid.by)) {
                let by = By {
                    index,
                    cause: laid.cause,
                    holder: None,
                };
                self.perform_all(by, None, laid.place, &trap.deeds);
            }
        }
        self.laid.retain(|it| it.until > now);
        if !now.as_millis().is_multiple_of(THINK.as_millis()) {
            return;
        }
        let laid = self.laid.iter().filter_map(|it| match &it.what {
            LaidWhat::Zone(zone) => Some((self.find(it.by)?, it.cause, it.place, zone.clone())),
            LaidWhat::Trap(_) => None,
        });
        let mut zones: Vec<_> = laid.collect();
        for (index, unit) in self.units.with(Mark::Spirit).filter(|(_, it)| it.is_up()) {
            let Some(state) = &unit.spirit else {
                continue;
            };
            for (is_for, stay) in &state.is.zones {
                let zone = LaidZone {
                    range: state.is.reaches,
                    is_for: *is_for,
                    stay: stay.clone(),
                };
                let cause = (state.skill, SkillKind::Other);
                zones.push((index, cause, unit.agent.position, zone));
            }
        }
        let mut near = Vec::new();
        for (owner, (skill, _), at, zone) in zones {
            let by = By {
                index: owner,
                // Nobody can remove it
                cause: (skill, SkillKind::Other),
                holder: None,
            };
            near.clear();
            near.extend(self.units.near(at, zone.range).map(|(index, _)| index));
            for &index in &near {
                let unit = &self.units[index];
                let is_meant = || match zone.is_for {
                    ZoneFor::Allies => !self.are_foes(owner, index),
                    ZoneFor::Foes => self.are_foes(owner, index),
                    ZoneFor::All => true,
                };
                if unit.agent.position.distance_to(at) <= zone.range
                    && unit.spirit.is_none()
                    && unit.can_be_hurt()
                    && is_meant()
                {
                    // A little longer than until the next time
                    self.leave_in_zone(by, index, &zone.stay, THINK * 3 / 2);
                }
            }
        }
    }

    /// As [`Self::leave_on`], but without telling the player of it again and again.
    pub(super) fn leave_in_zone(&mut self, by: By, index: usize, stay: &Stay, lasts: Duration) {
        let until = self.now + lasts;
        let (skill, kind) = by.cause;
        let from = self.units[by.index].id();
        let is_same = |it: &Staying| {
            it.skill == skill && it.kind == kind && it.stay.condition == stay.condition
        };
        let has_it = self.units[index].staying.iter().position(is_same);
        match has_it {
            // Nothing else is different because of that, and when it ends is found out in time
            Some(place) if self.units[index].staying[place].until >= until => {}
            Some(place) => {
                self.units.quietly(index).staying.quietly()[place].until = until;
            }
            None => self.units[index].staying.push(Staying {
                skill,
                kind,
                by: from,
                since: self.now,
                until,
                times: stay.times,
                used: 0,
                hardest_hit: 0.0,
                outbreak: None,
                stay: stay.clone().lasting(lasts),
            }),
        }
    }

    fn act_as_spirit(&mut self, index: usize) {
        let now = self.now;
        let unit = &self.units[index];
        let Some(state) = &unit.spirit else {
            return;
        };
        if state.until <= now {
            self.fell(index);
            return;
        }
        if unit.next_hit > now {
            return;
        }
        if let Some((points, every)) = state.is.heals_ally {
            let cause = (state.skill, SkillKind::Other);
            self.units[index].next_hit = now + every;
            self.heal_one_near(index, cause, points);
            return;
        }
        if let Some(points) = state.is.heals_party {
            self.units[index].next_hit = now + ms(1_000);
            self.heal_party_near(index, points);
            return;
        }
        if let Some(points) = state.is.hurts_foes {
            self.units[index].next_hit = now + ms(1_000);
            self.hurt_foes_near(index, points);
            return;
        }
        if state.is.attacks.is_empty() {
            return;
        }
        let aim = unit.aim.and_then(|id| self.find(id));
        let has_target = aim.is_some_and(|it| self.units[it].is_up());
        let Some(target) = self.spirits_target(index) else {
            return;
        };
        let (again, chance) = SPIRIT_LOOKS;
        if !has_target && self.dice.roll() >= chance {
            let unit = &mut self.units[index];
            (unit.aim, unit.next_hit) = (None, now + again);
            return;
        }
        let target = self.units[target].id();
        let unit = &mut self.units[index];
        let time = unit.attack_time();
        let aims = SPIRIT_AIMS.mul_f32(time.as_secs_f32() / SPIRIT_ATTACK_TIME.as_secs_f32());
        unit.aim = Some(target);
        unit.goes_for(target, now);
        unit.next_hit = now + time;
        if let Some(state) = &mut unit.spirit {
            state.shoots_until = now + time;
        }
        (unit.fought_at, unit.attacked_at) = (Some(now), Some(now));
        unit.stir(now);
        unit.swing = Some(Swing {
            target,
            lands: now + aims,
            skill: None,
        });
        let by = unit.id();
        let target = Some(target);
        self.happened(Happened::Attacks { by, target });
    }

    // https://wiki.guildwars.com/wiki/Preservation: whoever has the least health, but no spirit
    fn heal_one_near(&mut self, index: usize, cause: (gw_core::SkillId, SkillKind), points: u32) {
        let own = &self.units[index];
        let is_ally = |unit: &Unit| {
            unit.can_be_hurt()
                && unit.spirit.is_none()
                && !unit.is_against(own)
                && unit.health < unit.most_health()
                && unit.distance_to(own) <= range::exact::AREA
        };
        let allies = (0..self.units.len()).filter(|&it| is_ally(&self.units[it]));
        let health = |it: usize| self.units[it].health;
        let least = allies.min_by(|&a, &b| health(a).total_cmp(&health(b)));
        if let Some(ally) = least {
            let by = By {
                index,
                cause,
                holder: None,
            };
            self.perform_one(by, ally, &Does::Heal(points), &mut Done::default());
        }
    }

    // https://wiki.guildwars.com/wiki/Rejuvenation: only those below full health, and it pays for each of them
    fn heal_party_near(&mut self, index: usize, points: u32) {
        let own = &self.units[index];
        let skill = own.spirit.as_ref().map_or(NO_SKILL, |it| it.skill);
        let is_hurt = |unit: &Unit| {
            is_member(unit)
                && unit.is_up()
                && !unit.is_against(own)
                && unit.health < unit.most_health()
                && unit.distance_to(own) <= range::exact::EARSHOT
        };
        let hurt: Vec<_> = (0..self.units.len())
            .filter(|&it| is_hurt(&self.units[it]))
            .collect();
        for one in hurt {
            if !self.units[index].is_up() {
                return;
            }
            self.heal(one, index, points as f32, skill);
            self.spirit_pays(index, skill, points);
        }
    }

    // https://wiki.guildwars.com/wiki/Agony: all foes in earshot, and it pays for each of them
    fn hurt_foes_near(&mut self, index: usize, points: u32) {
        let own = &self.units[index];
        let skill = own.spirit.as_ref().map_or(NO_SKILL, |it| it.skill);
        let by = By {
            index,
            cause: (skill, SkillKind::Other),
            holder: None,
        };
        let near = To::FoesNear {
            range: range::exact::EARSHOT,
            most: None,
        };
        for foe in self.those(by, None, own.agent.position, near) {
            if !self.units[index].is_up() {
                return;
            }
            self.perform_one(by, foe, &Does::LoseHealth(points), &mut Done::default());
            self.spirit_pays(index, skill, points);
        }
    }

    /// A spirit loses health for what it has just done. The game tells that like a hit of its master.
    fn spirit_pays(&mut self, index: usize, skill: gw_core::SkillId, points: u32) {
        let spirit = &mut self.units[index];
        spirit.hurt_at = Some(self.now);
        let master = spirit.spirit.as_ref().map_or(spirit.id(), |it| it.master);
        let told = Told::Hit {
            target: spirit.id(),
            by: master,
            part: -(points as f32) / spirit.most_health(),
        };
        self.tells(FightMessage::ARMOR_IGNORING, told);
        let master = self.find(master).unwrap_or(index);
        self.because_of(skill, |world| {
            world.log_hurt(index, master, points as f32, false);
        });
        self.lose(index, points as f32);
    }

    /// What a spirit has shot arrives, at somebody who is still alive.
    pub(super) fn spirit_hits(&mut self, index: usize, target: usize) {
        let Some(state) = &self.units[index].spirit else {
            return;
        };
        let (attacks, heals) = (state.is.attacks.clone(), state.is.heals_master);
        let (master, skill) = (state.master, state.skill);
        // It goes on all the same. Of 1,989 such attacks in recordings only 243 hit, and 3,838 of 4,379 with a clear view
        if self.is_blocked(target, false) {
            self.react(target, index, When::Blocks);
            return;
        }
        let by = By {
            index,
            cause: (skill, SkillKind::Attack),
            holder: None,
        };
        // https://wiki.guildwars.com/wiki/Turtle_Shell: the only thing for which it matters
        let has_shell = |unit: &Unit| unit.fighter.as_ref().is_some_and(|it| it.shell > 0);
        self.units[index].strikes_critically =
            has_shell(&self.units[target]) && self.comes_true(CRITICALS_OF_SPIRITS);
        let at = self.units[target].agent.position;
        for does in attacks {
            let deed = Deed::new(does, To::Target);
            self.perform_all(by, Some(target), at, &[deed]);
        }
        self.units[index].strikes_critically = false;
        // https://wiki.guildwars.com/wiki/Vampirism: always the same, and as stolen health, not as healing
        if let Some(master) = self.find(master).filter(|_| heals > 0) {
            let skill = self.units[index].spirit.as_ref().map(|it| it.skill);
            self.gain_health(master, master, heals as f32, skill.unwrap_or(NO_SKILL));
        }
        self.react(index, target, When::Hits);
        if self.units[target].is_up() {
            self.react(target, target, When::StruckBySpirit);
            self.react(target, index, When::HitBySpirit);
        }
    }

    /// A foe in range that is fighting. Spirits of foes take whomever foes would.
    fn spirits_target(&mut self, index: usize) -> Option<usize> {
        if self.units[index].is_hostile() {
            return self.whom_foes_attack(index, SPIRITS_SHOOT);
        }
        let own = &self.units[index];
        let most = self.flies_at_most(index, SPIRITS_SHOOT);
        let can = |it: usize, unit: &Unit| {
            unit.can_be_hurt()
                && unit.is_fought()
                && unit.distance_to(own) <= most
                && unit.distance_to(own) <= self.flies_to(index, it, SPIRITS_SHOOT)
        };
        let near = self.units.near(own.agent.position, most);
        let able = near.filter(|(it, unit)| can(*it, unit));
        let able: Vec<_> = able.map(|(it, _)| it).collect();
        let ids: Vec<_> = able.iter().map(|&it| self.units[it].id()).collect();
        self.whom_summons_attack(index, &able, |unit| ids.contains(&unit.id()))
    }

    /// Health and energy of somebody who fights by the rules, for the time between two thoughts.
    pub(super) fn recover_by_rules(&mut self, index: usize, calm: Duration) {
        let now = self.now;
        let seconds = THINK.as_secs_f32();
        let kept = self.upkeep_of(index);
        let from_others = self.pips_from_others(index);
        let unit = self.units.recovers(index);
        let Some(fighter) = &unit.fighter else {
            return;
        };
        let given = match unit.has_arrows_on() {
            true => unit.arrows_given(),
            false => Arrows::default(),
        };
        let own_energy = given.of_form.unwrap_or(fighter.energy_pips);
        let own_pips = fighter.health_pips;
        // https://wiki.guildwars.com/wiki/Energy: not more than 10 arrows either way
        let energy = own_energy + given.energy - kept as f32;
        let without_limit = energy;
        let energy = energy.clamp(-MOST_PIPS, MOST_PIPS);
        // Losing health counts as being hurt
        // One arrow more every 20 seconds. https://wiki.guildwars.com/wiki/Minion
        let raised = unit.minion.as_ref().filter(|it| !it.is_pet);
        let ages = raised.map_or(0.0, |it| {
            1.0 + ((now - it.born).as_secs_f32() / 20.0).floor()
        });
        let pips = own_pips + given.health + from_others - ages;
        if pips < 0.0 {
            (unit.hurt_at, unit.stirred_at) = (Some(now), Some(now));
        }
        let is_raised = raised.is_some();
        // Another arrow every 2 seconds without being hurt or fighting, up to 7: https://wiki.guildwars.com/wiki/Health_regeneration.
        // Recorded spirits have it too: 1,227 of 1,228 times they had arrows it was more than 4 s after an attack
        let rested = unit.stirred_at.map_or(ms(60_000), |at| now - at);
        // https://wiki.guildwars.com/wiki/Health#Natural_regeneration: "If a character is at less than full health"
        let is_hurt = unit.health < unit.most_health();
        let rest = if rested >= calm && !is_raised && is_hurt {
            (1.0 + (rested - calm).as_secs_f32() / 2.0).floor().min(7.0)
        } else {
            0.0
        };
        let has_calmed = unit.raged_at.is_none_or(|at| now - at >= LOSES_ADRENALINE);
        if has_calmed && unit.skills.iter().any(|slot| slot.adrenaline > 0) {
            unit.skills.iter_mut().for_each(|slot| slot.adrenaline = 0);
        }
        let pips = (pips + rest).clamp(-MOST_PIPS, MOST_PIPS);
        unit.arrows = (pips, energy);
        let lost = (-2.0 * pips * seconds).min(unit.health);
        let before = (unit.health, unit.energy);
        unit.health = unit.most_health().min(unit.health + 2.0 * pips * seconds);
        let more = energy / 3.0 * seconds;
        let is_empty = kept > 0 && unit.energy + more <= 0.0;
        unit.change_energy(more);
        let got = (unit.health - before.0, unit.energy - before.1);
        let is_drained = unit.energy <= 0.0 && unit.max_energy > 0;
        let has_any = !unit.staying.is_empty();
        let is_dead = unit.health <= 0.0 && pips < 0.0;
        self.units.has_recovered(index);
        if lost > 0.0 {
            self.note_arrows(index, lost);
        }
        self.note_what_arrows_gave(index, got, (own_pips + from_others + rest, own_energy));
        if is_dead && !self.stays_alive(index) {
            self.fell(index);
        }
        if has_any && is_drained && self.units[index].is_up() {
            self.react(index, index, When::Drained);
        }
        // https://wiki.guildwars.com/wiki/Upkeep: without energy until nothing is lost any more, and never more than 10 arrows
        let least = if is_empty { 0.0 } else { -MOST_PIPS };
        if kept > 0 && without_limit < least {
            self.give_up_upkeep(index, least - without_limit);
        }
    }

    /// Arrows of health that it gets from what it has put on others.
    fn pips_from_others(&self, index: usize) -> f32 {
        let unit = &self.units[index];
        if !unit.has_to_keep_up() {
            return 0.0;
        }
        let pips = |stay: &Stay| {
            let given = stay.gives.iter().map(|gives| match gives {
                Gives::MakerPips(pips) => *pips,
                _ => 0.0,
            });
            given.sum::<f32>()
        };
        let gives = |deed: &Deed| matches!(&deed.what, Does::Leaves(stay) if pips(stay) != 0.0);
        let mut skills = unit.skills.iter();
        if !skills.any(|slot| slot.skill.deeds.iter().any(gives)) {
            return 0.0;
        }
        let me = unit.id();
        let held = self.units.with(Mark::KeptUp);
        let staying = held.flat_map(|(_, unit)| &unit.staying);
        let of_it = staying.filter(|it| it.by == me);
        of_it.map(|it| pips(&it.stay)).sum()
    }

    /// Whoever has made these hexes is dead, and some of them end with it.
    pub(super) fn end_hexes_of(&mut self, maker: usize) {
        let (me, now) = (self.units[maker].id(), self.now);
        let ends = |it: &Staying| {
            let mut names = END_WITH_MAKER.iter();
            it.by == me && it.kind == SkillKind::Hex && names.any(|name| is_named(it.skill, name))
        };
        for index in 0..self.units.len() {
            if self.units[index].staying.iter().any(ends) {
                let staying = self.units[index].staying.iter_mut();
                staying
                    .filter(|it| ends(it))
                    .for_each(|hex| hex.until = now);
            }
        }
    }

    /// Ends enchantments that it keeps up, the newest first, until that saves so many pips.
    fn give_up_upkeep(&mut self, index: usize, pips: f32) {
        let me = self.units[index].id();
        let times = match self.units[index]
            .all_given()
            .any(|it| it == Gives::DoubleUpkeep)
        {
            true => 2.0,
            false => 1.0,
        };
        let now = self.now;
        let units = self.units.iter().enumerate();
        let staying = units.flat_map(|(on, unit)| {
            let staying = unit.staying.iter().enumerate();
            staying.map(move |(place, it)| (on, place, it))
        });
        let kept = staying.filter(|(.., it)| it.by == me && it.stay.upkeep > 0);
        let mut kept: Vec<_> = kept
            .map(|(on, place, it)| (it.since, on, place, it.stay.upkeep))
            .collect();
        kept.sort_by_key(|(since, ..)| std::cmp::Reverse(*since));
        let mut saved = 0.0;
        for (_, on, place, upkeep) in kept {
            if saved >= pips {
                break;
            }
            saved += times * upkeep as f32;
            self.units[on].staying[place].until = now;
        }
    }

    /// Pips of energy for all enchantments that this one keeps up.
    // https://wiki.guildwars.com/wiki/Upkeep
    fn upkeep_of(&self, index: usize) -> u32 {
        let unit = &self.units[index];
        if !unit.has_to_keep_up() {
            return 0;
        }
        let keeps = |deed: &Deed| matches!(&deed.what, Does::Leaves(stay) if stay.upkeep > 0);
        let mut skills = unit.skills.iter();
        if !skills.any(|slot| slot.skill.deeds.iter().any(keeps)) {
            return 0;
        }
        let me = unit.id();
        let held = self.units.with(Mark::KeptUp);
        let staying = held.flat_map(|(_, unit)| &unit.staying);
        let pips: u32 = staying
            .filter(|it| it.by == me)
            .map(|it| it.stay.upkeep)
            .sum();
        match unit.all_given().any(|it| it == Gives::DoubleUpkeep) {
            true => 2 * pips,
            false => pips,
        }
    }

    /// What works each second does so counted from its own begin, also for the last time when it ends.
    // Recorded: the hits of Double Dragon came 1, 2, 3, 4, 5 and 6 s after it was cast
    pub(super) fn work_each_second(&mut self) {
        let now = self.now;
        let end = self.units.len();
        let mut from = 0;
        while let Some(index) = self.units.next(Due::Work, from, end, now) {
            from = index + 1;
            let brief = self.units.brief(index);
            if brief.works_at > now {
                continue;
            }
            let unit = &self.units[index];
            let working = || unit.staying.iter().filter(|it| it.stay.works_each_second());
            if !working().any(|it| full_seconds(it, now).is_some()) {
                let next = working().map(|it| next_second(it, now)).min();
                self.units.works_again(index, next.unwrap_or(Duration::MAX));
                continue;
            }
            self.feel_each_second(index);
            self.react_to(index, index, |it, on| match (on, full_seconds(it, now)) {
                (When::EachSecond, Some(_)) => true,
                (When::Every(each), Some(second)) => second.is_multiple_of(each.max(1).into()),
                _ => false,
            });
        }
    }

    /// Takes away what has ended, and does what happens then.
    pub(super) fn end_staying(&mut self) {
        let now = self.now;
        let end = self.units.len();
        let mut from = 0;
        while let Some(index) = self.units.next(Due::End, from, end, now) {
            from = index + 1;
            if self.units.brief(index).ends_at > now {
                continue;
            }
            for place in 0..self.units[index].staying.len() {
                let unit = &self.units[index];
                let staying = &unit.staying[place];
                let begins_anew = staying.until <= now
                    && staying.stay.again_if.is_some_and(|it| self.holds(unit, it));
                if begins_anew {
                    let staying = &mut self.units[index].staying[place];
                    staying.until = now + staying.stay.lasts;
                }
            }
            for place in (0..self.units[index].staying.len()).rev() {
                let unit = &self.units[index];
                let needs = unit.staying.get(place).and_then(|it| it.stay.only_while);
                if needs.is_some_and(|it| !self.holds(unit, it)) {
                    self.take_off(index, place);
                }
            }
            if self.units[index].staying.iter().any(|it| it.until <= now) {
                let staying = &mut self.units[index].staying;
                let ended: Vec<_> = staying.extract_if(.., |it| it.until <= now).collect();
                for staying in ended {
                    self.end_of(index, &staying, false);
                }
            }
            if !self.units[index].shows_staying() {
                self.units[index].show_staying();
            }
            self.units.has_kept(index);
        }
    }
}

/// So many seconds are over at this moment since it began. `None` between two of them.
pub(super) fn full_seconds(staying: &Staying, now: Duration) -> Option<u64> {
    let on = now.saturating_sub(staying.since);
    let before = on.saturating_sub(TICK);
    (on.as_secs() > before.as_secs()).then_some(on.as_secs())
}

/// When the next one is over.
fn next_second(staying: &Staying, now: Duration) -> Duration {
    let on = now.saturating_sub(staying.since);
    staying.since + Duration::from_secs(on.as_secs() + 1)
}

/// Whether a skill is one of those that something is about.
/// The weapons for fighting hand to hand, of the bits that the numbers of the game have for the weapon of a skill: "melee attack"
/// skills have all of these, and those of axes, daggers, hammers, scythes and swords one each. Bows and spears have others.
const MELEE_WEAPONS: u32 = 185;

pub(super) fn is_one_of(which: Which, skill: &SimSkill, this: gw_core::SkillId) -> bool {
    let is_elemental = ELEMENTS.contains(&skill.attribute);
    match which {
        Which::All => true,
        Which::Spells => skill.kind.is_spell(),
        Which::Kind(kind) => skill.kind == kind,
        Which::NotKind(kind) => skill.kind != kind,
        Which::Of(attribute) => skill.attribute == attribute,
        Which::NotAdrenal => skill.data.adrenaline == 0,
        Which::Adrenal => skill.data.adrenaline > 0,
        Which::SpellsOf(attribute) => skill.attribute == attribute && skill.kind.is_spell(),
        Which::Elemental => is_elemental,
        Which::ElementalSpells => is_elemental && skill.kind.is_spell(),
        Which::Elite => skill.is_elite,
        Which::This => skill.data.id == this,
        Which::AllButThis => skill.data.id != this,
        Which::OthersOf(kind) => skill.kind == kind && skill.data.id != this,
        Which::MeleeAttacks => {
            // Those of creatures often have none there
            let weapon = skill.data.weapon;
            skill.kind == SkillKind::Attack && (weapon == 0 || weapon & MELEE_WEAPONS != 0)
        }
        Which::OfProfession(profession) => skill.data.profession == Some(profession),
        Which::NotOfProfession(profession) => skill.data.profession != Some(profession),
        Which::NoHexOf(profession) => {
            skill.data.profession == Some(profession) && skill.kind != SkillKind::Hex
        }
        Which::AttacksNotOf(attribute) => {
            skill.kind == SkillKind::Attack && skill.attribute != attribute
        }
        Which::SpellsOfEither(one, other) => {
            [one, other].contains(&skill.attribute) && skill.kind.is_spell()
        }
        Which::KindOf(kind, profession) => {
            skill.kind == kind && skill.data.profession == Some(profession)
        }
        Which::KindOfAttribute(kind, attribute) => {
            skill.kind == kind && skill.attribute == attribute
        }
        Which::HexesOfElements => is_elemental && skill.kind == SkillKind::Hex,
        Which::Revives => {
            let revives = |deed: &Deed| matches!(deed.what, Does::Revive { .. });
            skill.deeds.iter().any(revives)
        }
        Which::Named(name) => is_named(skill.data.id, name),
        Which::NotNamed(name) => !is_named(skill.data.id, name),
        Which::Combo(place) => skill.data.combo == place as _,
        Which::SpellsNotOf(attribute) => skill.kind.is_spell() && skill.attribute != attribute,
        Which::HalfRange => skill.kind.is_spell() && skill.range <= range::exact::SPELL / 2.0,
        Which::Interrupted | Which::LastUsed | Which::Stopped | Which::LikeInterrupted => false,
    }
}

pub(super) fn is_named(skill: gw_core::SkillId, name: &str) -> bool {
    skills::numbers(skill).is_some_and(|it| it.name == name)
}

/// The same for something that a skill has left on somebody, as far as its kind and its number tell.
fn is_left_by(which: Which, kind: SkillKind, id: gw_core::SkillId) -> bool {
    let of = skills::numbers(id);
    match which {
        Which::Kind(it) => it == kind,
        Which::KindOf(it, profession) => {
            it == kind && of.is_some_and(|it| it.profession == Some(profession))
        }
        Which::KindOfAttribute(it, attribute) => {
            it == kind && of.is_some_and(|it| it.attribute == attribute)
        }
        _ => false,
    }
}

/// How long something stays if so many percent more and less apply to it, each in whole seconds.
fn changed_time(time: Duration, changes: &[i32], kind: SkillKind) -> Duration {
    let is_enchantment = kind == SkillKind::Enchantment;
    let mut now = time;
    for &percent in changes {
        // https://wiki.guildwars.com/wiki/Rune: each part is taken from the whole time, two times 20% of 8 s leave 4 s. Of enchantments
        // one after the other is taken from what is there: https://wiki.guildwars.com/wiki/Of_Enchanting. So it is with shouts, of which the
        // wiki says nothing: with 40% and 50% more, recorded ones of 10, 13 and 17 s lasted 21, 27 and 36 s
        let of = match is_enchantment || kind.is_heard() {
            true => now,
            false => time,
        };
        let part = percent.unsigned_abs();
        now = match percent {
            0.. => now + whole_seconds_of(of, part),
            // https://wiki.guildwars.com/wiki/Tranquility: "Enchantment durations are rounded down"
            _ if is_enchantment => {
                let left = of * 100_u32.saturating_sub(part) / 100;
                Duration::from_secs(left.as_secs())
            }
            // https://wiki.guildwars.com/wiki/Soul_Ignition: only more than 50% less leave nothing of 1 s
            _ => {
                let less = (of.as_millis() * u128::from(part) + 49_999) / 100_000;
                now.saturating_sub(Duration::from_secs(less as u64))
            }
        };
    }
    now
}

/// Whether somebody stands in the way of what flies from one point to the other. How close that has to be is made up.
fn is_between(at: Position, from: Position, to: Position) -> bool {
    const IN_THE_WAY: f32 = 80.0;
    let (x, y) = (to.x - from.x, to.y - from.y);
    let long = (x * x + y * y).max(1.0);
    let part = (((at.x - from.x) * x + (at.y - from.y) * y) / long).clamp(0.0, 1.0);
    let nearest = Position::new(from.x + x * part, from.y + y * part);
    nearest.distance_to(at) <= IN_THE_WAY
}

/// Of a skill that makes a spirit: only those of rangers are nature rituals.
pub(super) fn is_nature_ritual(skill: gw_core::SkillId) -> bool {
    is_of_profession(skill, gw_core::Profession::Ranger)
}

fn is_of_profession(skill: gw_core::SkillId, profession: gw_core::Profession) -> bool {
    skills::numbers(skill).is_some_and(|it| it.profession == Some(profession))
}

/// What somebody always has, such as by consumables, and what its skills give have one limit together. Only what is beyond the limit by
/// itself, such as a boss, is not held back by it.
// https://wiki.guildwars.com/wiki/Effect_stacking
fn together(always: f32, by_skills: f32, limit: f32) -> f32 {
    let both = always * by_skills;
    if always < limit {
        both
    } else {
        both.max(limit.min(by_skills))
    }
}

/// What changes a recharge time also rounds it to whole seconds. Recorded foes in hard mode used Orison of Healing again after 1 s
/// instead of 1.34, Mind Burn after 3 instead of 3.35 and Unnatural Signet after 7 instead of 6.7.
// https://wiki.guildwars.com/wiki/Recharge_time
fn recharge_in_part(usual: Duration, part: f32) -> Duration {
    match part == 1.0 {
        true => usual,
        false => Duration::from_secs(usual.mul_f32(part).as_secs_f32().round() as u64),
    }
}

fn is_element(kind: DamageKind) -> bool {
    DamageKind::ELEMENTS.contains(&kind)
}

/// Of the party, a foe or called by an item, but nothing that a skill has made.
fn is_member(unit: &Unit) -> bool {
    unit.is_somebody() && unit.spirit.is_none()
}

/// All of them together, but not further from 1 than the limit. Only a single one can go beyond it.
fn within(limit: f32, all: &[f32]) -> f32 {
    let product: f32 = all.iter().product();
    if limit < 1.0 {
        all.iter().copied().fold(product.max(limit), f32::min)
    } else {
        all.iter().copied().fold(product.min(limit), f32::max)
    }
}

/// Arrows of health and energy that somebody has because of what stays on it.
#[derive(Default)]
struct Arrows {
    health: f32,
    energy: f32,
    /// Those of energy that it has by itself in its form, instead of its usual ones.
    of_form: Option<f32>,
}

impl Unit {
    pub fn is_pet_of(&self, master: AgentId) -> bool {
        let state = self.minion.as_ref();
        state.is_some_and(|it| it.is_pet && it.master == master)
    }

    /// Whom the party and its summons fight against: foes that have noticed them, and what foes have made.
    pub fn is_fought(&self) -> bool {
        self.fights_party() || self.is_made_by_foe()
    }

    /// Whom heroes choose by themselves: of those they fight against, somebody that has fought already or was hurt. In recordings of twenty
    /// maps, with the foe of the player dead, 1,250 of their attacks and skills went to such foes and 4 to others, also while both were
    /// near them: 87 of 278 against 4 of 129. The wiki only tells of the target of the player:
    /// <https://wiki.guildwars.com/wiki/Hero_behavior>
    pub fn has_joined_fight(&self) -> bool {
        self.is_made_by_foe()
            || self.is_fought()
                // Those without rules for fighting note neither
                && (self.fighter.is_none() || self.fought_at.is_some() || self.hurt_at.is_some())
    }

    /// A spirit or minion of a foe, and alive. Spirits are attacked as any foe: https://wiki.guildwars.com/wiki/Spirit
    pub fn is_made_by_foe(&self) -> bool {
        self.is_minion_of_foe() || self.spirit.is_some() && self.is_hostile() && self.is_up()
    }

    /// And alive.
    pub fn is_minion_of_foe(&self) -> bool {
        self.minion.is_some() && self.is_hostile() && self.is_up()
    }

    /// Of the party, a foe, a spirit or a minion, and alive.
    pub fn can_be_hurt(&self) -> bool {
        let others = self.spirit.is_some() || self.minion.is_some();
        self.is_up() && (self.is_somebody() || others)
    }

    fn is_character_of(&self, profession: gw_core::Profession) -> bool {
        (self.is_party() || self.is_companion())
            && [self.agent.primary, self.agent.secondary].contains(&Some(profession))
    }

    pub(super) fn is_enchanted(&self) -> bool {
        let mut staying = self.staying.iter();
        staying.any(|it| it.kind == SkillKind::Enchantment)
    }

    pub fn level(&self) -> u32 {
        let own = u32::from(self.agent.level);
        self.fighter.as_ref().map_or(own, |fighter| fighter.level)
    }

    pub fn has(&self, condition: Condition) -> bool {
        let mut staying = self.staying.iter();
        staying.any(|it| it.stay.condition == Some(condition))
    }

    pub(super) fn all_given(&self) -> impl Iterator<Item = Gives> + '_ {
        self.staying.iter().flat_map(|it| self.given_by(it))
    }

    /// Arrows of health and energy of everything that it has on.
    fn arrows_given(&self) -> Arrows {
        let is_bad = |it: &&Staying| it.kind == SkillKind::Hex || it.stay.condition.is_some();
        let suffers = self.staying.iter().filter(is_bad).count() as f32;
        let mut all = Arrows::default();
        for gives in self.all_given() {
            match gives {
                Gives::FormEnergy { pips, .. } => all.of_form = all.of_form.or(pips),
                Gives::HealthPips(pips) => all.health += pips,
                Gives::EnergyPips(pips) => all.energy += pips,
                Gives::PipsForSuffering { health, energy } => {
                    all.health += health * suffers;
                    all.energy += energy * suffers;
                }
                _ => {}
            }
        }
        let conditions = self.staying.iter().filter_map(|it| it.stay.condition);
        conditions.for_each(|it| all.health += it.pips());
        all
    }

    /// What one of the things that it has on gives at the moment.
    pub(super) fn given_by<'a>(&'a self, it: &'a Staying) -> impl Iterator<Item = Gives> + 'a {
        let more = it.stay.gives_while.iter();
        let more = more.filter(|(when, _)| self.is_so(*when));
        let always = it.stay.gives.iter().copied();
        always.chain(more.map(|(_, gives)| *gives))
    }

    /// Only what somebody can tell without looking at others. All else is not so.
    fn is_so(&self, when: While) -> bool {
        let has = |kind| self.staying.iter().filter(|it| it.kind == kind).count();
        match when {
            While::Always => true,
            While::Enchanted(count) => has(SkillKind::Enchantment) >= count,
            While::NotEnchanted => !self.is_enchanted(),
            While::Hexed => has(SkillKind::Hex) > 0,
            While::Suffering => self.staying.iter().any(|it| it.stay.condition.is_some()),
            While::Has(kind) => has(kind) > 0,
            While::HasHeard => has(SkillKind::Shout) + has(SkillKind::Echo) > 0,
            While::Without(kind) => has(kind) == 0,
            While::Attacking => matches!(self.doing, Doing::Attack(_)) || self.uses_attack_skill(),
            While::UsingSkill => self.cast.is_some(),
            While::Moving => self.is_moving(),
            While::Standing => !self.is_moving(),
            While::Overcast => self.overcast > 0.0,
            While::NotOvercast => self.overcast <= 0.0,
            While::HexedOrSuffering => self.is_so(While::Hexed) || self.is_so(While::Suffering),
            While::HealthAbove(percent) => self.health_part() * 100.0 > percent as f32,
            While::HealthBelow(percent) => self.health_part() * 100.0 < percent as f32,
            While::Suffers(condition) => self.has(condition),
            While::NeitherHexedNorEnchanted => !self.is_so(While::Hexed) && !self.is_enchanted(),
            While::EnergyBelow(points) => self.energy < points as f32,
            While::Hexes(count) => has(SkillKind::Hex) >= count,
            While::HexesBelow(count) => has(SkillKind::Hex) < count,
            While::Never
            | While::Down
            | While::Drunk
            | While::Sober
            | While::HasKilled(_)
            | While::MinionsBelow(_)
            | While::Spirits(_)
            | While::Minions(_)
            | While::Pet
            | While::Recharging(_) => false,
        }
    }

    /// Points that it takes less from this hit because of hits before. Counts this one too.
    fn wears_off(&mut self) -> i32 {
        let mut less = 0;
        for staying in &mut self.staying {
            for gives in &staying.stay.gives {
                if let Gives::LessEachTime(points) = gives {
                    staying.used += 1;
                    less += points * staying.used;
                }
            }
        }
        less as i32
    }

    pub(super) fn has_hex_of(&self, attribute: &str) -> bool {
        let mut hexes = self
            .staying
            .iter()
            .filter(|it| it.kind == SkillKind::Hex && it.stay.condition.is_none());
        hexes.any(|it| skills::numbers(it.skill).is_some_and(|it| it.attribute == attribute))
    }

    /// The kind of the skill that it uses now.
    fn used_kind(&self) -> Option<SkillKind> {
        Some(self.skills.get(self.cast?.slot)?.skill.kind)
    }

    pub fn is_immune(&self, to: Immune) -> bool {
        self.all_given().any(|gives| gives == Gives::Immune(to))
    }

    /// Has a skill that brings the dead back, also if it cannot use it right now.
    pub fn can_revive(&self) -> bool {
        self.skills.iter().any(|slot| {
            let mut deeds = slot.skill.deeds.iter();
            slot.skill.effect == Effect::Revive
                || deeds.any(|deed| {
                    matches!(
                        deed.what,
                        Does::Revive { .. } | Does::ReviveByAllies { .. } | Does::ReviveWith { .. }
                    )
                })
        })
    }

    /// It could use the skill, but only does so at another moment.
    pub fn waits_with(&self, skill: &SimSkill) -> bool {
        let has_on = |id: &gw_core::SkillId| self.staying.iter().any(|it| it.skill == *id);
        !skill.at_health.contains(&self.health_part()) || skill.not_during.iter().any(has_on)
    }

    /// Something keeps it from using such skills.
    pub fn cannot_use(&self, skill: &SimSkill) -> bool {
        self.all_given().any(|gives| match gives {
            Gives::Cannot(which) => is_one_of(which, skill, gw_core::SkillId(0)),
            Gives::NoAttacks => skill.kind == SkillKind::Attack,
            _ => false,
        }) || skill.kind == SkillKind::Attack && (self.cannot_attack() || self.holds_another(skill))
    }

    /// The attack skill is for another kind of weapon than the one in its hands.
    pub(super) fn holds_another(&self, skill: &SimSkill) -> bool {
        let holds = self.fighter.as_ref().and_then(|it| it.holds);
        let needs = skill.data.weapon;
        holds.is_some_and(|it| needs != 0 && needs & it == 0)
    }

    /// The part of the usual adrenaline that it gets.
    /// What adrenaline is multiplied with. Most skills that give more of it only count for what an attack gives.
    // https://wiki.guildwars.com/wiki/Adrenaline#Multipliers
    pub fn part_of_adrenaline(&self, of_attack: bool) -> f32 {
        const OF_ALL: [&str; 2] = ["\"For Great Justice!\"", "Focused Anger"];
        let counts = |skill| of_attack || OF_ALL.iter().any(|name| is_named(skill, name));
        let all = self.factors_by(|skill, gives| match gives {
            Gives::MoreAdrenaline(percent) if percent < 0 || counts(skill) => Some(percent),
            _ => None,
        });
        let (less, more): (Vec<f32>, Vec<f32>) = all.into_iter().partition(|part| *part < 1.0);
        within(ADRENALINE.0, &less) * within(ADRENALINE.1, &more)
    }

    /// Percent that something stays longer because of what the one who makes it has on, or because of what the one who gets it has.
    fn longer(
        &self,
        condition: Option<Condition>,
        kind: SkillKind,
        makes: bool,
    ) -> impl Iterator<Item = i32> {
        self.all_given()
            .filter_map(move |gives| match (gives, condition, kind) {
                (Gives::ConditionsLonger(percent), Some(_), _)
                | (Gives::HexesLonger(percent), None, SkillKind::Hex)
                | (Gives::EnchantmentsLonger(percent), None, SkillKind::Enchantment)
                    if makes == (percent > 0) =>
                {
                    Some(percent)
                }
                _ => None,
            })
    }

    fn sum(&self, which: impl Fn(Gives) -> Option<i32>) -> i32 {
        self.all_given().filter_map(which).sum()
    }

    /// What each skill does by itself, as something to multiply with, from percent more or less. The same skill counts once, with
    /// what does most.
    // https://wiki.guildwars.com/wiki/Effect_stacking#Non-additive_stacking
    fn factors(&self, which: impl Fn(Gives) -> Option<i32>) -> Vec<f32> {
        self.factors_by(|_, gives| which(gives))
    }

    fn factors_by(&self, which: impl Fn(gw_core::SkillId, Gives) -> Option<i32>) -> Vec<f32> {
        let mut found: Vec<(gw_core::SkillId, i32)> = Vec::new();
        for it in &self.staying {
            let more = it.stay.gives_while.iter();
            let more = more.filter(|(when, _)| self.is_so(*when)).map(|(_, it)| it);
            let all = it.stay.gives.iter().chain(more);
            for percent in all.filter_map(|gives| which(it.skill, *gives)) {
                match found.iter_mut().find(|(skill, _)| *skill == it.skill) {
                    Some((_, most)) if most.abs() < percent.abs() => *most = percent,
                    Some(_) => {}
                    None => found.push((it.skill, percent)),
                }
            }
        }
        let factor = |(_, percent): (_, i32)| (100 + percent).max(0) as f32 / 100.0;
        found.into_iter().map(factor).collect()
    }

    fn times(&self, which: impl Fn(Gives) -> Option<i32>) -> f32 {
        self.factors(which).into_iter().product()
    }

    /// Several skills together do not get beyond the limit, but one by itself can.
    fn times_up_to(&self, limit: f32, which: impl Fn(Gives) -> Option<i32>) -> f32 {
        within(limit, &self.factors(which))
    }

    /// That at least one of some chances in percent comes true, as a part of 1.
    fn chance(&self, own: u32, which: impl Fn(Gives) -> Option<u32>) -> f32 {
        let none = self.times(|gives| which(gives).map(|percent| -(percent as i32)));
        1.0 - none * (1.0 - own.min(100) as f32 / 100.0)
    }

    fn most(&self, which: impl Fn(Gives) -> Option<u32>) -> u32 {
        self.all_given().filter_map(which).max().unwrap_or(0)
    }

    /// A deep wound takes the health at once that it takes from the most, and gives it back at its end. Recorded: 475 became 335 of
    /// 400 with a hit of 40.
    fn change_wound(&mut self) {
        if let Some(takes) = self.wound_now() {
            // This can leave less than nothing, and it still lives
            self.health += self.wound - takes;
            self.wound = takes;
        }
    }

    /// What a deep wound takes, if that is not what it has taken.
    fn wound_now(&self) -> Option<f32> {
        let takes = self.max_health as f32 - self.most_health();
        (takes != self.wound).then_some(takes)
    }

    // https://wiki.guildwars.com/wiki/Deep_Wound: 20% less, at most 100
    pub fn most_health(&self) -> f32 {
        let most = self.max_health as f32;
        if self.has(Condition::DeepWound) {
            most - (most * 0.2).min(100.0)
        } else {
            most
        }
    }

    fn part_of_damage(&self) -> f32 {
        self.times(|gives| match gives {
            Gives::LessDamage(percent) => Some(-(percent as i32)),
            _ => None,
        })
    }

    fn part_of_damage_of(&self, kind: Option<DamageKind>) -> f32 {
        let of_kind = self.times(|gives| match gives {
            Gives::LessDamageOf(of, percent) if Some(of) == kind => Some(-(percent as i32)),
            _ => None,
        });
        let more = self.times(|gives| match gives {
            Gives::MoreDamage(percent) => Some(percent as i32),
            _ => None,
        });
        self.part_of_damage() * of_kind * more
    }

    /// The ashes of an item spell, which take the place of its weapon.
    // https://wiki.guildwars.com/wiki/Item_spell: it "creates a bundle [...] that is held in the caster's hands"
    pub fn holds_item(&self) -> bool {
        self.staying.iter().any(|it| it.kind == SkillKind::Item)
    }

    /// The party keeps the ashes in its hands and does not attack. In recordings a necromancer began 153 attacks with a weapon in its
    /// hand, and none in 397 minutes with Protective Was Kaolai. Foes drop them instead, see [`World::drop_item`].
    pub fn cannot_attack(&self) -> bool {
        self.is_party() && self.holds_item() || self.only_runs()
    }

    pub fn is_moving(&self) -> bool {
        self.agent.velocity != (0.0, 0.0)
    }

    /// It moves, and the other one is behind it.
    fn moves_away_from(&self, other: &Unit) -> bool {
        let (own, theirs) = (self.agent.position, other.agent.position);
        let (_, (x, y)) = self.heading();
        x * (theirs.x - own.x) + y * (theirs.y - own.y) < 0.0
    }

    /// `more` is what its insignias and attributes add now.
    pub(super) fn armor(&self, kind: DamageKind, more: AddedArmor) -> i32 {
        let in_form = self.all_given().find_map(|gives| match gives {
            Gives::InForm { armor, .. } => armor,
            _ => None,
        });
        let own = match &self.fighter {
            _ if let Some(armor) = in_form => armor,
            Some(fighter) => self
                .unmet()
                .fold(fighter.armor_of(kind), |armor, it| match it {
                    Unmet::LessArmor(points) => armor - points as i32,
                    _ => armor,
                }),
            None => 3 * self.level() as i32,
        };
        let given = |gives| match gives {
            Gives::Armor(points) => Some(points),
            Gives::ArmorStanding(points) if !self.is_moving() => Some(points),
            Gives::ArmorAgainst(of, points) if of.covers(kind) => Some(points),
            Gives::ArmorAgainstElements(points) if is_element(kind) => Some(points),
            _ => None,
        };
        // https://wiki.guildwars.com/wiki/Armor_calculation: one skill can give more than all together, and what takes armor away can
        // leave no less than 60 or the core
        let core = own + more.core;
        let most = self.all_given().filter_map(given).fold(more.most, i32::max);
        let lent = self.fighter.as_ref().map_or(0, |it| it.lent_armor);
        let cracked = if self.has(Condition::CrackedArmor) {
            CRACKED
        } else {
            0
        };
        let bonus = lent + more.bonus + self.sum(given) - cracked;
        if bonus < 0 {
            (core + bonus).max(core.min(LEAST_BY_LESS_ARMOR))
        } else {
            core + bonus.min(most.max(MOST_BONUS_ARMOR))
        }
    }

    /// How long the attack takes that begins now, and the skill if it is not one with the weapon alone.
    fn next_attack(&mut self) -> (Duration, Option<gw_core::SkillId>) {
        let (time, fighter) = (self.attack_time(), self.fighter.as_ref());
        let Some((slow, usual)) = fighter.and_then(|it| Some((it.slow_attack?, it.attack_time)))
        else {
            return (time, None);
        };
        self.attacks_begun += 1;
        if self.attacks_begun <= slow.after {
            return (time, None);
        }
        self.attacks_begun = 0;
        let part = time.as_secs_f32() / usual.as_secs_f32().max(0.01);
        (slow.time.mul_f32(part), Some(slow.skill))
    }

    pub(super) fn attack_time(&self) -> Duration {
        let Some(fighter) = &self.fighter else {
            return crate::unit::ATTACK_TIME;
        };
        let slower = self.times_up_to(MOST_SLOWER_ATTACK, |gives| match gives {
            Gives::SlowerAttack(percent) => Some(percent as i32),
            _ => None,
        });
        let faster = self.times_up_to(MOST_FASTER_ATTACK, |gives| match gives {
            Gives::FasterAttack(percent) => Some(-(percent as i32)),
            _ => None,
        });
        // https://wiki.guildwars.com/wiki/Attack_speed: 33% takes a third off the time, and there is no more than that
        let own = 100.0 / (100 + fighter.attacks_faster) as f32;
        let part = (own * faster).max(MOST_FASTER_ATTACK).min(own).min(faster);
        fighter.attack_time.mul_f32(part * slower)
    }

    /// Way per second now.
    pub fn speed_now(&self) -> f32 {
        let own = match &self.role {
            Role::Foe { kind, awake: false } if !kind.round.runs => kind.patrol_speed,
            Role::Summoned { patrol, .. } if patrol.is_walking => patrol.speed,
            _ => self.speed,
        };
        own * self.part_of_speed()
    }

    /// What all that makes it faster and slower leaves of its own speed.
    fn part_of_speed(&self) -> f32 {
        let itself = self.fighter.as_ref().map_or(0, |it| it.moves_faster);
        let by_itself = (100 + itself) as f32 / 100.0;
        // As below, and that is so for most
        if self.staying.is_empty() {
            return by_itself.clamp(MOST_SLOWER_MOVE, MOST_FASTER_MOVE);
        }
        let only = self.all_given().find_map(|gives| match gives {
            Gives::MovesAt(percent) => Some(percent),
            _ => None,
        });
        if let Some(percent) = only {
            return percent as f32 / 100.0;
        }
        if self.all_given().any(|it| it == Gives::Rooted) {
            return 0.0;
        }
        let mut slower = self.factors(|gives| match gives {
            Gives::SlowerMove(percent) => Some(-(percent as i32)),
            _ => None,
        });
        // https://wiki.guildwars.com/wiki/Crippled
        if self.has(Condition::Crippled) {
            slower.push(0.5);
        }
        // Recorded: Ice Spikes left 98 of 288 and Binding Chains 29, whatever made faster at the same time
        let slowest = slower.iter().copied().fold(1.0, f32::min);
        if slowest < MOST_SLOWER_MOVE {
            return slowest;
        }
        let mut faster = self.factors(|gives| match gives {
            Gives::FasterMove(percent) => Some(percent as i32),
            _ => None,
        });
        let fastest = faster.iter().copied().fold(MOST_FASTER_MOVE, f32::max);
        faster.push(by_itself);
        // https://wiki.guildwars.com/wiki/Muddy_Terrain
        if self.all_given().any(|it| it == Gives::NoFasterMove) {
            faster.clear();
        }
        // The limits are for all of it together: https://wiki.guildwars.com/wiki/Effect_stacking. Recorded: "Fall Back!",
        // "Incoming!" and Essence of Celerity made 306 of 288 while Crippled
        let all: f32 = slower.iter().chain(&faster).product();
        all.clamp(MOST_SLOWER_MOVE, fastest)
    }

    /// Overcast that this skill causes.
    pub fn overcast_of(&self, slot: usize) -> u32 {
        let Some(skill) = self.skills.get(slot).map(|slot| &slot.skill) else {
            return 0;
        };
        let causes_none = self.all_given().any(|gives| match gives {
            Gives::NoOvercast(which) => is_one_of(which, skill, skill.data.id),
            _ => false,
        });
        if skill.overcast == 0 || causes_none {
            return 0;
        }
        let more = self.sum(|gives| match gives {
            Gives::MoreOvercast(points) => Some(points as i32),
            _ => None,
        });
        skill.overcast + more.max(0) as u32
    }

    fn has_easy_rituals(&self) -> bool {
        self.all_given().any(|it| it == Gives::EasyRituals)
    }

    pub fn cost_of(&self, slot: usize) -> u32 {
        let Some(slot) = self.skills.get(slot) else {
            return 0;
        };
        let cost = slot.skill.data.energy;
        let id = slot.skill.data.id;
        let less: i32 = self.sum(|gives| match gives {
            Gives::Cheaper(which, points) if is_one_of(which, &slot.skill, id) => Some(points),
            Gives::CheaperPercent(which, percent) if is_one_of(which, &slot.skill, id) => {
                Some(cost as i32 * percent / 100)
            }
            _ => None,
        });
        let cost = (cost as i32 - less).max(0) as u32;
        if slot.skill.kind == SkillKind::Ritual && self.has_easy_rituals() {
            cost.saturating_sub(15).max(cost.min(5))
        } else {
            cost
        }
    }

    /// The same on somebody, who may have something on that makes spells faster.
    // https://wiki.guildwars.com/wiki/Stolen_Speed
    pub fn activation_on(&self, skill: &SimSkill, target: Option<&Unit>) -> Duration {
        let usual = self.activation_of(skill);
        let target = target.filter(|it| skill.kind.is_spell() && it.is_against(self));
        let less = target.map_or(0, |it| {
            it.most(|gives| match gives {
                Gives::FasterSpellsOnIt(percent) => Some(percent),
                _ => None,
            })
        });
        usual.mul_f32(1.0 - less.min(100) as f32 / 100.0)
    }

    pub fn activation_of(&self, skill: &SimSkill) -> Duration {
        self.activation_with(skill, None)
    }

    /// `faster` is what makes it faster instead of all that has a limit.
    fn activation_with(&self, skill: &SimSkill, faster: Option<f32>) -> Duration {
        let Some(fighter) = &self.fighter else {
            return skill.data.activation;
        };
        let dazed = if self.has(Condition::Dazed) && skill.kind.is_spell() {
            2.0
        } else {
            1.0
        };
        let long = fighter.long_casts_in;
        let long = long.filter(|(from, _)| skill.data.activation >= *from);
        let usual = long.map_or(fighter.casts_in, |(_, part)| part);
        let own = skill.casts_in.unwrap_or(1.0) * usual;
        let id = skill.data.id;
        // Only Fast Casting has no limit: https://wiki.guildwars.com/wiki/Activation_time
        let faster = faster.unwrap_or_else(|| {
            let mut all = self.factors(|gives| match gives {
                Gives::FasterCast(which, percent) if is_one_of(which, skill, id) => {
                    Some(-(percent as i32))
                }
                _ => None,
            });
            all.push(fighter.faster_casts.max(MOST_FASTER_CAST));
            all.push(1.0 - skill.worn_faster as f32 / 100.0);
            within(MOST_FASTER_CAST, &all)
        });
        let own_way = skill.faster_while.filter(|(when, _)| self.is_so(*when));
        let own = own * (1.0 - own_way.map_or(0, |(_, percent)| percent) as f32 / 100.0);
        let slower = self.times(|gives| match gives {
            Gives::SlowerCast(which, percent) if is_one_of(which, skill, id) => {
                Some(percent as i32)
            }
            _ => None,
        });
        let own = own * faster * (slower * dazed).min(MOST_SLOWER_CAST.max(slower));
        let sooner = self.all_given().filter_map(|gives| match gives {
            Gives::CastSooner(which, time) if is_one_of(which, skill, id) => Some(time),
            _ => None,
        });
        let time = skill.data.activation.mul_f32(own);
        time.saturating_sub(sooner.max().unwrap_or_default())
    }

    /// With the luck of an upgrade. It takes half of the usual time, and only Fast Casting makes that shorter.
    // https://wiki.guildwars.com/wiki/Activation_time. Recorded: 1 s for a skill of 2 s, and 0.5 s for one of 1 s
    pub fn half_activation_of(&self, skill: &SimSkill) -> Duration {
        let usual = self.activation_of(skill);
        usual.min(self.activation_with(skill, Some(0.5)))
    }

    /// Chance in percent that something on it halves the recharge of this one.
    pub fn halves_recharge(&self, slot: usize) -> u32 {
        let Some(skill) = self.skills.get(slot).map(|slot| &slot.skill) else {
            return 0;
        };
        self.most(|gives| match gives {
            Gives::HalfRecharge(which, percent) if is_one_of(which, skill, skill.data.id) => {
                Some(percent)
            }
            _ => None,
        })
    }

    /// "halve recharge time of Fire Magic spells 100%"
    // https://wiki.guildwars.com/wiki/Asura_Flame_Staff
    pub fn halves_fire_magic(&self, slot: usize) -> bool {
        let holds_staff = self.bundle.as_ref().and_then(|it| it.tool) == Some(Tool::FlameStaff);
        let skill = self.skills.get(slot).map(|slot| &slot.skill);
        holds_staff && skill.is_some_and(|it| it.kind.is_spell() && it.attribute == "Fire Magic")
    }

    pub fn recharge_of(&self, slot: usize) -> Duration {
        self.recharge_in(slot, 1.0)
    }

    /// How long the skill recharges after a use that changes it to this part of the usual time.
    pub fn recharge_in(&self, slot: usize, part: f32) -> Duration {
        let Some(skill) = self.skills.get(slot).map(|slot| &slot.skill) else {
            return Duration::ZERO;
        };
        let Some(fighter) = &self.fighter else {
            return recharge_in_part(skill.data.recharge, part);
        };
        if skill.kind == SkillKind::Ritual && self.has_easy_rituals() {
            return Duration::ZERO;
        }
        if skill.keeps_recharge {
            return skill.data.recharge;
        }
        let part = part * skill.recharges_in.unwrap_or(1.0);
        let id = skill.data.id;
        // https://wiki.guildwars.com/wiki/Recharge_time
        let faster = self.times_up_to(MOST_FASTER_RECHARGE, |gives| match gives {
            Gives::FasterRecharge(which, percent) if is_one_of(which, skill, id) => {
                Some(-(percent as i32))
            }
            _ => None,
        });
        let slower = self.times(|gives| match gives {
            Gives::SlowerRecharge(which, percent) if is_one_of(which, skill, id) => {
                Some(percent as i32)
            }
            _ => None,
        });
        let faster = together(fighter.recharges_in, faster, MOST_FASTER_RECHARGE);
        let part = part * faster * slower;
        let longer = self.all_given().filter_map(|gives| match gives {
            Gives::RechargeLonger(which, time) if is_one_of(which, skill, id) => Some(time),
            _ => None,
        });
        recharge_in_part(skill.data.recharge, part) + longer.sum::<Duration>()
    }

    /// Sets the bits that others see, and takes away the effects that have ended before their time.
    pub fn show_staying(&mut self) {
        let bits = self.staying.iter().fold(0, |all, it| all | shown_of(it));
        self.agent.effects = self.effects_shown(bits);
        let staying = &self.staying;
        let has_ended = |skill: &mut gw_core::SkillId| !staying.iter().any(|it| it.skill == *skill);
        for skill in self.shown_staying.extract_if(.., has_ended) {
            self.effects.retain(|it| it.skill != skill);
        }
        // In recordings, whoever holds the ashes of Protective Was Kaolai is seen without a weapon
        let holds_ashes = self.holds_item();
        if holds_ashes != self.shows_ashes {
            self.shows_ashes = holds_ashes;
            let has_weapon = !holds_ashes && self.bundle.is_none();
            self.agent.weapon_type = u32::from(has_weapon);
        }
    }

    fn shows_staying(&self) -> bool {
        let bits = self.staying.iter().fold(0, |all, it| all | shown_of(it));
        let stays = |skill: &gw_core::SkillId| self.staying.iter().any(|it| it.skill == *skill);
        self.agent.effects == self.effects_shown(bits)
            && self.shown_staying.iter().all(stays)
            && self.holds_item() == self.shows_ashes
    }

    pub fn is_busy(&self, now: Duration) -> bool {
        self.cast.is_some() || self.free_at > now || matches!(self.doing, Doing::Use(..))
    }

    pub fn has_from(&self, skill: gw_core::SkillId, by: Option<AgentId>) -> bool {
        let mut staying = self.staying.iter();
        staying.any(|it| it.skill == skill && by.is_none_or(|by| it.by == by))
    }
}
