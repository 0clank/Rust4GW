//! Fighting by the rules of the game, for those who have a [`crate::fight::Fighter`].

use std::time::Duration;

use gw_core::{Agent, AgentId, FightMessage, Position, Told, range};

use super::{Happened, THINK, Who, World};
use crate::fight::{
    Against, Condition, DamageKind, Deed, Does, Fighter, Gives, Guard, Minion, OnlyIf, Pending,
    SkillKind, Spirit, Stay, Staying, To, When, While,
};
use crate::ms;
use crate::scenario::SimSkill;
use crate::unit::{Doing, MinionState, Role, SpiritState, Swing, Unit};

/// Between two attacks of a spirit, how long after it was made the first one begins, how long it aims, and how far what it shoots
/// flies in a second.
// Measured with 11,911 attacks in recordings of five maps. All five gave nearly the same: 2.0 s, 2.1 to 2.4 s, 0.89 to 0.9 s, and
// 2,026 to 2,219
const SPIRIT_ATTACK_TIME: Duration = ms(2_000);
const SPIRIT_WAITS: Duration = ms(2_200);
const SPIRIT_AIMS: Duration = ms(900);
const SPIRIT_SHOT_SPEED: f32 = 2_100.0;
/// More arrows than this do not count.
const MOST_PIPS: f32 = 10.0;
/// Cracked Armor does not go below this.
const LEAST_CRACKED: i32 = 60;
/// However many skills and consumables give armor.
const MOST_ARMOR_FROM_SKILLS: i32 = 25;

/// What a skill has done so far while it does its deeds.
#[derive(Default)]
struct Done {
    interrupted: bool,
    interrupted_spell: bool,
    removed: bool,
}

/// How health is taken.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Way {
    /// With the kind of damage that armor protects from.
    Damage(Option<DamageKind>),
    Steal,
    /// Nothing makes it less.
    Lose,
}

/// Which side and who does something, with the skill it comes from.
#[derive(Clone, Copy)]
struct By {
    index: usize,
    cause: (gw_core::SkillId, SkillKind),
}

/// Of any level and against everything. Worked out from eight spells of foes in recordings of four maps, each of which did the same
/// damage to each spirit of level 14 and 15.
const ARMOR_OF_SPIRITS: i32 = 100;

impl World {
    /// Whether the two would fight each other.
    pub(super) fn are_foes(&self, one: usize, other: usize) -> bool {
        self.units[one].is_hostile() != self.units[other].is_hostile()
    }

    /// Begins an attack by hand. It hits half of its time later, unless something stops it.
    pub(super) fn swing(&mut self, index: usize, target: usize) {
        let now = self.now;
        let aim = self.units[target].id();
        let unit = &mut self.units[index];
        let time = unit.attack_time();
        unit.next_hit = now + time;
        unit.swing = Some(Swing {
            target: aim,
            lands: now + time / 2,
        });
        unit.agent.attack_time = time.as_secs_f32();
        unit.agent.attack_factor = 1.0;
        self.react(index, index, When::Attacks);
    }

    /// Attacks that land now, spirits, what ends, and what was to happen later.
    pub(super) fn fight_on(&mut self) {
        let now = self.now;
        for index in 0..self.units.len() {
            if !self.units[index].is_up() {
                continue;
            }
            self.change_most(index);
            let unit = &mut self.units[index];
            if let Some(swing) = unit.swing.take_if(|swing| swing.lands <= now)
                && let Some(target) = self.find(swing.target)
                && self.units[target].is_up()
            {
                if self.units[index].spirit.is_some() {
                    self.spirit_hits(index, target);
                    continue;
                }
                let twice = self.units[index].most(|gives| match gives {
                    Gives::StrikeTwice(percent) => Some(percent),
                    _ => None,
                });
                let hits = self.strike(index, target, 0, false);
                if hits && self.dice.roll() * 100.0 < twice as f32 {
                    self.strike(index, target, 0, false);
                }
            }
            self.act_as_spirit(index);
        }
        let due: Vec<_> = self
            .pending
            .extract_if(.., |pending| pending.at <= now)
            .collect();
        for pending in due {
            if let Some(index) = self.find(pending.by) {
                let by = By {
                    index,
                    cause: pending.cause,
                };
                self.perform_all(by, None, pending.place, &pending.deeds);
            }
        }
    }

    /// Does not use up luck for what never happens, so that nothing else changes because of it.
    pub(super) fn happens(&mut self, percent: u32) -> bool {
        percent > 0 && self.dice.roll() * 100.0 < percent as f32
    }

