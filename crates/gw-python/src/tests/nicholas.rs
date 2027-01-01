//! The bot for Nicholas the Traveler, in a week in which he is in Maishang Hills and wants one Guardian Moss for a gift.

use serde_json::{Value as Json, json};

use super::buyers::plain;
use super::*;

/// From here one walks to Mount Qinkai. Places and maps are from connections.txt of gw-data.
const FARM_TOWN: MapId = GATE;
const FARM: MapId = FIELD;
/// The outpost Gyala Hatchery, from which one walks to Maishang Hills.
const HIS_TOWN: MapId = MapId(224);
const HIS_MAP: MapId = MapId(199);

// GWA2_ID_Items.au3
const MOSS: ModelId = ModelId(849);
const ALE: ModelId = ModelId(5585);
const GIFT: ModelId = ModelId(31148);
/// Made up.
const DRAGON_MOSS: ModelId = ModelId(4001);
const WARDEN: ModelId = ModelId(4002);

/// In nicholas_weeks.py.
fn his_place() -> Position {
    at(9_516., 5_994.)
}

/// The list of weeks begins on 2024-07-08, and Guardian Moss is number 129 of it: 2026-12-28, 15:00 UTC.
const MONDAY: u64 = 1_720_450_800 + 129 * 7 * 24 * 3_600;
const DAY: u64 = 24 * 3_600;

/// Plays the bot at a time of ours with a small database: Dragon Moss has the item, was recorded at two places of Mount Qinkai, and
/// lives in Maishang Hills too by the wiki.
const SCRIPT: &str = r#"
import pathlib, sqlite3
import nicholas_the_traveler as bot

TABLES = """
CREATE TABLE wiki_item (id INTEGER PRIMARY KEY, name TEXT, model INTEGER);
CREATE TABLE wiki_drop (foe INTEGER, item INTEGER, only_if TEXT);
CREATE TABLE location (id INTEGER PRIMARY KEY, name TEXT);
CREATE TABLE region (id INTEGER PRIMARY KEY, name TEXT, campaign TEXT);
CREATE TABLE area (id INTEGER PRIMARY KEY, location INTEGER, type TEXT, vanquish INTEGER, region INTEGER);
CREATE TABLE area_foe (area INTEGER, foe INTEGER, boss INTEGER, only_if TEXT);
CREATE TABLE seen_foe (model INTEGER PRIMARY KEY, foe INTEGER);
CREATE TABLE spawn_group (id INTEGER PRIMARY KEY, map INTEGER, x REAL, y REAL, seen INTEGER, visits INTEGER);
CREATE TABLE spawn (spawn_group INTEGER, seen_foe INTEGER, level INTEGER);
CREATE TABLE wiki_npc (id INTEGER PRIMARY KEY, name TEXT);
CREATE TABLE wiki_npc_location (npc INTEGER, location INTEGER);
CREATE TABLE wiki_npc_ware (npc INTEGER, place INTEGER, kind TEXT, name TEXT, gold INTEGER);
CREATE TABLE wiki_npc_ware_cost (npc INTEGER, place INTEGER, item TEXT, amount INTEGER);
INSERT INTO wiki_item VALUES (1, 'Guardian Moss', 849), (2, 'Dwarven Ale', 5585);
INSERT INTO wiki_drop VALUES (1, 1, NULL);
INSERT INTO region VALUES (1, 'The Jade Sea', 'Factions');
INSERT INTO location VALUES (1, 'Mount Qinkai'), (2, 'Maishang Hills'), (3, 'The Floodplain of Mahnkelon'), (4, 'Boreas Seabed');
INSERT INTO area VALUES (1, 1, 'Explorable area', 100, 1), (2, 2, 'Explorable area', 100, 1), (3, 3, 'Explorable area', 100, 1), (4, 4, 'Explorable area', 100, 1);
INSERT INTO area_foe VALUES (1, 1, 0, NULL), (1, 2, 0, NULL), (2, 1, 0, NULL), (2, 2, 0, NULL);
INSERT INTO seen_foe VALUES (4001, 1), (4002, 2);
INSERT INTO spawn_group VALUES (1, 200, -5000, -10866, 1, 1), (2, 200, -1000, -10866, 1, 1), (3, 200, 9000, -10866, 1, 1);
WITH RECURSIVE ten(x) AS (VALUES (1) UNION ALL SELECT x + 1 FROM ten WHERE x < 10)
    INSERT INTO spawn SELECT id, CASE id WHEN 3 THEN 4002 ELSE 4001 END, 20 FROM spawn_group, ten;
INSERT INTO wiki_npc VALUES (1, 'Natsuko');
INSERT INTO wiki_npc_location VALUES (1, 1);
INSERT INTO wiki_npc_ware VALUES (1, 0, 'sells', 'Dwarven Ale', 200);
"""

