//! What all recordings together tell, and what the wiki says, in one database: where foes were first seen and with which numbers,
//! the ground of the maps, NPCs, skills and gear. It grows with each recording that is added. The builds of the party are in
//! the bots.
//!
//! No name, date or time of a player gets into it, so it can be shared.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use gw_core::{FightMessage, MapId, ModelId, Position, SkillId, range};
use gw_data::FOES;
use rusqlite::{Connection, params_from_iter};
use serde::{Deserialize, Serialize};

use crate::entry::{Entry, Ground, Place, Side, Stats, What};
use crate::landscape::{self, Heights, Side as BlockSide};
use crate::visits::{self, FoeLog, VisitLog, Visits};
use crate::{GROUND_FOLDER, VISITS_FOLDER, ground};

mod allies;
mod animals;
mod areas;
mod armor;
mod basics;
mod blows;
mod db;
mod facts;
mod foes;
mod gears;
mod ground_effects;
mod groups;
mod habits;
mod items;
mod levels;
mod maps;
mod npcs;
mod party;
mod pets;
mod runs;
mod skills;
mod spots;
mod sql;
mod towns;
mod wiki_npcs;

pub use allies::{Ally, allies};
pub use armor::{SeenArmor, armor};
pub use basics::{Basics, Blessing, Unmet};
use blows::{Blow, Summoned};
use db::Said;
pub use db::{KeptOpen, keep_open};
pub use facts::{Question, facts};
pub use ground_effects::{GroundDoes, GroundEffect, GroundPlace};
pub use groups::{Group, GroupKind};
pub use habits::{Habits, Rivals, Whom, habits, rivals};
pub use items::{Held, Holdings};
use npcs::{Met, Npcs};
pub use npcs::{Npc, NpcsOfMap, Offer, Page, Ware};
pub use party::{Consumable, GivenByUpgrade, SeenBuild, Upgrade, WeaponNumbers};
pub use pets::{Animal, Evolution, Pets};
pub use skills::{Amount, Effect, Skill};
pub use sql::sql;
pub use towns::{Given, Henchman, henchmen, rewards, taught};

/// In the folder of the program.
pub const FOLDER: &str = "world";
/// A foe first seen closer than this, some time after the player came, was not there before. On Panjiang Peninsula such foes
/// came out up to 1100 away, and all others were seen from 4400 or more.
const EDGE_OF_SIGHT: f32 = 4_000.0;
/// Only spirits attack with skills of such names, as "Pain (attack)".
const SPIRIT_ATTACK: &str = "(attack)";
/// Nobody uses the same skill twice in so many milliseconds.
const TWICE: u64 = 500;
/// A look at who casts comes up to so many milliseconds after the message about it: 28,400 of 28,450 recorded ones did.
const LATE_LOOK: u64 = 2_000;
/// A foe that appears so many milliseconds after the death of another one, and this close to it, comes because of that. In nine
/// recordings 25 did within 4.7 s, and none of the others less than 5.2 s after a death near it.
const NEXT_WAVE: u64 = 5_000;
const SAME_FIGHT: f32 = 1_000.0;
/// Milliseconds after the player came to a map in which the foes of the surroundings appear.
const ARRIVING: u64 = 5_000;
/// Nobody goes this far between two looks: the player was moved, as after a defeat, and comes to other surroundings.
const JUMP: f32 = 2_500.0;
/// Shorter than this, a recording shows only the end of a stay.
const MOMENT: u64 = 2_000;
/// Between two points of the way of a foe, and how far it has to get from its first place. Less is standing around.
const STEP: f32 = 200.0;
/// A foe faster than this runs. On patrol most were seen with 130 to 150, and chasing with 290 to 380.
const WALKING: u32 = 250;
/// Some groups always run on their patrol, such as the Outcasts in Rhea's Crater. A foe that runs far away from the party for so many
/// milliseconds without a fight is one of them. Of 1,561 recorded runs that led to a fight, nine of ten took less than 3.6 s.
const QUIET_RUN: u64 = 8_000;
const PATROL: f32 = 400.0;
/// Milliseconds by which the clock of a map can differ from that of the recording.
const SAME_CLOCK: u64 = 1_000;
/// Most points of the way of a foe.
const MOST_POINTS: usize = 100;
/// Between two points of the way of the player.
const WAY_POINT: f32 = 1_000.0;

type Answer<T> = Result<T, String>;
pub(crate) type Point = (i32, i32);
/// Model and level.
type KindId = (u32, u8);

/// What a source such as the wiki says about a kind of foe.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KnownKind {
    /// Only in the database.
    pub id: i64,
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
    pub boss: bool,
    /// Such as `Undead`. Weapon mods for slaying and some skills go by it.
    pub creature: Option<String>,
    /// Whom it belongs to, such as `Outcasts`.
    pub armies: Vec<String>,
    /// `false` if it cannot bleed, be poisoned or be diseased, and leaves no corpse that can be used. Left out otherwise.
    pub fleshy: Option<bool>,
    /// Kinds of damage that hurt it more, and less, than others.
    pub weak_to: Vec<String>,
    pub resists: Vec<String>,
    pub note: Option<String>,
    pub skills: Vec<KnownSkill>,
    pub source: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KnownSkill {
    pub name: String,
    /// When it has it, if not always.
    pub only: Option<String>,
}

/// A kind of foe.
#[derive(Clone, Debug, PartialEq)]
pub struct Kind {
    pub model: u32,
    pub name: Option<String>,
    /// The name is not from the game, but worked out from the wiki. Also if there is none.
    pub is_guess: bool,
    pub profession: Option<String>,
    pub secondary: Option<String>,
    pub boss: bool,
    /// The [`KnownKind`] that it is, if only one fits.
    pub foe: Option<i64>,
    /// Apart for each map, mode and level, because the same kind can be stronger elsewhere.
    pub stats: Vec<Numbers>,
}

/// How often each value was seen. The values are text, because some are words.
pub type Counts = BTreeMap<String, u32>;

/// What was seen of a kind of foe with one level, on one map and in one mode. Counts are how many foes had the value.
#[derive(Clone, Debug, Default, PartialEq)]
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
    /// Points that spirits and minions lost by its normal hits, as if they had 60 armor. Attack skills do not count.
    pub plain_damage: Counts,
    /// Points that the player lost by its normal hits. They depend on the armor and the effects at that moment.
    pub damage: Counts,
    pub critical_damage: Counts,
    /// By ID.
    pub skills: BTreeMap<u32, Used>,
    /// Recordings from before 2026-12-25 do not have it.
    pub holds: Holdings,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Used {
    pub name: Option<String>,
    /// Those without casting time are often missed.
    pub times: u32,
    /// Shortest time in seconds between two uses by the same foe.
    pub again_after: Option<f32>,
}

/// A map as it was seen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapSeen {
    pub id: u32,
    pub name: Option<String>,
    /// Written by hand and never changed by the program: what other sources say.
    pub known: Vec<KnownPlace>,
    /// Written by hand: which part of it was seen, if no recording shows everything yet.
    pub only_part: Option<String>,
    pub groups: Vec<Group>,
    pub visits: Vec<Visit>,
    /// Foes that are in no group, because they were only seen running or fighting.
    pub running: Vec<Running>,
}

/// A foe that nobody saw in peace, so its usual place is not known.
#[derive(Clone, Debug, PartialEq)]
pub struct Running {
    /// The id of the visit.
    pub visit: String,
    pub model: u32,
    pub level: u8,
    /// Where it was first seen.
    pub x: i32,
    pub y: i32,
    pub plane: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KnownPlace {
    pub what: String,
    pub x: i32,
    pub y: i32,
    /// Of the foes there, in normal and in hard mode, by the wiki.
    pub level: Option<u8>,
    pub hard_level: Option<u8>,
    pub source: String,
}

/// A place where a foe was first seen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spawn {
    pub model: u32,
    pub name: Option<String>,
    pub level: u8,
    pub x: i32,
    pub y: i32,
    /// The level it stands on.
    pub plane: u32,
    /// Degrees.
    pub looks: i32,
    /// It was walking when it was first seen.
    pub walking: bool,
    /// It came into being while the player was near, or came out of hiding.
    pub appeared: bool,
    /// Where the player stood then. `None` if it was there before, or in older files.
    #[serde(default)]
    pub player: Option<Point>,
    /// It came right after another foe near it had died, and so on: 2 if that one did too. 0 if it waited for nobody.
    #[serde(default)]
    pub wave: u32,
}

/// One stay on the map.
#[derive(Clone, Debug, PartialEq)]
pub struct Visit {
    /// Made from the time, so that no recording counts twice. The time cannot be read from it.
    pub id: String,
    pub hard: bool,
}

/// What came of adding recordings, or would come of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Added {
    pub visits: usize,
    pub new_groups: usize,
    pub new_kinds: usize,
    /// NPCs that are new, or of which something is new, such as a page of the dialog.
    pub npcs: usize,
    /// Levels of the ground that were never seen closed before.
    pub new_doors: usize,
    pub new_animals: usize,
    /// Stays of which the numbers of the party are new.
    pub parties: usize,
    /// Runs in hard mode of which the time and the loot are new.
    pub runs: usize,
    /// Stays of which it is new where the party fought and died, and where loot lay.
    pub stays: usize,
    /// One line for each map with new visits or new ground: what it had before and has then.
    pub maps: Vec<String>,
    /// Recordings that cannot be read, and why.
    pub left_out: Vec<String>,
}

