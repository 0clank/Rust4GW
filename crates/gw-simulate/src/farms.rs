//! The bots of farms. Each begins in an outpost, plays on one map behind it and has its own party, so that all of it is in its file.
//! The simulation has no outposts: the party begins on the map, where it comes in from there.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use gw_core::{HeroId, MapId, Position};
use gw_json::format::{ActionKind, Play};
use gw_json::{File, read_file};
use gw_sim::Character;

use super::Answer;

const FOLDER: &str = "bots/farms";

/// What the simulation has to know of a bot that leaves its outpost by itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    pub from: MapId,
    pub to: MapId,
    /// Where it pulls foes or fights them, and from how far around.
    aims: Vec<(Position, f32)>,
}

impl Way {
    /// `None` for all bots that begin wherever they are, and for those in Python: they are not played in a simulation.
    pub fn of(file: &File) -> Option<Self> {
        let bot = file.bot(None).ok()?;
        let Play::Actions(actions) = &bot.play else {
            return None;
        };
        let mut ways = actions.iter().filter_map(|action| match action.kind {
            ActionKind::LeaveOutpost { map, .. } => Some(map),
            _ => None,
        });
        let aims = actions.iter().filter_map(|action| match action.kind {
            ActionKind::Pull { at, range } => Some((at, range)),
            ActionKind::Clear { at } => Some((at, action.fight.range)),
            _ => None,
        });
        Some(Self {
            from: bot.start?,
            to: ways.next()?,
            aims: aims.collect(),
        })
    }

    /// Whether the bot wants to kill the foe that stands here at the beginning. It leaves all others alone. One that never says whom it
    /// is after wants all of them.
    pub fn is_for(&self, at: Position) -> bool {
        let mut aims = self.aims.iter();
        self.aims.is_empty() || aims.any(|(place, range)| place.distance_to(at) <= *range)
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
        assert_eq!((farm.way.from, farm.way.to), (MapId(216), MapId(239)));
        let mut loader = Loader::new(&home).unwrap();
        loader.comes_from = Some(farm.way.from);
        let place = loader.map(farm.way.to, None).unwrap();
        let mut exits = connections::exits(farm.way.to);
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
        let wants = |way: &Way| [0.0, 900.0, 5_000.0, 6_100.0].map(|x| way.is_for(place(x)));
        let way = way_of(
            r#"{"do": "pull", "at": [0, 0], "range": 1000}, {"do": "clear", "at": [5000, 0], "range": 1200}"#,
        );
        assert_eq!(wants(&way), [true, true, true, true]);
        let way = way_of(r#"{"do": "clear", "at": [5000, 0], "range": 1000}"#);
        assert_eq!(wants(&way), [false, false, true, false]);
        let way = way_of(r#"{"do": "run_past", "points": [[0, 0]]}"#);
        assert_eq!(wants(&way), [true; 4]);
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
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = (std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let file = std::env::temp_dir().join(format!("mantids-{}-{}.json", number.0, number.1));
        std::fs::write(&file, party).unwrap();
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
