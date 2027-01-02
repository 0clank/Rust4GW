//! The window without its window: bots run on their workers and on the simulated game, and the clock of the simulated game
//! decides when a button is pressed.

mod by_hand;
mod deaths;
mod loot;
mod stats;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use std::{env, fs, process, thread};

use async_channel::{Receiver, TryRecvError};
use gw_core::{
    Bot, ClientId, ClientInfo, Clients, Command, Difficulty, District, Error, Event, Game, Level,
    Login, MapId, Position, Profession, Result, Session,
};
use gw_sim::{Character, Ground, Happened, Map, Scenario, Sim, SimClients, Stuff, demo, ms};

use gw_api::travel::Districts;
use gw_engine::{InventoryRules, LootRules, Permitted};
use gw_json::teams::Teams;
use gw_json::{Allowed, Choices, ItemChoices};
use gw_python::lines::End;
use gw_python::{Played, Program, Said, Told};

use crate::bots::{self, BotState};
use crate::hub::{GameState, Hub, Parts, Status};
use crate::log::{Kind, Log};
use crate::player::{self, Player};
use crate::settings::{DistrictChoice, GameChoice, LoginChoice, ModeChoice, Side};
use crate::steps::State;
use crate::wiki::Fetch;
use crate::worker::Message;

mod options;
mod own_options;
mod presets;
mod recordings;
mod replay;
mod reset;
mod teams;

const ONE: ClientId = ClientId(1);
const TWO: ClientId = ClientId(2);
const READY_BOT: &str = "vanquishes/first_group.json";

/// A folder of its own for each test, with the bots of `samples`.
struct Home(PathBuf);

impl Home {
    fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let home = env::temp_dir().join(format!("rust4gw-{}-{number}", process::id()));
        for folder in ["vanquishes", "farms", "missions"] {
            let to = home.join("bots").join(folder);
            fs::create_dir_all(&to).unwrap();
            for file in fs::read_dir(samples().join(folder)).unwrap() {
                let file = file.unwrap();
                fs::copy(file.path(), to.join(file.file_name())).unwrap();
            }
        }
        // As in the program, but without any rules
        fs::create_dir_all(home.join("skills")).unwrap();
        let no_rules = r#"{"format": "Rust4GW skills", "version": 1}"#;
        fs::write(home.join("skills/common.json"), no_rules).unwrap();
        Self(home)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn samples() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("samples/bots")
}

/// The real game must not be touched unless the user wants it.
#[derive(Default)]
struct RealGame {
    looked: AtomicUsize,
    /// The programs that were started, one client each.
    started: Mutex<Vec<(PathBuf, Login)>>,
}

impl Clients for RealGame {
    fn list(&self) -> Result<Vec<ClientInfo>> {
        self.looked.fetch_add(1, Ordering::SeqCst);
        Ok(vec![ClientInfo {
            id: ClientId(4242),
            character: Some("Real One".into()),
        }])
    }

    fn open(&self, _: ClientId) -> Result<Box<dyn Game>> {
        panic!("a test opened the real game")
    }

    fn start(&self, program: &Path, login: Login) -> Result<ClientId> {
        if program.starts_with("broken") {
            return Err(Error::Failed("on purpose".into()));
        }
        self.started.lock().unwrap().push((program.into(), login));
        // The one in the list
        Ok(ClientId(4242))
    }
}

/// A bot made from a function.
struct Plays<F>(F);

impl<F: Fn(&Session) -> Result<()> + Send> Bot for Plays<F> {
    fn run(&self, session: &Session) -> Result<()> {
        self.0(session)
    }
}

/// Tests stay off the internet.
fn offline() -> Arc<Fetch> {
    Arc::new(|_| Err("no internet".into()))
}

fn plays<F>(run: F) -> Player
where
    F: Fn(&Session) -> Result<()> + Clone + Send + Sync + 'static,
{
    Player {
        make: Arc::new(move |_, _| Ok(Box::new(Plays(run.clone())))),
        python: None,
    }
}

struct Window {
    hub: Hub,
    messages: Receiver<Message>,
    real: Arc<RealGame>,
    home: Home,
}

impl Window {
    /// Opened with the clients and bots found, the first client and [`READY_BOT`] selected.
    fn open(player: Player, sims: &[&Sim]) -> Self {
        let mut window = Self::open_in(Home::new(), player, sims);
        window.hear_until(|hub| hub.client().is_some() && !hub.bots().is_empty());
        window.select_bot(READY_BOT);
        window
    }

    fn open_in(home: Home, player: Player, sims: &[&Sim]) -> Self {
        let mut simulated = SimClients::new();
        for (index, sim) in sims.iter().enumerate() {
            simulated = simulated.with(Some(&format!("Tester {index}")), (*sim).clone());
        }
        let real = Arc::new(RealGame::default());
        let (hub, messages) = Hub::new(Parts {
            home: home.0.clone(),
            simulated: Arc::new(simulated),
            real: real.clone(),
            player,
            fetch: offline(),
        });
        Self {
            hub,
            messages,
            real,
            home,
        }
    }

    fn select_bot(&mut self, name: &str) {
        self.hub.select_bot(&self.home.0.join("bots").join(name));
    }

    /// The next message from a worker.
    fn next_message(&self) -> Message {
        // Only reached by a mistake: nothing here waits for real time to pass
        let limit = Instant::now() + Duration::from_secs(20);
        loop {
            match self.messages.try_recv() {
                Ok(message) => return message,
                Err(TryRecvError::Empty) if Instant::now() < limit => {
                    thread::sleep(Duration::from_micros(100));
                }
                Err(_) => panic!("what the test waits for did not happen"),
            }
        }
    }

    /// Passes on messages one by one until this is true.
    fn hear_until(&mut self, done: impl Fn(&Hub) -> bool) {
        while !done(&self.hub) {
            let message = self.next_message();
            self.hub.receive(message);
        }
    }

    fn hear_until_end(&mut self) {
        self.hear_until(|hub| !hub.is_anything_running());
    }

    /// Lets the window look for clients again, and waits for the answer.
    fn look_again(&mut self) {
        self.hub.tick();
        loop {
            let message = self.next_message();
            let is_answer = matches!(message, Message::Clients { .. });
            self.hub.receive(message);
            if is_answer {
                return;
            }
        }
    }

    fn status_of(&self, id: ClientId) -> Status {
        let mut clients = self.hub.clients().iter();
        clients.find(|client| client.id == id).unwrap().status()
    }

    fn status(&self) -> Status {
        self.hub.client().unwrap().status()
    }

    fn details(&self) -> String {
        self.hub.client().unwrap().details()
    }

    fn log(&self) -> Vec<&str> {
        self.hub.client().unwrap().log.texts()
    }
}

fn field() -> Scenario {
    Scenario::new(Map::outpost(MapId(1), Position::new(0.0, 0.0)))
}

/// Stops the simulated game at a given time until the test has done something.
struct Pause {
    reached: mpsc::Receiver<()>,
    go_on: mpsc::Sender<()>,
}

impl Pause {
    fn at(sim: &Sim, time: Duration) -> Self {
        let (reach, reached) = mpsc::channel();
        let (go_on, wait) = mpsc::channel();
        sim.world(|world| {
            world.after(time, move |_| {
                reach.send(()).unwrap();
                wait.recv().unwrap();
            });
        });
        Self { reached, go_on }
    }

    fn during(self, act: impl FnOnce()) {
        self.reached.recv_timeout(Duration::from_secs(20)).unwrap();
        act();
        self.go_on.send(()).unwrap();
    }
}

fn now(sim: &Sim) -> Duration {
    sim.world(|world| world.now())
}

#[test]
fn a_bot_runs_to_its_end_and_can_be_started_again() {
    let sim = demo::scenario().start();
    let mut window = Window::open(player::json(), &[&sim]);
    assert_eq!(window.status(), Status::Free);

    window.hub.start();
    assert_eq!(window.status(), Status::Starting);
    window.hear_until(|hub| hub.client().unwrap().status() == Status::Running);
    assert_eq!(
        window.hub.why_not_start(),
        Some("A bot is running on this client.")
    );
    window.hear_until_end();

    assert_eq!(window.status(), Status::Finished);
    assert_eq!(window.log()[0], "Mount Qinkai, first group begins");
    assert!(window.log().contains(&"Step 3 of 3: Yetis"));
    assert_eq!(
        window.log().last(),
        Some(&"Mount Qinkai, first group finished")
    );
    assert_eq!(window.hub.why_not_start(), None);

    window.hub.start();
    window.hear_until_end();
    assert_eq!(window.status(), Status::Finished);
}