impl std::fmt::Display for Added {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            out,
            "{} visits, {} new groups of foes, {} new kinds of foes, {} NPCs with something new, {} new doors, {} new animals, the party of {} visits, the loot of {} runs, the spots of {} stays",
            self.visits,
            self.new_groups,
            self.new_kinds,
            self.npcs,
            self.new_doors,
            self.new_animals,
            self.parties,
            self.runs,
            self.stays
        )?;
        for map in &self.maps {
            write!(out, "\n  {map}")?;
        }
        for error in &self.left_out {
            write!(out, "\n  Left out: {error}")?;
        }
        Ok(())
    }
}

/// One stay on a map, as a recording has it.
struct Stay {
    map: u32,
    name: Option<String>,
    visit: Visit,
    /// The names that the recordings would have that went on with it, if they were alone.
    also: Vec<String>,
    /// Where the player went.
    way: Vec<Point>,
    is_hard: Option<bool>,
    began: u64,
    /// Its last line.
    ended: u64,
    /// How long the player was there before the recording began.
    since: u64,
    me: Option<u32>,
    party: BTreeSet<u32>,
    places: BTreeMap<u32, Place>,
    /// Those in sight now, by agent.
    in_sight: BTreeMap<u32, Seen>,
    /// Spirits and minions of the party.
    summoned: BTreeMap<u32, Summoned>,
    /// Whether the recording has the numbers of everybody. Older ones do not.
    has_stats: bool,
    /// Agent and model of all animals so far. One that was attacked can come back as a foe.
    animals: BTreeSet<(u32, u32)>,
    /// Agent and model of all foes so far: one that comes back into sight is not a new one.
    all: BTreeSet<(u32, u32)>,
    /// Agent and model of those that died. The game gives the number of one that is gone to another foe, often of the same kind.
    dead: BTreeSet<(u32, u32)>,
    spawns: Vec<FoeLog>,
    /// New ones that ran or fought when they were first seen.
    running: Vec<Running>,
    /// The place of the last foe with this agent and model in the list.
    spawn_of: BTreeMap<(u32, u32), usize>,
    /// Agent and model of all foes that were seen from near.
    near: BTreeSet<(u32, u32)>,
    /// The foe that died last: when, where, and in which wave it had come.
    last_death: Option<(u64, Point, u32)>,
    /// When the player was last moved far away at once.
    jumped: Option<u64>,
    kinds: BTreeMap<u32, Kind>,
    /// Models that are spirits, also those that the recording has as foes.
    spirits: BTreeSet<u32>,
    /// Models of foes that were seen walking, which no spirit does.
    walkers: BTreeSet<u32>,
    ground: Option<Ground>,
}

/// A foe in sight.
#[derive(Default)]
struct Seen {
    /// When and where it was seen last.
    last_look: Option<(u64, Point)>,
    kind: KindId,
    is_new: bool,
    /// Its first place was looked at, and when.
    is_placed: bool,
    placed_at: u64,
    is_dead: bool,
    /// It was hurt or began to fight, so it does not go its usual way any more.
    is_disturbed: bool,
    /// Its place in the list.
    spawn: Option<usize>,
    /// It runs far away from the party.
    run: Option<Run>,
    /// As it was first seen, if it used a skill then and nobody of the party was near.
    used_a_skill: Option<Spawn>,
    /// What was counted already, so that each foe counts once.
    counted: BTreeSet<String>,
    used: BTreeMap<u32, u64>,
    blow: Option<Blow>,
}

/// A foe that runs far away from the party. Only later it is clear whether that belongs to its patrol or leads to a fight.
struct Run {
    since: u64,
    /// As it was first seen, if it ran then already.
    first: Option<Spawn>,
    /// When and where it was on this run, and how fast.
    looks: Vec<(u64, Point, u32)>,
}

impl Run {
    const fn new(since: u64, first: Option<Spawn>) -> Self {
        let looks = Vec::new();
        Self {
            since,
            first,
            looks,
        }
    }
}

impl FoeLog {
    /// `t` is when it came into sight.
    const fn new(first: Spawn, t: u64) -> Self {
        Self {
            first,
            way: Vec::new(),
            times: Vec::new(),
            since: (t / 1_000) as u32,
            speeds: Counts::new(),
            watched: 0,
        }
    }

    /// It is here in peace.
    fn goes(&mut self, t: u64, here: Point, speed: u32) {
        let last = self.way.last().copied();
        let last = last.unwrap_or((self.first.x, self.first.y));
        if distance(last, here) >= STEP && self.way.len() < MOST_POINTS {
            self.way.push(here);
            self.times.push((t / 1_000) as u32);
        }
        if speed > 0 {
            count(&mut self.speeds, in_tens(speed));
        }
    }
}

/// Whether a foe used this skill.
fn was_used(kinds: &BTreeMap<u32, Kind>, skill: &str) -> bool {
    let mut skills = kinds
        .values()
        .flat_map(|kind| &kind.stats)
        .flat_map(|numbers| numbers.skills.values());
    skills.any(|used| used.name.as_deref() == Some(skill))
}

/// What foes create with skills of other names. https://wiki.guildwars.com/wiki/Corrupted_Dragon_Scales and
/// https://wiki.guildwars.com/wiki/Corrupted_Dragon_Spores, both from Kuunavang in Unwaking Waters.
const CREATED: [(&str, &str); 2] = [
    ("Corrupted Scale", "Corrupted Dragon Scales"),
    ("Corrupted Spore", "Corrupted Dragon Spores"),
];

/// Kinds that another foe raised from bodies, such as "Bone Minion" with "Animate Bone Minions", or created otherwise.
fn minions_by_name(kinds: &BTreeMap<u32, Kind>) -> Vec<u32> {
    let minions = kinds.iter().filter(|(_, kind)| {
        kind.name.as_deref().is_some_and(|name| {
            let skill = format!("Animate {name}");
            let created = CREATED.iter().find(|(creature, _)| *creature == name);
            was_used(kinds, &skill)
                || was_used(kinds, &format!("{skill}s"))
                || created.is_some_and(|(_, skill)| was_used(kinds, skill))
        })
    });
    minions.map(|(model, _)| *model).collect()
}

/// Kinds that the game shows as foes, but that carry the name of a skill, such as "Spirit of Recuperation".
fn spirits_by_name(kinds: &BTreeMap<u32, Kind>) -> Vec<u32> {
    let spirits = kinds.iter().filter(|(_, kind)| {
        let name = kind.name.as_deref();
        let skill = match name.and_then(|name| name.strip_prefix("Spirit of ")) {
            // https://wiki.guildwars.com/wiki/Lacerate
            Some("Laceration") => Some("Lacerate"),
            other => other,
        };
        skill.is_some_and(|skill| gw_data::skills::by_name(skill).next().is_some())
    });
    spirits.map(|(model, _)| *model).collect()
}

/// Adds recordings to the database in `home`. What is in it already is not added again. Without `save` nothing is written: it
/// only tells what would change.
pub fn add(home: &Path, recordings: &[PathBuf], save: bool) -> Answer<Added> {
    let mut world = World::open(home)?;
    let mut added = Added::default();
    for (_, read) in joined_stays(recordings) {
        let (stays, met) = match read {
            Ok(found) => found,
            // One bad recording does not keep the others out
            Err(error) => {
                added.left_out.push(error);
                continue;
            }
        };
        for stay in stays {
            world.add(stay, &mut added)?;
        }
        for met in met {
            world.add_met(met, &mut added)?;
        }
    }
    world.finish(added, save)
}

/// Adds only where the party fought and died, and where loot lay: also of recordings that are in the database already, or of which the
/// foes do not belong into it. `save` as in [`add`].
pub fn add_spots(home: &Path, recordings: &[PathBuf], save: bool) -> Answer<Added> {
    let world = World::open(home)?;
    let mut added = Added::default();
    for (_, read) in joined_stays(recordings) {
        match read {
            Ok((_, met)) => {
                for mut met in met {
                    world.add_spots(&mut met, &mut added)?;
                }
            }
            Err(error) => added.left_out.push(error),
        }
    }
    world.finish(added, save)
}

