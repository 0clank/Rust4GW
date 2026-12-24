//! The bot that vanquishes an area and opens the dialogs of its NPCs.

use super::buyers::plain;
use super::farms;
use super::*;

const TOWN: MapId = MapId(1);
const ASK: DialogId = DialogId(0x90);
const MORE: DialogId = DialogId(0x91);
const OTHER: DialogId = DialogId(0x92);
const RISKY: DialogId = DialogId(0x93);
// 0x8QQQKK, see CampaignStoryQuestKind in CampaignStory.au3: ask, take, and take the reward
const QUEST_ASK: DialogId = DialogId(0x83_3E03);
const QUEST_TAKE: DialogId = DialogId(0x83_3E01);
const QUEST_REWARD: DialogId = DialogId(0x83_3E07);

const TSUMEI_VILLAGE: MapId = MapId(249);
const SUNQUA_VALE: MapId = MapId(238);

/// Its notes are saved next to it.
fn bot(folder: &Folder) -> PathBuf {
    let from = farms::bot("utilities/visit_npcs");
    let script = fs::read_to_string(from.with_extension("py")).unwrap();
    folder.write("visit_npcs.py", &script);
    folder.write("visit_npcs.json", &fs::read_to_string(from).unwrap())
}

fn town() -> Map {
    Map::outpost(TOWN, at(0., 0.)).ground(plain((-500., -500.), (9_000., 1_500.)))
}

fn answers(sim: &Sim) -> Vec<DialogId> {
    let commands = sim.commands();
    let answers = commands.iter().filter_map(|(_, command)| match command {
        Command::Dialog(id) => Some(*id),
        _ => None,
    });
    answers.collect()
}

#[test]
fn every_page_is_opened_once_and_what_could_do_harm_is_left_alone() {
    let npc = Npc::at(1_000., 0.)
        .says("What is it?")
        .text(ASK, "Tell me about this place")
        .answer(ASK, |world| {
            world.say("Well.", &[(MORE, "And then?"), (RISKY, "Travel there")])
        })
        .answer(MORE, |world| world.say("Nothing.", &[]))
        .text(OTHER, "Wer bist du?")
        .answer(OTHER, |world| world.say("A guard.", &[]))
        .text(QUEST_ASK, "The lost sword")
        .answer(QUEST_ASK, |world| {
            world.say("Find it.", &[(QUEST_TAKE, "Fine"), (QUEST_REWARD, "Fine")])
        })
        .text(RISKY, "Bring mich nach Löwenstein")
        .answer(RISKY, |world| world.change_map(FIELD));
    // Without a text nobody knows what it does
    let silent = Npc::at(7_500., 500.).answer(RISKY, |world| world.change_map(FIELD));
    let folder = Folder::new();
    let map = town().npc(npc).npc(silent);
    let sim = Scenario::new(map).map(field()).start();
    let run = play_on(&bot(&folder), &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.messages(Level::Warning));
    let mut chosen = answers(&sim);
    assert!(!chosen.contains(&RISKY), "{chosen:?}");
    assert!(!chosen.contains(&QUEST_TAKE) && !chosen.contains(&QUEST_REWARD));
    chosen.sort();
    chosen.dedup();
    assert_eq!(chosen, [ASK, MORE, OTHER, QUEST_ASK]);
    let infos = run.messages(Level::Info).join("\n");
    assert!(infos.contains("2 NPCs visited"), "{infos}");
    assert_eq!(map_of(&sim), TOWN);
}

#[test]
fn an_answer_that_travels_after_all_is_chosen_only_once() {
    let folder = Folder::new();
    let bot = bot(&folder);
    let play = || {
        let ferry = Npc::at(1_000., 0.)
            .says("Hello")
            .model(ModelId(5))
            .text(ASK, "Hm")
            .answer(ASK, |world| world.change_map(FIELD))
            .text(OTHER, "And?")
            .answer(OTHER, |world| world.say("Nothing.", &[]));
        let sim = Scenario::new(town().npc(ferry)).map(field()).start();
        let run = play_on(&bot, &sim);
        assert_eq!(run.result, Ok(()), "{:?}", run.messages(Level::Warning));
        assert_eq!(map_of(&sim), TOWN);
        answers(&sim)
    };
    assert_eq!(play(), [ASK, OTHER]);
    // In the next run too
    assert_eq!(play(), [OTHER]);
}

#[test]
fn a_trader_is_asked_for_prices_and_nothing_is_bought() {
    let trader = Npc::at(1_000., 0.).trader([(ModelId(930), 7_000), (ModelId(948), 90)]);
    let folder = Folder::new();
    let sim = Scenario::new(town().npc(trader)).start();
    let run = play_on(&bot(&folder), &sim);
    assert_eq!(run.result, Ok(()));
    let asked = |command: &Command| matches!(command, Command::AskPrice { .. });
    let commands = sim.commands();
    let asked = commands.iter().filter(|(_, command)| asked(command));
    assert_eq!(asked.count(), 2);
    let news = sim.shop_news(0).unwrap().unwrap();
    let price = |event: &&ShopEvent| matches!(event, ShopEvent::Price { .. });
    assert_eq!(news.all.iter().filter(price).count(), 2);
}

