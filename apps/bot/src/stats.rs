//! What the runs on a client have brought. A [`Counter`] reads the game when a run begins, once after its preparations, and
//! when it has ended; [`Stats`] adds it up.
//!
//! Items count from the moment the bags were cleared, so that what is stored, sold, salvaged or bought before a run is neither
//! gained nor lost. The original compares the bags after each run and after each clearing: there, what was bought counts as
//! found, and lockpicks that were stored count as broken.
// BotsHub-GUI.au3: UpdateStats, UpdateItemStats

use std::time::Duration;

use gw_api::item_stats::weapon_name;
use gw_core::{BagIndex, ClientId, Control, Event, Game, Item, TitleId};
use gw_data::{ITEM_TYPES, ITEMS, RARITIES};
use gw_json::clearing::{ITEM_PLANNED, ITEMS_DONE};

use crate::worker::SharedClients;

/// The kinds that are counted by their model, with what the user reads.
// BotsHub-GUI.au3: $itemsToCount of UpdateItemStats, and the labels of CreateMainPage
const KINDS: [(&str, &str); 28] = [
    ("GLOB_OF_ECTOPLASM", "Globs of Ectoplasm"),
    ("OBSIDIAN_SHARD", "Obsidian Shards"),
    (LOCKPICK, "Lockpicks"),
    ("MARGONITE_GEMSTONE", "Margonite Gemstones"),
    ("STYGIAN_GEMSTONE", "Stygian Gemstones"),
    ("TITAN_GEMSTONE", "Titan Gemstones"),
    ("TORMENT_GEMSTONE", "Torment Gemstones"),
    ("GLACIAL_STONE", "Glacial Stones"),
    ("DESTROYER_CORE", "Destroyer Cores"),
    ("DIESSA_CHALICE", "Diessa Chalices"),
    ("GOLDEN_RIN_RELIC", "Golden Rin Relics"),
    ("WAR_SUPPLIES", "War Supplies"),
    ("MINISTERIAL_COMMENDATION", "Ministerial Commendations"),
    ("JADE_BRACELET", "Jade Bracelets"),
    ("JADEITE_SHARD", "Jadeite Shards"),
    ("AMBER_CHUNK", "Amber Chunks"),
    ("CHUNK_OF_DRAKE_FLESH", "Chunks of Drake Flesh"),
    ("SKALE_FIN", "Skale Fins"),
    ("WINTERSDAY_GIFT", "Wintersday Gifts"),
    ("BIRTHDAY_CUPCAKE", "Birthday Cupcakes"),
    ("TOT", "Trick-or-Treat Bags"),
    ("SLICE_OF_PUMPKIN_PIE", "Slices of Pumpkin Pie"),
    ("GOLDEN_EGG", "Golden Eggs"),
    ("HONEYCOMB", "Honeycombs"),
    ("FRUITCAKE", "Fruitcakes"),
    ("SUGARY_BLUE_DRINK", "Sugary Blue Drinks"),
    ("CHOCOLATE_BUNNY", "Chocolate Bunnies"),
    ("DELICIOUS_CAKE", "Delicious Cakes"),
];
const LOCKPICK: &str = "LOCKPICK";

// GWA2.au3: GetAsuraTitle, GetDeldrimorTitle and so on
const TITLES: [(TitleId, &str); 8] = [
    (TitleId(38), "Asura"),
    (TitleId(39), "Deldrimor"),
    (TitleId(41), "Norn"),
    (TitleId(40), "Ebon Vanguard"),
    (TitleId(5), "Kurzick"),
    (TitleId(6), "Luxon"),
    (TitleId(20), "Lightbringer"),
    (TitleId(17), "Sunspear"),
];

/// What is in the bags, of the kinds that are counted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Items {
    /// Weapons and armour for salvage with a golden name.
    gold: u32,
    /// The same with a green one.
    green: u32,
    kinds: [u32; KINDS.len()],
}

impl Items {
    // Utils-Storage.au3: CountGoldItems, CountGreenItems, CountTheseItems
    fn add(&mut self, item: &Item) {
        let is_salvage = ITEM_TYPES
            .id("TYPE_ARMOR_SALVAGE")
            .is_some_and(|kind| kind.0 == item.kind);
        if is_salvage || weapon_name(item).is_some() {
            let has = |name| RARITIES.id(name).map(|rarity| rarity.0) == item.rarity;
            self.gold += u32::from(item.rarity.is_some() && has("RARITY_GOLD"));
            self.green += u32::from(item.rarity.is_some() && has("RARITY_GREEN"));
        }
        for (count, (name, _)) in self.kinds.iter_mut().zip(KINDS) {
            if ITEMS.id(name) == Some(item.model) {
                *count += item.quantity;
            }
        }
    }
}

