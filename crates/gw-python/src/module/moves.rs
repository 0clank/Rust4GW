//! `gw.move` and `gw.fight`: walking and fighting.

use std::cell::RefMut;
use std::mem::take;
use std::time::Duration;

use gw_core::{Command, MapId, WalkableMark, range};
use gw_engine::farm::{self, ThroughOptions};
use gw_engine::{Exceptions, FightOptions, GoOptions, Leash, Looter, MoveOptions, Sweep, Walker};
use gw_json::setup::{keep_up, keep_up_always};
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use super::items::exceptions;
use super::values::{AgentArgument, Callback, Item, Point, Rarity, Seconds, SlotNumber};
use super::{Play, read, with, with_supplies};

/// How a walk or a fight ended without failing.
#[pyclass(eq, frozen, hash, module = "gw", rename_all = "SCREAMING_SNAKE_CASE")]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ended {
    /// The point was reached, or no foe is left.
    Done,
    /// Given up after the time limit.
    TimeLimit,
    /// The player is on another map.
    MapChanged,
    /// The party was wiped in a fight on the way.
    PartyWiped,
}

impl From<gw_engine::Ended> for Ended {
    fn from(ended: gw_engine::Ended) -> Self {
        match ended {
            gw_engine::Ended::Done => Self::Done,
            gw_engine::Ended::TimeLimit => Self::TimeLimit,
            gw_engine::Ended::MapChanged => Self::MapChanged,
            gw_engine::Ended::PartyWiped => Self::PartyWiped,
        }
    }
}

/// What a script says about a fight. The rest is as in the `fight` of the JSON file.
#[derive(Default)]
struct FightChanges {
    range: Option<f32>,
    timeout: Option<Duration>,
    chase: Option<bool>,
    call_target: Option<bool>,
    flag_heroes: Option<bool>,
    approach_first: Option<bool>,
    loot: Option<bool>,
    chests: Option<bool>,
    /// What is picked up or left whatever the user's settings say.
    leave: Vec<Rarity>,
    also: Vec<Item>,
    /// Breaks off when it says yes.
    until: Option<Py<PyAny>>,
}

impl FightChanges {
    fn read(options: Option<&Bound<PyDict>>) -> PyResult<Self> {
        let mut changes = Self::default();
        for (name, value) in options.into_iter().flatten() {
            match &*name.extract::<String>()? {
                "range" => changes.range = Some(value.extract()?),
                "timeout" => changes.timeout = Some(value.extract::<Seconds>()?.0),
                "chase" => changes.chase = Some(value.extract()?),
                "call_target" => changes.call_target = Some(value.extract()?),
                "flag_heroes" => changes.flag_heroes = Some(value.extract()?),
                "approach_first" => changes.approach_first = Some(value.extract()?),
                "loot" => changes.loot = Some(value.extract()?),
                "chests" => changes.chests = Some(value.extract()?),
                "leave" => changes.leave = value.extract()?,
                "also" => changes.also = value.extract()?,
                "until" => changes.until = Some(value.unbind()),
                other => {
                    return Err(PyTypeError::new_err(format!(
                        "there is no option {other:?} for fights"
                    )));
                }
            }
        }
        Ok(changes)
    }

