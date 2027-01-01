//! Who stands in whose way, by <https://wiki.guildwars.com/wiki/Body_block>. The distances are from the recordings.

#![allow(clippy::unwrap_used)]

use gw_core::*;
use gw_sim::fight::{Aim, Deed, Does, Fighter, SkillKind, Spirit, To};
use gw_sim::mission::Mission;
use gw_sim::*;

/// The middles of two bodies cannot be closer than this. A bit is left for rounding.
const TOUCHING: f32 = 80.0;
const ROUNDING: f32 = 1.0;

fn at(x: f32, y: f32) -> Position {
    Position::new(x, y)
}

fn field() -> Map {
    Map::explorable(MapId(1), at(0.0, 0.0))
}

fn post(x: f32, y: f32) -> Foe {
    Foe::at(x, y).health(10_000).notices(0.0)
}

/// Sends the player there, and gives how near it comes to the first foe or to `other` in this time.
fn nearest(sim: &Sim, to: Position, milliseconds: u64, other: Option<Position>) -> f32 {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.send(Command::Move(to)).unwrap();
    let distances = (0..milliseconds / 10).map(|_| {
        session.sleep(ms(10)).unwrap();
        sim.world(|world| {
            let other = other.unwrap_or_else(|| world.foes()[0].position);
            player(world).distance_to(other)
        })
    });
    distances.fold(f32::MAX, f32::min)
}

fn player(world: &mut World) -> Position {
    world.player().unwrap().position
}

#[test]
fn the_player_goes_around_a_foe_without_getting_slower() {
    // Far from the middle of a map, places are less exact
    for middle in [0.0, 21_500.0] {
        let map = Map::explorable(MapId(1), at(middle, middle));
        let sim = Scenario::new(map.foe(post(middle + 480.0, middle + 150.0))).start();
        let goal = at(middle + 1_000.0, middle + 300.0);
        // 1,044 straight on take 3.6 s. Around half a circle at most it is 91 more, or 0.32 s
        let near = nearest(&sim, goal, 4_000, None);
        assert!(
            (TOUCHING - ROUNDING..TOUCHING + 10.0).contains(&near),
            "{near}"
        );
        let left = sim.world(player).distance_to(goal);
        assert!(left < 5.0, "{left}");
    }
}

#[test]
fn a_ring_of_foes_holds_the_player_and_a_gap_lets_it_out() {
    let ends = |foes: std::ops::Range<u8>| {
        let ring = foes.map(|number| {
            let angle = f32::from(number) * std::f32::consts::TAU / 8.0;
            let place = at(0.0, 0.0).towards(angle, 150.0);
            post(place.x, place.y)
        });
        let sim = Scenario::new(ring.fold(field(), Map::foe)).start();
        nearest(&sim, at(1_000.0, 0.0), 8_000, None);
        sim.world(player).distance_to(at(0.0, 0.0))
    };
    // Eight stand 115 apart, so nobody fits through
    let held = ends(0..8);
    assert!(held < 150.0, "{held}");
    // Without two of them there is a way out, 300 wide and not on the side of the goal
    let out = ends(0..6);
    assert!(out > 900.0, "{out}");
    // Neither side of the one in front leads out, but the way along all of them does
    let out = ends(5..12);
    assert!(out > 900.0, "{out}");
}

#[test]
fn whoever_wants_to_a_taken_place_waits_beside_it() {
    let map = field().foe(post(500.0, 0.0)).foe(post(600.0, 0.0));
    let sim = Scenario::new(map).start();
    // Behind the first foe is no room because of the second one
    nearest(&sim, at(520.0, 0.0), 4_000, None);
    let before = sim.world(player);
    nearest(&sim, at(520.0, 0.0), 1_500, None);
    assert!(sim.world(player).distance_to(before) < 1.0);
    assert!(before.distance_to(at(520.0, 0.0)) < 2.0 * TOUCHING);
}

