//! Stop, take over and waiting, on a game that has nothing but a clock and a map.

// The rule against `unwrap` is for bots, and its exception does not reach the helpers of a test file
#![allow(clippy::unwrap_used)]

use std::cell::RefCell;
use std::sync::Mutex;
use std::time::Duration;

use gw_core::*;

const fn ms(time: u64) -> Duration {
    Duration::from_millis(time)
}

/// Something that happens at a moment of the made-up clock.
type Plan = Vec<(Duration, Box<dyn Fn(&mut State) + Send>)>;

struct State {
    now: Duration,
    map: MapState,
    sent: Vec<Command>,
    plan: Plan,
}

struct Clockwork(Mutex<State>);

impl Clockwork {
    fn new(plan: Plan) -> Self {
        Self(Mutex::new(State {
            now: Duration::ZERO,
            map: MapState {
                id: MapId(1),
                instance: Instance::Explorable,
                loaded: true,
            },
            sent: Vec::new(),
            plan,
        }))
    }

    fn sent(&self) -> Vec<Command> {
        self.0.lock().unwrap().sent.clone()
    }
}

fn unused<T>() -> Result<T> {
    Err(Error::Unreadable("something not needed here".into()))
}

impl Game for Clockwork {
    fn now(&self) -> Duration {
        self.0.lock().unwrap().now
    }
    fn sleep(&self, time: Duration) {
        let mut state = self.0.lock().unwrap();
        state.now += time;
        let (due, later): (Plan, Plan) = std::mem::take(&mut state.plan)
            .into_iter()
            .partition(|(at, _)| *at <= state.now);
        state.plan = later;
        for (_, happen) in due {
            happen(&mut state);
        }
    }
    fn map(&self) -> Result<MapState> {
        Ok(self.0.lock().unwrap().map)
    }
    fn send(&self, command: &Command) -> Result<()> {
        self.0.lock().unwrap().sent.push(command.clone());
        Ok(())
    }
    fn ping(&self) -> Result<Duration> {
        unused()
    }
    fn cinematic(&self) -> Result<bool> {
        unused()
    }
    fn quest_log(&self) -> Result<Vec<Quest>> {
        unused()
    }
    fn active_quest(&self) -> Result<Option<QuestId>> {
        unused()
    }
    fn dialog(&self) -> Result<Option<DialogWindow>> {
        unused()
    }
    fn player_id(&self) -> Result<AgentId> {
        unused()
    }
    fn agent(&self, _: AgentId) -> Result<Option<Agent>> {
        unused()
    }
    fn agents(&self) -> Result<Vec<Agent>> {
        unused()
    }
    fn target(&self) -> Result<Option<AgentId>> {
        unused()
    }
    fn party(&self) -> Result<Party> {
        unused()
    }
    fn party_id(&self) -> Result<u32> {
        unused()
    }
    fn district(&self) -> Result<ExactDistrict> {
        unused()
    }
    fn skillbar(&self, _: Member) -> Result<Skillbar> {
        unused()
    }
    fn skill(&self, _: SkillId) -> Result<Skill> {
        unused()
    }
    fn vanquish(&self) -> Result<Vanquish> {
        unused()
    }
    fn build(&self, _: Member) -> Result<Build> {
        unused()
    }
    fn full_ranks(&self, _: Member) -> Result<Vec<(AttributeId, u32)>> {
        unused()
    }
    fn party_limit(&self, _: MapId) -> Result<Option<u32>> {
        unused()
    }
    fn experience(&self) -> Result<u32> {
        unused()
    }
    fn title_points(&self, _: TitleId) -> Result<u32> {
        unused()
    }
    fn title_is_maxed(&self, _: TitleId) -> Result<bool> {
        unused()
    }
    fn area(&self, _: MapId) -> Result<AreaInfo> {
        unused()
    }
    fn completion(&self, _: Completion) -> Result<MapSet> {
        unused()
    }
    fn explored(&self) -> Result<Explored> {
        unused()
    }
    fn map_edges(&self) -> Result<MapEdges> {
        unused()
    }
    fn factions(&self) -> Result<Factions> {
        unused()
    }
    fn walkable(&self) -> Result<Walkable> {
        unused()
    }
    fn walkable_mark(&self) -> Result<WalkableMark> {
        unused()
    }
    fn closed_planes(&self) -> Result<Vec<u32>> {
        unused()
    }
    fn ask_heights(&self, _: &[(Position, u32)]) -> Result<()> {
        unused()
    }
    fn heights(&self) -> Result<Option<Vec<Option<f32>>>> {
        unused()
    }
    fn bag(&self, _: BagIndex) -> Result<Option<Bag>> {
        unused()
    }
    fn item_on_ground(&self, _: AgentId) -> Result<Option<Item>> {
        unused()
    }
    fn equipped_item(&self, _: ModelId) -> Result<Option<Item>> {
        unused()
    }
    fn worn_items(&self) -> Result<Vec<Item>> {
        unused()
    }
    fn hero_items(&self, _: HeroIndex) -> Result<HeroItems> {
        unused()
    }
    fn held_items(&self, _: AgentId) -> Result<HeroItems> {
        unused()
    }
    fn gold(&self) -> Result<Gold> {
        unused()
    }
    fn wares(&self) -> Result<Vec<Item>> {
        unused()
    }
    fn merchant_ware(&self, _: ModelId) -> Result<Option<Item>> {
        unused()
    }
    fn trader_ware(&self, _: ModelId) -> Result<Option<Item>> {
        unused()
    }
    fn quote(&self) -> Result<Option<Quote>> {
        unused()
    }
    fn effects(&self, _: Member) -> Result<Vec<ActiveEffect>> {
        unused()
    }
    fn maintained(&self, _: Member) -> Result<Vec<Maintained>> {
        unused()
    }
    fn morale(&self, _: Member) -> Result<i32> {
        unused()
    }
    fn instance_time(&self) -> Result<Duration> {
        unused()
    }
}

