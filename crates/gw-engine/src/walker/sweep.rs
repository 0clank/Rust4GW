//! Searching a whole map: for foes, or only to see all of it. No list of points is needed, only the walkable ground.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::time::Duration;

use gw_api::vanquish::{VanquishState, vanquish_state};
use gw_core::{
    Agent, AgentId, Allegiance, Command, Error, Instance, ModelId, Position, Result, Session, range,
};

use super::course::Course;
use super::mission::{MissionGoal, MissionOpener};
use super::special::put_down;
use super::{
    ASKS_AT_LEAST, ASKS_FOR, ITEM_REACH, ItemFilter, NEAR, STEP_OFF_LIMIT, Stops, Walked, Walker,
    ask_for, find_item, step_off,
};
use crate::Ended;
use crate::farm::Unstuck;
use crate::pathing::{CellId, CellSet, Goal, MAX_LEG, Search, Tour, Waypoint};
use crate::targets::foes_around;
use crate::watch::{self, Around, Halt, View, Watch, finish};

/// How to search a map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sweep {
    /// Go to every foe that the compass shows. In hard mode, the search then ends once no foe is left. Otherwise only the foes
    /// that come close are fought, and the search ends once everything was seen.
    pub hunt: bool,
    /// Go on after the last foe until everything was seen.
    pub whole: bool,
    /// If the game says that foes are left once everything was seen, go this near to all ground. Those that are hidden until
    /// somebody comes near count only once they came out, but then they can hide again: https://wiki.guildwars.com/wiki/Popup
    pub closer: Option<f32>,
    /// Ground this close to the player counts as seen, if it is not behind a wall.
    pub cover: f32,
    /// A mission can open a way or bring foes at any time: the search waits for a way to each point that comes first, does not go
    /// by the count of foes, and does not end by itself.
    pub waits: bool,
    /// Given up after this time.
    pub timeout: Duration,
}

impl Sweep {
    /// The original counts ground as seen from 2000, as AutoVanquish.au3: AUTO_VANQUISH_COVER_RANGE. But the compass shows foes up to
    /// 5,000 away, and those that were seen are not forgotten. The rest is for squares that are seen only in part, and for the player,
    /// who does not stand exactly where the plan has it.
    pub const HUNT: Self = Self {
        hunt: true,
        whole: false,
        closer: Some(NEAR_ENOUGH),
        cover: 4_500.0,
        waits: false,
        timeout: LONGEST,
    };
    /// Goes near to all ground, also after the last foe.
    pub const HUNT_ALL: Self = Self {
        hunt: true,
        whole: true,
        closer: None,
        cover: NEAR_ENOUGH,
        waits: false,
        timeout: LONGEST_ALL,
    };
    // AutoExplore.au3: AUTO_EXPLORE_COVER_RANGE
    pub const EXPLORE: Self = Self {
        hunt: false,
        whole: false,
        closer: None,
        cover: 1_000.0,
        waits: false,
        timeout: LONGEST,
    };
    /// For [`Walker::mission`]. Whoever it is about does not always come to the player, so this looks around more closely.
    pub const MISSION: Self = Self {
        cover: 3_000.0,
        waits: true,
        timeout: LONGEST_MISSION,
        ..Self::HUNT
    };
}

/// Near enough for foes that wait until somebody comes. In a recording of Panjang Peninsula they appeared up to 1,100 away from
/// the player, mostly less.
const NEAR_ENOUGH: f32 = 800.0;
// AutoSweep.au3: the AUTO_SWEEP constants with the same meaning
const LONGEST: Duration = Duration::from_secs(3 * 60 * 60);
const LONGEST_ALL: Duration = Duration::from_secs(5 * 60 * 60);
const LONGEST_MISSION: Duration = Duration::from_secs(60 * 60);
/// So long, a mission is given time to open a way or to bring foes, before the search looks again.
const WAIT_FOR_MISSION: Duration = Duration::from_secs(1);
/// What the player has to carry and could not take is tried again after this time.
const TAKES_IT_AGAIN: Duration = Duration::from_secs(5);
/// From here on what the player puts down hurts a foe for sure. The Spear of Archemorus does so nearby, which is 252.
const BESIDE: f32 = 180.0;
/// A foe to which no way leads, or beside which the player could not put it down, is left alone for this time.
const STRIKES_AGAIN: Duration = Duration::from_secs(10);
/// The last steps to it are in a straight line.
const LAST_STEPS: Duration = Duration::from_secs(3);
const LAST_STEPS_PAUSE: Duration = Duration::from_millis(200);
/// The player waits for somebody who has to live from this distance until that one. Those who go along with a party walk closely
/// behind it, so this only happens if they stay to fight, or if the party is faster.
const TOO_FAR_BEHIND: f32 = 2_500.0;
const CLOSE_AGAIN: f32 = 1_700.0;
/// It is looked at this often, and has to come this much nearer meanwhile. Otherwise the player goes to it.
const WAIT_FOR_GUARDED: Duration = Duration::from_secs(2);
const COMES_NEARER: f32 = 100.0;
/// If it is still at the same place after that, the player goes close to it the second time. If that does not help either, it does not
/// come along but waits for something further on.
const GOES_BACK: u32 = 2;
const SAME_PLACE: f32 = 100.0;
/// If the mission does nothing for so long, the player goes to somebody who stayed behind, and the next time back to where it was.
const NOTHING_HAPPENS: Duration = Duration::from_secs(60);
/// If whoever leads the way stands for so long and no foe comes, the player looks for what is missing. In Gyala Hatchery the next foes come
/// up to 15 s after the last ones died, and the caravan goes on after 9 s.
const STANDS_LONG: Duration = Duration::from_secs(20);
/// So many walks to get close to it. Each can end early because of something on the way.
const GOES_CLOSE: u32 = 20;
/// While the player waits for the mission, that one is not further away. The party can heal it from there, and fights whoever comes for it.
/// Some go on only once somebody is close to them, and nobody knows how close.
const STANDS_BY: f32 = 300.0;
/// The compass shows foes up to here.
const SIGHT: f32 = range::exact::PARTY;
/// One that is so near and that the compass does not show is not there any more.
const SURELY_SEEN: f32 = 4_000.0;
/// A foe this close to a place where recordings show one is probably that one. Some of them walk around.
const MET: f32 = 1_500.0;
/// The player goes to a foe at once if the way to it is not longer than this. All others are met on the way through the map. If that way
/// leads near to all ground anyway, no foe is worth leaving it.
const HUNT_WALK: f32 = 2_000.0;
/// The way leads so near to foes. That is well within the range of a fight, because they walk around a little. With 1,500 the party died
/// more often in simulated vanquishes.
const MEET: f32 = 1_250.0;
/// A foe that is so close to somebody has come to fight hand to hand.
const HAS_COME: f32 = 300.0;
/// Further away than this from somebody who has to live and is attacked, the player leaves its own fight.
const HELPS_FROM: f32 = 1_250.0;
/// Ground counts as seen from a little further away than planned, because the player never stands exactly in the middle of a
/// square. Without this it walks back later for what is missing at the edges.
const LEEWAY: f32 = 100.0;
/// A foe this close to the player sees it and comes.
const LURE: f32 = range::exact::EARSHOT;
/// It has so much time for that.
const LURE_LIMIT: Duration = Duration::from_secs(5);
const LURE_PAUSE: Duration = Duration::from_millis(250);
/// Ground without a way to it is left if it has fewer cells than this, or is further away in a straight line.
const SMALLEST_PIECE: usize = 10;
const FURTHEST_PIECE: f32 = 3_000.0;
/// Longer ways are told in the log.
const LONG_WAY: f32 = 3_000.0;
/// The places of foes from recordings are only used if they are this part of the foes that the game counts, in percent.
/// The others are found afterwards. On four recorded maps the way was still shorter with 65 percent of them, but not with 50.
const ENOUGH_KNOWN: usize = 75;
/// How often foes that are left are searched for on the whole map.
const PASSES: u32 = 3;
/// How often the places that could not be reached are tried again in each pass.
const RETRIES: u32 = 2;
/// After so many failures in a row, a target and the squares around it are skipped.
const FAILURES: u32 = 3;
const SKIP_RADIUS: u32 = 3;
/// The same for the points that come first.
// EliteTomes.au3: ELITE_TOME_MAX_FAILURES
const FIRST_FAILURES: u32 = 8;
/// After this time without anything new, something else is tried.
const NO_PROGRESS_LIMIT: Duration = Duration::from_secs(60);
const RESCUE_STEP: Duration = Duration::from_secs(8);
const RESCUE_SKIP_COST: u32 = 150;
/// Places where the player was, to go back to.
const TRAIL: usize = 40;
const TRAIL_SPACING: f32 = 800.0;
const BACK: f32 = 1_500.0;
/// So often in a row, the player can be off the ground.
const OFF_GROUND: u32 = 5;
const TELL_PAUSE: Duration = Duration::from_secs(60);

