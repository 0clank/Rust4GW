//! The tables about NPCs: where they stand, what they say, and what they sell for which price.

use std::collections::{BTreeMap, BTreeSet};

use gw_api::quests::quest_of;
use gw_core::DialogId;
use rusqlite::{Connection, Params};

use super::animals::Animals;
use super::db::{self, Sql, all, put};
use super::party::Party;
use super::runs::Haul;
use super::spots::Spots;
use super::{
    ARRIVING, EDGE_OF_SIGHT, JUMP, MOMENT, MOST_POINTS, PATROL, Point, QUIET_RUN, STEP, WALKING,
    distance,
};
use crate::entry::{Place, Side, Ware as Seen, What};

/// NPCs of one kind this close together, in different runs, are the same one.
const SAME_PLACE: f32 = 300.0;
/// One that goes along stays this close to the player.
const CLOSE: f32 = 1_500.0;
/// And meanwhile gets at least this far. In 60 recordings the six who did, such as Master Togo in Zen Daijun, got 7,000 to 13,300 far,
/// and all others at most 3,800, such as caravans and guards whom the player met on their way.
const ALONG: f32 = 5_000.0;
/// Whoever suddenly stands close to the player, instead of coming into sight at the edge of the compass, and then has at most so many
/// milliseconds until its death or the next map, belongs to a scene of a mission. Those were Master Togo and Brother Mhenlo 1.5 s before
/// the end of Unwaking Waters, and in Imperial Sanctum Master Togo, whom Shiro kills, and four envoys 2.4 s before the end.
const SCENE: u64 = 5_000;

/// Those of a map.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NpcsOfMap {
    pub id: u32,
    pub name: Option<String>,
    /// Sorted by name.
    pub npcs: Vec<Npc>,
    /// As in the visits of the map: no recording counts twice.
    pub visits: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Npc {
    /// In the language of the game. What it does is mostly in brackets, such as `[Merchant]`.
    pub name: Option<String>,
    pub model: u32,
    pub level: u8,
    pub profession: Option<String>,
    pub secondary: Option<String>,
    /// Where it was first seen.
    pub x: i32,
    pub y: i32,
    /// The level it stands on.
    pub plane: u32,
    /// Degrees.
    pub looks: i32,
    /// In so many visits.
    pub seen: u32,
    /// It walked along with the player in one of them, as in a mission.
    pub goes_along: bool,
    /// Where it walks back and forth, or a part of that. Empty if nobody has seen it walk.
    pub way: Vec<Point>,
    /// Way per second on it.
    pub patrol_speed: Option<u32>,
    /// All pages of its dialog that somebody has opened. They can depend on the quests of the character.
    pub pages: Vec<Page>,
    /// `merchant`, `trader`, `collector`, `crafter` or `weaponsmith`.
    pub shop: Option<String>,
    pub wares: Vec<Ware>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    /// The answer that leads here. `None`: it comes first.
    pub after: Option<u32>,
    pub text: Option<String>,
    pub offers: Vec<Offer>,
}

/// What can be chosen on a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    /// What a bot sends as the dialog.
    pub id: u32,
    pub text: Option<String>,
    /// The quest it is about.
    pub quest: Option<u32>,
    pub quest_name: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ware {
    pub name: Option<String>,
    pub model: u32,
    /// As the game has it.
    pub kind: u32,
    /// What a merchant pays for one.
    pub value: u32,
    /// So many are sold at once.
    pub pieces: u32,
    /// Lowest and highest gold that was asked for them. `None`: not known, or it is no matter of gold alone, as with collectors
    /// and crafters.
    pub price: Option<(u32, u32)>,
    /// Damage, armor and upgrades, as the game has them.
    pub mods: String,
}

