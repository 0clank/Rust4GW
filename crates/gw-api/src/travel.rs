//! Changing the map: travel, exits, resigning.

use std::time::Duration;

use gw_core::{
    Command, Difficulty, District, Error, ExactDistrict, Instance, MapId, MapState, Position,
    Result, Session, range,
};

use crate::vanquish::set_difficulty;
use crate::wait::{has_left, map_name, read_patiently, try_send};

const LOOK_AGAIN: Duration = Duration::from_millis(250);

/// Where to travel: one district, or any of several.
// Utils.au3: DistrictTravel
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Districts {
    One(District),
    #[default]
    Any,
    Europe,
    /// With the international district.
    America,
    Asia,
}

impl Districts {
    /// What the original calls the default district: the part of the world that fits the time zone, given as minutes ahead
    /// of UTC.
    // Utils.au3: GetDistrictFromUTCOffset
    pub fn for_utc_offset(minutes: i32) -> Self {
        match minutes {
            ..0 => Self::America,
            0..=240 => Self::Europe,
            _ => Self::Asia,
        }
    }

    // Utils.au3: DistrictTravel, RandomDistrictTravel
    fn choose(self, session: &Session) -> District {
        let from: &[District] = match self {
            Self::One(district) => return district,
            Self::Any => &District::ALL,
            Self::Europe => &District::ALL[..7],
            Self::America => &District::ALL[7..9],
            Self::Asia => &District::ALL[9..],
        };
        let index = (session.random() * from.len() as f32) as usize;
        from[index.min(from.len() - 1)]
    }
}

/// Longest time from the command to the arrival, before travelling is tried again.
// Utils.au3: 20 s in DistrictTravel, and another 5 s in TravelToOutpostWithRetries
const TRAVEL_LIMIT: Duration = Duration::from_secs(25);

/// Travels to an outpost, and does nothing if the player is there already.
///
/// If it does not work in the chosen district, any other is tried twice. Then it is an error: the character may not have
/// unlocked the outpost, which cannot be read.
// Utils.au3: TravelToOutpost, TravelToOutpostWithRetries. The team is not set up here
pub fn travel_to(session: &Session, outpost: MapId, districts: Districts) -> Result<()> {
    // The original only compares the ID, and so stays in a mission with the ID of its outpost
    let there = |map: &MapState| map.id == outpost && map.instance == Instance::Outpost;
    if there(&loaded_map(session)?) {
        return Ok(());
    }
    let name = map_name(outpost);
    session.info(format!("Travelling to {name}"));

    let mut attempts = vec![districts, Districts::Any];
    if districts != Districts::Any {
        attempts.push(Districts::Any);
    }
    for (number, districts) in attempts.into_iter().enumerate() {
        if number > 0 {
            session.warn(format!("Travel to {name} did not work yet, trying again"));
        }
        // While it loads, nothing can be sent, and it may be the right map
        if loaded_now(session)?.is_some() {
            try_send(session, Command::CancelAction)?;
            session.sleep_about(Duration::from_millis(300))?;
            let district = districts.choose(session);
            let travel = Command::Travel {
                map: outpost,
                region: district.region(),
                number: 0,
                language: district.language(),
            };
            try_send(session, travel)?;
        }
        match arrive(session, &name, TRAVEL_LIMIT, SETTLE, there) {
            Err(Error::Timeout { .. }) => {}
            // DistrictTravel waits another moment
            Ok(()) => return session.sleep_about(Duration::from_secs(2)),
            Err(error) => return Err(error),
        }
    }
    Err(match loaded_now(session)? {
        Some(map) => Error::Failed(format!(
            "could not travel to {name}, the player is still in {}: this character may not have unlocked the outpost",
            map_name(map.id)
        )),
        None => still_loading(&name, TRAVEL_LIMIT),
    })
}

const EXACT_TRIES: u32 = 3;

