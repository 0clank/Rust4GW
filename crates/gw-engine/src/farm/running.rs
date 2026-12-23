//! Running past foes, and out of the outpost.

use std::time::Duration;

use gw_api::npc::{NpcFilter, talk};
use gw_api::travel::{exit_to, exit_to_part};
use gw_core::{
    Agent, AgentId, Command, DialogId, Error, Instance, MapId, Position, Result, Session,
    SkillSlot, range,
};

use super::{Unstuck, foes, here, use_skill};
use crate::movement::{MoveOptions, move_to};
use crate::watch::{Around, finish};
use crate::{Ended, GoOptions, Walker, cinematics::wait_loaded};

const STEP_PAUSE: Duration = Duration::from_millis(100);
const DETOUR: f32 = range::AREA * 1.5;
const DETOUR_PAUSE: Duration = Duration::from_secs(1);
const BLOCKED_DETOUR: u32 = 3;
const BLOCKED_END: u32 = 14;

/// Goes to a point in a straight line, and does something else before each step, such as using a skill that makes faster.
///
/// False if something is in the way or the time is over: a bot can still go on from where the player is. Dying is an error.
// Utils.au3: MoveTo with $doWhileRunning. The bots do not look whether it arrived
pub fn run_to(
    session: &Session,
    to: Position,
    options: &MoveOptions,
    while_running: &mut dyn FnMut() -> Result<()>,
) -> Result<bool> {
    here(session, |watch| {
        let start = session.now();
        let precision = options.precision.max(2.0);
        let mut around = Around::new(session);
        let mut blocked = 0;
        loop {
            let me = watch.me()?;
            if me.is_dead() || me.has_no_health() {
                return Err(Error::Failed("the player died on the way".into()).into());
            }
            if me.position.distance_to(to) <= precision {
                return Ok(true);
            }
            if blocked > BLOCKED_END || session.now().saturating_sub(start) > options.timeout {
                session.debug(format!("Did not get to {}, {}", to.x, to.y));
                return Ok(false);
            }
            while_running()?;
            watch.send(Command::Move(to))?;
            session.sleep_with_ping(STEP_PAUSE)?;
            if !watch.me()?.is_moving() {
                blocked += 1;
                if blocked > BLOCKED_DETOUR {
                    watch.send(Command::Move(around.next(to, DETOUR)))?;
                    session.sleep(DETOUR_PAUSE)?;
                }
            }
        }
    })
}

/// Uses the lever, gate or anything else nearest to a point. Whether that did something cannot be read. Dying is an error, and
/// so is it if nothing is there.
///
/// Where time counts and a lost command would spoil the run, `times` uses it several times, a second apart.
// SoO.au3: InteractWithTorchOrBrazierAt
pub fn use_object(session: &Session, at: Position, times: u32) -> Result<()> {
    let mut walker = Walker::start(session)?;
    let ended = finish((|| {
        let watch = walker.on_map(session)?;
        walker.use_here(&watch, at, false, times)?;
        Ok(Ended::Done)
    })())?;
    if ended == Ended::MapChanged {
        return Err(Error::NotLoaded);
    }
    match is_dead(session)? {
        true => Err(Error::Failed("the player died on the way".into())),
        false => Ok(()),
    }
}

/// How often it stood still before each step to get free.
const THROUGH_DETOUR: u32 = 6;
const THROUGH_STUCK: u32 = 8;
const THROUGH_SKILL: u32 = 10;
const THROUGH_PAUSE: Duration = Duration::from_millis(50);

/// How [`run_through`] walks.
// Utils.au3: default_move_options
#[derive(Clone, Copy, Debug)]
pub struct ThroughOptions {
    pub timeout: Duration,
    /// A skill for the player that frees it, such as Heart of Shadow.
    pub free_with: Option<SkillSlot>,
    /// A skill that does it by leading to a foe, such as Death's Charge. It is used on the one furthest away.
    pub charge_with: Option<SkillSlot>,
    /// It goes to points this far from the one it was told, in another direction each time.
    pub spread: f32,
}

