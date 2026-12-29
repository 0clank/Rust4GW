//! What a mission does by itself: goals, gates, foes that come later, and how it ends. https://wiki.guildwars.com/wiki/Mission

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::mission::*;
use gw_sim::*;

const HERE: MapId = MapId(1);
const AFTER: MapId = MapId(2);

fn at(x: f32) -> Position {
    Position::new(x, 0.0)
}

fn fighter(damage: u32) -> Fighter {
    Fighter::new(20)
        .weapon((damage, damage), DamageKind::Physical, ms(1_750))
        .armor(60)
}

/// It notices nobody and does nothing.
fn foe(x: f32) -> Foe {
    Foe::at(x, 0.0).fighter(fighter(0)).health(100).notices(0.0)
}

fn togo(x: f32) -> MapAlly {
    let is = Summoned::new(fighter(0), 480, range::exact::TOUCH);
    MapAlly::new(is, at(x)).named("Togo")
}

fn field(mission: Mission) -> Map {
    Map::explorable(HERE, at(0.0)).mission(mission.leads_to(AFTER))
}

fn start(map: Map) -> Sim {
    let player = Character::new().health(5_000).fighter(fighter(0));
    let after = Map::explorable(AFTER, at(0.0));
    Scenario::new(map).map(after).player(player).start()
}

fn session(sim: &Sim) -> Session<'_> {
    Session::new(sim, Control::new(), 1, |_| {})
}

fn wait(sim: &Sim, seconds: f32) {
    let time = Duration::from_secs_f32(seconds);
    session(sim).sleep(time).unwrap();
}

fn walk(sim: &Sim, x: f32, seconds: f32) {
    session(sim).send(Command::Move(at(x))).unwrap();
    wait(sim, seconds);
}

fn called(sim: &Sim, name: &str) -> Vec<Agent> {
    sim.world(|world| world.those_called(name))
}

fn living(sim: &Sim, name: &str) -> usize {
    let those = called(sim, name).into_iter();
    those.filter(|it| it.health > 0.0).count()
}

fn kill_all(sim: &Sim, name: &str) {
    for foe in called(sim, name) {
        sim.world(|world| world.kill(foe.id));
    }
}

fn when(sim: &Sim, what: &Happened) -> Option<f32> {
    let mut log = sim.log().into_iter();
    let entry = log.find(|entry| entry.what == *what)?;
    Some(entry.at.as_secs_f32())
}

fn leave_health(sim: &Sim, name: &str, part: f32) {
    let id = called(sim, name)[0].id;
    sim.world(|world| world.set_health(id, part));
}

fn text(text: &str) -> String {
    text.to_owned()
}

/// https://wiki.guildwars.com/wiki/Imperial_Sanctum: "Destroy Shiro", and then the party is in Divine Path
#[test]
fn a_mission_is_won_by_killing_its_boss_and_leads_to_the_next_map() {
    let goal = text("Destroy Shiro");
    let begins = Step::new("begins").does(Do::AddGoal(goal.clone()));
    let dies = Step::new("Shiro dies")
        .needs(If::Dead(text("Shiro")))
        .later(ms(2_000))
        .does(Do::ReachGoal(goal.clone()))
        .does(Do::Win)
        .does(Do::Cinematic(ms(5_000)));
    let mission = Mission::new().step(begins).step(dies);
    let shiro = foe(3_000.0).named("Shiro");
    let sim = start(
        field(mission)
            .foe(shiro)
            .foe(foe(4_000.0))
            .foe(foe(4_100.0)),
    );
    wait(&sim, 5.0);
    assert_eq!(sim.world(|world| world.goals().to_vec()), [(goal, false)]);
    assert!(when(&sim, &Happened::Won).is_none());

    kill_all(&sim, "Shiro");
    wait(&sim, 4.0);
    let won = when(&sim, &Happened::Won).unwrap();
    // Killed after 5 s, dead 0.27 s later, and won 2 s after that
    assert!((7.27..=7.45).contains(&won), "{won}");
    // The cinematic still plays
    assert_eq!(sim.map().unwrap().id, HERE);
    assert!(sim.world(|world| world.left_behind().is_empty()));
    wait(&sim, 10.0);
    assert_eq!(sim.map().unwrap().id, AFTER);
    assert!(when(&sim, &Happened::Defeated).is_none());
    let left = sim.world(|world| world.left_behind().to_vec());
    let [left]: [LeftBehind; 1] = left.try_into().unwrap();
    assert_eq!((left.map, left.to), (HERE, AFTER));
    // Shiro, and the two others
    let numbers = (left.dead_foes, left.living_foes.len(), left.hidden_foes);
    assert_eq!(numbers, (1, 2, 0));
}

