//! What all recordings together tell: one file for each map with the places where foes were first seen, and one for each kind of
//! foe with its numbers, and one for each map with its NPCs. They grow with each recording that is added. The builds of the party are in the bots.
//!
//! No name, date or time of a player gets into them, so they can be shared.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use gw_core::{FightMessage, MapId, ModelId, range};
use gw_data::{FOES, maps};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::entry::{Entry, Ground, Place, Side, Stats, What};

mod areas;
mod facts;
mod npcs;
mod skills;

pub use facts::{Question, facts};
use npcs::{Met, Npcs};
pub use npcs::{Npc, NpcFile, Offer, Page, Ware};
pub use skills::{Amount, Effect, Skill};

/// In the folder of the program.
pub const FOLDER: &str = "world";
/// With a folder for each name of a foe.
const FOES_FOLDER: &str = "foes";
/// The folder of foes whose name is not known.
const NO_NAME: &str = "Unnamed";
/// Written by hand, from the wiki.
const LEVELS_FILE: &str = "levels.json";
const LEVELS_FORMAT: &str = "Rust4GW levels";
const FOE_FORMAT: &str = "Rust4GW foe";
const MAP_FORMAT: &str = "Rust4GW map";
const GROUND_FORMAT: &str = "Rust4GW ground";
/// Of the grounds, because they are much longer than the maps.
const GROUND_FOLDER: &str = "ground";

/// Foes of one kind this close together, in different runs, have the same place.
const SAME_PLACE: f32 = 300.0;
/// Neighbours in a group stand this close together. A guess.
const SAME_GROUP: f32 = 400.0;
/// A place this close to the way of the player was in sight.
const IN_SIGHT: f32 = 4_000.0;
/// A foe first seen closer than this, some time after the player came, was not there before.
const EDGE_OF_SIGHT: f32 = 4_500.0;
/// Milliseconds after the player came to a map in which the foes of the surroundings appear.
const ARRIVING: u64 = 5_000;
/// Between two points of the way of a foe, and how far it has to get from its first place. Less is standing around.
const STEP: f32 = 200.0;
/// A foe faster than this is after somebody. On patrol they were seen with 130 to 150, and chasing with 290 to 380.
const WALKING: u32 = 250;
const PATROL: f32 = 400.0;
/// Most points of the way of a foe.
const MOST_POINTS: usize = 100;
/// Between two points of the way of the player.
const WAY_POINT: f32 = 1_000.0;

type Answer<T> = Result<T, String>;
type Point = (i32, i32);
/// Model and level.
type KindId = (u32, u8);

/// A file in the folder `foes`: one kind of foe.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FoeFile {
    format: String,
    version: u32,
    /// Written by hand and never changed by the program: what other sources say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub known: Option<KnownKind>,
    /// What the recordings say. It goes with `known` if that has the model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<Kind>,
}

/// All files of foes together.
#[derive(Default)]
struct Foes {
    known: Vec<KnownKind>,
    /// Where each of `known` was read from.
    known_paths: Vec<PathBuf>,
    /// Sorted by model.
    foes: Vec<Kind>,
    /// All files that were read.
    paths: BTreeSet<PathBuf>,
}

impl Foes {
    fn read(folder: &Path) -> Answer<Self> {
        let mut all = Self::default();
        for path in json_files(folder)? {
            let Some(file) = read::<FoeFile>(&path)? else {
                continue;
            };
            check(&path, (&file.format, file.version), FOE_FORMAT)?;
            if let Some(kind) = file.seen {
                if all.foes.iter().any(|other| other.model == kind.model) {
                    let twice = format!(
                        "the numbers of model {} are in another file too",
                        kind.model
                    );
                    return Err(at(&path, twice));
                }
                all.foes.push(kind);
            }
            if let Some(known) = file.known {
                all.known.push(known);
                all.known_paths.push(path.clone());
            }
            all.paths.insert(path);
        }
        all.foes.sort_by_key(|kind| kind.model);
        Ok(all)
    }

    /// Each kind goes to the file that has its model by hand, or else to one with its number in the folder of its name.
    fn write(&self, folder: &Path) -> Answer<()> {
        let mut files: BTreeMap<PathBuf, FoeFile> = BTreeMap::new();
        let mut left: Vec<_> = self.foes.iter().collect();
        for (known, path) in self.known.iter().zip(&self.known_paths) {
            let same = left.iter().position(|kind| known.model == Some(kind.model));
            let seen = same.map(|index| left.remove(index).clone());
            files.insert(path.clone(), FoeFile::new(Some(known.clone()), seen));
        }
        for kind in left {
            let name = kind.name.as_deref().map(file_name);
            let name = name.filter(|name| !name.is_empty());
            let folder = folder.join(name.as_deref().unwrap_or(NO_NAME));
            let mut path = folder.join(format!("{}.json", kind.model));
            if files.contains_key(&path) {
                path = folder.join(format!("{} seen.json", kind.model));
            }
            files.insert(path, FoeFile::new(None, Some(kind.clone())));
        }
        for (path, file) in &files {
            if let Some(folder) = path.parent() {
                fs::create_dir_all(folder).map_err(|error| at(folder, error))?;
            }
            write(path, file)?;
        }
        // Those whose name became known are in another folder now
        for path in self.paths.iter().filter(|path| !files.contains_key(*path)) {
            fs::remove_file(path).map_err(|error| at(path, error))?;
            if let Some(folder) = path.parent() {
                // Fails if something else is in it, and then it stays
                let _ = fs::remove_dir(folder);
            }
        }
        Ok(())
    }
}

impl FoeFile {
    fn new(known: Option<KnownKind>, seen: Option<Kind>) -> Self {
        Self {
            format: FOE_FORMAT.into(),
            version: 1,
            known,
            seen,
        }
    }
}

/// Those in the folders of this folder. None if it is not there.
fn json_files(folder: &Path) -> Answer<Vec<PathBuf>> {
    let list = |folder: &Path| -> Answer<Vec<PathBuf>> {
        let entries = match fs::read_dir(folder) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries.map_err(|error| at(folder, error))?,
        };
        let paths = entries.map(|entry| Ok(entry.map_err(|error| at(folder, error))?.path()));
        paths.collect()
    };
    let mut files = Vec::new();
    for folder in list(folder)?.into_iter().filter(|path| path.is_dir()) {
        files.extend(list(&folder)?);
    }
    files.retain(|path| path.extension().is_some_and(|it| it == "json"));
    files.sort();
    Ok(files)
}

