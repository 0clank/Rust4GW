//! Recording what the user plays. In the simulated game nobody has hands, so things just happen.

use super::*;
use crate::hub::{Question, Stage};
use gw_sim::demo::{ASPENWOOD_GATE, MOUNT_QINKAI};

/// The player goes to two places and then comes to another map.
fn played() -> Sim {
    let start = Position::new(0.0, 0.0);
    Scenario::new(Map::outpost(ASPENWOOD_GATE, start))
        .map(Map::explorable(MOUNT_QINKAI, start))
        .at(ms(2_000), |world| {
            world.put_player(Position::new(700.0, 0.0))
        })
        .at(ms(4_000), |world| {
            world.put_player(Position::new(700.0, 900.0))
        })
        .at(ms(8_000), |world| world.change_map(MOUNT_QINKAI))
        .at(ms(15_000), |world| {
            world.put_player(Position::new(2_000.0, 0.0))
        })
        .start()
}

/// Until everything has happened. Then the recording is over and not saved.
fn record(window: &mut Window, sim: &Sim) {
    let end = Pause::at(sim, ms(20_000) - now(sim));
    window.hub.record();
    assert_eq!(window.hub.stage(), Stage::Starting);
    window.hear_until(|hub| !hub.recorded_steps().is_empty());
    end.during(|| {
        assert_eq!(window.hub.stage(), Stage::Recording);
        assert_eq!(
            window.hub.why_not_start(),
            Some("You are recording on this client.")
        );
        window.hub.start();
        assert!(!window.hub.can_choose_game());
        window.hub.stop_recording();
    });
    window.hear_until(|hub| hub.stage() == Stage::Unsaved);
}

fn own(window: &Window, name: &str) -> PathBuf {
    window.home.0.join("conf/bots").join(name)
}

/// Until the window has read all bots again.
fn hear_bots(window: &mut Window) {
    loop {
        let message = window.next_message();
        let is_answer = matches!(message, Message::Bots(_));
        window.hub.receive(message);
        if is_answer {
            return;
        }
    }
}

#[test]
fn what_was_played_becomes_a_bot_in_a_category_of_its_own() {
    let sim = played();
    let mut window = Window::open(player::json(), &[&sim]);
    record(&mut window, &sim);
    let words: Vec<_> = window
        .hub
        .recorded_steps()
        .iter()
        .map(|step| step.words())
        .collect();
    // There was no exit, so it was the button of the outpost. That works from everywhere, so the bot does not walk before it
    assert_eq!(
        words,
        ["Enter the mission Mount Qinkai", "Go to 2000, 0, fighting"]
    );

    window.hub.save_recording("  ", false);
    assert!(window.hub.said_about_recording().unwrap().0);
    // The name of the character in the list
    window.hub.save_recording("Way of tester 0", false);
    assert!(
        window
            .hub
            .said_about_recording()
            .unwrap()
            .1
            .contains("without the one of your character")
    );
    assert_eq!(window.hub.stage(), Stage::Unsaved);

    window.hub.save_recording("To the field", false);
    assert_eq!(window.hub.stage(), Stage::None);
    let path = own(&window, "To the field.json");
    let text = fs::read_to_string(&path).unwrap();
    assert!(!text.to_lowercase().contains("tester"), "{text}");
    window.hear_until(|hub| hub.bot().is_some_and(|bot| bot.name == "To the field"));
    let bot = window.hub.bot().unwrap();
    assert_eq!(
        (bot.category.as_str(), bot.state),
        ("My bots", BotState::Ready)
    );
    assert_eq!(window.hub.why_not_start(), None);

    // It is still the selected one after the window was opened again
    window.hub.start();
    let (again, _) = Hub::new(Parts {
        home: window.home.0.clone(),
        simulated: Arc::new(SimClients::new()),
        real: Arc::new(RealGame::default()),
        player: player::json(),
        fetch: offline(),
    });
    drop(again);
    let settings = crate::settings::load(&window.home.0).0;
    assert_eq!(
        settings.last_bot,
        Some(PathBuf::from("conf/bots/To the field.json"))
    );
    window.hub.stop_all();
    window.hear_until_end();
}

#[test]
fn a_bot_is_only_replaced_after_a_question() {
    let sim = played();
    let mut window = Window::open(player::json(), &[&sim]);
    fs::create_dir_all(own(&window, "")).unwrap();
    fs::write(own(&window, "Way.json"), "mine").unwrap();
    record(&mut window, &sim);

    window.hub.save_recording("Way", false);
    assert_eq!(window.hub.question(), Some(Question::Replace));
    window.hub.answer_no();
    assert_eq!(window.hub.stage(), Stage::Unsaved);
    assert_eq!(
        fs::read_to_string(own(&window, "Way.json")).unwrap(),
        "mine"
    );

    window.hub.save_recording("Way", false);
    window.hub.save_recording("Way", true);
    assert_eq!(window.hub.stage(), Stage::None);
    let text = fs::read_to_string(own(&window, "Way.json")).unwrap();
    assert!(text.contains("\"name\": \"Way\""), "{text}");
}

#[test]
fn only_the_own_bots_can_be_deleted_and_only_after_a_question() {
    let sim = played();
    let mut window = Window::open(player::json(), &[&sim]);
    let came_with_it = window.hub.bot().unwrap().path.clone();
    window.hub.delete_bot();
    window.hub.delete_bot();
    assert_eq!(window.hub.question(), None);
    assert!(came_with_it.exists());

    record(&mut window, &sim);
    window.hub.save_recording("Way", false);
    window.hear_until(|hub| hub.is_own_bot());
    let path = own(&window, "Way.json");
    window.hub.delete_bot();
    assert_eq!(window.hub.question(), Some(Question::Delete));
    // Another bot was chosen instead of an answer
    window.hub.select_bot(&came_with_it);
    window.hub.select_bot(&path);
    window.hub.delete_bot();
    assert!(path.exists());
    window.hub.delete_bot();
    assert!(!path.exists());
    assert!(window.hub.bot().is_none());
    hear_bots(&mut window);
    assert!(window.hub.bots().iter().all(|bot| bot.path != path));
}

#[test]
fn a_window_that_closes_keeps_what_has_no_name_yet() {
    let sim = played();
    let mut window = Window::open(player::json(), &[&sim]);
    record(&mut window, &sim);
    assert!(window.hub.is_busy());
    window.hub.stop_all();
    assert!(!window.hub.is_busy());
    assert!(own(&window, "Recording 1.json").exists());
}

#[test]
fn a_game_that_is_closed_ends_the_recording_and_leaves_what_was_played() {
    let sim = played();
    let mut window = Window::open(player::json(), &[&sim]);
    sim.world(|world| world.after(ms(18_000), |world| world.close_client()));
    window.hub.record();
    window.hear_until(|hub| hub.stage() == Stage::Unsaved);
    let (is_problem, text) = window.hub.said_about_recording().unwrap();
    assert!(is_problem && text.contains("game was closed"), "{text}");
    assert_eq!(window.hub.recorded_steps().len(), 2);
    window.hub.discard_recording();
    assert_eq!(window.hub.question(), Some(Question::Discard));
    window.hub.discard_recording();
    assert_eq!(window.hub.stage(), Stage::None);
    assert!(!own(&window, "").exists());
}