def run(gw):
    path = pathlib.Path(__file__).with_name("world.db")
    if not path.exists():
        with sqlite3.connect(path) as file:
            file.executescript(TABLES)
    bot.run(gw, clock=lambda: TIME + gw.now(), database=path)
"#;

/// The bot in a folder of its own, as it saves notes beside it.
struct Nicholas(Folder);

impl Nicholas {
    fn new() -> Self {
        let folder = Folder::new();
        let bots = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bots/farms");
        for name in [
            "nicholas_the_traveler.json",
            "nicholas_the_traveler.py",
            "nicholas_farms.py",
            "nicholas_weeks.py",
        ] {
            fs::copy(bots.join(name), folder.0.join(name)).unwrap();
        }
        Self(folder)
    }

    /// `time` is in seconds after the week has begun.
    fn play(&self, time: u64, sim: &Sim) -> Run {
        self.play_with(time, None, sim, Control::new())
    }

    fn play_with(&self, time: u64, variant: Option<&str>, sim: &Sim, control: Control) -> Run {
        self.play_script(SCRIPT, time, variant, sim, control)
    }

    fn play_script(
        &self,
        script: &str,
        time: u64,
        variant: Option<&str>,
        sim: &Sim,
        control: Control,
    ) -> Run {
        let bot = self.0.0.join("nicholas_the_traveler.json");
        let text = fs::read_to_string(&bot).unwrap();
        self.0.write(
            "timed.json",
            &text.replace("nicholas_the_traveler.py", "timed.py"),
        );
        let script = script.replace("TIME", &(MONDAY + time).to_string());
        self.0.write("timed.py", &script);
        play_variant(&self.0.0.join("timed.json"), variant, sim, control)
    }

    /// Empty if nothing was saved.
    fn note(&self, name: &str) -> Json {
        let path = format!("conf/notes/simulated/{name}.json");
        let text = fs::read_to_string(self.0.0.join(path)).unwrap_or_else(|_| "{}".to_owned());
        serde_json::from_str(&text).unwrap()
    }
}

const SOME: DialogId = DialogId(0x81);
const NONE_YET: DialogId = DialogId(0x82);
const ALL: DialogId = DialogId(0x83);
const ONE: DialogId = DialogId(0x84);

fn nicholas(place: Position, left: u32) -> Npc {
    nicholas_for(MOSS, 1, place, left)
}