    /// An attack with the weapon arrives. True if it hits.
    pub(super) fn strike(
        &mut self,
        index: usize,
        target: usize,
        more: u32,
        is_skill: bool,
    ) -> bool {
        let Some(fighter) = self.units[index].fighter.clone() else {
            return false;
        };
        if self.is_hidden(index, target) {
            let (agent, target) = (self.units[index].id(), self.units[target].id());
            let value = FightMessage::IN_THE_WAY;
            self.tells(
                FightMessage::ATTACK_FAILED,
                Told::DidTo {
                    agent,
                    target,
                    value,
                },
            );
            return false;
        }
        let attacker = &self.units[index];
        let misses = attacker.has(Condition::Blind) && self.dice.roll() < 0.9;
        if misses || self.is_blocked(target) {
            self.tells(
                FightMessage::ATTACK_FAILED,
                Told::Did {
                    agent: self.units[index].id(),
                    value: 0,
                },
            );
            return false;
        }
        self.react(target, index, When::Struck);
        let attacker = &self.units[index];
        // https://wiki.guildwars.com/wiki/Weakness
        let part = if attacker.has(Condition::Weakness) {
            0.34
        } else {
            1.0
        };
        let more = more as i32
            + attacker.sum(|gives| match gives {
                Gives::StrikeHarder(points) => Some(points),
                _ => None,
            });
        // rule in world.db: critical_hit
        let is_critical = self.dice.roll() * 100.0 < fighter.criticals as f32;
        let base = if is_critical {
            self.gain_energy(index, fighter.critical_energy);
            // https://wiki.guildwars.com/wiki/Minion: "Critical hits do not cause minions to hit for maximum damage"
            let points = match self.units[index].minion {
                Some(_) => self.dice.between(fighter.weapon),
                None => fighter.weapon.1 as f32,
            };
            points * std::f32::consts::SQRT_2
        } else {
            self.dice.between(fighter.weapon)
        };
        // To count less armor is the same as to strike harder
        let strike = fighter.strike_level.unwrap_or(3 * fighter.level) + fighter.ignores;
        let pierces = if is_skill { fighter.pierces } else { 0 };
        let (chance, by_weapon) = fighter.upgrades.pierces;
        let pierces = pierces + if self.happens(chance) { by_weapon } else { 0 };
        let own = &self.units[index];
        let stronger = fighter.upgrades.stronger.iter();
        let stronger = stronger.filter(|(when, _)| self.holds(own, *when));
        let mut stronger: i32 = stronger.map(|(_, percent)| percent).sum();
        let slays = fighter.upgrades.slays.iter();
        let slays = slays.filter(|(creatures, _)| self.is_creature(target, creatures));
        stronger += slays.map(|(_, percent)| percent).sum::<i32>();
        if self.holds(&self.units[target], While::Hexed) {
            stronger += fighter.upgrades.against_hexed;
        }
        let stronger = 1.0 + stronger as f32 / 100.0;
        let damage = self.after_armor(
            (index, target),
            base * part * stronger,
            fighter.weapon_kind,
            strike as f32,
            pierces,
        );
        let all = (damage + more as f32).max(0.0);
        self.harm(target, index, all, Way::Damage(Some(fighter.weapon_kind)));
        self.units[index].gain_adrenaline();
        if self.happens(fighter.upgrades.doubles_adrenaline) {
            self.units[index].gain_adrenaline();
        }
        let (steals, gains) = (
            fighter.upgrades.steals_health,
            fighter.upgrades.gains_energy,
        );
        if steals > 0 && self.units[target].is_up() {
            self.harm(target, index, steals as f32, Way::Steal);
            self.heal(index, steals as f32);
        }
        self.gain_energy(index, gains);
        self.react(index, target, When::Hits);
        true
    }

    /// Whether something blocks the view between two who are not side by side.
    pub(super) fn is_hidden(&self, from: usize, to: usize) -> bool {
        let (from, to) = (&self.units[from], &self.units[to]);
        let ground = self.here().and_then(|map| map.ground.as_ref());
        from.distance_to(to) > range::NEARBY
            && ground.is_some_and(|it| !it.is_clear(from.agent.position, to.agent.position))
    }

    fn is_blocked(&mut self, target: usize) -> bool {
        let chance = self.units[target].most(|gives| match gives {
            Gives::Block(percent) => Some(percent),
            _ => None,
        });
        if chance > 0 && self.dice.roll() * 100.0 < chance as f32 {
            return true;
        }
        let guard = self.guard(target, |guard| matches!(guard, Guard::Block { .. }));
        if let Some((spirit, Guard::Block { percent, costs })) = guard
            && self.dice.roll() * 100.0 < percent as f32
        {
            self.wear_out(spirit, costs);
            return true;
        }
        false
    }

    /// A living spirit that protects this one.
    fn guard(&self, target: usize, which: impl Fn(Guard) -> bool) -> Option<(usize, Guard)> {
        let unit = &self.units[target];
        if unit.spirit.is_some() {
            return None;
        }
        self.units.iter().enumerate().find_map(|(index, spirit)| {
            let guard = spirit.spirit.as_ref()?.is.guards?;
            let holds = spirit.is_up()
                && spirit.is_hostile() == unit.is_hostile()
                && spirit.distance_to(unit) <= range::SPIRIT
                && which(guard);
            holds.then_some((index, guard))
        })
    }

    /// A spirit loses health for having protected somebody. Armor of Unfeeling makes that less too.
    fn wear_out(&mut self, spirit: usize, points: u32) {
        let points = points as f32 * self.units[spirit].part_of_damage();
        self.lose(spirit, points);
    }

    /// What its insignias and attributes add to its armor against this kind of damage at this moment.
    fn more_armor(&self, by: usize, index: usize, kind: DamageKind) -> i32 {
        let own = &self.units[index];
        let more = own.fighter.iter().flat_map(|it| &it.more_armor);
        more.filter(|it| it.against.is_empty() || it.against.contains(&kind))
            .filter(|it| it.from.is_empty() || self.is_creature(by, &it.from))
            .filter(|it| self.holds(own, it.when))
            .map(|it| it.points)
            .sum()
    }

    fn is_creature(&self, index: usize, creatures: &[String]) -> bool {
        let fighter = self.units[index].fighter.as_ref();
        let creature = fighter.and_then(|it| it.creature.as_ref());
        creature.is_some_and(|it| creatures.contains(it))
    }

    /// The most health and energy change with what is true for now. What is left of them changes with it.
    fn change_most(&mut self, index: usize) {
        let own = &self.units[index];
        let Some(fighter) = own.fighter.as_ref().filter(|it| !it.more_health.is_empty()) else {
            return;
        };
        let sum = |all: &[(While, u32)]| -> u32 {
            let now = all.iter().filter(|(when, _)| self.holds(own, *when));
            now.map(|(_, points)| points).sum()
        };
        let (health, energy) = (sum(&fighter.more_health), sum(&fighter.more_energy));
        let unit = &mut self.units[index];
        let old = std::mem::replace(&mut unit.for_now, (health, energy));
        unit.max_health = unit.max_health + health - old.0;
        unit.max_energy = unit.max_energy + energy - old.1;
        unit.agent.max_health = unit.max_health;
        unit.agent.max_energy = unit.max_energy;
        // Nobody dies of that
        unit.health = (unit.health + health as f32 - old.0 as f32).max(1.0);
        unit.energy = (unit.energy + energy as f32 - old.1 as f32).max(0.0);
    }

