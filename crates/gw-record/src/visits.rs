//! Each visit of a map as it was: where the player went, and where each foe was first seen. In files of their own, because the
//! database has everything only once. Whoever deletes one gets it again from the recordings that are still there.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::ground::{find, write_file};
use crate::world::{Point, Spawn};

/// In the folder of the program.
pub const VISITS_FOLDER: &str = "logs/visits";
const FORMAT: &str = "Rust4GW visits";

/// All visits of a map.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Visits {
    format: String,
    version: u32,
    id: u32,
    name: Option<String>,
    pub visits: Vec<VisitLog>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct VisitLog {
    /// The same as in the table `visit` of the database.
    pub recording: String,
    pub hard: bool,
    /// Of the player.
    pub way: Vec<Point>,
    pub foes: Vec<FoeLog>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct FoeLog {
    #[serde(flatten)]
    pub first: Spawn,
    /// Where it went until it began to fight or was hurt.
    pub way: Vec<Point>,
}

/// Those of a map. None if there is no file yet.
pub(crate) fn read(folder: &Path, id: u32, name: Option<&str>) -> Result<Visits, String> {
    let Some(path) = find(folder, id) else {
        return Ok(Visits {
            format: FORMAT.into(),
            version: 1,
            id,
            name: name.map(str::to_owned),
            visits: Vec::new(),
        });
    };
    let failed = |error: String| {
        let path = path.display();
        format!("{path}: {error}. Delete it to get it again from the recordings")
    };
    let text = fs::read(&path).map_err(|error| failed(error.to_string()))?;
    let visits: Visits =
        serde_json::from_slice(&text).map_err(|error| failed(error.to_string()))?;
    match (visits.format.as_str(), visits.version) {
        (FORMAT, 1) => Ok(visits),
        _ => Err(failed("these are no visits of this version".into())),
    }
}

pub(crate) fn write(folder: &Path, visits: &Visits) -> std::io::Result<()> {
    write_file(folder, visits.id, visits.name.as_deref(), visits)
}