/// The NPCs of one stay on a map, as a recording has it.
pub(super) struct Met {
    pub map: u32,
    pub name: Option<String>,
    pub visit: String,
    /// As in [`super::Stay`].
    pub also: Vec<String>,
    /// When the player got here.
    began: u64,
    /// All levels of the ground that were closed at some time.
    pub doors: BTreeSet<u32>,
    pub animals: Animals,
    pub party: Party,
    pub haul: Haul,
    pub spots: Spots,
    /// The player, and where that is.
    me: Option<(u32, Option<(i32, i32)>)>,
    npcs: BTreeMap<u32, Person>,
    gone: Vec<Person>,
    /// By the number of the item.
    prices: BTreeMap<u32, (u32, u32)>,
    /// Of wares, by their number.
    names: BTreeMap<u32, String>,
}

#[derive(Default)]
struct Person {
    npc: Npc,
    /// Where it was last seen. `None`: nowhere yet.
    at: Option<Point>,
    seen_at: u64,
    /// The game put it next to the player, from far away. In Imperial Sanctum, Brother Mhenlo walks 4,000 behind the player until a
    /// scene, and then fights along. https://wiki.guildwars.com/wiki/Imperial_Sanctum/Guide: he goes back and forth between groups
    is_brought: bool,
    /// When it suddenly stood close to the player. `None`: it came into sight as others do.
    appeared: Option<u64>,
    /// Where it was when it came close to the player. `None`: it is not close.
    close_since: Option<Point>,
    /// How far it got from there at most, each time that it was close.
    along: f32,
    /// Where it walked since it was last out of sight, and how fast.
    walks: Vec<Point>,
    speeds: Vec<u32>,
    /// When it began to move, and where it went since then. A fight can still come of it.
    lately: Option<(u64, Vec<(Point, u32)>)>,
    has_fought: bool,
    /// The numbers of its wares, in their order.
    items: Vec<u32>,
}

impl Person {
    fn goes_along(&self) -> bool {
        self.along >= ALONG || self.is_brought
    }

    /// If it dies now, or the player gets to another map.
    fn is_of_scene(&self, t: u64) -> bool {
        self.appeared
            .is_some_and(|appeared| t.saturating_sub(appeared) <= SCENE)
    }

    fn walks_to(&mut self, t: u64, place: &Place) {
        let here = (place.x, place.y);
        self.at = Some(here);
        // After a fight it runs back to its place, or follows whoever needs healing. The wiki says that of priests:
        // https://wiki.guildwars.com/wiki/Kurzick_Priest
        if self.has_fought {
            return;
        }
        if place.f || place.hp < 100 {
            self.has_fought = true;
            self.lately = None;
            self.end_way();
            return;
        }
        let lately = self.lately.iter().flat_map(|(_, looks)| looks).last();
        let last = lately.map(|(point, _)| point).or(self.walks.last());
        // It was out of sight, and nobody knows how it got here
        if last.is_some_and(|last| distance(*last, here) > 3.0 * STEP) {
            self.is_lost();
        }
        if place.v > 0 {
            let (_, looks) = self.lately.get_or_insert_with(|| (t, Vec::new()));
            looks.push((here, place.v));
        }
        // It did not go to a fight. Some guards always run on their patrol
        if let Some((_, looks)) = self.lately.take_if(|(since, _)| t - *since >= QUIET_RUN) {
            self.goes(looks);
        }
    }

    /// Out of sight, or the recording has ended. Whoever ran could have been on its way to a fight.
    fn is_lost(&mut self) {
        if let Some((_, looks)) = self.lately.take()
            && looks.iter().all(|(_, speed)| *speed <= WALKING)
        {
            self.goes(looks);
        }
        self.end_way();
    }

    fn goes(&mut self, looks: Vec<(Point, u32)>) {
        for (here, speed) in looks {
            if self.walks.len() < MOST_POINTS {
                let last = self.walks.last().copied();
                if last.is_none_or(|last| distance(last, here) >= STEP) {
                    self.walks.push(here);
                }
                self.speeds.push(speed);
            }
        }
    }

