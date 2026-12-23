//! Going to far points around walls and over bridges, with or without fighting on the way.

mod stay;

use std::collections::HashSet;
use std::time::Duration;

pub use stay::{Follow, Hold};

use gw_core::{
    AgentId, Command, Error, Instance, MapState, Position, Result, Session, WalkableMark, range,
};

use crate::Ended;
use crate::combat::{FightOptions, Fighter};
use crate::pathing::{EXIT_RADIUS, Search, WalkMap, Waypoint};
use crate::stuck::get_unstuck;
use crate::survival::is_wiped;
use crate::targets::foes_around;
use crate::watch::{self, Around, Halt, View, Watch, finish};

/// How to go to a far point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GoOptions {
    /// Fight the foes that come close. Otherwise the player only walks on.
    pub fight: bool,
    /// Given up when the player got stuck, or found no way, this often.
    pub failures: u32,
    /// Given up after this time.
    pub timeout: Duration,
    /// If the point itself cannot be reached, a place this close to it will do.
    pub close_enough: f32,
}

impl Default for GoOptions {
    // CampaignStory.au3: CampaignStoryGoTo, CAMPAIGN_STORY_WALK_FAILURES, CAMPAIGN_STORY_WALK_TIMEOUT_MS
    fn default() -> Self {
        Self {
            fight: true,
            failures: 6,
            timeout: Duration::from_secs(20 * 60),
            close_enough: CLOSE_ENOUGH,
        }
    }
}

/// Walks on one map: knows its ground, the places where the player got stuck, the foes that cannot be killed, and how often
/// the party was wiped there. Another map, or the same one entered again, needs a new one.
#[derive(Debug)]
pub struct Walker {
    ground: WalkMap,
    mark: WalkableMark,
    map: MapState,
    /// Foes that a fight did not kill in time. They start no more fights.
    given_up: HashSet<AgentId>,
    /// How to fight on this map.
    fights: FightOptions,
    wipes: u32,
    /// Nobody was seen alive since the last wipe.
    is_wiped: bool,
    /// Where the player was last.
    last_seen: Position,
}

// AutoSweep.au3: the AUTO_SWEEP constants with the same meaning
const FIGHT: FightOptions = FightOptions {
    range: range::WIDE_PLAYER_AGGRO,
    timeout: Duration::from_secs(3 * 60),
    chase: true,
    call_target: true,
    flag_heroes: false,
    approach_first: false,
};
/// Foes this close on the player's plane are fought even if no way to them is known.
const CLOSE: f32 = 600.0;
/// This close to a waypoint is there.
const PRECISION: f32 = 150.0;
const MOST_WIPES: u32 = 5;
const REVIVE_LIMIT: Duration = Duration::from_secs(120);
/// Without getting on for this long, the player steps aside, and after so many times it is stuck.
const NO_MOVE_LIMIT: Duration = Duration::from_millis(1_500);
const SIDESTEPS: u32 = 4;
/// Squares that are blocked on each side of the place where the player got stuck.
const BLOCKED_WIDTH: i8 = 2;

const WALK_PAUSE: Duration = Duration::from_millis(100);
const LOOK_PAUSE: Duration = Duration::from_millis(300);

/// Squares around a point in which a place to walk to is looked for.
// Utils-Pathing.au3: PathingNearestWalkableCell
const NEAR: u32 = 6;
// CampaignStory.au3: CAMPAIGN_STORY_FIND_RANGE
const CLOSE_ENOUGH: f32 = 1_200.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Walked {
    Arrived,
    /// There are foes to fight, or the player is dead.
    Interrupted,
    Stuck,
}

impl Walker {
    /// Reads the ground of the current map, once it has loaded. Takes at least 1.5 seconds.
    pub fn start(session: &Session) -> Result<Self> {
        let (ground, mark) = WalkMap::read(session)?;
        Ok(Self {
            ground,
            mark,
            map: session.map()?,
            given_up: HashSet::new(),
            fights: FIGHT,
            wipes: 0,
            is_wiped: false,
            last_seen: Position::new(0.0, 0.0),
        })
    }

    pub fn ground(&self) -> &WalkMap {
        &self.ground
    }

    /// To open an exit or to unblock places.
    pub fn ground_mut(&mut self) -> &mut WalkMap {
        &mut self.ground
    }

    /// From now on, foes are fought like this. The original always chases them, and gives a fight up after 3 minutes.
    pub fn set_fight(&mut self, fights: FightOptions) {
        self.fights = fights;
    }

    /// How often the party was wiped on this map.
    pub fn wipes(&self) -> u32 {
        self.wipes
    }

