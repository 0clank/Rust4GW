//! Playing a mission by its goals.

// The rule against `unwrap` is for bots, and its exception does not reach the helpers of a test file
#![allow(clippy::unwrap_used)]

mod common;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::*;
use gw_core::*;
use gw_engine::tactics::{RuleBook, SkillRule};
use gw_engine::*;
use gw_sim::fight::{Aim, DamageKind, Deed, Does, Fighter, SkillKind, To};
use gw_sim::mission::{Do, If, Mission, Step};
use gw_sim::*;

const BOSS: ModelId = ModelId(77);
const SEVER_ARTERY: u32 = 382;
/// A mission that is lost leads back to the outpost, and one that is won to another map.
const WON: MapId = ELSEWHERE;

/// Two rooms, joined by a door on a plane of its own.
fn ground() -> Ground {
    let line = |door: char| format!("{}{door}{}", "#".repeat(20), "#".repeat(20));
    let lines = [line('.'), line('.'), line('.'), line('.')];
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let gap = format!("{}#", ".".repeat(20));
    Ground::drawn(&lines)
        .plane(&[".", &gap, &gap, "."])
        .joined((0, at(3_900.0, 500.0)), (1, at(4_100.0, 500.0)))
        .joined((0, at(4_300.0, 500.0)), (1, at(4_100.0, 500.0)))
        .door(1)
}

/// A room, and behind it a platform over land to which no way leads.
fn platform() -> Ground {
    Ground::drawn(&["#####.....#####"; 5])
        .plane(&[".....##########"; 5])
        .joined((0, at(990.0, 500.0)), (1, at(1_010.0, 500.0)))
}

fn area(mission: Mission) -> Map {
    Map::explorable(FIELD, at(500.0, 500.0))
        .ground(ground())
        .mission(mission.leads_to(WON))
}

fn fighter() -> Character {
    Character::new().skill(SimSkill::damage(100, 250))
}

fn boss(x: f32) -> Foe {
    Foe::at(x, 500.0).damage(1).model(BOSS).named("boss")
}

fn wins(needs: If) -> Step {
    Step::new("won").needs(needs).does(Do::Win)
}

fn goal(name: &str, x: f32) -> MissionGoal {
    MissionGoal {
        name: name.to_owned(),
        way: vec![at(x, 500.0)],
        ..MissionGoal::default()
    }
}

fn dead(at: Option<Position>) -> Vec<MissionFoe> {
    vec![MissionFoe { model: BOSS, at }]
}

fn mission(play: &Play, sim: &Sim, goals: &[MissionGoal], limit: u64) -> Result<Ended> {
    let session = play.session(sim);
    let mut walker = Walker::start(&session)?;
    walker.mission(&session, goals, ms(limit), &mut || Ok(()))
}

#[test]
fn a_closed_gate_is_waited_for_until_the_boss_behind_it_is_dead() {
    let opens = Step::new("opens")
        .needs(If::Passed(ms(90_000)))
        .does(Do::Open(1));
    let plan = Mission::new()
        .step(opens)
        .step(wins(If::Dead("boss".to_owned())));
    let sim = scenario(area(plan).foe(boss(7_500.0)))
        .player(fighter())
        .hard_mode()
        .start();
    let play = Play::new();
    let kill = MissionGoal {
        dead: dead(None),
        ..goal("Kill the boss", 6_000.0)
    };
    assert_eq!(
        mission(&play, &sim, &[kill], 600_000),
        Ok(Ended::MapChanged)
    );
    assert_eq!(sim.map().unwrap().id, WON);
    let died = when(&sim, |what| matches!(what, Happened::Died(_))).unwrap();
    assert!((ms(90_000)..ms(130_000)).contains(&died), "{died:?}");
    // It neither gave the way up nor took waiting for being stuck
    assert!(!play.has_message("No way leads to"));
    assert!(!play.has_message("does not get on"));
}

#[test]
fn a_dragon_beside_the_way_is_fought_until_it_is_weak_enough() {
    // The gate to it never opens
    let plan = Mission::new().step(wins(If::Below("boss".to_owned(), 0.5)));
    let sim = scenario(area(plan).foe(boss(4_900.0).health(2_000).moves(Moves::Never)))
        .player(fighter())
        .start();
    let play = Play::new();
    let weaken = MissionGoal {
        below: Some((BOSS, 0.5)),
        ..goal("Weaken the dragon", 3_800.0)
    };
    assert_eq!(
        mission(&play, &sim, &[weaken], 600_000),
        Ok(Ended::MapChanged)
    );
    assert_eq!(sim.map().unwrap().id, WON);
    let died = when(&sim, |what| matches!(what, Happened::Died(_)));
    assert_eq!(died, None);
}

#[test]
fn goals_that_were_reached_before_their_turn_are_left_out() {
    // Another one of the same kind is far away from the place of the goal
    let plan = Mission::new()
        .step(Step::new("open").does(Do::Open(1)))
        .step(wins(If::Dead("boss".to_owned())));
    let map = area(plan).foe(boss(2_500.0)).foe(
        Foe::at(7_800.0, 500.0)
            .damage(1)
            .model(ModelId(5))
            .named("boss"),
    );
    let sim = scenario(map).player(fighter()).start();
    let play = Play::new();
    let goals = [
        MissionGoal {
            reach: Some(at(3_500.0, 500.0)),
            ..goal("Go to the gate", 3_500.0)
        },
        MissionGoal {
            dead: dead(Some(at(2_500.0, 500.0))),
            ..goal("Kill the boss", 2_500.0)
        },
        goal("Kill the rest", 7_800.0),
    ];
    assert_eq!(mission(&play, &sim, &goals, 600_000), Ok(Ended::MapChanged));
    let told = play.messages_with("Next goal");
    assert_eq!(
        told,
        ["Next goal: Go to the gate", "Next goal: Kill the rest"]
    );
}

