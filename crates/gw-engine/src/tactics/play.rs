//! Reads what a decision needs, uses the skill, and looks whether it worked.

use std::collections::HashMap;
use std::time::Duration;

use gw_core::{
    Agent, AgentId, Command, Member, Result, Session, Skill, SkillId, SkillSlot, Skillbar, range,
};
use gw_data::skills;

use super::decide::{Choice, Decision, Place, Scene, decide};
use super::rules::{Aim, Combo, Kind, RuleBook, SkillRule};
use super::spirits::Spirits;
use super::swaps::{Hands, is_away, waits_for_foe};
use crate::combat::{Fighter, cast_time, is_living_foe};
use crate::movement::approach;
use crate::targets::{Leash, is_within};
use crate::watch::{self, View, Watch};

const COMMAND_PAUSE: Duration = Duration::from_millis(100);
const LOOK_PAUSE: Duration = Duration::from_millis(50);
/// The attack goes on by itself. It is sent again in case it got lost, or something else has ended it.
const ATTACK_AGAIN: Duration = Duration::from_millis(1_500);
/// On top of the time that a skill takes: the one before it may have to end first.
const LATE: Duration = Duration::from_millis(1_000);
/// Longest time to walk up to a target for one skill.
const LONGEST_WALK: Duration = Duration::from_secs(4);
const WALKING_SPEED: f32 = 288.0;
/// A combo point is seen so long after an attack at the latest, or after something that may have to fly.
const HIT_LIMIT: Duration = Duration::from_millis(600);
const FLIGHT_LIMIT: Duration = Duration::from_millis(1_500);
/// A foe on which an attack failed counts as blocking for this time.
const BLOCKING_TIME: Duration = Duration::from_secs(8);
/// A skill that did not work is left out for this time.
const REST: Duration = Duration::from_secs(5);
/// It is left out twice as long after each failure in a row, up to this one.
const MOST_FAILURES: u32 = 4;
const ATTACK_REST: Duration = Duration::from_secs(1);
/// The reasons for using nothing are told again after this time at the earliest.
const TELL_PAUSE: Duration = Duration::from_secs(3);

/// After a skill was used, the game shows so much later at the latest that it recharges.
const SHOWN_LATE: Duration = Duration::from_millis(400);

/// What is remembered from one decision to the next, and from one fight to the next.
#[derive(Debug, Default)]
pub(crate) struct Memory {
    used_at: HashMap<SkillId, Duration>,
    used_on: HashMap<(SkillId, AgentId), Duration>,
    resting: HashMap<SkillId, Duration>,
    /// How often in a row a skill did not work.
    failures: HashMap<SkillId, u32>,
    blocking: HashMap<AgentId, Duration>,
    /// The spirits that the player has made.
    pub(super) spirits: Spirits,
    pub(super) hands: Hands,
    /// The last reasons for using nothing, and when they were told.
    told: Option<(Duration, String)>,
}

/// The skills of a bar with their rules.
pub(super) struct Skills<'a> {
    pub(super) list: Vec<(SkillSlot, SkillId, &'static str, Skill, Rule<'a>)>,
    book: &'a RuleBook,
}

/// A rule from a file, or the one for skills without any.
pub(super) enum Rule<'a> {
    File(&'a SkillRule),
    None(Box<SkillRule>),
}

impl Rule<'_> {
    pub(super) fn get(&self) -> &SkillRule {
        match self {
            Self::File(rule) => rule,
            Self::None(rule) => rule,
        }
    }
}

fn name_of(id: SkillId) -> &'static str {
    skills::info(id).map_or("Unknown skill", |skill| skill.name)
}

impl<'a> Skills<'a> {
    pub(super) fn read(session: &Session, book: &'a RuleBook, bar: &Skillbar) -> Result<Self> {
        let build = book.build_for(bar);
        let mut list = Vec::new();
        for slot in SkillSlot::all() {
            let Some(id) = bar.slot(slot).skill else {
                continue;
            };
            let rule = match book.rule(id, build) {
                Some(rule) => Rule::File(rule),
                None => Rule::None(Box::new(SkillRule::without_file())),
            };
            list.push((slot, id, name_of(id), session.skill(id)?, rule));
        }
        Ok(Self { list, book })
    }

