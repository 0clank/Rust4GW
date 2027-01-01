//! Scripts on the simulated game, with the Python that this program was built with.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::{env, fs, process};

use gw_api::travel::Districts;
use gw_core::*;
use gw_json::setup::LOOT_FILE;
use gw_json::{Allowed, GeneralOptions, ItemChoices};
use gw_python::lines::{PATIENCE, Played, Said, Start};
use gw_sim::*;

use crate::play::play;
use crate::simulated::{self, AUGURY_ROCK, PROPHETS_PATH};

mod buyers;
mod challenge;
mod commendations;
mod farms;
mod fow;
mod froggy;
mod functions;
mod gemstones;
mod halcyon;
mod last_farms;
mod last_missions;
mod ldoa;
mod missions;
mod nicholas;
mod options;
mod own_farms_1;
mod own_farms_2;
mod own_others;
mod own_runs;
mod realms;
mod record_outposts;
mod runs;
mod soo;
mod spirit_slaves;
mod title_tour;
mod underworld;
mod world;
mod zodiac;

// GWA2_ID_Maps.au3: ID_ASPENWOOD_GATE_LUXON, ID_MOUNT_QINKAI
const GATE: MapId = MapId(389);
const FIELD: MapId = MapId(200);

fn at(x: f32, y: f32) -> Position {
    Position::new(x, y)
}

/// The outpost where [`Folder::bot`] begins. Its exit at 500, 0 leads to this point of the field.
fn gate(arrive: Position) -> Map {
    Map::outpost(GATE, at(0., 0.)).exit(at(500., 0.), FIELD, arrive)
}

fn scenario(field: Map) -> Scenario {
    Scenario::new(gate(at(0., 0.))).map(field)
}

fn field() -> Map {
    Map::explorable(FIELD, at(0., 0.))
}

const LEAVE: &str = "gw.travel.exit_to((500, 0), 'MOUNT_QINKAI')";

/// A folder of its own for each test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let folder = env::temp_dir().join(format!("gw-python-{}-{number}", process::id()));
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, text).unwrap();
        path
    }

    /// A bot with this script, 1 minute long at most. `more` are fields after the others, each with a comma in front.
    fn bot_with(&self, more: &str, script: &str) -> PathBuf {
        self.write("test.py", script);
        let text = format!(
            r#"{{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Test", "duration": 1,
            "max_duration": 1, "start": "ASPENWOOD_GATE_LUXON", "party": {{"team": "keep"}},
            "fight": {{"loot": false, "chests": false}}, "script": "test.py"{more}}}"#
        );
        self.write("test.json", &text)
    }

    /// A bot whose function `run` has these lines.
    fn bot(&self, lines: &[&str]) -> PathBuf {
        let lines = lines.iter().map(|line| format!("    {line}\n"));
        let script = format!("import gw\n\ndef run(gw):\n{}", lines.collect::<String>());
        self.bot_with("", &script)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// There is only one Python, with one standard output.
fn one_at_a_time() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug)]
struct Run {
    result: Result<()>,
    said: Vec<Said>,
}

impl Run {
    fn error(&self) -> String {
        self.result.clone().unwrap_err().to_string()
    }

    fn messages(&self, wanted: Level) -> Vec<&str> {
        let texts = self.said.iter().filter_map(|said| match said {
            Said::Message { level, text } if *level == wanted => Some(text.as_str()),
            _ => None,
        });
        texts.collect()
    }

    fn steps(&self) -> Vec<(usize, &str)> {
        let steps = self.said.iter().filter_map(|said| match said {
            Said::Step { number, name, .. } => Some((*number, name.as_str())),
            _ => None,
        });
        steps.collect()
    }
}

fn play_with(bot: &Path, sim: &Sim, control: Control) -> Run {
    play_variant(bot, None, sim, control)
}

fn play_variant(bot: &Path, variant: Option<&str>, sim: &Sim, control: Control) -> Run {
    play_choosing(bot, variant, Allowed::default(), sim, control)
}

/// With these consumables permitted by the user.
fn play_allowing(bot: &Path, allowed: Allowed, sim: &Sim) -> Run {
    play_choosing(bot, None, allowed, sim, Control::new())
}

