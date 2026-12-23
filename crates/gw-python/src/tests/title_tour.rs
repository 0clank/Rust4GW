//! The bots for the titles Vanquisher and Cartographer, on a small part of the world.

use serde_json::{Value as Json, json};

use super::*;

/// The town, the area behind it, and the one behind that. They lie side by side on the world map, in row 28 from column 182 on.
/// In Cartography-Data.au3, all around them can be uncovered. A column is 3072 wide on the maps.
const TOWN: MapId = GATE;
const NEAR: MapId = FIELD;
// GWA2_ID_Maps.au3: ID_SILENT_SURF
const FAR: MapId = MapId(203);
/// An outpost with a mission.
const MISSION: MapId = MapId(28);

/// `width` is in columns, and the ground a little smaller.
fn on_world_map(map: Map, column: u32, width: u32, ground: Ground) -> Map {
    let rectangle = WorldRectangle {
        left: column * 32,
        top: 28 * 32,
        right: (column + width) * 32,
        bottom: 29 * 32,
    };
    let edges = MapEdges {
        west: 0.,
        north: 3_072.,
    };
    map.ground(ground).on_world_map(rectangle, edges)
}

fn plain(width: usize) -> Ground {
    let line = "#".repeat(15 * width);
    Ground::drawn(&[line.as_str(); 15])
}

/// Where the party comes in, far enough from the exit.
fn west() -> Position {
    at(1_000., 1_500.)
}

fn town() -> Map {
    let map = Map::outpost(TOWN, west()).exit(at(2_900., 1_500.), NEAR, west());
    on_world_map(map, 182, 1, plain(1))
}

fn near(foe: Foe) -> Map {
    near_on(plain(2)).foe(foe)
}

fn near_on(ground: Ground) -> Map {
    let map = Map::explorable(NEAR, west())
        .exit(at(100., 1_500.), TOWN, west())
        .exit(at(5_900., 1_500.), FAR, west());
    on_world_map(map, 183, 2, ground)
}

fn far(foe: Foe) -> Map {
    let map = Map::explorable(FAR, west())
        .exit(at(100., 1_500.), NEAR, west())
        .foe(foe);
    on_world_map(map, 185, 2, plain(2))
}

fn weak() -> Foe {
    Foe::at(3_500., 1_500.).health(60).damage(1)
}

/// Kills the player at once.
fn deadly() -> Foe {
    Foe::at(3_500., 1_500.).health(1_000_000).damage(10_000)
}

fn world() -> Scenario {
    Scenario::new(town()).map(near(weak())).map(far(weak()))
}

/// Only one area, with this foe.
fn small_world(foe: Foe) -> Sim {
    Scenario::new(town()).map(near(foe)).start()
}

/// The bots in a folder of their own, as they save notes beside it.
struct Bots(Folder);

impl Bots {
    fn new() -> Self {
        let folder = Folder::new();
        let bots = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bots/titles");
        for file in fs::read_dir(bots).unwrap() {
            let file = file.unwrap();
            if file.file_type().unwrap().is_file() {
                fs::copy(file.path(), folder.0.join(file.file_name())).unwrap();
            }
        }
        Self(folder)
    }

    fn path(&self, bot: &str) -> PathBuf {
        self.0.0.join(format!("{bot}.json"))
    }

    fn play(&self, bot: &str, sim: &Sim) -> Run {
        play_on(&self.path(bot), sim)
    }

    /// Empty if nothing was saved.
    fn note(&self, name: &str) -> Json {
        let path = format!("conf/notes/simulated/{name}.json");
        let text = fs::read_to_string(self.0.0.join(path)).unwrap_or_else(|_| "{}".to_owned());
        serde_json::from_str(&text).unwrap()
    }

    /// Where the exits of a map lead.
    fn ways(&self, map: MapId) -> Vec<u64> {
        let routes = self.note("title_routes");
        let exits = routes[map.to_string()].as_array().unwrap().iter();
        exits.map(|exit| exit[4].as_u64().unwrap()).collect()
    }
}

fn is_vanquished(sim: &Sim, map: MapId) -> bool {
    let maps = sim.completion(Completion::Vanquished).unwrap();
    maps.iter().any(|done| done == map)
}

fn names(run: &Run) -> Vec<&str> {
    run.steps().into_iter().map(|(_, name)| name).collect()
}

fn says(run: &Run, text: &str) -> bool {
    let levels = [Level::Info, Level::Warning];
    let mut texts = levels.into_iter().flat_map(|level| run.messages(level));
    texts.any(|said| said.contains(text))
}