    fn has_item_spell(&self) -> bool {
        let mut rules = self.list.iter().map(|(.., rule)| rule.get());
        rules.any(|rule| rule.kind == Kind::ItemSpell)
    }
}

/// A line for each skill of the player: its rule, and what the game itself says about its combo. Empty if there are no rules for
/// this bar.
pub fn overview(session: &Session, book: &RuleBook) -> Result<Vec<String>> {
    let bar = session.skillbar(Member::Player)?;
    if !book.is_for(&bar) {
        return Ok(Vec::new());
    }
    let skills = Skills::read(session, book, &bar)?;
    let mut lines = Vec::new();
    if let Some(build) = book.build_for(&bar) {
        lines.push(format!("Rules of the build \"{}\" are used", build.name));
    }
    for (slot, _, name, skill, rule) in &skills.list {
        let what = match rule {
            Rule::None(_) => "no rule, used on the foe when nothing else is ready".to_owned(),
            Rule::File(rule) if !rule.is_used => "switched off in its rule".to_owned(),
            Rule::File(rule) => {
                let mut what = format!("{:?}, priority {}", rule.kind, rule.priority);
                if !rule.requires.combo.is_empty() {
                    let names: Vec<_> = rule
                        .requires
                        .combo
                        .iter()
                        .map(|combo| combo.name())
                        .collect();
                    what += &format!(", needs combo {}", names.join(" or "));
                }
                what
            }
        };
        let mut line = format!("Skill {} {name}: {what}", slot.number());
        if skill.combo != 0 || skill.combo_needed != 0 {
            line += &format!(
                " (game: combo {}, needs {})",
                skill.combo, skill.combo_needed
            );
        }
        lines.push(line);
    }
    Ok(lines)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Turn {
    Used,
    /// Somebody is in need, but no skill for it is ready.
    Waiting,
    Idle,
}

/// What became of a skill.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Used {
    Done,
    /// The game did not begin with it, or never came to its end.
    Failed,
    /// The target died, or the fight is over.
    Broken,
}