fn play_choosing(
    bot: &Path,
    variant: Option<&str>,
    allowed: Allowed,
    sim: &Sim,
    control: Control,
) -> Run {
    let start = Start {
        allowed,
        variant: variant.map(str::to_owned),
        ..start_of(bot)
    };
    play_start(&start, sim, control)
}

/// Without any choices of the user.
fn start_of(bot: &Path) -> Start {
    Start {
        bot: bot.to_owned(),
        game: Played::Simulated,
        client: 1,
        districts: Districts::Any,
        mode: Difficulty::Normal,
        conf: bot.with_file_name("conf"),
        allowed: Allowed::default(),
        general: GeneralOptions::default(),
        items: ItemChoices::default(),
        loot_file: LOOT_FILE.into(),
        variant: None,
        own_team: false,
        is_taken_over: false,
        patience: PATIENCE,
    }
}

fn play_start(start: &Start, sim: &Sim, control: Control) -> Run {
    let _turn = one_at_a_time();
    // A script without end fails instead of running for ever
    sim.world(|world| world.after(ms(3 * 3_600_000), |world| world.close_client()));
    let said: Arc<Mutex<Vec<Said>>> = Arc::default();
    let hears = said.clone();
    let say = Arc::new(move |line| hears.lock().unwrap().push(line));
    let result = play(start, Box::new(sim.clone()), control, 1, say);
    let said = said.lock().unwrap().clone();
    Run { result, said }
}

fn play_on(bot: &Path, sim: &Sim) -> Run {
    play_with(bot, sim, Control::new())
}

/// Plays these lines in the outpost.
fn play_lines(lines: &[&str]) -> Run {
    let folder = Folder::new();
    play_on(&folder.bot(lines), &scenario(field()).start())
}

fn now(sim: &Sim) -> std::time::Duration {
    sim.world(|world| world.now())
}

fn map_of(sim: &Sim) -> MapId {
    sim.map().unwrap().id
}

// The farm

fn farm() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bots/farms/minotaurs.json")
}

#[test]
fn the_minotaurs_are_farmed_several_times() {
    let sim = simulated::scenario().start();
    for _ in 0..3 {
        let run = play_on(&farm(), &sim);
        assert_eq!(run.result, Ok(()), "{:?}", run.messages(Level::Error));
        assert_eq!(run.steps().len(), 12);
        assert_eq!(run.steps()[11], (12, "Minotaurs group 12"));
        assert_eq!(run.messages(Level::Error), [""; 0]);
        assert_eq!(map_of(&sim), AUGURY_ROCK);
    }
    let log = sim.log();
    let visits = log
        .iter()
        .filter(|entry| entry.what == Happened::Arrived(PROPHETS_PATH));
    assert_eq!(visits.count(), 3);
    // 12 groups of 3, each time
    let died = |entry: &&Entry| matches!(entry.what, Happened::Died(_));
    assert!(log.iter().filter(died).count() >= 3 * 36);
}

#[test]
fn the_minotaurs_are_farmed_with_a_party_of_another_size_too() {
    // As in the original, which only says so
    let sim = simulated::scenario().start();
    sim.send(&Command::KickHero(HeroId(26))).unwrap();
    let run = play_on(&farm(), &sim);
    assert_eq!(run.result, Ok(()));
    let errors = run.messages(Level::Error);
    assert_eq!(errors.len(), 1);
    assert!(
        errors[0].contains("5 members, but has to have 6"),
        "{errors:?}"
    );
}

#[test]
fn the_farm_fails_when_the_party_is_wiped() {
    let sim = simulated::scenario().start();
    // On the way to the second or third group
    sim.world(|world| {
        world.after(ms(100_000), |world| world.kill_party());
    });
    let run = play_on(&farm(), &sim);
    assert!(
        run.error().starts_with("the party was wiped"),
        "{}",
        run.error()
    );
    assert_eq!(map_of(&sim), AUGURY_ROCK);
}

// Before the script