/// Goes close to a point ([`range::NEARBY`]) through a crowd of foes that stand in the way, and does something else before each
/// step. When it does not get on, it tries other directions, then `/stuck` if no foe is near, and then the skill `free_with` or
/// `charge_with`.
///
/// False if the time is over: the foes are all around then. Dying is an error.
// Utils.au3: MoveAvoidingBodyBlock, without its option for chests
pub fn run_through(
    session: &Session,
    to: Position,
    options: &ThroughOptions,
    unstuck: &Unstuck,
    while_running: &mut dyn FnMut() -> Result<()>,
) -> Result<bool> {
    here(session, |watch| {
        let start = session.now();
        let mut around = Around::new(session);
        // As far as it has to come, or it would never arrive
        let spread = options.spread.clamp(0.0, range::NEARBY);
        let mut blocked = 0;
        watch.send(Command::Move(around.next(to, spread)))?;
        loop {
            let me = watch.me()?;
            if me.is_dead() || me.has_no_health() {
                return Err(Error::Failed("the player died on the way".into()).into());
            }
            if me.position.distance_to(to) <= range::NEARBY {
                return Ok(true);
            }
            while_running()?;
            if session.now().saturating_sub(start) > options.timeout {
                session.debug(format!("Did not get to {}, {}", to.x, to.y));
                return Ok(false);
            }
            let me = watch.me()?;
            if me.is_moving() || me.is_knocked_down() {
                watch.send(Command::Move(around.next(to, spread)))?;
                if blocked > 0 {
                    blocked = 0;
                    // It may only look as if the player got on
                    unstuck.unstick(session)?;
                }
            } else {
                blocked += 1;
                if blocked < THROUGH_DETOUR {
                    watch.send(Command::Move(around.next(to, spread)))?;
                    session.sleep_with_ping(THROUGH_PAUSE)?;
                } else {
                    watch.send(Command::Move(around.next(me.position, DETOUR)))?;
                    session.sleep_about(DETOUR_PAUSE)?;
                    if blocked > THROUGH_STUCK {
                        unstuck.unstick(session)?;
                    }
                    if blocked > THROUGH_SKILL
                        && watch.me()?.energy_points() > 5.0
                        && jump_free(session, options)?
                    {
                        session.sleep_with_ping(THROUGH_PAUSE)?;
                        watch.send(Command::Move(around.next(to, spread)))?;
                    }
                }
            }
            session.sleep_with_ping(STEP_PAUSE)?;
        }
    })
}

/// Leaves the crowd with one of the skills for that. False if none was used.
fn jump_free(session: &Session, options: &ThroughOptions) -> Result<bool> {
    if let Some(slot) = options.free_with
        && use_skill(session, slot, None, None)?
    {
        return Ok(true);
    }
    let Some(slot) = options.charge_with else {
        return Ok(false);
    };
    // Utils-Agents.au3: GetFurthestNPCInRangeOfCoords
    match foes(session, Some(range::SPELLCAST), None)?.last() {
        Some(foe) => use_skill(session, slot, Some(foe.id), None),
        None => Ok(false),
    }
}

/// Goes towards an agent, but not closer than this. False as for [`run_to`].
// Utils.au3: GetAlmostInRangeOfAgent
pub fn approach(session: &Session, agent: &Agent, distance: f32) -> Result<bool> {
    let me = here(session, |watch| watch.me())?.position;
    let far = me.distance_to(agent.position);
    if far <= distance {
        return Ok(true);
    }
    let part = 1.0 - distance / far;
    let to = Position::new(
        me.x + (agent.position.x - me.x) * part,
        me.y + (agent.position.y - me.y) * part,
    );
    run_to(session, to, &MoveOptions::default(), &mut || Ok(()))
}

/// Runs towards a foe until it has noticed the player: it is close, and in a fight or moving differently than at the beginning.
///
/// The original only looks for the different movement. A foe that is already there and attacks does not change it any more, so
/// the player stood among the foes until it died.
///
/// False if the foe is dead or gone, or has not noticed the player in time. Dying is an error.
// Utils.au3: AggroAgent, which has no limit. It also looks at the animation code, which we do not read
pub fn aggro(session: &Session, foe: AgentId, limit: Duration) -> Result<bool> {
    here(session, |watch| {
        let start = session.now();
        let mut first = None;
        loop {
            let Some(foe) = watch.read(|| session.agent(foe))? else {
                return Ok(false);
            };
            if foe.is_dead() || foe.has_no_health() {
                return Ok(false);
            }
            let me = watch.me()?;
            if me.is_dead() || me.has_no_health() {
                return Err(Error::Failed("the player died".into()).into());
            }
            let has_changed = foe.animation != *first.get_or_insert(foe.animation);
            if (has_changed || foe.is_fighting()) && foe.distance_to(&me) <= range::MOB_AGGRO {
                return Ok(true);
            }
            if session.now().saturating_sub(start) > limit {
                return Ok(false);
            }
            watch.send(Command::Move(foe.position))?;
            session.sleep_about(STEP_PAUSE)?;
        }
    })
}

/// How to get from an outpost to the area behind it.
#[derive(Clone, Copy, Debug)]
pub struct WayOut<'a> {
    /// Points in the outpost. The last one is the exit.
    pub way: &'a [Position],
    /// The area behind it. It can have the ID of the outpost, as those of the Domain of Anguish have.
    pub map: MapId,
    /// Points from where the player arrives there back to the outpost. The last one is the exit. Can be empty.
    pub back: &'a [Position],
}