/// Travels to exactly this district of an outpost, to meet somebody there. Does nothing if the player is there already.
///
/// It is an error if the player does not get there: the character may not have unlocked the outpost, or the district is full.
// GWA2.au3: MoveMap. Nothing in the original travels to a district by its number
pub fn travel_to_district(
    session: &Session,
    outpost: MapId,
    district: ExactDistrict,
) -> Result<()> {
    let is_there = |map: &MapState| map.id == outpost && map.instance == Instance::Outpost;
    let is_exactly_there = |session: &Session| -> Result<bool> {
        let map = loaded_map(session)?;
        Ok(is_there(&map) && read_patiently(session, || session.district())? == district)
    };
    let name = format!("{}, district {}", map_name(outpost), district.number);
    for number in 0..EXACT_TRIES {
        if is_exactly_there(session)? {
            return Ok(());
        }
        match number {
            0 => session.info(format!("Travelling to {name}")),
            _ => session.warn(format!("Travel to {name} did not work yet, trying again")),
        }
        try_send(session, Command::CancelAction)?;
        session.sleep_about(Duration::from_millis(300))?;
        let travel = Command::Travel {
            map: outpost,
            region: district.region,
            number: district.number,
            language: district.language,
        };
        try_send(session, travel)?;
        // The outpost can be the same, so leaving it comes first
        let leaves = || Ok(!session.map()?.loaded);
        match session.wait_until("leaving", LEAVE_LIMIT, LOOK_AGAIN, leaves) {
            Ok(()) => {}
            Err(Error::Timeout { .. }) => continue,
            Err(error) => return Err(error),
        }
        match arrive(session, &name, TRAVEL_LIMIT, SETTLE, is_there) {
            Ok(()) | Err(Error::Timeout { .. }) => {}
            Err(error) => return Err(error),
        }
    }
    if is_exactly_there(session)? {
        return Ok(());
    }
    Err(Error::Failed(format!(
        "could not travel to {name}: this character may not have unlocked the outpost, or the district is full"
    )))
}

/// How long the game may take to begin loading after the command to travel.
const LEAVE_LIMIT: Duration = Duration::from_secs(10);

/// Longest time a map may take to load when it is not said otherwise.
// CampaignStory.au3: CampaignStoryExit. WaitMapLoading has 10 s, but its callers then try again without end
const LOADING_LIMIT: Duration = Duration::from_secs(30);

/// The game needs a moment after loading.
// GWA2.au3: WaitMapLoading
const SETTLE: Duration = Duration::from_millis(2_750);

/// Waits until the player is in this map and everything in it is there.
// GWA2.au3: WaitMapLoading
pub fn wait_for_map(session: &Session, map: MapId, limit: Duration) -> Result<()> {
    let name = map_name(map);
    arrive(session, &name, limit, SETTLE, |now| now.id == map)
}

/// Waits for a loaded map, lets the game settle, and looks once more: not all values change at the same moment.
fn arrive(
    session: &Session,
    name: &str,
    limit: Duration,
    settle: Duration,
    there: impl Fn(&MapState) -> bool,
) -> Result<()> {
    let what = format!("getting to {name}");
    let look = || {
        let map = session.map()?;
        Ok(map.loaded && there(&map))
    };
    session.wait_until(&what, limit, LOOK_AGAIN, look)?;
    session.sleep_with_ping(settle)?;
    session.wait_until(&what, limit, LOOK_AGAIN, look)
}

fn still_loading(name: &str, limit: Duration) -> Error {
    Error::Timeout {
        what: format!("loading {name}"),
        limit,
    }
}

/// The map now, waiting for it if it is still loading.
fn loaded_map(session: &Session) -> Result<MapState> {
    session.wait_until("loading the map", LOADING_LIMIT, LOOK_AGAIN, || {
        Ok(session.map()?.loaded)
    })?;
    read_patiently(session, || session.map())
}

/// `None` while a map loads.
fn loaded_now(session: &Session) -> Result<Option<MapState>> {
    let map = read_patiently(session, || session.map())?;
    Ok(map.loaded.then_some(map))
}

/// How far behind the exit the player is sent, one after the other. The point given for an exit is often not quite in it.
// TitleTour.au3: TitleTourPushThrough
const BEHIND_EXIT: [f32; 3] = [0.0, 600.0, 1_500.0];
const PUSH_TIME: Duration = Duration::from_millis(3_500);
// TitleTour.au3: TitleTourWalkOut
const PUSHES: u32 = 4;

/// Walks straight through an exit into another map. The player should be close to it already, with nothing in the way.
///
/// Does nothing if the player is in that map already.
// LuxonMountQinkai.au3: GoToMountQinkai, TitleTour.au3: TitleTourPushThrough, CampaignStory.au3: CampaignStoryExit
pub fn exit_to(session: &Session, at: Position, map: MapId) -> Result<()> {
    let from = loaded_map(session)?;
    if from.id == map {
        return Ok(());
    }
    let name = map_name(map);
    session.info(format!("Leaving for {name}"));
    for _ in 0..PUSHES {
        if push_out(session, at, &from)? {
            return wait_for_exit(session, at, map);
        }
    }
    Err(Error::Failed(format!(
        "the player did not get out through the exit to {name} at {}, {}",
        at.x, at.y
    )))
}

