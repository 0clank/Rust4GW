//! The bots of farms. Each begins in an outpost, plays on the map behind it and has its own party, so that all of it is in its file. It can
//! go on through an exit to another map. The simulation has no outposts: the party begins on the first map, where it comes in from there.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use gw_core::{HeroId, MapId, Position};
use gw_data::outposts;
use gw_json::format::{ActionKind, Play};
use gw_json::{File, read_file};
use gw_sim::Character;

use super::Answer;

const FOLDER: &str = "bots/farms";

/// What the simulation has to know of a bot that leaves its outpost by itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    pub from: MapId,
    /// At least one.
    pub legs: Vec<Leg>,
}

/// All that it does on a map before it goes to the next one. It can come back to a map, and all foes are there again.
#[derive(Clone, Debug, PartialEq)]
pub struct Leg {
    pub map: MapId,
    /// Where it pulls foes or fights them, and from how far around.
    aims: Vec<(Position, f32)>,
    wants_all: bool,
}

impl Way {
    /// `None` for all bots that begin wherever they are, and for those in Python: they are not played in a simulation.
    pub fn of(file: &File) -> Option<Self> {
        let bot = file.bot(None).ok()?;
        let Play::Actions(actions) = &bot.play else {
            return None;
        };
        let mut legs: Vec<Leg> = Vec::new();
        for action in actions {
            let aim = match action.kind {
                ActionKind::LeaveOutpost { map, .. } if legs.is_empty() => {
                    legs.push(Leg::new(map));
                    continue;
                }
                // Before it leaves the outpost, that is a way through towns
                ActionKind::Exit {
                    map, part: false, ..
                } if !legs.is_empty() => {
                    // Nobody fights there, so the run is over
                    if outposts::all().iter().any(|it| it.id == map) {
                        break;
                    }
                    legs.push(Leg::new(map));
                    continue;
                }
                ActionKind::Pull { at, range } => (at, range),
                ActionKind::Clear { at } => (at, action.fight.range),
                _ => continue,
            };
            if let Some(leg) = legs.last_mut() {
                leg.aims.push(aim);
            }
        }
        // One that never says whom it is after wants all of them. If it does so on one of its maps, it only runs through the others
        let has_aims = legs.iter().any(|leg| !leg.aims.is_empty());
        if has_aims {
            legs.iter_mut().for_each(|leg| leg.wants_all = false);
        }
        Some(Self {
            from: bot.start?,
            legs: (!legs.is_empty()).then_some(legs)?,
        })
    }
}

impl Leg {
    fn new(map: MapId) -> Self {
        Self {
            map,
            aims: Vec::new(),
            wants_all: true,
        }
    }

    /// Whether the bot wants to kill the foe that stands here at the beginning. It leaves all others alone.
    pub fn is_for(&self, at: Position) -> bool {
        let mut aims = self.aims.iter();
        self.wants_all || aims.any(|(place, range)| place.distance_to(at) <= *range)
    }
}

pub struct Farm {
    pub name: String,
    pub about: Option<String>,
    /// Below the folder of the repository.
    pub file: PathBuf,
    pub way: Way,
}

/// Those that can be played, in the order of their names.
pub fn all(home: &Path) -> Answer<Vec<Farm>> {
    let folder = home.join(FOLDER);
    let entries = std::fs::read_dir(&folder);
    let entries = entries.map_err(|error| format!("{}: {error}", folder.display()))?;
    let mut all = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !Path::new(&name).extension().is_some_and(|it| it == "json") {
            continue;
        }
        // The window tells about files with mistakes
        let Ok(file) = read_file(&entry.path(), SystemTime::now()) else {
            continue;
        };
        if let (Ok(bot), Some(way)) = (file.bot(None), Way::of(&file)) {
            all.push(Farm {
                name: bot.name.clone(),
                about: bot.description.clone(),
                file: Path::new(FOLDER).join(name),
                way,
            });
        }
    }
    all.sort_by(|one, other| one.name.cmp(&other.name));
    Ok(all)
}

/// `None` if the text is not the name of one.
pub fn named(home: &Path, text: &str) -> Answer<Option<Farm>> {
    let mut all = all(home)?.into_iter();
    Ok(all.find(|farm| farm.name.eq_ignore_ascii_case(text)))
}

