//! Options that a bot has for itself.

use gw_json::{FactionPoints, GeneralOptions, Status as FriendStatus};

use super::options::remembers;
use super::*;

const OTHER_BOT: &str = "vanquishes/mount_qinkai.json";

fn play(window: &mut Window, bot: &str) {
    window.select_bot(bot);
    window.hub.start();
    window.hear_until_end();
}

/// Mode and permission to sell of the last run.
fn last(seen: &Mutex<Vec<Choices>>) -> (Difficulty, bool) {
    let seen = seen.lock().unwrap();
    let last = seen.last().unwrap();
    (last.mode, last.items.permitted.sell)
}

#[test]
fn a_bot_with_its_own_options_leaves_the_shared_ones_alone() {
    let sim = field().start();
    let (player, seen) = remembers();
    let mut window = Window::open(player.clone(), &[&sim]);
    window.hub.choose_mode(ModeChoice::Normal);

    // They begin as the shared ones, and change on their own from then on
    assert!(!window.hub.has_own_options());
    window.hub.choose_own_options(true);
    window.hub.change_own_options(true);
    assert_eq!(window.hub.mode(), ModeChoice::Normal);
    window.hub.change_items(|items| items.permitted.sell = true);
    window.hub.change_own_options(false);
    assert!(!window.hub.items().permitted.sell);
    window.hub.choose_mode(ModeChoice::Hard);

    play(&mut window, READY_BOT);
    assert_eq!(last(&seen), (Difficulty::Normal, true));
    play(&mut window, OTHER_BOT);
    assert_eq!(last(&seen), (Difficulty::Hard, false));

    // Also after the program was closed
    let mut window = Window::open_in(window.home, player, &[&sim]);
    window.hear_until(|hub| hub.client().is_some() && !hub.bots().is_empty());
    play(&mut window, READY_BOT);
    assert_eq!(last(&seen), (Difficulty::Normal, true));

    // One press back, and nothing is lost by it
    window.hub.choose_own_options(false);
    play(&mut window, READY_BOT);
    assert_eq!(last(&seen), (Difficulty::Hard, false));
    window.hub.choose_own_options(true);
    play(&mut window, READY_BOT);
    assert_eq!(last(&seen), (Difficulty::Normal, true));
}

#[test]
fn options_are_not_changed_for_a_bot_that_is_not_selected_any_more() {
    let mut window = Window::open(player::json(), &[&field().start()]);
    window.hub.choose_own_options(true);
    window.hub.change_own_options(true);
    assert!(window.hub.changes_own_options());
    window.select_bot(OTHER_BOT);
    assert!(!window.hub.changes_own_options());
    // Without own options, the pages can only show the shared ones
    window.hub.change_own_options(true);
    window.hub.choose_district(DistrictChoice::Polish);
    window.select_bot(READY_BOT);
    assert_eq!(window.hub.district(), DistrictChoice::Polish);
    window.hub.change_own_options(true);
    assert_eq!(window.hub.district(), DistrictChoice::TimeZone);
}

/// They are about the user, and not about one bot.
#[test]
fn the_status_for_friends_and_whispers_are_shared_by_all_bots() {
    let sim = field().start();
    let (player, seen) = remembers();
    let mut window = Window::open(player, &[&sim]);
    window.hub.choose_own_options(true);
    window.hub.change_general(|general| {
        *general = GeneralOptions {
            weapon_set: Some(1),
            faction_points: FactionPoints::Scrolls,
            status: Some(FriendStatus::Offline),
            flash_whispers: true,
        };
    });
    window.hub.change_own_options(true);
    window
        .hub
        .change_general(|general| general.weapon_set = Some(4));
    play(&mut window, READY_BOT);
    let expected = GeneralOptions {
        weapon_set: Some(4),
        faction_points: FactionPoints::Donate,
        status: Some(FriendStatus::Offline),
        flash_whispers: true,
    };
    assert_eq!(seen.lock().unwrap()[0].general, expected);
}

#[test]
fn repeated_runs_use_the_options_of_their_bot_whichever_is_selected() {
    let sim = field().start();
    let (player, seen) = remembers();
    let mut window = Window::open(player, &[&sim]);
    window.hub.choose_own_options(true);
    window.hub.change_own_options(true);
    window.hub.choose_mode(ModeChoice::Normal);
    window.hub.switch_repeat();
    window.hub.start();
    window.select_bot(OTHER_BOT);
    window.hear_until(|_| seen.lock().unwrap().len() >= 3);
    window.hub.switch_repeat();
    window.hear_until_end();
    let seen = seen.lock().unwrap();
    assert!(seen.iter().all(|run| run.mode == Difficulty::Normal));
}

#[test]
fn changed_loot_settings_are_chosen_only_for_the_bot() {
    let mut window = Window::open(player::json(), &[&field().start()]);
    window.hub.choose_own_options(true);
    window.hub.change_own_options(true);
    window.hub.read_loot();
    window
        .hub
        .switch_loot(&vec!["Sell items".into(), "Keys".into()]);
    assert_eq!(window.hub.loot_file(), "My loot settings");
    window.hub.change_own_options(false);
    assert_eq!(window.hub.loot_file(), gw_json::setup::LOOT_FILE);
}