/// Reads all recordings again, after a change in how they are understood. What was written by hand stays. Fails, and changes
/// nothing, if a visit would be lost because its recording is gone or cannot be read. `save` as in [`add`].
pub fn add_again(home: &Path, save: bool) -> Answer<Added> {
    let mut world = World::open(home)?;
    let (mut all, mut all_met) = (Vec::new(), Vec::new());
    for (_, read) in joined_stays(&recordings(home)?) {
        // Some have only the first line, or none
        let (stays, met) = read.unwrap_or_default();
        all.extend(stays);
        all_met.extend(met);
    }
    for file in npcs::read(&world.db, "true", []).said()? {
        let is_there = |id: &String| {
            let mut all = all_met.iter();
            all.any(|met: &Met| met.visit == *id || met.also.contains(id))
        };
        let lost = file.visits.iter().filter(|id| !is_there(id)).count();
        refuse_to_lose(lost, &file.name)?;
    }
    for mut map in maps::read(&world.db, "true", []).said()? {
        let lost = map
            .visits
            .iter()
            .filter(|visit| {
                let is_of =
                    |stay: &Stay| stay.visit.id == visit.id || stay.also.contains(&visit.id);
                !all.iter().any(is_of)
            })
            .count();
        refuse_to_lose(lost, &map.name)?;
        map.groups.clear();
        map.visits.clear();
        map.running.clear();
        world.maps.insert(map.id, map);
    }
    let known = std::mem::take(&mut world.kinds);
    world
        .db
        .execute_batch("DELETE FROM visit; DELETE FROM spawn_group; DELETE FROM seen_foe; DELETE FROM npc; DELETE FROM npc_visit; DELETE FROM door; DELETE FROM animal_visit; DELETE FROM seen_animal; DELETE FROM party_visit; DELETE FROM seen_build; DELETE FROM seen_party_speed; DELETE FROM seen_party_effect; DELETE FROM seen_spirit;")
        .said()?;
    // The others stay, because some runs are known without a visit that would be missed
    for stay in &all {
        for table in ["seen_run", "seen_stay"] {
            let sql = format!("DELETE FROM {table} WHERE recording = ?");
            for id in stay.also.iter().chain([&stay.visit.id]) {
                world.db.execute(&sql, [id]).said()?;
            }
        }
    }
    let mut added = Added::default();
    for stay in all {
        world.add(stay, &mut added)?;
    }
    for met in all_met {
        world.add_met(met, &mut added)?;
    }
    for kind in &mut world.kinds {
        if let Some(known) = known.iter().find(|it| it.model == kind.model) {
            kind.keep_what_was_known(known);
        }
    }
    world.finish(added, save)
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

/// The walkable ground of a map: that of a recording, or else that from the files of the game. With `is_mission` that of the
/// mission with this number, because some have another ground than their outpost.
pub fn ground(home: &Path, map: u32, is_mission: bool) -> Answer<Option<Ground>> {
    match maps::ground(&*db::read(home)?, map).said()? {
        Some(ground) => Ok(Some(ground)),
        None => landscape::ground(home, map, is_mission),
    }
}

/// Whether the mission with this number has another ground than its outpost.
pub fn is_apart(map: u32) -> bool {
    landscape::file_of(map, true) != landscape::file_of(map, false)
}

/// How high the terrain of a map is, or that of the mission with this number. `None` if nobody knows.
pub fn heights(home: &Path, map: u32, is_mission: bool) -> Answer<Option<Heights>> {
    landscape::heights(home, map, is_mission)
}

/// The blocks that stand in the way of the view on a map, or in the mission with this number. `None` if nobody has read them with
/// `mcp props` yet.
pub fn props(home: &Path, map: u32, is_mission: bool) -> Answer<Option<Vec<Vec<BlockSide>>>> {
    landscape::props(home, map, is_mission)
}

/// The levels of the ground of a map that recordings show closed, such as doors.
pub fn doors(home: &Path, map: u32) -> Answer<Vec<u32>> {
    let sql = "SELECT plane FROM door WHERE map = ? ORDER BY plane";
    db::all(&*db::read(home)?, sql, [map], |row| row.get(0)).said()
}

/// Where the resurrection shrines on the ground of a map are, or on that of the mission with this number. Empty if none are known,
/// which does not mean that it has none.
pub fn shrines(home: &Path, map: u32, is_mission: bool) -> Answer<Vec<[i32; 2]>> {
    let Some(file) = landscape::file_of(map, is_mission) else {
        return Ok(Vec::new());
    };
    let sql = "SELECT x, y FROM shrine WHERE landscape = ? ORDER BY x, y";
    db::all(&*db::read(home)?, sql, [file], |row| {
        Ok([row.get(0)?, row.get(1)?])
    })
    .said()
}

/// The campaign a map belongs to, by the wiki. `None` if that is not known.
pub fn campaign(home: &Path, map: u32) -> Answer<Option<String>> {
    let sql =
        "SELECT campaign FROM map JOIN area USING (location) JOIN region ON region.id = region
        WHERE map.id = ? ORDER BY area.id LIMIT 1";
    let found = db::all(&*db::read(home)?, sql, [map], |row| row.get(0)).said()?;
    Ok(found.into_iter().next())
}

/// All maps with recorded ground.
pub(crate) fn recorded_ground(home: &Path) -> Answer<Vec<(u32, Ground)>> {
    let db = db::read(home)?;
    let sql = "SELECT DISTINCT map FROM ground_piece ORDER BY map";
    let maps: Vec<u32> = db::all(&db, sql, [], |row| row.get(0)).said()?;
    let grounds = maps.into_iter().map(|map| {
        let ground = maps::ground(&db, map).said()?;
        Ok((map, ground.unwrap_or_default()))
    });
    grounds.collect()
}

/// All kinds of foes that were recorded, sorted by model.
pub fn kinds(home: &Path) -> Answer<Vec<Kind>> {
    foes::seen(&*db::read(home)?, "true", []).said()
}

/// The foes that the wiki has with this name.
pub fn known_foes(home: &Path, name: &str) -> Answer<Vec<KnownKind>> {
    foes::known(&*db::read(home)?, "name = ?", [name]).said()
}

/// The skills with these numbers of the game.
pub fn skills_by_id(home: &Path, ids: &[u32]) -> Answer<Vec<Skill>> {
    // From the numbers to the skills, because looking at all skills for each question takes much longer
    let which = "id IN (SELECT skill FROM json_each(?1) AS asked JOIN skill_game_id ON game_skill = asked.value \
        UNION SELECT own.id FROM json_each(?1) AS asked JOIN game_skill ON game_skill.id = asked.value \
        JOIN skill AS own ON own.name = substr(game_skill.name, 1, length(game_skill.name) - length(' (monster skill)')) \
        WHERE own.name || ' (monster skill)' = game_skill.name AND own.list = 'monster' \
        AND own.id NOT IN (SELECT skill FROM skill_game_id))";
    db::read(home)?.skills(which, format!("{ids:?}"))
}

/// The skills with this name, first those of players. Capital letters and the marks around shouts make no difference.
pub fn skills_by_name(home: &Path, name: &str) -> Answer<Vec<Skill>> {
    let which = "trim(name, '\"') = trim(?, '\"') COLLATE NOCASE";
    let mut found = db::read(home)?.skills(which, name)?;
    found.sort_by_key(|it| it.list == "monster");
    Ok(found)
}

/// The skills of a kind such as `brawling skill`, also those whose number in the game is not known.
pub fn skills_of_kind(home: &Path, kind: &str) -> Answer<Vec<Skill>> {
    db::read(home)?.skills("kind = ?", kind)
}

/// The skills that the wiki gives the foe with this number in the database.
pub fn skills_of_foe(home: &Path, foe: i64) -> Answer<Vec<Skill>> {
    let which = "id IN (SELECT skill FROM foe_skill WHERE foe = ?)";
    db::read(home)?.skills(which, foe)
}

/// The skills of all foes that the wiki has in areas that can be vanquished, each with the number of foes that have it.
pub fn skills_of_foes(home: &Path) -> Answer<Vec<(Skill, u32)>> {
    let db = db::read(home)?;
    let foes =
        "SELECT f.foe FROM area_foe f JOIN area a ON a.id = f.area WHERE a.vanquish IS NOT NULL";
    let sql = format!(
        "SELECT s.name, count(DISTINCT k.foe) FROM foe_skill k JOIN skill s ON s.id = k.skill
         WHERE k.foe IN ({foes}) GROUP BY s.id"
    );
    let get = |row: &rusqlite::Row| Ok((row.get::<_, String>(0)?, row.get::<_, u32>(1)?));
    let counts: BTreeMap<_, _> = db::all(&db, &sql, [], get).said()?.into_iter().collect();
    let which = format!("id IN (SELECT skill FROM foe_skill WHERE foe IN ({foes}))");
    let found = skills::read(&db, &which, []).said()?;
    let count = |skill: &Skill| counts.get(&skill.name).copied().unwrap_or(0);
    Ok(found
        .into_iter()
        .map(|skill| {
            let foes = count(&skill);
            (skill, foes)
        })
        .collect())
}

/// The weapon spells of ritualists that are not for PvE alone.
pub fn weapon_spells(home: &Path) -> Answer<Vec<Skill>> {
    let which =
        "type LIKE 'weapon spell%' AND list = 'ritualist' AND pve_only = 0 AND kind IS NULL";
    skills::read(&*db::read(home)?, which, []).said()
}

/// The names of what a map is part of: areas, regions and campaigns.
pub fn places_of(home: &Path, map: u32) -> Answer<Vec<String>> {
    let sql = "SELECT l.name FROM map m JOIN location l ON l.id = m.location WHERE m.id = ?1
        UNION SELECT r.name FROM map m JOIN area a ON a.location = m.location JOIN region r ON r.id = a.region WHERE m.id = ?1
        UNION SELECT r.campaign FROM map m JOIN area a ON a.location = m.location JOIN region r ON r.id = a.region
        WHERE m.id = ?1";
    db::all(&*db::read(home)?, sql, [map], |row| row.get(0)).said()
}

/// What the wiki says about the foe with this number in the database.
pub fn known_foe(home: &Path, foe: i64) -> Answer<Option<KnownKind>> {
    let found = foes::known(&*db::read(home)?, "id = ?", [foe]).said()?;
    Ok(found.into_iter().next())
}

/// Ranks of foes that were worked out from recordings: model, level, attribute and rank.
pub fn foe_ranks(home: &Path) -> Answer<Vec<(u32, u8, String, u32)>> {
    let sql = "SELECT seen_foe, level, attribute, rank FROM foe_rank";
    let get = |row: &rusqlite::Row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?));
    db::all(&*db::read(home)?, sql, [], get).said()
}

/// How strong the weapons of foes are, in percent of the usual one of their type: model, level and percent.
pub fn foe_weapons(home: &Path) -> Answer<Vec<(u32, u8, u32)>> {
    let sql = "SELECT seen_foe, level, percent FROM foe_weapon";
    let get = |row: &rusqlite::Row| Ok((row.get(0)?, row.get(1)?, row.get(2)?));
    db::all(&*db::read(home)?, sql, [], get).said()
}

/// From how far some kinds of foes attack, where it is less than their weapon should reach: model and distance.
pub fn foe_reaches(home: &Path) -> Answer<Vec<(u32, u32)>> {
    let sql = "SELECT seen_foe, reach FROM foe_reach";
    db::all(&*db::read(home)?, sql, [], |row| {
        Ok((row.get(0)?, row.get(1)?))
    })
    .said()
}