/// Nicholas as in https://wiki.guildwars.com/wiki/Nicholas_the_Traveler, who wants `each` pieces of an item for a gift, and still gives
/// `left` gifts to this account.
fn nicholas_for(item: ModelId, each: u32, place: Position, left: u32) -> Npc {
    let left = Arc::new(Mutex::new(left));
    let fits = {
        let left = left.clone();
        move |world: &World| (world.carried(item) / each).min(*left.lock().unwrap())
    };
    let trade = move |world: &mut World, gifts: u32| {
        if world.take_pieces(item, gifts * each) {
            world.give(Stuff::new(GIFT).stack(gifts));
            *left.lock().unwrap() -= gifts;
            world.say("Thank you. May our paths cross again soon!", &[]);
        }
    };
    let trade = Arc::new(trade);
    let (all, asks) = (fits.clone(), trade.clone());
    Npc::at(place.x, place.y)
        .name("Nicholas the Traveler")
        .says("Hello there! Do you have what I want?")
        .text(SOME, "I have some right here!")
        .text(NONE_YET, "Let me get back to you on that!")
        .answer(SOME, move |world| match fits(world) {
            0 => world.say(
                "I'm sorry, but it appears you don't have quite as many as I need.",
                &[],
            ),
            1 => asks(world, 1),
            most => {
                let most = format!("You can have {most} of them!");
                let offers = [(ALL, most.as_str()), (ONE, "How about just 1 of them?")];
                world.say("How many can I have?", &offers);
            }
        })
        .answer(NONE_YET, |_| ())
        .answer_later(ALL, {
            let trade = trade.clone();
            move |world| {
                let gifts = all(world);
                trade(world, gifts);
            }
        })
        .answer_later(ONE, move |world| trade(world, 1))
}

fn moss_at(x: f32) -> Foe {
    dropper(x, -10_866.)
}

fn dropper(x: f32, y: f32) -> Foe {
    Foe::at(x, y)
        .model(DRAGON_MOSS)
        .health(60)
        .damage(1)
        .drops(Stuff::new(MOSS))
}

fn farm_town() -> Map {
    Map::outpost(FARM_TOWN, at(-4_000., 13_710.))
        .ground(plain((-8_000., 12_000.), (0., 15_000.)))
        .exit(at(-5_478., 13_710.), FARM, at(-8_000., -10_866.))
}

fn farm_map() -> Map {
    Map::explorable(FARM, at(-8_000., -10_866.))
        .ground(plain((-9_000., -12_500.), (10_000., -9_000.)))
        .exit(at(-8_550., -10_866.), FARM_TOWN, at(-4_000., 13_710.))
}

fn his_town() -> Map {
    Map::outpost(HIS_TOWN, at(4_228., 24_000.))
        .ground(plain((2_000., 22_000.), (8_000., 27_000.)))
        .exit(at(4_228., 25_833.), HIS_MAP, at(13_444., -10_300.))
}

fn his_map() -> Map {
    Map::explorable(HIS_MAP, at(13_444., -10_300.))
        .ground(plain((7_000., -12_000.), (15_000., 8_000.)))
        .exit(at(13_444., -11_031.), HIS_TOWN, at(4_228., 24_000.))
}

/// The outpost Kodonur Crossroads, from which one walks to The Floodplain of Mahnkelon. There he is a week later and wants 6 Dwarven Ale.
fn crossroads() -> Map {
    Map::outpost(MapId(424), at(4_000., 4_000.))
        .ground(plain((3_000., 3_000.), (5_000., 5_000.)))
        .exit(at(4_659., 4_323.), MapId(384), at(-22_400., -17_212.))
}

fn floodplain() -> Map {
    Map::explorable(MapId(384), at(-22_400., -17_212.))
        .ground(plain((-24_000., -18_000.), (-16_000., -12_000.)))
        .exit(at(-23_031., -17_212.), MapId(424), at(4_000., 4_000.))
}

/// Two Dragon Moss stand where they were recorded, the second one a little off. Another foe far behind them has nothing.
fn world_with(npc: Npc) -> Scenario {
    let warden = Foe::at(9_000., -10_866.).model(WARDEN).health(60).damage(1);
    Scenario::new(his_town())
        .map(farm_town())
        .map(
            farm_map()
                .foe(moss_at(-5_000.))
                .foe(moss_at(1_500.))
                .foe(warden),
        )
        .map(his_map().npc(npc))
}

fn world() -> Scenario {
    world_with(nicholas(his_place(), 5))
}

fn moss(pieces: u32) -> Stuff {
    Stuff::new(MOSS).stack(pieces)
}

