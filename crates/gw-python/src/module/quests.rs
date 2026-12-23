//! `gw.quests`: the quest log.

use gw_api::quests::{self as log, find_quest};
use pyo3::prelude::*;

use super::values::Quest;
use super::with;

/// The quest log. A quest is named as in the bot files, or given by its ID.
#[pymodule(submodule)]
pub mod quests {
    use super::*;

    /// Whether a quest is in the log.
    #[pyfunction]
    fn is_in_log(quest: Quest) -> PyResult<bool> {
        with(|play| Ok(find_quest(&play.session, quest.0)?.is_some()))
    }

    /// Whether a quest is done and its reward can be taken.
    #[pyfunction]
    fn has_reward(quest: Quest) -> PyResult<bool> {
        with(|play| {
            let found = find_quest(&play.session, quest.0)?;
            Ok(found.is_some_and(|quest| quest.has_reward()))
        })
    }

    /// Takes a quest from the NPC whose dialog is open. Does nothing if it is in the log already.
    #[pyfunction]
    fn take(quest: Quest) -> PyResult<()> {
        with(|play| log::take_quest(&play.session, quest.0))
    }

    /// Takes the reward of a quest from the NPC whose dialog is open. Raises Error if there is none yet.
    #[pyfunction]
    fn take_reward(quest: Quest) -> PyResult<()> {
        with(|play| log::take_reward(&play.session, quest.0))
    }

    /// Takes a quest out of the log, wherever the player is. False if it is not there.
    #[pyfunction]
    fn abandon(quest: Quest) -> PyResult<bool> {
        with(|play| log::abandon_quest(&play.session, quest.0))
    }
}
