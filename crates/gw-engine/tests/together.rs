//! Several clients in one party: inviting, meeting, following.

mod common;

use common::*;
use gw_core::*;
use gw_engine::{Following, LootRules, follow, gather};
use gw_sim::*;

const TOWN: MapId = MapId(20);
const OTHER_TOWN: MapId = MapId(21);
/// The party and the login number of the leader.
const PARTY: u32 = 77;
const LEADER: u32 = 9;

fn town(map: MapId) -> Map {
    Map::outpost(map, at(0.0, 0.0))
}

fn district(number: u32) -> ExactDistrict {
    ExactDistrict {
        region: District::German.region(),
        number,
        language: District::German.language(),
    }
}

/// The client of the leader. Its clock only goes on when a test says so.
fn leader(map: Map) -> Sim {
    Scenario::new(map)
        .map(field())
        .login_number(LEADER)
        .party_id(PARTY)
        .district(district(3))
        .start()
}

/// Follows until the game of the follower is over.
fn play(sim: &Sim, leader: &Sim) -> (Result<()>, Play) {
    let play = Play::new();
    let following = Following {
        leader,
        name: "The Leader".into(),
        rules: None,
        loot: LootRules::default(),
    };
    let result = follow(&play.session(sim), &following);
    (result, play)
}

fn sent(sim: &Sim, which: impl Fn(&Command) -> bool) -> usize {
    let commands = sim.commands();
    commands.iter().filter(|(_, sent)| which(sent)).count()
}

#[test]
fn a_follower_travels_to_its_leader_and_joins_the_party() {
    let leader = leader(town(TOWN));
    let sim = Scenario::new(town(OTHER_TOWN))
        .map(town(TOWN))
        .hero(HeroId(4), healer())
        .invited_by(PARTY)
        .at(ms(60_000), |world| world.close_client())
        .start();
    sim.world(|world| {
        world.after(ms(55_000), move |world| {
            // Without its hero, or its party could be the larger one
            assert_eq!(world.heroes(), []);
        });
    });
    let (result, _) = play(&sim, &leader);
    assert_eq!(result, Err(Error::GameClosed));

    let travel = Command::Travel {
        map: TOWN,
        region: district(3).region,
        number: 3,
        language: district(3).language,
    };
    assert_eq!(sent(&sim, |command| *command == travel), 1);
    // Once it is in the party, it accepts nothing more
    assert_eq!(sent(&sim, |c| *c == Command::AcceptInvite(PARTY)), 1);
    assert_eq!(leader.commands(), []);
}

#[test]
fn a_follower_keeps_accepting_until_the_invitation_counts() {
    let leader = leader(town(TOWN));
    let sim = Scenario::new(town(TOWN))
        .district(district(3))
        .at(ms(20_000), |world| world.close_client())
        .start();
    play(&sim, &leader).0.unwrap_err();
    let accepted = sent(&sim, |c| *c == Command::AcceptInvite(PARTY));
    assert!((5..=7).contains(&accepted), "{accepted}");
    assert_eq!(sent(&sim, |c| matches!(c, Command::Travel { .. })), 0);
}

/// The follower and its leader in an area, at the same place.
fn outside(map: Map) -> Scenario {
    Scenario::new(map)
        .party_id(PARTY)
        .at(ms(60_000), |world| world.close_client())
}

#[test]
fn a_follower_walks_behind_its_leader_and_not_behind_others() {
    // The first companion has the login number 2, the second one 3
    let map = || {
        field()
            .companion([at(-100.0, 0.0), at(-5_000.0, 0.0)])
            .companion([at(100.0, 0.0), at(3_000.0, 0.0)])
    };
    let leader = Scenario::new(field())
        .login_number(3)
        .party_id(PARTY)
        .start();
    let sim = outside(map()).start();
    let (_, play) = play(&sim, &leader);
    let walked = sim
        .commands()
        .into_iter()
        .filter_map(|(_, sent)| match sent {
            Command::FollowPlayer(id) => Some(id),
            _ => None,
        });
    let mut walked: Vec<_> = walked.collect();
    assert!(walked.len() > 20);
    walked.dedup();
    let ids: Vec<_> = sim.world(|world| {
        let companions = world.companions();
        companions
            .iter()
            .map(|agent| (agent.login_number, agent.id))
            .collect()
    });
    let expected = ids.iter().find(|(number, _)| *number == 3).unwrap().1;
    assert_eq!(walked, [expected]);
    // So that the leader can go back alone
    assert_eq!(sent(&sim, |c| *c == Command::Resign), 1);
    assert_eq!(play.messages_with("Resigning").len(), 1);
}

