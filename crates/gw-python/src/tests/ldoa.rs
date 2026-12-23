//! Follower and LDOA, as in `farms`. LDOA is the title for a character that gets to level 20 before the Searing.

use super::farms::bot;
use super::*;

// Follower

const FOLLOWER: &str = "utilities/follower";
const CHEST: u32 = 4582;

/// The leader walks east past a group of foes and a chest, and stays at 4000.
fn journey(more: impl FnOnce(Map) -> Map) -> Map {
    let way = [at(100., 0.), at(1_500., 0.), at(4_000., 0.)];
    let foe = Foe::at(4_500., 0.)
        .health(100)
        .damage(1)
        .drops(Stuff::gold(10));
    more(field().companion(way).group(3, foe))
}

/// Begins in the outpost. The leader takes the party out after 10 s.
fn party(map: Map) -> Scenario {
    let fighter = Character::new()
        .health(3_000)
        .skill(SimSkill::damage(39, 100));
    scenario(map)
        .player(fighter)
        .carries(Stuff::lockpicks(5))
        .at(ms(10_000), |world| world.change_map(FIELD))
}

fn count(sim: &Sim, which: impl Fn(&Command) -> bool) -> usize {
    let commands = sim.commands();
    commands.iter().filter(|(_, one)| which(one)).count()
}

fn follows(command: &Command) -> bool {
    matches!(command, Command::FollowPlayer(_))
}

/// Plays until stop is pressed at this time. The follower has no other end.
fn play_until(name: &str, time: u64, scenario: Scenario) -> Sim {
    let control = Control::new();
    let button = control.clone();
    let sim = scenario.at(ms(time), move |_| button.stop()).start();
    let run = play_with(&bot(name), &sim, control);
    let said = run.messages(Level::Error);
    assert_eq!(run.result, Err(Error::Stopped), "{said:?}");
    assert!(now(&sim) < ms(time + 1_000), "{:?}", now(&sim));
    sim
}

#[test]
fn the_follower_goes_where_the_leader_goes_and_fights_and_loots_there() {
    let map = journey(|map| map.chest(at(4_000., 600.), CHEST, [Stuff::gold(100)]));
    let sim = play_until(FOLLOWER, 90_000, party(map));
    assert!(sim.world(|world| world.foes().iter().all(|foe| foe.is_dead())));
    assert_eq!(sim.world(|world| world.gold().carried), 130);
    let me = sim.world(|world| world.player()).unwrap().position;
    assert!(me.distance_to(at(4_000., 0.)) < 300., "{me:?}");
    // Once in the area, and not in the outpost
    assert_eq!(count(&sim, |one| *one == Command::Resign), 1);
    assert!(count(&sim, follows) > 20);
    // Targets are the business of the leader
    assert_eq!(count(&sim, |one| matches!(one, Command::CallTarget(_))), 0);
}

#[test]
fn the_follower_leaves_a_fight_when_the_leader_goes_on() {
    // Nobody gets this one down
    let map = field()
        .companion([at(100., 0.)])
        .foe(Foe::at(700., 0.).health(1_000_000).damage(1));
    let scenario = party(map).at(ms(30_000), |world| {
        let leader = world.companions()[0].id;
        world.send_companion(leader, Some(at(0., 6_000.)));
    });
    let sim = play_until(FOLLOWER, 70_000, scenario);
    let me = sim.world(|world| world.player()).unwrap().position;
    assert!(me.y > 5_500., "{me:?}");
}

#[test]
fn the_follower_goes_on_after_dying_and_on_the_next_map() {
    let back = party(journey(|map| map))
        .at(ms(20_000), |world| world.kill_player())
        .at(ms(40_000), |world| world.change_map(GATE))
        .at(ms(60_000), |world| world.change_map(FIELD));
    let sim = play_until(FOLLOWER, 120_000, back);
    assert_eq!(count(&sim, |one| *one == Command::Resign), 2);
    assert!(sim.world(|world| world.foes().iter().all(|foe| foe.is_dead())));
}

#[test]
fn the_follower_gives_up_when_there_is_nobody() {
    let sim = scenario(field()).start();
    let run = play_on(&bot(FOLLOWER), &sim);
    assert!(run.error().contains("nobody to follow for 30 minutes"));
    assert!(now(&sim) < ms(31 * 60_000));

    // Alone in the area: it must not resign, which would end it for the player
    let sim = Scenario::new(field()).start();
    let run = play_on(&bot(FOLLOWER), &sim);
    assert!(run.error().contains("nobody to follow for 10 minutes"));
    assert_eq!(sim.commands(), []);

    // The leader has left the game
    let gone = Scenario::new(field().companion([at(100., 0.)])).at(ms(20_000), |world| {
        let leader = world.companions()[0].id;
        world.send_companion(leader, None);
    });
    let sim = gone.start();
    let run = play_on(&bot(FOLLOWER), &sim);
    let error = run.error();
    assert!(error.contains("the leader to come back"), "{error}");
    assert!(now(&sim) < ms(11 * 60_000));
    // It stays where it is, also at the end
    assert_eq!(map_of(&sim), FIELD);
}

#[test]
fn the_follower_stops_at_any_moment() {
    for time in [2_000, 10_500, 12_000, 16_000, 25_000, 32_000, 45_000] {
        play_until(FOLLOWER, time, party(journey(|map| map)));
    }
}
