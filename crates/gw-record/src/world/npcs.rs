//! One file for each map with its NPCs: where they stand, what they say, and what they sell for which price.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use gw_api::quests::quest_of;
use gw_core::DialogId;
use serde::{Deserialize, Serialize};

use super::{Answer, at, check, distance, file_name, read, write};
use crate::entry::{Side, Ware as Seen, What};

/// In the folder `world`.
const FOLDER: &str = "npcs";
const FORMAT: &str = "Rust4GW NPCs";
/// NPCs of one kind this close together, in different runs, are the same one.
const SAME_PLACE: f32 = 300.0;

/// The file of a map.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NpcFile {
    format: String,
    version: u32,
    pub id: u32,
    pub name: Option<String>,
    /// Sorted by name.
    pub npcs: Vec<Npc>,
    /// As in the file of the map with the foes: no recording counts twice.
    pub visits: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Npc {
    /// In the language of the game. What it does is mostly in brackets, such as `[Merchant]`.
    pub name: Option<String>,
    pub model: u32,
    pub level: u8,
    pub profession: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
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
    /// All pages of its dialog that somebody has opened. They can depend on the quests of the character.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<Page>,
    /// `merchant`, `trader`, `collector`, `crafter` or `weaponsmith`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shop: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wares: Vec<Ware>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    /// The answer that leads here. `None`: it comes first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<u32>,
    pub text: Option<String>,
    pub offers: Vec<Offer>,
}

/// What can be chosen on a page.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    /// What a bot sends as the dialog.
    pub id: u32,
    pub text: Option<String>,
    /// The quest it is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quest: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quest_name: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<(u32, u32)>,
    /// Damage, armor and upgrades, as the game has them.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mods: String,
}

/// The NPCs of one stay on a map, as a recording has it.
pub(super) struct Met {
    pub map: u32,
    pub name: Option<String>,
    pub visit: String,
    npcs: BTreeMap<u32, Person>,
    gone: Vec<Person>,
    /// By the number of the item.
    prices: BTreeMap<u32, (u32, u32)>,
}

#[derive(Default)]
struct Person {
    npc: Npc,
    is_placed: bool,
    /// The numbers of its wares, in their order.
    items: Vec<u32>,
}

impl Met {
    pub fn new(map: u32, name: Option<String>, visit: String) -> Self {
        Self {
            map,
            name,
            visit,
            npcs: BTreeMap::new(),
            gone: Vec::new(),
            prices: BTreeMap::new(),
        }
    }

    pub fn hears(&mut self, what: &What) {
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
                for place in all {
                    let person = self.npcs.get_mut(&place.a);
                    if let Some(person) = person.filter(|person| !person.is_placed) {
                        person.is_placed = true;
                        let npc = &mut person.npc;
                        (npc.x, npc.y) = (place.x, place.y);
                        (npc.plane, npc.looks) = (place.p, place.r);
                    }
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
            What::Shop { agent, kind, wares } => {
                if let Some(person) = self.npcs.get_mut(agent) {
                    person.npc.shop = Some(kind.clone());
                    person.items = wares.iter().map(|ware| ware.item).collect();
                    person.npc.wares = wares.iter().map(|it| ware(it, kind)).collect();
                }
            }
            What::Price { item, price } => {
                let known = self.prices.entry(*item).or_insert((*price, *price));
                *known = both(*known, (*price, *price));
            }
            _ => {}
        }
    }

    fn npcs(self) -> impl Iterator<Item = Npc> {
        let prices = self.prices;
        let people = self.npcs.into_values().chain(self.gone);
        let people = people.filter(|person| person.is_placed);
        people.map(move |mut person| {
            for (ware, item) in person.npc.wares.iter_mut().zip(&person.items) {
                ware.price = prices.get(item).copied().or(ware.price);
            }
            person.npc
        })
    }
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
        let mut is_new = false;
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

/// The files, for as long as this program may change them.
pub(super) struct Npcs {
    folder: PathBuf,
    /// Those that were changed.
    maps: BTreeMap<u32, (PathBuf, NpcFile)>,
}

impl Npcs {
    pub fn new(world: &Path) -> Self {
        Self {
            folder: world.join(FOLDER),
            maps: BTreeMap::new(),
        }
    }

    pub fn is_changed(&self) -> bool {
        !self.maps.is_empty()
    }

    /// The files of all maps. None if the folder is not there.
    pub fn all(&self) -> Answer<Vec<NpcFile>> {
        let entries = match fs::read_dir(&self.folder) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries.map_err(|error| at(&self.folder, error))?,
        };
        let mut files = Vec::new();
        for path in entries.filter_map(|entry| Some(entry.ok()?.path())) {
            if path.extension().is_some_and(|it| it == "json") {
                files.extend(read_file(&path)?);
            }
        }
        files.sort_by_key(|file| file.id);
        Ok(files)
    }

    fn path_of(&self, id: u32, name: &Option<String>) -> PathBuf {
        let short = file_name(name.as_deref().unwrap_or_default());
        self.folder.join(format!("{id} {short}.json"))
    }

    /// For reading all recordings again.
    pub fn clear(&mut self) -> Answer<()> {
        for mut file in self.all()? {
            file.npcs.clear();
            file.visits.clear();
            let path = self.path_of(file.id, &file.name);
            self.maps.insert(file.id, (path, file));
        }
        Ok(())
    }

    /// Gives how many NPCs are new, or have something new. A stay that is in already is not added again.
    pub fn add(&mut self, met: Met) -> Answer<usize> {
        let (id, name, visit) = (met.map, met.name.clone(), met.visit.clone());
        let mut npcs = met.npcs().peekable();
        if npcs.peek().is_none() {
            return Ok(0);
        }
        let (path, mut file) = match self.maps.remove(&id) {
            Some(open) => open,
            None => {
                let path = self.path_of(id, &name);
                let file = read_file(&path)?.unwrap_or(NpcFile {
                    format: FORMAT.into(),
                    version: 1,
                    id,
                    name,
                    npcs: Vec::new(),
                    visits: BTreeSet::new(),
                });
                (path, file)
            }
        };
        let mut added = 0;
        if file.visits.insert(visit) {
            for npc in npcs {
                added += usize::from(file.add(npc));
            }
        }
        self.maps.insert(id, (path, file));
        Ok(added)
    }

    pub fn save(&self) -> Answer<()> {
        if self.is_changed() {
            fs::create_dir_all(&self.folder).map_err(|error| at(&self.folder, error))?;
        }
        for (path, file) in self.maps.values() {
            write(path, file)?;
        }
        Ok(())
    }
}

fn read_file(path: &Path) -> Answer<Option<NpcFile>> {
    let file: Option<NpcFile> = read(path)?;
    if let Some(file) = &file {
        check(path, (&file.format, file.version), FORMAT)?;
    }
    Ok(file)
}

impl NpcFile {
    fn add(&mut self, new: Npc) -> bool {
        let away = |npc: &Npc| distance((npc.x, npc.y), (new.x, new.y));
        let same = self.npcs.iter_mut().filter(|npc| npc.model == new.model);
        let nearest = same.min_by(|one, other| away(one).total_cmp(&away(other)));
        let is_new = match nearest.filter(|npc| away(npc) <= SAME_PLACE) {
            Some(npc) => npc.add(new),
            None => {
                self.npcs.push(new);
                true
            }
        };
        let place = |npc: &Npc| (npc.name.clone(), npc.model, npc.x, npc.y);
        self.npcs.sort_by_key(place);
        is_new
    }
}
