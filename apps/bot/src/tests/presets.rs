//! Options saved under a name.

use super::*;
use crate::hub::Ask;
use crate::presets::check_name;

/// A window with a shared option that is not the default, to notice that it was saved or replaced.
fn window() -> Window {
    let mut window = Window::open(player::json(), &[&field().start()]);
    window.hub.choose_mode(ModeChoice::Normal);
    window.hub.read_presets();
    window
}

impl Window {
    fn preset_path(&self, name: &str) -> PathBuf {
        self.home.0.join(format!("conf/presets/{name}.json"))
    }

    fn write_preset(&self, name: &str, text: &str) {
        fs::create_dir_all(self.home.0.join("conf/presets")).unwrap();
        fs::write(self.preset_path(name), text).unwrap();
    }

    fn presets(&self) -> Vec<(&str, bool)> {
        let presets = self.hub.presets().iter();
        presets
            .map(|preset| (&*preset.name, preset.options.is_ok()))
            .collect()
    }

    fn problem(&self) -> &str {
        match self.hub.said_about_presets() {
            Some((true, text)) => text,
            said => panic!("no problem: {said:?}"),
        }
    }
}

#[test]
fn a_preset_goes_from_the_shared_options_to_one_bot_and_back() {
    let mut window = window();
    let hub = &mut window.hub;
    hub.change_items(|items| (items.permitted.store, items.bags) = (true, 3));
    assert!(hub.save_preset("  Quiet evening "));
    hub.choose_mode(ModeChoice::Hard);
    hub.change_items(|items| *items = ItemChoices::default());

    hub.choose_own_options(true);
    hub.change_own_options(true);
    assert_eq!(hub.mode(), ModeChoice::Hard);
    hub.use_preset("Quiet evening");
    let is_preset = |hub: &Hub| {
        let items = hub.items();
        (hub.mode(), items.permitted.store, items.bags) == (ModeChoice::Normal, true, 3)
    };
    assert!(is_preset(hub), "{:?}", hub.said_about_presets());
    hub.change_own_options(false);
    assert!(!is_preset(hub));

    // The bot's own ones under another name, for all others
    hub.change_own_options(true);
    hub.choose_district(DistrictChoice::Korea);
    assert!(hub.save_preset("Far away"));
    hub.change_own_options(false);
    hub.use_preset("Far away");
    assert!(is_preset(hub));
    assert_eq!(hub.district(), DistrictChoice::Korea);
    assert_eq!(
        window.presets(),
        [("Far away", true), ("Quiet evening", true)]
    );

    // And the shared ones as they are now for the bot
    let hub = &mut window.hub;
    hub.choose_mode(ModeChoice::Hard);
    hub.change_own_options(true);
    hub.use_shared_options();
    assert_eq!(hub.mode(), ModeChoice::Hard);
}

#[test]
fn a_preset_is_replaced_only_after_a_question() {
    let mut window = window();
    assert!(window.hub.save_preset("Mine"));
    let first = fs::read_to_string(window.preset_path("Mine")).unwrap();
    window.hub.choose_mode(ModeChoice::Hard);
    // The same file on Windows
    assert!(!window.hub.save_preset("mine"));
    let ask = Ask::Replace("Mine".into());
    assert_eq!(window.hub.asks_about_preset(), Some(&ask));
    window.hub.keep_preset();
    assert!(!window.hub.save_preset("Mine"));
    assert_eq!(
        fs::read_to_string(window.preset_path("Mine")).unwrap(),
        first
    );
    assert!(window.hub.save_preset("Mine"));
    assert_eq!(window.presets(), [("Mine", true)]);
    window.hub.choose_mode(ModeChoice::Normal);
    window.hub.use_preset("Mine");
    assert_eq!(window.hub.mode(), ModeChoice::Hard);
}

#[test]
fn files_that_cannot_be_used_are_reported_and_stay_as_they_are() {
    let mut window = window();
    let head = r#""format": "Rust4GW preset""#;
    let broken = [
        ("Another format", r#"{"mode": "hard"}"#.to_owned()),
        ("Half", format!(r#"{{{head}, "version": 1, "mode": "#)),
        ("Newer", format!(r#"{{{head}, "version": 2}}"#)),
        (
            "Outside",
            format!(r#"{{{head}, "version": 1, "loot_file": "../../window"}}"#),
        ),
        (
            "Too many bags",
            format!(r#"{{{head}, "version": 1, "items": {{"bags": 9}}}}"#),
        ),
    ];
    for (name, text) in &broken {
        window.write_preset(name, text);
    }
    window.hub.read_presets();
    assert_eq!(
        window.presets(),
        broken.each_ref().map(|one| (one.0, false))
    );
    for (name, text) in &broken {
        window.hub.use_preset(name);
        assert!(window.problem().contains("cannot be used"), "{name}");
        for _ in 0..2 {
            assert!(!window.hub.save_preset(name));
            assert!(window.problem().contains("not overwritten"), "{name}");
        }
        let now = fs::read_to_string(window.preset_path(name)).unwrap();
        assert_eq!(now, *text);
    }
    assert_eq!(window.hub.mode(), ModeChoice::Normal);
}

#[test]
fn a_preset_is_deleted_only_after_a_question() {
    let mut window = window();
    assert!(window.hub.save_preset("One") && window.hub.save_preset("Two"));
    window.hub.delete_preset("One");
    // Asked about another one
    window.hub.delete_preset("Two");
    assert_eq!(window.presets().len(), 2);
    window.hub.keep_preset();
    window.hub.delete_preset("Two");
    window.hub.delete_preset("Two");
    assert_eq!(window.presets(), [("One", true)]);
    assert!(!window.preset_path("Two").exists());
}

#[test]
fn a_preset_whose_loot_settings_are_gone_says_so() {
    let mut window = window();
    fs::create_dir_all(window.home.0.join("conf/loot")).unwrap();
    let loot = window.home.0.join("conf/loot/Mine.json");
    fs::write(&loot, "{}").unwrap();
    window.hub.choose_loot_file("Mine");
    assert!(window.hub.save_preset("With loot"));
    window.hub.use_preset("With loot");
    assert!(!window.hub.said_about_presets().unwrap().0);
    fs::remove_file(loot).unwrap();
    window.hub.use_preset("With loot");
    assert!(window.problem().contains("\"Mine\" are not there"));
}

// https://learn.microsoft.com/en-us/windows/win32/fileio/naming-a-file
#[test]
fn only_names_that_windows_takes() {
    let good = [
        "Mine",
        "v1.2",
        "Süß 日本",
        "Console",
        "COM",
        "COM10",
        "Mine (2)",
    ];
    for name in good {
        assert_eq!(check_name(name), Ok(()), "{name}");
    }
    let long = "a".repeat(61);
    let bad = [
        "",
        " ",
        "a/b",
        "a\\b",
        "..",
        "a:b",
        "what?",
        "a\nb",
        "end.",
        "end ",
        "con",
        "NUL.txt",
        "Com1",
        "lpt\u{b2}",
        "aux .x",
        &long,
    ];
    for name in bad {
        assert!(check_name(name).is_err(), "{name}");
    }
}
