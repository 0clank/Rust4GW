//! The bot that travels to all outposts and searches them.

use serde_json::Value as Json;

use super::*;

// outposts.txt of gw-data: three of Factions, and one of Nightfall. None of them is decorated during a festival
const TSUMEI: MapId = MapId(249);
const SEITUNG: MapId = MapId(250);
const RAN_MUSU: MapId = MapId(251);
const CHAMPIONS_DAWN: MapId = MapId(479);
/// Ascalon City before the Searing.
const ASCALON: MapId = MapId(148);

const NOTE: &str = "conf/notes/simulated/recorded_outposts.json";

/// The bot in a folder of its own, as it saves a note beside it.
fn bot(folder: &Folder) -> PathBuf {
    let bots = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bots/dev");
    for name in ["record_outposts.py", "record_outposts.json"] {
        fs::copy(bots.join(name), folder.0.join(name)).unwrap();
    }
    folder.0.join("record_outposts.json")
}

/// The numbers of the outposts in the note.
fn recorded(folder: &Folder) -> Vec<String> {
    let text = fs::read_to_string(folder.0.join(NOTE)).unwrap_or_else(|_| "{}".into());
    let note: serde_json::Map<String, Json> = serde_json::from_str(&text).unwrap();
    note.keys().cloned().collect()
}

/// 6000 x 1000, with an exit at the far end. The player comes in on the left.
fn outpost(id: MapId) -> Map {
    let line = "#".repeat(30);
    Map::outpost(id, at(500., 500.))
        .ground(Ground::drawn(&[line.as_str(); 5]))
        .exit(at(5_900., 500.), FIELD, at(0., 0.))
}

fn world() -> Scenario {
    Scenario::new(outpost(SEITUNG))
        .map(outpost(TSUMEI))
        .map(outpost(RAN_MUSU))
        .map(outpost(CHAMPIONS_DAWN))
        .map(field())
}

/// Where the player was, one map after the other, beginning with the first.
fn visits(sim: &Sim) -> Vec<MapId> {
    let log = sim.log().into_iter();
    let visits = log.filter_map(|entry| match entry.what {
        Happened::Arrived(map) => Some(map),
        _ => None,
    });
    visits.collect()
}

fn play_factions(bot: &Path, sim: &Sim) -> Run {
    play_variant(bot, Some("Factions"), sim, Control::new())
}

fn warns(run: &Run, start: &str, names: &str) -> bool {
    let mut warnings = run.messages(Level::Warning).into_iter();
    warnings.any(|text| text.starts_with(start) && text.ends_with(names))
}

fn assert_nothing_left(run: &Run) {
    assert!(
        matches!(&run.result, Err(Error::Refused(why)) if why.contains("nothing is left")),
        "{run:?}"
    );
}

#[test]
fn record_outposts_searches_each_one_of_the_campaign_once() {
    let folder = Folder::new();
    let bot = bot(&folder);
    let sim = world().locked(RAN_MUSU).start();
    let run = play_factions(&bot, &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.said);
    // Seitung Harbor last, although the player was there. Never through an exit
    assert_eq!(visits(&sim), [SEITUNG, TSUMEI, SEITUNG]);
    let expected = [
        (1, "Tsumei Village, Shing Jea Island"),
        (2, "Seitung Harbor, Shing Jea Island"),
    ];
    assert_eq!(run.steps(), expected);
    // Ground counts as seen from 1000 away, and nobody goes close to the exit
    let me = sim.world(|world| world.player().unwrap().position);
    assert!(me.x > 4_000., "{me:?}");
    assert_eq!(recorded(&folder), ["249", "250"]);
    let locked = "Left out, because this character has not unlocked them";
    let warnings = run.messages(Level::Warning);
    let locked = warnings.iter().find(|text| text.starts_with(locked));
    let locked = locked.unwrap();
    assert!(locked.contains("Ran Musu Gardens"), "{locked}");
    assert!(!locked.contains("Champion's Dawn"), "{locked}");

    // So it does not begin again and again
    assert_nothing_left(&play_factions(&bot, &sim));
    assert_eq!(visits(&sim).len(), 3);

    // Another character has unlocked one more. Then all campaigns
    let sim = world().start();
    assert_eq!(play_factions(&bot, &sim).result, Ok(()));
    assert_eq!(visits(&sim), [SEITUNG, RAN_MUSU]);
    assert_eq!(play_on(&bot, &sim).result, Ok(()));
    assert_eq!(visits(&sim), [SEITUNG, RAN_MUSU, CHAMPIONS_DAWN]);
}

