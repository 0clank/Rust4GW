//! The outposts of a campaign, with everybody who stands there, what they sell and teach, and who can be hired.

use std::collections::BTreeSet;
use std::sync::Arc;

use gw_core::{AttributeId, Build, MapId, ModelId, Position, Profession};
use gw_data::connections::{self, Connection};
use gw_data::{ITEM_TYPES, outposts, skills};
use gw_engine::{Offer, Recipe};
use gw_json::gear;
use gw_record::world;
use gw_sim::{Craft, Ground, Map, Npc, Stuff};

use super::super::{Answer, bonuses, missions, portals, walkable, words};
use super::story::{Opens, plain, skills as by_name};
use super::{Atlas, priests};

/// Somebody of a file stands this close to the place of a recording.
const SAME_PLACE: f32 = 300.0;
/// Wares that nobody has recorded get numbers from here on.
const MADE_UP: u32 = 900_000;
/// The best weapon of a kind: lowest and highest damage, as in the table `weapon`.
// https://wiki.guildwars.com/wiki/Weapon
const DAMAGE: [(&str, u32, u32); 8] = [
    ("TYPE_AXE", 6, 28),
    ("TYPE_BOW", 15, 28),
    ("TYPE_DAGGER", 7, 17),
    ("TYPE_HAMMER", 19, 35),
    ("TYPE_SCYTHE", 9, 41),
    ("TYPE_SPEAR", 14, 27),
    ("TYPE_STAFF", 11, 22),
    ("TYPE_SWORD", 15, 22),
];
/// Of the best staff.
// https://wiki.guildwars.com/wiki/Staff
const ENERGY_OF_STAFF: u32 = 10;
const LAST: [u8; 4] = [0, 0, 0, 0xC0];

const CLASSES: [Profession; 10] = [
    Profession::Warrior,
    Profession::Ranger,
    Profession::Monk,
    Profession::Necromancer,
    Profession::Mesmer,
    Profession::Elementalist,
    Profession::Assassin,
    Profession::Ritualist,
    Profession::Paragon,
    Profession::Dervish,
];

/// With the numbers that the game has on an item.
// The same bytes as on the recorded wares of Shing Jea Monastery, see `gw_api::item_stats`
fn ware(model: u32, recipe: &Recipe, needs: u32) -> Stuff {
    let byte = |number: u32| number.min(255) as u8;
    let attribute = recipe.attribute.map(|it| byte(it.0));
    let is = |kind: &str| ITEM_TYPES.id(kind).is_some_and(|it| it.0 == recipe.kind);
    let worth = byte(recipe.worth);
    let needs = [byte(needs), attribute.unwrap_or_default(), 0x98, 0x27];
    let mut mods = Vec::new();
    if let Some((kind, least, most)) = DAMAGE.iter().find(|(kind, ..)| is(kind)) {
        mods.push(needs);
        let least = byte((least * recipe.worth).div_ceil(*most));
        mods.push([least, worth, 0xA8, 0xA7]);
        if *kind == "TYPE_STAFF" {
            let energy = byte(ENERGY_OF_STAFF * recipe.worth / most);
            mods.push([0, energy, 0xC8, 0x62]);
        }
    } else if is("TYPE_SHIELD") {
        mods.push(needs);
        mods.push([worth, worth, 0xB8, 0xA7]);
    } else {
        mods.push([0, worth, 0xC8, 0xA3]);
        mods.extend(attribute.map(|it| [1, it, 0x21, 0xF8]));
    }
    mods.push(LAST);
    Stuff::new(ModelId(model))
        .kind(recipe.kind)
        .mods(&mods.concat())
}

/// Somebody who can use everything, to ask for all that a crafter makes.
fn knows_all(profession: Profession) -> Build {
    let all = (0..=u32::from(u8::MAX)).map(AttributeId);
    let known = all.filter(|it| skills::attribute_name(gw_data::AttributeId(it.0)).is_some());
    Build {
        primary: profession,
        secondary: None,
        attributes: known.map(|it| (it, Build::MAX_RANK)).collect(),
        skills: [None; 8],
    }
}

