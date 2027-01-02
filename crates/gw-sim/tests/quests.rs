//! Quests from the first word to the reward, and what a character becomes by them.

#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::mission::*;
use gw_sim::quest::*;
use gw_sim::*;

const TOWN: MapId = MapId(1);
const FIELD: MapId = MapId(2);
const FIRST: QuestId = QuestId(400);
const SECOND: QuestId = QuestId(401);

fn at(x: f32) -> Position {
    Position::new(x, 0.0)
}

fn person(map: MapId, name: &str) -> Person {
    Person {
        map,
        name: name.to_owned(),
    }
}

fn task(id: QuestId, parts: Vec<(Part, Marks)>) -> Task {
    Task {
        id,
        name: format!("Quest {}", id.0),
        from: Some(person(TOWN, "Ludo")),
        needs: Vec::new(),
        teaches: Vec::new(),
        parts,
        together: None,
        to: Some((person(TOWN, "Ludo"), vec![(TOWN, at(0.0))])),
        gives: Reward {
            experience: 2_000,
            gold: 50,
            ..Reward::default()
        },
    }
}

fn thief(x: f32) -> Foe {
    Foe::at(x, 0.0).health(50).notices(0.0).named("Thief")
}

/// Thieves come when the party is near, and have to die. Weng Gha has to live.
fn thieves() -> Mission {
    let ally = Summoned::new(Fighter::new(20), 480, range::exact::TOUCH);
    let weng_gha = MapAlly::new(ally, at(1_500.0)).named("Weng Gha");
    Mission::new()
        .foe("thieves", thief(1_200.0))
        .ally("thieves", weng_gha.must_live())
        .step(
            Step::new("they come")
                .needs(If::Near(at(1_000.0), 300.0))
                .does(Do::Come("thieves".into())),
        )
        .step(
            Step::new("they are dead")
                .needs(If::Dead("Thief".into()))
                .does(Do::Win),
        )
}

fn start(tasks: Vec<Task>, change: impl FnOnce(Scenario) -> Scenario) -> Sim {
    let town = Map::outpost(TOWN, at(0.0))
        .npc(Npc::at(100.0, 0.0).name("Ludo"))
        .exit(at(3_000.0), FIELD, at(0.0));
    let field = Map::explorable(FIELD, at(0.0)).exit(at(-3_000.0), TOWN, at(0.0));
    let scenario = Scenario::new(town).map(field);
    let scenario = tasks.into_iter().fold(scenario, Scenario::quest);
    change(scenario).start()
}

fn wait(sim: &Sim, seconds: u64) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.sleep(Duration::from_secs(seconds)).unwrap();
}

fn send(sim: &Sim, command: Command) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.send(command).unwrap();
}

/// Walks to Ludo, and tells this. What he then offers.
fn tell(sim: &Sim, words: &[DialogId]) -> Vec<DialogId> {
    send(sim, Command::WatchDialogs);
    let session = Session::new(sim, Control::new(), 1, |_| {});
    let agents = session.agents().unwrap();
    let here = agents.iter().find(|it| it.position == at(100.0)).unwrap();
    send(sim, Command::TalkTo(here.id));
    wait(sim, 2);
    for word in words {
        send(sim, Command::Dialog(*word));
        wait(sim, 1);
    }
    let window = session.dialog().unwrap().unwrap();
    window.offers.iter().map(|it| it.id).collect()
}

fn go(sim: &Sim, x: f32, seconds: u64) {
    send(sim, Command::Move(at(x)));
    wait(sim, seconds);
}

fn kill(sim: &Sim, name: &str) {
    for agent in sim.world(|world| world.those_called(name)) {
        sim.world(|world| world.kill(agent.id));
    }
    wait(sim, 2);
}

fn has(sim: &Sim, what: &Happened) -> usize {
    sim.log().iter().filter(|it| it.what == *what).count()
}

fn marker(sim: &Sim) -> Option<Position> {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.quest_log().unwrap().first().unwrap().marker
}

