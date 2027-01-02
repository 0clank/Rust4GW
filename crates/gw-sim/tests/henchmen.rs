//! Henchmen of the simulated game. The rules are from https://wiki.guildwars.com/wiki/Henchman

#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use gw_core::{
    AgentId, Command, Game, HeroId, HeroIndex, Instance, MapId, Member, ModelId, Position,
    Profession,
};
use gw_sim::{Character, Foe, Map, Scenario, Sim, SimSkill, ms};

const VILLAGE: MapId = MapId(249);
const HARBOUR: MapId = MapId(250);
const FIELD: MapId = MapId(238);

fn henchman(profession: Profession, level: u8) -> Character {
    Character::new().professions(profession, None).level(level)
}

/// Two outposts. Only the Monk can be hired in both.
fn world() -> Scenario {
    let start = Position::default();
    let village = Map::outpost(VILLAGE, start)
        .henchman("Taya", henchman(Profession::Monk, 3))
        .henchman("Lukas", henchman(Profession::Warrior, 3))
        .exit(Position::new(1_000.0, 0.0), FIELD, start);
    let harbour = Map::outpost(HARBOUR, start)
        .henchman("Sheena", henchman(Profession::Necromancer, 10))
        .henchman("Taya", henchman(Profession::Monk, 10));
    let hero = henchman(Profession::Mesmer, 20).skill(SimSkill::damage(1, 10));
    Scenario::new(village)
        .map(harbour)
        .map(Map::explorable(FIELD, start))
        .available(HeroId(1), hero)
}

fn send(sim: &Sim, command: Command) {
    sim.send(&command).unwrap();
    sim.sleep(ms(200));
}

fn travel(sim: &Sim, map: MapId) {
    sim.world(|world| world.change_map(map));
    sim.sleep(Duration::from_secs(5));
}

fn hired(sim: &Sim) -> Vec<(Option<Profession>, u32)> {
    let henchmen = sim.party().unwrap().henchmen;
    henchmen
        .iter()
        .map(|it| (it.profession, it.level))
        .collect()
}

#[test]
fn henchmen_come_along_and_leave_where_they_cannot_be_hired() {
    let sim = world().start();
    sim.sleep(ms(500));
    let offered = sim.henchmen().unwrap();
    assert_eq!(offered.len(), 2);
    for id in offered {
        send(&sim, Command::AddHenchman(id));
    }
    let (monk, warrior) = (Some(Profession::Monk), Some(Profession::Warrior));
    assert_eq!(hired(&sim), [(monk, 3), (warrior, 3)]);

    travel(&sim, FIELD);
    assert_eq!(hired(&sim), [(monk, 3), (warrior, 3)]);
    assert_eq!(sim.henchmen(), Ok(vec![]));

    // The level is that of the new place
    travel(&sim, HARBOUR);
    assert_eq!(hired(&sim), [(monk, 10)]);
    let there = sim.party().unwrap().henchmen[0].agent;
    assert_eq!(sim.henchmen().unwrap()[1], there);
    send(&sim, Command::KickHenchman(there));
    assert_eq!(hired(&sim), []);
}

#[test]
fn heroes_come_before_henchmen_who_take_no_orders() {
    let sim = world().start();
    sim.sleep(ms(500));
    let monk = sim.henchmen().unwrap()[0];
    send(&sim, Command::AddHenchman(monk));
    send(&sim, Command::AddHero(HeroId(1)));
    let party = sim.party().unwrap();
    assert_eq!((party.heroes.len(), party.size()), (1, 3));
    let index = |number| HeroIndex::new(number).unwrap();
    assert!(sim.skillbar(Member::Hero(index(1))).is_ok());
    assert!(sim.skillbar(Member::Hero(index(2))).is_err());

    travel(&sim, FIELD);
    let at = Some(Position::new(900.0, 0.0));
    send(&sim, Command::FlagHero { hero: index(2), at });
    send(&sim, Command::FlagHero { hero: index(1), at });
    sim.sleep(Duration::from_secs(5));
    let party = sim.party().unwrap();
    let place = |id: AgentId| sim.agent(id).unwrap().unwrap().position;
    assert!(place(party.heroes[0].agent.unwrap()).x > 800.0);
    assert!(place(party.henchmen[0].agent).x < 400.0);
    // But everybody goes to the flag of the party
    send(&sim, Command::FlagParty(at));
    sim.sleep(Duration::from_secs(5));
    assert!(place(party.henchmen[0].agent).x > 700.0);
}

