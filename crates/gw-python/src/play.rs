//! One run of a Python bot: what the JSON file says is done first, then the script gets the game.

use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::SystemTime;

use gw_api::travel::{resign_and_return, travel_to};
use gw_core::{Control, Error, Event, Game, Instance, Level, MapId, Result, Session};
use gw_json::{Mistake, Setup, format, read_file};
use gw_python::lines::{Said, Start};
use gw_python::not_built_yet;

use crate::module::{Play, Tell, read};
use crate::script::Script;

/// Plays the bot on this game, and says everything but how it ended. `seed` makes the random numbers.
pub fn play(
    start: &Start,
    game: Box<dyn Game>,
    control: Control,
    seed: u64,
    say: Tell,
) -> Result<()> {
    let refuse = |reasons: Vec<Mistake>| {
        for reason in reasons {
            say(Said::Message {
                level: Level::Error,
                text: reason.to_string(),
            });
        }
        Error::Failed("the bot file cannot be played".into())
    };
    let file = read_file(&start.bot, SystemTime::now()).map_err(refuse)?;
    let missing = not_built_yet(&file);
    if !missing.is_empty() {
        return Err(refuse(missing));
    }
    let bot = file.bot(start.variant.as_deref()).map_err(refuse)?;
    let path = match &bot.play {
        format::Play::Script(name) => start.bot.parent().unwrap_or(Path::new("")).join(name),
        format::Play::Actions(_) => return Err(Error::Failed("this is no Python bot".into())),
    };

    // The check of the file finds this already
    let Some(outpost) = bot.start else {
        return Err(Error::Failed(
            "a script needs an outpost to start in".into(),
        ));
    };

    // BotsHub.au3: RunFarmLoop. The login and character screens have the map 0
    if game.map().is_ok_and(|map| map.id == MapId(0)) {
        return Err(Error::Failed("no character is in the game".into()));
    }
    let report = Arc::clone(&say);
    let session = Session::new(
        // Python needs it to live as long as the program, and one program plays one run
        Box::leak(game),
        control,
        seed,
        move |event: Event| report(event.into()),
    );
    let mut choices = start.choices();
    for problem in choices.read_files(&start.conf) {
        session.warn(problem);
    }
    let setup = Setup::new(bot, choices);
    let play = Rc::new(Play::new(session, bot, &setup, outpost));
    let session = &play.session;

    let script = Script::enter(Rc::clone(&play), Arc::clone(&say))?;
    // Before anything happens in the game, so that a mistake in it is found at once
    let run = script.load(&path)?;
    say(Said::Began);
    let result = begin(&play, &setup).and_then(|()| script.call(&path, &run));
    match &result {
        Err(Error::Stopped | Error::GameClosed | Error::Refused(_)) => return result,
        Err(error) => session.warn(format!("The run failed: {error}")),
        Ok(()) => {}
    }
    match go_back(&play) {
        Err(error @ (Error::Stopped | Error::GameClosed)) => Err(error),
        Err(error) => {
            // The next run travels there anyway
            session.warn(format!("The way back to the outpost failed: {error}"));
            result
        }
        Ok(()) => result,
    }
}

/// The same as for a JSON bot.
fn begin(play: &Play, setup: &Setup) -> Result<()> {
    setup.check(&play.session)?;
    setup.make_room(&play.session)?;
    let places = setup.prepare(&play.session)?;
    play.places.replace(places);
    Ok(())
}

/// As a JSON bot does, see docs/decisions.md, 52.
fn go_back(play: &Play) -> Result<()> {
    let map = read(&play.session, |session| session.map())?;
    if map.instance == Instance::Outpost {
        return Ok(());
    }
    if play.resigns.get() {
        // All farms in src/farms: ResignAndReturnToOutpost
        match resign_and_return(&play.session, play.start) {
            Err(error @ (Error::Stopped | Error::GameClosed)) => return Err(error),
            Err(error) => play
                .session
                .warn(format!("Resigning did not work, so we travel: {error}")),
            Ok(()) => return Ok(()),
        }
    }
    travel_to(&play.session, play.start, play.districts)
}
