//! The tables about the items that recorded foes hold and wear.

use std::collections::BTreeMap;

use gw_data::{AttributeId, ITEM_TYPES, ItemType, skills};
use rusqlite::Connection;

use super::db::{Sql, all, one, put};
use crate::entry::Worn;

/// An item of a foe.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Held {
    pub model: u32,
    /// As the game has it.
    pub item_type: u32,
    pub damage: Option<(u8, u8)>,
    /// Of a shield.
    pub armor: Option<u8>,
    /// The rank that it needs, 0 for none.
    pub requirement: u8,
    /// By their names in the original.
    pub upgrades: Vec<String>,
    /// Damage, armor and upgrades: 4 bytes each, as the game has them.
    pub mods: String,
}

/// All items of one foe, sorted, and how many foes had just these.
pub type Holdings = BTreeMap<Vec<Held>, u32>;

impl From<Worn> for Held {
    fn from(mut item: Worn) -> Self {
        item.upgrades.sort_unstable();
        Self {
            model: item.model,
            item_type: item.kind,
            damage: item.damage,
            armor: item.shield,
            requirement: item.needs,
            upgrades: item.upgrades,
            mods: item.mods,
        }
    }
}

impl Held {
    /// As in the table `weapon`, or `armor`. `None` for other items.
    pub fn kind(&self) -> Option<&'static str> {
        let mut names = ITEM_TYPES.names(ItemType(self.item_type));
        Some(match names.next()? {
            "TYPE_AXE" => "axe",
            "TYPE_BOW" => "bow",
            "TYPE_DAGGER" => "daggers",
            "TYPE_HAMMER" => "hammer",
            "TYPE_OFFHAND" => "focus",
            "TYPE_SCYTHE" => "scythe",
            "TYPE_SHIELD" => "shield",
            "TYPE_SPEAR" => "spear",
            "TYPE_STAFF" => "staff",
            "TYPE_SWORD" => "sword",
            "TYPE_WAND" => "wand",
            "TYPE_CHEST_ARMOR"
            | "TYPE_FOOT_ARMOR"
            | "TYPE_HAND_ARMOR"
            | "TYPE_HEADGEAR_ARMOR"
            | "TYPE_LEG_ARMOR" => "armor",
            _ => return None,
        })
    }

    /// Of weapons that only foes have: the lowest and the highest damage, and by how many hundredths of a point the highest grows with
    /// each level. Swords do not grow.
    // Neither the original nor the wiki has these three. Worked out from the recorded hits of 13 kinds of foes with such weapons
    pub fn own_damage(&self) -> Option<((u8, u8), u8)> {
        let numbers = |ends: &str| {
            let mut starts = (0..self.mods.len()).step_by(8);
            starts.find_map(|start| {
                let digits = self.mods.get(start..start + 8)?.strip_suffix(ends)?;
                let byte = |at| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok();
                byte(0).zip(byte(2))
            })
        };
        match numbers("A8A4") {
            Some(damage) => Some((damage, numbers("C8A4").map_or(0, |(_, grows)| grows))),
            None => Some((numbers("88A4")?, 0)),
        }
    }

    /// The one whose rank it needs.
    // GWA2.au3: GetItemReq, GetItemAttribute
    pub fn attribute(&self) -> Option<&'static str> {
        let mut starts = (0..self.mods.len()).step_by(8);
        let id = starts.find_map(|start| {
            let one = self.mods.get(start..start + 8)?;
            one.ends_with("9827").then(|| one.get(2..4))?
        })?;
        let id = u32::from_str_radix(id, 16).ok()?;
        skills::attribute_name(AttributeId(id))
    }

    /// As in the table `damage_type`. An upgrade comes after the weapon's own, and counts. Creatures without a weapon have an item
    /// too, which only tells this. `None` for what is not used to attack.
    // Utils-Items_Modstructs.au3 has the mods "FIERY", "ICY", "SHOCKING" and "EBON". The other numbers are from recordings, where hammers have
    // 0, bows 1, axes 2, and wands that need attributes of mesmers, necromancers and monks 6, 7 and 8
    pub fn damage_type(&self) -> Option<&'static str> {
        let mut starts = (0..self.mods.len()).step_by(8).rev();
        let id = starts.find_map(|start| {
            let one = self.mods.get(start..start + 8)?;
            one.strip_suffix("B824")
        })?;
        Some(match u32::from_str_radix(id, 16).ok()? {
            0 => "blunt",
            1 => "piercing",
            2 => "slashing",
            3 => "cold",
            4 => "lightning",
            5 => "fire",
            6 => "chaos",
            7 => "dark",
            8 => "holy",
            11 => "earth",
            _ => return None,
        })
    }
}

pub(super) fn read(db: &Connection, stats: i64) -> Sql<Holdings> {
    let sql = "SELECT id, count FROM seen_holding WHERE stats = ?";
    let holdings: Vec<(i64, u32)> = all(db, sql, [stats], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let mut found = Holdings::new();
    for (holding, count) in holdings {
        let sql = "SELECT id, model, item_type, least_damage, most_damage, armor, requirement, mods \
                   FROM seen_holding_item JOIN seen_item ON id = item WHERE holding = ? ORDER BY place";
        let items = all(db, sql, [holding], |row| {
            let damage: (Option<u8>, Option<u8>) = (row.get(3)?, row.get(4)?);
            let item = Held {
                model: row.get(1)?,
                item_type: row.get(2)?,
                damage: damage.0.zip(damage.1),
                armor: row.get(5)?,
                requirement: row.get(6)?,
                upgrades: Vec::new(),
                mods: row.get(7)?,
            };
            Ok((row.get::<_, i64>(0)?, item))
        })?;
        let mut held = Vec::new();
        for (id, mut item) in items {
            let sql = "SELECT mod FROM seen_item_upgrade WHERE item = ? ORDER BY mod";
            item.upgrades = all(db, sql, [id], |row| row.get(0))?;
            held.push(item);
        }
        *found.entry(held).or_default() += count;
    }
    Ok(found)
}

pub(super) fn write(db: &Connection, stats: i64, holdings: &Holdings) -> Sql<()> {
    for (items, count) in holdings {
        let sql = "INSERT INTO seen_holding (stats, count) VALUES (?, ?)";
        let holding = put(db, sql, (stats, count))?;
        for (place, item) in items.iter().enumerate() {
            let sql = "INSERT INTO seen_holding_item (holding, place, item) VALUES (?, ?, ?)";
            put(db, sql, (holding, place as i64, number_of(db, item)?))?;
        }
    }
    Ok(())
}

/// The number of an item in the database, which is new if nobody had it yet.
fn number_of(db: &Connection, item: &Held) -> Sql<i64> {
    let sql = "SELECT id FROM seen_item WHERE model = ? AND item_type = ? AND mods = ?";
    let values = (item.model, item.item_type, &item.mods);
    if let Some(id) = one(db, sql, values)? {
        return Ok(id);
    }
    let sql = "INSERT INTO seen_item (model, item_type, kind, least_damage, most_damage, armor, requirement, attribute, \
               mods, damage_type) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
    let values = (
        item.model,
        item.item_type,
        item.kind(),
        item.damage.map(|it| it.0),
        item.damage.map(|it| it.1),
        item.armor,
        item.requirement,
        item.attribute(),
        &item.mods,
        item.damage_type(),
    );
    let id = put(db, sql, values)?;
    for upgrade in &item.upgrades {
        let sql = "INSERT INTO seen_item_upgrade (item, mod) VALUES (?, ?) ON CONFLICT DO NOTHING";
        put(db, sql, (id, upgrade))?;
    }
    Ok(id)
}