fn is_done(sim: &Sim, quest: QuestId) -> bool {
    sim.world(|world| world.is_quest_done(quest))
}

#[test]
fn somebody_gives_a_quest_and_its_reward_when_all_of_it_is_done() {
    let marks = vec![(TOWN, at(3_000.0)), (FIELD, at(1_000.0))];
    let first = task(FIRST, vec![(Part::Reach(FIELD), marks)]);
    let mut second = task(SECOND, Vec::new());
    second.needs = vec![FIRST];
    let sim = start(vec![first, second], |it| it);

    // Only the first one, and its reward not yet
    assert_eq!(tell(&sim, &[]), [Word::Ask.about(FIRST)]);
    tell(&sim, &[Word::Take.about(SECOND), Word::Reward.about(FIRST)]);
    assert_eq!(sim.world(|world| world.quests()), []);

    let said = tell(&sim, &[Word::Ask.about(FIRST)]);
    assert_eq!(said, [Word::Take.about(FIRST)]);
    tell(&sim, &[Word::Take.about(FIRST)]);
    assert_eq!(sim.world(|world| world.quests()), [FIRST]);
    assert_eq!(marker(&sim), Some(at(3_000.0)));
    tell(&sim, &[Word::Reward.about(FIRST)]);
    assert!(!is_done(&sim, FIRST));

    // It is done as soon as the party is there, so the marker leads back, and there is none to somebody on another map
    go(&sim, 3_000.0, 20);
    assert_eq!(marker(&sim), None);
    go(&sim, -3_000.0, 20);
    assert_eq!(marker(&sim), Some(at(0.0)));
    assert_eq!(tell(&sim, &[]), [Word::AskForReward.about(FIRST)]);
    tell(&sim, &[Word::Reward.about(FIRST)]);
    assert!(is_done(&sim, FIRST));
    assert_eq!(sim.world(|world| world.quests()), []);
    assert_eq!(sim.world(|world| world.gold().carried), 50);

    // Nobody gets it twice, and the next one is there
    assert_eq!(tell(&sim, &[]), [Word::Ask.about(SECOND)]);
}

/// As Su in Haiju Lagoon: https://wiki.guildwars.com/wiki/To_the_Rescue_(Factions_quest)
#[test]
fn who_has_died_for_a_quest_can_be_talked_to_when_the_party_comes_back() {
    let play = Part::Play {
        map: FIELD,
        mission: Arc::new(thieves()),
    };
    let field = Map::explorable(FIELD, at(0.0))
        .exit(at(-3_000.0), TOWN, at(0.0))
        .npc(Npc::at(1_500.0, 0.0).name("Weng Gha"));
    let town = Map::outpost(TOWN, at(0.0))
        .npc(Npc::at(100.0, 0.0).name("Ludo"))
        .exit(at(3_000.0), FIELD, at(0.0));
    let scenario = Scenario::new(town).map(field);
    let scenario = scenario.quest(task(FIRST, vec![(play, Vec::new())]));
    let sim = scenario.start();
    let is_there = || {
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let agents = session.agents().unwrap();
        agents.iter().any(|it| it.position == at(1_500.0))
    };
    tell(&sim, &[Word::Take.about(FIRST)]);
    go(&sim, 3_000.0, 20);
    assert!(is_there());
    go(&sim, 1_000.0, 6);
    kill(&sim, "Weng Gha");
    wait(&sim, 60);
    assert!(!is_there());
    go(&sim, -3_000.0, 30);
    go(&sim, 3_000.0, 20);
    assert!(is_there());
}

