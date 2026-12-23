//! The user's own teams: made by hand, taken from the game, and played by the bots that shall have them.

use gw_core::{AttributeId, HeroId};
use gw_json::OwnTeam;
use gw_json::teams::TeamHero;
use gw_json::template;
use gw_sim::{Effect, SimSkill};

use super::*;
use crate::hub::Place;

/// Of JadeBrotherhood.au3, for a Paragon.
const PARAGON: &str = "OQijEqmMKODbe8O2Efjrx0bWMA";
const PLAYER: Place = Place::Player;
const FIRST: Place = Place::Hero(0);

/// Somebody who plays this template.
fn someone(code: &str) -> Character {
    let template = template::read(code).unwrap();
    let character = Character::new().professions(template.primary, template.secondary);
    let attributes = template.attributes.into_iter();
    let character = attributes.fold(character, |one, (id, rank)| {
        one.attribute(AttributeId(id.0), rank)
    });
    let skills = template.skills.into_iter().flatten();
    skills.fold(character, |one, skill| {
        one.skill(SimSkill::new(skill.0, Effect::Nothing))
    })
}

/// In an outpost with these heroes.
fn party(heroes: &[u32]) -> Sim {
    let scenario = field().player(someone(PARAGON));
    let heroes = heroes.iter();
    let scenario = heroes.fold(scenario, |scenario, hero| {
        scenario.hero(HeroId(*hero), someone(PARAGON))
    });
    scenario.start()
}

impl Window {
    fn teams_file(&self) -> PathBuf {
        self.home.0.join("conf/teams.json")
    }

    /// What another start of the program would find.
    fn saved(&self) -> Teams {
        Teams::load(&self.teams_file()).unwrap()
    }

    fn add_hero(&mut self, name: &str) {
        let hero = gw_data::heroes::by_name(name).unwrap();
        self.hub.choose_hero(None, hero);
    }

    /// The names in the shown team, without the player.
    fn heroes(&self) -> Vec<String> {
        let rows = self.hub.team_rows().into_iter().skip(1);
        rows.map(|row| row.name).collect()
    }

    /// Presses Import and waits for the answer.
    fn import(&mut self) {
        self.hub.import_party();
        self.hear_until(|hub| hub.said_about_team().is_some());
    }

    /// Adds a bot with this `party` and selects it.
    fn with_bot(&mut self, name: &str, party: &str) {
        let text = format!(
            r#"{{"format": "BotsHub bot", "version": 1, "name": "{name}", "category": "Farms", "duration": 1,
            "start": "ASPENWOOD_GATE_LUXON", "mode": "normal", "party": {party},
            "actions": [{{"do": "wait", "seconds": 1}}]}}"#
        );
        let file = format!("farms/{name}.json");
        fs::write(self.home.0.join("bots").join(&file), text).unwrap();
        self.hub.read_bots();
        self.hear_until(|hub| hub.bots().iter().any(|bot| bot.name == name));
        self.select_bot(&file);
    }
}

fn idle() -> Player {
    plays(|_: &Session| Ok(()))
}

#[test]
fn a_team_made_by_hand_is_saved_with_each_change() {
    let sim = field().start();
    let mut window = Window::open(idle(), &[&sim]);
    assert!(window.saved() == Teams::default());
    window.hub.show_team(4);
    for name in ["Koss", "Mercenary Hero 2", "Norgu"] {
        window.add_hero(name);
    }
    assert_eq!(window.hub.free_places(), 0);
    // It comes with a line end when it is copied
    window.hub.paste_build(FIRST, &format!("{PARAGON}\r\n"));
    let row = &window.hub.team_rows()[1];
    assert!(row.loads_build && row.template.is_some());
    assert!(
        row.problem
            .as_ref()
            .unwrap()
            .contains("Paragon, not Warrior")
    );

    window.hub.move_hero(0, false);
    window.hub.remove_hero(2);
    let saved = window.saved();
    let koss = TeamHero {
        name: "Koss".into(),
        load_build: true,
        build: PARAGON.into(),
    };
    let heroes = saved.team(4).unwrap().heroes();
    assert_eq!(heroes[0].name, "Mercenary Hero 2");
    assert_eq!(heroes[1..], [koss, TeamHero::default()]);
    assert_eq!(saved.team(8), Teams::default().team(8));
    // The first one that is removed leaves no gap
    window.hub.remove_hero(0);
    assert_eq!(window.heroes(), ["Koss"]);
    assert_eq!(window.saved().team(4).unwrap().heroes()[0].name, "Koss");
}

