//! Picking up items after fights, and opening chests.

mod common;

use common::*;
use gw_core::*;
use gw_engine::*;
use gw_sim::*;

/// Taken by the rules below.
const LOCKPICK: ModelId = ModelId(22751);
/// Not taken by them. It is an identification kit.
const KIT: ModelId = ModelId(2989);
/// Another item that stacks, and that nothing has a setting for.
const SCALES: ModelId = ModelId(1);
// GWA2_ID_Items.au3: ID_TYPE_USABLE, which has no rule of its own
const USABLE: u32 = 9;
// ID_TYPE_KEY
const KEY: u32 = 18;
/// A chest in normal mode.
const CHEST: u32 = 4582;

fn looter() -> Looter {
    let settings = ["Gold", "Lockpicks"].map(|name| (name.to_owned(), true));
    Looter::new(LootRules::new(settings))
}

fn picks(count: u32) -> Stuff {
    Stuff::lockpicks(count).kind(USABLE)
}

fn stacking() -> Stuff {
    Stuff::new(SCALES).kind(USABLE).stack(1)
}

fn killer() -> Character {
    Character::new().skill(SimSkill::damage(100, 150))
}

fn picked_up(sim: &Sim) -> usize {
    let log = sim.log();
    let picked = |entry: &&Entry| matches!(entry.what, Happened::PickedUp(_));
    log.iter().filter(picked).count()
}

fn opened(sim: &Sim) -> usize {
    let log = sim.log();
    let opened = |entry: &&Entry| matches!(entry.what, Happened::ChestOpened(_));
    log.iter().filter(opened).count()
}

fn is_pick_up(command: &Command) -> bool {
    matches!(command, Command::PickUp(_))
}

fn walk(play: &Play, sim: &Sim, looter: &mut Looter, to: Position) -> Result<Ended> {
    looter.walk_and_fight(&play.session(sim), to, &FightOptions::default())
}

fn pick_up(play: &Play, sim: &Sim) -> Result<Ended> {
    looter().pick_up_items(&play.session(sim), range::COMPASS)
}

#[test]
fn after_a_fight_it_picks_up_what_the_user_wants() {
    let foe = Foe::at(600.0, 0.0)
        .drops(Stuff::gold(120))
        .drops(picks(2))
        .drops(Stuff::new(KIT).kind(USABLE));
    let sim = scenario(field().foe(foe)).player(killer()).start();
    let ended = looter().kill_foes(&session(&sim), &FightOptions::default(), None);
    assert_eq!(ended, Ok(Ended::Done));
    sim.world(|world| {
        assert_eq!(world.gold().carried, 120);
        assert_eq!(world.carried(LOCKPICK), 2);
        assert_eq!(world.carried(KIT), 0);
        assert_eq!(world.items_on_ground().len(), 1);
    });
}

#[test]
fn switched_off_it_only_fights() {
    let foe = Foe::at(600.0, 0.0).drops(picks(1));
    let map = field().foe(foe).chest(at(900.0, 0.0), CHEST, [picks(1)]);
    let sim = scenario(map).player(killer()).carries(picks(5)).start();
    let mut looter = looter();
    (looter.loot, looter.chests) = (false, false);
    let ended = walk(&Play::new(), &sim, &mut looter, at(2_000.0, 0.0));
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(
        (living_foes(&sim), picked_up(&sim), opened(&sim)),
        (0, 0, 0)
    );
}

#[test]
fn what_belongs_to_someone_else_is_left() {
    let map = field()
        .item_of(AgentId(9_999), at(300.0, 0.0), picks(1))
        .item(at(0.0, 300.0), picks(1));
    let sim = scenario(map).start();
    assert_eq!(pick_up(&Play::new(), &sim), Ok(Ended::Done));
    assert_eq!(sim.world(|world| world.carried(LOCKPICK)), 1);
    assert_eq!(refusals(&sim, "the item belongs to someone else"), 0);
}

/// Without this nobody can tell in the game why something stays on the ground.
#[test]
fn the_log_says_once_why_an_item_was_left() {
    let map = field()
        .item_of(AgentId(9_999), at(300.0, 0.0), picks(1))
        .item(at(0.0, 300.0), Stuff::new(KIT).kind(USABLE));
    let sim = scenario(map).start();
    let play = Play::new();
    let mut looter = looter();
    for _ in 0..2 {
        let ended = looter.pick_up_items(&play.session(&sim), range::COMPASS);
        assert_eq!(ended, Ok(Ended::Done));
    }
    let left = play.messages_with("Left an item");
    assert_eq!(left.len(), 2, "{left:?}");
    assert!(left.iter().any(|text| text.contains("someone else")));
    let kit = format!("model {}", KIT.0);
    assert!(left.iter().any(|text| text.contains(&kit)), "{left:?}");
}