#[test]
fn a_step_counts_as_done_only_when_the_next_one_begins() {
    let sim = field().start();
    let bot = plays(|session: &Session| {
        for number in 1..=4 {
            session.report(Event::Step {
                number,
                total: 4,
                name: "walk".into(),
            });
        }
        Ok(())
    });
    let mut window = Window::open(bot, &[&sim]);
    window.hub.start();
    assert_eq!(window.hub.client().unwrap().progress(), None);
    let mut seen = Vec::new();
    while window.hub.is_anything_running() {
        let message = window.next_message();
        window.hub.receive(message);
        seen.extend(window.hub.client().unwrap().progress());
    }
    assert_eq!(seen, [0.0, 0.25, 0.5, 0.75]);
}

#[test]
fn the_steps_of_a_bot_are_known_before_it_plays_and_show_where_it_failed() {
    let home = Home::new();
    let bot = r#"{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Farms", "duration": 1,
        "start": "ASPENWOOD_GATE_LUXON", "mode": "normal", "party": {"team": "keep"},
        "actions": [{"do": "wait", "seconds": 1}, {"do": "wait", "note": "Rest", "seconds": 2},
            {"do": "wait", "note": "Again", "seconds": 1}]}"#;
    fs::write(home.0.join("bots/farms/steps.json"), bot).unwrap();
    let sim = field().start();
    let player = plays(|session: &Session| {
        for (number, name) in [(1, "wait"), (2, "Rest")] {
            session.report(Event::Step {
                number,
                total: 3,
                name: name.into(),
            });
        }
        Err(Error::Failed("on purpose".into()))
    });
    let mut window = Window::open_in(home, player, &[&sim]);
    window.hear_until(|hub| !hub.bots().is_empty() && hub.client().is_some());
    window.select_bot("farms/steps.json");
    let steps = |window: &Window| -> Vec<_> {
        let rows = window.hub.walk().unwrap().rows().into_iter();
        rows.map(|row| (row.name, row.state)).collect()
    };
    let step = |name: &str, state| (name.to_owned(), state);
    let open = [
        step("Wait", State::Open),
        step("Rest", State::Open),
        step("Again", State::Open),
    ];
    assert_eq!(steps(&window), open);

    window.hub.start();
    window.hear_until_end();
    let failed = [
        step("Wait", State::Done),
        step("Rest", State::Now),
        step("Again", State::Open),
    ];
    assert_eq!(steps(&window), failed);
    // Those of another bot say nothing about this run
    window.select_bot(READY_BOT);
    let rows = window.hub.walk().unwrap().rows();
    assert!(rows.iter().all(|row| row.state == State::Open));
}

#[test]
fn the_way_of_a_bot_is_its_longest_one_on_one_map() {
    let home = Home::new();
    let bot = |play: &str| {
        format!(
            r#"{{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Farms", "duration": 1,
            "start": "ASPENWOOD_GATE_LUXON", "mode": "normal", "party": {{"team": "keep"}}, "actions": [{play}]}}"#
        )
    };
    let walks = r#"{"do": "run", "points": [[1, 1], [2, 2]]}, {"do": "exit", "at": [3, 3], "map": "MOUNT_QINKAI"},
        {"do": "route", "points": [[5, 5], [6, 6], [7, 7]]}, {"do": "clear", "at": [8, 8]}"#;
    fs::write(home.0.join("bots/farms/walks.json"), bot(walks)).unwrap();
    let waits = r#"{"do": "wait", "seconds": 1}"#;
    fs::write(home.0.join("bots/farms/waits.json"), bot(waits)).unwrap();
    let sim = field().start();
    let mut window = Window::open_in(home, player::json(), &[&sim]);
    window.hear_until(|hub| !hub.bots().is_empty());

    window.select_bot("farms/walks.json");
    let bot = window.hub.bot().unwrap();
    assert_eq!(bot.problems, []);
    let route = bot.route.as_ref().unwrap();
    // GWA2_ID_Maps.au3: ID_MOUNT_QINKAI
    assert_eq!(route.map, MapId(200));
    assert_eq!(
        route.points,
        [5., 6., 7., 8.].map(|it| Position::new(it, it))
    );
    // Its ground is not in the folder of the test
    assert!(window.hub.route().is_none());

    window.select_bot("farms/waits.json");
    assert!(window.hub.bot().unwrap().route.is_none());
}

#[test]
fn the_map_shows_where_the_character_is_and_stays_after_the_run() {
    let sim = field().start();
    let mut window = Window::open(plays(|_: &Session| Ok(())), &[&sim]);
    window.hub.start();
    let seen = |hub: &Hub| hub.client().unwrap().map.seen.clone();
    window.hear_until(|hub| !hub.is_anything_running() && seen(hub).is_some());
    let seen = seen(&window.hub).unwrap();
    assert_eq!((seen.map, seen.player), (MapId(1), Position::new(0.0, 0.0)));
}

#[test]
fn a_selected_bot_shows_its_builds_and_loads_their_skills_once() {
    let home = Home::new();
    // JadeBrotherhood.au3: JB_HERO_SKILLBAR
    let code = "OQijEqmMKODbe8O2Efjrx0bWMA";
    let hero = |with: &str| {
        format!(r#"{{"hero": "General Morgahn", "with": "{with}", "build": "{code}"}}"#)
    };
    let bot = format!(
        r#"{{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Farms", "duration": 1,
            "start": "ASPENWOOD_GATE_LUXON", "mode": "normal",
            "player": [{{"profession": "warrior"}}, {{"profession": "paragon", "build": "{code}"}}],
            "party": {{"team": "bot", "heroes": [{}, {}]}},
            "variants": [{{"name": "Monk", "party": {{"team": "bot", "heroes": [{}]}}}}],
            "actions": [{{"do": "wait", "seconds": 1}}]}}"#,
        hero("warrior"),
        hero("monk"),
        hero("monk"),
    );
    fs::write(home.0.join("bots/farms/builds.json"), bot).unwrap();
    let sim = field().start();
    let mut window = Window::open_in(home, player::json(), &[&sim]);
    window.hear_until(|hub| !hub.bots().is_empty());
    window.select_bot("farms/builds.json");
    let bot = window.hub.bot().unwrap();
    assert_eq!(bot.problems, []);

    let builds = window.hub.builds().unwrap();
    let heroes = |player| builds.heroes(builds.player.get(player)).count();
    assert_eq!((heroes(0), heroes(1)), (1, 0));
    window.hub.choose_variant(Some("Monk"));
    assert_eq!(window.hub.builds().unwrap().party.heroes.len(), 1);

    // There is no internet in the tests
    assert_eq!(window.hub.skills().loading, 1);
    assert!(!window.hub.misses_skills());
    window.hear_until(|hub| hub.skills().loading == 0);
    assert!(window.hub.misses_skills());
    window.select_bot("farms/builds.json");
    assert_eq!(window.hub.skills().loading, 0);
    window.hub.load_skills_again();
    assert_eq!(window.hub.skills().loading, 1);
}

fn begun(hub: &Hub) -> usize {
    let log = hub.client().unwrap().log.texts();
    log.iter().filter(|line| line.ends_with(" begins")).count()
}

#[test]
fn repeats_the_bot_until_it_is_the_last_run() {
    let sim = demo::scenario().start();
    let mut window = Window::open(player::json(), &[&sim]);
    assert!(!window.hub.can_end_after_run());
    window.hub.switch_repeat();
    window.hub.start();
    window.hear_until(|hub| begun(hub) == 2);
    assert_eq!(window.details(), "Mount Qinkai, first group, run 2");
    // Another bot can be looked at in the meantime
    window.select_bot("farms/warden.json");

    window.hub.switch_last_run();
    assert!(window.hub.client().unwrap().is_last_run());
    window.hear_until_end();
    assert_eq!(window.status(), Status::Finished);
    assert_eq!(begun(&window.hub), 2);
    let finished = "Mount Qinkai, first group finished";
    let runs = window
        .log()
        .iter()
        .filter(|line| **line == finished)
        .count();
    assert_eq!(runs, 2);
    let log = sim.log();
    let visits = log
        .iter()
        .filter(|entry| entry.what == Happened::Arrived(demo::MOUNT_QINKAI));
    assert_eq!(visits.count(), 2);
}