#[test]
fn nobody_fits_between_a_foe_and_a_wall() {
    // In a street 200 wide a foe in the middle leaves 100 on each side, and two foes leave nothing
    let ends = |foes: Vec<Foe>| {
        let ground = Ground::drawn(&["##########"]);
        let map = Map::explorable(MapId(1), at(100.0, 100.0)).ground(ground);
        let sim = Scenario::new(foes.into_iter().fold(map, Map::foe)).start();
        nearest(&sim, at(1_500.0, 100.0), 8_000, None);
        sim.world(player).x
    };
    let past = ends(vec![post(800.0, 101.0)]);
    assert!(past > 1_400.0, "{past}");
    let held = ends(vec![post(800.0, 50.0), post(800.0, 150.0)]);
    assert!(held < 800.0, "{held}");
}

#[test]
fn foes_have_to_go_around_the_player_but_not_around_each_other() {
    let walker = || post(-500.0, 1.0).patrols(290.0, [at(500.0, 1.0), at(-500.0, 1.0)]);
    let near = |map: Map, other: fn(&mut World) -> Position| {
        let sim = Scenario::new(map).start();
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let distances = (0..400).map(|_| {
            session.sleep(ms(10)).unwrap();
            sim.world(|world| world.foes()[0].position.distance_to(other(world)))
        });
        distances.fold(f32::MAX, f32::min)
    };
    assert!(near(field().foe(walker()), player) > TOUCHING - ROUNDING);
    let far = Map::explorable(MapId(1), at(0.0, 3_000.0));
    let two = far.foe(walker()).foe(post(0.0, 1.0));
    assert!(near(two, |world| world.foes()[1].position) < 5.0);
    // Unless they are enemies, as Luxons and Kurzicks
    let far = Map::explorable(MapId(1), at(0.0, 3_000.0));
    let enemies = far
        .foe(walker().camp(2, [3]))
        .foe(post(0.0, 1.0).camp(3, [2]));
    assert!(near(enemies, |world| world.foes()[1].position) > TOUCHING - ROUNDING);
}

#[test]
fn a_dead_foe_is_not_in_the_way() {
    let sim = Scenario::new(field().foe(post(500.0, 0.0))).start();
    sim.world(|world| {
        let id = world.foes()[0].id;
        world.kill(id);
    });
    assert!(nearest(&sim, at(1_000.0, 0.0), 3_600, None) < 5.0);
}

#[test]
fn an_npc_is_in_the_way_only_outside_of_outposts() {
    let near = |map: Map| {
        let sim = Scenario::new(map.npc(Npc::at(500.0, 0.0))).start();
        nearest(&sim, at(1_000.0, 0.0), 3_900, Some(at(500.0, 0.0)))
    };
    assert!(near(field()) > TOUCHING - ROUNDING);
    assert!(near(Map::outpost(MapId(1), at(0.0, 0.0))) < 5.0);
}

/// Also from the recordings: about 5,700 times somebody walked through a spirit of the party, and foes never did.
#[test]
fn a_spirit_is_in_the_way_of_foes_and_not_of_its_own_party() {
    let spirit = Spirit::new(10, std::time::Duration::from_secs(60));
    let deed = Deed::new(Does::Summon(spirit), To::Own);
    let summon = SimSkill::new(1, Effect::Nothing).activation(ms(0));
    let summon = summon.does(SkillKind::Spell, Aim::Own, [deed]);
    let fighter = || Fighter::new(20);
    let character = Character::new().energy(50).fighter(fighter()).skill(summon);
    let walker = post(-500.0, 0.0).patrols(290.0, [at(500.0, 0.0), at(-500.0, 0.0)]);
    let map = field().foe(walker.fighter(fighter()));
    let sim = Scenario::new(map).player(character).start();
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    let slot = SkillSlot::new(1).unwrap();
    session
        .send(Command::UseSkill { slot, target: None })
        .unwrap();
    session.sleep(ms(500)).unwrap();
    let place = sim.world(|world| {
        let mut all = world.fighting().into_iter();
        let spirit = all.find(|(who, ..)| *who == Who::Spirit).unwrap();
        spirit.2.position
    });
    // From one side of it to the other
    assert!(nearest(&sim, at(2.0 * place.x, 2.0 * place.y), 1_000, Some(place)) < 5.0);
    nearest(&sim, at(0.0, 2_000.0), 1, None);
    let distances = (0..500).map(|_| {
        session.sleep(ms(10)).unwrap();
        sim.world(|world| world.foes()[0].position.distance_to(place))
    });
    let near = distances.fold(f32::MAX, f32::min);
    assert!((TOUCHING - ROUNDING..200.0).contains(&near), "{near}");
}

