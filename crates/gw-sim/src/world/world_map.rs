//! The world map: where the maps lie on it, what the character has done, and what gets uncovered.

use std::collections::{BTreeMap, BTreeSet};

use gw_core::{
    Anchor, AreaFlags, AreaInfo, AreaKind, Campaign, Completion, Continent, Error, Explored,
    Instance, MAP_COUNT, MapEdges, MapId, MapSet, Result, Square, TitleId,
};

use super::{Value, World};
use crate::scenario::Map;

/// Large enough for all that can be uncovered in the real game.
const WIDTH: u32 = 256;
const HEIGHT: u32 = 384;

/// What the character has done.
#[derive(Default)]
pub(crate) struct Deeds {
    /// Without the unlocked outposts of the scenario.
    pub done: Vec<(Completion, MapId)>,
    /// Outposts that the character has not been to yet.
    pub locked: Vec<MapId>,
    pub maxed: Vec<TitleId>,
    pub uncovered: BTreeMap<Continent, BTreeSet<Square>>,
}

impl World {
    /// Uncovers squares of the continent the player is on.
    pub fn uncover(&mut self, squares: impl IntoIterator<Item = Square>) {
        let continent = self
            .here()
            .map_or(Continent::KRYTA, |map| map.area.continent);
        let uncovered = self.deeds.uncovered.entry(continent).or_default();
        uncovered.extend(squares);
    }

    /// Marks something as done, such as an area as vanquished.
    pub fn mark_done(&mut self, what: Completion, map: MapId) {
        self.deeds
            .locked
            .retain(|locked| *locked != map || what != Completion::Unlocked);
        if !self.deeds.done.contains(&(what, map)) {
            self.deeds.done.push((what, map));
        }
    }

    pub(super) fn is_locked(&self, outpost: MapId) -> bool {
        self.deeds.locked.contains(&outpost)
    }

    /// Called in each step: standing somewhere uncovers it, and the last foe ends a vanquish.
    pub(super) fn note_deeds(&mut self) {
        if !self.map.loaded {
            return;
        }
        if self.map.instance == Instance::Outpost {
            self.mark_done(Completion::Unlocked, self.map.id);
        }
        let foes_are_left = || {
            let mut units = self.units.iter();
            units.any(|unit| unit.is_foe() && !unit.agent.is_dead())
        };
        if self.is_vanquish && self.killed > 0 && !foes_are_left() {
            self.mark_done(Completion::Vanquished, self.map.id);
        }
        let place = self
            .here()
            .and_then(|map| Some((map.area.rectangle?, map.edges?)));
        if let (Some((rectangle, edges)), Some(player)) = (place, self.units.first()) {
            let world = Anchor::new(rectangle, edges).world(player.agent.position);
            let around = Square::at(world).around();
            self.uncover(around.filter(|square| rectangle.reaches(*square)));
        }
    }

    pub(crate) fn read_area(&self, map: MapId) -> Result<AreaInfo> {
        self.check(Value::Area)?;
        if map.0 == 0 || map.0 >= MAP_COUNT {
            return Err(Error::Unreadable(format!("there is no map {map}")));
        }
        Ok(self.find_map(map).map_or_else(nowhere, |map| AreaInfo {
            party_limit: Some(map.party_limit),
            ..map.area
        }))
    }

    pub(crate) fn read_completion(&self, what: Completion) -> Result<MapSet> {
        self.check(Value::Completion)?;
        self.check_loaded(None)?;
        let mut words = vec![0; MAP_COUNT.div_ceil(32) as usize];
        let done = self.deeds.done.iter().filter(|(done, _)| *done == what);
        let is_open = |map: &&Map| map.instance == Instance::Outpost && !self.is_locked(map.id);
        let outposts = self.maps.iter().filter(is_open).map(|map| map.id);
        let outposts = outposts.filter(|_| what == Completion::Unlocked);
        for map in done.map(|(_, map)| *map).chain(outposts) {
            if let Some(word) = words.get_mut(map.0 as usize / 32) {
                *word |= 1 << (map.0 % 32);
            }
        }
        Ok(MapSet(words))
    }

    pub(crate) fn read_explored(&self) -> Result<Explored> {
        self.check(Value::Explored)?;
        self.check_loaded(None)?;
        let mut explored = Explored {
            width: WIDTH,
            height: HEIGHT,
            bits: vec![0; (WIDTH / 32 * HEIGHT) as usize],
        };
        let continent = self.here().map(|map| map.area.continent);
        let squares = continent.and_then(|continent| self.deeds.uncovered.get(&continent));
        for square in squares.into_iter().flatten() {
            explored.insert(*square);
        }
        Ok(explored)
    }

    pub(crate) fn read_map_edges(&self) -> Result<MapEdges> {
        self.check(Value::Map)?;
        self.check_loaded(None)?;
        let edges = self.here().and_then(|map| map.edges);
        edges.ok_or_else(|| Error::Unreadable("the edges of the map: it has none".to_owned()))
    }

    pub(crate) fn read_title_is_maxed(&self, title: TitleId) -> Result<bool> {
        self.check(Value::Titles)?;
        Ok(self.deeds.maxed.contains(&title))
    }
}

/// What a map is if the scenario says nothing more about it.
pub(crate) fn plain(instance: Instance) -> AreaInfo {
    let (kind, flags) = match instance {
        Instance::Explorable => (AreaKind::EXPLORABLE, AreaFlags::VANQUISHABLE),
        Instance::Outpost | Instance::Loading => (AreaKind::OUTPOST, 0),
    };
    AreaInfo {
        campaign: Campaign::CORE,
        continent: Continent::KRYTA,
        region: 0,
        kind,
        flags: AreaFlags(flags),
        party_limit: None,
        rectangle: None,
    }
}

/// A map that is not in the scenario.
fn nowhere() -> AreaInfo {
    AreaInfo {
        kind: AreaKind::UNKNOWN,
        flags: AreaFlags(AreaFlags::NOT_ON_WORLD_MAP),
        ..plain(Instance::Loading)
    }
}