    fn holds(&self, own: &Unit, when: While) -> bool {
        let me = own.id();
        let up = || self.units.iter().filter(|unit| unit.is_up());
        let has = |kind| own.staying.iter().filter(|it| it.kind == kind).count();
        match when {
            While::Always => true,
            While::Never => false,
            While::Enchanted(count) => has(SkillKind::Enchantment) >= count,
            While::NotEnchanted => !own.is_enchanted(),
            While::Hexed => has(SkillKind::Hex) > 0,
            While::Suffering => own.staying.iter().any(|it| it.stay.condition.is_some()),
            While::Has(kind) => has(kind) > 0,
            While::Attacking => matches!(own.doing, Doing::Attack(_)),
            While::UsingSkill => own.cast.is_some(),
            While::Spirits(count) => {
                let mine = |unit: &&Unit| unit.spirit.as_ref().is_some_and(|it| it.master == me);
                up().filter(mine).count() >= count
            }
            While::Minions(count) => {
                let mine = |unit: &&Unit| unit.minion.as_ref().is_some_and(|it| it.master == me);
                up().filter(mine).count() >= count
            }
            While::Recharging(count) => {
                let slots = own.skills.iter();
                slots.filter(|slot| slot.ready_at > self.now).count() >= count
            }
            While::HealthAbove(percent) => own.health_part() * 100.0 > percent as f32,
            While::HealthBelow(percent) => own.health_part() * 100.0 < percent as f32,
        }
    }

    // rule in world.db: damage
    /// `pierces` is the percent of the armor that does not count.
    fn after_armor(
        &self,
        (by, target): (usize, usize),
        points: f32,
        kind: DamageKind,
        strike: f32,
        pierces: u32,
    ) -> f32 {
        let armor = self.units[target].armor(kind, self.more_armor(by, target, kind));
        let armor = armor as f32 * (1.0 - pierces as f32 / 100.0);
        points * 2f32.powf((strike - armor) / 40.0)
    }

    /// Takes health, with all that makes it less. The armor has been counted already.
    fn harm(&mut self, target: usize, by: usize, points: f32, way: Way) {
        let mut points = points;
        let unit = &self.units[target];
        if !unit.is_up() {
            return;
        }
        if matches!(way, Way::Damage(_))
            && let Some(fighter) = &self.units[by].fighter
        {
            points *= fighter.deals;
        }
        if let Way::Damage(Some(kind)) = way {
            let less = unit.fighter.iter().flat_map(|it| &it.less_from);
            let less = less.filter(|it| it.from == kind && self.holds(unit, it.when));
            let less: Vec<_> = less.map(|it| (it.points, it.chance)).collect();
            for (less, chance) in less {
                if self.happens(chance) {
                    points = (points - less as f32).max(0.0);
                }
            }
        }
        let unit = &self.units[target];
        let most = unit.max_health as f32;
        if let Some(fighter) = &unit.fighter
            && way != Way::Lose
        {
            if matches!(way, Way::Damage(Some(_))) {
                points = (points - fighter.less_damage as f32).max(0.0);
            }
            if matches!(way, Way::Damage(_)) && fighter.shell > 0 {
                points = (points - fighter.shell as f32).max(1.0);
            }
        }
        if way != Way::Lose {
            points *= unit.part_of_damage();
            let guard = self.guard(target, |guard| matches!(guard, Guard::Limit { .. }));
            if let Some((spirit, Guard::Limit { percent, costs })) = guard
                && points > most * percent as f32 / 100.0
            {
                points = most * percent as f32 / 100.0;
                self.wear_out(spirit, costs);
            }
            let guard = self.guard(target, |guard| matches!(guard, Guard::Less(_)));
            if let Some((spirit, Guard::Less(less))) = guard {
                let less = points.min(less as f32);
                points -= less;
                self.wear_out(spirit, less as u32);
            }
        }
        self.log_hurt(target, by, points);
        let (now, id) = (self.now, self.units[by].id());
        let unit = &mut self.units[target];
        let told = Told::Hit {
            target: unit.id(),
            by: id,
            part: -points / most,
        };
        unit.hurt_at = Some(now);
        unit.agent.max_health = unit.max_health;
        unit.gain_adrenaline();
        let message = match way {
            Way::Damage(Some(_)) => FightMessage::DAMAGE,
            _ => FightMessage::ARMOR_IGNORING,
        };
        self.tells(message, told);
        self.lose(target, points);
        self.wake(target);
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
        for target in self.those(index, None, at, around) {
            self.harm(target, index, points as f32, Way::Damage(None));
        }
    }

    fn log_hurt(&mut self, target: usize, by: usize, points: f32) {
        let unit = &self.units[target];
        let who = match (unit.is_hostile(), unit.spirit.is_some()) {
            _ if unit.minion.is_some() => Who::Minion,
            (false, false) => Who::Party,
            (false, true) => Who::Spirit,
            (true, false) => Who::Foe,
            (true, true) => Who::SpiritOfFoe,
        };
        let what = Happened::Hurt {
            target: unit.id(),
            who,
            by: self.units[by].id(),
            points: points.min(unit.health.max(0.0)),
        };
        self.happened(what);
    }

    fn lose(&mut self, index: usize, points: f32) {
        let unit = &mut self.units[index];
        unit.health -= points;
        if unit.health <= 0.0 {
            self.fell(index);
        }
    }

    /// Something that stays on `index` does what it does at such a moment. `other` is the one it happens to.
    fn react(&mut self, index: usize, other: usize, when: When) {
        let found: Vec<_> = self.units[index]
            .staying
            .iter()
            .enumerate()
            .flat_map(|(place, staying)| {
                let deeds = staying.stay.on.iter().filter(|(on, _)| *on == when);
                let who = (staying.by, (staying.skill, staying.kind));
                deeds.map(move |(_, deed)| (place, who, deed.clone()))
            })
            .collect();
        for (place, (by, cause), deed) in found {
            let by = By {
                index: self.find(by).unwrap_or(index),
                cause,
            };
            let at = self.units[other].agent.position;
            self.perform_all(by, Some(other), at, &[deed]);
            if let Some(staying) = self.units[index].staying.get_mut(place)
                && when == When::Hits
                && let Some(times) = &mut staying.times
            {
                *times = times.saturating_sub(1);
                if *times == 0 {
                    staying.until = self.now;
                }
            }
        }
    }

