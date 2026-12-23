//! The numbers of the runs.

use gw_core::{AgentKind, BagIndex, Gold, ModelId, TitleId};

use gw_sim::{Npc, Value};

use super::*;

// GWA2_ID_Items.au3
const ECTO: ModelId = ModelId(930);
const GLACIAL_STONE: ModelId = ModelId(27047);
const LOCKPICK: ModelId = ModelId(22751);
const GOLD: u32 = 2624;
const GREEN: u32 = 2627;
const BLUE: u32 = 2623;

fn sword(rarity: u32) -> Stuff {
    // Requires 9
    let mods = [[9, 0, 0x98, 0x27], [15, 21, 0xA8, 0xA7], [0, 0, 0, 0]];
    let sword = Stuff::new(ModelId(1)).kind(27).rarity(rarity);
    let sword = sword.mods(&mods.concat()).value(100);
    sword.interaction(gw_core::Item::IDENTIFIED)
}

/// What the page shows, without the names of its parts.
fn shown(window: &Window) -> Vec<(&'static str, String)> {
    let stats = window.hub.client().unwrap().stats();
    let groups = stats.map(crate::stats::Stats::groups).unwrap_or_default();
    groups.into_iter().flat_map(|(_, rows)| rows).collect()
}

fn value(window: &Window, name: &str) -> Option<String> {
    let mut rows = shown(window).into_iter();
    rows.find(|(shown, _)| *shown == name)
        .map(|(_, value)| value)
}

fn run(window: &mut Window) {
    window.hub.start();
    window.hear_until_end();
}

fn step(session: &Session) {
    session.report(Event::Step {
        number: 1,
        total: 1,
        name: "farm".into(),
    });
}

/// Picks up the nearest `count` things.
fn pick_up(session: &Session, count: usize) -> Result<()> {
    let mut items = session.agents()?;
    items.retain(|agent| agent.kind == AgentKind::Item);
    items.sort_by(|a, b| a.position.x.total_cmp(&b.position.x));
    for item in items.into_iter().take(count) {
        session.send(Command::PickUp(item.id))?;
        session.sleep(ms(3_000))?;
    }
    Ok(())
}

#[test]
fn good_and_failed_runs_are_counted_with_what_they_brought() {
    let ground = [
        Stuff::new(ECTO).stack(2),
        sword(GOLD),
        Stuff::gold(1_500),
        sword(GREEN),
        // Not of the kinds that are counted
        sword(BLUE),
        Stuff::new(ECTO),
    ];
    let mut map = Map::outpost(MapId(1), Position::new(0.0, 0.0));
    for (place, stuff) in ground.into_iter().enumerate() {
        map = map.item(Position::new(100.0 * (place + 1) as f32, 0.0), stuff);
    }
    let sim = Scenario::new(map)
        .carries(Stuff::new(ECTO).stack(10))
        .title(TitleId(41), 500)
        .start();
    let runs = Arc::new(AtomicUsize::new(0));
    let bot = plays(move |session: &Session| {
        step(session);
        match runs.fetch_add(1, Ordering::SeqCst) {
            0 => pick_up(session, 5),
            1 => {
                pick_up(session, 1)?;
                Err(Error::PartyWiped)
            }
            2 => Err(Error::Refused("no key".into())),
            // Until it is stopped
            _ => loop {
                session.sleep(ms(1_000))?;
            },
        }
    });
    let mut window = Window::open(bot, &[&sim]);
    assert!(shown(&window).is_empty());

    // 5 times 3 s
    run(&mut window);
    let row = |name, value: &str| (name, value.to_owned());
    let first = [
        row("Runs", "1"),
        row("Successes", "1"),
        row("Failures", "0"),
        row("Share of successes", "100.0 %"),
        row("Time", "0 min 15 s"),
        row("Time per run", "0 min 15 s"),
        row("Gold", "1,500"),
        row("Gold items", "1"),
        row("Green items", "1"),
        row("Globs of Ectoplasm", "2"),
    ];
    assert_eq!(shown(&window), first);

    // 3 s, and what was found stays found
    run(&mut window);
    for (name, expected) in [
        ("Runs", "2"),
        ("Failures", "1"),
        ("Share of successes", "50.0 %"),
        ("Time", "0 min 18 s"),
        ("Time per run", "0 min 9 s"),
        ("Globs of Ectoplasm", "3"),
    ] {
        assert_eq!(value(&window, name).as_deref(), Some(expected), "{name}");
    }

    // BotsHub.au3: $PAUSE. Neither one that cannot be played nor one that the user stops is a run
    let before = shown(&window);
    run(&mut window);
    window.hub.start();
    window.hear_until(|hub| hub.client().unwrap().status() == Status::Running);
    window.hub.stop();
    window.hear_until_end();
    assert_eq!(window.status(), Status::Stopped);
    assert_eq!(shown(&window), before);
}

