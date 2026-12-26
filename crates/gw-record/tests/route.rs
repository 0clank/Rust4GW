//! Plays routes by hand on the simulated game, makes bots of them, and lets these play. The hand gives commands as a player does
//! with the mouse.

#![allow(clippy::unwrap_used, clippy::panic)]

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gw_api::travel::Districts;
use gw_core::*;
use gw_json::{Choices, JsonBot, read_text};
use gw_record::EVERY;
use gw_record::route::{Route, RouteRecorder, Step, StepKind};
use gw_sim::mission::{self, Do, If, Mission};
use gw_sim::*;

// GWA2_ID_Maps.au3: ID_CAVALON, ID_ASPENWOOD_GATE_LUXON, ID_MOUNT_QINKAI, ID_GYALA_HATCHERY
const TOWN: MapId = MapId(193);
const GATE: MapId = MapId(389);
const FIELD: MapId = MapId(200);
const VALLEY: MapId = MapId(224);

const QUEST: QuestId = QuestId(0x33E);
// CampaignStory.au3: CampaignStoryQuestKind
const ASK: DialogId = DialogId(0x83_3E03);
const TAKE: DialogId = DialogId(0x83_3E01);
const REWARD: DialogId = DialogId(0x83_3E07);

fn at(x: f32, y: f32) -> Position {
    Position::new(x, y)
}

/// 1 June 1970: no festival.
fn june() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(151 * 24 * 60 * 60)
}

/// Somebody who plays while it is recorded.
struct Hand {
    sim: Sim,
    recorder: RouteRecorder,
}

impl Hand {
    fn new(sim: &Sim) -> Self {
        sim.send(&Command::WatchDialogs).unwrap();
        sim.sleep(ms(200));
        Self::without_answers(sim)
    }

    /// As in a client in which the function for dialogs is not known.
    fn without_answers(sim: &Sim) -> Self {
        let mut hand = Self {
            sim: sim.clone(),
            recorder: RouteRecorder::new(),
        };
        hand.wait(ms(200));
        hand
    }

    fn wait(&mut self, time: Duration) {
        let end = self.sim.now() + time;
        while self.sim.now() < end {
            self.recorder.look(&self.sim).unwrap();
            self.sim.sleep(EVERY);
        }
        self.recorder.look(&self.sim).unwrap();
    }

    fn until(&mut self, done: impl Fn(&Sim) -> bool) {
        for _ in 0..5 * 300 {
            if done(&self.sim) {
                return;
            }
            self.wait(EVERY);
        }
        panic!("it did not happen in 5 minutes");
    }

    fn walk(&mut self, x: f32, y: f32) {
        self.sim.send(&Command::Move(at(x, y))).unwrap();
        let there =
            move |sim: &Sim| me(sim).is_some_and(|me| me.position.distance_to(at(x, y)) < 5.0);
        self.until(there);
    }

    /// Into an exit.
    fn leave(&mut self, x: f32, y: f32, to: MapId) {
        self.sim.send(&Command::Move(at(x, y))).unwrap();
        self.until(|sim| map(sim).id != to || !map(sim).loaded);
        self.arrive(to);
    }

    fn arrive(&mut self, to: MapId) {
        self.until(|sim| map(sim).id == to && map(sim).loaded);
        self.wait(ms(1_000));
    }

    fn travel(&mut self, to: MapId) {
        let district = self.sim.district().unwrap();
        let travel = Command::Travel {
            map: to,
            region: district.region,
            number: 0,
            language: district.language,
        };
        self.sim.send(&travel).unwrap();
        self.arrive(to);
    }

    /// Attacks the nearest foe again and again until none is left nearby.
    fn fight(&mut self) {
        loop {
            let me = me(&self.sim).unwrap();
            let foes = self.sim.agents().unwrap().into_iter();
            let near = foes.filter(|agent| agent.is_enemy() && agent.distance_to(&me) < 1_500.0);
            let Some(foe) = near.min_by(|a, b| a.distance_to(&me).total_cmp(&b.distance_to(&me)))
            else {
                return;
            };
            self.sim.send(&Command::ChangeTarget(foe.id)).unwrap();
            self.sim.send(&Command::Attack(foe.id)).unwrap();
            self.wait(ms(1_000));
        }
    }