/// Only what every system allows in the name of a file.
fn file_name(name: &str) -> String {
    let kept = |letter: &char| letter.is_ascii_alphanumeric() || " -'".contains(*letter);
    let name: String = name.chars().filter(kept).collect();
    name.trim().to_owned()
}

/// What a source such as the wiki says about a kind of foe.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct KnownKind {
    pub name: String,
    /// The number of the kind in the game, if it is known.
    pub model: Option<u32>,
    pub profession: Option<String>,
    /// In normal and in hard mode. Several if it is not the same everywhere.
    pub levels: Vec<(u8, Option<u8>)>,
    /// The names of the maps.
    pub maps: Vec<String>,
    /// Ranks in normal mode, as far as the source has them.
    pub attributes: BTreeMap<String, u32>,
    pub hard_attributes: BTreeMap<String, u32>,
    /// By kind of damage, or `all`.
    /// Below 0 is worse than none.
    pub armor: BTreeMap<String, i32>,
    /// Bosses of most campaigns hit twice as hard and are twice as fast with their skills.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub boss: bool,
    /// Such as `Undead`. Weapon mods for slaying and some skills go by it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creature: Option<String>,
    /// `false` if it cannot bleed, be poisoned or be diseased, and leaves no corpse that can be used. Left out otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fleshy: Option<bool>,
    /// Kinds of damage that hurt it more, and less, than others.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weak_to: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resists: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub skills: Vec<KnownSkill>,
    pub source: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct KnownSkill {
    pub name: String,
    /// When it has it, if not always.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only: Option<String>,
}

/// `levels.json`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Levels {
    format: String,
    version: u32,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "notes")]
    _notes: Vec<String>,
    levels: Vec<Level>,
}

/// What a level means for most foes. Bosses and spirits have other numbers.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Level {
    level: u8,
    health: u32,
    /// So much more in hard mode.
    more_health_in_hard_mode: u32,
    #[serde(rename = "armor")]
    _armor: u32,
    /// What damage that armor lowers is multiplied with, for a target of level 20.
    #[serde(rename = "damage")]
    _damage: f32,
}

/// A kind of foe.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Kind {
    pub model: u32,
    pub name: Option<String>,
    pub profession: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary: Option<String>,
    pub boss: bool,
    /// Apart for each map, mode and level, because the same kind can be stronger elsewhere.
    pub stats: Vec<Numbers>,
}

/// How often each value was seen. JSON has them as text.
pub type Counts = BTreeMap<String, u32>;

/// What was seen of a kind of foe with one level, on one map and in one mode. Counts are how many foes had the value.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Numbers {
    pub map: u32,
    pub map_name: Option<String>,
    pub hard: bool,
    pub level: u8,
    pub seen: u32,
    pub died: u32,
    pub max_health: Counts,
    /// Seconds between two attacks, without anything that makes them faster.
    pub attack_time: Counts,
    /// What the attack time was multiplied with.
    pub attack_factor: Counts,
    /// Kind of the weapon, as the game has it.
    pub weapon: Counts,
    /// Way per second in a fight, in steps of 10. Here each look counts, so the usual speed has the highest count.
    pub speed: Counts,
    /// The same before it fights or is hurt. Patrols walk, they do not run.
    pub patrol_speed: Counts,
    /// Distance to the nearest of the party when the first foe around began to fight without being hurt, in steps of 50.
    pub noticed_at: Counts,
    /// How its attacks on anybody ended: `hit`, `critical`, `failed` or `stopped`. Failed are those that were blocked or missed.
    pub attacks: Counts,
    /// Points that the player lost by its normal hits. They depend on the armor and the effects at that moment.
    pub damage: Counts,
    pub critical_damage: Counts,
    /// By ID.
    pub skills: BTreeMap<u32, Used>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Used {
    pub name: Option<String>,
    /// Those without casting time are often missed.
    pub times: u32,
    /// Shortest time in seconds between two uses by the same foe.
    pub again_after: Option<f32>,
}

/// The file of a map.
#[derive(Debug, Deserialize, Serialize)]
pub struct MapFile {
    format: String,
    version: u32,
    pub id: u32,
    pub name: Option<String>,
    /// Written by hand and never changed by the program: what other sources say.
    #[serde(default)]
    pub known: Vec<KnownPlace>,
    /// By mode, sorted by group.
    pub foes: Vec<Spawn>,
    pub visits: Vec<Visit>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct KnownPlace {
    pub what: String,
    pub x: i32,
    pub y: i32,
    /// Of the foes there, in normal and in hard mode, by the wiki.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<(u8, Option<u8>)>,
    pub source: String,
}

/// The walkable ground of a map, as the game has it.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GroundFile {
    format: String,
    version: u32,
    pub id: u32,
    pub name: Option<String>,
    pub ground: Ground,
}

/// A place where a foe was first seen.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Spawn {
    pub model: u32,
    pub name: Option<String>,
    pub level: u8,
    pub hard: bool,
    pub x: i32,
    pub y: i32,
    /// The level it stands on.
    pub plane: u32,
    /// Degrees.
    pub looks: i32,
    /// Foes with the same number stand close together. Numbers change with new recordings.
    pub group: u32,
    /// In so many visits a foe was first seen here.
    pub seen: u32,
    /// Of so many visits in this mode that came close enough.
    pub of: u32,
    /// Where it went from its first place until it began to fight or was hurt, so its patrol or a part of it. The longest way of
    /// all visits. Left out if it stayed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub way: Vec<Point>,
    /// It was walking when it was first seen.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub walking: bool,
    /// It came into being while the player was near.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub appeared: bool,
}

/// One stay on the map.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Visit {
    /// Made from the time, so that no recording counts twice. The time cannot be read from it.
    pub id: String,
    pub hard: bool,
    /// Where the player went.
    pub way: Vec<Point>,
}

/// What came of adding recordings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Added {
    pub visits: usize,
    pub new_places: usize,
    pub new_kinds: usize,
    /// NPCs that are new, or of which something is new, such as a page of the dialog.
    pub npcs: usize,
}

