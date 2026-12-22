//! The window without its window: bots run on their workers and on the simulated game, and the clock of the simulated game
//! decides when a button is pressed.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use std::{env, fs, process, thread};

use async_channel::{Receiver, TryRecvError};
use gw_core::{
    Bot, ClientId, ClientInfo, Clients, Command, Error, Game, Level, MapId, Position, Result,
    Session,
};
use gw_sim::{Map, Scenario, Sim, SimClients, ms};

use crate::bots::{self, BotState};
use crate::hub::{Hub, Parts, Status};
use crate::log::Log;
use crate::player::{self, Player};
use crate::settings::GameChoice;
use crate::worker::Message;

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
        for folder in ["vanquishes", "farms"] {
            let to = home.join("bots").join(folder);
            fs::create_dir_all(&to).unwrap();
            for file in fs::read_dir(samples().join(folder)).unwrap() {
                let file = file.unwrap();
                fs::copy(file.path(), to.join(file.file_name())).unwrap();
            }
        }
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
}

/// A bot made from a function.
struct Plays<F>(F);

impl<F: Fn(&Session) -> Result<()> + Send> Bot for Plays<F> {
    fn run(&self, session: &Session) -> Result<()> {
        self.0(session)
    }
}

fn plays<F>(run: F) -> Player
where
    F: Fn(&Session) -> Result<()> + Clone + Send + Sync + 'static,
{
    Player {
        make: Arc::new(move |_| Ok(Box::new(Plays(run.clone())))),
        plays_real_game: false,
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
    let sim = field().start();
    let mut window = Window::open(player::stand_in(), &[&sim]);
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
    assert!(window.log().contains(&"Step 8 of 8: go to 0, 0"));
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
        make: Arc::new(move |_| {
            reach.send(()).unwrap();
            wait.lock().unwrap().recv().unwrap();
            Ok(Box::new(Plays(|_: &Session| panic!("the bot was played"))))
        }),
        plays_real_game: false,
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
    assert_eq!((last.at, last.level), (ms(7_000), Level::Error));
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
    let sim = field().at(ms(4_000), |world| world.close_client()).start();
    let mut window = Window::open(player::stand_in(), &[&sim]);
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

/// The real game is not looked at on its own, but it has to be while a bot plays on it.
#[test]
fn a_real_client_that_closes_while_a_bot_waits() {
    let sim = field().start();
    let mut bot = plays(|session: &Session| {
        loop {
            session.sleep(ms(1_000))?;
        }
    });
    bot.plays_real_game = true;
    let home = Home::new();
    let (hub, messages) = Hub::new(Parts {
        home: home.0.clone(),
        simulated: Arc::new(SimClients::new()),
        real: Arc::new(SimClients::new().with(Some("Tester"), sim.clone())),
        player: bot,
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
    window.hub.look_for_clients();
    window.hear_until(|hub| hub.client().is_some());

    window.hub.start();
    window.hear_until(|hub| hub.client().unwrap().status() == Status::Running);
    window.hub.take_over();
    sim.world(|world| world.close_client());
    window.look_again();
    window.hear_until_end();
    assert_eq!(window.status(), Status::Closed);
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
            ("Vanquish", "Mount Qinkai", BotState::NotBuiltYet),
            ("Vanquish", "Mount Qinkai, first group", BotState::Ready),
            ("With mistakes", "misspelled", BotState::Mistakes),
        ]
    );
    let places = |index: usize| {
        let problems = found.bots[index].problems.iter();
        let places = problems.map(|problem| (problem.line, problem.place.as_str()));
        places.collect::<Vec<_>>()
    };
    assert_eq!(places(1), [(Some(11), "faction"), (Some(13), "fight.loot")]);
    assert_eq!(places(3), [(Some(7), "start"), (Some(10), "actions[0].at")]);
}

#[test]
fn a_missing_bots_folder_says_where_bots_belong() {
    let home = Home::new();
    let bots = home.0.join("bots");
    fs::remove_dir_all(&bots).unwrap();
    let mut window = Window::open_in(home, player::stand_in(), &[]);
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
    let mut window = Window::open(player::stand_in(), &[&sim]);
    for (bot, reason) in [
        ("farms/misspelled.json", "The bot file has mistakes."),
        (
            "vanquishes/mount_qinkai.json",
            "The bot uses parts that are not built yet.",
        ),
        ("farms/warden.json", "Python bots are not available yet."),
        ("gone.json", "Choose a bot."),
    ] {
        window.select_bot(bot);
        assert_eq!(window.hub.why_not_start(), Some(reason), "{bot}");
        window.hub.start();
        assert_eq!(window.status(), Status::Free, "{bot}");
    }
}

#[test]
fn a_file_that_was_broken_after_the_list_was_made() {
    let sim = field().start();
    let mut window = Window::open(player::stand_in(), &[&sim]);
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
fn the_real_game_is_only_touched_on_request() {
    let sim = field().start();
    let mut window = Window::open(player::stand_in(), &[&sim]);
    window.hub.choose_game(GameChoice::Real);
    assert!(window.hub.clients().is_empty());
    window.hub.tick();

    // Neither does the program look at it when it starts the next time
    let Window { real, home, .. } = window;
    assert_eq!(real.looked.load(Ordering::SeqCst), 0);
    let mut window = Window::open_in(home, player::stand_in(), &[&sim]);
    assert_eq!(window.hub.game_choice(), GameChoice::Real);
    window.hear_until(|hub| !hub.bots().is_empty());
    window.hub.tick();
    assert_eq!(window.real.looked.load(Ordering::SeqCst), 0);

    window.hub.look_for_clients();
    window.hear_until(|hub| hub.client().is_some());
    assert_eq!(window.hub.clients()[0].name(), "Real One");
    window.select_bot(READY_BOT);
    assert_eq!(
        window.hub.why_not_start(),
        Some("This version plays bots only on the simulated game.")
    );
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
    let mut window = Window::open(player::stand_in(), &[&sim]);
    window.hub.start();
    window.hear_until_end();

    let mut window = Window::open_in(window.home, player::stand_in(), &[&sim]);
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
    let window = Window::open_in(home, player::stand_in(), &[]);
    assert_eq!(window.hub.game_choice(), GameChoice::Simulated);
    let problem = window.hub.settings_problem().unwrap();
    assert!(problem.contains("window.json"), "{problem}");
}

#[test]
fn a_long_log_drops_its_oldest_lines() {
    let mut log = Log::default();
    for number in 0..5_003 {
        log.add(Duration::ZERO, Level::Info, number.to_string());
    }
    assert_eq!((log.len(), log.dropped()), (5_000, 3));
    assert_eq!(log.get(0).unwrap().text, "3");
}
