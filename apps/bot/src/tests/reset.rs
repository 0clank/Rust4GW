//! All settings back to the default ones.

use super::*;
use crate::settings::{self, Settings};

const KEPT: &str = "conf/window.before-reset.json";

impl Window {
    fn saved_settings(&self) -> Settings {
        let (settings, problem) = settings::load(&self.home.0);
        assert_eq!(problem, None);
        settings
    }

    fn reset(&mut self) {
        self.hub.reset_settings();
        assert!(self.hub.asks_to_reset());
        self.hub.reset_settings();
        assert!(!self.hub.asks_to_reset());
    }
}

#[test]
fn a_reset_changes_shared_and_own_options_but_not_what_the_user_made() {
    let mut window = Window::open(player::json(), &[&field().start()]);
    let hub = &mut window.hub;
    hub.choose_mode(ModeChoice::Normal);
    hub.switch_repeat();
    hub.switch_hide_followers();
    hub.change_general(|general| general.flash_whispers ^= true);
    hub.read_presets();
    assert!(hub.save_preset("Mine"));
    hub.read_loot();
    hub.switch_loot(&vec!["Sell items".into(), "Keys".into()]);
    hub.choose_own_options(true);
    hub.change_own_options(true);
    hub.choose_district(DistrictChoice::Korea);
    let game = PathBuf::from("first/Gw.exe");
    hub.add_game(game.clone());
    hub.choose_login(&game, LoginChoice::Steam);
    let before = window.saved_settings();
    assert!(!before.own_options.is_empty() && before.loot_file.is_some());

    window.reset();
    let expected = Settings {
        games: vec![game.clone()],
        logins: [(game, LoginChoice::Steam)].into(),
        ..Settings::default()
    };
    assert_eq!(window.saved_settings(), expected);
    let hub = &window.hub;
    assert_eq!(hub.mode(), ModeChoice::Hard);
    assert!(!hub.has_own_options() && !hub.repeats());
    assert!(hub.bot().is_some());
    assert!(window.home.0.join("conf/presets/Mine.json").exists());
    let loot = window.home.0.join("conf/loot/My loot settings.json");
    assert!(loot.exists());

    let kept = fs::read_to_string(window.home.0.join(KEPT)).unwrap();
    assert_eq!(serde_json::from_str::<Settings>(&kept).unwrap(), before);
    // Again, it would replace the old settings with the default ones
    assert!(window.hub.why_not_reset().is_some());
    window.hub.reset_settings();
    window.hub.reset_settings();
    assert_eq!(fs::read_to_string(window.home.0.join(KEPT)).unwrap(), kept);
}

#[test]
fn nothing_is_reset_without_an_answer_or_while_a_bot_runs() {
    let sim = field().start();
    let pause = Pause::at(&sim, Duration::from_secs(1));
    let bot = plays(|session: &Session| session.sleep(Duration::from_secs(2)));
    let mut window = Window::open(bot, &[&sim]);
    window.hub.choose_mode(ModeChoice::Normal);
    window.hub.reset_settings();
    window.hub.keep_settings();
    window.hub.reset_settings();
    assert_eq!(window.hub.mode(), ModeChoice::Normal);

    // Asked before the bot was started
    window.hub.start();
    pause.during(|| {
        assert!(!window.hub.asks_to_reset());
        window.hub.reset_settings();
        window.hub.reset_settings();
    });
    assert_eq!(window.hub.mode(), ModeChoice::Normal);
    window.hear_until_end();
    window.reset();
    assert_eq!(window.hub.mode(), ModeChoice::Hard);
}

#[test]
fn nothing_is_reset_if_the_old_settings_cannot_be_kept() {
    let mut window = Window::open(player::json(), &[&field().start()]);
    window.hub.choose_mode(ModeChoice::Normal);
    // Nothing can be written there
    fs::create_dir_all(window.home.0.join(KEPT)).unwrap();
    window.reset();
    assert_eq!(window.saved_settings().mode, ModeChoice::Normal);
    let problem = window.hub.settings_problem().unwrap();
    assert!(problem.contains("Nothing was reset"), "{problem}");
}
