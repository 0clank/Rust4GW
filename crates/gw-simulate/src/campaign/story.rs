//! The quests of a campaign, and who is in its towns: what `world/campaigns` has, because it is in no recording and not in the tables
//! from the wiki. See `docs/campaigns.md`.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use gw_core::{DialogId, Faction, HeroId, MapId, ModelId, Position, Profession, QuestId, SkillId};
use gw_data::{connections, maps, quests};
use gw_engine::pathing::WalkMap;
use gw_record::world;
use gw_sim::Character;
use gw_sim::quest::{Marks, Part, Person, Reward, Task};
use serde::Deserialize;
use serde_json::{Value, json};

use super::super::{Answer, Loader, missions, walkable};

const FOLDER: &str = "world/campaigns";
/// A day without a festival: the 1st of June 1970. Festivals come every year.
const DAY: Duration = Duration::from_secs(151 * 24 * 60 * 60);
/// A group of foes stands so far apart.
const APART: f32 = 120.0;
/// Whoever goes ahead sets out when the party is so close, and is there so close to the last place.
const BEGINS_WITHIN: f32 = 600.0;
const THERE_WITHIN: f32 = 400.0;
/// What a fight is about.
const THING: &str = "What is to be handed over";
/// So many squares around a place the ground is looked for.
const BESIDE: u32 = 12;

pub(super) fn day() -> SystemTime {
    SystemTime::UNIX_EPOCH + DAY
}

/// A person, by name and map.
#[derive(Clone, Debug, Deserialize)]
struct Who(String, String);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Story {
    #[serde(rename = "campaign")]
    _campaign: String,
    /// Where all of it is from.
    #[serde(rename = "sources")]
    _sources: Vec<String>,
    begins: Begins,
    /// Where the party is first on maps that it does not come to through an exit that leads back.
    arrivals: BTreeMap<String, [f32; 2]>,
    /// What henchmen have in an outpost. 20 in all others.
    levels: BTreeMap<String, u8>,
    /// The level at the beginning of a step and those after it, for whoever begins there.
    grown: BTreeMap<u32, u8>,
    /// The skills of those whom the database does not know well enough.
    henchmen: BTreeMap<String, Vec<Has>>,
    /// Of ten pieces of a basic material, or of one piece of a rare one, where nobody has recorded a trader.
    prices: BTreeMap<String, u32>,
    /// Those whom nobody has recorded.
    people: Vec<Somebody>,
    gates: Vec<Gate>,
    /// The maps of missions that have another number than their outposts.
    missions: BTreeMap<String, String>,
    /// What the player has to use for a quest, such as a trap. What comes of it is up to the quest.
    objects: Vec<Object>,
    second_profession: Chooses,
    /// What the heroes have when they join, by their names in the original. They have the highest level then.
    heroes: BTreeMap<String, Fighter>,
    volunteers: Vec<Volunteer>,
    /// The maps where a character below level 20 is as good as one of level 20.
    // https://wiki.guildwars.com/wiki/Journey_to_the_North
    lifts: Vec<String>,
    /// Those who fight at the side of the party for a quest.
    fighters: BTreeMap<String, Fighter>,
    quests: Vec<Quest>,
}

/// What a new character has.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Begins {
    map: String,
    at: [f32; 2],
    experience: u32,
    /// In the storage chest.
    gold: u32,
    /// By profession.
    skills: BTreeMap<String, Vec<String>>,
    /// The quest to the headmaster.
    quests: BTreeMap<String, String>,
}

/// A skill, and the lowest and highest level at which somebody has it.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum Has {
    Always(String),
    From(String, u8),
    Between(String, u8, u8),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Somebody {
    name: String,
    map: String,
    at: [f32; 2],
    #[serde(default)]
    model: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Object {
    map: String,
    at: [f32; 2],
}

/// Somebody who takes the party to another map.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Gate {
    who: Who,
    to: String,
    answer: String,
    /// Only for who has or had this quest.
    #[serde(default)]
    only_with: Option<String>,
}

/// Who comes along as a hero, and for which answer.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Volunteer {
    who: Who,
    /// All of these that there are. Mercenary heroes are in the team of the user, or nowhere.
    heroes: Vec<String>,
    answer: String,
    /// Only a character of this level or higher gets them.
    level: u8,
}