#[test]
fn a_mission_ends_at_its_time_limit_and_when_the_user_stops_it() {
    let play = Play::new();
    let never = || area(Mission::new());
    let sim = scenario(never()).start();
    let behind = [goal("Go through the gate", 6_000.0)];
    let ended = mission(&play, &sim, &behind, 60_000);
    assert!(matches!(ended, Err(Error::Timeout { .. })), "{ended:?}");

    let control = play.control.clone();
    let sim = scenario(never())
        .at(ms(20_000), move |_| control.stop())
        .start();
    assert_eq!(mission(&play, &sim, &behind, 60_000), Err(Error::Stopped));
}

/// Wide ground without a door.
fn wide_ground() -> Map {
    let lines = vec!["#".repeat(40); 30];
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    Map::explorable(FIELD, at(500.0, 500.0)).ground(Ground::drawn(&lines))
}

/// The same with the boss at the end.
fn wide() -> Map {
    wide_ground()
        .mission(Mission::new().step(wins(If::Dead("boss".to_owned()))))
        .foe(boss(7_000.0))
}

fn kill_the_boss() -> MissionGoal {
    MissionGoal {
        dead: dead(None),
        passes_others: true,
        ..goal("Kill the boss", 6_500.0)
    }
}

fn once_reached(map: Map, goal: MissionGoal) -> Sim {
    let sim = scenario(map).player(fighter()).start();
    let play = Play::new();
    {
        let session = play.session(&sim);
        let mut walker = Walker::start(&session).unwrap();
        let ended = walker.reach_goals(&session, &[goal], ms(300_000), &mut || Ok(()));
        assert_eq!(ended, Ok(Ended::Done));
    }
    sim
}

/// How many other foes are left once the goal is reached.
fn others_left(map: Map, goal: MissionGoal) -> usize {
    let sim = once_reached(map, goal);
    let left = sim.world(|world| world.foes());
    let others = left.iter().filter(|it| it.model != BOSS && !it.is_dead());
    others.count()
}

/// Foes notice the party from 1,010.
#[test]
fn foes_beside_the_way_are_only_passed_if_the_goal_says_so_and_they_do_not_notice_the_party() {
    let beside = |y: f32| wide().foe(Foe::at(3_500.0, y).damage(1));
    let all = MissionGoal {
        passes_others: false,
        ..kill_the_boss()
    };
    assert_eq!(others_left(beside(1_900.0), all), 0);
    assert_eq!(others_left(beside(1_900.0), kill_the_boss()), 1);
    assert_eq!(others_left(beside(1_100.0), kill_the_boss()), 0);
}

#[test]
fn a_careful_party_rests_after_each_fight_and_leaves_nobody_beside_the_way() {
    let map = wide().foe(Foe::at(3_500.0, 1_900.0).health(100).damage(1));
    let sim = scenario(map).player(fighter()).start();
    let play = Play::new();
    let session = play.session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    walker.be_careful();
    let goals = [kill_the_boss()];
    let ended = walker.reach_goals(&session, &goals, ms(300_000), &mut || Ok(()));
    assert_eq!(ended, Ok(Ended::Done));
    let log = sim.log();
    let mut died = log.iter().filter(|it| matches!(it.what, Happened::Died(_)));
    let first = died.next().unwrap().at;
    assert!(died.next().is_some());
    // The player stays where it is for 20 seconds, for the energy of those whose energy nobody can read
    let goes_on = sim
        .commands()
        .into_iter()
        .find(|(when, command)| *when > first + ms(2_000) && matches!(command, Command::Move(_)));
    let waited = goes_on.unwrap().0 - first;
    assert!(waited >= ms(20_000) && waited < ms(45_000), "{waited:?}");
}

/// When and where the foes died, until the boss was dead.
fn bodies(map: Map, is_careful: bool) -> Vec<(Duration, Position)> {
    let sim = scenario(map).player(fighter()).start();
    let play = Play::new();
    let session = play.session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    if is_careful {
        walker.be_careful();
    }
    let mut bodies: Vec<(AgentId, Duration, Position)> = Vec::new();
    let mut look = || {
        for foe in sim.world(|world| world.foes()) {
            if foe.is_dead() && bodies.iter().all(|it| it.0 != foe.id) {
                bodies.push((foe.id, session.now(), foe.position));
            }
        }
        Ok(())
    };
    let ended = walker.reach_goals(&session, &[kill_the_boss()], ms(300_000), &mut look);
    assert_eq!(ended, Ok(Ended::Done));
    bodies
        .into_iter()
        .map(|(_, at, place)| (at, place))
        .collect()
}

/// In the first room of Tahnnakai Temple three groups stand so close together that all come if one of them is fought where it stands.
#[test]
fn a_careful_party_draws_foes_back_to_where_it_came_from() {
    const SECOND: f32 = 4_700.0;
    // It has to be alive still when it arrives
    let first = || Foe::at(3_800.0, 500.0).health(600).damage(1);
    let second = Foe::at(SECOND, 500.0).health(600).damage(1);
    let map = || {
        wide()
            .foe(first().in_group(1))
            .foe(second.clone().in_group(2))
    };
    let from_second = |is_careful: bool| {
        let (_, place) = bodies(map(), is_careful)[0];
        place.distance_to(at(SECOND, 500.0))
    };
    let (drawn, met) = (from_second(true), from_second(false));
    // Foes notice the party from 1,010
    assert!(drawn > 2_000.0, "{drawn} {met}");
    assert!(met < 2_000.0, "{drawn} {met}");
}