#[test]
fn items_out_of_range_are_left() {
    let map = field().item(at(1_600.0, 0.0), picks(1));
    let sim = scenario(map).start();
    let ended = looter().pick_up_items(&session(&sim), 1_500.0);
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(count(&sim, is_pick_up), 0);
}

#[test]
fn with_full_bags_only_gold_and_stacks_are_picked_up() {
    let map = field()
        .item(at(100.0, 200.0), stacking())
        .item(at(200.0, 0.0), picks(3))
        .item(at(300.0, 0.0), Stuff::gold(50))
        .item(at(400.0, 0.0), stacking());
    let sim = scenario(map)
        .bag(BagIndex::new(1).unwrap(), 1)
        .carries(picks(1))
        .start();
    let play = Play::new();
    assert_eq!(pick_up(&play, &sim), Ok(Ended::Done));
    assert_eq!(sim.world(|world| world.carried(LOCKPICK)), 4);
    assert_eq!(sim.world(|world| world.gold().carried), 50);
    assert_eq!(count(&sim, is_pick_up), 2);
    assert!(play.has_message("bags are full"));
}

#[test]
fn slots_that_are_to_stay_free_are_only_for_stacks() {
    let keys = ["STEEL_KEY", "KRYTAN_KEY"].map(|name| gw_data::ITEMS.id(name).unwrap());
    let map = field()
        .item(at(100.0, 0.0), picks(3))
        .item(at(200.0, 0.0), Stuff::new(keys[0]).kind(KEY))
        .item(at(300.0, 0.0), Stuff::new(keys[1]).kind(KEY))
        .item(at(400.0, 0.0), picks(1));
    let sim = scenario(map).bag(BagIndex::new(1).unwrap(), 4).start();
    let wanted = ["Lockpicks", "Keys"].map(|name| (name.to_owned(), true));
    let mut looter = Looter::new(LootRules::new(wanted)).keep_free(2);
    let ended = looter.pick_up_items(&session(&sim), 1_500.0);
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(sim.world(|world| world.carried(LOCKPICK)), 4);
    assert_eq!(
        keys.map(|key| sim.world(|world| world.carried(key))),
        [1, 0]
    );
}

#[test]
fn weapons_go_to_the_equipment_pack_once_the_first_bags_are_full() {
    // GWA2_ID_Items.au3: ID_TYPE_SWORD
    let sword = Stuff::new(ModelId(400)).kind(27);
    let sim = scenario(field().item(at(100.0, 0.0), picks(1)))
        .bag(BagIndex::new(1).unwrap(), 1)
        .bag(BagIndex::new(4).unwrap(), 1)
        .bag(BagIndex::EQUIPMENT_PACK, 5)
        .carries(sword)
        .start();
    assert_eq!(pick_up(&Play::new(), &sim), Ok(Ended::Done));
    let pack = sim.bag(BagIndex::EQUIPMENT_PACK).unwrap().unwrap();
    assert_eq!(pack.items.len(), 1);
}

#[test]
fn an_item_that_vanishes_is_not_waited_for() {
    let map = field()
        .item(at(2_000.0, 0.0), picks(1))
        .item(at(0.0, 400.0), picks(1));
    let sim = scenario(map)
        .at(ms(500), |world| {
            let first = world.items_on_ground()[0].agent.unwrap();
            world.take_away(first);
        })
        .start();
    assert_eq!(pick_up(&Play::new(), &sim), Ok(Ended::Done));
    assert_eq!(sim.world(|world| world.carried(LOCKPICK)), 1);
    assert_eq!(count(&sim, is_pick_up), 2);
    assert!(sim.now() < ms(6_000), "{:?}", sim.now());
}