    /// Whether it still goes along, now that one of them has moved.
    fn is_near(&mut self, me: Point) {
        let Some(at) = self.at else {
            return;
        };
        if distance(me, at) > CLOSE {
            self.close_since = None;
            return;
        }
        let since = *self.close_since.get_or_insert(at);
        self.along = self.along.max(distance(since, at));
    }

    /// Keeps the way if it is the longest so far. Less than [`PATROL`] is standing around.
    fn end_way(&mut self) {
        let (way, mut speeds) = (
            std::mem::take(&mut self.walks),
            std::mem::take(&mut self.speeds),
        );
        let first = way.first().copied().unwrap_or_default();
        let is_patrol = way.iter().any(|it| distance(first, *it) >= PATROL);
        if is_patrol && way.len() > self.npc.way.len() {
            speeds.sort_unstable();
            self.npc.patrol_speed = speeds.get(speeds.len() / 2).copied();
            self.npc.way = way;
        }
    }
}

impl Met {
    pub fn new(map: u32, name: Option<String>, visit: String, began: u64) -> Self {
        Self {
            map,
            name,
            visit,
            also: Vec::new(),
            began,
            doors: BTreeSet::new(),
            animals: Animals::default(),
            party: Party::default(),
            haul: Haul::default(),
            spots: Spots::default(),
            me: None,
            npcs: BTreeMap::new(),
            gone: Vec::new(),
            prices: BTreeMap::new(),
            names: BTreeMap::new(),
        }
    }

    pub fn hears(&mut self, t: u64, what: &What) {
        self.animals.hears(what);
        self.party.hears(t, what);
        self.haul.hears(t.saturating_sub(self.began), what);
        self.spots.hears(t, what);
        match what {
            What::Seen {
                agent,
                side,
                model,
                level,
                profession,
                secondary,
                ..
            } => {
                if *side == Side::Me {
                    self.me = Some((*agent, None));
                }
                let is_npc = *side == Side::Npc;
                let is_other = |it: &mut Person| !is_npc || it.npc.model != *model;
                // Its number belongs to somebody else now
                if self.npcs.get_mut(agent).is_some_and(is_other) {
                    self.gone.extend(self.npcs.remove(agent));
                }
                if !is_npc {
                    return;
                }
                let npc = &mut self.npcs.entry(*agent).or_default().npc;
                npc.model = *model;
                npc.level = *level;
                npc.profession.clone_from(profession);
                npc.secondary.clone_from(secondary);
                npc.seen = 1;
            }
            What::Places { all } => {
                for place in all.iter().filter(|place| place.is_on_map()) {
                    if let Some((me, at)) = &mut self.me
                        && *me == place.a
                    {
                        *at = Some((place.x, place.y));
                    }
                    let Some(person) = self.npcs.get_mut(&place.a) else {
                        continue;
                    };
                    if person.at.is_none() {
                        let npc = &mut person.npc;
                        (npc.x, npc.y) = (place.x, place.y);
                        (npc.plane, npc.looks) = (place.p, place.r);
                        let me = self.me.and_then(|(_, at)| at);
                        let is_close =
                            me.is_some_and(|me| distance(me, (place.x, place.y)) < EDGE_OF_SIGHT);
                        person.appeared = (is_close && t > self.began + ARRIVING).then_some(t);
                    }
                    let here = (place.x, place.y);
                    let has_jumped = person.at.is_some_and(|at| distance(at, here) > JUMP);
                    let me = self.me.and_then(|(_, at)| at);
                    person.is_brought |= has_jumped
                        && t - person.seen_at <= MOMENT
                        && me.is_some_and(|me| distance(me, here) <= CLOSE);
                    person.seen_at = t;
                    person.walks_to(t, place);
                }
                if let Some((_, Some(me))) = self.me {
                    for person in self.npcs.values_mut() {
                        person.is_near(me);
                    }
                }
            }
            What::Doors { closed } => self.doors.extend(closed),
            What::Died { agent } => {
                if self.npcs.get(agent).is_some_and(|it| it.is_of_scene(t)) {
                    self.npcs.remove(agent);
                }
            }
            What::Name { agent, name } => {
                if let Some(person) = self.npcs.get_mut(agent) {
                    person.npc.name = Some(name.clone());
                }
            }
            What::Talk {
                agent,
                after,
                text,
                offers,
            } => {
                let offers = offers.iter().map(|offer| {
                    let quest = quest_of(DialogId(offer.id)).map(|(quest, _)| quest);
                    let name = quest
                        .and_then(|quest| gw_data::quests::display_name(gw_data::QuestId(quest.0)));
                    Offer {
                        id: offer.id,
                        text: offer.text.clone(),
                        quest: quest.map(|quest| quest.0),
                        quest_name: name.map(str::to_owned),
                    }
                });
                let page = Page {
                    after: *after,
                    text: text.clone(),
                    offers: offers.collect(),
                };
                if let Some(person) = self.npcs.get_mut(agent) {
                    person.npc.add_page(page);
                }
            }
            What::Shop {
                agent,
                kind,
                counts,
                wares,
            } => {
                for ware in wares {
                    if let Some(name) = &ware.name {
                        self.names.insert(ware.item, name.clone());
                    }
                }
                // `other 10` is a skill trainer. The game does not tell what they teach
                let is_shop = !kind.starts_with("other ");
                if let Some(person) = self.npcs.get_mut(agent).filter(|_| is_shop) {
                    // Older recordings have the page for selling too, which is that of a merchant for all shops
                    let is_page = kind == "merchant" && person.npc.shop.is_some();
                    let kind = person
                        .npc
                        .shop
                        .take()
                        .filter(|_| is_page)
                        .unwrap_or(kind.clone());
                    let wares = own_wares(counts, wares);
                    // They could not be read
                    if !wares.is_empty() {
                        person.items = wares.iter().map(|ware| ware.item).collect();
                        person.npc.wares = wares.iter().map(|it| ware(it, &kind)).collect();
                    }
                    person.npc.shop = Some(kind);
                }
            }
            What::Price { item, price } => {
                let known = self.prices.entry(*item).or_insert((*price, *price));
                *known = both(*known, (*price, *price));
            }
            _ => {}
        }
    }