fn carried(sim: &Sim, model: ModelId) -> u32 {
    sim.world(|world| world.carried(model))
}

fn visits(sim: &Sim, map: MapId) -> usize {
    let log = sim.log().into_iter();
    log.filter(|entry| entry.what == Happened::Arrived(map))
        .count()
}

fn assert_refused(run: &Run, why: &str) {
    assert!(
        matches!(&run.result, Err(Error::Refused(reason)) if reason.contains(why)),
        "{run:?}"
    );
}

fn says(run: &Run, text: &str) -> bool {
    let levels = [Level::Info, Level::Warning];
    let mut texts = levels.into_iter().flat_map(|level| run.messages(level));
    texts.any(|said| said.contains(text))
}

#[test]
fn nicholas_gets_what_was_farmed_and_gives_five_gifts() {
    let bot = Nicholas::new();
    let sim = world().start();
    let run = bot.play(DAY, &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.said);
    // Two a trip, and one of the third is enough
    assert_eq!((visits(&sim, FARM), visits(&sim, HIS_MAP)), (3, 1));
    assert_eq!((carried(&sim, GIFT), carried(&sim, MOSS)), (5, 0));
    assert_eq!(map_of(&sim), HIS_TOWN);
    assert_eq!(bot.note("nicholas_gifts"), json!({"week": 129, "gifts": 5}));
    let trips = bot.note("nicholas_farms")["Guardian Moss"]["200"].clone();
    assert_eq!(trips[1], 5, "{trips}");

    // Repeated in the same week
    let before = sim.log().len();
    let run = bot.play(2 * DAY, &sim);
    assert_refused(&run, "were collected on this computer already");
    assert_eq!(map_of(&sim), HIS_TOWN);
    assert!(
        !sim.log()[before..]
            .iter()
            .any(|entry| matches!(entry.what, Happened::Arrived(_)))
    );
}

#[test]
fn nicholas_gets_what_is_in_the_storage_chest_without_a_farm() {
    let bot = Nicholas::new();
    let sim = world().stores(moss(3)).carries(moss(2)).start();
    let run = bot.play(DAY, &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.said);
    assert_eq!((carried(&sim, GIFT), visits(&sim, FARM)), (5, 0));
    // The same note, but another account
    let sim = world().carries(moss(5)).start();
    assert_refused(&bot.play(DAY, &sim), "choose the variant");
    let run = bot.play_with(DAY, Some("Another account"), &sim, Control::new());
    assert_eq!(run.result, Ok(()), "{:?}", run.said);
    assert_eq!(carried(&sim, GIFT), 5);
}

#[test]
fn nicholas_gives_less_if_the_account_had_some_this_week() {
    let bot = Nicholas::new();
    for (left, result) in [(2, Ok(())), (0, Err(()))] {
        let bot = if left == 0 { &Nicholas::new() } else { &bot };
        let sim = world_with(nicholas(his_place(), left))
            .carries(moss(5))
            .start();
        let run = bot.play(DAY, &sim);
        assert_eq!(run.result.clone().map_err(|_| ()), result, "{:?}", run.said);
        assert_eq!((carried(&sim, GIFT), carried(&sim, MOSS)), (left, 5 - left));
    }
    // The bot knows now that there are no more
    assert_eq!(bot.note("nicholas_gifts"), json!({"week": 129, "gifts": 5}));
}

#[test]
fn nicholas_is_searched_for_if_he_stands_somewhere_else() {
    let bot = Nicholas::new();
    let passer = Npc::at(9_600., 6_100.).name("Somebody");
    let map = his_map().npc(nicholas(at(8_000., -4_000.), 5)).npc(passer);
    let sim = Scenario::new(his_town()).map(map).carries(moss(5)).start();
    let run = bot.play(DAY, &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.said);
    assert_eq!(carried(&sim, GIFT), 5);
}