    /// A skill has been used.
    pub(super) fn perform(&mut self, index: usize, target: usize, skill: &SimSkill) {
        let by = By {
            index,
            cause: (skill.data.id, skill.kind),
        };
        if skill.kind == SkillKind::Attack {
            let more = skill.deeds.iter().filter_map(|deed| match deed.what {
                Does::StrikeHarder(points)
                    if self.applies(by, Some(target), deed, &Done::default())
                        && self.suits(index, target, deed) =>
                {
                    Some(points)
                }
                _ => None,
            });
            let more = more.sum();
            if !self.strike(index, target, more, true) {
                return;
            }
        }
        if by.cause.1 == SkillKind::Ritual {
            self.count_ritual(index);
        }
        let at = self.units[target].agent.position;
        self.perform_all(by, Some(target), at, &skill.deeds);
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
        match deed.only_if {
            OnlyIf::Always => true,
            OnlyIf::Interrupted => done.interrupted,
            OnlyIf::InterruptedSpell => done.interrupted_spell,
            OnlyIf::Removed => done.removed,
            OnlyIf::HexOrEnchantment => target.is_some_and(|target| {
                let mut staying = self.units[target].staying.iter();
                staying.any(|it| matches!(it.kind, SkillKind::Hex | SkillKind::Enchantment))
            }),
            OnlyIf::Hexes(count) => target.is_some_and(|it| hexes(&self.units[it]) >= count),
            OnlyIf::HealthBelow(percent) => own.health_part() * 100.0 < percent as f32,
            OnlyIf::SpiritNear => self
                .nearest_spirit(by.index)
                .is_some_and(|it| self.units[it].distance_to(own) <= range::EARSHOT),
            OnlyIf::Overcast => own.overcast > 0.0,
            OnlyIf::MoreEnergy => target.is_some_and(|it| own.energy > self.units[it].energy),
            OnlyIf::Enchanted => target.is_some_and(|it| self.units[it].is_enchanted()),
            OnlyIf::NotEnchanted => target.is_some_and(|it| !self.units[it].is_enchanted()),
        }
    }

    /// Whether somebody is one of those that a deed is against.
    fn suits(&self, own: usize, target: usize, deed: &Deed) -> bool {
        let (own, unit) = (&self.units[own], &self.units[target]);
        let has_kind = |kind| unit.staying.iter().any(|it| it.kind == kind);
        let is = |against: &Against| match *against {
            Against::Casting => unit.cast.is_some(),
            Against::Attacking => {
                matches!(unit.doing, Doing::Attack(_)) && unit.next_hit > self.now
            }
            Against::Moving => unit.is_moving(),
            Against::Hexed => has_kind(SkillKind::Hex),
            Against::Enchanted => unit.is_enchanted(),
            Against::AnyCondition => unit.staying.iter().any(|it| it.stay.condition.is_some()),
            Against::Condition(condition) => unit.has(condition),
            Against::Summoned => unit.spirit.is_some() || unit.minion.is_some(),
            Against::HealthBelow(percent) => unit.health_part() * 100.0 < percent as f32,
            Against::HealthAbove(percent) => unit.health_part() * 100.0 > percent as f32,
            Against::MoreHealth => unit.health > own.health,
            Against::LessHealth => unit.health < own.health,
        };
        deed.against.is_empty() || deed.against.iter().any(is)
    }

    fn nearest_spirit(&self, index: usize) -> Option<usize> {
        let own = &self.units[index];
        let spirits = self.units.iter().enumerate().filter(|(_, unit)| {
            unit.spirit.is_some() && unit.is_up() && unit.is_hostile() == own.is_hostile()
        });
        spirits
            .min_by(|(_, a), (_, b)| a.distance_to(own).total_cmp(&b.distance_to(own)))
            .map(|(index, _)| index)
    }

    fn perform_all(&mut self, by: By, target: Option<usize>, at: Position, deeds: &[Deed]) {
        let mut done = Done::default();
        // As it was before the skill interrupted or removed anything
        let suited: Vec<Option<Vec<usize>>> = deeds
            .iter()
            .map(|deed| {
                let all = (0..self.units.len()).filter(|&one| self.suits(by.index, one, deed));
                (!deed.against.is_empty()).then(|| all.collect())
            })
            .collect();
        for (deed, suited) in deeds.iter().zip(suited) {
            if !self.applies(by, target, deed, &done) {
                continue;
            }
            let suits = |one: usize| match (&suited, deed.to, target) {
                (None, ..) => true,
                (Some(suited), To::Own, Some(target)) => suited.contains(&target),
                (Some(suited), ..) => suited.contains(&one),
            };
            match &deed.what {
                Does::Summon(spirit) => self.summon(by, spirit),
                Does::Later(time, deeds) => self.pending.push(Pending {
                    at: self.now + *time,
                    place: at,
                    by: self.units[by.index].id(),
                    cause: by.cause,
                    deeds: deeds.clone(),
                }),
                Does::CallSpirits => self.call_spirits(by.index),
                Does::Raise(minion) => self.raise(by.index, minion),
                Does::HealMinions(points) => {
                    for one in self.minions_of(by.index) {
                        self.heal(one, *points as f32);
                    }
                }
                _ => {
                    let mut those = self.those(by.index, target, at, deed.to);
                    those.retain(|&one| suits(one));
                    for one in those {
                        self.perform_one(by, one, &deed.what, &mut done);
                    }
                }
            }
        }
    }