/// Everything that is made in a town for a character, by who makes it: weapons of all sorts, but only the armor of its own profession.
// world.db, table npc_ware: whoever makes armor in Shing Jea Monastery showed one piece for each part of the body, and four for the head
fn crafts(town: &gear::Town, whose: Profession) -> Vec<(Position, Vec<Craft>)> {
    let mut offers: Vec<(Offer, u32)> = Vec::new();
    let heads = words::ATTRIBUTES.iter();
    let heads = heads.filter(|name| bonuses::can_have(Some(whose), None, name));
    for main in heads.filter_map(|name| Some(AttributeId(skills::attribute(name)?.0))) {
        let sets = town.armor(whose, Some(main));
        offers.extend(sets.into_iter().map(|it| (it, 0)));
    }
    for class in CLASSES {
        let weapons = town.weapons(class, &knows_all(class));
        offers.push((weapons, town.rank_for_weapons()));
    }
    let mut made: Vec<(Position, Vec<Recipe>, Vec<Craft>)> = Vec::new();
    let mut number = MADE_UP;
    for (offer, needs) in offers {
        if made.iter().all(|(at, ..)| *at != offer.crafter) {
            made.push((offer.crafter, Vec::new(), Vec::new()));
        }
        let Some((_, known, crafts)) = made.iter_mut().find(|(at, ..)| *at == offer.crafter) else {
            continue;
        };
        for recipe in offer.recipes {
            if known.contains(&recipe) {
                continue;
            }
            number += 1;
            crafts.push(Craft {
                ware: ware(number, &recipe, needs),
                gold: recipe.gold,
                materials: recipe.materials.clone(),
            });
            known.push(recipe);
        }
    }
    let made = made.into_iter().map(|(at, _, crafts)| (at, crafts));
    made.collect()
}

/// What a recorded trader asked for each ware, in the middle.
fn asked(npc: &world::Npc) -> Vec<(ModelId, u32)> {
    let wares = npc.wares.iter();
    let priced = wares.filter_map(|it| {
        let (least, most) = it.price?;
        Some((ModelId(it.model), (least + most) / 2))
    });
    priced.collect()
}

fn digits(mods: &str) -> Vec<u8> {
    let pairs = (0..mods.len() / 2).filter_map(|at| mods.get(2 * at..2 * at + 2));
    pairs
        .filter_map(|it| u8::from_str_radix(it, 16).ok())
        .collect()
}

impl Atlas {
    /// The exits of a map, each with the place where a party stands that comes in through it.
    pub(super) fn ways_in(&mut self, id: MapId) -> Answer<Arc<Vec<(Position, Position)>>> {
        if let Some(known) = self.ways_in.get(&id) {
            return Ok(known.clone());
        }
        let home = self.loader.home;
        let ground = world::ground(home, id.0, false)?;
        let exits = ground.as_ref().map(|it| portals::of_map(id, &it.exits));
        let ground = ground.map(|it| walkable(&it));
        let all = self.people.on(id)?;
        let people: Vec<_> = all
            .iter()
            .map(|it| Position::new(it.x as f32, it.y as f32))
            .chain(self.people.assumed_on(id))
            .collect();
        let mut reach = ground.as_ref().zip(exits.as_ref());
        let mut reach = reach
            .take()
            .map(|(it, exits)| portals::Reach::new(it, exits, &[]));
        let comes_in = |exit: &Connection| {
            if let Some(recorded) = connections::recorded_way_in(id, exit.at) {
                return (exit.at, recorded);
            }
            let (Some(ground), Some(reach)) = (&ground, &mut reach) else {
                return (exit.at, exit.at);
            };
            // The ground of an outpost goes on behind the exit, and there can be more of it than in the outpost. The party is on the
            // side on which the people are
            let middle = exit.begins();
            let usual = portals::comes_in(middle, ground);
            let other = Position::new(2.0 * middle.x - usual.x, 2.0 * middle.y - usual.y);
            let best = portals::best_way_in(&[usual, other], &people, reach);
            (exit.at, best.unwrap_or(usual))
        };
        let ways = Arc::new(connections::exits(id).map(comes_in).collect::<Vec<_>>());
        self.ways_in.insert(id, ways.clone());
        Ok(ways)
    }

