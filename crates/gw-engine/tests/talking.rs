//! Talks with NPCs, and how it is noticed that they did nothing.

// The rule against `unwrap` is for bots, and its exception does not reach the helpers of a test file
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use gw_api::npc::NpcFilter;
use gw_core::*;
use gw_engine::*;
use gw_sim::*;

const QUEST: QuestId = QuestId(0x33E);
const TAKE: DialogId = DialogId(0x83_3E01);
const REWARD: DialogId = DialogId(0x83_3E07);
const MISSION: DialogId = DialogId(0x84);
/// Where the NPC stands.
const PLACE: Position = Position::new(3_500.0, 500.0);

fn with_npc(npc: Npc) -> Map {
    let ground = Ground::drawn(&["#".repeat(30).as_str(); 9]);
    let map = Map::explorable(FIELD, at(500.0, 500.0)).ground(ground);
    map.npc(npc)
}

fn npc() -> Npc {
    Npc::at(PLACE.x, PLACE.y)
}

fn talk(dialogs: &[DialogId], expect: Option<Expect>) -> Talk<'static> {
    let answers: Vec<_> = dialogs.iter().copied().map(Answer::from).collect();
    talk_with(answers.leak(), expect)
}

fn talk_with(answers: &[Answer], expect: Option<Expect>) -> Talk<'_> {
    Talk {
        npc: NpcFilter {
            at: Some(PLACE),
            model: None,
        },
        answers,
        expect,
        find_limit: ms(20_000),
    }
}

fn started<'a>(play: &Play, sim: &'a Sim, watched: bool) -> (Session<'a>, Walker) {
    let session = play.session(sim);
    if watched {
        session.send(Command::WatchDialogs).unwrap();
        session.sleep(ms(500)).unwrap();
    }
    let walker = Walker::start(&session).unwrap();
    (session, walker)
}

fn dialogs(sim: &Sim, dialog: DialogId) -> usize {
    count(sim, |command| *command == Command::Dialog(dialog))
}

#[test]
fn a_quest_that_was_not_taken_is_taken_with_another_talk() {
    let npc = npc().answer(TAKE, |world| world.take_quest(QUEST));
    let sim = scenario(with_npc(npc)).start();
    sim.world(|world| world.lose_next_of(1, |command| *command == Command::Dialog(TAKE)));
    let (session, mut walker) = started(&Play::new(), &sim, false);
    let talked = walker.talk(&session, &talk(&[TAKE], None));
    assert_eq!(talked, Ok(Talked::Done));
    assert_eq!(session.quests(), Ok(vec![QUEST]));
    assert_eq!(dialogs(&sim, TAKE), 2);
}

#[test]
fn a_reward_counts_once_the_quest_is_gone_from_the_log() {
    let npc = npc().answer(REWARD, |world| {
        world.after(ms(2_500), |world| world.end_quest(QUEST));
    });
    let sim = scenario(with_npc(npc)).start();
    sim.world(|world| world.take_quest(QUEST));
    let (session, mut walker) = started(&Play::new(), &sim, false);
    let talked = walker.talk(&session, &talk(&[REWARD], None));
    assert_eq!(talked, Ok(Talked::Done));
    assert_eq!(dialogs(&sim, REWARD), 1);
}

#[test]
fn a_talk_that_does_nothing_is_had_twice_and_then_with_another_npc() {
    // CampaignStory.au3: CampaignStoryTalk leaves out those it has asked from the third talk on
    let alone = with_npc(npc());
    let with_other = with_npc(npc()).npc(Npc::at(PLACE.x + 200.0, PLACE.y));
    for (map, times) in [(alone, 2), (with_other, 3)] {
        let sim = scenario(map).start();
        let (session, mut walker) = started(&Play::new(), &sim, false);
        let talked = walker.talk(&session, &talk(&[TAKE], None));
        assert_eq!(talked, Ok(Talked::InVain));
        assert_eq!(dialogs(&sim, TAKE), times);
    }
}

#[test]
fn a_dialog_that_was_not_offered_is_only_noticed_when_the_dialogs_are_watched() {
    for (watched, expected) in [(false, Talked::Done), (true, Talked::InVain)] {
        let sim = scenario(with_npc(npc())).start();
        let (session, mut walker) = started(&Play::new(), &sim, watched);
        let talked = walker.talk(&session, &talk(&[MISSION], None));
        assert_eq!(talked, Ok(expected), "watched: {watched}");
    }
    let sim = scenario(with_npc(npc().answer(MISSION, |_| {}))).start();
    let (session, mut walker) = started(&Play::new(), &sim, true);
    let talked = walker.talk(&session, &talk(&[MISSION], None));
    assert_eq!(talked, Ok(Talked::Done));
}

#[test]
fn an_npc_that_is_not_there_is_an_error() {
    let sim = scenario(with_npc(Npc::at(500.0, 700.0))).start();
    let (session, mut walker) = started(&Play::new(), &sim, false);
    let error = walker
        .talk(&session, &talk(&[MISSION], None))
        .unwrap_err()
        .to_string();
    assert!(error.contains("not there"), "{error}");
}

