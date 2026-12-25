//! `gw.map`, `gw.travel` and `gw.npc`: where the player is, how it gets elsewhere, and who it talks to.

use std::time::Duration;

use gw_api::npc::{Faction, NpcFilter};
use gw_core::{Command, Instance, ModelId, Named};
use gw_engine::farm::{self, WayOut};
use gw_engine::{Ended, Journey, Walker};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use super::moves::looter;
use super::values::{AgentArgument, AnswerArgument, Map, Point, Seconds, Title};
use super::{Play, Refused, enter, read, with, with_supplies};

fn is_in(instance: Instance) -> PyResult<bool> {
    with(|play| {
        let map = read(&play.session, |session| session.map())?;
        Ok(map.instance == instance)
    })
}

/// The current map.
#[pymodule(submodule)]
pub mod map {
    use super::*;

    #[pyfunction]
    fn id() -> PyResult<u32> {
        with(|play| Ok(read(&play.session, |session| session.map())?.id.0))
    }

    /// Such as "Mount Qinkai". None if it is not known.
    #[pyfunction]
    fn name() -> PyResult<Option<&'static str>> {
        with(|play| {
            let map = read(&play.session, |session| session.map())?;
            Ok(gw_data::maps::display_name(map.id))
        })
    }

    /// Whether the player is on this map, given by its name as in the bot files or by its ID.
    #[pyfunction]
    fn is_on(map: Map) -> PyResult<bool> {
        with(|play| Ok(read(&play.session, |session| session.map())?.id == map.0))
    }

    #[pyfunction]
    fn is_outpost() -> PyResult<bool> {
        is_in(Instance::Outpost)
    }

    #[pyfunction]
    fn is_explorable() -> PyResult<bool> {
        is_in(Instance::Explorable)
    }

    /// Waits until the player is on this map and everything has loaded.
    #[pyfunction]
    #[pyo3(signature = (map, timeout = Seconds(Duration::from_secs(30))))]
    fn wait_for_map(map: Map, timeout: Seconds) -> PyResult<()> {
        with(|play| gw_api::travel::wait_for_map(&play.session, map.0, timeout.0))
    }

    /// Waits until the map has loaded, and skips cinematics. Returns at once if there is nothing to wait for.
    #[pyfunction]
    fn wait_loaded() -> PyResult<()> {
        with(|play| gw_engine::cinematics::wait_loaded(&play.session).map(|_| ()))
    }

    /// Foes killed and foes left on this map. Only counted in hard mode.
    #[pyfunction]
    fn vanquish() -> PyResult<(u32, u32)> {
        with(|play| {
            let foes = read(&play.session, |session| session.vanquish())?;
            Ok((foes.killed, foes.left))
        })
    }

    /// Raises Error if foes are left.
    #[pyfunction]
    fn check_vanquished() -> PyResult<()> {
        with(|play| gw_api::vanquish::check_vanquished(&play.session))
    }
}

/// The ground of the map before is of no use, nor are the foes on it.
fn forget_ground(play: &Play) {
    play.ground.take();
}

/// Getting to other maps.
#[pymodule(submodule)]
pub mod travel {
    use super::*;

    /// Travels to an outpost, in the district the user has chosen. Does nothing if the player is there already.
    #[pyfunction]
    fn travel_to(outpost: Map) -> PyResult<()> {
        with(|play| {
            forget_ground(play);
            gw_api::travel::travel_to(&play.session, outpost.0, play.districts)
        })
    }

    /// Gets ready in the middle of a run, as before it. With fewer than `free_slots` empty slots the bags are cleared first, as
    /// far as the user permits it, which can lead to another town. In an outpost, this then sets the mode and the party: the
    /// team of the user for a party of this size, or without one the heroes that were there when the run began. Outside of an
    /// outpost it only looks after the bags. Raises Refused if there still are too few empty slots.
    #[pyfunction]
    #[pyo3(signature = (hard_mode = None, free_slots = None))]
    fn prepare_town(hard_mode: Option<bool>, free_slots: Option<u32>) -> PyResult<()> {
        let play = enter()?;
        // The ground can be another one afterwards, also if this fails
        forget_ground(&play);
        let ready = play.town.prepare(&play, hard_mode, free_slots);
        ready.map_err(|error| match error {
            gw_core::Error::Refused(why) => Refused::new_err(why),
            error => play.raise(error),
        })
    }

