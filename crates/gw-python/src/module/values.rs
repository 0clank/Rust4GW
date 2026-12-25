//! What scripts give to the functions, checked before it reaches the game.

use std::cell::RefCell;
use std::time::{Duration, SystemTime};

use gw_core::{
    AgentId, HeroIndex, MapId, ModelId, QuestId, SkillId, SkillSlot, TitleId, WeaponSet,
};
use gw_data::quests::QUESTS;
use gw_data::{ITEMS, RARITIES, SKILLS, TITLES};
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyIterator, PyTuple};

use super::agents::Agent;
use super::{Play, with};

/// A point on the current map. Wherever one is needed, a pair (x, y) will do too.
#[pyclass(frozen, module = "gw")]
#[derive(Clone, Copy)]
pub struct Position(pub gw_core::Position);

#[pymethods]
impl Position {
    #[new]
    fn new(x: f32, y: f32) -> PyResult<Self> {
        finite(x, y).map(Self)
    }

    #[getter]
    fn x(&self) -> f32 {
        self.0.x
    }

    #[getter]
    fn y(&self) -> f32 {
        self.0.y
    }

    /// Distance to a point or an agent.
    fn distance_to(&self, other: Point) -> f32 {
        self.0.distance_to(other.0)
    }

    /// The point this far away in a direction, given in radians.
    fn towards(&self, angle: f32, distance: f32) -> PyResult<Self> {
        let to = self.0.towards(angle, distance);
        finite(to.x, to.y).map(Self)
    }

    /// So that `x, y = position` works.
    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyIterator>> {
        PyTuple::new(py, [self.0.x, self.0.y])?.try_iter()
    }

    fn __eq__(&self, other: &Bound<PyAny>) -> bool {
        other
            .extract::<Point>()
            .is_ok_and(|other| other.0 == self.0)
    }

    fn __repr__(&self) -> String {
        format!("Position({}, {})", self.0.x, self.0.y)
    }
}

/// The game must never get a point that is not a number.
fn finite(x: f32, y: f32) -> PyResult<gw_core::Position> {
    if x.is_finite() && y.is_finite() {
        Ok(gw_core::Position::new(x, y))
    } else {
        Err(PyValueError::new_err(format!("{x}, {y} is not a point")))
    }
}

/// A [`Position`], an agent, or a pair of numbers.
pub struct Point(pub gw_core::Position);

impl FromPyObject<'_, '_> for Point {
    type Error = PyErr;

    fn extract(value: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
        if let Ok(position) = value.cast::<Position>() {
            return Ok(Self(position.get().0));
        }
        if let Ok(agent) = value.cast::<Agent>() {
            return Ok(Self(agent.get().0.position));
        }
        let [x, y] = value.extract::<[f32; 2]>().map_err(|_| {
            PyTypeError::new_err("a point is a Position, an Agent or a pair (x, y)")
        })?;
        finite(x, y).map(Self)
    }
}

/// An agent, or its ID.
pub struct AgentArgument(pub AgentId);

impl FromPyObject<'_, '_> for AgentArgument {
    type Error = PyErr;

    fn extract(value: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
        match value.cast::<Agent>() {
            Ok(agent) => Ok(Self(agent.get().0.id)),
            Err(_) => value.extract().map(|id| Self(AgentId(id))),
        }
    }
}

/// A map: its ID, or its name as in the bot files.
pub struct Map(pub MapId);

impl FromPyObject<'_, '_> for Map {
    type Error = PyErr;

    fn extract(value: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
        if let Ok(id) = value.extract() {
            return Ok(Self(MapId(id)));
        }
        let name: String = value
            .extract()
            .map_err(|_| PyTypeError::new_err("a map is a name or an ID"))?;
        gw_data::maps::by_name(&name, SystemTime::now())
            .map(Self)
            .ok_or_else(|| PyValueError::new_err(format!("there is no map {name:?}")))
    }
}

/// An item: its model ID, or its name as in the bot files.
pub struct Item(pub ModelId);

impl FromPyObject<'_, '_> for Item {
    type Error = PyErr;

    fn extract(value: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
        id_or_name(value, "item", |name| ITEMS.id(name).map(|id| id.0)).map(|id| Self(ModelId(id)))
    }
}

/// How rare an item is, by its colour: "white", "gray", "blue", "purple", "gold", "green" or "red".
pub struct Rarity(pub gw_data::Rarity);

impl FromPyObject<'_, '_> for Rarity {
    type Error = PyErr;

    fn extract(value: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
        let name = value.extract::<String>()?;
        let rarity = RARITIES.id(&format!("RARITY_{}", name.to_uppercase()));
        rarity
            .map(Self)
            .ok_or_else(|| PyValueError::new_err(format!("there is no rarity {name:?}")))
    }
}

/// A title: its ID, or its name as in the bot files, such as "norn".
pub struct Title(pub TitleId);

impl FromPyObject<'_, '_> for Title {
    type Error = PyErr;

    fn extract(value: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
        if let Ok(id) = value.extract() {
            return Ok(Self(TitleId(id)));
        }
        let name = value.extract::<String>()?;
        let title = TITLES.id(&format!("{}_TITLE", name.to_uppercase()));
        title
            .map(|title| Self(TitleId(title.0)))
            .ok_or_else(|| PyValueError::new_err(format!("there is no title {name:?}")))
    }
}

