//! Items, chests, effects and gold of the simulated game.

#![allow(clippy::unwrap_used)]

use gw_core::*;
use gw_sim::*;

const CUPCAKE: ModelId = ModelId(22269);
const CUPCAKE_EFFECT: SkillId = SkillId(1945);
const SWORD: ModelId = ModelId(399);
const CHEST: u32 = 8141;

fn at(x: f32) -> Position {
    Position::new(x, 0.0)
}

fn field() -> Map {
    Map::explorable(MapId(2), at(0.0))
}

fn session(sim: &Sim) -> Session<'_> {
    Session::new(sim, Control::new(), 1, |_| {})
}

fn agent_of(sim: &Sim, model: ModelId) -> AgentId {
    let items = sim.world(|world| world.items_on_ground());
    let item = items.iter().find(|item| item.model == model);
    item.unwrap().agent.unwrap()
}

fn refused(sim: &Sim) -> Vec<&'static str> {
    let log = sim.log().into_iter();
    log.filter_map(|entry| match entry.what {
        Happened::Refused { reason, .. } => Some(reason),
        _ => None,
    })
    .collect()
}

#[test]
fn stacks_go_together_and_a_full_bag_takes_nothing_else() {
    let field = field()
        .item(at(500.0), Stuff::new(CUPCAKE).stack(3))
        .item(at(500.0), Stuff::new(SWORD))
        .item(at(500.0), Stuff::gold(120));
    let sim = Scenario::new(field)
        .bag(BagIndex::new(1).unwrap(), 1)
        .carries(Stuff::new(CUPCAKE).stack(5))
        .start();
    let session = session(&sim);
    for model in [CUPCAKE, SWORD, ModelId(2511)] {
        let agent = agent_of(&sim, model);
        session.send(Command::PickUp(agent)).unwrap();
        session.sleep(ms(3_000)).unwrap();
    }
    assert_eq!(sim.world(|world| world.carried(CUPCAKE)), 8);
    assert_eq!(session.gold().unwrap().carried, 120);
    assert_eq!(refused(&sim), ["the bags are full"]);
    assert_eq!(sim.world(|world| world.items_on_ground()).len(), 1);
}

#[test]
fn an_item_of_someone_else_stays_where_it_is() {
    let field = field().item_of(AgentId(99), at(0.0), Stuff::new(SWORD));
    let sim = Scenario::new(field).start();
    let session = session(&sim);
    let agent = agent_of(&sim, SWORD);
    session.send(Command::PickUp(agent)).unwrap();
    session.sleep(ms(1_000)).unwrap();
    assert_eq!(refused(&sim), ["the item belongs to someone else"]);
    assert!(session.item_on_ground(agent).unwrap().is_some());
}

/// Recorded: whoever has come to an item has it after about half a second, and stands there for a second in all.
#[test]
fn picking_something_up_takes_time() {
    let field = field().item(at(0.0), Stuff::new(SWORD));
    let sim = Scenario::new(field).start();
    let session = session(&sim);
    session
        .send(Command::PickUp(agent_of(&sim, SWORD)))
        .unwrap();
    let place = || sim.world(|world| world.player().unwrap().position);
    let start = place();
    session.sleep(ms(400)).unwrap();
    assert_eq!(sim.world(|world| world.carried(SWORD)), 0);
    session.sleep(ms(200)).unwrap();
    assert_eq!(sim.world(|world| world.carried(SWORD)), 1);
    session.send(Command::Move(at(500.0))).unwrap();
    session.sleep(ms(50)).unwrap();
    assert_eq!(place(), start);
    session.sleep(ms(400)).unwrap();
    assert_ne!(place(), start);
}

/// In a recording of Boreas Seabed the player took the Spear of Archemorus from a pedestal on which nobody can walk, from 55 away.
#[test]
fn something_that_lies_where_nobody_can_walk_is_picked_up_from_beside_it() {
    let is_taken = |away: f32| {
        // The ground ends at 1,000
        let map = Map::explorable(MapId(2), Position::new(300.0, 100.0))
            .ground(Ground::drawn(&["#####"]))
            .item(Position::new(1_000.0 + away, 100.0), Stuff::new(SWORD));
        let sim = Scenario::new(map).start();
        let session = session(&sim);
        session
            .send(Command::PickUp(agent_of(&sim, SWORD)))
            .unwrap();
        session.sleep(ms(6_000)).unwrap();
        sim.world(|world| world.carried(SWORD)) == 1
    };
    assert!(is_taken(55.0));
    assert!(!is_taken(150.0));
}

