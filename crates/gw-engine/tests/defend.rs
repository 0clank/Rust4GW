//! Keeping others alive who stay in one place.

mod common;

use std::sync::mpsc;
use std::time::Duration;

use common::*;
use gw_core::*;
use gw_engine::*;
use gw_sim::*;

const SINGER: ModelId = ModelId(3429);
const TURTLE: ModelId = ModelId(3619);
const WARRIOR: ModelId = ModelId(3625);
const AFFLICTED: ModelId = ModelId(3905);

/// 60 by 9 squares without walls, with somebody in the middle who has to live. The player waits beside that one.
fn grove() -> Map {
    let ground = Ground::drawn(&["#".repeat(60).as_str(); 9]);
    let map = Map::explorable(FIELD, at(6_000.0, 900.0)).ground(ground);
    map.npc(Npc::at(6_200.0, 900.0).model(SINGER))
}

fn fighter() -> Character {
    Character::new().skill(SimSkill::damage(100, 150))
}

/// Stands where it is until somebody fights it.
fn foe(model: ModelId, x: f32) -> Foe {
    Foe::at(x, 900.0).model(model).notices(0.0)
}

fn defend(seconds: u64) -> Defend {
    Defend {
        who: vec![SINGER],
        at: at(6_000.0, 900.0),
        radius: 2_000.0,
        guards: Vec::new(),
        hunt: vec![TURTLE],
        until: vec![AFFLICTED],
        limit: ms(1_000 * seconds),
    }
}

fn foes(sim: &Sim) -> Vec<AgentId> {
    let foes = sim.world(|world| world.foes());
    foes.iter().map(|it| it.id).collect()
}

/// Who died, and when.
fn deaths(sim: &Sim) -> Vec<(AgentId, Duration)> {
    let died = |it: Entry| match it.what {
        Happened::Died(id) => Some((id, it.at)),
        _ => None,
    };
    sim.log().into_iter().filter_map(died).collect()
}

/// Where the only guard was sent, and when. The same place once more does not count.
fn flags(sim: &Sim) -> Vec<(Duration, Option<f32>)> {
    let sent = sim.commands().into_iter();
    let mut flags: Vec<_> = sent
        .filter_map(|(when, it)| match it {
            Command::FlagHero { at, .. } => Some((when, at.map(|it| it.x))),
            _ => None,
        })
        .collect();
    flags.dedup_by_key(|it| it.1);
    flags
}

fn run(sim: &Sim, defend: &Defend) -> Result<Ended> {
    let session = session(sim);
    Walker::start(&session)?.defend(&session, defend)
}

#[test]
fn only_those_who_come_near_and_those_who_strike_from_afar_are_gone_to() {
    // Both are too far away for the player to begin with them by itself
    let map = grove()
        .foe(foe(WARRIOR, 8_100.0))
        .foe(foe(TURTLE, 10_500.0))
        .foe(foe(ModelId(1), 2_500.0));
    let sim = scenario(map).player(fighter()).start();
    let [near, hunted, other] = foes(&sim)[..] else {
        panic!("three foes");
    };
    // The last one walks about, so that it does not count as somebody who would stand there for ever
    for step in 1..60 {
        sim.world(|world| {
            world.after(ms(step * 1_000), move |world| {
                world.put(other, at(2_500.0 + 200.0 * (step % 2) as f32, 900.0));
            });
        });
    }
    assert_eq!(run(&sim, &defend(60)), Ok(Ended::Done));
    let died: Vec<_> = deaths(&sim).iter().map(|it| it.0).collect();
    assert_eq!(died, [near, hunted]);
    assert!(player(&sim).position.distance_to(at(6_000.0, 900.0)) <= 300.0);
}

#[test]
fn a_hunt_is_broken_off_for_somebody_near_those_who_have_to_live() {
    let map = grove().foe(foe(TURTLE, 10_500.0).health(2_000));
    let sim = scenario(map).player(fighter()).start();
    let hunted = foes(&sim)[0];
    sim.world(|world| {
        world.after(ms(10_000), |world| world.add_foe(foe(WARRIOR, 6_400.0)));
    });
    assert_eq!(run(&sim, &defend(120)), Ok(Ended::Done));
    let died: Vec<_> = deaths(&sim).iter().map(|it| it.0).collect();
    assert_eq!(died.len(), 2);
    assert_eq!(died[1], hunted);
}

