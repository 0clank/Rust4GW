//! Going to far points around walls and over bridges, with or without fighting on the way.

mod course;
mod defend;
mod fire;
mod journey;
mod mission;
mod objects;
mod special;
mod stay;
mod sweep;
mod ways;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

pub use defend::{Defend, Guard};
pub use journey::Journey;
pub use mission::{MissionFoe, MissionGoal, MissionOpener};
pub use special::{GolemBomb, KegBoss};
pub use stay::{Follow, Hold};
pub use sweep::Sweep;
use sweep::Swept;

use gw_core::{
    Agent, AgentId, AgentKind, Command, Error, Instance, MapState, ModelId, Position, Result,
    Session, WalkableMark, range,
};

use crate::Ended;
use crate::combat::{FightOptions, Fighter};
use crate::loot::{CHEST_RANGE, Looter, Place, item_of};
use crate::pathing::{CellId, EXIT_RADIUS, Search, WalkMap, Waypoint};
use crate::stuck::get_unstuck;
use crate::survival::is_wiped;
use crate::tactics::{Memory, RuleBook};
use crate::talk::REACHED;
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
    /// If only a closed door is in the way, the player waits there for it to open, at most so long without a fight.
    pub at_door: Duration,
}

impl Default for GoOptions {
    // CampaignStory.au3: CampaignStoryGoTo, CAMPAIGN_STORY_WALK_FAILURES, CAMPAIGN_STORY_WALK_TIMEOUT_MS
    fn default() -> Self {
        Self {
            fight: true,
            failures: 6,
            timeout: Duration::from_secs(20 * 60),
            close_enough: CLOSE_ENOUGH,
            at_door: AT_DOOR,
        }
    }
}

/// Which item to pick up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ItemFilter {
    /// Only this kind.
    pub model: Option<ModelId>,
    /// The nearest one to this point, and none far away from it. `None`: the nearest one to the player.
    pub at: Option<Position>,
}

impl ItemFilter {
    pub fn of(model: ModelId) -> Self {
        Self {
            model: Some(model),
            at: None,
        }
    }
}

