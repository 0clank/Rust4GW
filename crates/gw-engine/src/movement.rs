//! Going to a point, with or without fighting on the way.

use std::time::Duration;

use gw_core::{Agent, Command, Error, Position, Result, Session, range};

use crate::Ended;
use crate::combat::{FightOptions, Fighter, is_living_foe};
use crate::loot::{Looter, visit_chest};
use crate::stuck::{StuckDetector, UNSTUCK_LIMIT, get_unstuck};
use crate::survival::{call_heroes_back, is_wiped};
use crate::targets::{Path, nearest_enemy};
use crate::watch::{self, Around, Halt, View, Watch, finish};

/// How to go to a point without fighting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveOptions {
    /// This close to the point is there. At least 2.
    pub precision: f32,
    /// Given up after this time.
    pub timeout: Duration,
}

impl Default for MoveOptions {
    // Utils.au3: MoveTo, and moveTimeout of default_move_options, as MoveTo itself has no time limit
    fn default() -> Self {
        Self {
            precision: 100.0,
            timeout: Duration::from_secs(5 * 60),
        }
    }
}

/// Goes to a point in a straight line without fighting.
///
/// Fails if the player dies or does not get past something.
// Utils.au3: MoveTo
pub fn move_to(session: &Session, to: Position, options: &MoveOptions) -> Result<Ended> {
    finish((|| {
        let watch = Watch::start(session)?;
        match walk(&watch, to, options, &mut Around::new(session), &|| {
            Ok(false)
        })? {
            Walk::Arrived | Walk::Over => Ok(Ended::Done),
            Walk::TimeLimit => Ok(Ended::TimeLimit),
            Walk::Died => Err(Error::Failed("the player died on the way".into()).into()),
            Walk::Blocked => Err(stuck_on_the_way_to(to).into()),
        }
    })())
}

fn stuck_on_the_way_to(to: Position) -> Error {
    Error::Failed(format!(
        "the player is stuck on the way to {}, {}",
        to.x, to.y
    ))
}

enum Walk {
    Arrived,
    TimeLimit,
    Died,
    Blocked,
    /// There is no need to go there any more.
    Over,
}

const STEP_PAUSE: Duration = Duration::from_millis(100);
/// Times the player stood still before it tries to get around, and before it gives up.
const BLOCKED_DETOUR: u32 = 3;
const BLOCKED_END: u32 = 14;
/// Further than the player gets in the pause after it, as it would stop there.
const DETOUR: f32 = range::AREA * 1.5;
const DETOUR_PAUSE: Duration = Duration::from_secs(1);

fn walk(
    watch: &Watch,
    to: Position,
    options: &MoveOptions,
    around: &mut Around,
    is_over: &dyn Fn() -> watch::Result<bool>,
) -> watch::Result<Walk> {
    let session = watch.session;
    let start = session.now();
    let precision = options.precision.max(2.0);
    let mut blocked = 0;
    while watch.me()?.position.distance_to(to) > precision {
        if session.now().saturating_sub(start) > options.timeout {
            return Ok(Walk::TimeLimit);
        }
        if is_over()? {
            return Ok(Walk::Over);
        }
        watch.send(Command::Move(to))?;
        session.sleep_with_ping(STEP_PAUSE)?;
        if !watch.me()?.is_moving() {
            blocked += 1;
            if blocked > BLOCKED_DETOUR {
                watch.send(Command::Move(around.next(to, DETOUR)))?;
                session.sleep(DETOUR_PAUSE)?;
            }
        }
        if watch.me()?.has_no_health() {
            return Ok(Walk::Died);
        }
        if blocked > BLOCKED_END {
            return Ok(Walk::Blocked);
        }
    }
    Ok(Walk::Arrived)
}

/// Goes towards a foe, but not so close that it notices the player. Stops once the foe is dead or `is_over` is true: the way is a
/// straight line, and a foe below a bridge could keep the player busy for the whole time of a fight.
// Utils.au3: GetAlmostInRangeOfAgent, which always goes to the end
pub(crate) fn approach(
    watch: &Watch,
    target: &Agent,
    timeout: Duration,
    around: &mut Around,
    is_over: &dyn Fn(&View) -> bool,
) -> watch::Result<()> {
    let me = watch.me()?.position;
    let distance = me.distance_to(target.position);
    if distance <= range::PLAYER_AGGRO {
        return Ok(());
    }
    let part = 1.0 - range::PLAYER_AGGRO / distance;
    let to = Position::new(
        me.x + (target.position.x - me.x) * part,
        me.y + (target.position.y - me.y) * part,
    );
    let options = MoveOptions {
        timeout,
        ..MoveOptions::default()
    };
    let is_over = || {
        let view = watch.look()?;
        let foe = view.agents.iter().find(|agent| agent.id == target.id);
        Ok(!foe.is_some_and(is_living_foe) || is_over(&view))
    };
    // Whatever stopped it, the caller looks at the player and the foe again
    walk(watch, to, &options, around, &is_over).map(|_| ())
}

