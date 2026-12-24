//! Searching a whole map: for foes, or only to see all of it. No list of points is needed, only the walkable ground.

use std::collections::{HashSet, VecDeque};
use std::time::Duration;

use gw_api::vanquish::{VanquishState, vanquish_state};
use gw_core::{Agent, Error, Instance, Position, Result, Session, range};

use super::{NEAR, STEP_OFF_LIMIT, Stops, Walked, Walker, step_off};
use crate::Ended;
use crate::farm::Unstuck;
use crate::pathing::{CellId, MAX_LEG, Search, Waypoint};
use crate::targets::foes_around;
use crate::watch::{self, Around, Halt, View, Watch, finish};

/// How to search a map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sweep {
    /// Go to every foe that the compass shows. In hard mode, the search then ends once no foe is left. Otherwise only the foes
    /// that come close are fought, and the search ends once everything was seen.
    pub hunt: bool,
    /// Do not believe that no foe is left before everything was seen: some appear only when the player comes near, and the game
    /// does not count them before that.
    pub whole: bool,
    /// Ground this close to the player counts as seen, if it is not behind a wall.
    pub cover: f32,
    /// Given up after this time.
    pub timeout: Duration,
}

impl Sweep {
    // AutoVanquish.au3: AUTO_VANQUISH_COVER_RANGE. Foes that close are on the compass
    pub const HUNT: Self = Self {
        hunt: true,
        whole: false,
        cover: 2_000.0,
        timeout: LONGEST,
    };
    /// Goes near enough to all ground for foes that wait until somebody comes. In a recording of Panjang Peninsula they
    /// appeared up to 1,100 away from the player, mostly less.
    pub const HUNT_ALL: Self = Self {
        hunt: true,
        whole: true,
        cover: 800.0,
        timeout: LONGEST_ALL,
    };
    // AutoExplore.au3: AUTO_EXPLORE_COVER_RANGE
    pub const EXPLORE: Self = Self {
        hunt: false,
        whole: false,
        cover: 1_000.0,
        timeout: LONGEST,
    };
}

// AutoSweep.au3: the AUTO_SWEEP constants with the same meaning
const LONGEST: Duration = Duration::from_secs(3 * 60 * 60);
const LONGEST_ALL: Duration = Duration::from_secs(5 * 60 * 60);
/// Longest way to a foe. One that is near in a straight line can be a long way round.
const HUNT_WALK: f32 = 1.5 * range::COMPASS;
/// Ground without a way to it is left if it has fewer cells than this, or is further away in a straight line.
const SMALLEST_PIECE: usize = 10;
const FURTHEST_PIECE: f32 = 3_000.0;
/// Longer ways are told in the log.
const LONG_WAY: f32 = 3_000.0;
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
const RESCUE_SKIP_COST: u32 = 15;
/// Places where the player was, to go back to.
const TRAIL: usize = 40;
const TRAIL_SPACING: f32 = 800.0;
const BACK: f32 = 1_500.0;
/// So often in a row, the player can be off the ground.
const OFF_GROUND: u32 = 5;
const TELL_PAUSE: Duration = Duration::from_secs(60);

/// What a search has seen so far.
#[derive(Debug, Default)]
pub(super) struct Swept {
    /// `None` while there is no search. One that was cut short still sees, but hunts nobody.
    sweep: Option<Sweep>,
    is_cut_short: bool,
    /// Where to go before the rest of the map is searched, and how often that has failed for the first of them.
    first: VecDeque<Position>,
    first_failures: u32,
    /// The game counts the foes, as this is hard mode.
    is_counted: bool,
    seen: HashSet<CellId>,
    /// Could not be reached. Tried again at the end.
    skipped: HashSet<CellId>,
    /// The target that failed last, and how often in a row.
    failed: Option<(CellId, u32)>,
    marked_at: Option<Position>,
    /// Where the player was, the newest last.
    trail: VecDeque<Waypoint>,
    /// Cells seen and foes killed at the last look, and since when nothing was new.
    progress: (usize, u32),
    progress_at: Duration,
    rescues: u32,
}

impl Swept {
    fn is_open(&self, cell: CellId) -> bool {
        !self.seen.contains(&cell) && !self.skipped.contains(&cell)
    }

    // AutoSweep.au3: AutoSweepReset
    fn forget(&mut self) {
        self.seen.clear();
        self.skipped.clear();
        self.failed = None;
        self.marked_at = None;
        self.trail.clear();
    }
}

