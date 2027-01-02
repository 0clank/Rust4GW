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

fn kill_one(sim: &Sim, name: &str) {
    let id = called(sim, name)[0].id;
    sim.world(|world| world.kill(id));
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

/// https://wiki.guildwars.com/wiki/Boreas_Seabed: a party that is wiped in the third fight, while its foes die too, is resurrected after
/// the cutscene
#[test]
fn a_dead_party_stands_up_if_its_last_foes_died_too() {
    let raises = Step::new("raises")
        .needs(If::Dead(text("Argo")))
        .later(ms(2_700))
        .does(Do::RaiseParty);
    let map = field(Mission::new().step(raises)).foe(foe(3_000.0).named("Argo"));
    let sim = start(map);
    sim.world(|world| world.kill_party());
    wait(&sim, 2.0);
    kill_all(&sim, "Argo");
    wait(&sim, 2.0);
    assert!(session(&sim).player().unwrap().is_dead());
    wait(&sim, 1.0);
    assert_eq!(session(&sim).player().unwrap().health, 1.0);
    // It is a party like any other again
    wait(&sim, 5.0);
    assert!(!session(&sim).party().unwrap().defeated);
    sim.world(|world| world.kill_party());
    wait(&sim, 3.0);
    assert!(session(&sim).party().unwrap().defeated);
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

/// In the recording of Vizunah Square two groups come at once, and the next ones as soon as either of them is dead.
#[test]
fn the_next_wave_comes_once_one_of_two_groups_is_dead() {
    let first = Step::new("first")
        .does(Do::Come(text("left")))
        .does(Do::Come(text("right")));
    let either = If::Any(vec![
        If::Dead(text("left")),
        If::Dead(text("right")),
        If::Dead(text("nobody")),
    ]);
    let second = Step::new("second").needs(either);
    let mission = Mission::new()
        .step(first)
        .step(second)
        .foe("left", foe(3_000.0))
        .foe("left", foe(3_100.0))
        .foe("right", foe(4_000.0));
    let sim = start(field(mission));
    let is_there = || when(&sim, &Happened::Step(text("second"))).is_some();
    wait(&sim, 2.0);
    let left = called(&sim, "left");
    sim.world(|world| world.kill(left[0].id));
    wait(&sim, 2.0);
    assert!(!is_there());
    sim.world(|world| world.kill(left[1].id));
    wait(&sim, 2.0);
    assert!(is_there());
}

/// https://wiki.guildwars.com/wiki/Vizunah_Square: "On dying, they will spawn an Afflicted creature"
#[test]
fn a_peasant_with_the_plague_is_a_foe_after_death() {
    let afflicted = foe(0.0).named("Afflicted");
    let peasant = togo(3_000.0)
        .named("peasant")
        .does_not_fight()
        .rises_as(afflicted);
    let dies = Step::new("dies")
        .needs(If::Passed(ms(3_000)))
        .does(Do::Kill(text("peasant")));
    let sim = start(field(Mission::new().step(dies)).ally(peasant));
    wait(&sim, 4.5);
    assert_eq!((living(&sim, "peasant"), living(&sim, "Afflicted")), (0, 0));
    wait(&sim, 2.0);
    let risen = called(&sim, "Afflicted");
    assert_eq!(risen.len(), 1);
    assert_eq!(risen[0].position, at(3_000.0));
    wait(&sim, 20.0);
    assert_eq!(called(&sim, "Afflicted").len(), 1);
}

/// https://wiki.guildwars.com/wiki/Vizunah_Square: "You will have to fight some of the Canthan civilians"
#[test]
fn a_hostile_peasant_with_the_plague_is_another_foe_after_death() {
    let peasant = foe(3_000.0)
        .named("peasant")
        .rises_as(foe(0.0).named("Afflicted"));
    let sim = start(field(Mission::new()).foe(peasant));
    wait(&sim, 1.0);
    kill_all(&sim, "peasant");
    wait(&sim, 3.0);
    assert_eq!((living(&sim, "peasant"), living(&sim, "Afflicted")), (0, 1));
}

/// A place is cleared when nobody who rose there is left, whether or not somebody did.
#[test]
fn nobody_is_there_as_long_as_nobody_has_come() {
    let peasant = togo(3_000.0)
        .named("peasant")
        .does_not_fight()
        .rises_as(foe(0.0).named("Afflicted"));
    let gone = |name: &str, after: &str| {
        Step::new(name)
            .needs(If::Happened(text(after)))
            .needs(If::Gone(text("Afflicted")))
    };
    let dies = Step::new("dies")
        .needs(If::Passed(ms(3_000)))
        .does(Do::Kill(text("peasant")));
    let later = Step::new("later")
        .needs(If::Happened(text("dies")))
        .later(ms(500));
    let mission = Mission::new()
        .step(Step::new("begins"))
        .step(gone("at first", "begins"))
        .step(dies)
        .step(later)
        .step(gone("at last", "later"));
    let sim = start(field(mission).ally(peasant));
    let is_there = |name: &str| when(&sim, &Happened::Step(text(name))).is_some();
    wait(&sim, 1.0);
    assert!(is_there("at first"));
    // Also between the death of the peasant and the moment when he rises
    wait(&sim, 10.0);
    assert!(is_there("later") && !is_there("at last"));
    kill_all(&sim, "Afflicted");
    wait(&sim, 1.0);
    assert!(is_there("at last"));
}

/// In the recording of Vizunah Square some of them walk to the party, and fight it there
#[test]
fn an_ally_can_become_a_foe() {
    let hostile = foe(0.0)
        .named("peasant")
        .rises_as(foe(0.0).named("Afflicted"));
    let peasant = togo(3_000.0)
        .named("peasant")
        .does_not_fight()
        .turns_into(hostile);
    let turns = Step::new("turns")
        .needs(If::Passed(ms(3_000)))
        .does(Do::Turn(text("peasant")));
    let sim = start(field(Mission::new().step(turns)).ally(peasant));
    let side = || {
        let all = called(&sim, "peasant");
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].position, at(3_000.0));
        all[0].allegiance
    };
    wait(&sim, 1.0);
    assert_ne!(side(), Allegiance::Foe);
    wait(&sim, 4.0);
    assert_eq!(side(), Allegiance::Foe);
    kill_all(&sim, "peasant");
    wait(&sim, 3.0);
    assert_eq!(living(&sim, "Afflicted"), 1);
}