/// Two streets are joined only at their left end, 3,000 away. The third hero stands ahead and left of the player, here behind the wall.
/// Recorded heroes went to the place of the player itself then.
#[test]
fn heroes_do_not_walk_around_a_wall_to_stand_beside_the_player() {
    let ground = Ground::drawn(&["####################", "#", "####################"]);
    let map = Map::explorable(MapId(1), at(3_000.0, 50.0)).ground(ground);
    let map = map.foe(post(100.0, 100.0));
    let hero = || Character::new().fighter(Fighter::new(20));
    let mut scenario = Scenario::new(map).player(hero());
    for number in 1..=3 {
        scenario = scenario.hero(HeroId(number), hero());
    }
    let sim = scenario.start();
    nearest(&sim, at(3_145.0, 195.0), 3_000, None);
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    let hero = session.party().unwrap().heroes[2].agent.unwrap();
    for _ in 0..60 {
        session.sleep(ms(200)).unwrap();
        let place = session.agent(hero).unwrap().unwrap().position;
        let away = sim.world(player).distance_to(place);
        assert!(away < 300.0, "{away}");
    }
    let place = session.agent(hero).unwrap().unwrap().position;
    let away = sim.world(player).distance_to(place);
    assert!(away < 30.0, "{away}");
}

/// As in Arborstone at -8809, 3594, where Danika went below the bridge to the foes while the player walked on it.
#[test]
fn whoever_goes_along_follows_the_player_onto_a_bridge_and_not_below_it() {
    let ground = Ground::drawn(&["####################", "#", "####################"])
        .plane(&[".............###", ".............###", ""])
        .joined((0, at(2_900.0, 200.0)), (1, at(2_900.0, 200.0)));
    let follower = Summoned::new(Fighter::new(20), 480, 1_200.0);
    let follower = MapAlly::new(follower, at(2_900.0, 100.0)).goes_along();
    let map = Map::explorable(MapId(1), at(2_900.0, 50.0)).ground(ground);
    let map = map
        .ally(follower)
        .mission(Mission::new().allies_follow(200.0, 100.0));
    let sim = Scenario::new(map).player(Character::new()).start();
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    let follower = |agents: Vec<Agent>| agents.into_iter().find(|it| it.id != AgentId(1)).unwrap();
    for turn in 0..20 {
        let y = if turn % 2 == 0 { 590.0 } else { 300.0 };
        nearest(&sim, at(2_900.0, y), 900, Some(at(0.0, 0.0)));
        let follower = follower(session.agents().unwrap());
        let is_under = follower.position.y > 400.0 && follower.plane == 0;
        assert!(
            !is_under && follower.position.x > 2_500.0,
            "{:?}",
            follower.position
        );
    }
}

