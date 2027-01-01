//! `gw.world`, `gw.notes` and taking an exit that leads anywhere.

use super::*;

/// The field is four squares of the world map wide and one high: columns 182 to 185 in row 28. In Cartography-Data.au3, all
/// around them can be uncovered. A square is 3072 wide on the map, and the field begins at 0, 0 with its lower left corner.
const RECTANGLE: WorldRectangle = WorldRectangle {
    left: 182 * 32,
    top: 28 * 32,
    right: 186 * 32,
    bottom: 29 * 32,
};
const EDGES: MapEdges = MapEdges {
    west: 0.,
    north: 3_072.,
};

fn wide_field() -> Map {
    // 200 for each character: 12200 x 3000
    let line = "#".repeat(61);
    let lines = vec![line.as_str(); 15];
    field()
        .ground(Ground::drawn(&lines))
        .on_world_map(RECTANGLE, EDGES)
        .exit(at(12_000., 1_500.), GATE, at(0., 0.))
        // The same one, and one far away
        .exit(at(12_000., 1_900.), GATE, at(0., 0.))
        .exit(at(12_000., 100.), FIELD, at(0., 0.))
}

fn start() -> Scenario {
    Scenario::new(gate(at(1_500., 1_500.))).map(wide_field())
}

/// What the script printed itself.
fn printed(run: &Run) -> Vec<&str> {
    assert_eq!(run.result, Ok(()), "{:?}", run.messages(Level::Error));
    let infos = run.messages(Level::Info).into_iter();
    infos.filter_map(|text| text.strip_prefix("> ")).collect()
}

#[test]
fn a_script_uncovers_all_it_can_and_leaves_through_an_unknown_exit() {
    let folder = Folder::new();
    let bot = folder.bot(&[
        LEAVE,
        "here = gw.world.area(gw.map.id())",
        "squares = gw.world.squares_from_here()",
        "print('>', len(squares), squares >= here.squares(), len(squares & gw.world.to_uncover()))",
        // Column 183 is the next from where column 184 gets uncovered
        "(x, y), square = gw.world.place_to_uncover()",
        "print('>', square, 3072 + 150 <= x < 2 * 3072)",
        "print('>', gw.world.place_to_uncover([[183, 28], (184, 28)])[1])",
        "print('>', gw.world.place_to_uncover({(183, 28), (184, 28), (185, 28)}))",
        "while place := gw.world.place_to_uncover():",
        "    at, square = place",
        "    gw.move.go_to(at)",
        "    gw.wait_until('uncovering', 3, lambda: square not in gw.world.to_uncover())",
        "print('>', len(squares & gw.world.to_uncover()))",
        "exits = gw.world.exits()",
        "print('>', len(exits), [round(part) for part in gw.world.on_world_map(exits[0])])",
        "gw.move.go_to(exits[0])",
        "print('>', gw.travel.take_exit(exits[0]))",
    ]);
    let run = play_on(&bot, &start().start());
    let expected = [
        // Columns 181 to 186 and rows 27 to 29. The first 9 were uncovered on arrival
        "18 True 9",
        "(183, 28) True",
        "(185, 28)",
        "None",
        "0",
        // 5824 + 12000 / 96, and 896 + 3072 / 96 + 1 - 1500 / 96 = 913.4
        "2 [5949, 913]",
        "389",
    ];
    assert_eq!(printed(&run), expected);
}