#[test]
fn a_wrong_code_says_why_and_leaves_the_build() {
    let sim = field().start();
    let mut window = Window::open(idle(), &[&sim]);
    window.hub.paste_build(PLAYER, PARAGON);
    for (pasted, reason) in [
        ("", "no text"),
        // The first letter says what kind of template it is
        ("PQijEqmMKODbe8O2Efjrx0bWMA", "not a skill template"),
        (&PARAGON[..12], "its end is missing"),
    ] {
        window.hub.paste_build(PLAYER, pasted);
        let row = window.hub.team_rows().remove(0);
        assert!(row.problem.unwrap().contains(reason));
        assert_eq!(row.code, PARAGON);
    }
    assert_eq!(window.saved().team(8).unwrap().player_build, PARAGON);
    window.hub.forget_build(PLAYER);
    assert_eq!(window.hub.team_rows()[0].problem, None);
    assert_eq!(window.saved().team(8).unwrap().player().unwrap(), None);
}

#[test]
fn the_builds_of_everyone_are_switched_together() {
    let sim = field().start();
    let mut window = Window::open(idle(), &[&sim]);
    window.add_hero("Koss");
    window.hub.switch_load_all();
    // Also for one that comes later
    window.add_hero("Norgu");
    let loads = |window: &Window| -> Vec<bool> {
        let rows = window.hub.team_rows();
        rows.iter().map(|row| row.loads_build).collect()
    };
    assert_eq!(loads(&window), [true; 3]);
    window.hub.switch_load_build(FIRST);
    assert_eq!(loads(&window), [true, false, true]);
    assert!(!window.hub.loads_all_builds());
    window.hub.switch_load_all();
    window.hub.switch_load_all();
    assert_eq!(loads(&window), [false; 3]);
}

#[test]
fn a_hero_is_found_by_name_or_profession_and_only_once() {
    let sim = field().start();
    let mut window = Window::open(idle(), &[&sim]);
    let names = |window: &Window, search| -> Vec<&str> {
        let heroes = window.hub.heroes_to_choose(search).into_iter();
        heroes.map(|hero| hero.display_name).collect()
    };
    assert_eq!(names(&window, "gen MORG"), ["General Morgahn"]);
    assert!(names(&window, "paragon").contains(&"General Morgahn"));
    assert_eq!(names(&window, "mercenary").len(), 8);
    window.add_hero("General Morgahn");
    assert_eq!(names(&window, "morgahn"), [""; 0]);
}

#[test]
fn a_file_that_cannot_be_read_is_never_overwritten() {
    let sim = party(&[1]);
    let mut window = Window::open(idle(), &[&sim]);
    window.add_hero("Koss");
    // Broken after it was read, and then when it is read again
    let broken = r#"{"team_8": {"hero_1": "Koss",}"#;
    fs::write(window.teams_file(), broken).unwrap();
    window.add_hero("Norgu");
    assert!(!window.hub.can_change_teams());
    window.hub.read_bots();
    window.hear_until(|hub| hub.teams() == &Teams::default());
    window.add_hero("Norgu");
    window.hub.switch_load_all();
    window.hub.import_party();
    let why = window.hub.why_not_change_teams().unwrap();
    assert!(why.contains("conf/teams.json"), "{why}");
    assert_eq!(fs::read_to_string(window.teams_file()).unwrap(), broken);
}

#[test]
fn a_change_is_not_lost_when_an_older_file_arrives() {
    let sim = field().start();
    let mut window = Window::open(idle(), &[&sim]);
    window.hub.read_bots();
    let old = window.next_message();
    assert!(matches!(old, Message::Bots(_)));
    window.add_hero("Koss");
    window.hub.receive(old);
    assert_eq!(window.heroes(), ["Koss"]);
}

#[test]
fn the_party_in_the_game_becomes_a_team() {
    // Norgu, Goren, Tahlkora, a mercenary and Koss
    let sim = party(&[1, 2, 3, 28, 6]);
    let mut window = Window::open(idle(), &[&sim]);
    window.import();
    let names = ["Norgu", "Goren", "Tahlkora", "Mercenary Hero 1", "Koss"];
    assert_eq!(window.heroes(), names);
    let saved = window.saved();
    let team = saved.team(8).unwrap();
    let same = |code: &str| assert_eq!(template::read(code), template::read(PARAGON));
    same(&team.player_build);
    for hero in &team.heroes()[..5] {
        assert!(hero.load_build);
        same(&hero.build);
    }
    // As in the original, the build of the player is only there to be switched on
    assert_eq!(team.player().unwrap(), None);
    assert_eq!(sim.commands(), []);
    let said = |window: &Window| window.hub.said_about_team().unwrap().1.to_owned();
    assert!(!said(&window).contains("only"));

    window.hub.show_team(4);
    window.import();
    assert_eq!(window.heroes(), names[..3]);
    assert!(said(&window).contains("The party has 5, and only the first 3 fit"));
}