/// The others of the party fight further away than the player looks for foes. In Tahnnakai Temple it rested beside them for up to 38 seconds.
#[test]
fn a_careful_party_does_not_rest_while_others_of_it_still_fight() {
    let near = Foe::at(2_500.0, 500.0).health(100).damage(1);
    let far = Foe::at(1_500.0, 2_500.0).damage(1).moves(Moves::Never);
    let map = wide().foe(near).foe(far);
    let map = map.ally(togo(at(1_500.0, 2_400.0)).stays());
    let died = bodies(map, true);
    let (first, second) = (died[0], died[1]);
    // It rests for at least 20 seconds otherwise, and the way there takes 6
    assert!(second.0 - first.0 < ms(26_000), "{died:?}");
}

/// In the Shenzun Tunnels it stood a room away from Master Togo, waiting for the foes who were killing him.
#[test]
fn a_careful_party_does_not_go_back_or_rest_while_somebody_else_is_attacked() {
    let map = || {
        let foe = |x, group| Foe::at(x, 500.0).health(600).damage(1).in_group(group);
        let map = wide().foe(foe(3_800.0, 1)).foe(foe(4_700.0, 2));
        map.ally(togo(at(4_250.0, 500.0)).stays())
    };
    let (careful, other) = (bodies(map(), true), bodies(map(), false));
    assert!(careful[1].0 < other[1].0 + ms(5_000), "{careful:?}");
}

/// In Raisu Palace the Shiro'ken Elementalists hurt the allies more than all others do together.
#[test]
fn foes_who_come_first_are_killed_before_nearer_ones() {
    // Not recorded, so nothing else speaks for it
    const CASTER: ModelId = ModelId(60_000);
    let place_of_caster = |goal: MissionGoal| {
        let near = || Foe::at(2_400.0, 500.0).health(300).in_group(1);
        let far = Foe::at(2_900.0, 500.0).health(300).in_group(1);
        let far = far.model(CASTER);
        let sim = once_reached(wide().foe(near()).foe(near()).foe(far), goal);
        let foes = sim.world(|world| world.foes());
        let caster = foes.iter().find(|it| it.model == CASTER).unwrap().id;
        let died = |it: Entry| match it.what {
            Happened::Died(who) => Some(who),
            _ => None,
        };
        let mut fallen = sim.log().into_iter().filter_map(died);
        fallen.position(|who| who == caster)
    };
    let all = MissionGoal {
        passes_others: false,
        ..kill_the_boss()
    };
    assert_eq!(place_of_caster(all.clone()), Some(2));
    // The spells do not reach it yet when the fight with the first one begins
    let first = vec![CASTER];
    assert_eq!(place_of_caster(MissionGoal { first, ..all }), Some(1));
}

const TOGO: ModelId = ModelId(3129);

/// Who does no harm, so that only the party can end a fight for him.
fn togo(at: Position) -> MapAlly {
    let fighter = Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750));
    let is = Summoned::new(fighter, 100_000, 1_200.0).model(TOGO);
    MapAlly::new(is, at).named("Togo")
}

fn guards_togo() -> MissionGoal {
    MissionGoal {
        guarded: Some(TOGO),
        ..kill_the_boss()
    }
}

#[test]
fn foes_who_fight_somebody_who_has_to_live_are_fought_wherever_they_are() {
    let fight = || {
        let foe = Foe::at(3_500.0, 2_700.0).damage(1);
        wide().foe(foe).ally(togo(at(3_500.0, 2_500.0)).stays())
    };
    assert_eq!(others_left(fight(), kill_the_boss()), 1);
    assert_eq!(others_left(fight(), guards_togo()), 0);
}

/// https://wiki.guildwars.com/wiki/Gyala_Hatchery: five young turtles have to live, and not only the first of them
#[test]
fn foes_who_fight_any_of_several_who_have_to_live_are_fought() {
    let foe = Foe::at(2_500.0, 3_200.0).damage(1);
    let map = wide().foe(foe).ally(togo(at(5_500.0, 2_000.0)).stays());
    let map = map.ally(togo(at(2_500.0, 3_000.0)).stays());
    assert_eq!(others_left(map, guards_togo()), 0);
}

/// In Arborstone the player stood on a bridge and walked to and fro towards a foe below it, while Danika died in another fight.
#[test]
fn somebody_who_has_to_live_does_not_fight_alone_while_the_player_gets_nowhere() {
    let mut lines = vec!["#".repeat(40); 30];
    // From y = 600 to 800 there is a wall, open only at its end
    lines[26] = format!("{}##", ".".repeat(38));
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let map = Map::explorable(FIELD, at(500.0, 500.0)).ground(Ground::drawn(&lines));
    let behind_wall = Foe::at(500.0, 1_950.0).damage(1).moves(Moves::Never);
    let at_togo = Foe::at(2_600.0, 500.0).damage(1).model(BOSS);
    let map = map
        .mission(Mission::new().step(wins(If::Dead("boss".to_owned()))))
        .foe(behind_wall)
        .foe(at_togo.named("boss"))
        .ally(togo(at(2_500.0, 500.0)).stays());
    let goal = MissionGoal {
        passes_others: false,
        ..guards_togo()
    };
    let sim = once_reached(map, goal);
    let died = when(&sim, |it| matches!(it, Happened::Died(_)));
    // It takes some seconds to get there and some more to kill it, and it was 79 s before
    assert!(died.is_some_and(|at| at < ms(20_000)), "{died:?}");
}

/// The order in which these foes die while the player guards Togo.
fn deaths(map: Map, of: [ModelId; 2]) -> Vec<ModelId> {
    let goal = MissionGoal {
        passes_others: false,
        ..guards_togo()
    };
    let sim = scenario(map).player(fighter()).start();
    let play = Play::new();
    let session = play.session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let mut fallen = Vec::new();
    let ended = walker.reach_goals(&session, &[goal], ms(300_000), &mut || {
        for foe in sim.world(|world| world.foes()) {
            let is_new = of.contains(&foe.model) && !fallen.contains(&foe.model);
            if foe.is_dead() && is_new {
                fallen.push(foe.model);
            }
        }
        Ok(())
    });
    assert_eq!(ended, Ok(Ended::Done));
    fallen
}

