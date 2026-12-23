//! Where the player went on each map, in files of their own: only for looking at a run, so it is not in the database. Whoever
//! deletes one gets it again from the recordings that are still there.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::ground::{find, write_file};

/// In the folder of the program.
pub const WALKS_FOLDER: &str = "logs/walks";
const FORMAT: &str = "Rust4GW walks";

/// All stays on a map.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Walks {
    format: String,
    version: u32,
    id: u32,
    name: Option<String>,
    pub visits: Vec<Walk>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Walk {
    /// The same as in the table `visit` of the database.
    pub recording: String,
    pub hard: bool,
    pub way: Vec<(i32, i32)>,
}

/// Those of a map. None if there is no file yet.
pub(crate) fn read(folder: &Path, id: u32, name: Option<&str>) -> Result<Walks, String> {
    let Some(path) = find(folder, id) else {
        return Ok(Walks {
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
    let walks: Walks = serde_json::from_slice(&text).map_err(|error| failed(error.to_string()))?;
    match (walks.format.as_str(), walks.version) {
        (FORMAT, 1) => Ok(walks),
        _ => Err(failed("these are no walks of this version".into())),
    }
}

pub(crate) fn write(folder: &Path, walks: &Walks) -> std::io::Result<()> {
    write_file(folder, walks.id, walks.name.as_deref(), walks)
}
