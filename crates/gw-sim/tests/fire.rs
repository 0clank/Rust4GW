//! Torches and braziers, the Asura Flame Staff and spider webs, and capturing skeletons.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

const TORCH: ModelId = ModelId(22342);
const STOPPER: ModelId = ModelId(32558);
const CAPTURED: ModelId = ModelId(32559);
/// Fire Attunement, which takes 1 s to cast and 30 s to recharge.
const ATTUNEMENT: SkillId = SkillId(184);
const LIT_TORCH: SkillId = SkillId(2545);
const FLAME_STAFF: SkillId = SkillId(2429);
const FIRE: Position = Position::new(300.0, 0.0);
const FIRST: Position = Position::new(600.0, 0.0);
const SECOND: Position = Position::new(900.0, 0.0);

fn secs(count: u64) -> Duration {
    Duration::from_secs(count)
}

fn field() -> Map {
    Map::explorable(MapId(1), Position::new(0.0, 0.0))
}

fn session(sim: &Sim) -> Session<'_> {
    Session::new(sim, Control::new(), 1, |_| {})
}

fn send(sim: &Sim, command: Command) {
    session(sim).send(command).unwrap();
    session(sim).sleep(secs(5)).unwrap();
}

/// What stands or lies there.
fn there(sim: &Sim, at: Position) -> AgentId {
    let agents = session(sim).agents().unwrap();
    let near = agents
        .iter()
        .filter(|it| it.kind != AgentKind::Living)
        .find(|it| it.position.distance_to(at) < 1.0);
    near.unwrap().id
}

fn touch(sim: &Sim, at: Position) {
    send(sim, Command::GoToObject(there(sim, at)));
}

fn count(sim: &Sim, which: impl Fn(&Happened) -> bool) -> usize {
    sim.log().iter().filter(|it| which(&it.what)).count()
}

fn has(sim: &Sim, skill: SkillId) -> bool {
    let effects = session(sim).effects(Member::Player).unwrap();
    effects.iter().any(|it| it.skill == skill)
}

/// A torch at the feet of the player, a fire and two braziers. When both burn, a chest appears.
fn torch_room() -> Sim {
    let map = field()
        .item(Position::new(50.0, 0.0), Stuff::new(TORCH).torch())
        .fire(FIRE)
        .braziers([FIRST, SECOND], |world| {
            world.add_chest(Position::new(0.0, 500.0), 7, []);
        });
    Scenario::new(map).player(Character::new()).start()
}

fn take(sim: &Sim) {
    send(sim, Command::PickUp(there(sim, Position::new(50.0, 0.0))));
}

fn is_open(sim: &Sim) -> bool {
    let agents = session(sim).agents().unwrap();
    agents.iter().any(|it| it.gadget == 7)
}

fn lit(sim: &Sim) -> usize {
    count(sim, |it| matches!(it, Happened::BrazierLit(_)))
}

#[test]
fn the_way_opens_when_a_burning_torch_has_lit_all_braziers() {
    let sim = torch_room();
    take(&sim);
    touch(&sim, FIRST);
    assert_eq!(lit(&sim), 0, "the torch does not burn yet");
    touch(&sim, FIRE);
    assert!(has(&sim, LIT_TORCH));
    touch(&sim, FIRST);
    assert_eq!((lit(&sim), is_open(&sim)), (1, false));
    touch(&sim, SECOND);
    assert_eq!((lit(&sim), is_open(&sim)), (2, true));
}

/// https://wiki.guildwars.com/wiki/Lit_Torch: "This torch's flame expires after 30 seconds. Bring the torch to a burning brazier
/// to rekindle it."
#[test]
fn a_torch_goes_out_and_any_burning_brazier_lights_it_again() {
    let sim = torch_room();
    take(&sim);
    touch(&sim, FIRE);
    touch(&sim, FIRST);
    session(&sim).sleep(secs(31)).unwrap();
    assert!(!has(&sim, LIT_TORCH));
    touch(&sim, SECOND);
    assert_eq!(lit(&sim), 1);
    touch(&sim, FIRST);
    touch(&sim, SECOND);
    assert!(is_open(&sim));
}

/// "You still need to carry the torch to kindle braziers", and a fire does nothing for empty hands.
#[test]
fn braziers_need_a_torch_in_the_hands() {
    let sim = torch_room();
    touch(&sim, FIRE);
    assert!(!has(&sim, LIT_TORCH));
    take(&sim);
    touch(&sim, FIRE);
    send(&sim, Command::DropBundle);
    assert!(has(&sim, LIT_TORCH), "it stays on the player");
    touch(&sim, FIRST);
    assert_eq!(lit(&sim), 0);
}