/// Somebody whom the plan leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Prey {
    Seen(AgentId),
    /// Nobody has seen it yet. The number of its place in [`Swept::expected`].
    Expected(usize),
}

/// The player waits for the mission without whoever has to live, who stayed behind.
#[derive(Clone, Copy, Debug)]
struct Apart {
    /// Where that one stood when it was seen last.
    stood: Position,
    /// Where the player waited first.
    ahead: Position,
    is_ahead: bool,
    /// Since when the player has waited where it is. `None` on the way there.
    since: Option<Duration>,
}

/// What a search has seen so far.
#[derive(Debug, Default)]
pub(super) struct Swept {
    /// `None` while there is no search. One that was cut short still sees, but hunts nobody.
    sweep: Option<Sweep>,
    is_cut_short: bool,
    /// Where to go before the rest of the map is searched, and how often that has failed for the first of them.
    first: VecDeque<Position>,
    first_failures: u32,
    /// Where the player was when it began to go to them.
    began_at: Option<Position>,
    /// The whole way through them, once somebody who has to live goes it too.
    course: Option<Course>,
    /// The foes that a mission is about now. The player goes to them however long the way is, and stays where it sees them.
    wanted: Vec<ModelId>,
    /// Others are left alone, see [`Walker::passes`].
    passes_others: bool,
    /// Somebody who has to live, see [`Walker::is_after_guarded`] and [`Walker::wait_for_guarded`].
    guarded: Option<ModelId>,
    /// That one leads the way, see [`Walker::goes_along`].
    is_led: bool,
    /// Where that one stands, and since when nothing has happened there.
    stands: Option<(Position, Duration)>,
    /// Who opens the door on the way.
    opener: Option<MissionOpener>,
    /// What the player carries, and until when it does not try to take it again.
    carries: Option<ModelId>,
    /// Where it belongs. The player may have been there without it.
    carries_to: Option<Position>,
    takes_it_again: Duration,
    /// The player stays beside it for so long until it can be taken, and since when.
    waits: Option<Duration>,
    waits_since: Option<Duration>,
    /// Beside whom it is put down, and until when the player does not try that again.
    strikes: Option<ModelId>,
    strikes_again: Duration,
    /// Where that one stood when the player went back to it, and how often it was there.
    went_back: Option<(Position, u32)>,
    /// Where that one was seen last.
    seen_at: Option<Position>,
    apart: Option<Apart>,
    /// The game counts the foes, as this is hard mode.
    is_counted: bool,
    seen: CellSet,
    /// What was seen from as near as [`Sweep::closer`] says, until that is all that counts.
    seen_closer: CellSet,
    /// Could not be reached. Tried again at the end.
    skipped: CellSet,
    /// No way leads there, and trying a straight line did not help. That is not tried again.
    cut_off: CellSet,
    /// The plan for what was not seen yet.
    tour: Tour,
    /// What the player goes to see now, without what it has seen on the way there.
    goal: Vec<CellId>,
    /// The foes that it goes to meet there.
    to_meet: Vec<Prey>,
    /// How often the player got stuck on the way to each target.
    failed: HashMap<CellId, u32>,
    marked_at: Option<Position>,
    /// Foes that were seen alive and not given up, and where they were last.
    sighted: HashMap<AgentId, Position>,
    /// Those of them that the way led near to without a fight. The player goes up to them now.
    due: HashSet<AgentId>,
    /// Those that the plan was made with.
    planned: HashSet<AgentId>,
    /// Where recordings show foes, without the places that the player has looked at since.
    expected: BTreeMap<usize, Position>,
    /// Only they and the foes that were seen are gone to, and not the rest of the ground, until none of them is left.
    only_known: bool,
    /// Where recordings show foes, and no foe was met yet. If some are left at the end, they are probably there: some come only
    /// after the player has looked at their place.
    not_met: Vec<Position>,
    /// Where the player was, the newest last.
    trail: VecDeque<Waypoint>,
    /// Cells seen and foes killed at the last look, and since when nothing was new.
    progress: (usize, u32),
    progress_at: Duration,
    rescues: u32,
}

impl Swept {
    /// Whether the player has to go and see it now.
    fn is_open(&self, cell: CellId) -> bool {
        !self.only_known && !self.seen.contains(&cell) && !self.skipped.contains(&cell)
    }

    /// Goes only to known foes from now on, or to the rest of the ground too. Either needs a new plan.
    fn go_only_to_known(&mut self, only_known: bool) {
        if self.only_known != only_known {
            self.only_known = only_known;
            self.tour.forget();
        }
    }

    // AutoSweep.au3: AutoSweepReset
    fn forget(&mut self) {
        self.seen.clear();
        self.seen_closer.clear();
        self.skipped.clear();
        self.cut_off.clear();
        self.tour.forget();
        self.failed.clear();
        self.marked_at = None;
        self.sighted.clear();
        self.due.clear();
        self.planned.clear();
        self.expected.clear();
        self.only_known = false;
        self.trail.clear();
    }
}

impl Walker {
    /// Searches the whole map: goes to the foes that the compass shows, to chests, and otherwise on a short way through all
    /// ground that was not seen yet. `between` is called before each of these steps, to use consumables for example.
    ///
    /// [`Ended::Done`] if no foe is left in hard mode, or else if everything was seen that can be reached. Normal mode has no
    /// count of foes.
    ///
    /// Waits for being revived as [`Walker::go_to`] does, and fails with [`Error::PartyWiped`] at the sixth wipe on this map.
    /// Fails too if the time is over, or if foes are still left after everything was seen three times.
    // AutoSweep.au3: AutoSweepStart and AutoSweepRun
    pub fn sweep(
        &mut self,
        session: &Session,
        sweep: &Sweep,
        between: &mut dyn FnMut() -> Result<()>,
    ) -> Result<Ended> {
        self.sweep_until(session, sweep, &[], between, None)
    }

    /// The same, but it goes to the points of `first` before it searches the rest, and ends, as done, once `until` says yes.
    /// That is asked on the way, and during and after each skill. The next search on this map then goes on from there: it
    /// remembers what was seen, also on the ways in between, and what is left of `first`.
    // EliteTomes.au3: EliteTomeHunt, AutoSweep.au3: $auto_sweep_goal and $auto_sweep_fight_goal
    pub fn sweep_until(
        &mut self,
        session: &Session,
        sweep: &Sweep,
        first: &[Position],
        between: &mut dyn FnMut() -> Result<()>,
        until: Option<&dyn Fn() -> bool>,
    ) -> Result<Ended> {
        let is_new = !self.swept.is_cut_short;
        if self.swept.is_cut_short {
            self.swept.is_cut_short = false;
            self.swept.sweep = Some(*sweep);
        } else {
            self.swept = Swept {
                sweep: Some(*sweep),
                first: first.iter().copied().collect(),
                wanted: std::mem::take(&mut self.swept.wanted),
                passes_others: self.swept.passes_others,
                guarded: self.swept.guarded,
                is_led: self.swept.is_led,
                opener: self.swept.opener,
                carries: self.swept.carries,
                carries_to: self.swept.carries_to,
                waits: self.swept.waits,
                waits_since: self.swept.waits_since,
                strikes: self.swept.strikes,
                ..Swept::default()
            };
            self.forget_foes();
            self.unblock_all();
        }
        let result = (|| {
            let mut watch = self.on_map(session)?;
            watch.until = until;
            if is_new {
                self.expect_foes(&watch, sweep)?;
            }
            self.search_map(&watch, sweep, between)
        })();
        if matches!(result, Err(Halt::CutShort)) {
            self.swept.is_cut_short = true;
            self.swept.sweep = Some(Sweep {
                hunt: false,
                ..*sweep
            });
        } else {
            self.swept = Swept::default();
        }
        finish(result)
    }

    /// Uses the places of foes from recordings, if they are about all foes of this map. Only a search that ends with the last foe
    /// gets shorter by that.
    fn expect_foes(&mut self, watch: &Watch, sweep: &Sweep) -> watch::Result<()> {
        let session = watch.session;
        if !sweep.hunt || sweep.waits || self.known_foes.is_empty() {
            return Ok(());
        }
        if !watch.read(|| Ok(session.party()?.hard_mode))? {
            return Ok(());
        }
        self.swept.not_met.clone_from(&self.known_foes);
        if sweep.whole {
            return Ok(());
        }
        let count = watch.read(|| session.vanquish())?;
        let (known, all) = (self.known_foes.len(), (count.killed + count.left) as usize);
        if 100 * known < ENOUGH_KNOWN * all {
            session.info(format!(
                "Recordings show only {known} of {all} foes, so the whole map is searched"
            ));
            return Ok(());
        }
        session.info("Going to the places first where recordings show foes");
        self.swept.expected = self.known_foes.iter().copied().enumerate().collect();
        self.swept.go_only_to_known(true);
        Ok(())
    }

