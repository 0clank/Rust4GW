//! Changing the loot settings.

use gw_engine::InventoryRules;
use gw_json::setup::LOOT_FILE;
use gw_json::{inventory, loot};

use crate::loot_tree::{Row, RowKind};

use super::*;

/// A window that keeps the choices of each run.
fn window() -> (Window, Arc<Mutex<Vec<Choices>>>) {
    let made: Arc<Mutex<Vec<Choices>>> = Arc::default();
    let seen = made.clone();
    let player = Player {
        make: Arc::new(move |_, choices| {
            seen.lock().unwrap().push(choices);
            Ok(Box::new(Plays(|_: &Session| Ok(()))))
        }),
        python: None,
    };
    let mut window = Window::open(player, &[&field().start()]);
    window.hub.read_loot();
    (window, made)
}

impl Window {
    fn loot_path(&self, name: &str) -> PathBuf {
        self.home.0.join(format!("conf/loot/{name}.json"))
    }

    fn write_loot(&self, name: &str, text: &str) {
        fs::create_dir_all(self.home.0.join("conf/loot")).unwrap();
        fs::write(self.loot_path(name), text).unwrap();
    }

    fn switch(&mut self, path: &str) {
        let path = path.split('.').map(str::to_owned).collect();
        self.hub.switch_loot(&path);
    }

    fn row(&self, path: &str) -> Option<&Row> {
        let mut rows = self.hub.loot().rows().iter();
        rows.find(|row| row.path.join(".") == path)
    }

    /// How many are on, and how many there are.
    fn count(&self, path: &str) -> (usize, usize) {
        match self.row(path).unwrap().kind {
            RowKind::Group { on, all, .. } => (on, all),
            RowKind::Setting { .. } => panic!("{path} is no group"),
        }
    }

    fn shown(&self) -> Vec<String> {
        let rows = self.hub.loot().rows().iter();
        rows.map(|row| row.path.join(".")).collect()
    }
}

#[test]
fn the_first_change_goes_into_a_copy_that_the_next_run_uses() {
    let (mut window, made) = window();
    // Nothing is written before
    assert!(!window.home.0.join("conf/loot").exists());
    window.switch("Sell items.Keys");
    assert_eq!(window.hub.loot().problem(), None);
    assert!(!window.loot_path(LOOT_FILE).exists());
    assert_eq!(window.hub.loot_file(), "My loot settings");
    let names = [
        (LOOT_FILE.to_owned(), false),
        ("My loot settings".to_owned(), true),
    ];
    assert_eq!(window.hub.loot_files(), names);

    window.switch("Pick up items.Keys");
    assert_eq!(
        fs::read_dir(window.home.0.join("conf/loot"))
            .unwrap()
            .count(),
        1
    );
    window.hub.start();
    window.hear_until_end();
    let choices = made.lock().unwrap().pop().unwrap();
    // Off in the default settings, and the other one on
    assert!(!inventory::defaults().unwrap().has("Sell items.Keys"));
    assert!(choices.item_rules.has("Sell items.Keys"));
    assert_ne!(choices.loot, loot::defaults().unwrap());
    // Everything else is as before
    window.switch("Sell items.Keys");
    window.switch("Pick up items.Keys");
    let path = window.loot_path("My loot settings");
    assert_eq!(loot::load(&path).unwrap(), loot::defaults().unwrap());
    assert_eq!(
        inventory::load(&path).unwrap(),
        inventory::defaults().unwrap()
    );
}

#[test]
fn the_default_file_of_the_user_and_older_copies_are_not_changed() {
    let (mut window, _) = window();
    let text = r#"{"Sell items": {"Keys": false}}"#;
    window.write_loot(LOOT_FILE, text);
    window.write_loot("My loot settings", text);
    window.hub.read_loot();
    window.switch("Sell items");
    assert_eq!(window.hub.loot_file(), "My loot settings 2");
    for (name, sells) in [
        (LOOT_FILE, false),
        ("My loot settings", false),
        ("My loot settings 2", true),
    ] {
        let rules = inventory::load(&window.loot_path(name)).unwrap();
        assert_eq!(rules.has("Sell items.Keys"), sells, "{name}");
    }
}

const SMALL: &str = r#"{
    "Pick up items": {"Gold": true, "Scrolls": {"Blue": true, "Gold": {"Urgoz": false}}},
    "Salvage items": {"Swords": {"Req 1": false, "Req 10": true}}}"#;

fn small() -> Window {
    let (mut window, _) = window();
    window.write_loot("Mine", SMALL);
    window.hub.choose_loot_file("Mine");
    window.hub.read_loot();
    window
}

#[test]
fn a_whole_group_is_switched_on_first_and_then_off() {
    let mut window = small();
    let ticked = |window: &Window| {
        let path = window.loot_path("Mine");
        let rules: InventoryRules = inventory::load(&path).unwrap();
        ["Req 1", "Req 10"].map(|name| rules.has(&format!("Salvage items.Swords.{name}")))
    };
    assert_eq!(window.count("Salvage items"), (1, 2));
    window.switch("Salvage items");
    assert_eq!(
        (window.count("Salvage items"), ticked(&window)),
        ((2, 2), [true; 2])
    );
    window.switch("Salvage items.Swords");
    assert_eq!(
        (window.count("Salvage items"), ticked(&window)),
        ((0, 2), [false; 2])
    );
    assert_eq!(window.count("Pick up items"), (2, 3));
}