/// `None` for what could not be read. Then it is not counted, instead of guessed.
#[derive(Default)]
struct Snapshot {
    items: Option<Items>,
    gold: Option<i64>,
    experience: Option<u32>,
    titles: [Option<u32>; TITLES.len()],
}

impl Snapshot {
    fn read(game: &dyn Game) -> Self {
        Self {
            items: items(game),
            // With the chest, so that putting gold away changes nothing
            gold: game
                .gold()
                .ok()
                .map(|gold| i64::from(gold.carried) + i64::from(gold.stored)),
            experience: game.experience().ok(),
            titles: TITLES.map(|(title, _)| game.title_points(title).ok()),
        }
    }
}

fn items(game: &dyn Game) -> Option<Items> {
    let mut found = Items::default();
    for index in BagIndex::carried() {
        if let Some(bag) = game.bag(index).ok()? {
            // An item that cannot be read now would look like a new one the next time
            if !bag.is_complete() {
                return None;
            }
            bag.items.iter().for_each(|(_, item)| found.add(item));
        }
    }
    Some(found)
}

/// What was gained in one run or in several.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gains {
    found: Items,
    lockpicks_broken: u32,
    chests: u32,
    experience: u32,
    /// Found and earned, less what was spent.
    gold: i64,
    titles: [u32; TITLES.len()],
}

impl Gains {
    /// Fewer than before means that they were used up or put away, which takes nothing from what was gained.
    fn add_found(&mut self, before: &Items, after: &Items) {
        self.found.gold += after.gold.saturating_sub(before.gold);
        self.found.green += after.green.saturating_sub(before.green);
        let counts = before.kinds.iter().zip(&after.kinds);
        for (sum, (before, after)) in self.found.kinds.iter_mut().zip(counts) {
            *sum += after.saturating_sub(*before);
        }
    }

    fn add(&mut self, other: &Self) {
        self.add_found(&Items::default(), &other.found);
        self.lockpicks_broken += other.lockpicks_broken;
        self.gold += other.gold;
        self.chests += other.chests;
        self.experience += other.experience;
        for (sum, points) in self.titles.iter_mut().zip(other.titles) {
            *sum += points;
        }
    }
}

/// Time to come out of a loading screen after a run, to read what it has brought.
const LOAD_LIMIT: Duration = Duration::from_secs(3);
const LOOK_AGAIN: Duration = Duration::from_millis(50);

/// Counts for one run. Only reads.
pub struct Counter {
    clients: SharedClients,
    client: ClientId,
    game: Box<dyn Game>,
    character: Option<String>,
    start: Snapshot,
    /// The items from which on it is counted.
    from: Option<Items>,
    /// The preparations are over.
    has_steps: bool,
    /// The bags are being cleared.
    is_clearing: bool,
    gains: Gains,
}

impl Counter {
    /// When the run begins. `None` if the client cannot be read.
    pub fn begin(clients: &SharedClients, client: ClientId) -> Option<Self> {
        let game = clients.open(client).ok()?;
        let start = Snapshot::read(&*game);
        Some(Self {
            character: character(clients, client),
            clients: SharedClients::clone(clients),
            client,
            from: start.items.clone(),
            start,
            game,
            has_steps: false,
            is_clearing: false,
            gains: Gains::default(),
        })
    }

    /// Has to get everything that the bot reports. Reads only before and after the bags are cleared, and at the first step.
    pub fn hears(&mut self, event: &Event) {
        match event {
            // Until now a script can have found something
            Event::Message { text, .. } if text.starts_with(ITEM_PLANNED) => {
                if !self.is_clearing && self.has_steps {
                    self.count_from_now(true);
                }
                self.is_clearing = true;
            }
            Event::Message { text, .. } if text.starts_with(ITEMS_DONE) => {
                self.count_from_now(false);
                self.is_clearing = false;
            }
            Event::Step { .. } => {
                if !self.has_steps {
                    self.count_from_now(false);
                }
                (self.has_steps, self.is_clearing) = (true, false);
            }
            Event::ChestOpened => self.gains.chests += 1,
            _ => {}
        }
    }

    /// What changed until now is something found, or only the work of clearing the bags.
    fn count_from_now(&mut self, is_found: bool) {
        if let Some(now) = items(&*self.game) {
            if let Some(from) = self.from.as_ref().filter(|_| is_found) {
                self.gains.add_found(from, &now);
            }
            self.from = Some(now);
        }
    }

