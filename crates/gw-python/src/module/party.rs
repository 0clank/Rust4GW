//! `gw.party`: heroes and the state of the party.

use gw_core::{Command, HeroBehaviour, HeroIndex, PartyHero, Position};
use gw_engine::farm;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use super::agents::Agent;
use super::values::{HeroNumber, Point, SlotNumber, Title, weapon_set};
use super::{Play, read, with};

/// A hero in the party.
#[pyclass(frozen, module = "gw")]
pub struct Hero {
    /// The number by which the functions here know it.
    #[pyo3(get)]
    number: u8,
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

/// Does nothing if the hero did not join, as all orders to heroes.
fn flag(play: &Play, hero: HeroNumber, at: Option<Position>) -> gw_core::Result<()> {
    match play.hero(hero.0)? {
        Some(hero) => play.session.send(Command::FlagHero { hero, at }),
        None => Ok(()),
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

    /// The heroes that are there, in party order.
    #[pyfunction]
    fn heroes() -> PyResult<Vec<Hero>> {
        with(|play| {
            let party = read(&play.session, |session| session.party())?;
            let mut heroes = Vec::new();
            for number in (1..=7).filter_map(HeroIndex::new) {
                let place = play.places.borrow().find(&play.session, number)?;
                if let Some(hero) = place.and_then(|place| party.hero(place)) {
                    heroes.push(Hero {
                        number: number.number(),
                        hero: *hero,
                    });
                }
            }
            Ok(heroes)
        })
    }

    /// The other players of the party that are in sight. Only in explorable areas: in outposts there is nobody, because the
    /// game does not tell there who is in the party.
    #[pyfunction]
    fn other_players() -> PyResult<Vec<Agent>> {
        with(|play| {
            let players = farm::other_players(&play.session)?;
            Ok(players.into_iter().map(Agent).collect())
        })
    }

    /// Morale of the player or of a hero, in percent: below 0 it is a death penalty, down to -60. 0 for a hero that is not there.
    #[pyfunction]
    #[pyo3(signature = (hero = None))]
    fn morale(hero: Option<HeroNumber>) -> PyResult<i32> {
        with(|play| match play.member(hero.map(|hero| hero.0))? {
            Some(of) => read(&play.session, |session| session.morale(of)),
            None => Ok(0),
        })
    }

    /// Gives up, and does not wait. With other players, the party is defeated once all have done so.
    #[pyfunction]
    fn resign() -> PyResult<()> {
        with(|play| play.session.send(Command::Resign))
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
        with(|play| flag(play, hero, Some(at.0)))
    }

    /// Calls a hero back.
    #[pyfunction]
    fn unflag_hero(hero: HeroNumber) -> PyResult<()> {
        with(|play| flag(play, hero, None))
    }

    /// Sends all heroes to a point.
    #[pyfunction]
    fn flag_party(at: Point) -> PyResult<()> {
        with(|play| play.session.send(Command::FlagParty(Some(at.0))))
    }

    /// Sends the heroes to places beside and behind the player, turned towards the nearest foe, and leaves them there. The first
    /// ones stand `distance` away.
    #[pyfunction]
    #[pyo3(signature = (distance = 260.0))]
    fn spread_heroes(distance: f32) -> PyResult<()> {
        with(|play| gw_engine::spread_heroes(&play.session, distance))
    }

    /// Calls all heroes back, also those with a flag of their own.
    #[pyfunction]
    fn call_all_back() -> PyResult<()> {
        with(|play| gw_api::orders::call_all_back(&play.session))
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
        with(|play| match play.hero(hero.0)? {
            Some(hero) => gw_api::teams::set_behaviour(&play.session, hero, behaviour),
            None => Ok(()),
        })
    }

    /// Decides whether a hero uses these skills by itself.
    #[pyfunction]
    fn switch_skills(hero: HeroNumber, slots: Vec<SlotNumber>, on: bool) -> PyResult<()> {
        let slots: Vec<_> = slots.into_iter().map(|slot| slot.0).collect();
        with(|play| match play.hero(hero.0)? {
            Some(hero) => gw_api::teams::switch_skills(&play.session, hero, &slots, on),
            None => Ok(()),
        })
    }

    /// Shows a title of the character, such as "norn", or none. A lost command goes unnoticed, as the game does not tell.
    #[pyfunction]
    #[pyo3(signature = (title))]
    fn show_title(title: Option<Title>) -> PyResult<()> {
        let title = title.map(|title| title.0);
        with(|play| gw_api::orders::show_title(&play.session, title))
    }

    /// Points of the character in a title, such as "norn".
    #[pyfunction]
    fn title_points(title: Title) -> PyResult<u32> {
        with(|play| read(&play.session, |session| session.title_points(title.0)))
    }

    /// Whether the character has the last tier of a title.
    #[pyfunction]
    fn is_title_maxed(title: Title) -> PyResult<bool> {
        with(|play| read(&play.session, |session| session.title_is_maxed(title.0)))
    }

    /// Changes to weapon set 1 to 4. A lost command goes unnoticed, as the game does not tell.
    #[pyfunction]
    fn change_weapon_set(set: u8) -> PyResult<()> {
        let set = weapon_set(set)?;
        with(|play| play.session.send(Command::ChangeWeaponSet(set)))
    }
}