#[test]
fn nicholas_is_reached_through_an_exit_that_the_program_does_not_know() {
    // Kraken Eye is number 20 of the list, two of them for a gift, and he is in Boreas Seabed. One gets there from the outpost Zos Shivros
    // Channel, which has another exit too
    const KRAKEN_EYE: ModelId = ModelId(843);
    let (channel, seabed) = (MapId(273), MapId(247));
    let town = Map::outpost(channel, at(500., 500.))
        .ground(plain((0., 0.), (6_000., 1_000.)))
        .exit(at(200., 500.), FIELD, at(0., 0.))
        .exit(at(5_800., 500.), seabed, at(1_000., 500.));
    let his_map = Map::explorable(seabed, at(1_000., 500.))
        .ground(plain((0., 0.), (9_000., 1_000.)))
        .npc(nicholas_for(KRAKEN_EYE, 2, at(8_000., 500.), 5));
    let eyes = Stuff::new(KRAKEN_EYE).stack(7);
    let sim = Scenario::new(town)
        .map(his_map)
        .map(field())
        .carries(eyes)
        .start();
    let run = Nicholas::new().play((137 + 20 - 129) * 7 * DAY + DAY, &sim);
    // It has only enough for three gifts
    assert_refused(&run, "3 Kraken Eye are missing");
    assert_eq!(
        (carried(&sim, GIFT), carried(&sim, KRAKEN_EYE)),
        (3, 1),
        "{:?}",
        run.said
    );
    assert_eq!((visits(&sim, FIELD), visits(&sim, seabed)), (1, 1));
}

#[test]
fn a_farm_that_fails_twice_is_changed_for_the_next_one() {
    let bot = Nicholas::new();
    let deadly = Foe::at(-5_000., -10_866.).health(1_000_000).damage(10_000);
    // On his own map only the wiki says that Dragon Moss lives there, so all of it is searched
    let droppers = (0..5_u8).map(|number| dropper(8_000., -8_000. + 1_500. * f32::from(number)));
    let his_map = droppers.fold(his_map().npc(nicholas(his_place(), 5)), Map::foe);
    let sim = Scenario::new(his_town())
        .map(farm_town())
        .map(farm_map().foe(deadly))
        .map(his_map)
        .start();
    let run = bot.play(DAY, &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.said);
    assert_eq!(visits(&sim, FARM), 2);
    assert!(
        says(&run, "The trip to Mount Qinkai has failed"),
        "{:?}",
        run.said
    );
    // With the last piece straight to him, as he is on the same map
    assert_eq!((carried(&sim, GIFT), visits(&sim, HIS_MAP)), (5, 1));
}

#[test]
fn nicholas_gets_what_there_is_before_the_week_ends() {
    let bot = Nicholas::new();
    // The trips take longer than the 2 minutes until the last half an hour of the week
    let sim = world().carries(moss(1)).start();
    let run = bot.play(7 * DAY - 32 * 60, &sim);
    let gifts = carried(&sim, GIFT);
    assert!((1..5).contains(&gifts), "{gifts}: {:?}", run.said);
    assert_eq!(carried(&sim, MOSS), 0);
    // In the next week he is in The Floodplain of Mahnkelon, where this character cannot go
    assert!(says(&run, "There is not enough time left for this week"));
    assert_refused(
        &run,
        "no outpost from which a way to The Floodplain of Mahnkelon is known",
    );
}

#[test]
fn the_player_is_told_who_has_what_no_foe_drops() {
    let world = || Scenario::new(crossroads()).map(floodplain());
    let sim = world().start();
    let run = Nicholas::new().play(8 * DAY, &sim);
    assert_refused(&run, "30 Dwarven Ale are missing");
    assert_refused(&run, "Natsuko in Mount Qinkai sells it for 200 gold");
    assert_eq!(visits(&sim, MapId(384)), 0);
    // What is enough for some gifts is brought all the same
    let sim = world().stores(Stuff::new(ALE).stack(13)).start();
    Nicholas::new().play(8 * DAY, &sim);
    assert_eq!(carried(&sim, ALE), 13);
    assert!(visits(&sim, MapId(384)) > 0);
}