#[test]
fn groups_open_and_a_search_shows_and_switches_only_what_fits() {
    let mut window = small();
    let path = |text: &str| text.split('.').map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(window.shown(), ["Pick up items", "Salvage items"]);
    window.hub.loot_mut().open_or_close(&path("Pick up items"));
    let open = [
        "Pick up items",
        "Pick up items.Gold",
        "Pick up items.Scrolls",
        "Salvage items",
    ];
    assert_eq!(window.shown(), open);

    // Not Req 10, although it begins with it
    window.hub.loot_mut().search_for("sword 1");
    let found = [
        "Salvage items",
        "Salvage items.Swords",
        "Salvage items.Swords.Req 1",
    ];
    assert_eq!(window.shown(), found);
    assert_eq!(window.count("Salvage items"), (0, 1));
    window
        .hub
        .loot_mut()
        .open_or_close(&path("Salvage items.Swords"));
    assert_eq!(window.shown(), found[..2]);

    // In the group are others that do not fit, and nobody sees them now
    window.hub.loot_mut().search_for("GOLD pick");
    window.switch("Pick up items.Scrolls");
    window.hub.loot_mut().search_for("req 10");
    window.switch("Salvage items");
    window.hub.loot_mut().search_for("");
    assert_eq!(window.shown(), open);
    assert_eq!(window.count("Pick up items.Scrolls"), (2, 2));
    assert_eq!(window.count("Salvage items"), (0, 2));

    window.hub.loot_mut().open_all();
    assert_eq!(window.shown().len(), 10);
    window.hub.loot_mut().close_all();
    assert_eq!(window.shown().len(), 2);
}

#[test]
fn a_file_that_cannot_be_read_is_not_overwritten() {
    let mut window = small();
    // Broken by hand while the page is open
    for text in [
        r#"{"Salvage items": {"Swords": {"Req 1": false}"#,
        r#"{"Salvage items": 1}"#,
    ] {
        window.write_loot("Mine", text);
        window.switch("Salvage items");
        assert!(window.hub.loot().problem().unwrap().contains("Mine"));
        assert_eq!(fs::read_to_string(window.loot_path("Mine")).unwrap(), text);
    }
    window.hub.read_loot();
    assert!(window.shown().is_empty() && window.hub.loot().problem().is_some());

    // One that is gone does not come back with only one setting in it
    fs::remove_file(window.loot_path("Mine")).unwrap();
    window.switch("Salvage items");
    window.hub.read_loot();
    assert!(window.hub.loot().problem().unwrap().contains("not there"));
    assert!(!window.loot_path("Mine").exists());

    window.write_loot("Mine", SMALL);
    window.hub.read_loot();
    assert_eq!(window.hub.loot().problem(), None);
    // What was changed by hand meanwhile stays
    window.write_loot("Mine", &SMALL.replace("\"Blue\": true", "\"Blue\": false"));
    window.switch("Salvage items");
    assert_eq!(window.count("Pick up items"), (1, 3));
    assert_eq!(window.count("Salvage items"), (2, 2));
}

#[test]
fn a_reset_keeps_what_was_in_the_file_and_the_next_run_uses_the_defaults() {
    let (mut window, made) = window();
    // The program's own are the defaults already
    assert!(!window.hub.loot().can_reset());
    // The second one is broken
    for (text, kept) in [(SMALL, "Mine before reset"), ("{", "Mine before reset 2")] {
        window.write_loot("Mine", text);
        window.hub.choose_loot_file("Mine");
        window.hub.read_loot();
        assert!(window.hub.loot().can_reset());
        window.hub.reset_loot();
        assert_eq!(window.hub.loot().problem(), None);
        assert!(window.hub.loot().said().unwrap().contains(kept));
        assert!(!window.hub.loot().can_reset());
        assert_eq!(fs::read_to_string(window.loot_path(kept)).unwrap(), text);
        assert!(window.hub.loot_files().contains(&(kept.to_owned(), false)));
    }
    // Pressed again, it makes no more copies
    window.hub.reset_loot();
    assert!(!window.loot_path("Mine before reset 3").exists());

    window.hub.start();
    window.hear_until_end();
    let choices = made.lock().unwrap().pop().unwrap();
    assert_eq!(choices.loot_file, "Mine");
    assert_eq!(choices.loot, loot::defaults().unwrap());
    assert_eq!(choices.item_rules, inventory::defaults().unwrap());
}

#[test]
fn a_reset_brings_back_a_file_that_is_gone() {
    let (mut window, _) = window();
    window.hub.choose_loot_file("Mine");
    window.hub.read_loot();
    assert!(window.hub.loot().problem().is_some());
    window.hub.reset_loot();
    assert_eq!(window.hub.loot().problem(), None);
    let rules = inventory::load(&window.loot_path("Mine")).unwrap();
    assert_eq!(rules, inventory::defaults().unwrap());
    assert!(window.hub.loot_files().contains(&("Mine".to_owned(), true)));
}