#[test]
fn outside_all_foes_die_before_the_first_answer() {
    let npc = Npc::at(1_000., 0.)
        .says("Hello")
        .text(ASK, "Hm")
        .answer(ASK, |world| world.say("Bye", &[]));
    let foe = Foe::at(7_000., 0.).health(100).damage(1);
    let map = Map::explorable(FIELD, at(0., 0.))
        .ground(plain((-500., -500.), (9_000., 1_500.)))
        .npc(npc)
        .group(3, foe);
    let folder = Folder::new();
    let sim = Scenario::new(map).player(fighter()).hard_mode().start();
    let run = play_on(&bot(&folder), &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.messages(Level::Warning));
    let log = sim.log();
    let deaths = log.iter().filter(|it| matches!(it.what, Happened::Died(_)));
    let last = deaths.map(|it| it.at).max().unwrap();
    let commands = sim.commands();
    let talked = |command: &Command| matches!(command, Command::TalkTo(_));
    let first = commands.iter().find(|(_, one)| talked(one)).unwrap().0;
    assert!(first > last, "{first:?} {last:?}");
    assert_eq!(answers(&sim), [ASK]);
    assert!(sim.world(|world| world.foes().iter().all(|foe| foe.is_dead())));
}

/// Once all foes are dead, this one is met a moment later.
fn meet_later(world: &mut World, foe: Foe) {
    world.after(ms(100), move |world| {
        let foes = world.foes();
        // None are there while the map loads
        if !foes.is_empty() && foes.iter().all(|foe| foe.is_dead()) {
            world.after(ms(3_000), move |world| world.add_foe(foe));
        } else {
            meet_later(world, foe);
        }
    });
}

fn deaths(sim: &Sim) -> usize {
    let died = |entry: &&Entry| matches!(entry.what, Happened::Died(_));
    sim.log().iter().filter(died).count()
}

/// It can kill all foes of these tests.
fn fighter() -> Character {
    Character::new()
        .health(3_000)
        .skill(SimSkill::damage(39, 100))
}

#[test]
fn no_foe_left_is_believed_only_once_the_whole_map_was_seen() {
    // The game counts only foes that it has met, so the count is 0 after the first group
    let foe = |x| Foe::at(x, 0.).health(100).damage(1);
    let map = Map::explorable(FIELD, at(0., 0.))
        .ground(plain((-500., -500.), (12_000., 1_500.)))
        .foe(foe(1_400.));
    let folder = Folder::new();
    let sim = Scenario::new(map)
        .player(fighter())
        .hard_mode()
        .at(ms(100), move |world| meet_later(world, foe(11_000.)))
        .start();
    let run = play_on(&bot(&folder), &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.messages(Level::Warning));
    assert_eq!(deaths(&sim), 2);
}

#[test]
fn the_area_is_walked_to_from_the_village_and_vanquished_in_hard_mode() {
    let folder = Folder::new();
    bot(&folder);
    let from = farms::bot("utilities/record_area");
    let script = fs::read_to_string(from.with_extension("py")).unwrap();
    folder.write("record_area.py", &script);
    let record = folder.write("record_area.json", &fs::read_to_string(from).unwrap());
    // connections.txt: 249 -4763 -13288 238
    let exit = at(-4_763., -13_288.);
    let village = Map::outpost(TSUMEI_VILLAGE, at(-9_000., -13_500.))
        .ground(plain((-10_000., -14_500.), (-4_000., -12_500.)))
        .exit(exit, SUNQUA_VALE, at(0., 0.));
    let npc = Npc::at(1_000., 0.)
        .says("Hello")
        .text(ASK, "Hm")
        .answer(ASK, |world| world.say("Bye", &[]));
    let vale = Map::explorable(SUNQUA_VALE, at(0., 0.))
        .ground(plain((-500., -500.), (9_000., 1_500.)))
        .npc(npc)
        .group(3, Foe::at(7_000., 0.).health(100).damage(1));
    let sim = Scenario::new(village).map(vale).player(fighter()).start();
    let run = play_on(&record, &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.messages(Level::Warning));
    assert_eq!(answers(&sim), [ASK]);
    assert_eq!(deaths(&sim), 3);
    assert!(sim.party().unwrap().hard_mode);
}

#[test]
fn the_test_visits_one_npc_of_each_kind_and_says_what_arrived() {
    let guard = |x| Npc::at(x, 500.).name("Guard [Guard]").says("Move along.");
    let trader = Npc::at(6_000., 0.)
        .name("Zin [Material Trader]")
        .trader([(ModelId(948), 90)]);
    let npcs = [
        guard(500.),
        guard(1_500.),
        trader,
        Npc::at(5_000., 0.)
            .name("Bo [Händler]")
            .says("Hallo")
            .text(ASK, "Hm")
            .answer(ASK, |world| world.say("Ja.", &[])),
    ];
    // The name stands for another map in December and at the new year
    let monastery = gw_data::maps::by_name("SHING_JEA_MONASTERY", std::time::SystemTime::now());
    let map = Map::outpost(MapId(monastery.unwrap().0), at(0., 0.))
        .ground(plain((-500., -500.), (9_000., 1_500.)));
    let map = npcs.into_iter().fold(map, Map::npc);
    let folder = Folder::new();
    bot(&folder);
    let from = farms::bot("utilities/test_npcs");
    let script = fs::read_to_string(from.with_extension("py")).unwrap();
    folder.write("test_npcs.py", &script);
    let test = folder.write("test_npcs.json", &fs::read_to_string(from).unwrap());
    let sim = Scenario::new(map).start();
    let run = play_on(&test, &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.messages(Level::Warning));
    let infos = run.messages(Level::Info).join("\n");
    // The shops come first, although a guard is nearer
    let wanted = "3 NPCs tried, 4 of 4 names, 4 pages of dialogs, 1 traders with prices";
    assert!(infos.contains(wanted), "{infos}");
    assert_eq!(run.messages(Level::Warning), Vec::<&str>::new());
}