/// Walks straight through an exit, wherever it leads, and gives the map behind it. The player should be close to it already,
/// with nothing in the way. An exit into another part of the same map does not count: see [`exit_to_part`].
// TitleTour.au3: TitleTourTakeExit, TitleTourPushThrough
pub fn take_exit(session: &Session, at: Position) -> Result<MapId> {
    let from = loaded_map(session)?;
    session.info(format!("Taking an exit of {}", map_name(from.id)));
    for _ in 0..PUSHES {
        if push_out(session, at, &from)? {
            let is_new = |now: &MapState| (now.id, now.instance) != (from.id, from.instance);
            arrive(
                session,
                "the map behind the exit",
                LOADING_LIMIT,
                SETTLE,
                is_new,
            )?;
            return Ok(read_patiently(session, || session.map())?.id);
        }
    }
    Err(Error::Failed(format!(
        "the player did not get out through the exit at {}, {}",
        at.x, at.y
    )))
}

/// The player is in another part of the map once it is farther than this from the exit. Walking through does not get it there.
// Voltaic.au3: VoltaicFarmLoop, with $RANGE_SPIRIT
const OTHER_PART: f32 = range::SPIRIT;

/// The same as [`exit_to`] for an exit into another part of the map with the same ID, such as in a dungeon. Only where the
/// player is shows that it has got there. The player has to be close to the exit.
// Voltaic.au3: VoltaicFarmLoop
pub fn exit_to_part(session: &Session, at: Position) -> Result<()> {
    let map = loaded_map(session)?;
    let name = map_name(map.id);
    let me = read_patiently(session, || session.player())?.position;
    if me.distance_to(at) > OTHER_PART {
        return Err(Error::Failed(format!(
            "the player is too far away from the exit at {}, {}",
            at.x, at.y
        )));
    }
    // While it loads, the player cannot be read
    let is_there = || {
        let now = session.map()?;
        Ok(now.loaded
            && now.id == map.id
            && session.player()?.position.distance_to(at) > OTHER_PART)
    };
    let is_out = || match session.map() {
        Ok(now) if !now.loaded || now.id != map.id => Ok(true),
        Ok(_) => is_there(),
        Err(error) => Err(error),
    };
    session.info(format!("Leaving for another part of {name}"));
    for _ in 0..PUSHES {
        let me = read_patiently(session, || session.player())?.position;
        if walk_into(session, me, at, "leaving this part of the map", is_out)? {
            let what = format!("getting to another part of {name}");
            session.wait_until(&what, LOADING_LIMIT, LOOK_AGAIN, is_there)?;
            session.sleep_with_ping(SETTLE)?;
            return session.wait_until(&what, LOADING_LIMIT, LOOK_AGAIN, is_there);
        }
    }
    Err(Error::Failed(format!(
        "the player did not get out through the exit at {}, {}",
        at.x, at.y
    )))
}

/// Waits for the map behind an exit, after the player has left through it.
// CampaignStory.au3: CampaignStoryExit
pub fn wait_for_exit(session: &Session, at: Position, map: MapId) -> Result<()> {
    let name = map_name(map);
    match arrive(session, &name, LOADING_LIMIT, SETTLE, |now| now.id == map) {
        Err(Error::Timeout { .. }) => Err(match loaded_now(session)? {
            Some(now) => Error::Failed(format!(
                "the exit to {name} at {}, {} led to {}",
                at.x,
                at.y,
                map_name(now.id)
            )),
            None => still_loading(&name, LOADING_LIMIT),
        }),
        result => result,
    }
}

/// Walks into an exit and beyond it. True once the player has left the map, which it should be close to.
// TitleTour.au3: TitleTourPushThrough
pub fn push_out(session: &Session, at: Position, from: &MapState) -> Result<bool> {
    let me = match read_patiently(session, || session.player()) {
        Ok(me) => me.position,
        // Reading the player fails when the map has just been left
        Err(error) if error.is_passing() => return has_left(session, from),
        Err(error) => return Err(error),
    };
    walk_into(session, me, at, "leaving the map", || {
        has_left(session, from)
    })
}