impl std::fmt::Display for Added {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self {
            visits,
            new_places,
            new_kinds,
            npcs,
        } = self;
        write!(
            out,
            "Added to the maps, foes and NPCs in the folder {FOLDER}: {visits} visits, {new_places} new places, {new_kinds} new \
             kinds of foes, {npcs} NPCs with something new"
        )
    }
}

/// One stay on a map, as a recording has it.
struct Stay {
    map: u32,
    name: Option<String>,
    visit: Visit,
    is_hard: Option<bool>,
    began: u64,
    /// How long the player was there before the recording began.
    since: u64,
    me: Option<u32>,
    party: BTreeSet<u32>,
    places: BTreeMap<u32, Place>,
    /// Those in sight now, by agent.
    in_sight: BTreeMap<u32, Seen>,
    /// Whether the recording has the numbers of everybody. Older ones do not.
    has_stats: bool,
    /// Agent and model of all foes so far: one that comes back into sight is not a new one.
    all: BTreeSet<(u32, u32)>,
    spawns: Vec<Spawn>,
    kinds: BTreeMap<u32, Kind>,
    ground: Option<Ground>,
}

/// A foe in sight.
#[derive(Default)]
struct Seen {
    /// When and where it was seen last.
    last_look: Option<(u64, Point)>,
    kind: KindId,
    is_new: bool,
    /// Its first place was looked at.
    is_placed: bool,
    is_dead: bool,
    /// It was hurt or began to fight, so it does not go its usual way any more.
    is_disturbed: bool,
    /// Its place in the list.
    spawn: Option<usize>,
    /// What was counted already, so that each foe counts once.
    counted: BTreeSet<String>,
    used: BTreeMap<u32, u64>,
}

/// Adds a recording to the files in `home`. What is in them already is not added again.
pub fn add(home: &Path, recording: &Path) -> Answer<Added> {
    add_all(home, &[recording.to_owned()])
}

/// Adds several recordings.
pub fn add_all(home: &Path, recordings: &[PathBuf]) -> Answer<Added> {
    let folder = home.join(FOLDER);
    let mut world = World::open(&folder)?;
    let mut added = Added::default();
    for recording in recordings {
        let (stays, met) = stays(recording)?;
        for stay in stays {
            world.add(stay, &mut added)?;
        }
        for met in met {
            added.npcs += world.npcs.add(met)?;
        }
    }
    if added.visits > 0 || world.npcs.is_changed() {
        world.save()?;
    }
    Ok(added)
}

/// Reads all recordings again, after a change in how they are understood. What was written by hand stays. Fails, and changes
/// nothing, if a visit would be lost because its recording is gone or cannot be read.
pub fn add_again(home: &Path) -> Answer<Added> {
    let mut world = World::open(&home.join(FOLDER))?;
    let (mut all, mut all_met) = (Vec::new(), Vec::new());
    for recording in recordings(home)? {
        // Some have only the first line, or none
        let (stays, met) = stays(&recording).unwrap_or_default();
        all.extend(stays);
        all_met.extend(met);
    }
    for file in world.npcs.all()? {
        let is_there = |id: &String| all_met.iter().any(|met: &Met| met.visit == *id);
        let lost = file.visits.iter().filter(|id| !is_there(id)).count();
        refuse_to_lose(lost, &file.name)?;
    }
    for mut map in world.maps()? {
        let lost = map
            .visits
            .iter()
            .filter(|visit| all.iter().all(|stay| stay.visit.id != visit.id))
            .count();
        refuse_to_lose(lost, &map.name)?;
        map.foes.clear();
        map.visits.clear();
        let path = world.path_of(map.id, &map.name);
        world.maps.insert(map.id, (path, map));
    }
    world.foes.foes.clear();
    world.npcs.clear()?;
    let mut added = Added::default();
    for stay in all {
        world.add(stay, &mut added)?;
    }
    for met in all_met {
        added.npcs += world.npcs.add(met)?;
    }
    world.save()?;
    Ok(added)
}

fn refuse_to_lose(visits: usize, map: &Option<String>) -> Answer<()> {
    if visits == 0 {
        return Ok(());
    }
    let map = map.as_deref().unwrap_or("?");
    Err(format!(
        "the recordings of {visits} visits of {map} are not there any more, so nothing was changed"
    ))
}

/// All recordings in the folder for them.
pub fn recordings(home: &Path) -> Answer<Vec<PathBuf>> {
    let folder = home.join(crate::FOLDER);
    let entries = fs::read_dir(&folder).map_err(|error| at(&folder, error))?;
    let paths = entries.filter_map(|entry| Some(entry.ok()?.path()));
    let mut paths: Vec<_> = paths
        .filter(|path| path.extension().is_some_and(|it| it == "jsonl"))
        .collect();
    paths.sort();
    Ok(paths)
}

/// The maps whose ground is known. None if the folder cannot be read, because then it is only recorded once more.
pub fn grounds(home: &Path) -> BTreeSet<u32> {
    let entries = fs::read_dir(home.join(FOLDER).join(GROUND_FOLDER));
    let names = entries
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.ends_with(".json"));
    names
        .filter_map(|name| name.split(' ').next()?.parse().ok())
        .collect()
}

/// What is known, and what is still missing for a simulation.
pub fn report(home: &Path) -> Answer<String> {
    let world = World::open(&home.join(FOLDER))?;
    let mut out = String::new();
    for map in world.maps()? {
        let (id, name) = (map.id, map.name.as_deref().unwrap_or("?"));
        let _ = writeln!(out, "\n{name} ({id}), {} visits", map.visits.len());
        for (mode, is_hard) in [("normal", false), ("hard", true)] {
            let places: Vec<_> = map.foes.iter().filter(|it| it.hard == is_hard).collect();
            if places.is_empty() {
                continue;
            }
            let groups: BTreeSet<_> = places.iter().map(|it| it.group).collect();
            let (count, groups) = (places.len(), groups.len());
            let _ = writeln!(out, "  {mode} mode: {count} places in {groups} groups");
            let models: BTreeSet<_> = places.iter().map(|it| it.model).collect();
            for kind in world
                .foes
                .foes
                .iter()
                .filter(|it| models.contains(&it.model))
            {
                let of_map = |it: &&Numbers| (it.map, it.hard) == (map.id, is_hard);
                for numbers in kind.stats.iter().filter(of_map) {
                    let usual = world.usual_health(numbers).filter(|_| !kind.boss);
                    let _ = writeln!(out, "    {}", numbers.line(kind, usual));
                    if let Some(compared) = world.compare_level(kind, numbers) {
                        let _ = writeln!(out, "      {compared}");
                    }
                }
            }
        }
    }
    if out.is_empty() {
        out += "Nothing is known yet.";
    }
    Ok(out.trim_start().to_owned())
}