    /// Whoever goes to another map comes in there where a party does.
    pub(super) fn connect(&mut self, exits: &mut [portals::Portal]) -> Answer<()> {
        let to = exits.iter().filter_map(portals::Portal::leads_to);
        let to: BTreeSet<MapId> = to.collect();
        for map in to {
            let ways_in = self.ways_in(map)?;
            portals::arrive_at(exits, map, &ways_in);
        }
        Ok(())
    }

    /// Where a party comes in that somebody brings through the exit between two maps. `None` if there is none.
    fn comes_in_from(&mut self, from: MapId, to: MapId) -> Answer<Option<Position>> {
        let Some(back) = connections::exits(to).find(|exit| exit.to == from) else {
            return Ok(None);
        };
        let ways_in = self.ways_in(to)?;
        let way_in = ways_in.iter().find(|(exit, _)| *exit == back.at);
        Ok(way_in.map(|(_, at)| *at))
    }

    /// Where a party stands that travels to an outpost. Nobody has recorded that, so it is the way in from the first exit, or else a place
    /// beside somebody who stands there.
    pub(super) fn arrives(&mut self, id: MapId) -> Answer<Position> {
        if let Some(at) = self.story.arrives(id) {
            return Ok(at);
        }
        if let Some((_, at)) = self.ways_in(id)?.first() {
            return Ok(*at);
        }
        let home = self.loader.home;
        if let Some(mission) = missions::of_map(home, id, false)? {
            return Ok(mission.start().0);
        }
        let npcs = self.people.on(id)?;
        let first = npcs.first();
        Ok(first.map_or_else(Position::default, |it| {
            Position::new(it.x as f32, it.y as f32)
        }))
    }

    pub(super) fn town(&mut self, id: MapId) -> Answer<Map> {
        let home = self.loader.home;
        let mut map = Map::outpost(id, self.arrives(id)?);
        if let Some(known) = world::ground(home, id.0, false)? {
            let mut exits = portals::of_map(id, &known.exits);
            self.connect(&mut exits)?;
            map = portals::put(&exits, map.ground(Ground::real(walkable(&known))));
        }
        if let Some(size) = outposts::largest_party(id) {
            map = map.party_limit(size as u32);
        }
        let mission = self.story.mission_of(id);
        if missions::of_map(home, mission, false)?.is_some() {
            map = map.challenge(mission);
        }
        for person in self.persons(id, true)? {
            map = map.npc(person);
        }
        let all = outposts::all().iter();
        let Some(here) = all.into_iter().find(|it| it.id == id) else {
            return Ok(map);
        };
        let level = self.story.level(id);
        let names = (here.name, here.region, here.campaign);
        for henchman in world::henchmen(home, names, level, false)? {
            let own = self.story.skills_of_henchman(&henchman.name, level);
            let is = self.loader.henchman(&henchman, own.as_deref(), level)?;
            map = map.henchman(&henchman.name, is);
        }
        Ok(map)
    }

