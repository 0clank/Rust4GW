//! The options that count for every bot, and what can be done with a client without one.

use std::sync::atomic::AtomicBool;

use gw_json::{FactionPoints, GeneralOptions, Status as FriendStatus};

use super::*;
use crate::settings;

/// Remembers the choices of each run, which ends at once.
pub fn remembers() -> (Player, Arc<Mutex<Vec<Choices>>>) {
    let seen: Arc<Mutex<Vec<Choices>>> = Arc::default();
    let sees = seen.clone();
    let player = Player {
        make: Arc::new(move |_, choices| {
            sees.lock().unwrap().push(choices);
            Ok(Box::new(Plays(|_: &Session| Ok(()))))
        }),
        python: None,
    };
    (player, seen)
}

/// The game takes a command only while its time goes on.
fn is_drawn(sim: &Sim) -> bool {
    sim.sleep(ms(500));
    sim.world(|world| world.is_drawn())
}

fn count(sim: &Sim, wanted: &Command) -> usize {
    let commands = sim.commands();
    commands
        .iter()
        .filter(|(_, command)| command == wanted)
        .count()
}

#[test]
fn settings_from_before_these_options_still_load() {
    let home = Home::new();
    let old = r#"{"game": "real", "repeat": true, "mode": "normal",
        "allowed": {"conset": true, "summoning_stone": false, "other": true}, "run_log": true}"#;
    fs::create_dir_all(home.0.join("conf")).unwrap();
    fs::write(home.0.join("conf/window.json"), old).unwrap();
    let (settings, problem) = settings::load(&home.0);
    assert_eq!(problem, None);
    assert!(settings.repeat && settings.run_log && settings.allowed.conset);
    // Nothing new is used up or changed until the user wants it
    let allowed = settings.allowed;
    assert!(!allowed.trifecta && !allowed.feast && !allowed.scouting_items);
    let general = settings.choices_for(None).general;
    assert_eq!((general.weapon_set, general.status), (None, None));
    assert_eq!(general.faction_points, FactionPoints::Donate);
    assert!(!general.flash_whispers);
}

#[test]
fn the_options_reach_the_bot_and_the_status_only_its_first_run() {
    let sim = field().start();
    let (player, seen) = remembers();
    let mut window = Window::open(player, &[&sim]);
    let wanted = GeneralOptions {
        weapon_set: Some(3),
        faction_points: FactionPoints::Scrolls,
        status: Some(FriendStatus::Offline),
        flash_whispers: false,
    };
    window.hub.change_general(|general| *general = wanted);
    window.hub.change_allowed(|allowed| allowed.trifecta = true);
    window.hub.switch_repeat();
    window.hub.start();
    window.hear_until(|_| seen.lock().unwrap().len() >= 2);
    window.hub.switch_repeat();
    window.hear_until_end();
    let seen = seen.lock().unwrap();
    assert_eq!(seen[0].general, wanted);
    assert!(seen[0].allowed.trifecta);
    let later = GeneralOptions {
        status: None,
        ..wanted
    };
    assert!(seen[1..].iter().all(|choices| choices.general == later));
    assert_eq!(settings::load(&window.home.0).0.general, wanted);
}

#[test]
fn the_storage_opens_only_while_no_bot_sends_commands() {
    let sim = field().start();
    let bot = plays(|session: &Session| session.sleep(ms(1_000)));
    let mut window = Window::open(bot, &[&sim]);
    window.hub.start();
    assert!(!window.hub.can_open_storage());
    window.hub.open_storage();
    window.hear_until_end();
    assert!(!sim.world(|world| world.shows_storage()));

    window.hub.open_storage();
    let mut sent = window.next_message();
    // The map of the bot is drawn on a thread of its own, and may only be there now
    while matches!(sent, Message::Drawn { .. }) {
        sent = window.next_message();
    }
    assert!(matches!(sent, Message::Sent { .. }), "{sent:?}");
    window.hub.receive(sent);
    sim.sleep(ms(500));
    assert!(sim.world(|world| world.shows_storage()));
}