#[test]
fn a_full_party_takes_nobody_and_leaving_it_sends_them_away() {
    let village = Map::outpost(VILLAGE, Position::default())
        .party_limit(2)
        .henchman("Taya", henchman(Profession::Monk, 3))
        .henchman("Lukas", henchman(Profession::Warrior, 3));
    let sim = Scenario::new(village).start();
    sim.sleep(ms(500));
    for id in sim.henchmen().unwrap() {
        send(&sim, Command::AddHenchman(id));
    }
    assert_eq!(hired(&sim), [(Some(Profession::Monk), 3)]);
    send(&sim, Command::LeaveParty);
    assert_eq!(sim.party().unwrap().size(), 1);
}

#[test]
fn henchmen_fight() {
    let fighter = henchman(Profession::Warrior, 20).skill(SimSkill::damage(1, 200));
    let village = Map::outpost(VILLAGE, Position::default()).henchman("Lukas", fighter);
    let foe = Foe::at(600.0, 0.0);
    let field = Map::explorable(FIELD, Position::default()).foe(foe);
    let sim = Scenario::new(village).map(field).start();
    sim.sleep(ms(500));
    let lukas = sim.henchmen().unwrap()[0];
    send(&sim, Command::AddHenchman(lukas));
    travel(&sim, FIELD);
    sim.sleep(Duration::from_secs(30));
    sim.world(|world| {
        assert!(
            world.foes().iter().all(|foe| foe.is_dead()),
            "{:?}",
            world.foes()
        );
    });
}

/// The village, and a field of which the game knows no more than its number until somebody goes there.
#[test]
fn a_later_map_is_read_each_time_the_party_goes_there() {
    let start = Position::default();
    let village = Map::outpost(VILLAGE, start).exit(Position::new(1_000.0, 0.0), FIELD, start);
    let times = Arc::new(AtomicUsize::new(0));
    let counted = times.clone();
    let sim = Scenario::new(village)
        .map(Map::explorable(FIELD, start).later())
        .reads_maps(move |id, instance| {
            assert_eq!((id, instance), (FIELD, Instance::Explorable));
            let time = counted.fetch_add(1, Ordering::Relaxed);
            let foe = Foe::at(4_000.0, 0.0)
                .harmless()
                .model(ModelId(100 + time as u32));
            Some(Map::explorable(FIELD, start).foe(foe))
        })
        .start();
    let foes = || {
        let agents = sim.world(|world| world.foes());
        let models = agents.iter().map(|foe| foe.model);
        models.collect::<Vec<_>>()
    };
    assert_eq!(times.load(Ordering::Relaxed), 0);
    for model in [100, 101] {
        travel(&sim, FIELD);
        assert_eq!(foes(), [ModelId(model)]);
        travel(&sim, VILLAGE);
        assert_eq!(foes(), []);
    }
    assert_eq!(times.load(Ordering::Relaxed), 2);
}

#[test]
fn a_hero_that_the_player_gets_later_can_be_taken_along() {
    let sim = world().start();
    sim.sleep(ms(500));
    let gwen = HeroId(24);
    let add = Command::AddHero(gwen);
    assert!(sim.send(&add).is_ok());
    sim.sleep(ms(200));
    assert_eq!(sim.party().unwrap().heroes.len(), 0);
    let has = Character::new().professions(Profession::Mesmer, None);
    sim.world(|world| world.gain_hero(gwen, has.clone()));
    // Only once
    sim.world(|world| world.gain_hero(gwen, has));
    send(&sim, add);
    let heroes = sim.party().unwrap().heroes;
    assert_eq!(heroes.iter().map(|it| it.hero).collect::<Vec<_>>(), [gwen]);
}