/// Who gives the second profession, and for which answer.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Chooses {
    who: Who,
    quest: String,
    answers: BTreeMap<String, String>,
    /// The quest that one has to have done for each of them.
    after: BTreeMap<String, String>,
    /// The answer that ends the quest.
    ends: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fighter {
    #[serde(default)]
    model: u32,
    profession: String,
    skills: Vec<String>,
    /// At level 20.
    #[serde(default)]
    ranks: BTreeMap<String, u32>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Quest {
    /// Its name among the numbers of the original.
    quest: String,
    /// The title of its page in the wiki.
    name: String,
    #[serde(default)]
    side: Option<String>,
    /// Nobody, if another quest `begins` it.
    #[serde(default)]
    from: Option<Who>,
    /// Nobody, if it `ends` by itself.
    #[serde(default)]
    to: Option<Who>,
    #[serde(default)]
    needs: Vec<String>,
    /// Skills that come with taking it.
    #[serde(default)]
    teaches: Vec<String>,
    #[serde(default)]
    parts: Vec<Does>,
    /// The first and the last of the `parts`, counted from 0, during which somebody goes along who does not go to another map. If the
    /// party leaves the map before they are done, it has to begin again with the first.
    #[serde(default)]
    together: Option<(usize, usize)>,
    /// If the database does not have what it gives.
    #[serde(default)]
    experience: Option<u32>,
}

/// What there is to do for a quest.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Does {
    Talk(String, String),
    /// Somebody on a map gets what the fight before was about.
    Hand(String, String),
    Reach(String),
    Points(u32),
    /// An item, how many, and a part of the name of the foes who have it.
    Bring(u32, u32, String),
    /// So many others in the party.
    Company(usize),
    /// This one of the `heroes` joins.
    Hero(String),
    /// Another quest comes by itself.
    Begins(String),
    /// It ends by itself. Otherwise the last thing to do is to ask for the reward.
    Ends,
    Fight(Fight),
    /// Everything that a mission can have, as in `world/missions`.
    Play {
        map: String,
        at: [f32; 2],
        mission: Value,
    },
}

/// Foes who come when somebody of the party does. It is done when all are dead, and all who walk somewhere are there. Without foes it
/// is done when the party is there.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fight {
    map: String,
    at: [f32; 2],
    /// The party comes so close to that place.
    within: f32,
    /// The names of their pages in the wiki, with the level and how many there are. One after the other: the next ones come as soon as
    /// those before are dead.
    #[serde(default)]
    foes: Vec<Vec<(String, u8, u32)>>,
    /// Who helps, and at which level.
    #[serde(default)]
    with: Vec<Helper>,
    /// Something lies there that the player can take once the foes are dead, with the number of its model. Then the fight is done. What
    /// comes next is to [hand](Does::Hand) it to somebody.
    #[serde(default)]
    about: Option<u32>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Helper {
    who: String,
    level: u8,
    at: [f32; 2],
    /// It goes along with the party.
    #[serde(default)]
    goes_along: bool,
    /// It goes to these places by itself, one after the other, once the party is near.
    #[serde(default)]
    walks: Vec<[f32; 2]>,
    #[serde(default)]
    must_live: bool,
}

/// Those who can join, by their names in the original, as they are then.
pub(super) type Heroes = BTreeMap<String, (HeroId, Character)>;

fn nobody(hero: &str) -> String {
    format!("the campaign does not say what the hero {hero} has")
}

/// What comes of an answer.
pub(super) enum Opens {
    /// The party goes to this map, if the player has or had this quest.
    Way(MapId, Option<QuestId>),
    /// These are heroes of the player from now on, if the character has this level.
    Heroes(Vec<String>, u8),
    /// The player gets this profession, and this quest about it, if another one is done.
    Profession {
        profession: Profession,
        quest: QuestId,
        after: QuestId,
    },
    Ends(QuestId),
}

fn position([x, y]: [f32; 2]) -> Position {
    Position::new(x, y)
}

fn map(name: &str) -> Answer<MapId> {
    maps::by_name(name, day()).ok_or_else(|| format!("there is no map {name:?}"))
}

pub(super) fn quest(name: &str) -> Answer<QuestId> {
    let known = quests::by_name(name).map(|it| QuestId(it.0));
    known.ok_or_else(|| format!("there is no quest {name:?}"))
}

fn answer(text: &str) -> Answer<DialogId> {
    let number = u32::from_str_radix(text.trim_start_matches("0x"), 16);
    number
        .map(DialogId)
        .map_err(|_| format!("{text:?} is no answer"))
}