#[test]
fn a_leader_out_of_sight_is_followed_by_its_position() {
    let leader = Scenario::new(Map::explorable(FIELD, at(9_000.0, 500.0)))
        .login_number(LEADER)
        .party_id(PARTY)
        .start();
    let sim = outside(field()).start();
    play(&sim, &leader).0.unwrap_err();
    let player = Command::Move(at(9_000.0, 500.0));
    assert!(sent(&sim, |command| *command == player) > 20);
}

#[test]
fn a_follower_fights_near_the_leader_and_leaves_far_foes() {
    let near = || Foe::at(800.0, 0.0).health(100);
    let far = || Foe::at(-3_000.0, 0.0).health(100);
    let leader = Scenario::new(field())
        .login_number(2)
        .party_id(PARTY)
        .start();
    let fighter = Character::new().skill(SimSkill::damage(39, 90).recharge(ms(2_000)));
    let sim = outside(field().companion([at(0.0, 0.0)]).foe(near()).foe(far()))
        .player(fighter)
        .start();
    let dead = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = dead.clone();
    sim.world(|world| {
        world.after(ms(58_000), move |world| {
            let foes = world.foes();
            *seen.lock().unwrap() = foes.iter().map(Agent::is_dead).collect();
        });
    });
    play(&sim, &leader).0.unwrap_err();
    // The dead one is gone from the map by then
    assert_eq!(*dead.lock().unwrap(), [false]);
    // The leader decides what the party attacks
    assert_eq!(sent(&sim, |c| matches!(c, Command::CallTarget(_))), 0);
}

#[test]
fn a_dead_follower_waits_while_the_others_live() {
    let leader = Scenario::new(field())
        .login_number(2)
        .party_id(PARTY)
        .start();
    let foe = Foe::at(300.0, 0.0).health(5_000).damage(400);
    let sim = outside(field().companion([at(0.0, 0.0)]).foe(foe)).start();
    let (result, _) = play(&sim, &leader);
    // Neither wiped nor given up
    assert_eq!(result, Err(Error::GameClosed));
}

#[test]
fn the_end_of_the_leader_is_not_taken_for_the_own_one() {
    let leader = leader(town(TOWN));
    leader.world(|world| world.close_client());
    let sim = Scenario::new(town(TOWN)).start();
    let (result, _) = play(&sim, &leader);
    assert!(matches!(result, Err(Error::Failed(why)) if why.contains("The Leader")));
}

#[test]
fn a_follower_gives_up_when_the_leader_stays_away() {
    let leader = leader(field());
    let sim = Scenario::new(town(TOWN)).start();
    let (result, _) = play(&sim, &leader);
    assert!(matches!(result, Err(Error::Failed(_))), "{result:?}");
    // Follower.py: LIMIT_IN_OUTPOST
    let minutes = Play::new().session(&sim).now().as_secs() / 60;
    assert_eq!(minutes, 30);
}

#[test]
fn stop_ends_a_follower() {
    let leader = leader(town(TOWN));
    let play = Play::new();
    let control = play.control.clone();
    let sim = Scenario::new(town(TOWN))
        .at(ms(5_000), move |_| control.stop())
        .start();
    let following = Following {
        leader: &leader,
        name: String::new(),
        rules: None,
        loot: LootRules::default(),
    };
    assert_eq!(follow(&play.session(&sim), &following), Err(Error::Stopped));
}

fn is_invite(command: &Command) -> bool {
    matches!(command, Command::Invite(_))
}

#[test]
fn everyone_is_invited_until_the_party_is_complete() {
    let sim = Scenario::new(town(TOWN))
        .friend("One")
        .friend("Two")
        .start();
    sim.world(|world| world.lose_next_of(1, is_invite));
    let names = ["One".to_owned(), "Two".to_owned()];
    let play = Play::new();
    let session = play.session(&sim);
    gather(&session, &names).unwrap();
    assert_eq!(session.party().unwrap().players, 3);
    // Everyone is there already
    let before = sent(&sim, is_invite);
    gather(&session, &names).unwrap();
    assert_eq!(sent(&sim, is_invite), before);
}

#[test]
fn heroes_make_room_only_if_it_is_needed() {
    let with_heroes = |count| {
        let mut scenario = Scenario::new(town(TOWN)).friend("One");
        for hero in 1..=count {
            scenario = scenario.hero(HeroId(hero), healer());
        }
        let sim = scenario.start();
        let play = Play::new();
        let session = play.session(&sim);
        gather(&session, &["One".to_owned()]).unwrap();
        session.party().unwrap().heroes.len()
    };
    // 8 places: the player, the friend and 6 heroes
    assert_eq!((with_heroes(6), with_heroes(7)), (6, 0));
}

#[test]
fn somebody_who_does_not_come_is_an_error() {
    let sim = Scenario::new(town(TOWN)).start();
    let play = Play::new();
    let result = gather(&play.session(&sim), &["Nobody".to_owned()]);
    assert!(matches!(result, Err(Error::Failed(why)) if why.contains("Nobody")));
}
