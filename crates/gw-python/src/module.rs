//! The module `gw`, which scripts use. It only passes on to `gw-api` and `gw-engine`, and turns errors into exceptions.
//!
//! Its functions find the game through [`with`]: each call first looks whether the run is over. The type hints for authors are
//! in `gw.pyi` and the description in `docs/python.md`. Both have to be changed together with this.

mod agents;
mod items;
mod moves;
pub mod notes;
mod party;
mod places;
mod quests;
mod skills;
mod town;
mod values;
mod world;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gw_api::consumables::Consumables;
use gw_api::travel::Districts;
use gw_core::{AgentId, HeroIndex, MapId, Member, Session};
use gw_engine::Looter;
use gw_json::format::Team;
use gw_json::setup::keep_up;
use gw_json::{Bot, Choices, Fight, Places, Setup};
use gw_python::lines::Said;
use pyo3::create_exception;
use pyo3::exceptions::{PyBaseException, PyException, PyRuntimeError};
use pyo3::prelude::*;

pub use town::Town;
pub use values::Map;

/// Where everything a script says goes to. Also from its other threads.
pub type Tell = Arc<dyn Fn(Said) + Send + Sync>;

create_exception!(
    gw,
    Error,
    PyException,
    "Something went wrong in the game. The text says what."
);
create_exception!(gw, Timeout, Error, "Something did not happen in time.");
create_exception!(
    gw,
    CommandLost,
    Error,
    "The game did not do what it was told."
);
create_exception!(
    gw,
    PartyWiped,
    Error,
    "The player is dead and nobody left can revive."
);
create_exception!(gw, NotLoaded, Error, "No map is loaded.");
create_exception!(gw, Unreadable, Error, "A value could not be read.");
create_exception!(
    gw,
    Interrupted,
    Error,
    "The map changed while the user played."
);
// Not an `Exception`, so that `except Exception` in a loop does not catch it
create_exception!(
    gw,
    RunOver,
    PyBaseException,
    "The run is over: the user pressed stop, the game was closed, or the time is up. Do not catch it."
);
create_exception!(
    gw,
    Refused,
    RunOver,
    "For scripts to raise: the bot cannot play before the user has done something, so it is not repeated."
);
create_exception!(gw, Stopped, RunOver, "The user pressed stop.");
create_exception!(gw, GameClosed, RunOver, "The game client was closed.");
create_exception!(gw, TimeUp, RunOver, "The run took too long.");

/// The run of a script.
pub struct Play {
    pub session: Session<'static>,
    /// The outpost to go back to. `None`: the run began where the player stood, and ends where the script does.
    pub start: Cell<Option<MapId>>,
    /// The NPC the script has talked to last, and the count of the news about shops before that.
    pub talked_to: Cell<Option<(AgentId, u32)>>,
    pub districts: Districts,
    /// The folder with what scripts have learned.
    notes: PathBuf,
    /// For getting ready again in other towns.
    pub town: Town,
    /// Defaults for fights.
    fight: Fight,
    began: Duration,
    limit: Duration,
    /// Of the last map on which the script has gone to a far point.
    ground: RefCell<Option<moves::Ground>>,
    looter: RefCell<Looter>,
    unstuck: gw_engine::farm::Unstuck,
    consumables: RefCell<Consumables>,
    /// Where the heroes of the file are.
    pub places: RefCell<Places>,
    /// Go back by resigning, so that the party stands at the exit of the outpost for the next run.
    pub resigns: Cell<bool>,
    /// The variant that the user has chosen.
    variant: Option<String>,
    /// How many heroes the file has, if it brings its own.
    hero_count: Option<usize>,
    /// Why the run is over, once the script was told.
    over: RefCell<Option<gw_core::Error>>,
}

impl Play {
    /// The time of the run counts from now.
    pub fn new(
        session: Session<'static>,
        bot: &Bot,
        choices: &Choices,
        setup: &Setup,
        notes: PathBuf,
    ) -> Self {
        Self {
            start: Cell::new(setup.start),
            talked_to: Cell::new(None),
            districts: setup.districts,
            notes,
            town: Town::new(bot, choices),
            fight: bot.fight,
            began: session.now(),
            limit: bot.max_duration,
            ground: RefCell::default(),
            looter: RefCell::new(setup.looter()),
            unstuck: gw_engine::farm::Unstuck::default(),
            consumables: RefCell::new(setup.consumables()),
            places: RefCell::default(),
            resigns: Cell::default(),
            variant: choices.variant.clone(),
            hero_count: (bot.party.team == Team::Bot).then_some(bot.party.heroes.len()),
            over: RefCell::default(),
            session,
        }
    }

    /// The error that no script can catch and go on.
    pub fn over(&self) -> Option<gw_core::Error> {
        // It may not have called the module since
        if self.session.check_stop().is_err() {
            return Some(gw_core::Error::Stopped);
        }
        self.over.borrow().clone()
    }