#[test]
fn repeats_after_a_failed_run_until_repeat_is_off() {
    let sim = field().start();
    let bot = plays(|_: &Session| Err(Error::PartyWiped));
    let mut window = Window::open(bot, &[&sim]);
    window.hub.switch_repeat();
    window.hub.start();
    window.hear_until(|hub| begun(hub) == 3);
    window.hub.switch_repeat();
    window.hear_until_end();
    assert_eq!(begun(&window.hub), 3);
    assert_eq!(window.status(), Status::Failed);
    // A second between two runs, so that they do not follow each other without end at the same moment
    assert_eq!(now(&sim), ms(2_000));
}

#[test]
fn does_not_repeat_what_was_stopped_or_would_only_fail_again() {
    let forever = |session: &Session| session.sleep(Duration::from_secs(3_600));
    let stopped = |window: &mut Window| {
        window.hear_until(|hub| begun(hub) == 1);
        window.hub.stop();
    };
    let broken = |window: &mut Window| {
        fs::write(window.home.0.join("bots").join(READY_BOT), "{").unwrap();
    };
    let nothing = |_: &mut Window| {};
    let login = || Scenario::new(Map::outpost(MapId(0), Position::new(0.0, 0.0)));

    type Act<'a> = &'a dyn Fn(&mut Window);
    let cases: [(Player, Scenario, Act, Option<usize>, Status); 5] = [
        (plays(forever), field(), &stopped, Some(1), Status::Stopped),
        (
            plays(|_: &Session| panic!("on purpose")),
            field(),
            &nothing,
            Some(1),
            Status::Failed,
        ),
        (
            plays(|_: &Session| Err(Error::Refused("no room".into()))),
            field(),
            &nothing,
            Some(1),
            Status::Failed,
        ),
        (
            plays(|_: &Session| Ok(())),
            field(),
            &broken,
            // Any number can be through before the file is broken
            None,
            Status::Failed,
        ),
        (
            plays(|_: &Session| Ok(())),
            login(),
            &nothing,
            Some(0),
            Status::Failed,
        ),
    ];
    for (index, (bot, scenario, act, runs, status)) in cases.into_iter().enumerate() {
        let sim = scenario.start();
        let mut window = Window::open(bot, &[&sim]);
        window.hub.switch_repeat();
        window.hub.start();
        act(&mut window);
        window.hear_until_end();
        assert_eq!(window.status(), status, "case {index}");
        if let Some(runs) = runs {
            assert_eq!(begun(&window.hub), runs, "case {index}");
        }
    }
}

#[test]
fn the_next_run_waits_too_if_the_user_took_over_at_the_end_of_the_last_one() {
    let sim = field().start();
    let bot = plays(|session: &Session| {
        session.sleep(ms(1_000))?;
        session.send(Command::Move(Position::new(100.0, 0.0)))?;
        session.sleep(ms(5_000))
    });
    let mut window = Window::open(bot, &[&sim]);
    let take_over = Pause::at(&sim, ms(3_000));
    window.hub.switch_repeat();
    window.hub.start();
    take_over.during(|| window.hub.take_over());
    window.hear_until(|hub| begun(hub) == 2);
    window.hear_until(|hub| hub.client().unwrap().status() == Status::YourTurn);
    assert_eq!(sim.commands().len(), 1);
    window.hub.stop();
    window.hear_until_end();
}

#[test]
fn the_choices_of_the_user_reach_the_bot_and_are_kept() {
    let sim = field().start();
    let made: Arc<Mutex<Vec<Choices>>> = Arc::default();
    let seen = made.clone();
    let bot = Player {
        make: Arc::new(move |_, choices| {
            seen.lock().unwrap().push(choices);
            Ok(Box::new(Plays(|_: &Session| Ok(()))))
        }),
        python: None,
    };
    let mut window = Window::open(bot.clone(), &[&sim]);
    let mut teams = Teams::default();
    teams.team_mut(4).unwrap().heroes_mut()[0].name = "Koss".into();
    teams.save(&window.home.0.join("conf/teams.json")).unwrap();
    window.hub.choose_mode(ModeChoice::Normal);
    window.hub.choose_district(DistrictChoice::Polish);
    window.hub.change_allowed(|allowed| allowed.conset = true);
    window.hub.change_items(|items| items.permitted.sell = true);
    let loot = window.home.0.join("conf/loot");
    fs::create_dir_all(&loot).unwrap();
    fs::write(
        loot.join("Mine.json"),
        r#"{"Pick up items": {"Gold": true}, "Sell items": {"Keys": true}}"#,
    )
    .unwrap();
    window.hub.read_bots();
    window.hear_until(|hub| hub.loot_files().len() == 2);
    let is_chosen = |hub: &Hub| hub.loot_files().into_iter().map(|(_, is_chosen)| is_chosen);
    assert_eq!(is_chosen(&window.hub).collect::<Vec<_>>(), [true, false]);
    window.hub.choose_loot_file("Mine");
    window.select_bot("vanquishes/mount_qinkai.json");
    window.hub.choose_variant(Some("Normal mode"));
    window.hub.start();
    window.hear_until_end();
    assert_eq!(window.log()[0], "Mount Qinkai (Normal mode) begins");
    let items = ItemChoices {
        permitted: Permitted {
            sell: true,
            ..Permitted::default()
        },
        ..ItemChoices::default()
    };
    let ticked = |name: &str| [(name.to_owned(), true)];
    let allowed = Allowed {
        conset: true,
        ..Allowed::default()
    };
    let expected = Choices {
        teams,
        allowed,
        items,
        loot_file: "Mine".into(),
        loot: LootRules::new(ticked("Gold")),
        item_rules: InventoryRules::new(ticked("Sell items.Keys")),
        variant: Some("Normal mode".into()),
        ..Choices::new(Districts::One(District::Polish), Difficulty::Normal)
    };
    assert_eq!(*made.lock().unwrap(), [expected]);

    window.hub.switch_repeat();
    let mut window = Window::open_in(window.home, bot, &[&sim]);
    window.hear_until(|hub| !hub.bots().is_empty());
    assert_eq!(window.hub.variant(), Some("Normal mode"));
    // Each bot has its own
    window.select_bot(READY_BOT);
    assert_eq!(window.hub.variant(), None);
    assert_eq!(window.hub.items(), items);
    assert_eq!(is_chosen(&window.hub).collect::<Vec<_>>(), [false, true]);
    assert_eq!(window.hub.mode(), ModeChoice::Normal);
    assert_eq!(window.hub.district(), DistrictChoice::Polish);
    assert_eq!(window.hub.allowed(), allowed);
    assert!(window.hub.repeats());
}

#[test]
fn stop_ends_a_long_wait_at_once() {
    let sim = field().start();
    let bot = plays(|session: &Session| session.sleep(Duration::from_secs(3600)));
    let mut window = Window::open(bot, &[&sim]);
    let pause = Pause::at(&sim, ms(2_000));

    window.hub.start();
    pause.during(|| window.hub.stop());
    assert_eq!(window.status(), Status::Stopping);
    assert!(!window.hub.client().unwrap().can_take_over());
    window.hear_until_end();

    assert_eq!(window.status(), Status::Stopped);
    assert!(now(&sim) <= ms(2_100), "{:?}", now(&sim));
}

#[test]
fn stop_before_the_client_is_open() {
    let sim = field().start();
    let (reach, reached) = mpsc::channel();
    let (go_on, wait) = mpsc::channel::<()>();
    let wait = Mutex::new(wait);
    let bot = Player {
        make: Arc::new(move |_, _| {
            reach.send(()).unwrap();
            wait.lock().unwrap().recv().unwrap();
            Ok(Box::new(Plays(|_: &Session| panic!("the bot was played"))))
        }),
        python: None,
    };
    let mut window = Window::open(bot, &[&sim]);

    window.hub.start();
    reached.recv_timeout(Duration::from_secs(20)).unwrap();
    window.hub.stop();
    go_on.send(()).unwrap();
    window.hear_until_end();
    assert_eq!(window.status(), Status::Stopped);
}