    /// The player was not seen alive any more since the party was wiped. Missions lead to the same town when they are done and
    /// when they are lost: this tells which it was.
    // CampaignStory.au3: $campaign_story_wipes
    pub fn was_wiped(&self) -> bool {
        self.is_wiped
    }

    /// Goes to a point and kills the foes that come close on the way. Where the player gets stuck, it looks for another way.
    ///
    /// The end of the way is the place nearest to the point. That can be off by a square, and by more if the point lies in a
    /// wall or near an exit. If nothing leads there, a place up to 1200 away from it counts too.
    ///
    /// A dead player waits for the heroes, and a wiped party for being revived at a shrine. Fails with [`Error::PartyWiped`]
    /// if that takes longer than two minutes, or at the sixth wipe on this map. Fails too if there is no way.
    // CampaignStory.au3: CampaignStoryGoTo
    pub fn go_to(&mut self, session: &Session, to: Position, options: &GoOptions) -> Result<Ended> {
        finish((|| {
            let watch = self.on_map(session)?;
            self.go(&watch, to, options)
        })())
    }

    /// Ends with [`Halt::MapChanged`] if the player is not on the map of this walker any more.
    pub(crate) fn on_map<'a>(&self, session: &'a Session<'a>) -> watch::Result<Watch<'a>> {
        let watch = Watch::start(session)?;
        let map = watch.read(|| session.map())?;
        if (map.id, map.instance) == (self.map.id, self.map.instance) {
            Ok(watch)
        } else {
            Err(Halt::MapChanged)
        }
    }

    pub(crate) fn go(
        &mut self,
        watch: &Watch,
        to: Position,
        options: &GoOptions,
    ) -> watch::Result<Ended> {
        let session = watch.session;
        let start = session.now();
        let mut around = Around::new(session);
        let mut failures = 0;
        while session.now().saturating_sub(start) < options.timeout {
            self.wait_while_dead(watch)?;
            let me = watch.me()?;
            self.last_seen = me.position;
            let search = self.search_from(&me);
            if options.fight && self.fight(watch, search.as_ref())? {
                continue;
            }
            let walked = match &search {
                Some(search) => self.walk(watch, search, to, options)?,
                None => {
                    step_off(watch, me.position, &mut around)?;
                    Walked::Stuck
                }
            };
            match walked {
                Walked::Arrived => return Ok(Ended::Done),
                Walked::Interrupted => {}
                Walked::Stuck => failures += 1,
            }
            if failures >= options.failures {
                return Err(Error::Failed(format!("found no way to {}, {}", to.x, to.y)).into());
            }
        }
        session.warn(format!(
            "Gave up the way to {}, {}: the time is over",
            to.x, to.y
        ));
        Ok(Ended::TimeLimit)
    }

    /// One try to walk to a point, which ends at the first foe.
    fn walk_once(
        &mut self,
        watch: &Watch,
        to: Position,
        around: &mut Around,
    ) -> watch::Result<Walked> {
        let me = watch.me()?;
        match self.search_from(&me) {
            Some(search) => self.walk(watch, &search, to, &GoOptions::default()),
            None => {
                step_off(watch, me.position, around)?;
                Ok(Walked::Stuck)
            }
        }
    }

    /// `None` if there is no ground near the player.
    fn search_from(&self, me: &gw_core::Agent) -> Option<Search> {
        let from = self
            .ground
            .nearest_walkable(me.position, Some(me.plane), NEAR)?;
        Some(self.ground.search_from(from))
    }

    /// One walk from the start of the search to a point.
    // CampaignStory.au3: CampaignStoryWalk
    fn walk(
        &mut self,
        watch: &Watch,
        search: &Search,
        to: Position,
        options: &GoOptions,
    ) -> watch::Result<Walked> {
        let fight = options.fight;
        // Places near an exit are not walked to, so the nearest one can be further away
        let far = ((EXIT_RADIUS as f32 + 200.0) / self.ground.square_size()).ceil() as u32;
        let nearest = |radius| self.ground.nearest_walkable(to, None, radius);
        let target = nearest(NEAR).or_else(|| nearest(far));
        let mut target = target.filter(|&cell| search.is_reached(cell));
        if target.is_none() {
            // Maybe one of the places where the player got stuck is in the way. The next search shows it
            let was_blocked = self.ground.unblock_all() > 0;
            if !was_blocked && self.has_ground_changed(watch)? {
                self.read_again(watch)?;
                return Ok(Walked::Stuck);
            }
            if !was_blocked {
                target = self
                    .ground
                    .nearest_reached(search, to, options.close_enough);
            }
        }
        let Some(target) = target else {
            // A door may be about to open
            self.wait_here(watch, Duration::from_secs(3))?;
            return Ok(Walked::Stuck);
        };
        let way = self.ground.way_to(search, target);
        for waypoint in way {
            match self.walk_leg(watch, search, waypoint, fight)? {
                Walked::Arrived => {}
                walked => return Ok(walked),
            }
        }
        Ok(Walked::Arrived)
    }