    fn talk(&mut self, x: f32, answers: &[DialogId]) {
        let is_it = |agent: &Agent| {
            matches!(agent.kind, AgentKind::Static) || agent.allegiance == Allegiance::Npc
        };
        let agents = self.sim.agents().unwrap();
        let npc = agents
            .iter()
            .find(|agent| is_it(agent) && agent.position.x == x);
        let npc = npc.unwrap().clone();
        self.sim.send(&Command::ChangeTarget(npc.id)).unwrap();
        let go = match npc.kind {
            AgentKind::Static => Command::GoToObject(npc.id),
            _ => Command::TalkTo(npc.id),
        };
        self.sim.send(&go).unwrap();
        self.until(|sim| me(sim).unwrap().distance_to(&npc) <= 250.0);
        self.wait(ms(1_000));
        for answer in answers {
            self.sim.send(&Command::Dialog(*answer)).unwrap();
            self.wait(ms(1_500));
        }
    }

    fn end(self) -> Route {
        self.recorder.end()
    }
}

fn map(sim: &Sim) -> MapState {
    sim.map().unwrap()
}

fn me(sim: &Sim) -> Option<Agent> {
    sim.agent(sim.player_id().ok()?).ok()?
}

fn kinds(route: &Route) -> Vec<StepKind> {
    route.steps().into_iter().map(|step| step.kind).collect()
}

/// `route`, `run`... in order.
fn names(route: &Route) -> Vec<&'static str> {
    let name = |step: &Step| match step.kind {
        StepKind::Route(_) => "route",
        StepKind::Run(_) => "run",
        StepKind::Clear(_) => "clear",
        StepKind::Exit { .. } => "exit",
        StepKind::WaitMap { .. } => "wait_map",
        StepKind::EnterMission(_) => "enter_mission",
        StepKind::Travel(_) => "travel",
        StepKind::Talk { .. } => "talk",
        StepKind::Use(_) => "use",
        StepKind::Abandon(_) => "abandon",
        StepKind::Gap => "gap",
        StepKind::CheckVanquished => "check_vanquished",
        StepKind::Resign => "resign",
    };
    route.steps().iter().map(name).collect()
}

/// All points of the ways, one after the other.
fn points(route: &Route) -> Vec<Position> {
    let points = kinds(route).into_iter().flat_map(|kind| match kind {
        StepKind::Route(points) | StepKind::Run(points) => points,
        StepKind::Clear(at) => vec![at],
        _ => Vec::new(),
    });
    points.collect()
}

/// Checks the file as the window does, and lets it play.
fn play(route: &Route, sim: &Sim) -> gw_core::Result<()> {
    let text = route.bot("Test", june()).unwrap();
    let file = match read_text(&text, Path::new("test.json"), june()) {
        Ok(file) => file,
        Err(mistakes) => panic!("{mistakes:?}\n{text}"),
    };
    assert_eq!(file.not_built_yet(), []);
    let choices = Choices::new(Districts::Europe, Difficulty::Normal);
    let bot = JsonBot::new(&file, choices).unwrap();
    // A loop without end fails instead of running for ever
    sim.world(|world| world.after(ms(3 * 3_600_000), |world| world.close_client()));
    let session = Session::new(sim, Control::new(), 1, |_| {});
    bot.run(&session)
        .inspect_err(|error| println!("{error}\n{text}"))
}

/// The maps that the player came to, with the one at the start.
fn arrivals(sim: &Sim) -> Vec<MapId> {
    let log = sim.log().into_iter();
    log.filter_map(|entry| match entry.what {
        Happened::Arrived(map) => Some(map),
        _ => None,
    })
    .collect()
}

fn deaths(sim: &Sim) -> usize {
    let log = sim.log().into_iter();
    log.filter(|entry| matches!(entry.what, Happened::Died(_)))
        .count()
}

