//! Where our bots walk, from the file that the website draws their routes with.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;

#[derive(Deserialize)]
struct Routes {
    routes: Vec<Route>,
}

#[derive(Deserialize)]
struct Route {
    legs: Vec<Leg>,
}

#[derive(Deserialize)]
struct Leg {
    map: u32,
    steps: Vec<Step>,
}

#[derive(Deserialize)]
struct Step {
    parts: Vec<Part>,
}

#[derive(Deserialize)]
struct Part {
    points: Vec<(f32, f32)>,
}

type Points = BTreeMap<u32, Vec<(f32, f32)>>;

/// The points of all routes, each once, by the number of the map.
pub fn of_routes(path: &Path) -> Result<Points, String> {
    let failed = |error: String| format!("{}: {error}", path.display());
    let text = fs::read_to_string(path).map_err(|error| failed(error.to_string()))?;
    let Routes { routes } =
        serde_json::from_str(&text).map_err(|error| failed(error.to_string()))?;
    let mut found = Points::new();
    for Leg { map, steps } in routes.into_iter().flat_map(|route| route.legs) {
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