    /// The one of the run, with what is said about items and chests.
    fn looter<'a>(&self, play: &'a Play) -> RefMut<'a, Looter> {
        let mut looter = play.looter.borrow_mut();
        looter.loot = self.loot.unwrap_or(play.fight.loot);
        looter.chests = self.chests.unwrap_or(play.fight.chests);
        looter
    }

    /// Walks or fights with the looter of the run. What `until` does may use that too in the meantime.
    fn fight(
        mut self,
        work: impl FnOnce(
            &Play,
            &mut Looter,
            &FightOptions,
            Option<&dyn Fn() -> bool>,
        ) -> gw_core::Result<gw_engine::Ended>,
    ) -> PyResult<Ended> {
        let until = self.until.take();
        let exceptions = exceptions(take(&mut self.leave), take(&mut self.also));
        let asks = until.is_some();
        let call = Callback::new(until);
        call.run(|play| {
            keep_up(&mut play.consumables.borrow_mut(), &play.session)?;
            let options = self.options(play);
            let mut looter = self.looter(play).clone();
            looter.exceptions = exceptions;
            let ask = || call.says_yes();
            let until = asks.then_some(&ask as &dyn Fn() -> bool);
            let ended = work(play, &mut looter, &options, until);
            looter.exceptions = Exceptions::default();
            play.looter.replace(looter);
            ended.map(Ended::from)
        })
    }

    fn options(&self, play: &Play) -> FightOptions {
        let fight = &play.fight;
        FightOptions {
            range: self.range.unwrap_or(fight.range),
            // No longer than the run may take
            timeout: self.timeout.unwrap_or(fight.timeout).min(play.time_left()),
            chase: self.chase.unwrap_or(fight.chase),
            call_target: self.call_target.unwrap_or(fight.call_target),
            flag_heroes: self.flag_heroes.unwrap_or(fight.flag_heroes),
            approach_first: self.approach_first.unwrap_or(fight.approach_first),
            lead_out: fight.lead_out,
            // Only goals of missions name these
            first: Vec::new(),
            // Scripts use their skills in an order of their own
            rules: None,
        }
    }
}

/// The looter of the run, with what the file says about items and chests.
pub(super) fn looter(play: &Play) -> Looter {
    FightChanges::default().looter(play).clone()
}

/// Uses what the user wants in every bot. What the bot itself uses waits for the next call that walks or fights.
// Utils.au3: MoveTo
fn keep_up_on_the_way(play: &Play) -> gw_core::Result<()> {
    keep_up_always(&mut play.consumables.borrow_mut(), &play.session)
}

const MOVE_LIMIT: Seconds = Seconds(Duration::from_secs(5 * 60));

fn move_to(
    play: &Play,
    to: &Point,
    precision: f32,
    timeout: Seconds,
) -> gw_core::Result<gw_engine::Ended> {
    let options = MoveOptions {
        precision,
        timeout: timeout.0.min(play.time_left()),
    };
    gw_engine::move_to(&play.session, to.0, &options)
}

/// Knows the ground of one map, as long as that stays the same.
pub struct Ground {
    map: MapId,
    mark: WalkableMark,
    pub(super) walker: Walker,
}

/// The one of the last walk, if it still fits. Travelling throws it away, see `places`.
pub(super) fn ground(play: &Play) -> gw_core::Result<Ground> {
    let session = &play.session;
    let look = || {
        read(session, |session| {
            Ok((session.map()?.id, session.walkable_mark()?))
        })
    };
    let known = play.ground.take();
    let (map, mark) = look()?;
    if let Some(known) = known.filter(|known| known.map == map && known.mark == mark) {
        return Ok(known);
    }
    let walker = Walker::start(session)?;
    // It waits until everything has loaded
    let (map, mark) = look()?;
    Ok(Ground { map, mark, walker })
}

/// Walking.
#[pymodule(submodule, name = "move")]
pub mod moves {
    use super::*;

    /// Goes to a point in a straight line without fighting.
    #[pyfunction(name = "move_to")]
    #[pyo3(signature = (to, precision = 100.0, timeout = MOVE_LIMIT))]
    fn move_to_point(to: Point, precision: f32, timeout: Seconds) -> PyResult<Ended> {
        with_supplies(|play| move_to(play, &to, precision, timeout).map(Ended::from))
    }

    /// Goes to several points one after the other without fighting. Ends early at the first one it does not reach.
    #[pyfunction]
    #[pyo3(signature = (path, precision = 100.0, timeout = MOVE_LIMIT))]
    fn follow(path: Vec<Point>, precision: f32, timeout: Seconds) -> PyResult<Ended> {
        with_supplies(|play| {
            for to in &path {
                keep_up_on_the_way(play)?;
                match move_to(play, to, precision, timeout)? {
                    gw_engine::Ended::Done => {}
                    ended => return Ok(ended.into()),
                }
            }
            Ok(Ended::Done)
        })
    }