pub(super) fn skills(home: &Path, names: &[String]) -> Answer<Vec<SkillId>> {
    let one = |name: &String| {
        let known = world::skills_by_name(home, name)?;
        let id = known.iter().find_map(super::super::id_of);
        id.map(SkillId)
            .ok_or_else(|| format!("there is no skill {name:?}"))
    };
    names.iter().map(one).collect()
}

/// The name without what somebody does, such as `[Merchant]`.
pub(super) fn plain(name: &str) -> &str {
    name.split(" [").next().unwrap_or(name)
}

/// Places of people, those of the recordings only read once.
pub(super) struct People<'a> {
    home: &'a Path,
    assumed: BTreeMap<(MapId, String), (Position, u32, u32)>,
    recorded: BTreeMap<MapId, Arc<Vec<world::Npc>>>,
}

impl<'a> People<'a> {
    pub fn on(&mut self, map: MapId) -> Answer<Arc<Vec<world::Npc>>> {
        if let Some(known) = self.recorded.get(&map) {
            return Ok(known.clone());
        }
        let of_map = world::npcs(self.home, map.0)?;
        let of_map = Arc::new(of_map.map(|it| it.npcs).unwrap_or_default());
        self.recorded.insert(map, of_map.clone());
        Ok(of_map)
    }

    /// The places of those whom nobody has recorded.
    pub fn assumed_on(&self, map: MapId) -> impl Iterator<Item = Position> {
        let all = self.assumed.iter();
        let here = all.filter(move |((other, _), _)| *other == map);
        here.map(|(_, (at, ..))| *at)
    }

    /// Where somebody stands, with the plane and the model.
    pub fn find(&mut self, map: MapId, name: &str) -> Answer<(Position, u32, u32)> {
        if let Some(known) = self.assumed.get(&(map, name.to_owned())) {
            return Ok(*known);
        }
        let all = self.on(map)?;
        let mut named = all.iter();
        let is = |it: &&world::Npc| it.name.as_deref().is_some_and(|it| plain(it) == name);
        let npc = named.find(is);
        let npc = npc.ok_or_else(|| {
            let map = super::super::map_name(map);
            format!("nobody knows where {name} is in {map}")
        })?;
        let at = Position::new(npc.x as f32, npc.y as f32);
        Ok((at, npc.plane, npc.model))
    }
}

impl Story {
    pub fn read(home: &Path, campaign: &str) -> Answer<Self> {
        let name = format!("{FOLDER}/{}.json", campaign.to_lowercase());
        let text = std::fs::read_to_string(home.join(&name));
        let text = text.map_err(|it| format!("{name}: {it}"))?;
        serde_json::from_str(&text).map_err(|it| format!("{name}: {it}"))
    }