const WALK_PAUSE: Duration = Duration::from_millis(250);

/// Goes to a point and kills the foes that come close on the way. Foes that run away from the path are left alone, unless
/// [`FightOptions::chase`] is set, as a vanquish needs it.
///
/// Fails if the player is stuck, or if the party is wiped outside a fight. In a fight, that is [`Ended::PartyWiped`].
///
/// The time limit of the options counts for the whole walk, and again for each fight on it.
// Utils.au3: MoveAggroAndKill. MoveAggroAndKillInRange and VanquishMoveAggroAndKillInRange only set options
pub fn walk_and_fight(session: &Session, to: Position, options: &FightOptions) -> Result<Ended> {
    finish((|| {
        let watch = Watch::start(session)?;
        walk_fighting(&watch, to, options, None, false, None)
    })())
}

/// With a looter, items are picked up after each fight. Chests are only opened if `has_chests` is set too. Once `until` is
/// true, the walk is over as if it had arrived.
pub(crate) fn walk_fighting(
    watch: &Watch,
    to: Position,
    options: &FightOptions,
    mut looter: Option<&mut Looter>,
    has_chests: bool,
    until: Option<&dyn Fn() -> bool>,
) -> watch::Result<Ended> {
    let session = watch.session;
    let mut around = Around::new(session);
    let mut fighter = Fighter::new(watch, options).cut_short(until);
    let mut detector = StuckDetector::default();
    let mut view = watch.look()?;
    let mut path = Path::new(view.me.position, to);
    let start = session.now();

    // `NEARBY` is close enough
    while view.me.position.distance_to(to) > range::NEARBY {
        if until.is_some_and(|until| until()) {
            break;
        }
        if session.now().saturating_sub(start) > options.timeout {
            session.warn(format!(
                "Gave up the way to {}, {}: the time is over",
                to.x, to.y
            ));
            return Ok(Ended::TimeLimit);
        }

        let leash = (!options.chase).then(|| path.leash(view.me.position, options.range));
        let target = nearest_enemy(&view.agents, &view.me, leash)
            .filter(|target| target.distance_to(&view.me) < options.range);
        if let Some(target) = target {
            if options.approach_first {
                let is_over = |view: &View| fighter.ends_early(view);
                approach(watch, target, options.timeout, &mut around, &is_over)?;
            }
            let fought = match looter.as_deref_mut() {
                Some(looter) => looter.fight(&mut fighter, watch, options, leash),
                None => fighter.kill_foes(leash),
            };
            match fought {
                Ok(_) if fighter.was_cut_short() => break,
                Ok(_) => {}
                // The original leaves the walk here as if it had arrived
                Err(Halt::Error(Error::PartyWiped)) => return Ok(Ended::PartyWiped),
                Err(halt) => return Err(halt),
            }
        } else if fighter.revive_fallen(&view, leash)? {
            detector = StuckDetector::default();
            view = watch.look()?;
            continue;
        } else if fighter.get_ready(&view)? {
            detector = StuckDetector::default();
        }

        watch.send(Command::Move(to))?;
        session.sleep_about(WALK_PAUSE)?;

        // The dead do not move, and are not stuck. A hero may need long to revive the player
        let me = watch.me()?;
        if me.is_dead() || me.has_no_health() {
            detector = StuckDetector::default();
        } else if detector.is_stuck(me.position) {
            if !get_unstuck(watch, to, &mut around, UNSTUCK_LIMIT)? {
                return Err(stuck_on_the_way_to(to).into());
            }
            detector = StuckDetector::default();
        }

        view = watch.look()?;
        if has_chests && let Some(looter) = looter.as_deref_mut() {
            let me = &view.me;
            let chest = looter.find_chest(watch, &view, |chest| Some(chest.distance_to(me)))?;
            if let Some(chest) = chest {
                if visit_chest(watch, looter, &chest, options, until)? == Ended::PartyWiped {
                    return Ok(Ended::PartyWiped);
                }
                detector = StuckDetector::default();
                view = watch.look()?;
            }
        }
        if view.me.is_dead() {
            // Flagged heroes would not come to revive the player
            call_heroes_back(watch)?;
        }
        if watch.read(|| is_wiped(session, &view))? {
            return Err(Error::PartyWiped.into());
        }
    }
    Ok(Ended::Done)
}