#[test]
fn a_variant_can_have_a_script_of_its_own() {
    let folder = Folder::new();
    folder.write(
        "other.py",
        "def run(gw):\n    print('other', gw.party.is_hard_mode())\n",
    );
    let variants = r#", "variants": [{"name": "Other", "mode": "hard", "script": "other.py"}]"#;
    let bot = folder.bot_with(variants, "def run(gw):\n    print('first')\n");
    let sim = scenario(field()).start();
    for (variant, said) in [(None, "first"), (Some("Other"), "other True")] {
        let run = play_variant(&bot, variant, &sim, Control::new());
        assert_eq!(run.result, Ok(()));
        assert!(run.messages(Level::Info).contains(&said), "{:?}", run.said);
    }
    let run = play_variant(&bot, Some("Gone"), &sim, Control::new());
    assert_eq!(run.error(), "the bot file cannot be played");
}

#[test]
fn travels_and_sets_the_mode_before_the_script_and_goes_back_after_it() {
    let folder = Folder::new();
    let script =
        format!("def run(gw):\n    print(gw.map.name(), gw.party.is_hard_mode())\n    {LEAVE}\n");
    let bot = folder.bot_with(r#", "mode": "hard""#, &script);
    let town = Map::outpost(MapId(193), at(0., 0.));
    let sim = Scenario::new(town)
        .map(gate(at(0., 0.)))
        .map(field())
        .start();
    let run = play_on(&bot, &sim);
    assert_eq!(run.result, Ok(()));
    let infos = run.messages(Level::Info);
    assert!(infos.contains(&"Aspenwood Gate Luxon True"), "{infos:?}");
    let arrived = |map| Happened::Arrived(map);
    let log: Vec<_> = sim.log().into_iter().map(|entry| entry.what).collect();
    let visits: Vec<_> = log
        .iter()
        .filter(|what| matches!(what, Happened::Arrived(_)))
        .collect();
    // The first one is where the game starts
    assert_eq!(
        visits[1..],
        [&arrived(GATE), &arrived(FIELD), &arrived(GATE)]
    );
}

// GWA2_ID_Items.au3 and GWA2_ID_Skills.au3
const CUPCAKE: ModelId = ModelId(22269);
const CUPCAKE_EFFECT: SkillId = SkillId(1945);

#[test]
fn everything_in_the_file_is_done_for_a_script_too() {
    let folder = Folder::new();
    let script = format!("def run(gw):\n    {LEAVE}\n    gw.move.walk_and_fight((1500, 0))\n");
    let bot = folder.bot_with(
        r#", "gold": 150, "use": {"items": {"BIRTHDAY_CUPCAKE": "required"}}"#,
        &script,
    );
    // Without it, the run does not begin
    let sim = scenario(field()).start();
    let run = play_on(&bot, &sim);
    assert!(matches!(run.result, Err(Error::Refused(_))), "{run:?}");
    assert_eq!(sim.commands(), []);

    let food = Stuff::new(CUPCAKE).stack(3);
    let gold = Gold {
        carried: 0,
        stored: 1_000,
    };
    let food = food.effect(CUPCAKE_EFFECT, ms(10 * 60_000));
    let sim = scenario(field()).carries(food).gold(gold).start();
    assert_eq!(play_on(&bot, &sim).result, Ok(()));
    let left = sim.world(|world| (world.carried(CUPCAKE), world.gold().carried));
    assert_eq!(left, (2, 150));
}

#[test]
fn items_are_picked_up_as_file_and_script_say() {
    for (options, gold) in [("", 0), (", loot=True", 20)] {
        for walk in [
            format!("gw.move.walk_and_fight((1500, 0){options})"),
            format!("gw.move.move_to((1000, 0)); gw.fight.kill_foes(None{options})"),
        ] {
            let foe = Foe::at(1_500., 0.).health(60).drops(Stuff::gold(20));
            let fighter = Character::new().skill(SimSkill::damage(39, 100));
            let sim = scenario(field().foe(foe)).player(fighter).start();
            let folder = Folder::new();
            // The bot has `"loot": false`
            let run = play_on(&folder.bot(&[LEAVE, &walk]), &sim);
            assert_eq!(run.result, Ok(()));
            assert_eq!(sim.world(|world| world.gold().carried), gold, "{walk}");
        }
    }
}

#[test]
fn a_script_that_cannot_be_read_ends_before_anything_happens() {
    let cases = [
        ("def run(gw):\n    x = (\n", "test.py, line 2)"),
        ("import nothing_like_this\n", "test.py, line 1)"),
        ("def walk(gw): pass\n", "test.py has no function run(gw)"),
    ];
    for (script, expected) in cases {
        let folder = Folder::new();
        let bot = folder.bot_with("", script);
        let sim = scenario(field()).start();
        let run = play_on(&bot, &sim);
        assert!(run.error().contains(expected), "{}", run.error());
        assert!(!run.said.contains(&Said::Began));
        assert_eq!(sim.commands(), []);
    }
}

// Errors

#[test]
fn an_error_in_the_script_names_file_and_line() {
    let folder = Folder::new();
    let script = "def run(gw):\n    helper()\n\ndef helper():\n    return 1 / 0\n";
    let bot = folder.bot_with("", script);
    let run = play_on(&bot, &scenario(field()).start());
    assert_eq!(
        run.error(),
        "ZeroDivisionError: division by zero (test.py, line 5)"
    );
    // The whole way there is in the log
    let errors = run.messages(Level::Error);
    assert!(errors[0].contains("line 2, in run"), "{errors:?}");
}

#[test]
fn an_error_below_the_script_names_the_line_of_the_script() {
    let run = play_lines(&["import json", "json.loads('{')"]);
    assert!(
        run.error().ends_with("(test.py, line 5)"),
        "{}",
        run.error()
    );
}

#[test]
fn errors_of_the_game_can_be_told_apart() {
    let run = play_lines(&[
        "try:",
        "    gw.wait_until('nothing', 2, lambda: False)",
        "except gw.Timeout as error:",
        "    print('late:', error)",
        "try:",
        "    gw.travel.travel_to('CAVALON')",
        "except gw.Timeout:",
        "    print('wrong')",
        "except gw.Error as error:",
        "    print('failed')",
        "gw.map.wait_for_map('CAVALON', 1)",
    ]);
    let infos = run.messages(Level::Info);
    assert!(
        infos.contains(&"late: nothing took longer than 2 s"),
        "{infos:?}"
    );
    assert!(infos.contains(&"failed") && !infos.contains(&"wrong"));
    // The one that nobody has caught
    assert!(
        run.error()
            .ends_with("took longer than 1 s (test.py, line 14)"),
        "{}",
        run.error()
    );
}

#[test]
fn an_error_in_what_is_waited_for_comes_out_as_it_is() {
    let run = play_lines(&[
        "try:",
        "    gw.wait_until('x', 5, lambda: {}['key'])",
        "except KeyError:",
        "    print('caught')",
    ]);
    assert_eq!(run.result, Ok(()));
    assert_eq!(run.messages(Level::Info), ["caught"]);
}

#[test]
fn wrong_values_never_reach_the_game() {
    let sim = scenario(field()).start();
    let folder = Folder::new();
    let bot = folder.bot(&[
        "def refused(call, *values, **options):",
        "    try:",
        "        call(*values, **options)",
        "    except (ValueError, TypeError):",
        "        return",
        "    raise AssertionError(values)",
        "refused(gw.move.start, (float('nan'), 0))",
        "refused(gw.move.start, (1, 2, 3))",
        "refused(gw.move.start, 'here')",
        "refused(gw.skills.use_skill, 0)",
        "refused(gw.skills.use_skill, 9)",
        "refused(gw.party.flag_hero, 8, (0, 0))",
        "refused(gw.travel.travel_to, 'NO_SUCH_MAP')",
        "refused(gw.sleep, -1)",
        "refused(gw.move.walk_and_fight, (900, 0), rnage=5)",
        "refused(gw.party.change_weapon_set, 5)",
        "refused(gw.items.count_carried, 'NO_SUCH_ITEM')",
        "refused(gw.skills.has_effect, 'NO_SUCH_SKILL')",
    ]);
    let run = play_on(&bot, &sim);
    assert_eq!(run.result, Ok(()));
    assert_eq!(sim.commands(), []);
}

// Stop, take over and the limits

/// Plays these lines and presses stop after 20 s.
fn play_and_stop(field: Map, lines: &[&str]) -> (Run, Sim) {
    let control = Control::new();
    let button = control.clone();
    let sim = scenario(field)
        .at(ms(20_000), move |_| button.stop())
        .start();
    let folder = Folder::new();
    let run = play_with(&folder.bot(lines), &sim, control);
    (run, sim)
}

#[test]
fn stop_ends_a_wait_and_a_long_walk_at_once() {
    for line in [
        "gw.sleep(50)",
        "gw.wait_until('x', 50, lambda: False)",
        "gw.move.move_to((0, 90000))",
        "gw.move.walk_and_fight((0, 90000))",
    ] {
        let (run, sim) = play_and_stop(field(), &[line]);
        assert_eq!(run.result, Err(Error::Stopped), "{line}");
        assert!(now(&sim) < ms(20_300), "{line}: {:?}", now(&sim));
    }
}

#[test]
fn a_loop_that_catches_every_exception_does_not_catch_stop() {
    let (run, sim) = play_and_stop(
        field(),
        &[
            "while True:",
            "    try:",
            "        gw.sleep(1)",
            "    except Exception:",
            "        pass",
        ],
    );
    assert_eq!(run.result, Err(Error::Stopped));
    assert!(now(&sim) < ms(20_300));
}

#[test]
fn a_script_that_swallows_stop_is_stopped_and_not_finished() {
    let (run, sim) = play_and_stop(
        field(),
        &[
            "try:",
            "    gw.sleep(50)",
            "except BaseException:",
            "    pass",
            "try:",
            "    gw.move.start((0, 0))",
            "except gw.Stopped:",
            "    print('again')",
        ],
    );
    assert_eq!(run.result, Err(Error::Stopped));
    // Every later call is refused too
    assert_eq!(run.messages(Level::Info), ["again"]);
    assert_eq!(sim.commands(), []);
}

#[test]
fn a_run_that_takes_too_long_is_given_up_and_goes_back() {
    let folder = Folder::new();
    let bot = folder.bot(&[
        LEAVE,
        "while True:",
        "    try:",
        "        gw.sleep(7)",
        "    except Exception:",
        "        pass",
    ]);
    let sim = scenario(field()).start();
    let run = play_on(&bot, &sim);
    // `max_duration` is one minute
    assert_eq!(run.error(), "the run took longer than 60 s");
    assert_eq!(map_of(&sim), GATE);
    assert!(now(&sim) < ms(80_000), "{:?}", now(&sim));
}

#[test]
fn a_closed_game_ends_the_run() {
    let sim = scenario(field())
        .at(ms(5_000), |world| world.close_client())
        .start();
    let folder = Folder::new();
    let bot = folder.bot(&[
        "while True:",
        "    try:",
        "        gw.agents.player()",
        "        gw.sleep(1)",
        "    except Exception:",
        "        pass",
    ]);
    let run = play_on(&bot, &sim);
    assert_eq!(run.result, Err(Error::GameClosed));
}

#[test]
fn the_script_waits_while_the_user_plays() {
    let control = Control::new();
    let (take, release) = (control.clone(), control.clone());
    let sim = scenario(field())
        .at(ms(2_000), move |_| take.take_over())
        .at(ms(12_000), move |_| release.release())
        .start();
    let folder = Folder::new();
    let bot = folder.bot(&["gw.sleep(3)", "gw.move.start((100, 0))"]);
    let run = play_with(&bot, &sim, control);
    assert_eq!(run.result, Ok(()));
    let commands = sim.commands();
    assert_eq!(commands.len(), 1);
    assert!(commands[0].0 >= ms(12_000), "{commands:?}");
    assert!(run.said.contains(&Said::Waiting) && run.said.contains(&Said::GoingOn));
}

// The module

#[test]
fn the_example_of_the_plan_works() {
    // docs/plan.md, JSON or Python. Without the loot, which is not built yet
    let foes = field().group(8, Foe::at(3_000., 0.).health(60));
    let fighter = Character::new()
        .health(5_000)
        .skill(SimSkill::damage(39, 100).recharge(ms(1_000)));
    let sim = scenario(foes).player(fighter).start();
    let folder = Folder::new();
    let script = format!(
        "from gw import EARSHOT\n\nPATH = [(1000, 0), (2900, 0)]\n\ndef run(gw):\n    {LEAVE}
    gw.move.follow(PATH)
    while gw.agents.foes_in_range(EARSHOT) >= 7:
        spike(gw)
    print(gw.agents.foes_in_range(EARSHOT), 'left')

def spike(gw):
    foe = gw.agents.foes(EARSHOT)[0]
    if not gw.skills.use_skill(1, foe):
        gw.sleep(0.1)
"
    );
    let run = play_on(&folder.bot_with("", &script), &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.messages(Level::Error));
    assert!(
        run.messages(Level::Info).contains(&"6 left"),
        "{:?}",
        run.said
    );
}

#[test]
fn a_skill_was_used_only_if_the_game_has_done_it() {
    let folder = Folder::new();
    let bot = folder.bot(&[
        LEAVE,
        "foe = gw.agents.foes()[0]",
        "used = [gw.skills.use_skill(1, foe), gw.skills.use_skill(1, foe), gw.skills.use_skill(2, foe)]",
        "gw.sleep(10)",
        "used.append(gw.skills.use_skill(1, foe))",
        "print(used)",
    ]);
    let foe = Foe::at(900., 0.).health(9_000).notices(0.);
    let player = Character::new()
        .health(9_000)
        .skill(SimSkill::damage(39, 1));
    let sim = scenario(field().foe(foe)).player(player).start();
    // The first one arrives, the second is lost
    let count = AtomicUsize::new(0);
    sim.world(|world| {
        world.lose_next_of(1, move |command| {
            matches!(command, Command::UseSkill { .. })
                && count.fetch_add(1, Ordering::Relaxed) == 1
        });
    });
    let run = play_on(&bot, &sim);
    assert_eq!(run.result, Ok(()));
    let infos = run.messages(Level::Info);
    assert!(infos.contains(&"[True, False, False, False]"), "{infos:?}");
}

#[test]
fn the_fight_of_the_file_counts_unless_the_script_says_otherwise() {
    // One foe 1200 beside the way, that never notices anyone
    let quiet = || field().foe(Foe::at(1_500., 1_200.).notices(0.));
    let deaths = |more: &str, options: &str| {
        let folder = Folder::new();
        let script =
            format!("def run(gw):\n    {LEAVE}\n    gw.move.walk_and_fight((3000, 0){options})\n");
        let sim = scenario(quiet()).start();
        let run = play_on(&folder.bot_with(more, &script), &sim);
        assert_eq!(run.result, Ok(()));
        let died = |entry: &Entry| matches!(entry.what, Happened::Died(_));
        sim.log().iter().filter(|entry| died(entry)).count()
    };
    // 1500 is the default of the format
    assert_eq!(deaths("", ""), 1);
    assert_eq!(deaths("", ", range=1000"), 0);
}

#[test]
fn goes_around_walls() {
    let ground = Ground::drawn(&[
        "###############",
        "###############",
        "######...######",
        "######...######",
        "######...######",
        "######...######",
    ]);
    let sim = Scenario::new(gate(at(300., 300.)))
        .map(field().ground(ground))
        .start();
    let folder = Folder::new();
    let bot = folder.bot(&[
        LEAVE,
        "for to in [(2700, 300), (300, 300)]:",
        "    assert gw.move.go_to(to) == gw.Ended.DONE",
        "    assert gw.agents.player().distance_to(to) < 300",
    ]);
    let run = play_on(&bot, &sim);
    assert_eq!(run.result, Ok(()));
}

#[test]
fn a_script_can_use_other_files_next_to_it() {
    let folder = Folder::new();
    folder.write("some_helper_for_tests.py", "NAME = 'from the helper'\n");
    let script =
        "from some_helper_for_tests import NAME\n\ndef run(gw):\n    print(NAME, end='')\n";
    let run = play_on(&folder.bot_with("", script), &scenario(field()).start());
    assert_eq!(run.result, Ok(()));
    assert!(run.messages(Level::Info).contains(&"from the helper"));
    assert!(!folder.0.join("__pycache__").exists());
}

/// Authors write by the hints, so they must name what is there, and nothing else.
#[test]
fn the_type_hints_name_what_the_module_has() {
    let folder = Folder::new();
    let hints = Path::new(env!("CARGO_MANIFEST_DIR")).join("gw.pyi");
    fs::copy(hints, folder.0.join("gw.pyi")).unwrap();
    let bot = folder.bot_with("", include_str!("tests/hints.py"));
    let run = play_on(&bot, &scenario(field()).start());
    assert_eq!(run.result, Ok(()));
}
