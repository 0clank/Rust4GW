//! Converters that make tables and routes from the AutoIt files.
//!
//! `cargo run -p gw-tools -- ids` writes the ID tables of `gw-data`, `cartography` its squares of the
//! world map, `skills` the numbers of the skills for `gw-sim` from `data/skills.json`, and the others those bots in `bots`
//! that are a route and nothing else: `vanquishes`, `routes`, `dungeons` and `buyers`. With `--check` nothing is changed, and it fails if the files are out of date.

mod autoit;
mod cartography;
mod dungeons;
mod ids;
mod skills;
mod vanquishes;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs, io};

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let (name, check) = match arguments.as_slice() {
        [name] => (*name, false),
        [name, "--check"] => (*name, true),
        _ => ("", false),
    };
    let result = match name {
        "ids" => run_ids(check),
        "cartography" => convert_bots(convert_cartography)
            .and_then(|files| write_or_check(&data_folder(), &files, check)),
        "skills" => convert_skills().and_then(|files| write_or_check(&sim_folder(), &files, check)),
        "vanquishes" => convert_bots(vanquishes::convert)
            .and_then(|files| write_or_check(&bot_folder(), &files, check)),
        "routes" => convert_bots(vanquishes::convert_routes)
            .and_then(|files| write_or_check(&bot_folder(), &files, check)),
        "dungeons" => convert_bots(dungeons::convert)
            .and_then(|files| write_or_check(&bot_folder(), &files, check)),
        "buyers" => convert_bots(dungeons::convert_buyers)
            .and_then(|files| write_or_check(&bot_folder(), &files, check)),
        _ => Err(
            "Usage: gw-tools ids|cartography|skills|vanquishes|routes|dungeons|buyers [--check]"
                .into(),
        ),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}

fn run_ids(check: bool) -> Result<(), String> {
    let output = ids::convert(&read_sources().map_err(no_source)?)?;
    print!("{}", output.files["left-out.txt"]);
    println!("\nLeft out: {}", output.left_out.len());
    for (table, count) in &output.counts {
        println!("{table:?}: {count}");
    }
    write_or_check(&data_folder(), &output.files, check)
}

type Files = BTreeMap<String, String>;
type Reader = Box<dyn Fn(&str) -> Result<String, String>>;

fn convert_bots(convert: impl Fn(Reader) -> Result<Files, String>) -> Result<Files, String> {
    let original = repository().join("reference/BotsHub");
    convert(Box::new(move |name| {
        read(&original.join(name)).map_err(no_source)
    }))
}

fn convert_cartography(read: Reader) -> Result<Files, String> {
    let text = cartography::convert(&read(cartography::SOURCE)?)?;
    Ok([(cartography::TARGET.to_owned(), text)].into())
}

fn convert_skills() -> Result<Files, String> {
    let text = read(&repository().join(skills::SOURCE)).map_err(|error| error.to_string())?;
    Ok([(skills::TARGET.to_owned(), skills::convert(&text)?)].into())
}

fn no_source(error: io::Error) -> String {
    format!("{error}\nIs the submodule there? git submodule update --init reference/BotsHub")
}

/// `files` are texts by their path in `folder`.
fn write_or_check(
    folder: &Path,
    files: &BTreeMap<String, String>,
    check: bool,
) -> Result<(), String> {
    let outdated = outdated(folder, files);
    if check {
        if outdated.is_empty() {
            println!("The files are up to date.");
            return Ok(());
        }
        return Err(format!(
            "Out of date: {}. Run without --check.",
            outdated.join(", ")
        ));
    }
    for path in &outdated {
        let file = folder.join(path);
        let written = file
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&file, &files[path.as_str()]));
        written.map_err(|e| format!("{}: {e}", file.display()))?;
        println!("Written: {path}");
    }
    Ok(())
}

fn read(path: &Path) -> io::Result<String> {
    fs::read_to_string(path)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn data_folder() -> PathBuf {
    repository().join("crates/gw-data")
}

fn sim_folder() -> PathBuf {
    repository().join("crates/gw-sim")
}

fn bot_folder() -> PathBuf {
    repository().join("bots")
}

fn read_sources() -> io::Result<HashMap<&'static str, String>> {
    let folder = repository().join("reference/BotsHub/lib");
    ids::ID_FILES
        .into_iter()
        .chain([ids::FESTIVALS, ids::SKILL_LIST])
        .map(|name| Ok((name, read(&folder.join(name))?)))
        .collect()
}

/// Files that differ from what the converter makes now.
fn outdated(folder: &Path, files: &BTreeMap<String, String>) -> Vec<String> {
    files
        .iter()
        .filter(|(path, text)| fs::read_to_string(folder.join(path)).ok().as_ref() != Some(*text))
        .map(|(path, _)| path.clone())
        .collect()
}

/// These need the submodule. Without it they say so and pass.
#[cfg(test)]
mod tests {
    use super::*;

    use gw_core::MapId;