    fn has_ground_changed(&self, watch: &Watch) -> watch::Result<bool> {
        watch.check_map()?;
        match watch.session.walkable_mark() {
            Ok(mark) => Ok(mark != self.mark),
            Err(error) if error.is_passing() => Ok(true),
            Err(error) => Err(error.into()),
        }
    }

    fn read_again(&mut self, watch: &Watch) -> watch::Result<()> {
        let session = watch.session;
        session.info("The walkable ground of the map has changed, reading it again");
        let read = WalkMap::read(session);
        // Another map would be the reason why it cannot be read, and its ground is of no use here
        watch.check_map()?;
        (self.ground, self.mark) = read?;
        self.given_up.clear();
        Ok(())
    }

    /// Walks to a waypoint in a straight line.
    // AutoSweep.au3: AutoSweepWalkPath, CampaignStory.au3: CampaignStoryRunPath
    fn walk_leg(
        &mut self,
        watch: &Watch,
        search: &Search,
        waypoint: Waypoint,
        fight: bool,
    ) -> watch::Result<Walked> {
        let session = watch.session;
        let to = waypoint.position;
        let mut me = watch.me()?;
        let start = session.now();
        // The original has no limit without fights
        let limit = fight.then(|| {
            Duration::from_secs(5) + Duration::from_millis(8).mul_f32(me.position.distance_to(to))
        });
        let mut looked_at = start;
        let mut moved_at = start;
        let mut last = me.position;
        let mut sidesteps = 0;
        watch.send(Command::Move(to))?;
        while me.position.distance_to(to) > PRECISION {
            if me.is_dead() {
                return Ok(Walked::Interrupted);
            }
            session.sleep(WALK_PAUSE)?;
            me = watch.me()?;
            self.last_seen = me.position;
            let now = session.now();
            if fight && now.saturating_sub(looked_at) >= LOOK_PAUSE {
                looked_at = now;
                if self.has_foes(&watch.look()?, Some(search)) {
                    return Ok(Walked::Interrupted);
                }
            }
            let is_late = limit.is_some_and(|limit| now.saturating_sub(start) > limit);
            if me.position.distance_to(last) > 50.0 {
                last = me.position;
                moved_at = now;
            } else if now.saturating_sub(moved_at) > NO_MOVE_LIMIT {
                sidesteps += 1;
                if sidesteps <= SIDESTEPS && !is_late {
                    // To open ground nearby first, then to the waypoint again
                    watch.send(Command::Move(self.beside(session, &me)))?;
                    session.sleep(Duration::from_millis(700))?;
                    watch.send(Command::Move(to))?;
                    moved_at = session.now();
                }
            }
            if is_late || sidesteps > SIDESTEPS {
                self.block_ahead(session, me.position, waypoint);
                return Ok(Walked::Stuck);
            }
        }
        Ok(Walked::Arrived)
    }

    /// A place 300 to 700 away, not at a wall if there is another. Somewhere 400 away if the ground is not known there.
    // AutoSweep.au3: AutoSweepSidestep
    fn beside(&self, session: &Session, me: &gw_core::Agent) -> Position {
        let ground = &self.ground;
        let start = ground.nearest_walkable(me.position, Some(me.plane), 2);
        let mut places = start.map_or_else(Vec::new, |start| ground.cells_within(start, 6, 700.0));
        places.retain(|&cell| ground.center(cell).distance_to(me.position) >= 300.0);
        if places.iter().any(|&cell| !ground.is_at_wall(cell)) {
            places.retain(|&cell| !ground.is_at_wall(cell));
        }
        let random = session.random();
        match places.get((random * places.len() as f32) as usize) {
            Some(&cell) => ground.center(cell),
            None => me.position.towards(random * std::f32::consts::TAU, 400.0),
        }
    }