    /// When the run has ended, however it did. `None` if there is another character now.
    pub fn end(mut self, control: &Control) -> Option<Gains> {
        let mut waited = Duration::ZERO;
        let end = loop {
            let is_loaded = self.game.map().is_ok_and(|map| map.loaded);
            let now = Snapshot::read(&*self.game);
            let is_over = waited >= LOAD_LIMIT || control.is_stopped();
            if is_loaded && now.items.is_some() || is_over {
                break now;
            }
            self.game.sleep(LOOK_AGAIN);
            waited += LOOK_AGAIN;
        };
        if character(&self.clients, self.client) != self.character {
            return None;
        }
        if let (Some(from), Some(now)) = (&self.from, &end.items) {
            self.gains.add_found(from, now);
            let picks = KINDS.iter().position(|(name, _)| *name == LOCKPICK);
            let count = |items: &Items| picks.map_or(0, |place| items.kinds[place]);
            self.gains.lockpicks_broken = count(from).saturating_sub(count(now));
        }
        if let (Some(before), Some(after)) = (self.start.gold, end.gold) {
            self.gains.gold = after - before;
        }
        if let (Some(before), Some(after)) = (self.start.experience, end.experience) {
            self.gains.experience = after.saturating_sub(before);
        }
        let titles = self.start.titles.iter().zip(end.titles);
        for (gained, titles) in self.gains.titles.iter_mut().zip(titles) {
            if let (Some(before), Some(after)) = titles {
                *gained = after.saturating_sub(*before);
            }
        }
        Some(self.gains)
    }
}

fn character(clients: &SharedClients, client: ClientId) -> Option<String> {
    let clients = clients.list().ok()?;
    clients
        .into_iter()
        .find(|info| info.id == client)?
        .character
}

/// Of one character, since the first run or since the user began again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    successes: u32,
    failures: u32,
    time: Duration,
    gains: Gains,
}

/// Numbers that belong together, with their names.
pub type Group = (&'static str, Vec<(&'static str, String)>);

impl Stats {
    pub fn add_run(&mut self, is_success: bool, time: Duration) {
        match is_success {
            true => self.successes += 1,
            false => self.failures += 1,
        }
        self.time += time;
    }

    pub fn add_gains(&mut self, gains: &Gains) {
        self.gains.add(gains);
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// What is shown. Without what is still 0, except for the runs.
    pub fn groups(&self) -> Vec<Group> {
        let runs = self.successes + self.failures;
        let mut about_runs = vec![("Runs", runs.to_string())];
        if runs > 0 {
            let share = f64::from(self.successes) / f64::from(runs) * 100.0;
            about_runs.extend([
                ("Successes", self.successes.to_string()),
                ("Failures", self.failures.to_string()),
                ("Share of successes", format!("{share:.1} %")),
                ("Time", time(self.time)),
                ("Time per run", time(self.time / runs)),
            ]);
        }
        let gains = &self.gains;
        let count = |name, count: u32| (count > 0).then(|| (name, number(count.into())));
        let mut items = Vec::new();
        items.extend((gains.gold != 0).then(|| ("Gold", number(gains.gold))));
        items.extend(count("Experience", gains.experience));
        items.extend(count("Chests opened", gains.chests));
        items.extend(count("Gold items", gains.found.gold));
        items.extend(count("Green items", gains.found.green));
        for ((model, name), found) in KINDS.into_iter().zip(gains.found.kinds) {
            items.extend(count(name, found));
            if model == LOCKPICK {
                items.extend(count("Lockpicks broken", gains.lockpicks_broken));
            }
        }
        let titles = TITLES.into_iter().zip(gains.titles);
        let titles = titles.filter_map(|((_, name), points)| count(name, points));
        let groups = [
            ("Runs", about_runs),
            ("Gained", items),
            ("Title points", titles.collect()),
        ];
        let is_shown = |group: &Group| !group.1.is_empty();
        groups.into_iter().filter(is_shown).collect()
    }
}

/// With commas between the thousands.
fn number(number: i64) -> String {
    let digits = number.unsigned_abs().to_string();
    let mut text = String::new();
    for (place, digit) in digits.chars().enumerate() {
        if place > 0 && (digits.len() - place).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    match number < 0 {
        true => format!("-{text}"),
        false => text,
    }
}

// Utils.au3: ConvertTimeToHourString, ConvertTimeToMinutesString
fn time(time: Duration) -> String {
    let seconds = time.as_secs();
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    match hours {
        0 => format!("{minutes} min {seconds} s"),
        _ => format!("{hours} h {minutes} min {seconds} s"),
    }
}