    /// Goes to a point in a straight line and kills the foes that come close on the way. The options are those of `fight` in
    /// the JSON file.
    #[pyfunction]
    #[pyo3(signature = (to, **options))]
    fn walk_and_fight(to: Point, options: Option<&Bound<PyDict>>) -> PyResult<Ended> {
        FightChanges::read(options)?.fight(|play, looter, options, until| {
            looter.walk_and_fight_until(&play.session, to.0, options, until)
        })
    }

    /// Goes to a far point and finds the way around walls. `until()` is asked on the way, and during and after each skill: once
    /// it says yes, this ends at once.
    #[pyfunction]
    #[pyo3(signature = (to, fight = true, failures = 6, timeout = Seconds(Duration::from_secs(20 * 60)), until = None))]
    fn go_to(
        to: Point,
        fight: bool,
        failures: u32,
        timeout: Seconds,
        until: Option<Py<PyAny>>,
    ) -> PyResult<Ended> {
        let asks = until.is_some();
        let call = Callback::new(until);
        call.run(|play| {
            keep_up(&mut play.consumables.borrow_mut(), &play.session)?;
            let options = GoOptions {
                fight,
                failures,
                timeout: timeout.0.min(play.time_left()),
                ..GoOptions::default()
            };
            let mut ground = ground(play)?;
            ground.walker.set_looter(looter(play));
            let ask = || call.says_yes();
            let until = asks.then_some(&ask as &dyn Fn() -> bool);
            let result = ground
                .walker
                .go_to_until(&play.session, to.0, &options, until);
            if let Some(looter) = ground.walker.take_looter() {
                play.looter.replace(looter);
            }
            play.ground.replace(Some(ground));
            result.map(Ended::from)
        })
    }

    /// Goes to a point in a straight line past all foes. `while_running()` is called before each step, for example to use a
    /// skill that makes faster. False if something is in the way or the time is over. Raises Error if the player dies.
    #[pyfunction]
    #[pyo3(signature = (to, precision = 100.0, while_running = None, timeout = MOVE_LIMIT))]
    fn run_to(
        to: Point,
        precision: f32,
        while_running: Option<Py<PyAny>>,
        timeout: Seconds,
    ) -> PyResult<bool> {
        let call = Callback::new(while_running);
        call.run(|play| {
            let options = MoveOptions {
                precision,
                timeout: timeout.0.min(play.time_left()),
            };
            farm::run_to(&play.session, to.0, &options, &mut || {
                keep_up_on_the_way(play)?;
                call.call()
            })
        })
    }

    /// Goes close to a point through a crowd of foes. When they are in the way it tries other directions, and then the skill
    /// `free_with` on the player, or `charge_with` on the foe that is furthest away. `while_running()` is called before each step. It walks to points up to `spread` around the
    /// one it was told. False if the time is over. Raises Error if the player dies.
    #[pyfunction]
    #[pyo3(signature = (to, while_running = None, free_with = None, timeout = MOVE_LIMIT, spread = 50.0, charge_with = None))]
    fn run_through(
        to: Point,
        while_running: Option<Py<PyAny>>,
        free_with: Option<SlotNumber>,
        timeout: Seconds,
        spread: f32,
        charge_with: Option<SlotNumber>,
    ) -> PyResult<bool> {
        let call = Callback::new(while_running);
        call.run(|play| {
            let options = ThroughOptions {
                timeout: timeout.0.min(play.time_left()),
                free_with: free_with.map(|slot| slot.0),
                charge_with: charge_with.map(|slot| slot.0),
                spread,
            };
            farm::run_through(&play.session, to.0, &options, &play.unstuck, &mut || {
                keep_up_on_the_way(play)?;
                call.call()
            })
        })
    }

    /// Goes towards an agent, but not closer than `distance`. False as for `run_to`.
    #[pyfunction]
    #[pyo3(signature = (agent, distance = range::PLAYER_AGGRO))]
    fn approach(agent: AgentArgument, distance: f32) -> PyResult<bool> {
        with(|play| {
            let agent = read(&play.session, |session| session.agent(agent.0))?;
            match agent {
                Some(agent) => farm::approach(&play.session, &agent, distance),
                None => Ok(false),
            }
        })
    }

