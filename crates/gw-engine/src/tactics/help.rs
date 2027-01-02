//! Heals and revives the party when no foe is near.

use std::collections::HashSet;
use std::time::Duration;

use gw_core::{Agent, AgentId, AgentKind, Allegiance, Command, Member, Position, range};

use super::play::{Skills, Turn};
use super::rules::{Aim, SkillRule};
use crate::combat::Fighter;
use crate::survival::can_hero_or_henchman_revive;
use crate::targets::{Leash, nearest_enemy};
use crate::watch::{self, View};

/// Longest time for healing.
const LONGEST_HELP: Duration = Duration::from_secs(20);
/// The dead are left behind if nobody was revived for this time, or after the longer one in any case.
const NOBODY_REVIVED: Duration = Duration::from_secs(30);
const LONGEST_REVIVING: Duration = Duration::from_secs(3 * 60);
/// The dead further away are not gone back for.
const FURTHEST: f32 = range::SPIRIT;
/// So close to the dead that every skill reaches them. The heroes come along with the player.
const CLOSE: f32 = 900.0;
/// The player gets ready for a foe that is this close. A fight usually begins half as far away.
const GETS_READY: f32 = range::SPIRIT;
/// The part of all energy that is left for the fight then. What is spent earlier comes back on the way.
const KEEPS: f32 = 0.6;
const PAUSE: Duration = Duration::from_millis(250);
/// Times the player stood still before it tries to get around something.
const BLOCKED: u32 = 3;
const DETOUR_PAUSE: Duration = Duration::from_secs(1);

/// The dead of the party around the player, the nearest first, without those that were given up.
pub(crate) fn fallen<'a>(view: &'a View, given_up: &HashSet<AgentId>) -> Vec<&'a Agent> {
    let is_fallen = |agent: &&Agent| {
        agent.kind == AgentKind::Living
            && agent.allegiance == Allegiance::Team
            && agent.is_dead()
            && agent.id != view.me.id
            && agent.distance_to(&view.me) <= FURTHEST
            && !given_up.contains(&agent.id)
    };
    let mut fallen: Vec<_> = view.agents.iter().filter(is_fallen).collect();
    fallen.sort_by(|a, b| a.distance_to(&view.me).total_cmp(&b.distance_to(&view.me)));
    fallen
}

