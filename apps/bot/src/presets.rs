//! Options saved under a name, one file each in `conf/presets`. They can be read, changed and passed on.
// BotsHub-GUI.au3: GuiPresetsHandler, which has them in conf/farm

use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::options::RunOptions;

const FORMAT: &str = "Rust4GW preset";
const VERSION: u32 = 1;
const LONGEST: usize = 60;

pub struct Preset {
    pub name: String,
    /// Or what is wrong with the file.
    pub options: Result<RunOptions, String>,
}

#[derive(Serialize, Deserialize)]
struct PresetFile {
    format: String,
    version: u32,
    #[serde(flatten)]
    options: RunOptions,
}

fn folder(conf: &Path) -> PathBuf {
    conf.join("presets")
}

fn path_of(conf: &Path, name: &str) -> PathBuf {
    folder(conf).join(format!("{name}.json"))
}

/// Whether Windows takes this as the name of a file, and as that of the same file every time.
pub fn check_name(name: &str) -> Result<(), String> {
    let is_bad = |letter: char| letter.is_control() || "\\/:*?\"<>|".contains(letter);
    if name.trim().is_empty() {
        return Err("Enter a name first".into());
    }
    if name.contains(is_bad) {
        return Err("A name cannot have any of these in it: \\ / : * ? \" < > |".into());
    }
    if name.ends_with('.') || name.trim() != name {
        return Err("A name cannot end with a dot, or begin or end with a space".into());
    }
    if name.chars().count() > LONGEST {
        return Err(format!("A name can have up to {LONGEST} letters"));
    }
    // Names of devices, also with an ending
    let first = name.split('.').next().unwrap_or(name).trim_end();
    let first = first.to_uppercase();
    let port = first
        .strip_prefix("COM")
        .or_else(|| first.strip_prefix("LPT"));
    let is_port = port.is_some_and(|number| {
        let mut digits = number.chars();
        let is_digit = |letter| "0123456789\u{b9}\u{b2}\u{b3}".contains(letter);
        digits.next().is_some_and(is_digit) && digits.next().is_none()
    });
    let devices = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"];
    if is_port || devices.contains(&first.as_str()) {
        return Err(format!("Windows does not allow the name \"{name}\""));
    }
    Ok(())
}

/// All of them, also those that cannot be read. A missing folder has none.
pub fn all(conf: &Path) -> io::Result<Vec<Preset>> {
    let files = match fs::read_dir(folder(conf)) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        files => files?,
    };
    let paths = files.flatten().map(|file| file.path());
    let paths = paths.filter(|path| path.extension().is_some_and(|end| end == "json"));
    let mut presets: Vec<_> = paths
        .filter_map(|path| {
            Some(Preset {
                name: path.file_stem()?.to_str()?.to_owned(),
                options: read(&path),
            })
        })
        .collect();
    presets.sort_by_key(|preset| preset.name.to_lowercase());
    Ok(presets)
}

fn read(path: &Path) -> Result<RunOptions, String> {
    let text = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let file: PresetFile = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    if file.format != FORMAT {
        return Err(format!("the format is not \"{FORMAT}\""));
    }
    if file.version != VERSION {
        return Err(format!(
            "it has version {}, and this program reads version {VERSION}",
            file.version
        ));
    }
    check(&file.options)?;
    Ok(file.options)
}

/// Files can come from others.
fn check(options: &RunOptions) -> Result<(), String> {
    // It becomes a part of a path
    check_name(options.loot_file()).map_err(|error| format!("loot_file: {error}"))?;
    if options
        .weapon_set
        .is_some_and(|set| !(1..=4).contains(&set))
    {
        return Err("weapon_set: has to be from 1 to 4".into());
    }
    if !(1..=5).contains(&options.items.bags) {
        return Err("items: bags: has to be from 1 to 5".into());
    }
    Ok(())
}

/// Writes a new preset, or replaces the one with exactly this name.
pub fn save(conf: &Path, name: &str, options: &RunOptions, replaces: bool) -> Result<(), String> {
    check_name(name)?;
    check(options)?;
    let file = PresetFile {
        format: FORMAT.into(),
        version: VERSION,
        options: options.clone(),
    };
    let path = path_of(conf, name);
    let write = || -> io::Result<()> {
        let text = serde_json::to_string_pretty(&file)? + "\n";
        fs::create_dir_all(folder(conf))?;
        if !replaces {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)?;
            return file.write_all(text.as_bytes());
        }
        // Not an ending under which it would be listed
        let new = folder(conf).join(format!("{name}.json.new"));
        fs::write(&new, text)?;
        fs::rename(&new, &path).inspect_err(|_| {
            let _ = fs::remove_file(&new);
        })
    };
    write().map_err(|error| format!("\"{name}\" could not be saved: {error}"))
}

pub fn delete(conf: &Path, name: &str) -> Result<(), String> {
    fs::remove_file(path_of(conf, name))
        .map_err(|error| format!("\"{name}\" could not be deleted: {error}"))
}