/// Health of a usual foe of this level in normal mode, and how much more it has in hard mode.
pub fn health_of_level(home: &Path, level: u8) -> Answer<Option<(u32, u32)>> {
    let sql = "SELECT health, more_health_in_hard_mode FROM level WHERE level = ?";
    let get = |row: &rusqlite::Row| Ok((row.get(0)?, row.get(1)?));
    let found = db::all(&*db::read(home)?, sql, [level], get).said()?;
    Ok(found.into_iter().next())
}

/// The level in normal mode of most foes that have this one in hard mode.
pub fn normal_level(home: &Path, hard: u8) -> Answer<Option<u8>> {
    levels::usual_in_other_mode(&*db::read(home)?, (hard, true)).said()
}

/// Which level a foe has in the other mode, if it has this one in hard mode or, with `false`, in normal mode. Several if the wiki has
/// it with several on this map, where a mission and an area can have the same name. None if the wiki knows no foe with that level.
pub fn levels_in_other_mode(
    home: &Path,
    map: u32,
    foe: Option<i64>,
    level: (u8, bool),
    is_mission: bool,
) -> Answer<Vec<u8>> {
    levels::in_other_mode(&*db::read(home)?, (map, is_mission), foe, level).said()
}

/// What the party of the recordings played, the builds that fought longest first.
pub fn builds(home: &Path) -> Answer<Vec<SeenBuild>> {
    party::builds(&*db::read(home)?).said()
}

/// The party of a recording, with the player first, on the map where it fought longest. The recording does not have to be in the database.
pub fn team(home: &Path, recording: &Path) -> Answer<Vec<SeenBuild>> {
    let (_, met) = read_stays(&[recording.to_owned()], party::Party::team_hears)?;
    let basics = basics(home)?;
    let teams = met.into_iter().map(|met| met.party.team(&basics));
    let longest = teams.max_by(|(a, _), (b, _)| a.total_cmp(b));
    let team = longest.filter(|(fought, _)| *fought > 0.0);
    let team = team.map(|(_, team)| team);
    team.ok_or_else(|| at(recording, "nobody fought in it"))
}

/// Where the player of a recording stood when it began on this map.
pub fn came_in_at(recording: &Path, map: u32) -> Answer<Option<(i32, i32)>> {
    let file = File::open(recording).map_err(|error| at(recording, error))?;
    let (mut is_here, mut player) = (false, None);
    for line in BufReader::new(file).lines() {
        let line = line.map_err(|error| at(recording, error))?;
        match serde_json::from_str::<Entry>(&line).map(|entry| entry.what) {
            // A mission has the same number as its outpost
            Ok(What::Map { id, explorable, .. }) => is_here = id == map && explorable,
            Ok(What::Party { members, .. }) => {
                let first = members.iter().find(|it| it.member == 0);
                player = first.and_then(|it| it.agent);
            }
            Ok(What::Places { all }) if is_here => {
                if let Some(place) = all.iter().find(|it| Some(it.a) == player) {
                    return Ok(Some((place.x, place.y)));
                }
            }
            _ => {}
        }
    }
    Ok(None)
}

/// Insignias, runes and parts of weapons, by their names in the original.
pub fn upgrades(home: &Path) -> Answer<BTreeMap<String, Upgrade>> {
    party::upgrades(&*db::read(home)?).said()
}

/// What is held to attack, by names such as `recurve bow`.
pub fn weapons(home: &Path) -> Answer<BTreeMap<String, WeaponNumbers>> {
    party::weapons(&*db::read(home)?).said()
}

/// What every character has by itself.
pub fn basics(home: &Path) -> Answer<Basics> {
    basics::read(&*db::read(home)?).said()
}

/// All kinds of pets, and what they can grow into.
pub fn pets(home: &Path) -> Answer<Pets> {
    pets::read(&*db::read(home)?).said()
}

pub fn consumables(home: &Path) -> Answer<Vec<Consumable>> {
    party::consumables(&*db::read(home)?).said()
}

/// What was seen on a map. `None` if nobody was there.
pub fn map(home: &Path, id: u32) -> Answer<Option<MapSeen>> {
    let found = maps::read(&*db::read(home)?, "map.id = ?", [id]).said()?;
    Ok(found.into_iter().next())
}

/// The maps where groups of foes were recorded, in any mode.
pub fn maps_with_foes(home: &Path) -> Answer<Vec<u32>> {
    let sql = "SELECT DISTINCT map FROM spawn_group ORDER BY map";
    db::all(&*db::read(home)?, sql, [], |row| row.get(0)).said()
}

/// Where foes were seen in hard mode, one place for each, for all maps. Without those that hide or come later: the game counts
/// them only once they are there.
pub fn places_of_foes(home: &Path) -> Answer<BTreeMap<MapId, Vec<Position>>> {
    maps::places_of_foes(&*db::read(home)?).said()
}

/// What the ground of a map does to those on it, and where that is.
pub fn ground_effects(home: &Path, map: u32) -> Answer<Vec<GroundEffect>> {
    ground_effects::of_map(&*db::read(home)?, map).said()
}

/// Effects of the ground that a map has or may have, and nobody knows where.
pub fn missing_ground_effects(home: &Path, map: u32) -> Answer<Vec<String>> {
    ground_effects::missing(&*db::read(home)?, map).said()
}

/// The NPCs of a map. `None` if none were met.
pub fn npcs(home: &Path, map: u32) -> Answer<Option<NpcsOfMap>> {
    let found = npcs::read(&*db::read(home)?, "map.id = ?", [map]).said()?;
    Ok(found.into_iter().next())
}