#[test]
fn a_script_knows_the_maps_and_what_was_done() {
    let folder = Folder::new();
    let bot = folder.bot(&[
        "areas = {area.id: area for area in gw.world.areas()}",
        "field = areas[gw.world.area('MOUNT_QINKAI').id]",
        "print('>', len(areas), field.name, field.kind, field.campaign, field.continent)",
        "print('>', field.rectangle, field.is_vanquishable, field.is_on_world_map, field.is_pvp, field.party_limit)",
        "print('>', sorted(field.squares()))",
        "print('>', gw.world.vanquished(), gw.world.unlocked())",
        "print('>', gw.world.missions(), gw.world.missions(bonus=True), gw.world.missions(hard_mode=True))",
        "print('>', gw.party.is_title_maxed(1), gw.party.is_title_maxed('norn'))",
        "print('>', gw.world.on_world_map((0, 0)), gw.world.place_to_uncover())",
        "for map in (0, 877):",
        "    try:",
        "        gw.world.area(map)",
        "    except ValueError as error:",
        "        print('>', error)",
    ]);
    let normal = Completion::Missions {
        hard: false,
        bonus: false,
    };
    let sim = start()
        .done(Completion::Vanquished, FIELD)
        .done(normal, MapId(28))
        .maxed(TitleId(1))
        .start();
    let run = play_on(&bot, &sim);
    let expected = [
        "876 Mount Qinkai explorable core kryta",
        "(5824, 896, 5952, 928) True True False 8",
        "[(182, 28), (183, 28), (184, 28), (185, 28)]",
        "{200} {389}",
        "{28} set() set()",
        "True False",
        // The outpost has no place on the world map
        "None None",
        "there is no map 0",
        "there is no map 877",
    ];
    assert_eq!(printed(&run), expected);
}

#[test]
fn what_was_learned_is_there_in_the_next_run() {
    let folder = Folder::new();
    let first = folder.bot(&[
        "print('>', gw.notes.load('routes'), gw.notes.load('routes', {}))",
        "gw.notes.save('routes', {'200': [[1.5, -2, 389]], 'name': 'Süß'})",
        "gw.notes.save('routes', {'200': [[1.5, -2, 389]], 'name': 'Süßer'})",
    ]);
    let sim = scenario(field()).start();
    assert_eq!(printed(&play_on(&first, &sim)), ["None {}"]);
    // Apart from the real game, and nothing else is left behind
    let notes = folder.0.join("conf/notes/simulated");
    let files: Vec<_> = fs::read_dir(&notes).unwrap().collect();
    assert_eq!(files.len(), 1);

    let second = folder.bot(&["print('>', gw.notes.load('routes'))"]);
    let expected = "{'200': [[1.5, -2, 389]], 'name': 'Süßer'}";
    assert_eq!(printed(&play_on(&second, &sim)), [expected]);

    // The user can change it by hand, and make a mistake
    fs::write(notes.join("routes.json"), "{oops").unwrap();
    let run = play_on(&second, &sim);
    assert!(run.error().contains("routes.json"), "{}", run.error());
}

#[test]
fn a_note_stays_in_its_folder_and_is_small() {
    let folder = Folder::new();
    let bot = folder.bot(&[
        "for name in ('', '../x', 'C:x', 'A', 'a.b', 'x' * 41):",
        "    try:",
        "        gw.notes.save(name, 1)",
        "        print('>', name)",
        "    except ValueError:",
        "        pass",
        "for value in ({1, 2}, 'x' * 2_000_000):",
        "    try:",
        "        gw.notes.save('good', value)",
        "    except (TypeError, ValueError) as error:",
        "        print('>', type(error).__name__)",
        "print('>', gw.notes.load('good', 'nothing'))",
    ]);
    let run = play_on(&bot, &scenario(field()).start());
    assert_eq!(printed(&run), ["TypeError", "ValueError", "nothing"]);
    assert!(!folder.0.join("conf").exists());
}

#[test]
fn a_script_finds_an_unknown_exit_around_a_corner() {
    // The way out is to the east, behind the wall
    let ground = Ground::drawn(&[
        "###############",
        "###############",
        "######...######",
        "######...######",
        "######...######",
        "######...######",
    ]);
    let exit = at(2_700., 100.);
    let map = field().ground(ground).exit(exit, GATE, at(0., 0.));
    let sim = Scenario::new(gate(at(300., 300.))).map(map).start();
    let folder = Folder::new();
    let bot = folder.bot(&[LEAVE, "print('>', gw.travel.find_exit((2700, 100)))"]);
    assert_eq!(printed(&play_on(&bot, &sim)), ["389"]);
}

