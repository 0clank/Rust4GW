//! The bots that come with the program, in the folder `bots`.

use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use gw_api::quests::quest_of;
use gw_core::{Answer, DialogId, Faction, Position};
use gw_json::format::{ActionKind, Farmed, Mode, Origin, Play, StepPlay, Story, StoryCampaign};
use gw_json::{Content, File, StepFile, read_file};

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

/// 0 for a text, which none of these bots has.
fn number(answer: &Answer) -> u32 {
    match answer {
        Answer::Id(id) => id.0,
        Answer::Text(_) => 0,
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
                let file = read(&path).unwrap_or_else(|mistakes| panic!("{mistakes}"));
                // Scripts are played by another program, and some missions are only in the list
                let has_actions = match &file.content {
                    Content::Bot(bot) => matches!(bot.play, Play::Actions(_)),
                    Content::Step(_) => true,
                };
                if has_actions {
                    assert_eq!(file.not_built_yet(), [], "{}", path.display());
                }
                // So that it has a place in the lists of the window and the website
                if let Content::Bot(bot) = &file.content {
                    let is_farm = ["Farms", "Titles"].contains(&bot.category.as_str());
                    assert_eq!(!bot.gives.is_empty(), is_farm, "{}", path.display());
                    let is_for_titles = bot.gives.first() == Some(&Farmed::Titles);
                    assert_eq!(
                        is_for_titles,
                        bot.category == "Titles",
                        "{}",
                        path.display()
                    );
                }
            }
        }
    }
    assert!(bots >= 7, "only {bots} bots were found");
}

/// The numbers are those of https://wiki.guildwars.com/wiki/Category:Zaishen_Mission_quests, which has each mission of the story
/// once: 69.
#[test]
fn every_mission_of_the_story_is_listed_once() {
    let mut places = Vec::new();
    for campaign in ["prophecies", "factions", "nightfall", "eye_of_the_north"] {
        for entry in std::fs::read_dir(folder().join("missions").join(campaign)).unwrap() {
            let path = entry.unwrap().path();
            let Content::Bot(bot) = read(&path).unwrap().content else {
                panic!("{} is a campaign step", path.display());
            };
            assert_eq!(bot.category, "Missions", "{}", path.display());
            places.push(bot.story.expect("it has a place in the story"));
        }
    }
    places.sort();
    let all = [
        (StoryCampaign::Prophecies, 25),
        (StoryCampaign::Factions, 13),
        (StoryCampaign::Nightfall, 20),
        (StoryCampaign::EyeOfTheNorth, 11),
    ];
    let all = all
        .into_iter()
        .flat_map(|(campaign, count)| (1..=count).map(move |place| Story { campaign, place }));
    assert_eq!(places, all.collect::<Vec<_>>());
}

/// Each mission is written once, and nothing is left to the user that a bot can play.
#[test]
fn the_campaigns_play_all_missions_that_have_a_bot() {
    let (mut by_bot, mut by_hand) = (Vec::new(), Vec::new());
    for entry in std::fs::read_dir(folder().join("campaign")).unwrap() {
        let path = entry.unwrap().path();
        let Some((campaign, file)) = StepFile::parse(&path) else {
            continue;
        };
        let Content::Step(step) = read(&path).unwrap().content else {
            panic!("{} is a bot", path.display());
        };
        match step.play {
            StepPlay::Written(_)
            | StepPlay::Ways(_)
            | StepPlay::FirstPart(_)
            | StepPlay::AsSecondClass(_)
            | StepPlay::Points { .. }
            | StepPlay::OfCampaign { .. } => {}
            // Guests play a mission from an outpost of their own
            StepPlay::Bot { .. } if step.only_for == Some(Origin::Guest) => {}
            StepPlay::Bot { bot, .. } => by_bot.push((campaign, file.side, bot)),
            StepPlay::ByHand(names) => by_hand.extend(names),
        }
    }
    for (campaign, missions) in [
        ("Prophecies", "prophecies"),
        ("Factions", "factions"),
        ("Nightfall", "nightfall"),
        ("EotN", "eye_of_the_north"),
    ] {
        for entry in std::fs::read_dir(folder().join("missions").join(missions)).unwrap() {
            let path = entry.unwrap().path();
            let Content::Bot(bot) = read(&path).unwrap().content else {
                panic!("{} is a campaign step", path.display());
            };
            if bot.play == Play::Planned {
                continue;
            }
            let file = path.file_name().unwrap();
            let file = Path::new("../missions").join(missions).join(file);
            // A road may leave out the mission of the other side
            let times = [Faction::Kurzick, Faction::Luxon].map(|side| {
                let played = by_bot
                    .iter()
                    .filter(|(of, _, bot)| of == campaign && *bot == file);
                let is_for = |only: Option<_>| only.is_none_or(|only| Faction::from(only) == side);
                played.filter(|(_, only, _)| is_for(*only)).count()
            });
            assert_eq!(times.iter().max(), Some(&1), "{campaign}: {}", bot.name);
            assert!(!by_hand.contains(&bot.name), "{} is by hand", bot.name);
        }
    }
}

