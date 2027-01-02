//! Plays the quests that the Zaishen have for a day, with the bots that are in `bots`.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use common::*;
use gw_api::quests::QuestStep;
use gw_api::travel::{Districts, travel_to};
use gw_core::*;
use gw_data::zaishen::{self, ZaishenKind};
use gw_json::format::Play;
use gw_json::{Choices, Content, Mistake, ScriptPlayer, ZaishenBot, bot_of, read_file, read_text};
use gw_sim::mission::{Do, If, Mission, Step};
use gw_sim::*;

// GWA2_ID_Maps.au3, and for Embark Beach generated/maps.rs
const EMBARK: MapId = MapId(857);
const TEMPLE: MapId = MapId(248);
const SANCTUM: MapId = MapId(226);
const DIVINE_PATH: MapId = MapId(351);
const TSUMEI: MapId = MapId(249);
const PANJIANG: MapId = MapId(235);

/// Shiro, as the bot of the mission calls the model.
const SHIRO: ModelId = ModelId(4174);

/// On this day the signs have Imperial Sanctum and Panjiang Peninsula: 2032-08-09, 20:00 UTC.
const BOTH: u64 = 22_866;
/// Elona Reach, which no bot plays, and Panjiang Peninsula: 2027-05-24.
const NO_MISSION: u64 = 20_962;
/// Elona Reach, and Raisu Palace, to which no way is known: 2017-12-12.
const NOTHING: u64 = 17_512;
/// The first bounty of the list was there on this day, 2009-06-11, and there are 66: https://wiki.guildwars.com/wiki/Zaishen_Bounty/cycles
const FIRST_BOUNTY: u64 = 14_406;
const BOUNTIES: u64 = 66;

fn day(day: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs((day * 24 + 20) * 60 * 60)
}

fn bots() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bots")
}

fn bot_on(now: u64) -> ZaishenBot {
    bot_with(now, |_| {})
}

