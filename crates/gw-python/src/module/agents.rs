//! `gw.agents`: who is around.

use gw_core::{AgentKind, Allegiance, Command, range};
use gw_engine::farm;
use pyo3::prelude::*;

use super::values::{AgentArgument, Point, Position};
use super::{Play, read, with};

/// Someone or something on the map, as it was when it was read. Ask again to see what has changed.
#[pyclass(frozen, module = "gw")]
pub struct Agent(pub gw_core::Agent);

#[pymethods]
impl Agent {
    #[getter]
    fn id(&self) -> u32 {
        self.0.id.0
    }

    /// "living", "static", "item" or "other".
    #[getter]
    fn kind(&self) -> &'static str {
        match self.0.kind {
            AgentKind::Living => "living",
            AgentKind::Static => "static",
            AgentKind::Item => "item",
            AgentKind::Other(_) => "other",
        }
    }

    /// "team", "animal", "foe", "spirit", "minion", "npc" or "other".
    #[getter]
    fn allegiance(&self) -> &'static str {
        match self.0.allegiance {
            Allegiance::Team => "team",
            Allegiance::Animal => "animal",
            Allegiance::Foe => "foe",
            Allegiance::Spirit => "spirit",
            Allegiance::Minion => "minion",
            Allegiance::Npc => "npc",
            Allegiance::Other(_) => "other",
        }
    }

    /// The kind of a foe or NPC.
    #[getter]
    fn model(&self) -> u32 {
        self.0.model.0
    }

    /// The primary profession, such as "monk". None if it has none.
    #[getter]
    fn profession(&self) -> Option<String> {
        let primary = self.0.primary?;
        Some(format!("{primary:?}").to_lowercase())
    }

    #[getter]
    fn level(&self) -> u8 {
        self.0.level
    }

    #[getter]
    fn position(&self) -> Position {
        Position(self.0.position)
    }

    /// From 0 to 1.
    #[getter]
    fn health(&self) -> f32 {
        self.0.health
    }

    /// Points of health. None until its health has changed once in sight of the player.
    #[getter]
    fn health_points(&self) -> Option<f32> {
        let most = Some(self.0.max_health).filter(|most| *most > 0)?;
        Some(self.0.health * most as f32)
    }

    /// Points of energy. Only of the player and the own heroes, 0 for others.
    #[getter]
    fn energy(&self) -> f32 {
        self.0.energy_points()
    }

    /// The most points of energy it can have, with the weapons it holds. 0 for others than the player and the own heroes.
    #[getter]
    fn max_energy(&self) -> u32 {
        self.0.max_energy
    }

    /// The skill being used.
    #[getter]
    fn skill(&self) -> Option<u32> {
        self.0.skill.map(|skill| skill.0)
    }

    #[getter]
    fn is_dead(&self) -> bool {
        self.0.is_dead() || self.0.has_no_health()
    }

    #[getter]
    fn is_moving(&self) -> bool {
        self.0.is_moving()
    }

    #[getter]
    fn is_casting(&self) -> bool {
        self.0.is_casting()
    }

    #[getter]
    fn is_knocked_down(&self) -> bool {
        self.0.is_knocked_down()
    }

    /// There is a hex on it.
    #[getter]
    fn is_hexed(&self) -> bool {
        farm::is_hexed(&self.0)
    }

    /// There is an enchantment on it.
    #[getter]
    fn is_enchanted(&self) -> bool {
        farm::is_enchanted(&self.0)
    }

    /// It suffers from a condition, such as bleeding.
    #[getter]
    fn has_condition(&self) -> bool {
        farm::has_condition(&self.0)
    }

    #[getter]
    fn is_boss(&self) -> bool {
        self.0.is_boss()
    }

    /// It is attacking, or ready to. A foe does so once it has noticed somebody.
    #[getter]
    fn is_fighting(&self) -> bool {
        self.0.is_fighting()
    }

    #[getter]
    fn is_spirit(&self) -> bool {
        self.0.is_spirit()
    }

    /// Distance to a point or an agent.
    fn distance_to(&self, other: Point) -> f32 {
        self.0.position.distance_to(other.0)
    }

    fn __repr__(&self) -> String {
        let gw_core::Position { x, y } = self.0.position;
        let (id, model, side) = (self.id(), self.model(), self.allegiance());
        format!("<Agent {id}, {side}, model {model}, at {x:.0}, {y:.0}>")
    }
}

