//! The bots that come with the program, in the folder `bots`.

use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use gw_core::Position;
use gw_json::format::{ActionKind, Play};
use gw_json::{Bot, Content, File, read_file};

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

fn read_bot(name: &str) -> Result<Bot, String> {
    match read(&folder().join(name))?.content {
        Content::Bot(bot) => Ok(*bot),
        Content::Step(_) => Err(format!("{name} is a campaign step")),
    }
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
                if let Err(mistakes) = read(&path) {
                    panic!("{mistakes}");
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
        let bot = read_bot(&format!("vanquishes/{name}.json")).unwrap();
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

#[test]
fn mount_qinkai_needs_nothing_that_is_not_built_yet() {
    let file = read(&folder().join("vanquishes/mount_qinkai.json")).unwrap();
    assert_eq!(file.not_built_yet(), []);
}