#[test]
fn a_script_walks_to_another_map_and_hears_if_there_is_no_way() {
    // From connections.txt of gw-data: Aspenwood Gate has this exit to Mount Qinkai
    let exit = at(-5_478., 13_710.);
    let edge = |y| Edge {
        y,
        left: -8_000.,
        right: -2_000.,
    };
    let ground = Ground::drawn(&[]).trapezoid(Trapezoid {
        plane: 0,
        top: edge(15_000.),
        bottom: edge(11_000.),
    });
    let line = "#".repeat(10);
    let map = field().ground(Ground::drawn(&[line.as_str(); 10]));
    let start = Map::outpost(GATE, at(-3_000., 12_000.)).ground(ground);
    let sim = Scenario::new(start.exit(exit, FIELD, at(500., 500.)))
        .map(map)
        .start();
    let folder = Folder::new();
    let bot = folder.bot(&[
        "print('>', gw.travel.walk_to('MOUNT_QINKAI'))",
        "try:",
        "    gw.travel.walk_to('ASCALON_CITY')",
        "except gw.Error as error:",
        "    print('>', error)",
    ]);
    let run = play_on(&bot, &sim);
    let there = printed(&run);
    assert_eq!(there[0], "200");
    assert!(there[1].contains("no way on foot is known"), "{there:?}");
}

#[test]
fn a_party_sent_home_on_the_way_has_not_taken_the_exit() {
    let line = "#".repeat(50);
    let ground = Ground::drawn(&[line.as_str(); 4]);
    let exit = at(9_000., 400.);
    let map = field().ground(ground).exit(exit, MapId(193), at(0., 0.));
    let sim = Scenario::new(gate(at(300., 400.)))
        .map(map)
        .map(Map::outpost(MapId(193), at(0., 0.)))
        .at(ms(12_000), |world| world.change_map(GATE))
        .start();
    let folder = Folder::new();
    let bot = folder.bot(&[
        LEAVE,
        "try:",
        "    gw.travel.find_exit((9000, 400))",
        "except gw.Error as error:",
        "    gw.map.wait_loaded()",
        "    print('>', error, gw.map.id())",
    ]);
    let expected = "the player did not get to the exit at 9000, 400 389";
    assert_eq!(printed(&play_on(&bot, &sim)), [expected]);
}

// GWA2_ID.au3: the heroes Koss, Dunkoro and Melonni
const HEROES: [HeroId; 3] = [HeroId(6), HeroId(7), HeroId(9)];
// Cavalon and House zu Heltzer
const SMALL: MapId = MapId(193);
const LARGE: MapId = MapId(77);

fn towns() -> Scenario {
    let towns = Scenario::new(gate(at(0., 0.)))
        .map(Map::outpost(SMALL, at(0., 0.)).party_limit(2))
        .map(Map::outpost(LARGE, at(0., 0.)));
    let hero = |towns: Scenario, id| towns.hero(id, Character::new());
    HEROES.into_iter().fold(towns, hero)
}

#[test]
fn a_new_town_gets_the_mode_and_the_heroes_of_the_beginning() {
    let folder = Folder::new();
    let bot = folder.bot(&[
        "def show():",
        "    gw.travel.prepare_town(hard_mode=True)",
        "    print('>', gw.party.is_hard_mode(), len(gw.party.heroes()))",
        "gw.travel.travel_to(193)",
        "show()",
        "gw.travel.travel_to(77)",
        "show()",
    ]);
    let sim = towns().start();
    assert_eq!(printed(&play_on(&bot, &sim)), ["True 1", "True 3"]);
}

