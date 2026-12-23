//! `areas`: what the wiki says about each map, so that one knows what to expect before the first recording. The program only
//! reads these files.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use serde::Deserialize;

use super::{Answer, KnownKind, at, check, read as read_file};

const FOLDER: &str = "areas";
const FORMAT: &str = "Rust4GW area";

/// An explorable area, a mission or a dungeon.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    format: String,
    version: u32,
    /// As in the game. Several can have the same name, such as a mission and the area it is in.
    pub name: String,
    /// The name of its page, if that is another one.
    pub page: Option<String>,
    pub campaign: Option<String>,
    pub region: Option<String>,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// About how many foes have to die for a vanquish.
    pub vanquish: Option<u32>,
    #[serde(default)]
    pub exits: Vec<String>,
    pub source: String,
    pub foes: Vec<AreaFoe>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AreaFoe {
    pub name: String,
    /// In normal and in hard mode.
    pub levels: Vec<(u8, Option<u8>)>,
    #[serde(default)]
    pub boss: bool,
    /// When it is there, if not always.
    pub only: Option<String>,
    /// In the folder `foes`.
    pub file: String,
}

/// All of them, sorted by the name of the file.
pub fn read(world: &Path) -> Answer<Vec<Area>> {
    let folder = world.join(FOLDER);
    let entries = match fs::read_dir(&folder) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries.map_err(|error| at(&folder, error))?,
    };
    let paths = entries.filter_map(|entry| Some(entry.ok()?.path()));
    let mut paths: Vec<_> = paths
        .filter(|path| path.extension().is_some_and(|it| it == "json"))
        .collect();
    paths.sort();
    let mut areas = Vec::new();
    for path in paths {
        if let Some(area) = read_file::<Area>(&path)? {
            check(&path, (&area.format, area.version), FORMAT)?;
            areas.push(area);
        }
    }
    Ok(areas)
}

impl Area {
    /// `known` finds what a file about a foe says.
    pub(super) fn show<'a>(
        &self,
        out: &mut String,
        is_mode: impl Fn(bool) -> bool,
        known: impl Fn(&str) -> Option<&'a KnownKind>,
    ) {
        let place = [&self.kind, &self.region, &self.campaign];
        let place: Vec<_> = place.into_iter().flatten().map(String::as_str).collect();
        let _ = writeln!(
            out,
            "{} from {}: {}",
            self.page.as_ref().unwrap_or(&self.name),
            self.source,
            place.join(", ")
        );
        if let Some(count) = self.vanquish {
            let _ = writeln!(out, "  About {count} foes for a vanquish");
        }
        if !self.exits.is_empty() {
            let _ = writeln!(out, "  Leads to {}", self.exits.join(", "));
        }
        for foe in &self.foes {
            let levels =
                foe.levels
                    .iter()
                    .map(|(normal, hard)| match hard.filter(|_| is_mode(true)) {
                        Some(hard) if !is_mode(false) => hard.to_string(),
                        Some(hard) => format!("{normal} ({hard})"),
                        None => normal.to_string(),
                    });
            let levels: Vec<_> = levels.collect();
            let _ = write!(out, "  {}, level {}", foe.name, levels.join(", "));
            if foe.boss {
                out.push_str(", boss");
            }
            if let Some(known) = known(&foe.file) {
                if let Some(profession) = &known.profession {
                    let _ = write!(out, ", {profession}");
                }
                if !known.weak_to.is_empty() {
                    let _ = write!(out, ", weak to {}", known.weak_to.join(" and "));
                }
            }
            if let Some(only) = &foe.only {
                let _ = write!(out, ", {only}");
            }
            out.push('\n');
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::world::{FOES_FOLDER, Foes};

    /// A foe without its file, or two files with the same meaning, would only be noticed in the middle of a plan.
    #[test]
    fn every_foe_of_an_area_has_a_file_that_can_be_read() {
        let world = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../world");
        let foes = Foes::read(&world.join(FOES_FOLDER)).unwrap();
        let areas = read(&world).unwrap();
        assert!(!areas.is_empty());
        for area in areas {
            for foe in area.foes {
                let path = world.join(FOES_FOLDER).join(&foe.file);
                let index = foes.known_paths.iter().position(|it| *it == path);
                assert!(index.is_some(), "{}: {}", area.name, foe.file);
            }
        }
    }
}