    fn search_map(
        &mut self,
        watch: &Watch,
        sweep: &Sweep,
        between: &mut dyn FnMut() -> Result<()>,
    ) -> watch::Result<Ended> {
        let session = watch.session;
        if sweep.hunt {
            if self.map.instance != Instance::Explorable {
                let why = "there are no foes to search for: go to an explorable area first";
                return Err(Error::Refused(why.into()).into());
            }
            self.swept.is_counted =
                !sweep.waits && watch.read(|| Ok(session.party()?.hard_mode))?;
            if !self.swept.is_counted && !sweep.waits {
                session
                    .warn("In normal mode foes are not counted: done once the whole map was seen");
            }
        }
        let start = session.now();
        let mut told_at = start;
        let mut around = Around::new(session);
        let unstuck = Unstuck::default();
        let (mut pass, mut retries, mut off_ground) = (1, 0, 0);
        let mut is_all_seen = !sweep.whole;
        self.note_progress(watch)?;
        // The first time only begins to count
        send_stuck(&unstuck, session)?;
        loop {
            session.check_stop()?;
            // A mission has the same ID as its outpost
            if watch.read(|| session.map())?.instance != self.map.instance {
                return Err(Halt::MapChanged);
            }
            if is_all_seen && self.is_vanquished(watch)? {
                session.info(format!(
                    "The area is vanquished: {}",
                    self.seen_so_far(watch)?
                ));
                return Ok(Ended::Done);
            }
            if session.now().saturating_sub(start) >= sweep.timeout {
                let what = format!("searching the map ({})", self.seen_so_far(watch)?);
                return Err(Error::Timeout {
                    what,
                    limit: sweep.timeout,
                }
                .into());
            }
            self.wait_while_dead(watch)?;
            watch.check_until()?;
            if session.now().saturating_sub(told_at) >= TELL_PAUSE {
                told_at = session.now();
                session.info(self.seen_so_far(watch)?);
            }
            between()?;

            let me = watch.me()?;
            self.last_seen = me.position;
            self.swept.began_at.get_or_insert(me.position);
            self.swept.marked_at = None;
            self.mark_seen(&me);
            self.look_at_doors(session)?;
            let search = self.search_out_from(&me);
            if self.strike_with_carried(watch, search.as_ref())? {
                self.note_progress(watch)?;
                continue;
            }
            if self.fight_and_rest(watch, search.as_ref())? {
                self.swept.stands = None;
                self.note_progress(watch)?;
                continue;
            }
            if self.rescue(watch, search.as_ref(), &unstuck, &mut around)? {
                continue;
            }
            let Some(search) = search else {
                off_ground += 1;
                if off_ground > OFF_GROUND {
                    let why =
                        "the player is not on the walkable ground, which is probably read wrong";
                    return Err(Error::Failed(why.into()).into());
                }
                session.warn("The player is not on the walkable ground, trying to get back on it");
                step_off(watch, me.position, &mut around, STEP_OFF_LIMIT)?;
                continue;
            };
            off_ground = 0;

            if self.goes_along(watch)? || self.wait_for_guarded(watch, &search)? {
                continue;
            }
            if self.takes_carried(watch, &search)? {
                self.note_progress(watch)?;
                continue;
            }
            if self.hunt(watch, &search)? {
                continue;
            }
            if self.go_to_first(watch, &search)? {
                continue;
            }
            if self.open_chest(watch, &search)? {
                self.note_progress(watch)?;
                continue;
            }
            if self.sees_wanted(watch)? {
                self.wait_for_mission(watch)?;
                continue;
            }
            if self.go_to_unseen(watch, &search)? || self.go_to_unjoined(watch, &search, &me)? {
                continue;
            }
            if sweep.waits {
                self.wait_for_mission(watch)?;
                continue;
            }

            // Everything was seen, except for what could not be reached. After the last foe that is not worth the way back
            if retries < RETRIES && !self.is_vanquished(watch)? {
                let was_blocked = self.unblock_all() > 0;
                self.look_again_for_given_up();
                let left = self.ground.walkable_cells();
                if was_blocked
                    || left
                        .into_iter()
                        .any(|cell| !self.swept.seen.contains(&cell))
                {
                    retries += 1;
                    session.info(format!(
                        "{}. Trying the places again that could not be reached ({retries}/{RETRIES})",
                        self.seen_so_far(watch)?
                    ));
                    self.swept.skipped.clear();
                    self.swept.failed.clear();
                    continue;
                }
            }
            if !self.swept.is_counted {
                session.info(format!("The search is over: {}", self.seen_so_far(watch)?));
                return Ok(Ended::Done);
            }
            if !is_all_seen {
                is_all_seen = true;
                if self.is_vanquished(watch)? {
                    continue;
                }
            }
            if self.expect_those_not_met() {
                session.info(format!(
                    "{}. Going to the places where recordings show foes and none were met",
                    self.seen_so_far(watch)?
                ));
                continue;
            }
            if self.look_closer() {
                session.info(format!(
                    "{}. Going closer to all ground for foes that hide",
                    self.seen_so_far(watch)?
                ));
                retries = 0;
                continue;
            }
            if pass >= PASSES {
                return Err(Error::Failed(format!(
                    "the whole map was searched {pass} times and foes are still left: {}",
                    self.seen_so_far(watch)?
                ))
                .into());
            }
            pass += 1;
            retries = 0;
            session.info(format!(
                "{}. Searching the map again ({pass}/{PASSES})",
                self.seen_so_far(watch)?
            ));
            self.swept.forget();
            self.forget_foes();
            self.note_progress(watch)?;
        }
    }

    /// From now on a search that was cut short is about this, see [`Sweep::MISSION`].
    pub(super) fn turn_to(&mut self, goal: &MissionGoal) {
        self.swept.first = goal.way.iter().copied().collect();
        self.swept.first_failures = 0;
        self.swept.began_at = None;
        self.swept.course = None;
        self.swept.wanted = goal.wanted();
        self.swept.passes_others = goal.passes_others && !self.is_careful;
        if self.swept.guarded != goal.guarded {
            self.swept.seen_at = None;
        }
        self.swept.guarded = goal.guarded;
        self.swept.is_led = goal.is_led;
        self.swept.stands = None;
        self.swept.apart = None;
        self.swept.opener = goal.opener;
        self.swept.carries = goal.carries;
        self.swept.carries_to = goal.reach;
        self.swept.takes_it_again = Duration::ZERO;
        (self.swept.waits, self.swept.waits_since) = (goal.waits, None);
        self.swept.strikes = goal.strikes;
        self.swept.strikes_again = Duration::ZERO;
        self.fights.first.clone_from(&goal.first);
    }

    /// Goes to what the player has to carry, and takes it. False if it has it already, nobody sees it, or it cannot be had now: the Urn of
    /// Saint Viktor only once its guardians are dead.
    // https://wiki.guildwars.com/wiki/Arborstone
    fn takes_carried(&mut self, watch: &Watch, search: &Search) -> watch::Result<bool> {
        let session = watch.session;
        let Some(model) = self.swept.carries else {
            return Ok(false);
        };
        let me = watch.me()?;
        if me.weapon_type == 0 || session.now() < self.swept.takes_it_again {
            return Ok(false);
        }
        let Some(item) = find_item(watch, &ItemFilter::of(model))? else {
            return Ok(false);
        };
        let is_far = me.distance_to(&item) > ITEM_REACH;
        let since = match is_far {
            true => session.now(),
            false => *self.swept.waits_since.get_or_insert(session.now()),
        };
        let waited = || session.now().saturating_sub(since);
        let asks_for = self.swept.waits.map_or(ASKS_FOR, |limit| {
            let left = limit.saturating_sub(waited());
            left.clamp(ASKS_AT_LEAST, ASKS_FOR)
        });
        let to = self.ground.cell_to_go_to(search, item.position, NEAR);
        let to = to.filter(|&cell| search.is_reached(cell));
        let to = to.or_else(|| self.reached_beside(search, item.position));
        if let Some(to) = to.filter(|_| is_far) {
            let stops = Stops {
                foes: true,
                ..Stops::default()
            };
            if self.walk_way(watch, search, to, stops)? != Walked::Stuck {
                return Ok(true);
            }
        } else if !is_far && ask_for(watch, item.id, asks_for)? {
            session.info("Took what has to be carried");
            if self.swept.first.is_empty() {
                self.swept.first.extend(self.swept.carries_to);
            }
            return Ok(true);
        }
        if !is_far && self.swept.waits.is_some_and(|limit| waited() < limit) {
            return Ok(true);
        }
        self.swept.takes_it_again = session.now() + TAKES_IT_AGAIN;
        Ok(false)
    }

    /// The nearest ground that the player gets to, if something lies so close to it that it can be picked up from there: the Spear of
    /// Archemorus lies on a pedestal in Boreas Seabed.
    fn reached_beside(&self, search: &Search, at: Position) -> Option<CellId> {
        let ground = &self.ground;
        let away = |cell: &CellId| ground.center(*cell).distance_to(at);
        let cells = ground.walkable_cells();
        let near = cells.filter(|cell| search.is_reached(*cell) && away(cell) <= ITEM_REACH);
        near.min_by(|one, other| away(one).total_cmp(&away(other)))
    }