#[test]
fn chests_and_experience_count_from_the_begin_of_a_run() {
    let sim = field().experience(100_000).start();
    let game = sim.clone();
    let runs = Arc::new(AtomicUsize::new(0));
    let bot = plays(move |session: &Session| {
        step(session);
        session.report(Event::ChestOpened);
        game.world(|world| world.gain_experience(1_500));
        match runs.fetch_add(1, Ordering::SeqCst) {
            0 => session.report(Event::ChestOpened),
            _ => game.world(|world| world.unreadable(Value::Experience, ms(60_000))),
        }
        Ok(())
    });
    let mut window = Window::open(bot, &[&sim]);
    run(&mut window);
    let row = |name, value: &str| (name, value.to_owned());
    let first = [row("Experience", "1,500"), row("Chests opened", "2")];
    assert_eq!(shown(&window).split_off(6), first);
    assert!(window.log().contains(&"Opened a chest"));
    // Between two runs
    sim.world(|world| world.gain_experience(700));
    // At its end the experience cannot be read, so nothing is made up
    run(&mut window);
    let second = [row("Experience", "1,500"), row("Chests opened", "3")];
    assert_eq!(shown(&window).split_off(6), second);
}

#[test]
fn beginning_again_counts_from_the_next_run_on() {
    let sim = field().carries(Stuff::lockpicks(5)).start();
    let bot = plays(|session: &Session| {
        step(session);
        let picks = session.bag(BagIndex::new(1).unwrap())?.unwrap().items;
        session.send(Command::DropItem {
            item: picks[0].1.id,
            count: 1,
        })?;
        session.sleep(ms(1_000))
    });
    let mut window = Window::open(bot, &[&sim]);
    run(&mut window);
    run(&mut window);
    assert_eq!(value(&window, "Lockpicks broken").as_deref(), Some("2"));
    window.hub.clear_stats();
    assert!(shown(&window).is_empty());
    run(&mut window);
    assert_eq!(value(&window, "Runs").as_deref(), Some("1"));
    assert_eq!(value(&window, "Lockpicks broken").as_deref(), Some("1"));
}

/// Real clearing before the run, with a bot in JSON.
#[test]
fn items_stored_or_sold_before_a_run_are_neither_found_nor_lost() {
    // GWA2_ID_Maps.au3: ID_ASPENWOOD_GATE_LUXON, ID_MOUNT_QINKAI, ID_EYE_OF_THE_NORTH_DEFAULT and _WINTERSDAY
    let (gate, area, towns) = (MapId(389), MapId(200), [MapId(642), MapId(821)]);
    let at = Position::new;
    let area = Map::explorable(area, at(0.0, 0.0))
        .item(at(100.0, 0.0), Stuff::new(GLACIAL_STONE).kind(30).stack(3))
        .item(at(200.0, 0.0), sword(GOLD));
    let gate =
        Map::outpost(gate, at(0.0, 0.0)).exit(at(500.0, 0.0), demo::MOUNT_QINKAI, at(0.0, 0.0));
    let ecto = Stuff::new(ECTO).kind(11).rarity(2621).stack(20);
    let mut scenario = Scenario::new(gate)
        .map(area)
        .bag(BagIndex::new(1).unwrap(), 6)
        .gold(Gold {
            carried: 1_000,
            stored: 0,
        })
        .carries(ecto)
        .carries(sword(BLUE))
        .carries(sword(GOLD));
    for town in towns {
        // Utils.au3: NPCCoordinatesInTown
        let merchant = Npc::at(-2_700.0, 1_075.0).merchant([Stuff::kit(ModelId(2992), 25, 2)]);
        scenario = scenario.map(Map::outpost(town, at(-2_500.0, 500.0)).npc(merchant));
    }
    let sim = scenario.start();

    let home = Home::new();
    let bot = r#"{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Farms", "duration": 5,
        "start": "ASPENWOOD_GATE_LUXON", "mode": "normal", "free_slots": 4, "party": {"team": "keep"},
        "fight": {"chests": false},
        "actions": [{"do": "exit", "at": [500, 0], "map": "MOUNT_QINKAI"}, {"do": "loot"}]}"#;
    fs::write(home.0.join("bots/farms/clears.json"), bot).unwrap();
    let loot = r#"{
        "Pick up items": {"Weapons and offhands": {"Gold": {"Sword": {"Req 9": true}}}, "Trophies": {"Glacial Stone": true}},
        "Keep components": {"Armor upgrades": {"All": {"Runes": {"Clarity": false}}}},
        "Sell items": {"Weapons and offhands": {"Blue": {"Sword": {"Req 9": true}}, "Gold": {"Sword": {"Req 9": true}}}},
        "Store items": {"Rare Materials": {"Glob of Ectoplasm": true}, "Gold": true}}"#;
    fs::create_dir_all(home.0.join("conf/loot")).unwrap();
    fs::write(home.0.join("conf/loot/Mine.json"), loot).unwrap();
    let mut window = Window::open_in(home, player::json(), &[&sim]);
    window.hear_until(|hub| hub.client().is_some() && !hub.bots().is_empty());
    window.select_bot("farms/clears.json");
    window.hub.choose_loot_file("Mine");
    window.hub.change_items(|items| {
        (items.permitted.sell, items.permitted.store) = (true, true);
    });
    run(&mut window);

    assert_eq!(window.status(), Status::Finished, "{:?}", window.log());
    let carried = |model| sim.world(|world| world.carried(model));
    // The swords were sold for 100 each, and one was found
    assert_eq!(
        (carried(ECTO), carried(ModelId(1))),
        (0, 1),
        "{:?}",
        window.log()
    );
    let gained = shown(&window).split_off(6);
    let row = |name, value: &str| (name, value.to_owned());
    let expected = [
        row("Gold", "200"),
        row("Gold items", "1"),
        row("Glacial Stones", "3"),
    ];
    assert_eq!(gained, expected, "{:?}", window.log());
}