    /// The player gets from an explorable area or a mission to another map.
    pub fn ends(&mut self, t: u64) {
        self.npcs.retain(|_, person| !person.is_of_scene(t));
    }

    /// Without the pets of those who go along with the player.
    pub fn take_animals(&mut self) -> Animals {
        let mut animals = std::mem::take(&mut self.animals);
        let people = self.npcs.values().chain(&self.gone);
        for person in people.filter(|person| person.at.is_some() && person.goes_along()) {
            animals.leave_out_pets_of((person.npc.x, person.npc.y));
        }
        animals
    }

    fn npcs(self) -> impl Iterator<Item = Npc> {
        let (prices, names) = (self.prices, self.names);
        let people = self.npcs.into_values().chain(self.gone);
        let people = people.filter(|person| person.at.is_some());
        people.map(move |mut person| {
            person.is_lost();
            person.npc.goes_along = person.goes_along();
            // It walks where the player walks
            if person.npc.goes_along {
                (person.npc.way, person.npc.patrol_speed) = (Vec::new(), None);
            }
            for (ware, item) in person.npc.wares.iter_mut().zip(&person.items) {
                ware.price = prices.get(item).copied().or(ware.price);
                // The game can name one later, when another shop is open
                ware.name = ware.name.take().or_else(|| names.get(item).cloned());
            }
            person.npc
        })
    }
}

/// Older recordings have more in the list of a shop. A trader's begins with what the player could sell there, and the second
/// number says how many. Behind the wares there can be those of the shop before, which have lower numbers.
fn own_wares<'a>(counts: &[u32], wares: &'a [Seen]) -> &'a [Seen] {
    let (all, of_the_player) = match counts {
        [] => {
            let falls = wares.windows(2).position(|two| two[1].item < two[0].item);
            return &wares[..falls.map_or(wares.len(), |place| place + 1)];
        }
        [all] => (*all, 0),
        [all, of_the_player, ..] => (*all, *of_the_player),
    };
    let wares = &wares[..wares.len().min(all as usize)];
    wares.get(of_the_player as usize..).unwrap_or_default()
}