    fn sources() -> Option<HashMap<&'static str, String>> {
        let folder = repository().join("reference/BotsHub/lib");
        if !folder.exists() {
            eprintln!(
                "Skipped: reference/BotsHub is empty. git submodule update --init reference/BotsHub"
            );
            return None;
        }
        Some(read_sources().unwrap())
    }

    /// Name and value of each line that sets a constant to a number, a text or another constant. Deliberately simple, so
    /// that it does not repeat a mistake of the converter.
    fn constant_lines(source: &str) -> Vec<(&str, &str)> {
        source
            .lines()
            .filter_map(|line| line.strip_prefix("Global Const $"))
            .filter_map(|line| line.split_once('='))
            .map(|(name, value)| (name.trim(), value.split(';').next().unwrap_or(value).trim()))
            .filter(|(name, value)| {
                !name.ends_with(']')
                    && value.starts_with(|c: char| "$'-".contains(c) || c.is_ascii_digit())
            })
            .collect()
    }

    #[test]
    fn running_the_converter_again_changes_nothing() {
        let Some(sources) = sources() else { return };
        let output = ids::convert(&sources).unwrap();
        assert_eq!(outdated(&data_folder(), &output.files), [""; 0]);
        let squares = convert_bots(convert_cartography).unwrap();
        assert_eq!(outdated(&data_folder(), &squares), [""; 0]);
        let vanquishes = convert_bots(vanquishes::convert).unwrap();
        assert_eq!(vanquishes.len(), 7);
        assert_eq!(outdated(&bot_folder(), &vanquishes), [""; 0]);
        let routes = convert_bots(vanquishes::convert_routes).unwrap();
        assert_eq!(routes.len(), 3);
        assert_eq!(outdated(&bot_folder(), &routes), [""; 0]);
        let dungeons = convert_bots(dungeons::convert).unwrap();
        assert_eq!(dungeons.len(), 4);
        assert_eq!(outdated(&bot_folder(), &dungeons), [""; 0]);
        let buyers = convert_bots(dungeons::convert_buyers).unwrap();
        assert_eq!(buyers.len(), 6);
        assert_eq!(outdated(&bot_folder(), &buyers), [""; 0]);
    }

    /// Name and value of everything in the tables, the value as it would be written in the source.
    fn in_tables() -> HashMap<&'static str, String> {
        use gw_data::*;
        // Towns that change with the festivals have no single value
        let maps = maps::all_names().map(|name| {
            let id = (0..1000).find(|id| maps::names(MapId(*id)).any(|other| other == name));
            (name, id.map(|id: u32| id.to_string()).unwrap_or_default())
        });
        let all: Vec<(&str, String)> = maps
            .chain(SKILLS.iter().map(|(name, id)| (name, id.to_string())))
            .chain(ITEMS.iter().map(|(name, id)| (name, id.to_string())))
            .chain(FOES.iter().map(|(name, id)| (name, id.to_string())))
            .chain(
                heroes::HEROES
                    .iter()
                    .map(|hero| (hero.name, hero.id.to_string())),
            )
            .chain(
                quests::QUESTS
                    .iter()
                    .map(|(name, id)| (name, id.0.to_string())),
            )
            .chain(TITLES.iter().map(|(name, id)| (name, id.0.to_string())))
            .chain(ATTRIBUTES.iter().map(|(name, id)| (name, id.0.to_string())))
            .chain(ITEM_TYPES.iter().map(|(name, id)| (name, id.0.to_string())))
            .chain(RARITIES.iter().map(|(name, id)| (name, id.0.to_string())))
            .chain(DYES.iter().map(|(name, id)| (name, id.0.to_string())))
            .chain(CHESTS.iter().map(|(name, id)| (name, id.0.to_string())))
            .chain(
                MODS.iter()
                    .map(|(name, digits)| (name, digits.0.to_owned())),
            )
            .collect();
        let count = all.len();
        let all: HashMap<_, _> = all.into_iter().collect();
        assert_eq!(all.len(), count, "a name is there twice");
        all
    }

    #[test]
    fn every_constant_is_in_a_table_with_its_value_or_left_out() {
        let Some(sources) = sources() else { return };
        let left_out = ids::convert(&sources).unwrap().left_out;
        let left_out: Vec<(&str, &str)> = left_out
            .iter()
            .flat_map(|l| {
                constant_lines(&l.text)
                    .into_iter()
                    .map(|(name, _)| (l.file, name))
            })
            .collect();
        let tables = in_tables();
        let mut converted = 0;
        for file in ids::ID_FILES {
            for (constant, value) in constant_lines(&sources[file]) {
                if left_out.contains(&(file, constant)) {
                    continue;
                }
                converted += 1;
                let name = constant.strip_prefix("ID_").unwrap_or(constant);
                let found = tables
                    .get(name)
                    .unwrap_or_else(|| panic!("{file}: {constant}"));
                let value = match value.strip_prefix("0x") {
                    Some(hex) => u32::from_str_radix(hex, 16).unwrap().to_string(),
                    None => value.trim_matches('\'').to_owned(),
                };
                assert!(
                    value.starts_with('$') || *found == value,
                    "{file}: {constant}"
                );
            }
        }
        // Set by a function call, so not among the constant lines
        let seasonal = sources["GWA2_ID_Maps.au3"]
            .lines()
            .filter(|line| line.starts_with("Global Const $ID_") && line.contains("() "))
            .count();
        assert_eq!(tables.len(), converted + seasonal);
    }
}
