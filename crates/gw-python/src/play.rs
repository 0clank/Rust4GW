//! One run of a Python bot: what the JSON file says is done first, then the script gets the game.

use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::SystemTime;

use gw_api::faction::has_to_hand_in;
use gw_api::travel::{resign_and_return, travel_to};
use gw_core::{Control, Error, Event, Faction, Game, Instance, Level, MapId, Result, Session};
use gw_json::{Mistake, Setup, format, read_file};
use gw_python::lines::{Played, Said, Start};
use gw_python::not_built_yet;

use crate::module::{Play, Tell, notes, read};
use crate::script::{Loaded, Script};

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
    let mut setup = Setup::new(bot, choices.clone());
    let notes = notes::folder(&start.conf, start.game == Played::Simulated);
    let play = Rc::new(Play::new(session, bot, &choices, &setup, notes));
    let session = &play.session;

    let script = Script::enter(Rc::clone(&play), Arc::clone(&say))?;
    // Before anything happens in the game, so that a mistake in it is found at once
    let Loaded { run, stay_in } = script.load(&path)?;
    say(Said::Began);
    let faction = bot.faction.map(Faction::from);
    let result = begin(&play, &mut setup, stay_in, faction).and_then(|()| script.call(&path, &run));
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

/// The same as for a JSON bot, except for a script that can stay where the last run has ended.
fn begin(
    play: &Play,
    setup: &mut Setup,
    stay_in: Option<MapId>,
    faction: Option<Faction>,
) -> Result<()> {
    setup.check(&play.session)?;
    setup.make_room(&play.session)?;
    setup.apply_general(&play.session)?;
    // Not before the bags are cleared, which can lead to another town
    if let Some(outpost) = stay_in
        && can_stay_in(play, outpost, faction)?
    {
        setup.start = Some(outpost);
        play.start.set(Some(outpost));
    }
    let places = setup.prepare(&play.session)?;
    play.places.replace(places);
    play.town.note_heroes(&play.session)
}

/// Whether the player is in this outpost, or comes back to it by resigning. Not if faction points have to be handed in first,
/// as that is done in another town.
// Zodiac.au3: SetupZodiacFarm, ZodiacFarm
fn can_stay_in(play: &Play, outpost: MapId, faction: Option<Faction>) -> Result<bool> {
    let session = &play.session;
    let map = read(session, |session| session.map())?;
    if map.id != outpost {
        return Ok(false);
    }
    if let Some(faction) = faction
        && has_to_hand_in(session, faction)?
    {
        return Ok(false);
    }
    match resign_and_return(session, outpost) {
        Ok(()) => Ok(true),
        Err(error @ (Error::Stopped | Error::GameClosed)) => Err(error),
        Err(error) => {
            session.warn(format!("Going back did not work: {error}"));
            Ok(false)
        }
    }
}

/// As a JSON bot does, see docs/decisions.md, 52.
fn go_back(play: &Play) -> Result<()> {
    // It began where the player stood, and leaves the player where the script has ended
    let Some(start) = play.start.get() else {
        return Ok(());
    };
    let map = read(&play.session, |session| session.map())?;
    if map.instance == Instance::Outpost {
        return Ok(());
    }
    if play.resigns.get() {
        // All farms in src/farms: ResignAndReturnToOutpost
        match resign_and_return(&play.session, start) {
            Err(error @ (Error::Stopped | Error::GameClosed)) => return Err(error),
            Err(error) => play
                .session
                .warn(format!("Resigning did not work, so we travel: {error}")),
            Ok(()) => return Ok(()),
        }
    }
    travel_to(&play.session, start, play.districts)
}