#[test]
fn nobody_can_lose_what_is_won() {
    let wins = Step::new("wins")
        .needs(If::Passed(ms(1_000)))
        .does(Do::Win)
        .does(Do::Cinematic(ms(20_000)));
    let sim = start(field(Mission::new().step(wins)).ally(togo(100.0).must_live()));
    wait(&sim, 2.0);
    kill_all(&sim, "Togo");
    wait(&sim, 5.0);
    assert!(when(&sim, &Happened::Defeated).is_none());
}

#[test]
fn a_mission_says_whose_death_has_lost_it() {
    let sim = start(field(Mission::new()).ally(togo(100.0).must_live()));
    wait(&sim, 2.0);
    let lost = Happened::LostByDeathOf(text("Togo"));
    assert!(when(&sim, &lost).is_none());
    kill_all(&sim, "Togo");
    wait(&sim, 5.0);
    assert_eq!(when(&sim, &lost), when(&sim, &Happened::Defeated));
    let times = sim.log().iter().filter(|it| it.what == lost).count();
    assert_eq!(times, 1);
}

#[test]
fn a_mission_without_a_party_is_lost_and_not_won_later() {
    let dies = Step::new("dies")
        .needs(If::Dead(text("Shiro")))
        .does(Do::Win);
    let map = field(Mission::new().step(dies)).foe(foe(3_000.0).named("Shiro"));
    let sim = start(map);
    sim.world(|world| world.kill_party());
    wait(&sim, 3.0);
    assert!(when(&sim, &Happened::Defeated).is_some());
    kill_all(&sim, "Shiro");
    wait(&sim, 3.0);
    assert!(when(&sim, &Happened::Won).is_none());
}

/// https://wiki.guildwars.com/wiki/Unwaking_Waters: "the first gate opens when she reaches 75% health, the second at 50%"
#[test]
fn gates_open_as_the_boss_loses_health() {
    let gate = |name: &str, below: f32, plane: u32| {
        let is_low = If::Below(text("Kuunavang"), below);
        Step::new(name).needs(is_low).does(Do::Open(plane))
    };
    let mission = Mission::new()
        .step(Step::new("begins").does(Do::Close(1)))
        .step(gate("first", 0.75, 1))
        .step(gate("second", 0.5, 2));
    let sim = start(field(mission).foe(foe(3_000.0).health(1_000).named("Kuunavang")));
    let is_open = |name: &str| when(&sim, &Happened::Step(text(name))).is_some();
    leave_health(&sim, "Kuunavang", 0.8);
    wait(&sim, 1.0);
    assert!(!is_open("first"));
    leave_health(&sim, "Kuunavang", 0.7);
    wait(&sim, 1.0);
    assert!(is_open("first") && !is_open("second"));
    leave_health(&sim, "Kuunavang", 0.45);
    wait(&sim, 1.0);
    assert!(is_open("second"));
}

#[test]
fn the_party_can_walk_through_a_gate_only_once_it_is_open() {
    let ground = Ground::drawn(&["######...######"])
        .plane(&["......###......"])
        .joined(
            (0, Position::new(1_190.0, 100.0)),
            (1, Position::new(1_210.0, 100.0)),
        )
        .joined(
            (1, Position::new(1_790.0, 100.0)),
            (0, Position::new(1_810.0, 100.0)),
        )
        .door(1);
    let opens = Step::new("opens")
        .needs(If::Passed(ms(8_000)))
        .does(Do::Open(1));
    let entry = Position::new(700.0, 100.0);
    let map = Map::explorable(HERE, entry)
        .ground(ground)
        .mission(Mission::new().step(opens));
    let sim = start(map);
    let beyond = Position::new(2_500.0, 100.0);
    let go = || session(&sim).send(Command::Move(beyond)).unwrap();
    let place = || sim.world(|world| world.player()).unwrap().position;
    go();
    wait(&sim, 7.5);
    assert!(place().x <= 1_200.0);
    wait(&sim, 1.0);
    go();
    wait(&sim, 8.0);
    assert!(place().distance_to(beyond) < 50.0);
}

#[test]
fn a_boss_that_never_dies_keeps_one_point_of_health() {
    let boss = foe(3_000.0).named("Kuunavang").never_dies();
    let sim = start(field(Mission::new()).foe(boss));
    leave_health(&sim, "Kuunavang", 0.01);
    kill_all(&sim, "Kuunavang");
    wait(&sim, 10.0);
    let boss = &called(&sim, "Kuunavang")[0];
    assert!(!boss.is_dead() && boss.health > 0.0);
}

