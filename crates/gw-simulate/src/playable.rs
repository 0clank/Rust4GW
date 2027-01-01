//! Which maps, missions and farms can be simulated, for a program that lets somebody choose one.

use std::collections::BTreeMap;
use std::path::Path;

use gw_core::{MapId, Position};
use gw_data::{connections, outposts};
use gw_record::world::{self, Spawn};
use serde_json::{Value, json};

use super::{Answer, farms, missions, modes};

/// One line of JSON for each, in the order of their names: those with a ground, a way in and foes that somebody has recorded. Nobody walks
/// into a mission, so it needs its file in `world/missions`. Farms have the file of their bot, and only the foes that it wants to kill.
pub fn maps(home: &Path) -> Answer<String> {
    let _open = world::keep_open(home)?;
    let kinds = world::kinds(home)?.into_iter();
    let names: BTreeMap<u32, String> = kinds
        .filter_map(|kind| Some((kind.model, kind.name?)))
        .collect();
    let mut all = Vec::new();
    for map in world::maps_with_foes(home)? {
        all.extend(playable(home, MapId(map), &names, None)?);
    }
    for farm in farms::all(home)? {
        let first = farm.way.legs.first();
        let first = first.map(|leg| playable(home, leg.map, &names, Some(&farm)));
        all.extend(first.transpose()?.flatten());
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
    farm: Option<&farms::Farm>,
) -> Answer<Option<(String, Value)>> {
    let normal = missions::of_map(home, id, false)?;
    let hard = missions::of_map(home, id, true)?;
    let has_way_in = hard.is_some() || connections::exits(id).next().is_some();
    let is_mission = normal.is_some() || hard.is_some();
    if !has_way_in || world::ground(home, id.0, is_mission)?.is_none() {
        return Ok(None);
    }
    let Some(seen) = world::map(home, id.0)? else {
        return Ok(None);
    };
    // A farm can go on to other maps, and needs all of them
    let legs = farm.map_or(&[][..], |farm| &farm.way.legs);
    let mut later = Vec::new();
    for leg in legs.iter().skip(1) {
        match (
            world::map(home, leg.map.0)?,
            world::ground(home, leg.map.0, false)?,
        ) {
            (Some(seen), Some(_)) => later.push(seen),
            _ => return Ok(None),
        }
    }
    let stays = std::iter::once(&seen).chain(&later);
    let stays: Vec<_> = stays
        .enumerate()
        .map(|(at, seen)| (seen, legs.get(at)))
        .collect();
    let is_wanted = |foe: &Spawn, leg: Option<&farms::Leg>| {
        leg.is_none_or(|leg| leg.is_for(Position::new(foe.x as f32, foe.y as f32)))
    };
    // Which foes it has in a mode, and whether they were recorded in the other one
    let of_mode = |is_hard: bool| {
        let mode = modes::to_play(&seen, is_hard);
        let foes = stays.iter().flat_map(|(seen, leg)| {
            let mode = modes::to_play(seen, is_hard);
            let groups = seen.groups.iter().filter(move |it| it.hard == mode);
            let groups = groups.filter(|_| hard.as_ref().is_none_or(|it| !it.has_only_teams()));
            let foes = groups.flat_map(|it| &it.foes);
            foes.filter(move |foe| is_wanted(foe, *leg))
        });
        let foes = foes.map(|foe| foe.model);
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
    let told = |known: &Option<missions::Known>| known.as_ref().map(|it| it.told.rewards());
    let name = match (farm, &hard) {
        (Some(farm), _) => farm.name.clone(),
        (None, Some(mission)) => mission.told.name.clone(),
        (None, None) => seen.name.clone().unwrap_or_else(|| format!("Map {}", id.0)),
    };
    let line = json!({
        "id": id.0,
        "name": name,
        "is_mission": hard.is_some(),
        "farm": farm.map(|it| json!({
            "file": it.file.to_string_lossy().replace('\\', "/"),
            "about": it.about,
            "map": seen.name,
        })),
        "party": outposts::largest_party(id),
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
        let id = |it: &Value| it["id"].as_u64().filter(|_| it["farm"].is_null());
        let mut loader = super::super::Loader::new(&home).unwrap();
        loader.is_hard = false;
        // Saoshang Trail, only recorded in hard mode, and Imperial Sanctum, recorded in both
        for (map, is_mission, seen_in_other_mode) in [(313, false, true), (226, true, false)] {
            let listed = all.iter().find(|it| id(it) == Some(map)).unwrap();
            assert_eq!(listed["is_mission"], is_mission);
            assert_eq!(listed["normal"]["seen_in_other_mode"], seen_in_other_mode);
            let place = loader.map(MapId(map as u32), None).unwrap();
            assert_eq!(place.mission.is_some(), is_mission);
        }
        // Nobody knows a way into Monastery Overlook, nor the ground of the Fissure of Woe
        for map in [212, 34] {
            assert!(!all.iter().any(|it| id(it) == Some(map)));
            assert!(loader.map(MapId(map as u32), None).is_err());
        }
        // Verdant Cascades has the same landscape as Umbral Grotto
        assert!(all.iter().any(|it| id(it) == Some(566)));
        assert!(loader.map(MapId(566), None).is_ok());
        let shiro = all.iter().find(|it| id(it) == Some(226)).unwrap();
        assert_eq!(shiro["rewards"]["normal"]["master_below"], 150);
        // https://wiki.guildwars.com/wiki/Zen_Daijun
        let zen_daijun = all.iter().find(|it| id(it) == Some(213)).unwrap();
        assert_eq!([&shiro["party"], &zen_daijun["party"]], [8, 6]);
        // Panjiang Peninsula, from Tsumei Village
        let panjiang = all.iter().find(|it| id(it) == Some(235)).unwrap();
        assert_eq!(panjiang["party"], 4);
        assert!(shiro["hard"]["foes"].to_string().contains("Shiro Tagachi"));
        // Three groups of mantids, of the many foes in Wajjun Bazaar
        let mantids = all.iter().find(|it| it["name"] == "Mantids").unwrap();
        assert_eq!(mantids["id"], 239);
        assert_eq!(mantids["farm"]["file"], "bots/farms/mantids.json");
        let foes = json!([{ "name": "Mantid Drone", "count": 11 }, { "name": "Mantid Monitor", "count": 9 }]);
        assert_eq!(mantids["hard"]["foes"], foes);
    }
}