#[test]
fn a_team_is_replaced_only_after_the_question() {
    let sim = party(&[1]);
    let mut window = Window::open(idle(), &[&sim]);
    window.add_hero("Koss");
    window.hub.import_party();
    assert!(window.hub.asks_to_replace());
    window.hub.keep_team();
    // The question is about the team that is shown
    window.hub.import_party();
    window.hub.show_team(6);
    window.hub.show_team(8);
    assert!(!window.hub.asks_to_replace());
    assert_eq!(window.heroes(), ["Koss"]);

    window.hub.import_party();
    window.import();
    assert_eq!(window.heroes(), ["Norgu"]);
}

#[test]
fn a_party_that_cannot_be_imported_leaves_the_team() {
    let empty = party(&[]);
    let mut window = Window::open(idle(), &[&empty]);
    window.add_hero("Koss");
    window.hub.import_party();
    window.import();
    let (is_problem, text) = window.hub.said_about_team().unwrap();
    assert!(is_problem && text.contains("no heroes"), "{text}");
    assert_eq!(window.heroes(), ["Koss"]);

    empty.world(|world| world.close_client());
    window.hub.import_party();
    window.import();
    assert!(window.hub.said_about_team().unwrap().0);
    assert_eq!(window.saved().team(8).unwrap().heroes()[0].name, "Koss");
}

#[test]
fn the_choice_for_a_bot_reaches_its_runs_and_is_kept() {
    let sim = field().start();
    let made: Arc<Mutex<Vec<bool>>> = Arc::default();
    let seen = made.clone();
    let bot = Player {
        make: Arc::new(move |_, choices| {
            seen.lock().unwrap().push(choices.own_team);
            Ok(Box::new(Plays(|_: &Session| Ok(()))))
        }),
        python: None,
    };
    let mut window = Window::open(bot.clone(), &[&sim]);
    let koss = r#""heroes": [{"hero": "Koss"}]"#;
    window.with_bot(
        "Needs",
        &format!(r#"{{"team": "bot", "required": true, {koss}}}"#),
    );
    assert_eq!(window.hub.own_team(), Some(OwnTeam::NeedsItsOwn));
    window.hub.switch_own_team();
    assert!(!window.hub.is_own_team_on());
    window.with_bot("Can", &format!(r#"{{"team": "bot", {koss}}}"#));
    window.hub.start();
    window.hear_until_end();
    window.hub.switch_own_team();
    assert!(window.hub.brings_own_team());
    window.hub.start();
    window.hear_until_end();
    window.select_bot("farms/Needs.json");
    window.hub.start();
    window.hear_until_end();
    assert_eq!(*made.lock().unwrap(), [false, true, false]);

    let mut window = Window::open_in(window.home, bot, &[&sim]);
    window.hear_until(|hub| !hub.bots().is_empty());
    window.select_bot("farms/Can.json");
    assert!(window.hub.brings_own_team());
}

#[test]
fn teams_stay_as_they_are_while_a_bot_can_play_with_them() {
    let sims = [party(&[1]), party(&[1])];
    let waits = plays(|session: &Session| session.sleep(ms(10_000)));
    let mut window = Window::open(waits, &[&sims[0], &sims[1]]);
    window.with_bot("Keeps", r#"{"team": "keep"}"#);
    let pause = Pause::at(&sims[0], ms(1_000));
    window.hub.start();
    window.hear_until(|hub| hub.client().unwrap().status() == Status::Running);
    pause.during(|| {
        // This run has nothing to do with the teams, but may be changing its party
        assert!(!window.hub.can_switch_own_team());
        window.add_hero("Koss");
        assert_eq!(window.heroes(), ["Koss"]);
        assert!(window.hub.why_not_import().is_some());
        window.hub.select_client(TWO);
        assert_eq!(window.hub.why_not_import(), None);
        window.hub.select_client(ONE);
    });
    window.hear_until_end();

    window.hub.switch_own_team();
    let pause = Pause::at(&sims[0], ms(1_000));
    window.hub.start();
    window.hear_until(|hub| hub.client().unwrap().status() == Status::Running);
    pause.during(|| {
        window.add_hero("Norgu");
        window.hub.select_client(TWO);
        window.hub.import_party();
        assert!(!window.hub.can_change_teams());
        assert!(!window.hub.asks_to_replace());
        assert_eq!(window.heroes(), ["Koss"]);
    });
    window.hear_until_end();
    assert!(window.hub.can_change_teams());
}