/// The street under the bridge is reached only at the left end. As in Wajjun Bazaar at 15436, 5074, where the heroes went down there
/// while the player was on the bridge, and let it die alone.
#[test]
fn heroes_go_with_the_player_onto_a_bridge_and_not_below_it() {
    let street = "####################";
    let bridge = ".............###";
    // The player is sent to the far side of the street, because a point above the street would mean the street
    let ground = Ground::drawn(&["", street, "#", street])
        .plane(&[bridge, bridge, bridge, ""])
        .joined((0, at(2_900.0, 200.0)), (1, at(2_900.0, 200.0)));
    let map = Map::explorable(MapId(1), at(2_900.0, 50.0)).ground(ground);
    let hero = || Character::new().fighter(Fighter::new(20));
    let mut scenario = Scenario::new(map.foe(post(100.0, 100.0))).player(hero());
    for number in 1..=3 {
        scenario = scenario.hero(HeroId(number), hero());
    }
    let sim = scenario.start();
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    for _ in 0..10 {
        nearest(&sim, at(2_900.0, 650.0), 500, None);
        for hero in session.party().unwrap().heroes {
            let hero = session.agent(hero.agent.unwrap()).unwrap().unwrap();
            let away = sim.world(player).distance_to(hero.position);
            assert!(away < 400.0, "{away}, {:?}", hero.position);
            let is_under = hero.position.y > 400.0 && hero.plane == 0;
            assert!(!is_under, "{:?}", hero.position);
        }
    }
    assert_eq!(session.player().unwrap().plane, 1);
}

/// In Unwaking Waters the party comes in on a way down that lies over other ground. The heroes came in on the ground below it, and were not
/// with the player for the first fights.
#[test]
fn heroes_come_in_and_are_revived_on_the_bridge_with_the_player() {
    let street = "####################";
    let bridge = ".............###";
    let ground = || {
        Ground::drawn(&["", street, "#", street])
            .plane(&[bridge, bridge, bridge, ""])
            .joined((0, at(2_900.0, 200.0)), (1, at(2_900.0, 200.0)))
    };
    let on_bridge = at(2_900.0, 700.0);
    let planes = |entry: Position, dies: bool| {
        let map = Map::explorable(MapId(1), entry).ground(ground());
        let mut scenario = Scenario::new(map.shrine(on_bridge));
        for number in 1..=7 {
            scenario = scenario.hero(HeroId(number), Character::new());
        }
        let sim = scenario.start();
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        if dies {
            sim.world(|world| world.kill_party());
            // It is there again after 10 s
            session.sleep(ms(11_000)).unwrap();
            assert!(!session.player().unwrap().is_dead());
        }
        let heroes = session.party().unwrap().heroes.into_iter();
        let heroes = heroes.map(|hero| session.agent(hero.agent.unwrap()).unwrap().unwrap());
        heroes.map(|hero| hero.plane).collect::<Vec<_>>()
    };
    assert_eq!(planes(on_bridge, false), [1; 7]);
    assert_eq!(planes(at(100.0, 100.0), true), [1; 7]);
}

/// On the bridge near 9300, -12000 in Gyala Hatchery the player was sent to a point 5 beside the lower ground, turned round and went there.
/// On the one near -3660, 6140 in The Eternal Grove it was 33 beside it.
#[test]
fn the_player_goes_below_a_bridge_for_a_point_close_to_the_lower_ground() {
    let street = "####################";
    let bridge = ".............###";
    let goes_to = |to: Position| {
        let ground = Ground::drawn(&["", street, "#", street])
            .plane(&[bridge, bridge, bridge, ""])
            .joined((0, at(2_900.0, 200.0)), (1, at(2_900.0, 200.0)));
        let map = Map::explorable(MapId(1), at(2_900.0, 150.0)).ground(ground);
        let sim = Scenario::new(map).player(Character::new()).start();
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        session.send(Command::Move(to)).unwrap();
        session.sleep(ms(3_000)).unwrap();
        session.player().unwrap()
    };
    // The upper street begins at y = 400
    let far = goes_to(at(2_900.0, 340.0));
    assert!(far.plane == 1 && far.position.x == 2_900.0, "{far:?}");
    for y in [367.0, 395.0] {
        let close = goes_to(at(2_900.0, y));
        assert!(close.plane == 0 && close.position.x < 2_500.0, "{close:?}");
    }
}