#[test]
fn an_npc_that_appears_late_is_waited_for() {
    // The way there takes about 10 s
    let sim = scenario(with_npc(Npc::at(500.0, 900.0).model(ModelId(5)))).start();
    let (session, mut walker) = started(&Play::new(), &sim, false);
    let talk = Talk {
        npc: NpcFilter {
            at: Some(at(500.0, 600.0)),
            model: Some(ModelId(5)),
        },
        ..talk(&[], None)
    };
    assert_eq!(walker.talk(&session, &talk), Ok(Talked::Done));
    assert!(player(&sim).position.distance_to(at(500.0, 900.0)) <= 250.0);
}

#[test]
fn something_to_carry_is_asked_of_every_npc_around() {
    let empty = Npc::at(PLACE.x, PLACE.y);
    let keeper = Npc::at(PLACE.x + 300.0, PLACE.y).answer(MISSION, |world| world.carry(true));
    let sim = scenario(with_npc(empty).npc(keeper)).start();
    let (session, mut walker) = started(&Play::new(), &sim, false);
    let talked = walker.talk(&session, &talk(&[MISSION], Some(Expect::Bundle)));
    assert_eq!(talked, Ok(Talked::Done));
    assert_eq!(player(&sim).weapon_type, 0);
    assert_eq!(dialogs(&sim, MISSION), 2);
}

#[test]
fn a_cinematic_that_has_to_come_is_waited_for_and_skipped() {
    let npc = npc().answer(MISSION, |world| {
        world.after(ms(3_000), |world| world.play_cinematic(ms(60_000)));
    });
    let sim = scenario(with_npc(npc)).start();
    let (session, mut walker) = started(&Play::new(), &sim, false);
    let talked = walker.talk(&session, &talk(&[MISSION], Some(Expect::Cinematic)));
    assert_eq!(talked, Ok(Talked::Done));
    assert_eq!(session.cinematic(), Ok(false));
    assert_eq!(dialogs(&sim, MISSION), 1);

    let sim = scenario(with_npc(self::npc())).start();
    let (session, mut walker) = started(&Play::new(), &sim, false);
    let talked = walker.talk(&session, &talk(&[MISSION], Some(Expect::Cinematic)));
    assert_eq!(talked, Ok(Talked::InVain));
}

#[test]
fn a_talk_that_leads_to_another_map_ends_there() {
    let npc = npc().answer(MISSION, |world| world.change_map(ELSEWHERE));
    let sim = scenario(with_npc(npc)).start();
    let (session, mut walker) = started(&Play::new(), &sim, false);
    let talked = walker.talk(&session, &talk(&[MISSION, TAKE], None));
    assert_eq!(talked, Ok(Talked::MapChanged));
    assert_eq!(dialogs(&sim, TAKE), 0);
}

#[test]
fn a_quest_is_found_among_the_offers_when_the_dialogs_are_wrong() {
    // The file is about another version of the quest
    let other = DialogId(0x83_4001);
    let npc = npc()
        .answer(DialogId(0x7F), |_| {})
        .answer(other, |world| world.take_quest(QuestId(0x340)))
        .text(other, "I will help");
    let sim = scenario(with_npc(npc)).start();
    let play = Play::new();
    let (session, mut walker) = started(&play, &sim, true);
    let wrong = [TAKE];
    let talk = talk(&wrong, None);
    assert_eq!(walker.talk(&session, &talk), Ok(Talked::InVain));
    assert_eq!(walker.look_for_quest(&session, &talk), Ok(Talked::Done));
    assert_eq!(session.quests(), Ok(vec![QuestId(0x340)]));
    assert!(play.has_message("0x834001 \"I will help\""));
    // No quest, so nobody should try it
    assert_eq!(dialogs(&sim, DialogId(0x7F)), 0);
}

#[test]
fn an_npc_without_quests_ends_the_search() {
    let npc = npc().answer(DialogId(0x7F), |_| {});
    let sim = scenario(with_npc(npc)).start();
    let (session, mut walker) = started(&Play::new(), &sim, true);
    let wrong = [TAKE];
    let talked = walker.look_for_quest(&session, &talk(&wrong, None));
    assert_eq!(talked, Ok(Talked::InVain));
    assert_eq!(count(&sim, |c| matches!(c, Command::Dialog(_))), 0);
}

#[test]
fn answers_given_by_their_text_may_be_done_already_except_the_last() {
    let ask = DialogId(0x83_3E03);
    let (question, help) = ("What is wrong?", "I will help you.");
    let new = npc()
        .answer(ask, move |world| world.say("Foes!", &[(TAKE, help)]))
        .text(ask, question);
    let was_asked = npc();
    for (npc, asked) in [(new, 1), (was_asked, 0)] {
        let npc = npc.answer(TAKE, |world| world.take_quest(QUEST));
        let sim = scenario(with_npc(npc.text(TAKE, help))).start();
        let (session, mut walker) = started(&Play::new(), &sim, false);
        let texts = [question, help].map(|text| Answer::Text(text.into()));
        let talked = walker.talk(&session, &talk_with(&texts, None));
        assert_eq!(talked, Ok(Talked::Done));
        assert_eq!((dialogs(&sim, ask), dialogs(&sim, TAKE)), (asked, 1));

        let missing = [question, "No"].map(|text| Answer::Text(text.into()));
        let talked = walker.talk(&session, &talk_with(&missing, None));
        assert_eq!(talked, Ok(Talked::InVain));
    }
}