#[test]
fn what_happens_for_a_quest_begins_anew_until_it_is_won() {
    let play = Part::Play {
        map: FIELD,
        mission: Arc::new(thieves()),
    };
    let sim = start(vec![task(FIRST, vec![(play, Vec::new())])], |it| it);
    let thieves = || sim.world(|world| world.those_called("Thief").len());

    // Without the quest nobody comes
    go(&sim, 3_000.0, 20);
    go(&sim, 1_000.0, 6);
    assert_eq!(thieves(), 0);
    go(&sim, -3_000.0, 30);

    tell(&sim, &[Word::Take.about(FIRST)]);
    go(&sim, 3_000.0, 20);
    assert_eq!(thieves(), 0);
    go(&sim, 1_000.0, 6);
    assert_eq!(thieves(), 1);

    // Weng Gha dies. The party is not defeated by that, but nothing more comes of it here
    kill(&sim, "Weng Gha");
    assert_eq!(has(&sim, &Happened::QuestFailed(FIRST)), 1);
    kill(&sim, "Thief");
    assert_eq!(has(&sim, &Happened::QuestGoesOn(FIRST, 1)), 0);
    assert_eq!(has(&sim, &Happened::Defeated), 0);

    go(&sim, -3_000.0, 30);
    go(&sim, 3_000.0, 20);
    go(&sim, 1_000.0, 6);
    kill(&sim, "Thief");
    assert_eq!(has(&sim, &Happened::QuestGoesOn(FIRST, 1)), 1);
    // Now it does not matter any more
    kill(&sim, "Weng Gha");
    assert_eq!(has(&sim, &Happened::QuestFailed(FIRST)), 1);
    assert_eq!(has(&sim, &Happened::Defeated), 0);
    go(&sim, -3_000.0, 30);
    tell(&sim, &[Word::Reward.about(FIRST)]);
    assert!(is_done(&sim, FIRST));
}

#[test]
fn who_fights_for_a_quest_is_there_once_and_can_be_talked_to_where_the_way_ended() {
    let ally = Summoned::new(Fighter::new(20), 480, range::exact::TOUCH);
    let weng_gha = MapAlly::new(ally, at(600.0)).named("Weng Gha");
    let mission = Mission::new()
        .ally("helpers", weng_gha)
        .step(Step::new("he comes").does(Do::Come("helpers".into())))
        .step(
            Step::new("he sets out")
                .needs(If::Near(at(600.0), 300.0))
                .does(Do::Walk {
                    who: "Weng Gha".into(),
                    way: vec![at(1_500.0)],
                    speed: 288.0,
                    wanders: false,
                }),
        )
        .step(
            Step::new("he is there")
                .needs(If::There("Weng Gha".into(), at(1_500.0), 100.0))
                .does(Do::Win),
        );
    let play = Part::Play {
        map: FIELD,
        mission: Arc::new(mission),
    };
    let town = Map::outpost(TOWN, at(0.0))
        .npc(Npc::at(100.0, 0.0).name("Ludo"))
        .exit(at(3_000.0), FIELD, at(0.0));
    let field = Map::explorable(FIELD, at(0.0)).npc(Npc::at(600.0, 0.0).name("Weng Gha"));
    let scenario = Scenario::new(town).map(field);
    let quest = task(FIRST, vec![(play, Vec::new())]);
    let sim = scenario.quest(quest).start();
    let places = || {
        let all = sim.world(|world| world.those_called("Weng Gha"));
        all.iter().map(|it| it.position.x).collect::<Vec<_>>()
    };

    tell(&sim, &[Word::Take.about(FIRST)]);
    go(&sim, 3_000.0, 20);
    assert_eq!(places(), [600.0]);
    go(&sim, 600.0, 4);
    assert_eq!(places().len(), 1);
    wait(&sim, 10);
    assert_eq!(has(&sim, &Happened::QuestGoesOn(FIRST, 1)), 1);
    let [now] = places()[..] else {
        panic!("{:?}", places());
    };
    assert!((1_400.0..=1_600.0).contains(&now), "{now}");
}

