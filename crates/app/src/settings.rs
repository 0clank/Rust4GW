//! Personal settings, in `conf/window.json`. Not in git.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Which game the window looks at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameChoice {
    #[default]
    Simulated,
    Real,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub game: GameChoice,
    /// The bot started last, from the folder `bots` on.
    // BotsHub-GUI.au3: SaveLastFarmSelection, RestoreLastFarmSelection
    pub last_bot: Option<PathBuf>,
}

fn file(folder: &Path) -> PathBuf {
    folder.join("conf").join("window.json")
}

/// The settings, and what is wrong with the file if it cannot be used. A missing file is no problem.
pub fn load(folder: &Path) -> (Settings, Option<String>) {
    let file = file(folder);
    let problem = match std::fs::read_to_string(&file) {
        Ok(text) => match serde_json::from_str(&text) {
            Ok(settings) => return (settings, None),
            Err(error) => error.to_string(),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return (Settings::default(), None);
        }
        Err(error) => error.to_string(),
    };
    let problem = format!("The settings in {} are not used: {problem}", file.display());
    (Settings::default(), Some(problem))
}

pub fn save(folder: &Path, settings: &Settings) -> Result<(), String> {
    let file = file(folder);
    let write = || -> std::io::Result<()> {
        if let Some(conf) = file.parent() {
            std::fs::create_dir_all(conf)?;
        }
        std::fs::write(&file, serde_json::to_string_pretty(settings)?)
    };
    write().map_err(|error| format!("{} could not be written: {error}", file.display()))
}
