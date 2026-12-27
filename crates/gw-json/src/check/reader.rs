//! Reads single values. What is wrong with one is noted, and reading goes on, so that all mistakes are found.

use std::path::Path;
use std::time::{Duration, SystemTime};

use gw_core::{HeroIndex, MapId, ModelId, Position, Profession, QuestId, SkillSlot};
use gw_data::item_kinds::BASIC_MATERIALS;
use gw_data::{ITEMS, maps, quests};
use serde_json::{Map, Value};

use crate::mistake::{entry, field};

/// A value and its place in the file.
pub struct Node {
    pub place: String,
    pub value: Value,
}

impl Node {
    pub fn root(value: Value) -> Self {
        let place = String::new();
        Self { place, value }
    }
}

/// The fields of an object that were not read yet.
pub struct Fields {
    pub place: String,
    pub left: Map<String, Value>,
    /// All names that were asked for.
    known: Vec<&'static str>,
}

impl Fields {
    pub fn new(place: String, left: Map<String, Value>) -> Self {
        let known = Vec::new();
        Self { place, left, known }
    }

    pub fn take(&mut self, name: &'static str) -> Option<Node> {
        if !self.known.contains(&name) {
            self.known.push(name);
        }
        let value = self.left.remove(name)?;
        let place = field(&self.place, name);
        Some(Node { place, value })
    }
}

/// The functions that read a value give `None` after noting what is wrong with it.
pub struct Reader<'a> {
    pub now: SystemTime,
    /// Where scripts are. `None`: they are not looked for.
    pub folder: Option<&'a Path>,
    /// Place and reason.
    pub mistakes: Vec<(String, String)>,
}

impl<'a> Reader<'a> {
    pub fn new(now: SystemTime, folder: Option<&'a Path>) -> Self {
        Self {
            now,
            folder,
            mistakes: Vec::new(),
        }
    }

    pub fn report(&mut self, place: &str, reason: impl Into<String>) {
        self.mistakes.push((place.into(), reason.into()));
    }

    pub fn must_be<T>(&mut self, node: &Node, what: &str) -> Option<T> {
        let mut found = node.value.to_string();
        if found.chars().count() > 40 {
            found = found.chars().take(40).chain("...".chars()).collect();
        }
        self.report(&node.place, format!("must be {what}, not {found}"));
        None
    }

    /// A field that has to be there.
    pub fn need<T>(
        &mut self,
        fields: &mut Fields,
        name: &'static str,
        read: impl FnOnce(&mut Self, Node) -> Option<T>,
    ) -> Option<T> {
        match fields.take(name) {
            Some(node) => read(self, node),
            None => {
                self.report(&field(&fields.place, name), "is missing");
                None
            }
        }
    }

    /// A field that can be left out. `None` also if it is wrong, which is noted.
    pub fn maybe<T>(
        &mut self,
        fields: &mut Fields,
        name: &'static str,
        read: impl FnOnce(&mut Self, Node) -> Option<T>,
    ) -> Option<T> {
        fields.take(name).and_then(|node| read(self, node))
    }

    /// Notes the fields that nobody asked for.
    pub fn finish(&mut self, fields: Fields) {
        let known = fields.known.join(", ");
        for name in fields.left.keys() {
            let place = field(&fields.place, name);
            self.report(&place, format!("is not a known field. Known here: {known}"));
        }
    }

    pub fn object(&mut self, node: Node) -> Option<Fields> {
        match node.value {
            Value::Object(fields) => Some(Fields::new(node.place, fields)),
            _ => self.must_be(&node, "an object"),
        }
    }

    pub fn list<T>(
        &mut self,
        node: Node,
        mut read: impl FnMut(&mut Self, Node) -> Option<T>,
    ) -> Option<Vec<T>> {
        let Value::Array(values) = node.value else {
            return self.must_be(&node, "a list");
        };
        let entries = values.into_iter().enumerate().map(|(index, value)| {
            let place = entry(&node.place, index);
            read(self, Node { place, value })
        });
        // All are read, also after one that is wrong
        let entries: Vec<_> = entries.collect();
        entries.into_iter().collect()
    }

    /// A list that is not empty.
    pub fn some<T>(
        &mut self,
        node: Node,
        read: impl FnMut(&mut Self, Node) -> Option<T>,
    ) -> Option<Vec<T>> {
        if node.value.as_array().is_some_and(Vec::is_empty) {
            self.report(&node.place, "is empty");
            return None;
        }
        self.list(node, read)
    }

    pub fn text(&mut self, node: Node) -> Option<String> {
        match node.value {
            Value::String(text) if !text.trim().is_empty() => Some(text),
            _ => self.must_be(&node, "a text"),
        }
    }

    pub fn flag(&mut self, node: Node) -> Option<bool> {
        match node.value {
            Value::Bool(value) => Some(value),
            _ => self.must_be(&node, "true or false"),
        }
    }

    pub fn one_of<T: Copy>(&mut self, node: Node, choices: &[(&str, T)]) -> Option<T> {
        let found = choices.iter().find(|(name, _)| node.value == *name);
        if let Some((_, choice)) = found {
            return Some(*choice);
        }
        let names: Vec<_> = choices
            .iter()
            .map(|(name, _)| format!("{name:?}"))
            .collect();
        self.must_be(&node, &names.join(" or "))
    }