/// Ground without walls, which the bot needs to find its way.
fn meadow() -> Ground {
    let edge = |y| Edge {
        y,
        left: -12_000.0,
        right: 12_000.0,
    };
    Ground::drawn(&[]).trapezoid(Trapezoid {
        plane: 0,
        top: edge(8_000.0),
        bottom: edge(-8_000.0),
    })
}

fn town() -> Map {
    Map::outpost(TOWN, at(0.0, 0.0)).ground(meadow())
}

fn gate() -> Map {
    Map::outpost(GATE, at(0.0, 0.0)).ground(meadow()).exit(
        at(2_000.0, 1_000.0),
        FIELD,
        at(0.0, 0.0),
    )
}

fn field() -> Map {
    Map::explorable(FIELD, at(0.0, 0.0)).ground(meadow()).exit(
        at(9_000.0, 0.0),
        VALLEY,
        at(500.0, 500.0),
    )
}

fn valley() -> Map {
    Map::explorable(VALLEY, at(500.0, 500.0)).ground(meadow())
}

fn world(field: Map) -> Scenario {
    let fighter = Character::new().skill(SimSkill::damage(100, 80));
    Scenario::new(gate())
        .map(town())
        .map(field)
        .map(valley())
        .player(fighter)
}

#[test]
fn a_route_over_several_maps_with_a_fight_is_played_again() {
    let scenario = || world(field().group(2, Foe::at(4_000.0, 0.0)));
    let sim = scenario().hard_mode().start();
    let mut hand = Hand::new(&sim);
    hand.walk(1_500.0, 0.0);
    hand.leave(2_000.0, 1_000.0, FIELD);
    hand.walk(3_000.0, 0.0);
    hand.fight();
    hand.walk(6_000.0, 1_500.0);
    hand.leave(9_000.0, 0.0, VALLEY);
    hand.walk(2_000.0, 500.0);
    let route = hand.end();

    let wanted = [
        "run",
        "exit",
        "route",
        "clear",
        "route",
        "check_vanquished",
        "exit",
        "route",
    ];
    assert_eq!(names(&route), wanted);
    let steps = route.steps();
    assert_eq!(steps[3].note.as_deref(), Some("2 foes"));
    // The corner, and the end
    let far = |kind: &StepKind, to: Position| match kind {
        StepKind::Route(points) => points.iter().any(|at| at.distance_to(to) < 60.0),
        _ => false,
    };
    assert!(far(&steps[4].kind, at(6_000.0, 1_500.0)), "{steps:?}");
    assert!(far(&steps[7].kind, at(2_000.0, 500.0)), "{steps:?}");

    let again = scenario().start();
    assert_eq!(play(&route, &again), Ok(()));
    // Back to the outpost at the end
    assert_eq!(arrivals(&again)[..3], [GATE, FIELD, VALLEY]);
    let died = deaths(&again);
    assert_eq!(died, 2);
    assert!(again.party().unwrap().hard_mode);
}

#[test]
fn the_file_can_be_read_by_a_person_and_does_not_name_the_player() {
    let sim = world(field()).start();
    let mut hand = Hand::new(&sim);
    hand.leave(2_000.0, 1_000.0, FIELD);
    hand.walk(2_000.0, 0.0);
    let text = hand.end().bot("To the \"beach\"", june()).unwrap();
    let head = "{\n\t\"format\": \"BotsHub bot\",\n\t\"version\": 1,\n\t\"name\": \"To the \\\"beach\\\"\",\n\t\"category\": \"My bots\",";
    assert!(text.starts_with(head), "{text}");
    assert!(
        text.contains("\"start\": \"ASPENWOOD_GATE_LUXON\""),
        "{text}"
    );
    assert!(text.contains("\"mode\": \"normal\""), "{text}");
    assert!(text.contains("\"map\": \"MOUNT_QINKAI\"}"), "{text}");
    assert!(
        text.contains("\t\t{\"do\": \"route\", \"points\": [[2000, 0]]}\n"),
        "{text}"
    );
}