/// What a script finds before it clears the bags counts, and what is bought or put away then does not.
#[test]
fn bags_that_are_cleared_in_the_middle_of_a_run() {
    let map = Map::outpost(MapId(1), Position::new(0.0, 0.0))
        .item(Position::new(100.0, 0.0), Stuff::new(ECTO).stack(4))
        .item(Position::new(200.0, 0.0), Stuff::new(ECTO));
    let sim = Scenario::new(map).carries(Stuff::lockpicks(3)).start();
    let bot = plays(|session: &Session| {
        step(session);
        pick_up(session, 1)?;
        let planned = gw_json::clearing::ITEM_PLANNED;
        session.info(format!("{planned}1, slot 1: Lockpick will be stored"));
        session.info(format!(
            "{planned}1, slot 2: Glob of ectoplasm will be stored"
        ));
        let chest = BagIndex::storage().next().unwrap();
        let chest = session.bag(chest)?.unwrap().id;
        let bags = BagIndex::carried().filter_map(|index| session.bag(index).ok().flatten());
        let items: Vec<_> = bags.flat_map(|bag| bag.items).collect();
        for (slot, (_, item)) in (1..).zip(items) {
            session.send(Command::MoveItem {
                item: item.id,
                bag: chest,
                slot,
            })?;
            session.sleep(ms(1_000))?;
        }
        session.info(format!("{}2 stored", gw_json::clearing::ITEMS_DONE));
        pick_up(session, 1)
    });
    let mut window = Window::open(bot, &[&sim]);
    run(&mut window);
    assert_eq!(sim.world(|world| world.carried(LOCKPICK)), 0);
    let ectos = ("Globs of Ectoplasm", "5".to_owned());
    assert_eq!(shown(&window).split_off(6), [ectos]);
}

#[test]
fn another_character_has_its_own_numbers() {
    let sim = field().start();
    let changing = Arc::new(Changing {
        character: Mutex::new(Some("First".into())),
        sim,
    });
    let home = Home::new();
    let (hub, messages) = Hub::new(Parts {
        home: home.0.clone(),
        simulated: changing.clone(),
        real: Arc::new(RealGame::default()),
        player: plays(|session: &Session| session.sleep(ms(1_000))),
        fetch: offline(),
    });
    let mut window = Window {
        hub,
        messages,
        real: Arc::default(),
        home,
    };
    window.hear_until(|hub| hub.client().is_some() && !hub.bots().is_empty());
    window.select_bot(READY_BOT);
    run(&mut window);
    run(&mut window);
    changing.choose(Some("Second"));
    window.look_again();
    assert!(shown(&window).is_empty());
    run(&mut window);
    assert_eq!(value(&window, "Runs").as_deref(), Some("1"));
    changing.choose(Some("First"));
    window.look_again();
    assert_eq!(value(&window, "Runs").as_deref(), Some("2"));
}
