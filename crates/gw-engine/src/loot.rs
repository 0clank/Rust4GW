//! Picking up what the user wants, and opening chests.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use gw_api::inventory::{ALL_BAGS, carried_bags, count_carried, fill_equipment_pack, free_slots};
use gw_core::{
    Agent, AgentId, AgentKind, Command, Error, Event, Item, MapId, ModelId, Position, Result,
    Session, range,
};
use gw_data::{CHESTS, GadgetId, ITEMS, Rarity};

use crate::Ended;
use crate::combat::{FightOptions, Fighter};
use crate::loot_rules::{LootRules, describe};
use crate::movement::walk_fighting;
use crate::targets::{Leash, count_foes, nearest_enemy};
use crate::watch::{self, View, Watch, finish};

/// Fights and walks as [`kill_foes`](crate::kill_foes) and [`walk_and_fight`](crate::walk_and_fight) do, and also picks up items
/// and opens chests. [`Walker::go_to_and_loot`](crate::Walker::go_to_and_loot) takes one too.
///
/// It remembers which chests are done with. One is enough for a whole run, also over several maps.
#[derive(Clone, Debug)]
pub struct Looter {
    /// Pick up items after each fight and from each chest.
    pub loot: bool,
    /// Open chests close to the way.
    pub chests: bool,
    /// What is picked up or left whatever the rules say.
    pub exceptions: Exceptions,
    rules: LootRules,
    bag_count: u8,
    kept_free: usize,
    /// How often each chest failed. [`MOST_FAILURES`] means that it is done with.
    failures: HashMap<AgentId, u32>,
    opened: u32,
    /// Items for which the log already says why they were left.
    told: HashSet<AgentId>,
    /// The map of these chests, and when it began. IDs are used again on the next one.
    map: Option<(MapId, Duration)>,
    has_warned_of_lockpicks: bool,
    has_warned_of_bags: bool,
}

/// Some bots do not leave everything to the user's settings.
// The $shouldPickItem of PickUpItems: Kappa.au3: KappaShouldPickItem, Vaettirs.au3: VaettirsShouldPickItem
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Exceptions {
    /// Items of these rarities are left on the ground.
    pub leave: Vec<Rarity>,
    /// These are picked up in any case.
    pub also: Vec<ModelId>,
}

// Utils-Storage.au3: PICKUP_ATTEMPT_TIMEOUT_MS, PICKUP_MAX_ATTEMPTS
const PICK_UP_LIMIT: Duration = Duration::from_secs(3);
const PICK_UP_TRIES: u32 = 4;
/// Whoever gets this much nearer during a try and still walks is on the way. That does not count as one of the tries, so items
/// far away are reached too. The original counts it, and gives up after about 3,500.
const ON_THE_WAY: f32 = 100.0;
const LOOK_AGAIN: Duration = Duration::from_millis(100);
/// Bags that take everything. The equipment pack only holds what is put there on purpose.
const COMMON_BAGS: u8 = 4;
/// The bags that have to be full before weapons are put into the equipment pack.
const FIRST_BAGS: u8 = 3;

/// Chests this far away are opened.
// Utils.au3: chestOpenRange of MoveAggroAndKill, AutoSweep.au3: AUTO_SWEEP_CHEST_RANGE
pub(crate) const CHEST_RANGE: f32 = range::SPIRIT;
/// A chest is left alone after this many failures.
// AutoSweep.au3: AUTO_SWEEP_TARGET_FAILURES
const MOST_FAILURES: u32 = 3;
// Utils.au3: GoToSignpostSafely and FindAndOpenChests
const CHEST_REACH: f32 = 250.0;
const CHEST_TOO_FAR: f32 = 350.0;
const CHEST_BLOCKED: u32 = 15;
const OPEN_TRIES: u32 = 3;

/// Two times at which a map began are the same if they are closer than this.
const SAME_START: Duration = Duration::from_secs(5);