#[test]
fn the_bot_sends_nothing_while_the_user_plays() {
    let sim = field().start();
    let bot = plays(|session: &Session| {
        for _ in 0..20 {
            session.send(Command::Move(Position::new(100.0, 0.0)))?;
            session.sleep(ms(1_000))?;
        }
        Ok(())
    });
    let mut window = Window::open(bot, &[&sim]);
    let take_over = Pause::at(&sim, ms(3_500));
    let release = Pause::at(&sim, ms(60_000));

    window.hub.start();
    take_over.during(|| {
        window.hub.take_over();
        assert!(window.hub.client().unwrap().can_release());
    });
    window.hear_until(|hub| hub.client().unwrap().status() == Status::YourTurn);
    release.during(|| window.hub.release());
    window.hear_until_end();

    assert_eq!(window.status(), Status::Finished);
    assert!(window.log().contains(&"Your turn: the bot waits"));
    assert!(window.log().contains(&"The bot goes on"));
    let sent: Vec<_> = sim.commands().into_iter().map(|(at, _)| at).collect();
    assert_eq!(sent.len(), 20);
    let in_between = sent
        .iter()
        .filter(|at| (ms(3_500)..ms(60_000)).contains(at));
    assert_eq!(in_between.count(), 0);
}

#[test]
fn stop_ends_a_take_over() {
    let sim = field().start();
    let bot = plays(|session: &Session| {
        session.sleep(ms(1_000))?;
        session.send(Command::Move(Position::new(100.0, 0.0)))
    });
    let mut window = Window::open(bot, &[&sim]);
    let take_over = Pause::at(&sim, ms(500));
    let stop = Pause::at(&sim, ms(5_000));

    window.hub.start();
    take_over.during(|| window.hub.take_over());
    stop.during(|| window.hub.stop());
    window.hear_until_end();
    assert_eq!(window.status(), Status::Stopped);
    assert!(sim.commands().is_empty());
}

#[test]
fn a_failed_bot_says_why_and_frees_the_client() {
    let sim = field().start();
    let bot = plays(|session: &Session| {
        session.sleep(ms(7_000))?;
        Err(Error::PartyWiped)
    });
    let mut window = Window::open(bot, &[&sim]);
    window.hub.start();
    window.hear_until_end();

    assert_eq!(window.status(), Status::Failed);
    assert_eq!(
        window.details(),
        "Mount Qinkai, first group: the party was wiped"
    );
    let log = &window.hub.client().unwrap().log;
    let last = log.get(log.len() - 1).unwrap();
    assert_eq!(
        (last.at, last.kind),
        (ms(7_000), Kind::Message(Level::Error))
    );
    assert_eq!(window.hub.why_not_start(), None);
}

#[test]
fn a_crashed_bot_does_not_leave_its_client_running() {
    let sim = field().start();
    let bot = plays(|_: &Session| panic!("on purpose"));
    let mut window = Window::open(bot, &[&sim]);
    window.hub.start();
    window.hear_until_end();
    assert_eq!(window.status(), Status::Failed);
    assert!(window.details().ends_with("crashed: on purpose"));
}

#[test]
fn a_client_that_closes_while_a_bot_reads_it() {
    let sim = demo::scenario()
        .at(ms(4_000), |world| world.close_client())
        .start();
    let mut window = Window::open(player::json(), &[&sim]);
    window.hub.start();
    window.hear_until_end();

    assert_eq!(window.status(), Status::Closed);
    assert_eq!(
        window.details(),
        "Mount Qinkai, first group: the game client was closed"
    );
    // Still there, to read what happened
    window.look_again();
    assert_eq!(
        window.hub.why_not_start(),
        Some("This game client was closed.")
    );
    window.hub.remove_client();
    assert!(window.hub.clients().is_empty());
}

/// A bot that only waits would not notice for a long time.
#[test]
fn a_client_that_closes_while_a_bot_waits() {
    let sim = field().start();
    let bot = plays(|session: &Session| {
        loop {
            session.sleep(ms(1_000))?;
        }
    });
    let mut window = Window::open(bot, &[&sim]);
    window.hub.start();
    sim.world(|world| world.close_client());
    window.look_again();
    window.hear_until_end();
    assert_eq!(window.status(), Status::Closed);
}

/// A bot that waits would not notice it itself.
#[test]
fn a_real_client_that_closes_while_a_bot_waits() {
    let sim = field().start();
    let bot = plays(|session: &Session| {
        loop {
            session.sleep(ms(1_000))?;
        }
    });
    let home = Home::new();
    let (hub, messages) = Hub::new(Parts {
        home: home.0.clone(),
        simulated: Arc::new(SimClients::new()),
        real: Arc::new(SimClients::new().with(Some("Tester"), sim.clone())),
        player: bot,
        fetch: offline(),
    });
    let mut window = Window {
        hub,
        messages,
        real: Arc::default(),
        home,
    };
    window.hear_until(|hub| !hub.bots().is_empty());
    window.select_bot(READY_BOT);
    window.hub.choose_game(GameChoice::Real);
    window.hear_until(|hub| hub.client().is_some());

    window.hub.start();
    window.hear_until(|hub| hub.client().unwrap().status() == Status::Running);
    window.hub.take_over();
    sim.world(|world| world.close_client());
    window.look_again();
    window.hear_until_end();
    assert_eq!(window.status(), Status::Closed);
}

/// A client on which the user can go to another character.
struct Changing {
    character: Mutex<Option<String>>,
    sim: Sim,
}

impl Changing {
    fn choose(&self, character: Option<&str>) {
        *self.character.lock().unwrap() = character.map(str::to_owned);
    }
}

impl Clients for Changing {
    fn list(&self) -> Result<Vec<ClientInfo>> {
        Ok(vec![ClientInfo {
            id: ONE,
            character: self.character.lock().unwrap().clone(),
        }])
    }

    fn open(&self, _: ClientId) -> Result<Box<dyn Game>> {
        Ok(Box::new(self.sim.clone()))
    }
}

/// Seen in the game: the bot went on with the other character.
#[test]
fn a_bot_ends_when_the_user_goes_to_another_character() {
    let bot = plays(|session: &Session| {
        loop {
            session.sleep(ms(1_000))?;
        }
    });
    let clients = Arc::new(Changing {
        character: Mutex::new(Some("Long Ago".into())),
        sim: field().start(),
    });
    let home = Home::new();
    let (hub, messages) = Hub::new(Parts {
        home: home.0.clone(),
        simulated: clients.clone(),
        real: Arc::new(RealGame::default()),
        player: bot,
        fetch: offline(),
    });
    let mut window = Window {
        hub,
        messages,
        real: Arc::default(),
        home,
    };
    window.hear_until(|hub| hub.client().is_some() && !hub.bots().is_empty());
    window.select_bot(READY_BOT);
    window.hub.switch_repeat();

    // The list can be old: a change before the start is none during the run
    clients.choose(Some("First"));
    window.hub.start();
    window.hear_until(|hub| hub.client().unwrap().status() == Status::Running);
    window.look_again();
    // No name can be read for a moment
    clients.choose(None);
    window.look_again();
    clients.choose(Some("First"));
    window.look_again();
    assert_eq!(window.status(), Status::Running);

    clients.choose(Some("Second"));
    window.look_again();
    window.hear_until_end();
    let last = window.log().last().unwrap().to_string();
    assert!(
        last.ends_with("failed: another character was chosen in the game"),
        "{last}"
    );
}

#[test]
fn two_clients_at_once() {
    let (first, second) = (field().start(), field().start());
    let bot = plays(|session: &Session| {
        loop {
            session.sleep(ms(1_000))?;
        }
    });
    let mut window = Window::open(bot, &[&first, &second]);

    window.hub.start();
    window.hub.select_client(TWO);
    assert_eq!(window.hub.why_not_start(), None);
    window.hub.start();
    window.hear_until(|hub| {
        let mut clients = hub.clients().iter();
        clients.all(|client| client.status() == Status::Running)
    });

    window.hub.stop();
    window.hear_until(|hub| !hub.client().unwrap().is_running());
    assert_eq!(window.status_of(TWO), Status::Stopped);
    assert_eq!(window.status_of(ONE), Status::Running);

    window.hub.stop_all();
    window.hear_until_end();
    assert_eq!(window.status_of(ONE), Status::Stopped);
}

