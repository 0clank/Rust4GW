//! Whether the bots of missions and the steps of the campaigns can get to all their places, on the ground from the files of the
//! game. Most of them cannot be simulated, because nobody has recorded their foes. This is what can be tested without the game.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gw_core::{MapId, Position};
use gw_data::connections::{Connection, exits};
use gw_engine::GoOptions;
use gw_engine::pathing::{Search, WalkMap};
use gw_json::format::{Play, StepPlay};
use gw_json::{Action, ActionKind, Content, read_file};
use gw_record::world;

/// Where the game puts the party without a way on foot: the first place after it.
const BROUGHT_TO: [(&str, Position); 3] = [
    // https://wiki.guildwars.com/wiki/Aurora_Glade: to the Henge of Denravi, once all crystals are attuned
    ("aurora_glade", Position::new(6_785.0, -12_243.0)),
    // https://wiki.guildwars.com/wiki/Nahpui_Quarter: portals lead away from the first island. Recorded on 2027-01-01
    ("nahpui_quarter", Position::new(-9_286.0, 3_915.0)),
    // https://wiki.guildwars.com/wiki/Sunjiang_District: a cutscene brings the party to the Constructs. Recorded on 2027-01-01 at
    // 1965, 988. The bot also walks by there on its way to the east, so it asks for a place a little nearer to the Constructs
    ("sunjiang_district", Position::new(1_500.0, 930.0)),
];

/// So many squares around a point of a goal the walker looks for the place to go to.
// NEAR in walker.rs of gw-engine
const NEAR: u32 = 6;

/// A day without a festival. On others, the names of some outposts are those of their festive maps.
fn june() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(151 * 24 * 60 * 60)
}

fn home() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The actions of each bot from the beginning of the mission to its end, and the map of the mission. Those of Eye of the North go
/// through several maps, as the steps of the campaigns do, and are checked with them.
fn missions() -> BTreeMap<String, (MapId, Vec<Action>)> {
    let mut found = BTreeMap::new();
    for campaign in ["prophecies", "factions", "nightfall"] {
        let folder = home().join("bots/missions").join(campaign);
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let Content::Bot(bot) = read_file(&path, june()).unwrap().content else {
                continue;
            };
            let Play::Actions(actions) = bot.play else {
                continue;
            };
            let mut actions = actions.into_iter();
            let map = actions.find_map(|action| match action.kind {
                ActionKind::EnterMission { map, .. } => Some(map),
                ActionKind::WaitMap { map, mission, .. } if mission => Some(map),
                _ => None,
            });
            let mut inside = Vec::new();
            for action in actions {
                let is_last = action.kind.leads_to().is_some();
                inside.push(action);
                if is_last {
                    break;
                }
            }
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            found.insert(name, (map.unwrap(), inside));
        }
    }
    found
}

/// Where the party goes in an action, one place after the other.
fn places(action: &Action) -> Vec<Position> {
    if action.marker.is_some_and(|marker| marker.is_only_place) {
        // Only the game knows it
        return Vec::new();
    }
    match &action.kind {
        ActionKind::Route { points, .. } | ActionKind::Run { points, .. } => points.clone(),
        ActionKind::Talk { at, .. } => at.iter().copied().collect(),
        ActionKind::Loot { item, .. } => item.at.iter().copied().collect(),
        ActionKind::Use { at, .. }
        | ActionKind::Hold { at, .. }
        | ActionKind::Flag { at, .. }
        | ActionKind::SecondProfession { at, .. }
        | ActionKind::Learn { at }
        | ActionKind::Follow { until: at, .. } => vec![*at],
        ActionKind::Defend(defend) => {
            let guards = defend.guards.iter().map(|it| it.at);
            std::iter::once(defend.at).chain(guards).collect()
        }
        ActionKind::Mission { goals, .. } => {
            let places = goals
                .iter()
                .flat_map(|goal| goal.way.iter().chain(&goal.reach));
            places.copied().collect()
        }
        _ => Vec::new(),
    }
}