    pub fn whole(&mut self, node: Node, from: u32, to: u32) -> Option<u32> {
        let number = node.value.as_u64().and_then(|n| u32::try_from(n).ok());
        match number.filter(|number| (from..=to).contains(number)) {
            Some(number) => Some(number),
            None if to == u32::MAX => {
                self.must_be(&node, &format!("a whole number, at least {from}"))
            }
            None => self.must_be(&node, &format!("a whole number from {from} to {to}")),
        }
    }

    /// Same for the few numbers that fit into a byte.
    pub fn small(&mut self, node: Node, from: u8, to: u8) -> Option<u8> {
        self.whole(node, from.into(), to.into())
            .and_then(|number| u8::try_from(number).ok())
    }

    pub fn distance(&mut self, node: Node) -> Option<f32> {
        match node.value.as_f64() {
            Some(distance) if distance > 0.0 => Some(distance as f32),
            _ => self.must_be(&node, "a distance above 0"),
        }
    }

    pub fn seconds(&mut self, node: Node) -> Option<Duration> {
        self.time(node, 1, "seconds")
    }

    /// 0 is at once.
    pub fn seconds_or_none(&mut self, node: Node) -> Option<Duration> {
        match node.value.as_f64() {
            Some(0.0) => Some(Duration::ZERO),
            _ => self.seconds(node),
        }
    }

    pub fn minutes(&mut self, node: Node) -> Option<Duration> {
        self.time(node, 60, "minutes")
    }

    fn time(&mut self, node: Node, unit: u32, name: &str) -> Option<Duration> {
        let time = node.value.as_f64().filter(|time| *time > 0.0);
        // Fails for more than a Duration can hold
        match time.and_then(|time| Duration::try_from_secs_f64(time * f64::from(unit)).ok()) {
            Some(time) => Some(time),
            None => self.must_be(&node, &format!("a number of {name} above 0")),
        }
    }

    /// `[x, y]`
    // CampaignStory.au3: CampaignStoryPoint
    pub fn point(&mut self, node: Node) -> Option<Position> {
        let numbers = node.value.as_array().and_then(|list| match &list[..] {
            [x, y] => Some((x.as_f64()?, y.as_f64()?)),
            _ => None,
        });
        match numbers {
            Some((x, y)) => Some(Position::new(x as f32, y as f32)),
            None => self.must_be(&node, "a point such as [-4268, 11628]"),
        }
    }

    pub fn points(&mut self, node: Node) -> Option<Vec<Position>> {
        self.some(node, Self::point)
    }

    pub fn model(&mut self, node: Node) -> Option<ModelId> {
        self.whole(node, 1, u32::MAX).map(ModelId)
    }

    /// The name of a material that the usual trader has.
    pub fn basic_material(&mut self, node: Node) -> Option<ModelId> {
        let name = self.text(Node {
            place: node.place.clone(),
            value: node.value,
        })?;
        let model = ITEMS.id(&name);
        let material = model.filter(|model| BASIC_MATERIALS.name(*model).is_some());
        if material.is_none() {
            self.report(
                &node.place,
                format!("there is no basic material {name:?}, such as \"BONE\""),
            );
        }
        material
    }

    /// A quest by its name or ID.
    pub fn quest(&mut self, node: Node) -> Option<QuestId> {
        let Value::String(name) = &node.value else {
            return self.whole(node, 1, u32::MAX).map(QuestId);
        };
        let quest = quests::by_name(name);
        if quest.is_none() {
            self.report(&node.place, format!("there is no quest {name:?}"));
        }
        quest.map(|quest| QuestId(quest.0))
    }

    /// A map by its name or ID.
    pub fn map(&mut self, node: Node) -> Option<MapId> {
        if let Value::String(name) = &node.value {
            let map = maps::by_name(name, self.now);
            if map.is_none() {
                self.report(&node.place, format!("there is no map {name:?}"));
            }
            return map;
        }
        let place = node.place.clone();
        if !node.value.is_u64() {
            return self.must_be(&node, "the name or ID of a map");
        }
        let id = self.whole(node, 1, u32::MAX).map(MapId)?;
        if maps::names(id).next().is_none() {
            self.report(&place, format!("there is no map {id}"));
            return None;
        }
        Some(map_today(id, self.now))
    }

    pub fn profession(&mut self, node: Node) -> Option<Profession> {
        match node.value.as_str().and_then(Profession::from_name) {
            Some(profession) => Some(profession),
            None => self.must_be(&node, "a profession such as \"warrior\""),
        }
    }

    pub fn slot(&mut self, node: Node) -> Option<SkillSlot> {
        self.small(node, 1, 8).and_then(SkillSlot::new)
    }

    pub fn hero_index(&mut self, node: Node) -> Option<HeroIndex> {
        self.small(node, 1, 7).and_then(HeroIndex::new)
    }
}

/// The version of a town that is open at `now`, for the ID of its normal version. Any other map stays the same.
// TitleTour.au3: TitleTourTownToday
fn map_today(id: MapId, now: SystemTime) -> MapId {
    maps::names(id)
        .find_map(|name| maps::by_name(name.strip_suffix("_DEFAULT")?, now))
        .unwrap_or(id)
}