#[test]
fn a_team_comes_when_the_party_is_near_and_counts_as_dead_only_then() {
    let comes = Step::new("they come")
        .needs(If::Near(at(3_000.0), 1_000.0))
        .does(Do::Come(text("ambush")));
    let ends = Step::new("they are dead")
        .needs(If::Dead(text("ambush")))
        .needs(If::Dead(text("leader")));
    let mission = Mission::new()
        .step(comes)
        .step(ends)
        .foe("ambush", foe(4_000.0))
        .foe("ambush", foe(4_100.0).named("leader"));
    let sim = start(field(mission));
    wait(&sim, 5.0);
    assert_eq!(called(&sim, "ambush").len(), 0);
    assert!(when(&sim, &Happened::Step(text("they are dead"))).is_none());
    walk(&sim, 2_500.0, 12.0);
    assert_eq!(living(&sim, "ambush"), 2);
    kill_all(&sim, "ambush");
    wait(&sim, 1.0);
    assert!(when(&sim, &Happened::Step(text("they are dead"))).is_some());
}

/// https://wiki.guildwars.com/wiki/Unwaking_Waters: "Until the first barrier is brought down, enough Afflicted reinforcements will spawn
/// every two minutes (at the barrier) in order to maintain a group size of seven."
#[test]
fn as_many_come_every_two_minutes_as_are_missing_until_the_gate_opens() {
    let team = || text("reinforcements");
    let begins = Step::new("begins").does(Do::Come(team())).does(Do::Refill {
        team: team(),
        every: Duration::from_secs(120),
        most: 7,
    });
    let opens = Step::new("opens")
        .needs(If::Passed(Duration::from_secs(300)))
        .does(Do::EndRefill(team()));
    let mission = Mission::new().step(begins).step(opens);
    let mission = (0..7).fold(mission, |mission, number| {
        mission.foe("reinforcements", foe(4_000.0 + 100.0 * number as f32))
    });
    let sim = start(field(mission));
    wait(&sim, 1.0);
    for foe in &called(&sim, "reinforcements")[..3] {
        sim.world(|world| world.kill(foe.id));
    }
    wait(&sim, 117.0);
    assert_eq!(living(&sim, "reinforcements"), 4);
    wait(&sim, 5.0);
    assert_eq!(living(&sim, "reinforcements"), 7);
    // Nobody is missing at the next time
    wait(&sim, 120.0);
    assert_eq!(living(&sim, "reinforcements"), 7);
    kill_all(&sim, "reinforcements");
    wait(&sim, 200.0);
    assert_eq!(living(&sim, "reinforcements"), 0);
}

#[test]
fn a_dragon_flies_over_a_wall_and_fights_nobody_on_the_way() {
    let flies = Step::new("flies").does(Do::Fly {
        who: text("Kuunavang"),
        way: vec![at(1_000.0), Position::new(1_000.0, 1_000.0)],
        plane: 0,
        speed: 500.0,
    });
    let dragon = Foe::at(300.0, 0.0).fighter(fighter(20)).health(1_000);
    let mission = Mission::new().step(flies);
    let sim = start(field(mission).foe(dragon.named("Kuunavang")));
    // 700 to the first place and 1,000 to the second, at 500 a second
    wait(&sim, 3.0);
    let place = || called(&sim, "Kuunavang")[0].position;
    assert!(place().distance_to(Position::new(1_000.0, 800.0)) < 150.0);
    let was_hurt = || {
        let mut log = sim.log().into_iter();
        log.any(|entry| matches!(entry.what, Happened::Hurt { .. }))
    };
    assert!(!was_hurt());
    wait(&sim, 20.0);
    assert!(was_hurt());
}

/// https://wiki.guildwars.com/wiki/Zen_Daijun: Master Togo leads the way at first, waits, and then says "You can take the lead now. I will
/// follow you."
#[test]
fn an_ally_leads_the_way_and_follows_later() {
    let leads = Step::new("leads").does(Do::Walk {
        who: text("Togo"),
        way: vec![at(1_200.0), Position::new(1_200.0, 900.0)],
        speed: 0.0,
    });
    let follows = Step::new("follows")
        .needs(If::Near(Position::new(1_200.0, 900.0), 500.0))
        .does(Do::GoAlong(text("Togo")));
    let mission = Mission::new().step(leads).step(follows);
    let sim = start(field(mission).ally(togo(100.0)));
    let place = || called(&sim, "Togo")[0].position;
    wait(&sim, 3.0);
    assert!(place().x > 500.0 && place().y < 1.0);
    wait(&sim, 12.0);
    // There he waits
    assert!(place().distance_to(Position::new(1_200.0, 900.0)) <= 100.0);
    walk(&sim, 1_200.0, 6.0);
    session(&sim)
        .send(Command::Move(Position::new(1_200.0, 900.0)))
        .unwrap();
    wait(&sim, 5.0);
    walk(&sim, 4_000.0, 25.0);
    assert!(place().distance_to(at(4_000.0)) <= 1_100.0);
}

