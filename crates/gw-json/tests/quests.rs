//! Quests, missions, dungeons and traders in JSON bots: the fields that campaign steps do not have.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;
use std::time::Duration;

use common::*;
use gw_api::travel::Districts;
use gw_core::*;
use gw_engine::{LootRules, TradeTown};
use gw_json::{Choices, JsonBot, read_file, read_text};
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
        left: -30_000.0,
        right: 30_000.0,
    };
    Ground::drawn(&[]).trapezoid(Trapezoid {
        plane: 0,
        top: edge(25_000.0),
        bottom: edge(-25_000.0),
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

/// The game points to the exit, to foes, to somebody who wants to be defended after a first talk, and to who gives the reward.
#[test]
fn a_quest_is_followed_from_marker_to_marker_until_it_is_done() {
    let (first, second) = (at(1_500.0, 0.0), at(1_500.0, 2_500.0));
    let foe = |at: Position| Foe::at(at.x + 600.0, at.y).health(200);
    let field = field().foe(foe(first)).foe(foe(second));
    let go_on = DialogId(0x838204);
    let npc = Npc::at(1_500.0, 2_600.0)
        .answer(go_on, |world| {
            world.after(ms(40_000), |world| world.finish_quest(QUEST))
        })
        .answer(REWARD, |world| world.end_quest(QUEST));
    let sim = Scenario::new(gate())
        .map(field.npc(npc))
        .player(Character::new().damage(200))
        .start();
    sim.world(|world| {
        world.take_quest(QUEST);
        world.mark_quest(QUEST, GATE, at(500.0, 0.0));
        world.mark_quest(QUEST, FIELD, first);
        // Another quest was taken after it
        world.take_quest(QuestId(5));
        world.after(ms(60_000), move |world| {
            world.mark_quest(QUEST, FIELD, second)
        });
    });
    let actions = [
        r#"{"do": "quest", "quest": "LOST_TREASURE_OF_KING_HUNDAR", "seconds": 300}"#,
        r#"{"do": "talk", "marker": "LOST_TREASURE_OF_KING_HUNDAR", "dialogs": [{"reward": "LOST_TREASURE_OF_KING_HUNDAR"}]}"#,
    ];
    assert_eq!(play(&bot(&actions), &sim).result, Ok(()));
    assert!(sim.now() > ms(100_000));
    assert_eq!(sim.world(|world| world.foes().len()), 0);
    assert_eq!(sim.world(|world| world.quests()), [QuestId(5)]);
}

#[test]
fn a_party_that_was_wiped_and_sent_to_town_goes_back_to_the_marker() {
    let sim = Scenario::new(gate()).map(field()).start();
    sim.world(|world| {
        world.take_quest(QUEST);
        world.mark_quest(QUEST, GATE, at(500.0, 0.0));
        world.mark_quest(QUEST, FIELD, at(3_000.0, 0.0));
        world.after(ms(60_000), |world| {
            world.kill_party();
            world.after(ms(4_000), |world| world.change_map(GATE));
        });
        world.after(ms(200_000), |world| world.finish_quest(QUEST));
    });
    let quest = r#"{"do": "quest", "quest": "LOST_TREASURE_OF_KING_HUNDAR", "seconds": 900}"#;
    let played = play(&bot(&[quest]), &sim);
    assert_eq!(played.warnings_with("leads back"), 1);
    assert_eq!(played.result, Ok(()));
    let goes_there = |(when, command): &(Duration, Command)| {
        let to = at(3_000.0, 0.0);
        *when > ms(64_000) && matches!(command, Command::Move(at) if at.distance_to(to) < 200.0)
    };
    assert!(sim.commands().iter().any(goes_there));
}

/// The reward can be had already, but the party comes back from town: nobody whose name could be read is in sight.
#[test]
fn who_is_known_by_name_is_found_at_the_marker() {
    let place = at(9_000.0, 0.0);
    let su = Npc::at(place.x + 200.0, place.y)
        .name("Su")
        .answer(REWARD, |world| world.end_quest(QUEST));
    let sim = Scenario::new(gate()).map(field().npc(su)).start();
    sim.world(|world| {
        world.take_quest(QUEST);
        world.mark_quest(QUEST, FIELD, place);
        world.finish_quest(QUEST);
    });
    let talk = r#"{"do": "talk", "marker": "LOST_TREASURE_OF_KING_HUNDAR", "name": "Su", "dialogs": [{"reward": "LOST_TREASURE_OF_KING_HUNDAR"}]}"#;
    assert_eq!(play(&bot(&[EXIT, talk]), &sim).result, Ok(()));
    assert_eq!(sim.world(|world| world.quests()), []);
}

/// Nobody has recorded which of the exits leads to the map of the quest.
#[test]
fn an_exit_can_be_the_one_that_the_game_points_to() {
    let sim = Scenario::new(gate()).map(field()).start();
    sim.world(|world| {
        world.take_quest(QUEST);
        world.mark_quest(QUEST, GATE, at(500.0, 0.0));
    });
    let exit = r#"{"do": "exit", "marker": "LOST_TREASURE_OF_KING_HUNDAR", "map": "MOUNT_QINKAI"}"#;
    assert_eq!(play(&bot(&[exit]), &sim).result, Ok(()));
}

#[test]
fn a_quest_that_does_not_go_on_or_is_not_there_is_an_error() {
    let quest = r#"{"do": "quest", "quest": "LOST_TREASURE_OF_KING_HUNDAR", "seconds": 120}"#;
    for is_there in [false, true] {
        let sim = Scenario::new(gate()).map(field()).start();
        if is_there {
            sim.world(|world| world.take_quest(QUEST));
        }
        let played = play(&bot(&[EXIT, quest]), &sim);
        let why = match is_there {
            true => "is not done after 2 minutes",
            false => "is not in the quest log",
        };
        assert!(played.error().contains(why), "{}", played.error());
    }
}

/// Whoever had to live for it is dead, so nobody there has anything more to say.
#[test]
fn a_quest_that_has_come_to_nothing_is_not_waited_for() {
    let place = at(2_000.0, 0.0);
    let silent = Npc::at(place.x + 100.0, place.y);
    let sim = Scenario::new(gate()).map(field().npc(silent)).start();
    sim.world(|world| {
        world.take_quest(QUEST);
        world.mark_quest(QUEST, FIELD, place);
    });
    let quest = r#"{"do": "quest", "quest": "LOST_TREASURE_OF_KING_HUNDAR", "seconds": 1800}"#;
    let played = play(&bot(&[EXIT, quest]), &sim);
    assert!(
        played.error().contains("does not go on"),
        "{}",
        played.error()
    );
    assert!(sim.now() < ms(600_000), "{:?}", sim.now());
}

/// The party goes to meet it each time it comes near, and never gets to it.
#[test]
fn a_foe_that_only_passes_by_is_no_sign_that_the_quest_goes_on() {
    let place = at(2_000.0, 0.0);
    // Across the edge of the 2,500 around the marker, for 3.5 s each time
    let way = [at(-3_000.0, 2_400.0), at(7_000.0, 2_400.0)];
    let passes = Foe::at(way[0].x, way[0].y).notices(0.0);
    let passes = passes.patrols(400.0, way);
    let sim = Scenario::new(gate()).map(field().foe(passes)).start();
    sim.world(|world| {
        world.take_quest(QUEST);
        world.mark_quest(QUEST, FIELD, place);
    });
    let quest = r#"{"do": "quest", "quest": "LOST_TREASURE_OF_KING_HUNDAR", "seconds": 1800}"#;
    let played = play(&bot(&[EXIT, quest]), &sim);
    assert!(
        played.error().contains("does not go on"),
        "{}",
        played.error()
    );
    assert!(sim.now() < ms(600_000), "{:?}", sim.now());
}

#[test]
fn without_a_marker_the_place_in_the_file_counts() {
    let talk = |place: &str| {
        format!(
            r#"{{"do": "talk", {place} "marker": "LOST_TREASURE_OF_KING_HUNDAR", "dialogs": ["0x838201"]}}"#
        )
    };
    let sim = || {
        let npc = |x| Npc::at(x, 300.0).answer(TAKE, |world| world.take_quest(QUEST));
        Scenario::new(gate().npc(npc(300.0))).start()
    };
    let with_place = talk(r#""at": [300, 300],"#);
    assert_eq!(play(&bot(&[&with_place]), &sim()).result, Ok(()));
    let played = play(&bot(&[&talk("")]), &sim());
    assert!(played.error().contains("points to no place"));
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

/// One of the bots that come with the program.
fn bot_of(file: &str) -> JsonBot {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bots");
    let file = read_file(&path.join(file), june()).unwrap();
    let choices = Choices {
        loot: LootRules::new([("Gold".to_owned(), true)]),
        ..Choices::new(Districts::Europe, Difficulty::Normal)
    };
    JsonBot::new(&file, choices).unwrap()
}

fn strong() -> Character {
    Character::new().health(5_000).damage(500)
}

/// The points are those of Deldrimor.au3.
#[test]
fn deldrimor_goes_on_with_the_quest_as_the_last_run_left_it() {
    // GWA2_ID_Maps.au3: ID_UMBRAL_GROTTO, ID_BOREAL_STATION, ID_SNOWMEN_LAIR
    let (grotto, station, lair) = (MapId(639), MapId(675), MapId(701));
    let giver = Npc::at(-23_886.0, 13_881.0)
        .answer(TAKE, |world| world.take_quest(QUEST))
        .answer(REWARD, |world| world.end_quest(QUEST))
        .answer(DialogId(0x84), move |world| world.change_map(lair));
    let chest = [Stuff::gold(50)];
    let sim = Scenario::new(
        Map::outpost(grotto, at(-23_000.0, 13_000.0))
            .ground(ground())
            .npc(giver),
    )
    .map(Map::outpost(station, at(0.0, 0.0)).ground(ground()))
    .map(
        Map::explorable(lair, at(-14_000.0, 15_900.0))
            .ground(ground())
            .foe(Foe::at(-14_610.0, 12_352.0))
            .foe(Foe::at(-13_843.0, -17_345.0))
            .end_chest(at(-7_770.0, -18_800.0), chest),
    )
    .player(strong())
    .start();
    let bot = bot_of("titles/deldrimor.json");
    assert_eq!(play(&bot, &sim).result, Ok(()));
    assert_eq!(sim.world(|world| world.gold().carried), 50);
    // The dungeon is done, so there is a reward now
    sim.world(|world| world.finish_quest(QUEST));
    assert_eq!(play(&bot, &sim).result, Ok(()));
    let answers: Vec<_> = sim
        .commands()
        .into_iter()
        .filter_map(|(_, command)| match command {
            Command::Dialog(dialog) => Some(dialog.0),
            _ => None,
        })
        .collect();
    // Nobody is there for the blessings, and no door is closed
    assert_eq!(answers, [0x838201, 0x84, 0x838207, 0x838201, 0x84]);
}

/// The points are those of Voltaic.au3.
#[test]
fn voltaic_gets_through_both_parts_of_the_dungeon() {
    // GWA2_ID_Maps.au3: ID_UMBRAL_GROTTO, ID_VERDANT_CASCADES, ID_SLAVERS_EXILE
    let (grotto, cascades, exile) = (MapId(639), MapId(566), MapId(577));
    let map = |map: Map| map.ground(ground());
    let entry = at(-16_000.0, 7_000.0);
    let justicar = at(-12_300.0, -18_000.0);
    let sim = Scenario::new(map(Map::outpost(grotto, at(-23_000.0, 8_000.0))).exit(
        at(-22_735.0, 6_339.0),
        cascades,
        at(-22_000.0, 6_100.0),
    ))
    .map(map(Map::explorable(cascades, at(0.0, 0.0))).exit(at(25_729.0, -9_360.0), exile, entry))
    .map(map(Map::explorable(exile, entry)).exit(at(-18_600.0, 12_600.0), exile, justicar))
    .map(
        map(Map::explorable(exile, justicar))
            .foe(Foe::at(-17_700.0, -12_500.0))
            .end_chest(at(-17_500.0, -14_800.0), [Stuff::gold(90)]),
    )
    .player(strong())
    .start();
    let played = play(&bot_of("missions/voltaic.json"), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(arrivals(&sim, exile).len(), 2);
    assert_eq!(sim.world(|world| world.gold().carried), 90);
}