const RAIDER: ModelId = ModelId(60_001);
const LURE: ModelId = ModelId(60_002);

/// In Vizunah Square a warrior ran after the foes, with the whole party behind it, while Master Togo died.
#[test]
fn the_player_leaves_a_fight_when_somebody_who_has_to_live_is_attacked_far_behind_it() {
    let comes = Step::new("the raider comes")
        .needs(If::Passed(ms(20_000)))
        .does(Do::Come("raiders".to_owned()));
    let plan = Mission::new().step(comes);
    let plan = plan.step(wins(If::Dead("boss".to_owned())));
    let raider = Foe::at(700.0, 500.0).damage(1).model(RAIDER);
    // The player needs more than a minute for it
    let lure = Foe::at(2_800.0, 500.0).damage(1).moves(Moves::Never);
    let lure = lure.model(LURE).health(10_000);
    let map = wide_ground().mission(plan.foe("raiders", raider));
    let map = map
        .foe(lure)
        .foe(boss(7_000.0))
        .ally(togo(at(600.0, 500.0)).stays());
    assert_eq!(deaths(map, [RAIDER, LURE]), [RAIDER, LURE]);
}

/// https://wiki.guildwars.com/wiki/Zen_Daijun: the mission is lost if Master Togo dies, so the party does not leave him behind
#[test]
fn the_party_waits_for_somebody_who_has_to_live() {
    let furthest = |goal: MissionGoal| {
        let slow = togo(at(300.0, 500.0)).goes_along().speed(50.0);
        let sim = scenario(wide().ally(slow)).player(fighter()).start();
        let play = Play::new();
        let furthest = Rc::new(Cell::new(0.0_f32));
        let session = play.session(&sim);
        let mut walker = Walker::start(&session).unwrap();
        let ended = walker.reach_goals(&session, &[goal], ms(300_000), &mut || {
            let agents = session.agents()?;
            let me = session.player()?;
            let mut those = agents.iter().filter(|it| it.model == TOGO);
            let away = those.next().map_or(0.0, |it| it.distance_to(&me));
            furthest.set(furthest.get().max(away));
            Ok(())
        });
        assert_eq!(ended, Ok(Ended::Done));
        furthest.get()
    };
    assert!(furthest(kill_the_boss()) > 4_000.0);
    let waits = furthest(guards_togo());
    assert!(waits < 3_000.0, "{waits}");
}

/// In Gyala Hatchery the caravan stands until the foes of a place are dead and then goes on by itself. The next foes come as soon as it is
/// there, and the party has to be there too.
#[test]
fn the_party_stays_with_somebody_who_leads_the_way() {
    let furthest = |is_led: bool| {
        let sets_out = Step::new("sets out")
            .needs(If::Passed(ms(15_000)))
            .does(Do::Walk {
                who: "Togo".to_owned(),
                way: vec![at(6_500.0, 500.0)],
                speed: 288.0,
                wanders: false,
            });
        let plan = Mission::new().step(sets_out);
        let plan = plan.step(wins(If::Dead("boss".to_owned())));
        let map = wide_ground().mission(plan).foe(boss(7_000.0));
        let sim = scenario(map.ally(togo(at(1_000.0, 500.0)).stays()));
        let sim = sim.player(fighter()).start();
        let play = Play::new();
        let furthest = Rc::new(Cell::new(0.0_f32));
        let session = play.session(&sim);
        let mut walker = Walker::start(&session).unwrap();
        let goal = MissionGoal {
            is_led,
            ..guards_togo()
        };
        let ended = walker.reach_goals(&session, &[goal], ms(300_000), &mut || {
            let agents = session.agents()?;
            let me = session.player()?;
            let mut those = agents.iter().filter(|it| it.model == TOGO);
            let away = those.next().map_or(0.0, |it| it.distance_to(&me));
            furthest.set(furthest.get().max(away));
            Ok(())
        });
        assert_eq!(ended, Ok(Ended::Done));
        furthest.get()
    };
    let ahead = furthest(false);
    assert!(ahead > 2_000.0, "{ahead}");
    let beside = furthest(true);
    assert!(beside < 1_200.0, "{beside}");
}

/// https://wiki.guildwars.com/wiki/Minister_Cho%27s_Estate: "At least one player must participate in the demonstration of how to use the
/// mini-map to continue the mission (i.e. run up to the tree Master Togo is talking about)". He waits far away from it.
#[test]
fn the_party_goes_ahead_if_somebody_who_has_to_live_waits_for_that() {
    let follows = Step::new("follows")
        .needs(If::Near(at(6_000.0, 500.0), 700.0))
        .does(Do::GoAlong("Togo".to_owned()));
    let plan = Mission::new()
        .step(follows)
        .step(wins(If::Dead("boss".to_owned())));
    let map = wide()
        .mission(plan.leads_to(WON))
        .ally(togo(at(300.0, 500.0)).stays());
    let sim = scenario(map).player(fighter()).start();
    let play = Play::new();
    let goals = [MissionGoal {
        way: vec![at(6_000.0, 500.0)],
        ..guards_togo()
    }];
    assert_eq!(mission(&play, &sim, &goals, 300_000), Ok(Ended::MapChanged));
}