#[test]
fn a_detour_is_kept_and_a_pause_is_not() {
    let sim = world(field()).start();
    let mut hand = Hand::new(&sim);
    hand.leave(2_000.0, 1_000.0, FIELD);
    hand.walk(2_000.0, 0.0);
    let before = hand.recorder.route().played();
    hand.wait(ms(10 * 60_000));
    // The first moments may be waiting for something
    let pause = hand.recorder.route().played() - before;
    assert!(pause <= ms(31_000), "{pause:?}");
    hand.walk(2_000.0, 2_000.0);
    hand.walk(4_000.0, 2_000.0);
    hand.walk(4_000.0, 0.0);
    let route = hand.end();
    assert_eq!(names(&route), ["run", "exit", "route"]);
    let corners = [
        (2_000.0, 0.0),
        (2_000.0, 2_000.0),
        (4_000.0, 2_000.0),
        (4_000.0, 0.0),
    ];
    // The two before are in the outpost
    let points = &points(&route)[2..];
    assert_eq!(points.len(), corners.len(), "{points:?}");
    for (point, (x, y)) in points.iter().zip(corners) {
        assert!(point.distance_to(at(x, y)) < 60.0, "{points:?}");
    }
    assert_eq!(play(&route, &world(field()).start()), Ok(()));
}

#[test]
fn whoever_passes_foes_without_a_fight_runs() {
    // It does nothing to those who pass
    let sim = world(field().foe(Foe::at(3_000.0, 900.0).damage(0).speed(1.0))).start();
    let mut hand = Hand::new(&sim);
    hand.leave(2_000.0, 1_000.0, FIELD);
    hand.walk(6_000.0, 0.0);
    let route = hand.end();
    assert_eq!(names(&route), ["run", "exit", "run"]);
}

#[test]
fn the_way_back_from_a_shrine_is_left_out() {
    let scenario = || {
        let field = field()
            .group(2, Foe::at(5_000.0, 2_000.0))
            .shrine(at(-1_000.0, 0.0));
        world(field)
    };
    let sim = scenario().start();
    let mut hand = Hand::new(&sim);
    hand.leave(2_000.0, 1_000.0, FIELD);
    hand.walk(4_000.0, 0.0);
    sim.world(|world| world.kill_player());
    hand.until(|sim| me(sim).unwrap().is_dead());
    hand.until(|sim| !me(sim).unwrap().is_dead());
    hand.walk(0.0, 300.0);
    hand.walk(3_900.0, 0.0);
    hand.walk(4_500.0, 1_000.0);
    hand.fight();
    let route = hand.end();
    assert_eq!(names(&route)[..4], ["run", "exit", "route", "clear"]);
    let points = points(&route);
    let near_shrine = points
        .iter()
        .filter(|at| at.distance_to(Position::new(0.0, 300.0)) < 200.0);
    assert_eq!(near_shrine.count(), 0);
    // The first one is where the player stood in the outpost
    assert!(
        points[1..].iter().all(|at| at.x > 1_700.0 && at.y >= 0.0),
        "{points:?}"
    );
    assert!(!route.steps().iter().any(Step::is_incomplete));
    assert_eq!(play(&route, &scenario().start()), Ok(()));
}

#[test]
fn another_way_after_a_shrine_is_kept_and_marked() {
    let sim = world(field().shrine(at(-1_000.0, 0.0))).start();
    let mut hand = Hand::new(&sim);
    hand.leave(2_000.0, 1_000.0, FIELD);
    hand.walk(4_000.0, 0.0);
    sim.world(|world| world.kill_player());
    hand.until(|sim| me(sim).unwrap().is_dead());
    hand.until(|sim| !me(sim).unwrap().is_dead());
    hand.walk(-1_000.0, 3_000.0);
    let route = hand.end();
    assert_eq!(names(&route), ["run", "exit", "route", "route"]);
    let steps = route.steps();
    assert!(!steps[2].is_incomplete());
    assert!(steps[3].is_incomplete(), "{steps:?}");
    assert_eq!(play(&route, &world(field()).start()), Ok(()));
}