impl Numbers {
    /// `usual` is the health that the level should give.
    fn line(&self, kind: &Kind, usual_health: Option<u32>) -> String {
        let name = kind.name.clone().unwrap_or("model".into());
        let mut line = format!(
            "{name} {}, level {}: {} seen",
            kind.model, self.level, self.seen
        );
        let mut missing = Vec::new();
        let from_level = usual_health.map_or(String::new(), |it| format!(" (by its level {it})"));
        let mut show = |what: &str, counts: &Counts| match usual(counts) {
            Some(value) if what == "health" => {
                line += &format!(", health {value}{from_level}");
            }
            Some(value) => line += &format!(", {what} {value}"),
            None => missing.push(what.to_owned()),
        };
        show("health", &self.max_health);
        show("attack time", &self.attack_time);
        show("speed in a fight", &self.speed);
        // Many foes never walk around, so nothing is missing without it
        if !self.patrol_speed.is_empty() {
            show("speed on patrol", &self.patrol_speed);
        }
        show("notices at", &self.noticed_at);
        if self.skills.is_empty() {
            missing.push("skills".into());
        } else {
            let names = self.skills.iter().map(|(id, used)| {
                let name = used.name.clone().unwrap_or(format!("skill {id}"));
                format!("{name} ({})", used.times)
            });
            line += &format!(", uses {}", names.collect::<Vec<_>>().join(", "));
        }
        if !missing.is_empty() {
            line += &format!(". MISSING: {}", missing.join(", "));
        }
        line
    }
}

/// The value with the highest count.
fn usual(counts: &Counts) -> Option<&str> {
    let most = counts.iter().max_by_key(|(_, count)| **count);
    most.map(|(value, _)| value.as_str())
}

fn count(counts: &mut Counts, value: impl ToString) {
    *counts.entry(value.to_string()).or_default() += 1;
}

fn at(path: &Path, error: impl std::fmt::Display) -> String {
    format!("{}: {error}", path.display())
}

/// The files, for as long as this program may change them.
struct World {
    folder: PathBuf,
    foes: Foes,
    npcs: Npcs,
    levels: Vec<Level>,
    areas: Vec<areas::Area>,
    /// Those that were changed.
    maps: BTreeMap<u32, (PathBuf, MapFile)>,
    /// Several clients can end their runs at the same time. Unlocked when it is closed.
    _lock: File,
}

impl World {
    fn open(folder: &Path) -> Answer<Self> {
        let maps = folder.join("maps");
        fs::create_dir_all(&maps).map_err(|error| at(&maps, error))?;
        let path = folder.join(".lock");
        let lock = File::create(&path).map_err(|error| at(&path, error))?;
        lock.lock().map_err(|error| at(&path, error))?;
        let foes = Foes::read(&folder.join(FOES_FOLDER))?;
        let path = folder.join(LEVELS_FILE);
        let levels: Option<Levels> = read(&path)?;
        if let Some(levels) = &levels {
            check(&path, (&levels.format, levels.version), LEVELS_FORMAT)?;
        }
        Ok(Self {
            folder: folder.into(),
            areas: areas::read(folder)?,
            foes,
            npcs: Npcs::new(folder),
            levels: levels.map_or(Vec::new(), |levels| levels.levels),
            maps: BTreeMap::new(),
            _lock: lock,
        })
    }

    /// The files of all maps.
    fn maps(&self) -> Answer<Vec<MapFile>> {
        let folder = self.folder.join("maps");
        let entries = fs::read_dir(&folder).map_err(|error| at(&folder, error))?;
        let paths = entries.filter_map(|entry| Some(entry.ok()?.path()));
        let paths = paths.filter(|path| path.extension().is_some_and(|it| it == "json"));
        let mut maps = Vec::new();
        for path in paths {
            maps.extend(read_map(&path)?);
        }
        maps.sort_by_key(|map| map.id);
        Ok(maps)
    }

    fn path_of(&self, id: u32, name: &Option<String>) -> PathBuf {
        let short = file_name(name.as_deref().unwrap_or_default());
        self.folder.join("maps").join(format!("{id} {short}.json"))
    }

    /// It is always the same, so the first one stays.
    fn keep_ground(&self, stay: &Stay) -> Answer<()> {
        let Some(ground) = &stay.ground else {
            return Ok(());
        };
        let short = file_name(stay.name.as_deref().unwrap_or_default());
        let folder = self.folder.join(GROUND_FOLDER);
        let path = folder.join(format!("{} {short}.json", stay.map));
        if path.exists() {
            return Ok(());
        }
        fs::create_dir_all(&folder).map_err(|error| at(&folder, error))?;
        let file = GroundFile {
            format: GROUND_FORMAT.into(),
            version: 1,
            id: stay.map,
            name: stay.name.clone(),
            ground: ground.clone(),
        };
        // In one line: nobody reads it, and it is long
        let text = serde_json::to_string(&file).map_err(|error| at(&path, error))?;
        write_text(&path, &(text + "\n"))
    }

    fn map(&mut self, id: u32, name: &Option<String>) -> Answer<&mut MapFile> {
        if !self.maps.contains_key(&id) {
            let path = self.path_of(id, name);
            let map = read_map(&path)?.unwrap_or(MapFile {
                format: MAP_FORMAT.into(),
                version: 1,
                id,
                name: name.clone(),
                known: Vec::new(),
                foes: Vec::new(),
                visits: Vec::new(),
            });
            self.maps.insert(id, (path, map));
        }
        let map = self.maps.get_mut(&id).map(|(_, map)| map);
        map.ok_or_else(|| "a map was lost".into())
    }