#[test]
fn a_new_town_gets_the_team_of_the_user_that_fits() {
    let folder = Folder::new();
    let bot = folder.bot(&["gw.travel.travel_to(77)", "gw.travel.prepare_town()"]);
    fs::create_dir(folder.0.join("conf")).unwrap();
    let team = r#"{"team_8": {"hero_1": "Melonni", "hero_2": "Koss"}}"#;
    fs::write(folder.0.join("conf/teams.json"), team).unwrap();
    let sim = towns().start();
    assert_eq!(play_on(&bot, &sim).result, Ok(()));
    let party = sim.party().unwrap();
    let heroes: Vec<_> = party.heroes.iter().map(|hero| hero.hero).collect();
    assert_eq!(heroes, [HEROES[2], HEROES[0]]);
}

#[test]
fn full_bags_that_nobody_may_clear_end_the_run() {
    let folder = Folder::new();
    let bot = folder.bot(&["gw.travel.prepare_town(free_slots=21)"]);
    let run = play_on(&bot, &scenario(field()).start());
    assert!(matches!(run.result, Err(Error::Refused(_))), "{run:?}");
}

#[test]
fn a_script_opens_an_npc_and_hears_its_name_dialog_and_prices() {
    let (ask, more) = (DialogId(0x90), DialogId(0x91));
    let guard = Npc::at(500., 0.)
        .name("Bo [Guard]")
        .says("What is it?")
        .text(ask, "Tell me about this place")
        .answer(ask, move |world| world.say("Well.", &[(more, "And then?")]));
    let trader = Npc::at(1_500., 0.)
        .name("Zin [Material Trader]")
        .trader([(ModelId(930), 7_000), (ModelId(948), 90)]);
    let ground = super::buyers::plain((-500., -500.), (2_000., 500.));
    let town = gate(at(0., 0.)).ground(ground).npc(guard).npc(trader);
    let sim = Scenario::new(town).start();
    let folder = Folder::new();
    let bot = folder.bot(&[
        "gw.npc.watch_dialogs()",
        "npcs = [agent for agent in gw.agents.all() if agent.allegiance == 'npc']",
        "guard, trader = sorted(npcs, key=lambda npc: npc.position.x)",
        "for npc in guard, trader:",
        "    gw.wait_until('its name', 5, lambda: gw.npc.name(npc))",
        "    print('>', gw.npc.name(npc))",
        "    gw.npc.open(npc)",
        "    if npc is guard:",
        "        print('>', gw.npc.dialog()[1:])",
        "        gw.npc.answer([0x90])",
        "        print('>', gw.npc.dialog()[1:])",
        "    print('>', gw.npc.ask_prices(npc))",
    ]);
    let expected = [
        "Bo [Guard]",
        "('What is it?', [(144, 'Tell me about this place')])",
        "('Well.', [(145, 'And then?')])",
        "False",
        "Zin [Material Trader]",
        "True",
    ];
    assert_eq!(printed(&play_on(&bot, &sim)), expected);
    let asked = |command: &Command| matches!(command, Command::AskPrice { .. });
    let commands = sim.commands();
    assert_eq!(commands.iter().filter(|(_, one)| asked(one)).count(), 2);
}

#[test]
fn a_script_knows_the_way_on_foot_between_maps() {
    // connections.txt of gw-data: from Aspenwood Gate to Mount Qinkai, and on to the one of the other side
    let run = play_lines(&[
        "rounded = lambda way: [(a, tuple(map(round, at)), b, tuple(map(round, to))) for a, at, b, to in way]",
        "print('>', rounded(gw.world.way('ASPENWOOD_GATE_LUXON', 'MOUNT_QINKAI')))",
        "print('>', [step[2] for step in gw.world.way(278, 389)])",
        "print('>', gw.world.way(389, 389), gw.world.way(389, 'GREAT_TEMPLE_OF_BALTHAZAR'))",
    ]);
    let expected = [
        "[(389, (-5478, 13710), 200, (-8550, -10866))]",
        "[200, 389]",
        "[] None",
    ];
    assert_eq!(printed(&run), expected);
}
