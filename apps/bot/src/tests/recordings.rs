//! The page with the recordings, and recording what the user plays without any bot.

use gw_record::FOLDER;

use super::*;
use crate::hub::Column;

const HAND: &str = "Played by hand";

/// A field with one foe. Its clock stands still until a test lets time pass.
fn area() -> Sim {
    let line = "#".repeat(100);
    let foe = gw_sim::Foe::at(3_000., 1_000.).damage(0);
    let area = Map::explorable(MapId(200), Position::new(1_000., 1_000.))
        .ground(Ground::drawn(&[line.as_str(); 10]))
        .foe(foe);
    Scenario::new(area).start()
}

/// Until the file has its first lines.
fn begin(window: &mut Window) {
    window.hub.record_play();
    let has_begun = |hub: &Hub| {
        hub.recorded_play()
            .is_some_and(|(_, since)| since.is_some())
    };
    window.hear_until(has_begun);
}

fn stop(window: &mut Window) {
    window.hub.stop_recording_play();
    window.hear_until(|hub| hub.recorded_play().is_none());
}

fn listed(window: &mut Window, count: usize) {
    window.hub.read_recordings();
    window.hear_until(|hub| hub.recordings().len() == count && hub.recordings_note().is_none());
}

/// Writes a recording that only has a beginning and an end.
fn write(window: &Window, name: &str, clock: u64, bot: &str, length: u64) {
    let folder = window.home.0.join(FOLDER);
    fs::create_dir_all(&folder).unwrap();
    let start = format!(
        r#"{{"t":0,"is":"start","format":"Rust4GW recording","version":1,"clock":{clock},"bot":"{bot}"}}"#
    );
    let end = format!(r#"{{"t":{length},"is":"end","error":null}}"#);
    let path = folder.join(format!("{name}.jsonl"));
    fs::write(path, format!("{start}\n{end}\n")).unwrap();
}

fn players(hub: &Hub) -> Vec<&str> {
    hub.recordings().iter().map(|one| one.player()).collect()
}

#[test]
fn what_the_user_plays_is_recorded_without_a_bot_and_played_back() {
    let sim = area();
    let mut window = Window::open(plays(|_: &Session| Ok(())), &[&sim]);
    assert_eq!(window.hub.why_not_record_play(), None);
    begin(&mut window);
    assert_eq!(window.hub.recorded_play().unwrap().0, "Tester 0");
    // The user walks and kills the foe
    sim.world(|world| {
        world.put_player(Position::new(2_000., 1_000.));
        let foe = world.foes()[0].id;
        world.kill(foe);
    });
    sim.sleep(ms(5_000));
    stop(&mut window);

    // It opens by itself
    window.hear_until(|hub| hub.replay().is_some() && hub.recording().is_some());
    let summary = window.hub.recording().unwrap().clone();
    assert_eq!((summary.player(), summary.killed), (HAND, 1));
    assert_eq!(summary.maps[0].0, MapId(200));
    let replay = window.hub.replay().unwrap().as_ref().unwrap().clone();
    let x = |t| replay.at(t).unwrap().seen.player.x;
    assert_eq!((x(0), x(replay.length())), (1_000., 2_000.));
}

#[test]
fn no_bot_starts_on_a_client_while_the_user_is_recorded() {
    let sim = area();
    let mut window = Window::open(plays(|_: &Session| Ok(())), &[&sim]);
    begin(&mut window);
    assert!(window.hub.why_not_start().is_some());
    assert!(!window.hub.can_choose_game());
    assert!(window.hub.why_not_record_play().is_some());
    window.hub.start();
    assert_eq!(window.status(), Status::Free);
    stop(&mut window);
    assert_eq!(window.hub.why_not_start(), None);
}

#[test]
fn a_client_with_a_running_bot_is_not_recorded_twice() {
    let sim = area();
    let bot = |session: &Session| session.sleep(ms(600_000));
    let mut window = Window::open(plays(bot), &[&sim]);
    let pause = Pause::at(&sim, ms(1_000));
    window.hub.start();
    pause.during(|| {
        assert!(window.hub.why_not_record_play().is_some());
        window.hub.record_play();
        assert!(window.hub.recorded_play().is_none());
        window.hub.stop();
    });
    window.hear_until_end();
}

#[test]
fn a_recording_that_cannot_be_written_says_why() {
    let sim = area();
    let mut window = Window::open(plays(|_: &Session| Ok(())), &[&sim]);
    // A file where the folder should be
    fs::write(window.home.0.join("logs"), "").unwrap();
    window.hub.record_play();
    window.hear_until(|hub| hub.recorded_play().is_none());
    let (is_problem, text) = window.hub.said_about_recordings().unwrap();
    assert!(is_problem && text.starts_with("The recording has ended: "));
}

#[test]
fn the_list_can_be_sorted_and_searched() {
    let sim = field().start();
    let mut window = Window::open(plays(|_: &Session| Ok(())), &[&sim]);
    write(&window, "a", 3_000, "Yetis", 5);
    write(&window, "b", 1_000, "Auto Vanquish", 9);
    write(&window, "c", 2_000, "Chests", 7);
    listed(&mut window, 3);
    let hub = &mut window.hub;
    assert_eq!(players(hub), ["Yetis", "Chests", "Auto Vanquish"]);
    hub.sort_recordings(Column::Length);
    assert_eq!(players(hub), ["Auto Vanquish", "Chests", "Yetis"]);
    hub.sort_recordings(Column::Length);
    assert_eq!(players(hub), ["Yetis", "Chests", "Auto Vanquish"]);
    hub.sort_recordings(Column::Player);
    assert_eq!(players(hub), ["Auto Vanquish", "Chests", "Yetis"]);

    // All words, in any order, and also those of a note
    let path = hub.recordings()[1].path.clone();
    hub.open_recording(&path);
    hub.write_note("  Lost in the vanquish  ");
    assert_eq!(hub.note(), Some("Lost in the vanquish"));
    hub.search_recordings("vanquish");
    assert_eq!(players(hub), ["Auto Vanquish", "Chests"]);
    hub.search_recordings("vanquish LOST");
    assert_eq!(players(hub), ["Chests"]);
    hub.search_recordings("nothing like this");
    assert!(players(hub).is_empty() && hub.recordings_note().is_some());
}

#[test]
fn a_deleted_recording_leaves_the_list_and_a_new_one_comes() {
    let sim = field().start();
    let mut window = Window::open(plays(|_: &Session| Ok(())), &[&sim]);
    write(&window, "a", 1_000, "Old", 5);
    listed(&mut window, 1);
    fs::remove_file(&window.hub.recordings()[0].path).unwrap();
    write(&window, "b", 2_000, "New", 5);
    window.hub.read_recordings();
    window.hear_until(|hub| players(hub) == ["New"]);
}

#[test]
fn a_broken_recording_says_so_when_it_is_opened() {
    let sim = field().start();
    let mut window = Window::open(plays(|_: &Session| Ok(())), &[&sim]);
    write(&window, "a", 1_000, "Tester", 5);
    listed(&mut window, 1);
    let path = window.hub.recordings()[0].path.clone();
    fs::write(&path, "").unwrap();
    window.hub.open_recording(&path);
    window.hear_until(|hub| hub.replay().is_some());
    assert!(window.hub.replay().unwrap().is_err());
    assert!(window.hub.playback().is_none());
}
