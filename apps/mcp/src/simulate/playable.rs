//! Which maps and missions can be simulated, for a program that lets somebody choose one.

use std::collections::BTreeMap;
use std::path::Path;

use gw_core::MapId;
use gw_data::connections;
use gw_record::world;
use serde_json::{Value, json};

use super::{Answer, missions, modes};

/// One line of JSON for each, in the order of their names: those with a ground, a way in and foes that somebody has recorded. Nobody walks
/// into a mission, so it needs its file in `world/missions`.
pub fn maps(home: &Path) -> Answer<String> {
    let _open = world::keep_open(home)?;
    let kinds = world::kinds(home)?.into_iter();
    let names: BTreeMap<u32, String> = kinds
        .filter_map(|kind| Some((kind.model, kind.name?)))
        .collect();
    let mut all = Vec::new();
    for map in world::maps_with_foes(home)? {
        all.extend(playable(home, MapId(map), &names)?);
    }
    all.sort_by(|(one, _), (other, _)| one.cmp(other));
    let lines = all.iter().map(|(_, line)| line.to_string());
    Ok(lines.collect::<Vec<_>>().join("\n"))
}

/// Its name, and what is told of it.
fn playable(
    home: &Path,
    id: MapId,
    names: &BTreeMap<u32, String>,
) -> Answer<Option<(String, Value)>> {
    let normal = missions::of_map(home, id, false)?;
    let hard = missions::of_map(home, id, true)?;
    let has_way_in = hard.is_some() || connections::exits(id).next().is_some();
    if !has_way_in || world::ground(home, id.0)?.is_none() {
        return Ok(None);
    }
    let Some(seen) = world::map(home, id.0)? else {
        return Ok(None);
    };
    // Which foes it has in a mode, and whether they were recorded in the other one
    let of_mode = |is_hard: bool| {
        let mode = modes::to_play(&seen, is_hard);
        let groups = seen.groups.iter().filter(|it| it.hard == mode);
        let groups = groups.filter(|_| hard.as_ref().is_none_or(|it| !it.has_only_teams()));
        let foes = groups.flat_map(|it| &it.foes).map(|foe| foe.model);
        let later = hard.iter().flat_map(missions::Known::models_of_teams);
        let mut count = BTreeMap::<&str, u32>::new();
        for model in foes.chain(later) {
            let name = names.get(&model).map_or("Unknown foe", String::as_str);
            *count.entry(name).or_default() += 1;
        }
        let mut count: Vec<_> = count.into_iter().collect();
        count.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        let foes = count
            .iter()
            .map(|(name, count)| json!({ "name": name, "count": count }));
        json!({ "foes": foes.collect::<Vec<_>>(), "seen_in_other_mode": mode != is_hard })
    };
    let told = |known: &Option<missions::Known>| known.as_ref().map(|it| it.told.times());
    let name = match &hard {
        Some(mission) => mission.told.name.clone(),
        None => seen.name.clone().unwrap_or_else(|| format!("Map {}", id.0)),
    };
    let line = json!({
        "id": id.0,
        "name": name,
        "is_mission": hard.is_some(),
        "party": hard.as_ref().map(|it| it.told.party),
        "rewards": { "normal": told(&normal), "hard": told(&hard) },
        "normal": of_mode(false),
        "hard": of_mode(true),
        "only_part": seen.only_part,
    });
    Ok(Some((name, line)))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// Whoever chooses one of them in the build editor wants to see a run and no error.
    #[test]
    fn only_maps_that_can_be_loaded_are_in_the_list() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let lines = maps(&home).unwrap();
        let all: Vec<Value> = lines
            .lines()
            .map(|it| serde_json::from_str(it).unwrap())
            .collect();
        let id = |it: &Value| it["id"].as_u64().unwrap();
        let mut loader = super::super::Loader::new(&home).unwrap();
        loader.is_hard = false;
        // Saoshang Trail, only recorded in hard mode, and Imperial Sanctum, recorded in both
        for (map, is_mission, seen_in_other_mode) in [(313, false, true), (226, true, false)] {
            let listed = all.iter().find(|it| id(it) == map).unwrap();
            assert_eq!(listed["is_mission"], is_mission);
            assert_eq!(listed["normal"]["seen_in_other_mode"], seen_in_other_mode);
            let place = loader.map(MapId(map as u32), None).unwrap();
            assert_eq!(place.mission.is_some(), is_mission);
        }
        // Nobody knows a way into Monastery Overlook, nor the ground of Verdant Cascades
        for map in [212, 566] {
            assert!(!all.iter().any(|it| id(it) == map));
            assert!(loader.map(MapId(map as u32), None).is_err());
        }
        let shiro = all.iter().find(|it| id(it) == 226).unwrap();
        assert_eq!(shiro["rewards"]["normal"]["master_below"], 150);
        // https://wiki.guildwars.com/wiki/Zen_Daijun
        let zen_daijun = all.iter().find(|it| id(it) == 213).unwrap();
        assert_eq!([&shiro["party"], &zen_daijun["party"]], [8, 6]);
        assert!(shiro["hard"]["foes"].to_string().contains("Shiro Tagachi"));
    }
}