/// What the fight around the player is about.
pub(crate) struct Place<'a> {
    pub range: f32,
    /// Whether foes have come that have to be fought first.
    pub has_foes: &'a dyn Fn(&View) -> bool,
    /// Whether the player can walk straight to an item.
    pub is_reached: &'a dyn Fn(&Agent, &Agent) -> bool,
}

/// How picking up items or opening a chest ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Looted {
    Done,
    /// Foes have come. Nothing is lost: it can go on after the fight.
    Foes,
    Dead,
    /// The chest could not be reached. Only when opening one.
    TooFar,
}

/// Whether a fight would begin now.
pub(crate) fn has_foes(view: &View, range: f32, leash: Option<Leash>) -> bool {
    // Both, as only one of them knows spirits and only the other one idle minions
    count_foes(&view.agents, &view.me, range, leash) > 0
        && nearest_enemy(&view.agents, &view.me, leash)
            .is_some_and(|foe| foe.distance_to(&view.me) < range)
}

impl Looter {
    /// Picks up items and opens chests. Both can be switched off.
    pub fn new(rules: LootRules) -> Self {
        Self {
            loot: true,
            chests: true,
            exceptions: Exceptions::default(),
            rules,
            bag_count: ALL_BAGS,
            kept_free: 0,
            failures: HashMap::new(),
            opened: 0,
            told: HashSet::new(),
            map: None,
            has_warned_of_lockpicks: false,
            has_warned_of_bags: false,
        }
    }

    /// So many slots stay free, for the rewards of quests and what is crafted.
    pub fn keep_free(mut self, slots: usize) -> Self {
        self.kept_free = slots;
        self
    }

    /// Uses only the first bags of the character.
    pub fn bags(mut self, count: u8) -> Self {
        self.bag_count = count;
        self
    }

    /// Chests opened so far, on all maps.
    // Utils.au3: CountOpenedChests
    pub fn opened_chests(&self) -> u32 {
        self.opened
    }

    /// [`kill_foes`](crate::kill_foes), and then picks up the items as far away as the fight went. Foes that come in the
    /// meantime are fought first.
    // Utils.au3: KillFoesInArea
    pub fn kill_foes(
        &mut self,
        session: &Session,
        options: &FightOptions,
        leash: Option<Leash>,
    ) -> Result<Ended> {
        self.kill_foes_until(session, options, leash, None)
    }

    /// The same, but it breaks off at once, as done, when `until` is true. It is asked during and after each skill.
    // Utils.au3: abortCondition of KillFoesInArea
    pub fn kill_foes_until(
        &mut self,
        session: &Session,
        options: &FightOptions,
        leash: Option<Leash>,
        until: Option<&dyn Fn() -> bool>,
    ) -> Result<Ended> {
        finish((|| {
            let watch = Watch::start(session)?;
            let mut fighter = Fighter::new(&watch, options).cut_short(until);
            self.fight(&mut fighter, &watch, options, leash)
        })())
    }

    /// [`walk_and_fight`](crate::walk_and_fight), with the items of each fight and the chests close to the way.
    // Utils.au3: MoveAggroAndKill
    pub fn walk_and_fight(
        &mut self,
        session: &Session,
        to: Position,
        options: &FightOptions,
    ) -> Result<Ended> {
        self.walk_and_fight_until(session, to, options, None)
    }

    /// The same, but it breaks off at once, as done, when `until` is true. It is asked before each step, and during and after each skill.
    pub fn walk_and_fight_until(
        &mut self,
        session: &Session,
        to: Position,
        options: &FightOptions,
        until: Option<&dyn Fn() -> bool>,
    ) -> Result<Ended> {
        finish((|| {
            let watch = Watch::start(session)?;
            self.enter(&watch)?;
            let has_chests = self.chests;
            walk_fighting(&watch, to, options, Some(self), has_chests, until)
        })())
    }

