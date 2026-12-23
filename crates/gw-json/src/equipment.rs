//! What a character should wear and hold for a bot. The bot does not change it: it is shown, and it is there for simulated fights.

use std::collections::BTreeMap;

use gw_core::Profession;
use gw_data::skills;
use gw_data::upgrades::{self, Total, Upgrade};

use crate::check::reader::{Fields, Node, Reader};
use crate::mistake::{entry, field};

/// Head, chest, hands, legs and feet.
const PIECES: usize = 5;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Equipment {
    pub items: Vec<Held>,
    /// One for each piece, in the order head, chest, hands, legs, feet. Empty: not said.
    pub insignias: Vec<String>,
    pub runes: Vec<String>,
    /// Ranks to reach with runes and headgear, the build has those without.
    pub ranks: BTreeMap<String, u32>,
    /// What the other fields cannot say.
    pub note: Option<String>,
}

/// A weapon, a shield or a focus.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Held {
    /// 1 to 4. `None`: that of the player, or any.
    pub set: Option<u8>,
    /// One of [`ITEMS`].
    pub item: String,
    pub energy: i32,
    pub health: i32,
    pub enchanted_health: i32,
    pub armor: i32,
    /// By kind of damage or foe.
    pub armor_against: BTreeMap<String, u32>,
    /// Percent.
    pub longer_enchantments: u32,
    /// Such as `zealous`.
    pub mods: Vec<String>,
}

pub const ITEMS: [&str; 14] = [
    "weapon",
    "one-handed weapon",
    "axe",
    "bow",
    "daggers",
    "hammer",
    "scythe",
    "spear",
    "staff",
    "sword",
    "wand",
    "shield",
    "focus",
    "grim cesta",
];

impl Equipment {
    /// Texts to show, one for each line.
    pub fn lines(&self) -> Vec<String> {
        let mut lines: Vec<_> = self.items.iter().map(Held::text).collect();
        let mut armor = Vec::new();
        match &self.insignias[..] {
            [] => {}
            [first, rest @ ..] if rest.iter().all(|other| other == first) => {
                armor.push(format!("{first} insignias"));
            }
            all => armor.push(format!("insignias {}", all.join(", "))),
        }
        if !self.runes.is_empty() {
            armor.push(format!("runes {}", self.runes.join(", ")));
        }
        if !armor.is_empty() {
            lines.push(format!("Armor: {}", armor.join("; ")));
        }
        let total = self.total();
        let mut gives = Vec::new();
        if total.health != 0 {
            gives.push(format!("{:+} health", total.health));
        }
        if total.energy != 0 {
            gives.push(format!("+{} energy", total.energy));
        }
        if !gives.is_empty() {
            lines.push(format!("Runes and insignias: {}", gives.join(", ")));
        }
        if !self.ranks.is_empty() {
            let mut ranks: Vec<_> = self.ranks.iter().collect();
            ranks.sort_by_key(|(_, rank)| std::cmp::Reverse(**rank));
            let ranks = ranks.iter().map(|(name, rank)| format!("{rank} {name}"));
            let ranks = ranks.collect::<Vec<_>>().join(", ");
            lines.push(format!("With runes and headgear: {ranks}"));
        }
        lines.extend(self.note.clone());
        lines
    }

    /// What runes and insignias give together.
    pub fn total(&self) -> Total {
        let runes = self.runes.iter().filter_map(|name| upgrades::rune(name));
        let insignias = self.insignias.iter();
        let insignias = insignias.filter_map(|name| upgrades::insignia(name));
        upgrades::total(&runes.collect::<Vec<_>>(), &insignias.collect::<Vec<_>>())
    }
}

impl Held {
    fn text(&self) -> String {
        let mut text = self.item.clone();
        if let Some(first) = text.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        if let Some(set) = self.set {
            text = format!("Set {set}: {}", self.item);
        }
        let mut gives = self.mods.clone();
        for (points, what) in [
            (self.energy, "energy"),
            (self.health, "health"),
            (self.enchanted_health, "health while enchanted"),
            (self.armor, "armor"),
        ] {
            if points != 0 {
                gives.push(format!("{points:+} {what}"));
            }
        }
        let against = self.armor_against.iter();
        gives.extend(against.map(|(what, points)| format!("+{points} armor against {what}")));
        if self.longer_enchantments != 0 {
            gives.push(format!("{}% longer enchantments", self.longer_enchantments));
        }
        if gives.is_empty() {
            return text;
        }
        format!("{text} ({})", gives.join(", "))
    }
}