    /// Leaves an outpost on foot. The last point of `way` is the exit to `map`. If the player begins far away from it, this
    /// goes back once, along the points of `back`, and out again: then every later run begins at the exit. After the script, the
    /// party resigns, or travels without `resign`. `map` can be the outpost itself, if the area behind it has the same ID.
    #[pyfunction]
    #[pyo3(signature = (way, map, back = Vec::new(), resign = true))]
    fn leave_outpost(way: Vec<Point>, map: Map, back: Vec<Point>, resign: bool) -> PyResult<()> {
        let positions = |points: Vec<Point>| -> Vec<_> { points.iter().map(|at| at.0).collect() };
        let (way, back) = (positions(way), positions(back));
        with(|play| {
            forget_ground(play);
            let out = WayOut {
                way: &way,
                map: map.0,
                back: &back,
            };
            play.resigns.set(resign);
            farm::leave_outpost(&play.session, &out)
        })
    }

    /// Enters the mission of the outpost: goes to the NPC near the point `at` and gives these answers. After the script, the
    /// party then resigns instead of travelling.
    #[pyfunction]
    fn enter_mission(at: Point, dialogs: Vec<AnswerArgument>) -> PyResult<()> {
        let dialogs: Vec<_> = dialogs.into_iter().map(|answer| answer.0).collect();
        with(|play| {
            forget_ground(play);
            play.resigns.set(true);
            farm::enter_mission(&play.session, at.0, &dialogs)
        })
    }

    /// Enters the challenge or mission of the outpost, as its button does, and waits until `map` has loaded. That can have the
    /// ID of the outpost. Raises CommandLost if nothing happens within `timeout` seconds. After the script, the party then
    /// resigns instead of travelling.
    #[pyfunction]
    #[pyo3(signature = (map, timeout = Seconds(Duration::from_secs(60))))]
    fn enter_challenge(map: Map, timeout: Seconds) -> PyResult<()> {
        with(|play| {
            forget_ground(play);
            // The party comes back to where it was. A script can have gone there from another outpost
            let here = read(&play.session, |session| session.map())?;
            if here.instance == Instance::Outpost && play.start.get().is_some() {
                play.start.set(Some(here.id));
            }
            play.resigns.set(true);
            let limit = timeout.0.min(play.time_left());
            gw_api::travel::enter_challenge(&play.session, map.0, limit)
        })
    }

    /// Finds the way out of the map to the exit nearest to `at`, waits until the map behind it has loaded, and gives its ID. For
    /// exits whose way is not known. With `map` it has to be that one, and after the script, the party then resigns instead of
    /// travelling. On the way it fights, picks up items and opens chests.
    #[pyfunction]
    #[pyo3(signature = (at, map = None))]
    fn find_exit(at: Point, map: Option<Map>) -> PyResult<u32> {
        with_supplies(|play| {
            let session = &play.session;
            forget_ground(play);
            if map.is_some() {
                play.resigns.set(true);
            }
            let mut walker = Walker::start(session)?;
            walker.set_looter(looter(play));
            let result = match map {
                Some(map) => walker.exit(session, at.0, map.0),
                None => walker.exit_anywhere(session, at.0),
            };
            if let Some(looter) = walker.take_looter() {
                play.looter.replace(looter);
            }
            match result? {
                Ended::Done => Ok(read(session, |session| session.map())?.id.0),
                _ => Err(gw_core::Error::Failed(format!(
                    "the player did not get to the exit at {}, {}",
                    at.0.x, at.0.y
                ))),
            }
        })
    }

