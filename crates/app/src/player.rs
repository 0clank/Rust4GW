//! How a bot file becomes something that can be played.

use std::sync::Arc;
use std::time::Duration;

use gw_core::{Bot, Command, Error, Event, Position, Result, Session};
use gw_json::File;

/// Turns a bot file into something that can be played.
pub type MakeBot = dyn Fn(&File) -> Result<Box<dyn Bot>> + Send + Sync;

/// Plays bot files. The window has exactly one, made in `main`.
#[derive(Clone)]
pub struct Player {
    /// Called on the worker, for a file without mistakes and without parts that are not built yet.
    pub make: Arc<MakeBot>,
    /// False: it may only be used on the simulated game.
    pub plays_real_game: bool,
}

/// Until the player for JSON bots (D3) is there: walks around a little, whatever the file says.
pub fn stand_in() -> Player {
    Player {
        make: Arc::new(|_| Ok(Box::new(StandIn))),
        plays_real_game: false,
    }
}

struct StandIn;

/// Where it walks, seen from where it starts.
const WAY: [(f32, f32); 8] = [
    (600.0, 0.0),
    (600.0, 600.0),
    (0.0, 600.0),
    (0.0, 0.0),
    (-600.0, 0.0),
    (-600.0, -600.0),
    (0.0, -600.0),
    (0.0, 0.0),
];
const CLOSE_ENOUGH: f32 = 50.0;
const REST: Duration = Duration::from_secs(2);

impl Bot for StandIn {
    fn run(&self, session: &Session) -> Result<()> {
        session.warn("Bots cannot be played yet: this only walks around in the simulated game.");
        let start = session.player()?.position;
        for (index, (x, y)) in WAY.into_iter().enumerate() {
            let point = Position::new(start.x + x, start.y + y);
            session.report(Event::Step {
                number: index + 1,
                total: WAY.len(),
                name: format!("go to {:.0}, {:.0}", point.x, point.y),
            });
            walk_to(session, point)?;
            session.debug("There. Resting for a moment.");
            session.sleep(REST)?;
        }
        Ok(())
    }
}

fn walk_to(session: &Session, point: Position) -> Result<()> {
    const TRIES: usize = 3;
    for _ in 0..TRIES {
        session.send(Command::Move(point))?;
        let arrived = session.wait_until(
            "walking to a point",
            Duration::from_secs(10),
            Duration::from_millis(250),
            || Ok(session.player()?.position.distance_to(point) <= CLOSE_ENOUGH),
        );
        match arrived {
            Err(Error::Timeout { .. }) => session.warn("Not there yet, trying again."),
            other => return other,
        }
    }
    Err(Error::CommandLost(format!(
        "walk to {:.0}, {:.0}",
        point.x, point.y
    )))
}