/// Switches those skills of the heroes off that the bot uses itself. They go by their place in the party, as in the bot.
pub fn switch_off(file: &File, heroes: &mut [(HeroId, Character)]) {
    let setups = file.bot(None).map(|bot| bot.party.heroes.as_slice());
    for ((_, hero), setup) in heroes.iter_mut().zip(setups.unwrap_or_default()) {
        for slot in &setup.disabled_skills {
            *hero = hero.clone().disabled(*slot);
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::sync::atomic::{AtomicU32, Ordering};

    use gw_data::connections;

    use super::super::{Loader, Options, run};
    use super::*;

    fn home() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    #[test]
    fn a_farm_is_found_by_its_name_and_begins_where_it_comes_from_its_outpost() {
        let home = home();
        assert!(named(&home, "Jaya Bluffs").unwrap().is_none());
        let farm = named(&home, "mantids").unwrap().unwrap();
        // Nahpui Quarter and Wajjun Bazaar
        let maps: Vec<_> = farm.way.legs.iter().map(|leg| leg.map).collect();
        assert_eq!((farm.way.from, maps), (MapId(216), vec![MapId(239)]));
        let mut loader = Loader::new(&home).unwrap();
        loader.comes_from = Some(farm.way.from);
        let place = loader.map(MapId(239), None).unwrap();
        let mut exits = connections::exits(MapId(239));
        let exit = exits.find(|it| it.to == farm.way.from).unwrap();
        let away = place.start.distance_to(exit.begins());
        assert!(away < 1_500.0, "{away}");
    }

    /// A bot of Wajjun Bazaar that does this there.
    fn way_of(actions: &str) -> Way {
        let text = format!(
            r#"{{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Farms", "duration": 1, "start": "NAHPUI_QUARTER",
                "actions": [{{"do": "leave_outpost", "map": "WAJJUN_BAZAAR", "way": [[0, 0]]}}, {actions}]}}"#
        );
        let file = gw_json::read_text(&text, Path::new("test.json"), SystemTime::now()).unwrap();
        Way::of(&file).unwrap()
    }

    #[test]
    fn a_bot_wants_the_foes_that_it_pulls_or_fights_and_otherwise_all() {
        let place = |x: f32| Position::new(x, 0.0);
        let wants =
            |way: &Way| [0.0, 900.0, 5_000.0, 6_100.0].map(|x| way.legs[0].is_for(place(x)));
        let way = way_of(
            r#"{"do": "pull", "at": [0, 0], "range": 1000}, {"do": "clear", "at": [5000, 0], "range": 1200}"#,
        );
        assert_eq!(wants(&way), [true, true, true, true]);
        let way = way_of(r#"{"do": "clear", "at": [5000, 0], "range": 1000}"#);
        assert_eq!(wants(&way), [false, false, true, false]);
        let way = way_of(r#"{"do": "run_past", "points": [[0, 0]]}"#);
        assert_eq!(wants(&way), [true; 4]);
    }

    #[test]
    fn a_way_goes_on_through_the_exits_until_it_comes_to_an_outpost() {
        let place = |x: f32| Position::new(x, 0.0);
        let way = way_of(
            r#"{"do": "exit", "at": [1, 1], "map": "WAJJUN_BAZAAR", "part": true}, {"do": "clear", "at": [0, 0], "range": 1000},
               {"do": "exit", "at": [17384, 5240], "map": "XAQUANG_SKYWAY"}, {"do": "run", "points": [[0, 0]]},
               {"do": "exit", "at": [-16408, 8312], "map": "WAJJUN_BAZAAR"}, {"do": "clear", "at": [5000, 0], "range": 1000},
               {"do": "exit", "at": [9064, -20030], "map": "NAHPUI_QUARTER"}, {"do": "clear", "at": [9000, 0], "range": 1000}"#,
        );
        let legs = way.legs.iter();
        let legs = legs.map(|leg| {
            (
                leg.map.0,
                [0.0, 5_000.0, 9_000.0].map(|x| leg.is_for(place(x))),
            )
        });
        // It only runs through Xaquang Skyway, so it wants nobody there
        let expected = [
            (239, [true, false, false]),
            (31, [false; 3]),
            (239, [false, true, false]),
        ];
        assert_eq!(legs.collect::<Vec<_>>(), expected);
    }

    /// Out of Ran Musu Gardens and through Kinya Province.
    fn through_kinya_province(then: &str) -> String {
        let bot = format!(
            r#"{{"format": "BotsHub bot", "version": 1, "name": "Two maps", "category": "Farms", "duration": 3, "start": "RAN_MUSU_GARDENS",
                "actions": [{{"do": "leave_outpost", "map": "KINYA_PROVINCE", "way": [[0, 0]]}}, {then}]}}"#
        );
        played_by(&bot, "Kinya Province", &["--normal"])
    }

    /// Three of the Crimson Skull are close to where one comes into Sunqua Vale: one stands there, and two only come out when somebody is
    /// near. Nobody is on the way there.
    #[test]
    fn a_farm_goes_on_to_the_next_map_and_fights_there() {
        let fight = r#"{"do": "clear", "at": [-16500, 7500], "range": 4000}"#;
        let exit = r#"{"do": "exit", "at": [16860, 1188], "map": "SUNQUA_VALE"}"#;
        let told = through_kinya_province(&format!(
            r#"{{"do": "run", "points": [[16860, 1188]]}}, {exit}, {fight}"#
        ));
        assert!(told.contains("Run 1: 3 foes killed, 0 left"), "{told}");
        // Whoever does not get there has left them alive
        let told = through_kinya_province(&format!(r#"{exit}, {fight}"#));
        assert!(told.contains("Run 1: 0 foes killed, 1 left"), "{told}");
    }

    #[test]
    fn a_farm_can_only_go_where_an_exit_leads() {
        let told = through_kinya_province(
            r#"{"do": "exit", "at": [16860, 1188], "map": "WAJJUN_BAZAAR"}"#,
        );
        assert_eq!(told, "no exit of Kinya Province leads to Wajjun Bazaar");
    }

    /// What `mcp simulate` prints about this bot, or why it cannot be played.
    fn played_by(bot: &str, map: &str, more: &[&str]) -> String {
        let file = file_with(bot);
        let order = [map, "--bot", file.to_str().unwrap()];
        let order = order.iter().chain(more).map(|it| (*it).to_owned());
        let options = Options::read(order).unwrap();
        let told = run(&home(), &options);
        std::fs::remove_file(&file).unwrap();
        told.unwrap_or_else(|error| error.to_string())
    }

    /// Each has a name of its own, because tests run at the same time.
    fn file_with(text: &str) -> PathBuf {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = (std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let file = std::env::temp_dir().join(format!("farm-{}-{}.json", number.0, number.1));
        std::fs::write(&file, text).unwrap();
        file
    }

    /// The party that `bots/farms/mantids.json` asks for. The weapon has energy +5 and makes enchantments 20% longer, and the shield has
    /// armor +10 against piercing damage and health +30.
    const PARTY: &str = r#"{"members": [
        {"hero": null, "profession": "ranger", "secondary": "assassin", "skills": [456, 826, 1031, 453, 1028, 952, 450, 464],
         "ranks": {"Expertise": 14, "Shadow Arts": 12, "Beast Mastery": 8}, "health": 445, "energy": 36,
         "energy_without_weapon": 36, "bow": null, "worn": [
            {"model": 2071, "kind": 36, "sets": 1, "damage": [14, 27], "needs": 12, "upgrades": ["5_ENERGY", "MOD_OF_ENCHANTING"],
             "mods": "0C2598270001B8247B010824F6023025DE0168245C010824B80232250500D82291010824230330251400B8220E1BA8A7000000C0"},
            {"model": 21293, "kind": 24, "sets": 1, "shield": 16, "needs": 9, "upgrades": ["30_HEALTH", "INSCRIPTION_THROUGH_THICK_AND_THIN"],
             "mods": "0911982761010824C3023025001E4823C80108240810B8A7900332A50A0118A1000000C0"}]},
        {"hero": 11, "profession": "paragon", "secondary": "ritualist", "skills": [1731, 1596, 1595, 1572, 1574, 1597, 1591, 1580],
         "ranks": {"Command": 12, "Leadership": 8, "Restoration Magic": 10}, "health": 505, "energy": 30,
         "energy_without_weapon": null, "bow": null, "worn": []}]}"#;

    /// What `mcp simulate Mantids` prints about so many runs with this party.
    fn played(party: &str, runs: u32) -> String {
        let file = file_with(party);
        let runs = runs.to_string();
        let order = [
            "Mantids",
            "--runs",
            &runs,
            "--party",
            file.to_str().unwrap(),
        ];
        let options = Options::read(order.map(str::to_owned).into_iter()).unwrap();
        let told = run(&home(), &options);
        std::fs::remove_file(&file).unwrap();
        told.unwrap()
    }

    /// Whoever takes Shadow Form off the bar in the build editor wants to see what happens then.
    #[test]
    fn a_farm_ends_with_the_death_of_the_player() {
        let told = played(&PARTY.replace("456, 826,", "456, 0,"), 1);
        assert!(told.contains("the player died"), "{told}");
        assert!(told.contains(" 0 foes killed, 20 left"), "{told}");
        assert!(told.contains(" 1 of the party died"), "{told}");
    }

    /// In seven of ten recorded runs at least 18 of the 20 mantids were killed, and in four of them all.
    #[test]
    fn a_farm_kills_the_foes_that_it_pulls() {
        let told = played(PARTY, 10);
        let runs = told.lines().filter(|it| it.starts_with("Run "));
        let runs = runs.map(|run| {
            let mut numbers = run.split(' ').filter_map(|it| it.parse::<u32>().ok());
            // Nobody else of the whole map counts
            let (killed, left) = (numbers.next().unwrap(), numbers.next().unwrap());
            assert_eq!(killed + left, 20, "{told}");
            killed
        });
        let runs: Vec<_> = runs.collect();
        assert!(runs.iter().filter(|it| **it >= 18).count() >= 7, "{told}");
        assert!(runs.iter().filter(|it| **it == 20).count() >= 4, "{told}");
        // No skill of the player or the hero is without an effect
        assert!(!told.contains("Not simulated"), "{told}");
    }
}