    /// Those who stand on a map. In the open only those whom the story needs and the priests, because others have nothing to do
    /// with it.
    pub(super) fn persons(&mut self, id: MapId, is_town: bool) -> Answer<Vec<Npc>> {
        let story = self.story.clone();
        let needed = story.needed_on(id);
        let mut persons: Vec<(String, Position, Npc)> = Vec::new();
        let recorded = match is_town {
            true => self.people.on(id)?,
            false => Arc::default(),
        };
        let crafted = is_town.then(|| gear::town(id)).flatten();
        let mut made = crafted
            .as_ref()
            .map(|town| crafts(town, self.whose))
            .unwrap_or_default();
        let traders = crafted.as_ref().map(gear::Town::traders);
        let prices = self.story.prices()?;
        let heroes = self.heroes.clone();
        for npc in recorded.iter() {
            let name = npc.name.as_deref().map_or("", plain);
            let at = Position::new(npc.x as f32, npc.y as f32);
            let mut person = Npc::at(at.x, at.y).model(ModelId(npc.model));
            person = person.name(name).plane(npc.plane);
            let is_near = |place: &Position| stands_at(&recorded, *place) == Some(npc);
            let here = made.iter().position(|(place, _)| is_near(place));
            person = match (here, traders, npc.shop.as_deref()) {
                (Some(here), ..) => person.crafter(made.remove(here).1),
                (_, Some((basic, _)), _) if is_near(&basic) => {
                    person.material_trader(known_or(asked(npc), &prices))
                }
                (_, Some((_, rare)), _) if is_near(&rare) => {
                    person.trader(known_or(asked(npc), &prices))
                }
                (.., Some("trader")) => person.trader(asked(npc)),
                (.., Some("merchant")) => person.merchant(npc.wares.iter().map(|it| {
                    Stuff::new(ModelId(it.model))
                        .kind(it.kind)
                        .mods(&digits(&it.mods))
                        .value(it.value)
                })),
                _ => person,
            };
            let taught = world::taught(self.loader.home, name)?;
            if !taught.is_empty() {
                person = person.teaches(by_name(self.loader.home, &taught)?);
            }
            persons.push((name.to_owned(), at, person));
        }
        if !is_town {
            for npc in self.people.on(id)?.iter() {
                let name = npc.name.as_deref().map_or("", plain);
                let Some(side) = priests::side_of(name) else {
                    continue;
                };
                let at = Position::new(npc.x as f32, npc.y as f32);
                let person = Npc::at(at.x, at.y).model(ModelId(npc.model));
                let person = person.name(name).plane(npc.plane);
                let person = priests::priest(person, side, &self.loader.basics);
                persons.push((name.to_owned(), at, person));
            }
        }
        for name in needed {
            let (at, plane, model) = self.people.find(id, name)?;
            let opens = self.story.opens(id, name)?;
            let opens = opens.into_iter().map(|(said, what)| {
                let arrives = match &what {
                    Opens::Way(to, _) => self.comes_in_from(id, *to)?,
                    _ => None,
                };
                Ok((said, what, arrives))
            });
            let opens = opens.collect::<Answer<Vec<_>>>()?;
            let known = persons.iter().position(|(other, ..)| other == name);
            let known = match known {
                Some(known) => persons.remove(known).2,
                None => Npc::at(at.x, at.y)
                    .model(ModelId(model))
                    .plane(plane)
                    .name(name),
            };
            let person = opens
                .into_iter()
                .fold(known, |person, (said, what, arrives)| {
                    let heroes = heroes.clone();
                    person.answer(said, move |world| match what {
                        Opens::Way(to, quest) => {
                            let is_open = quest.is_none_or(|quest| world.has_had_quest(quest));
                            match arrives.filter(|_| is_open) {
                                Some(at) => world.change_map_to(to, at),
                                None if is_open => world.change_map(to),
                                None => {}
                            }
                        }
                        Opens::Heroes(ref names, level) => {
                            let is_old = world.player().is_some_and(|it| it.level >= level);
                            let join = names.iter().filter_map(|name| heroes.get(name));
                            for (hero, is) in join.filter(|_| is_old) {
                                world.gain_hero(*hero, is.clone());
                            }
                        }
                        Opens::Profession {
                            profession,
                            quest,
                            after,
                        } => {
                            if world.is_quest_done(after) {
                                world.take_quest(quest);
                                world.choose_second_profession(profession);
                            }
                        }
                        Opens::Ends(quest) => world.end_quest(quest),
                    })
                });
            persons.push((name.to_owned(), at, person));
        }
        Ok(persons.into_iter().map(|(.., person)| person).collect())
    }
}

/// Who of the recorded stands at a place. Crafters and traders stand so close together that only the nearest is the one.
fn stands_at(recorded: &[world::Npc], place: Position) -> Option<&world::Npc> {
    let away = |npc: &world::Npc| place.distance_to(Position::new(npc.x as f32, npc.y as f32));
    let nearest = recorded.iter().min_by(|a, b| away(a).total_cmp(&away(b)));
    nearest.filter(|npc| away(npc) < SAME_PLACE)
}

/// The prices of a recording, and those of the file for whatever nobody has recorded there.
fn known_or(mut asked: Vec<(ModelId, u32)>, prices: &[(ModelId, u32)]) -> Vec<(ModelId, u32)> {
    for (model, gold) in prices {
        if asked.iter().all(|(known, _)| known != model) {
            asked.push((*model, *gold));
        }
    }
    asked
}