/// Walks to a point and beyond it, until the player is out. False if it never was.
fn walk_into(
    session: &Session,
    me: Position,
    at: Position,
    what: &str,
    is_out: impl Fn() -> Result<bool>,
) -> Result<bool> {
    let distance = me.distance_to(at).max(1.0);
    for behind in BEHIND_EXIT {
        try_send(
            session,
            Command::Move(Position::new(
                at.x + (at.x - me.x) / distance * behind,
                at.y + (at.y - me.y) / distance * behind,
            )),
        )?;
        match session.wait_until(what, PUSH_TIME, READ_LEFT, &is_out) {
            Ok(()) => return Ok(true),
            Err(Error::Timeout { .. }) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(false)
}

const READ_LEFT: Duration = Duration::from_millis(100);

/// Longest time from resigning to the defeat. After it, going back is tried anyway, as in the original.
const DEFEAT_LIMIT: Duration = Duration::from_millis(3_500);
const RETURN_LIMIT: Duration = Duration::from_secs(10);
const RESIGN_ATTEMPTS: u32 = 3;

/// Gives up and goes back to the outpost the party came from, which has to be this one. Does nothing if the player is there
/// already.
// Utils.au3: ResignAndReturnToOutpost. Its $ignoreMapID is not needed, as the kind of map is looked at
pub fn resign_and_return(session: &Session, outpost: MapId) -> Result<()> {
    let there = |map: &MapState| map.id == outpost && map.instance == Instance::Outpost;
    let from = loaded_map(session)?;
    if there(&from) {
        return Ok(());
    }
    let name = map_name(outpost);
    if from.instance == Instance::Outpost {
        return Err(Error::Failed(format!(
            "cannot return to {name}: the player is in {}, where nobody can resign",
            map_name(from.id)
        )));
    }
    session.info(format!("Returning to {name}"));

    let is_defeated = || Ok(session.party()?.defeated);
    for _ in 0..RESIGN_ATTEMPTS {
        // Not when the way back has begun, but took longer than the limit
        if !has_left(session, &from)? {
            if !read_patiently(session, is_defeated)? {
                try_send(session, Command::Resign)?;
                match session.wait_until("the defeat", DEFEAT_LIMIT, LOOK_AGAIN, is_defeated) {
                    Ok(()) | Err(Error::Timeout { .. }) => {}
                    Err(error) => return Err(error),
                }
            }
            try_send(session, Command::ReturnToOutpost)?;
        }
        let settle = Duration::from_millis(1_250);
        match arrive(session, &name, RETURN_LIMIT, settle, there) {
            Err(Error::Timeout { .. }) => {}
            result => return result,
        }
    }
    Err(match loaded_now(session)? {
        Some(now) if now.id == from.id && now.instance == from.instance => {
            Error::CommandLost(format!("resigning and returning to {name}"))
        }
        Some(now) => Error::Failed(format!(
            "the party returned to {} and not to {name}",
            map_name(now.id)
        )),
        None => still_loading(&name, RETURN_LIMIT),
    })
}

/// How long nothing has to change in the party before a mission can begin, also not the outpost. On 2026-12-31 the game hung in the
/// loading screen twice and timed out: 0.5 s after the last hero had joined, and at most 1.3 s after hard mode was switched on. How short
/// it can be is not known, so there is a good margin.
const PARTY_RESTS: Duration = Duration::from_secs(10);
const ENTER_ATTEMPTS: u32 = 3;

/// Enters the challenge or mission of the outpost the player is in, as its button does. It leads to this map, which can have
/// the ID of the outpost: the kind of map tells them apart. Does nothing if the player is there already.
///
/// A command that nothing follows is not sent again, as in the original: nothing tells whether the game still counts down to the
/// beginning, or what it does with a second one meanwhile. It is sent again if the game began to load and came back to the outpost.
// GWA2.au3: EnterChallenge, Zodiac.au3: ZodiacFarmLoop. The original neither waits for the party to rest nor notices that it came back
pub fn enter_challenge(session: &Session, map: MapId, limit: Duration) -> Result<()> {
    let there = |now: &MapState| now.id == map && now.instance == Instance::Explorable;
    let from = loaded_map(session)?;
    if there(&from) {
        return Ok(());
    }
    let name = map_name(map);
    if from.instance != Instance::Outpost {
        return Err(Error::Failed(format!(
            "cannot enter the challenge of {name}: the player is in {}, which is no outpost",
            map_name(from.id)
        )));
    }
    let mode = match read_patiently(session, || session.party())?.hard_mode {
        true => Difficulty::Hard,
        false => Difficulty::Normal,
    };
    let start = session.now();
    let mut unsettled = session.unsettled();
    for _ in 0..ENTER_ATTEMPTS {
        if let Some(unsettled) = unsettled {
            session.sleep((unsettled + PARTY_RESTS).saturating_sub(session.now()))?;
        }
        session.info(format!("Entering the challenge of {name}"));
        session.send(Command::EnterChallenge)?;
        let left = limit.saturating_sub(session.now().saturating_sub(start));
        match begins(session, &from, &name, left, there) {
            Err(Error::Timeout { .. }) => {
                return Err(match loaded_now(session)? {
                    Some(now) if is_same(&now, &from) => {
                        Error::CommandLost(format!("entering the challenge of {name}"))
                    }
                    Some(now) => Error::Failed(format!(
                        "the challenge led to {} and not to {name}",
                        map_name(now.id)
                    )),
                    None => still_loading(&name, limit),
                });
            }
            Ok(false) => {}
            result => return result.map(|_| ()),
        }
        session.warn(format!(
            "The game could not begin {name} and went back to the outpost"
        ));
        // The outpost is in normal mode then
        set_difficulty(session, mode)?;
        unsettled = Some(session.now());
    }
    Err(Error::Failed(format!(
        "the game went back to the outpost {ENTER_ATTEMPTS} times and did not begin {name}"
    )))
}

fn is_same(now: &MapState, from: &MapState) -> bool {
    now.id == from.id && now.instance == from.instance
}

/// Waits until the player is there. False if the game loaded something, and it is the outpost again.
fn begins(
    session: &Session,
    from: &MapState,
    name: &str,
    limit: Duration,
    there: impl Fn(&MapState) -> bool,
) -> Result<bool> {
    let what = format!("getting to {name}");
    let mut has_left = false;
    let mut is_back = false;
    let mut look = || {
        let map = session.map()?;
        has_left |= !map.loaded;
        is_back = map.loaded && has_left && is_same(&map, from);
        Ok(is_back || map.loaded && there(&map))
    };
    session.wait_until(&what, limit, LOOK_AGAIN, &mut look)?;
    // Not all values change at the same moment: what looks like the outpost can still become the mission
    session.sleep_with_ping(SETTLE)?;
    session.wait_until(&what, limit, LOOK_AGAIN, &mut look)?;
    Ok(!is_back)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wait::tests::{count, play};
    use gw_core::{Control, HeroId};
    use gw_sim::{Character, Map, Scenario, Sim, ms};

    // Aspenwood Gate, Cavalon and Mount Qinkai
    const GATE: MapId = MapId(389);
    const TOWN: MapId = MapId(193);
    const FIELD: MapId = MapId(200);
    const EXIT: Position = Position::new(500.0, 0.0);

    fn origin() -> Position {
        Position::new(0.0, 0.0)
    }

    fn gate() -> Map {
        Map::outpost(GATE, origin()).exit(EXIT, FIELD, origin())
    }

    fn field() -> Map {
        Map::explorable(FIELD, origin())
    }

    fn from_town() -> Scenario {
        Scenario::new(Map::outpost(TOWN, origin()))
            .map(gate())
            .map(field())
    }

    /// In the field, after leaving the outpost on foot, as only then there is a way back.
    fn in_field(scenario: Scenario) -> Sim {
        let sim = scenario.map(field()).start();
        exit_to(&play(&sim), EXIT, FIELD).unwrap();
        sim
    }

    fn is_travel(command: &Command) -> bool {
        matches!(command, Command::Travel { .. })
    }

    fn where_is(sim: &Sim) -> (MapId, bool) {
        let map = play(sim).map().unwrap();
        (map.id, map.loaded)
    }

    #[test]
    fn travels_to_the_chosen_district() {
        let sim = from_town().start();
        travel_to(&play(&sim), GATE, Districts::One(District::Polish)).unwrap();
        assert_eq!(where_is(&sim), (GATE, true));
        let travels: Vec<_> = sim
            .commands()
            .into_iter()
            .map(|(_, command)| command)
            .filter(is_travel)
            .collect();
        // GWA2_ID.au3: $ID_EUROPE is 2 and $ID_POLISH 9
        let expected = Command::Travel {
            map: GATE,
            region: gw_core::Region(2),
            number: 0,
            language: gw_core::Language(9),
        };
        assert_eq!(travels, [expected]);
    }

    fn third_polish() -> ExactDistrict {
        ExactDistrict {
            region: District::Polish.region(),
            number: 3,
            language: District::Polish.language(),
        }
    }

    #[test]
    fn meets_somebody_in_another_district_of_the_same_outpost() {
        let sim = Scenario::new(gate()).start();
        sim.world(|world| world.lose_next_of(1, is_travel));
        travel_to_district(&play(&sim), GATE, third_polish()).unwrap();
        assert_eq!(play(&sim).district(), Ok(third_polish()));
        assert_eq!(count(&sim, is_travel), 2);
        // And stays there
        travel_to_district(&play(&sim), GATE, third_polish()).unwrap();
        assert_eq!(count(&sim, is_travel), 2);
    }

    #[test]
    fn an_outpost_that_cannot_be_reached_is_an_error() {
        let sim = Scenario::new(Map::outpost(TOWN, origin())).start();
        let failed = travel_to_district(&play(&sim), GATE, third_polish());
        assert!(matches!(failed, Err(Error::Failed(_))), "{failed:?}");
        assert_eq!(count(&sim, is_travel), 3);
    }

    #[test]
    fn stays_when_it_is_there_already() {
        let sim = Scenario::new(gate()).start();
        travel_to(&play(&sim), GATE, Districts::Any).unwrap();
        assert_eq!(sim.commands(), []);
    }

    #[test]
    fn a_mission_with_the_id_of_the_outpost_is_not_the_outpost() {
        let sim = Scenario::new(Map::explorable(GATE, origin())).start();
        assert!(travel_to(&play(&sim), GATE, Districts::Any).is_err());
        assert!(count(&sim, is_travel) > 0);
    }

    #[test]
    fn a_lost_travel_is_sent_again() {
        let sim = from_town().start();
        sim.world(|world| world.lose_next_of(1, is_travel));
        travel_to(&play(&sim), GATE, Districts::One(District::German)).unwrap();
        assert_eq!(where_is(&sim), (GATE, true));
        assert_eq!(count(&sim, is_travel), 2);
    }

    #[test]
    fn a_travel_that_never_happens_ends_with_the_reason() {
        let sim = Scenario::new(Map::outpost(TOWN, origin())).start();
        let error = travel_to(&play(&sim), GATE, Districts::Europe).unwrap_err();
        assert!(matches!(error, Error::Failed(why) if why.contains("unlocked")));
        // The chosen district, then twice any
        assert_eq!(count(&sim, is_travel), 3);
    }

    #[test]
    fn a_map_that_keeps_loading_is_a_time_limit_and_not_a_locked_outpost() {
        let sim = from_town().loading(ms(600_000)).start();
        let error = travel_to(&play(&sim), GATE, Districts::Any).unwrap_err();
        assert!(matches!(error, Error::Timeout { .. }), "{error}");
        // Nothing is sent into the loading screen
        assert_eq!(count(&sim, is_travel), 1);
    }

    #[test]
    fn a_map_that_loads_slowly_is_waited_for() {
        let sim = from_town().loading(ms(40_000)).start();
        travel_to(&play(&sim), GATE, Districts::Any).unwrap();
        assert_eq!(where_is(&sim), (GATE, true));
        assert_eq!(count(&sim, is_travel), 1);
    }

    #[test]
    fn stop_ends_the_wait_for_a_map() {
        let control = Control::new();
        let button = control.clone();
        let sim = from_town()
            .loading(ms(600_000))
            .at(ms(5_000), move |_| button.stop())
            .start();
        let session = Session::new(&sim, control, 1, |_| {});
        let result = travel_to(&session, GATE, Districts::Any);
        assert_eq!(result, Err(Error::Stopped));
        assert!(session.now() < ms(5_200));
    }

    #[test]
    fn waits_until_the_map_and_its_agents_are_there() {
        // The map ID changes after 11 s, the agents are there after 21 s
        let sim = from_town()
            .loading(ms(20_000))
            .at(ms(1_000), |world| world.change_map(FIELD))
            .start();
        let session = play(&sim);
        wait_for_map(&session, FIELD, ms(30_000)).unwrap();
        assert!(session.player().is_ok());

        let error = wait_for_map(&session, TOWN, ms(10_000)).unwrap_err();
        assert!(matches!(error, Error::Timeout { limit, .. } if limit == ms(10_000)));
    }

    #[test]
    fn districts_by_time_zone() {
        // Utils.au3: GetDistrictFromUTCOffset
        for (minutes, districts) in [
            (-1, Districts::America),
            (0, Districts::Europe),
            (240, Districts::Europe),
            (241, Districts::Asia),
        ] {
            assert_eq!(Districts::for_utc_offset(minutes), districts);
        }
    }

    #[test]
    fn random_districts_stay_in_their_part_of_the_world() {
        let sim = from_town().start();
        let session = play(&sim);
        // GWA2_ID.au3: America 0, Korea 1, Europe 2, China 3, Japan 4, International -2
        for (districts, regions) in [
            (Districts::Europe, vec![2]),
            (Districts::America, vec![-2, 0]),
            (Districts::Asia, vec![1, 3, 4]),
            (Districts::Any, vec![-2, 0, 1, 2, 3, 4]),
        ] {
            let mut chosen: Vec<_> = (0..200)
                .map(|_| districts.choose(&session).region().0)
                .collect();
            chosen.sort_unstable();
            chosen.dedup();
            assert_eq!(chosen, regions, "{districts:?}");
        }
    }

    #[test]
    fn walks_through_the_exit_although_the_first_move_is_lost() {
        let sim = Scenario::new(gate()).map(field()).start();
        sim.world(|world| world.lose_next(1));
        exit_to(&play(&sim), EXIT, FIELD).unwrap();
        assert_eq!(where_is(&sim), (FIELD, true));
    }

    #[test]
    fn walks_past_the_given_point_to_find_the_exit() {
        let sim = Scenario::new(gate()).map(field()).start();
        exit_to(&play(&sim), Position::new(250.0, 0.0), FIELD).unwrap();
        assert_eq!(where_is(&sim), (FIELD, true));
    }

    #[test]
    fn an_exit_is_taken_without_knowing_where_it_leads() {
        let sim = Scenario::new(gate()).map(field()).start();
        sim.world(|world| world.lose_next(1));
        assert_eq!(take_exit(&play(&sim), EXIT), Ok(FIELD));
        assert!(play(&sim).player().is_ok());
        // From here none leads back
        let error = take_exit(&play(&sim), EXIT).unwrap_err();
        assert!(matches!(error, Error::Failed(_)), "{error}");
    }

    #[test]
    fn an_exit_that_is_not_there_is_an_error() {
        let sim = Scenario::new(Map::outpost(GATE, origin())).start();
        let error = exit_to(&play(&sim), EXIT, FIELD).unwrap_err();
        assert!(matches!(error, Error::Failed(_)), "{error}");
    }

    #[test]
    fn an_exit_to_another_map_is_an_error() {
        let sim = Scenario::new(gate()).map(field()).start();
        let error = exit_to(&play(&sim), EXIT, TOWN).unwrap_err();
        assert!(matches!(error, Error::Failed(why) if why.contains("Mount Qinkai")));
    }

    #[test]
    fn an_exit_whose_map_keeps_loading_is_a_time_limit() {
        let scenario = Scenario::new(gate()).map(field()).loading(ms(600_000));
        let sim = scenario.start();
        let error = exit_to(&play(&sim), EXIT, FIELD).unwrap_err();
        assert!(matches!(error, Error::Timeout { .. }), "{error}");
    }

    #[test]
    fn resigns_and_returns_although_each_command_is_lost_once() {
        for lost in [Command::Resign, Command::ReturnToOutpost] {
            let sim = in_field(Scenario::new(gate()));
            let which = lost.clone();
            sim.world(|world| world.lose_next_of(1, move |command| *command == which));
            resign_and_return(&play(&sim), GATE).unwrap();
            assert_eq!(where_is(&sim), (GATE, true));
            assert_eq!(count(&sim, |command| *command == lost), 2);
        }
    }

    #[test]
    fn a_defeated_party_returns_without_resigning() {
        let sim = in_field(Scenario::new(gate()));
        sim.world(|world| world.kill_party());
        play(&sim).sleep(ms(3_000)).unwrap();
        resign_and_return(&play(&sim), GATE).unwrap();
        assert_eq!(where_is(&sim), (GATE, true));
        assert_eq!(count(&sim, |command| *command == Command::Resign), 0);
    }

    #[test]
    fn a_return_that_does_not_happen_is_an_error() {
        let sim = in_field(Scenario::new(gate()));
        sim.world(|world| {
            world.lose_next_of(u32::MAX, |command| *command == Command::ReturnToOutpost);
        });
        let error = resign_and_return(&play(&sim), GATE).unwrap_err();
        assert!(matches!(error, Error::CommandLost(_)), "{error}");
    }

    #[test]
    fn returning_to_another_outpost_is_an_error() {
        let sim = in_field(Scenario::new(gate()));
        let error = resign_and_return(&play(&sim), TOWN).unwrap_err();
        assert!(matches!(error, Error::Failed(_)), "{error}");
    }

    #[test]
    fn nobody_resigns_in_an_outpost() {
        let sim = from_town().start();
        resign_and_return(&play(&sim), TOWN).unwrap();
        assert!(resign_and_return(&play(&sim), GATE).is_err());
        assert_eq!(sim.commands(), []);
    }

    // Urgoz's Warren: the outpost and the area behind it have the same ID
    const WARREN: MapId = MapId(266);
    const LIMIT: Duration = ms(60_000);

    fn warren() -> Scenario {
        Scenario::new(Map::outpost(WARREN, origin()).challenge(WARREN))
            .map(Map::explorable(WARREN, origin()))
    }

    fn enters(command: &Command) -> bool {
        *command == Command::EnterChallenge
    }

    #[test]
    fn enters_a_challenge_with_the_id_of_the_outpost() {
        let sim = warren().start();
        // The second time it is there already
        for _ in 0..2 {
            enter_challenge(&play(&sim), WARREN, LIMIT).unwrap();
            let map = play(&sim).map().unwrap();
            assert_eq!((map.instance, map.loaded), (Instance::Explorable, true));
        }
        assert_eq!(count(&sim, enters), 1);
    }

    /// The game hangs in the loading screen if the party is still changing.
    #[test]
    fn a_challenge_waits_until_the_party_has_rested() {
        for change in [
            Command::SetDifficulty(Difficulty::Hard),
            Command::AddHero(HeroId(1)),
        ] {
            let sim = warren().available(HeroId(1), Character::new()).start();
            let session = play(&sim);
            session.send(change).unwrap();
            enter_challenge(&session, WARREN, LIMIT).unwrap();
            assert_eq!(session.map().unwrap().instance, Instance::Explorable);
            assert_eq!(count(&sim, enters), 1);
        }
    }

    #[test]
    fn a_challenge_that_the_game_could_not_begin_is_entered_again_in_the_same_mode() {
        let sim = warren().start();
        // As if the user had just done it by hand: this session does not know of it
        play(&sim)
            .send(Command::SetDifficulty(Difficulty::Hard))
            .unwrap();
        play(&sim).sleep(ms(500)).unwrap();
        let session = play(&sim);
        enter_challenge(&session, WARREN, LIMIT).unwrap();
        assert_eq!(session.map().unwrap().instance, Instance::Explorable);
        assert!(session.party().unwrap().hard_mode);
        assert_eq!(count(&sim, enters), 2);
    }

    #[test]
    fn a_challenge_that_does_not_begin_is_a_lost_command() {
        let lost = warren().start();
        lost.world(|world| world.lose_next_of(1, enters));
        let without = Scenario::new(Map::outpost(WARREN, origin())).start();
        for sim in [lost, without] {
            let error = enter_challenge(&play(&sim), WARREN, LIMIT).unwrap_err();
            assert!(matches!(error, Error::CommandLost(_)), "{error}");
            assert!(play(&sim).now() < ms(62_000));
        }
    }

    #[test]
    fn a_challenge_that_leads_elsewhere_or_loads_too_long_is_told_apart() {
        let elsewhere = Scenario::new(Map::outpost(WARREN, origin()).challenge(FIELD));
        let sim = elsewhere.map(field()).start();
        let error = enter_challenge(&play(&sim), WARREN, LIMIT).unwrap_err();
        assert!(matches!(error, Error::Failed(why) if why.contains("Mount Qinkai")));

        let sim = warren().loading(ms(600_000)).start();
        let error = enter_challenge(&play(&sim), WARREN, LIMIT).unwrap_err();
        assert!(matches!(error, Error::Timeout { .. }), "{error}");
    }

    #[test]
    fn nobody_enters_a_challenge_outside_of_an_outpost() {
        let sim = Scenario::new(field()).start();
        let error = enter_challenge(&play(&sim), WARREN, LIMIT).unwrap_err();
        assert!(matches!(error, Error::Failed(_)), "{error}");
        assert_eq!(sim.commands(), []);
    }

    /// Two parts of a dungeon with one ID, and the player in the first of them.
    fn dungeon(exit_leads_to: Position) -> Scenario {
        let first = Map::explorable(FIELD, origin()).exit(EXIT, FIELD, exit_leads_to);
        Scenario::new(first).map(Map::explorable(FIELD, exit_leads_to))
    }

    #[test]
    fn gets_into_another_part_with_the_same_id() {
        let sim = dungeon(Position::new(9_000.0, 0.0)).start();
        exit_to_part(&play(&sim), EXIT).unwrap();
        let me = play(&sim).player().unwrap().position;
        assert!(me.distance_to(Position::new(9_000.0, 0.0)) < 500.0);
        assert!(where_is(&sim).1);
    }

    #[test]
    fn an_exit_into_another_part_that_is_closed_is_an_error() {
        let sim = Scenario::new(field()).start();
        let error = exit_to_part(&play(&sim), EXIT).unwrap_err();
        assert!(matches!(error, Error::Failed(_)), "{error}");
        // From far away it would seem to have worked
        let sim = Scenario::new(field()).start();
        let far = Position::new(5_000.0, 0.0);
        assert!(exit_to_part(&play(&sim), far).is_err());
        assert_eq!(sim.commands(), []);
    }
}