impl fmt::Display for ItemFilter {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self.model {
            Some(model) => write!(f, "an item of model {}", model.0)?,
            None => f.write_str("an item")?,
        }
        match self.at {
            Some(at) => write!(f, " near {}, {}", at.x, at.y),
            None => Ok(()),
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
    /// Foes to which no way led, and where they were. They are not gone to, but fought when they are near.
    given_up: HashMap<AgentId, Position>,
    /// Foes that a fight did not kill in time, and where they were. They start no more fights.
    unkilled: HashMap<AgentId, Position>,
    /// How often in a row a fight went on although its time was over.
    overtimes: u32,
    /// How often the player went to a foe and did not get to it.
    stuck_on: HashMap<AgentId, u32>,
    /// Where the player got stuck since the last [`Walker::unblock_all`].
    stuck_places: Vec<Position>,
    /// How often the player went nearer to a foe that it did not get at.
    went_near: HashMap<AgentId, usize>,
    /// Those who come along and lose health, see [`FightOptions::lead_out`].
    fires: fire::Fires,
    ways: ways::Ways,
    /// The dead of the party that nobody revived in time.
    left_dead: HashSet<AgentId>,
    /// What the fights remember, such as which spirits the player has made.
    memory: Memory,
    /// How to fight on this map.
    fights: FightOptions,
    wipes: u32,
    /// See [`Walker::fought`].
    fought: u32,
    /// Nobody was seen alive since the last wipe.
    is_wiped: bool,
    /// Where the player was last.
    last_seen: Position,
    looter: Option<Looter>,
    /// Where recordings of this map show foes in hard mode.
    known_foes: Vec<Position>,
    goes_around_foes: bool,
    /// See [`Walker::be_careful`].
    is_careful: bool,
    /// When the last fight ended.
    fought_at: Option<Duration>,
    /// Where the player came from, the last place at the end, and whether it has drawn the foes of this fight back there. None came
    /// if it `drew_nobody`: they fight somebody else.
    came_by: VecDeque<Waypoint>,
    has_pulled: bool,
    drew_nobody: bool,
    /// What was seen of the map while it is searched.
    swept: Swept,
    /// Where the last walk got stuck, and the waypoint it was going to.
    stuck_at: Option<(Position, Waypoint)>,
}

/// What ends a walk before its end.
#[derive(Clone, Copy, Default)]
struct Stops {
    /// Foes to fight, and while the map is searched for foes, those to go to.
    foes: bool,
    /// Chests to open.
    chests: bool,
    /// The walk is over once everything was seen that is looked for, see [`Walker::has_seen_goal`].
    seen: bool,
    /// The walk leads to this foe, and is over once it is dead or gone. Others do not end it.
    hunted: Option<AgentId>,
    /// Whoever has to live is too far behind.
    waits: bool,
    /// The walk leads to whoever has to live, who stood here. It is over once that one has set out and is close.
    follows: Option<Position>,
    /// Coming close to an exit. For walks on ground to which no way is known: the game finds one by itself, also past an exit.
    exits: bool,
    /// The walk is over once a foe has noticed somebody of the party.
    noticed: bool,
}

// AutoSweep.au3: the AUTO_SWEEP constants with the same meaning
const FIGHT: FightOptions = FightOptions {
    range: range::WIDE_PLAYER_AGGRO,
    timeout: Duration::from_secs(3 * 60),
    chase: true,
    call_target: true,
    flag_heroes: false,
    approach_first: false,
    lead_out: false,
    first: Vec::new(),
    rules: None,
};
/// Foes this close on the player's plane are fought even if no way to them is known.
const CLOSE: f32 = 600.0;
/// A foe that was given up and is further than this from where it was then can be reached now, or is another one.
const MOVED_ON: f32 = 1_500.0;
/// After so many tries to get to a foe, it is left alone wherever it goes.
const MOST_TRIES: u32 = 9;
/// So near the player goes to a foe that it does not get at, the first time and the second time.
const NEAR_FOE: [f32; 2] = [600.0, 300.0];
/// So many ways are tried for that.
const WAYS_TO_FOE: u32 = 3;
/// Somebody who has to live fights for so long out of reach of the player, who has no foe in reach either, before the player goes there.
const FIGHTS_ALONE: Duration = Duration::from_secs(1);
/// This close to a waypoint is there.
const PRECISION: f32 = 150.0;
/// Whoever is so close to a point stands on it.
const EXACT: f32 = 20.0;
/// Longest way to an item, for each unit in a straight line, and [`CLOSE`] more.
const ITEM_WALK: f32 = 2.0;
/// Longest way to a chest, for each unit in a straight line.
// AutoSweep.au3: AUTO_SWEEP_CHEST_WALK
const CHEST_WALK: f32 = 1.5;
/// An item this close is picked up without going there first.
// CampaignStory.au3: CampaignStoryLoot
const ITEM_REACH: f32 = 400.0;
/// So long the player asks for an item, and at least so long that it gets there from [`ITEM_REACH`].
const ASKS_FOR: Duration = Duration::from_secs(8);
const ASKS_AT_LEAST: Duration = Duration::from_secs(3);
/// So often a fight goes on after its time is over, if the foes still fight. Only in a hunt: on the way to a point, foes that
/// cannot be killed are none of its business.
const MOST_OVERTIMES: u32 = 3;
const MOST_WIPES: u32 = 5;
const REVIVE_LIMIT: Duration = Duration::from_secs(120);
/// If the game sends a lost party home by itself, it is there by then. An assumption.
const SENT_HOME_AFTER: Duration = Duration::from_secs(10);
/// How long a careful party rests after a fight, see [`Walker::be_careful`]: for the energy of the henchmen, which cannot be read, at least
/// so long, and longer for what can be read. Simulated spellcasters of level 8 won 16 of 65 attempts at Zen Daijun without a rest, 21 of 54
/// with 20 seconds and 12 of 32 with 40.
const SHORTEST_REST: Duration = Duration::from_secs(20);
const LONGEST_REST: Duration = Duration::from_secs(40);
/// So far a careful party goes back from where foes have noticed it, and so long it waits for them there.
const PULLS_BACK: f32 = 1_000.0;
const WAITS_FOR_PULLED: Duration = Duration::from_secs(6);
const WAY_SPACING: f32 = 200.0;
const WAY_LENGTH: usize = 30;
const LOOK_WHILE_RESTING: Duration = Duration::from_millis(500);
const HEALTH_AFTER_REST: f32 = 0.9;
const ENERGY_AFTER_REST: f32 = 0.8;
/// The legs of a known way are open ground, so the player only gets nearer to their ends. If it is this much further away than at the
/// start, the game goes around to another place, such as the ground below a bridge. Nobody walks that far between two looks: then a
/// portal has taken the player there, or the user.
const LED_AWAY: f32 = 1_000.0;
/// Without getting on for this long, the player steps aside, and after so many times it is stuck.
const NO_MOVE_LIMIT: Duration = Duration::from_millis(1_500);
const SIDESTEPS: u32 = 4;
/// Squares that are blocked on each side of the place where the player got stuck.
const BLOCKED_WIDTH: i8 = 2;
/// A passage is closed if the player got stuck there so often, always this near to the same place.
const TRIES_TO_PASS: usize = 3;
const SAME_PLACE: f32 = 500.0;

/// So long the connection may hang before the player counts as stuck, looked at so often.
const HANG_LIMIT: Duration = Duration::from_secs(120);
const HANG_PAUSE: Duration = Duration::from_millis(500);

const WALK_PAUSE: Duration = Duration::from_millis(100);
const LOOK_PAUSE: Duration = Duration::from_millis(300);

/// Squares around a point in which a place to walk to is looked for.
// Utils-Pathing.au3: PathingNearestWalkableCell
const NEAR: u32 = 6;
// CampaignStory.au3: CAMPAIGN_STORY_FIND_RANGE
const CLOSE_ENOUGH: f32 = 1_200.0;
/// The doors of a mission open once somebody has said something, or once enough foes are dead. In recordings, the first one of
/// Vizunah Square opened 94 seconds after the beginning, and the next one 22 seconds after the last foe before it had died.
const AT_DOOR: Duration = Duration::from_secs(5 * 60);
const DOOR_PAUSE: Duration = Duration::from_secs(1);
/// Foes notice a party in earshot, which is 1,012, and some walk about.
const NEAR_KNOWN_FOES: f32 = 1_400.0;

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
        let (mut ground, mark) = WalkMap::read(session)?;
        let map = session.map()?;
        ground.close_exits_of(map.id);
        Ok(Self {
            ground,
            mark,
            map,
            given_up: HashMap::new(),
            unkilled: HashMap::new(),
            overtimes: 0,
            stuck_on: HashMap::new(),
            stuck_places: Vec::new(),
            went_near: HashMap::new(),
            fires: fire::Fires::default(),
            ways: ways::Ways::default(),
            left_dead: HashSet::new(),
            memory: Memory::default(),
            fights: FIGHT,
            wipes: 0,
            is_wiped: false,
            last_seen: Position::new(0.0, 0.0),
            looter: None,
            known_foes: Vec::new(),
            goes_around_foes: false,
            is_careful: false,
            fought_at: None,
            fought: 0,
            came_by: VecDeque::new(),
            has_pulled: false,
            drew_nobody: false,
            swept: Swept::default(),
            stuck_at: None,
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
    /// Gives the options that counted before.
    pub fn set_fight(&mut self, fights: FightOptions) -> FightOptions {
        std::mem::replace(&mut self.fights, fights)
    }

    /// From now on, the skills of the player are used by these rules.
    pub fn set_rules(&mut self, rules: Option<Arc<RuleBook>>) {
        self.fights.rules = rules;
    }

    /// Where recordings of this map show foes in hard mode, one place for each foe. [`Walker::sweep`] goes there first, if these
    /// are most of the foes that the game counts.
    pub fn set_known_foes(&mut self, places: Vec<Position>) {
        self.known_foes = places;
    }

    /// From now on, ways go around the known foes if that is not much longer.
    pub fn go_around_known_foes(&mut self) {
        self.goes_around_foes = true;
        self.ground
            .keep_away_from(&self.known_foes, NEAR_KNOWN_FOES);
    }

    /// For a party that is weak for the place. It rests after each fight until it has its health and energy back, and no goal of a mission
    /// leaves foes beside the way alone, because they come into the fights for it.
    pub fn be_careful(&mut self) {
        self.is_careful = true;
    }

    /// From now on, items are picked up after each fight, and [`Walker::go_to`] opens the chests close to the way that it can
    /// walk to. Only where it fights.
    // CampaignStory.au3: CampaignStoryGoTo picks up items, but opens no chests. That is from AutoSweep.au3: AutoSweepRun
    pub fn set_looter(&mut self, looter: Looter) {
        self.looter = Some(looter);
    }

    pub fn looter(&mut self) -> Option<&mut Looter> {
        self.looter.as_mut()
    }

    /// Gives the looter back, for another map.
    pub fn take_looter(&mut self) -> Option<Looter> {
        self.looter.take()
    }

    /// How many fights there were on this map. A foe that the party only walked to, such as one that patrols, is none.
    pub fn fought(&self) -> u32 {
        self.fought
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
    /// If only a closed door is in the way, the player goes to it and waits for it to open, see [`GoOptions::at_door`]. It fights
    /// whoever comes meanwhile.
    ///
    /// A dead player waits for the heroes, and a wiped party for being revived at a shrine. Fails with [`Error::PartyWiped`]
    /// if that takes longer than two minutes, or at the sixth wipe on this map. Fails too if there is no way.
    // CampaignStory.au3: CampaignStoryGoTo
    pub fn go_to(&mut self, session: &Session, to: Position, options: &GoOptions) -> Result<Ended> {
        self.go_to_until(session, to, options, None)
    }

    /// The same, but it ends, as done, once `until` says yes. That is asked on the way, and during and after each skill.
    // AutoSweep.au3: $auto_sweep_goal and $auto_sweep_fight_goal
    pub fn go_to_until(
        &mut self,
        session: &Session,
        to: Position,
        options: &GoOptions,
        until: Option<&dyn Fn() -> bool>,
    ) -> Result<Ended> {
        finish((|| {
            let mut watch = self.on_map(session)?;
            watch.until = until;
            self.go(&watch, to, options)
        })())
    }

    /// Ends with [`Halt::MapChanged`] if the player is not on the map of this walker any more.
    pub(crate) fn on_map<'a>(&mut self, session: &'a Session<'a>) -> watch::Result<Watch<'a>> {
        let watch = Watch::start(session)?;
        let map = watch.read(|| session.map())?;
        if (map.id, map.instance) != (self.map.id, self.map.instance) {
            return Err(Halt::MapChanged);
        }
        if let Some(looter) = &mut self.looter {
            looter.enter(&watch)?;
        }
        Ok(watch)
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
        let mut at_door = None;
        while session.now().saturating_sub(start) < options.timeout {
            self.wait_while_dead(watch)?;
            watch.check_until()?;
            let me = watch.me()?;
            self.last_seen = me.position;
            self.look_at_doors(session)?;
            let search = self.search_out_from(&me);
            if options.fight && self.fight_and_rest(watch, search.as_ref())? {
                at_door = None;
                continue;
            }
            if let Some(search) = search.as_ref().filter(|_| options.fight)
                && self.open_chest(watch, search)?
            {
                continue;
            }
            if let Some(search) = &search
                && self.wait_at_door(watch, search, to, options, &mut at_door)?
            {
                continue;
            }
            let walked = match &search {
                Some(search) => self.walk(watch, search, to, options, options.fight)?,
                None => {
                    step_off(watch, me.position, &mut around, STEP_OFF_LIMIT)?;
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

    /// If only a closed door is in the way to a point, goes to that door and waits there a moment. `since` is when it began to wait.
    /// False if there is no such door, or if the time is over.
    fn wait_at_door(
        &mut self,
        watch: &Watch,
        search: &Search,
        to: Position,
        options: &GoOptions,
        since: &mut Option<Duration>,
    ) -> watch::Result<bool> {
        let target = self.ground.cell_to_go_to(search, to, NEAR);
        // Whoever is sent to the door itself only has to come near it
        let target = target.filter(|&cell| !self.ground.is_closed_door(cell));
        let door = target.and_then(|cell| self.ground.before_door(search, cell));
        let Some(door) = door else {
            return Ok(false);
        };
        let session = watch.session;
        let now = session.now();
        let is_first = since.is_none();
        if now.saturating_sub(*since.get_or_insert(now)) >= options.at_door {
            return Ok(false);
        }
        let at = self.ground.center(door);
        if is_first {
            session.info(format!(
                "A closed door at {:.0}, {:.0} is in the way to {:.0}, {:.0}, waiting for it to open",
                at.x, at.y, to.x, to.y
            ));
        }
        if self.has_ground_changed(watch)? {
            self.read_again(watch)?;
            return Ok(true);
        }
        let away = watch.me()?.position.distance_to(at);
        if away > self.ground.square_size() {
            let stops = Stops {
                foes: options.fight,
                ..Stops::default()
            };
            if self.walk_way(watch, search, door, stops)? == Walked::Interrupted {
                return Ok(true);
            }
        }
        session.sleep(DOOR_PAUSE)?;
        Ok(true)
    }

    /// One try to walk to a point, which ends at the first foe. Chests do not interrupt it.
    fn walk_once(
        &mut self,
        watch: &Watch,
        to: Position,
        around: &mut Around,
    ) -> watch::Result<Walked> {
        let me = watch.me()?;
        self.look_at_doors(watch.session)?;
        match self.search_out_from(&me) {
            Some(search) => self.walk(watch, &search, to, &GoOptions::default(), false),
            None => {
                step_off(watch, me.position, around, STEP_OFF_LIMIT)?;
                Ok(Walked::Stuck)
            }
        }
    }

    /// Learns which doors are closed. What could not be reached before can lie behind one that has opened.
    fn look_at_doors(&mut self, session: &Session) -> Result<()> {
        if self.ground.look_at_doors(session)? {
            self.forget_skipped();
        }
        Ok(())
    }

    /// `None` if there is no ground near the player.
    fn search_from(&self, me: &Agent) -> Option<Search> {
        let from = self
            .ground
            .nearest_walkable(me.position, Some(me.plane), NEAR)?;
        Some(self.ground.search_from(from))
    }

    /// The same for whoever sets out. A player who came in so close to an exit that no way leads from there gets one.
    fn search_out_from(&mut self, me: &Agent) -> Option<Search> {
        self.ground.open_way_out(me.position, Some(me.plane), NEAR);
        self.search_from(me)
    }

    /// One walk from the start of the search to a point. Ends at a chest if `for_chests` is set.
    // CampaignStory.au3: CampaignStoryWalk
    fn walk(
        &mut self,
        watch: &Watch,
        search: &Search,
        to: Position,
        options: &GoOptions,
        for_chests: bool,
    ) -> watch::Result<Walked> {
        // Places near an exit are not walked to, so the nearest one can be further away
        let far = ((EXIT_RADIUS as f32 + 200.0) / self.ground.square_size()).ceil() as u32;
        let nearest = |radius| self.ground.cell_to_go_to(search, to, radius);
        let target = nearest(NEAR).or_else(|| nearest(far));
        let mut target = target.filter(|&cell| search.is_reached(cell));
        if target.is_none() {
            // Maybe one of the places where the player got stuck is in the way. The next search shows it
            let was_blocked = self.unblock_all() > 0;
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
        let stops = Stops {
            foes: options.fight,
            chests: for_chests,
            ..Stops::default()
        };
        self.walk_way(watch, search, target, stops)
    }

    /// Walks to a reached cell. Where the player gets stuck, the ground ahead is blocked for the next search.
    fn walk_way(
        &mut self,
        watch: &Watch,
        search: &Search,
        target: CellId,
        stops: Stops,
    ) -> watch::Result<Walked> {
        let way = self.ground.way_to(search, target);
        let walked = self.walk_legs(watch, search, &way, stops)?;
        if walked == Walked::Stuck
            && let Some((at, to)) = self.stuck_at.take()
        {
            self.block_ahead(watch.session, at, to, target);
        }
        Ok(walked)
    }

    fn walk_legs(
        &mut self,
        watch: &Watch,
        search: &Search,
        way: &[Waypoint],
        stops: Stops,
    ) -> watch::Result<Walked> {
        // The way begins in the middle of a square, and not where the player stands
        let me = watch.me()?;
        let start = way
            .first()
            .filter(|first| !self.ground.is_open(me.position, me.plane, **first))
            .and_then(|_| {
                self.ground
                    .nearest_walkable(me.position, Some(me.plane), NEAR)
            })
            .map(|cell| Waypoint {
                position: self.ground.center(cell),
                plane: self.ground.plane(cell),
            });
        let way: Vec<Waypoint> = start.into_iter().chain(way.iter().copied()).collect();
        for (index, waypoint) in way.iter().enumerate() {
            let next = way.get(index + 1).copied();
            match self.walk_leg(watch, search, *waypoint, next, stops)? {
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
        self.ground.close_exits_of(self.map.id);
        if self.goes_around_foes {
            self.go_around_known_foes();
        }
        self.stuck_places.clear();
        self.forget_tour();
        self.forget_foes();
        Ok(())
    }

    /// Whether the player is close enough to a waypoint to go on to the next one.
    fn is_there(&self, me: &Agent, waypoint: Waypoint, next: Option<Waypoint>) -> bool {
        let far = me.position.distance_to(waypoint.position);
        let is_open = |next| self.ground.is_open(me.position, me.plane, next);
        far <= EXACT || (far <= PRECISION && next.is_none_or(is_open))
    }

    /// Walks to a waypoint in a straight line, and so close to it that the player gets on to the next one.
    // AutoSweep.au3: AutoSweepWalkPath, CampaignStory.au3: CampaignStoryRunPath
    fn walk_leg(
        &mut self,
        watch: &Watch,
        search: &Search,
        waypoint: Waypoint,
        next: Option<Waypoint>,
        stops: Stops,
    ) -> watch::Result<Walked> {
        let session = watch.session;
        let to = waypoint.position;
        let mut me = watch.me()?;
        let mut from = me.position;
        let mut start = session.now();
        // The original has no limit without fights
        let looks = stops.foes || stops.noticed || stops.hunted.is_some();
        let limit = looks.then(|| {
            Duration::from_secs(5) + Duration::from_millis(8).mul_f32(me.position.distance_to(to))
        });
        let mut looked_at = start;
        let mut moved_at = start;
        let mut last = me.position;
        let mut sidesteps = 0;
        // Whoever has just come in is close to one already
        let closest = stops.exits.then(|| self.way_to_exit(me.position));
        let closest = closest.flatten().map(|way| way.min(EXIT_RADIUS as f32));
        watch.send(Command::Move(to))?;
        while !self.is_there(&me, waypoint, next) {
            if me.is_dead() {
                return Ok(Walked::Interrupted);
            }
            session.sleep(WALK_PAUSE)?;
            let before = me.position;
            me = watch.me()?;
            if me.position.distance_to(before) > LED_AWAY {
                from = me.position;
            }
            self.last_seen = me.position;
            self.mark_seen(&me);
            self.mark_way(&me);
            let now = session.now();
            if looks && now.saturating_sub(looked_at) >= LOOK_PAUSE {
                looked_at = now;
                watch.check_until()?;
                let view = watch.look()?;
                self.remember_foes(&view);
                // The way to them counts from here and not from where this walk began, which can be far away
                let here = self
                    .sees_goals(&view, stops)
                    .then(|| self.search_from(&me))
                    .flatten();
                let search = here.as_ref().unwrap_or(search);
                if (stops.foes && self.has_foes(&view, Some(search)))
                    || !stops.noticed && self.is_hunt_due(&view, search, stops)
                    || (stops.waits && self.is_guarded_behind(&view))
                    || stops.follows.is_some_and(|it| self.comes_along(&view, it))
                    || stops.noticed && self.is_noticed(&view)
                {
                    return Ok(Walked::Interrupted);
                }
                if stops.chests && self.find_chest(watch, search, &view)?.is_some() {
                    return Ok(Walked::Interrupted);
                }
                if self.gets_ready(watch, &view)? {
                    watch.send(Command::Move(to))?;
                    moved_at = session.now();
                    continue;
                }
            }
            if stops.seen && self.has_seen_goal() {
                return Ok(Walked::Interrupted);
            }
            let exit = self.way_to_exit(me.position).zip(closest);
            if exit.is_some_and(|(way, closest)| way < closest) {
                watch.send(Command::Move(me.position))?;
                return Ok(Walked::Stuck);
            }
            let is_led_away = me.position.distance_to(to) > from.distance_to(to) + LED_AWAY;
            if is_led_away && !stops.exits {
                // What is in the way is where it set out, and not where the game has led it
                self.stuck_at = Some((from, waypoint));
                return Ok(Walked::Stuck);
            }
            let is_late = limit.is_some_and(|limit| now.saturating_sub(start) > limit);
            if me.position.distance_to(last) > 50.0 {
                last = me.position;
                moved_at = now;
            } else if now.saturating_sub(moved_at) > NO_MOVE_LIMIT
                && self.wait_while_hanging(watch)?
            {
                watch.send(Command::Move(to))?;
                (start, moved_at) = (session.now(), session.now());
                continue;
            } else if now.saturating_sub(moved_at) > NO_MOVE_LIMIT
                && me.position.distance_to(to) <= PRECISION
            {
                // It gets no closer
                break;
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
                self.stuck_at = Some((me.position, waypoint));
                return Ok(Walked::Stuck);
            }
        }
        Ok(Walked::Arrived)
    }

    /// Whether there are foes or chests in sight for which the player may leave its way.
    fn sees_goals(&self, view: &View, stops: Stops) -> bool {
        let sees_chest = || {
            let looter = self.looter.as_ref().filter(|looter| looter.chests);
            looter.is_some_and(|it| view.agents.iter().any(|agent| it.is_new_chest(agent)))
        };
        stops.hunted.is_none() && self.sees_prey(view) || stops.chests && sees_chest()
    }

    /// When the connection hangs, nobody gets on, although others still have a speed. Then nothing is in the way of the player,
    /// and the only thing to do is to wait. False if that is not so.
    fn wait_while_hanging(&mut self, watch: &Watch) -> watch::Result<bool> {
        let session = watch.session;
        let start = session.now();
        let mut before = watch.look()?;
        let mut has_waited = false;
        while session.now().saturating_sub(start) < HANG_LIMIT {
            let me = before.me.id;
            let mut others = before.agents.iter();
            if !others.any(|agent| agent.id != me && agent.is_moving()) {
                break;
            }
            session.sleep(HANG_PAUSE)?;
            let now = watch.look()?;
            let is_still = |agent: &Agent| {
                let then = before.agents.iter().find(|then| then.id == agent.id);
                then.is_none_or(|then| then.position == agent.position)
            };
            if !now.agents.iter().all(is_still) {
                break;
            }
            if !has_waited {
                session.warn("Nobody moves any more, waiting for the connection");
            }
            has_waited = true;
            before = now;
        }
        if has_waited {
            self.note_time(session);
        }
        Ok(has_waited)
    }

    /// A place 300 to 700 away, not at a wall if there is another. Somewhere 400 away if the ground is not known there.
    // AutoSweep.au3: AutoSweepSidestep
    fn beside(&self, session: &Session, me: &Agent) -> Position {
        let ground = &self.ground;
        let start = ground.nearest_walkable(me.position, Some(me.plane), 2);
        let mut places = start.map_or_else(Vec::new, |start| ground.cells_within(start, 6, 700.0));
        places.retain(|&cell| {
            let center = ground.center(cell);
            let is_doubtful = ground.is_doubtful(center, ground.plane(cell));
            center.distance_to(me.position) >= 300.0 && !is_doubtful
        });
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
    ///
    /// In a narrow passage that would close off all that lies behind it. There it only blocks what is straight ahead, or nothing
    /// if that closes it too, and only believes in the third time that nobody gets through.
    // AutoSweep.au3: AutoSweepBlockAhead
    fn block_ahead(&mut self, session: &Session, at: Position, to: Waypoint, target: CellId) {
        session.info(format!(
            "Stuck at {:.0}, {:.0}, looking for another way",
            at.x, at.y
        ));
        let before = self.stuck_places.iter();
        let times = before.filter(|place| place.distance_to(at) <= SAME_PLACE);
        let is_closed = times.count() + 1 >= TRIES_TO_PASS;
        self.stuck_places.push(at);
        for width in [BLOCKED_WIDTH, 0] {
            let cells = self.cells_ahead(at, to, width);
            for &cell in &cells {
                self.ground.block(cell);
            }
            let from = self.ground.nearest_walkable(at, Some(to.plane), NEAR);
            let leads_to_target = |from| self.ground.search_from(from).is_reached(target);
            if is_closed || from.is_some_and(leads_to_target) {
                return;
            }
            for cell in cells {
                self.ground.unblock(cell);
            }
        }
    }

    /// The cells across a way, one and two squares ahead, that are open. `width` is that to each side.
    fn cells_ahead(&self, at: Position, to: Waypoint, width: i8) -> Vec<CellId> {
        let distance = at.distance_to(to.position);
        if distance < 1.0 {
            return Vec::new();
        }
        let (x, y) = (
            (to.position.x - at.x) / distance,
            (to.position.y - at.y) / distance,
        );
        let own = self.ground.cell_at(at, to.plane);
        let size = self.ground.square_size();
        let places = [1.0, 2.0].into_iter().flat_map(|squares| {
            let ahead = distance.min(squares * size);
            (-width..=width).map(move |side| {
                let side = f32::from(side) * size;
                Position::new(at.x + x * ahead - y * side, at.y + y * ahead + x * side)
            })
        });
        let cells = places.filter_map(|place| self.ground.cell_at(place, to.plane));
        cells
            .filter(|&cell| Some(cell) != own && self.ground.is_walkable(cell))
            .collect()
    }

    /// Everywhere where the player got stuck it may try again. Returns how many cells were blocked.
    fn unblock_all(&mut self) -> usize {
        self.stuck_places.clear();
        self.ground.unblock_all()
    }

    fn revive_fallen(
        &mut self,
        watch: &Watch,
        view: &View,
        search: Option<&Search>,
    ) -> watch::Result<bool> {
        if self.map.instance != Instance::Explorable {
            return Ok(false);
        }
        let memory = std::mem::take(&mut self.memory);
        let is_over = |view: &View| !self.has_foes(view, search);
        let mut fighter = Fighter::new(watch, &self.fights).until(&is_over);
        fighter.left_dead = self.left_dead.clone();
        fighter.memory = memory;
        let has_tried = fighter.revive_fallen(view, None);
        let (left_dead, memory) = (fighter.left_dead, fighter.memory);
        self.left_dead = left_dead;
        self.memory = memory;
        has_tried
    }

    /// Brings the spirits along, so that they are there for the next fight and need not be made again, and uses what is good to have on
    /// before it.
    fn gets_ready(&mut self, watch: &Watch, view: &View) -> watch::Result<bool> {
        let mut fighter = Fighter::new(watch, &self.fights);
        fighter.memory = std::mem::take(&mut self.memory);
        let has_used = match fighter.bring_spirits(view) {
            Ok(false) => fighter.get_ready(view),
            other => other,
        };
        self.memory = fighter.memory;
        has_used
    }

    fn forget_foes(&mut self) {
        self.given_up.clear();
        self.unkilled.clear();
        self.stuck_on.clear();
        self.went_near.clear();
    }

    /// Whether the player does not go to a foe any more.
    fn is_given_up(&self, foe: &Agent) -> bool {
        self.given_up.contains_key(&foe.id) || self.unkilled.contains_key(&foe.id)
    }

    /// The game gives the number of a foe that is dead or far away to another one. That one was not given up.
    ///
    /// In a recording of Jaya Bluffs, the last foe of the map had the number of one that was given up and then killed. The bot saw
    /// it three times and left it alone for 5 minutes.
    fn forget_numbers_of_others(&mut self, view: &View) {
        for agent in &view.agents {
            if agent.is_dead() || agent.has_no_health() {
                self.stuck_on.remove(&agent.id);
                self.went_near.remove(&agent.id);
                self.given_up.remove(&agent.id);
                self.unkilled.remove(&agent.id);
                continue;
            }
            let tries = self.stuck_on.get(&agent.id).copied().unwrap_or(0);
            let given_up = self.given_up.get(&agent.id);
            let has_moved = given_up.is_some_and(|at| at.distance_to(agent.position) > MOVED_ON);
            if has_moved && tries < MOST_TRIES {
                self.given_up.remove(&agent.id);
            }
        }
    }

    /// Whether there are foes worth a fight: not given up, and where the player can walk to. Whoever a mission is about can also be
    /// somewhere else, such as a dragon that flies beside the way.
    // AutoSweep.au3: AutoSweepFoesInFightRange and AutoSweepFightFilter
    fn has_foes(&self, view: &View, search: Option<&Search>) -> bool {
        // No fights in towns and outposts
        if self.map.instance != Instance::Explorable {
            return false;
        }
        let me = &view.me;
        foes_around(&view.agents, me, self.fights.range, None).any(|foe| {
            if self.unkilled.contains_key(&foe.id) || self.passes(foe, me) {
                return false;
            }
            if self.wants(foe) {
                return true;
            }
            if !foe.is_fighting() && self.is_behind_wall(me, foe) {
                return false;
            }
            let is_close = foe.plane == me.plane && foe.distance_to(me) < CLOSE;
            is_close || search.is_some_and(|search| self.cell_near(search, foe).is_some())
        })
    }

    /// The same, and a careful party then rests until it can fight the next foes. Also true while it does.
    fn fight_and_rest(&mut self, watch: &Watch, search: Option<&Search>) -> watch::Result<bool> {
        if self.fight(watch, search)? {
            self.fought_at = Some(watch.session.now());
            return Ok(true);
        }
        let rested = match self.fought_at {
            Some(since) if self.is_careful => watch.session.now().saturating_sub(since),
            _ => return Ok(false),
        };
        // Others of the party still fight, further away than the player looks for foes
        if let Some(foe) = self.foe_of_others(&watch.look()?) {
            self.go_nearer(watch, foe)?;
            watch.session.sleep(LOOK_PAUSE)?;
            return Ok(true);
        }
        if has_to_help(&watch.look()?)
            || rested >= LONGEST_REST
            || rested >= SHORTEST_REST && is_fresh(watch)?
        {
            self.fought_at = None;
            self.drew_nobody = false;
            return Ok(false);
        }
        watch.session.sleep(LOOK_WHILE_RESTING)?;
        Ok(true)
    }

    /// The nearest foe that fights, out of the player's range but not further away than foes follow a party.
    fn foe_of_others(&self, view: &View) -> Option<AgentId> {
        let foes = foes_around(&view.agents, &view.me, range::SPIRIT, None);
        let mut foes: Vec<_> = foes
            .filter(|foe| foe.is_fighting())
            .filter(|foe| !self.is_given_up(foe) && !self.unkilled.contains_key(&foe.id))
            .collect();
        let search = self.search_from(&view.me)?;
        foes.retain(|foe| self.could_go_nearer(view, Some(&search), foe));
        let far = |foe: &&Agent| foe.distance_to(&view.me);
        foes.into_iter()
            .min_by(|a, b| far(a).total_cmp(&far(b)))
            .map(|foe| foe.id)
    }

    /// Fights until no foe is left that can be reached. Without foes, revives the dead. False if there was neither.
    // AutoSweep.au3: AutoSweepFight and AutoSweepFightOver
    fn fight(&mut self, watch: &Watch, search: Option<&Search>) -> watch::Result<bool> {
        let view = watch.look()?;
        self.forget_numbers_of_others(&view);
        if !self.has_foes(&view, search) {
            self.has_pulled = false;
            return self.revive_fallen(watch, &view, search);
        }
        if self.is_careful && !self.has_pulled && !self.drew_nobody {
            self.has_pulled = true;
            if !has_to_help(&view) {
                self.pull(watch, &view)?;
                return Ok(true);
            }
        }
        self.fought += 1;
        let fights = self.fights.clone();
        let mut looter = self.looter.take();
        let memory = std::mem::take(&mut self.memory);
        let fires = RefCell::new(std::mem::take(&mut self.fires));
        let is_over = |view: &View| !self.has_foes(view, search);
        let is_far = |view: &View, foe: &Agent| self.could_go_nearer(view, search, foe);
        let way = |me: &Agent, foe: &Agent| self.way_to(me, foe);
        let lets_come = |view: &View, foe: &Agent| self.lets_come(view, foe);
        let (alone_since, in_need) = (Cell::new(None), Cell::new(None));
        let strikes = Cell::new(false);
        let is_needed = |view: &View| {
            let now = watch.session.now();
            let burns = fights.lead_out && fires.borrow_mut().look(view, now);
            let foe = self.foe_of_guarded_alone(view);
            let foe = foe.filter(|foe| self.could_go_nearer(view, search, foe));
            alone_since.set(foe.map(|_| alone_since.get().unwrap_or(now)));
            let is_long = |since| now.saturating_sub(since) >= FIGHTS_ALONE;
            in_need.set(
                foe.filter(|_| alone_since.get().is_some_and(is_long))
                    .map(|foe| foe.id),
            );
            strikes.set(self.struck(view, search, now).is_some());
            strikes.get() || burns || in_need.get().is_some()
        };
        let mut fighter = Fighter::new(watch, &fights)
            .until(&is_over)
            .cut_short(watch.until)
            .unless_far(&is_far)
            .unless_it_comes(&lets_come)
            .with_ways(&way)
            .unless_needed(&is_needed);
        fighter.left_dead = self.left_dead.clone();
        fighter.memory = memory;
        let fought = match &mut looter {
            Some(looter) => {
                let place = Place {
                    range: fights.range,
                    has_foes: &|view| self.has_foes(view, search) || is_needed(view),
                    is_reached: &|me, item| self.can_pick_up(search, me, item),
                };
                looter.fight_at(&mut fighter, watch, &place, None)
            }
            None => fighter.kill_foes(None),
        };
        let was_cut_short = fighter.was_cut_short();
        let out_of_reach = fighter.out_of_reach();
        let (left_dead, memory) = (fighter.left_dead, fighter.memory);
        self.memory = memory;
        self.looter = looter;
        self.left_dead = left_dead;
        self.fires = fires.into_inner();
        if strikes.get() && fought.is_ok() {
            return Ok(true);
        }
        if let Some(who) = self.fires.who()
            && fought.is_ok()
        {
            self.lead_out(watch, who)?;
            return Ok(true);
        }
        if let Some(foe) = in_need.get()
            && fought.is_ok()
        {
            watch.session.info(format!(
                "Going to foe {foe}: it fights somebody who has to live, and nobody else is there"
            ));
            self.go_nearer(watch, foe)?;
            return Ok(true);
        }
        if let Some(foe) = out_of_reach
            && fought.is_ok()
        {
            watch.session.info(format!(
                "Not getting at foe {foe} from here, walking nearer to it"
            ));
            self.go_nearer(watch, foe)?;
            return Ok(true);
        }
        if was_cut_short && fought.is_ok() {
            return Err(Halt::CutShort);
        }
        match fought {
            Ok(Ended::TimeLimit) => {
                let view = watch.look()?;
                let left = || foes_around(&view.agents, &view.me, self.fights.range, None);
                // They would follow the party to the next ones, and then all fight together
                let may_go_on = self.is_hunting() && self.overtimes < MOST_OVERTIMES;
                if may_go_on && left().any(Agent::is_fighting) {
                    self.overtimes += 1;
                    watch
                        .session
                        .info("The foes still fight, so the fight goes on");
                    return Ok(true);
                }
                self.overtimes = 0;
                for foe in left() {
                    watch.session.info(format!(
                        "Giving up foe {} (model {}): could not kill it",
                        foe.id, foe.model.0
                    ));
                    self.unkilled.insert(foe.id, foe.position);
                }
            }
            Ok(_) => self.overtimes = 0,
            // Is counted while waiting to be revived
            Err(Halt::Error(Error::PartyWiped)) => self.is_wiped = true,
            Err(halt) => return Err(halt),
        }
        Ok(true)
    }

    fn is_noticed(&self, view: &View) -> bool {
        let mut foes = foes_around(&view.agents, &view.me, self.fights.range, None);
        foes.any(Agent::is_fighting)
    }

    /// Notes where the player walks.
    fn mark_way(&mut self, me: &Agent) {
        let last = self.came_by.back();
        if last.is_some_and(|last| last.position.distance_to(me.position) < WAY_SPACING) {
            return;
        }
        if self.came_by.len() >= WAY_LENGTH {
            self.came_by.pop_front();
        }
        self.came_by.push_back(Waypoint {
            position: me.position,
            plane: me.plane,
        });
    }

    /// Goes up to the foes until they notice the party, and back to where it came from, so that they come there and others, who stand
    /// close to them, do not.
    fn pull(&mut self, watch: &Watch, view: &View) -> watch::Result<()> {
        let session = watch.session;
        let back: Vec<Waypoint> = self.came_by.iter().copied().collect();
        if !self.is_noticed(view) {
            let me = &view.me;
            let Some(search) = self.search_from(me) else {
                return Ok(());
            };
            let foes = foes_around(&view.agents, me, self.fights.range, None);
            let foes = foes.filter_map(|foe| Some((foe, self.cell_near(&search, foe)?)));
            let nearest = foes.min_by_key(|(_, cell)| search.cost_to(*cell));
            let Some((_, cell)) = nearest else {
                return Ok(());
            };
            let stops = Stops {
                noticed: true,
                ..Stops::default()
            };
            self.walk_way(watch, &search, cell, stops)?;
        }
        let me = watch.me()?;
        let far = back
            .iter()
            .rev()
            .find(|place| place.position.distance_to(me.position) >= PULLS_BACK);
        let (Some(to), Some(search)) = (far, self.search_from(&me)) else {
            return Ok(());
        };
        let cell = self
            .ground
            .nearest_walkable(to.position, Some(to.plane), NEAR);
        let Some(cell) = cell.filter(|&cell| search.is_reached(cell)) else {
            return Ok(());
        };
        session.debug("Going back, so that the foes come one group after the other");
        self.walk_way(watch, &search, cell, Stops::default())?;
        let since = session.now();
        while session.now().saturating_sub(since) < WAITS_FOR_PULLED {
            let view = watch.look()?;
            let mut foes = foes_around(&view.agents, &view.me, range::SPELLCAST, None);
            if view.me.is_dead() || foes.any(Agent::is_fighting) {
                return Ok(());
            }
            session.sleep(LOOK_PAUSE)?;
        }
        self.drew_nobody = true;
        Ok(())
    }

    /// The ground around a foe that the player goes to next if it does not get at the foe. Empty if it was there already.
    fn ground_near(&self, foe: &Agent) -> Vec<CellId> {
        let times = self.went_near.get(&foe.id).copied().unwrap_or(0);
        let Some(&distance) = NEAR_FOE.get(times) else {
            return Vec::new();
        };
        let ground = &self.ground;
        let cell = ground.nearest_walkable(foe.position, Some(foe.plane), 3);
        // Ways on the squares are up to 1.4 times longer than straight lines
        let steps = (1.4 * distance / ground.square_size()).ceil() as u32;
        cell.map_or_else(Vec::new, |cell| ground.cells_within(cell, steps, distance))
    }

    /// Whether a way leads nearer to a foe than the player is, which may stand close to it but behind a wall.
    fn could_go_nearer(&self, view: &View, search: Option<&Search>, foe: &Agent) -> bool {
        let near = self.ground_near(foe);
        let me = &view.me;
        let mine = self
            .ground
            .nearest_walkable(me.position, Some(me.plane), NEAR);
        mine.is_some_and(|mine| !near.contains(&mine))
            && search.is_some_and(|search| near.iter().any(|&cell| search.is_reached(cell)))
    }

    /// Walks to a foe that is out of reach, on ways around walls and past other foes. In a fight the player only goes to its
    /// target in a straight line.
    fn go_nearer(&mut self, watch: &Watch, foe: AgentId) -> watch::Result<()> {
        let stops = Stops {
            hunted: Some(foe),
            ..Stops::default()
        };
        for _ in 0..WAYS_TO_FOE {
            let view = watch.look()?;
            let Some(foe) = view.agents.iter().find(|agent| agent.id == foe) else {
                break;
            };
            let Some(search) = self.search_from(&view.me) else {
                break;
            };
            let near = self.ground_near(foe).into_iter();
            let near = near.filter(|&cell| search.is_reached(cell));
            let Some(target) = near.min_by_key(|&cell| search.cost_to(cell)) else {
                break;
            };
            if self.walk_way(watch, &search, target, stops)? != Walked::Stuck {
                break;
            }
        }
        *self.went_near.entry(foe).or_default() += 1;
        Ok(())
    }

    /// Whether the player can walk to an item, and in a straight line without leaving the map. Not to one below the bridge that the
    /// player stands on.
    // AutoSweep.au3: AutoSweepShouldPickItem and AutoSweepCanReach
    fn can_pick_up(&self, search: Option<&Search>, me: &Agent, item: &Agent) -> bool {
        let is_reached = search.is_some_and(|search| {
            let way = |agent| search.length_to(self.cell_near(search, agent)?);
            // The way between the two is at least as long as the difference of the ways to them
            way(item).is_some_and(|there| {
                let longer = (there - way(me).unwrap_or(there)).abs();
                longer <= ITEM_WALK * me.distance_to(item) + CLOSE
            })
        });
        is_reached && !self.leads_past_exit(me.position, item.position)
    }

    /// The square of an agent, if the search has a way to it.
    // AutoSweep.au3: AutoSweepAgentCell, called with 3
    fn cell_near(&self, search: &Search, agent: &Agent) -> Option<CellId> {
        let cell = self
            .ground
            .nearest_walkable(agent.position, Some(agent.plane), 3);
        cell.filter(|&cell| search.is_reached(cell))
    }

    /// To the nearest exit in a straight line. `None` if the map has none.
    fn way_to_exit(&self, from: Position) -> Option<f32> {
        let exits = self.ground.closed_places();
        exits
            .map(|exit| exit.distance_to(from))
            .min_by(f32::total_cmp)
    }

    // Utils-Pathing.au3: PathingSegmentNearExit
    fn leads_past_exit(&self, from: Position, to: Position) -> bool {
        let (x, y) = (to.x - from.x, to.y - from.y);
        let squared_length = x * x + y * y;
        self.ground.closed_places().any(|exit| {
            let part = if squared_length > 0.0 {
                let along = (exit.x - from.x) * x + (exit.y - from.y) * y;
                (along / squared_length).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let nearest = Position::new(from.x + x * part, from.y + y * part);
            exit.distance_to(nearest) < EXIT_RADIUS as f32
        })
    }

    /// The chest with the shortest way to it.
    // AutoSweep.au3: AutoSweepChestTarget
    fn find_chest(
        &mut self,
        watch: &Watch,
        search: &Search,
        view: &View,
    ) -> watch::Result<Option<(Agent, CellId)>> {
        if self.map.instance != Instance::Explorable {
            return Ok(None);
        }
        let Some(mut looter) = self.looter.take() else {
            return Ok(None);
        };
        // Nothing leads back to a chest on ground that counts as seen
        let range = self.sight().max(CHEST_RANGE);
        let way = |chest: &Agent| {
            let cell = self.cell_near(search, chest)?;
            let length = search.length_to(cell)?;
            // The last steps are in a straight line
            let is_good = length <= CHEST_WALK * range
                && !self.leads_past_exit(self.ground.center(cell), chest.position);
            is_good.then_some(length)
        };
        let chest = looter.find_chest_within(watch, view, range, way);
        self.looter = Some(looter);
        let chest = chest?;
        Ok(chest.and_then(|chest| {
            let cell = self.cell_near(search, &chest)?;
            Some((chest, cell))
        }))
    }

    /// Goes to a chest and opens it. False if there is none. When foes come, it is found again after the fight.
    // AutoSweep.au3: AutoSweepOpenChest
    fn open_chest(&mut self, watch: &Watch, search: &Search) -> watch::Result<bool> {
        if self.looter.is_none() {
            return Ok(false);
        }
        let Some((chest, cell)) = self.find_chest(watch, search, &watch.look()?)? else {
            return Ok(false);
        };
        watch.session.info(format!(
            "Going to a chest at {:.0}, {:.0}",
            chest.position.x, chest.position.y
        ));
        let stops = Stops {
            foes: true,
            ..Stops::default()
        };
        let walked = self.walk_way(watch, search, cell, stops)?;
        let Some(mut looter) = self.looter.take() else {
            return Ok(false);
        };
        let opened = match walked {
            Walked::Arrived => self.open_chest_here(watch, &chest, &mut looter),
            Walked::Stuck => {
                looter.chest_failed(watch.session, chest.id);
                Ok(())
            }
            Walked::Interrupted => Ok(()),
        };
        self.looter = Some(looter);
        opened.map(|()| true)
    }

    fn open_chest_here(
        &self,
        watch: &Watch,
        chest: &Agent,
        looter: &mut Looter,
    ) -> watch::Result<()> {
        let search = self.search_from(&watch.me()?);
        let place = Place {
            range: self.fights.range,
            has_foes: &|view| self.has_foes(view, search.as_ref()),
            is_reached: &|me, item| self.can_pick_up(search.as_ref(), me, item),
        };
        looter.open_chest(watch, chest, &place).map(|_| ())
    }

    /// Picks up the nearest item that fits, whether the user wants it or not. Waits for it, and goes there if it is far away.
    ///
    /// Fails with [`Error::Timeout`] if none was picked up in time.
    // CampaignStory.au3: CampaignStoryLoot and CampaignStoryFindItem
    pub fn pick_up_item(
        &mut self,
        session: &Session,
        wanted: &ItemFilter,
        limit: Duration,
        options: &GoOptions,
    ) -> Result<Ended> {
        finish((|| {
            let watch = self.on_map(session)?;
            self.pick_up_here(&watch, wanted, limit, options)?;
            Ok(Ended::Done)
        })())
    }

    fn pick_up_here(
        &mut self,
        watch: &Watch,
        wanted: &ItemFilter,
        limit: Duration,
        options: &GoOptions,
    ) -> watch::Result<()> {
        let session = watch.session;
        let start = session.now();
        loop {
            if let Some(item) = find_item(watch, wanted)? {
                if watch.me()?.distance_to(&item) > ITEM_REACH {
                    match self.go(watch, item.position, options) {
                        // It is tried from here
                        Ok(_) | Err(Halt::Error(Error::Failed(_))) => {}
                        Err(halt) => return Err(halt),
                    }
                }
                if ask_for(watch, item.id, ASKS_FOR)? {
                    session.info("Picked up the item");
                    return Ok(());
                }
            }
            session.sleep(Duration::from_millis(300))?;
            if session.now().saturating_sub(start) >= limit {
                return Err(Error::Timeout {
                    what: format!("picking up {wanted}"),
                    limit,
                }
                .into());
            }
        }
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
            let waited = session.now().saturating_sub(start);
            // A mission is lost then, and nobody comes back to life in it
            let is_over = is_counted
                && waited >= SENT_HOME_AFTER
                && watch.read(|| Ok(session.party()?.defeated))?;
            if is_over || self.wipes > MOST_WIPES || waited >= REVIVE_LIMIT {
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

/// Foes attack somebody who does not belong to the party, and would be alone with them if the party went back or rested.
fn has_to_help(view: &View) -> bool {
    let near_me = |it: &&Agent| it.distance_to(&view.me) < range::COMPASS;
    let others: Vec<_> = view
        .agents
        .iter()
        .filter(|it| it.is_npc())
        .filter(near_me)
        .collect();
    let mut foes = view
        .agents
        .iter()
        .filter(|it| it.is_enemy() && it.is_fighting());
    foes.any(|foe| others.iter().any(|it| it.distance_to(foe) < range::LONGBOW))
}

/// Whether the whole party has its health back, and the player its energy. That of henchmen cannot be read.
fn is_fresh(watch: &Watch) -> watch::Result<bool> {
    let view = watch.look()?;
    let party = watch.read(|| watch.session.party())?;
    let of_heroes = party.heroes.iter().filter_map(|it| it.agent);
    let of_henchmen = party.henchmen.iter().map(|it| it.agent);
    let members: Vec<_> = of_heroes.chain(of_henchmen).collect();
    let mut others = view.agents.iter().filter(|it| members.contains(&it.id));
    let is_healthy = |it: &Agent| it.is_dead() || it.health >= HEALTH_AFTER_REST;
    let has_energy = view.me.energy >= ENERGY_AFTER_REST;
    Ok(has_energy && is_healthy(&view.me) && others.all(is_healthy))
}

/// The nearest item that fits and that the player may pick up.
fn find_item(watch: &Watch, wanted: &ItemFilter) -> watch::Result<Option<Agent>> {
    let view = watch.look()?;
    let from = wanted.at.unwrap_or(view.me.position);
    let away = |agent: &Agent| agent.position.distance_to(from);
    let mut items: Vec<_> = view.agents.into_iter().collect();
    items.retain(|agent| {
        let is_free = agent.owner.is_none_or(|owner| owner == view.me.id);
        let is_near = wanted.at.is_none() || away(agent) < REACHED;
        agent.kind == AgentKind::Item && is_free && is_near
    });
    items.sort_by(|a, b| away(a).total_cmp(&away(b)));
    for agent in items {
        let is_right = match wanted.model {
            Some(model) => item_of(watch, agent.id)?.is_some_and(|item| item.model == model),
            None => true,
        };
        if is_right {
            return Ok(Some(agent));
        }
    }
    Ok(None)
}

/// Asks for an item until it is gone from the ground. False if it is still there after this time.
fn ask_for(watch: &Watch, item: AgentId, limit: Duration) -> watch::Result<bool> {
    let session = watch.session;
    let start = session.now();
    loop {
        if !watch.look()?.agents.iter().any(|agent| agent.id == item) {
            return Ok(true);
        }
        if session.now().saturating_sub(start) >= limit {
            return Ok(false);
        }
        watch.send(Command::PickUp(item))?;
        session.sleep(Duration::from_millis(700))?;
    }
}

// CampaignStory.au3: CampaignStoryWalk, TryToGetUnstuck with 6000
const STEP_OFF_LIMIT: Duration = Duration::from_secs(6);

/// The player is somewhere without ground or cannot get on, so any other place is better.
fn step_off(
    watch: &Watch,
    at: Position,
    around: &mut Around,
    limit: Duration,
) -> watch::Result<()> {
    match get_unstuck(watch, at, around, limit) {
        // Is counted while waiting to be revived
        Ok(_) | Err(Halt::Error(Error::PartyWiped)) => Ok(()),
        Err(halt) => Err(halt),
    }
}