/// From this far away, it pays to begin at the exit the next time. Not in the original, which does it in the first run.
const FAR_AWAY: f32 = 1_500.0;

/// Leaves the outpost on foot.
///
/// If the player begins far away from the exit, it goes back and out again once: after resigning, the party stands where it
/// has left the outpost, so every later run begins at the exit.
// The setup of nearly all farms, such as DrakeFlesh.au3: SetupDrakeFleshFarm, LeaveToTheFloodPlainsOfMahnkelon
pub fn leave_outpost(session: &Session, out: &WayOut) -> Result<()> {
    wait_loaded(session)?;
    let from = here(session, |watch| watch.read(|| session.map()))?;
    let outpost = from.id;
    if outpost == out.map && from.instance != Instance::Outpost {
        return Ok(());
    }
    let me = here(session, |watch| watch.me())?.position;
    walk_out(session, out.way, out.map)?;
    let is_far = |exit: &Position| exit.distance_to(me) > FAR_AWAY;
    if !out.back.is_empty() && out.way.last().is_some_and(is_far) {
        session.info("Going back once, so that the next runs begin at the exit");
        walk_out(session, out.back, outpost)?;
        walk_out(session, out.way, out.map)?;
    }
    Ok(())
}

// Corsairs.au3: EnterCorsairsModdokCreviceMission waits 8 s and then talks again, without end
const MISSION_LIMIT: Duration = Duration::from_secs(30);
const MISSION_TRIES: u32 = 3;
const LOOK_AGAIN: Duration = Duration::from_millis(250);
/// The game needs a moment after loading.
// GWA2.au3: WaitMapLoading
const SETTLE: Duration = Duration::from_millis(2_750);

/// Enters the mission of an outpost by talking to an NPC near a point. Does nothing if the player is in a mission or another
/// area already.
///
/// The mission may have the map ID of the outpost, so the kind of map tells whether it has begun.
pub fn enter_mission(session: &Session, npc: Position, answers: &[DialogId]) -> Result<()> {
    wait_loaded(session)?;
    let is_there = || {
        let map = session.map()?;
        Ok(map.loaded && map.instance == Instance::Explorable)
    };
    let npc = NpcFilter {
        at: Some(npc),
        model: None,
    };
    for _ in 0..MISSION_TRIES {
        if is_there()? {
            return Ok(());
        }
        talk(session, &npc, answers)?;
        match session.wait_until("the mission", MISSION_LIMIT, LOOK_AGAIN, is_there) {
            Ok(()) => return session.sleep_with_ping(SETTLE),
            Err(Error::Timeout { .. }) => {}
            Err(error) => return Err(error),
        }
    }
    Err(Error::Failed("the mission did not begin".into()))
}

fn is_dead(session: &Session) -> Result<bool> {
    let me = here(session, |watch| watch.me())?;
    Ok(me.is_dead() || me.has_no_health())
}

/// Goes straight from point to point, and around what is in the way.
fn walk_out(session: &Session, way: &[Position], map: MapId) -> Result<()> {
    let Some((exit, way)) = way.split_last() else {
        return Err(Error::Failed("there is no way out of the outpost".into()));
    };
    let from = here(session, |watch| watch.read(|| session.map()))?;
    let has_same_id = from.id == map;
    for to in way {
        let moved = match move_to(session, *to, &MoveOptions::default()) {
            // Seen in the game, where the way depends on where the player arrives
            Err(Error::Failed(reason)) if !is_dead(session)? => {
                session.info(format!("{reason}. Looking for a way around"));
                let options = GoOptions {
                    fight: false,
                    timeout: MoveOptions::default().timeout,
                    ..GoOptions::default()
                };
                Walker::start(session)?.go_to(session, *to, &options)?
            }
            moved => moved?,
        };
        match moved {
            Ended::Done => {}
            // The last points can already be in the exit
            Ended::MapChanged if has_same_id => return wait_for_other_kind(session, from.instance),
            Ended::MapChanged => break,
            _ => {
                return Err(Error::Failed(format!(
                    "did not get to {}, {} on the way out",
                    to.x, to.y
                )));
            }
        }
    }
    match has_same_id {
        true => exit_to_part(session, *exit),
        false => exit_to(session, *exit, map),
    }
}

/// Waits until the player has got from an outpost into the area with the same ID, or back.
fn wait_for_other_kind(session: &Session, before: Instance) -> Result<()> {
    let is_there = || {
        let map = session.map()?;
        Ok(map.loaded && map.instance != before && map.instance != Instance::Loading)
    };
    session.wait_until(
        "the map behind the exit",
        MISSION_LIMIT,
        LOOK_AGAIN,
        is_there,
    )?;
    session.sleep_with_ping(SETTLE)
}