    /// Picks up the items that the user wants within this range. Foes do not interrupt it.
    // Utils-Storage.au3: PickUpItems
    pub fn pick_up_items(&mut self, session: &Session, range: f32) -> Result<Ended> {
        finish((|| {
            let watch = Watch::start(session)?;
            self.pick_up(&watch, &Place::calm(range))?;
            Ok(Ended::Done)
        })())
    }

    /// Fights, loots, and starts again if foes come while looting.
    pub(crate) fn fight(
        &mut self,
        fighter: &mut Fighter,
        watch: &Watch,
        options: &FightOptions,
        leash: Option<Leash>,
    ) -> watch::Result<Ended> {
        let place = Place {
            range: options.range,
            has_foes: &|view| has_foes(view, options.range, leash),
            is_reached: &|_, _| true,
        };
        self.fight_at(fighter, watch, &place, leash)
    }

    pub(crate) fn fight_at(
        &mut self,
        fighter: &mut Fighter,
        watch: &Watch,
        place: &Place,
        leash: Option<Leash>,
    ) -> watch::Result<Ended> {
        loop {
            let ended = fighter.kill_foes(leash)?;
            if fighter.was_cut_short() {
                return Ok(ended);
            }
            // Foes that could not be killed would keep the player from ever picking something up
            let calm = Place {
                has_foes: &|_| false,
                ..*place
            };
            let place = if ended == Ended::TimeLimit {
                &calm
            } else {
                place
            };
            if self.pick_up(watch, place)? != Looted::Foes || fighter.is_needed(&watch.look()?) {
                return Ok(ended);
            }
        }
    }

    /// Picks up what lies around. Items that are gone or cannot be read are passed over.
    // Utils-Storage.au3: PickUpItems
    pub(crate) fn pick_up(&mut self, watch: &Watch, place: &Place) -> watch::Result<Looted> {
        if !self.loot || self.rules.want_nothing() {
            return Ok(Looted::Done);
        }
        let session = watch.session;
        let view = watch.look()?;
        let start = &view.me;
        let items = items_in(&view).filter(|agent| agent.distance_to(start) <= place.range);
        for agent in items {
            if agent.owner.is_some_and(|owner| owner != start.id) {
                self.tell_left(session, agent.id, || "it belongs to someone else".into());
                continue;
            }
            let now = watch.look()?;
            if (place.has_foes)(&now) {
                return Ok(Looted::Foes);
            }
            if now.me.is_dead() {
                return Ok(Looted::Dead);
            }
            if !now.agents.iter().any(|other| other.id == agent.id) {
                continue;
            }
            let Some(item) = item_of(watch, agent.id)? else {
                continue;
            };
            let carried_gold = match is_money(&item) {
                true => watch.read(|| session.gold())?.carried,
                false => 0,
            };
            if !self.wants(&item, carried_gold) {
                self.tell_left(session, agent.id, || {
                    format!("not wanted by the loot settings: {}", describe(&item))
                });
                continue;
            }
            if !(place.is_reached)(&now.me, agent) || !self.has_room_for(watch, &item)? {
                continue;
            }
            match pick_up_one(watch, agent.id, place)? {
                Looted::Done => {}
                looted => return Ok(looted),
            }
        }
        if self.bag_count == ALL_BAGS && ask(watch, || free_slots(session, FIRST_BAGS))? == 0 {
            ask(watch, || fill_equipment_pack(session))?;
        }
        Ok(Looted::Done)
    }

    /// Says once for each item why it stays on the ground.
    fn tell_left(&mut self, session: &Session, item: AgentId, why: impl FnOnce() -> String) {
        if self.told.insert(item) {
            session.debug(format!("Left an item: {}", why()));
        }
    }

    fn wants(&self, item: &Item, carried_gold: u32) -> bool {
        let Exceptions { leave, also } = &self.exceptions;
        let is_left = item
            .rarity
            .is_some_and(|rarity| leave.contains(&Rarity(rarity)));
        !is_left && (also.contains(&item.model) || self.rules.wants(item, carried_gold))
    }

