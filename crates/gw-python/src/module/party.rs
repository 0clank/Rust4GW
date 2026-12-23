//! `gw.party`: heroes and the state of the party.

use gw_core::{Command, HeroBehaviour, PartyHero, WeaponSet};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use super::values::{HeroNumber, Point, SlotNumber};
use super::{read, with};

/// A hero in the party.
#[pyclass(frozen, module = "gw")]
pub struct Hero {
    /// Place in the party, from 1.
    #[pyo3(get)]
    number: usize,
    hero: PartyHero,
}

#[pymethods]
impl Hero {
    /// Such as "General Morgahn". None if it is not known.
    #[getter]
    fn name(&self) -> Option<&'static str> {
        gw_data::heroes::by_id(self.hero.hero).map(|hero| hero.display_name)
    }

    /// ID of its agent, for `gw.agents.agent`. None if it is not on the map.
    #[getter]
    fn agent(&self) -> Option<u32> {
        self.hero.agent.map(|agent| agent.0)
    }

    fn __repr__(&self) -> String {
        format!("<Hero {}, {}>", self.number, self.name().unwrap_or("?"))
    }
}

/// The party.
#[pymodule(submodule)]
pub mod party {
    use super::*;

    /// Everyone in it, with the player.
    #[pyfunction]
    fn size() -> PyResult<usize> {
        with(|play| Ok(read(&play.session, |session| session.party())?.size()))
    }

    /// Waits a moment until the party has this many members. Raises Error if it has not.
    #[pyfunction]
    fn check_party_size(size: usize) -> PyResult<()> {
        with(|play| gw_api::teams::check_party_size(&play.session, size))
    }

    /// The heroes in party order.
    #[pyfunction]
    fn heroes() -> PyResult<Vec<Hero>> {
        with(|play| {
            let party = read(&play.session, |session| session.party())?;
            let heroes = party.heroes.into_iter().zip(1..);
            Ok(heroes.map(|(hero, number)| Hero { number, hero }).collect())
        })
    }

    #[pyfunction]
    fn is_hard_mode() -> PyResult<bool> {
        with(|play| Ok(read(&play.session, |session| session.party())?.hard_mode))
    }

    /// The player is dead, and no living hero has a skill to revive.
    #[pyfunction]
    fn is_party_wiped() -> PyResult<bool> {
        with(|play| read(&play.session, gw_engine::is_party_wiped))
    }

    /// Sends a hero to a point, where it stays.
    #[pyfunction]
    fn flag_hero(hero: HeroNumber, at: Point) -> PyResult<()> {
        let (hero, at) = (hero.0, Some(at.0));
        with(|play| play.session.send(Command::FlagHero { hero, at }))
    }

    /// Calls a hero back.
    #[pyfunction]
    fn unflag_hero(hero: HeroNumber) -> PyResult<()> {
        let hero = hero.0;
        with(|play| play.session.send(Command::FlagHero { hero, at: None }))
    }

    /// "fight", "guard" or "avoid". A lost command goes unnoticed, as the game does not tell.
    #[pyfunction]
    fn set_behaviour(hero: HeroNumber, behaviour: &str) -> PyResult<()> {
        let behaviour = match behaviour {
            "fight" => HeroBehaviour::Fight,
            "guard" => HeroBehaviour::Guard,
            "avoid" => HeroBehaviour::Avoid,
            other => {
                return Err(PyValueError::new_err(format!(
                    "a behaviour is \"fight\", \"guard\" or \"avoid\", not {other:?}"
                )));
            }
        };
        with(|play| gw_api::teams::set_behaviour(&play.session, hero.0, behaviour))
    }

    /// Decides whether a hero uses these skills by itself.
    #[pyfunction]
    fn switch_skills(hero: HeroNumber, slots: Vec<SlotNumber>, on: bool) -> PyResult<()> {
        let slots: Vec<_> = slots.into_iter().map(|slot| slot.0).collect();
        with(|play| gw_api::teams::switch_skills(&play.session, hero.0, &slots, on))
    }

    /// Changes to weapon set 1 to 4. A lost command goes unnoticed, as the game does not tell.
    #[pyfunction]
    fn change_weapon_set(set: u8) -> PyResult<()> {
        let set = WeaponSet::new(set)
            .ok_or_else(|| PyValueError::new_err("weapon sets are numbers from 1 to 4"))?;
        with(|play| play.session.send(Command::ChangeWeaponSet(set)))
    }
}