/// https://wiki.guildwars.com/wiki/Eternal_Grove: "When a turtle heads for the north entrance", those who defend it go south, and the others go north
#[test]
fn guards_take_the_place_of_the_player_while_it_hunts_on_their_side() {
    let map = grove().foe(foe(TURTLE, 10_500.0).health(600));
    let hero = Character::new().health(1_000);
    let sim = scenario(map)
        .player(fighter())
        .hero(HeroId(1), hero)
        .start();
    let guard = Guard {
        at: at(8_500.0, 900.0),
        heroes: vec![HeroIndex::new(1).unwrap()],
    };
    let hunts = Defend {
        guards: vec![guard],
        ..defend(60)
    };
    assert_eq!(run(&sim, &hunts), Ok(Ended::Done));
    let (times, flags): (Vec<_>, Vec<_>) = flags(&sim).into_iter().unzip();
    let [own, of_player] = [Some(8_500.0), Some(6_000.0)];
    assert_eq!(flags, [own, of_player, own, None]);
    let died = deaths(&sim)[0].1;
    assert!(times[1] < died && died < times[2], "{died:?} {times:?}");
}

#[test]
fn a_guard_whose_flag_was_lost_gets_it_again() {
    let hero = Character::new().health(1_000);
    let sim = scenario(grove())
        .player(fighter())
        .hero(HeroId(1), hero)
        .start();
    sim.world(|world| world.lose_next_of(1, |it| matches!(it, Command::FlagHero { .. })));
    let guard = Guard {
        at: at(8_500.0, 900.0),
        heroes: vec![HeroIndex::new(1).unwrap()],
    };
    let guarded = Defend {
        guards: vec![guard],
        ..defend(60)
    };
    let (tell, told) = mpsc::channel();
    sim.world(|world| {
        world.after(ms(50_000), move |world| {
            tell.send(world.heroes()[0].position.x).unwrap();
        });
    });
    assert_eq!(run(&sim, &guarded), Ok(Ended::Done));
    let place: f32 = told.recv().unwrap();
    assert!((place - 8_500.0).abs() < 200.0, "{place}");
}

#[test]
fn guards_leave_their_flags_to_revive_the_player() {
    let sim = scenario(grove())
        .player(fighter())
        .hero(HeroId(1), healer())
        .start();
    let guard = Guard {
        at: at(10_500.0, 900.0),
        heroes: vec![HeroIndex::new(1).unwrap()],
    };
    let guarded = Defend {
        guards: vec![guard],
        ..defend(200)
    };
    sim.world(|world| world.after(ms(30_000), |world| world.kill_player()));
    assert_eq!(run(&sim, &guarded), Ok(Ended::Done));
    assert!(!player(&sim).is_dead());
    let flags: Vec<_> = flags(&sim).into_iter().map(|it| it.1).collect();
    // At the end it is called back once more
    assert_eq!(flags, [Some(10_500.0), None, Some(10_500.0), None]);
}

#[test]
fn somebody_who_stands_still_far_away_is_gone_to_once_it_is_quiet() {
    let sim = scenario(grove().foe(foe(WARRIOR, 10_000.0)));
    let sim = sim.player(fighter()).start();
    assert_eq!(run(&sim, &defend(60)), Ok(Ended::Done));
    let died = deaths(&sim)[0].1;
    assert!(died > ms(20_000), "{died:?}");
}

#[test]
fn it_is_over_as_soon_as_the_next_ones_come() {
    let sim = scenario(grove()).player(fighter()).start();
    sim.world(|world| {
        world.after(ms(10_000), |world| world.add_foe(foe(AFFLICTED, 10_000.0)));
    });
    assert_eq!(run(&sim, &defend(600)), Ok(Ended::Done));
    let now = sim.now();
    assert!(now >= ms(10_000) && now < ms(13_000), "{now:?}");
}

#[test]
fn a_hunted_one_that_cannot_be_reached_does_not_keep_the_player_away() {
    let open = "#".repeat(60);
    let wall = ".".repeat(60);
    let behind = format!("{}{}", ".".repeat(45), "#".repeat(15));
    let lines = [
        &open, &open, &open, &wall, &wall, &wall, &wall, &wall, &wall,
    ];
    let lines: Vec<_> = lines
        .iter()
        .map(|it| it.as_str())
        .chain([&*behind, &*behind])
        .collect();
    let map = Map::explorable(FIELD, at(6_000.0, 300.0)).ground(Ground::drawn(&lines));
    let map = map.npc(Npc::at(6_200.0, 300.0).model(SINGER));
    let turtle = Foe::at(10_500.0, 2_000.0).model(TURTLE).notices(0.0);
    let sim = scenario(map.foe(turtle)).player(fighter()).start();
    sim.world(|world| {
        let near = Foe::at(6_400.0, 300.0).model(WARRIOR).notices(0.0);
        world.after(ms(90_000), |world| world.add_foe(near));
    });
    let defend = Defend {
        at: at(6_000.0, 300.0),
        ..defend(150)
    };
    assert_eq!(run(&sim, &defend), Ok(Ended::Done));
    assert_eq!(deaths(&sim).len(), 1);
    assert!(player(&sim).position.distance_to(defend.at) <= 300.0);
}