/// The list on the left puts neighbours together.
#[test]
fn farms_are_in_the_order_of_what_they_give() {
    let home = Home::new();
    let folder = home.0.join("bots/new");
    fs::create_dir_all(&folder).unwrap();
    for (name, gives) in [
        ("A", "chests"),
        ("B", "weapons"),
        ("C", "chests"),
        ("D", "weapons"),
    ] {
        let bot = format!(
            r#"{{"format": "BotsHub bot", "version": 1, "name": "{name}", "category": "Farms", "gives": ["{gives}"],
            "duration": 1, "start": "here", "party": {{"team": "keep"}}, "actions": [{{"do": "wait", "seconds": 1}}]}}"#
        );
        fs::write(folder.join(format!("{name}.json")), bot).unwrap();
    }
    let found = bots::find(&folder, std::time::UNIX_EPOCH);
    assert!(found.bots.iter().all(|bot| bot.problems.is_empty()));
    let names: Vec<_> = found.bots.iter().map(|bot| bot.name.as_str()).collect();
    assert_eq!(names, ["B", "D", "A", "C"]);
}

#[test]
fn bot_files_in_every_state() {
    let found = bots::find(&samples(), std::time::UNIX_EPOCH);
    let bots: Vec<_> = found
        .bots
        .iter()
        .map(|bot| (bot.category.as_str(), bot.name.as_str(), bot.state))
        .collect();
    assert_eq!(
        bots,
        [
            ("Farms", "Warden", BotState::Python),
            // In the order of the story
            ("Missions", "Zen Daijun", BotState::Planned),
            ("Missions", "Curse of the Nornbear", BotState::Ready),
            ("Vanquish", "Mount Qinkai", BotState::Ready),
            ("Vanquish", "Mount Qinkai, first group", BotState::Ready),
            ("With mistakes", "misspelled", BotState::Mistakes),
        ]
    );
    let places = |index: usize| {
        let problems = found.bots[index].problems.iter();
        let places = problems.map(|problem| (problem.line, problem.place.as_str()));
        places.collect::<Vec<_>>()
    };
    assert_eq!(found.bots[3].variants, ["Normal mode"]);
    assert_eq!(places(5), [(Some(7), "start"), (Some(10), "actions[0].at")]);
}

#[test]
fn finds_the_folder_with_the_bots() {
    let home = Home::new();
    let program = home.0.join("target/debug/rust4gw");
    let elsewhere = home.0.join("elsewhere");
    fs::create_dir_all(elsewhere.join("bots")).unwrap();
    // Started with a double click, where it was built
    let here = home.0.join("target/debug");
    assert_eq!(bots::home_of(&program, here), home.0);
    // From a folder with other bots
    assert_eq!(bots::home_of(&program, elsewhere.clone()), elsewhere);
    // The bots that lie next to the program come first
    let beside = home.0.join("rust4gw");
    assert_eq!(bots::home_of(&beside, elsewhere), home.0);
}

#[test]
fn a_missing_bots_folder_says_where_bots_belong() {
    let home = Home::new();
    let bots = home.0.join("bots");
    fs::remove_dir_all(&bots).unwrap();
    let mut window = Window::open_in(home, player::json(), &[]);
    window.hear_until(|hub| {
        hub.bots_note()
            .is_some_and(|note| !note.contains("Reading"))
    });
    assert_eq!(
        window.hub.bots_note(),
        Some(format!("No bots in {}.", bots.display()))
    );
}

#[test]
fn only_a_ready_bot_can_be_started() {
    let sim = field().start();
    let mut window = Window::open(player::json(), &[&sim]);
    for (bot, reason) in [
        ("farms/misspelled.json", "The bot file has mistakes."),
        (
            "farms/warden.json",
            "Python bots need the program gw-python next to this one.",
        ),
        ("missions/zen_daijun.json", "No bot plays this mission yet."),
        ("gone.json", "Choose a bot."),
    ] {
        window.select_bot(bot);
        assert_eq!(window.hub.why_not_start(), Some(reason), "{bot}");
        window.hub.start();
        assert_eq!(window.status(), Status::Free, "{bot}");
    }
    window.select_bot("missions/curse_of_the_nornbear.json");
    assert_eq!(window.hub.why_not_start(), None);
}

#[test]
fn a_file_that_was_broken_after_the_list_was_made() {
    let sim = field().start();
    let mut window = Window::open(player::json(), &[&sim]);
    fs::copy(
        samples().join("farms/misspelled.json"),
        window.home.0.join("bots").join(READY_BOT),
    )
    .unwrap();
    window.hub.start();
    window.hear_until_end();
    assert_eq!(window.status(), Status::Failed);
    assert!(
        window.log()[0].contains(":7: start: "),
        "{:?}",
        window.log()
    );
    assert!(sim.commands().is_empty());
}

#[test]
fn a_running_game_is_found_without_asking_for_it() {
    let sim = field().start();
    let mut window = Window::open(player::json(), &[&sim]);
    assert_eq!(window.real.looked.load(Ordering::SeqCst), 0);
    window.hub.choose_game(GameChoice::Real);
    window.hear_until(|hub| hub.client().is_some());
    assert_eq!(window.hub.clients()[0].name(), "Real One");

    // Also when the program starts the next time, and again later
    let mut window = Window::open_in(window.home, player::json(), &[&sim]);
    assert_eq!(window.hub.game_choice(), GameChoice::Real);
    window.hear_until(|hub| !hub.bots().is_empty() && hub.client().is_some());
    window.look_again();
    assert_eq!(window.real.looked.load(Ordering::SeqCst), 2);
    window.select_bot(READY_BOT);
    assert_eq!(window.hub.why_not_start(), None);
    // Looking only reads
    assert!(sim.commands().is_empty());
}

#[test]
fn the_game_cannot_be_changed_while_a_bot_runs() {
    let sim = field().start();
    let bot = plays(|session: &Session| {
        loop {
            session.sleep(ms(1_000))?;
        }
    });
    let mut window = Window::open(bot, &[&sim]);
    window.hub.start();
    window.hub.choose_game(GameChoice::Real);
    assert_eq!(window.hub.game_choice(), GameChoice::Simulated);
    window.hub.stop();
    window.hear_until_end();
}

#[test]
fn the_last_bot_is_selected_again() {
    let sim = field().start();
    let mut window = Window::open(plays(|_: &Session| Ok(())), &[&sim]);
    window.hub.start();
    window.hear_until_end();

    let mut window = Window::open_in(window.home, player::json(), &[&sim]);
    window.hear_until(|hub| !hub.bots().is_empty());
    assert_eq!(
        window.hub.bot().map(|bot| bot.name.as_str()),
        Some("Mount Qinkai, first group")
    );
}