    /// Whom a deed is for.
    fn those(&self, own: usize, target: Option<usize>, at: Position, to: To) -> Vec<usize> {
        match to {
            To::Target => target.into_iter().collect(),
            To::Own => vec![own],
            To::NearestSpirit => self.nearest_spirit(own).into_iter().collect(),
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
                    (unit.is_party() || unit.is_foe())
                        && unit.spirit.is_none()
                        && unit.is_up()
                        && unit.is_hostile() == me.is_hostile()
                        && unit.distance_to(me) <= range
                });
                near.map(|(index, _)| index).collect()
            }
            To::AlliesAround(range) => {
                let me = &self.units[own];
                let near = self.units.iter().enumerate().filter(|(index, unit)| {
                    Some(*index) != target
                        && (unit.is_party() || unit.is_foe())
                        && unit.spirit.is_none()
                        && unit.is_up()
                        && unit.is_hostile() == me.is_hostile()
                        && unit.agent.position.distance_to(at) <= range
                });
                near.map(|(index, _)| index).collect()
            }
            To::FoesAround {
                range,
                with_target,
                most,
            } => {
                let mut near: Vec<_> = (0..self.units.len())
                    .filter(|&index| {
                        let unit = &self.units[index];
                        unit.can_be_hurt()
                            && self.are_foes(own, index)
                            && unit.agent.position.distance_to(at) <= range
                            && (with_target || Some(index) != target)
                    })
                    .collect();
                near.sort_by(|&a, &b| {
                    let away = |index: usize| self.units[index].agent.position.distance_to(at);
                    away(a).total_cmp(&away(b))
                });
                near.truncate(most.unwrap_or(usize::MAX));
                near
            }
        }
    }

    fn perform_one(&mut self, by: By, target: usize, does: &Does, done: &mut Done) {
        let own = by.index;
        let is_dead = !self.units[target].is_up();
        if is_dead && !matches!(does, Does::Revive { .. }) {
            return;
        }
        match does {
            Does::Damage(points, kind) => {
                let points = *points as f32;
                let points = match kind {
                    Some(kind) => {
                        // rule in world.db: strike_level_of_skills
                        let strike = 3.0 * self.units[own].level() as f32;
                        self.after_armor((own, target), points, *kind, strike, 0)
                    }
                    None => points,
                };
                self.harm(target, own, points, Way::Damage(*kind));
            }
            Does::StealHealth(points) => {
                let points = *points as f32;
                self.harm(target, own, points, Way::Steal);
                self.heal(own, points);
            }
            Does::LoseHealth(points) => self.harm(target, own, *points as f32, Way::Lose),
            Does::Heal(points) => self.heal(target, *points as f32),
            Does::GainEnergy(points) => self.gain_energy(target, *points),
            Does::GainEnergyPerAlly { each, most } => {
                let me = &self.units[own];
                let allies = self.units.iter().filter(|unit| {
                    unit.is_up()
                        && unit.spirit.is_none()
                        && (unit.is_party() || unit.is_foe())
                        && unit.is_hostile() == me.is_hostile()
                        && unit.distance_to(me) <= range::EARSHOT
                });
                self.gain_energy(own, (each * allies.count() as u32).min(*most));
            }
            Does::LoseEnergy(points) => {
                let unit = &mut self.units[target];
                unit.energy = (unit.energy - *points as f32).max(0.0);
            }
            Does::Interrupt { only_spells } => {
                if let Some(kind) = self.interrupt(target, *only_spells) {
                    done.interrupted = true;
                    done.interrupted_spell |= kind.is_spell();
                }
            }
            Does::RemoveHex => done.removed |= self.remove(target, SkillKind::Hex),
            Does::RemoveEnchantment => {
                done.removed |= self.remove(target, SkillKind::Enchantment);
            }
            Does::RemoveConditions => {
                let staying = &mut self.units[target].staying;
                staying.retain(|it| it.stay.condition.is_none());
            }
            Does::Leaves(stay) => self.leave_on(by, target, stay),
            Does::Revive { energy } => {
                if is_dead {
                    let health = self.units[own].health;
                    self.revive(target);
                    let unit = &mut self.units[target];
                    unit.health = health.min(unit.max_health as f32);
                    unit.energy = unit.max_energy as f32 * *energy as f32 / 100.0;
                }
            }
            // The attack has counted it, and the others are not for single ones
            Does::StrikeHarder(_)
            | Does::Later(..)
            | Does::Summon(_)
            | Does::CallSpirits
            | Does::Raise(_)
            | Does::HealMinions(_) => {}
        }
    }

    fn gain_energy(&mut self, index: usize, points: u32) {
        let unit = &mut self.units[index];
        unit.energy = (unit.max_energy as f32).min(unit.energy + points as f32);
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
            if gives == 0
                || !unit.is_up()
                || unit.energy >= unit.max_energy as f32
                || unit.distance_to(&self.units[dead]) > range::SPIRIT
            {
                continue;
            }
            let unit = &mut self.units[index];
            unit.reaped.retain(|at| now - *at < ms(15_000));
            if unit.reaped.len() < 3 {
                unit.reaped.push(now);
                self.gain_energy(index, gives);
            }
        }
    }

    fn heal(&mut self, index: usize, points: f32) {
        let unit = &mut self.units[index];
        // https://wiki.guildwars.com/wiki/Deep_Wound
        let part = if unit.has(Condition::DeepWound) {
            0.8
        } else {
            1.0
        };
        unit.health = unit.most_health().min(unit.health + points * part);
    }

    /// The kind of the skill that was stopped.
    fn interrupt(&mut self, index: usize, only_spells: bool) -> Option<SkillKind> {
        let now = self.now;
        let unit = &mut self.units[index];
        let cast = unit.cast?;
        let recharge = unit.recharge_of(cast.slot);
        let slot = unit.skills.get_mut(cast.slot)?;
        let kind = slot.skill.kind;
        if only_spells && !kind.is_spell() {
            return None;
        }
        slot.ready_at = now + recharge;
        unit.stop_cast();
        Some(kind)
    }

    fn remove(&mut self, index: usize, kind: SkillKind) -> bool {
        let staying = &mut self.units[index].staying;
        // The last one goes first
        let place = staying.iter().rposition(|it| it.kind == kind);
        place.map(|place| staying.remove(place)).is_some()
    }

    fn leave_on(&mut self, by: By, target: usize, stay: &Stay) {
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
        if let (Some(longer), Some(it)) = (longer, stay.condition)
            && longer.contains(&it)
        {
            stay.lasts = stay.lasts.mul_f32(1.33);
        }
        let unit = &mut self.units[target];
        if let Some(fighter) = &unit.fighter {
            stay.lasts = match stay.condition {
                Some(it) if fighter.shorter_conditions.contains(&it) => stay.lasts.mul_f32(0.8),
                None if kind == SkillKind::Hex => stay.lasts * (100 - fighter.shorter_hexes) / 100,
                _ => stay.lasts,
            };
        }
        unit.staying.retain(|it| match (stay.condition, kind) {
            // The longer one stays
            (Some(condition), _) => {
                it.stay.condition != Some(condition) || it.until > now + stay.lasts
            }
            // Only one weapon spell at a time
            (None, SkillKind::Weapon) => it.kind != SkillKind::Weapon,
            _ => it.skill != skill || it.stay.condition.is_some(),
        });
        if stay.condition.is_some_and(|condition| unit.has(condition)) {
            return;
        }
        unit.staying.push(Staying {
            skill,
            kind,
            by: from,
            until: now + stay.lasts,
            times: stay.times,
            stay: stay.clone(),
        });
        let is_party = unit.is_party();
        unit.show_staying();
        if is_party && stay.condition.is_none() {
            self.affect(target, skill, stay.lasts);
        }
    }

    fn summon(&mut self, by: By, spirit: &Spirit) {
        let master = self.units[by.index].id();
        // The new ones take the place of the old ones
        for index in 0..self.units.len() {
            let state = self.units[index].spirit.as_ref();
            if state.is_some_and(|it| it.master == master && it.skill == by.cause.0) {
                self.fell(index);
            }
        }
        let own = &self.units[by.index];
        let more = own.fighter.as_ref().map_or(0, |it| it.spirits_stronger);
        let (at, is_hostile) = (own.agent.position, own.is_hostile());
        let plane = own.agent.plane;
        for number in 0..spirit.count {
            let id = self.new_id();
            let place = at.towards(number as f32 * 2.0, 60.0 * (number + 1) as f32);
            let state = SpiritState {
                is: spirit.clone(),
                master,
                skill: by.cause.0,
                until: self.now + spirit.lasts,
            };
            let fighter = Fighter::new(spirit.level).armor(ARMOR_OF_SPIRITS);
            let health = spirit.health(more);
            let mut spirit = Unit::fighting_spirit(id, place, is_hostile, state, fighter, health);
            spirit.agent.plane = plane;
            spirit.next_hit = self.now + SPIRIT_WAITS;
            self.units.push(spirit);
            self.react(by.index, self.units.len() - 1, When::Creates);
        }
    }

    fn call_spirits(&mut self, index: usize) {
        let (master, at) = (self.units[index].id(), self.units[index].agent.position);
        let plane = self.units[index].agent.plane;
        let mut number = 0.0;
        for unit in &mut self.units {
            if unit.spirit.as_ref().is_some_and(|it| it.master == master) && unit.is_up() {
                unit.agent.position = at.towards(number, 80.0);
                unit.agent.plane = plane;
                number += 1.0;
            }
        }
    }

    /// Living ones, the oldest first.
    fn minions_of(&self, index: usize) -> Vec<usize> {
        let me = self.units[index].id();
        let mine = |unit: &Unit| unit.minion.as_ref().is_some_and(|it| it.master == me);
        let units = self.units.iter().enumerate();
        let own = units.filter(|(_, unit)| mine(unit) && unit.is_up());
        own.map(|(index, _)| index).collect()
    }

    /// The nearest corpse of a foe that somebody of the party can use.
    pub(super) fn corpse_for(&self, index: usize) -> Option<usize> {
        let own = &self.units[index];
        let corpses = self.units.iter().enumerate().filter(|(_, unit)| {
            unit.agent.is_dead()
                && unit.leaves_corpse
                && unit.distance_to(own) <= range::SPELL_REACH
        });
        let nearest =
            corpses.min_by(|(_, a), (_, b)| a.distance_to(own).total_cmp(&b.distance_to(own)));
        nearest
            .map(|(index, _)| index)
            .filter(|_| !own.is_hostile())
    }

    fn raise(&mut self, index: usize, minion: &Minion) {
        let Some(corpse) = self.corpse_for(index) else {
            return;
        };
        self.units[corpse].leaves_corpse = false;
        let mine = self.minions_of(index);
        let too_many = (mine.len() + 1).saturating_sub(minion.most);
        for oldest in mine.into_iter().take(too_many) {
            self.fell(oldest);
        }
        let own = &self.units[index];
        let more = own.fighter.as_ref().map_or(0, |it| it.spirits_stronger);
        // Consumables of the party help minions too: in five recordings they had 600 health at level 21, not 500, and lost less from
        // hits than their own armor explains
        let lent = own.fighter.as_ref();
        let (armor, points) = lent.map_or((0, 0), |it| (it.lent_armor, it.lent_health));
        let health = minion.health * (100 + more) / 100 + points;
        let state = MinionState {
            master: own.id(),
            born: self.now,
        };
        let (at, plane) = (
            self.units[corpse].agent.position,
            self.units[corpse].agent.plane,
        );
        let id = self.new_id();
        let mut unit = Unit::minion(id, at, state, minion, health);
        if let Some(fighter) = &mut unit.fighter {
            fighter.lent_armor += armor;
        }
        unit.agent.plane = plane;
        self.units.push(unit);
        self.react(index, self.units.len() - 1, When::Creates);
    }

    /// Whether a hex lets this spell fail, and what comes of it.
    pub(super) fn fails_spell(&mut self, index: usize, target: usize) -> bool {
        let is_for_other_side = |world: &Self| world.are_foes(index, target);
        let gives = |it: &Staying| it.stay.gives.contains(&Gives::SpellFails);
        let hex = self.units[index].staying.iter().position(gives);
        let Some(hex) = hex.filter(|_| is_for_other_side(self)) else {
            return false;
        };
        let staying = self.units[index].staying.remove(hex);
        self.units[index].show_staying();
        let by = By {
            index: self.find(staying.by).unwrap_or(index),
            cause: (staying.skill, staying.kind),
        };
        let at = self.units[index].agent.position;
        for (when, deed) in &staying.stay.on {
            if *when == When::SpellFailed {
                self.perform_all(by, Some(index), at, std::slice::from_ref(deed));
            }
        }
        true
    }

    /// Hexes that wait for a skill to be used.
    pub(super) fn after_skill(&mut self, index: usize) {
        self.react(index, index, When::UsesSkill);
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
        if state.is.attacks.is_empty() || unit.next_hit > now {
            return;
        }
        let Some(target) = self.spirits_target(index) else {
            return;
        };
        let away = self.units[target].distance_to(&self.units[index]);
        let flies = Duration::from_secs_f32(away / SPIRIT_SHOT_SPEED);
        let target = self.units[target].id();
        let unit = &mut self.units[index];
        unit.next_hit = now + SPIRIT_ATTACK_TIME;
        unit.swing = Some(Swing {
            target,
            lands: now + SPIRIT_AIMS + flies,
        });
    }

    /// What a spirit has shot arrives, at somebody who is still alive.
    fn spirit_hits(&mut self, index: usize, target: usize) {
        let Some(state) = &self.units[index].spirit else {
            return;
        };
        let (attacks, heals) = (state.is.attacks.clone(), state.is.heals_master);
        let (master, skill) = (state.master, state.skill);
        // It goes on all the same. Of 1,989 such attacks in recordings only 243 hit, and 3,838 of 4,379 with a clear view
        if self.is_hidden(index, target) || self.is_blocked(target) {
            return;
        }
        let by = By {
            index,
            cause: (skill, SkillKind::Attack),
        };
        for does in &attacks {
            self.perform_one(by, target, does, &mut Done::default());
        }
        if let Some(master) = self.find(master).filter(|_| heals > 0) {
            self.heal(master, heals as f32);
        }
        if self.units[target].is_up() {
            self.react(target, target, When::StruckBySpirit);
        }
    }

    /// A foe in range that is fighting. Spirits of foes take whomever foes would.
    fn spirits_target(&mut self, index: usize) -> Option<usize> {
        if self.units[index].is_hostile() {
            return self.whom_foes_attack(index, range::LONGBOW);
        }
        let at = self.units[index].agent.position;
        self.whom_summons_attack(index, |unit| {
            let away = unit.agent.position.distance_to(at);
            unit.can_be_hurt() && unit.is_awake_foe() && away <= range::LONGBOW
        })
    }

    /// Health and energy of somebody who fights by the rules, for the time between two thoughts.
    pub(super) fn recover_by_rules(&mut self, index: usize, calm: Duration) {
        let now = self.now;
        let seconds = THINK.as_secs_f32();
        let unit = &mut self.units[index];
        let Some(fighter) = &unit.fighter else {
            return;
        };
        let (own_pips, energy) = (fighter.health_pips, fighter.energy_pips);
        // Losing health counts as being hurt
        let pips = unit.staying.iter().map(|it| {
            let gives = it.stay.gives.iter().map(|gives| match gives {
                Gives::HealthPips(pips) => *pips,
                _ => 0.0,
            });
            it.stay.condition.map_or(0.0, Condition::pips) + gives.sum::<f32>()
        });
        // One arrow more every 20 seconds. https://wiki.guildwars.com/wiki/Minion
        let ages = unit.minion.as_ref().map_or(0.0, |it| {
            1.0 + ((now - it.born).as_secs_f32() / 20.0).floor()
        });
        let pips = own_pips + pips.sum::<f32>() - ages;
        if pips < 0.0 {
            unit.hurt_at = Some(now);
        }
        // Another arrow every 2 seconds without being hurt, up to 7. https://wiki.guildwars.com/wiki/Health_regeneration
        let rested = unit.hurt_at.map_or(ms(60_000), |at| now - at);
        let rest = match unit.spirit {
            None if rested >= calm && unit.minion.is_none() => {
                (1.0 + (rested - calm).as_secs_f32() / 2.0).floor().min(7.0)
            }
            _ => 0.0,
        };
        let pips = (pips + rest).clamp(-MOST_PIPS, MOST_PIPS);
        unit.health = unit.most_health().min(unit.health + 2.0 * pips * seconds);
        unit.energy = (unit.max_energy as f32).min(unit.energy + energy / 3.0 * seconds);
        // https://wiki.guildwars.com/wiki/Overcast: a point every 3 seconds
        unit.overcast = (unit.overcast - seconds / 3.0).max(0.0);
        if unit.health <= 0.0 {
            self.fell(index);
        }
    }

    /// Takes away what has ended, and does what happens then.
    pub(super) fn end_staying(&mut self) {
        let now = self.now;
        for index in 0..self.units.len() {
            if self.units[index].staying.is_empty() {
                continue;
            }
            let ended: Vec<_> = self.units[index]
                .staying
                .extract_if(.., |it| it.until <= now)
                .collect();
            for staying in ended {
                for (when, deed) in &staying.stay.on {
                    if *when == When::Ends && self.units[index].is_up() {
                        let by = By {
                            index: self.find(staying.by).unwrap_or(index),
                            cause: (staying.skill, staying.kind),
                        };
                        let at = self.units[index].agent.position;
                        self.perform_all(by, Some(index), at, std::slice::from_ref(deed));
                    }
                }
            }
            self.units[index].show_staying();
        }
    }
}