#[test]
fn a_player_whom_a_hero_revives_goes_on_as_if_nothing_had_happened() {
    let healer = Character::new().skill(SimSkill::revive(791));
    let sim = world(field()).hero(HeroId(25), healer).start();
    let mut hand = Hand::new(&sim);
    hand.leave(2_000.0, 1_000.0, FIELD);
    hand.walk(2_000.0, 0.0);
    sim.world(|world| world.kill_player());
    hand.until(|sim| me(sim).unwrap().is_dead());
    hand.until(|sim| !me(sim).unwrap().is_dead());
    hand.walk(4_000.0, 0.0);
    let route = hand.end();
    assert_eq!(names(&route), ["run", "exit", "route"]);
    assert!(!route.steps().iter().any(Step::is_incomplete));
}

/// The first NPC has a quest, for which the player has to be at the second one.
fn with_quest() -> Scenario {
    let giver = Npc::at(1_000.0, 0.0)
        .model(ModelId(3_000))
        .answer(TAKE, |world| world.take_quest(QUEST))
        .answer(REWARD, |world| world.end_quest(QUEST));
    let helper = Npc::at(3_000.0, 0.0)
        .model(ModelId(3_001))
        .answer(DialogId(0x84), |world| world.finish_quest(QUEST))
        .text(DialogId(0x84), "Mhenlo sends me.");
    Scenario::new(town().npc(giver).npc(helper))
}

#[test]
fn a_quest_is_taken_and_handed_in_again() {
    let sim = with_quest().start();
    let mut hand = Hand::new(&sim);
    hand.wait(ms(6_000));
    hand.talk(1_000.0, &[ASK, TAKE]);
    hand.talk(3_000.0, &[DialogId(0x84)]);
    hand.talk(1_000.0, &[REWARD]);
    let route = hand.end();
    let talks = kinds(&route).into_iter().filter_map(|kind| match kind {
        StepKind::Talk { at, model, dialogs } => Some((at.x, model.unwrap().0, dialogs)),
        _ => None,
    });
    let wanted = [
        (1_000.0, 3_000, vec![ASK.into(), TAKE.into()]),
        (
            3_000.0,
            3_001,
            vec![Answer::Text("Mhenlo sends me.".into())],
        ),
        (1_000.0, 3_000, vec![REWARD.into()]),
    ];
    assert_eq!(talks.collect::<Vec<_>>(), wanted);
    assert!(!route.steps().iter().any(Step::is_incomplete));

    let again = with_quest().start();
    assert_eq!(play(&route, &again), Ok(()));
    let answers = again
        .log()
        .into_iter()
        .filter_map(|entry| match entry.what {
            Happened::Answered { dialog, .. } => Some(dialog),
            _ => None,
        });
    let answers: Vec<_> = answers.collect();
    assert_eq!(answers, [ASK, TAKE, DialogId(0x84), REWARD]);
    assert!(again.world(|world| world.quests()).is_empty());
}

#[test]
fn without_the_answers_the_quest_log_tells_of_quests_and_the_steps_are_marked() {
    let sim = with_quest().start();
    let mut hand = Hand::without_answers(&sim);
    hand.wait(ms(6_000));
    hand.talk(1_000.0, &[ASK, TAKE]);
    hand.talk(3_000.0, &[DialogId(0x84)]);
    hand.talk(1_000.0, &[REWARD]);
    let route = hand.end();
    assert!(!route.sees_answers());
    let steps = route.steps();
    let talks = steps.iter().filter_map(|step| match &step.kind {
        StepKind::Talk { at, dialogs, .. } => Some((at.x, dialogs.clone(), step.is_incomplete())),
        _ => None,
    });
    let wanted = [
        (1_000.0, vec![TAKE.into()], true),
        (1_000.0, vec![REWARD.into()], true),
    ];
    assert_eq!(talks.collect::<Vec<_>>(), wanted);
    let text = route.bot("Test", june()).unwrap();
    assert!(
        read_text(&text, Path::new("test.json"), june()).is_ok(),
        "{text}"
    );
    assert!(text.contains("whose note begins with MISSING"), "{text}");
}