    fn time_left(&self) -> Duration {
        let passed = self.session.now().saturating_sub(self.began);
        self.limit.saturating_sub(passed)
    }

    /// Where a hero is in the party. The script knows it by its place in the list of the file, so that the numbers of the
    /// others stay the same if one does not join. That one is `None`. Without such a list, it is the place in the party.
    fn hero(&self, number: HeroIndex) -> gw_core::Result<Option<HeroIndex>> {
        if let Some(count) = self.hero_count.filter(|count| number.index() >= *count) {
            return Err(gw_core::Error::Failed(format!(
                "there is no hero {}: the bot file has {count}",
                number.number()
            )));
        }
        self.places.borrow().find(&self.session, number)
    }

    /// The player without a hero, and `None` for one that is not there.
    fn member(&self, hero: Option<HeroIndex>) -> gw_core::Result<Option<Member>> {
        match hero {
            None => Ok(Some(Member::Player)),
            Some(hero) => Ok(self.hero(hero)?.map(Member::Hero)),
        }
    }

    // Utils.au3: CheckStuck
    fn check(&self) -> gw_core::Result<()> {
        if let Some(over) = self.over() {
            return Err(over);
        }
        if self.time_left().is_zero() {
            return Err(gw_core::Error::Timeout {
                what: "the run".into(),
                limit: self.limit,
            });
        }
        Ok(())
    }

    fn end(&self, error: gw_core::Error) -> PyErr {
        *self.over.borrow_mut() = Some(error.clone());
        let text = error.to_string();
        match error {
            gw_core::Error::Stopped => Stopped::new_err(text),
            gw_core::Error::GameClosed => GameClosed::new_err(text),
            _ => TimeUp::new_err(text),
        }
    }

    fn raise(&self, error: gw_core::Error) -> PyErr {
        use gw_core::Error as Core;
        let text = error.to_string();
        match error {
            Core::Stopped | Core::GameClosed => self.end(error),
            Core::Timeout { .. } => Timeout::new_err(text),
            Core::CommandLost(_) => CommandLost::new_err(text),
            Core::PartyWiped => PartyWiped::new_err(text),
            Core::NotLoaded => NotLoaded::new_err(text),
            Core::Unreadable(_) => Unreadable::new_err(text),
            Core::Interrupted => Interrupted::new_err(text),
            Core::Defeated | Core::Failed(_) | Core::Refused(_) => Error::new_err(text),
        }
    }
}

thread_local! {
    static PLAY: RefCell<Option<Rc<Play>>> = const { RefCell::new(None) };
}

/// Gives the module a game on this thread, or takes it away.
pub fn set_play(play: Option<Rc<Play>>) {
    PLAY.set(play);
}

/// The game of this thread, unless the run is over.
fn enter() -> PyResult<Rc<Play>> {
    let play = PLAY.with_borrow(Clone::clone).ok_or_else(|| {
        PyRuntimeError::new_err("the game can only be used on the thread that called run(gw)")
    })?;
    match play.check() {
        Ok(()) => Ok(play),
        Err(error) => Err(play.end(error)),
    }
}

/// What every function of the module does.
fn with<T>(work: impl FnOnce(&Play) -> gw_core::Result<T>) -> PyResult<T> {
    let play = enter()?;
    work(&play).map_err(|error| play.raise(error))
}

/// The same for functions that walk or fight. A JSON bot looks at its consumables before each action too.
fn with_supplies<T>(work: impl FnOnce(&Play) -> gw_core::Result<T>) -> PyResult<T> {
    with(|play| {
        keep_up(&mut play.consumables.borrow_mut(), &play.session)?;
        work(play)
    })
}

const READ_LIMIT: Duration = Duration::from_secs(10);
const READ_AGAIN: Duration = Duration::from_millis(100);

/// Reads something, again and again if it fails for a moment, such as while a map loads.
pub fn read<T>(
    session: &Session,
    look: impl Fn(&Session) -> gw_core::Result<T>,
) -> gw_core::Result<T> {
    let start = session.now();
    loop {
        match look(session) {
            Err(error)
                if error.is_passing() && session.now().saturating_sub(start) < READ_LIMIT =>
            {
                session.sleep(READ_AGAIN)?;
            }
            result => return result,
        }
    }
}

/// Plays Guild Wars. Only on the thread that called run(gw).
#[pymodule]
pub mod gw {
    use super::values::{Seconds, Text};
    use super::*;
    use gw_core::Event;