    /// The foe beside whom the player puts down now what it carries. Nobody if its hands are empty.
    pub(super) fn struck<'a>(
        &self,
        view: &'a View,
        search: Option<&Search>,
        now: Duration,
    ) -> Option<&'a Agent> {
        let model = self.swept.strikes?;
        if view.me.weapon_type != 0 || now < self.swept.strikes_again {
            return None;
        }
        let mut foes = foes_around(&view.agents, &view.me, self.fights.range, None);
        foes.find(|foe| {
            let is_reached = |search: &Search| self.cell_near(search, foe).is_some();
            foe.model == model && search.is_some_and(is_reached)
        })
    }

    /// Goes right up to the foe whom it hurts most and puts down what the player carries, and takes the next one, which is there at once.
    /// False if there is no such foe here.
    // https://wiki.guildwars.com/wiki/Spear_of_Archemorus: "it is instantly re-spawned upon dropping it"
    fn strike_with_carried(
        &mut self,
        watch: &Watch,
        search: Option<&Search>,
    ) -> watch::Result<bool> {
        let session = watch.session;
        let view = watch.look()?;
        let Some((search, foe)) = search.zip(self.struck(&view, search, session.now())) else {
            return Ok(false);
        };
        let stops = Stops {
            hunted: Some(foe.id),
            ..Stops::default()
        };
        if foe.distance_to(&view.me) > range::exact::AREA
            && let Some(to) = self.cell_near(search, foe)
        {
            self.walk_way(watch, search, to, stops)?;
        }
        if self.goes_beside(watch, foe.id)? && put_down(watch)? {
            session.info("Put down what was carried beside the foe");
            if let Some(model) = self.swept.carries
                && let Some(item) = find_item(watch, &ItemFilter::of(model))?
                && watch.me()?.distance_to(&item) <= ITEM_REACH
            {
                ask_for(watch, item.id, ASKS_FOR)?;
            }
        } else {
            self.swept.strikes_again = session.now() + STRIKES_AGAIN;
        }
        Ok(true)
    }

    /// The last steps to a foe. False if the player does not get there, or has nothing in its hands any more.
    fn goes_beside(&self, watch: &Watch, foe: AgentId) -> watch::Result<bool> {
        let start = watch.session.now();
        loop {
            let view = watch.look()?;
            let Some(foe) = view.agents.iter().find(|it| it.id == foe) else {
                return Ok(false);
            };
            if foe.is_dead() || view.me.is_dead() || view.me.weapon_type != 0 {
                return Ok(false);
            }
            if foe.distance_to(&view.me) <= BESIDE {
                return Ok(true);
            }
            if watch.session.now().saturating_sub(start) >= LAST_STEPS {
                return Ok(false);
            }
            watch.send(Command::Move(foe.position))?;
            watch.session.sleep(LAST_STEPS_PAUSE)?;
        }
    }

    /// Whether one of those is in sight whom the mission is about. If the player gets here, no way leads to it now.
    fn sees_wanted(&self, watch: &Watch) -> watch::Result<bool> {
        if self.swept.wanted.is_empty() {
            return Ok(false);
        }
        let view = watch.look()?;
        let mut foes = foes_around(&view.agents, &view.me, SIGHT, None);
        Ok(foes.any(|foe| self.wants(foe)))
    }

    /// Whether the mission is about this foe now.
    pub(super) fn wants(&self, foe: &Agent) -> bool {
        self.swept.wanted.contains(&foe.model)
    }

    /// Whether the player goes on without a fight against this foe: the mission is not about it, and it has not noticed the party.
    pub(super) fn passes(&self, foe: &Agent, me: &Agent) -> bool {
        self.swept.passes_others
            && !self.wants(foe)
            && !foe.is_fighting()
            && foe.distance_to(me) > range::MOB_AGGRO
    }

    /// Everybody who has to live, if they are of one kind.
    fn all_guarded<'a>(&self, view: &'a View) -> impl Iterator<Item = &'a Agent> {
        let model = self.swept.guarded;
        let lives = |agent: &&Agent| !agent.is_dead() && !agent.has_no_health();
        let those = view.agents.iter().filter(lives);
        those.filter(move |agent| Some(agent.model) == model)
    }

    /// The one that the player waits for and goes to.
    fn guarded<'a>(&self, view: &'a View) -> Option<&'a Agent> {
        self.all_guarded(view).next()
    }

    /// Whether a careful party leaves this foe to the others until it comes to the player, or to the one who has to live. That one
    /// follows the player, and would stand in the middle of the foes with it. In the simulated Tahnnakai Temple, Warriors and
    /// Assassins of level 15 lost Master Togo in 9 of 10 tries.
    pub(super) fn lets_come(&self, view: &View, foe: &Agent) -> bool {
        let me = &view.me;
        let comes_along = |it: &&Agent| it.distance_to(me) <= CLOSE_AGAIN;
        let Some(guarded) = self.guarded(view).filter(comes_along) else {
            return false;
        };
        let is_other = |it: &Agent| {
            !it.is_enemy() && !it.is_npc() && !it.is_dead() && it.health > 0.0 && it.id != me.id
        };
        self.is_careful
            && foe.distance_to(me) > HAS_COME
            && foe.distance_to(guarded) > HAS_COME
            && view.agents.iter().any(is_other)
    }

    /// Whether this foe fights so close to whoever has to live that it is probably after it.
    fn is_after_guarded(&self, view: &View, foe: &Agent) -> bool {
        foe.is_fighting() && (self.all_guarded(view)).any(|it| it.distance_to(foe) <= MEET)
    }

    /// The foe nearest to somebody who has to live and fights where the player does not reach anybody, while no foe that fights is in
    /// reach of the player. In Arborstone Danika runs ahead at times, while the player on a bridge has chosen a foe below it.
    /// If that one is far away, also while the player fights.
    pub(super) fn foe_of_guarded_alone<'a>(&self, view: &'a View) -> Option<&'a Agent> {
        let guarded = self.guarded(view)?;
        let fight =
            || foes_around(&view.agents, &view.me, SIGHT, None).filter(|it| it.is_fighting());
        let is_near = guarded.distance_to(&view.me) <= HELPS_FROM;
        let fights_here = || fight().any(|foe| foe.distance_to(&view.me) <= range::SPELLCAST);
        if view.me.is_dead() || is_near && fights_here() {
            return None;
        }
        let those =
            fight().filter(|foe| self.is_after_guarded(view, foe) && !self.is_given_up(foe));
        those.min_by(|a, b| a.distance_to(guarded).total_cmp(&b.distance_to(guarded)))
    }

    /// Whether the one who has to live is so far behind that the player waits for it. Not while it fights: then the player goes there.
    /// Not either if it does not come along anyway.
    pub(super) fn is_guarded_behind(&self, view: &View) -> bool {
        let guarded = self.guarded(view);
        guarded.is_some_and(|it| it.distance_to(&view.me) > TOO_FAR_BEHIND && !self.stays(it))
            && !self.prey(view).any(|foe| self.is_after_guarded(view, foe))
    }

    /// Stays with whoever has to live and leads the way: goes where that one goes, and waits beside it while it stands. False if nobody
    /// does, if foes come for it, or if nothing has happened for a while. Then the player looks for what is missing.
    ///
    /// In Gyala Hatchery the caravan goes on by itself once the foes of a place are dead, and the next ones come as soon as it is there.
    fn goes_along(&mut self, watch: &Watch) -> watch::Result<bool> {
        let view = watch.look()?;
        let Some(at) = self.guarded(&view).map(|it| it.position) else {
            return Ok(false);
        };
        if !self.swept.is_led
            || self
                .prey(&view)
                .any(|foe| self.is_after_guarded(&view, foe))
        {
            self.swept.stands = None;
            return Ok(false);
        }
        let now = watch.session.now();
        let stands = self.swept.stands;
        let stands = stands.filter(|(before, _)| before.distance_to(at) <= SAME_PLACE);
        let (_, since) = *self.swept.stands.insert(stands.unwrap_or((at, now)));
        if now.saturating_sub(since) >= STANDS_LONG {
            return Ok(false);
        }
        self.swept.seen_at = Some(at);
        if !self.goes_to_guarded(watch)? {
            watch.session.sleep(WAIT_FOR_MISSION)?;
        }
        self.note_progress(watch)?;
        Ok(true)
    }

    /// Whether going back to it has not helped.
    // https://wiki.guildwars.com/wiki/Minister_Cho%27s_Estate: Master Togo stays at a gate until a player has "run up to the tree Master
    // Togo is talking about"
    fn stays(&self, guarded: &Agent) -> bool {
        self.times_back(guarded.position) >= GOES_BACK
    }

    /// Waits until whoever has to live is with the player again, and goes to it if it does not come. False if it is not behind.
    fn wait_for_guarded(&mut self, watch: &Watch, search: &Search) -> watch::Result<bool> {
        let session = watch.session;
        let mut view = watch.look()?;
        if let Some(guarded) = self.guarded(&view) {
            self.swept.seen_at = Some(guarded.position);
        }
        if !self.is_guarded_behind(&view) {
            return Ok(false);
        }
        session.debug("Waiting for the one who has to live");
        let stood = self.guarded(&view).map(|it| it.position);
        if stood.is_some_and(|at| self.times_back(at) > 0) {
            let is_there = self.goes_close(watch)?;
            let view = watch.look()?;
            if let Some(at) = stood.filter(|_| is_there) {
                self.count_going_back(&view, at);
            }
            self.note_progress(watch)?;
            return Ok(true);
        }
        let mut is_out_of_reach = false;
        let mut closest = f32::INFINITY;
        while let Some(guarded) = self.guarded(&view) {
            let distance = guarded.distance_to(&view.me);
            if distance <= CLOSE_AGAIN || self.has_foes(&view, Some(search)) {
                break;
            }
            if distance > closest - COMES_NEARER {
                let at = guarded.position;
                let to = self.ground.cell_to_go_to(search, at, NEAR);
                let stops = Stops {
                    foes: true,
                    follows: Some(at),
                    ..Stops::default()
                };
                let to = to.filter(|&cell| search.is_reached(cell));
                is_out_of_reach = match to {
                    Some(to) => self.walk_way(watch, search, to, stops)? == Walked::Stuck,
                    None => true,
                };
                break;
            }
            closest = distance;
            watch.check_until()?;
            session.sleep(WAIT_FOR_GUARDED)?;
            view = watch.look()?;
        }
        let view = watch.look()?;
        let mut stood = stood.into_iter();
        let is_back = |at: &Position| view.me.position.distance_to(*at) <= CLOSE_AGAIN;
        if let Some(at) = stood.find(|at| is_out_of_reach || is_back(at)) {
            self.count_going_back(&view, at);
        }
        self.note_progress(watch)?;
        Ok(true)
    }

    /// Whether the one who has to live has left this place, and is close to the player by now.
    pub(super) fn comes_along(&self, view: &View, stood: Position) -> bool {
        let guarded = self.guarded(view);
        guarded.is_some_and(|it| {
            it.position.distance_to(stood) > SAME_PLACE && it.distance_to(&view.me) <= CLOSE_AGAIN
        })
    }

    /// Goes to the one who has to live and gives it a moment to go on. False if foes come in between.
    fn goes_close(&mut self, watch: &Watch) -> watch::Result<bool> {
        for _ in 0..GOES_CLOSE {
            let view = watch.look()?;
            let search = self.search_from(&view.me);
            if self.has_foes(&view, search.as_ref()) {
                return Ok(false);
            }
            if !self.goes_to_guarded(watch)? {
                watch.session.sleep(WAIT_FOR_GUARDED)?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// How often the player went back to the one who has to live while that one stood here.
    fn times_back(&self, at: Position) -> u32 {
        let went_back = self.swept.went_back;
        let went_back = went_back.filter(|(before, _)| before.distance_to(at) <= SAME_PLACE);
        went_back.map_or(0, |(_, times)| times)
    }

    /// The player was with the one who has to live, or found no way to it. That only counts if that one has not moved meanwhile.
    fn count_going_back(&mut self, view: &View, stood: Position) {
        let at = self.guarded(view).map(|it| it.position);
        if let Some(at) = at.filter(|at| at.distance_to(stood) <= SAME_PLACE) {
            self.swept.went_back = Some((at, self.times_back(at) + 1));
        }
    }

    /// Whoever could not be reached is tried again after it.
    fn wait_for_mission(&mut self, watch: &Watch) -> watch::Result<()> {
        let began = watch.session.now();
        let goes = self.takes_turns(watch)? || self.goes_to_opener(watch)?;
        // A walk that ended before the first step must not begin again and again
        if !goes || watch.session.now() == began {
            watch.session.sleep(WAIT_FOR_MISSION)?;
        }
        self.forget_foes();
        self.note_progress(watch)
    }

    /// Goes to whoever opens the door, and without one to whoever has to live. False if it is close, or cannot be reached.
    fn goes_to_opener(&mut self, watch: &Watch) -> watch::Result<bool> {
        let view = watch.look()?;
        let opener = self.swept.opener;
        match opener.and_then(|it| it.place(&view.agents, &view.me)) {
            Some(at) => self.goes_near(watch, &view, at, None),
            None => self.goes_to_guarded(watch),
        }
    }

    /// Goes back to whoever has to live, after a fight that led away from it for example. False if it is close, or cannot be reached.
    ///
    /// In Vizunah Square, Master Togo also stops at some places until the player is with him.
    fn goes_to_guarded(&mut self, watch: &Watch) -> watch::Result<bool> {
        let view = watch.look()?;
        match self.guarded(&view).map(|it| it.position) {
            Some(at) => self.goes_near(watch, &view, at, Some(at)),
            None => Ok(false),
        }
    }

    /// Goes to whoever has to live and stayed behind, out of sight, and then back to where the player waited, each time after nothing has
    /// happened for a while. False if the player stays where it is.
    ///
    /// In Vizunah Square, Master Togo goes on once some foes are dead and the player is ahead of him. If one of them flees and dies late,
    /// the player was there too early, and has gone on without him.
    fn takes_turns(&mut self, watch: &Watch) -> watch::Result<bool> {
        let view = watch.look()?;
        let is_in_sight = self.guarded(&view).is_some();
        let now = watch.session.now();
        let Some(stood) = self.swept.seen_at else {
            return Ok(false);
        };
        let apart = self.swept.apart;
        let Some(mut apart) = apart.filter(|it| it.stood.distance_to(stood) <= SAME_PLACE) else {
            self.swept.apart = (!is_in_sight).then_some(Apart {
                stood,
                ahead: view.me.position,
                is_ahead: true,
                since: Some(now),
            });
            return Ok(false);
        };
        if let Some(since) = apart.since {
            if now.saturating_sub(since) < NOTHING_HAPPENS {
                return Ok(false);
            }
            apart.is_ahead = !apart.is_ahead;
        }
        let to = match apart.is_ahead {
            true => apart.ahead,
            false => apart.stood,
        };
        let goes = self.goes_near(watch, &view, to, None)?;
        apart.since = (!goes).then_some(now);
        self.swept.apart = Some(apart);
        Ok(goes)
    }

    /// Goes up to [`STANDS_BY`] to somebody. False if the player is there, or cannot get there. `follows` is for [`Stops`].
    fn goes_near(
        &mut self,
        watch: &Watch,
        view: &View,
        at: Position,
        follows: Option<Position>,
    ) -> watch::Result<bool> {
        if at.distance_to(view.me.position) <= STANDS_BY {
            return Ok(false);
        }
        let Some(search) = self.search_from(&view.me) else {
            return Ok(false);
        };
        let to = self.ground.cell_to_go_to(&search, at, NEAR);
        let Some(to) = to.filter(|&cell| search.is_reached(cell)) else {
            return Ok(false);
        };
        // It can stand where nobody can walk
        let end = self.ground.point(to);
        if end.distance_to(view.me.position) <= STANDS_BY / 2.0 {
            return Ok(false);
        }
        let stops = Stops {
            foes: true,
            follows,
            ..Stops::default()
        };
        Ok(self.walk_way(watch, &search, to, stops)? != Walked::Stuck)
    }

    /// From now on the player goes where recordings show foes and none were met. False if there is no such place.
    fn expect_those_not_met(&mut self) -> bool {
        let places = std::mem::take(&mut self.swept.not_met);
        self.swept.expected = places.into_iter().enumerate().collect();
        let is_any = !self.swept.expected.is_empty();
        self.swept.go_only_to_known(is_any);
        is_any
    }

    /// From now on only what was seen from near counts as seen. False if it is so already, or not wanted.
    fn look_closer(&mut self) -> bool {
        let Some(sweep) = &mut self.swept.sweep else {
            return false;
        };
        let Some(closer) = sweep.closer.take() else {
            return false;
        };
        sweep.cover = closer;
        self.swept.seen = std::mem::take(&mut self.swept.seen_closer);
        self.swept.skipped.clear();
        self.swept.failed.clear();
        self.swept.tour.forget();
        true
    }

    /// Foes that were given up are hunted once more: where they were counts as not seen.
    fn look_again_for_given_up(&mut self) {
        let Some(sweep) = self.swept.sweep.filter(|sweep| sweep.hunt) else {
            return;
        };
        let places = self.given_up.values().chain(self.unkilled.values());
        let places: Vec<_> = places.copied().collect();
        self.forget_foes();
        for at in places {
            if let Some(cell) = self.ground.nearest_walkable(at, None, NEAR) {
                let steps = (sweep.cover / self.ground.square_size()).ceil() as u32;
                for cell in self.ground.cells_within(cell, steps, sweep.cover) {
                    self.swept.seen.remove(&cell);
                }
            }
        }
    }

    /// Never yes in normal mode.
    // AutoSweep.au3: AutoSweepIsVanquished
    fn is_vanquished(&self, watch: &Watch) -> watch::Result<bool> {
        Ok(self.swept.is_counted
            && watch.read(|| vanquish_state(watch.session))? == VanquishState::Vanquished)
    }

    // AutoSweep.au3: AutoSweepProgress
    fn seen_so_far(&self, watch: &Watch) -> watch::Result<String> {
        // Ground behind an exit belongs to the next map
        let was_at = self.swept.trail.back();
        let from = was_at.and_then(|at| {
            let plane = Some(at.plane);
            self.ground.nearest_walkable(at.position, plane, NEAR)
        });
        let behind = from.map(|from| self.ground.cells_behind_exits(from));
        let behind = behind.unwrap_or_default();
        let (mut seen, mut all) = (0, 0);
        for cell in self.ground.walkable_cells() {
            if !behind.contains(&cell) {
                all += 1;
                seen += usize::from(self.swept.seen.contains(&cell));
            }
        }
        let part = 100 * seen / all.max(1);
        let mut text = format!("{part}% of the map seen");
        if self.swept.is_counted {
            let foes = watch.read(|| watch.session.vanquish())?;
            text += &format!(", {} foes killed, {} left", foes.killed, foes.left);
        }
        Ok(text)
    }

    /// Remembers what the player sees from here. Only while the map is searched, and only once it has gone on a little.
    // AutoSweep.au3: AutoSweepMarkSeen and AutoSweepDropCrumb
    pub(super) fn mark_seen(&mut self, me: &Agent) {
        if self.swept.sweep.is_none() {
            return;
        }
        let (at, size) = (me.position, self.ground.square_size());
        let marked_at = self.swept.marked_at;
        if marked_at.is_some_and(|marked| marked.distance_to(at) < size / 2.0) {
            return;
        }
        self.swept.marked_at = Some(at);
        let last = self.swept.trail.back();
        if last.is_none_or(|last| last.position.distance_to(at) >= TRAIL_SPACING) {
            if self.swept.trail.len() >= TRAIL {
                self.swept.trail.pop_front();
            }
            self.swept.trail.push_back(Waypoint {
                position: at,
                plane: me.plane,
            });
        }
        // Next to an exit, the ground around the player is closed
        let Some(from) = self.ground.nearest_walkable(at, Some(me.plane), 4) else {
            return;
        };
        self.see_from(from);
    }

    /// What counts as seen by a player on this cell.
    fn see_from(&mut self, from: CellId) {
        let Some(sweep) = self.swept.sweep else {
            return;
        };
        let cells = self.ground.cells_seen_from(from, sweep.cover + LEEWAY);
        let mut now = CellSet::default();
        now.extend(cells.iter().copied());
        self.swept.goal.retain(|cell| !now.contains(cell));
        self.swept.seen.extend(cells);
        if let Some(closer) = sweep.closer {
            let cells = self.ground.cells_seen_from(from, closer);
            self.swept.seen_closer.extend(cells);
        }
    }

    /// Knows where the foes are that were seen and are left, also once the compass does not show them any more. One that is not
    /// where it was is forgotten.
    pub(super) fn remember_foes(&mut self, view: &View) {
        if !self.is_hunting() {
            return;
        }
        let mut known = std::mem::take(&mut self.swept.sighted);
        known.retain(|id, at| {
            let is_gone = view.agents.iter().any(|agent| agent.id == *id)
                || self.given_up.contains_key(id)
                || self.unkilled.contains_key(id)
                || at.distance_to(view.me.position) <= SURELY_SEEN;
            !is_gone
        });
        known.extend(self.prey(view).map(|foe| (foe.id, foe.position)));
        self.swept.sighted = known;
        // Also the dead ones
        let foes = view.agents.iter();
        let foes = foes.filter(|agent| agent.allegiance == Allegiance::Foe);
        let foes: Vec<_> = foes.map(|foe| foe.position).collect();
        let is_met = |at: &Position| foes.iter().any(|foe| foe.distance_to(*at) <= MET);
        self.swept.not_met.retain(|at| !is_met(at));
        let me = view.me.position;
        let expected = &mut self.swept.expected;
        expected.retain(|_, at| at.distance_to(me) > SURELY_SEEN);
    }

    /// The known foes to which the way through the ground that was not seen does not lead anyway.
    fn foes_to_meet(&self, search: &Search) -> (Vec<Prey>, Vec<Goal>) {
        // The same map always gives the same plan
        let mut sighted: Vec<_> = self.swept.sighted.iter().collect();
        sighted.sort_by_key(|(id, _)| **id);
        let sighted = sighted.into_iter().map(|(id, at)| (Prey::Seen(*id), at));
        let expected = self.swept.expected.iter();
        let expected = expected.map(|(number, at)| (Prey::Expected(*number), at));
        let to_meet = sighted.chain(expected).filter_map(|(foe, &at)| {
            let cell = self.ground.nearest_walkable(at, None, NEAR);
            let cell = cell.filter(|&cell| search.is_reached(cell));
            let cell = cell.or_else(|| self.cell_to_lure(search, at))?;
            let is_on_the_way = self.sight() <= MEET && self.swept.is_open(cell);
            let goal = Goal {
                at: cell,
                reach: MEET,
            };
            (!is_on_the_way).then_some((foe, goal))
        });
        to_meet.unzip()
    }

    /// Whether no foe is left but those that the player has seen. Then there is nothing to search for any more.
    fn are_all_known(&self, watch: &Watch) -> watch::Result<bool> {
        if !self.swept.is_counted || self.swept.sweep.is_some_and(|sweep| sweep.whole) {
            return Ok(false);
        }
        let left = watch.read(|| watch.session.vanquish())?.left;
        Ok(self.swept.sighted.len() >= left as usize)
    }

    /// The plan is for the ground as it was.
    pub(super) fn forget_tour(&mut self) {
        self.swept.tour.forget();
        self.swept.course = None;
    }

    /// Ground that was left because no way led there is gone to again.
    pub(super) fn forget_skipped(&mut self) {
        self.swept.skipped.clear();
        self.swept.cut_off.clear();
        self.swept.failed.clear();
        self.swept.tour.forget();
    }

    pub(super) fn has_seen_goal(&self) -> bool {
        let mut to_meet = self.swept.to_meet.iter();
        self.swept.goal.is_empty()
            && !to_meet.any(|foe| match foe {
                Prey::Seen(id) => self.swept.sighted.contains_key(id),
                Prey::Expected(number) => self.swept.expected.contains_key(number),
            })
    }

    /// From how far away the search counts ground as seen, 0 without one.
    pub(super) fn sight(&self) -> f32 {
        self.swept.sweep.map_or(0.0, |sweep| sweep.cover)
    }

    /// The map is searched for foes to kill.
    pub(super) fn is_hunting(&self) -> bool {
        self.swept.sweep.is_some_and(|sweep| sweep.hunt)
    }

    /// Whether a walk ends because of a foe that is too far away for a fight.
    // AutoSweep.au3: AutoSweepWalkPath
    pub(super) fn is_hunt_due(&self, view: &View, search: &Search, stops: Stops) -> bool {
        match stops.hunted {
            Some(hunted) => !self.prey(view).any(|foe| foe.id == hunted),
            None => {
                // A new foe changes the plan
                let mut known = self.swept.sighted.keys();
                let is_new = |foe| !self.swept.planned.contains(foe);
                self.find_prey(view, search).is_some() || stops.seen && known.any(is_new)
            }
        }
    }

    // AutoSweep.au3: AutoSweepFoeFilter
    fn prey<'a>(&self, view: &'a View) -> impl Iterator<Item = &'a Agent> {
        foes_around(&view.agents, &view.me, SIGHT, None)
            .filter(|foe| foe.is_enemy() && !self.is_given_up(foe))
            .filter(|foe| {
                !self.swept.passes_others || self.wants(foe) || self.is_after_guarded(view, foe)
            })
    }

    pub(super) fn sees_prey(&self, view: &View) -> bool {
        self.is_hunting() && self.prey(view).next().is_some()
    }

    /// The foe with the shortest way to it. First those who fight somebody who has to live.
    // AutoSweep.au3: AutoSweepHuntTarget
    fn find_prey<'a>(&self, view: &'a View, search: &Search) -> Option<(&'a Agent, CellId)> {
        if !self.is_hunting() {
            return None;
        }
        let goes_everywhere = self.swept.sweep.is_some_and(|sweep| sweep.whole);
        let near = self.prey(view).filter_map(|foe| {
            let cell = self.cell_near(search, foe);
            let cell = cell.or_else(|| self.cell_to_lure(search, foe.position))?;
            let is_near = !goes_everywhere && self.way_length(search, cell) <= HUNT_WALK;
            let is_passed = self.swept.due.contains(&foe.id);
            let is_due =
                is_near || is_passed || self.wants(foe) || self.is_after_guarded(view, foe);
            is_due.then_some((foe, cell))
        });
        near.min_by_key(|(foe, cell)| (!self.is_after_guarded(view, foe), search.cost_to(*cell)))
    }

    /// Where a foe sees the player that stands on ground to which the player does not go, such as beside an exit.
    fn cell_to_lure(&self, search: &Search, foe: Position) -> Option<CellId> {
        let squares = (LURE / self.ground.square_size()) as u32;
        let around = self.ground.walkable_near(foe, squares);
        let far = around
            .filter(|&cell| search.is_reached(cell))
            .map(|cell| (self.ground.point(cell).distance_to(foe), cell))
            .filter(|(far, _)| *far <= LURE);
        far.min_by(|one, other| one.0.total_cmp(&other.0))
            .map(|(_, cell)| cell)
    }

    /// Waits for a foe to come to ground where the player can fight it. False if it does not.
    fn lures(&self, watch: &Watch, search: &Search, foe: AgentId) -> watch::Result<bool> {
        let session = watch.session;
        let since = session.now();
        while session.now().saturating_sub(since) < LURE_LIMIT {
            let view = watch.look()?;
            let is_there = self.prey(&view).any(|other| other.id == foe);
            if !is_there || self.has_foes(&view, Some(search)) {
                return Ok(true);
            }
            session.sleep(LURE_PAUSE)?;
        }
        Ok(false)
    }

    fn way_length(&self, search: &Search, to: CellId) -> f32 {
        search.length_to(to).unwrap_or(0.0)
    }

    /// Goes to a foe until it is close enough for a fight. One that cannot be reached is given up. False if there is none.
    // AutoSweep.au3: AutoSweepHunt
    fn hunt(&mut self, watch: &Watch, search: &Search) -> watch::Result<bool> {
        let view = watch.look()?;
        self.forget_numbers_of_others(&view);
        self.remember_foes(&view);
        let Some((foe, cell)) = self.find_prey(&view, search) else {
            return Ok(false);
        };
        let session = watch.session;
        session.debug(format!(
            "Going to foe {} at {:.0}, {:.0}",
            foe.id, foe.position.x, foe.position.y
        ));
        let stops = Stops {
            foes: true,
            waits: true,
            hunted: Some(foe.id),
            ..Stops::default()
        };
        let is_out_of_reach = self.cell_near(search, foe).is_none();
        let why = match self.walk_way(watch, search, cell, stops)? {
            Walked::Interrupted => return Ok(true),
            Walked::Stuck => "could not reach it",
            Walked::Arrived if is_out_of_reach => {
                if self.lures(watch, search, foe.id)? {
                    return Ok(true);
                }
                "no way leads to it and it does not come"
            }
            Walked::Arrived => "it is not where it was",
        };
        self.count_failure(session, foe.id, foe.position, why);
        Ok(true)
    }

    /// There was no fight with a foe that the player went to. After some times it is given up.
    fn count_failure(&mut self, session: &Session, foe: AgentId, at: Position, why: &str) {
        // What is in the way is known now, so the next way may lead around it. One on patrol has only gone on
        let count = self.stuck_on.entry(foe).or_default();
        *count += 1;
        if count.is_multiple_of(FAILURES) {
            let (x, y) = (at.x, at.y);
            session.info(format!("Giving up foe {foe} at {x:.0}, {y:.0}: {why}"));
            self.given_up.insert(foe, at);
            self.swept.sighted.remove(&foe);
            self.swept.due.remove(&foe);
        }
    }

    fn count_failures(&mut self, session: &Session, foes: &[Prey], why: &str) {
        for foe in foes {
            match foe {
                Prey::Seen(id) => {
                    if let Some(&at) = self.swept.sighted.get(id) {
                        self.count_failure(session, *id, at, why);
                    }
                }
                // The search of the rest of the map goes there again
                Prey::Expected(number) => {
                    self.swept.expected.remove(number);
                }
            }
        }
    }

    /// The player is as near to these as the plan leads, and there was no fight. A foe on patrol has gone on a little in the meantime.
    fn go_up_to(&mut self, foes: &[Prey]) {
        for foe in foes {
            match foe {
                Prey::Seen(id) if self.swept.sighted.contains_key(id) => {
                    self.swept.due.insert(*id);
                }
                Prey::Seen(_) => {}
                // The search of the rest of the map goes there again
                Prey::Expected(number) => {
                    self.swept.expected.remove(number);
                }
            }
        }
    }

    /// Goes to the next of the points that come first. False if none is left.
    // EliteTomes.au3: EliteTomeHunt
    fn go_to_first(&mut self, watch: &Watch, search: &Search) -> watch::Result<bool> {
        self.leave_out_passed(watch)?;
        let Some(&to) = self.swept.first.front() else {
            return Ok(false);
        };
        let session = watch.session;
        let target = self.ground.cell_to_go_to(search, to, NEAR);
        let Some(target) = target.filter(|&cell| search.is_reached(cell)) else {
            if self.swept.sweep.is_some_and(|sweep| sweep.waits) {
                self.wait_for_mission(watch)?;
                return Ok(true);
            }
            session.info(format!(
                "No way leads to {:.0}, {:.0}, leaving that point out",
                to.x, to.y
            ));
            self.next_first();
            return Ok(true);
        };
        let stops = Stops {
            foes: true,
            waits: true,
            ..Stops::default()
        };
        match self.walk_way(watch, search, target, stops)? {
            Walked::Interrupted => return Ok(true),
            Walked::Stuck => self.swept.first_failures += 1,
            Walked::Arrived => self.next_first(),
        }
        if self.swept.first_failures >= FIRST_FAILURES {
            session.info(format!("Could not reach {:.0}, {:.0}", to.x, to.y));
            self.next_first();
        }
        self.note_progress(watch)?;
        Ok(true)
    }

    /// Leaves out the points that whoever has to live is past. That one leads the way at times, and the player does not go back for a
    /// point while it goes on.
    fn leave_out_passed(&mut self, watch: &Watch) -> watch::Result<()> {
        if self.swept.guarded.is_none() || self.swept.first.len() < 2 {
            return Ok(());
        }
        let view = watch.look()?;
        let at = self.guarded(&view).map(|it| it.position);
        let at = at.and_then(|at| self.ground.nearest_walkable(at, None, NEAR));
        let Some(at) = at else {
            return Ok(());
        };
        let (ground, first) = (&self.ground, &self.swept.first);
        let began_at = self.swept.began_at.unwrap_or(view.me.position);
        let course = &mut self.swept.course;
        let course = course.get_or_insert_with(|| Course::new(ground, began_at, first));
        for _ in 0..course.passed(first.len(), at) {
            if let Some(left_out) = self.swept.first.front() {
                watch.session.debug(format!(
                    "Leaving out {:.0}, {:.0}: the one who has to live is past it",
                    left_out.x, left_out.y
                ));
            }
            self.next_first();
        }
        Ok(())
    }

    fn next_first(&mut self) {
        self.swept.first.pop_front();
        self.swept.first_failures = 0;
    }

    /// Goes to the next stop on a short way through all ground that was not seen and to all known foes. False if no way leads to
    /// any.
    ///
    /// The original goes to the nearest unseen ground. That leaves small rests behind everywhere, and it walked across the whole
    /// map for each of them at the end.
    // AutoSweep.au3: AutoSweepTargetFailed
    fn go_to_unseen(&mut self, watch: &Watch, search_here: &Search) -> watch::Result<bool> {
        let cover = self.swept.sweep.map_or(0.0, |sweep| sweep.cover);
        let (foes, goals) = self.foes_to_meet(search_here);
        if goals.is_empty() {
            if self.swept.only_known {
                let so_far = self.seen_so_far(watch)?;
                let session = watch.session;
                session.info(format!("{so_far}. The rest of the map is searched now"));
            }
            self.swept.go_only_to_known(false);
        } else if self.are_all_known(watch)? {
            self.swept.go_only_to_known(true);
        }
        let mut tour = std::mem::take(&mut self.swept.tour);
        let is_open = |cell| self.swept.is_open(cell);
        let next = tour.next(&self.ground, search_here, is_open, cover, &goals);
        self.swept.tour = tour;
        self.swept.planned = self.swept.sighted.keys().copied().collect();
        self.swept.goal.clear();
        self.swept.to_meet.clear();
        let Some(stop) = next else {
            // No way leads to those that are left
            self.swept.expected.clear();
            return Ok(false);
        };
        let target = stop.at;
        self.swept.goal = stop.sees;
        self.swept.to_meet = stop.goals.iter().map(|&goal| foes[goal]).collect();
        let on_the_way: Vec<_> = stop.passes.iter().map(|&goal| foes[goal]).collect();
        let session = watch.session;
        let at = self.ground.center(target);
        let length = self.way_length(search_here, target);
        // What is just out of sight is no long way
        if length > LONG_WAY.max(1.5 * cover) {
            session.info(format!(
                "Everything around was seen: going to {:.0}, {:.0}, a way of {length:.0}",
                at.x, at.y
            ));
        }
        let stops = Stops {
            foes: true,
            chests: true,
            seen: true,
            waits: true,
            follows: None,
            hunted: None,
            exits: false,
            noticed: false,
        };
        let mut walked = Walked::Arrived;
        let mut here = None;
        for to in stop.via.into_iter().chain([target]) {
            let search = here.as_ref().unwrap_or(search_here);
            if !search.is_reached(to) {
                walked = Walked::Interrupted;
                break;
            }
            walked = self.walk_way(watch, search, to, stops)?;
            if walked != Walked::Arrived {
                break;
            }
            // The player stands beside it, and may see a little less than the plan says
            self.see_from(to);
            // Where a bridge lies over other ground, the player can be on the other level
            here = self.search_from(&watch.me()?);
            if self.has_seen_goal() || here.is_none() {
                walked = Walked::Interrupted;
                break;
            }
        }
        match walked {
            Walked::Interrupted => {}
            // Whoever is there has seen it. Otherwise it would be the next target again
            Walked::Arrived => {
                let goal = std::mem::take(&mut self.swept.goal);
                self.swept.seen.extend(goal);
                self.go_up_to(&on_the_way);
            }
            Walked::Stuck => {
                self.count_failures(session, &on_the_way, "could not reach it");
                let count = self.swept.failed.entry(target).or_default();
                *count += 1;
                if *count >= FAILURES {
                    session.info(format!(
                        "Could not reach {:.0}, {:.0}, leaving it for later",
                        at.x, at.y
                    ));
                    self.swept.failed.remove(&target);
                    let around = self.ground.cells_around(target, SKIP_RADIUS);
                    self.swept.skipped.extend(around);
                    let goal = std::mem::take(&mut self.swept.goal);
                    self.swept.skipped.extend(goal);
                }
            }
        }
        Ok(true)
    }

    /// Goes in a straight line to unseen ground to which no way is known, as the game may know one. Whether it gets there or
    /// not, that piece of ground is done with for now. False if there is none.
    fn go_to_unjoined(
        &mut self,
        watch: &Watch,
        search: &Search,
        me: &Agent,
    ) -> watch::Result<bool> {
        let session = watch.session;
        let ground = &self.ground;
        let distance = |cell: &CellId| ground.center(*cell).distance_to(me.position);
        let target = ground
            .walkable_cells()
            .filter(|&cell| self.swept.is_open(cell) && !search.is_reached(cell))
            .filter(|cell| !self.swept.cut_off.contains(cell))
            .min_by(|a, b| distance(a).total_cmp(&distance(b)));
        let Some(target) = target else {
            return Ok(false);
        };
        let far = distance(&target);
        let piece = ground.connected_cells(target);
        let to = Waypoint {
            position: ground.center(target),
            plane: ground.plane(target),
        };
        let place = format!("{:.0}, {:.0}", to.position.x, to.position.y);
        // It can be joined to the ground of the player, but only past an exit
        let is_left = |&&cell: &&CellId| ground.is_walkable(cell) && !search.is_reached(cell);
        let count = piece.iter().filter(is_left).count();
        if piece.len() >= SMALLEST_PIECE && far > FURTHEST_PIECE {
            session.info(format!(
                "No way leads to the ground at {place}, leaving its {count} cells"
            ));
        } else if piece.len() >= SMALLEST_PIECE {
            session.info(format!(
                "No way is known to {place}, trying a straight line"
            ));
            self.swept.goal = vec![target];
            let stops = Stops {
                foes: true,
                chests: true,
                seen: true,
                waits: true,
                follows: None,
                hunted: None,
                exits: true,
                noticed: false,
            };
            let way = self.straight_way(me, to);
            if self.walk_legs(watch, search, &way, stops)? == Walked::Interrupted {
                return Ok(true);
            }
            session.info(format!(
                "Could not get to {place}, leaving its {count} cells"
            ));
            self.swept.cut_off.extend(piece.iter().copied());
        }
        self.swept.skipped.extend(piece);
        Ok(true)
    }

    /// Empty if it leads past an exit.
    // AutoSweep.au3: AutoSweepDirectPath
    fn straight_way(&self, me: &Agent, to: Waypoint) -> Vec<Waypoint> {
        let from = me.position;
        if self.leads_past_exit(from, to.position) {
            return Vec::new();
        }
        let legs = (from.distance_to(to.position) / MAX_LEG).ceil().max(1.0) as u16;
        let way = (1..legs).map(|leg| {
            let part = f32::from(leg) / f32::from(legs);
            Waypoint {
                position: Position::new(
                    from.x + (to.position.x - from.x) * part,
                    from.y + (to.position.y - from.y) * part,
                ),
                plane: me.plane,
            }
        });
        way.chain([to]).collect()
    }

    /// Something happened, so the search is not stuck.
    // AutoSweep.au3: AutoSweepNoteProgress
    fn note_progress(&mut self, watch: &Watch) -> watch::Result<()> {
        self.swept.progress = self.progress(watch)?;
        self.swept.progress_at = watch.session.now();
        self.swept.rescues = 0;
        Ok(())
    }

    /// The search was held up by something else than the map.
    pub(super) fn note_time(&mut self, session: &Session) {
        self.swept.progress_at = session.now();
    }

    // AutoSweep.au3: AutoSweepProgressValue
    fn progress(&self, watch: &Watch) -> watch::Result<(usize, u32)> {
        let killed = match self.swept.is_counted {
            true => watch.read(|| watch.session.vanquish())?.killed,
            false => 0,
        };
        Ok((self.swept.seen.len(), killed))
    }

    /// When nothing new was seen and nobody killed for a minute: gets free, a minute later goes back, and then leaves out more
    /// and more of the map. False if there was nothing to do.
    // AutoSweep.au3: AutoSweepWatchdog
    fn rescue(
        &mut self,
        watch: &Watch,
        search: Option<&Search>,
        unstuck: &Unstuck,
        around: &mut Around,
    ) -> watch::Result<bool> {
        let session = watch.session;
        if self.progress(watch)? != self.swept.progress {
            self.note_progress(watch)?;
            return Ok(false);
        }
        if session.now().saturating_sub(self.swept.progress_at) < NO_PROGRESS_LIMIT {
            return Ok(false);
        }
        self.swept.rescues += 1;
        let me = watch.me()?;
        let (x, y) = (me.position.x, me.position.y);
        let tell = |what: &str| {
            session.warn(format!(
                "The search does not get on at {x:.0}, {y:.0}: {what}"
            ));
        };
        match self.swept.rescues {
            1 => {
                tell("getting free");
                send_stuck(unstuck, session)?;
                step_off(watch, me.position, around, RESCUE_STEP)?;
            }
            2 => {
                tell("going back a bit");
                self.go_back(watch, &me, around)?;
            }
            3 => {
                tell("leaving what is near for later");
                let near = search.into_iter().flat_map(|search| {
                    let is_near = |cell: &&CellId| {
                        let cost = search.cost_to(**cell);
                        cost.is_some_and(|cost| cost <= RESCUE_SKIP_COST)
                    };
                    search.reached().iter().take_while(is_near)
                });
                self.swept.skipped.extend(near.copied());
            }
            _ => {
                tell("leaving everything else for later");
                self.swept.skipped.extend(self.ground.walkable_cells());
            }
        }
        self.swept.progress = self.progress(watch)?;
        self.swept.progress_at = session.now();
        Ok(true)
    }

    // AutoSweep.au3: AutoSweepBacktrack
    fn go_back(&mut self, watch: &Watch, me: &Agent, around: &mut Around) -> watch::Result<()> {
        let mut trail = self.swept.trail.iter().rev();
        let far = trail.find(|place| place.position.distance_to(me.position) >= BACK);
        let (Some(&to), Some(search)) = (far, self.search_from(me)) else {
            return step_off(watch, me.position, around, RESCUE_STEP);
        };
        let ground = &self.ground;
        let cell = ground.nearest_walkable(to.position, Some(to.plane), NEAR);
        let way = match cell.filter(|&cell| search.is_reached(cell)) {
            Some(cell) => ground.way_to(&search, cell),
            None => self.straight_way(me, to),
        };
        let stops = Stops {
            foes: true,
            ..Stops::default()
        };
        self.walk_legs(watch, &search, &way, stops).map(|_| ())
    }
}

/// Another map is noticed right after it.
fn send_stuck(unstuck: &Unstuck, session: &Session) -> watch::Result<()> {
    match unstuck.unstick(session) {
        Err(error) if !error.is_passing() => Err(error.into()),
        _ => Ok(()),
    }
}
