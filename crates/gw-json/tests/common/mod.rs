//! What the tests that play on the simulated game have in common.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]
// Not every file of tests needs all of it
#![allow(dead_code)]

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gw_core::*;
use gw_sim::*;

/// 1 June 1970: no festival.
pub fn june() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(151 * 24 * 60 * 60)
}

pub fn at(x: f32, y: f32) -> Position {
    Position::new(x, y)
}

/// What a run did.
pub struct Played {
    pub result: Result<()>,
    pub steps: Vec<(usize, usize, String)>,
    pub warnings: Vec<String>,
    /// Time it took.
    pub took: Duration,
}

impl Played {
    pub fn error(&self) -> String {
        self.result.clone().unwrap_err().to_string()
    }

    pub fn numbers(&self) -> Vec<usize> {
        self.steps.iter().map(|(number, ..)| *number).collect()
    }

    pub fn warnings_with(&self, part: &str) -> usize {
        let warnings = self.warnings.iter();
        warnings.filter(|text| text.contains(part)).count()
    }
}

pub fn play_with(bot: &dyn Bot, sim: &Sim, control: Control) -> Played {
    // A loop without end fails instead of running for ever
    sim.world(|world| world.after(ms(3 * 3_600_000), |world| world.close_client()));
    let steps = Rc::new(RefCell::new(Vec::new()));
    let warnings = Rc::new(RefCell::new(Vec::new()));
    let (said_steps, said_warnings) = (steps.clone(), warnings.clone());
    let session = Session::new(sim, control, 1, move |event| match event {
        Event::Step {
            number,
            total,
            name,
        } => said_steps.borrow_mut().push((number, total, name)),
        Event::Message {
            level: Level::Warning,
            text,
        } => said_warnings.borrow_mut().push(text),
        _ => {}
    });
    let began = session.now();
    let result = bot.run(&session);
    let took = session.now() - began;
    Played {
        result,
        steps: steps.take(),
        warnings: warnings.take(),
        took,
    }
}

pub fn play(bot: &dyn Bot, sim: &Sim) -> Played {
    play_with(bot, sim, Control::new())
}

pub fn map_of(sim: &Sim) -> MapId {
    sim.map().unwrap().id
}

/// When the player came to this map, each time.
pub fn arrivals(sim: &Sim, map: MapId) -> Vec<Duration> {
    let log = sim.log().into_iter();
    log.filter(|entry| entry.what == Happened::Arrived(map))
        .map(|entry| entry.at)
        .collect()
}

pub fn count(sim: &Sim, which: impl Fn(&Command) -> bool) -> usize {
    let commands = sim.commands();
    commands
        .iter()
        .filter(|(_, command)| which(command))
        .count()
}