#[test]
fn a_chest_opens_once_and_only_with_a_lockpick() {
    let start = |count| {
        let field = field().chest(at(600.0), CHEST, [Stuff::new(SWORD)]);
        let mut scenario = Scenario::new(field);
        if count > 0 {
            scenario = scenario.carries(Stuff::lockpicks(count));
        }
        scenario.start()
    };
    for (count, expected) in [
        (0, vec!["there is no lockpick"; 2]),
        (2, vec!["the chest is open already"]),
    ] {
        let sim = start(count);
        let session = session(&sim);
        let agents = session.agents().unwrap();
        let chest = agents.iter().find(|agent| agent.gadget == CHEST).unwrap();
        session.send(Command::GoToObject(chest.id)).unwrap();
        session.sleep(ms(3_000)).unwrap();
        for _ in 0..2 {
            session.send(Command::OpenChest).unwrap();
            session.sleep(ms(500)).unwrap();
        }
        assert_eq!(refused(&sim), expected);
        let opened = usize::from(count > 0);
        assert_eq!(sim.world(|world| world.items_on_ground()).len(), opened);
        let left = sim.world(|world| world.carried(ModelId(22751)));
        assert_eq!(left, count.saturating_sub(1));
    }
}

#[test]
fn an_item_gives_an_effect_until_its_time_is_over() {
    let cupcakes = Stuff::new(CUPCAKE)
        .stack(2)
        .effect(CUPCAKE_EFFECT, ms(5_000));
    let sim = Scenario::new(field()).carries(cupcakes).start();
    let session = session(&sim);
    let bag = session.bag(BagIndex::new(1).unwrap()).unwrap().unwrap();
    session.send(Command::UseItem(bag.items[0].1.id)).unwrap();
    session.sleep(ms(100)).unwrap();
    let effects = session.effects(Member::Player).unwrap();
    assert_eq!(effects[0].skill, CUPCAKE_EFFECT);
    assert_eq!(sim.world(|world| world.carried(CUPCAKE)), 1);
    session.sleep(ms(5_000)).unwrap();
    assert_eq!(session.effects(Member::Player), Ok(vec![]));
}

#[test]
fn a_stack_can_be_dropped_in_parts_and_items_can_change_places() {
    let sim = Scenario::new(field())
        .carries(Stuff::new(CUPCAKE).stack(5))
        .carries(Stuff::new(SWORD))
        .start();
    let session = session(&sim);
    let bag = || session.bag(BagIndex::new(1).unwrap()).unwrap().unwrap();
    let item = bag().items[0].1.id;
    session.send(Command::DropItem { item, count: 2 }).unwrap();
    let to = Command::MoveItem {
        item,
        bag: bag().id,
        slot: 7,
    };
    session.send(to).unwrap();
    session.sleep(ms(100)).unwrap();
    let bag = bag();
    let slots: Vec<_> = bag
        .items
        .iter()
        .map(|(slot, item)| (*slot, item.quantity))
        .collect();
    assert_eq!(slots, [(2, 1), (7, 3)]);
    assert!(bag.free.contains(&1));
    assert_eq!(sim.world(|world| world.items_on_ground())[0].quantity, 2);
}

/// How often a foe that may drop a sword (60%) or gold (40%) for the party left them to the player, in 400 deaths.
fn drops_for_player(heroes: u32) -> (usize, usize) {
    let mut drops = (0, 0);
    for seed in 0..20 {
        let foes = (0..20).map(|_| {
            Foe::at(400.0, 0.0)
                .health(1)
                .passive()
                .may_drop(0.6, Stuff::new(SWORD))
                .may_drop(0.4, Stuff::gold(50))
        });
        let mut scenario = Scenario::new(foes.fold(field(), Map::foe)).seed(seed);
        for hero in 1..=heroes {
            scenario = scenario.hero(HeroId(hero), Character::new());
        }
        let sim = scenario.start();
        let session = session(&sim);
        for foe in sim.world(|world| world.foes()) {
            sim.world(|world| world.kill(foe.id));
        }
        session.sleep(ms(1_000)).unwrap();
        for item in sim.world(|world| world.items_on_ground()) {
            match item.model {
                SWORD => drops.0 += 1,
                _ => drops.1 += 1,
            }
        }
    }
    drops
}

/// https://wiki.guildwars.com/wiki/Assign: every member of the party is as likely to get what a foe drops. But
/// https://wiki.guildwars.com/wiki/Loot_scaling: those of a small party do not get more. With one hero 23 of 104 recorded foes dropped
/// something for the player, a fifth.
#[test]
fn what_foes_drop_is_shared_in_the_party() {
    let (swords, gold) = drops_for_player(3);
    assert!((70..=130).contains(&(swords + gold)), "{swords} {gold}");
    assert!(swords > gold, "{swords} {gold}");
    for heroes in [0, 1] {
        let (swords, gold) = drops_for_player(heroes);
        assert!((55..=105).contains(&(swords + gold)), "{swords} {gold}");
    }
}
