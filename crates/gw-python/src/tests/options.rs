//! The options of the user that count for every bot.

use gw_data::{ITEMS, SKILLS};
use gw_json::Status;

use super::*;

#[test]
fn weapons_and_status_are_set_before_the_script_begins() {
    let folder = Folder::new();
    let bot = folder.bot(&["print('Begin')", LEAVE]);
    let sim = scenario(field()).start();
    let start = Start {
        general: GeneralOptions {
            weapon_set: Some(4),
            status: Some(Status::Online),
            ..GeneralOptions::default()
        },
        ..start_of(&bot)
    };
    let run = play_start(&start, &sim, Control::new());
    assert_eq!(run.result, Ok(()));
    let (weapons, status) = sim.world(|world| (world.weapon_set(), world.status()));
    assert_eq!(weapons.map(WeaponSet::number), Some(4));
    assert_eq!(status, Some(OnlineStatus::Online));
    let messages = run.messages(Level::Info);
    let place = |text| messages.iter().position(|one| *one == text);
    assert!(place("Using weapon set 4").unwrap() < place("Begin").unwrap());
}

#[test]
fn a_feast_is_kept_up_on_every_way_of_a_script_that_asks_for_nothing() {
    let feast = ITEMS.id("EMPOWERING_FEAST").unwrap();
    let supplied = SKILLS.id("WELL_SUPPLIED").unwrap();
    // 24 ways of about 5 seconds, so more often than an item without any effect
    let legs = "[(0, 3000), (0, 0)] * 12";
    for way in [
        format!("gw.move.follow({legs})"),
        format!("for at in {legs}: gw.move.run_to(at)"),
    ] {
        for (is_wanted, uses) in [(false, 0..=0), (true, 4..=6)] {
            let folder = Folder::new();
            let bot = folder.bot(&[LEAVE, &way]);
            let stuff = Stuff::new(feast).stack(20).effect(supplied, ms(25_000));
            let sim = scenario(field()).carries(stuff).start();
            let allowed = Allowed {
                feast: is_wanted,
                ..Allowed::default()
            };
            let run = play_allowing(&bot, allowed, &sim);
            assert_eq!(run.result, Ok(()), "{way}");
            let used = 20 - sim.world(|world| world.carried(feast));
            assert!(uses.contains(&used), "{way}: {used}");
        }
    }
}