    fn add(&mut self, stay: Stay, added: &mut Added) -> Answer<()> {
        self.keep_ground(&stay)?;
        let map = self.map(stay.map, &stay.name)?;
        if map.visits.iter().any(|visit| visit.id == stay.visit.id) {
            return Ok(());
        }
        added.visits += 1;
        added.new_places += map.add(stay.visit, stay.spawns);
        for (model, new) in stay.kinds {
            match self.foes.foes.iter_mut().find(|kind| kind.model == model) {
                Some(kind) => kind.add(new),
                None => {
                    added.new_kinds += 1;
                    self.foes.foes.push(new);
                }
            }
        }
        self.foes.foes.sort_by_key(|kind| kind.model);
        for index in 0..self.foes.foes.len() {
            if self.foes.foes[index].name.is_none() {
                self.foes.foes[index].name = self.known_name(&self.foes.foes[index]);
            }
        }
        for (_, map) in self.maps.values_mut() {
            for spawn in map.foes.iter_mut().filter(|spawn| spawn.name.is_none()) {
                let kind = self.foes.foes.iter().find(|kind| kind.model == spawn.model);
                spawn.name = kind.and_then(|kind| kind.name.clone());
            }
        }
        Ok(())
    }

    /// The name that the sources have, if only one kind of foe fits.
    fn known_name(&self, kind: &Kind) -> Option<String> {
        // Some pages name an area although the foe is only there for a quest, so those that the area lists count more
        let maps: BTreeSet<_> = kind
            .stats
            .iter()
            .filter_map(|it| it.map_name.as_ref())
            .collect();
        let areas = self.areas.iter().filter(|area| maps.contains(&area.name));
        let listed: BTreeSet<_> = areas
            .flat_map(|it| it.foes.iter().map(|foe| &foe.name))
            .collect();
        let is_listed = |name: &&String| listed.is_empty() || listed.contains(*name);
        let known = self.foes.known.iter().filter(|known| known.is(kind));
        let mut names = known.map(|it| &it.name).filter(is_listed);
        let name = names.next()?;
        names.all(|other| other == name).then(|| name.clone())
    }

    /// Whether the wiki has the level that was seen, among the foes of this map and profession.
    fn compare_level(&self, kind: &Kind, seen: &Numbers) -> Option<String> {
        let map = seen.map_name.as_ref()?;
        let here = self.foes.known.iter().filter(|known| match known.model {
            Some(model) => model == kind.model,
            None if kind.name.is_some() => kind.name.as_ref() == Some(&known.name),
            None => known.profession.is_some() && known.profession == kind.profession,
        });
        let levels = here
            .filter(|known| known.maps.contains(map))
            .flat_map(|known| known.levels.iter().map(move |level| (&known.name, level)))
            .filter_map(|(name, (normal, hard))| {
                let level = if seen.hard { *hard } else { Some(*normal) };
                level.map(|level| (name, level))
            });
        let levels: BTreeSet<_> = levels.collect();
        if levels.is_empty() {
            return None;
        }
        if levels.iter().any(|(_, level)| *level == seen.level) {
            return Some(format!("Level {} is what the wiki says", seen.level));
        }
        let texts = levels
            .iter()
            .map(|(name, level)| format!("{name} level {level}"));
        let texts = texts.collect::<Vec<_>>().join(", ");
        Some(format!(
            "LEVEL {} IS NOT WHAT THE WIKI SAYS: {texts}",
            seen.level
        ))
    }

    /// The most health that the level should give.
    fn usual_health(&self, numbers: &Numbers) -> Option<u32> {
        let level = self.levels.iter().find(|it| it.level == numbers.level)?;
        let more = if numbers.hard {
            level.more_health_in_hard_mode
        } else {
            0
        };
        Some(level.health + more)
    }

    /// The maps last: they say which visits were added.
    fn save(&self) -> Answer<()> {
        self.npcs.save()?;
        self.foes.write(&self.folder.join(FOES_FOLDER))?;
        for (path, map) in self.maps.values() {
            write(path, map)?;
        }
        Ok(())
    }
}

fn check(path: &Path, (format, version): (&str, u32), wanted: &str) -> Answer<()> {
    match (format == wanted, version) {
        (true, 1) => Ok(()),
        (true, _) => Err(at(path, "it is of another version of this program")),
        (false, _) => Err(at(
            path,
            format!("it is no file of the format \"{wanted}\""),
        )),
    }
}

fn read_map(path: &Path) -> Answer<Option<MapFile>> {
    let map: Option<MapFile> = read(path)?;
    if let Some(map) = &map {
        check(path, (&map.format, map.version), MAP_FORMAT)?;
    }
    Ok(map)
}

/// `None` if there is no such file. One with a mistake is an error, so that it is not overwritten.
fn read<T: DeserializeOwned>(path: &Path) -> Answer<Option<T>> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(at(path, error)),
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|error| at(path, error))
}

/// Through a second file, so that a program that is closed leaves no half one.
fn write(path: &Path, what: &impl Serialize) -> Answer<()> {
    let mut text = serde_json::to_string_pretty(what).map_err(|error| at(path, error))?;
    text = short_lists(&text);
    text.push('\n');
    // There are thousands of files, and most stay as they are
    match fs::read_to_string(path) {
        Ok(old) if old == text => Ok(()),
        _ => write_text(path, &text),
    }
}

fn write_text(path: &Path, text: &str) -> Answer<()> {
    let new = path.with_extension("new");
    fs::write(&new, text).map_err(|error| at(&new, error))?;
    fs::rename(&new, path).map_err(|error| at(path, error))
}

/// Puts lists of numbers on one line, which is easier to read.
fn short_lists(text: &str) -> String {
    let mut parts = text.split('[');
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        out.push('[');
        // A text in the JSON never has a line break, so this is no part of one
        let list = part
            .split_once(']')
            .filter(|(inside, _)| inside.contains('\n') && !inside.contains(['"', '{', '}']));
        match list {
            Some((inside, rest)) => {
                let numbers: Vec<_> = inside.split_whitespace().collect();
                out += &numbers.join(" ");
                out.push(']');
                out += rest;
            }
            None => out += part,
        }
    }
    out
}