    /// The player ran into something that the ground does not show. Blocks a stretch across its way, one and two squares
    /// ahead, so that the next way does not lead along it square by square.
    // AutoSweep.au3: AutoSweepBlockAhead
    fn block_ahead(&mut self, session: &Session, at: Position, to: Waypoint) {
        session.info(format!(
            "Stuck at {:.0}, {:.0}, looking for another way",
            at.x, at.y
        ));
        let distance = at.distance_to(to.position);
        if distance < 1.0 {
            return;
        }
        let (x, y) = (
            (to.position.x - at.x) / distance,
            (to.position.y - at.y) / distance,
        );
        let own = self.ground.cell_at(at, to.plane);
        let size = self.ground.square_size();
        for squares in [1.0, 2.0] {
            let ahead = distance.min(squares * size);
            for side in -BLOCKED_WIDTH..=BLOCKED_WIDTH {
                let side = f32::from(side) * size;
                let place = Position::new(at.x + x * ahead - y * side, at.y + y * ahead + x * side);
                let cell = self.ground.cell_at(place, to.plane);
                if let Some(cell) = cell.filter(|_| cell != own) {
                    self.ground.block(cell);
                }
            }
        }
    }

    /// Whether there are foes worth a fight: not given up, and where the player can walk to.
    // AutoSweep.au3: AutoSweepFoesInFightRange and AutoSweepFightFilter
    fn has_foes(&self, view: &View, search: Option<&Search>) -> bool {
        // No fights in towns and outposts
        if self.map.instance != Instance::Explorable {
            return false;
        }
        let me = &view.me;
        foes_around(&view.agents, me, self.fights.range, None).any(|foe| {
            if self.given_up.contains(&foe.id) {
                return false;
            }
            let is_close = foe.plane == me.plane && foe.distance_to(me) < CLOSE;
            is_close
                || search.is_some_and(|search| {
                    let cell = self
                        .ground
                        .nearest_walkable(foe.position, Some(foe.plane), 3);
                    cell.is_some_and(|cell| search.is_reached(cell))
                })
        })
    }

    /// Fights until no foe is left that can be reached. False if there was none.
    // AutoSweep.au3: AutoSweepFight and AutoSweepFightOver
    fn fight(&mut self, watch: &Watch, search: Option<&Search>) -> watch::Result<bool> {
        if !self.has_foes(&watch.look()?, search) {
            return Ok(false);
        }
        let fights = self.fights;
        let is_over = |view: &View| !self.has_foes(view, search);
        let fought = Fighter::new(watch, &fights).until(&is_over).kill_foes(None);
        match fought {
            Ok(Ended::TimeLimit) => {
                let view = watch.look()?;
                for foe in foes_around(&view.agents, &view.me, self.fights.range, None) {
                    watch.session.info(format!(
                        "Giving up foe {} (model {}): could not kill it",
                        foe.id, foe.model.0
                    ));
                    self.given_up.insert(foe.id);
                }
            }
            Ok(_) => {}
            // Is counted while waiting to be revived
            Err(Halt::Error(Error::PartyWiped)) => self.is_wiped = true,
            Err(halt) => return Err(halt),
        }
        Ok(true)
    }

    /// Heroes can revive the player. After a wipe, the party comes back at a shrine.
    // AutoSweep.au3: AutoSweepWaitWhileDead
    pub(crate) fn wait_while_dead(&mut self, watch: &Watch) -> watch::Result<()> {
        let session = watch.session;
        let mut view = watch.look()?;
        if !view.me.is_dead() {
            self.is_wiped = false;
            return Ok(());
        }
        session.warn("The player is dead, waiting to be revived");
        let start = session.now();
        let mut is_counted = false;
        while view.me.is_dead() {
            if !is_counted && watch.read(|| is_wiped(session, &view))? {
                is_counted = true;
                self.is_wiped = true;
                self.wipes += 1;
                session.warn(format!("The party was wiped, count {}", self.wipes));
            }
            if self.wipes > MOST_WIPES || session.now().saturating_sub(start) >= REVIVE_LIMIT {
                return Err(Error::PartyWiped.into());
            }
            session.sleep(Duration::from_millis(500))?;
            view = watch.look()?;
        }
        self.is_wiped = false;
        session.sleep_about(Duration::from_millis(1_500))?;
        Ok(())
    }
}

/// The player is somewhere without ground, so any other place is better.
// CampaignStory.au3: CampaignStoryWalk, TryToGetUnstuck with 6000
fn step_off(watch: &Watch, at: Position, around: &mut Around) -> watch::Result<()> {
    match get_unstuck(watch, at, around, Duration::from_secs(6)) {
        // Is counted while waiting to be revived
        Ok(_) | Err(Halt::Error(Error::PartyWiped)) => Ok(()),
        Err(halt) => Err(halt),
    }
}