impl Fighter<'_> {
    /// Revives the dead if somebody can, outside a fight. False if there was nothing to do.
    pub(crate) fn revive_fallen(
        &mut self,
        view: &View,
        leash: Option<Leash>,
    ) -> watch::Result<bool> {
        if self.options.rules.is_none()
            || view.me.is_dead()
            || fallen(view, &self.left_dead).is_empty()
            || !self.can_revive(view)?
        {
            return Ok(false);
        }
        self.help_party(leash)?;
        Ok(true)
    }

    /// Heals and revives the party by the rules. Goes to the dead, also so that the heroes can revive them, and then back.
    ///
    /// Ends when nobody is in need, after some time, or when foes come. Does nothing without rules.
    pub(crate) fn help_party(&mut self, leash: Option<Leash>) -> watch::Result<()> {
        let Some(book) = self.options.rules.clone() else {
            return Ok(());
        };
        let watch = self.watch;
        let session = watch.session;
        let start = session.now();
        let from = watch.me()?.position;
        let mut dead = 0;
        let mut changed_at = start;
        let mut stood = 0;
        loop {
            let view = watch.look()?;
            if self.is_disturbed(&view, leash) {
                return Ok(());
            }
            let now = session.now();
            self.left_dead.retain(|id| {
                let mut agents = view.agents.iter();
                agents.any(|agent| agent.id == *id && agent.is_dead())
            });
            let fallen = fallen(&view, &self.left_dead);
            if fallen.len() < dead {
                changed_at = now;
            }
            if fallen.len() > dead {
                session.info(format!("Dead in the party: {}", fallen.len()));
                if dead == 0 {
                    changed_at = now;
                }
            }
            dead = fallen.len();
            let is_reviving = dead > 0 && self.can_revive(&view)?;
            if is_reviving
                && (now.saturating_sub(changed_at) > NOBODY_REVIVED
                    || now.saturating_sub(start) > LONGEST_REVIVING)
            {
                session.warn("Going on without the dead: nobody revived them in time");
                self.left_dead.extend(fallen.iter().map(|agent| agent.id));
                continue;
            }

            let has_time = now.saturating_sub(start) <= LONGEST_HELP;
            let bar = watch.read(|| session.skillbar(Member::Player))?;
            let mut turn = Turn::Idle;
            if book.is_for(&bar) && (has_time || is_reviving) {
                let mut skills = watch.read(|| Skills::read(session, &book, &bar))?;
                let helps = |rule: &SkillRule| rule.helps_after_fights();
                turn = match self.drops_ashes(&skills, &bar, &view, None)? {
                    true => Turn::Used,
                    false => {
                        skills.list.retain(|(.., rule)| helps(rule.get()));
                        self.use_best(&skills, &bar, &view, None)?
                    }
                };
            }
            match (turn, fallen.first()) {
                (Turn::Used, _) => {}
                (_, Some(nearest)) if is_reviving => {
                    if nearest.distance_to(&view.me) > CLOSE {
                        self.step_to(nearest.position, &mut stood)?;
                    } else {
                        session.sleep(PAUSE)?;
                    }
                }
                (Turn::Waiting, _) if has_time => session.sleep(PAUSE)?,
                _ => break,
            }
        }

        // The way was planned from there
        let start = session.now();
        while session.now().saturating_sub(start) < NOBODY_REVIVED {
            let view = watch.look()?;
            if view.me.position.distance_to(from) <= range::NEARBY
                || self.is_disturbed(&view, leash)
            {
                break;
            }
            self.step_to(from, &mut stood)?;
        }
        Ok(())
    }

    /// Brings the spirits of the player along before they are too far away for it. False if there was nothing to do.
    pub(crate) fn bring_spirits(&mut self, view: &View) -> watch::Result<bool> {
        let Some(book) = self.options.rules.clone() else {
            return Ok(false);
        };
        let session = self.watch.session;
        self.memory.spirits.look(&view.agents, session.now());
        if view.me.is_dead() || !self.memory.spirits.are_leaving(&view.me, &view.agents) {
            return Ok(false);
        }
        let bar = self.watch.read(|| session.skillbar(Member::Player))?;
        if !book.is_for(&bar) {
            return Ok(false);
        }
        let mut skills = self.watch.read(|| Skills::read(session, &book, &bar))?;
        let calls = |rule: &SkillRule| rule.calls_spirits();
        skills.list.retain(|(.., rule)| calls(rule.get()));
        Ok(self.use_best(&skills, &bar, view, None)? == Turn::Used)
    }

    /// Uses a skill that is better used just before a fight than in it, such as an enchantment that lasts. False if there was nothing to
    /// do.
    pub(crate) fn get_ready(&mut self, view: &View) -> watch::Result<bool> {
        let Some(book) = self.options.rules.clone() else {
            return Ok(false);
        };
        let session = self.watch.session;
        self.memory.losses.look(&view.agents, session.now());
        let foe = nearest_enemy(&view.agents, &view.me, None);
        let foe = foe.filter(|foe| foe.distance_to(&view.me) <= GETS_READY);
        let Some(foe) = foe.filter(|_| !view.me.is_dead()) else {
            return Ok(false);
        };
        let bar = self.watch.read(|| session.skillbar(Member::Player))?;
        if !book.is_for(&bar) {
            return Ok(false);
        }
        let mut skills = self.watch.read(|| Skills::read(session, &book, &bar))?;
        let mut rules = skills.list.iter().map(|(.., rule)| rule.get());
        if !rules.any(|rule| rule.is_used && rule.is_for_before_fights()) {
            return Ok(false);
        }
        skills.before_fight = Some(view.me.energy_points() - KEEPS * view.me.max_energy as f32);
        let turn = self.use_best(&skills, &bar, view, Some(foe))?;
        Ok(matches!(turn, Turn::Used | Turn::Shouted))
    }

    fn is_disturbed(&self, view: &View, leash: Option<Leash>) -> bool {
        view.me.is_dead() || self.is_to_cut_short() || self.has_foes(view, leash)
    }

    /// The player or somebody else in the party has a skill for it that is not used up.
    fn can_revive(&self, view: &View) -> watch::Result<bool> {
        let session = self.watch.session;
        if let Some(book) = &self.options.rules {
            let bar = self.watch.read(|| session.skillbar(Member::Player))?;
            if book.is_for(&bar) {
                let skills = self.watch.read(|| Skills::read(session, book, &bar))?;
                let is_able = skills.list.iter().any(|(slot, _, _, skill, rule)| {
                    let rule = rule.get();
                    let is_used_up = !bar.slot(*slot).recharged && skill.recharge.is_zero();
                    rule.is_used && rule.aim() == Aim::DeadAlly && !is_used_up
                });
                if is_able {
                    return Ok(true);
                }
            }
        }
        self.watch
            .read(|| can_hero_or_henchman_revive(session, view))
    }

    /// Walks a little, and around something if the player has stood still for a while.
    fn step_to(&mut self, to: Position, stood: &mut u32) -> watch::Result<()> {
        let watch = self.watch;
        watch.send(Command::Move(to))?;
        watch.session.sleep(PAUSE)?;
        if watch.me()?.is_moving() {
            *stood = 0;
            return Ok(());
        }
        *stood += 1;
        if *stood > BLOCKED {
            *stood = 0;
            let beside = self.around.next(to, range::AREA * 1.5);
            watch.send(Command::Move(beside))?;
            watch.session.sleep(DETOUR_PAUSE)?;
        }
        Ok(())
    }
}