fn distance(one: Point, other: Point) -> f32 {
    ((one.0 - other.0) as f32).hypot((one.1 - other.1) as f32)
}

impl MapFile {
    /// Returns how many places are new.
    fn add(&mut self, visit: Visit, spawns: Vec<Spawn>) -> usize {
        let mut free: BTreeSet<_> = (0..self.foes.len()).collect();
        let mut new = Vec::new();
        for spawn in spawns {
            // Each place takes one foe of a visit, so that several of a kind stay several
            let fits = free.iter().filter_map(|&index| {
                let old = &self.foes[index];
                // One on patrol can be met anywhere on its way
                let here = (spawn.x, spawn.y);
                let away = old.way.iter().map(|&point| distance(point, here));
                let away = away.fold(distance((old.x, old.y), here), f32::min);
                let is_same =
                    (old.model, old.level, old.hard) == (spawn.model, spawn.level, spawn.hard);
                (is_same && away <= SAME_PLACE).then_some((away, index))
            });
            match fits.min_by(|one, other| one.0.total_cmp(&other.0)) {
                Some((_, index)) => {
                    free.remove(&index);
                    let old = &mut self.foes[index];
                    old.seen += 1;
                    if spawn.way.len() > old.way.len() {
                        old.way = spawn.way;
                    }
                }
                None => new.push(spawn),
            }
        }
        let count = new.len();
        self.foes.extend(new);
        self.visits.push(visit);
        for spawn in &mut self.foes {
            let place = (spawn.x, spawn.y);
            let came_close = self.visits.iter().filter(|visit| {
                visit.hard == spawn.hard
                    && visit
                        .way
                        .iter()
                        .any(|&point| distance(point, place) <= IN_SIGHT)
            });
            spawn.of = spawn.seen.max(came_close.count() as u32);
        }
        self.find_groups();
        count
    }

    fn find_groups(&mut self) {
        self.foes
            .sort_by_key(|foe| (foe.hard, foe.x, foe.y, foe.model));
        for foe in &mut self.foes {
            foe.group = 0;
        }
        let mut group = 0;
        for first in 0..self.foes.len() {
            if self.foes[first].group != 0 {
                continue;
            }
            group += 1;
            let mut open = vec![first];
            while let Some(index) = open.pop() {
                self.foes[index].group = group;
                let (hard, place) = (
                    self.foes[index].hard,
                    (self.foes[index].x, self.foes[index].y),
                );
                let near = (0..self.foes.len()).filter(|&other| {
                    let foe = &self.foes[other];
                    foe.group == 0
                        && foe.hard == hard
                        && distance((foe.x, foe.y), place) <= SAME_GROUP
                });
                open.extend(near.collect::<Vec<_>>());
            }
        }
        self.foes.sort_by_key(|foe| foe.group);
    }
}

impl KnownKind {
    /// Whether this can be the kind that was seen.
    fn is(&self, kind: &Kind) -> bool {
        if let Some(model) = self.model {
            return model == kind.model;
        }
        // A foe without a profession fits nothing, or whatever has the level would fit
        self.profession.is_some()
            && self.profession == kind.profession
            && !kind.stats.is_empty()
            && kind.stats.iter().all(|seen| {
                let is_here = seen
                    .map_name
                    .as_ref()
                    .is_some_and(|map| self.maps.contains(map));
                let is_level = self.levels.iter().any(|(normal, hard)| match seen.hard {
                    true => *hard == Some(seen.level),
                    false => *normal == seen.level,
                });
                is_here && is_level
            })
    }
}

impl Kind {
    fn new(model: u32) -> Self {
        Self {
            model,
            name: name_of(model),
            profession: None,
            secondary: None,
            boss: false,
            stats: Vec::new(),
        }
    }

    fn add(&mut self, new: Self) {
        self.name = self.name.take().or(new.name);
        self.profession = self.profession.take().or(new.profession);
        self.secondary = self.secondary.take().or(new.secondary);
        self.boss |= new.boss;
        for new in new.stats {
            self.of(new.key(), &new.map_name).add(new);
        }
        self.stats.sort_by_key(Numbers::key);
    }

    /// The numbers for a map, a mode and a level.
    fn of(&mut self, key: (u32, bool, u8), map_name: &Option<String>) -> &mut Numbers {
        let place = self.stats.iter().position(|it| it.key() == key);
        let place = place.unwrap_or_else(|| {
            let (map, hard, level) = key;
            self.stats.push(Numbers {
                map,
                map_name: map_name.clone(),
                hard,
                level,
                ..Numbers::default()
            });
            self.stats.len() - 1
        });
        &mut self.stats[place]
    }
}

impl Numbers {
    fn key(&self) -> (u32, bool, u8) {
        (self.map, self.hard, self.level)
    }

    fn add(&mut self, new: Self) {
        self.seen += new.seen;
        self.died += new.died;
        for (old, new) in [
            (&mut self.max_health, new.max_health),
            (&mut self.attack_time, new.attack_time),
            (&mut self.attack_factor, new.attack_factor),
            (&mut self.weapon, new.weapon),
            (&mut self.speed, new.speed),
            (&mut self.patrol_speed, new.patrol_speed),
            (&mut self.noticed_at, new.noticed_at),
            (&mut self.attacks, new.attacks),
            (&mut self.damage, new.damage),
            (&mut self.critical_damage, new.critical_damage),
        ] {
            for (value, count) in new {
                *old.entry(value).or_default() += count;
            }
        }
        for (skill, new) in new.skills {
            let old = self.skills.entry(skill).or_default();
            old.name = old.name.take().or(new.name);
            old.times += new.times;
            old.again_after = match (old.again_after, new.again_after) {
                (Some(one), Some(other)) => Some(one.min(other)),
                (one, other) => one.or(other),
            };
        }
    }
}

fn name_of(model: u32) -> Option<String> {
    FOES.names(ModelId(model)).next().map(str::to_owned)
}