impl Fighter<'_> {
    /// Fights one foe by the rules, until it or the player is dead, or it has run away. False if there are no rules for the
    /// skills of the player.
    ///
    /// Goes on with whatever the game has as target, so a target chosen by the user counts.
    pub(crate) fn use_rules(
        &mut self,
        book: &RuleBook,
        target: &Agent,
        leash: Option<Leash>,
        end: Duration,
    ) -> watch::Result<bool> {
        let watch = self.watch;
        let session = watch.session;
        let bar = watch.read(|| session.skillbar(Member::Player))?;
        if !book.is_for(&bar) {
            return Ok(false);
        }
        let mut skills = watch.read(|| Skills::read(session, book, &bar))?;
        let mut known = bar;
        let left = end.saturating_sub(session.now());
        approach(watch, target, left, &mut self.around)?;

        let mut attacked: Option<(AgentId, Duration)> = None;
        let mut target = self.agent(target.id)?;
        while let Some(foe) = target.filter(is_living_foe) {
            if session.now() > end {
                break;
            }
            // Whoever holds the ashes of an item spell cannot attack
            let is_holding = skills.has_item_spell() && watch.me()?.weapon_type == 0;
            let is_due = !is_holding
                && attacked.is_none_or(|(id, at)| {
                    id != foe.id || session.now().saturating_sub(at) >= ATTACK_AGAIN
                });
            if is_due {
                watch.send(Command::Attack(foe.id))?;
                session.sleep_with_ping(COMMAND_PAUSE)?;
                attacked = Some((foe.id, session.now()));
            }

            let view = watch.look()?;
            if view.me.is_dead() || self.ends_early(&view) {
                break;
            }
            // Again, because it may have died or been hit since
            let foe = view.agents.iter().find(|agent| agent.id == foe.id);
            if let Some(foe) = foe.filter(|foe| is_living_foe(foe)) {
                let bar = watch.read(|| session.skillbar(Member::Player))?;
                let has_changed = |known: &Skillbar| {
                    let ids = |bar: &Skillbar| bar.slots.map(|slot| slot.skill);
                    ids(&bar) != ids(known)
                };
                if has_changed(&known) {
                    skills = watch.read(|| Skills::read(session, book, &bar))?;
                    known = bar.clone();
                }
                let turn = self.use_best(&skills, &bar, &view, Some(foe))?;
                if turn != Turn::Used {
                    session.sleep_with_ping(COMMAND_PAUSE)?;
                }
            }

            target = self.current_target()?;
            if watch.me()?.is_dead() {
                break;
            }
            if let Some(foe) = &target
                && !foe.is_dead()
                && !is_within(leash, foe)
            {
                session.info("A foe ran away, not chasing it");
                watch.send(Command::CancelAction)?;
                break;
            }
        }
        Ok(true)
    }

    /// Decides and uses the skill. Without a foe it is only about helping the party.
    pub(super) fn use_best(
        &mut self,
        skills: &Skills,
        bar: &Skillbar,
        view: &View,
        foe: Option<&Agent>,
    ) -> watch::Result<Turn> {
        let watch = self.watch;
        let now = watch.session.now();
        self.memory.blocking.retain(|_, until| *until > now);
        self.memory.resting.retain(|_, until| *until > now);
        self.memory.spirits.look(&view.agents, now);
        let effects = effects(watch)?;
        let swaps = skills.book.swaps();
        let is_away = foe.is_some_and(|foe| is_away(&view.me, foe, &effects));
        let places: Vec<_> = skills
            .list
            .iter()
            .map(|(slot, id, name, skill, rule)| {
                let used_at = self.memory.used_at.get(id).copied();
                let state = bar.slot(*slot);
                Place {
                    slot: *slot,
                    name,
                    rule: rule.get(),
                    skill,
                    recharged: state.recharged,
                    adrenaline: state.adrenaline,
                    ready_in: used_at.map(|at| (at + skill.recharge).saturating_sub(now)),
                    is_resting: self.memory.resting.contains_key(id),
                    is_too_far: is_away && waits_for_foe(swaps, *id, rule.get().kind),
                    used_at,
                }
            })
            .collect();
        let scene = Scene {
            me: &view.me,
            foe: foe.unwrap_or(&view.me),
            agents: &view.agents,
            effects,
            blocking: self.memory.blocking.keys().copied().collect(),
            used_on: &self.memory.used_on,
            now,
            made: self.memory.spirits.made(),
            book: skills.book,
        };
        let mut hands = self.memory.hands;
        let wanted = self.wanted_set(&mut hands, &places, &scene)?;
        self.memory.hands = hands;
        if let Some(set) = wanted {
            self.takes(set)?;
            // Energy and health are others now
            return Ok(Turn::Used);
        }
        let decision = decide(&places, &scene);
        let Some(choice) = &decision.choice else {
            let Some(foe) = foe else {
                return Ok(match scene.is_help_needed(&places) {
                    true => Turn::Waiting,
                    false => Turn::Idle,
                });
            };
            self.tell_reasons(&places, &decision, foe);
            return Ok(Turn::Idle);
        };
        self.memory.told = None;
        let place = &places[choice.index];
        let target = view.agents.iter().find(|agent| agent.id == choice.target);
        let target = target.unwrap_or(&view.me);
        self.tell_choice(place, choice, &scene, target);

        let is_calling = place.rule.makes_spirits();
        let used = self.use_place(place, target)?;
        let now = watch.session.now();
        if is_calling && used == Used::Done {
            let reach = place.rule.spirit_reach.unwrap_or(range::exact::SPELL);
            (self.memory.spirits).called(place.skill.id, reach, &view.me, &view.agents, now);
        }
        match used {
            Used::Broken => return Ok(Turn::Used),
            Used::Failed => {
                let rest = match place.rule.kind.is_attack() {
                    true => ATTACK_REST,
                    // For example no corpse, or no pet: each time it is tried again later
                    false => {
                        let failures = self.memory.failures.entry(place.skill.id).or_default();
                        *failures = (*failures + 1).min(MOST_FAILURES);
                        REST * 2u32.pow(*failures - 1)
                    }
                };
                self.memory.resting.insert(place.skill.id, now + rest);
                watch.session.debug(format!(
                    "{} did not work: the game did not use it in time",
                    place.name
                ));
                return Ok(Turn::Used);
            }
            Used::Done => {
                self.memory.failures.remove(&place.skill.id);
                self.memory.used_at.insert(place.skill.id, now);
                (self.memory.used_on).insert((place.skill.id, target.id), now);
                if let Some(spreads) = place.rule.spreads {
                    let foes = view.agents.iter().filter(|agent| is_living_foe(agent));
                    let reached = foes.filter(|foe| foe.distance_to(target) <= spreads);
                    let reached = reached.map(|foe| ((place.skill.id, foe.id), now));
                    self.memory.used_on.extend(reached);
                }
            }
        }
        match place.rule.step() {
            Some(step) => self.see_hit(place, step, target)?,
            None => watch.session.sleep_with_ping(COMMAND_PAUSE)?,
        }
        Ok(Turn::Used)
    }

    /// Uses a skill and waits until it is done.
    // Utils.au3: UseSkillEx, but with the time to walk up to the target, and it notices a target that died
    fn use_place(&self, place: &Place, target: &Agent) -> watch::Result<Used> {
        let watch = self.watch;
        let session = watch.session;
        let me = watch.me()?;
        let ping = session.ping().unwrap_or_default();
        let reach = match place.rule.kind.is_attack() {
            true => range::exact::TOUCH,
            false => place.rule.range.unwrap_or(range::exact::SPELL),
        };
        let away = (target.distance_to(&me) - reach).max(0.0);
        let walk = Duration::from_secs_f32(away / WALKING_SPEED).min(LONGEST_WALK);
        let limit =
            cast_time(session, place.skill) + place.skill.aftercast + 2 * ping + LATE + walk;

        watch.send(Command::UseSkill {
            slot: place.slot,
            target: Some(target.id),
        })?;
        let start = session.now();
        let mut has_begun = false;
        // Since when the player does nothing any more, though the skill does not recharge
        let mut stopped_at = None;
        loop {
            session.sleep(LOOK_PAUSE)?;
            let me = watch.me()?;
            if me.is_dead() || self.is_to_cut_short() {
                return Ok(Used::Broken);
            }
            let bar = watch.read(|| session.skillbar(Member::Player))?;
            let is_recharging = !bar.slot(place.slot).recharged;
            has_begun |= is_recharging || me.skill == Some(place.skill.id);
            // Some skills have no recharge
            let is_over = is_recharging || place.skill.recharge.is_zero();
            if has_begun && is_over && !me.is_casting() {
                return Ok(Used::Done);
            }
            if has_begun && !me.is_casting() {
                let since = *stopped_at.get_or_insert(session.now());
                if session.now().saturating_sub(since) > 2 * ping + SHOWN_LATE {
                    // The game stops it if the target dies, and then it does not recharge
                    let is_for_foe = matches!(
                        place.rule.aim(),
                        Aim::Foe | Aim::AnyFoe | Aim::MostGroupedFoe
                    );
                    let target = self.agent(target.id)?;
                    let is_dead = is_for_foe && target.is_none_or(|agent| agent.is_dead());
                    return Ok(if is_dead { Used::Broken } else { Used::Failed });
                }
            } else {
                stopped_at = None;
            }
            let is_gone = |agent: Option<Agent>| agent.is_none_or(|agent| agent.is_dead());
            if !has_begun && !target.is_dead() && is_gone(self.agent(target.id)?) {
                return Ok(Used::Broken);
            }
            if session.now().saturating_sub(start) > limit {
                return Ok(if has_begun && is_over {
                    Used::Done
                } else {
                    Used::Failed
                });
            }
        }
    }

    /// Waits until the foe shows the combo point that the skill gives. If it does not, the attack has missed or was blocked.
    fn see_hit(&mut self, place: &Place, step: Combo, target: &Agent) -> watch::Result<()> {
        let watch = self.watch;
        let session = watch.session;
        let ping = session.ping().unwrap_or_default();
        let limit = ping
            + match place.rule.kind.is_attack() {
                true => HIT_LIMIT,
                false => FLIGHT_LIMIT,
            };
        let start = session.now();
        let shown = loop {
            let Some(foe) = self.agent(target.id)?.filter(is_living_foe) else {
                return Ok(());
            };
            if Combo::of(foe.last_strike) == Some(step) {
                self.memory.blocking.remove(&target.id);
                return Ok(());
            }
            if session.now().saturating_sub(start) >= limit {
                break foe.last_strike;
            }
            session.sleep(LOOK_PAUSE)?;
        };
        let is_blind = effects(watch)?
            .iter()
            .any(|(effect, _)| *effect == super::decide::BLIND);
        let why = if is_blind {
            "the player is blind"
        } else if place.rule.kind.is_attack() && !place.rule.unblockable {
            let until = session.now() + BLOCKING_TIME;
            self.memory.blocking.insert(target.id, until);
            "the foe counts as blocking for a while"
        } else {
            "it was missed or out of reach"
        };
        session.debug(format!(
            "{} did not land on foe {}: its combo point is {}, not {}. {why}",
            place.name,
            target.id,
            combo_text(shown),
            step.name()
        ));
        Ok(())
    }

    fn tell_choice(&self, place: &Place, choice: &Choice, scene: &Scene, target: &Agent) {
        let me = scene.me;
        let whom = match target.id == me.id {
            true => "the player".to_owned(),
            false => format!(
                "{} at {:.0} % health, combo point {}{}",
                target.id,
                target.health * 100.0,
                combo_text(target.last_strike),
                states_text(target, scene.blocking.contains(&target.id)),
            ),
        };
        let blind = if scene.is_blind() { ", blind" } else { "" };
        self.watch.session.debug(format!(
            "{} (priority {}) on {whom}. Player: {:.0} % health, {:.0} energy{blind}",
            place.name,
            choice.priority,
            me.health * 100.0,
            me.energy_points(),
        ));
    }

    /// Only when the reasons are others than before, and not too often.
    fn tell_reasons(&mut self, places: &[Place], decision: &Decision, foe: &Agent) {
        let session = self.watch.session;
        let reasons = decision.others.iter();
        let reasons: Vec<_> = reasons
            .map(|(index, why)| format!("{}: {why}", places[*index].name))
            .collect();
        let text = format!(
            "Only attacking, combo point {}{}. {}",
            combo_text(foe.last_strike),
            states_text(foe, self.memory.blocking.contains_key(&foe.id)),
            reasons.join("; ")
        );
        let now = session.now();
        let is_known =
            self.memory.told.as_ref().is_some_and(|(at, before)| {
                *before == text || now.saturating_sub(*at) < TELL_PAUSE
            });
        if !is_known {
            session.debug(text.clone());
            self.memory.told = Some((now, text));
        }
    }
}

