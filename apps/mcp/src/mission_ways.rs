//! Whether the bots of missions can get to all their places, on the ground from the files of the game. Most missions cannot be
//! simulated, because nobody has recorded their foes. This is what can be tested of them without the game.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use gw_core::{MapId, Position};
use gw_engine::GoOptions;
use gw_engine::pathing::WalkMap;
use gw_json::format::Play;
use gw_json::{Action, ActionKind, Content, read_file};
use gw_record::world;

/// Missions that are played on the ground of an area nearby: under the ID of these, the files have only that of the outpost.
/// Found by the places in the bots, which are all on it.
const PLAYED_IN: [(&str, u32); 7] = [
    // Garden of Seborhin
    ("tihark_orchard", 394),
    // Wilderness of Bahdza
    ("dzagonur_bastion", 404),
    // Dejarin Estate
    ("kodonur_crossroads", 379),
    // Gandara, the Moon Fortress
    ("consulate_docks", 382),
    // The Sulfurous Wastes
    ("gate_of_desolation", 444),
    // Fahranur, the First City
    ("jokanur_diggings", 481),
    // Lahtenda Bog
    ("blacktide_den", 484),
];

/// Only the ground of their outposts is known, and none of another map fits.
const GROUND_UNKNOWN: [&str; 4] = [
    "gate_of_madness",
    "gate_of_pain",
    "grand_court_of_sebelkeh",
    "ruins_of_morah",
];

/// Where the game puts the party without a way on foot: the first place after it.
const BROUGHT_TO: [(&str, Position); 1] = [
    // https://wiki.guildwars.com/wiki/Aurora_Glade: to the Henge of Denravi, once all crystals are attuned
    ("aurora_glade", Position::new(6_785.0, -12_243.0)),
];

fn home() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The actions of each bot from the beginning of the mission to its end, and the map of the mission.
fn missions() -> BTreeMap<String, (MapId, Vec<Action>)> {
    let mut found = BTreeMap::new();
    for campaign in ["prophecies", "factions", "nightfall"] {
        let folder = home().join("bots/missions").join(campaign);
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let Content::Bot(bot) = read_file(&path, UNIX_EPOCH).unwrap().content else {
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
    match &action.kind {
        ActionKind::Route { points, .. } | ActionKind::Run { points, .. } => points.clone(),
        ActionKind::Talk { at, .. } => at.iter().copied().collect(),
        ActionKind::Loot { item, .. } => item.at.iter().copied().collect(),
        ActionKind::Use { at, .. }
        | ActionKind::Hold { at, .. }
        | ActionKind::Flag { at, .. }
        | ActionKind::Follow { until: at, .. } => vec![*at],
        ActionKind::Mission { goals, .. } => {
            let places = goals
                .iter()
                .flat_map(|goal| goal.way.iter().chain(&goal.reach));
            places.copied().collect()
        }
        _ => Vec::new(),
    }
}

#[test]
fn bots_of_missions_get_to_all_their_places() {
    let close = GoOptions::default().close_enough;
    let mut wrong = Vec::new();
    let mut checked = 0;
    for (name, (map, actions)) in missions() {
        if GROUND_UNKNOWN.contains(&name.as_str()) {
            continue;
        }
        let elsewhere = PLAYED_IN.iter().find(|(mission, _)| *mission == name);
        let map = elsewhere.map_or(map.0, |(_, map)| *map);
        let ground = world::ground(&home(), map).unwrap();
        let ground = ground.unwrap_or_else(|| panic!("{name}: the ground of {map} is missing"));
        let ground = WalkMap::new(&crate::simulate::walkable(&ground));
        let mut last = None;
        for at in actions.iter().flat_map(places) {
            let is_brought = BROUGHT_TO.contains(&(name.as_str(), at));
            let cell = match last {
                Some(last) if !is_brought => {
                    let search = ground.search_from(last);
                    ground.nearest_reached(&search, at, close)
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