fn ware(ware: &Seen, shop: &str) -> Ware {
    // The original: a merchant sells for twice what it pays. GWA2.au3: BuyItem
    let price = 2 * ware.value * ware.pieces;
    Ware {
        name: ware.name.clone(),
        model: ware.model,
        kind: ware.kind,
        value: ware.value,
        pieces: ware.pieces,
        price: (shop == "merchant" && price > 0).then_some((price, price)),
        mods: ware.mods.clone(),
    }
}

fn both(one: (u32, u32), other: (u32, u32)) -> (u32, u32) {
    (one.0.min(other.0), one.1.max(other.1))
}

impl Npc {
    /// Whether something about it is new.
    fn add(&mut self, new: Npc) -> bool {
        self.seen += 1;
        let mut is_new = new.goes_along && !self.goes_along;
        self.goes_along |= new.goes_along;
        if new.way.len() > self.way.len() {
            is_new = true;
            (self.way, self.patrol_speed) = (new.way, new.patrol_speed);
        }
        if new.name.is_some() && new.name != self.name {
            self.name = new.name;
            is_new = true;
        }
        for page in new.pages {
            is_new |= self.add_page(page);
        }
        self.shop = new.shop.or(self.shop.take());
        for ware in new.wares {
            is_new |= self.add_ware(ware);
        }
        is_new
    }

    /// Between the places where both can be. One on patrol is met anywhere on its way.
    fn away(&self, other: &Self) -> f32 {
        let places = |npc: &Self| [&[(npc.x, npc.y)], &npc.way[..]].concat();
        let others = places(other);
        let own = places(self).into_iter();
        let away = own.flat_map(|one| others.iter().map(move |two| distance(one, *two)));
        away.min_by(f32::total_cmp).unwrap_or(f32::MAX)
    }

    fn add_page(&mut self, new: Page) -> bool {
        let is_same = |old: &&mut Page| (old.after, &old.text) == (new.after, &new.text);
        let Some(old) = self.pages.iter_mut().find(is_same) else {
            self.pages.push(new);
            return true;
        };
        let count = old.offers.len();
        for offer in new.offers {
            let same = old.offers.iter_mut().find(|old| old.id == offer.id);
            match same {
                Some(old) if offer.text.is_some() => *old = offer,
                Some(_) => {}
                None => old.offers.push(offer),
            }
        }
        old.offers.len() > count
    }

    fn add_ware(&mut self, new: Ware) -> bool {
        let is_same = |old: &&mut Ware| {
            let same_name = old.name.is_none() || new.name.is_none() || old.name == new.name;
            (old.model, &old.mods) == (new.model, &new.mods) && same_name
        };
        let Some(old) = self.wares.iter_mut().find(is_same) else {
            self.wares.push(new);
            return true;
        };
        let before = old.clone();
        old.price = match (old.price, new.price) {
            (Some(one), Some(other)) => Some(both(one, other)),
            (one, other) => one.or(other),
        };
        old.name = new.name.or(old.name.take());
        *old != before
    }
}

/// The maps with changes.
#[derive(Default)]
pub(super) struct Npcs(BTreeMap<u32, NpcsOfMap>);

impl Npcs {
    /// Gives how many NPCs are new, or have something new. A stay that is in already is not added again.
    pub fn add(&mut self, db: &Connection, met: Met) -> Sql<usize> {
        let (id, name, visit) = (met.map, met.name.clone(), met.visit.clone());
        let mut npcs = met.npcs().peekable();
        if npcs.peek().is_none() {
            return Ok(0);
        }
        let mut map = match self.0.remove(&id) {
            Some(open) => open,
            None => {
                let found = read(db, "map.id = ?", [id])?.into_iter().next();
                found.unwrap_or(NpcsOfMap {
                    id,
                    name,
                    ..NpcsOfMap::default()
                })
            }
        };
        let mut added = 0;
        if map.visits.insert(visit) {
            added = map.add(npcs);
            self.0.insert(id, map);
        }
        Ok(added)
    }