/// A skill: its ID, or its name.
pub struct Skill(pub SkillId);

impl FromPyObject<'_, '_> for Skill {
    type Error = PyErr;

    fn extract(value: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
        id_or_name(value, "skill", |name| SKILLS.id(name).map(|id| id.0))
            .map(|id| Self(SkillId(id)))
    }
}

/// An answer to an NPC: its number, or its text as the window shows it.
pub struct AnswerArgument(pub gw_core::Answer);

impl FromPyObject<'_, '_> for AnswerArgument {
    type Error = PyErr;

    fn extract(value: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
        if let Ok(id) = value.extract() {
            return Ok(Self(gw_core::DialogId(id).into()));
        }
        let text: String = value
            .extract()
            .map_err(|_| PyTypeError::new_err("an answer is a text or a number"))?;
        gw_core::Answer::read(&text)
            .map(Self)
            .ok_or_else(|| PyValueError::new_err(format!("{text:?} is no answer")))
    }
}

/// A quest: its ID, or its name as in the bot files.
pub struct Quest(pub QuestId);

impl FromPyObject<'_, '_> for Quest {
    type Error = PyErr;

    fn extract(value: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
        id_or_name(value, "quest", |name| {
            gw_data::quests::by_name(name).map(|id| id.0)
        })
        .map(|id| Self(QuestId(id)))
    }
}

fn id_or_name(
    value: Borrowed<'_, '_, PyAny>,
    what: &str,
    find: impl Fn(&str) -> Option<u32>,
) -> PyResult<u32> {
    if let Ok(id) = value.extract() {
        return Ok(id);
    }
    let name: String = value
        .extract()
        .map_err(|_| PyTypeError::new_err(format!("{what}: this has to be a name or an ID")))?;
    find(&name).ok_or_else(|| PyValueError::new_err(format!("there is no {what} {name:?}")))
}

/// Place on a skill bar, 1 to 8.
pub struct SlotNumber(pub SkillSlot);

impl FromPyObject<'_, '_> for SlotNumber {
    type Error = PyErr;

    fn extract(value: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
        let slot = value.extract::<u8>().ok().and_then(SkillSlot::new);
        slot.map(Self)
            .ok_or_else(|| PyValueError::new_err("skill slots are numbers from 1 to 8"))
    }
}

/// Number of a hero, 1 to 7. See [`Play::hero`].
pub struct HeroNumber(pub HeroIndex);

impl FromPyObject<'_, '_> for HeroNumber {
    type Error = PyErr;

    fn extract(value: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
        let hero = value.extract::<u8>().ok().and_then(HeroIndex::new);
        hero.map(Self)
            .ok_or_else(|| PyValueError::new_err("heroes are numbers from 1 to 7"))
    }
}

/// A time that can be waited for.
#[derive(Clone, Copy)]
pub struct Seconds(pub Duration);

impl FromPyObject<'_, '_> for Seconds {
    type Error = PyErr;

    fn extract(value: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
        let seconds = value.extract::<f64>()?;
        Duration::try_from_secs_f64(seconds)
            .map(Self)
            .map_err(|_| PyValueError::new_err(format!("{seconds} is not a time in seconds")))
    }
}

/// A function of the script that is called while one of ours works. What it raises comes out as it is.
pub struct Callback {
    function: Option<Py<PyAny>>,
    raised: RefCell<Option<PyErr>>,
}

impl Callback {
    pub fn new(function: Option<Py<PyAny>>) -> Self {
        Self {
            function,
            raised: RefCell::default(),
        }
    }

    /// Fails if the script has raised something. The work has to end then.
    pub fn call(&self) -> gw_core::Result<()> {
        let Some(function) = &self.function else {
            return Ok(());
        };
        Python::attach(|py| function.call0(py)).map_err(|error| {
            self.raised.replace(Some(error));
            gw_core::Error::Failed(String::new())
        })?;
        Ok(())
    }

    /// For questions: whether the answer is yes. Also yes once the script has raised something, as the work has to end then.
    pub fn says_yes(&self) -> bool {
        let Some(function) = &self.function else {
            return false;
        };
        if self.raised.borrow().is_some() {
            return true;
        }
        let answer = Python::attach(|py| function.call0(py)?.is_truthy(py));
        answer.unwrap_or_else(|error| {
            self.raised.replace(Some(error));
            true
        })
    }

    /// Does the work in which it is called.
    pub fn run<T>(&self, work: impl FnOnce(&Play) -> gw_core::Result<T>) -> PyResult<T> {
        let result = with(work);
        match self.raised.take() {
            Some(error) => Err(error),
            None => result,
        }
    }
}

/// Anything that can be printed.
pub struct Text(pub String);

impl FromPyObject<'_, '_> for Text {
    type Error = PyErr;

    fn extract(value: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
        Ok(Self(value.str()?.to_string_lossy().into_owned()))
    }
}

/// A weapon set, from 1 to 4.
pub fn weapon_set(number: u8) -> PyResult<WeaponSet> {
    WeaponSet::new(number)
        .ok_or_else(|| PyValueError::new_err("weapon sets are numbers from 1 to 4"))
}