/// In a recording of Unwaking Waters the group at the third gate ran down the spiral with 383 as soon as the second one opened.
#[test]
fn foes_run_a_way_once_and_stay_at_its_end() {
    let runs = Step::new("runs")
        .needs(If::Passed(ms(10_000)))
        .does(Do::Walk {
            who: text("guards"),
            way: vec![at(6_000.0), Position::new(6_000.0, 900.0)],
            speed: 383.0,
        });
    let comes = Step::new("comes").does(Do::Come(text("guards")));
    let mission = Mission::new()
        .foe("guards", foe(8_000.0))
        .step(comes)
        .step(runs);
    let sim = start(field(mission));
    let place = || called(&sim, "guards")[0].position;
    wait(&sim, 9.0);
    assert_eq!(place(), at(8_000.0));
    // 2,000 and 900 with 383 are 7.6 s
    wait(&sim, 5.0);
    assert!((6_300.0..6_800.0).contains(&place().x), "{:?}", place());
    for _ in 0..2 {
        wait(&sim, 10.0);
        assert!(place().distance_to(Position::new(6_000.0, 900.0)) < 60.0);
    }
}

#[test]
fn the_party_is_brought_to_the_temple_with_those_who_go_along() {
    let brings = Step::new("brings")
        .needs(If::Passed(ms(2_000)))
        .does(Do::Leave(text("Kuunavang")))
        .does(Do::Come(text("temple")))
        .does(Do::Bring {
            to: at(9_000.0),
            plane: 0,
        });
    let mission = Mission::new()
        .step(brings)
        .foe("temple", foe(12_000.0).named("Enraged Kuunavang"));
    let map = field(mission)
        .foe(foe(3_000.0).named("Kuunavang"))
        .ally(togo(200.0).goes_along())
        .ally(togo(-300.0).named("Guard"));
    let sim = start(map);
    wait(&sim, 3.0);
    let player = sim.world(|world| world.player()).unwrap();
    assert_eq!(player.position, at(9_000.0));
    assert!(called(&sim, "Togo")[0].position.distance_to(at(9_000.0)) < 1_000.0);
    assert_eq!(called(&sim, "Guard")[0].position, at(-300.0));
    assert!(called(&sim, "Kuunavang").is_empty());
    assert_eq!(living(&sim, "Enraged Kuunavang"), 1);
}

/// https://wiki.guildwars.com/wiki/Zen_Daijun: Togo leads, and the party has the lead once he is at the first shrine
#[test]
fn a_step_can_wait_until_somebody_is_at_a_place() {
    let sent = Step::new("sent")
        .needs(If::Passed(ms(1_000)))
        .does(Do::Walk {
            who: text("Togo"),
            way: vec![at(2_000.0)],
            speed: 288.0,
        });
    let is_there = If::There(text("Togo"), at(2_000.0), 200.0);
    let mission = Mission::new()
        .step(sent)
        .step(Step::new("there").needs(is_there));
    let sim = start(field(mission).ally(togo(500.0)));
    wait(&sim, 15.0);
    // 1,300 with 288 after 1 s
    let came = when(&sim, &Happened::Step(text("there"))).unwrap();
    assert!((5.4..=6.6).contains(&came), "{came}");
}

/// https://wiki.guildwars.com/wiki/Zunraa: only one at a time, and he can be called again once he is dead
#[test]
fn a_bell_calls_somebody_who_is_only_there_once() {
    let mission = Mission::new().ally("Zunraa", togo(300.0).named("Zunraa"));
    let map = field(mission).object(at(100.0), |world| world.call_team("Zunraa", at(150.0), 0));
    let sim = start(map);
    let ring = || {
        let agents = session(&sim).agents().unwrap();
        let bell = agents.iter().find(|it| it.kind == AgentKind::Static);
        let bell = bell.unwrap().id;
        session(&sim).send(Command::GoToObject(bell)).unwrap();
        wait(&sim, 1.0);
    };
    ring();
    assert!(called(&sim, "Zunraa")[0].position.distance_to(at(150.0)) < 50.0);
    ring();
    assert_eq!(living(&sim, "Zunraa"), 1);
    kill_all(&sim, "Zunraa");
    wait(&sim, 5.0);
    ring();
    assert_eq!(living(&sim, "Zunraa"), 1);
}

