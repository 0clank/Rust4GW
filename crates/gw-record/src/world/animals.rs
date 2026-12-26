//! The tables about animals that can be tamed: where they were seen.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use gw_core::range;
use rusqlite::Connection;

use super::db::{self, Sql, all, one, put};
use super::{Point, distance};
use crate::entry::{Side, What};

/// An animal of the same kind this close to where one stood in another visit is the same one. They walk around.
const SAME_PLACE: f32 = range::EARSHOT;
/// A pet appears where its master stands. In Unwaking Waters, Hector stood exactly where Aurora did.
const AT_MASTER: f32 = 50.0;

/// The animals of one stay on a map.
#[derive(Default)]
pub(super) struct Animals {
    /// By agent and model: one that comes back into sight is not a new one.
    all: BTreeMap<(u32, u32), Animal>,
    /// The model of each agent now.
    models: BTreeMap<u32, u32>,
}

struct Animal {
    level: u8,
    name: Option<String>,
    /// Where it was first seen alive, and the level it stands on.
    place: Option<(Point, u32)>,
}

impl Animals {
    pub fn hears(&mut self, what: &What) {
        match what {
            What::Seen {
                agent,
                side,
                model,
                level,
                ..
            } => {
                if *side != Side::Animal {
                    // Its number belongs to somebody else now, or somebody has tamed it
                    self.models.remove(agent);
                    return;
                }
                self.models.insert(*agent, *model);
                self.all.entry((*agent, *model)).or_insert(Animal {
                    level: *level,
                    name: None,
                    place: None,
                });
            }
            What::Name { agent, name } => {
                if let Some(animal) = self.animal(*agent) {
                    animal.name = Some(name.clone());
                }
            }
            What::Places { all } => {
                for place in all.iter().filter(|place| place.hp > 0 && place.is_on_map()) {
                    if let Some(animal) = self.animal(place.a) {
                        animal.place.get_or_insert(((place.x, place.y), place.p));
                    }
                }
            }
            _ => {}
        }
    }

    fn animal(&mut self, agent: u32) -> Option<&mut Animal> {
        let model = *self.models.get(&agent)?;
        self.all.get_mut(&(agent, model))
    }

    /// Nobody can tame the pet of somebody else, and it is only there with its master.
    pub fn leave_out_pets_of(&mut self, master: Point) {
        self.all.retain(|_, animal| {
            let place = animal.place;
            place.is_none_or(|(place, _)| distance(place, master) > AT_MASTER)
        });
    }

    /// Gives how many are new. A stay that is in already is not added again.
    pub fn add(self, db: &Connection, map: u32, name: Option<&str>, visit: &str) -> Sql<usize> {
        let placed = self
            .all
            .into_iter()
            .filter_map(|((_, model), animal)| Some((model, animal.place?, animal)));
        let placed: Vec<_> = placed.collect();
        let sql = "SELECT 1 FROM animal_visit WHERE recording = ?";
        if placed.is_empty() || one::<i64>(db, sql, [visit])?.is_some() {
            return Ok(0);
        }
        db::map(db, map, name)?;
        put(db, "INSERT INTO animal_visit VALUES (?, ?)", (visit, map))?;
        let sql = "SELECT id, model, x, y FROM seen_animal WHERE map = ? ORDER BY id";
        let mut before: Vec<(i64, u32, Point)> = all(db, sql, [map], |row| {
            Ok((row.get(0)?, row.get(1)?, (row.get(2)?, row.get(3)?)))
        })?;
        let mut new = 0;
        for (model, (at, plane), animal) in placed {
            let away = |index: &usize| distance(before[*index].2, at);
            let same = (0..before.len()).filter(|&index| before[index].1 == model);
            let same = same.filter(|index| away(index) <= SAME_PLACE);
            // Two that were seen in one visit are two
            match same.min_by(|one, other| away(one).total_cmp(&away(other))) {
                Some(index) => {
                    let (id, ..) = before.swap_remove(index);
                    let sql = "UPDATE seen_animal SET seen = seen + 1, name = coalesce(?, name) WHERE id = ?";
                    put(db, sql, (animal.name, id))?;
                }
                None => {
                    let sql = "INSERT INTO seen_animal (map, name, model, level, x, y, plane, seen) VALUES (?, ?, ?, ?, ?, ?, ?, 1)";
                    let values = (map, animal.name, model, animal.level, at.0, at.1, plane);
                    put(db, sql, values)?;
                    new += 1;
                }
            }
        }
        Ok(new)
    }
}

/// The recorded animals of a map, one line for each. Empty if that is nothing.
pub(super) fn tell(db: &Connection, map: u32) -> Sql<String> {
    let mut out = String::new();
    let sql = "SELECT coalesce(name, 'model ' || model), tameable IS NOT NULL, level, x, y, seen, visits FROM animal_on_map \
               WHERE map = ? ORDER BY 1, x, y";
    let seen = all(db, sql, [map], |row| {
        let kind = match row.get(1)? {
            true => "can be tamed",
            false => "not known as tameable",
        };
        Ok(format!(
            "  {} level {} at {}, {}: {kind}, seen in {} of {} visits",
            row.get::<_, String>(0)?,
            row.get::<_, u8>(2)?,
            row.get::<_, i32>(3)?,
            row.get::<_, i32>(4)?,
            row.get::<_, u32>(5)?,
            row.get::<_, u32>(6)?,
        ))
    })?;
    if !seen.is_empty() {
        let _ = writeln!(out, "{} animals\n{}", seen.len(), seen.join("\n"));
    }
    Ok(out)
}