impl Reader<'_> {
    /// `profession` is that of the one who wears it, if the bot is for one only.
    pub fn equipment(&mut self, node: Node, profession: Option<Profession>) -> Option<Equipment> {
        // The short form, for what has no numbers
        if node.value.is_string() {
            return Some(Equipment {
                note: Some(self.text(node)?),
                ..Equipment::default()
            });
        }
        let mut fields = self.object(node)?;
        let items = self.maybe(&mut fields, "items", |r, node| r.list(node, Self::held));
        let place = field(&fields.place, "insignias");
        let mut is_one_name = false;
        let insignias = self.maybe(&mut fields, "insignias", |r, node| {
            is_one_name = node.value.is_string();
            match is_one_name {
                true => Some(vec![r.text(node)?]),
                false => r.list(node, Self::text),
            }
        });
        let mut insignias = insignias.unwrap_or_default();
        self.check_upgrades(
            &place,
            &insignias,
            "an insignia",
            upgrades::insignia,
            profession,
        );
        if is_one_name {
            insignias = insignias.iter().cycle().take(PIECES).cloned().collect();
        } else if !insignias.is_empty() && insignias.len() != PIECES {
            self.report(
                &place,
                "must be one name, or 5 for head, chest, hands, legs and feet",
            );
        }
        let place = field(&fields.place, "runes");
        let runes = self.maybe(&mut fields, "runes", |r, node| r.list(node, Self::text));
        let runes = runes.unwrap_or_default();
        if runes.len() > PIECES {
            self.report(&place, "has more than 5 runes, one for each piece of armor");
        }
        self.check_upgrades(&place, &runes, "a rune", upgrades::rune, profession);
        let ranks = self.maybe(&mut fields, "ranks", Self::wanted_ranks);
        let note = self.maybe(&mut fields, "note", Self::text);
        self.finish(fields);
        Some(Equipment {
            items: items.unwrap_or_default(),
            insignias,
            runes,
            ranks: ranks.unwrap_or_default(),
            note,
        })
    }

    fn check_upgrades(
        &mut self,
        place: &str,
        names: &[String],
        what: &str,
        find: impl Fn(&str) -> Option<Upgrade>,
        wearer: Option<Profession>,
    ) {
        for (index, name) in names.iter().enumerate() {
            let place = entry(place, index);
            match find(name) {
                None => self.report(&place, format!("{name:?} is not {what}")),
                Some(Upgrade {
                    profession: Some(only),
                    ..
                }) if wearer.is_some_and(|wearer| wearer != only) => {
                    self.report(&place, format!("{name:?} is only for a {}", only.name()));
                }
                Some(_) => {}
            }
        }
    }

    fn wanted_ranks(&mut self, node: Node) -> Option<BTreeMap<String, u32>> {
        let fields = self.object(node)?;
        let mut ranks = BTreeMap::new();
        for (name, value) in fields.left {
            let place = field(&fields.place, &name);
            if skills::attribute(&name).is_none() {
                self.report(&place, "is not an attribute");
                continue;
            }
            // 12, and 1 and 3 more with headgear and a superior rune
            if let Some(rank) = self.whole(Node { place, value }, 0, 16) {
                ranks.insert(name, rank);
            }
        }
        Some(ranks)
    }

    fn held(&mut self, node: Node) -> Option<Held> {
        let mut fields = self.object(node)?;
        let choices = ITEMS.map(|name| (name, name));
        let item = self.need(&mut fields, "item", |r, node| r.one_of(node, &choices));
        let set = self.maybe(&mut fields, "set", |r, node| r.small(node, 1, 4));
        let mut points = |name| self.plus_or_minus(&mut fields, name);
        let [energy, health, enchanted_health, armor] =
            ["energy", "health", "enchanted_health", "armor"].map(&mut points);
        let armor_against = self.maybe(&mut fields, "armor_against", |r, node| {
            let fields = r.object(node)?;
            let mut all = BTreeMap::new();
            for (name, value) in fields.left {
                let place = field(&fields.place, &name);
                all.insert(name, r.whole(Node { place, value }, 1, 20)?);
            }
            Some(all)
        });
        let longer = self.maybe(&mut fields, "longer_enchantments", |r, node| {
            r.whole(node, 1, 20)
        });
        let mods = self.maybe(&mut fields, "mods", |r, node| r.list(node, Self::text));
        self.finish(fields);
        Some(Held {
            set,
            item: item?.to_owned(),
            energy,
            health,
            enchanted_health,
            armor,
            armor_against: armor_against.unwrap_or_default(),
            longer_enchantments: longer.unwrap_or_default(),
            mods: mods.unwrap_or_default(),
        })
    }

    /// Points that can also be below 0. 0 if the field is left out or wrong.
    fn plus_or_minus(&mut self, fields: &mut Fields, name: &'static str) -> i32 {
        let points = self.maybe(fields, name, |r, node| {
            let number = node.value.as_i64().and_then(|it| i32::try_from(it).ok());
            match number.filter(|number| (-100..=100).contains(number)) {
                Some(number) => Some(number),
                None => r.must_be(&node, "a whole number from -100 to 100"),
            }
        });
        points.unwrap_or_default()
    }
}