    /// Walks to another map, through all that lie between, and gives the ID of the last one: during a festival it can be another
    /// one than that of the usual town. On the way it fights, picks up items and opens chests. Raises Error if no way on foot is
    /// known or open.
    #[pyfunction]
    fn walk_to(map: Map) -> PyResult<u32> {
        with_supplies(|play| {
            let session = &play.session;
            forget_ground(play);
            let journey = Journey {
                to: map.0,
                limit: Journey::LIMIT.min(play.time_left()),
            };
            let mut walker = Walker::start(session)?;
            walker.set_looter(looter(play));
            let result = walker.walk_to(session, &journey, &mut |_| Ok(()));
            if let Some(looter) = walker.take_looter() {
                play.looter.replace(looter);
            }
            match result? {
                Ended::Done => Ok(read(session, |session| session.map())?.id.0),
                Ended::PartyWiped => Err(gw_core::Error::PartyWiped),
                Ended::TimeLimit => Err(gw_core::Error::Timeout {
                    what: "walking to another map".into(),
                    limit: journey.limit,
                }),
                Ended::MapChanged => Err(gw_core::Error::Failed(
                    "the player was sent to another map on the way".into(),
                )),
            }
        })
    }

    /// Walks straight through an exit into another map. The player should be close to it already.
    #[pyfunction]
    fn exit_to(at: Point, map: Map) -> PyResult<()> {
        with(|play| {
            forget_ground(play);
            gw_api::travel::exit_to(&play.session, at.0, map.0)
        })
    }

    /// Walks straight through an exit, wherever it leads, and gives the ID of the map behind it. The player should be close to it
    /// already.
    #[pyfunction]
    fn take_exit(at: Point) -> PyResult<u32> {
        with(|play| {
            forget_ground(play);
            Ok(gw_api::travel::take_exit(&play.session, at.0)?.0)
        })
    }

    /// Gives up and goes back to the outpost the party came from: the `start` of the JSON file if left out.
    #[pyfunction]
    #[pyo3(signature = (outpost = None))]
    fn resign_and_return(outpost: Option<Map>) -> PyResult<()> {
        with(|play| {
            forget_ground(play);
            let outpost = outpost.map(|outpost| outpost.0).or(play.start.get());
            let outpost = outpost.ok_or_else(|| {
                let why = "this bot has no outpost to go back to, so the script has to name one";
                gw_core::Error::Failed(why.into())
            })?;
            gw_api::travel::resign_and_return(&play.session, outpost)
        })
    }
}

/// Talking.
#[pymodule(submodule)]
pub mod npc {
    use super::*;

    type Page = (u32, Option<String>, Vec<(u32, Option<String>)>);

    /// Kneels, so that the champion of a god appears in front of its statue. Look whether it did.
    #[pyfunction]
    fn kneel() -> PyResult<()> {
        with(|play| play.session.send(Command::Kneel))
    }

    /// Goes to the nearest NPC, near the point `at` or of this model, and gives these answers one after the other, each by its text
    /// or number.
    #[pyfunction]
    #[pyo3(signature = (at = None, model = None, dialogs = Vec::new()))]
    fn talk(at: Option<Point>, model: Option<u32>, dialogs: Vec<AnswerArgument>) -> PyResult<()> {
        let filter = NpcFilter {
            at: at.map(|at| at.0),
            model: model.map(ModelId),
        };
        let dialogs: Vec<_> = dialogs.into_iter().map(|answer| answer.0).collect();
        with(|play| gw_api::npc::talk(&play.session, &filter, &dialogs))
    }

    /// Gives these answers in the open dialog. By their text only after `watch_dialogs`, or raises Error.
    #[pyfunction]
    fn answer(dialogs: Vec<AnswerArgument>) -> PyResult<()> {
        let dialogs: Vec<_> = dialogs.into_iter().map(|answer| answer.0).collect();
        with(|play| gw_api::npc::answer(&play.session, &dialogs))
    }