/// In Vizunah Square, Master Togo goes through the third gate only once somebody of the party is close to him.
#[test]
fn the_party_goes_close_to_somebody_who_has_to_live_and_does_not_come_along() {
    let follows = Step::new("follows")
        .needs(If::Near(at(300.0, 500.0), 400.0))
        .needs(If::Passed(ms(20_000)))
        .does(Do::GoAlong("Togo".to_owned()));
    let plan = Mission::new()
        .step(follows)
        .step(wins(If::Dead("boss".to_owned())));
    let map = wide()
        .mission(plan.leads_to(WON))
        .ally(togo(at(300.0, 500.0)).stays());
    let sim = scenario(map).player(fighter()).start();
    let play = Play::new();
    assert_eq!(
        mission(&play, &sim, &[guards_togo()], 300_000),
        Ok(Ended::MapChanged)
    );
    let follows = sim
        .log()
        .into_iter()
        .find(|it| matches!(&it.what, Happened::Step(name) if name == "follows"));
    assert!(follows.is_some());
}

/// In simulated runs of Vizunah Square, Master Togo waited until some foes were dead and the player was ahead of him. One of them fled and
/// died late. By then the bot had gone on without him, and stood out of his sight until the time was over.
#[test]
fn the_party_goes_back_and_ahead_again_if_nothing_happens_without_somebody_who_has_to_live() {
    let ends = |place: f32, after: u64| {
        // Everything here is seen on the way, so there is nothing else to look for
        let corridor = "#".repeat(40);
        let wins = wins(If::Near(at(place, 500.0), 400.0)).needs(If::Passed(ms(after)));
        let map = Map::explorable(FIELD, at(500.0, 500.0))
            .ground(Ground::drawn(&[corridor.as_str(); 4]))
            .mission(Mission::new().step(wins).leads_to(WON))
            .ally(togo(at(300.0, 500.0)).stays());
        let sim = scenario(map).player(fighter()).start();
        let goal = MissionGoal {
            dead: dead(None),
            ..goes_with_togo(vec![at(7_500.0, 500.0)])
        };
        mission(&Play::new(), &sim, &[goal], 400_000)
    };
    // He waits for the player to come close, or, once it is with him, to be ahead of him
    assert_eq!(ends(300.0, 100_000), Ok(Ended::MapChanged));
    assert_eq!(ends(1_500.0, 170_000), Ok(Ended::MapChanged));
}

/// In a recording of Vizunah Square, the bot stood 1,230 away from Master Togo and waited for the gate, while foes brought him down to 38%
/// health. Later he waited for the player, and both stood still.
#[test]
fn the_party_waits_for_a_gate_beside_somebody_who_has_to_live() {
    let opens = Step::new("opens")
        .needs(If::Near(at(1_000.0, 500.0), 500.0))
        .needs(If::Passed(ms(60_000)))
        .does(Do::Open(1))
        .does(Do::GoAlong("Togo".to_owned()));
    let plan = Mission::new()
        .step(opens)
        .step(wins(If::Dead("boss".to_owned())));
    // Also if he leads the way everywhere else
    for is_led in [false, true] {
        let map = area(plan.clone()).ally(togo(at(1_000.0, 500.0)).stays());
        let sim = scenario(map.foe(boss(7_500.0))).player(fighter()).start();
        let play = Play::new();
        let goals = [
            MissionGoal {
                // Up to the gate, which is 2,800 away from him
                way: vec![at(2_800.0, 500.0), at(6_000.0, 500.0)],
                reach: Some(at(6_000.0, 500.0)),
                guarded: Some(TOGO),
                is_led,
                ..goal("Wait until the gate opens", 6_000.0)
            },
            goal("Kill the boss", 7_500.0),
        ];
        assert_eq!(mission(&play, &sim, &goals, 400_000), Ok(Ended::MapChanged));
        assert_eq!(sim.map().unwrap().id, WON);
    }
}

const SOUL: ModelId = ModelId(3258);

/// https://wiki.guildwars.com/wiki/Tahnnakai_Temple: "the bound spirits do not instantly open the gates when freed, but instead speak some
/// lines of dialogue when you run over to them, and finally cast a spell to open the gates". Master Togo stands somewhere else then.
#[test]
fn the_party_waits_for_a_gate_beside_whoever_opens_it() {
    let its_place = at(2_900.0, 500.0);
    let comes = Step::new("comes")
        .needs(If::Passed(ms(40_000)))
        .does(Do::Come("soul".to_owned()));
    let opens = Step::new("opens")
        .needs(If::Happened("comes".to_owned()))
        .needs(If::Near(its_place, 350.0))
        .later(ms(5_000))
        .does(Do::Open(1));
    let ended = |opener: Option<MissionOpener>| {
        let is = Summoned::new(Fighter::new(20), 480, 1_200.0).model(SOUL);
        let soul = MapAlly::new(is, its_place).named("soul").stays();
        let plan = Mission::new().step(comes.clone()).step(opens.clone());
        let plan = plan.step(wins(If::Dead("boss".to_owned())));
        let map = area(plan.ally("soul", soul)).ally(togo(at(700.0, 500.0)).stays());
        let sim = scenario(map.foe(boss(7_500.0))).player(fighter()).start();
        let through = MissionGoal {
            reach: Some(at(6_000.0, 500.0)),
            guarded: Some(TOGO),
            opener,
            ..goal("Wait until the soul opens the door", 6_000.0)
        };
        let goals = [through, goal("Kill the boss", 7_500.0)];
        mission(&Play::new(), &sim, &goals, 200_000)
    };
    let soul = MissionOpener {
        model: SOUL,
        at: None,
    };
    assert_eq!(ended(Some(soul)), Ok(Ended::MapChanged));
    // It is there before the soul comes
    let with_place = MissionOpener {
        at: Some(its_place),
        ..soul
    };
    assert_eq!(ended(Some(with_place)), Ok(Ended::MapChanged));
    let without = ended(None);
    assert!(matches!(without, Err(Error::Timeout { .. })), "{without:?}");
}

const URN: ModelId = ModelId(6104);