    pub fn people<'a>(&self, home: &'a Path) -> Answer<People<'a>> {
        let mut assumed = BTreeMap::new();
        for it in &self.people {
            let known = (position(it.at), 0, it.model);
            assumed.insert((map(&it.map)?, it.name.clone()), known);
        }
        Ok(People {
            home,
            assumed,
            recorded: BTreeMap::new(),
        })
    }

    pub fn start(&self) -> Answer<(MapId, Position)> {
        Ok((map(&self.begins.map)?, position(self.begins.at)))
    }

    pub fn experience(&self) -> u32 {
        self.begins.experience
    }

    pub fn gold(&self) -> u32 {
        self.begins.gold
    }

    pub fn first_skills(&self, home: &Path, profession: Profession) -> Answer<Vec<SkillId>> {
        let of = of(&self.begins.skills, profession);
        skills(home, of.map_or(&[], Vec::as_slice))
    }

    pub fn first_quest(&self, profession: Profession) -> Answer<Option<QuestId>> {
        let of = of(&self.begins.quests, profession);
        of.map(|name| quest(name)).transpose()
    }

    /// The map of the mission that one enters from this outpost, if it has one.
    pub fn mission_of(&self, outpost: MapId) -> MapId {
        let mut all = self.missions.iter();
        let found = all.find(|(from, _)| map(from).is_ok_and(|from| from == outpost));
        found.and_then(|(_, to)| map(to).ok()).unwrap_or(outpost)
    }

    /// What a character has who gets to a step: what it starts with, and what its level needs.
    pub fn experience_at(&self, step: u32) -> u32 {
        let level = self.grown.range(..=step).next_back();
        let level = level.map_or(1, |(_, level)| u32::from(*level));
        // https://wiki.guildwars.com/wiki/Experience: 2,000 for the second level, and 600 more for each after it
        let needed = (level - 1) * 2_000 + 300 * (level - 1) * level.saturating_sub(2);
        needed.max(self.experience())
    }

    /// Of henchmen in this outpost.
    pub fn level(&self, outpost: MapId) -> u8 {
        let mut all = self.levels.iter();
        let here = all.find(|(name, _)| map(name).is_ok_and(|it| it == outpost));
        here.map_or(20, |(_, level)| *level)
    }

    /// `None` if the database knows them.
    pub fn skills_of_henchman(&self, name: &str, level: u8) -> Option<Vec<String>> {
        let has = |it: &Has| match it {
            Has::Always(skill) => Some(skill.clone()),
            Has::From(skill, least) => (level >= *least).then(|| skill.clone()),
            Has::Between(skill, least, most) => {
                (*least..=*most).contains(&level).then(|| skill.clone())
            }
        };
        let all = self.henchmen.get(name)?;
        Some(all.iter().filter_map(has).collect())
    }

    pub fn prices(&self) -> Answer<Vec<(ModelId, u32)>> {
        let one = |(name, gold): (&String, &u32)| {
            let model = gw_data::ITEMS.id(name);
            let model = model.ok_or_else(|| format!("there is no item {name:?}"))?;
            Ok((ModelId(model.0), *gold))
        };
        self.prices.iter().map(one).collect()
    }

    /// The names of all whom the story needs on a map.
    pub fn needed_on(&self, here: MapId) -> BTreeSet<&str> {
        let is_here = |name: &str| map(name).is_ok_and(|it| it == here);
        let mut needed = BTreeSet::new();
        for quest in &self.quests {
            let talks = quest.parts.iter().filter_map(|part| match part {
                Does::Talk(name, map) | Does::Hand(name, map) => Some((name, map)),
                _ => None,
            });
            let ends = [&quest.from, &quest.to].into_iter().flatten();
            let all = talks.chain(ends.map(|Who(name, map)| (name, map)));
            let all = all.filter(|(_, map)| is_here(map));
            needed.extend(all.map(|(name, _)| name.as_str()));
        }
        let gates = self.gates.iter().filter(|gate| is_here(&gate.who.1));
        needed.extend(gates.map(|gate| gate.who.0.as_str()));
        let volunteers = self.volunteers.iter().filter(|it| is_here(&it.who.1));
        needed.extend(volunteers.map(|it| it.who.0.as_str()));
        let Who(name, map) = &self.second_profession.who;
        needed.extend(is_here(map).then_some(name.as_str()));
        needed
    }

    pub fn objects_on(&self, here: MapId) -> impl Iterator<Item = Position> {
        let all = self.objects.iter();
        let here = all.filter(move |it| map(&it.map).is_ok_and(|it| it == here));
        here.map(|it| position(it.at))
    }

    /// What somebody on a map does for which answer, besides what quests are about.
    pub fn opens(&self, here: MapId, name: &str) -> Answer<Vec<(DialogId, Opens)>> {
        let mut opens = Vec::new();
        for gate in self.gates.iter().filter(|gate| gate.who.0 == name) {
            if map(&gate.who.1)? == here {
                let quest = gate.only_with.as_deref().map(quest).transpose()?;
                opens.push((answer(&gate.answer)?, Opens::Way(map(&gate.to)?, quest)));
            }
        }
        for it in self.volunteers.iter().filter(|it| it.who.0 == name) {
            if map(&it.who.1)? == here {
                opens.push((
                    answer(&it.answer)?,
                    Opens::Heroes(it.heroes.clone(), it.level),
                ));
            }
        }
        let chooses = &self.second_profession;
        if chooses.who.0 == name && map(&chooses.who.1)? == here {
            let quest = quest(&chooses.quest)?;
            for (name, said) in &chooses.answers {
                let profession = Profession::from_name(name);
                let profession = profession.ok_or_else(|| format!("{name:?} is no profession"))?;
                let after = chooses.after.get(name);
                let after = after.ok_or_else(|| format!("nothing comes before {name:?}"))?;
                let what = Opens::Profession {
                    profession,
                    quest,
                    after: self::quest(after)?,
                };
                opens.push((answer(said)?, what));
            }
            opens.push((answer(&chooses.ends)?, Opens::Ends(quest)));
        }
        Ok(opens)
    }

    /// Those who can join, as they are then.
    pub fn heroes(&self, loader: &mut Loader) -> Answer<Heroes> {
        let heroes = self.heroes.iter().map(|(name, is)| {
            let hero = gw_data::heroes::by_name(name);
            let hero = hero.ok_or_else(|| format!("{name:?} is no hero"))?;
            let profession = Profession::from_name(&is.profession);
            let profession =
                profession.ok_or_else(|| format!("{:?} is no profession", is.profession))?;
            let skills = self::skills(loader.home, &is.skills)?;
            let fighter = loader.hero(profession, &skills, &is.ranks)?;
            Ok((name.clone(), (hero.id, fighter)))
        });
        heroes.collect()
    }

    pub fn arrives(&self, here: MapId) -> Option<Position> {
        let mut all = self.arrivals.iter();
        let found = all.find(|(name, _)| map(name).is_ok_and(|it| it == here));
        found.map(|(_, at)| position(*at))
    }

    /// Whether a character below level 20 is as good as one of level 20 on this map.
    pub fn lifts(&self, here: MapId) -> bool {
        let mut all = self.lifts.iter();
        all.any(|name| map(name).is_ok_and(|it| it == here))
    }

    /// Everywhere one can get from a map, without the maps behind one of them that cannot be played.
    pub fn all_from(&self, start: MapId, leads: impl Fn(MapId) -> Vec<MapId>) -> Vec<MapId> {
        let mut all = vec![start];
        let mut next = VecDeque::from([start]);
        while let Some(here) = next.pop_front() {
            let exits = connections::exits(here).chain(connections::unmarked_exits(here));
            let exits = exits.map(|it| it.to);
            let gates = self.gates.iter().filter_map(|gate| {
                let (from, to) = (map(&gate.who.1).ok()?, map(&gate.to).ok()?);
                (from == here).then_some(to)
            });
            let new: Vec<_> = exits.chain(gates).chain(leads(here)).collect();
            for map in new {
                if !all.contains(&map) {
                    all.push(map);
                    next.push_back(map);
                }
            }
        }
        all
    }

    /// Where the marker of a quest is on each map if the next thing to do is there: on other maps, at the exit or the person that leads
    /// there on the shortest way.
    fn marks(&self, to: MapId, at: Position, people: &mut People) -> Answer<Marks> {
        let mut marks = vec![(to, at)];
        let mut next = VecDeque::from([to]);
        let mut ways: Vec<(MapId, MapId, Position)> = Vec::new();
        for gate in &self.gates {
            let from = map(&gate.who.1)?;
            let (at, ..) = people.find(from, &gate.who.0)?;
            ways.push((from, map(&gate.to)?, at));
        }
        while let Some(here) = next.pop_front() {
            let exits = connections::exits(here).filter_map(|back| {
                let mut there = connections::exits(back.to);
                let exit = there.find(|it| maps::without_festival(it.to) == here)?;
                Some((back.to, exit.at))
            });
            let gates = ways.iter().filter(|(_, to, _)| *to == here);
            let gates = gates.map(|(from, _, at)| (*from, *at));
            for (from, at) in exits.chain(gates).collect::<Vec<_>>() {
                if marks.iter().all(|(known, _)| *known != from) {
                    marks.push((from, at));
                    next.push_back(from);
                }
            }
        }
        Ok(marks)
    }

    /// All quests that a character of this side can do. `mission` puts together what is played for one.
    pub fn tasks(
        &self,
        people: &mut People,
        side: Faction,
        heroes: &Heroes,
        mut mission: impl FnMut(&missions::Known) -> Answer<gw_sim::mission::Mission>,
    ) -> Answer<Vec<Task>> {
        let mut tasks = Vec::new();
        for it in &self.quests {
            let is_for = it.side.as_deref();
            if is_for.is_some_and(|name| !format!("{side:?}").eq_ignore_ascii_case(name)) {
                continue;
            }
            let person = |Who(name, place): &Who| -> Answer<Person> {
                Ok(Person {
                    map: map(place)?,
                    name: name.clone(),
                })
            };
            let to = match it.to.as_ref().map(person).transpose()? {
                Some(to) => {
                    let (place, ..) = people.find(to.map, &to.name)?;
                    let last = self.marks(to.map, place, people)?;
                    Some((to, last))
                }
                None => None,
            };
            let last = to.as_ref().map(|(_, last)| last.clone());
            let last = last.unwrap_or_default();
            let mut parts = Vec::new();
            for part in &it.parts {
                parts.push(match part {
                    Does::Talk(name, map) => {
                        let who = person(&Who(name.clone(), map.clone()))?;
                        let (at, ..) = people.find(who.map, &who.name)?;
                        let marks = self.marks(who.map, at, people)?;
                        (Part::Talk(who), marks)
                    }
                    Does::Hand(name, map) => {
                        let to = person(&Who(name.clone(), map.clone()))?;
                        let (at, ..) = people.find(to.map, &to.name)?;
                        let marks = self.marks(to.map, at, people)?;
                        let what = THING.into();
                        (Part::Hand { to, what }, marks)
                    }
                    Does::Reach(name) => {
                        let map = map(name)?;
                        let mut marks = self.marks(map, Position::default(), people)?;
                        // Nobody knows where on the map itself
                        marks.retain(|(other, _)| *other != map);
                        (Part::Reach(map), marks)
                    }
                    Does::Points(points) => (Part::Points(side, *points), last.clone()),
                    Does::Bring(model, count, from) => {
                        let part = Part::Bring {
                            what: ModelId(*model),
                            count: *count,
                            from: Some(from.clone()),
                        };
                        (part, last.clone())
                    }
                    Does::Company(count) => (Part::Company(*count), last.clone()),
                    Does::Hero(name) => {
                        let found = heroes.get(name);
                        let (id, is) = found.ok_or_else(|| nobody(name))?;
                        (Part::Hero(*id, Arc::new(is.clone())), Vec::new())
                    }
                    Does::Begins(name) => (Part::Begins(quest(name)?), Vec::new()),
                    Does::Ends => (Part::Ends, Vec::new()),
                    Does::Fight(fight) => {
                        let map = map(&fight.map)?;
                        let played = self.fight(people.home, fight)?;
                        let known = missions::of_quest(&it.name, map, &played)?;
                        let mission = Arc::new(mission(&known)?);
                        let marks = self.marks(map, position(fight.at), people)?;
                        (Part::Play { map, mission }, marks)
                    }
                    Does::Play {
                        map: name,
                        at,
                        mission: played,
                    } => {
                        let map = map(name)?;
                        let known = missions::of_quest(&it.name, map, played)?;
                        let mission = Arc::new(mission(&known)?);
                        let marks = self.marks(map, position(*at), people)?;
                        (Part::Play { map, mission }, marks)
                    }
                });
            }
            let needs = it.needs.iter().map(|name| quest(name));
            tasks.push(Task {
                id: quest(&it.quest)?,
                name: it.name.clone(),
                from: it.from.as_ref().map(person).transpose()?,
                needs: needs.collect::<Answer<_>>()?,
                teaches: skills(people.home, &it.teaches)?,
                parts,
                together: it.together.map(|(first, last)| first..=last),
                to,
                gives: self.reward(people.home, it, side)?,
            });
        }
        Ok(tasks)
    }

    fn reward(&self, home: &Path, quest: &Quest, side: Faction) -> Answer<Reward> {
        let mut reward = Reward::default();
        for given in world::rewards(home, &quest.name)? {
            if given.only_if.is_some() {
                continue;
            }
            // The wiki writes some with a small letter, and some with an `s`
            let what = given.what.to_lowercase();
            match what.trim_end_matches('s') {
                "experience" => reward.experience += given.amount,
                "gold" => reward.gold += given.amount,
                "skill point" => reward.skill_points += given.amount,
                "attribute point" => reward.attribute_points += given.amount,
                "kurzick faction" | "luxon faction" => {
                    reward.points = Some((side, given.amount));
                }
                _ => {}
            }
        }
        if let Some(points) = quest.experience {
            reward.experience = points;
        }
        Ok(reward)
    }

    /// As the file of a mission has it.
    fn fight(&self, home: &Path, fight: &Fight) -> Answer<Value> {
        let [x, y] = fight.at;
        let mut teams = Vec::new();
        let mut steps = Vec::new();
        for (number, wave) in fight.foes.iter().enumerate() {
            let team = format!("Foes {}", number + 1);
            let mut foes = Vec::new();
            for (kind, level, count) in wave {
                let is_known = !world::known_foes(home, kind)?.is_empty();
                for _ in 0..*count {
                    // In rows of four
                    let (column, row) = (foes.len() % 4, foes.len() / 4);
                    let (across, along) = (column as f32 - 1.5, row as f32);
                    let at = [x + across * APART, y + along * APART];
                    foes.push(match is_known {
                        true => json!({"kind": kind, "level": level, "at": at}),
                        // It has no skills, and the weapon that most have
                        false => json!({"model": 0, "name": kind, "level": level, "at": at}),
                    });
                }
            }
            teams.push(json!({"name": team, "foes": foes}));
            let needs = match number {
                0 => json!([{"near": {"at": fight.at, "within": fight.within}}]),
                _ => json!([{"dead": format!("Foes {number}")}]),
            };
            let name = format!("{team} come");
            steps.push(json!({"name": name, "needs": needs, "does": [{"come": team}]}));
        }
        let is_near = json!({"near": {"at": fight.at, "within": fight.within}});
        let mut ends = vec![is_near.clone()];
        if !fight.foes.is_empty() {
            ends = vec![json!({"dead": format!("Foes {}", fight.foes.len())})];
        }
        let mut allies = Vec::new();
        for helper in &fight.with {
            let name = &helper.who;
            let is = self.fighters.get(name);
            let is = is.ok_or_else(|| format!("nobody knows how {name} fights"))?;
            let level = u32::from(helper.level);
            let rank = |rank: &u32| (rank * level).div_ceil(20);
            let ranks = is.ranks.iter().map(|(name, it)| (name.clone(), rank(it)));
            let ranks: BTreeMap<_, _> = ranks.collect();
            allies.push(json!({
                "name": name,
                "goes_along": helper.goes_along,
                "fights": {
                    "model": is.model,
                    "level": level,
                    "profession": is.profession,
                    "at": helper.at,
                    "skills": is.skills,
                    "ranks": ranks,
                    "must_live": helper.must_live,
                },
            }));
        }
        for helper in fight.with.iter().filter(|it| !it.walks.is_empty()) {
            let who = &helper.who;
            let way = way(home, map(&fight.map)?, helper.at, &helper.walks)?;
            let near = json!({"near": {"at": helper.at, "within": BEGINS_WITHIN}});
            steps.push(json!({
                "name": format!("{who} sets out"),
                "needs": [near],
                "does": [{"walk": {"who": who, "way": way}}],
            }));
            let last = helper.walks.last();
            ends.push(json!({"there": {"who": who, "at": last, "within": THERE_WITHIN}}));
        }
        let mut things = Vec::new();
        if let Some(model) = fight.about {
            things.push(json!({"name": THING, "model": model, "at": fight.at, "is": "bundle"}));
            steps.push(json!({"name": "It is free", "needs": ends, "does": [{"free": THING}]}));
            ends = vec![json!({"taken": THING})];
        }
        steps.push(json!({"name": "It is done", "needs": ends, "does": ["win"]}));
        Ok(json!({"teams": teams, "allies": allies, "things": things, "steps": steps}))
    }
}