#[test]
fn record_outposts_stays_long_enough_for_the_recording_in_a_small_one() {
    let folder = Folder::new();
    let ground = Ground::drawn(&["##", "##"]);
    let small = Map::outpost(TSUMEI, at(100., 100.)).ground(ground);
    let sim = Scenario::new(small).start();
    assert_eq!(play_factions(&bot(&folder), &sim).result, Ok(()));
    assert!(now(&sim) >= ms(20_000), "{:?}", now(&sim));
}

#[test]
fn record_outposts_comes_back_at_once_when_the_player_got_out() {
    let folder = Folder::new();
    // It would be fought if the bot stayed there
    let outside = field().foe(Foe::at(800., 0.).health(1_000_000).damage(1));
    let sim = Scenario::new(outpost(TSUMEI)).map(outside).start();
    sim.world(|world| world.after(ms(8_000), |world| world.change_map(FIELD)));
    let run = play_factions(&bot(&folder), &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.said);
    assert_eq!(visits(&sim), [TSUMEI, FIELD, TSUMEI]);
    assert!(warns(&run, "The player got out of", "Tsumei Village"));
    assert_eq!(recorded(&folder), ["249"]);
    let is_fight =
        |command: &Command| matches!(command, Command::UseSkill { .. } | Command::Attack(_));
    assert!(!sim.commands().iter().any(|(_, sent)| is_fight(sent)));
}

#[test]
fn record_outposts_goes_on_after_one_that_it_cannot_get_to() {
    let folder = Folder::new();
    let bot = bot(&folder);
    let sim = world().start();
    // Travelling is tried twice
    let to_tsumei = |command: &Command| matches!(command, Command::Travel { map: TSUMEI, .. });
    sim.world(|world| world.lose_next_of(2, to_tsumei));
    let run = play_factions(&bot, &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.said);
    assert_eq!(recorded(&folder), ["250", "251"]);
    let why = "Not recorded, because something went wrong (1)";
    assert!(warns(&run, why, "Tsumei Village"), "{:?}", run.said);

    // It is tried again in the next run, and a run with nothing else to do is the last one
    sim.world(|world| world.lose_next_of(2, to_tsumei));
    assert_nothing_left(&play_factions(&bot, &sim));
    assert_eq!(play_factions(&bot, &sim).result, Ok(()));
    assert_eq!(recorded(&folder), ["249", "250", "251"]);
}

#[test]
fn record_outposts_goes_on_where_it_was_stopped() {
    let folder = Folder::new();
    let bot = bot(&folder);
    let sim = world().start();
    let control = Control::new();
    let button = control.clone();
    // In the second one
    sim.world(|world| world.after(ms(50_000), move |_| button.stop()));
    let run = play_variant(&bot, Some("Factions"), &sim, control);
    assert_eq!(run.result, Err(Error::Stopped));
    assert_eq!(recorded(&folder), ["249"]);
    let run = play_factions(&bot, &sim);
    assert_eq!(run.result, Ok(()));
    assert_eq!(run.steps().len(), 2);
}

#[test]
fn record_outposts_stays_on_its_side_of_the_searing() {
    for (start, stays) in [(ASCALON, "148"), (TSUMEI, "249")] {
        let folder = Folder::new();
        let other = if start == ASCALON { TSUMEI } else { ASCALON };
        let sim = Scenario::new(outpost(start)).map(outpost(other)).start();
        assert_eq!(play_on(&bot(&folder), &sim).result, Ok(()));
        assert_eq!(recorded(&folder), [stays]);
        assert_eq!(visits(&sim), [start]);
    }
}