    #[pymodule_export]
    use super::{
        CommandLost, Error, GameClosed, Interrupted, NotLoaded, PartyWiped, Refused, RunOver,
        Stopped, TimeUp, Timeout, Unreadable,
    };
    #[pymodule_export]
    use super::{
        agents::{Agent, agents},
        items::items,
        moves::{Ended, fight, moves},
        notes::notes,
        party::{Hero, party},
        places::{map, npc, travel},
        quests::quests,
        skills::{Slot, skills},
        values::Position,
        world::{Area, Outpost, world},
    };

    #[pymodule_export]
    const ADJACENT: f32 = gw_core::range::ADJACENT;
    #[pymodule_export]
    const NEARBY: f32 = gw_core::range::NEARBY;
    #[pymodule_export]
    const AREA: f32 = gw_core::range::AREA;
    #[pymodule_export]
    const EARSHOT: f32 = gw_core::range::EARSHOT;
    #[pymodule_export]
    const SPELLCAST: f32 = gw_core::range::SPELLCAST;
    #[pymodule_export]
    const LONGBOW: f32 = gw_core::range::LONGBOW;
    #[pymodule_export]
    const SPIRIT: f32 = gw_core::range::SPIRIT;
    #[pymodule_export]
    const COMPASS: f32 = gw_core::range::COMPASS;

    /// Waits this many seconds.
    #[pyfunction]
    fn sleep(seconds: Seconds) -> PyResult<()> {
        with(|play| play.session.sleep(seconds.0.min(play.time_left())))
    }

    /// Waits about this many seconds: up to 20 % more or less.
    #[pyfunction]
    fn sleep_about(seconds: Seconds) -> PyResult<()> {
        with(|play| play.session.sleep_about(seconds.0.min(play.time_left())))
    }

    /// Asks `done()` again and again until it says yes. Raises Timeout after `timeout` seconds; `what` is for its text. With
    /// `alive` it raises Error if the player dies.
    #[pyfunction]
    #[pyo3(signature = (what, timeout, done, interval = Seconds(Duration::from_millis(250)), alive = false))]
    fn wait_until(
        py: Python,
        what: &str,
        timeout: Seconds,
        done: Py<PyAny>,
        interval: Seconds,
        alive: bool,
    ) -> PyResult<()> {
        let play = enter()?;
        let raised = Cell::new(None);
        let ask = || {
            if alive {
                super::agents::check_alive(&play)?;
            }
            let answer = done.call0(py).and_then(|answer| answer.is_truthy(py));
            answer.map_err(|error| {
                let is_passing =
                    error.is_instance_of::<NotLoaded>(py) || error.is_instance_of::<Unreadable>(py);
                match is_passing {
                    true => gw_core::Error::NotLoaded,
                    false => {
                        raised.set(Some(error));
                        gw_core::Error::Failed(String::new())
                    }
                }
            })
        };
        let result = play.session.wait_until(what, timeout.0, interval.0, ask);
        match raised.take() {
            Some(error) => Err(error),
            None => result.map_err(|error| play.raise(error)),
        }
    }

    /// Seconds since any fixed moment, by the clock of the game.
    #[pyfunction]
    fn now() -> PyResult<f64> {
        with(|play| Ok(play.session.now().as_secs_f64()))
    }

    /// Seconds until the run is given up: `max_duration` in the JSON file.
    #[pyfunction]
    fn time_left() -> PyResult<f64> {
        with(|play| Ok(play.time_left().as_secs_f64()))
    }

    /// Name of the variant that the user has chosen in the window. None for the bot as it is.
    #[pyfunction]
    fn variant() -> PyResult<Option<String>> {
        with(|play| Ok(play.variant.clone()))
    }

    /// Raises Stopped if the user has pressed stop. For long calculations, as all other functions do it too.
    #[pyfunction]
    fn check_stop() -> PyResult<()> {
        with(|_| Ok(()))
    }

    /// Shows which step begins, counted from 1.
    #[pyfunction]
    fn step(number: usize, total: usize, name: Text) -> PyResult<()> {
        with(|play| {
            play.session.report(Event::Step {
                number,
                total,
                name: name.0,
            });
            Ok(())
        })
    }

    /// Writes to the log, for finding mistakes.
    #[pyfunction]
    fn debug(text: Text) -> PyResult<()> {
        with(|play| {
            play.session.debug(text.0);
            Ok(())
        })
    }

    /// Writes to the log. print() does the same.
    #[pyfunction]
    fn info(text: Text) -> PyResult<()> {
        with(|play| {
            play.session.info(text.0);
            Ok(())
        })
    }

    /// Writes a warning to the log.
    #[pyfunction]
    fn warn(text: Text) -> PyResult<()> {
        with(|play| {
            play.session.warn(text.0);
            Ok(())
        })
    }

    /// Writes an error to the log. The run goes on.
    #[pyfunction]
    fn error(text: Text) -> PyResult<()> {
        with(|play| {
            play.session.error(text.0);
            Ok(())
        })
    }
}