/// https://wiki.guildwars.com/wiki/Vizunah_Square: "four of the following will spawn", which are eight bosses at four places
#[test]
fn no_boss_comes_at_two_places() {
    let places = ["one", "two", "three"];
    let mut seen = std::collections::BTreeSet::new();
    for number in 0..20 {
        let mut mission = Mission::new().unlike(places.map(text));
        let mut begins = Step::new("begins");
        for place in places {
            for boss in ["Ako", "Kam", "Thu"] {
                mission = mission.or(place).foe(place, foe(3_000.0).named(boss));
            }
            begins = begins.does(Do::Come(text(place)));
        }
        let player = Character::new().fighter(fighter(0));
        let map = field(mission.step(begins));
        let sim = Scenario::new(map).player(player).seed(number).start();
        wait(&sim, 1.0);
        let counts = ["Ako", "Kam", "Thu"].map(|boss| called(&sim, boss).len());
        assert_eq!(counts, [1, 1, 1]);
        seen.insert(called(&sim, "one")[0].id == called(&sim, "Ako")[0].id);
    }
    assert_eq!(seen.len(), 2);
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
        wanders: false,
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

/// In two recordings of Raisu Palace a group ran to another room, and wandered about there, at most 600 from where it had stopped.
#[test]
fn foes_that_are_sent_somewhere_can_wander_about_there() {
    let send = |wanders| {
        let sent = Step::new("sent").does(Do::Walk {
            who: text("guards"),
            way: vec![at(6_000.0), Position::new(6_000.0, 900.0)],
            speed: 383.0,
            wanders,
        });
        let guard = || {
            foe(9_000.0)
                .of_team("guards")
                .in_group(1)
                .patrols(130.0, [])
        };
        let map = field(Mission::new().step(sent)).foe(guard()).foe(guard());
        let sim = start(map);
        wait(&sim, 30.0);
        let end = Position::new(6_000.0, 900.0);
        let mut most = 0.0_f32;
        for _ in 0..30 {
            wait(&sim, 1.0);
            for one in called(&sim, "guards") {
                most = most.max(one.position.distance_to(end));
            }
        }
        most
    };
    assert!(send(false) <= 100.0);
    let away = send(true);
    assert!((150.0..=1_000.0).contains(&away), "{away}");
}

/// https://wiki.guildwars.com/wiki/Minister_Cho's_Estate: he lures the guards back to the party
#[test]
fn an_ally_that_lures_foes_runs_back_without_a_fight() {
    let foe = || foe(700.0).health(5_000).named("guard").notices(1_000.0);
    let hurt_after = |back: Do| {
        let lures = Step::new("lures").does(back);
        let fights = Summoned::new(fighter(20), 480, range::exact::TOUCH);
        let togo = MapAlly::new(fights, at(500.0)).named("Togo").stays();
        let map = field(Mission::new().step(lures)).ally(togo);
        let sim = start(map.foe(foe().moves(Moves::Never)));
        wait(&sim, 10.0);
        let togo = called(&sim, "Togo")[0].position;
        (called(&sim, "guard")[0].health, togo)
    };
    let (who, way) = (text("Togo"), vec![at(-1_500.0)]);
    let (health, place) = hurt_after(Do::Run {
        who: who.clone(),
        way: way.clone(),
    });
    assert!(health >= 1.0 && place.distance_to(at(-1_500.0)) <= 100.0);
    let speed = 0.0;
    let (health, _) = hurt_after(Do::Walk {
        who,
        way,
        speed,
        wanders: false,
    });
    assert!(health < 1.0);
}

/// https://wiki.guildwars.com/wiki/Minister_Cho's_Estate: "Since they will not attack until Togo is in range, they can easily be killed
/// without fear of reprisal."
#[test]
fn guards_heed_nobody_until_the_mission_wakes_them() {
    let wakes = Step::new("wakes")
        .needs(If::Passed(ms(10_000)))
        .does(Do::Wake(text("guard")));
    let guard = foe(300.0).fighter(fighter(20)).health(5_000);
    let guard = guard.named("guard").notices(1_000.0).heeds_nobody();
    let sim = start(field(Mission::new().step(wakes)).foe(guard));
    let guard = called(&sim, "guard")[0].id;
    session(&sim).send(Command::Attack(guard)).unwrap();
    let health = || sim.world(|world| world.player().unwrap().health);
    wait(&sim, 9.5);
    assert!(health() >= 1.0);
    wait(&sim, 6.0);
    assert!(health() < 1.0);
}

#[test]
fn a_step_can_wait_until_no_foe_is_near_a_place() {
    let clear = Step::new("clear").needs(If::Clear(at(3_000.0), 1_000.0));
    let mission = Mission::new().step(clear);
    let near = foe(2_500.0).named("near");
    let sim = start(field(mission).foe(near).foe(foe(5_000.0)));
    let happened = Happened::Step(text("clear"));
    wait(&sim, 2.0);
    assert_eq!(when(&sim, &happened), None);
    kill_all(&sim, "near");
    wait(&sim, 1.0);
    assert!(when(&sim, &happened).is_some());
}

/// https://wiki.guildwars.com/wiki/Minister_Cho's_Estate: "becomes Diseased Minister when spoken to"
#[test]
fn a_step_can_wait_until_the_player_talks_to_somebody() {
    let turns = Step::new("turns")
        .needs(If::TalkedTo(text("Minister Cho")))
        .does(Do::Leave(text("Minister Cho")));
    let person = Npc::at(1_000.0, 0.0).model(ModelId(3292));
    let map = field(Mission::new().step(turns)).npc(person.name("Minister Cho"));
    let sim = start(map);
    let happened = Happened::Step(text("turns"));
    wait(&sim, 2.0);
    let cho = called(&sim, "Minister Cho")[0].id;
    assert_eq!(when(&sim, &happened), None);
    session(&sim).send(Command::TalkTo(cho)).unwrap();
    wait(&sim, 6.0);
    assert!(when(&sim, &happened).is_some());
    assert!(called(&sim, "Minister Cho").is_empty());
}

/// https://wiki.guildwars.com/wiki/Tahnnakai_Temple: the souls "speak some lines of dialogue when you run over to them, and finally cast
/// a spell to open the gates". In a recording of it, nobody attacked them.
#[test]
fn a_freed_soul_walks_to_its_door_and_opens_it_with_a_skill() {
    const PASSAGE: SkillId = SkillId(1190);
    let soul = || text("Kitah");
    let there = || If::There(soul(), at(3_000.0), 20.0);
    let mission = Mission::new()
        .person(
            "the soul of Kitah",
            Npc::at(1_000.0, 0.0)
                .model(ModelId(3258))
                .name("Kitah")
                .speed(250.0)
                .skill(SimSkill::real(PASSAGE, 0, Effect::Nothing).unwrap()),
        )
        .step(
            Step::new("Kitah is free")
                .needs(If::Dead(text("Bound Kitah")))
                .does(Do::Come(text("the soul of Kitah")))
                .does(Do::Walk {
                    who: soul(),
                    way: vec![at(2_000.0), at(3_000.0)],
                    speed: 0.0,
                    wanders: false,
                }),
        )
        .step(
            Step::new("Kitah speaks")
                .needs(there())
                .needs(If::Near(at(3_000.0), 1_000.0))
                .later(ms(2_000))
                .does(Do::Use {
                    who: soul(),
                    skill: PASSAGE,
                }),
        )
        .step(Step::new("the door opens").needs(If::HasUsed(soul(), PASSAGE)));
    // The other one stands beside its way and fights whomever it can
    let guard = Foe::at(2_500.0, 300.0).fighter(fighter(50)).notices(500.0);
    let sim = start(
        field(mission)
            .foe(foe(1_000.0).named("Bound Kitah"))
            .foe(guard.named("guard").moves(Moves::Never)),
    );
    wait(&sim, 1.0);
    assert!(called(&sim, "Kitah").is_empty());
    kill_all(&sim, "Bound Kitah");
    wait(&sim, 5.0);
    let on_its_way = called(&sim, "Kitah")[0].position;
    assert!((2_100.0..2_300.0).contains(&on_its_way.x), "{on_its_way:?}");
    // It waits there until the party comes
    wait(&sim, 20.0);
    let kitah = called(&sim, "Kitah")[0].clone();
    assert!(kitah.position.distance_to(at(3_000.0)) <= 20.0);
    assert_eq!((kitah.health, kitah.skill), (1.0, None));
    assert_eq!(living(&sim, "guard"), 1);
    kill_all(&sim, "guard");
    walk(&sim, 2_200.0, 15.0);
    let step = |name: &str| when(&sim, &Happened::Step(text(name))).unwrap();
    let took = step("the door opens") - step("Kitah speaks");
    assert!((3.0..=3.2).contains(&took), "{took}");
}

/// In a recording of Vizunah Square, Mhenlo's party walked around the houses and came back into sight 80 s later.
#[test]
fn an_ally_also_walks_where_the_party_does_not_see_it() {
    let leads = Step::new("leads").does(Do::Walk {
        who: text("Togo"),
        way: vec![at(7_000.0), Position::new(7_000.0, 900.0)],
        speed: 0.0,
        wanders: false,
    });
    let sim = start(field(Mission::new().step(leads)).ally(togo(4_000.0)));
    wait(&sim, 20.0);
    let place = called(&sim, "Togo")[0].position;
    assert!(
        place.distance_to(Position::new(7_000.0, 900.0)) <= 100.0,
        "{place:?}"
    );
}

/// Raitahn Nem turned around in Minister Cho's Estate, because the ground straight ahead of him was on the other side of a wall.
#[test]
fn an_ally_walks_around_the_ground_behind_a_wall() {
    let goal = at(1_700.0);
    let leads = Step::new("leads").does(Do::Walk {
        who: text("Togo"),
        way: vec![goal],
        speed: 0.0,
        wanders: false,
    });
    let ground = Ground::drawn(&["#########", "##.....##", "##.##..##"]);
    let map = field(Mission::new().step(leads)).ally(togo(100.0));
    let sim = start(map.ground(ground));
    wait(&sim, 20.0);
    let place = called(&sim, "Togo")[0].position;
    assert!(place.distance_to(goal) <= 100.0, "{place:?}");
}

/// https://wiki.guildwars.com/wiki/Flesh_of_My_Flesh: "Resurrect target party member"
#[test]
fn only_those_of_the_own_party_are_revived() {
    let revive = || {
        let back = Does::Revive {
            health: Some(50),
            energy: 50,
        };
        SimSkill::new(1, Effect::Nothing)
            .range(range::exact::SPELL)
            .activation(ms(500))
            .does(
                SkillKind::Spell,
                Aim::DeadAlly,
                [Deed::new(back, To::Target)],
            )
    };
    let ally = |name: &str, x| {
        let is = Summoned::new(fighter(0).energy(50), 480, range::exact::TOUCH);
        MapAlly::new(is.skill(revive()), at(x)).named(name)
    };
    let mission = Mission::new()
        .ally("the party of Mhenlo", ally("Mhenlo", 200.0))
        .ally("the party of Mhenlo", ally("Devona", 300.0))
        .step(Step::new("they come").does(Do::Come("the party of Mhenlo".into())));
    let field = field(mission)
        .ally(togo(100.0).named("Peasant"))
        .ally(togo(150.0).named("Guard"));
    let player = Character::new().health(5_000).fighter(fighter(0));
    let hero = Character::new().fighter(fighter(0)).skill(revive());
    let sim = Scenario::new(field)
        .player(player)
        .hero(HeroId(1), hero)
        .start();
    wait(&sim, 2.0);
    kill_all(&sim, "Devona");
    kill_all(&sim, "Peasant");
    wait(&sim, 20.0);
    let alive = ["Devona", "Peasant", "Guard"].map(|name| living(&sim, name));
    assert_eq!(alive, [1, 0, 1]);

    let player = sim.world(|world| world.player().unwrap().id);
    sim.world(|world| world.kill(player));
    wait(&sim, 20.0);
    assert!(when(&sim, &Happened::Revived(player)).is_some());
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
            wanders: false,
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
            keeps_minions: false,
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
            wanders: false,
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

/// In two recordings of The Eternal Grove the third wave of Afflicted came 118 s and about 133 s after the second one.
#[test]
fn a_step_can_come_at_another_time_in_every_run() {
    let comes_at = |seed: u64| {
        let wave = Step::new("wave").later(ms(5_000)).up_to_more(ms(4_000));
        let player = Character::new().health(5_000).fighter(fighter(0));
        let scenario = Scenario::new(field(Mission::new().step(wave))).player(player);
        let sim = scenario.seed(seed).start();
        wait(&sim, 12.0);
        when(&sim, &Happened::Step(text("wave"))).unwrap()
    };
    let times: Vec<_> = (0..20).map(comes_at).collect();
    assert!(times.iter().all(|it| (5.0..=9.1).contains(it)), "{times:?}");
    assert!(times.iter().any(|it| *it < 6.5), "{times:?}");
    assert!(times.iter().any(|it| *it > 7.5), "{times:?}");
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

fn joining(who: &[&str], most: usize) -> Joining {
    Joining {
        who: who.iter().map(|it| text(it)).collect(),
        most,
        asks: (DialogId(132), text("Shall I come with you?")),
        says: text("You cannot change your mind."),
        accepts: (DialogId(133), text("Accept")),
        declines: (DialogId(134), text("Decline")),
    }
}

/// Goes to somebody and gives these answers.
fn talk(sim: &Sim, name: &str, answers: &[u32]) {
    let id = called(sim, name)[0].id;
    session(sim).send(Command::TalkTo(id)).unwrap();
    wait(sim, 3.0);
    for answer in answers {
        let answer = Command::Dialog(DialogId(*answer));
        // The window can be closed already
        let _ = session(sim).send(answer);
        wait(sim, 0.5);
    }
}

/// https://wiki.guildwars.com/wiki/Raisu_Palace: "you must choose two allies from among these heroes to accompany the party"
#[test]
fn two_allies_come_along_if_they_are_asked_and_the_others_stay() {
    let ally = |name: &str, x: f32| {
        let is = Summoned::new(fighter(0), 480, range::exact::TOUCH);
        MapAlly::new(is, at(x)).named(name).stays()
    };
    let names = ["Argo", "Nika", "Cynn"];
    let chosen = Step::new("chosen").needs(If::Joined(2)).does(Do::Open(7));
    let mission = Mission::new().joining(joining(&names, 2)).step(chosen);
    let map = names
        .iter()
        .zip([200.0, 300.0, 400.0])
        .fold(field(mission), |map, (name, x)| map.ally(ally(name, x)));
    let sim = start(map);
    let step = Happened::Step(text("chosen"));

    // An answer that was not offered yet, and one who is told no
    talk(&sim, "Argo", &[133]);
    talk(&sim, "Nika", &[132, 134]);
    assert!(when(&sim, &step).is_none());

    talk(&sim, "Nika", &[132, 133]);
    // The same one twice is still one
    talk(&sim, "Nika", &[132, 133]);
    assert!(when(&sim, &step).is_none());
    talk(&sim, "Cynn", &[132, 133]);
    assert!(when(&sim, &step).is_some());
    // Too late
    talk(&sim, "Argo", &[132, 133]);

    walk(&sim, 3_000.0, 14.0);
    let place = |name: &str| called(&sim, name)[0].position.x;
    assert!(place("Nika") > 2_500.0, "{}", place("Nika"));
    assert!(place("Cynn") > 2_500.0, "{}", place("Cynn"));
    assert_eq!(place("Argo"), 200.0);
}

/// https://wiki.guildwars.com/wiki/Raisu_Palace: allies who were chosen cannot be resurrected, and have to be alive for their part
#[test]
fn nobody_can_revive_an_ally_who_came_along() {
    let revives = Does::Revive {
        health: Some(50),
        energy: 0,
    };
    let revives = SimSkill::new(1, Effect::Nothing)
        .range(1_000.0)
        .energy(0)
        .does(
            SkillKind::Spell,
            Aim::DeadAlly,
            [Deed::new(revives, To::Target)],
        );
    let ally = |name: &str, x: f32| {
        let is = Summoned::new(fighter(0), 480, range::exact::TOUCH);
        MapAlly::new(is, at(x)).named(name).stays()
    };
    let with = |name: &str| {
        Step::new(name)
            .needs(If::Passed(ms(10_000)))
            .needs(If::IsWith(text(name)))
    };
    let mission = Mission::new()
        .joining(joining(&["Argo", "Nika"], 1))
        .step(with("Argo"))
        .step(with("Nika"));
    let map = field(mission).ally(ally("Argo", 200.0));
    let map = map.ally(ally("Nika", 300.0));
    let hero = Character::new().fighter(fighter(0)).skill(revives);
    let sim = Scenario::new(map)
        .player(Character::new().health(5_000).fighter(fighter(0)))
        .hero(HeroId(1), hero)
        .start();
    let happened = |name: &str| when(&sim, &Happened::Step(text(name))).is_some();

    talk(&sim, "Argo", &[132, 133]);
    kill_all(&sim, "Argo");
    kill_all(&sim, "Nika");
    wait(&sim, 30.0);
    assert_eq!(living(&sim, "Argo") + living(&sim, "Nika"), 0);
    assert!(!happened("Argo") && !happened("Nika"));
}

/// In a recording of Raisu Palace, 11 minions and 10 spirits stood where they were when a cutscene brought the party to a gate, and the
/// minions ran after it. In one of Unwaking Waters all of them were gone.
#[test]
fn minions_come_after_a_party_that_was_brought_ahead_or_are_gone() {
    let minions = |keeps_minions| {
        let brings = Step::new("brings")
            .needs(If::Passed(ms(5_000)))
            .does(Do::Bring {
                to: at(3_000.0),
                plane: 0,
                keeps_minions,
            });
        let minion = Minion::new(fighter(0), 400, range::exact::TOUCH);
        let raises = SimSkill::new(1, Effect::Nothing).energy(0).does(
            SkillKind::Other,
            Aim::Own,
            [Deed::new(Does::Spawn(minion), To::Own)],
        );
        let sim = Scenario::new(field(Mission::new().step(brings)))
            .player(Character::new().health(5_000).skill(raises))
            .start();
        let slot = SkillSlot::new(1).unwrap();
        let target = None;
        session(&sim)
            .send(Command::UseSkill { slot, target })
            .unwrap();
        let places = || -> Vec<f32> {
            let all = sim.world(|world| world.fighting()).into_iter();
            let minions = all.filter(|(who, ..)| *who == Who::Minion);
            minions.map(|(_, _, agent, _)| agent.position.x).collect()
        };
        wait(&sim, 5.5);
        let first = places();
        wait(&sim, 15.0);
        (first, places())
    };
    let (first, later) = minions(true);
    assert!(first.len() == 1 && first[0] < 1_000.0, "{first:?}");
    assert!(later.len() == 1 && later[0] > 2_500.0, "{later:?}");
    assert_eq!(minions(false), (vec![], vec![]));
}

/// The portals of Raisu Palace, in a recording of 2026-12-31: three come out of each every 20 s, whoever is still alive
#[test]
fn foes_come_out_of_a_portal_again_and_again_and_run_to_the_party() {
    let way = vec![at(6_000.0), at(4_000.0)];
    let come = Step::new("come").does(Do::ComeAgain {
        team: text("portal"),
        every: ms(20_000),
        way,
        speed: 383.0,
    });
    let end = Step::new("closed")
        .needs(If::Passed(ms(50_000)))
        .does(Do::EndRefill(text("portal")));
    let mission = Mission::new()
        .step(come)
        .step(end)
        .foe("portal", foe(8_000.0))
        .foe("portal", foe(8_050.0));
    let sim = start(field(mission));
    wait(&sim, 5.0);
    assert_eq!(living(&sim, "portal"), 2);
    let first = called(&sim, "portal")[0].position.x;
    // 5 s with 383 a second
    assert!((5_900.0..6_500.0).contains(&first), "{first}");
    wait(&sim, 20.0);
    assert_eq!(living(&sim, "portal"), 4);
    wait(&sim, 20.0);
    assert_eq!(living(&sim, "portal"), 6);
    wait(&sim, 40.0);
    assert_eq!(living(&sim, "portal"), 6);
    let nearest = called(&sim, "portal")[0].position.x;
    assert!((3_800.0..4_200.0).contains(&nearest), "{nearest}");
}

/// https://wiki.guildwars.com/wiki/Raisu_Palace: Panaku turns the acid traps off
#[test]
fn a_mission_can_end_what_the_ground_does() {
    let acid = SkillId(1105);
    let loses = Deed::new(Does::LoseHealth(15), To::Holder);
    let stay = Stay::new(ms(2_000)).on(When::EachSecond, loses);
    let trap = GroundEffect::new(acid, GroundFor::All)
        .leaves(stay)
        .ends_outside()
        .circle(at(0.0), 500.0);
    let ends = Step::new("off")
        .needs(If::Passed(ms(5_000)))
        .does(Do::EndGround(acid));
    let sim = start(field(Mission::new().step(ends)).ground_effect(trap));
    let health = || sim.world(|world| world.player().unwrap().health);
    wait(&sim, 5.5);
    let after = health();
    assert!(after < 1.0);
    wait(&sim, 5.0);
    assert!(health() >= after);
}

/// https://wiki.guildwars.com/wiki/Raisu_Palace: Nika kills the lieutenants before the party is there
#[test]
fn a_whole_group_can_be_killed_and_counts_as_dead() {
    let kills = Step::new("Nika")
        .needs(If::Passed(ms(1_000)))
        .does(Do::Kill(text("lieutenants")));
    let wins = Step::new("won")
        .needs(If::Dead(text("Brrne")))
        .does(Do::Win)
        .does(Do::Cinematic(ms(20_000)));
    let sim = start(
        field(Mission::new().step(kills).step(wins))
            .foe(foe(3_000.0).named("Brrne").of_team("lieutenants"))
            .foe(foe(3_100.0).of_team("lieutenants"))
            .foe(foe(3_200.0).named("Kai")),
    );
    wait(&sim, 3.0);
    assert_eq!(living(&sim, "lieutenants"), 0);
    assert_eq!(living(&sim, "Kai"), 1);
    assert!(when(&sim, &Happened::Won).is_some());
}

#[test]
fn whoever_draws_the_map_sees_people_the_dead_and_which_gates_are_closed() {
    let ground = Ground::drawn(&["##############"]).door(1).door(2);
    let opens = Step::new("opens")
        .needs(If::Passed(ms(2_000)))
        .does(Do::Open(2));
    let map = Map::explorable(HERE, Position::new(100.0, 100.0))
        .ground(ground)
        .mission(Mission::new().step(opens))
        .npc(Npc::at(300.0, 100.0).name("Headmaster Vhang"))
        .ally(togo(500.0))
        .foe(foe(2_500.0).named("Shiro"));
    let sim = start(map);
    wait(&sim, 0.5);
    kill_all(&sim, "Shiro");
    wait(&sim, 0.5);
    let figures = sim.world(|world| world.figures());
    let of = |name: &str| {
        let mut all = figures.iter();
        let it = all.find(|it| it.name.as_deref() == Some(name)).unwrap();
        (it.side, it.agent.is_dead())
    };
    assert_eq!(of("Headmaster Vhang"), (None, false));
    assert_eq!(of("Togo"), (Some(Who::Summoned), false));
    assert_eq!(of("Shiro"), (Some(Who::Foe), true));
    assert_eq!(figures.len(), 4);
    assert_eq!(sim.world(|world| world.closed_doors()), [1, 2]);
    wait(&sim, 2.0);
    assert_eq!(sim.world(|world| world.closed_doors()), [1]);
}

/// https://wiki.guildwars.com/wiki/Nahpui_Quarter: three minutes after their death. https://wiki.guildwars.com/wiki/Celestial_Essence:
/// "upon returning to their original locations"
#[test]
fn an_essence_stands_at_its_place_again_when_the_party_is_back_there() {
    let essence = foe(3_000.0).returns(ms(180_000), 1_000.0);
    let come = Step::new("come").does(Do::Come(text("essences")));
    let mission = Mission::new().step(come).foe("essences", essence);
    let sim = start(field(mission));
    wait(&sim, 1.0);
    kill_all(&sim, "essences");
    walk(&sim, 2_500.0, 20.0);
    // The party waits there, but it is too early
    wait(&sim, 155.0);
    assert_eq!(living(&sim, "essences"), 0);
    walk(&sim, 0.0, 30.0);
    assert_eq!(living(&sim, "essences"), 0);
    walk(&sim, 2_500.0, 20.0);
    let back = called(&sim, "essences").into_iter();
    let back: Vec<_> = back.filter(|it| it.health > 0.0).collect();
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].position, at(3_000.0));
    // And so after each death
    kill_all(&sim, "essences");
    wait(&sim, 175.0);
    assert_eq!(living(&sim, "essences"), 0);
    wait(&sim, 10.0);
    assert_eq!(living(&sim, "essences"), 1);
}

/// https://wiki.guildwars.com/wiki/Nahpui_Quarter: those that came again give neither
#[test]
fn a_foe_that_came_again_gives_no_experience_and_no_items() {
    let gold = Stuff::new(ModelId(2_511)).stack(10);
    let essence = foe(300.0).drops(gold).returns(ms(20_000), 1_000.0);
    let come = Step::new("come").does(Do::Come(text("essences")));
    let sim = start(field(Mission::new().step(come).foe("essences", essence)));
    let given = || {
        let agents = sim.agents().unwrap();
        let items = agents.iter().filter(|it| it.kind == AgentKind::Item);
        (items.count(), sim.experience().unwrap())
    };
    wait(&sim, 1.0);
    kill_all(&sim, "essences");
    wait(&sim, 5.0);
    let first = given();
    assert_eq!(first, (1, 100));
    wait(&sim, 30.0);
    assert_eq!(living(&sim, "essences"), 1);
    kill_all(&sim, "essences");
    wait(&sim, 5.0);
    assert_eq!(living(&sim, "essences"), 0);
    assert_eq!(given(), first);
}

const URN: &str = "the urn";

fn urn_at(x: f32) -> (Position, Stuff) {
    (at(x), Stuff::new(ModelId(6104)).urn().named(URN))
}

fn pick_up(sim: &Sim) {
    let agents = sim.agents().unwrap();
    let urn = agents.iter().find(|it| it.kind == AgentKind::Item).unwrap();
    session(sim).send(Command::PickUp(urn.id)).unwrap();
    wait(sim, 3.0);
}

fn holds(sim: &Sim) -> bool {
    sim.world(|world| world.player().unwrap().weapon_type == 0)
}

fn has(sim: &Sim, skill: u32) -> bool {
    let effects = sim.effects(Member::Player).unwrap();
    effects.iter().any(|it| it.skill == SkillId(skill))
}

/// https://wiki.guildwars.com/wiki/Arborstone: "the five groups of Wardens must first be defeated", and
/// https://wiki.guildwars.com/wiki/Danika: "Danika will not follow you unless you are carrying the Urn"
#[test]
fn an_ally_follows_whoever_carries_the_urn_and_nobody_has_it_too_early() {
    let (place, urn) = urn_at(100.0);
    let (thing, who) = (text(URN), text("Togo"));
    let mission = Mission::new()
        .thing(place, 0, urn)
        .step(
            Step::new("free")
                .needs(If::Dead(text("Wardens")))
                .does(Do::Free(thing.clone())),
        )
        .step(
            Step::new("taken")
                .needs(If::Taken(thing.clone()))
                .does(Do::GoAlongWith { who, thing }),
        );
    let sim = start(
        field(mission)
            .foe(foe(9_000.0).of_team("Wardens"))
            .ally(togo(300.0)),
    );
    let is_at = |x: f32| {
        let togo = called(&sim, "Togo")[0].position;
        assert!(togo.distance_to(at(x)) <= 300.0, "{togo:?}");
    };
    pick_up(&sim);
    assert!(!holds(&sim));
    kill_all(&sim, "Wardens");
    wait(&sim, 1.0);
    walk(&sim, 2_000.0, 8.0);
    is_at(300.0);
    walk(&sim, 100.0, 8.0);
    pick_up(&sim);
    assert!(holds(&sim));
    assert!(when(&sim, &Happened::Step(text("taken"))).is_some());
    walk(&sim, 2_000.0, 10.0);
    is_at(2_000.0);
    session(&sim).send(Command::DropBundle).unwrap();
    wait(&sim, 1.0);
    walk(&sim, 4_000.0, 10.0);
    is_at(2_000.0);
    // Another one lies where it was put down
    walk(&sim, 2_000.0, 10.0);
    pick_up(&sim);
    walk(&sim, 4_000.0, 10.0);
    is_at(4_000.0);
}

/// https://wiki.guildwars.com/wiki/Shield_of_Saint_Viktor: 160 points at the second level, and heroes have no part of it. So the player
/// and the ally beside it have 80 each. A recording shows a new level after each 100 points of damage.
#[test]
fn damage_makes_the_shield_of_the_urn_stronger() {
    let hurt = Deed::new(Does::Damage(100, None), To::Own);
    let hurts = SimSkill::new(1, Effect::Nothing)
        .activation(ms(250))
        .recharge(ms(0))
        .energy(0)
        .does(SkillKind::Other, Aim::Own, [hurt]);
    let (place, urn) = urn_at(100.0);
    let player = Character::new()
        .health(1_000)
        .fighter(fighter(0))
        .skill(hurts);
    let map = Map::explorable(HERE, at(0.0)).mission(Mission::new().leads_to(AFTER));
    let map = map.item(place, urn).ally(togo(200.0));
    let hero = Character::new().health(1_000).fighter(fighter(0));
    let sim = Scenario::new(map)
        .player(player)
        .hero(HeroId(1), hero)
        .start();
    let hurt = || {
        let slot = SkillSlot::new(1).unwrap();
        session(&sim)
            .send(Command::UseSkill { slot, target: None })
            .unwrap();
        wait(&sim, 1.0);
    };
    let health = || {
        sim.world(|world| world.player().unwrap().health * 1_000.0)
            .round()
    };
    pick_up(&sim);
    assert!(has(&sim, 1107));
    hurt();
    assert_eq!(health(), 900.0);
    assert!(has(&sim, 1108) && !has(&sim, 1107));
    session(&sim).send(Command::DropBundle).unwrap();
    wait(&sim, 0.5);
    assert!(!has(&sim, 1108));
    hurt();
    assert_eq!(health(), 880.0);
    // The new one begins at the first level
    pick_up(&sim);
    assert!(has(&sim, 1107));
}

fn spear_at(x: f32) -> (Position, Stuff) {
    (at(x), Stuff::new(ModelId(6102)).spear())
}

fn points(sim: &Sim, name: &str) -> f32 {
    (called(sim, name)[0].health * 1_000.0).round()
}

fn kill_new(sim: &Sim, count: usize, x: f32) {
    for _ in 0..count {
        sim.world(|world| world.add_foe(foe(x).named("new")));
    }
    kill_all(sim, "new");
    wait(sim, 0.5);
}

fn drop_it(sim: &Sim) {
    session(sim).send(Command::DropBundle).unwrap();
}

/// https://wiki.guildwars.com/wiki/Spear_of_Archemorus_(skill): 25 points at the second level, and 300 at the sixth, for foes nearby. In a
/// recording of Boreas Seabed two deaths made a level, those 873 away did count, and those 1,028 away did not. The effect of the fifth
/// level stayed although many more died
#[test]
fn two_deaths_near_the_spear_make_it_stronger_until_it_is_put_down() {
    let (place, spear) = spear_at(100.0);
    let map = Map::explorable(HERE, at(0.0))
        .item(place, spear)
        .foe(foe(300.0).health(1_000).named("hurt"))
        .foe(foe(500.0).health(1_000).named("safe"));
    let sim = start(map);
    // On the ground too
    kill_new(&sim, 1, 900.0);
    pick_up(&sim);
    assert!(holds(&sim) && has(&sim, 966));
    kill_new(&sim, 3, 1_140.0);
    assert!(has(&sim, 966));
    kill_new(&sim, 1, 960.0);
    assert!(has(&sim, 967) && !has(&sim, 966));
    drop_it(&sim);
    wait(&sim, 0.5);
    assert!(!has(&sim, 967));
    assert_eq!(points(&sim, "hurt"), 1_000.0);
    wait(&sim, 1.0);
    assert_eq!(points(&sim, "hurt"), 975.0);
    assert_eq!(points(&sim, "safe"), 1_000.0);
    // The new one begins at the first level
    pick_up(&sim);
    assert!(has(&sim, 966));
    kill_new(&sim, 8, 400.0);
    assert!(has(&sim, 970));
    kill_new(&sim, 2, 400.0);
    assert!(has(&sim, 970));
    drop_it(&sim);
    wait(&sim, 1.5);
    assert_eq!(points(&sim, "hurt"), 675.0);
}

/// https://wiki.guildwars.com/wiki/Zhu_Hanuku: from 450 points at the first level to 1,900 at the fifth
#[test]
fn the_spear_hurts_zhu_hanuku_far_more_than_others() {
    let (place, spear) = spear_at(100.0);
    let zhu = foe(200.0).health(6_720).model(ModelId(3148));
    let map = Map::explorable(HERE, at(0.0))
        .item(place, spear)
        .foe(zhu.named("Zhu Hanuku"))
        .foe(foe(200.0).health(1_000).named("other"));
    let sim = start(map);
    let left = || (called(&sim, "Zhu Hanuku")[0].health * 6_720.0).round();
    pick_up(&sim);
    drop_it(&sim);
    wait(&sim, 1.5);
    assert_eq!(left(), 6_270.0);
    assert_eq!(points(&sim, "other"), 990.0);
    pick_up(&sim);
    kill_new(&sim, 8, 400.0);
    drop_it(&sim);
    wait(&sim, 1.5);
    assert_eq!(left(), 4_370.0);
}

/// https://wiki.guildwars.com/wiki/Archemorus%27_Strike: 300 points and a knock down for the party, once enough have died near the spear
/// before the party has it, and again and again if it lingers there without taking it
#[test]
fn a_spear_that_nobody_has_taken_yet_strikes_the_party() {
    let (place, spear) = spear_at(100.0);
    let free = Step::new("free")
        .needs(If::Passed(ms(20_000)))
        .does(Do::Free(text("the spear")));
    let mission = Mission::new()
        .thing(place, 0, spear.named("the spear").strikes_party())
        .step(free);
    let sim = start(field(mission).foe(foe(200.0).health(1_000).named("safe")));
    let me = session(&sim).player().unwrap().id;
    let struck = || {
        let log = sim.log().into_iter();
        let hurt = log.filter(
            |it| matches!(it.what, Happened::Hurt { target, points: 300.0, .. } if target == me),
        );
        hurt.count()
    };
    kill_new(&sim, 9, 500.0);
    assert_eq!(struck(), 0);
    kill_new(&sim, 1, 500.0);
    assert_eq!(struck(), 1);
    assert!(session(&sim).player().unwrap().is_knocked_down());
    assert_eq!(points(&sim, "safe"), 1_000.0);
    // Free after 20 s
    wait(&sim, 28.0);
    assert_eq!(struck(), 1);
    wait(&sim, 30.0);
    assert_eq!(struck(), 2);
    // Whoever has had it is safe
    pick_up(&sim);
    drop_it(&sim);
    wait(&sim, 60.0);
    assert_eq!(struck(), 2);
}

/// The same page: the sixth level has 300 points and knocks down.
/// https://guildwiki.gamepedia.com/Spear_of_Archemorus_(effect): "it discharges by itself when enemies enter its range"
#[test]
fn a_full_spear_on_the_ground_strikes_the_next_foe_by_itself() {
    let comes = |name: &str, after| {
        Step::new(name)
            .needs(If::Passed(ms(after)))
            .does(Do::Come(text(name)))
    };
    let mission = Mission::new()
        .step(comes("first", 10_000))
        .step(comes("second", 15_000))
        .foe("first", foe(250.0).health(1_000))
        .foe("second", foe(260.0).health(1_000));
    let (place, spear) = spear_at(100.0);
    let sim = start(field(mission).item(place, spear));
    wait(&sim, 1.0);
    kill_new(&sim, 10, 150.0);
    wait(&sim, 10.0);
    assert_eq!(points(&sim, "first"), 700.0);
    assert!(called(&sim, "first")[0].is_knocked_down());
    wait(&sim, 7.0);
    assert_eq!(points(&sim, "first"), 700.0);
    assert_eq!(points(&sim, "second"), 1_000.0);
}

/// https://wiki.guildwars.com/wiki/Arborstone: "If I'm interrupted, the spell won't work"
#[test]
fn an_ally_opens_a_door_again_and_begins_anew_if_it_is_interrupted() {
    let who = || text("Togo");
    const BLOOD: SkillId = SkillId(1175);
    let opens = SimSkill::real(BLOOD, 0, Effect::Nothing).unwrap();
    let uses = |name: &str, after| {
        Step::new(name).needs(If::Passed(ms(after))).does(Do::Use {
            who: who(),
            skill: BLOOD,
        })
    };
    let opened = |name: &str, begun: &str| {
        Step::new(name)
            .needs(If::Happened(text(begun)))
            .needs(If::HasUsed(who(), BLOOD))
    };
    let mission = Mission::new()
        .step(uses("the first", 5_000))
        .step(opened("the first is open", "the first"))
        .step(uses("the second", 30_000))
        .step(opened("the second is open", "the second"));
    // From 33 to 36 s it stops everybody who uses a skill there
    let stops = Deed::new(Does::Interrupt { only_spells: false }, To::Holder);
    let rubble = SkillId(1103);
    let falls = GroundEffect::new(rubble, GroundFor::All)
        .leaves(Stay::new(ms(1_500)).on(When::EachSecond, stops))
        .ends_outside()
        .circle(at(0.0), 1_000.0);
    let mission = mission
        .step(
            Step::new("it falls")
                .needs(If::Passed(ms(33_000)))
                .does(Do::BeginGround(rubble)),
        )
        .step(
            Step::new("it ends")
                .needs(If::Passed(ms(36_000)))
                .does(Do::EndGround(rubble)),
        );
    let map = field(mission).ally(togo(300.0).has_for_steps(opens));
    let sim = start(map.ground_effect(falls));
    let step = |name: &str| when(&sim, &Happened::Step(text(name)));
    // Nothing tells it to before
    wait(&sim, 4.0);
    assert_eq!(called(&sim, "Togo")[0].skill, None);
    wait(&sim, 12.0);
    let took = step("the first is open").unwrap() - step("the first").unwrap();
    assert!((10.0..=10.2).contains(&took), "{took}");
    wait(&sim, 28.0);
    assert_eq!(step("the second is open"), None);
    wait(&sim, 5.0);
    assert!(step("the second is open").is_some());
}

/// In a recording of Arborstone statues woke up where the party had passed before without meeting any
#[test]
fn a_team_that_comes_can_hide_until_the_party_is_near() {
    let comes = Step::new("they come")
        .needs(If::Passed(ms(5_000)))
        .does(Do::Come(text("statues")));
    let mission = Mission::new()
        .step(comes)
        .foe("statues", foe(2_500.0).hides());
    let sim = start(field(mission));
    wait(&sim, 10.0);
    assert!(called(&sim, "statues").is_empty());
    walk(&sim, 1_700.0, 12.0);
    assert_eq!(living(&sim, "statues"), 1);
}

/// https://wiki.guildwars.com/wiki/Cathedral_Collapse: it only begins once the urn is picked up
#[test]
fn a_mission_can_begin_what_the_ground_does() {
    let rubble = SkillId(1103);
    let loses = Deed::new(Does::LoseHealth(15), To::Holder);
    let stay = Stay::new(ms(2_000)).on(When::EachSecond, loses);
    let falls = GroundEffect::new(rubble, GroundFor::All)
        .leaves(stay)
        .circle(at(0.0), 500.0);
    let begins = Step::new("on")
        .needs(If::Passed(ms(5_000)))
        .does(Do::BeginGround(rubble));
    let sim = start(field(Mission::new().step(begins)).ground_effect(falls));
    let health = || sim.world(|world| world.player().unwrap().health);
    wait(&sim, 4.5);
    assert_eq!(health(), 1.0);
    wait(&sim, 4.0);
    assert!(health() < 1.0);
}

/// https://wiki.guildwars.com/wiki/Eternal_Grove: a Juggernaut revives at its tree as long as a Tree Singer of that tree lives
#[test]
fn a_juggernaut_lives_again_at_its_tree_while_one_of_its_singers_does() {
    let klaus = togo(500.0)
        .named("Klaus")
        .goes_along()
        .returns(ms(5_000), Some("singer"));
    let map = field(Mission::new())
        .ally(klaus)
        .ally(togo(3_000.0).named("singer").stays())
        .ally(togo(3_100.0).named("singer").stays());
    let sim = start(map);
    // It goes along, so it does not die at its place
    walk(&sim, 2_500.0, 15.0);
    let before = called(&sim, "Klaus")[0].clone();
    assert!(before.position.x > 1_000.0);
    kill_one(&sim, "singer");
    kill_all(&sim, "Klaus");
    wait(&sim, 5.0);
    assert_eq!(living(&sim, "Klaus"), 0);
    wait(&sim, 0.6);
    let [back]: [Agent; 1] = called(&sim, "Klaus").try_into().unwrap();
    assert!(back.health > 0.99 && back.position.x < 1_000.0, "{back:?}");
    // And goes along again
    wait(&sim, 15.0);
    assert!(called(&sim, "Klaus")[0].position.x > 1_000.0);

    kill_all(&sim, "singer");
    wait(&sim, 1.0);
    kill_all(&sim, "Klaus");
    wait(&sim, 20.0);
    assert_eq!(living(&sim, "Klaus"), 0);
}

/// https://wiki.guildwars.com/wiki/Eternal_Grove: "talking to them" lets a Juggernaut follow, and again lets it defend the spot where it is
#[test]
fn a_juggernaut_follows_and_stays_when_the_player_talks_to_it() {
    let klaus = togo(500.0).named("Klaus").stays().minds_player();
    let sim = start(field(Mission::new()).ally(klaus));
    let place = |sim: &Sim| called(sim, "Klaus")[0].position.x;
    walk(&sim, 3_000.0, 15.0);
    assert_eq!(place(&sim), 500.0);

    walk(&sim, 400.0, 15.0);
    talk(&sim, "Klaus", &[]);
    walk(&sim, 3_000.0, 20.0);
    let there = place(&sim);
    assert!(there > 1_500.0, "{there}");

    talk(&sim, "Klaus", &[]);
    wait(&sim, 5.0);
    let there = place(&sim);
    walk(&sim, 0.0, 20.0);
    assert!((place(&sim) - there).abs() < 300.0);
}

/// https://wiki.guildwars.com/wiki/Eternal_Grove: the reward goes by how many Tree Singers live
#[test]
fn a_mission_says_how_many_of_its_singers_live() {
    let mission = Mission::new().counts([text("north"), text("south")]);
    let map = field(mission)
        .ally(togo(500.0).named("north").stays())
        .ally(togo(600.0).named("south").stays())
        .ally(togo(700.0).named("south").stays())
        .ally(togo(800.0).named("Danika").stays());
    let sim = start(map);
    wait(&sim, 1.0);
    kill_all(&sim, "Danika");
    wait(&sim, 1.0);
    kill_all(&sim, "south");
    wait(&sim, 1.0);
    let said = sim.log().into_iter().filter_map(|it| match it.what {
        Happened::StillAlive(count) => Some(count),
        _ => None,
    });
    let said: Vec<_> = said.collect();
    assert_eq!((said.first(), said.last()), (Some(&3), Some(&1)));
}

/// https://wiki.guildwars.com/wiki/Eternal_Grove: the last Luxons on the hills are allies once the Afflicted come
#[test]
fn foes_can_become_allies_and_keep_their_health() {
    let luxon = |x| {
        let foe = Foe::at(x, 0.0).fighter(fighter(30)).health(400);
        foe.notices(0.0).named("Luxon")
    };
    let mission = Mission::new().step(
        Step::new("peace")
            .needs(If::Passed(ms(2_000)))
            .does(Do::Befriend(text("Luxon"))),
    );
    let map = field(mission)
        .foe(luxon(600.0))
        .foe(luxon(700.0))
        .foe(foe(900.0).named("Afflicted"));
    let sim = start(map);
    wait(&sim, 1.0);
    let hurt = called(&sim, "Luxon")[0].id;
    sim.world(|world| world.set_health(hurt, 0.5));
    let other = called(&sim, "Luxon")[1].id;
    sim.world(|world| world.kill(other));
    assert!(called(&sim, "Luxon")[0].is_enemy());
    wait(&sim, 2.0);
    let those = called(&sim, "Luxon").into_iter();
    let left: Vec<_> = those.filter(|it| it.health > 0.0).collect();
    let [friend]: [Agent; 1] = left.try_into().unwrap();
    assert!(!friend.is_enemy());
    assert!((0.45..0.6).contains(&friend.health), "{}", friend.health);
    // The other one fights it now
    wait(&sim, 20.0);
    assert_eq!(living(&sim, "Afflicted"), 0);
}

/// https://wiki.guildwars.com/wiki/Eternal_Grove: Siege Turtles go to small hills and shoot from there. In a recording they also shot on
/// their way, and went on then. They never came to those they shot at
#[test]
fn a_siege_turtle_shoots_from_its_way_and_never_leaves_it() {
    let shot = Deed::new(Does::Damage(10, None), To::Target);
    let shot = SimSkill::new(1, Effect::Nothing).does(SkillKind::Other, Aim::Foe, [shot]);
    let shot = shot
        .range(3_000.0)
        .activation(ms(1_000))
        .recharge(ms(4_000));
    let turtle = Foe::at(6_000.0, 0.0)
        .fighter(fighter(5).energy(50))
        .health(700)
        .reach(range::exact::TOUCH)
        .notices(3_000.0)
        .skill(shot)
        .moves(Moves::OnlyItsWay)
        .named("turtle");
    let walks = Step::new("walks").does(Do::Walk {
        who: text("turtle"),
        way: vec![Position::new(2_000.0, 0.0), Position::new(2_000.0, 600.0)],
        speed: 200.0,
        wanders: false,
    });
    let sim = start(field(Mission::new().step(walks)).foe(turtle));
    let place = || called(&sim, "turtle")[0].position;
    let uses = || {
        let log = sim.log().into_iter();
        log.filter(|it| matches!(&it.what, Happened::SkillUsed { skill, .. } if skill.0 == 1))
            .count()
    };
    // It has the player in reach from 3,000 on, after 15 s
    // Nobody notices a player who has not walked yet
    walk(&sim, -50.0, 20.0);
    assert!(uses() > 0);
    assert!(place().x > 2_100.0, "{:?}", place());
    wait(&sim, 30.0);
    let end = Position::new(2_000.0, 600.0);
    assert!(place().distance_to(end) < 100.0, "{:?}", place());
    let before = uses();
    wait(&sim, 20.0);
    assert!(uses() >= before + 3);
    assert!(place().distance_to(end) < 100.0, "{:?}", place());
}

/// In a recording of Gyala Hatchery everybody of the caravan stood behind the gate after the cutscene, each at an own place, and stayed there
#[test]
fn a_cutscene_puts_an_ally_on_its_way_somewhere_else_for_good() {
    let sent = Step::new("sent").does(Do::Walk {
        who: text("Togo"),
        way: vec![at(5_000.0)],
        speed: 288.0,
        wanders: false,
    });
    let put = Step::new("put").needs(If::Passed(ms(3_000))).does(Do::Put {
        who: text("Togo"),
        at: at(-1_000.0),
        plane: 0,
    });
    let mission = Mission::new().step(sent).step(put);
    let sim = start(field(mission).ally(togo(500.0)));
    wait(&sim, 2.5);
    assert!(called(&sim, "Togo")[0].position.x > 700.0);
    wait(&sim, 1.0);
    assert_eq!(called(&sim, "Togo")[0].position, at(-1_000.0));
    wait(&sim, 5.0);
    assert_eq!(called(&sim, "Togo")[0].position, at(-1_000.0));
}

/// https://wiki.guildwars.com/wiki/Petras: "I've only got three of them, so be sure to reuse the ones you take"
#[test]
fn an_ally_hands_over_as_many_bundles_as_it_has() {
    let bundle = Stuff::new(ModelId(1)).named("canister");
    let mission = Mission::new().gives("Togo", bundle, 2);
    let sim = start(field(mission).ally(togo(200.0).stays()));
    talk(&sim, "Togo", &[]);
    assert!(holds(&sim));
    // Not a second one into full hands
    talk(&sim, "Togo", &[]);
    drop_it(&sim);
    wait(&sim, 0.5);
    talk(&sim, "Togo", &[]);
    assert!(holds(&sim));
    drop_it(&sim);
    wait(&sim, 0.5);
    talk(&sim, "Togo", &[]);
    assert!(!holds(&sim));
    // But the ones on the ground can be used again
    pick_up(&sim);
    assert!(holds(&sim));
}

/// https://wiki.guildwars.com/wiki/Smoke_Canister: Siege Turtles shoot at the place where one lies, only foes are hurt, and it can be used
/// again. The numbers are those of https://wiki.guildwars.com/wiki/Siege_Turtle_Attack_(Gyala_Hatchery)
#[test]
fn a_siege_turtle_shoots_only_at_the_canister_and_again_where_it_lies_next() {
    let around = To::FoesAround {
        range: 300.0,
        with_target: true,
        most: None,
    };
    let blast = Deed::new(Does::Damage(250, None), around);
    let attack = SimSkill::new(1, Effect::Nothing).does(SkillKind::Other, Aim::Foe, [blast]);
    let attack = attack
        .range(2_900.0)
        .activation(ms(3_000))
        .recharge(ms(15_000))
        .at_smoke();
    let turtle = Summoned::new(fighter(0).energy(50), 980, range::exact::TOUCH);
    let turtle = MapAlly::new(turtle, at(2_500.0)).named("turtle").stays();
    let canister = Stuff::new(ModelId(1)).smoke_canister().named("canister");
    let mission = Mission::new().gives("Togo", canister, 1);
    let map = field(mission)
        .ally(togo(200.0).stays())
        .ally(turtle.shoots_at_smoke(attack))
        .foe(foe(150.0).health(1_000).named("here"))
        .foe(foe(1_500.0).health(1_000).named("there"));
    let sim = start(map);
    // Nothing happens without a canister, also while the player only carries it
    wait(&sim, 20.0);
    talk(&sim, "Togo", &[]);
    assert!(holds(&sim));
    wait(&sim, 20.0);
    assert_eq!(points(&sim, "here"), 1_000.0);
    drop_it(&sim);
    // 3 s, and 2 s for the way
    wait(&sim, 4.0);
    assert_eq!(points(&sim, "here"), 1_000.0);
    wait(&sim, 2.0);
    assert_eq!(points(&sim, "here"), 750.0);
    let health = |name: &str| called(&sim, name)[0].health;
    assert!(health("Togo") > 0.99 && sim.world(|world| world.player()).unwrap().health > 0.99);
    assert_eq!(points(&sim, "there"), 1_000.0);

    pick_up(&sim);
    walk(&sim, 1_400.0, 6.0);
    drop_it(&sim);
    wait(&sim, 20.0);
    assert_eq!(points(&sim, "here"), 750.0);
    assert!(points(&sim, "there") < 1_000.0);
}
