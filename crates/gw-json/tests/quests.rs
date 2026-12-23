//! Quests, missions, dungeons and traders in JSON bots: the fields that campaign steps do not have.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::*;
use gw_api::travel::Districts;
use gw_core::*;
use gw_engine::{LootRules, TradeTown};
use gw_json::{Choices, JsonBot, read_text};
use gw_sim::*;

// GWA2_ID_Maps.au3: ID_ASPENWOOD_GATE_LUXON, ID_MOUNT_QINKAI
const GATE: MapId = MapId(389);
const FIELD: MapId = MapId(200);
// GWA2_ID_Quests.au3: ID_QUEST_LOST_TREASURE_OF_KING_HUNDAR, Deldrimor.au3 has 0x838201 for it
const QUEST: QuestId = QuestId(0x382);
const TAKE: DialogId = DialogId(0x838201);
const REWARD: DialogId = DialogId(0x838207);

fn bot(actions: &[&str]) -> JsonBot {
    let start = TradeTown::EyeOfTheNorth.map().unwrap();
    let start = match actions.iter().any(|action| action.contains("\"buy\"")) {
        true => start.0,
        false => GATE.0,
    };
    let text = format!(
        r#"{{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Test", "duration": 20,
        "free_slots": 0, "start": {start}, "party": {{"team": "keep"}},
        "fight": {{"loot": false, "chests": false}}, "actions": [{}]}}"#,
        actions.join(", ")
    );
    let file = read_text(&text, Path::new("test.json"), std::time::SystemTime::now()).unwrap();
    assert_eq!(file.not_built_yet(), []);
    let wanted = [("Gold".to_owned(), true)];
    let choices = Choices {
        loot: LootRules::new(wanted),
        ..Choices::new(Districts::Europe, Difficulty::Normal)
    };
    JsonBot::new(&file, choices).unwrap()
}

/// Open in all directions.
fn ground() -> Ground {
    let edge = |y| Edge {
        y,
        left: -2_000.0,
        right: 12_000.0,
    };
    Ground::drawn(&[]).trapezoid(Trapezoid {
        plane: 0,
        top: edge(2_000.0),
        bottom: edge(-2_000.0),
    })
}

fn gate() -> Map {
    let gate = Map::outpost(GATE, at(0.0, 0.0)).ground(ground());
    gate.exit(at(500.0, 0.0), FIELD, at(0.0, 0.0))
}

fn field() -> Map {
    Map::explorable(FIELD, at(0.0, 0.0)).ground(ground())
}

const EXIT: &str = r#"{"do": "exit", "at": [500, 0], "map": "MOUNT_QINKAI"}"#;

fn answers(sim: &Sim) -> usize {
    count(sim, |command| matches!(command, Command::Dialog(_)))
}

#[test]
fn the_quest_log_says_which_talks_are_left_out() {
    let reward =
        r#"{"do": "talk", "at": [300, 300], "dialogs": ["0x838207"], "skip_if_done": true}"#;
    let take = r#"{"do": "talk", "at": [300, 300], "dialogs": ["0x838201"], "skip_if_done": true}"#;
    // What is in the log, and how many answers are needed until it is taken again
    type Change = fn(&mut World);
    let cases: [(Change, usize); 3] = [
        (|_| {}, 1),
        (|world| world.take_quest(QUEST), 0),
        (
            |world| {
                world.take_quest(QUEST);
                world.finish_quest(QUEST);
            },
            2,
        ),
    ];
    for (change, needed) in cases {
        let npc = Npc::at(300.0, 300.0)
            .answer(TAKE, |world| world.take_quest(QUEST))
            .answer(REWARD, |world| world.end_quest(QUEST));
        let sim = Scenario::new(gate().npc(npc)).start();
        sim.world(change);
        assert_eq!(play(&bot(&[reward, take]), &sim).result, Ok(()));
        assert_eq!(answers(&sim), needed);
        assert_eq!(sim.world(|world| world.quests()), [QUEST]);
    }
}

#[test]
fn a_quest_that_nobody_gives_fails_the_run() {
    let take = r#"{"do": "talk", "at": [300, 300], "dialogs": ["0x838201"], "skip_if_done": true}"#;
    let sim = Scenario::new(gate().npc(Npc::at(300.0, 300.0))).start();
    let played = play(&bot(&[take]), &sim);
    assert!(played.error().contains("talk"), "{}", played.error());
}

#[test]
fn an_abandoned_quest_is_gone_and_one_that_is_not_there_is_no_mistake() {
    let abandon = r#"{"do": "abandon", "quest": "LOST_TREASURE_OF_KING_HUNDAR"}"#;
    let sim = Scenario::new(gate()).start();
    sim.world(|world| world.take_quest(QUEST));
    let bot = bot(&[abandon, abandon]);
    assert_eq!(play(&bot, &sim).result, Ok(()));
    assert_eq!(sim.world(|world| world.quests()), []);
    let is_abandon = |command: &Command| matches!(command, Command::AbandonQuest(_));
    assert_eq!(count(&sim, is_abandon), 1);
}