    pub fn write(&self, db: &Connection) -> Sql<()> {
        self.0.values().try_for_each(|map| write(db, map))
    }
}

/// Those of the maps for which `which` is true.
pub(super) fn read(db: &Connection, which: &str, values: impl Params) -> Sql<Vec<NpcsOfMap>> {
    let sql = format!(
        "SELECT map.id, name FROM map LEFT JOIN location ON location.id = location \
         WHERE map.id IN (SELECT map FROM npc_visit) AND {which} ORDER BY map.id"
    );
    let mut maps = all(db, &sql, values, |row| {
        Ok(NpcsOfMap {
            id: row.get(0)?,
            name: row.get(1)?,
            ..NpcsOfMap::default()
        })
    })?;
    for map in &mut maps {
        let sql = "SELECT recording FROM npc_visit WHERE map = ?";
        map.visits = all(db, sql, [map.id], |row| row.get(0))?
            .into_iter()
            .collect();
        let sql = "SELECT * FROM npc WHERE map = ? ORDER BY id";
        let npcs = all(db, sql, [map.id], |row| {
            let npc = Npc {
                name: row.get("name")?,
                model: row.get("model")?,
                level: row.get("level")?,
                profession: row.get("profession")?,
                secondary: row.get("secondary")?,
                x: row.get("x")?,
                y: row.get("y")?,
                plane: row.get("plane")?,
                looks: row.get("looks")?,
                seen: row.get("seen")?,
                goes_along: row.get("goes_along")?,
                way: Vec::new(),
                patrol_speed: row.get("patrol_speed")?,
                pages: Vec::new(),
                shop: row.get("shop")?,
                wares: Vec::new(),
            };
            Ok((row.get::<_, i64>("id")?, npc))
        })?;
        for (id, mut npc) in npcs {
            npc.pages = pages(db, id)?;
            npc.way = way(db, id)?;
            let sql = "SELECT * FROM npc_ware WHERE npc = ? ORDER BY place";
            npc.wares = all(db, sql, [id], |row| {
                let least: Option<u32> = row.get("least_price")?;
                let most: Option<u32> = row.get("most_price")?;
                Ok(Ware {
                    name: row.get("name")?,
                    model: row.get("model")?,
                    kind: row.get("kind")?,
                    value: row.get("value")?,
                    pieces: row.get("pieces")?,
                    price: least.zip(most),
                    mods: row.get("mods")?,
                })
            })?;
            map.npcs.push(npc);
        }
    }
    Ok(maps)
}

pub(super) fn way(db: &Connection, npc: i64) -> Sql<Vec<Point>> {
    let sql = "SELECT x, y FROM npc_way WHERE npc = ? ORDER BY place";
    all(db, sql, [npc], |row| Ok((row.get(0)?, row.get(1)?)))
}

fn pages(db: &Connection, npc: i64) -> Sql<Vec<Page>> {
    let sql = "SELECT id, after, text FROM npc_page WHERE npc = ? ORDER BY place";
    let mut pages = all(db, sql, [npc], |row| {
        let page = Page {
            after: row.get(1)?,
            text: row.get(2)?,
            offers: Vec::new(),
        };
        Ok((row.get::<_, i64>(0)?, page))
    })?;
    for (id, page) in &mut pages {
        let sql = "SELECT dialog, text, quest, name FROM npc_offer LEFT JOIN quest ON quest.id = quest \
                   WHERE page = ? ORDER BY place";
        page.offers = all(db, sql, [*id], |row| {
            Ok(Offer {
                id: row.get(0)?,
                text: row.get(1)?,
                quest: row.get(2)?,
                quest_name: row.get(3)?,
            })
        })?;
    }
    Ok(pages.into_iter().map(|(_, page)| page).collect())
}

