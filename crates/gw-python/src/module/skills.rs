//! `gw.skills`: the skill bars.

use std::time::Duration;

use gw_core::{Command, Member, SkillSlot, SkillbarSlot};
use pyo3::prelude::*;

use super::values::{AgentArgument, HeroNumber, Seconds, SlotNumber, member};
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

const LOOK_AGAIN: Duration = Duration::from_millis(50);

/// True once the skill was seen to be used: nobody is using it any more, and it recharges.
///
/// The original looks for the energy cost in a wrong place, so its check never stops a skill. It is left out here.
// Utils.au3: UseSkillExNew
fn use_skill_and_wait(
    play: &Play,
    slot: SkillSlot,
    target: Option<AgentArgument>,
    timeout: Duration,
) -> gw_core::Result<bool> {
    let session = &play.session;
    let me = || read(session, |session| session.player());
    let is_ready = || -> gw_core::Result<bool> {
        let place = slot_of(play, Member::Player, slot)?;
        Ok(place.skill.is_some() && place.recharged)
    };
    if me()?.is_dead() || !is_ready()? {
        return Ok(false);
    }
    session.send(Command::UseSkill {
        slot,
        target: target.map(|target| target.0),
    })?;
    let start = session.now();
    loop {
        let me = me()?;
        if !me.is_casting() && !is_ready()? {
            return Ok(true);
        }
        // The original waits on for a dead player
        if me.is_dead() || session.now().saturating_sub(start) > timeout {
            return Ok(false);
        }
        session.sleep(LOOK_AGAIN)?;
    }
}

/// The skill bars of the player and the heroes.
#[pymodule(submodule)]
pub mod skills {
    use super::*;

    /// Uses a skill and waits until it is done. False if it is empty, not recharged, or was not seen to be used within
    /// `timeout` seconds. Without a target the player is the target.
    #[pyfunction]
    #[pyo3(signature = (slot, target = None, timeout = Seconds(Duration::from_secs(5))))]
    fn use_skill(
        slot: SlotNumber,
        target: Option<AgentArgument>,
        timeout: Seconds,
    ) -> PyResult<bool> {
        with(|play| use_skill_and_wait(play, slot.0, target, timeout.0))
    }

    /// Whether a skill of the player, or of the hero with this place in the party, can be used again.
    #[pyfunction]
    #[pyo3(signature = (slot, hero = None))]
    fn is_recharged(slot: SlotNumber, hero: Option<HeroNumber>) -> PyResult<bool> {
        with(|play| Ok(Slot(slot_of(play, member(hero), slot.0)?).is_recharged()))
    }

    /// The 8 places of the player, or of the hero with this place in the party. Slot 1 is the first in the list.
    #[pyfunction]
    #[pyo3(signature = (hero = None))]
    fn skillbar(hero: Option<HeroNumber>) -> PyResult<Vec<Slot>> {
        let of = member(hero);
        with(|play| {
            let bar = read(&play.session, |session| session.skillbar(of))?;
            Ok(bar.slots.into_iter().map(Slot).collect())
        })
    }
}