#[test]
fn foes_leave_what_a_quest_asks_for_until_there_is_enough() {
    let cape = ModelId(6_496);
    let bring = Part::Bring {
        what: cape,
        count: 2,
        from: Some("Jade Brotherhood".into()),
    };
    let quest = task(FIRST, vec![(bring, Vec::new())]);
    let foe = |x, name| Foe::at(x, 0.0).health(50).notices(0.0).named(name);
    let field = Map::explorable(FIELD, at(0.0))
        .foe(foe(600.0, "Jade Brotherhood Knight"))
        .foe(foe(700.0, "Am Fah Healer"))
        .foe(foe(800.0, "Second").fighter(Fighter::new(0).name("Jade Brotherhood Mage")))
        .foe(foe(900.0, "Jade Brotherhood Mesmer"));
    let sim = Scenario::new(field).quest(quest).start();
    sim.world(|world| world.begin_quest(FIRST));
    wait(&sim, 1);
    let left = |who| {
        kill(&sim, who);
        let items = sim.world(|world| world.items_on_ground());
        items.iter().filter(|it| it.model == cape).count()
    };
    assert_eq!(left("Am Fah Healer"), 0);
    assert_eq!(left("Jade Brotherhood Knight"), 1);
    assert_eq!(left("Second"), 2);
    let agents = sim.agents().unwrap();
    for item in agents.iter().filter(|it| it.kind == AgentKind::Item) {
        send(&sim, Command::PickUp(item.id));
        wait(&sim, 5);
    }
    assert_eq!(has(&sim, &Happened::QuestGoesOn(FIRST, 1)), 1);
    assert_eq!(left("Jade Brotherhood Mesmer"), 0);
}

/// https://wiki.guildwars.com/wiki/Bundle: it is carried in both hands, and does not come along to another map.
#[test]
fn what_a_fight_was_about_is_handed_over_and_all_of_it_begins_anew_when_it_is_lost() {
    let chest = "The chest".to_owned();
    let lies_there = Stuff::new(ModelId(1)).bundle().named(&chest);
    let fight = Mission::new()
        .thing(at(1_000.0), 0, lies_there)
        .step(
            Step::new("it can be taken")
                .needs(If::Near(at(1_000.0), 300.0))
                .does(Do::Free(chest.clone())),
        )
        .step(
            Step::new("it is taken")
                .needs(If::Taken(chest.clone()))
                .does(Do::Win),
        );
    let play = Part::Play {
        map: FIELD,
        mission: Arc::new(fight),
    };
    let hand = Part::Hand {
        to: person(FIELD, "Ludo"),
        what: chest.as_str().into(),
    };
    let quest = task(FIRST, vec![(play, Vec::new()), (hand, Vec::new())]);
    let town = Map::outpost(TOWN, at(0.0)).exit(at(3_000.0), FIELD, at(0.0));
    let field = Map::explorable(FIELD, at(0.0))
        .npc(Npc::at(100.0, 0.0).name("Ludo"))
        .exit(at(-3_000.0), TOWN, at(0.0));
    let sim = Scenario::new(town).map(field).quest(quest).start();
    sim.world(|world| world.begin_quest(FIRST));
    let take_it = || {
        go(&sim, 1_000.0, 6);
        let agents = sim.agents().unwrap();
        let item = agents.iter().find(|it| it.kind == AgentKind::Item);
        send(&sim, Command::PickUp(item.unwrap().id));
        wait(&sim, 3);
    };
    let went_on = |part| has(&sim, &Happened::QuestGoesOn(FIRST, part));

    go(&sim, 3_000.0, 20);
    take_it();
    assert_eq!((went_on(1), went_on(0)), (1, 0));
    go(&sim, -3_000.0, 30);
    go(&sim, 3_000.0, 20);
    assert_eq!(went_on(0), 1);
    tell(&sim, &[Word::GoOn.about(FIRST)]);
    assert_eq!(went_on(2), 0);

    take_it();
    go(&sim, 0.0, 6);
    tell(&sim, &[Word::GoOn.about(FIRST)]);
    assert_eq!((went_on(1), went_on(2)), (2, 1));
    let is_item = |it: &Agent| it.kind == AgentKind::Item;
    assert!(!sim.agents().unwrap().iter().any(is_item));
}

