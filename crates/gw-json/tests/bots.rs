//! The bots that come with the program, in the folder `bots`.

use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use gw_core::Position;
use gw_json::format::{ActionKind, Mode, Play};
use gw_json::{Content, File, read_file};

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bots")
}

fn read(path: &Path) -> Result<File, String> {
    // 1 June 1970: no festival
    let june = UNIX_EPOCH + Duration::from_secs(151 * 24 * 60 * 60);
    read_file(path, june).map_err(|mistakes| {
        let mistakes: Vec<_> = mistakes.iter().map(ToString::to_string).collect();
        mistakes.join("\n")
    })
}

#[test]
fn every_bot_is_without_mistakes() {
    let mut left = vec![folder()];
    let mut bots = 0;
    while let Some(folder) = left.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                left.push(path);
            } else if path.extension().is_some_and(|end| end == "json") {
                bots += 1;
                let file = read(&path).unwrap_or_else(|mistakes| panic!("{mistakes}"));
                // Scripts are played by another program
                let has_script = matches!(&file.content, Content::Bot(bot) if matches!(bot.play, Play::Script(_)));
                if !has_script {
                    assert_eq!(file.not_built_yet(), [], "{}", path.display());
                }
            }
        }
    }
    assert!(bots >= 7, "only {bots} bots were found");
}

/// Counted in the tables `$foes` of the AutoIt files, not taken from the converter.
#[test]
fn the_vanquishes_have_the_routes_of_the_original() {
    // File, points, first, last, points with another range than 1500, blessings
    let routes = [
        ("mount_qinkai", 45, (-11400, -9000), (13000, -6000), 18, 1),
        ("silent_surf", 68, (12800, 20200), (3300, -3150), 1, 1),
        ("drazach_thicket", 80, (-6506, -16099), (2772, -9397), 0, 1),
        ("ferndale", 117, (-11733, 16729), (5427, 10834), 49, 1),
        ("magus_stones", 83, (16722, 11774), (-8689, 11227), 0, 7),
        ("varajar_fells", 49, (-5278, -5771), (7857, 10409), 5, 10),
        ("dalada_uplands", 93, (-12373, 12899), (-5561, -5483), 0, 7),
    ];
    for (name, count, first, last, other_ranges, blessings) in routes {
        let file = read(&folder().join(format!("vanquishes/{name}.json"))).unwrap();
        assert_eq!(file.not_built_yet(), []);
        let Content::Bot(bot) = file.content else {
            panic!("{name} is a campaign step");
        };
        let Play::Actions(actions) = bot.play else {
            panic!("{name} has a script");
        };
        let foes: Vec<_> = actions
            .iter()
            .filter_map(|action| match action.kind {
                ActionKind::Clear { at } => Some((at, action.fight)),
                _ => None,
            })
            .collect();
        assert_eq!(foes.len(), count, "{name}");
        let point = |(x, y): (i16, i16)| Position::new(x.into(), y.into());
        assert_eq!(foes[0].0, point(first), "{name}");
        assert_eq!(foes[count - 1].0, point(last), "{name}");
        // The original chases in every vanquish
        assert!(foes.iter().all(|(_, fight)| fight.chase), "{name}");
        let others = foes.iter().filter(|(_, fight)| fight.range != 1500.0);
        assert_eq!(others.count(), other_ranges, "{name}");

        let is_blessing = |kind: &ActionKind| {
            matches!(kind, ActionKind::Blessing { .. } | ActionKind::Talk { .. })
        };
        let taken = actions.iter().filter(|action| is_blessing(&action.kind));
        assert_eq!(taken.count(), blessings, "{name}");
        let end = actions.last().map(|action| &action.kind);
        assert_eq!(end, Some(&ActionKind::CheckVanquished), "{name}");
    }
}

/// Counted in the AutoIt files, not taken from the converter.
#[test]
fn the_other_routes_are_those_of_the_original() {
    // File, mode, party size, points with foes, first, last, dialog, place of the first point with foes
    let routes = [
        // 3 on their own, and 15 in the table
        (
            "titles/lightbringer",
            Mode::Hard,
            None,
            18,
            (-13760, -13924),
            (12956, 2637),
            0x85,
            5,
        ),
        // 2 rounds of 9
        (
            "missions/nexus_challenge",
            Mode::Normal,
            Some(4),
            18,
            (-2675, 3301),
            (-3809, 880),
            0x88,
            5,
        ),
        (
            "missions/sunspear_armor",
            Mode::User,
            None,
            33,
            (22595, -484),
            (-19880, 4086),
            0x87,
            5,
        ),
    ];
    for (name, mode, size, count, first, last, dialog, start) in routes {
        let file = read(&folder().join(format!("{name}.json"))).unwrap();
        let Content::Bot(bot) = file.content else {
            panic!("{name} is a campaign step");
        };
        assert_eq!((bot.mode, bot.party.size), (mode, size), "{name}");
        let Play::Actions(actions) = bot.play else {
            panic!("{name} has a script");
        };
        let mut dialogs = Vec::new();
        let mut foes = Vec::new();
        for (index, action) in actions.iter().enumerate() {
            match &action.kind {
                ActionKind::Clear { at } => foes.push((index, *at, action.fight)),
                ActionKind::Talk { dialogs: given, .. } => {
                    dialogs.extend(given.iter().map(|dialog| dialog.0));
                }
                _ => {}
            }
        }
        let point = |(x, y): (i16, i16)| Position::new(x.into(), y.into());
        assert_eq!(foes.len(), count, "{name}");
        assert_eq!((foes[0].0, foes[0].1), (start, point(first)), "{name}");
        // Nothing comes after the last one
        let end = (actions.len() - 1, point(last));
        assert_eq!((foes[count - 1].0, foes[count - 1].1), end, "{name}");
        // MoveAggroAndKillInRange lets foes go that run away
        let is_usual = |fight: &gw_json::format::Fight| fight.range == 1500.0 && !fight.chase;
        assert!(foes.iter().all(|(_, _, fight)| is_usual(fight)), "{name}");
        assert_eq!(dialogs, [dialog], "{name}");
    }
}