/// From place to place around everything that is in between.
pub(super) fn way(
    home: &Path,
    map: MapId,
    from: [f32; 2],
    stops: &[[f32; 2]],
) -> Answer<Vec<[f32; 2]>> {
    let ground = world::ground(home, map.0, false)?;
    let ground = ground.ok_or_else(|| format!("the ground of map {map} is not known"))?;
    let ground = WalkMap::new(&walkable(&ground));
    let cell = |at: [f32; 2]| {
        let found = ground.nearest_walkable(position(at), None, BESIDE);
        found.ok_or_else(|| format!("there is no ground at {at:?} on map {map}"))
    };
    let mut way = Vec::new();
    let mut here = cell(from)?;
    for stop in stops {
        let there = cell(*stop)?;
        let search = ground.search_from(here);
        if !search.is_reached(there) {
            return Err(format!("nobody gets to {stop:?} on map {map}"));
        }
        let leg = ground.way_to(&search, there);
        way.extend(leg.iter().map(|it| [it.position.x, it.position.y]));
        here = there;
    }
    Ok(way)
}

fn of<T>(all: &BTreeMap<String, T>, profession: Profession) -> Option<&T> {
    let mut all = all.iter();
    let found = all.find(|(name, _)| Profession::from_name(name) == Some(profession));
    found.map(|(_, it)| it)
}