#[test]
fn an_item_behind_something_is_given_up_and_the_next_one_taken() {
    let map = field()
        .obstacle(at(1_000.0, 0.0), 300.0)
        .item(at(1_000.0, 0.0), picks(1))
        .item(at(300.0, 400.0), picks(1));
    let sim = scenario(map).start();
    let play = Play::new();
    assert_eq!(pick_up(&play, &sim), Ok(Ended::Done));
    assert_eq!(sim.world(|world| world.carried(LOCKPICK)), 1);
    // Four times for the first, 3 seconds each. The other one takes less
    assert_eq!(count(&sim, is_pick_up), 5);
    assert!(play.has_message("left on the ground"));
}

/// At 288 a second it takes longer than four tries of 3 seconds.
#[test]
fn an_item_far_away_is_reached() {
    let map = field().item(at(4_500.0, 0.0), picks(1));
    let sim = scenario(map).start();
    let play = Play::new();
    assert_eq!(pick_up(&play, &sim), Ok(Ended::Done));
    assert_eq!(sim.world(|world| world.carried(LOCKPICK)), 1);
    assert!(!play.has_message("left on the ground"));
}

#[test]
fn a_lost_command_is_sent_again() {
    let sim = scenario(field().item(at(300.0, 0.0), picks(1))).start();
    sim.world(|world| world.lose_next_of(2, is_pick_up));
    assert_eq!(pick_up(&Play::new(), &sim), Ok(Ended::Done));
    assert_eq!(sim.world(|world| world.carried(LOCKPICK)), 1);
    assert_eq!(count(&sim, is_pick_up), 3);
}

#[test]
fn items_that_cannot_be_read_for_a_moment_are_picked_up_and_others_passed_over() {
    let sim = scenario(field().item(at(300.0, 0.0), picks(1))).start();
    sim.world(|world| world.unreadable(Value::ItemOnGround, ms(500)));
    assert_eq!(pick_up(&Play::new(), &sim), Ok(Ended::Done));
    assert_eq!(picked_up(&sim), 1);

    let sim = scenario(field().item(at(300.0, 0.0), picks(1))).start();
    sim.world(|world| world.unreadable(Value::ItemOnGround, ms(600_000)));
    assert_eq!(pick_up(&Play::new(), &sim), Ok(Ended::Done));
    assert_eq!(picked_up(&sim), 0);
}

/// When the player is on its way to the item in the next test.
const COMES: u64 = 2_500;

#[test]
fn foes_that_come_while_looting_are_fought_first() {
    let map = field().item(at(1_400.0, 0.0), picks(1));
    let sim = scenario(map).player(killer()).start();
    sim.world(|world| {
        world.after(ms(COMES), |world| {
            world.add_foe(Foe::at(900.0, 600.0).health(400));
        });
    });
    let ended = looter().kill_foes(&session(&sim), &FightOptions::default(), None);
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
    assert_eq!(sim.world(|world| world.carried(LOCKPICK)), 1);
    let commands = sim.commands();
    let times = |which: fn(&Command) -> bool| -> Vec<_> {
        let commands = commands.iter().filter(|(_, command)| which(command));
        commands.map(|(at, _)| *at).collect()
    };
    let asked = times(is_pick_up);
    let attacks = times(|command| matches!(command, Command::Attack(_)));
    // Asked for the item, fought, and asked again
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(asked[0] < ms(COMES) && *attacks.last().unwrap() < asked[1]);
    assert!(attacks[0] > ms(COMES));
}

#[test]
fn stop_ends_the_looting_at_once() {
    let sim = scenario(field().item(at(3_000.0, 0.0), picks(1))).start();
    let play = Play::new();
    let control = play.control.clone();
    sim.world(|world| world.after(ms(1_000), move |_| control.stop()));
    assert_eq!(pick_up(&play, &sim), Err(Error::Stopped));
    assert_eq!(picked_up(&sim), 0);
    assert!(sim.now() < ms(2_000));
}

#[test]
fn a_map_change_ends_the_looting() {
    let sim = scenario(field().item(at(3_000.0, 0.0), picks(1)))
        .at(ms(1_000), |world| world.change_map(ELSEWHERE))
        .start();
    assert_eq!(pick_up(&Play::new(), &sim), Ok(Ended::MapChanged));
}

#[test]
fn a_dead_player_picks_up_nothing() {
    let sim = scenario(field().item(at(300.0, 0.0), picks(1)))
        .hero(HeroId(1), Character::new())
        .start();
    sim.world(|world| world.kill_player());
    session(&sim).sleep(ms(300)).unwrap();
    assert_eq!(pick_up(&Play::new(), &sim), Ok(Ended::Done));
    assert_eq!(count(&sim, is_pick_up), 0);
}

