//! Records what the user plays by hand, on a thread of its own, and saves it as a bot.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, io, thread};

use gw_core::{ClientId, Command, Control, Error, Game, MapId, Result};
use gw_record::EVERY;
use gw_record::route::{Route, RouteRecorder};

use crate::worker::{Message, SharedClients, Workers, crashed};

/// The steps are sent to the window this often, if there are new ones.
const TELL: Duration = Duration::from_secs(1);

/// Something new about the recording.
#[derive(Debug)]
pub enum ByHand {
    /// The client is open. The user can begin to play.
    Began,
    /// What was played so far.
    Played(Box<Route>),
    /// Always the last one, whatever happened, with why it ended if that was not the user.
    Ended(Result<()>),
}

impl Workers {
    /// Until `control` is stopped or the game is closed.
    pub fn record(&self, client: ClientId, clients: SharedClients, control: Control) {
        let messages = self.messages.clone();
        let say = move |news| {
            // Nobody listens any more: the window is closed
            let _ = messages.send_blocking(Message::ByHand(news));
        };
        let say_failed = say.clone();
        let name = "recording by hand".to_owned();
        let started = thread::Builder::new().name(name).spawn(move || {
            let work = || record(client, &clients, &control, &say);
            let result = catch_unwind(AssertUnwindSafe(work));
            say(ByHand::Ended(
                result.unwrap_or_else(|panic| Err(crashed(&*panic))),
            ));
        });
        if let Err(error) = started {
            let why = format!("there is no thread for the recording: {error}");
            say_failed(ByHand::Ended(Err(Error::Failed(why))));
        }
    }
}

fn record(
    client: ClientId,
    clients: &SharedClients,
    control: &Control,
    say: &dyn Fn(ByHand),
) -> Result<()> {
    let game = clients.open(client)?;
    if game.map().is_ok_and(|map| map.id == MapId(0)) {
        return Err(Error::Failed("no character is in the game".into()));
    }
    // Without it, the recording says itself that the answers are missing
    if let Err(Error::GameClosed) = game.send(&Command::WatchDialogs) {
        return Err(Error::GameClosed);
    }
    say(ByHand::Began);
    let mut recorder = RouteRecorder::new();
    let result = play_along(&mut recorder, &*game, control, say);
    say(ByHand::Played(Box::new(recorder.end())));
    result
}

fn play_along(
    recorder: &mut RouteRecorder,
    game: &dyn Game,
    control: &Control,
    say: &dyn Fn(ByHand),
) -> Result<()> {
    let mut told = (game.now(), Route::default());
    loop {
        // Also once after Stop, for the last moment
        let is_last = control.is_stopped();
        recorder.look(game)?;
        if is_last {
            return Ok(());
        }
        let now = game.now();
        if now >= told.0 + TELL && told.1 != *recorder.route() {
            told = (now, recorder.route().clone());
            say(ByHand::Played(Box::new(told.1.clone())));
        }
        game.sleep(EVERY);
    }
}

/// The file for a bot with this name. An error for the user if there can be none.
pub fn file_for(folder: &Path, name: &str) -> std::result::Result<PathBuf, String> {
    let is_bad = |letter: char| letter.is_control() || "\\/:*?\"<>|".contains(letter);
    let file = name.replace(is_bad, " ");
    let file = file.trim().trim_end_matches(['.', ' ']);
    if file.is_empty() {
        return Err("Give the bot a name first.".into());
    }
    if file.chars().count() > 80 {
        return Err("This name is too long for a file.".into());
    }
    // Windows keeps these for itself, whatever the ending
    let first = file.split('.').next().unwrap_or(file).trim();
    let device = first.to_uppercase();
    let is_numbered = |kind: &str| {
        let number = device.strip_prefix(kind);
        number.is_some_and(|rest| rest.len() == 1 && rest.chars().all(|it| it.is_ascii_digit()))
    };
    if ["CON", "PRN", "AUX", "NUL"].contains(&&*device) || is_numbered("COM") || is_numbered("LPT")
    {
        return Err("Windows does not allow a file with this name.".into());
    }
    Ok(folder.join(format!("{file}.json")))
}

/// Writes the file whole or not at all. An existing one is only replaced if `replace` says so.
pub fn write(path: &Path, text: &str, replace: bool) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    if !replace {
        let mut file = fs::File::create_new(path)?;
        return io::Write::write_all(&mut file, text.as_bytes()).inspect_err(|_| {
            // Half a bot is of no use
            let _ = fs::remove_file(path);
        });
    }
    let new = path.with_extension("new");
    fs::write(&new, text)?;
    fs::rename(&new, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_becomes_a_file_that_windows_takes() {
        let file = |name| file_for(Path::new("own"), name);
        assert_eq!(
            file(" Run: a/b "),
            Ok(Path::new("own").join("Run  a b.json"))
        );
        assert_eq!(file("../up"), Ok(Path::new("own").join(".. up.json")));
        assert_eq!(file("Console."), Ok(Path::new("own").join("Console.json")));
        for bad in [
            "",
            "  ",
            "...",
            "//",
            "nul",
            "Com1",
            "con.old",
            &"x".repeat(81),
        ] {
            assert!(file(bad).is_err(), "{bad:?}");
        }
    }
}
