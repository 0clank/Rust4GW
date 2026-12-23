//! Picking up items and opening chests at a moment that the bot chooses.

use std::cell::{Cell, RefCell};
use std::time::Duration;

use gw_api::inventory::{ALL_BAGS, carried_bags};
use gw_core::{
    Agent, AgentId, AgentKind, Command, Error, Item, ModelId, Position, Result, Session,
};
use gw_data::ITEMS;
use gw_data::item_kinds::KEYS;

use super::here;
use crate::Looter;
use crate::loot::{Looted, Place, item_of};
use crate::watch::{self, View};

/// Items on the ground that the player may pick up, the nearest first. With a model only those.
// EdenIris.au3: PickUpIris, Utils-Agents.au3: GetNearestItemToAgent
pub fn items_on_ground(session: &Session, model: Option<ModelId>) -> Result<Vec<Agent>> {
    here(session, |watch| {
        let View { me, mut agents } = watch.look()?;
        agents.retain(|agent| {
            agent.kind == AgentKind::Item && agent.owner.is_none_or(|owner| owner == me.id)
        });
        agents.sort_by(|a, b| a.distance_to(&me).total_cmp(&b.distance_to(&me)));
        let Some(model) = model else {
            return Ok(agents);
        };
        let mut found = Vec::new();
        for agent in agents {
            if item_of(watch, agent.id)?.is_some_and(|item| item.model == model) {
                found.push(agent);
            }
        }
        Ok(found)
    })
}

const PICK_UP_PAUSE: Duration = Duration::from_millis(500);

/// Picks up one item, whatever the user's loot settings say. False if the player is dead, or if it still lies there after
/// `limit`.
// EdenIris.au3: PickUpIris
pub fn pick_up(session: &Session, item: AgentId, limit: Duration) -> Result<bool> {
    here(session, |watch| {
        let start = session.now();
        while watch.read(|| session.agent(item))?.is_some() {
            if watch.me()?.is_dead() || session.now().saturating_sub(start) > limit {
                return Ok(false);
            }
            watch.send(Command::PickUp(item))?;
            session.sleep_about(PICK_UP_PAUSE)?;
        }
        Ok(true)
    })
}

// GWA2_ID_Items.au3: ID_TYPE_KEY
const KEY: u32 = 18;
const KEY_LIMIT: Duration = Duration::from_secs(20);

/// Lockpicks count as keys in the game too.
// SharedLootFilter.au3: SharedLootIsKey
fn is_dungeon_key(item: &Item) -> bool {
    (item.kind == KEY || KEYS.holds(item.model)) && ITEMS.id("LOCKPICK") != Some(item.model)
}

/// Picks up the keys in sight, whatever the user's loot settings say: without its key, a dungeon does not go on. Gives whether
/// the character carries one then. Which door it is for is not known.
// SharedLootFilter.au3: SharedLootCollectNearbyKey, SharedLootHasDungeonKey. The original leaves the key on the ground if the
// character carries any other one
pub fn pick_up_dungeon_keys(session: &Session) -> Result<bool> {
    for agent in items_on_ground(session, None)? {
        let item = here(session, |watch| item_of(watch, agent.id))?;
        if item.is_some_and(|item| is_dungeon_key(&item)) {
            pick_up(session, agent.id, KEY_LIMIT)?;
        }
    }
    let bags = carried_bags(session, ALL_BAGS)?;
    let mut items = bags.iter().flat_map(|bag| &bag.items);
    Ok(items.any(|(_, item)| is_dungeon_key(item)))
}

/// Lets a bot do something before each step, and remembers its error. For [`Place::has_foes`], the only thing
/// that is asked before each step to an item or a chest: a yes ends the way there.
struct Meanwhile<'a> {
    work: RefCell<&'a mut dyn FnMut() -> Result<()>>,
    failed: Cell<Option<Error>>,
}

impl<'a> Meanwhile<'a> {
    fn new(work: &'a mut dyn FnMut() -> Result<()>) -> Self {
        Self {
            work: RefCell::new(work),
            failed: Cell::default(),
        }
    }

    fn has_failed(&self) -> bool {
        match (self.work.borrow_mut())() {
            Ok(()) => false,
            Err(error) => {
                self.failed.set(Some(error));
                true
            }
        }
    }

    fn check(&self) -> watch::Result<()> {
        self.failed.take().map_or(Ok(()), |error| Err(error.into()))
    }
}

/// Picks up the items within this range that the looter wants. Does something else before each step, such as using a skill to
/// stay alive. Foes do not interrupt it, and it ends when the player dies.
// Utils-Storage.au3: PickUpItems with $survivalFunction, which is only called before each item and each new try
pub fn pick_up_items(
    looter: &mut Looter,
    session: &Session,
    range: f32,
    while_walking: &mut dyn FnMut() -> Result<()>,
) -> Result<()> {
    let meanwhile = Meanwhile::new(while_walking);
    here(session, |watch| {
        let place = Place {
            has_foes: &|_| meanwhile.has_failed(),
            ..Place::calm(range)
        };
        looter.pick_up(watch, &place)?;
        meanwhile.check()
    })
}

/// Opens the chests within this range, the nearest first, and picks up what falls out. Does something else before each step
/// to a chest and to an item, such as using a skill. Gives the number of chests that were opened.
///
/// One that cannot be reached from here is left for the next call, which may begin at a better place, but not more than three
/// times in all.
// Utils.au3: FindAndOpenChests with $survivalFunction
pub fn open_chests(
    looter: &mut Looter,
    session: &Session,
    range: f32,
    while_walking: &mut dyn FnMut() -> Result<()>,
) -> Result<u32> {
    let meanwhile = Meanwhile::new(while_walking);
    here(session, |watch| {
        looter.enter(watch)?;
        let before = looter.opened_chests();
        let mut tried = Vec::new();
        loop {
            let view = watch.look()?;
            let me = &view.me;
            let near = |chest: &Agent| {
                let is_new = !tried.contains(&chest.id);
                is_new.then(|| chest.distance_to(me))
            };
            let Some(chest) = looter.find_chest_within(watch, &view, range, near)? else {
                break;
            };
            tried.push(chest.id);
            let place = Place {
                has_foes: &|_| meanwhile.has_failed(),
                ..Place::calm(range)
            };
            let looted = looter.try_chest(watch, &chest, &place)?;
            meanwhile.check()?;
            match looted {
                Looted::Done => {}
                Looted::TooFar => looter.chest_failed(session, chest.id),
                Looted::Foes | Looted::Dead => break,
            }
        }
        Ok(looter.opened_chests() - before)
    })
}

/// The chests within this range of a point, or of the player, the nearest first. Without those that were opened or given up.
// Utils.au3: ScanForChests, Boreal.au3: CountChestsInCompassRange, which counts the opened ones too
pub fn closed_chests(
    looter: &mut Looter,
    session: &Session,
    range: f32,
    around: Option<Position>,
) -> Result<Vec<Agent>> {
    here(session, |watch| {
        looter.enter(watch)?;
        let View { me, mut agents } = watch.look()?;
        let around = around.unwrap_or(me.position);
        let distance = |agent: &Agent| agent.position.distance_to(around);
        agents.retain(|agent| distance(agent) <= range && looter.is_new_chest(agent));
        agents.sort_by(|a, b| distance(a).total_cmp(&distance(b)));
        Ok(agents)
    })
}