#[test]
fn what_a_collector_wants_is_farmed_for_the_player() {
    // Somebody gives a Dwarven Ale for two Guardian Moss. 30 are wanted, and two foes drop 29 Moss and one more
    let bot = Nicholas::new();
    let swap = "UPDATE wiki_npc_ware SET kind = 'collector', gold = NULL;
        INSERT INTO wiki_npc_ware_cost VALUES (1, 0, 'Guardian Moss', 2);
        \"\"\"\n\ndef run(gw)";
    let script = SCRIPT.replace("\"\"\"\n\ndef run(gw)", swap);
    assert_ne!(script, SCRIPT);
    let rich = |x| moss_at(x).drops(moss(29));
    let sim = Scenario::new(crossroads())
        .map(floodplain())
        .map(farm_town())
        .map(farm_map().foe(rich(-5_000.)).foe(rich(1_500.)))
        .start();
    let run = bot.play_script(&script, 8 * DAY, None, &sim, Control::new());
    assert_refused(
        &run,
        "has 60 Guardian Moss now. Trade them for 30 Dwarven Ale with Natsuko in Mount Qinkai",
    );
    assert_eq!((carried(&sim, MOSS), visits(&sim, FARM)), (60, 1));
}

#[test]
fn nicholas_bot_stops_at_any_moment() {
    let bot = Nicholas::new();
    for seconds in [1, 20, 50, 90, 200] {
        let control = Control::new();
        let button = control.clone();
        let sim = world().start();
        sim.world(|world| world.after(ms(seconds * 1_000), move |_| button.stop()));
        let run = bot.play_with(DAY, None, &sim, control);
        assert_eq!(run.result, Err(Error::Stopped), "{seconds}");
        assert!(now(&sim) < ms(seconds * 1_000 + 500), "{seconds}");
    }
}

/// Runs these lines beside the files of the bot, with the small database.
fn check(lines: &str) {
    let bot = Nicholas::new();
    let (tables, _) = SCRIPT.split_once("def run(gw):").unwrap();
    let lines = lines.trim_start_matches('\n');
    let script = format!(
        "{tables}\nfrom nicholas_farms import Database, Finder, Way\n\ndef run(gw):\n{lines}"
    );
    let path = bot.0.bot_with("", &script);
    let run = play_on(&path, &scenario(field()).start());
    assert_eq!(run.result, Ok(()), "{:?}", run.messages(Level::Error));
}

