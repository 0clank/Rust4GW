//! Shared by the tests: a field, a session that records messages, and looks into the log.

// Each test file uses only some of these
#![allow(dead_code, clippy::unwrap_used)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gw_core::*;
use gw_sim::*;

pub const FIELD: MapId = MapId(2);
pub const ELSEWHERE: MapId = MapId(3);
pub const FLESH_OF_MY_FLESH: u32 = 791;

pub fn at(x: f32, y: f32) -> Position {
    Position::new(x, y)
}

pub fn field() -> Map {
    Map::explorable(FIELD, at(0.0, 0.0))
}

/// Ends the game after a quarter of an hour, so that a loop without end fails instead of running for ever.
pub fn scenario(map: Map) -> Scenario {
    Scenario::new(map)
        .map(Map::explorable(ELSEWHERE, at(0.0, 0.0)))
        .at(ms(900_000), |world| world.close_client())
}

pub fn healer() -> Character {
    Character::new().skill(SimSkill::revive(FLESH_OF_MY_FLESH))
}

/// Runs a part of a bot on the game, with a control and the messages it wrote.
pub struct Play {
    pub control: Control,
    messages: Rc<RefCell<Vec<String>>>,
    chests: Rc<Cell<u32>>,
}

impl Play {
    pub fn new() -> Self {
        Self {
            control: Control::new(),
            messages: Rc::default(),
            chests: Rc::default(),
        }
    }

    pub fn session<'a>(&self, sim: &'a Sim) -> Session<'a> {
        let (messages, chests) = (self.messages.clone(), self.chests.clone());
        Session::new(sim, self.control.clone(), 1, move |event| match event {
            Event::Message { text, .. } => messages.borrow_mut().push(text),
            Event::ChestOpened => chests.set(chests.get() + 1),
            _ => {}
        })
    }

    /// How many opened chests were reported.
    pub fn chests(&self) -> u32 {
        self.chests.get()
    }

    pub fn messages_with(&self, part: &str) -> Vec<String> {
        let messages = self.messages.borrow();
        let found = messages.iter().filter(|text| text.contains(part));
        found.cloned().collect()
    }

    pub fn has_message(&self, part: &str) -> bool {
        self.messages
            .borrow()
            .iter()
            .any(|text| text.contains(part))
    }
}

pub fn session(sim: &Sim) -> Session<'_> {
    Play::new().session(sim)
}

pub fn player(sim: &Sim) -> Agent {
    sim.world(|world| world.player()).unwrap()
}

pub fn living_foes(sim: &Sim) -> usize {
    let foes = sim.world(|world| world.foes());
    foes.iter().filter(|foe| foe.is_enemy()).count()
}

pub fn count(sim: &Sim, which: impl Fn(&Command) -> bool) -> usize {
    let commands = sim.commands();
    commands
        .iter()
        .filter(|(_, command)| which(command))
        .count()
}

pub fn refusals(sim: &Sim, reason: &str) -> usize {
    let log = sim.log();
    let refused =
        |entry: &&Entry| matches!(entry.what, Happened::Refused { reason: r, .. } if r == reason);
    log.iter().filter(refused).count()
}

/// When something happened, the first time.
pub fn when(sim: &Sim, which: impl Fn(&Happened) -> bool) -> Option<Duration> {
    let log = sim.log();
    log.iter()
        .find(|entry| which(&entry.what))
        .map(|entry| entry.at)
}

/// The skill slots the player was told to use, in order.
pub fn used_slots(sim: &Sim) -> Vec<u8> {
    let commands = sim.commands().into_iter();
    commands
        .filter_map(|(_, command)| match command {
            Command::UseSkill { slot, .. } => Some(slot.number()),
            _ => None,
        })
        .collect()
}