/// What is known, and what is still missing for a simulation.
pub fn report(home: &Path) -> Answer<String> {
    let db = db::read(home)?;
    let kinds = foes::seen(&db, "true", []).said()?;
    let mut out = String::new();
    for map in maps::read(&db, "true", []).said()? {
        let (id, name) = (map.id, map.name.as_deref().unwrap_or("?"));
        let _ = writeln!(out, "\n{name} ({id}), {} visits", map.visits.len());
        for (mode, is_hard) in [("normal", false), ("hard", true)] {
            let groups: Vec<_> = map.groups.iter().filter(|it| it.hard == is_hard).collect();
            if groups.is_empty() {
                continue;
            }
            let count: usize = groups.iter().map(|it| it.foes.len()).sum();
            let _ = writeln!(
                out,
                "  {mode} mode: {count} foes in {} groups",
                groups.len()
            );
            let models = groups.iter().flat_map(|it| it.kinds.keys());
            let models: BTreeSet<_> = models.map(|(model, _)| *model).collect();
            for kind in kinds.iter().filter(|it| models.contains(&it.model)) {
                let of_map = |it: &&Numbers| (it.map, it.hard) == (map.id, is_hard);
                for numbers in kind.stats.iter().filter(of_map) {
                    let usual = foes::usual_health(&db, numbers).said()?;
                    let usual = usual.filter(|_| !kind.boss);
                    let _ = writeln!(out, "    {}", numbers.line(kind, usual));
                    if let Some(compared) = compare_level(&db, kind, numbers).said()? {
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
    /// The most health without what skills add. Each foe counts once with each value it had, so almost every Mountain Yeti did with
    /// 680 and also with the 1008 of Endure Pain, and one that is weakened or blessed seldom has the same value as another.
    pub fn own_health(&self) -> Option<u32> {
        let most = self.max_health.values().max()?;
        let usual = self.max_health.iter();
        let usual = usual.filter(|(_, count)| **count * 2 > *most);
        usual.filter_map(|(value, _)| value.parse().ok()).min()
    }

    /// Way per second when it runs. Many walk on with the speed of their patrol after a fight began: Kappas mostly had 80, but ran
    /// with 270.
    pub fn running_speed(&self) -> Option<f32> {
        let speeds = self.speed.iter().filter_map(|(speed, count)| {
            let speed: u32 = speed.parse().ok()?;
            (speed > WALKING).then_some((*count, speed))
        });
        speeds.max().map(|(_, speed)| speed as f32)
    }

    /// `usual` is the health that the level should give.
    fn line(&self, kind: &Kind, usual_health: Option<u32>) -> String {
        let name = kind.name.clone().unwrap_or("model".into());
        let mut line = format!(
            "{name} {}, level {}: {} seen",
            kind.model, self.level, self.seen
        );
        let mut missing = Vec::new();
        let from_level = usual_health.map_or(String::new(), |it| format!(" (by its level {it})"));
        let health = self.own_health().map(|it| format!("{it}{from_level}"));
        let speed = self.running_speed().map(|it| it.to_string());
        let mut show = |what: &str, value: Option<&str>| match value {
            Some(value) => line += &format!(", {what} {value}"),
            None => missing.push(what.to_owned()),
        };
        show("health", health.as_deref());
        show("attack time", usual(&self.attack_time));
        show("speed in a fight", speed.as_deref());
        // Many foes never walk around, so nothing is missing without it
        if !self.patrol_speed.is_empty() {
            show("speed on patrol", usual(&self.patrol_speed));
        }
        show("notices at", usual(&self.noticed_at));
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

fn add_counts(old: &mut Counts, new: &Counts) {
    for (value, count) in new {
        *old.entry(value.clone()).or_default() += count;
    }
}

const fn in_tens(speed: u32) -> u32 {
    (speed + 5) / 10 * 10
}

fn at(path: &Path, error: impl std::fmt::Display) -> String {
    format!("{}: {error}", path.display())
}

/// The database, for as long as this program may change it.
struct World {
    db: Connection,
    ground_folder: PathBuf,
    visits_folder: PathBuf,
    /// Those that were read so far, and whether something is new.
    logs: BTreeMap<u32, (Visits, bool)>,
    /// All that were recorded, sorted by model.
    kinds: Vec<Kind>,
    /// Those of which something is new.
    changed: BTreeSet<u32>,
    npcs: Npcs,
    /// Those that were read so far.
    maps: BTreeMap<u32, MapSeen>,
    changed_maps: BTreeSet<u32>,
    new_ground: BTreeSet<u32>,
    /// The maps as they were.
    before: BTreeMap<u32, MapSeen>,
    /// The visits that say nothing about places.
    numbers_only: BTreeSet<String>,
}

impl World {
    fn open(home: &Path) -> Answer<Self> {
        let db = db::change(home)?;
        let before = maps::read(&db, "true", []).said()?;
        let sql = "SELECT recording FROM numbers_only";
        let numbers_only = db::all(&db, sql, [], |row| row.get(0)).said()?;
        Ok(Self {
            kinds: foes::seen(&db, "true", []).said()?,
            db,
            ground_folder: home.join(GROUND_FOLDER),
            visits_folder: home.join(VISITS_FOLDER),
            logs: BTreeMap::new(),
            changed: BTreeSet::new(),
            npcs: Npcs::default(),
            maps: BTreeMap::new(),
            changed_maps: BTreeSet::new(),
            new_ground: BTreeSet::new(),
            before: before.into_iter().map(|map| (map.id, map)).collect(),
            numbers_only: numbers_only.into_iter().collect(),
        })
    }

    fn map(&mut self, id: u32, name: &Option<String>) -> Answer<&mut MapSeen> {
        if !self.maps.contains_key(&id) {
            let found = maps::read(&self.db, "map.id = ?", [id]).said()?;
            let map = found.into_iter().next().unwrap_or(MapSeen {
                id,
                name: name.clone(),
                ..MapSeen::default()
            });
            self.maps.insert(id, map);
        }
        let map = self.maps.get_mut(&id);
        map.ok_or_else(|| "a map was lost".into())
    }

    /// From the file of the map. Older recordings have it in themselves: several can, and it is always the same.
    fn take_ground(&mut self, map: u32, name: Option<&str>, old: Option<&Ground>) -> Answer<()> {
        let file = ground::find(&self.ground_folder, map);
        let file = file.map(|path| ground::read(&path)).transpose()?;
        let known = maps::ground(&self.db, map).said()?;
        let new = match &file {
            // Where somebody has fought, it is not that of the outpost
            Some((_, true)) if known.is_some() && !self.map(map, &None)?.visits.is_empty() => None,
            Some((ground, _)) => Some(ground),
            None => old.filter(|_| known.is_none()),
        };
        // The database has the links in another order than the game
        let sorted = |ground: &Ground| {
            let mut links = ground.links.clone();
            links.sort_unstable();
            links
        };
        // A file from before there were heights says nothing new
        let is_new = |new: &&Ground| {
            known.as_ref().is_none_or(|known| {
                (&new.pieces, sorted(new), &new.exits)
                    != (&known.pieces, sorted(known), &known.exits)
                    || (!new.heights.is_empty() && new.heights != known.heights)
            })
        };
        if let Some(ground) = new.filter(is_new) {
            maps::write_ground(&self.db, map, name, ground).said()?;
            self.new_ground.insert(map);
            // So that it is told, also of a town without foes
            self.map(map, &name.map(str::to_owned))?;
        }
        Ok(())
    }

    /// NPCs that fight for a while, such as two who fight each other for a quest: the wiki knows them only as NPCs. The game
    /// does not need them for a vanquish.
    fn leave_out_npcs(&self, stay: &mut Stay) -> Answer<()> {
        let sql = "SELECT EXISTS (SELECT 1 FROM wiki_npc WHERE name = ?1) AND NOT EXISTS (SELECT 1 FROM foe WHERE name = ?1)";
        let mut npcs = BTreeSet::new();
        for (model, kind) in &stay.kinds {
            let Some(name) = kind.name.as_ref().filter(|_| !kind.is_guess) else {
                continue;
            };
            if db::one::<bool>(&self.db, sql, [name]).said()? == Some(true) {
                npcs.insert(*model);
            }
        }
        stay.kinds.retain(|model, _| !npcs.contains(model));
        stay.spawns.retain(|foe| !npcs.contains(&foe.first.model));
        stay.running.retain(|foe| !npcs.contains(&foe.model));
        Ok(())
    }

    /// Whether the database has only a later part of a stay that several recordings have, from a time when the first one was missing.
    /// The whole would count that part twice.
    fn has_only_part(&self, id: &str, also: &[String]) -> Answer<bool> {
        let is_known = |id: &str| -> Answer<bool> {
            let sql = "SELECT EXISTS (SELECT 1 FROM visit WHERE recording = ?1) OR EXISTS (SELECT 1 FROM npc_visit WHERE recording = ?1)
                OR EXISTS (SELECT 1 FROM party_visit WHERE recording = ?1) OR EXISTS (SELECT 1 FROM seen_stay WHERE recording = ?1)";
            self.db.query_row(sql, [id], |row| row.get(0)).said()
        };
        if also.is_empty() || is_known(id)? {
            return Ok(false);
        }
        also.iter()
            .try_fold(false, |so_far, id| Ok(so_far || is_known(id)?))
    }

    fn add(&mut self, mut stay: Stay, added: &mut Added) -> Answer<()> {
        if self.has_only_part(&stay.visit.id, &stay.also)? {
            let name = stay.name.as_deref().unwrap_or("?");
            added.left_out.push(format!(
                "a stay on {name} of which a later part is in already: it only comes in whole if all is read again"
            ));
            return Ok(());
        }
        self.leave_out_npcs(&mut stay)?;
        self.take_ground(stay.map, stay.name.as_deref(), stay.ground.as_ref())?;
        let name = stay.name.as_deref();
        if !self.logs.contains_key(&stay.map) {
            let found = visits::read(&self.visits_folder, stay.map, name)?;
            self.logs.insert(stay.map, (found, false));
        }
        let (id, hard) = (stay.visit.id.as_str(), stay.visit.hard);
        // Also of a visit that is in the database: its file can have been deleted
        if let Some((log, is_new)) = self.logs.get_mut(&stay.map)
            && log.visits.iter().all(|visit| visit.recording != id)
        {
            *is_new = true;
            log.visits.push(VisitLog {
                recording: id.to_owned(),
                hard,
                way: stay.way.clone(),
                foes: stay.spawns.clone(),
            });
        }
        let map = self.map(stay.map, &stay.name)?;
        if map.visits.iter().any(|visit| visit.id == id) {
            return Ok(());
        }
        let is_known: BTreeSet<_> = map.visits.iter().map(|visit| visit.id.clone()).collect();
        let before: Vec<_> = self
            .logs
            .get(&stay.map)
            .into_iter()
            .flat_map(|(log, _)| &log.visits)
            .filter(|visit| visit.hard == hard && is_known.contains(&visit.recording))
            .map(|visit| visit.way.clone())
            .collect();
        added.visits += 1;
        if self.numbers_only.contains(id) {
            stay.spawns.clear();
            stay.running.clear();
        }
        let map = self.map(stay.map, &stay.name)?;
        added.new_groups += map.add_foes(hard, &stay.way, &before, stay.spawns);
        map.visits.push(stay.visit);
        map.running.extend(stay.running);
        self.changed_maps.insert(stay.map);
        for (model, new) in stay.kinds {
            self.changed.insert(model);
            match self.kinds.iter_mut().find(|kind| kind.model == model) {
                Some(kind) => kind.add(new),
                None => {
                    added.new_kinds += 1;
                    self.kinds.push(new);
                }
            }
        }
        self.kinds.sort_by_key(|kind| kind.model);
        for kind in self.kinds.iter_mut().filter(|kind| kind.foe.is_none()) {
            let fitting = fitting(&self.db, kind).said()?;
            let Some(first) = fitting.first() else {
                continue;
            };
            if fitting.iter().all(|it| it.name == first.name) && kind.name.is_none() {
                kind.name = Some(first.name.clone());
                self.changed.insert(kind.model);
            }
            if fitting.len() == 1 {
                kind.foe = Some(first.id);
                self.changed.insert(kind.model);
            }
        }
        Ok(())
    }

    fn add_met(&mut self, mut met: Met, added: &mut Added) -> Answer<()> {
        if self.has_only_part(&met.visit, &met.also)? {
            return Ok(());
        }
        self.take_ground(met.map, met.name.as_deref(), None)?;
        added.new_doors += maps::add_doors(&self.db, &met).said()?;
        added.parties += usize::from(
            std::mem::take(&mut met.party)
                .add(&self.db, met.map, met.name.as_deref(), &met.visit)
                .said()?,
        );
        added.runs += usize::from(
            std::mem::take(&mut met.haul)
                .add(&self.db, met.map, met.name.as_deref(), &met.visit)
                .said()?,
        );
        self.add_spots(&mut met, added)?;
        if self.numbers_only.contains(&met.visit) {
            return Ok(());
        }
        added.new_animals += met
            .take_animals()
            .add(&self.db, met.map, met.name.as_deref(), &met.visit)
            .said()?;
        added.npcs += self.npcs.add(&self.db, met).said()?;
        Ok(())
    }

    fn add_spots(&self, met: &mut Met, added: &mut Added) -> Answer<()> {
        if self.has_only_part(&met.visit, &met.also)? {
            return Ok(());
        }
        let spots = std::mem::take(&mut met.spots);
        let is_new = spots.add(&self.db, met.map, met.name.as_deref(), &met.visit);
        added.stays += usize::from(is_new.said()?);
        Ok(())
    }

    fn finish(&self, mut added: Added, save: bool) -> Answer<Added> {
        let foes = |map: Option<&MapSeen>| {
            let groups = map.map_or(&[][..], |map| &map.groups);
            let foes: usize = groups.iter().map(|group| group.foes.len()).sum();
            let visits = map.map_or(0, |map| map.visits.len());
            format!(
                "{foes} foes in {} groups from {visits} visits",
                groups.len()
            )
        };
        for (id, map) in &self.maps {
            let ground = self.new_ground.contains(id);
            if !ground && !self.changed_maps.contains(id) {
                continue;
            }
            let known = gw_data::maps::display_name(MapId(*id));
            added.maps.push(format!(
                "{} ({id}): before {}, then {}{}",
                map.name.as_deref().or(known).unwrap_or("?"),
                foes(self.before.get(id)),
                foes(Some(map)),
                if ground { ", new ground" } else { "" }
            ));
        }
        // Also if it is not kept, so that a mistake is told before anybody saves
        self.write()?;
        if save {
            self.keep()?;
        }
        Ok(added)
    }

    /// Nothing of it stays without [`Self::keep`]. The maps last: their places belong to the foes.
    fn write(&self) -> Answer<()> {
        self.npcs.write(&self.db).said()?;
        for kind in self
            .kinds
            .iter()
            .filter(|it| self.changed.contains(&it.model))
        {
            foes::write_seen(&self.db, kind).said()?;
        }
        for map in self
            .maps
            .values()
            .filter(|it| self.changed_maps.contains(&it.id))
        {
            maps::write(&self.db, map).said()?;
        }
        Ok(())
    }

    fn keep(&self) -> Answer<()> {
        for (log, _) in self.logs.values().filter(|(_, is_new)| *is_new) {
            visits::write(&self.visits_folder, log)
                .map_err(|error| format!("{}: {error}", self.visits_folder.display()))?;
        }
        // Without a change the file stays as it is
        match self.db.total_changes() {
            0 => Ok(()),
            _ => db::keep(&self.db),
        }
    }
}

/// `?, ?, ?`, one for each value.
fn places(count: usize) -> String {
    vec!["?"; count].join(", ")
}

/// What the wiki has that can be this kind.
fn fitting(db: &Connection, kind: &Kind) -> db::Sql<Vec<KnownKind>> {
    let maps: BTreeSet<_> = kind
        .stats
        .iter()
        .filter_map(|it| it.map_name.as_ref())
        .collect();
    let mut found = foes::known(db, "model = ?", [kind.model])?;
    if let Some(name) = kind.name.as_ref().filter(|_| !kind.is_guess) {
        if found.is_empty() {
            found = foes::known(db, "model IS NULL AND name = ?", [name])?;
        }
        if found.iter().any(|known| known.is(kind)) {
            found.retain(|known| known.is(kind));
        }
        return Ok(found);
    }
    if found.is_empty() {
        let guessed = "id IN (SELECT foe FROM foe_guess WHERE foe_guess.model = ?)";
        found = foes::known(db, guessed, [kind.model])?;
        if !found.is_empty() {
            return Ok(found);
        }
    }
    if found.is_empty() && !maps.is_empty() {
        let which = format!(
            "model IS NULL AND profession IS ? AND id IN (SELECT foe FROM foe_location \
             JOIN location ON location.id = location WHERE location.name IN ({}))",
            places(maps.len())
        );
        let values =
            std::iter::once(kind.profession.as_ref()).chain(maps.iter().map(|it| Some(*it)));
        found = foes::known(db, &which, params_from_iter(values))?;
        found.retain(|known| known.is(kind));
    }
    // Some pages name an area although the foe is only there for a quest, so those that the area lists count more
    let sql = format!(
        "SELECT foe FROM area_foe JOIN area ON area.id = area JOIN location ON location.id = location \
         WHERE location.name IN ({})",
        places(maps.len())
    );
    let listed: Vec<i64> = db::all(db, &sql, params_from_iter(maps), |row| row.get(0))?;
    if found.iter().any(|known| listed.contains(&known.id)) {
        found.retain(|known| listed.contains(&known.id));
    }
    if let Some(name) = &kind.name
        && found.iter().any(|known| known.name == *name)
    {
        found.retain(|known| known.name == *name);
    }
    Ok(found)
}

/// Whether the wiki has the level that was seen, among the foes of this map and profession.
fn compare_level(db: &Connection, kind: &Kind, seen: &Numbers) -> db::Sql<Option<String>> {
    let sql = "SELECT DISTINCT foe.name, iif(?1, hard, normal) FROM foe JOIN foe_level ON foe_level.foe = foe.id \
               JOIN foe_location ON foe_location.foe = foe.id JOIN location ON location.id = location \
               WHERE location.name = ?2 AND iif(?1, hard, normal) IS NOT NULL AND CASE \
               WHEN model IS NOT NULL THEN model = ?3 WHEN ?4 IS NOT NULL THEN foe.name = ?4 ELSE profession = ?5 END \
               ORDER BY 1, 2";
    let values = (
        seen.hard,
        &seen.map_name,
        kind.model,
        &kind.name,
        &kind.profession,
    );
    let levels = db::all(db, sql, values, |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, u8>(1)?))
    })?;
    if levels.is_empty() {
        return Ok(None);
    }
    if levels.iter().any(|(_, level)| *level == seen.level) {
        return Ok(Some(format!("Level {} is what the wiki says", seen.level)));
    }
    let texts = levels
        .iter()
        .map(|(name, level)| format!("{name} level {level}"));
    let texts = texts.collect::<Vec<_>>().join(", ");
    Ok(Some(format!(
        "LEVEL {} IS NOT WHAT THE WIKI SAYS: {texts}",
        seen.level
    )))
}

fn distance(one: Point, other: Point) -> f32 {
    ((one.0 - other.0) as f32).hypot((one.1 - other.1) as f32)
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
                    .is_some_and(|map| self.maps.iter().any(|it| it.eq_ignore_ascii_case(map)));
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
            is_guess: name_of(model).is_none(),
            name: name_of(model),
            profession: None,
            secondary: None,
            boss: false,
            foe: None,
            stats: Vec::new(),
        }
    }

    /// Which foe of the wiki it is can be written by hand, such as that of a Kappa, because the wiki has five of them.
    fn keep_what_was_known(&mut self, before: &Self) {
        let is_better = self.foe.is_none() || self.is_guess && !before.is_guess;
        let is_the_same = self.is_guess || self.name == before.name;
        if before.foe.is_some() && is_better && is_the_same {
            self.name.clone_from(&before.name);
            self.foe = before.foe;
            self.is_guess &= before.is_guess;
        }
        // The game gives some kinds another name on another map. The one that is known can be from somebody, too
        if self.foe.is_some() && self.foe == before.foe && !before.is_guess {
            self.name = before.name.clone().or(self.name.take());
        }
    }

    fn add(&mut self, new: Self) {
        if self.is_guess && !new.is_guess {
            self.is_guess = false;
            self.name = new.name;
            // It can be another one than the guess
            self.foe = None;
        }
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

    fn add(&mut self, mut new: Self) {
        self.seen += new.seen;
        self.died += new.died;
        let new_counts = new.measures_mut().map(|(_, counts)| std::mem::take(counts));
        let counts = self.measures_mut().map(|(_, counts)| counts);
        for (old, new) in counts.into_iter().zip(new_counts) {
            for (value, count) in new {
                *old.entry(value).or_default() += count;
            }
        }
        for (items, count) in new.holds {
            *self.holds.entry(items).or_default() += count;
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

/// What one recording has, or several of one stay.
type Read = (Vec<Stay>, Vec<Met>);

/// The stays of each recording. Somebody can start the bot again on the map where it stopped, and then the next recording goes on with
/// the same stay: it comes together with the one before, as if it were one. They have to be in the order in which they were made.
fn joined_stays(recordings: &[PathBuf]) -> Vec<(&PathBuf, Answer<Read>)> {
    let mut all = Vec::new();
    let mut left = recordings;
    while let Some(first) = left.first() {
        let goes_on = |two: &[PathBuf]| {
            let last = last_map(&two[0]);
            last.zip(first_map(&two[1]))
                .is_some_and(|((before, ended), next)| next.goes_on_from(&before, ended))
        };
        let count = 1 + left.windows(2).take_while(|two| goes_on(two)).count();
        let (these, others) = left.split_at(count);
        all.push((first, read_stays(these, |_| true)));
        left = others;
    }
    all
}

/// A map in a recording. Times are in milliseconds since 1970.
struct Came {
    map: u32,
    explorable: bool,
    /// When the player came there.
    at: u64,
    /// When the recording says so.
    seen: u64,
}

impl Came {
    /// Nothing of older recordings, which do not say how long the player had been there.
    fn of(clock: u64, line: &str) -> Option<Self> {
        if kind_of(line) != Some("map") {
            return None;
        }
        let Entry { t, what } = serde_json::from_str(line).ok()?;
        let What::Map {
            id,
            explorable,
            since,
            ..
        } = what
        else {
            return None;
        };
        let seen = clock + t;
        Some(Self {
            map: id,
            explorable,
            at: seen.saturating_sub(since?),
            seen,
        })
    }

    /// Two clients that play together are on one map at the same time, and their recordings are not one after the other.
    fn goes_on_from(&self, before: &Self, ended: u64) -> bool {
        self.explorable
            && self.map == before.map
            && self.at.abs_diff(before.at) <= SAME_CLOCK
            && self.seen > ended + SAME_CLOCK
    }
}

fn first_map(recording: &Path) -> Option<Came> {
    let (clock, mut lines) = lines_of(recording)?;
    lines.find_map(|line| Came::of(clock, &line))
}

/// With when the recording ended.
fn last_map(recording: &Path) -> Option<(Came, u64)> {
    let (clock, lines) = lines_of(recording)?;
    let (mut last, mut ended) = (None, clock);
    for line in lines {
        last = Came::of(clock, &line).or(last);
        ended = time_of(&line).map_or(ended, |t| clock + t);
    }
    Some((last?, ended))
}

/// The lines after the first one, and when the recording began.
fn lines_of(recording: &Path) -> Option<(u64, impl Iterator<Item = String>)> {
    let mut lines = BufReader::new(File::open(recording).ok()?).lines();
    let clock = clock_of(&lines.next()?.ok()?)?;
    Some((clock, lines.map_while(Result::ok)))
}

/// When a recording began, by its first line. `None` if it is no recording of this version.
fn clock_of(first: &str) -> Option<u64> {
    match serde_json::from_str::<Entry>(first).ok()?.what {
        What::Start {
            version: 1, clock, ..
        } => Some(clock),
        _ => None,
    }
}

/// The stays in explorable areas of which the mode is known, and the NPCs of all stays, from one recording or from several of one stay.
/// Lines that cannot be read are left out: the last one can be cut off. Only with the kinds of lines for which `counts` says yes, because
/// it takes long to understand them all.
fn read_stays(recordings: &[PathBuf], counts: fn(&str) -> bool) -> Answer<Read> {
    let mut done = Vec::new();
    let mut open: Option<Stay> = None;
    let mut met: Vec<Met> = Vec::new();
    let mut clock_of_map = None;
    let mut is_between = false;
    // When a cutscene brought the party elsewhere, and what came after it. It only counts once the party hurts
    // somebody there: what the scene at the end of a mission shows does not belong to the map
    let mut brought: Option<(u64, Vec<(u64, What)>)> = None;
    let mut began = None;
    for recording in recordings {
        let file = File::open(recording).map_err(|error| at(recording, error))?;
        let mut lines = BufReader::new(file).lines();
        let first = lines.next().and_then(Result::ok).unwrap_or_default();
        let clock =
            clock_of(&first).ok_or_else(|| at(recording, "it is no recording of this version"))?;
        // The times of all of them count from the beginning of the first one
        let later = clock.saturating_sub(*began.get_or_insert(clock));
        let mut goes_on = open.is_some();
        for line in lines {
            let line = line.map_err(|error| at(recording, error))?;
            if kind_of(&line).is_some_and(|kind| !counts(kind)) {
                continue;
            }
            let Ok(Entry { t, what }) = serde_json::from_str::<Entry>(&line) else {
                continue;
            };
            let t = t + later;
            if let What::Map {
                id,
                name,
                explorable,
                since,
            } = what
            {
                if std::mem::take(&mut goes_on)
                    && let Some(stay) = &mut open
                {
                    // Everybody is told of anew, under the same numbers
                    brought = None;
                    stay.is_brought(t);
                    let visit = visit_of(clock, t - later);
                    stay.also.push(visit.clone());
                    if let Some(met) = met.last_mut() {
                        met.also.push(visit);
                    }
                    clock_of_map = since.map(|since| (t, since));
                    continue;
                }
                let is_same_clock = is_loading(clock_of_map, t, since);
                if explorable && is_same_clock && open.as_ref().is_some_and(|stay| stay.map == id) {
                    brought = Some((t, Vec::new()));
                    continue;
                }
                brought = None;
                if open.is_some()
                    && let Some(met) = met.last_mut()
                {
                    met.ends(t);
                }
                done.extend(open.take());
                is_between = is_same_clock;
                clock_of_map = since.map(|since| (t, since));
                if is_between {
                    continue;
                }
                let name =
                    name.or_else(|| gw_data::maps::display_name(MapId(id)).map(str::to_owned));
                // Older recordings do not say it
                let since = since.unwrap_or_default();
                let visit = visit_of(clock, t - later);
                met.push(Met::new(id, name.clone(), visit.clone(), t));
                open = explorable.then(|| Stay::new(id, name, visit, t, since));
                continue;
            }
            if is_between {
                continue;
            }
            let mut heard = vec![(t, what)];
            if let Some((at, before)) = &mut brought {
                let party = open.as_ref().map(|stay| &stay.party);
                let fights = matches!(heard.last(), Some((_, What::Hit { by, part, .. }))
                    if *part < 0.0 && party.is_some_and(|party| party.contains(by)));
                before.append(&mut heard);
                if !fights {
                    continue;
                }
                if let Some(stay) = &mut open {
                    stay.is_brought(*at);
                }
                heard = std::mem::take(before);
                brought = None;
            }
            for (t, what) in heard {
                if let Some(met) = met.last_mut() {
                    met.hears(t, &what);
                }
                if let Some(stay) = &mut open {
                    stay.ended = t;
                    stay.hears(t, what);
                }
            }
        }
    }
    done.extend(open);
    done.retain_mut(Stay::close);
    Ok((done, met))
}

/// The name of a visit in the database, by the recording and the time in it.
fn visit_of(clock: u64, t: u64) -> String {
    hash(&format!("{clock} {t}"))
}

/// When a line was written, in milliseconds since the recording began, if it begins as the recorder writes it.
fn time_of(line: &str) -> Option<u64> {
    let after = line.strip_prefix("{\"t\":")?;
    after.split(',').next()?.parse().ok()
}

/// What a line is, if it begins as the recorder writes it: with the time and then this.
fn kind_of(line: &str) -> Option<&str> {
    let after_time = line.strip_prefix("{\"t\":")?;
    let after_time = after_time.trim_start_matches(|it: char| it.is_ascii_digit());
    let (kind, _) = after_time.strip_prefix(",\"is\":\"")?.split_once('"')?;
    Some(kind)
}

/// While a map loads, the game already has its number, but still the clock and everybody of the map before. That one began at
/// `before`, with the time in the recording and how long the map had been there.
fn is_loading(before: Option<(u64, u64)>, t: u64, since: Option<u64>) -> bool {
    let (Some((began, was)), Some(since)) = (before, since) else {
        return false;
    };
    since.abs_diff(was + t.saturating_sub(began)) <= SAME_CLOCK
}

impl Stay {
    fn new(map: u32, name: Option<String>, id: String, began: u64, since: u64) -> Self {
        Self {
            map,
            name,
            visit: Visit { id, hard: false },
            also: Vec::new(),
            way: Vec::new(),
            is_hard: None,
            began,
            ended: began,
            since,
            me: None,
            party: BTreeSet::new(),
            places: BTreeMap::new(),
            in_sight: BTreeMap::new(),
            summoned: BTreeMap::new(),
            has_stats: false,
            animals: BTreeSet::new(),
            all: BTreeSet::new(),
            dead: BTreeSet::new(),
            spawns: Vec::new(),
            running: Vec::new(),
            spawn_of: BTreeMap::new(),
            near: BTreeSet::new(),
            last_death: None,
            jumped: None,
            kinds: BTreeMap::new(),
            spirits: BTreeSet::new(),
            walkers: BTreeSet::new(),
            ground: None,
        }
    }

    /// A cutscene of a mission has brought the party to another place of the same map, such as to the bosses of Sunjiang District.
    /// Everybody is told of anew, under the same numbers.
    fn is_brought(&mut self, t: u64) {
        self.in_sight.clear();
        self.places.clear();
        self.summoned.clear();
        self.jumped = Some(t);
    }

    /// Whether it is good for anything. The last moment of a stay that began before the recording is
    /// not: the recording before has that stay already.
    fn close(&mut self) -> bool {
        if self.since > ARRIVING && self.ended - self.began < MOMENT {
            return false;
        }
        let Some(is_hard) = self.is_hard else {
            return false;
        };
        self.visit.hard = is_hard;
        // A ritualist makes them in a fight, so they have no place on the map
        self.spirits.extend(spirits_by_name(&self.kinds));
        // At the exit of Bukdek Byway stands a friend of the kind of 18 foes, whom the game shows as a spirit
        self.spirits.retain(|model| !self.walkers.contains(model));
        self.kinds.retain(|model, _| !self.spirits.contains(model));
        self.spawns
            .retain(|foe| !self.spirits.contains(&foe.first.model));
        self.running
            .retain(|foe| !self.spirits.contains(&foe.model));
        // The same for minions, but their numbers are worth keeping
        let minions = minions_by_name(&self.kinds);
        self.spawns
            .retain(|foe| !minions.contains(&foe.first.model));
        self.running.retain(|foe| !minions.contains(&foe.model));
        for kind in self.kinds.values_mut() {
            for numbers in &mut kind.stats {
                numbers.hard = is_hard;
            }
        }
        !self.way.is_empty()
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
                self.summoned.remove(&agent);
                match side {
                    Side::Me => {
                        self.me = Some(agent);
                        self.party.insert(agent);
                    }
                    Side::Hero | Side::Party => {
                        self.party.insert(agent);
                    }
                    Side::Animal => {
                        self.animals.insert((agent, model));
                    }
                    Side::Foe if self.animals.contains(&(agent, model)) => {}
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
                    // Some do not attack, such as those of a ranger, and the game can have the same one as a foe
                    Side::Spirit => {
                        self.spirits.insert(model);
                        self.summoned.insert(agent, Summoned::spirit(level));
                    }
                    Side::Minion => {
                        self.summoned.insert(agent, Summoned::minion(level));
                    }
                    Side::Npc => {}
                }
            }
            What::Name { agent, name } => {
                let foe = self.in_sight.get(&agent);
                if let Some(kind) = foe.and_then(|foe| self.kinds.get_mut(&foe.kind.0)) {
                    kind.name = Some(name);
                    kind.is_guess = false;
                }
            }
            What::Stats { agent, stats } => self.hears_stats(agent, stats),
            What::FoeHolds { agent, items, .. } => {
                if let Some(foe) = self.in_sight.get_mut(&agent)
                    && foe.counted.insert("holds".into())
                {
                    let kind = foe.kind;
                    let mut items: Vec<_> = items.into_iter().map(Held::from).collect();
                    items.sort_unstable();
                    *self.numbers(kind).holds.entry(items).or_default() += 1;
                }
            }
            What::Hit {
                agent,
                by,
                id,
                part,
                points,
                ..
            } => self.hears_hit((agent, by), id, part, points),
            What::Told {
                agent,
                target,
                id,
                value,
                ..
            } => match id {
                FightMessage::ATTACK_STARTED => self.begins(agent, target, true),
                // Onslaught and others with a very short time to cast are over before a look can see them
                FightMessage::INSTANT_SKILL
                | FightMessage::ATTACK_SKILL_STARTED
                | FightMessage::SKILL_STARTED => {
                    let skill = value as u32;
                    let info = gw_data::skills::info(SkillId(skill));
                    let name = info.map(|skill| skill.name.to_owned());
                    let is_attack = id == FightMessage::ATTACK_SKILL_STARTED;
                    self.begins(agent, target.filter(|_| is_attack), false);
                    self.hears_cast(t, agent, (skill, name), TWICE);
                }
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
            What::Casts { agent, skill, name } => {
                self.hears_cast(t, agent, (skill, name), LATE_LOOK);
            }
            What::Died { agent } => {
                if let Some(foe) = self.in_sight.get_mut(&agent)
                    && !foe.is_dead
                {
                    foe.is_dead = true;
                    self.dead.insert((agent, foe.kind.0));
                    // One that was dead when it came into sight has no place yet
                    let (kind, was_alive) = (foe.kind, foe.is_placed);
                    let place = self.places.get(&agent).filter(|_| was_alive);
                    let who = (agent, kind.0);
                    let spawn = self.spawn_of.get(&who).and_then(|it| self.spawns.get(*it));
                    if let (Some(place), Some(spawn)) = (place, spawn) {
                        self.last_death = Some((t, (place.x, place.y), spawn.first.wave));
                    }
                    if was_alive {
                        self.numbers(kind).died += 1;
                    }
                }
            }
            What::Places { all } => self.hears_places(t, all),
            What::Gone { agents } => {
                for agent in agents {
                    self.summoned.remove(&agent);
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

    /// Nobody uses the same skill again within `soon`.
    fn hears_cast(&mut self, t: u64, agent: u32, (skill, name): (u32, Option<String>), soon: u64) {
        let Some(foe) = self.in_sight.get_mut(&agent) else {
            return;
        };
        // Some without casting time are told of twice. The time stays that of the beginning
        let before = foe.used.get(&skill).copied();
        if before.is_some_and(|before| t - before < soon) {
            return;
        }
        foe.used.insert(skill, t);
        let kind = foe.kind;
        if name
            .as_deref()
            .is_some_and(|name| name.contains(SPIRIT_ATTACK))
        {
            self.spirits.insert(kind.0);
        }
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
                let before = self.places.get(&place.a);
                if before.is_some_and(|before| distance((before.x, before.y), point) >= JUMP) {
                    self.jumped = Some(t);
                }
                let last = self.way.last();
                if last.is_none_or(|last| distance(*last, point) >= WAY_POINT) {
                    self.way.push(point);
                }
            }
            self.places.insert(place.a, place);
        }
        // Only those that moved are in the line
        for foe in self
            .in_sight
            .values()
            .filter(|foe| foe.is_placed && !foe.is_disturbed)
        {
            if let Some(spawn) = foe.spawn.and_then(|index| self.spawns.get_mut(index)) {
                spawn.watched = spawn
                    .watched
                    .max((t.saturating_sub(foe.placed_at) / 1_000) as u32);
            }
        }
        let me = self.me.and_then(|me| self.places.get(&me)).copied();
        let mut noticed: Vec<(f32, KindId, Point)> = Vec::new();
        for place in others {
            let Some(foe) = self.in_sight.get_mut(&place.a) else {
                continue;
            };
            if !place.is_on_map() {
                continue;
            }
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
            if place.v > 0 {
                self.walkers.insert(kind.0);
            }
            let is_quick = place.v > WALKING;
            let is_after_us =
                (away <= range::SPIRIT && (place.f || is_quick)) || (place.f && is_quick);
            let is_running = is_quick && !is_after_us;
            let is_far = me.is_none_or(|me| distance((me.x, me.y), here) >= EDGE_OF_SIGHT);
            let who = (place.a, kind.0);
            // Alive again after it was out of sight: another one with the same number
            let is_other = !foe.is_placed && self.dead.remove(&who) && !foe.is_new;
            if is_other {
                foe.is_new = true;
                self.near.remove(&who);
            }
            if !std::mem::replace(&mut foe.is_placed, true) {
                foe.placed_at = t;
                let has_jumped = self.jumped.is_some_and(|jump| t - jump <= ARRIVING);
                let is_arriving = self.since + (t - self.began) <= ARRIVING || has_jumped;
                // Without the beginning nobody knows whether it was here before. Some are seen for a moment from far away, and
                // then hide until somebody comes near
                let appeared = !is_arriving
                    && !is_far
                    && t - self.began > ARRIVING
                    && !self.near.contains(&who);
                // One that comes running to a fight says nothing about its place. In the first look some that stand look as
                // if they fought though nobody is near them: 7 foes in two visits of Raisu Palace, 4,478 to 5,005 away
                let fights = place.f && (t - self.began > ARRIVING || away <= range::SPIRIT);
                let is_at_home = !fights && !is_quick && place.hp == 100;
                foe.spawn = self.spawn_of.get(&who).copied().filter(|_| !foe.is_new);
                let follows = self.last_death.filter(|(died, at, _)| {
                    appeared && t - died <= NEXT_WAVE && distance(*at, here) <= SAME_FIGHT
                });
                let first = Spawn {
                    model: kind.0,
                    name: name_of(kind.0),
                    level: kind.1,
                    x: place.x,
                    y: place.y,
                    plane: place.p,
                    looks: place.r,
                    walking: place.v > 0,
                    appeared,
                    player: me.filter(|_| appeared).map(|me| (me.x, me.y)),
                    wave: follows.map_or(0, |(_, _, wave)| wave + 1),
                };
                if appeared || (foe.is_new && is_at_home) {
                    let place = foe.spawn.unwrap_or(self.spawns.len());
                    foe.spawn = Some(place);
                    self.spawn_of.insert(who, place);
                    let log = FoeLog::new(first, t);
                    match self.spawns.get_mut(place) {
                        Some(before) => *before = log,
                        None => self.spawns.push(log),
                    }
                } else if foe.is_new {
                    self.running.push(Running {
                        visit: self.visit.id.clone(),
                        model: kind.0,
                        level: kind.1,
                        x: place.x,
                        y: place.y,
                        plane: place.p,
                    });
                    if is_running && place.hp == 100 {
                        foe.run = Some(Run::new(t, Some(first)));
                    } else if place.f && !is_after_us && place.hp == 100 {
                        foe.used_a_skill = Some(first);
                    }
                } else {
                    // Only its first way counts
                    foe.spawn = None;
                }
            }
            if !is_far {
                self.near.insert(who);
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
            if foe.is_disturbed {
                foe.run = None;
            } else if is_running && foe.run.is_none() {
                foe.run = Some(Run::new(t, None));
            }
            // Some keep up spirits and preparations while nobody is there, also when they come into sight later. If it stands there in
            // peace afterwards, that is its place
            let is_over = !place.f || is_quick || foe.is_disturbed;
            if let Some(first) = foe.used_a_skill.take_if(|_| is_over)
                && !foe.is_disturbed
                && !is_quick
                && distance((first.x, first.y), here) <= STEP
            {
                let place = (first.model, first.x, first.y);
                self.running.retain(|it| (it.model, it.x, it.y) != place);
                foe.spawn = Some(self.spawns.len());
                self.spawn_of.insert(who, self.spawns.len());
                self.spawns.push(FoeLog::new(first, foe.placed_at));
            }
            let is_patrol = |run: &mut Run| !is_running || t - run.since >= QUIET_RUN;
            if let Some(run) = foe.run.take_if(is_patrol) {
                if let Some(first) = run.first {
                    let place = (first.model, first.x, first.y);
                    self.running.retain(|it| (it.model, it.x, it.y) != place);
                    foe.spawn = Some(self.spawns.len());
                    self.spawn_of.insert(who, self.spawns.len());
                    self.spawns.push(FoeLog::new(first, foe.placed_at));
                }
                if let Some(spawn) = foe.spawn.and_then(|index| self.spawns.get_mut(index)) {
                    for (then, point, speed) in run.looks {
                        spawn.goes(then, point, speed);
                    }
                }
            }
            if let Some(run) = &mut foe.run {
                run.looks.push((t, here, place.v));
            } else if !foe.is_disturbed
                && let Some(spawn) = foe.spawn.and_then(|index| self.spawns.get_mut(index))
            {
                spawn.goes(t, here, place.v);
            }
            let is_disturbed = foe.is_disturbed;
            let runs = foe.run.is_some();
            let last = foe.last_look.replace((t, here));
            if is_other {
                self.numbers(kind).seen += 1;
            }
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
                let speeds = match is_disturbed || runs {
                    true => &mut numbers.speed,
                    false => &mut numbers.patrol_speed,
                };
                count(speeds, in_tens(speed));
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