    // AutoSweep.au3: AutoSweepShouldPickItem
    fn has_room_for(&mut self, watch: &Watch, item: &Item) -> watch::Result<bool> {
        if is_money(item) {
            return Ok(true);
        }
        let session = watch.session;
        let count = self.bag_count.min(COMMON_BAGS);
        let bags = ask(watch, || carried_bags(session, count))?;
        let free: usize = bags.iter().map(|bag| bag.free.len()).sum();
        // What a bot needs is not left because of that
        let kept_free = match self.exceptions.also.contains(&item.model) {
            true => 0,
            false => self.kept_free,
        };
        if free > kept_free {
            return Ok(true);
        }
        if !self.has_warned_of_bags {
            self.has_warned_of_bags = true;
            session.warn("The bags are full: only gold and items that stack are picked up");
        }
        let mut items = bags.iter().flat_map(|bag| &bag.items);
        Ok(item.is_stackable() && items.any(|(_, other)| other.model == item.model))
    }

    /// Has to be called before chests are looked for: forgets those of another map, or of an earlier visit.
    // AutoSweep.au3: AutoSweepForgetOpenedChests
    pub(crate) fn enter(&mut self, watch: &Watch) -> watch::Result<()> {
        let session = watch.session;
        let time = watch.read(|| session.instance_time())?;
        let start = session.now().saturating_sub(time);
        let is_same = self
            .map
            .is_some_and(|(map, before)| map == watch.map && before.abs_diff(start) < SAME_START);
        if !is_same {
            self.failures.clear();
            self.told.clear();
        }
        self.map = Some((watch.map, start));
        Ok(())
    }

    /// The chest for which `cost` is lowest, out of those that are not done with. It is `None` for those that cannot be
    /// reached.
    // Utils.au3: FindChest, AutoSweep.au3: AutoSweepChestTarget
    pub(crate) fn find_chest(
        &mut self,
        watch: &Watch,
        view: &View,
        cost: impl Fn(&Agent) -> Option<f32>,
    ) -> watch::Result<Option<Agent>> {
        self.find_chest_within(watch, view, CHEST_RANGE, cost)
    }

    /// [`Looter::find_chest`] with another range.
    pub(crate) fn find_chest_within(
        &mut self,
        watch: &Watch,
        view: &View,
        range: f32,
        cost: impl Fn(&Agent) -> Option<f32>,
    ) -> watch::Result<Option<Agent>> {
        if !self.chests || view.me.is_dead() {
            return Ok(None);
        }
        let chests = view.agents.iter();
        let chests =
            chests.filter(|agent| agent.distance_to(&view.me) <= range && self.is_new_chest(agent));
        let costs = chests.filter_map(|chest| Some((chest, cost(chest)?)));
        let Some((chest, _)) = costs.min_by(|(_, a), (_, b)| a.total_cmp(b)) else {
            return Ok(None);
        };
        if self.lockpicks(watch)? == 0 {
            if !self.has_warned_of_lockpicks {
                self.has_warned_of_lockpicks = true;
                watch.session.warn("There are no lockpicks to open chests");
            }
            return Ok(None);
        }
        Ok(Some(chest.clone()))
    }

    /// Whether this is a chest that is not done with.
    pub(crate) fn is_new_chest(&self, agent: &Agent) -> bool {
        agent.kind == AgentKind::Static
            && CHESTS.names(GadgetId(agent.gadget)).next().is_some()
            && self.failures.get(&agent.id).copied().unwrap_or(0) < MOST_FAILURES
    }

    fn lockpicks(&self, watch: &Watch) -> watch::Result<u32> {
        let Some(lockpick) = ITEMS.id("LOCKPICK") else {
            return Ok(0);
        };
        ask(watch, || {
            count_carried(watch.session, lockpick, self.bag_count)
        })
    }

    /// The chest could not be reached. After the third time it is left alone.
    pub(crate) fn chest_failed(&mut self, session: &Session, chest: AgentId) {
        let failures = self.failures.entry(chest).or_default();
        *failures += 1;
        if *failures >= MOST_FAILURES {
            session.info("Could not reach the chest, leaving it");
        }
    }