impl Unit {
    /// Fights on the side of the foes.
    pub fn is_hostile(&self) -> bool {
        self.is_foe() || self.spirit.is_some() && self.agent.allegiance == gw_core::Allegiance::Foe
    }

    /// Of the party, a foe, a spirit or a minion, and alive.
    pub fn can_be_hurt(&self) -> bool {
        let others = self.spirit.is_some() || self.minion.is_some();
        self.is_up() && (self.is_party() || self.is_foe() || others)
    }

    fn is_enchanted(&self) -> bool {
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

    fn all_given(&self) -> impl Iterator<Item = Gives> + '_ {
        self.staying
            .iter()
            .flat_map(|it| it.stay.gives.iter().copied())
    }

    fn sum(&self, which: impl Fn(Gives) -> Option<i32>) -> i32 {
        self.all_given().filter_map(which).sum()
    }

    fn most(&self, which: impl Fn(Gives) -> Option<u32>) -> u32 {
        self.all_given().filter_map(which).max().unwrap_or(0)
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
        let less = self.most(|gives| match gives {
            Gives::LessDamage(percent) => Some(percent),
            _ => None,
        });
        1.0 - less.min(100) as f32 / 100.0
    }

    fn is_moving(&self) -> bool {
        self.agent.velocity != (0.0, 0.0)
    }