#[test]
fn a_game_that_is_not_drawn_is_shown_again_after_the_last_run() {
    let sim = field().start();
    let runs = Arc::new(AtomicUsize::new(0));
    let was_shown = Arc::new(AtomicBool::new(false));
    let (count_runs, sees) = (runs.clone(), was_shown.clone());
    let game = sim.clone();
    let bot = plays(move |_: &Session| {
        sees.fetch_or(is_drawn(&game), Ordering::SeqCst);
        count_runs.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });
    let mut window = Window::open(bot, &[&sim]);
    window.hub.switch_drawing();
    window.hear_until(|_| !is_drawn(&sim));
    window.hub.switch_repeat();
    window.hub.start();
    window.hear_until(|_| runs.load(Ordering::SeqCst) >= 3);
    window.hub.switch_repeat();
    window.hear_until_end();
    window.hear_until(|hub| !hub.is_busy());
    // Not between the runs
    assert!(!was_shown.load(Ordering::SeqCst));
    assert_eq!(window.hub.draws(), Some(true));
    assert!(is_drawn(&sim));
}

#[test]
fn every_game_is_shown_again_before_the_window_closes() {
    let sims = [field().start(), field().start()];
    let bot = plays(|session: &Session| session.sleep(ms(1_000)));
    let mut window = Window::open(bot, &[&sims[0], &sims[1]]);
    window.hub.switch_drawing();
    window.hub.select_client(TWO);
    window.hub.switch_drawing();
    // Closed at once, before the answer to the second one
    window.hear_until(|_| count(&sims[0], &Command::SetRendering(false)) == 1);
    window.hub.stop_all();
    assert!(window.hub.is_busy());
    window.hear_until(|hub| !hub.is_busy());
    assert!(sims.iter().all(is_drawn));
}

#[test]
fn the_last_press_counts_for_drawing() {
    let sim = field().start();
    let (player, _) = remembers();
    let mut window = Window::open(player, &[&sim]);
    window.hub.switch_drawing();
    assert_eq!(window.hub.draws(), Some(false));
    window.hub.switch_drawing();
    window.hear_until(|hub| !hub.is_busy());
    assert_eq!(window.hub.draws(), Some(true));
    assert!(is_drawn(&sim));
    // One after the other
    let sent = [false, true].map(|draws| count(&sim, &Command::SetRendering(draws)));
    assert_eq!(sent, [1, 1]);
}

#[test]
fn a_whisper_lets_the_taskbar_blink_only_if_the_user_wants_it() {
    for (is_wanted, flashes) in [(false, 0), (true, 1)] {
        let sim = field().start();
        // Of an earlier run, long ago
        sim.send(&Command::WatchWhispers).unwrap();
        sim.sleep(ms(500));
        sim.world(|world| world.whisper());
        let (game, runs) = (sim.clone(), Arc::new(AtomicUsize::new(0)));
        let count_runs = runs.clone();
        let bot = plays(move |session: &Session| {
            session.send(Command::WatchWhispers)?;
            session.sleep(ms(500))?;
            // Only in the first run
            if count_runs.fetch_add(1, Ordering::SeqCst) == 0 {
                game.world(|world| world.whisper());
            }
            Ok(())
        });
        let mut window = Window::open(bot, &[&sim]);
        let change = |general: &mut GeneralOptions| general.flash_whispers = is_wanted;
        window.hub.change_general(change);
        window.hub.switch_repeat();
        window.hub.start();
        window.hear_until(|_| runs.load(Ordering::SeqCst) >= 3);
        window.hub.switch_repeat();
        window.hear_until_end();
        assert_eq!(sim.world(|world| world.flashes()), flashes);
        let log = window.log();
        assert!(!log.iter().any(|line| line.contains("hisper")), "{log:?}");
    }
}