#[test]
fn the_chest_at_the_end_gives_what_the_user_wants() {
    const OTHER: ModelId = ModelId(1);
    let place = at(1_000.0, 0.0);
    let inside = [Stuff::gold(70), Stuff::new(OTHER)];
    let field = field().end_chest(place, inside);
    let sim = Scenario::new(gate()).map(field).start();
    let actions = [
        EXIT,
        r#"{"do": "use", "at": [1000, 0]}"#,
        // The file has no loot in its fights, but here it is meant
        r#"{"do": "loot"}"#,
        r#"{"do": "resign"}"#,
    ];
    assert_eq!(play(&bot(&actions), &sim).result, Ok(()));
    assert_eq!(sim.world(|world| world.gold().carried), 70);
    assert_eq!(sim.world(|world| world.carried(OTHER)), 0);
}

#[test]
fn an_exit_leads_into_another_part_of_the_same_map() {
    let first = field().exit(at(1_000.0, 0.0), FIELD, at(9_000.0, 0.0));
    let second = Map::explorable(FIELD, at(9_000.0, 0.0)).foe(Foe::at(11_000.0, 0.0));
    let sim = Scenario::new(gate())
        .map(first)
        .map(second)
        .player(Character::new().damage(200))
        .start();
    let actions = [
        EXIT,
        r#"{"do": "run", "points": [[800, 0]]}"#,
        r#"{"do": "exit", "at": [1000, 0], "map": "MOUNT_QINKAI", "part": true}"#,
        r#"{"do": "clear", "at": [11000, 0]}"#,
    ];
    let played = play(&bot(&actions), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.numbers(), [1, 2, 3, 4]);
    assert_eq!(arrivals(&sim, FIELD).len(), 2);
    let killed = |entry: &Entry| matches!(entry.what, Happened::Died(_));
    assert_eq!(sim.log().iter().filter(|entry| killed(entry)).count(), 1);
}

/// The outpost and its mission have the same ID. The mission has a foe, and the outpost an NPC that lets the party in.
fn mission(lets_in: bool) -> Sim {
    let npc = Npc::at(300.0, 0.0).answer(DialogId(0x88), move |world| {
        if lets_in {
            world.change_map(GATE);
        }
    });
    let mission = Map::explorable(GATE, at(0.0, 0.0)).foe(Foe::at(2_000.0, 0.0));
    Scenario::new(Map::outpost(GATE, at(0.0, 0.0)).ground(ground()).npc(npc))
        .map(mission)
        .player(Character::new().damage(200))
        .start()
}

const ENTER: [&str; 3] = [
    r#"{"do": "talk", "at": [300, 0], "dialogs": ["0x88"]}"#,
    r#"{"do": "wait_map", "map": "ASPENWOOD_GATE_LUXON", "mission": true}"#,
    r#"{"do": "clear", "at": [2000, 0]}"#,
];

#[test]
fn a_mission_with_the_id_of_its_outpost_is_waited_for() {
    let sim = mission(true);
    assert_eq!(play(&bot(&ENTER), &sim).result, Ok(()));
    // The first dialog is lost: it is given again, and nothing is done in the outpost
    let sim = mission(true);
    sim.world(|world| world.lose_next_of(1, |command| matches!(command, Command::Dialog(_))));
    let played = play(&bot(&ENTER), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(answers(&sim), 2);
}

#[test]
fn a_mission_that_does_not_begin_is_not_played_in_the_outpost() {
    let sim = mission(false);
    let played = play(&bot(&ENTER), &sim);
    assert!(matches!(played.result, Err(Error::Failed(_))));
    assert!(!played.numbers().contains(&3), "{:?}", played.steps);
}

#[test]
fn a_second_run_buys_nothing_and_ends_the_repeating() {
    // GWA2_ID_Items.au3: ID_BONE. Utils.au3: NPCCoordinatesInTown
    const BONE: ModelId = ModelId(921);
    let trader = Npc::at(-1_850.0, 875.0).material_trader([(BONE, 100)]);
    let town = TradeTown::EyeOfTheNorth.map().unwrap();
    let town = Map::outpost(town, at(-1_500.0, 1_000.0)).npc(trader);
    let gold = Gold {
        carried: 0,
        stored: 5_000,
    };
    let sim = Scenario::new(town).gold(gold).start();
    let bot = bot(&[r#"{"do": "buy", "material": "BONE", "amount": 50, "gold": 1000}"#]);
    assert_eq!(play(&bot, &sim).result, Ok(()));
    assert!(matches!(play(&bot, &sim).result, Err(Error::Refused(_))));
    let (bones, gold) = sim.world(|world| (world.carried(BONE), world.gold().stored));
    assert_eq!((bones, gold), (50, 4_500));

    // Too little gold needs the user as well
    sim.world(|world| world.set_gold(Gold::default()));
    let bot = self::bot(&[r#"{"do": "buy", "material": "BONE", "amount": 90, "gold": 1000}"#]);
    let played = play(&bot, &sim);
    assert!(matches!(played.result, Err(Error::Refused(_))));
    assert!(
        played.error().contains("not enough gold"),
        "{}",
        played.error()
    );
}
