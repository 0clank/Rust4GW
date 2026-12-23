//! What scripts give to the functions, checked before it reaches the game.

use std::time::{Duration, SystemTime};

use gw_core::{AgentId, HeroIndex, MapId, Member, SkillSlot};
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyIterator, PyTuple};

use super::agents::Agent;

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

/// Place of a hero in the party, 1 to 7.
pub struct HeroNumber(pub HeroIndex);

impl FromPyObject<'_, '_> for HeroNumber {
    type Error = PyErr;

    fn extract(value: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
        let hero = value.extract::<u8>().ok().and_then(HeroIndex::new);
        hero.map(Self)
            .ok_or_else(|| PyValueError::new_err("heroes are numbers from 1 to 7"))
    }
}

/// The player without a hero.
pub fn member(hero: Option<HeroNumber>) -> Member {
    hero.map_or(Member::Player, |hero| Member::Hero(hero.0))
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

/// Anything that can be printed.
pub struct Text(pub String);

impl FromPyObject<'_, '_> for Text {
    type Error = PyErr;

    fn extract(value: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
        Ok(Self(value.str()?.to_string_lossy().into_owned()))
    }
}