#[test]
fn broken_settings_are_reported_and_the_simulated_game_is_used() {
    let home = Home::new();
    fs::create_dir(home.0.join("conf")).unwrap();
    fs::write(home.0.join("conf/window.json"), r#"{"game": "both"}"#).unwrap();
    let window = Window::open_in(home, player::json(), &[]);
    assert_eq!(window.hub.game_choice(), GameChoice::Simulated);
    let problem = window.hub.settings_problem().unwrap();
    assert!(problem.contains("window.json"), "{problem}");
}

#[test]
fn a_long_log_drops_its_oldest_lines() {
    let mut log = Log::default();
    for number in 0..5_003 {
        log.add(Duration::ZERO, Kind::Begin, number.to_string());
    }
    assert_eq!((log.len(), log.dropped()), (5_000, 3));
    assert_eq!(log.get(0).unwrap().text, "3");
}

// Campaigns

const GATE: MapId = MapId(389);
const QINKAI: MapId = MapId(200);

impl Home {
    /// Puts a step into the folder of the campaigns.
    fn with_step(self, name: &str, actions: &str) -> Self {
        let folder = self.0.join("bots/campaign");
        fs::create_dir_all(&folder).unwrap();
        let text = format!(
            r#"{{"format": "BotsHub campaign step", "start": "ASPENWOOD_GATE_LUXON", "actions": [{actions}]}}"#
        );
        fs::write(folder.join(name), text).unwrap();
        self
    }
}

/// The outpost where the steps begin, and the field behind it.
fn campaign_game() -> Scenario {
    let ground = || Ground::drawn(&["###############"; 5]);
    let start = Position::new(500.0, 500.0);
    let gate = Map::outpost(GATE, start).ground(ground());
    let player = Character::new().professions(Profession::Mesmer, None);
    Scenario::new(gate.exit(Position::new(2_900.0, 500.0), QINKAI, start))
        .player(player)
        .map(Map::explorable(QINKAI, start).ground(ground()))
}

const LEAVE: &str = r#"{"do": "exit", "at": [2900, 500], "map": "MOUNT_QINKAI"}"#;
const NO_WAY: &str = r#"{"do": "wait_map", "map": "CAVALON", "seconds": 5}"#;

/// Two steps are there and the campaign is selected.
fn campaign_window(second: &str, sims: &[&Sim]) -> Window {
    let home = Home::new()
        .with_step("0001_EotN_All_First.json", LEAVE)
        .with_step("0002_EotN_All_Second.json", second);
    let mut window = Window::open_in(home, player::json(), sims);
    window.hear_until(|hub| hub.client().is_some() && !hub.bots().is_empty());
    window.select_bot("campaign/EotN");
    window
}

/// Whether each step is done and whether it is the next one.
fn steps(window: &Window) -> Vec<(bool, bool)> {
    let steps = window.hub.steps().into_iter();
    steps.map(|step| (step.is_done, step.is_next)).collect()
}

#[test]
fn a_campaign_is_played_to_its_end_and_not_again() {
    let sim = campaign_game().start();
    let second = campaign_game().start();
    let mut window = campaign_window(LEAVE, &[&sim, &second]);
    let bot = window.hub.bot().unwrap();
    assert_eq!((&*bot.category, bot.state), ("Campaign", BotState::Ready));
    let labels: Vec<_> = window
        .hub
        .steps()
        .into_iter()
        .map(|step| step.label)
        .collect();
    assert_eq!(labels, ["0001 · First", "0002 · Second"]);
    assert_eq!(steps(&window), [(false, true), (false, false)]);

    window.hub.switch_repeat();
    window.hub.start();
    window.hear_until_end();
    assert_eq!(window.status(), Status::Finished, "{:?}", window.log());
    assert_eq!(begun(&window.hub), 1);
    // The next time it begins with the first one
    assert_eq!(steps(&window), [(true, true), (true, false)]);
    // Another character has done nothing yet
    window.hub.select_client(TWO);
    assert_eq!(steps(&window), [(false, true), (false, false)]);
}

#[test]
fn a_failed_step_is_the_next_one_until_the_user_says_otherwise() {
    let sim = campaign_game().start();
    let mut window = campaign_window(NO_WAY, &[&sim]);
    window.hub.start();
    // Not in the middle of a run, which writes it too
    window.hub.go_on_with(2);
    window.hub.clear_checkmarks();
    assert!(!window.hub.asks_to_clear());
    window.hear_until_end();
    assert_eq!(window.status(), Status::Failed);
    assert_eq!(steps(&window), [(true, false), (false, true)]);

    window.hub.go_on_with(1);
    assert_eq!(steps(&window), [(true, true), (false, false)]);

    // Asked first
    window.hub.clear_checkmarks();
    assert!(window.hub.asks_to_clear());
    assert_eq!(steps(&window), [(true, true), (false, false)]);
    // Looking for clients in between changes nothing
    window.look_again();
    window.hub.clear_checkmarks();
    assert!(!window.hub.asks_to_clear());
    assert_eq!(steps(&window), [(false, true), (false, false)]);
}

#[test]
fn a_campaign_needs_a_character() {
    let sim = campaign_game().start();
    let home = Home::new().with_step("0001_EotN_All_First.json", LEAVE);
    let nobody = SimClients::new().with(None, sim.clone());
    let (hub, messages) = Hub::new(Parts {
        home: home.0.clone(),
        simulated: Arc::new(nobody),
        real: Arc::new(RealGame::default()),
        player: player::json(),
        fetch: offline(),
    });
    let mut window = Window {
        hub,
        messages,
        real: Arc::default(),
        home,
    };
    window.hear_until(|hub| hub.client().is_some() && !hub.bots().is_empty());
    window.select_bot("campaign/EotN");
    let reason = window.hub.why_not_start().unwrap();
    assert!(reason.contains("character"), "{reason}");
}

#[test]
fn steps_that_cannot_be_played_say_why() {
    let home = Home::new()
        .with_step("0001_EotN_All_First.json", LEAVE)
        .with_step("0002_EotN_All_Second.json", r#"{"do": "danse"}"#)
        .with_step("My step.json", LEAVE);
    let found = bots::find(&home.0.join("bots/campaign"), std::time::UNIX_EPOCH);
    let states: Vec<_> = found
        .bots
        .iter()
        .map(|bot| (&*bot.name, bot.state))
        .collect();
    let bad = BotState::Mistakes;
    assert_eq!(states, [("EotN", bad), ("My step", bad)]);
    let problems = &found.bots[0].problems;
    assert_eq!(problems.len(), 1);
    assert!(problems[0].file.ends_with("0002_EotN_All_Second.json"));
    assert!(found.bots[1].problems[0].reason.contains("name"));
}

#[test]
fn a_campaign_stops_after_the_chosen_step_and_plays_the_chosen_side() {
    let sim = campaign_game().start();
    let home = Home::new()
        .with_step("0001_Factions_All_First.json", LEAVE)
        .with_step("0002_Factions_Kurzick_Kurzick side.json", LEAVE)
        .with_step("0002_Factions_Luxon_Luxon side.json", NO_WAY)
        .with_step("0003_Factions_All_Third.json", NO_WAY);
    let mut window = Window::open_in(home, player::json(), &[&sim]);
    window.hear_until(|hub| hub.client().is_some() && !hub.bots().is_empty());
    window.select_bot("campaign/Factions");
    assert_eq!(window.hub.side(), Some(Side::default()));
    window.hub.choose_side(Side::Kurzick);
    window.hub.switch_last_step(1);
    window.hub.switch_last_step(2);
    window.hub.start();
    window.hear_until_end();
    assert_eq!(window.status(), Status::Finished, "{:?}", window.log());
    let shown = |window: &Window| -> Vec<_> {
        let steps = window.hub.steps().into_iter();
        steps
            .map(|step| (step.is_done, step.is_next, step.is_last))
            .collect()
    };
    // The step of the other side is not there
    let expected = [
        (true, false, false),
        (true, false, true),
        (false, true, false),
    ];
    assert_eq!(shown(&window), expected);

    // Chosen again, it does not stop there. The choice is kept
    window.hub.switch_last_step(2);
    let mut window = Window::open_in(window.home, player::json(), &[&sim]);
    window.hear_until(|hub| hub.client().is_some() && !hub.bots().is_empty());
    window.select_bot("campaign/Factions");
    assert_eq!(window.hub.side(), Some(Side::Kurzick));
    assert!(shown(&window).iter().all(|(.., is_last)| !is_last));
}

#[test]
fn what_comes_after_the_first_part_of_a_campaign_is_chosen_and_played() {
    let home = Home::new()
        .with_step("0001_Factions_All_Young.json", LEAVE)
        .with_step("0003_Factions_All_Old.json", LEAVE)
        .with_step("0001_EotN_All_North.json", LEAVE)
        .with_step("0001_Other_All_Of the user.json", LEAVE);
    let end = r#"{"format": "BotsHub campaign step",
        "first_part": {"name": "To the gate", "home": "ASPENWOOD_GATE_LUXON", "guests_begin": 1}}"#;
    fs::write(home.0.join("bots/campaign/0002_Factions_All_End.json"), end).unwrap();
    let sim = campaign_game().start();
    let mut window = Window::open_in(home, player::json(), &[&sim]);
    window.hear_until(|hub| hub.client().is_some() && !hub.bots().is_empty());
    window.select_bot("campaign/EotN");
    assert_eq!(window.hub.first_part(), None);
    window.select_bot("campaign/Factions");
    assert_eq!(window.hub.first_part(), Some("To the gate"));
    let steps = window.hub.steps().into_iter();
    let parts: Vec<_> = steps.map(|step| step.part).collect();
    let parts: Vec<_> = parts.iter().map(Option::as_deref).collect();
    let expected = [Some("Part 1: To the gate"), None, Some("Part 2: the rest")];
    assert_eq!(parts, expected);

    // At first nothing changes for who chooses nothing
    let stories = |window: &Window| -> Vec<_> {
        let stories = window.hub.other_campaigns().into_iter();
        stories
            .map(|it| (it.label, it.is_chosen, it.is_complete))
            .collect()
    };
    assert_eq!(stories(&window), [("Eye of the North", false, false)]);
    assert!(window.hub.wants_rest());

    window.hub.switch_story("EotN");
    window.hub.switch_rest();
    window.hub.start();
    window.hear_until_end();
    assert_eq!(window.status(), Status::Finished, "{:?}", window.log());
    let mut window = Window::open_in(window.home, player::json(), &[&sim]);
    window.hear_until(|hub| hub.client().is_some() && !hub.bots().is_empty());
    window.select_bot("campaign/Factions");
    assert_eq!(stories(&window), [("Eye of the North", true, true)]);
    assert!(!window.hub.wants_rest());
    let steps = window.hub.steps().into_iter();
    let done: Vec<_> = steps.map(|step| (step.is_done, step.is_next)).collect();
    assert_eq!(done, [(true, false), (true, false), (false, true)]);
}

#[test]
fn what_becomes_of_a_new_character_is_chosen_for_factions_and_kept() {
    // The quests of the headmaster of a Ritualist lead out, and those of a Monk nowhere
    let home = Home::new()
        .with_step("0001_Factions_Ritualist_Quin.json", NO_WAY)
        .with_step("0001_Factions_Monk_Amara.json", LEAVE)
        .with_step("0001_EotN_All_First.json", LEAVE);
    std::fs::write(
        home.0.join("bots/campaign/0002_Factions_All_Second.json"),
        r#"{"format": "BotsHub campaign step", "version": 1, "as_second_class": 1}"#,
    )
    .unwrap();
    let sim = campaign_game().start();
    let mut window = Window::open_in(home, player::json(), &[&sim]);
    window.hear_until(|hub| hub.client().is_some() && !hub.bots().is_empty());
    window.select_bot("campaign/EotN");
    assert_eq!((window.hub.growing(), window.hub.side()), (None, None));
    window.select_bot("campaign/Factions");
    let steps = window.hub.steps().into_iter();
    let labels: Vec<_> = steps.map(|step| step.label).collect();
    let of_classes = ["0001 · Amara (Monk)", "0001 · Quin (Ritualist)"];
    assert_eq!(labels, [of_classes[0], of_classes[1], "0002 · Second"]);
    // As many say so as the user has to change nothing
    let usual = window.hub.growing().unwrap();
    assert!(usual.second.is_none() && usual.quick_heroes && !usual.side_quests);
    window.hub.change_growing(|growing| {
        growing.second = Some(Profession::Monk);
        growing.mercenaries = false;
    });
    window.hub.start();
    window.hear_until_end();
    assert_eq!(window.status(), Status::Finished, "{:?}", window.log());
    assert_ne!(
        sim.map().unwrap().id,
        campaign_game().start().map().unwrap().id
    );

    let mut window = Window::open_in(window.home, player::json(), &[&sim]);
    window.hear_until(|hub| hub.client().is_some() && !hub.bots().is_empty());
    window.select_bot("campaign/Factions");
    let now = window.hub.growing().unwrap();
    assert_eq!(
        (now.second, now.mercenaries),
        (Some(Profession::Monk), false)
    );
}

#[test]
fn what_would_happen_to_the_items_is_shown_and_nothing_is_done() {
    let sim = field().carries(Stuff::lockpicks(3)).start();
    let home = Home::new();
    let (hub, messages) = Hub::new(Parts {
        home: home.0.clone(),
        simulated: Arc::new(SimClients::new()),
        // It only reads, so it is allowed there before bots are
        real: Arc::new(SimClients::new().with(Some("Tester"), sim.clone())),
        player: player::json(),
        fetch: offline(),
    });
    let mut window = Window {
        hub,
        messages,
        real: Arc::default(),
        home,
    };
    assert!(!window.hub.can_show_items());
    window.hub.choose_game(GameChoice::Real);
    window.hear_until(|hub| hub.client().is_some());
    window.hub.show_items();
    assert!(!window.hub.can_show_items());
    window.hear_until(Hub::can_show_items);
    let lockpicks = window
        .log()
        .into_iter()
        .filter(|line| line.contains("Lockpick"));
    assert_eq!(lockpicks.count(), 1, "{:?}", window.log());
    assert_eq!(sim.commands(), []);

    // An error is said, and it can be tried again
    sim.world(|world| world.close_client());
    window.hub.show_items();
    window.hear_until(Hub::can_show_items);
    assert!(
        window
            .log()
            .last()
            .unwrap()
            .contains("could not be looked at")
    );
}

#[test]
fn a_run_is_written_to_a_file_only_if_the_user_wants_it() {
    let sim = field().start();
    let bot = plays(|session: &Session| {
        session.info("Tester 0 has arrived");
        session.sleep(ms(1_000))
    });
    let mut window = Window::open(bot, &[&sim]);
    window.hub.start();
    window.hear_until_end();
    let folder = window.home.0.join("logs/runs");
    assert!(!folder.exists());

    window.hub.switch_run_log();
    window.hub.start();
    window.hear_until_end();
    let files: Vec<_> = fs::read_dir(&folder).unwrap().collect();
    assert_eq!(files.len(), 1);
    let written = fs::read_to_string(files[0].as_ref().unwrap().path()).unwrap();
    let texts: Vec<_> = written.lines().map(|line| line[14..].trim()).collect();
    let expected = [
        "RUN      Mount Qinkai, first group",
        "BEGIN",
        "MAP      1 Gladiators Arena",
        "INFO     <character> has arrived",
        "END      finished",
    ];
    assert_eq!(texts, expected);
}

/// Another program than this one: the test below starts it as if it was `gw-python`.
#[test]
#[ignore = "only started by another test"]
fn pretends_to_be_gw_python() {
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).unwrap();
    let Told::Start(start) = serde_json::from_str(&line).unwrap() else {
        panic!("no start: {line}");
    };
    println!();
    let step = Said::Step {
        number: 1,
        total: 2,
        name: "Boss".into(),
    };
    let is_right = start.game == Played::Simulated
        && start.client == 2
        // Its own options, and not the shared ones
        && (start.mode, start.items.permitted.store) == (Difficulty::Normal, true)
        && start.bot.ends_with("bots/farms/warden.json");
    let end = match is_right {
        true => End::Finished,
        false => End::Failed { reason: line },
    };
    for said in [Said::Began, step, Said::Ended(end)] {
        println!("{}", serde_json::to_string(&said).unwrap());
    }
    process::exit(0);
}