    /// Runs towards a foe until it has noticed the player. False if it is gone, or if that did not happen in time. Raises Error
    /// if the player dies.
    #[pyfunction]
    #[pyo3(signature = (foe, timeout = Seconds(Duration::from_secs(20))))]
    fn aggro(foe: AgentArgument, timeout: Seconds) -> PyResult<bool> {
        with(|play| farm::aggro(&play.session, foe.0, timeout.0.min(play.time_left())))
    }

    /// Starts to walk to a point, as a click on the ground does, and does not wait.
    #[pyfunction]
    fn start(to: Point) -> PyResult<()> {
        with(|play| play.session.send(Command::Move(to.0)))
    }

    /// Walks behind another player of the party until the next command, and does not wait.
    #[pyfunction]
    fn follow_player(player: AgentArgument) -> PyResult<()> {
        with(|play| play.session.send(Command::FollowPlayer(player.0)))
    }

    /// Sends `/stuck` if the player stands still, no foe is near and the last one is more than 10 seconds ago. The first call
    /// only starts to count them. True if it was sent.
    #[pyfunction]
    fn unstick() -> PyResult<bool> {
        with(|play| play.unstuck.unstick(&play.session))
    }

    /// Stops walking, attacking or using a skill.
    #[pyfunction]
    fn cancel() -> PyResult<()> {
        with(|play| play.session.send(Command::CancelAction))
    }
}

/// Fighting.
#[pymodule(submodule)]
pub mod fight {
    use super::*;

    /// Kills the foes around the player, with the skills from 1 to 8. Foes further than `leash_range` from `leash` are left
    /// alone. The options are those of `fight` in the JSON file.
    #[pyfunction]
    #[pyo3(signature = (leash = None, leash_range = 2_000.0, **options))]
    fn kill_foes(
        leash: Option<Point>,
        leash_range: f32,
        options: Option<&Bound<PyDict>>,
    ) -> PyResult<Ended> {
        let leash = leash.map(|center| Leash {
            center: center.0,
            range: leash_range,
        });
        FightChanges::read(options)?.fight(|play, looter, options, until| {
            looter.kill_foes_until(&play.session, options, leash, until)
        })
    }

    /// Searches the whole map. Goes to the points of `first` before that, as far as a way leads there. With `hunt` it goes to
    /// every foe that the compass shows, and otherwise only fights those that come close. Ground closer than `cover` counts as
    /// seen. The other options are those of `fight` in the JSON file.
    ///
    /// Once `until()` says yes, it ends at once. The next call on this map then goes on from there: it remembers what was seen
    /// and what is left of `first`.
    #[pyfunction]
    #[pyo3(signature = (first = Vec::new(), hunt = true, cover = None, **options))]
    fn sweep(
        first: Vec<Point>,
        hunt: bool,
        cover: Option<f32>,
        options: Option<&Bound<PyDict>>,
    ) -> PyResult<Ended> {
        let first: Vec<_> = first.iter().map(|at| at.0).collect();
        FightChanges::read(options)?.fight(|play, looter, options, until| {
            let usual = if hunt { Sweep::HUNT } else { Sweep::EXPLORE };
            let sweep = Sweep {
                hunt,
                cover: cover.unwrap_or(usual.cover),
                timeout: usual.timeout.min(play.time_left()),
                ..usual
            };
            let mut ground = ground(play)?;
            let walker = &mut ground.walker;
            walker.set_looter(looter.clone());
            let before = walker.set_fight(options.clone());
            let mut between = || keep_up(&mut play.consumables.borrow_mut(), &play.session);
            let result = walker.sweep_until(&play.session, &sweep, &first, &mut between, until);
            walker.set_fight(before);
            if let Some(used) = walker.take_looter() {
                *looter = used;
            }
            play.ground.replace(Some(ground));
            result
        })
    }
}