#[test]
fn a_quest_that_is_abandoned_is_no_reward() {
    let sim = with_quest().start();
    let mut hand = Hand::new(&sim);
    hand.wait(ms(6_000));
    hand.talk(1_000.0, &[TAKE]);
    hand.wait(ms(2_000));
    sim.send(&Command::AbandonQuest(QUEST)).unwrap();
    hand.wait(ms(3_000));
    let route = hand.end();
    assert_eq!(kinds(&route).last(), Some(&StepKind::Abandon(QUEST)));
    let text = route.bot("Test", june()).unwrap();
    assert!(
        read_text(&text, Path::new("test.json"), june()).is_ok(),
        "{text}"
    );
}

#[test]
fn travel_and_a_talk_that_leads_to_another_map() {
    let scenario = || {
        let ferry = Npc::at(1_000.0, 0.0).answer(DialogId(0x85), |world| world.change_map(FIELD));
        Scenario::new(town()).map(gate().npc(ferry)).map(field())
    };
    let sim = scenario().start();
    let mut hand = Hand::new(&sim);
    hand.wait(ms(3_000));
    hand.travel(GATE);
    hand.talk(1_000.0, &[DialogId(0x85)]);
    hand.arrive(FIELD);
    hand.walk(2_000.0, 0.0);
    let route = hand.end();
    let steps = names(&route);
    assert_eq!(steps[0], "travel");
    assert_eq!(steps[steps.len() - 3..], ["talk", "wait_map", "route"]);
    let again = scenario().start();
    assert_eq!(play(&route, &again), Ok(()));
    assert_eq!(arrivals(&again)[..3], [TOWN, GATE, FIELD]);
}

#[test]
fn a_mission_is_entered_and_won_again() {
    // Whoever walks to the end of it wins, and is in the town then
    let end = at(2_000.0, 0.0);
    let scenario = || {
        let won = mission::Step::new("won")
            .needs(If::Near(end, 200.0))
            .does(Do::Win);
        let mission = Mission::new().step(won).leads_to(TOWN);
        let field = Map::explorable(GATE, at(0.0, 0.0)).ground(meadow());
        Scenario::new(gate().challenge(GATE))
            .map(field.mission(mission))
            .map(town())
    };
    let sim = scenario().start();
    let mut hand = Hand::new(&sim);
    hand.wait(ms(3_000));
    sim.send(&Command::EnterChallenge).unwrap();
    hand.wait(ms(6_000));
    sim.send(&Command::Move(end)).unwrap();
    hand.arrive(TOWN);
    let route = hand.end();
    // The player was still walking when it was won, and that is no exit
    assert_eq!(names(&route), ["enter_mission", "route", "wait_map"]);
    assert!(route.steps().iter().all(|step| !step.is_incomplete()));
    let again = scenario().start();
    assert_eq!(play(&route, &again), Ok(()));
    assert_eq!(arrivals(&again)[..3], [GATE, GATE, TOWN]);
}

#[test]
fn another_part_of_the_same_map() {
    // The player comes to the entry of the map again
    let scenario = || {
        let cave = Map::explorable(FIELD, at(0.0, 0.0)).ground(meadow()).exit(
            at(6_000.0, 0.0),
            FIELD,
            at(0.0, 0.0),
        );
        Scenario::new(gate()).map(cave)
    };
    let sim = scenario().start();
    let mut hand = Hand::new(&sim);
    hand.leave(2_000.0, 1_000.0, FIELD);
    sim.send(&Command::Move(at(6_000.0, 0.0))).unwrap();
    hand.until(|sim| !map(sim).loaded);
    hand.arrive(FIELD);
    hand.walk(0.0, 1_500.0);
    let route = hand.end();
    let is_part = |kind: &StepKind| matches!(kind, StepKind::Exit { is_part: true, .. });
    let kinds = kinds(&route);
    assert_eq!(names(&route), ["run", "exit", "route", "exit", "route"]);
    assert!(!is_part(&kinds[1]) && is_part(&kinds[3]), "{kinds:?}");
    let again = scenario().start();
    assert_eq!(play(&route, &again), Ok(()));
    assert_eq!(arrivals(&again)[..3], [GATE, FIELD, FIELD]);
}