fn assert_refused(run: &Run, why: &str) {
    assert!(
        matches!(&run.result, Err(Error::Refused(reason)) if reason.contains(why)),
        "{run:?}"
    );
}

#[test]
fn title_tour_vanquishes_what_is_left_and_learns_the_exits() {
    let bots = Bots::new();
    let sim = world().start();
    let run = bots.play("vanquisher", &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.said);
    let expected = ["Vanquishing Mount Qinkai", "Vanquishing Silent Surf"];
    assert_eq!(names(&run), expected);
    assert!(is_vanquished(&sim, NEAR) && is_vanquished(&sim, FAR));
    assert!(says(&run, "Trying an exit of Aspenwood Gate Luxon"));
    // The way back is learned as well
    assert_eq!(bots.ways(TOWN), [200]);
    assert_eq!(bots.ways(NEAR), [389, 203]);
    assert_eq!(bots.ways(FAR), [200]);
    // It stays where it was last
    assert_eq!(map_of(&sim), FAR);

    // Another character, or the same one later: it knows the way now
    let sim = world().done(Completion::Vanquished, NEAR).start();
    let run = bots.play("vanquisher", &sim);
    assert_eq!(run.result, Ok(()));
    assert_eq!(names(&run), ["Vanquishing Silent Surf"]);
    assert!(says(&run, "On the way to Silent Surf"));
    assert!(!says(&run, "Trying an exit"), "{:?}", run.said);

    // Nothing is left, so it does not begin again and again
    let run = bots.play("vanquisher", &sim);
    assert_refused(&run, "nothing is left to do");
    assert_eq!(map_of(&sim), FAR);
}

#[test]
fn title_tour_skips_an_area_for_good_after_the_second_failure() {
    let bots = Bots::new();
    let control = Control::new();
    let button = control.clone();
    let sim = small_world(deadly());
    // During the second try
    sim.world(|world| world.after(ms(200_000), move |_| button.stop()));
    let run = play_with(&bots.path("vanquisher"), &sim, control);
    assert_eq!(run.result, Err(Error::Stopped));
    let failures = json!({"failures": {"vanquish 200": 1}});
    assert_eq!(bots.note("title_skipped"), failures);

    // The failures of all runs count together
    let sim = small_world(deadly());
    let run = bots.play("vanquisher", &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.said);
    assert_eq!(names(&run).len(), 1);
    let note = bots.note("title_skipped");
    assert_eq!(note["failures"], json!({}));
    let reason = note["vanquish"]["200"].as_str().unwrap();
    assert!(reason.starts_with("Mount Qinkai, "), "{reason}");

    let run = bots.play("vanquisher", &small_world(weak()));
    assert_refused(&run, "nothing is left to do");
    assert!(says(&run, "Mount Qinkai (vanquish)"));
}

/// Uncovered and still covered squares of the row of the maps and the ones beside it, in these columns.
fn covered(sim: &Sim, columns: std::ops::RangeInclusive<i32>) -> Vec<(i32, i32)> {
    let explored = sim.explored().unwrap();
    let squares = columns.flat_map(|column| (27..=29).map(move |row| (column, row)));
    let left = squares.filter(|(column, row)| {
        !explored.contains(Square {
            column: *column,
            row: *row,
        })
    });
    left.collect()
}

#[test]
fn title_tour_uncovers_squares_and_remembers_those_that_it_missed() {
    let bots = Bots::new();
    // The ground in the third column is behind a wall, and nobody can get there
    let line = format!("{}{}{}", "#".repeat(17), ".".repeat(19), "#".repeat(9));
    let ground = Ground::drawn(&[line.as_str(); 15]);
    let map = Map::explorable(NEAR, west()).exit(at(100., 1_500.), TOWN, west());
    let map = on_world_map(map, 183, 3, ground);
    let area = AreaInfo {
        campaign: Campaign::PROPHECIES,
        continent: Continent::KRYTA,
        region: 0,
        kind: AreaKind::MISSION_OUTPOST,
        flags: AreaFlags(0),
        party_limit: None,
        rectangle: None,
    };
    let mission = Map::outpost(MISSION, west()).area(area);
    let mission = on_world_map(mission, 189, 1, plain(1));
    let world = Scenario::new(town()).map(map).map(mission).locked(MISSION);
    let sim = world.start();
    let run = bots.play("cartographer", &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.said);
    assert_eq!(names(&run), ["Exploring Mount Qinkai"]);
    assert!(!sim.party().unwrap().hard_mode);
    // From the second column, the third gets uncovered, and nothing further away
    assert_eq!(covered(&sim, 181..=185), []);
    let missed = bots.note("title_squares")["200"]["missed"].clone();
    assert_eq!(missed, json!([[186, 27], [186, 28], [186, 29]]));
    assert!(says(
        &run,
        "The Great Northern Wall (map 28), squares left: 1"
    ));

    let run = bots.play("cartographer", &sim);
    assert_refused(&run, "nothing is left to do");
}