/// FNV-1a, which stays the same in every version of Rust.
fn hash(text: &str) -> String {
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

/// The stays in explorable areas of which the mode is known, and the NPCs of all stays. Lines that cannot be read are left out: the last one can be cut off.
fn stays(recording: &Path) -> Answer<(Vec<Stay>, Vec<Met>)> {
    let file = File::open(recording).map_err(|error| at(recording, error))?;
    let mut lines = BufReader::new(file).lines();
    let first = lines.next().and_then(Result::ok).unwrap_or_default();
    let Ok(What::Start {
        version: 1, clock, ..
    }) = serde_json::from_str::<Entry>(&first).map(|entry| entry.what)
    else {
        return Err(at(recording, "it is no recording of this version"));
    };
    let mut done = Vec::new();
    let mut open: Option<Stay> = None;
    let mut met: Vec<Met> = Vec::new();
    for line in lines {
        let line = line.map_err(|error| at(recording, error))?;
        let Ok(Entry { t, what }) = serde_json::from_str::<Entry>(&line) else {
            continue;
        };
        if let What::Map {
            id,
            name,
            explorable,
            since,
        } = what
        {
            done.extend(open.take());
            let name = name.or_else(|| maps::display_name(MapId(id)).map(str::to_owned));
            // Older recordings do not say it
            let since = since.unwrap_or_default();
            let visit = hash(&format!("{clock} {t}"));
            met.push(Met::new(id, name.clone(), visit.clone()));
            open = explorable.then(|| Stay::new(id, name, visit, t, since));
            continue;
        }
        if let Some(met) = met.last_mut() {
            met.hears(&what);
        }
        if let Some(stay) = &mut open {
            stay.hears(t, what);
        }
    }
    done.extend(open);
    done.retain_mut(Stay::close);
    Ok((done, met))
}

impl Stay {
    fn new(map: u32, name: Option<String>, id: String, began: u64, since: u64) -> Self {
        Self {
            map,
            name,
            visit: Visit {
                id,
                hard: false,
                way: Vec::new(),
            },
            is_hard: None,
            began,
            since,
            me: None,
            party: BTreeSet::new(),
            places: BTreeMap::new(),
            in_sight: BTreeMap::new(),
            has_stats: false,
            all: BTreeSet::new(),
            spawns: Vec::new(),
            kinds: BTreeMap::new(),
            ground: None,
        }
    }

    /// Whether it is good for anything.
    fn close(&mut self) -> bool {
        let Some(is_hard) = self.is_hard else {
            return false;
        };
        self.visit.hard = is_hard;
        for spawn in &mut self.spawns {
            spawn.hard = is_hard;
            let first = (spawn.x, spawn.y);
            if spawn
                .way
                .iter()
                .all(|&point| distance(first, point) < PATROL)
            {
                spawn.way.clear();
            }
        }
        for kind in self.kinds.values_mut() {
            for numbers in &mut kind.stats {
                numbers.hard = is_hard;
            }
        }
        !self.visit.way.is_empty()
    }

    /// Which mode it is comes in at the end.
    fn numbers(&mut self, (model, level): KindId) -> &mut Numbers {
        let kind = self.kinds.entry(model).or_insert_with(|| Kind::new(model));
        kind.of((self.map, false, level), &self.name)
    }

    fn hears(&mut self, t: u64, what: What) {
        match what {
            What::Party { hard_mode, .. } => self.is_hard = Some(hard_mode),
            What::Seen {
                agent,
                side,
                model,
                level,
                profession,
                secondary,
                boss,
            } => {
                self.places.remove(&agent);
                self.in_sight.remove(&agent);
                self.party.remove(&agent);
                match side {
                    Side::Me => {
                        self.me = Some(agent);
                        self.party.insert(agent);
                    }
                    Side::Hero | Side::Party => {
                        self.party.insert(agent);
                    }
                    Side::Foe => {
                        let is_new = self.all.insert((agent, model));
                        let foe = Seen {
                            kind: (model, level),
                            is_new,
                            ..Seen::default()
                        };
                        self.in_sight.insert(agent, foe);
                        let numbers = self.numbers((model, level));
                        if is_new {
                            numbers.seen += 1;
                        }
                        if let Some(kind) = self.kinds.get_mut(&model) {
                            kind.profession = kind.profession.take().or(profession);
                            kind.secondary = kind.secondary.take().or(secondary);
                            kind.boss |= boss;
                        }
                    }
                    Side::Spirit | Side::Minion | Side::Npc => {}
                }
            }
            What::Stats { agent, stats } => self.hears_stats(agent, stats),
            What::Hit {
                agent,
                by,
                id,
                points,
                ..
            } => self.hears_hit(agent, by, id, points),
            What::Told {
                agent, target, id, ..
            } => match id {
                // Older recordings have the one who was attacked first
                FightMessage::ATTACK_FAILED => {
                    let both = [Some(agent), target];
                    let foe = both.into_iter().flatten();
                    let mut foe = foe.filter(|it| self.in_sight.contains_key(it));
                    if let Some(foe) = foe.next() {
                        self.ends_attack(foe, "failed");
                    }
                }
                FightMessage::ATTACK_STOPPED => self.ends_attack(agent, "stopped"),
                _ => {}
            },
            What::Ground(ground) => self.ground = Some(ground),
            What::Casts { agent, skill, name } => self.hears_cast(t, agent, skill, name),
            What::Died { agent } => {
                if let Some(foe) = self.in_sight.get_mut(&agent)
                    && !foe.is_dead
                {
                    foe.is_dead = true;
                    // One that was dead when it came into sight has no place yet
                    let (kind, was_alive) = (foe.kind, foe.is_placed);
                    if was_alive {
                        self.numbers(kind).died += 1;
                    }
                }
            }
            What::Places { all } => self.hears_places(t, all),
            What::Gone { agents } => {
                for agent in agents {
                    self.places.remove(&agent);
                    self.in_sight.remove(&agent);
                }
            }
            _ => {}
        }
    }

    fn hears_stats(&mut self, agent: u32, stats: Stats) {
        self.has_stats = true;
        let Some(foe) = self.in_sight.get_mut(&agent) else {
            return;
        };
        let mut is_first = |what: &str, value: String| {
            let is_known = value.parse() != Ok(0.0_f32);
            is_known && foe.counted.insert(format!("{what} {value}"))
        };
        let is_first = [
            is_first("health", stats.max_health.to_string()),
            is_first("time", stats.attack_time.to_string()),
            is_first("factor", stats.attack_factor.to_string()),
            is_first("weapon", stats.weapon.to_string()),
        ];
        let kind = foe.kind;
        let numbers = self.numbers(kind);
        let counts = [
            (&mut numbers.max_health, stats.max_health.to_string()),
            (&mut numbers.attack_time, stats.attack_time.to_string()),
            (&mut numbers.attack_factor, stats.attack_factor.to_string()),
            (&mut numbers.weapon, stats.weapon.to_string()),
        ];
        for ((counts, value), is_first) in counts.into_iter().zip(is_first) {
            if is_first {
                count(counts, value);
            }
        }
    }

    /// Only what weapons do. Skills that ignore armor are told in another way.
    fn hears_hit(&mut self, agent: u32, by: u32, id: u32, points: Option<i32>) {
        let is_critical = id == FightMessage::CRITICAL;
        if !is_critical && id != FightMessage::DAMAGE {
            return;
        }
        self.ends_attack(by, if is_critical { "critical" } else { "hit" });
        let is_me = self.me == Some(agent);
        if let Some(foe) = self.in_sight.get(&by).filter(|_| is_me)
            && let Some(points) = points
        {
            let numbers = self.numbers(foe.kind);
            let damage = match is_critical {
                true => &mut numbers.critical_damage,
                false => &mut numbers.damage,
            };
            count(damage, -points);
        }
    }

    fn ends_attack(&mut self, foe: u32, how: &str) {
        if let Some(foe) = self.in_sight.get(&foe) {
            count(&mut self.numbers(foe.kind).attacks, how);
        }
    }

    fn hears_cast(&mut self, t: u64, agent: u32, skill: u32, name: Option<String>) {
        let Some(foe) = self.in_sight.get_mut(&agent) else {
            return;
        };
        let before = foe.used.insert(skill, t);
        let kind = foe.kind;
        let used = self.numbers(kind).skills.entry(skill).or_default();
        used.name = used.name.take().or(name);
        used.times += 1;
        if let Some(before) = before {
            let pause = (t - before) as f32 / 1000.0;
            used.again_after = Some(used.again_after.map_or(pause, |least| least.min(pause)));
        }
    }

    fn hears_places(&mut self, t: u64, all: Vec<Place>) {
        // The party first: distances to it are needed for the foes
        let (party, others): (Vec<_>, Vec<_>) = all
            .into_iter()
            .partition(|place| self.party.contains(&place.a));
        for place in party {
            if Some(place.a) == self.me {
                let point = (place.x, place.y);
                let last = self.visit.way.last();
                if last.is_none_or(|last| distance(*last, point) >= WAY_POINT) {
                    self.visit.way.push(point);
                }
            }
            self.places.insert(place.a, place);
        }
        let me = self.me.and_then(|me| self.places.get(&me)).copied();
        let mut noticed: Vec<(f32, KindId, Point)> = Vec::new();
        for place in others {
            let Some(foe) = self.in_sight.get_mut(&place.a) else {
                continue;
            };
            let kind = foe.kind;
            let here = (place.x, place.y);
            let before = self.places.insert(place.a, place);
            if place.hp == 0 {
                continue;
            }
            let party = self.party.iter().filter_map(|agent| self.places.get(agent));
            let party = party.filter(|place| place.hp > 0);
            let away = party.map(|other| distance((other.x, other.y), here));
            let away = away.min_by(f32::total_cmp).unwrap_or(f32::MAX);
            // Some use a skill while nobody is near, which looks like fighting
            let is_after_us = (place.f && away <= range::SPIRIT) || place.v > WALKING;
            if !std::mem::replace(&mut foe.is_placed, true) && foe.is_new {
                let is_arriving = self.since + (t - self.began) <= ARRIVING;
                let is_far = me.is_none_or(|me| distance((me.x, me.y), here) >= EDGE_OF_SIGHT);
                // Without the beginning nobody knows whether it was here before
                let appeared = !is_arriving && !is_far && t - self.began > ARRIVING;
                // One that comes running to a fight says nothing about its place
                if (!place.f && !is_after_us && place.hp == 100) || appeared {
                    foe.spawn = Some(self.spawns.len());
                    self.spawns.push(Spawn {
                        model: kind.0,
                        name: name_of(kind.0),
                        level: kind.1,
                        hard: false,
                        x: place.x,
                        y: place.y,
                        plane: place.p,
                        looks: place.r,
                        way: Vec::new(),
                        group: 0,
                        seen: 1,
                        of: 1,
                        walking: place.v > 0,
                        appeared,
                    });
                }
            }
            if is_after_us
                && !foe.is_disturbed
                && place.hp == 100
                && before.is_some()
                && away <= range::SPIRIT
            {
                noticed.push((away, kind, here));
            }
            foe.is_disturbed |= is_after_us || place.hp < 100;
            if !foe.is_disturbed
                && let Some(spawn) = foe.spawn.and_then(|index| self.spawns.get_mut(index))
            {
                let last = spawn.way.last().copied().unwrap_or((spawn.x, spawn.y));
                if distance(last, here) >= STEP && spawn.way.len() < MOST_POINTS {
                    spawn.way.push(here);
                }
            }
            let is_disturbed = foe.is_disturbed;
            let last = foe.last_look.replace((t, here));
            // Older recordings do not tell the speed. In a fight foes stop too often to work it out
            let speed = match last {
                _ if place.v > 0 => place.v,
                Some((before, from))
                    if !self.has_stats && !is_disturbed && t.abs_diff(before + 1_000) <= 100 =>
                {
                    (distance(from, here) * 1_000.0 / (t - before) as f32) as u32
                }
                _ => 0,
            };
            if speed > 0 {
                let numbers = self.numbers(kind);
                let speeds = match is_disturbed {
                    true => &mut numbers.speed,
                    false => &mut numbers.patrol_speed,
                };
                count(speeds, (speed + 5) / 10 * 10);
            }
        }
        // The others of a group begin to fight because of the first one
        noticed.sort_by(|one, other| one.0.total_cmp(&other.0));
        let mut first: Vec<Point> = Vec::new();
        for (away, kind, here) in noticed {
            if first.iter().all(|&it| distance(it, here) > range::EARSHOT) {
                first.push(here);
                count(
                    &mut self.numbers(kind).noticed_at,
                    (away as u32 + 25) / 50 * 50,
                );
            }
        }
    }
}
