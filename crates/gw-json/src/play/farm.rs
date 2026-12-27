//! What farms do: each skill at its moment, and running among foes without fighting back.

use std::time::Duration;

use gw_core::{
    AgentId, Command, Error, HeroIndex, Instance, MapId, Position, Result, SkillSlot, range,
};
use gw_engine::farm::{self, WayOut};
use gw_engine::{Ended, MoveOptions};

use super::stage::Stage;
use crate::format::{Heal, SkillTarget};

/// For a skill on which everything depends.
const FORCE_LIMIT: Duration = Duration::from_secs(20);
/// For a foe to notice the player.
const PULL_LIMIT: Duration = Duration::from_secs(20);
const LOOK_FOR_FOES: Duration = Duration::from_secs(1);
/// Foes that are together do not stay so for long.
const LOOK_WHILE_THEY_COME: Duration = Duration::from_millis(250);
/// So close it goes to an item before it looks around again.
const AT_ITEM: f32 = 150.;

/// A skill that a hero uses at a time of its own, whatever the bot does then.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Later {
    pub due: Duration,
    pub hero: HeroIndex,
    pub slot: SkillSlot,
    pub target: Option<AgentId>,
}

impl Stage<'_> {
    /// Tells the heroes to use the skills whose time has come. Nobody looks whether they do.
    pub(super) fn do_what_is_due(&mut self) -> Result<()> {
        let now = self.session.now();
        let is_due = |later: &mut Later| later.due <= now;
        let due: Vec<_> = self.later.extract_if(.., is_due).collect();
        for Later {
            hero, slot, target, ..
        } in due
        {
            // As with all orders to heroes that did not join
            if let Some(hero) = self.places.find(self.session, hero)? {
                self.session
                    .send(Command::UseHeroSkill { hero, slot, target })?;
            }
        }
        Ok(())
    }

    pub(super) fn leave_outpost(
        &mut self,
        way: &[Position],
        map: MapId,
        back: &[Position],
    ) -> Result<()> {
        // A simulation begins there
        let here = self.read("the map", || self.session.map())?;
        if here.id == map && here.instance == Instance::Explorable {
            return Ok(());
        }
        self.resigns = true;
        self.forget_map();
        farm::leave_outpost(self.session, &WayOut { way, map, back })
    }

    pub(super) fn run_past(
        &mut self,
        points: &[Position],
        precision: f32,
        heal: Option<Heal>,
    ) -> Result<()> {
        for point in points {
            let limit = MoveOptions::default().timeout;
            let options = MoveOptions {
                precision,
                timeout: self.at_most(limit),
            };
            farm::run_to(self.session, *point, &options, &mut || {
                self.keep_up_always()?;
                self.do_what_is_due()?;
                self.heal_if_needed(heal)
            })?;
        }
        Ok(())
    }

    /// Nothing happens while the skill is not recharged.
    fn heal_if_needed(&mut self, heal: Option<Heal>) -> Result<()> {
        let Some(Heal { slot, below }) = heal else {
            return Ok(());
        };
        let me = self.read("the player", || self.session.player())?;
        if me.health < below && !me.is_dead() {
            farm::use_skill(self.session, slot, None, None)?;
        }
        Ok(())
    }

    pub(super) fn run_among(&mut self, at: Position, range: f32) -> Result<()> {
        let middle = farm::middle_of_foes(self.session, at, range)?;
        let middle = middle.ok_or_else(|| Error::Failed("no foes are left".into()))?;
        self.run_past(&[middle], MoveOptions::default().precision, None)
    }

    pub(super) fn pull(&mut self, at: Position, range: f32) -> Result<()> {
        let session = self.session;
        let foes = farm::foes(session, Some(range), Some(at))?;
        let me = self.read("the player", || session.player())?;
        let near = |foe: &gw_core::Agent| foe.distance_to(&me);
        let foe = foes.iter().min_by(|a, b| near(a).total_cmp(&near(b)));
        let nobody = || Error::Failed(format!("there are no foes near {}, {}", at.x, at.y));
        let foe = foe.ok_or_else(nobody)?.id;
        farm::aggro(session, foe, self.at_most(PULL_LIMIT))?;
        Ok(())
    }

    pub(super) fn use_skill(
        &mut self,
        slot: SkillSlot,
        target: SkillTarget,
        wait: Option<Duration>,
        force: bool,
    ) -> Result<()> {
        let session = self.session;
        let target = match target {
            SkillTarget::Player => None,
            SkillTarget::FoeNear(at) => match farm::foes(session, None, Some(at))?.first() {
                Some(foe) => Some(foe.id),
                None => return Ok(()),
            },
        };
        if let Some(limit) = wait {
            farm::use_when_recharged(session, slot, target, self.at_most(limit))?;
        } else if force {
            farm::force_skill(session, slot, target, self.at_most(FORCE_LIMIT))?;
        } else {
            farm::use_skill(session, slot, target, None)?;
        }
        Ok(())
    }

    /// Whether everybody around the player has come this close. Nobody is around: nobody has come.
    fn have_come(&self, range: f32) -> Result<bool> {
        let around = farm::foes(self.session, Some(range::EARSHOT), None)?;
        let close = farm::foes(self.session, Some(range), None)?;
        Ok(!around.is_empty() && close.len() >= around.len())
    }

    pub(super) fn pause(
        &mut self,
        time: Duration,
        while_foes: Option<f32>,
        until_foes: Option<f32>,
    ) -> Result<()> {
        let session = self.session;
        let end = session.now() + self.at_most(time);
        loop {
            self.do_what_is_due()?;
            let left = end.saturating_sub(session.now());
            let is_calm = match while_foes {
                Some(range) => farm::foes(session, Some(range), None)?.is_empty(),
                None => false,
            };
            let have_come = match until_foes {
                Some(range) => self.have_come(range)?,
                None => false,
            };
            if left.is_zero() || is_calm || have_come {
                return Ok(());
            }
            let next = self.later.iter().map(|later| later.due).min();
            let next = next.map_or(left, |due| due.saturating_sub(session.now()));
            let look = match (while_foes, until_foes) {
                (_, Some(_)) => LOOK_WHILE_THEY_COME,
                (Some(_), None) => LOOK_FOR_FOES,
                (None, None) => left,
            };
            session.sleep(left.min(next).min(look))?;
        }
    }

    pub(super) fn open_chests(&mut self, range: f32) -> Result<()> {
        let session = self.session;
        if let Some(looter) = self.looter() {
            looter.chests = true;
            farm::open_chests(looter, session, range, &mut || Ok(()))?;
        }
        Ok(())
    }

    pub(super) fn loot_all(&mut self, rounds: u32) -> Result<Ended> {
        let session = self.session;
        for round in 1..=rounds {
            let Some(looter) = self.looter() else {
                break;
            };
            // Whatever the bot says about the loot of its fights
            looter.loot = true;
            let ended = looter.pick_up_items(session, range::exact::PARTY)?;
            if ended != Ended::Done || round == rounds {
                return Ok(ended);
            }
            // It can lie too far away, so it goes to what is left and looks again
            let left = farm::items_on_ground(session, None)?;
            let Some(item) = left.first() else {
                break;
            };
            self.run_past(&[item.position], AT_ITEM, None)?;
        }
        Ok(Ended::Done)
    }
}
