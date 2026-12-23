//! `gw.skills`: the skill bars.

use std::time::Duration;

use gw_api::consumables::effect_time_left as time_left;
use gw_core::{Command, Error, Member, SkillSlot, SkillbarSlot};
use gw_engine::farm;
use pyo3::prelude::*;

use super::values::{AgentArgument, HeroNumber, Seconds, Skill, SlotNumber};
use super::{Play, read, with};

/// One place on a skill bar, as it was when it was read.
#[pyclass(frozen, module = "gw")]
pub struct Slot(SkillbarSlot);

#[pymethods]
impl Slot {
    /// ID of the skill, None if the place is empty.
    #[getter]
    fn skill(&self) -> Option<u32> {
        self.0.skill.map(|skill| skill.0)
    }

    #[getter]
    fn is_recharged(&self) -> bool {
        self.0.skill.is_some() && self.0.recharged
    }

    #[getter]
    fn adrenaline(&self) -> u32 {
        self.0.adrenaline
    }

    /// The hero does not use it by itself.
    #[getter]
    fn is_disabled(&self) -> bool {
        self.0.disabled
    }

    fn __repr__(&self) -> String {
        match self.0.skill {
            Some(skill) => format!("<Slot with skill {skill}>"),
            None => "<Slot, empty>".into(),
        }
    }
}

fn slot_of(play: &Play, of: Member, slot: SkillSlot) -> gw_core::Result<SkillbarSlot> {
    read(&play.session, |session| {
        Ok(*session.skillbar(of)?.slot(slot))
    })
}

/// The skill bars of the player and the heroes.
#[pymodule(submodule)]
pub mod skills {
    use super::*;

    /// Uses a skill and waits until it is done. False if it is empty, not recharged, or was not seen to be used in time:
    /// within `timeout` seconds, or as long as it needs. Without a target the player is the target.
    #[pyfunction]
    #[pyo3(signature = (slot, target = None, timeout = None))]
    fn use_skill(
        slot: SlotNumber,
        target: Option<AgentArgument>,
        timeout: Option<Seconds>,
    ) -> PyResult<bool> {
        let (target, limit) = (target.map(|target| target.0), timeout.map(|time| time.0));
        with(|play| farm::use_skill(&play.session, slot.0, target, limit))
    }

    /// Tells the player to use a skill, and does not wait or look whether that worked. False if nothing was sent: it is empty or
    /// not recharged, there is not enough energy, or the player is dead. While another one is being
    /// cast, the game uses this one after it. Without a target the player is the target.
    #[pyfunction]
    #[pyo3(signature = (slot, target = None))]
    fn start_skill(slot: SlotNumber, target: Option<AgentArgument>) -> PyResult<bool> {
        let target = target.map(|target| target.0);
        with(|play| farm::start_skill(&play.session, slot.0, target))
    }

    /// Uses a skill, and another one without casting time `delay` seconds later, while the first one is still being cast. False
    /// as for `use_skill`, and only for the first one.
    #[pyfunction]
    #[pyo3(signature = (slot, other, delay, target = None))]
    fn use_skill_with(
        slot: SlotNumber,
        other: SlotNumber,
        delay: Seconds,
        target: Option<AgentArgument>,
    ) -> PyResult<bool> {
        let target = target.map(|target| target.0);
        with(|play| farm::use_skill_with(&play.session, slot.0, target, other.0, delay.0))
    }

    /// Waits until a skill is recharged and uses it at once. False if it was not seen to be used. Raises Error if the player
    /// dies, and Timeout after `timeout` seconds.
    #[pyfunction]
    #[pyo3(signature = (slot, target = None, timeout = Seconds(Duration::from_secs(60))))]
    fn use_when_recharged(
        slot: SlotNumber,
        target: Option<AgentArgument>,
        timeout: Seconds,
    ) -> PyResult<bool> {
        let target = target.map(|target| target.0);
        with(|play| {
            let limit = timeout.0.min(play.time_left());
            farm::use_when_recharged(&play.session, slot.0, target, limit)
        })
    }

    /// Uses a skill again and again until it worked, also while there is not enough energy. False if it was not recharged at the
    /// beginning, or if the foe it is for is dead. Raises Error if the player dies, and CommandLost after `timeout` seconds.
    #[pyfunction]
    #[pyo3(signature = (slot, target = None, timeout = Seconds(Duration::from_secs(20))))]
    fn force_skill(
        slot: SlotNumber,
        target: Option<AgentArgument>,
        timeout: Seconds,
    ) -> PyResult<bool> {
        let target = target.map(|target| target.0);
        with(|play| {
            let limit = timeout.0.min(play.time_left());
            farm::force_skill(&play.session, slot.0, target, limit)
        })
    }

