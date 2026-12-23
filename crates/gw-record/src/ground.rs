//! The walkable ground of each map, in a file of its own. A recording writes it if it is not there, so whoever wants it anew
//! deletes the file and goes to the map again.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::Ground;

/// In the folder of the program.
pub const GROUND_FOLDER: &str = "logs/ground";
const FORMAT: &str = "Rust4GW ground";

#[derive(Serialize, Deserialize)]
struct GroundFile {
    format: String,
    version: u32,
    id: u32,
    name: Option<String>,
    /// A mission can have the number of its outpost, but another ground.
    #[serde(default)]
    town: bool,
    #[serde(flatten)]
    ground: Ground,
}

/// The file of a map, which begins with its number.
pub(crate) fn find(folder: &Path, map: u32) -> Option<PathBuf> {
    let files = fs::read_dir(folder).ok()?;
    let mut files = files.filter_map(|file| Some(file.ok()?.path()));
    files.find(|path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let number = name.strip_suffix(".json");
        let number = number.map(|name| name.split(' ').next().unwrap_or_default());
        number == Some(map.to_string().as_str())
    })
}

/// The ground, and whether it is that of a town or an outpost.
pub(crate) fn read(path: &Path) -> Result<(Ground, bool), String> {
    let failed =
        |error: String| format!("{}: {error}. Delete it to record it again", path.display());
    let text = fs::read(path).map_err(|error| failed(error.to_string()))?;
    let file: GroundFile =
        serde_json::from_slice(&text).map_err(|error| failed(error.to_string()))?;
    match (file.format.as_str(), file.version) {
        (FORMAT, 1) => Ok((file.ground, file.town)),
        _ => Err(failed("it is no ground of this version".into())),
    }
}

pub(crate) fn write(
    folder: &Path,
    id: u32,
    name: Option<&str>,
    town: bool,
    ground: &Ground,
) -> std::io::Result<()> {
    let file = GroundFile {
        format: FORMAT.into(),
        version: 1,
        id,
        name: name.map(str::to_owned),
        town,
        ground: ground.clone(),
    };
    write_file(folder, id, name, &file)
}

/// A file about a map, which [`find`] finds again.
pub(crate) fn write_file(
    folder: &Path,
    id: u32,
    name: Option<&str>,
    content: &impl Serialize,
) -> std::io::Result<()> {
    fs::create_dir_all(folder)?;
    let is_bad = |letter: char| letter.is_control() || "\\/:*?\"<>|".contains(letter);
    let path = match find(folder, id) {
        Some(path) => path,
        None => folder.join(match name {
            Some(name) => format!("{id} {}.json", name.replace(is_bad, "")),
            None => format!("{id}.json"),
        }),
    };
    // Several clients can be on the same map, and none may read a half file
    let new = path.with_extension(format!("{}.new", std::process::id()));
    fs::write(&new, serde_json::to_vec(content)?)?;
    fs::rename(new, path)
}