#[test]
fn a_python_bot_is_played_by_its_program() {
    let mut python = Program::new(env::current_exe().unwrap());
    let name = "tests::pretends_to_be_gw_python";
    let arguments = ["--ignored", "--exact", name, "--nocapture"];
    python.arguments = arguments.map(Into::into).to_vec();
    let player = Player {
        python: Some(python),
        ..player::json()
    };
    let sims = [field().start(), field().start()];
    let mut window = Window::open(player, &[&sims[0], &sims[1]]);
    window.select_bot("farms/warden.json");
    window.hub.choose_own_options(true);
    window.hub.change_own_options(true);
    window.hub.choose_mode(ModeChoice::Normal);
    window
        .hub
        .change_items(|items| items.permitted.store = true);
    window.hub.select_client(TWO);
    assert_eq!(window.hub.why_not_start(), None);
    window.hub.start();
    window.hear_until_end();
    let log = window.log();
    let begins = log.iter().position(|line| *line == "Warden begins");
    assert_eq!(
        log[begins.unwrap()..],
        ["Warden begins", "Step 1 of 2: Boss", "Warden finished"]
    );
    assert_eq!(window.status(), Status::Finished);
}

/// As the Zaishen Bot does it, which plays other bots.
#[test]
fn a_bot_can_have_a_python_bot_played_by_its_program() {
    let mut python = Program::new(env::current_exe().unwrap());
    let name = "tests::pretends_to_be_gw_python";
    let arguments = ["--ignored", "--exact", name, "--nocapture"];
    python.arguments = arguments.map(Into::into).to_vec();
    let player = Player {
        make: Arc::new(|_, choices| {
            Ok(Box::new(Plays(move |session: &Session| {
                let scripts = choices.scripts.clone().unwrap();
                scripts.play(Path::new("bots/farms/warden.json"), &choices, session)
            })))
        }),
        python: Some(python),
    };
    let sims = [field().start(), field().start()];
    let mut window = Window::open(player, &[&sims[0], &sims[1]]);
    window.hub.choose_mode(ModeChoice::Normal);
    window
        .hub
        .change_items(|items| items.permitted.store = true);
    window.hub.select_client(TWO);
    window.hub.start();
    window.hear_until_end();
    assert!(
        window.log().contains(&"Step 1 of 2: Boss"),
        "{:?}",
        window.log()
    );
    assert_eq!(window.status(), Status::Finished);
}