    /// Makes a hero use a skill and waits until it is done. False if it was not ready, or was not seen to be used in the time
    /// it needs. Without a target the hero is the target.
    #[pyfunction]
    #[pyo3(signature = (hero, slot, target = None))]
    fn use_hero_skill(
        hero: HeroNumber,
        slot: SlotNumber,
        target: Option<AgentArgument>,
    ) -> PyResult<bool> {
        let target = target.map(|target| target.0);
        with(|play| match play.hero(hero.0)? {
            Some(hero) => farm::use_hero_skill(&play.session, hero, slot.0, target),
            None => Ok(false),
        })
    }

    /// Tells a hero to use a skill, and does not wait or look whether it does.
    #[pyfunction]
    #[pyo3(signature = (hero, slot, target = None))]
    fn start_hero_skill(
        hero: HeroNumber,
        slot: SlotNumber,
        target: Option<AgentArgument>,
    ) -> PyResult<()> {
        let (slot, target) = (slot.0, target.map(|target| target.0));
        with(|play| match play.hero(hero.0)? {
            Some(hero) => play
                .session
                .send(Command::UseHeroSkill { hero, slot, target }),
            None => Ok(()),
        })
    }

    /// Whether the player or a hero has the effect of a skill, given by its name or ID.
    #[pyfunction]
    #[pyo3(signature = (skill, hero = None))]
    fn has_effect(skill: Skill, hero: Option<HeroNumber>) -> PyResult<bool> {
        with(|play| {
            let Some(of) = play.member(hero.map(|hero| hero.0))? else {
                return Ok(false);
            };
            let effects = read(&play.session, |session| session.effects(of))?;
            Ok(effects.iter().any(|effect| effect.skill == skill.0))
        })
    }

    /// Seconds that the effect of a skill still lasts, 0 if it is not there.
    #[pyfunction]
    #[pyo3(signature = (skill, hero = None))]
    fn effect_time_left(skill: Skill, hero: Option<HeroNumber>) -> PyResult<f64> {
        with(|play| {
            let Some(of) = play.member(hero.map(|hero| hero.0))? else {
                return Ok(0.0);
            };
            let left = read(&play.session, |session| time_left(session, of, skill.0))?;
            Ok(left.unwrap_or_default().as_secs_f64())
        })
    }

    /// Enchantments that the player or a hero keeps up: the ID of each skill, and the ID of the agent that has it.
    #[pyfunction]
    #[pyo3(signature = (hero = None))]
    fn maintained(hero: Option<HeroNumber>) -> PyResult<Vec<(u32, u32)>> {
        with(|play| {
            let Some(of) = play.member(hero.map(|hero| hero.0))? else {
                return Ok(Vec::new());
            };
            let kept = read(&play.session, |session| session.maintained(of))?;
            Ok(kept.iter().map(|one| (one.skill.0, one.target.0)).collect())
        })
    }

    /// Ends an enchantment that the player maintains on the target, and looks whether it is gone. False if there is none.
    /// Raises CommandLost if it stays. Without a target the player is the target.
    #[pyfunction]
    #[pyo3(signature = (skill, target = None))]
    fn drop_enchantment(skill: Skill, target: Option<AgentArgument>) -> PyResult<bool> {
        let target = target.map(|target| target.0);
        with(|play| gw_api::orders::drop_enchantment(&play.session, skill.0, target))
    }

    /// Whether a skill of the player or of a hero can be used again.
    #[pyfunction]
    #[pyo3(signature = (slot, hero = None))]
    fn is_recharged(slot: SlotNumber, hero: Option<HeroNumber>) -> PyResult<bool> {
        with(|play| match play.member(hero.map(|hero| hero.0))? {
            Some(of) => Ok(Slot(slot_of(play, of, slot.0)?).is_recharged()),
            None => Ok(false),
        })
    }

    /// The 8 places of the player or of a hero. Slot 1 is the first in the list.
    #[pyfunction]
    #[pyo3(signature = (hero = None))]
    fn skillbar(hero: Option<HeroNumber>) -> PyResult<Vec<Slot>> {
        with(|play| {
            let of = play.member(hero.map(|hero| hero.0))?;
            let of = of.ok_or_else(|| Error::Failed("this hero did not join".into()))?;
            let bar = read(&play.session, |session| session.skillbar(of))?;
            Ok(bar.slots.into_iter().map(Slot).collect())
        })
    }
}