fn write(db: &Connection, map: &NpcsOfMap) -> Sql<()> {
    db::map(db, map.id, map.name.as_deref())?;
    for visit in &map.visits {
        let sql = "INSERT INTO npc_visit (recording, map) VALUES (?, ?) ON CONFLICT DO NOTHING";
        put(db, sql, (visit, map.id))?;
    }
    put(db, "DELETE FROM npc WHERE map = ?", [map.id])?;
    for npc in &map.npcs {
        let sql = "INSERT INTO npc (map, name, model, level, profession, secondary, x, y, plane, looks, seen, shop, goes_along, patrol_speed) \
                   VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
        let values = (
            map.id,
            &npc.name,
            npc.model,
            npc.level,
            &npc.profession,
            &npc.secondary,
            npc.x,
            npc.y,
            npc.plane,
            &npc.looks,
            npc.seen,
            &npc.shop,
            npc.goes_along,
            npc.patrol_speed,
        );
        let id = put(db, sql, values)?;
        for (place, (x, y)) in npc.way.iter().enumerate() {
            let sql = "INSERT INTO npc_way (npc, place, x, y) VALUES (?, ?, ?, ?)";
            put(db, sql, (id, place, x, y))?;
        }
        for (place, page) in npc.pages.iter().enumerate() {
            let sql = "INSERT INTO npc_page (npc, place, after, text) VALUES (?, ?, ?, ?)";
            let page_id = put(db, sql, (id, place, page.after, &page.text))?;
            for (place, offer) in page.offers.iter().enumerate() {
                if let Some(quest) = offer.quest {
                    let sql = "INSERT INTO quest (id, name) VALUES (?, ?) ON CONFLICT DO NOTHING";
                    put(db, sql, (quest, &offer.quest_name))?;
                }
                let sql = "INSERT INTO npc_offer (page, place, dialog, text, quest) VALUES (?, ?, ?, ?, ?)";
                put(
                    db,
                    sql,
                    (page_id, place, offer.id, &offer.text, offer.quest),
                )?;
            }
        }
        for (place, ware) in npc.wares.iter().enumerate() {
            let sql = "INSERT INTO npc_ware \
                       (npc, place, name, model, kind, value, pieces, least_price, most_price, mods) \
                       VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
            let values = (
                id,
                place,
                &ware.name,
                ware.model,
                &ware.kind,
                ware.value,
                ware.pieces,
                ware.price.map(|(least, _)| least),
                ware.price.map(|(_, most)| most),
                &ware.mods,
            );
            put(db, sql, values)?;
        }
    }
    Ok(())
}

impl NpcsOfMap {
    /// All that were seen in one visit. Two of them that stand side by side are not the same one. Those who go along with the player
    /// can begin at another place each time, as the henchmen of the other party in Unwaking Waters do.
    fn add(&mut self, seen: impl Iterator<Item = Npc>) -> usize {
        let mut added = 0;
        let mut taken = vec![false; self.npcs.len()];
        for new in seen {
            let same = self.npcs.iter().enumerate();
            let same = same.filter(|(index, npc)| !taken[*index] && npc.model == new.model);
            let away = same.map(|(index, npc)| (index, npc.away(&new)));
            let same = away.filter(|(index, away)| {
                *away <= SAME_PLACE || (new.goes_along && self.npcs[*index].goes_along)
            });
            let nearest = same.min_by(|one, other| one.1.total_cmp(&other.1));
            let is_new = match nearest {
                Some((index, _)) => {
                    taken[index] = true;
                    self.npcs[index].add(new)
                }
                None => {
                    self.npcs.push(new);
                    taken.push(true);
                    true
                }
            };
            added += usize::from(is_new);
        }
        let place = |npc: &Npc| (npc.name.clone(), npc.model, npc.x, npc.y);
        self.npcs.sort_by_key(place);
        added
    }
}