#[test]
fn chests_near_the_way_are_opened_once_and_emptied() {
    let map = field().chest(at(1_500.0, 1_000.0), CHEST, [Stuff::gold(80), picks(1)]);
    let sim = scenario(map).carries(picks(5)).start();
    let mut looter = looter();
    let play = Play::new();
    for x in [3_000.0, 0.0, 3_000.0] {
        let ended = walk(&play, &sim, &mut looter, at(x, 0.0));
        assert_eq!(ended, Ok(Ended::Done));
    }
    assert_eq!((opened(&sim), looter.opened_chests()), (1, 1));
    assert_eq!(play.chests(), 1);
    assert_eq!(count(&sim, |c| *c == Command::OpenChest), 1);
    assert_eq!(sim.world(|world| world.gold().carried), 80);
    assert_eq!(sim.world(|world| world.carried(LOCKPICK)), 5);
}

#[test]
fn without_a_lockpick_chests_are_passed_and_it_is_said_once() {
    let map = field().chest(at(1_000.0, 500.0), CHEST, [picks(1)]);
    let sim = scenario(map).start();
    let play = Play::new();
    let ended = walk(&play, &sim, &mut looter(), at(3_000.0, 0.0));
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(count(&sim, |c| matches!(c, Command::GoToObject(_))), 0);
    assert!(play.has_message("no lockpicks"));
}

#[test]
fn a_chest_opens_even_if_commands_are_lost() {
    let map = field().chest(at(500.0, 0.0), CHEST, [picks(1)]);
    let sim = scenario(map).carries(picks(1)).start();
    sim.world(|world| world.lose_next_of(1, |c| *c == Command::OpenChest));
    let mut looter = looter();
    let ended = walk(&Play::new(), &sim, &mut looter, at(2_000.0, 0.0));
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!((opened(&sim), looter.opened_chests()), (1, 1));
}

#[test]
fn a_chest_that_does_not_open_is_not_tried_for_ever() {
    let map = field().chest(at(500.0, 0.0), CHEST, [picks(1)]);
    let sim = scenario(map).carries(picks(1)).start();
    sim.world(|world| world.lose_next_of(99, |c| *c == Command::OpenChest));
    let play = Play::new();
    let mut looter = looter();
    let ended = walk(&play, &sim, &mut looter, at(2_000.0, 0.0));
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(count(&sim, |c| *c == Command::OpenChest), 3);
    assert_eq!((looter.opened_chests(), play.chests()), (0, 0));
    assert!(play.has_message("did not open"));
}

#[test]
fn foes_at_a_chest_are_fought_before_it_is_opened() {
    let map = field()
        .chest(at(2_000.0, 0.0), CHEST, [picks(1)])
        .foe(Foe::at(2_600.0, 0.0).notices(0.0));
    let sim = scenario(map).player(killer()).carries(picks(1)).start();
    let ended = walk(&Play::new(), &sim, &mut looter(), at(1_500.0, 0.0));
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!((living_foes(&sim), opened(&sim)), (0, 1));
    let opened = when(&sim, |what| matches!(what, Happened::ChestOpened(_))).unwrap();
    let commands = sim.commands();
    let mut attacks = commands
        .iter()
        .filter(|(_, c)| matches!(c, Command::Attack(_)));
    assert!(attacks.all(|(at, _)| *at < opened));
}

#[test]
fn on_a_new_visit_chests_are_opened_again() {
    let map = field().chest(at(500.0, 0.0), CHEST, [picks(1)]);
    let sim = scenario(map).carries(picks(9)).start();
    let mut looter = looter();
    let play = Play::new();
    assert_eq!(
        walk(&play, &sim, &mut looter, at(1_000.0, 0.0)),
        Ok(Ended::Done)
    );
    let session = play.session(&sim);
    for to in [ELSEWHERE, FIELD] {
        sim.world(|world| world.change_map(to));
        session.sleep(ms(20_000)).unwrap();
    }
    assert_eq!(
        walk(&play, &sim, &mut looter, at(1_000.0, 0.0)),
        Ok(Ended::Done)
    );
    assert_eq!(looter.opened_chests(), 2);
}

/// Open ground up to y = 1000, and a room without a door above y = 1200. The player starts at (500, 500).
const ROOM: [&str; 7] = [
    "###############",
    "...............",
    "###############",
    "###############",
    "###############",
    "###############",
    "###############",
];