#[test]
fn title_tour_vanquishes_first_and_uncovers_then() {
    let bots = Bots::new();
    let sim = world().maxed(TitleId(1)).start();
    // The complete title only counts for the bot without the vanquishes
    assert_refused(&bots.play("cartographer", &sim), "nothing is left to do");
    assert_eq!(map_of(&sim), TOWN);
    let run = bots.play("cartographer_vanquish", &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.said);
    assert!(is_vanquished(&sim, NEAR) && is_vanquished(&sim, FAR));
    assert_eq!(covered(&sim, 181..=187), []);
}

#[test]
fn title_tour_leaves_out_what_is_of_another_campaign() {
    let bots = Bots::new();
    let sim = world().start();
    let play = |variant| play_variant(&bots.path("vanquisher"), variant, &sim, Control::new());
    // The maps belong to no campaign, which goes with Prophecies
    let run = play(Some("Factions"));
    assert_refused(&run, "nothing is left to do");
    assert_eq!(play(Some("Prophecies")).result, Ok(()));
}

#[test]
fn title_tour_needs_hard_mode_for_vanquishing() {
    let bots = Bots::new();
    let sim = world().start();
    let is_switch = |command: &Command| matches!(command, Command::SetDifficulty(_));
    sim.world(|world| world.lose_next_of(u32::MAX, is_switch));
    let run = bots.play("vanquisher", &sim);
    assert_refused(&run, "hard mode");
    assert_eq!(map_of(&sim), TOWN);
}

#[test]
fn title_tour_travels_to_a_town_when_it_starts_in_normal_mode_outside() {
    let bots = Bots::new();
    let sim = Scenario::new(near(weak())).map(town()).start();
    let run = bots.play("vanquisher", &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.said);
    assert!(is_vanquished(&sim, NEAR));
}

#[test]
fn title_tour_says_what_it_finds_no_way_to() {
    let bots = Bots::new();
    // An obstacle that the ground does not show is all around the exit
    let blocked = town().obstacle(at(2_900., 1_500.), 1_000.);
    let sim = Scenario::new(blocked).map(near(weak())).start();
    let run = bots.play("vanquisher", &sim);
    assert_refused(&run, "nothing is left to do");
    assert!(says(&run, "Could not leave Aspenwood Gate Luxon"));
    assert!(says(&run, "to which no way was found"));
    assert_eq!(bots.ways(TOWN), [0]);
}

#[test]
fn title_tour_stops_at_any_moment_and_goes_on_later() {
    let bots = Bots::new();
    for seconds in [1, 5, 12, 25, 40] {
        let control = Control::new();
        let button = control.clone();
        let sim = world().start();
        sim.world(|world| world.after(ms(seconds * 1_000), move |_| button.stop()));
        let run = play_with(&bots.path("cartographer_vanquish"), &sim, control);
        assert_eq!(run.result, Err(Error::Stopped), "{seconds}");
        assert!(now(&sim) < ms(seconds * 1_000 + 500), "{seconds}");
        // They can be read, and nobody has failed
        bots.note("title_routes");
        bots.note("title_squares");
        assert_eq!(bots.note("title_skipped"), json!({}));
    }
    assert_eq!(bots.ways(TOWN), [200]);
    let sim = world().start();
    assert_eq!(bots.play("cartographer_vanquish", &sim).result, Ok(()));
}

#[test]
fn title_tour_counts_a_decorated_town_as_the_town() {
    let bots = Bots::new();
    // GWA2_ID_Maps.au3: ID_LIONS_ARCH_HALLOWEEN stands for ID_LIONS_ARCH_DEFAULT, 55
    let decorated = Map::outpost(MapId(808), west()).exit(at(2_900., 1_500.), NEAR, west());
    let decorated = on_world_map(decorated, 182, 1, plain(1));
    let near = Map::explorable(NEAR, west())
        .exit(at(100., 1_500.), MapId(808), west())
        .foe(weak());
    let near = on_world_map(near, 183, 2, plain(2));
    let sim = Scenario::new(decorated).map(near).start();
    let run = bots.play("vanquisher", &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.said);
    assert_eq!(bots.ways(MapId(55)), [200]);
    assert_eq!(bots.ways(NEAR), [55]);
}