impl Walker {
    /// Searches the whole map: goes to the foes that the compass shows, to chests, and otherwise to the nearest ground that was
    /// not seen yet. `between` is called before each of these steps, to use consumables for example.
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
        if self.swept.is_cut_short {
            self.swept.is_cut_short = false;
            self.swept.sweep = Some(*sweep);
        } else {
            self.swept = Swept {
                sweep: Some(*sweep),
                first: first.iter().copied().collect(),
                ..Swept::default()
            };
            self.forget_foes();
            self.ground.unblock_all();
        }
        let result = (|| {
            let mut watch = self.on_map(session)?;
            watch.until = until;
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
            self.swept.is_counted = watch.read(|| Ok(session.party()?.hard_mode))?;
            if !self.swept.is_counted {
                session
                    .warn("In normal mode foes are not counted: done once the whole map was seen");
            }
        }
        let start = session.now();
        let mut told_at = start;
        let mut around = Around::new(session);
        let unstuck = Unstuck::default();
        let total = self.ground.walkable_count();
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
                    self.seen_so_far(watch, total)?
                ));
                return Ok(Ended::Done);
            }
            if session.now().saturating_sub(start) >= sweep.timeout {
                let what = format!("searching the map ({})", self.seen_so_far(watch, total)?);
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
                session.info(self.seen_so_far(watch, total)?);
            }
            between()?;

            let me = watch.me()?;
            self.last_seen = me.position;
            self.swept.marked_at = None;
            self.mark_seen(&me);
            self.ground.look_at_doors(session)?;
            let search = self.search_from(&me);
            if self.fight(watch, search.as_ref())? {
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
            if self.go_to_unseen(watch, &search)? || self.go_to_unjoined(watch, &search, &me)? {
                continue;
            }

            // Everything was seen, except for what could not be reached
            if retries < RETRIES {
                let was_blocked = self.ground.unblock_all() > 0;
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
                        self.seen_so_far(watch, total)?
                    ));
                    self.swept.skipped.clear();
                    self.swept.failed = None;
                    continue;
                }
            }
            if !self.swept.is_counted {
                session.info(format!(
                    "The search is over: {}",
                    self.seen_so_far(watch, total)?
                ));
                return Ok(Ended::Done);
            }
            if !is_all_seen {
                is_all_seen = true;
                if self.is_vanquished(watch)? {
                    continue;
                }
            }
            if pass >= PASSES {
                return Err(Error::Failed(format!(
                    "the whole map was searched {pass} times and foes are still left: {}",
                    self.seen_so_far(watch, total)?
                ))
                .into());
            }
            pass += 1;
            retries = 0;
            session.info(format!(
                "{}. Searching the map again ({pass}/{PASSES})",
                self.seen_so_far(watch, total)?
            ));
            self.swept.forget();
            self.forget_foes();
            self.note_progress(watch)?;
        }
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
    fn seen_so_far(&self, watch: &Watch, total: usize) -> watch::Result<String> {
        let part = 100 * self.swept.seen.len() / total.max(1);
        let mut text = format!("{}% of the map seen", part.min(100));
        if self.swept.is_counted {
            let foes = watch.read(|| watch.session.vanquish())?;
            text += &format!(", {} foes killed, {} left", foes.killed, foes.left);
        }
        Ok(text)
    }

    /// Remembers what the player sees from here. Only while the map is searched, and only once it has gone on a little.
    // AutoSweep.au3: AutoSweepMarkSeen and AutoSweepDropCrumb
    pub(super) fn mark_seen(&mut self, me: &Agent) {
        let Some(sweep) = self.swept.sweep else {
            return;
        };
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
        // Ways on the squares are up to 1.4 times longer than straight lines
        let steps = (1.4 * sweep.cover / size).ceil() as u32;
        let cells = self.ground.cells_within(from, steps, sweep.cover);
        self.swept.seen.extend(cells);
    }

    pub(super) fn has_seen(&self, cell: CellId) -> bool {
        self.swept.seen.contains(&cell)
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
            None => self.find_prey(view, search).is_some(),
        }
    }

    // AutoSweep.au3: AutoSweepFoeFilter
    fn prey<'a>(&self, view: &'a View) -> impl Iterator<Item = &'a Agent> {
        foes_around(&view.agents, &view.me, range::COMPASS, None)
            .filter(|foe| foe.is_enemy() && !self.is_given_up(foe))
    }

    /// The foe with the shortest way to it.
    // AutoSweep.au3: AutoSweepHuntTarget
    fn find_prey<'a>(&self, view: &'a View, search: &Search) -> Option<(&'a Agent, CellId)> {
        if !self.is_hunting() {
            return None;
        }
        let near = self.prey(view).filter_map(|foe| {
            let cell = self.cell_near(search, foe)?;
            (self.way_length(search, cell) <= HUNT_WALK).then_some((foe, cell))
        });
        near.min_by_key(|(_, cell)| search.cost_to(*cell))
    }

    fn way_length(&self, search: &Search, to: CellId) -> f32 {
        search.steps_to(to).unwrap_or(0) as f32 * self.ground.square_size()
    }

    /// Goes to a foe until it is close enough for a fight. One that cannot be reached is given up. False if there is none.
    // AutoSweep.au3: AutoSweepHunt
    fn hunt(&mut self, watch: &Watch, search: &Search) -> watch::Result<bool> {
        let view = watch.look()?;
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
            hunted: Some(foe.id),
            ..Stops::default()
        };
        let why = match self.walk_way(watch, search, cell, stops)? {
            Walked::Interrupted => return Ok(true),
            Walked::Stuck => {
                // What is in the way is known now, so the next way may lead around it
                let count = self.stuck_on.entry(foe.id).or_default();
                *count += 1;
                if *count < FAILURES {
                    return Ok(true);
                }
                "could not reach it"
            }
            Walked::Arrived => "it is not where it was",
        };
        session.info(format!(
            "Giving up foe {} (model {}): {why}",
            foe.id, foe.model.0
        ));
        self.given_up.insert(foe.id, foe.position);
        Ok(true)
    }

    /// Goes to the next of the points that come first. False if none is left.
    // EliteTomes.au3: EliteTomeHunt
    fn go_to_first(&mut self, watch: &Watch, search: &Search) -> watch::Result<bool> {
        let Some(&to) = self.swept.first.front() else {
            return Ok(false);
        };
        let session = watch.session;
        let target = self.ground.nearest_walkable(to, None, NEAR);
        let Some(target) = target.filter(|&cell| search.is_reached(cell)) else {
            session.info(format!(
                "No way leads to {:.0}, {:.0}, leaving that point out",
                to.x, to.y
            ));
            self.next_first();
            return Ok(true);
        };
        let stops = Stops {
            foes: true,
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

    fn next_first(&mut self) {
        self.swept.first.pop_front();
        self.swept.first_failures = 0;
    }

    /// Goes to the nearest ground that was not seen. False if no way leads to any.
    // AutoSweep.au3: AutoSweepNearestUnseenReachedCell and AutoSweepTargetFailed
    fn go_to_unseen(&mut self, watch: &Watch, search: &Search) -> watch::Result<bool> {
        let mut reached = search.reached().iter().copied();
        let Some(target) = reached.find(|&cell| self.swept.is_open(cell)) else {
            return Ok(false);
        };
        let session = watch.session;
        let at = self.ground.center(target);
        let length = self.way_length(search, target);
        // What is just out of sight is no long way
        let cover = self.swept.sweep.map_or(0.0, |sweep| sweep.cover);
        if length > LONG_WAY.max(1.5 * cover) {
            session.info(format!(
                "Everything near was seen: going to {:.0}, {:.0}, a way of {length:.0}",
                at.x, at.y
            ));
        }
        let stops = Stops {
            foes: true,
            chests: true,
            seen: Some(target),
            hunted: None,
        };
        match self.walk_way(watch, search, target, stops)? {
            Walked::Interrupted => {}
            // Whoever is there has seen it. Otherwise it would be the next target again
            Walked::Arrived => {
                self.swept.seen.insert(target);
            }
            Walked::Stuck => {
                let before = self.swept.failed.filter(|(failed, _)| *failed == target);
                let count = before.map_or(0, |(_, count)| count) + 1;
                self.swept.failed = Some((target, count));
                if count >= FAILURES {
                    session.info(format!(
                        "Could not reach {:.0}, {:.0}, leaving it for later",
                        at.x, at.y
                    ));
                    self.swept.failed = None;
                    let around = self.ground.cells_around(target, SKIP_RADIUS);
                    self.swept.skipped.extend(around);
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
        let count = piece.len();
        if count >= SMALLEST_PIECE && far > FURTHEST_PIECE {
            session.info(format!(
                "No way leads to the ground at {place}, leaving its {count} cells"
            ));
        } else if count >= SMALLEST_PIECE {
            session.info(format!(
                "No way is known to {place}, trying a straight line"
            ));
            let stops = Stops {
                foes: true,
                chests: true,
                seen: Some(target),
                hunted: None,
            };
            let way = self.straight_way(me, to);
            if self.walk_legs(watch, search, &way, stops)? == Walked::Interrupted {
                return Ok(true);
            }
            session.info(format!(
                "Could not get to {place}, leaving its {count} cells"
            ));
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
                self.swept.skipped.extend(near);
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