/// A mission with an urn on the ground. It is won once the player is at 3,500 with it in the hands.
fn with_urn(urn: Position, taken_from: Duration) -> Mission {
    let goal = at(3_500.0, 500.0);
    Mission::new()
        .thing(urn, 0, Stuff::new(URN).bundle().urn().named("urn"))
        .step(
            Step::new("free")
                .needs(If::Passed(taken_from))
                .does(Do::Free("urn".to_owned())),
        )
        .step(
            Step::new("won")
                .needs(If::Taken("urn".to_owned()))
                .needs(If::Near(goal, 300.0))
                .does(Do::Win),
        )
}

fn carry_to(x: f32) -> MissionGoal {
    MissionGoal {
        reach: Some(at(x, 500.0)),
        carries: Some(URN),
        ..goal("Carry the urn", x)
    }
}

/// https://wiki.guildwars.com/wiki/Arborstone: the urn cannot be taken before its guardians are dead.
#[test]
fn the_player_takes_what_it_has_to_carry_as_soon_as_it_can() {
    let plan = with_urn(at(2_000.0, 500.0), ms(30_000));
    let sim = scenario(area(plan)).player(fighter()).start();
    let goals = [carry_to(3_500.0)];
    let ended = mission(&Play::new(), &sim, &goals, 200_000);
    assert_eq!(ended, Ok(Ended::MapChanged));
    assert_eq!(sim.map().unwrap().id, WON);
}

/// Who dies drops it: https://wiki.guildwars.com/wiki/Bundle
#[test]
fn the_player_takes_it_again_after_it_was_dropped() {
    let plan = with_urn(at(800.0, 500.0), ms(0));
    let sim = scenario(area(plan)).player(fighter()).start();
    let dropped = Cell::new(false);
    let play = Play::new();
    let session = play.session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let ended = walker.mission(&session, &[carry_to(3_500.0)], ms(200_000), &mut || {
        let id = sim.player_id().unwrap();
        let me = sim.agents().unwrap().into_iter().find(|it| it.id == id);
        let me = me.unwrap();
        if !dropped.get() && me.weapon_type == 0 && me.position.x > 1_500.0 {
            dropped.set(true);
            session.send(Command::DropBundle)?;
        }
        Ok(())
    });
    assert!(dropped.get());
    assert_eq!(ended, Ok(Ended::MapChanged));
    assert_eq!(sim.map().unwrap().id, WON);
}

/// The Spear of Archemorus lies on a pedestal in Boreas Seabed, and nobody can walk there.
#[test]
fn the_player_takes_something_from_beside_the_ground_on_which_it_lies() {
    // The room ends at 800
    let plan = with_urn(Position::new(2_000.0, 860.0), ms(0));
    let sim = scenario(area(plan)).player(fighter()).start();
    let ended = mission(&Play::new(), &sim, &[carry_to(3_500.0)], 100_000);
    assert_eq!(ended, Ok(Ended::MapChanged));
}

/// Nobody needs the Spear of Archemorus to win Boreas Seabed, and it can only be taken a while after the cutscene:
/// https://wiki.guildwars.com/wiki/Boreas_Seabed
#[test]
fn the_player_waits_only_so_long_for_what_it_could_carry() {
    let won = |free_after: u64, waits: Option<Duration>, needs: Option<If>| {
        let free = Step::new("free")
            .needs(If::Passed(ms(free_after)))
            .does(Do::Free("urn".to_owned()));
        let won = needs
            .into_iter()
            .fold(wins(If::Near(at(3_500.0, 500.0), 300.0)), |step, needs| {
                step.needs(needs)
            });
        let urn = Stuff::new(URN).bundle().urn().named("urn");
        let plan = Mission::new().thing(at(1_500.0, 500.0), 0, urn);
        let map = area(plan.step(free).step(won));
        let sim = scenario(map).player(fighter()).start();
        let take = MissionGoal {
            waits,
            ..carry_to(1_500.0)
        };
        let go_on = MissionGoal {
            waits: waits.map(|_| Duration::ZERO),
            ..carry_to(3_500.0)
        };
        let ended = mission(&Play::new(), &sim, &[take, go_on], 100_000);
        ended.map(|_| sim.now())
    };
    let limit = Some(ms(20_000));
    let with_it = won(15_000, limit, Some(If::Taken("urn".to_owned())));
    assert!(with_it.is_ok(), "{with_it:?}");
    // At 288 a second: 3 s to it, the time limit, and 6 s from there to where the mission is won
    let without_it = won(90_000, limit, None).unwrap();
    let expected = ms(28_000)..ms(45_000);
    assert!(expected.contains(&without_it), "{without_it:?}");
}

/// The Spear of Archemorus hurts the foes around the place where it is put down, Zhu Hanuku with 450 points at its first level, and a new
/// one is there at once: https://wiki.guildwars.com/wiki/Zhu_Hanuku and https://wiki.guildwars.com/wiki/Spear_of_Archemorus
#[test]
fn the_player_puts_down_what_it_carries_beside_the_foe_whom_it_hurts_most() {
    const SPEAR: ModelId = ModelId(6102);
    const ZHU_HANUKU: ModelId = ModelId(3148);
    let strikes = |x: f32, player: Character| {
        let zhu = Foe::at(x, 500.0).health(2_000).damage(1).model(ZHU_HANUKU);
        let map = area(Mission::new().step(wins(If::Dead("Zhu Hanuku".to_owned()))))
            .item(at(800.0, 500.0), Stuff::new(SPEAR).spear())
            .foe(zhu.named("Zhu Hanuku").moves(Moves::Never));
        let sim = scenario(map).player(player).start();
        let goal = MissionGoal {
            dead: vec![MissionFoe {
                model: ZHU_HANUKU,
                at: None,
            }],
            carries: Some(SPEAR),
            waits: Some(Duration::ZERO),
            strikes: Some(ZHU_HANUKU),
            ..goal("Defeat Zhu Hanuku", 3_500.0)
        };
        let ended = mission(&Play::new(), &sim, &[goal], 200_000);
        assert_eq!(ended, Ok(Ended::MapChanged));
        let log = sim.log().into_iter();
        log.filter(|it| matches!(it.what, Happened::Hurt { points, .. } if points == 450.0))
            .count()
    };
    // Without skills, only the spear can have done it in time
    assert!(strikes(3_000.0, Character::new()) >= 4);
    // No way leads to one behind the gate, so the player fights from where it gets to
    assert_eq!(strikes(4_900.0, fighter()), 0);
}