/// Without the bounty of that day, which has its own tests.
fn bot_with(now: u64, change: impl Fn(&mut Choices)) -> ZaishenBot {
    let path = bots().join("auto/zaishen.json");
    let text = std::fs::read_to_string(&path).unwrap();
    let all = r#""quests": ["mission", "bounty", "vanquish"]"#;
    assert!(text.contains(all));
    let text = text.replace(all, r#""quests": ["mission", "vanquish"]"#);
    let file = read_text(&text, &path, day(now)).unwrap();
    let mut choices = Choices::new(Districts::Europe, Difficulty::Normal);
    change(&mut choices);
    ZaishenBot::new(&file, choices).unwrap()
}

fn all_quests_on(now: u64) -> ZaishenBot {
    let file = read_file(&bots().join("auto/zaishen.json"), day(now)).unwrap();
    ZaishenBot::new(&file, Choices::new(Districts::Europe, Difficulty::Normal)).unwrap()
}

/// A bot for one bounty, on a day after this one that has it.
fn bounty_bot(name: &str, change: impl Fn(&mut Choices)) -> ZaishenBot {
    let mut all = zaishen::all(ZaishenKind::Bounty);
    let place = all.position(|quest| quest.name == name).unwrap() as u64;
    let file = read_file(
        &bots().join("auto/zaishen.json"),
        day(FIRST_BOUNTY + 100 * BOUNTIES + place),
    );
    let mut choices = Choices::new(Districts::Europe, Difficulty::Normal);
    choices.variant = Some("Only the bounty".into());
    change(&mut choices);
    ZaishenBot::new(&file.unwrap(), choices).unwrap()
}

fn id_of(name: &str, kind: ZaishenKind) -> QuestId {
    let mut all = zaishen::all(kind);
    all.find(|quest| quest.name == name).unwrap().id.unwrap()
}

fn mission() -> QuestId {
    id_of("Imperial Sanctum", ZaishenKind::Mission)
}

fn vanquish() -> QuestId {
    id_of("Panjiang Peninsula", ZaishenKind::Vanquish)
}

fn ground(from: Position, to: Position) -> Ground {
    let edge = |y| Edge {
        y,
        left: from.x,
        right: to.x,
    };
    Ground::drawn(&[]).trapezoid(Trapezoid {
        plane: 0,
        top: edge(to.y),
        bottom: edge(from.y),
    })
}

fn sign(x: f32, name: &str, quest: QuestId) -> Npc {
    let take = QuestStep::Take.answer(quest);
    Npc::at(x, 0.0)
        .name(name)
        .answer(take, move |world| world.take_quest(quest))
}

fn mission_sign() -> Npc {
    sign(400.0, "Zaishen Mission", mission())
}

fn vanquish_sign() -> Npc {
    sign(600.0, "Zaishen Vanquish", vanquish())
}

/// Takes only what is done.
fn zehnchu(x: f32) -> Npc {
    let mut npc = Npc::at(x, 300.0).name("Zehnchu");
    for quest in [mission(), vanquish()] {
        npc = npc.answer(QuestStep::TakeReward.answer(quest), move |world| {
            if is_done(world, quest) {
                world.end_quest(quest);
            }
        });
    }
    npc
}

/// The client of the simulation cannot be asked inside of it.
fn is_done(world: &World, quest: QuestId) -> bool {
    match quest == mission() {
        true => has_won(world),
        false => is_clear(world),
    }
}

fn has_won(world: &World) -> bool {
    world.log().iter().any(|entry| entry.what == Happened::Won)
}

/// On the map of the vanquish there is only one foe.
fn is_clear(world: &World) -> bool {
    deaths_on(world, PANJIANG) > 0
}

fn deaths_on(world: &World, wanted: MapId) -> usize {
    let (mut is_there, mut count) = (false, 0);
    for entry in world.log() {
        match entry.what {
            Happened::Arrived(map) => is_there = map == wanted,
            Happened::Died(_) if is_there => count += 1,
            _ => {}
        }
    }
    count
}

/// As the game does, the quests are marked as done as soon as they are.
fn follow_quests(world: &mut World) {
    for quest in [mission(), vanquish()] {
        if is_done(world, quest) {
            world.finish_quest(quest);
        }
    }
    world.after(ms(1_000), follow_quests);
}

/// Everybody stands where the player arrives.
fn town(id: MapId) -> Map {
    Map::outpost(id, at(0.0, 0.0)).ground(ground(at(-1_000.0, -1_000.0), at(2_000.0, 1_000.0)))
}

fn full_town(id: MapId) -> Map {
    let town = town(id).npc(mission_sign()).npc(vanquish_sign());
    town.npc(zehnchu(800.0))
}

/// Embark Beach, and what the two quests need: a mission with a boss who does this much damage, and an area with one foe.
fn scenario(embark: Map, damage: u32) -> Scenario {
    let wins = Step::new("won")
        .needs(If::Dead("Shiro".to_owned()))
        .does(Do::Win);
    let boss = Foe::at(5_000.0, -1_500.0)
        .model(SHIRO)
        .named("Shiro")
        .damage(damage);
    let sanctum = Map::explorable(SANCTUM, at(0.0, 0.0))
        .ground(ground(at(-1_000.0, -3_000.0), at(7_000.0, 1_000.0)))
        .foe(boss)
        .mission(Mission::new().step(wins).leads_to(DIVINE_PATH));
    // The exit as it is in connections.txt
    let (leaves, comes) = (at(-11_451.0, -17_038.0), at(10_053.0, 16_754.0));
    let begins = at(leaves.x + 1_500.0, leaves.y);
    let tsumei = Map::outpost(TSUMEI, begins)
        .party_limit(4)
        .ground(ground(
            at(leaves.x - 500.0, leaves.y - 1_000.0),
            at(begins.x + 1_000.0, leaves.y + 1_000.0),
        ))
        .exit(leaves, PANJIANG, at(comes.x - 800.0, comes.y));
    let panjiang = Map::explorable(PANJIANG, at(comes.x - 800.0, comes.y))
        .ground(ground(
            at(comes.x - 5_000.0, comes.y - 1_000.0),
            at(comes.x + 500.0, comes.y + 1_000.0),
        ))
        .exit(comes, TSUMEI, begins)
        .foe(Foe::at(comes.x - 4_000.0, comes.y).damage(1));
    Scenario::new(Map::outpost(DIVINE_PATH, at(0.0, 0.0)))
        .map(embark)
        .map(Map::outpost(SANCTUM, at(0.0, 0.0)).challenge(SANCTUM))
        .map(sanctum)
        .map(tsumei)
        .map(panjiang)
        .player(Character::new().skill(SimSkill::damage(100, 250)))
}

fn start(scenario: Scenario) -> Sim {
    let sim = scenario.start();
    sim.world(follow_quests);
    sim
}

fn log(sim: &Sim) -> Vec<QuestId> {
    sim.world(|world| world.quests())
}

fn travels_to(sim: &Sim, to: MapId) -> usize {
    count(
        sim,
        |command| matches!(command, Command::Travel { map, .. } if *map == to),
    )
}

fn answers(sim: &Sim, step: QuestStep, quest: QuestId) -> usize {
    let wanted = Command::Dialog(step.answer(quest));
    count(sim, |command| *command == wanted)
}

#[test]
fn both_quests_are_taken_played_and_handed_in() {
    let sim = start(scenario(full_town(EMBARK), 1));
    let played = play(&bot_on(BOTH), &sim);
    assert_eq!(played.result, Ok(()));
    assert!(has_arrived(&sim, SANCTUM) && has_arrived(&sim, PANJIANG));
    assert!(sim.world(|world| has_won(world) && is_clear(world)));
    for quest in [mission(), vanquish()] {
        assert_eq!(answers(&sim, QuestStep::Take, quest), 1);
        assert_eq!(answers(&sim, QuestStep::TakeReward, quest), 1);
    }
    assert_eq!(log(&sim), []);
    assert_eq!(map_of(&sim), EMBARK);
    // An area only counts in hard mode
    assert!(sim.party().unwrap().hard_mode);
}

fn has_arrived(sim: &Sim, map: MapId) -> bool {
    !arrivals(sim, map).is_empty()
}

#[test]
fn a_variant_plays_only_one_of_them() {
    let sim = start(scenario(full_town(EMBARK), 1));
    let only = |choices: &mut Choices| choices.variant = Some("Only the mission".into());
    assert_eq!(play(&bot_with(BOTH, only), &sim).result, Ok(()));
    assert!(has_arrived(&sim, SANCTUM) && !has_arrived(&sim, PANJIANG));
    assert_eq!(answers(&sim, QuestStep::Take, vanquish()), 0);
}

#[test]
fn a_quest_is_taken_and_handed_in_also_when_an_answer_is_lost() {
    let sim = start(scenario(full_town(EMBARK), 1));
    for quest in [mission(), vanquish()] {
        for step in [QuestStep::Take, QuestStep::TakeReward] {
            let lost = Command::Dialog(step.answer(quest));
            sim.world(|world| world.lose_next_of(1, move |command| *command == lost));
        }
    }
    assert_eq!(play(&bot_on(BOTH), &sim).result, Ok(()));
    assert_eq!(log(&sim), []);
}

#[test]
fn what_is_in_the_log_already_is_played_before_any_town() {
    let sim = start(scenario(full_town(EMBARK), 1));
    sim.world(|world| {
        world.take_quest(mission());
        world.take_quest(vanquish());
    });
    assert_eq!(play(&bot_on(BOTH), &sim).result, Ok(()));
    let first = |map| arrivals(&sim, map)[0];
    assert!(first(PANJIANG) < first(EMBARK));
    for quest in [mission(), vanquish()] {
        assert_eq!(answers(&sim, QuestStep::Take, quest), 0);
    }
    assert_eq!(log(&sim), []);
}

#[test]
fn a_quest_that_is_done_is_only_handed_in() {
    let sim = start(scenario(full_town(EMBARK), 1));
    sim.world(|world| {
        world.take_quest(mission());
        world.finish_quest(mission());
    });
    // Zehnchu does not take it here, as nobody has won anything
    let only = |choices: &mut Choices| choices.variant = Some("Only the mission".into());
    let why = play(&bot_with(BOTH, only), &sim).error();
    assert!(why.contains("the reward was not given"), "{why}");
    assert!(answers(&sim, QuestStep::TakeReward, mission()) > 0);
    assert!(!has_arrived(&sim, SANCTUM));
    assert_eq!(log(&sim), [mission()]);
}

/// The bot knows no way to Raisu Palace, but the user does.
#[test]
fn an_area_without_a_known_way_is_cleared_if_the_user_goes_there() {
    let palace = MapId(233);
    let quest = id_of("Raisu Palace", ZaishenKind::Vanquish);
    let reward = QuestStep::TakeReward.answer(quest);
    let collector = Npc::at(300.0, 0.0).name("Zehnchu");
    let collector = collector.answer(reward, move |world| world.end_quest(quest));
    let area = || {
        Map::explorable(palace, at(0.0, 0.0))
            .ground(ground(at(-1_000.0, -1_000.0), at(5_000.0, 1_000.0)))
            .foe(Foe::at(4_000.0, 0.0).damage(1))
    };
    for (is_hard, is_taken) in [(true, true), (false, true), (true, false)] {
        let player = Character::new().skill(SimSkill::damage(100, 250));
        let scenario = Scenario::new(area())
            .map(town(EMBARK).npc(collector.clone()))
            .player(player);
        let scenario = match is_hard {
            true => scenario.hard_mode(),
            false => scenario,
        };
        let sim = scenario.start();
        if is_taken {
            sim.world(|world| world.take_quest(quest));
        }
        let played = play(&bot_on(NOTHING), &sim);
        let has_cleared = count(&sim, |c| matches!(c, Command::Travel { .. })) > 0;
        assert_eq!(has_cleared, is_hard && is_taken);
        if has_cleared {
            assert_eq!((played.result, log(&sim)), (Ok(()), vec![]));
        } else {
            assert!(played.error().contains("go there yourself in hard mode"));
        }
    }
}

/// Somebody did it by hand, and the bot only has to go to the town.
#[test]
fn a_quest_that_no_bot_plays_is_handed_in_if_the_user_has_done_it() {
    let quest = id_of("Elona Reach", ZaishenKind::Mission);
    let reward = QuestStep::TakeReward.answer(quest);
    let collector = Npc::at(300.0, 0.0).name("Zehnchu");
    let collector = collector.answer(reward, move |world| world.end_quest(quest));
    let sim = scenario(town(EMBARK).npc(collector), 1).start();
    sim.world(|world| {
        world.take_quest(quest);
        world.finish_quest(quest);
    });
    assert_eq!(play(&bot_on(NOTHING), &sim).result, Ok(()));
    assert_eq!(log(&sim), []);
}

/// A sign that has nothing says so, and the bot does not play it again.
#[test]
fn what_was_done_today_already_is_not_played_again() {
    let empty = |x, name: &str| Npc::at(x, 0.0).name(name).says("No more quests today");
    let embark = town(EMBARK)
        .npc(empty(400.0, "Zaishen Mission"))
        .npc(empty(600.0, "Zaishen Vanquish"))
        .npc(zehnchu(800.0));
    let sim = start(scenario(embark, 1));
    let played = play(&bot_on(BOTH), &sim);
    // Repeating the bot ends here. At 20:00 it is 20 hours until 16:00
    let Err(Error::Refused(why)) = &played.result else {
        panic!("{:?}", played.result);
    };
    assert!(why.contains("probably done today already"), "{why}");
    assert!(why.contains("in 20 h 0 min"), "{why}");
    assert!(!has_arrived(&sim, SANCTUM) && !has_arrived(&sim, PANJIANG));
}

#[test]
fn a_full_log_is_told_with_what_is_in_it() {
    let empty = Npc::at(400.0, 0.0).name("Zaishen Mission").says("No more");
    let sim = start(scenario(town(EMBARK).npc(empty), 1));
    for name in ["Zen Daijun", "Vizunah Square", "Minister Cho's Estate"] {
        let quest = id_of(name, ZaishenKind::Mission);
        sim.world(|world| world.take_quest(quest));
    }
    let only = |choices: &mut Choices| choices.variant = Some("Only the mission".into());
    let why = play(&bot_with(BOTH, only), &sim).error();
    for part in ["log is full", "Zen Daijun", "Vizunah Square"] {
        assert!(why.contains(part), "{why}");
    }
    assert_eq!(log(&sim).len(), 3);
}

#[test]
fn a_day_without_a_bot_is_told_before_anybody_travels() {
    let sim = start(scenario(full_town(EMBARK), 1));
    let played = play(&bot_on(NOTHING), &sim);
    let Err(Error::Refused(why)) = &played.result else {
        panic!("{:?}", played.result);
    };
    for part in [
        "Elona Reach",
        "no bot plays this mission yet",
        "Raisu Palace",
    ] {
        assert!(why.contains(part), "{why}");
    }
    assert_eq!(count(&sim, |c| matches!(c, Command::Travel { .. })), 0);
}

#[test]
fn a_mission_without_a_bot_does_not_keep_the_vanquish_from_being_played() {
    let sim = start(scenario(full_town(EMBARK), 1));
    let played = play(&bot_on(NO_MISSION), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.warnings_with("no bot plays this mission yet"), 1);
    assert!(sim.world(|world| is_clear(world)));
    // Three of them would fill the log, and then the signs have nothing more
    assert_eq!(answers(&sim, QuestStep::Take, mission()), 0);
}

#[test]
fn what_the_character_has_not_unlocked_is_left_out() {
    let sim = start(
        scenario(full_town(EMBARK), 1)
            .locked(SANCTUM)
            .locked(TSUMEI),
    );
    let why = play(&bot_on(BOTH), &sim).error();
    assert!(why.contains("cannot travel to its outpost"), "{why}");
    assert!(why.contains("cannot travel to any outpost"), "{why}");
    assert_eq!(log(&sim), []);
}

#[test]
fn the_other_town_does_if_embark_beach_is_not_unlocked_or_nobody_is_there() {
    for is_locked in [true, false] {
        let scenario = match is_locked {
            true => scenario(full_town(EMBARK), 1).locked(EMBARK),
            false => scenario(town(EMBARK), 1),
        };
        let sim = start(scenario.map(full_town(TEMPLE)));
        assert_eq!(play(&bot_on(BOTH), &sim).result, Ok(()), "{is_locked}");
        assert_eq!(log(&sim), []);
        assert_eq!(travels_to(&sim, EMBARK) == 0, is_locked);
        assert_eq!(map_of(&sim), TEMPLE);
    }
}

/// Nobody has written down where the signs of Embark Beach stand.
#[test]
fn somebody_out_of_sight_is_looked_for_in_the_whole_town() {
    let far = 9_000.0;
    let embark = Map::outpost(EMBARK, at(0.0, 0.0))
        .ground(ground(at(-1_000.0, -1_000.0), at(far + 1_000.0, 1_000.0)))
        .npc(sign(far, "Zaishen Mission", mission()))
        .npc(zehnchu(300.0));
    let sim = start(scenario(embark, 1));
    let only = |choices: &mut Choices| choices.variant = Some("Only the mission".into());
    assert_eq!(play(&bot_with(BOTH, only), &sim).result, Ok(()));
    assert_eq!(log(&sim), []);
}

#[test]
fn a_lost_mission_does_not_keep_the_vanquish_from_being_played() {
    let sim = start(scenario(full_town(EMBARK), 100_000));
    let played = play(&bot_on(BOTH), &sim);
    let Err(Error::Failed(why)) = &played.result else {
        panic!("{:?}", played.result);
    };
    assert!(
        why.contains("the Zaishen mission Imperial Sanctum"),
        "{why}"
    );
    assert!(!why.contains("Panjiang"), "{why}");
    // As many tries as in a campaign
    assert_eq!(count(&sim, |c| *c == Command::EnterChallenge), 3);
    // It stays in the log, so the next run goes on with it
    assert_eq!(log(&sim), [mission()]);
}

/// The list of days can be wrong one day, and the signs cannot.
#[test]
fn the_sign_decides_which_quest_it_is() {
    let embark = town(EMBARK)
        .npc(sign(400.0, "Zaishen Vanquish", vanquish()))
        .npc(zehnchu(800.0));
    let sim = start(scenario(embark, 1));
    let only = |choices: &mut Choices| choices.variant = Some("Only the vanquish".into());
    // By the list it is Kinya Province on that day
    let played = play(&bot_with(BOTH + 62, only), &sim);
    assert_eq!(played.warnings_with("has the Zaishen vanquish Panjiang"), 1);
    assert_eq!(played.result, Ok(()));
    assert!(sim.world(|world| is_clear(world)));
}

#[test]
fn stop_ends_it_at_once() {
    for seconds in [3, 30, 90] {
        let sim = start(scenario(full_town(EMBARK), 1));
        let control = Control::new();
        let stop = control.clone();
        sim.world(|world| world.after(ms(seconds * 1_000), move |_| stop.stop()));
        let played = play_with(&bot_on(BOTH), &sim, control);
        assert_eq!(played.result, Err(Error::Stopped));
        let late = played.took - Duration::from_secs(seconds);
        assert!(late < Duration::from_secs(2), "{late:?}");
    }
}

// Bounties

const DURHEIM: MapId = MapId(287);
const MOROSTAV: MapId = MapId(205);
const ARBOR: &str = "Arbor Earthcall";

fn arbor() -> QuestId {
    id_of(ARBOR, ZaishenKind::Bounty)
}

/// Where recordings show him.
fn his_place() -> Position {
    at(4_840.0, 845.0)
}

/// The one of the bounty has this model in the tests.
const BOSS: ModelId = ModelId(3751);

fn boss(name: &str, place: Position) -> Foe {
    let foe = Foe::at(place.x, place.y).model(BOSS).named(name);
    foe.boss().damage(1)
}

/// The quest of a boss is done as soon as that boss is dead.
fn follow_bounty(world: &mut World, quest: QuestId) {
    let foes = world.foes();
    if foes.iter().any(|foe| foe.model == BOSS && foe.is_dead()) {
        world.finish_quest(quest);
    }
    world.after(ms(1_000), move |world| follow_bounty(world, quest));
}

fn bounty_town(quest: QuestId) -> Map {
    let collector = Npc::at(600.0, 300.0)
        .name("Zehnchu")
        .answer(QuestStep::TakeReward.answer(quest), move |world| {
            world.end_quest(quest)
        });
    let town = town(EMBARK).npc(sign(400.0, "Zaishen Bounty", quest));
    town.npc(collector)
}

/// Embark Beach, and Morostav Trail with these foes, behind the exit of Durheim Archives as it is in connections.txt.
fn morostav(foes: Vec<Foe>) -> Scenario {
    let (leaves, comes) = (at(32_404.0, 10_842.0), at(7_828.0, -10_662.0));
    let begins = at(leaves.x - 1_500.0, leaves.y);
    let arrives = at(comes.x, comes.y + 800.0);
    let durheim = Map::outpost(DURHEIM, begins)
        .ground(ground(
            at(begins.x - 1_000.0, leaves.y - 1_000.0),
            at(leaves.x + 500.0, leaves.y + 1_000.0),
        ))
        .exit(leaves, MOROSTAV, arrives);
    let area = Map::explorable(MOROSTAV, arrives)
        .ground(ground(at(0.0, comes.y - 500.0), at(9_000.0, 14_000.0)))
        .exit(comes, DURHEIM, begins);
    let area = foes.into_iter().fold(area, Map::foe);
    Scenario::new(bounty_town(arbor()))
        .map(durheim)
        .map(area)
        .player(Character::new().skill(SimSkill::damage(100, 250)))
}

fn start_bounty(scenario: Scenario, quest: QuestId) -> Sim {
    let sim = scenario.start();
    sim.world(|world| follow_bounty(world, quest));
    sim
}

fn killed_in(sim: &Sim, map: MapId) -> usize {
    sim.world(|world| deaths_on(world, map))
}

#[test]
fn a_bounty_is_over_as_soon_as_its_boss_is_dead() {
    let far_away = Foe::at(4_840.0, 12_500.0).damage(1);
    // The place is not exactly right, and he is too far from it to be fought there
    let place = at(his_place().x, his_place().y + 3_000.0);
    let sim = start_bounty(morostav(vec![boss(ARBOR, place), far_away]), arbor());
    let played = play(&bounty_bot(ARBOR, |_| {}), &sim);
    assert_eq!(played.result, Ok(()));
    for step in [QuestStep::Take, QuestStep::TakeReward] {
        assert_eq!(answers(&sim, step, arbor()), 1);
    }
    assert_eq!(killed_in(&sim, MOROSTAV), 1);
    assert_eq!((log(&sim), map_of(&sim)), (vec![], EMBARK));
    // Unlike a vanquish it counts in both modes, so it is played in that of the user
    assert!(!sim.party().unwrap().hard_mode);
}
#[test]
fn a_boss_who_is_elsewhere_is_looked_for_in_the_whole_area() {
    let place = at(1_000.0, 12_500.0);
    let sim = start_bounty(morostav(vec![boss(ARBOR, place)]), arbor());
    assert_eq!(play(&bounty_bot(ARBOR, |_| {}), &sim).result, Ok(()));
    assert_eq!((killed_in(&sim, MOROSTAV), log(&sim)), (1, vec![]));
}

/// Searching the same area again would take as long, and hardly find more.
#[test]
fn a_boss_who_is_not_there_is_looked_for_only_once() {
    let somebody = Foe::at(4_840.0, 12_500.0).damage(1);
    let sim = start_bounty(morostav(vec![somebody]), arbor());
    let played = play(&bounty_bot(ARBOR, |_| {}), &sim);
    let Err(Error::Refused(why)) = &played.result else {
        panic!("{:?}", played.result);
    };
    assert!(why.contains("Arbor Earthcall was not there"), "{why}");
    assert_eq!(killed_in(&sim, MOROSTAV), 1);
    assert_eq!(arrivals(&sim, MOROSTAV).len(), 1);
    // He may be there the next time
    assert_eq!(log(&sim), [arbor()]);
}

/// connections.txt has no exit to the Poisoned Outcrops. The mode does not matter, unlike for a vanquish.
#[test]
fn a_boss_in_an_area_without_a_known_way_is_hunted_if_the_user_goes_there() {
    let name = "Droajam, Mage of the Sands";
    let quest = id_of(name, ZaishenKind::Bounty);
    let outcrops = MapId(443);
    // As in zaishen.txt
    let place = at(-25_728.0, 2_400.0);
    for is_there in [true, false] {
        let begins = at(place.x, place.y - 6_000.0);
        let area = Map::explorable(outcrops, begins)
            .ground(ground(
                at(place.x - 1_000.0, begins.y - 1_000.0),
                at(place.x + 1_000.0, place.y + 1_000.0),
            ))
            .foe(boss(name, place));
        let player = Character::new().skill(SimSkill::damage(100, 250));
        let scenario = match is_there {
            true => Scenario::new(area).map(bounty_town(quest)),
            false => Scenario::new(bounty_town(quest)),
        };
        let sim = start_bounty(scenario.player(player), quest);
        if is_there {
            sim.world(|world| world.take_quest(quest));
        }
        let played = play(&bounty_bot(name, |_| {}), &sim);
        if is_there {
            assert_eq!((played.result, log(&sim)), (Ok(()), vec![]));
        } else {
            let why = played.error();
            assert!(why.contains("go there yourself, and then"), "{why}");
            assert_eq!(answers(&sim, QuestStep::Take, quest), 0);
        }
    }
}

#[test]
fn a_boss_without_a_bot_is_told_and_not_taken() {
    let quest = id_of("Urgoz", ZaishenKind::Bounty);
    let sim = Scenario::new(bounty_town(quest)).start();
    let why = play(&bounty_bot("Urgoz", |_| {}), &sim).error();
    assert!(why.contains("no bot goes to this boss yet"), "{why}");
    assert!(why.contains("The next quests come in 20 h 0 min"), "{why}");
    assert_eq!(answers(&sim, QuestStep::Take, quest), 0);
}

#[test]
fn a_boss_in_a_dungeon_is_left_to_the_bot_of_that_dungeon() {
    let name = "Justiciar Thommis";
    let quest = id_of(name, ZaishenKind::Bounty);
    // voltaic.json begins there
    let grotto = MapId(639);
    for is_locked in [false, true] {
        let scenario = Scenario::new(bounty_town(quest)).map(Map::outpost(grotto, at(0.0, 0.0)));
        let sim = match is_locked {
            true => scenario.locked(grotto),
            false => scenario,
        }
        .start();
        // There is no dungeon here, so it gets no further
        let why = play(&bounty_bot(name, |_| {}), &sim).error();
        assert_eq!(has_arrived(&sim, grotto), !is_locked, "{why}");
        assert_eq!(log(&sim).len(), usize::from(!is_locked));
        assert_eq!(why.contains("cannot travel to"), is_locked, "{why}");
    }
}

/// What a player of scripts was asked to play: the file and the variant.
type Asked = Arc<Mutex<Vec<(String, Option<String>)>>>;

/// The dungeon of these scripts is only this map, and who comes there has killed the boss.
const DUNGEON: MapId = MapId(615);

fn scripts(asked: &Asked, result: Result<()>) -> ScriptPlayer {
    let asked = Arc::clone(asked);
    ScriptPlayer::new(move |file, choices, session| {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        asked.lock().unwrap().push((name, choices.variant.clone()));
        travel_to(session, DUNGEON, choices.districts)?;
        result.clone()
    })
}

/// With the outposts in which the bots begin.
fn town_and_dungeon(quest: QuestId, starts: &[&str]) -> Scenario {
    let scenario = Scenario::new(bounty_town(quest)).map(Map::outpost(DUNGEON, at(0.0, 0.0)));
    starts.iter().fold(scenario, |scenario, name| {
        let id = gw_data::maps::by_name(name, june()).unwrap();
        scenario.map(Map::outpost(id, at(0.0, 0.0)))
    })
}

/// Starts it, and ends the quest in the dungeon.
fn start_dungeon(scenario: Scenario, quest: QuestId) -> Sim {
    fn follow(world: &mut World, quest: QuestId) {
        let mut log = world.log().iter();
        if log.any(|entry| entry.what == Happened::Arrived(DUNGEON)) {
            world.finish_quest(quest);
        }
        world.after(ms(1_000), move |world| follow(world, quest));
    }
    let sim = scenario.start();
    sim.world(|world| follow(world, quest));
    sim
}

#[test]
fn a_dungeon_with_a_python_bot_is_played_by_it() {
    let quest = id_of("Khabuus", ZaishenKind::Bounty);
    let asked = Asked::default();
    let scenario = || town_and_dungeon(quest, &["GADDS_ENCAMPMENT"]);
    let sim = start_dungeon(scenario(), quest);
    let with_scripts = |choices: &mut Choices| choices.scripts = Some(scripts(&asked, Ok(())));
    let played = play(&bounty_bot("Khabuus", with_scripts), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(*asked.lock().unwrap(), [("froggy.json".to_owned(), None)]);
    assert_eq!(answers(&sim, QuestStep::TakeReward, quest), 1);
    assert_eq!((log(&sim), map_of(&sim)), (vec![], EMBARK));

    // Without the program for Python, the quest would only fill the log
    let sim = start_dungeon(scenario(), quest);
    let why = play(&bounty_bot("Khabuus", |_| {}), &sim).error();
    assert!(why.contains("written in Python"), "{why}");
    assert_eq!(answers(&sim, QuestStep::Take, quest), 0);
}

#[test]
fn a_python_bot_that_fails_is_told_and_its_quest_kept() {
    let quest = id_of("Fendi Nin", ZaishenKind::Bounty);
    let asked = Asked::default();
    let sim = town_and_dungeon(quest, &["VLOXS_FALLS"]).start();
    let lost = Err(Error::Failed("the party was lost".into()));
    let with_scripts =
        |choices: &mut Choices| choices.scripts = Some(scripts(&asked, lost.clone()));
    let played = play(&bounty_bot("Fendi Nin", with_scripts), &sim);
    let Err(Error::Failed(why)) = &played.result else {
        panic!("{:?}", played.result);
    };
    assert!(why.contains("the party was lost"), "{why}");
    assert_eq!(asked.lock().unwrap().len(), 1);
    assert_eq!(log(&sim), [quest]);
}

/// kilroy.json is for assassins.
#[test]
fn a_bounty_whose_bot_is_for_another_profession_is_not_taken() {
    let quest = id_of("Fronis Irontoe", ZaishenKind::Bounty);
    for profession in [Profession::Warrior, Profession::Assassin] {
        let asked = Asked::default();
        let player = Character::new().professions(profession, None);
        let scenario = town_and_dungeon(quest, &["GUNNARS_HOLD"]);
        let sim = start_dungeon(scenario.player(player), quest);
        let with_scripts = |choices: &mut Choices| choices.scripts = Some(scripts(&asked, Ok(())));
        let played = play(&bounty_bot("Fronis Irontoe", with_scripts), &sim);
        let can = profession == Profession::Assassin;
        assert_eq!(played.result.is_ok(), can, "{:?}", played.result);
        assert_eq!(asked.lock().unwrap().len(), usize::from(can));
        assert_eq!(answers(&sim, QuestStep::Take, quest), usize::from(can));
    }
}

/// A scroll is only used up if the user has chosen that, and nothing is begun without one.
#[test]
fn the_realms_of_the_gods_need_a_scroll_and_the_permission_to_use_it() {
    // generated/items.rs: FOW_SCROLL
    let scroll = ModelId(22280);
    let quest = id_of("Lord Khobay", ZaishenKind::Bounty);
    let run = |has_scroll: bool, is_permitted: bool, has_chantry: bool| {
        let scenario = match has_chantry {
            true => town_and_dungeon(quest, &["CHANTRY_OF_SECRETS", "TEMPLE_OF_THE_AGES"]),
            false => town_and_dungeon(quest, &["TEMPLE_OF_THE_AGES"]),
        };
        let scenario = match has_scroll {
            true => scenario.stores(Stuff::new(scroll)),
            false => scenario,
        };
        let sim = start_dungeon(scenario, quest);
        let asked = Asked::default();
        let bot = bounty_bot("Lord Khobay", |choices| {
            choices.scripts = Some(scripts(&asked, Ok(())));
            if is_permitted {
                choices.variant = Some("Also with a Passage Scroll".into());
            }
        });
        let why = play(&bot, &sim).result.err().map(|why| why.to_string());
        let asked = asked.lock().unwrap().clone();
        (asked, why.unwrap_or_default())
    };
    let with = |variant: &str| vec![("fow.json".to_owned(), Some(variant.to_owned()))];
    assert_eq!(run(true, true, true).0, with("With a scroll"));
    let other = "With a scroll, from the Temple of the Ages";
    assert_eq!(run(true, true, false).0, with(other));

    let (asked, why) = run(true, false, true);
    assert_eq!(asked, []);
    assert!(why.contains("this variant of the bot does not do"), "{why}");
    let (asked, why) = run(false, true, true);
    assert_eq!(asked, []);
    assert!(why.contains("there is none in the bags"), "{why}");
}

#[test]
fn a_bounty_that_cannot_be_played_does_not_keep_the_others_from_it() {
    // It is that of Korshek the Immolated in the Forum Highlands
    let around = gw_data::outposts::around(MapId(399));
    let scenario = around
        .iter()
        .fold(scenario(full_town(EMBARK), 1), |scenario, (_, outpost)| {
            scenario.locked(outpost.id)
        });
    let sim = start(scenario);
    let played = play(&all_quests_on(BOTH), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.warnings_with("bounty Korshek the Immolated"), 1);
    assert!(sim.world(|world| has_won(world) && is_clear(world)));
}

/// Each bot can be played, and each boss is one that the bot cannot go to by itself.
#[test]
fn every_bot_for_a_bounty_can_be_played() {
    let path = bots().join("auto/zaishen.json");
    let file = read_file(&path, june()).unwrap();
    let Play::Zaishen(zaishen) = &file.bot(None).unwrap().play else {
        panic!("no Zaishen");
    };
    assert!(!zaishen.bounties.is_empty());
    for bounty in &zaishen.bounties {
        let mut all = gw_data::zaishen::all(ZaishenKind::Bounty);
        let quest = all.find(|quest| quest.name == bounty.name).unwrap();
        assert_eq!(quest.map, None, "{}", bounty.name);
        let file = read_file(&bots().join("auto").join(&bounty.bot), june()).unwrap();
        let bot = file.bot(bounty.variant.as_deref()).unwrap();
        assert!(
            matches!(bot.play, Play::Actions(_) | Play::Script(_)),
            "{}",
            bounty.name
        );
    }
}

/// The names in the files are what the quests are found by.
#[test]
fn every_zaishen_mission_has_one_file() {
    let folders = std::fs::read_dir(bots().join("missions")).unwrap();
    let files = folders.flat_map(|folder| {
        let path = folder.unwrap().path();
        let files = std::fs::read_dir(path).into_iter().flatten();
        files.map(|file| file.unwrap().path())
    });
    let files = files.filter(|path| path.extension().is_some_and(|it| it == "json"));
    let mut names: Vec<_> = files
        .filter_map(|path| match read_file(&path, june()).unwrap().content {
            Content::Bot(bot) if bot.story.is_some() => Some(bot.name.clone()),
            _ => None,
        })
        .collect();
    names.sort();
    let wanted: BTreeSet<_> = zaishen::all(ZaishenKind::Mission)
        .map(|quest| quest.name.to_owned())
        .collect();
    assert_eq!(names, Vec::from_iter(wanted));
}

fn mistakes(zaishen: &str) -> Vec<String> {
    let text = format!(
        r#"{{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Test", "duration": 20,
        "start": "EMBARK_BEACH", "zaishen": {zaishen}}}"#
    );
    let told = |mistakes: Vec<Mistake>| -> Vec<_> {
        let all = mistakes.into_iter();
        all.map(|it| format!("{}: {}", it.place, it.reason))
            .collect()
    };
    // In a folder, so that the other files are looked for
    let choices = Choices::new(Districts::Europe, Difficulty::Normal);
    match read_text(&text, &bots().join("auto/test.json"), june()) {
        Err(mistakes) => told(mistakes),
        Ok(file) => told(bot_of(&file, choices).err().unwrap_or_default()),
    }
}

#[test]
fn mistakes_in_the_file_are_found_before_a_run() {
    let rest = r#""missions": "../missions""#;
    let good = format!(r#"{{{rest}, "vanquish": "auto_vanquish.json"}}"#);
    assert_eq!(mistakes(&good), [] as [String; 0]);
    let unknown = format!(r#"{{"quests": ["combat"], {rest}, "vanquish": "auto_vanquish.json"}}"#);
    assert!(mistakes(&unknown)[0].contains("zaishen.quests[0]"));
    let bounty = r#"{"name": "Justiciar Tommis", "bot": "../missions/voltaic.json"}"#;
    let bounty = format!(r#"{{{rest}, "vanquish": "auto_vanquish.json", "bounties": [{bounty}]}}"#);
    assert!(mistakes(&bounty)[0].contains("no Zaishen bounty \"Justiciar Tommis\""));
    assert!(mistakes("{}").iter().any(|it| it.contains("missions")));
    // It starts in an outpost, and has its own way
    let other = "../vanquishes/ferndale.json";
    let other = format!(r#"{{{rest}, "vanquish": "{other}"}}"#);
    assert!(mistakes(&other)[0].contains("zaishen.vanquish"));
}