#[test]
fn only_the_flame_staff_burns_webs_and_eggs() {
    let egg = FIRST;
    let start = |held: Stuff| {
        let map = field()
            .item(Position::new(50.0, 0.0), held)
            .web(egg, move |world| world.add_foe(Foe::at(900.0, 0.0)));
        Scenario::new(map).player(Character::new()).start()
    };
    let sim = start(Stuff::new(TORCH).torch());
    take(&sim);
    touch(&sim, egg);
    assert!(sim.world(|world| world.foes()).is_empty());

    let sim = start(Stuff::new(TORCH).flame_staff());
    take(&sim);
    assert!(has(&sim, FLAME_STAFF));
    touch(&sim, egg);
    assert_eq!(count(&sim, |it| matches!(it, Happened::Burnt(_))), 1);
    assert_eq!(sim.world(|world| world.foes()).len(), 1);
    send(&sim, Command::DropBundle);
    assert!(!has(&sim, FLAME_STAFF));
}

/// "Halves recharge time of Fire Magic spells 100%": https://wiki.guildwars.com/wiki/Asura_Flame_Staff
#[test]
fn fire_magic_recharges_in_half_the_time_with_the_flame_staff() {
    let slot = SkillSlot::new(1).unwrap();
    let recharges_after = |held: Stuff| {
        let spell = SimSkill::real(ATTUNEMENT, 12, Effect::Nothing).unwrap();
        let spell = spell.does(SkillKind::Enchantment, Aim::Own, []);
        let map = field().item(Position::new(50.0, 0.0), held);
        let player = Character::new().energy(50).skill(spell);
        let sim = Scenario::new(map).player(player).start();
        take(&sim);
        send(&sim, Command::UseSkill { slot, target: None });
        let waited = (0..40).find(|_| {
            let bar = session(&sim).skillbar(Member::Player).unwrap();
            let is_ready = bar.slot(slot).recharged;
            session(&sim).sleep(secs(1)).unwrap();
            is_ready
        });
        5 + waited.unwrap()
    };
    // 1 s to cast it, 15 or 30 s, and the moment until the command arrives, seen at the next full second
    assert_eq!(recharges_after(Stuff::new(TORCH).flame_staff()), 17);
    assert_eq!(recharges_after(Stuff::new(TORCH).torch()), 32);
}

/// Skeletons with this much health, and others with 100 of 100.
fn graves(creature: &str, health: f32) -> Sim {
    let foe = |x| {
        let fighter = Fighter::new(20).creature(creature);
        Foe::at(x, 0.0).health(100).passive().fighter(fighter)
    };
    let map = field().foe(foe(200.0)).foe(foe(300.0));
    let stopper = Stuff::new(STOPPER).captures(Stuff::new(CAPTURED));
    let sim = Scenario::new(map)
        .player(Character::new())
        .carries(stopper.clone())
        .carries(stopper)
        .start();
    wound(&sim, health);
    sim
}

fn wound(sim: &Sim, health: f32) {
    let foes = sim.world(|world| world.foes());
    sim.world(|world| foes.iter().for_each(|it| world.set_health(it.id, health)));
}

fn capture(sim: &Sim) {
    let bag = session(sim).bag(BagIndex::new(1).unwrap());
    let bag = bag.unwrap().unwrap();
    let mut items = bag.items.iter().map(|(_, item)| item);
    let stopper = items.find(|it| it.model == STOPPER).unwrap().id;
    send(sim, Command::UseItem(stopper));
}

fn carried(sim: &Sim, model: ModelId) -> usize {
    let bag = session(sim).bag(BagIndex::new(1).unwrap());
    let items = bag.unwrap().unwrap().items;
    items.iter().filter(|(_, item)| item.model == model).count()
}

/// https://wiki.guildwars.com/wiki/Everlasting_Mobstopper and https://wiki.guildwars.com/wiki/Weakened_by_Dhuum: 60 s
#[test]
fn a_nearly_dead_skeleton_is_captured_and_the_next_one_only_after_a_minute() {
    let sim = graves("Skeleton", 0.1);
    capture(&sim);
    assert_eq!((carried(&sim, STOPPER), carried(&sim, CAPTURED)), (1, 1));
    assert_eq!(sim.world(|world| world.foes()).len(), 1);
    capture(&sim);
    assert_eq!((carried(&sim, STOPPER), carried(&sim, CAPTURED)), (1, 1));
    session(&sim).sleep(secs(60)).unwrap();
    // It has got better by itself
    wound(&sim, 0.1);
    capture(&sim);
    assert_eq!((carried(&sim, STOPPER), carried(&sim, CAPTURED)), (0, 2));
}

#[test]
fn healthy_skeletons_and_other_creatures_cannot_be_captured() {
    for (creature, health) in [("Skeleton", 1.0), ("Charr", 0.1)] {
        let sim = graves(creature, health);
        capture(&sim);
        assert_eq!((carried(&sim, STOPPER), carried(&sim, CAPTURED)), (2, 0));
        assert_eq!(sim.world(|world| world.foes()).len(), 2);
    }
}