/// Each profession of Cantha can be the second one: its headmaster has quests, and there is an answer for it.
#[test]
fn a_character_of_factions_can_choose_any_second_profession() {
    let steps = std::fs::read_dir(folder().join("campaign")).unwrap();
    let mut steps: Vec<_> = steps
        .filter_map(|entry| StepFile::parse(&entry.unwrap().path()))
        .filter(|(campaign, _)| campaign == "Factions")
        .map(|(_, step)| {
            let Content::Step(content) = read(&step.path).unwrap().content else {
                panic!("{} is a bot", step.path.display());
            };
            (step, content.play)
        })
        .collect();
    steps.sort_by_key(|(step, _)| step.index);
    let plays = steps.iter().map(|(_, play)| play);
    let first = plays.clone().find_map(|play| match play {
        StepPlay::AsSecondClass(index) => Some(*index),
        _ => None,
    });
    let of_headmasters = steps
        .iter()
        .filter(|(step, _)| Some(step.index) == first && step.profession.is_some());
    let answers = plays.clone().find_map(|play| {
        let StepPlay::Written(written) = play else {
            return None;
        };
        written
            .actions
            .iter()
            .find_map(|action| match &action.kind {
                ActionKind::SecondProfession { answers, .. } => Some(answers),
                _ => None,
            })
    });
    // https://wiki.guildwars.com/wiki/Choose_Your_Secondary_Profession_(Factions_quest)
    assert_eq!((of_headmasters.count(), answers.unwrap().len()), (8, 8));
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
        let file = read(&folder().join(format!("titles/{name}.json"))).unwrap();
        assert_eq!(file.not_built_yet(), []);
        let Content::Bot(bot) = file.content else {
            panic!("{name} is a campaign step");
        };
        // Each of them farms a title
        assert_eq!(bot.category, "Titles", "{name}");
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
            4,
        ),
        (
            "missions/sunspear_armor",
            Mode::User,
            None,
            33,
            (22595, -484),
            (-19880, 4086),
            0x87,
            4,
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
                    dialogs.extend(given.iter().map(number));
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

/// Counted in the AutoIt files, not taken from the converter.
#[test]
fn the_dungeons_have_the_way_of_the_original() {
    struct Way {
        file: &'static str,
        /// Points with foes, and how many of them have another range or flag the heroes.
        points: usize,
        special: usize,
        last: (i16, i16),
        uses: usize,
        /// `loot` without a model, and with one.
        loots: (usize, usize),
        maps: &'static [u32],
        dialogs: &'static [u32],
    }
    let ways = [
        Way {
            file: "titles/deldrimor",
            points: 17,
            special: 5,
            last: (-13843, -17345),
            // Twice each: two doors and the chest
            uses: 6,
            loots: (4, 0),
            // GWA2_ID_Maps.au3: Boreal Station, Umbral Grotto, Snowmen Lair
            maps: &[675, 639, 701],
            dialogs: &[0x838207, 0x838201, 0x84, 0x84],
        },
        Way {
            file: "missions/tunnels_of_the_forsaken",
            // 4 on the way, 8, 31 and 19 on the floors
            points: 62,
            special: 5,
            last: (-16021, -8601),
            uses: 4,
            loots: (5, 5),
            maps: &[102, 880, 881, 882],
            dialogs: &[0x85B501, 0x85B507],
        },
        Way {
            file: "missions/tunnels_of_the_forsaken_custom",
            points: 59,
            special: 1,
            last: (-16021, -8601),
            uses: 4,
            loots: (3, 4),
            maps: &[102, 880, 881, 882],
            dialogs: &[0x85B501, 0x85B507],
        },
        Way {
            file: "missions/voltaic",
            points: 23,
            special: 0,
            last: (-17500, -14250),
            uses: 3,
            loots: (3, 0),
            // Verdant Cascades, and two parts of Slavers' Exile
            maps: &[566, 577, 577],
            dialogs: &[0x84],
        },
    ];
    for way in ways {
        let name = way.file;
        let file = read(&folder().join(format!("{name}.json"))).unwrap();
        let Content::Bot(bot) = file.content else {
            panic!("{name} is a campaign step");
        };
        let usual = bot.fight;
        let Play::Actions(actions) = bot.play else {
            panic!("{name} has a script");
        };
        let count = |which: &dyn Fn(&ActionKind) -> bool| {
            actions.iter().filter(|action| which(&action.kind)).count()
        };
        let foes: Vec<_> = actions
            .iter()
            .filter_map(|action| match action.kind {
                ActionKind::Clear { at } => Some((at, action.fight)),
                _ => None,
            })
            .collect();
        assert_eq!(foes.len(), way.points, "{name}");
        let special = foes.iter().filter(|(_, fight)| *fight != usual).count();
        assert_eq!(special, way.special, "{name}");
        let last = Position::new(way.last.0.into(), way.last.1.into());
        assert_eq!(foes.last().unwrap().0, last, "{name}");
        let uses = count(&|kind| matches!(kind, ActionKind::Use { .. }));
        assert_eq!(uses, way.uses, "{name}");
        let loots = (
            count(&|kind| matches!(kind, ActionKind::LootAll { .. })),
            count(&|kind| matches!(kind, ActionKind::Loot { .. })),
        );
        assert_eq!(loots, way.loots, "{name}");
        let maps = actions.iter().filter_map(|action| action.kind.leads_to());
        let maps: Vec<_> = maps.map(|map| map.0).collect();
        assert_eq!(maps, way.maps, "{name}");
        let dialogs = actions.iter().filter_map(|action| match &action.kind {
            ActionKind::Talk { dialogs, .. } => Some(dialogs),
            _ => None,
        });
        let dialogs: Vec<_> = dialogs.flatten().map(number).collect();
        assert_eq!(dialogs, way.dialogs, "{name}");
        // The quest that is abandoned is the one that is taken
        for action in &actions {
            if let ActionKind::Abandon { quest } = action.kind {
                assert_eq!(quest_of(DialogId(dialogs[0])).unwrap().0, quest, "{name}");
            }
        }
    }
}

/// The constants at the top of each AutoIt file: ten pieces 200 times, and the gold.
#[test]
fn the_buyers_spend_no_more_than_the_original_takes_along() {
    // GWA2_ID_Items.au3
    let (bone, iron, dust, feather, granite) = (921, 948, 929, 933, 955);
    let buyers: [(&str, &[u32], u32); 6] = [
        ("buy_bones", &[bone], 40_000),
        ("buy_dust", &[dust], 80_000),
        ("buy_feathers", &[feather], 160_000),
        ("buy_granite", &[granite], 80_000),
        ("buy_iron", &[iron], 80_000),
        ("buy_all", &[iron, bone, dust], 120_000),
    ];
    for (name, materials, most) in buyers {
        let file = read(&folder().join(format!("utilities/{name}.json"))).unwrap();
        let Content::Bot(bot) = file.content else {
            panic!("{name} is a campaign step");
        };
        let Play::Actions(actions) = bot.play else {
            panic!("{name} has a script");
        };
        let mut bought = Vec::new();
        let mut spent = 0;
        for action in &actions {
            let ActionKind::Buy {
                material,
                amount,
                gold,
            } = action.kind
            else {
                panic!("{name} does something else too");
            };
            assert_eq!(amount, 2_000, "{name}");
            bought.push(material.0);
            spent += gold;
        }
        assert_eq!((&*bought, spent), (materials, most), "{name}");
        // Nothing may sell them again
        assert_eq!(bot.free_slots, 0, "{name}");
    }
}