/// https://wiki.guildwars.com/wiki/The_Defenders_of_the_Forest: whoever enters Brauer Academy on the way has to fetch all of them again.
#[test]
fn whoever_leaves_the_map_has_to_fetch_those_again_who_went_along() {
    let comes_to = |x| {
        let there = Step::new("it is there").needs(If::Near(at(x), 300.0));
        let mission = Arc::new(Mission::new().step(there.does(Do::Win)));
        let map = FIELD;
        (Part::Play { map, mission }, Vec::new())
    };
    let quest = Task {
        together: Some(0..=1),
        ..task(FIRST, vec![comes_to(1_000.0), comes_to(2_000.0)])
    };
    let sim = start(vec![quest], |it| it);
    let went_on = |part| has(&sim, &Happened::QuestGoesOn(FIRST, part));
    tell(&sim, &[Word::Take.about(FIRST)]);

    go(&sim, 3_000.0, 20);
    go(&sim, 1_000.0, 6);
    assert_eq!((went_on(1), went_on(0)), (1, 0));
    go(&sim, -3_000.0, 30);
    assert_eq!(went_on(0), 1);

    go(&sim, 3_000.0, 20);
    go(&sim, 1_000.0, 6);
    assert_eq!((went_on(1), went_on(2)), (2, 0));
    go(&sim, 2_000.0, 6);
    assert_eq!(went_on(2), 1);
    // They are where they belong
    go(&sim, -3_000.0, 30);
    assert_eq!(went_on(0), 1);
}

#[test]
fn an_abandoned_quest_can_be_taken_again_from_its_beginning() {
    let talk = Part::Talk(person(TOWN, "Ludo"));
    let sim = start(vec![task(FIRST, vec![(talk, Vec::new())])], |it| it);
    tell(&sim, &[Word::Take.about(FIRST)]);
    tell(&sim, &[Word::GoOn.about(FIRST)]);
    assert_eq!(tell(&sim, &[]), [Word::AskForReward.about(FIRST)]);
    send(&sim, Command::AbandonQuest(FIRST));
    wait(&sim, 1);
    tell(&sim, &[Word::Take.about(FIRST)]);
    assert_eq!(tell(&sim, &[]), [Word::GoOn.about(FIRST)]);
}

/// What a level gives is in the table `character_level` of the database, from the wiki.
#[test]
fn experience_gives_levels_and_the_party_fights_by_them_from_the_next_map_on() {
    let player = Character::new().level(1).points(0).health(100).energy(20);
    let player = player.professions(Profession::Warrior, None);
    // https://wiki.guildwars.com/wiki/Talon's_Duel: he teaches it when the quest is taken
    let cyclone_axe = SkillId(330);
    let quest = Task {
        teaches: vec![cyclone_axe],
        ..task(FIRST, Vec::new())
    };
    let sim = start(vec![quest], |scenario| {
        let scenario = scenario.player(player).skill_book([], 0, 0);
        scenario.grows(|sheet| {
            assert_eq!(sheet.hero, None);
            let health = 80 + 20 * u32::from(sheet.level) + 7;
            Some(Character::new().health(health))
        })
    });
    let knows = |skill| {
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        session.skill_book().unwrap().knows(skill)
    };
    let read = || {
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let player = session.player().unwrap();
        let points = session.skill_book().unwrap().points;
        (player.level, player.max_health, points)
    };
    assert!(!knows(cyclone_axe));
    tell(&sim, &[Word::Take.about(FIRST)]);
    assert!(knows(cyclone_axe));
    assert_eq!(read(), (1, 100, 0));
    // 2,000 are just enough for the second level
    tell(&sim, &[Word::Reward.about(FIRST)]);
    assert_eq!(read(), (2, 120, 1));
    assert_eq!(has(&sim, &Happened::NewLevel(2)), 1);
    go(&sim, 3_000.0, 20);
    assert_eq!(read(), (2, 127, 1));
    // Nobody gets higher than 20, but there are still skill points: 140,600 for that level, and 13,400 more
    sim.world(|world| world.gain_experience(152_000));
    assert_eq!(read(), (20, 127 + 18 * 20, 20));
}

