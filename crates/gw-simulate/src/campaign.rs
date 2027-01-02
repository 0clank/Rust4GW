//! Plays a whole campaign without the game, as the bot for it does: from a new character to the end of the story.
//!
//! It is one game from the first step to the last, so the character has what it got on its way: levels, skills, gold and gear. The maps
//! are read one after the other, as the party gets there.

mod fighters;
mod play;
mod priests;
mod story;
mod told;
mod towns;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use gw_core::{Instance, MapId, Position, Profession};
use gw_data::outposts;
use gw_sim::mission::{Do, Mission, Step};
use gw_sim::{Map, MapAlly, Npc};

use super::{Answer, Loader, map_name, missions};
use story::{Heroes, People, Story};

pub use play::{Options, maps, run};

/// Those who are on a map for a quest from its beginning.
const THERE: &str = "Those who are there";
type WaysIn = BTreeMap<MapId, Arc<Vec<(Position, Position)>>>;

/// Makes the maps of a campaign when the party gets there.
struct Atlas {
    loader: Loader<'static>,
    story: Arc<Story>,
    /// The profession of the character.
    whose: Profession,
    heroes: Arc<Heroes>,
    people: People<'static>,
    ways_in: WaysIn,
    /// What could not be read.
    problems: Vec<String>,
}

impl Atlas {
    fn new(home: &'static Path, story: Arc<Story>, options: &Options) -> Answer<Self> {
        let mut loader = Loader::new(home)?;
        loader.is_hard = false;
        loader.is_chosen = true;
        loader.may_be_empty = true;
        // A new character has no rank in any title
        let mut basics = (*loader.basics).clone();
        basics.titles.clear();
        loader.basics = Arc::new(basics);
        let mut heroes = story.heroes(&mut loader)?;
        heroes.extend(loader.mercenaries(&options.teams)?);
        Ok(Self {
            people: story.people(home)?,
            heroes: Arc::new(heroes),
            loader,
            story,
            whose: options.profession,
            ways_in: BTreeMap::new(),
            problems: Vec::new(),
        })
    }

    /// `None` if it cannot be read, and then the party cannot do anything there.
    fn read(&mut self, id: MapId, instance: Instance) -> Option<Map> {
        let map = match instance {
            Instance::Outpost => self.town(id),
            _ => self.field(id),
        };
        map.map_err(|why| self.problems.push(format!("{}: {why}", map_name(id))))
            .ok()
    }

    fn field(&mut self, id: MapId) -> Answer<Map> {
        let story = self.story.clone();
        let needed = story.needed_on(id).into_iter().map(str::to_owned);
        self.loader.in_a_story = needed.collect();
        let mut place = self.loader.map(id, None)?;
        self.connect(&mut place.portals)?;
        let is_mission = place.mission.is_some();
        let mut map = place.build();
        if story.lifts(id) {
            map = map.lifts();
        }
        if !is_mission {
            for person in self.persons(id, false)? {
                map = map.npc(person);
            }
            for at in self.story.objects_on(id) {
                map = map.object(at, |_| {});
            }
        }
        Ok(map)
    }

    /// What happens for a quest. Whoever a mission has from its beginning comes here with the first step.
    fn for_quest(&mut self, known: &missions::Known) -> Answer<Mission> {
        let all = self.loader.mission(known, Vec::new(), Vec::new())?;
        let add = |mission: Mission, ally: MapAlly| mission.ally(THERE, ally);
        let mission = all.allies.into_iter().fold(all.mission, add);
        let add = |mission: Mission, person: Npc| mission.person(THERE, person);
        let mission = all.people.into_iter().fold(mission, add);
        let comes = Step::new(THERE).does(Do::Come(THERE.to_owned()));
        Ok(mission.step(comes))
    }
}

/// A map as far as it is known before the party is there.
struct FromAfar {
    id: MapId,
    is_outpost: bool,
    map: Map,
}

/// An outpost, an area or, for a mission, both. `begins` is where the mission does, and `leads_to` is the mission of the outpost.
fn from_afar(
    id: MapId,
    entry: Position,
    begins: Option<Position>,
    leads_to: Option<MapId>,
) -> Vec<FromAfar> {
    let is_outpost = outposts::all().iter().any(|it| it.id == id);
    let outpost = is_outpost.then(|| {
        let map = Map::outpost(id, entry);
        (true, leads_to.into_iter().fold(map, Map::challenge))
    });
    let field = (!is_outpost || begins.is_some())
        .then(|| (false, Map::explorable(id, begins.unwrap_or(entry))));
    let maps = outpost.into_iter().chain(field);
    maps.map(|(is_outpost, map)| FromAfar {
        id,
        is_outpost,
        map: map.later(),
    })
    .collect()
}