    /// `more` is what its insignias and attributes add now.
    fn armor(&self, kind: DamageKind, more: i32) -> i32 {
        let own = match &self.fighter {
            Some(fighter) => fighter.armor_of(kind),
            None => 3 * self.level() as i32,
        };
        let given = |gives| match gives {
            Gives::Armor(points) => Some(points),
            Gives::ArmorStanding(points) if !self.is_moving() => Some(points),
            _ => None,
        };
        // https://wiki.guildwars.com/wiki/Armor_calculation: one skill can give more than all together
        let most = self.all_given().filter_map(given).max().unwrap_or(0);
        let most = MOST_ARMOR_FROM_SKILLS.max(most);
        let lent = self.fighter.as_ref().map_or(0, |it| it.lent_armor) + self.sum(given);
        let armor = own + more + lent.min(most);
        // https://wiki.guildwars.com/wiki/Cracked_Armor. It is taken off before the limit counts
        if self.has(Condition::CrackedArmor) && armor > LEAST_CRACKED {
            (own + more + (lent - 20).min(most)).max(LEAST_CRACKED)
        } else {
            armor
        }
    }

    pub(super) fn attack_time(&self) -> Duration {
        let Some(fighter) = &self.fighter else {
            return crate::unit::ATTACK_TIME;
        };
        let slower = self.most(|gives| match gives {
            Gives::SlowerAttack(percent) => Some(percent),
            _ => None,
        });
        let part = 100.0 / (100 + fighter.attacks_faster) as f32;
        fighter
            .attack_time
            .mul_f32(part * (100 + slower) as f32 / 100.0)
    }