#[test]
fn resigning_leads_back_to_the_outpost() {
    let sim = world(field()).start();
    let mut hand = Hand::new(&sim);
    hand.leave(2_000.0, 1_000.0, FIELD);
    hand.walk(2_000.0, 0.0);
    sim.send(&Command::Resign).unwrap();
    hand.until(|sim| sim.party().is_ok_and(|party| party.defeated));
    hand.wait(ms(1_000));
    sim.send(&Command::ReturnToOutpost).unwrap();
    hand.arrive(GATE);
    let route = hand.end();
    assert_eq!(names(&route), ["run", "exit", "route", "resign"]);
    assert_eq!(play(&route, &world(field()).start()), Ok(()));
}

#[test]
fn a_lever_is_used_and_a_chest_is_left_to_the_bot() {
    // chests.rs: GADGETID_LUXON_CHEST
    let field = || {
        field()
            .object(at(2_000.0, 0.0), |_| {})
            .chest(at(4_000.0, 0.0), 4_580, [])
    };
    let sim = world(field()).start();
    let mut hand = Hand::new(&sim);
    hand.leave(2_000.0, 1_000.0, FIELD);
    hand.talk(2_000.0, &[]);
    hand.talk(4_000.0, &[]);
    let route = hand.end();
    assert_eq!(names(&route), ["run", "exit", "route", "use", "route"]);
    assert_eq!(kinds(&route)[3], StepKind::Use(at(2_000.0, 0.0)));
    assert_eq!(route.chests(), 1);
    assert_eq!(play(&route, &world(field()).start()), Ok(()));
}

#[test]
fn a_vanquished_area_is_checked() {
    let scenario = || world(field().group(2, Foe::at(2_000.0, 0.0)));
    let sim = scenario().hard_mode().start();
    let mut hand = Hand::new(&sim);
    hand.leave(2_000.0, 1_000.0, FIELD);
    // Further on, a foe would stand on the place
    hand.walk(1_000.0, 0.0);
    hand.fight();
    hand.wait(ms(1_000));
    let route = hand.end();
    assert_eq!(names(&route).last(), Some(&"check_vanquished"));
    assert_eq!(play(&route, &scenario().start()), Ok(()));
}

#[test]
fn a_recording_that_begins_outside_makes_a_bot_that_does_too() {
    let sim = Scenario::new(field()).map(valley()).map(gate()).start();
    let mut hand = Hand::new(&sim);
    hand.walk(6_000.0, 0.0);
    hand.leave(9_000.0, 0.0, VALLEY);
    hand.walk(2_000.0, 500.0);
    // Stopped in the middle of the way
    sim.send(&Command::Move(at(9_000.0, 500.0))).unwrap();
    hand.wait(ms(4_000));
    let route = hand.end();
    assert_eq!(names(&route), ["route", "exit", "route"]);
    let again = Scenario::new(field()).map(valley()).start();
    assert_eq!(play(&route, &again), Ok(()));
    assert_eq!(map(&again).id, VALLEY);
}

#[test]
fn nothing_played_is_no_bot() {
    let sim = world(field()).start();
    let mut hand = Hand::new(&sim);
    assert_eq!(RouteRecorder::new().route().bot("Test", june()), None);
    hand.wait(ms(1_000));
    let steps = hand.recorder.route().steps();
    // Where the player stood at the beginning
    assert_eq!(steps.len(), 1);
    sim.world(|world| world.close_client());
    assert_eq!(hand.recorder.look(&sim), Err(Error::GameClosed));
}