/// In The Eternal Grove the player was told to go to a point of a bridge 1,050 to 1,350 away, from beside the place where that begins near
/// 5500, -2270. It went straight ahead and stood at the wall. To points that were not so far it went around walls.
#[test]
fn the_player_finds_its_way_around_a_wall_to_a_near_bridge_but_not_to_a_far_one() {
    let goes_to = |x: f32| {
        let ground = Ground::drawn(&["##", "##", "##", "##"])
            .plane(&["..##########", "", "", ""])
            .joined((0, at(350.0, 700.0)), (1, at(450.0, 700.0)));
        let map = Map::explorable(MapId(1), at(300.0, 100.0)).ground(ground);
        let sim = Scenario::new(map).player(Character::new()).start();
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        session.send(Command::Move(at(x, 700.0))).unwrap();
        session.sleep(ms(8_000)).unwrap();
        session.player().unwrap()
    };
    let near = goes_to(700.0);
    assert!(
        near.plane == 1 && near.position.distance_to(at(700.0, 700.0)) <= 1.0,
        "{near:?}"
    );
    // Straight ahead is the wall at x = 400
    let far = goes_to(1_500.0);
    assert!(far.plane == 0 && far.position.y < 200.0, "{far:?}");
}

/// The bot for The Eternal Grove waited at 7136, 7510 up on the roots of a tree, where two pieces of the ground meet, and the player ran
/// through that point and back for minutes. In Minister Cho's Estate it stopped within a piece of raised ground, at 4524, -5660.
#[test]
fn the_player_runs_past_a_point_where_two_pieces_of_raised_ground_meet() {
    // Each line of the drawing is a piece, 200 high
    let ground = Ground::drawn(&["", "", "", "", "####"])
        .plane(&["####", "####", "####", "####", ""])
        .joined((0, at(100.0, 150.0)), (1, at(100.0, 250.0)));
    let walks = |to: Position| {
        let map = Map::explorable(MapId(1), at(100.0, 100.0)).ground(ground.clone());
        let sim = Scenario::new(map).player(Character::new()).start();
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        session.send(Command::Move(to)).unwrap();
        let far = (0..200).map(|_| {
            session.sleep(ms(50)).unwrap();
            session.player().unwrap().position.distance_to(to)
        });
        far.collect::<Vec<_>>()
    };
    let (within, between) = (walks(at(100.0, 500.0)), walks(at(100.0, 600.0)));
    let gets_there = |far: &[f32]| far.iter().position(|far| *far < 10.0).unwrap();
    assert!(within[gets_there(&within)..].iter().all(|far| *far < 10.0));
    let after = &between[gets_there(&between)..];
    assert!(after.iter().any(|far| *far > 50.0), "{after:?}");
    let back = after.iter().rposition(|far| *far < 10.0).unwrap();
    assert!(after[..back].iter().any(|far| *far > 50.0), "{after:?}");
}

/// In Nahpui Quarter a way past a corner of the bridge near -8140, 6390 led one unit beside its edge. From there the player fell down to
/// the ground below, and fought there without its party.
#[test]
fn nobody_falls_through_the_edge_of_a_bridge() {
    let street = "####################";
    let bridge = ".............###";
    let ground = Ground::drawn(&["", street, "#", street])
        .plane(&[bridge, bridge, bridge, ""])
        .joined((0, at(2_900.0, 200.0)), (1, at(2_900.0, 200.0)));
    // From the street to the player it is a way of more than 5,000
    let map = Map::explorable(MapId(1), at(2_900.0, 150.0)).ground(ground);
    let foe = Foe::at(2_599.0, 500.0).plane(1).fighter(Fighter::new(20));
    let sim = Scenario::new(map.foe(foe)).player(Character::new()).start();
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    session.sleep(ms(4_000)).unwrap();
    let foe = sim.world(|world| world.foes()[0].position);
    assert!(foe.distance_to(sim.world(player)) < 200.0, "{foe:?}");
}