    /// From now on `offers` tells what NPCs offer. To be called before talking to them. Raises Error if that cannot be read.
    #[pyfunction]
    fn watch_dialogs() -> PyResult<()> {
        with(|play| play.session.send(Command::WatchDialogs))
    }

    /// The answers that the open dialog offers now, each with its number and its text. The text is None if it is not known, and
    /// the list is empty without a dialog. Raises Error without `watch_dialogs`.
    #[pyfunction]
    fn offers() -> PyResult<Vec<(u32, Option<String>)>> {
        with(|play| {
            let window = read(&play.session, |session| session.dialog())?;
            let window = window.ok_or_else(|| {
                let why = "what NPCs offer is only known after gw.npc.watch_dialogs()";
                gw_core::Error::Failed(why.into())
            })?;
            let offers = window.offers.into_iter();
            Ok(offers.map(|offer| (offer.id.0, offer.text)).collect())
        })
    }

    /// Goes to this NPC, an agent or its number, in a straight line, and talks to it.
    #[pyfunction]
    fn open(npc: AgentArgument) -> PyResult<()> {
        with(|play| {
            // The same NPC can have opened its shop the first time already
            if play.talked_to.get().map(|(before, _)| before) != Some(npc.0) {
                let news = read(&play.session, |session| session.shop_news(0))?;
                let count = news.map_or(0, |news| news.count);
                play.talked_to.set(Some((npc.0, count)));
            }
            gw_api::npc::go_to_npc(&play.session, npc.0)
        })
    }

    /// The open dialog once all of it is there: number of the NPC, its text, and the same as `offers`. None if there is none.
    /// Raises Error without `watch_dialogs`.
    #[pyfunction]
    #[pyo3(signature = (timeout = Seconds(Duration::from_secs(3))))]
    fn dialog(timeout: Seconds) -> PyResult<Option<Page>> {
        with(|play| {
            let window = gw_api::npc::wait_for_dialog(&play.session, timeout.0)?;
            Ok(window.and_then(|window| {
                let offers = window.offers.into_iter();
                let offers = offers.map(|offer| (offer.id.0, offer.text));
                Some((window.npc?.0, window.text, offers.collect()))
            }))
        })
    }

    /// The name of an NPC in the language of the game. None if it is not known, or not yet: the game tells it a moment after
    /// the first question. Always None without `watch_dialogs`.
    #[pyfunction]
    fn name(npc: AgentArgument) -> PyResult<Option<String>> {
        with(|play| read(&play.session, |session| session.name(Named::Agent(npc.0))))
    }

    /// After `open`: asks the trader whose dialog is open for the price of all its wares, for the recording, and buys nothing. False if it is
    /// no trader. Needs `watch_dialogs` before it was opened.
    #[pyfunction]
    fn ask_prices(npc: AgentArgument) -> PyResult<bool> {
        with(|play| {
            let talked_to = play.talked_to.get().filter(|(whom, _)| *whom == npc.0);
            match talked_to {
                Some((_, before)) => gw_api::trade::ask_for_prices(&play.session, npc.0, before),
                None => Ok(false),
            }
        })
    }

    /// Takes the blessing for a title such as "norn" or "asura" from the NPC near this point. False if the title has 160,000
    /// points: then it does nothing.
    #[pyfunction]
    fn take_title_blessing(at: Point, title: Title) -> PyResult<bool> {
        with(|play| gw_api::npc::take_title_blessing(&play.session, at.0, title.0))
    }

    /// Takes the blessing of the shrine near this point: "luxon" or "kurzick".
    #[pyfunction]
    fn take_blessing(at: Point, faction: &str) -> PyResult<()> {
        let faction = match faction {
            "luxon" => Faction::Luxon,
            "kurzick" => Faction::Kurzick,
            other => {
                return Err(PyValueError::new_err(format!(
                    "a faction is \"luxon\" or \"kurzick\", not {other:?}"
                )));
            }
        };
        with(|play| gw_api::npc::take_blessing(&play.session, at.0, faction))
    }
}
