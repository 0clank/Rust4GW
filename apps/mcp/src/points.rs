//! Where our bots walk, from the file that the website draws their routes with.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use gw_core::Position;
use serde::Deserialize;

#[derive(Deserialize)]
struct Routes {
    routes: Vec<Route>,
}

#[derive(Deserialize)]
pub struct Route {
    pub id: String,
    /// The bot, in the folder `bots`.
    pub file: String,
    pub legs: Vec<Leg>,
}

/// All that happens on one map before the next one.
#[derive(Deserialize)]
pub struct Leg {
    pub map: u32,
    pub town: bool,
    steps: Vec<Step>,
}

#[derive(Deserialize)]
struct Step {
    parts: Vec<Part>,
}

#[derive(Deserialize)]
pub struct Part {
    #[serde(rename = "do")]
    pub doing: Doing,
    pub points: Vec<(f32, f32)>,
}

/// The same words as in `RouteDoing` of the website.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Doing {
    Walk,
    Fight,
    Pull,
    Among,
    Talk,
    Use,
    Exit,
    Stay,
}

impl Leg {
    pub fn parts(&self) -> impl Iterator<Item = &Part> {
        self.steps.iter().flat_map(|step| &step.parts)
    }

    /// Where the player goes, one place after the other. Where the heroes stay is not one of them.
    pub fn places(&self) -> impl Iterator<Item = Position> {
        let own = self.parts().filter(|part| part.doing != Doing::Stay);
        let points = own.flat_map(|part| &part.points);
        points.map(|&(x, y)| Position::new(x, y))
    }
}

type Points = BTreeMap<u32, Vec<(f32, f32)>>;

pub fn read_routes(path: &Path) -> Result<Vec<Route>, String> {
    let failed = |error: String| format!("{}: {error}", path.display());
    let text = fs::read_to_string(path).map_err(|error| failed(error.to_string()))?;
    let read: Result<Routes, _> = serde_json::from_str(&text);
    Ok(read.map_err(|error| failed(error.to_string()))?.routes)
}

/// The points of all routes, each once, by the number of the map.
pub fn of_routes(path: &Path) -> Result<Points, String> {
    let mut found = Points::new();
    let legs = read_routes(path)?.into_iter().flat_map(|route| route.legs);
    for Leg { map, steps, .. } in legs {
        let points = steps.into_iter().flat_map(|step| step.parts);
        let points = points.flat_map(|part| part.points);
        found.entry(map).or_default().extend(points);
    }
    for points in found.values_mut() {
        points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        points.dedup();
    }
    found.retain(|_, points| !points.is_empty());
    Ok(found)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn the_routes_of_the_website_can_be_read() {
        let file = "../../tools/website/src/community/bots.json";
        let points = of_routes(&Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).unwrap();
        // Shards of Orr, level 3, which nobody has recorded
        assert!(points[&583].len() > 30);
    }
}