/// The effects on the player, and how long they still last.
fn effects(watch: &Watch) -> watch::Result<Vec<(SkillId, Option<Duration>)>> {
    let session = watch.session;
    let (effects, now) =
        watch.read(|| Ok((session.effects(Member::Player)?, session.instance_time()?)))?;
    let left = effects.iter().map(|effect| {
        let end = effect.duration.map(|duration| effect.began + duration);
        (effect.skill, end.map(|end| end.saturating_sub(now)))
    });
    Ok(left.collect())
}

fn combo_text(strike: Option<gw_core::Strike>) -> String {
    match (Combo::of(strike), strike) {
        (Some(combo), _) => combo.name().into(),
        (None, strike) => format!("unknown ({strike:?})"),
    }
}

/// What can be seen of a target, for the log.
fn states_text(agent: &Agent, is_blocking: bool) -> String {
    let states = [
        (agent.has_effect(Agent::EFFECT_HEX), "hexed"),
        (agent.has_effect(Agent::EFFECT_ENCHANTED), "enchanted"),
        (agent.has_effect(Agent::EFFECT_CONDITION), "conditioned"),
        (agent.is_knocked_down(), "knocked down"),
        (agent.is_casting(), "casting"),
        (is_blocking, "blocking"),
    ];
    let seen = states.iter().filter(|(is_so, _)| *is_so);
    seen.map(|(_, name)| format!(", {name}")).collect()
}