/// The ground is without the portals on it, because they are no exits in a mission: see `WalkMap::read`.
#[test]
fn bots_of_missions_get_to_all_their_places() {
    let close = GoOptions::default().close_enough;
    let mut wrong = Vec::new();
    let mut checked = 0;
    for (name, (map, actions)) in missions() {
        let ground = world::ground(&home(), map.0, true).unwrap();
        let ground = ground.unwrap_or_else(|| panic!("{name}: the ground of {map} is missing"));
        let ground = WalkMap::new(&gw_simulate::walkable(&ground));
        let mut last = None;
        let all = actions.iter().flat_map(|action| {
            let is_goal = matches!(action.kind, ActionKind::Mission { .. });
            places(action).into_iter().map(move |at| (at, is_goal))
        });
        for (at, is_goal) in all {
            let is_brought = BROUGHT_TO.contains(&(name.as_str(), at));
            let cell = match last {
                Some(last) if !is_brought => {
                    let search = ground.search_from(last);
                    match is_goal {
                        // For these, a place nearby is not enough
                        true => {
                            let cell = ground.cell_to_go_to(&search, at, NEAR);
                            cell.filter(|&cell| search.is_reached(cell))
                        }
                        false => ground.nearest_reached(&search, at, close),
                    }
                }
                _ => ground.nearest_walkable(at, None, 1),
            };
            match cell {
                Some(cell) => last = Some(cell),
                None => wrong.push(format!("{name}: no way to {}, {}", at.x, at.y)),
            }
        }
        checked += 1;
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(checked > 30, "only {checked} missions were checked");
}

/// Exits that lead somewhere else during a quest: from a map, to a map, instead of this one.
const DURING_A_QUEST: [(MapId, MapId, MapId); 2] = [
    // Jaga Moraine to Blood Washes Blood, during the quest of that name. It becomes Bjora Marches
    (MapId(546), MapId(654), MapId(482)),
    // Marga Coast to Secure the Refuge, during Hunted!. It becomes Sunspear Sanctuary
    (MapId(371), MapId(420), MapId(387)),
];

/// A place of the original for an exit that the game does not have there. The way before it leads through the one to
/// Doomlore Shrine.
const FROM_THE_ORIGINAL: (MapId, Position) = (MapId(647), Position::new(-16_740.0, 17_124.0));

/// The files of these maps do not have the doors to the next level, or in Secure the Refuge the way out, and most of them no exit
/// at all. So only the way to the door can be checked. All other maps have their exits.
const WITHOUT_DOORS: [u32; 12] = [
    420, // Secure the Refuge
    581, // Shards of Orr, level 1
    604, // Vloxen Excavations, level 1
    607, 608, // Heart of the Shiverpeaks, levels 1 and 2
    625, // Battledepths
    655, 656, // A Gate Too Far, levels 1 and 2
    661, 662, // Finding the Bloodstone, levels 1 and 2
    670, 671, // Destruction's Depths, levels 1 and 2
];
/// Whoever is this close to a door goes through it.
// EXIT_RADIUS in pathing of gw-engine
const DOOR: f32 = 800.0;

/// So far from the place in a step the walker looks for the exit as the game has it.
// EXIT_RANGE in stay.rs of gw-engine
const EXIT_RANGE: f32 = 2_500.0;

/// What is wrong with an exit of a step: the walker takes the one of the game nearest to it.
fn wrong_exit(of_game: &[Position], from: MapId, at: Position, to: MapId) -> Option<String> {
    let far = |exit: &&Position| exit.distance_to(at);
    let near = of_game.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
    let near = near.filter(|exit| exit.distance_to(at) < EXIT_RANGE);
    let Some(near) = near else {
        return Some(format!("no exit near {}, {}", at.x, at.y));
    };
    let is_it = |exit: &&Connection| exit.at.distance_to(*near) < 200.0;
    let instead = DURING_A_QUEST.iter().find(|it| (it.0, it.1) == (from, to));
    let to = instead.map_or(to, |it| it.2);
    let mut there = exits(from).filter(|exit| exit.to == to).peekable();
    if there.peek().is_some() {
        let is_right = there.any(|exit| is_it(&exit));
        return (!is_right).then(|| format!("the exit to {to} is not at {}, {}", near.x, near.y));
    }
    let other = exits(from).find(is_it)?;
    Some(format!(
        "the exit at {}, {} leads to {}, not to {to}",
        near.x, near.y, other.to
    ))
}

/// The exits of a map and its ground.
type Here = (Vec<Position>, WalkMap);

/// What is wrong with a door that is not in the file: nobody gets to it from the last place, or it is in the file after all.
fn wrong_door((exits, ground): &Here, reached: Option<&Search>, at: Position) -> Option<String> {
    let is_known = exits.iter().any(|exit| exit.distance_to(at) < EXIT_RANGE);
    if is_known {
        return Some(format!("the exit at {}, {} is in the file", at.x, at.y));
    }
    let end = match reached {
        Some(search) => ground.nearest_reached(search, at, DOOR),
        None => ground.nearest_walkable(at, None, 3),
    };
    let what = || format!("no way to the door at {}, {}", at.x, at.y);
    end.is_none().then(what)
}

/// What a step or a bot does itself, and where it begins. A step can have several ways.
fn written(path: &Path) -> Vec<(MapId, Vec<Action>)> {
    match read_file(path, june()).unwrap().content {
        Content::Step(step) => match step.play {
            StepPlay::Written(step) => vec![(step.start, step.actions)],
            StepPlay::Ways(ways) => ways.into_iter().map(|it| (it.start, it.actions)).collect(),
            StepPlay::Bot { .. }
            | StepPlay::Points { .. }
            | StepPlay::ByHand(_)
            | StepPlay::AsSecondClass(_)
            | StepPlay::FirstPart(_)
            | StepPlay::OfCampaign { .. } => Vec::new(),
        },
        Content::Bot(bot) => match (bot.play, bot.start) {
            (Play::Actions(actions), Some(start)) => vec![(start, actions)],
            _ => Vec::new(),
        },
    }
}

#[test]
fn steps_of_the_campaigns_and_missions_in_the_north_get_to_all_their_places() {
    let close = GoOptions::default().close_enough;
    let mut grounds = HashMap::new();
    let mut ground = |map: MapId| {
        let known = grounds.entry(map).or_insert_with(|| {
            let ground = world::ground(&home(), map.0, false).unwrap()?;
            let exits = ground.exits.iter();
            let exits = exits.map(|&(x, y)| Position::new(x as f32, y as f32));
            Some(Rc::new((
                exits.collect(),
                WalkMap::new(&gw_simulate::walkable(&ground)),
            )))
        });
        known.clone()
    };
    let folders = ["bots/campaign", "bots/missions/eye_of_the_north"];
    let files = folders.map(|folder| fs::read_dir(home().join(folder)).unwrap());
    let files = files.into_iter().flatten().map(|file| file.unwrap().path());
    let mut files: Vec<_> = files.collect();
    files.sort();
    let mut wrong = Vec::new();
    let (mut checked, mut unknown) = (0, 0);
    files.retain(|path| path.extension().is_some_and(|end| end == "json"));
    let ways = files.iter().flat_map(|path| {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        written(path)
            .into_iter()
            .map(move |way| (name.clone(), way))
    });
    for (name, (start, actions)) in ways {
        let mut map = start;
        let mut here: Option<Rc<Here>> = ground(map);
        let mut reached = None;
        for (number, action) in actions.iter().enumerate() {
            let mut miss = |what: String| {
                wrong.push(format!("{name}, action {}, map {map}: {what}", number + 1));
            };
            if let (ActionKind::Exit { at, map: to, .. }, Some(here)) = (&action.kind, &here)
                && (map, *at) != FROM_THE_ORIGINAL
            {
                let wrong = if WITHOUT_DOORS.contains(&map.0) {
                    wrong_door(here, reached.as_ref(), *at)
                } else {
                    wrong_exit(&here.0, map, *at, *to)
                };
                wrong.into_iter().for_each(&mut miss);
            }
            if let Some(here) = &here {
                let ground = &here.1;
                for at in places(action) {
                    let found = match &reached {
                        Some(search) => ground.nearest_reached(search, at, close),
                        None => ground.nearest_walkable(at, None, 3),
                    };
                    match found {
                        Some(cell) if reached.is_none() => {
                            reached = Some(ground.search_from(cell));
                        }
                        Some(_) => {}
                        None => miss(format!("no way to {}, {}", at.x, at.y)),
                    }
                    checked += 1;
                }
            } else {
                unknown += places(action).len();
            }
            if let Some(next) = action.kind.leads_to() {
                map = next;
                here = ground(map);
                reached = None;
            }
        }
    }
    assert!(
        checked > 1_000,
        "{checked} places, {unknown} without ground"
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