    fn done_with(&mut self, chest: AgentId) {
        self.failures.insert(chest, MOST_FAILURES);
    }

    /// The last steps to a chest, opening it, and picking up what falls out. After that it is done with, whether that worked or
    /// not, unless foes came or the player died.
    pub(crate) fn open_chest(
        &mut self,
        watch: &Watch,
        chest: &Agent,
        place: &Place,
    ) -> watch::Result<Looted> {
        let looted = self.try_chest(watch, chest, place)?;
        if looted == Looted::TooFar {
            self.done_with(chest.id);
        }
        Ok(looted)
    }

    /// [`Looter::open_chest`], but one that could not be reached is not done with.
    // Utils.au3: FindAndOpenChests and GoToSignpostSafely, AutoSweep.au3: AutoSweepOpenChest
    pub(crate) fn try_chest(
        &mut self,
        watch: &Watch,
        chest: &Agent,
        place: &Place,
    ) -> watch::Result<Looted> {
        let session = watch.session;
        let mut blocked = 0;
        let mut view = watch.look()?;
        loop {
            if (place.has_foes)(&view) {
                return Ok(Looted::Foes);
            }
            if view.me.is_dead() {
                return Ok(Looted::Dead);
            }
            if view.me.distance_to(chest) <= CHEST_REACH || blocked >= CHEST_BLOCKED {
                break;
            }
            watch.send(Command::Move(chest.position))?;
            session.sleep_with_ping(LOOK_AGAIN)?;
            view = watch.look()?;
            if !view.me.is_moving() {
                blocked += 1;
            }
        }
        if view.me.distance_to(chest) > CHEST_TOO_FAR {
            session.warn("The chest could not be reached, leaving it closed");
            return Ok(Looted::TooFar);
        }

        let before = self.lockpicks(watch)?;
        let known: Vec<AgentId> = items_in(&view).map(|item| item.id).collect();
        let mut is_open = false;
        for _ in 0..OPEN_TRIES {
            watch.send(Command::GoToObject(chest.id))?;
            session.sleep_with_ping(LOOK_AGAIN)?;
            session.sleep_about(Duration::from_millis(200))?;
            watch.send(Command::OpenChest)?;
            session.sleep_about(Duration::from_secs(1))?;
            // The original does not look whether it opened. A lockpick can stay whole, so a new item tells it too
            let now = watch.look()?;
            is_open = items_in(&now).any(|item| !known.contains(&item.id))
                || self.lockpicks(watch)? < before;
            if is_open {
                break;
            }
            if now.me.is_dead() {
                return Ok(Looted::Dead);
            }
        }
        self.done_with(chest.id);
        if is_open {
            self.opened += 1;
            session.report(Event::ChestOpened);
        } else {
            session.warn("The chest did not open, leaving it");
        }
        let place = Place {
            range: range::exact::PARTY,
            ..*place
        };
        self.pick_up(watch, &place)
    }
}

impl Place<'static> {
    /// Nothing there interrupts the player.
    pub fn calm(range: f32) -> Self {
        Self {
            range,
            has_foes: &|_| false,
            is_reached: &|_, _| true,
        }
    }
}

fn is_money(item: &Item) -> bool {
    ITEMS.id("MONEY") == Some(item.model)
}

fn items_in(view: &View) -> impl Iterator<Item = &Agent> {
    let agents = view.agents.iter();
    agents.filter(|agent| agent.kind == AgentKind::Item)
}

/// Reads or does something that has its own patience. When it fails because the map changed, that is the reason.
fn ask<T>(watch: &Watch, ask: impl FnOnce() -> Result<T>) -> watch::Result<T> {
    let result = ask();
    if result.is_err() {
        watch.check_map()?;
    }
    Ok(result?)
}

