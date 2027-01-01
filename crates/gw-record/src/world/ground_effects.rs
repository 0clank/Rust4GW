//! What the ground of a map does to those who are on it, such as ice, water or gas.

use rusqlite::Connection;

use super::db::{Sql, all};

/// A kind of ground that has places on a map.
#[derive(Clone, Debug, PartialEq)]
pub struct GroundEffect {
    /// The effect, as the game numbers it.
    pub effect: u32,
    pub name: String,
    /// Seconds after it was given the last time. `None`: it ends when one leaves the place.
    pub lasts: Option<f32>,
    /// It is only given each time so many seconds have passed. `None`: all the time.
    pub every: Option<f32>,
    /// Then the time until it is given again is anything between these two.
    pub every_at_most: Option<f32>,
    /// What it does happens so many seconds after it was given, wherever that one is then. `None`: at once.
    pub after: Option<f32>,
    /// So many of those who are there get it each time.
    pub percent: u32,
    /// Seconds for which it works, and for which it then does nothing. `None`: it never rests.
    pub rests: Option<(f32, f32)>,
    /// Not to somebody who moves at that moment.
    pub only_standing: bool,
    /// `all`, `party`, `party and pets` or `no minions`.
    pub for_whom: String,
    /// Not for foes.
    pub spares_foes: bool,
    pub does: Vec<GroundDoes>,
    pub places: Vec<GroundPlace>,
}

/// In the same words as [`super::Effect`].
#[derive(Clone, Debug, PartialEq)]
pub struct GroundDoes {
    pub what: String,
    pub amount: f32,
    pub of: Option<String>,
    pub starts_on: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GroundPlace {
    Circle {
        x: f32,
        y: f32,
        radius: f32,
    },
    /// All terrain between these heights, and only what can be reached from a point without leaving them, if there is one.
    Heights {
        from: Option<(f32, f32)>,
        low: Option<f32>,
        high: Option<f32>,
    },
}

pub(super) fn of_map(db: &Connection, map: u32) -> Sql<Vec<GroundEffect>> {
    let sql = "SELECT game_skill, name, lasts, every, only_standing, for_whom, works, rests, spares_foes, every_at_most, \
               after, percent \
               FROM ground_effect JOIN game_skill ON game_skill.id = game_skill \
               WHERE game_skill IN (SELECT game_skill FROM ground_effect_place WHERE map = ?) ORDER BY game_skill";
    let mut found = all(db, sql, [map], |row| {
        Ok(GroundEffect {
            effect: row.get(0)?,
            name: row.get(1)?,
            lasts: row.get(2)?,
            every: row.get(3)?,
            every_at_most: row.get(9)?,
            after: row.get(10)?,
            percent: row.get(11)?,
            rests: row
                .get::<_, Option<f32>>(6)?
                .zip(row.get::<_, Option<f32>>(7)?),
            only_standing: row.get(4)?,
            for_whom: row.get(5)?,
            spares_foes: row.get(8)?,
            does: Vec::new(),
            places: Vec::new(),
        })
    })?;
    for effect in &mut found {
        let sql = "SELECT what, amount, of, starts_on FROM ground_effect_does WHERE game_skill = ? ORDER BY place";
        effect.does = all(db, sql, [effect.effect], |row| {
            Ok(GroundDoes {
                what: row.get(0)?,
                amount: row.get(1)?,
                of: row.get(2)?,
                starts_on: row.get(3)?,
            })
        })?;
        let sql = "SELECT x, y, radius, low, high FROM ground_effect_place WHERE map = ? AND game_skill = ? ORDER BY id";
        effect.places = all(db, sql, [map, effect.effect], |row| {
            let (x, y): (Option<f32>, Option<f32>) = (row.get(0)?, row.get(1)?);
            let from = x.zip(y);
            Ok(match (from, row.get(2)?) {
                (Some((x, y)), Some(radius)) => GroundPlace::Circle { x, y, radius },
                _ => GroundPlace::Heights {
                    from,
                    low: row.get(3)?,
                    high: row.get(4)?,
                },
            })
        })?;
    }
    Ok(found)
}

pub(super) fn missing(db: &Connection, map: u32) -> Sql<Vec<String>> {
    let sql = "SELECT effect FROM ground_effect_missing JOIN location ON location.name = area \
               JOIN map ON map.location = location.id WHERE map.id = ? ORDER BY effect";
    all(db, sql, [map], |row| row.get(0))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::super::db;
    use super::*;

    fn world() -> Connection {
        db::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
    }

    /// As two recordings have it: only for those who stand, each 2 s for 5 s, on the lake in the middle of Jaya Bluffs.
    #[test]
    fn the_lake_of_jaya_bluffs_is_icy() {
        let found = of_map(&world(), 196).unwrap();
        let [ice] = found.as_slice() else {
            panic!("{found:?}");
        };
        assert_eq!(
            (ice.effect, ice.lasts, ice.every),
            (493, Some(5.0), Some(2.0))
        );
        assert!(ice.only_standing);
        assert_eq!(ice.does[0].what, "moves_at");
        let [
            GroundPlace::Heights {
                from: Some(_),
                low: Some(low),
                high: Some(high),
            },
        ] = ice.places[..]
        else {
            panic!("{:?}", ice.places);
        };
        assert!(low < 3_374.0 && 3_374.0 < high);
    }

    /// None of them has an effect of its own, so they are told apart by the condition that they give.
    #[test]
    fn four_kinds_of_ground_wait_before_the_spirits_of_sunjiang_district() {
        let found = of_map(&world(), 220).unwrap();
        let does = |it: &GroundEffect| {
            let all = it.does.iter();
            let all = all.map(|it| (it.of.clone().unwrap(), it.amount));
            (
                all.collect::<Vec<_>>(),
                it.every,
                it.spares_foes,
                it.places.len(),
            )
        };
        let found: Vec<_> = found.iter().map(does).collect();
        let condition = |name: &str, lasts| (name.to_owned(), lasts);
        let wanted = [
            (
                vec![condition("bleeding", 10.0), condition("crippled", 10.0)],
                None,
                true,
                6,
            ),
            (
                vec![condition("burning", 3.0), condition("crippled", 3.0)],
                None,
                true,
                6,
            ),
            (vec![condition("poison", 5.0)], Some(3.0), false, 3),
            (vec![condition("dazed", 10.0)], None, true, 7),
        ];
        assert_eq!(found, wanted);
    }

    #[test]
    fn gas_lies_in_circles() {
        let found = of_map(&world(), 213).unwrap();
        assert_eq!(found[0].effect, 1104);
        assert!(
            found[0]
                .places
                .iter()
                .all(|it| matches!(it, GroundPlace::Circle { .. }))
        );
        assert!(missing(&world(), 213).unwrap().is_empty());
    }
}