fn room() -> Map {
    Map::explorable(FIELD, at(500.0, 500.0)).ground(Ground::drawn(&ROOM))
}

fn go(play: &Play, sim: &Sim, looter: &mut Looter) -> Result<Ended> {
    let session = play.session(sim);
    let options = GoOptions::default();
    let mut walker = Walker::start(&session)?;
    walker.set_looter(looter.clone());
    let ended = walker.go_to(&session, at(2_500.0, 500.0), &options);
    if let Some(back) = walker.take_looter() {
        *looter = back;
    }
    ended
}

#[test]
fn the_walker_leaves_what_it_cannot_walk_to() {
    let foe = Foe::at(1_200.0, 500.0).drops(picks(1));
    let map = room()
        .foe(foe)
        .item(at(1_500.0, 1_300.0), picks(1))
        .chest(at(1_300.0, 1_300.0), CHEST, [picks(1)])
        .chest(at(1_700.0, 300.0), CHEST, [Stuff::gold(10)]);
    let sim = scenario(map).player(killer()).carries(picks(3)).start();
    let mut looter = looter();
    assert_eq!(go(&Play::new(), &sim, &mut looter), Ok(Ended::Done));
    // One lockpick used, one found
    assert_eq!(sim.world(|world| world.carried(LOCKPICK)), 3);
    assert_eq!((opened(&sim), looter.opened_chests()), (1, 1));
    assert_eq!(sim.world(|world| world.gold().carried), 10);
    assert!(player(&sim).position.distance_to(at(2_500.0, 500.0)) <= 150.0);
}

/// As with an item below the bridge that the player stands on. In Arborstone that took 12 s, in which somebody else was killed.
#[test]
fn the_walker_does_not_try_to_take_an_item_to_which_only_a_long_way_leads() {
    let mut lines = vec!["#".repeat(40); 7];
    // Above y = 1000, and open only at its end
    lines[1] = format!("{}##", ".".repeat(38));
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let map = Map::explorable(FIELD, at(500.0, 500.0)).ground(Ground::drawn(&lines));
    let foe = Foe::at(1_200.0, 500.0).drops(picks(1));
    let map = map.foe(foe).item(at(1_100.0, 1_300.0), picks(1));
    let sim = scenario(map).player(killer()).start();
    assert_eq!(go(&Play::new(), &sim, &mut looter()), Ok(Ended::Done));
    assert_eq!(sim.world(|world| world.carried(LOCKPICK)), 1);
    assert_eq!(count(&sim, is_pick_up), 1);
}

#[test]
fn the_walker_gives_up_a_chest_that_is_blocked() {
    let map = room()
        .chest(at(1_500.0, 900.0), CHEST, [picks(1)])
        .obstacle(at(1_500.0, 900.0), 360.0);
    let sim = scenario(map).carries(picks(3)).start();
    let play = Play::new();
    assert_eq!(go(&play, &sim, &mut looter()), Ok(Ended::Done));
    assert_eq!(opened(&sim), 0);
    assert!(play.has_message("chest"));

    assert!(sim.now() < ms(300_000), "{:?}", sim.now());
}

#[test]
fn an_item_is_picked_up_by_its_model() {
    let map = room().item(at(2_500.0, 500.0), Stuff::new(KIT));
    let sim = scenario(map).start();
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let options = GoOptions::default();
    let mut pick =
        |model| walker.pick_up_item(&session, &ItemFilter::of(model), ms(10_000), &options);
    assert_eq!(pick(KIT), Ok(Ended::Done));
    assert_eq!(sim.world(|world| world.carried(KIT)), 1);
    assert!(matches!(pick(KIT), Err(Error::Timeout { .. })));
}

#[test]
fn an_item_is_picked_up_at_its_place_whatever_it_is() {
    // The other one is nearer to the player
    let map = room()
        .item(at(500.0, 500.0), picks(1))
        .item(at(2_500.0, 500.0), Stuff::new(KIT));
    let sim = scenario(map).start();
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let there = ItemFilter {
        at: Some(at(2_600.0, 600.0)),
        model: None,
    };
    let mut pick = || walker.pick_up_item(&session, &there, ms(10_000), &GoOptions::default());
    assert_eq!(pick(), Ok(Ended::Done));
    assert_eq!(sim.world(|world| world.carried(KIT)), 1);
    // What lies elsewhere is not meant
    assert!(matches!(pick(), Err(Error::Timeout { .. })));
}