/// The party of the first character.
const PARTY: u32 = 77;

/// Two characters in one outpost. The second one is invited to the party of the first.
fn pair() -> (Sim, Sim) {
    let leader = field().party_id(PARTY).login_number(9).friend("Tester 1");
    (leader.start(), field().invited_by(PARTY).start())
}

/// The game of the test stands still when nothing plays, so that this has not taken effect yet.
fn last_sent(sim: &Sim) -> Command {
    sim.commands().pop().unwrap().1
}

#[test]
fn a_client_follows_another_one_without_drawing_until_it_is_stopped() {
    let (leader, follower) = pair();
    let mut window = Window::open(player::json(), &[&leader, &follower]);
    window.hub.switch_hide_followers();
    window.hub.select_client(TWO);
    assert_eq!(window.hub.leaders(), [(ONE, "Tester 0".to_owned())]);

    let pause = Pause::at(&follower, ms(20_000));
    window.hub.follow(ONE);
    pause.during(|| {});
    window.hear_until(|hub| hub.client().unwrap().status() == Status::Running);
    assert_eq!(window.details(), "Follow Tester 0");
    assert!(!follower.world(|world| world.is_drawn()));
    assert!(
        follower
            .commands()
            .iter()
            .any(|(_, sent)| *sent == Command::AcceptInvite(PARTY))
    );
    // The leader is only read, and sees who follows it. It cannot follow its follower
    assert!(leader.commands().is_empty());
    window.hub.select_client(ONE);
    assert_eq!(window.hub.followers(), ["Tester 1"]);
    assert_eq!(window.hub.leaders(), []);

    window.hub.select_client(TWO);
    window.hub.stop();
    window.hear_until_end();
    assert_eq!(window.status(), Status::Stopped);
    assert_eq!(last_sent(&follower), Command::SetRendering(true));
    window.hub.select_client(ONE);
    assert!(window.hub.followers().is_empty());
    assert!(!window.hub.can_invite());
}

#[test]
fn the_game_is_shown_again_when_following_ends_by_itself() {
    let (leader, follower) = pair();
    // The game of the leader is closed after a while
    follower.world(|world| {
        let leader = leader.clone();
        world.after(ms(20_000), move |_| {
            leader.world(|world| world.close_client());
        });
    });
    let mut window = Window::open(player::json(), &[&leader, &follower]);
    window.hub.switch_hide_followers();
    // Never follows again by itself
    window.hub.switch_repeat();
    window.hub.select_client(TWO);
    window.hub.follow(ONE);
    window.hear_until_end();
    // It is the leader that is gone, and not this one
    assert_eq!(window.status_of(TWO), Status::Failed);
    let details = window.details();
    assert!(details.contains("Tester 0 was closed"), "{details}");
    assert_eq!(last_sent(&follower), Command::SetRendering(true));
}

#[test]
fn followers_are_invited_by_the_button_and_known_to_the_bot() {
    let (leader, follower) = pair();
    let seen: Arc<Mutex<Vec<Vec<String>>>> = Arc::default();
    let made = seen.clone();
    let bot = Player {
        make: Arc::new(move |_, choices| {
            made.lock().unwrap().push(choices.followers);
            Ok(Box::new(Plays(|_: &Session| Ok(()))))
        }),
        python: None,
    };
    let mut window = Window::open(bot, &[&leader, &follower]);
    window.hub.invite();
    assert!(!window.hub.is_anything_running());
    window.hub.select_client(TWO);
    window.hub.follow(ONE);

    window.hub.select_client(ONE);
    window.hub.invite();
    window.hear_until(|hub| !hub.client().unwrap().is_running());
    assert_eq!(window.status(), Status::Finished);
    assert_eq!(leader.party().unwrap().players, 2);

    window.hub.start();
    window.hear_until(|hub| !hub.client().unwrap().is_running());
    assert_eq!(*seen.lock().unwrap(), [["Tester 1"]]);
    window.hub.stop_all();
    window.hear_until_end();
}

#[test]
fn a_game_is_started_once_and_shows_up_in_the_list() {
    let sim = field().start();
    let mut window = Window::open(player::json(), &[&sim]);
    let (good, bad) = (
        PathBuf::from("second/Gw.exe"),
        PathBuf::from("broken/Gw.exe"),
    );
    window.hub.add_game("second/Launcher.exe".into());
    assert!(window.hub.games().is_empty());
    assert!(window.hub.start_problem().is_some());
    window.hub.add_game(good.clone());
    window.hub.add_game(good.clone());
    window.hub.add_game(bad.clone());
    assert_eq!(window.hub.games(), [good.clone(), bad.clone()]);

    window.hub.start_game(&bad);
    window.hear_until(|hub| hub.start_problem().is_some());
    assert_eq!(window.hub.game_state(&bad), GameState::Closed);

    window.hub.choose_login(&good, LoginChoice::Portal);
    window.hub.start_game(&good);
    // One after the other
    assert!(!window.hub.can_start_game(&bad));
    window.hear_until(|hub| hub.game_state(&good) == GameState::Open);
    window.hear_until(|hub| hub.client().is_some());
    assert_eq!(window.hub.game_choice(), GameChoice::Real);
    window.hub.start_game(&good);
    window.look_again();
    assert_eq!(
        *window.real.started.lock().unwrap(),
        [(good.clone(), Login::Portal)]
    );

    let window = Window::open_in(window.home, player::json(), &[&sim]);
    assert_eq!(window.hub.login(&good), LoginChoice::Portal);
    assert_eq!(window.hub.login(&bad), LoginChoice::Normal);
}

#[test]
fn a_bot_can_ask_for_its_recording() {
    let home = Home::new();
    let file = home.0.join("bots").join(READY_BOT);
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replacen('{', r#"{"record": true, "#, 1)).unwrap();
    let sim = Scenario::new(Map::explorable(MapId(1), Position::new(0.0, 0.0))).start();
    let bot = plays(|session: &Session| session.sleep(ms(1_000)));
    let mut window = Window::open_in(home, bot, &[&sim]);
    window.hear_until(|hub| hub.client().is_some() && !hub.bots().is_empty());
    window.select_bot(READY_BOT);
    assert!(!window.hub.records_runs());
    window.hub.start();
    window.hear_until_end();
    let files = fs::read_dir(window.home.0.join("logs/recordings")).unwrap();
    assert_eq!(files.count(), 1);
}

#[test]
fn a_run_is_recorded_only_if_the_user_wants_it() {
    let sim = Scenario::new(Map::explorable(MapId(1), Position::new(0.0, 0.0))).start();
    let bot = plays(|session: &Session| {
        session.info("Tester 0 has arrived");
        session.sleep(ms(1_000))
    });
    let mut window = Window::open(bot, &[&sim]);
    window.hub.start();
    window.hear_until_end();
    let folder = window.home.0.join("logs/recordings");
    assert!(!folder.exists());

    window.hub.switch_recording();
    window.hub.start();
    window.hear_until_end();
    let files: Vec<_> = fs::read_dir(&folder).unwrap().collect();
    assert_eq!(files.len(), 1);
    let written = fs::read_to_string(files[0].as_ref().unwrap().path()).unwrap();
    let lines = written
        .lines()
        .map(|line| serde_json::from_str(line).unwrap());
    let lines: Vec<serde_json::Value> = lines.collect();
    let of = |kind| lines.iter().filter(move |line| line["is"] == kind);
    assert_eq!(lines[0]["bot"], "Mount Qinkai, first group");
    assert_eq!(of("map").count(), 1);
    // The recorder may warn before that: it looks in real time, but the simulated game stands still until the bot waits
    let mut said = of("message").filter(|line| line["level"] == "info");
    assert_eq!(said.next().unwrap()["text"], "<character> has arrived");
    assert!(of("places").count() > 0);
    let last = lines.last().unwrap();
    assert_eq!(
        (&last["is"], &last["error"]),
        (&"end".into(), &serde_json::Value::Null)
    );
    // The database is only changed by hand
    assert!(!window.home.0.join("world").exists());
}