/// In a simulated run of Raisu Palace, Master Togo stood where nobody can walk. The bot was as close as it gets, set out for him again and
/// again without a step, and no time passed any more.
#[test]
fn the_party_waits_as_close_as_it_gets_to_somebody_who_has_to_live() {
    // The strip at the end is so narrow that the center of its square is behind the wall
    let edge = |y| Edge {
        y,
        left: 0.0,
        right: 2_200.0,
    };
    let piece = |high, low| Trapezoid {
        plane: 0,
        top: edge(high),
        bottom: edge(low),
    };
    let ground = Ground::drawn(&[])
        .trapezoid(piece(400.0, 0.0))
        .trapezoid(piece(430.0, 400.0));
    let map = Map::explorable(FIELD, at(1_100.0, 100.0))
        .ground(ground)
        .mission(
            Mission::new()
                .step(wins(If::Passed(ms(60_000))))
                .leads_to(WON),
        )
        .ally(togo(at(1_100.0, 800.0)).stays());
    let sim = scenario(map).player(fighter()).start();
    let goal = MissionGoal {
        dead: dead(None),
        ..goes_with_togo(vec![at(1_100.0, 100.0)])
    };
    let ended = mission(&Play::new(), &sim, &[goal], 100_000);
    assert_eq!(ended, Ok(Ended::MapChanged));
}

/// Without a goal behind the gate, the search looks there once it is open, although it found no way there before.
#[test]
fn ground_behind_a_gate_is_searched_once_the_gate_opens() {
    let opens = Step::new("opens")
        .needs(If::Passed(ms(90_000)))
        .does(Do::Open(1));
    let plan = Mission::new()
        .step(opens)
        .step(wins(If::Dead("boss".to_owned())));
    let sim = scenario(area(plan).foe(boss(7_500.0).notices(0.0)))
        .player(fighter())
        .start();
    let play = Play::new();
    assert_eq!(mission(&play, &sim, &[], 400_000), Ok(Ended::MapChanged));
    assert_eq!(sim.map().unwrap().id, WON);
}

/// Where the player was in each second until the mission was won.
fn walked(map: Map, goal: MissionGoal) -> Vec<Position> {
    let walked = Arc::new(Mutex::new(Vec::new()));
    let mut scenario = scenario(map).player(fighter());
    for second in 0..300 {
        let walked = walked.clone();
        scenario = scenario.at(ms(1_000 * second), move |world| {
            let me = world.player().map(|it| it.position);
            walked.lock().unwrap().extend(me);
        });
    }
    let sim = scenario.start();
    let ended = mission(&Play::new(), &sim, &[goal], 300_000);
    assert_eq!(ended, Ok(Ended::MapChanged));
    std::mem::take(&mut *walked.lock().unwrap())
}

fn wins_with_the_boss() -> Mission {
    let mission = Mission::new().step(wins(If::Dead("boss".to_owned())));
    mission.leads_to(WON)
}

fn goes_with_togo(way: Vec<Position>) -> MissionGoal {
    MissionGoal {
        way,
        guarded: Some(TOGO),
        ..goal("Go with Togo", 0.0)
    }
}

/// In a recording of Vizunah Square, the bot left for Master Togo 150 before a point of its way. He stood 3,300 further on, and once the
/// gate there opened it went back to that point.
#[test]
fn a_point_is_left_out_once_somebody_who_has_to_live_is_past_it() {
    let corner = at(7_000.0, 500.0);
    let closest_to_the_corner = |togo_at: Position| {
        let map = wide_ground().mission(wins_with_the_boss());
        let map = map.ally(togo(togo_at).stays());
        let foe = Foe::at(7_000.0, 5_500.0)
            .damage(1)
            .model(BOSS)
            .named("boss");
        let goal = goes_with_togo(vec![corner, at(7_000.0, 5_500.0)]);
        let walked = walked(map.foe(foe), goal);
        let away = walked.iter().map(|it| it.distance_to(corner));
        away.fold(f32::INFINITY, f32::min)
    };
    let closest = closest_to_the_corner(at(7_000.0, 3_000.0));
    assert!(closest > 2_000.0, "{closest}");
    // He is still on the way to that point
    let closest = closest_to_the_corner(at(4_000.0, 500.0));
    assert!(closest < 300.0, "{closest}");
}

/// In the same recording he set out while the bot came back for him. It ran past him to where he had stood.
#[test]
fn the_party_does_not_go_back_further_than_to_somebody_who_comes_along() {
    let sets_out = Step::new("sets out")
        .needs(If::Passed(ms(14_000)))
        .does(Do::Walk {
            who: "Togo".to_owned(),
            way: vec![at(6_500.0, 500.0)],
            speed: 250.0,
            wanders: false,
        });
    let map = wide_ground().mission(wins_with_the_boss().step(sets_out));
    let map = map.ally(togo(at(300.0, 500.0)).stays().speed(250.0));
    let goal = goes_with_togo(vec![at(6_500.0, 500.0)]);
    let walked = walked(map.foe(boss(7_000.0)), goal);
    let furthest = walked.iter().take(14).map(|it| it.x).fold(0.0, f32::max);
    assert!(furthest > 2_500.0, "{furthest}");
    let back = walked.iter().skip(12).map(|it| it.x);
    let back = back.fold(f32::INFINITY, f32::min);
    assert!(back > 1_200.0, "{back}");
}