/// An error if the player is dead.
// Utils-Agents.au3: IsPlayerDead
pub fn check_alive(play: &Play) -> gw_core::Result<()> {
    let me = read(&play.session, |session| session.player())?;
    match me.is_dead() || me.has_no_health() {
        true => Err(gw_core::Error::Failed("the player died".into())),
        false => Ok(()),
    }
}

/// Who is around.
#[pymodule(submodule)]
pub mod agents {
    use super::*;

    /// The own character.
    #[pyfunction]
    fn player() -> PyResult<Agent> {
        with(|play| read(&play.session, |session| session.player()).map(Agent))
    }

    /// Raises Error if the player is dead.
    #[pyfunction(name = "check_alive")]
    fn check_player_alive() -> PyResult<()> {
        with(check_alive)
    }

    /// The agent with this ID as it is now. None if it is gone.
    #[pyfunction]
    fn agent(id: AgentArgument) -> PyResult<Option<Agent>> {
        with(|play| {
            let agent = read(&play.session, |session| session.agent(id.0))?;
            Ok(agent.map(Agent))
        })
    }

    /// Everyone and everything the compass shows.
    #[pyfunction]
    fn all() -> PyResult<Vec<Agent>> {
        with(|play| {
            let agents = read(&play.session, |session| session.agents())?;
            Ok(agents.into_iter().map(Agent).collect())
        })
    }

    /// Living foes, the nearest first. Without a range all that the compass shows. `around` is the player if left out.
    #[pyfunction]
    #[pyo3(signature = (range = None, around = None))]
    fn foes(range: Option<f32>, around: Option<Point>) -> PyResult<Vec<Agent>> {
        with(|play| {
            let foes = farm::foes(&play.session, range, around.map(|at| at.0))?;
            Ok(foes.into_iter().map(Agent).collect())
        })
    }

    /// Number of living foes this close.
    #[pyfunction]
    #[pyo3(signature = (range, around = None))]
    fn foes_in_range(range: f32, around: Option<Point>) -> PyResult<usize> {
        with(|play| {
            let foes = farm::foes(&play.session, Some(range), around.map(|at| at.0))?;
            Ok(foes.len())
        })
    }

    /// The middle of the group that is nearest to a point: of the foe closest to it, and of all this close to that one. None
    /// without foes.
    #[pyfunction]
    #[pyo3(signature = (around, range = range::AREA))]
    fn middle_of_foes(around: Point, range: f32) -> PyResult<Option<Position>> {
        with(|play| {
            let middle = farm::middle_of_foes(&play.session, around.0, range)?;
            Ok(middle.map(Position))
        })
    }

    /// The target of the player, None if there is none.
    #[pyfunction]
    fn target() -> PyResult<Option<Agent>> {
        with(|play| {
            let target = read(&play.session, |session| match session.target()? {
                Some(id) => session.agent(id),
                None => Ok(None),
            })?;
            Ok(target.map(Agent))
        })
    }

    /// Chooses a target.
    #[pyfunction]
    fn change_target(agent: AgentArgument) -> PyResult<()> {
        with(|play| play.session.send(Command::ChangeTarget(agent.0)))
    }

    /// Shows the target to the party, so that the heroes attack it.
    #[pyfunction]
    fn call_target(agent: AgentArgument) -> PyResult<()> {
        with(|play| play.session.send(Command::CallTarget(agent.0)))
    }

    /// Begins to attack.
    #[pyfunction]
    fn attack(agent: AgentArgument) -> PyResult<()> {
        with(|play| play.session.send(Command::Attack(agent.0)))
    }
}