/// https://wiki.guildwars.com/wiki/Unwaking_Waters: "the composition of the group will remain the same for the remainder of the mission but
/// will differ next time you play"
#[test]
fn a_group_has_another_line_up_next_time_but_not_when_it_comes_again() {
    let line_up = |seed: u64| {
        let guards = || text("guards");
        let begins = Step::new("begins")
            .does(Do::Come(guards()))
            .does(Do::Refill {
                team: guards(),
                every: Duration::from_secs(10),
                most: 2,
            });
        let mission = Mission::new()
            .step(begins)
            .foe("guards", foe(4_000.0).model(ModelId(1)))
            .foe("guards", foe(4_100.0).model(ModelId(1)))
            .or("guards")
            .foe("guards", foe(4_000.0).model(ModelId(2)))
            .foe("guards", foe(4_100.0).model(ModelId(2)));
        let player = Character::new().health(5_000).fighter(fighter(0));
        let sim = Scenario::new(field(mission)).player(player);
        let sim = sim.seed(seed).start();
        let models = || {
            let those = called(&sim, "guards");
            let living = those.iter().filter(|it| !it.is_dead());
            living.map(|it| it.model.0).collect::<Vec<_>>()
        };
        wait(&sim, 1.0);
        let first = models();
        kill_all(&sim, "guards");
        wait(&sim, 11.0);
        assert_eq!(models(), first);
        first
    };
    let all: Vec<_> = (0..20).map(line_up).collect();
    assert!(
        all.iter().all(|it| *it == [1, 1] || *it == [2, 2]),
        "{all:?}"
    );
    assert!(all.contains(&vec![1, 1]) && all.contains(&vec![2, 2]));
}

/// https://wiki.guildwars.com/wiki/Unwaking_Waters: "Kuunavang cannot move back beyond an opened gate"
#[test]
fn a_step_is_left_out_once_another_one_has_happened() {
    let happens = |second_at: u64| {
        let back = Step::new("back")
            .needs(If::Passed(ms(1_000)))
            .unless("on")
            .later(ms(4_000));
        let on = Step::new("on").needs(If::Passed(ms(second_at)));
        let sim = start(field(Mission::new().step(back).step(on)));
        wait(&sim, 20.0);
        when(&sim, &Happened::Step(text("back"))).is_some()
    };
    assert!(happens(10_000));
    assert!(!happens(3_000));
}

/// https://wiki.guildwars.com/wiki/Zoning: "Both zones are recreated (which re-populates foes)".
#[test]
fn each_map_that_the_party_leaves_is_remembered_and_begins_anew_when_it_comes_back() {
    let begin = |keeps_ids: bool| {
        let here = Map::explorable(HERE, at(0.0)).foe(foe(-900.0).named("Yeti"));
        let here = here.foe(foe(-1_200.0)).exit(at(1_000.0), AFTER, at(0.0));
        let there = Map::explorable(AFTER, at(0.0)).foe(foe(-900.0));
        let member = || Character::new().health(5_000).fighter(fighter(0));
        let scenario = Scenario::new(here).map(there.exit(at(1_000.0), HERE, at(0.0)));
        let scenario = scenario.player(member()).hero(HeroId(1), member());
        match keeps_ids {
            true => scenario.party_keeps_ids().start(),
            false => scenario.start(),
        }
    };
    let ids = |sim: &Sim| {
        let (player, heroes) = sim.world(|world| (world.player(), world.heroes()));
        let party = player.into_iter().chain(heroes).map(|it| it.id);
        party.collect::<Vec<_>>()
    };
    let sim = begin(true);
    let party = ids(&sim);
    assert_eq!(party.len(), 2);
    kill_all(&sim, "Yeti");
    walk(&sim, 1_000.0, 20.0);
    assert_eq!(sim.map().unwrap().id, AFTER);
    assert_eq!(ids(&sim), party);
    walk(&sim, 1_000.0, 20.0);
    assert_eq!(ids(&sim), party);
    assert_eq!(living(&sim, "Yeti"), 1);
    let left = sim.world(|world| world.left_behind().to_vec());
    let left = left.iter();
    let left = left.map(|it| (it.map, it.to, it.dead_foes, it.living_foes.len()));
    let left: Vec<_> = left.collect();
    assert_eq!(left, [(HERE, AFTER, 1, 1), (AFTER, HERE, 0, 1)]);

    // In the game all have new ones
    let sim = begin(false);
    let party = ids(&sim);
    walk(&sim, 1_000.0, 20.0);
    assert!(ids(&sim).iter().all(|id| !party.contains(id)));
}