#[test]
fn the_farm_for_nicholas_is_the_one_with_the_shortest_time() {
    // By hand: 17 s to load the map and 40 s in town. 2,304 to the first group are 20 s with the detours, and its ten foes 30 s: 107 s. Of
    // ten droppers 16 % give something, and 1 of 8 of that is for the player: 0.2. So one piece takes 535 s.
    // The second group is 28,800 further: 250 s and 30 s more, 387 s for 0.4, which is 967 s for a piece. It is not worth the way
    check(
        r#"
    path = pathlib.Path(__file__).with_name("world.db")
    with sqlite3.connect(path) as file:
        file.executescript(TABLES)
        file.execute("DELETE FROM spawn_group WHERE id = 3")
        file.execute("UPDATE spawn_group SET x = 0, y = CASE id WHEN 1 THEN 2304 ELSE 31104 END")
    ways = {200: Way(389, 1, 0, (0, 0), 8), 199: Way(224, 1, 0, (0, 0), 8)}
    names = {199: "Maishang Hills", 200: "Mount Qinkai"}

    def farms(needed, **more):
        with Database(path) as world:
            return Finder(world, names, ways.get, **more).farms("Guardian Moss", needed)

    first, second = farms(1)
    assert (first.map, first.outpost, first.places, first.models) == (200, 389, ((0, 2304),), {4001}), first
    assert abs(first.seconds_needed - 535) < 1 and abs(first.pieces - 0.2) < 0.001, first
    # Its 100 foes are of two kinds, and one of them drops it: 57 s and 100 times 11 s for 50 droppers, which give one piece
    assert (second.map, second.places, second.droppers) == (199, (), 50), second
    assert abs(second.seconds_needed - 1157) < 1, second
    # A map that players go to has twice as many of them, as it is counted
    with Database(path) as world:
        known = Finder(world, names, ways.get).farms("Guardian Moss", 1, known=[199])
    assert abs(known[1].pieces - 2) < 0.001, known
    # Nothing in the time in which four pieces should have come: one piece takes (2 * 535 + 2140) / 2 = 1605 s now
    first, second = farms(1, measured={200: (2140, 0)})
    assert first.map == 199 and abs(second.seconds_needed - 1605) < 1, second
    # Without a way there is no farm
    del ways[200]
    assert [farm.map for farm in farms(1)] == [199]

    with sqlite3.connect(path) as file:
        file.execute("UPDATE wiki_drop SET only_if = 'level 24'")
    ways[200] = ways[199]
    # Those that were recorded have level 20, so the map counts as one of which only the wiki tells
    assert sorted((farm.map, farm.places) for farm in farms(1)) == [(199, ()), (200, ())]
    with sqlite3.connect(path) as file:
        file.execute("INSERT INTO region VALUES (2, 'Echovald Forest', 'Factions')")
        file.execute("DELETE FROM seen_foe")
    for condition, maps in [("during Winds of Change", []), ("in Echovald Forest", []), ("The Jade Sea", [199, 200])]:
        with sqlite3.connect(path) as file:
            file.execute("UPDATE wiki_drop SET only_if = ?", (condition,))
        assert sorted(farm.map for farm in farms(1)) == maps, condition
"#,
    );
}

#[test]
fn nicholas_gets_the_answer_with_the_most_gifts() {
    check(
        r#"
    most = [(5, "You can have 12 of them!"), (6, "How about just 2 of them?")]
    assert bot.best_offer(most, 0) == 5
    assert bot.best_offer(list(reversed(most)), 0) == 5
    # If yes was not the first answer, it is the other one the next time. Their texts can be unknown
    first = [(1, "I have some right here!"), (2, None)]
    assert [bot.best_offer(first, turn) for turn in (0, 1, 2)] == [1, 2, 1]
    assert bot.is_nicholas("Nicholas the Traveler") and not bot.is_nicholas("Professor Yakkington")
"#,
    );
}

#[test]
fn the_places_of_all_weeks_are_in_the_database() {
    check(
        r#"
    from nicholas_weeks import KNOWN, WEEKS
    outposts = {outpost.id for outpost in gw.world.outposts()}
    areas = {area.id: area.name for area in gw.world.areas() if area.name and area.id not in outposts}
    here = pathlib.Path(r"ROOT") / "world" / "world.db"
    with Database(here) as world:
        maps = world.maps(areas)
        # One of these counts as an outpost in the list of the program
        unknown = {week.map for week in WEEKS} | {map for known in KNOWN.values() for map in known}
        assert unknown - set(maps) <= {237, 349}, unknown - set(maps)
        # Each of these names stands for two or three maps. These are the numbers of the explorable areas in gw-data
        for map, name in {72: "The Underworld", 128: "The Eternal Grove", 144: "Gyala Hatchery", 246: "Zen Daijun"}.items():
            assert maps.get(map) == name, name
        for week in WEEKS:
            assert week.map not in maps or maps[week.map] == week.map_name, week
            assert world.model(week.item) in (week.model, None), week
        way = Way(388, 1, 0, None, 8)
        best = Finder(world, maps, lambda map: way).farms("Guardian Moss", 5)[0]
        assert best.places and best.models and best.pieces > 0, best
"#
        .replace(
            "ROOT",
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .to_str()
                .unwrap(),
        )
        .as_str(),
    );
}