/// The rifts of Grand Court of Sebelkeh are on platforms, with the land around the court under them. The bot would have waited for a
/// gate that leads down there.
#[test]
fn a_point_on_two_levels_is_on_the_one_to_which_a_way_leads() {
    let there = at(2_700.0, 500.0);
    let map = Map::explorable(FIELD, at(500.0, 500.0))
        .ground(platform())
        .mission(
            Mission::new()
                .leads_to(WON)
                .step(wins(If::Near(there, 200.0))),
        );
    let sim = scenario(map).player(fighter()).start();
    let ended = mission(&Play::new(), &sim, &[goal("To the rift", there.x)], 30_000);
    assert_eq!(ended, Ok(Ended::MapChanged));
}

/// Stays where it is, because it reaches the foes from there.
fn archer() -> Character {
    Character::new().health(5_000).reach(1_200.0)
}

/// A spell of the Temple Guardians. It burns the ground where Togo is for 7 seconds, and takes 7% of his health in each.
fn bed_of_coals() -> SimSkill {
    let around = To::FoesAround {
        range: 250.0,
        with_target: true,
        most: None,
    };
    let burns = Deed::new(Does::Damage(70, None), around);
    let burns = (1..=7).map(|second| Does::Later(ms(second * 1_000), vec![burns.clone()]));
    let burns = burns.map(|does| Deed::new(does, To::Target));
    SimSkill::new(1, Effect::Nothing)
        .activation(ms(1_000))
        .does(SkillKind::Spell, Aim::Foe, burns)
        .range(1_200.0)
        .recharge(ms(600_000))
}

/// In simulated runs of Tahnnakai Temple most were lost because Master Togo and Mhenlo stood beside the player in the fire of the Temple
/// Guardians. When the user played it, he walked out of it, and they followed.
#[test]
fn whoever_comes_along_is_led_out_of_the_fire() {
    let left = |lead_out| {
        let fighter = Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750));
        let is = Summoned::new(fighter, 1_000, 1_200.0).model(TOGO);
        let togo = MapAlly::new(is, at(1_000.0, 2_500.0)).goes_along();
        let guardian = Foe::at(1_900.0, 2_500.0).health(50_000).reach(1_200.0);
        let calm = Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750));
        let guardian = guardian.fighter(calm.energy(50));
        let lines = vec!["#".repeat(40); 40];
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        let map = Map::explorable(FIELD, at(1_000.0, 2_450.0))
            .ground(Ground::drawn(&lines))
            .mission(Mission::new().allies_follow(280.0, 100.0).leads_to(WON))
            .foe(guardian.skill(bed_of_coals()).moves(Moves::Never))
            .ally(togo.named("Togo"));
        let sim = scenario(map).player(archer()).start();
        let play = Play::new();
        let session = play.session(&sim);
        let mut walker = Walker::start(&session).unwrap();
        let fights = walker.set_fight(FightOptions::default());
        walker.set_fight(FightOptions { lead_out, ..fights });
        assert_eq!(walker.wait(&session, ms(20_000)), Ok(Ended::Done));
        let agents = session.agents().unwrap();
        let togo = agents.iter().find(|it| it.model == TOGO).unwrap();
        togo.health
    };
    let (stays, leaves) = (left(false), left(true));
    assert!(stays < 0.55, "{stays}");
    assert!(leaves > 0.7, "{leaves}");
}

/// Whether a player with a sword goes up to the boss, which shoots from where it stands until it is dead.
fn attacks_boss(is_careful: bool, goal: MissionGoal, hero: Option<Character>) -> bool {
    const SWORD: u32 = 128;
    let boss = boss(3_500.0).health(600).reach(1_200.0);
    let map = wide_ground()
        .mission(Mission::new().step(wins(If::Dead("boss".to_owned()))))
        .foe(boss.moves(Moves::Never))
        .ally(togo(at(600.0, 500.0)).goes_along());
    let slash = SimSkill::damage(SEVER_ARTERY, 20).weapon(SWORD);
    let mut scenario = scenario(map).player(Character::new().skill(slash));
    if let Some(hero) = hero {
        scenario = scenario.hero(HeroId(1), hero);
    }
    let sim = scenario.start();
    let play = Play::new();
    let session = play.session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    if is_careful {
        walker.be_careful();
    }
    let attack: SkillRule = serde_json::from_str(r#"{"type": "attack", "priority": 50}"#).unwrap();
    let rules = HashMap::from([(SkillId(SEVER_ARTERY), attack)]);
    let book = RuleBook::new(HashMap::new(), rules, Vec::new());
    walker.set_rules(Some(Arc::new(book)));
    let ended = walker.reach_goals(&session, &[goal], ms(300_000), &mut || Ok(()));
    assert_eq!(ended, Ok(Ended::Done));
    count(&sim, |it| {
        matches!(it, Command::Attack(_) | Command::UseSkill { .. })
    }) > 0
}

/// In Tahnnakai Temple, Master Togo followed a Warrior of level 15 into the middle of the foes and died there.
#[test]
fn a_careful_player_with_a_sword_does_not_lead_whoever_has_to_live_up_to_the_foes() {
    let archer = || Some(Character::new().damage(20).reach(1_200.0));
    assert!(!attacks_boss(true, guards_togo(), archer()));
    // Nobody has to live, the party is strong, or nobody else is there to fight
    assert!(attacks_boss(true, kill_the_boss(), archer()));
    assert!(attacks_boss(false, guards_togo(), archer()));
    assert!(attacks_boss(true, guards_togo(), None));
}