    /// Way per second now.
    pub fn speed_now(&self) -> f32 {
        let crippled = if self.has(Condition::Crippled) { 50 } else { 0 };
        let slower = self.most(|gives| match gives {
            Gives::SlowerMove(percent) => Some(percent),
            _ => None,
        });
        let speed = match &self.role {
            Role::Foe { kind, awake: false } => kind.patrol_speed,
            _ => self.speed,
        };
        speed * (100 - slower.max(crippled).min(90)) as f32 / 100.0
    }

    fn has_easy_rituals(&self) -> bool {
        self.all_given().any(|it| it == Gives::EasyRituals)
    }

    pub fn cost_of(&self, slot: usize) -> u32 {
        let Some(slot) = self.skills.get(slot) else {
            return 0;
        };
        let cost = slot.skill.data.energy;
        if slot.skill.kind == SkillKind::Ritual && self.has_easy_rituals() {
            cost.saturating_sub(15).max(cost.min(5))
        } else {
            cost
        }
    }

    pub fn activation_of(&self, skill: &SimSkill) -> Duration {
        let Some(fighter) = &self.fighter else {
            return skill.data.activation;
        };
        let dazed = if self.has(Condition::Dazed) && skill.kind.is_spell() {
            2.0
        } else {
            1.0
        };
        let own = skill.casts_in.unwrap_or(fighter.casts_in);
        skill.data.activation.mul_f32(own * dazed)
    }

    pub fn recharge_of(&self, slot: usize) -> Duration {
        let Some(skill) = self.skills.get(slot).map(|slot| &slot.skill) else {
            return Duration::ZERO;
        };
        let Some(fighter) = &self.fighter else {
            return skill.data.recharge;
        };
        if skill.kind == SkillKind::Ritual && self.has_easy_rituals() {
            return Duration::ZERO;
        }
        let part = skill.recharges_in.unwrap_or(fighter.recharges_in);
        skill.data.recharge.mul_f32(part)
    }

    /// Sets the bits that others see.
    pub fn show_staying(&mut self) {
        const SHOWN: [u32; 5] = [
            Agent::EFFECT_BLEEDING,
            Agent::EFFECT_CONDITION,
            Agent::EFFECT_DEEP_WOUND,
            Agent::EFFECT_POISONED,
            Agent::EFFECT_HEX,
        ];
        let mut bits = 0;
        for staying in &self.staying {
            bits |= match (staying.stay.condition, staying.kind) {
                (Some(Condition::Bleeding), _) => Agent::EFFECT_CONDITION | Agent::EFFECT_BLEEDING,
                (Some(Condition::DeepWound), _) => {
                    Agent::EFFECT_CONDITION | Agent::EFFECT_DEEP_WOUND
                }
                (Some(Condition::Poison), _) => Agent::EFFECT_CONDITION | Agent::EFFECT_POISONED,
                (Some(_), _) => Agent::EFFECT_CONDITION,
                (None, SkillKind::Hex) => Agent::EFFECT_HEX,
                (None, SkillKind::Enchantment) => Agent::EFFECT_ENCHANTED,
                _ => 0,
            };
        }
        let keeps_enchantment = matches!(&self.role, Role::Foe { kind, .. } if kind.enchanted);
        for shown in SHOWN {
            self.agent.effects &= !shown;
        }
        if !keeps_enchantment {
            self.agent.effects &= !Agent::EFFECT_ENCHANTED;
        }
        self.agent.effects |= bits;
    }

    pub fn is_busy(&self, now: Duration) -> bool {
        self.cast.is_some() || self.free_at > now || matches!(self.doing, Doing::Use(..))
    }

    pub fn has_from(&self, skill: gw_core::SkillId, by: Option<AgentId>) -> bool {
        let mut staying = self.staying.iter();
        staying.any(|it| it.skill == skill && by.is_none_or(|by| it.by == by))
    }
}