/// The item of an agent, or `None` if it cannot be read for a second: the others are still worth picking up.
pub(crate) fn item_of(watch: &Watch, agent: AgentId) -> watch::Result<Option<Item>> {
    let session = watch.session;
    for _ in 0..10 {
        match session.item_on_ground(agent) {
            Err(error) if error.is_passing() => {
                watch.check_map()?;
                session.sleep(LOOK_AGAIN)?;
            }
            item => return Ok(item?),
        }
    }
    Ok(None)
}

fn pick_up_one(watch: &Watch, item: AgentId, place: &Place) -> watch::Result<Looted> {
    let session = watch.session;
    let mut tries = 0;
    let mut nearest = None;
    while tries < PICK_UP_TRIES {
        watch.send(Command::PickUp(item))?;
        let start = session.now();
        let mut is_moving = false;
        let mut distance = f32::MAX;
        while session.now().saturating_sub(start) <= PICK_UP_LIMIT {
            session.sleep_with_ping(LOOK_AGAIN)?;
            let view = watch.look()?;
            let Some(agent) = view.agents.iter().find(|agent| agent.id == item) else {
                session.debug("Picked up an item");
                return Ok(Looted::Done);
            };
            distance = agent.distance_to(&view.me);
            is_moving = view.me.is_moving();
            nearest.get_or_insert(distance);
            let asked = session.now();
            if (place.has_foes)(&view) {
                return Ok(Looted::Foes);
            }
            if view.me.is_dead() {
                return Ok(Looted::Dead);
            }
            // A bot has done something meanwhile, such as using a skill, and stands still now
            if session.now().saturating_sub(asked) > LOOK_AGAIN {
                watch.send(Command::PickUp(item))?;
            }
        }
        if is_moving && nearest.is_some_and(|before| distance + ON_THE_WAY <= before) {
            nearest = Some(distance);
        } else {
            tries += 1;
        }
    }
    session.warn(format!(
        "An item was left on the ground after {PICK_UP_TRIES} tries"
    ));
    Ok(Looted::Done)
}

/// Goes to a chest seen on the way and opens it, with the fights that come up. A wiped party ends the walk.
// Utils.au3: MoveAggroAndKill, chest part
pub(crate) fn visit_chest(
    watch: &Watch,
    looter: &mut Looter,
    chest: &Agent,
    options: &FightOptions,
    until: Option<&dyn Fn() -> bool>,
) -> watch::Result<Ended> {
    let session = watch.session;
    session.info("Found a chest");
    match walk_fighting(watch, chest.position, options, Some(looter), false, until) {
        Ok(Ended::Done) => {}
        Ok(Ended::PartyWiped) => return Ok(Ended::PartyWiped),
        Ok(_) | Err(watch::Halt::Error(Error::Failed(_))) => {
            looter.chest_failed(session, chest.id);
            return Ok(Ended::Done);
        }
        Err(halt) => return Err(halt),
    }
    let foes = |view: &View| has_foes(view, options.range, None);
    let place = Place {
        has_foes: &foes,
        ..Place::calm(options.range)
    };
    if until.is_some_and(|until| until()) {
        return Ok(Ended::Done);
    }
    let mut fighter = Fighter::new(watch, options).cut_short(until);
    while looter.open_chest(watch, chest, &place)? == Looted::Foes {
        match looter.fight(&mut fighter, watch, options, None) {
            Ok(Ended::TimeLimit) => {
                looter.done_with(chest.id);
                break;
            }
            Ok(_) if fighter.was_cut_short() => return Ok(Ended::Done),
            Ok(_) => {}
            Err(watch::Halt::Error(Error::PartyWiped)) => return Ok(Ended::PartyWiped),
            Err(halt) => return Err(halt),
        }
        // It may already be open: then the fight has picked up what fell out within its range
        if looter.failures.get(&chest.id) == Some(&MOST_FAILURES) {
            looter.pick_up(watch, &Place::calm(range::exact::PARTY))?;
            break;
        }
    }
    Ok(Ended::Done)
}
