//! Plays one Python bot on one game client, for the window. A program of its own, so that the window works without Python and
//! goes on when a script crashes.
//!
//! It reads [`Told`] and writes [`Said`], see `gw_python::lines`. It ends after the run, or when the window is gone.

mod module;
mod play;
mod script;
mod simulated;
#[cfg(test)]
mod tests;

use std::io::Write;
use std::process::ExitCode;
use std::sync::Arc;
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use gw_api::GameClients;
use gw_core::{ClientId, Clients, Control, Game, Result};
use gw_python::lines::{Played, Said, Start, Told};

fn main() -> ExitCode {
    let mut first = String::new();
    let first = match std::io::stdin().read_line(&mut first) {
        Ok(0) | Err(_) => None,
        Ok(_) => Some(serde_json::from_str(&first)),
    };
    let start = match first {
        Some(Ok(Told::Start(start))) => start,
        Some(Err(error)) => {
            eprintln!("The first line cannot be read: {error}");
            return ExitCode::FAILURE;
        }
        _ => {
            eprintln!("The window starts this program. See docs/python.md.");
            return ExitCode::FAILURE;
        }
    };

    // Before the thread that listens to the window
    script::start_python();
    let control = Control::new();
    if start.is_taken_over {
        control.take_over();
    }
    let buttons = control.clone();
    let patience = start.patience;
    let listener = thread::Builder::new().name("window".into()).spawn(move || {
        for line in std::io::stdin().lines().map_while(|line| line.ok()) {
            match serde_json::from_str(&line) {
                Ok(Told::Stop) => buttons.stop(),
                Ok(Told::TakeOver) => buttons.take_over(),
                Ok(Told::Release) => buttons.release(),
                Ok(Told::Start(_)) => eprintln!("A bot is running already"),
                Err(error) => eprintln!("A line cannot be read: {error}"),
            }
        }
        // The window is gone, so nobody else would end a script that does not stop
        buttons.stop();
        thread::sleep(patience);
        std::process::exit(1);
    });
    if let Err(error) = listener {
        eprintln!("There is no thread to listen to the window: {error}");
        return ExitCode::FAILURE;
    }

    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let seed = seed.as_nanos() as u64;
    let result =
        open(&start).and_then(|game| play::play(&start, game, control, seed, Arc::new(say)));
    say(Said::Ended(result.into()));
    // Threads of the script do not keep it running
    std::process::exit(0)
}

fn open(start: &Start) -> Result<Box<dyn Game>> {
    match start.game {
        Played::Real => GameClients.open(ClientId(start.client)),
        Played::Simulated => Ok(Box::new(simulated::scenario().start_in_real_time())),
    }
}

/// If the window does not listen any more, the thread that hears it ends the run.
fn say(said: Said) {
    if let Ok(line) = serde_json::to_string(&said) {
        let mut output = std::io::stdout().lock();
        let _ = writeln!(output, "{line}").and_then(|()| output.flush());
    }
}