#[test]
fn what_is_left_of_a_step_does_not_come_when_the_quest_has_failed_in_it() {
    let near = || If::Near(at(1_000.0), 300.0);
    let mission = Mission::new()
        .foe("thieves", thief(1_200.0))
        .step(Step::new("too late").needs(near()).does(Do::Fail))
        .step(
            Step::new("they come")
                .needs(near())
                .does(Do::Come("thieves".into())),
        );
    let play = Part::Play {
        map: FIELD,
        mission: Arc::new(mission),
    };
    let sim = start(vec![task(FIRST, vec![(play, Vec::new())])], |it| it);
    tell(&sim, &[Word::Take.about(FIRST)]);
    go(&sim, 3_000.0, 20);
    go(&sim, 1_000.0, 6);
    assert_eq!(has(&sim, &Happened::QuestFailed(FIRST)), 1);
    assert!(sim.world(|world| world.those_called("Thief").is_empty()));
}

// https://wiki.guildwars.com/wiki/Against_the_Destroyers: it comes by itself, and nobody has a reward for it
#[test]
fn a_quest_can_give_a_hero_bring_the_next_one_and_end_by_itself() {
    let ogden = HeroId(21);
    let hero = Arc::new(Character::new().health(480));
    let first = task(
        FIRST,
        vec![
            (Part::Reach(FIELD), Vec::new()),
            (Part::Hero(ogden, hero), Vec::new()),
            (Part::Begins(SECOND), Vec::new()),
            (Part::Ends, Vec::new()),
        ],
    );
    let mut second = task(SECOND, vec![(Part::Reach(TOWN), Vec::new())]);
    second.from = None;
    let sim = start(vec![first, second], |it| it);
    assert_eq!(tell(&sim, &[]), [Word::Ask.about(FIRST)]);
    tell(&sim, &[Word::Take.about(FIRST)]);
    go(&sim, 3_000.0, 20);
    assert!(is_done(&sim, FIRST));
    assert!(!is_done(&sim, SECOND));
    go(&sim, -3_000.0, 30);
    // He can be taken along now
    send(&sim, Command::AddHero(ogden));
    wait(&sim, 1);
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    let heroes = session.party().unwrap().heroes;
    assert_eq!(heroes.first().map(|it| it.hero), Some(ogden));
    assert_eq!(tell(&sim, &[]), [Word::AskForReward.about(SECOND)]);
}

// https://wiki.guildwars.com/wiki/Journey_to_the_North
#[test]
fn a_map_can_lift_a_low_level_player_while_it_is_there() {
    let player = Character::new().level(10).health(280);
    let town = Map::outpost(TOWN, at(0.0)).exit(at(3_000.0), FIELD, at(0.0));
    let field = Map::explorable(FIELD, at(0.0)).exit(at(-3_000.0), TOWN, at(0.0));
    let scenario = Scenario::new(town).map(field.lifts()).player(player);
    let sim = scenario
        .grows(|sheet| {
            let level = if sheet.is_lifted { 20 } else { sheet.level };
            let health = 80 + 20 * u32::from(level);
            Some(Character::new().health(health).level(sheet.level))
        })
        .start();
    let read = || {
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let player = session.player().unwrap();
        (player.level, player.max_health)
    };
    assert_eq!(read(), (10, 280));
    go(&sim, 3_000.0, 20);
    assert_eq!(read(), (20, 480));
    // A level more changes nothing here, but it is there afterwards: 50,600 for level 11
    // https://wiki.guildwars.com/wiki/Experience
    sim.world(|world| world.gain_experience(50_600));
    assert_eq!(read(), (20, 480));
    go(&sim, -3_000.0, 30);
    assert_eq!(read(), (11, 300));
}