fn at(time: Duration, happen: impl Fn(&mut State) + Send + 'static) -> Plan {
    vec![(time, Box::new(happen))]
}

#[test]
fn stop_ends_a_long_sleep_soon() {
    let control = Control::new();
    let button = control.clone();
    let game = Clockwork::new(at(ms(1_000), move |_| button.stop()));
    let session = Session::new(&game, control, 1, |_| {});

    assert_eq!(session.sleep(ms(60_000)), Err(Error::Stopped));
    assert!(session.now() <= ms(1_050));
}

#[test]
fn nothing_is_sent_after_stop() {
    let control = Control::new();
    let game = Clockwork::new(vec![]);
    let session = Session::new(&game, control.clone(), 1, |_| {});
    control.stop();

    assert_eq!(session.send(Command::CancelAction), Err(Error::Stopped));
    assert_eq!(game.sent(), []);
}

#[test]
fn sleep_lasts_exactly_as_long_as_asked() {
    let game = Clockwork::new(vec![]);
    let session = Session::new(&game, Control::new(), 1, |_| {});

    session.sleep(ms(120)).unwrap();
    assert_eq!(session.now(), ms(120));
}

#[test]
fn a_command_waits_until_the_user_gives_back() {
    let control = Control::new();
    let button = control.clone();
    let game = Clockwork::new(at(ms(30_000), move |_| button.release()));
    let events = RefCell::new(Vec::new());
    let session = Session::new(&game, control.clone(), 1, |e| events.borrow_mut().push(e));
    control.take_over();

    session.send(Command::CancelAction).unwrap();
    assert_eq!(session.now(), ms(30_000));
    assert_eq!(session.take_overs(), 1);
    assert_eq!(game.sent(), [Command::CancelAction]);
    assert_eq!(*events.borrow(), [Event::Waiting, Event::GoingOn]);
}

#[test]
fn a_command_is_left_out_when_the_user_changed_the_map() {
    for changed in [
        MapState {
            id: MapId(2),
            instance: Instance::Explorable,
            loaded: true,
        },
        MapState {
            id: MapId(1),
            instance: Instance::Loading,
            loaded: false,
        },
    ] {
        let control = Control::new();
        let button = control.clone();
        let game = Clockwork::new(at(ms(1_000), move |state| {
            state.map = changed;
            button.release();
        }));
        let session = Session::new(&game, control.clone(), 1, |_| {});
        control.take_over();

        assert_eq!(session.send(Command::Resign), Err(Error::Interrupted));
        assert_eq!(game.sent(), []);
    }
}

#[test]
fn stop_works_while_the_user_plays() {
    let control = Control::new();
    let button = control.clone();
    let game = Clockwork::new(at(ms(1_000), move |_| button.stop()));
    let session = Session::new(&game, control.clone(), 1, |_| {});
    control.take_over();

    assert_eq!(session.send(Command::CancelAction), Err(Error::Stopped));
}

#[test]
fn waiting_ends_when_it_is_done_and_survives_unreadable_values() {
    let game = Clockwork::new(vec![]);
    let session = Session::new(&game, Control::new(), 1, |_| {});

    let done = || match session.now() {
        now if now < ms(500) => Err(Error::NotLoaded),
        now => Ok(now >= ms(1_000)),
    };
    session
        .wait_until("the map", ms(5_000), ms(250), done)
        .unwrap();
    assert_eq!(session.now(), ms(1_000));
}

#[test]
fn waiting_ends_at_its_limit() {
    let game = Clockwork::new(vec![]);
    let session = Session::new(&game, Control::new(), 1, |_| {});

    // Also with an interval that would never get there
    for interval in [ms(300), Duration::ZERO] {
        let start = session.now();
        let result = session.wait_until("the map", ms(1_000), interval, || Ok(false));
        assert_eq!(
            result.unwrap_err().to_string(),
            "the map took longer than 1 s"
        );
        assert_eq!(session.now() - start, ms(1_000));
    }
}

#[test]
fn waiting_does_not_hide_that_the_game_was_closed() {
    let game = Clockwork::new(vec![]);
    let session = Session::new(&game, Control::new(), 1, |_| {});

    let result = session.wait_until("the map", ms(1_000), ms(100), || Err(Error::GameClosed));
    assert_eq!(result, Err(Error::GameClosed));
    assert_eq!(session.now(), Duration::ZERO);
}

#[test]
fn sleeping_about_stays_within_the_spread_of_the_original() {
    // Utils.au3, RandomSleep: 20 % from 10 ms, 10 % from 3 s, 5 % from 6 s, 2.5 % from 15 s
    for (time, shortest, longest) in [
        (1_000, 800, 1_200),
        (3_000, 2_700, 3_300),
        (6_000, 5_700, 6_300),
        (20_000, 19_500, 20_500),
    ] {
        let game = Clockwork::new(vec![]);
        let session = Session::new(&game, Control::new(), 7, |_| {});
        let mut different = std::collections::HashSet::new();
        for _ in 0..100 {
            let start = session.now();
            session.sleep_about(ms(time)).unwrap();
            let slept = session.now() - start;
            // A millisecond for rounding
            assert!(
                slept + ms(1) >= ms(shortest) && slept <= ms(longest + 1),
                "{slept:?}"
            );
            different.insert(slept);
        }
        assert!(different.len() > 50);
    }
}
