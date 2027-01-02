//! Items, bags, gold, chests, effects and handing in faction points.

use std::time::Duration;

use gw_core::{
    ActiveEffect, Agent, AgentId, Bag, BagIndex, BuffId, Command, Error, Faction, Gold, HeroIndex,
    HeroItems, Instance, Item, ItemId, Maintained, Member, ModelId, Position, SkillId, range,
};

use super::units::Due;
use super::{Happened, TALK_RANGE, Value, World};
use crate::Stuff;
use crate::unit::{Doing, Role, Unit};

/// Close enough to pick something up. Of 453 recorded items the player stood on 201 when it took them, and was up to 100 away from
/// most of the others, 33 on average. The wiki does not say it.
pub(super) const PICK_UP_RANGE: f32 = 33.0;
/// It is picked up from here if nothing leads closer to it. In a recording of Boreas Seabed the player took the Spear of Archemorus from its
/// pedestal, on which nobody can walk, from 55 away.
pub(super) const PICKS_UP_FROM: f32 = 100.0;
/// So long the player bends down until it has the item, and so long it stands there afterwards. From 647 recorded ones.
pub(super) const PICKS_UP: Duration = Duration::from_millis(500);
const STANDS_AFTERWARDS: Duration = Duration::from_millis(200);
pub(super) const BIGGEST_STACK: u32 = 250;

/// A bag with its number, and its slots.
pub(crate) type SimBag = (BagIndex, Vec<Option<Stuff>>);

pub(super) fn bag_id(index: BagIndex) -> u32 {
    100 + u32::from(index.number())
}

/// The bags as they can be read.
pub(super) fn shown_bags(bags: &[SimBag]) -> Vec<Bag> {
    let show = |(index, slots): &SimBag| {
        let mut bag = Bag {
            index: *index,
            id: bag_id(*index),
            size: slots.len(),
            free: Vec::new(),
            items: Vec::new(),
        };
        for (slot, stuff) in (1..).zip(slots) {
            match stuff {
                Some(stuff) => bag.items.push((slot, stuff.item.clone())),
                None => bag.free.push(slot),
            }
        }
        bag
    };
    bags.iter().map(show).collect()
}

/// For the scenario and for tests.
// GWA2_ID_Items.au3: ID_TYPE_OFFHAND, ID_TYPE_SHIELD
const OTHER_HAND: [u32; 2] = [12, 24];
/// Feet, chest, hands, head and legs.
// GWA2_ID_Items.au3: ID_TYPE_BOOT_ARMOR, ID_TYPE_CHEST_ARMOR, ID_TYPE_GLOVES_ARMOR, ID_TYPE_HEADGEAR_ARMOR, ID_TYPE_LEG_ARMOR
const ARMOR: [u32; 5] = [4, 7, 13, 16, 19];

impl World {
    pub fn set_gold(&mut self, gold: Gold) {
        self.gold = gold;
    }

    pub fn gold(&self) -> Gold {
        self.gold
    }

    /// How many pieces of a model the character carries. Not those in the storage chest.
    pub fn carried(&self, model: ModelId) -> u32 {
        let carried = self.bags.iter().filter(|(index, _)| index.number() <= 5);
        let stuff = carried.flat_map(|(_, slots)| slots.iter().flatten());
        stuff
            .filter(|stuff| stuff.item.model == model)
            .map(|stuff| stuff.item.quantity)
            .sum()
    }

    /// How many pieces of a model are in the storage chest, also among the materials.
    pub fn stored(&self, model: ModelId) -> u32 {
        let stored = self.bags.iter().filter(|(index, _)| index.number() > 5);
        let stuff = stored.flat_map(|(_, slots)| slots.iter().flatten());
        stuff
            .filter(|stuff| stuff.item.model == model)
            .map(|stuff| 256 * stuff.item.equipped + stuff.item.quantity)
            .sum()
    }

    /// Puts something else into the slot of an item, as if the player had done it. False if there is no such item.
    pub fn replace_item(&mut self, old: ItemId, mut new: Stuff) -> bool {
        new.item.id = self.new_item();
        match self.slot_of(old) {
            Ok(slot) => {
                *slot = Some(new);
                true
            }
            Err(_) => false,
        }
    }

    /// Puts something into the bags of the character, as an NPC does. False if they are full.
    pub fn give(&mut self, stuff: Stuff) -> bool {
        self.put_away(stuff, false)
    }

    /// Takes pieces of a model out of the bags of the character, as an NPC does who wants them. False if there are too few: then it
    /// takes none.
    pub fn take_pieces(&mut self, model: ModelId, mut pieces: u32) -> bool {
        if self.carried(model) < pieces {
            return false;
        }
        let carried = self.bags.iter_mut();
        let carried = carried.filter(|(index, _)| index.number() <= 5);
        for slot in carried.flat_map(|(_, slots)| slots) {
            let Some(stuff) = slot.as_mut().filter(|stuff| stuff.item.model == model) else {
                continue;
            };
            let taken = stuff.item.quantity.min(pieces);
            stuff.item.quantity -= taken;
            pieces -= taken;
            if stuff.item.quantity == 0 {
                *slot = None;
            }
        }
        true
    }

    /// Puts something on the ground. With an owner, nobody else can pick it up. Nothing happens while a map loads.
    pub fn drop_stuff(&mut self, at: Position, stuff: Stuff, owner: Option<AgentId>) {
        if self.map.loaded {
            let id = self.new_id();
            let item = self.new_item();
            self.units.push(Unit::item(id, item, at, stuff, owner));
        }
    }

    /// The same on a certain plane of the ground, and everybody can have it.
    pub(super) fn drop_on(&mut self, at: Position, plane: u32, stuff: Stuff) {
        let before = self.units.len();
        self.drop_stuff(at, stuff, None);
        if self.units.len() > before {
            self.units[before].agent.plane = plane;
        }
    }

    /// The items on the ground.
    pub fn items_on_ground(&self) -> Vec<Item> {
        let stuff = self.units.iter().filter_map(|unit| match &unit.role {
            Role::Item { stuff } => Some(stuff.item.clone()),
            _ => None,
        });
        stuff.collect()
    }

    /// Takes away an item, a chest or an object, as if someone else had taken it.
    pub fn take_away(&mut self, id: AgentId) {
        self.units.retain(|unit| {
            unit.id() != id
                || !matches!(
                    unit.role,
                    Role::Item { .. }
                        | Role::Chest { .. }
                        | Role::Object(_)
                        | Role::Brazier { .. }
                        | Role::Web(_)
                )
        });
    }

    /// Gives an effect to the player.
    pub fn give_effect(&mut self, skill: SkillId, time: Duration) {
        self.affect(0, skill, time);
    }

    /// Changes what can be read about somebody, for example its combo point, or that it lies on the ground. Not its health.
    pub fn change(&mut self, id: AgentId, how: impl FnOnce(&mut Agent)) {
        if let Some(unit) = self.units.iter_mut().find(|unit| unit.id() == id) {
            how(&mut unit.agent);
        }
    }

    /// From 0 to 1.
    pub fn set_health(&mut self, id: AgentId, health: f32) {
        if let Some(unit) = self.units.iter_mut().find(|unit| unit.id() == id) {
            unit.health = health * unit.max_health as f32;
        }
    }

    /// Points of energy of the player.
    pub fn set_energy(&mut self, points: f32) {
        if let Some(player) = self.units.first_mut() {
            player.energy = points.min(player.max_energy as f32);
        }
    }

    /// Everyone loses all effects, also those that somebody maintains.
    pub fn end_effects(&mut self) {
        for unit in &mut self.units {
            unit.effects.clear();
            unit.maintained.clear();
        }
    }

    /// Morale of the player, or of a hero by its place.
    pub fn set_morale(&mut self, of: Member, percent: i32) {
        if let Some(unit) = self.units.get_mut(member_place(of)) {
            unit.set_morale(percent);
        }
    }

    /// Puts a stack or a single item into the first free slot of these bags. False if there is none.
    pub(crate) fn put_away(&mut self, mut stuff: Stuff, storage: bool) -> bool {
        stuff.item.agent = None;
        if stuff.item.id == ItemId(0) {
            stuff.item.id = self.new_item();
        }
        let is_right = |index: BagIndex| match storage {
            true => index.number() >= 8,
            // The equipment pack only takes what is put there by hand
            false => index.number() <= 4,
        };
        let bags = self.bags.iter_mut().filter(|(index, _)| is_right(*index));
        let mut slots: Vec<_> = bags.flat_map(|(_, slots)| slots).collect();
        if stuff.item.is_stackable() {
            let mut others = slots.iter_mut().filter_map(|slot| slot.as_mut());
            let other = others.find(|other| {
                (other.item.model, other.item.dye) == (stuff.item.model, stuff.item.dye)
                    && other.item.quantity + stuff.item.quantity <= BIGGEST_STACK
            });
            if let Some(other) = other {
                other.item.quantity += stuff.item.quantity;
                return true;
            }
        }
        match slots.iter_mut().find(|slot| slot.is_none()) {
            Some(slot) => {
                **slot = Some(stuff);
                true
            }
            None => false,
        }
    }
}

pub(super) fn member_place(of: Member) -> usize {
    match of {
        Member::Player => 0,
        Member::Hero(index) => usize::from(index.number()),
    }
}

/// Commands and what comes of them.
impl World {
    pub(super) fn new_item(&mut self) -> ItemId {
        self.next_item += 1;
        ItemId(self.next_item)
    }

    pub(super) fn slot_of(&mut self, item: ItemId) -> Result<&mut Option<Stuff>, &'static str> {
        let mut slots = self.bags.iter_mut().flat_map(|(_, slots)| slots);
        slots
            .find(|slot| slot.as_ref().is_some_and(|stuff| stuff.item.id == item))
            .ok_or("there is no such item in the bags")
    }

    /// The place of its bag, and that of its slot.
    fn place_of(&self, item: ItemId) -> Result<(usize, usize), &'static str> {
        let is_it = |slot: &Option<Stuff>| slot.as_ref().is_some_and(|stuff| stuff.item.id == item);
        let mut bags = self.bags.iter().enumerate();
        bags.find_map(|(bag, (_, slots))| Some((bag, slots.iter().position(is_it)?)))
            .ok_or("there is no such item in the bags")
    }

    /// Fails with the reason if it is not possible, also for commands that are not about items.
    pub(super) fn change_items(&mut self, command: &Command) -> Result<(), &'static str> {
        match *command {
            Command::UseItem(item) => self.use_item(item),
            Command::PickUp(id) => {
                let unit = self.find(id).ok_or("there is no such agent")?;
                if !matches!(self.units[unit].role, Role::Item { .. }) {
                    return Err("it is not an item");
                }
                let player = self.living_player()?;
                if !matches!(player.doing, Doing::BendDown(it, _) if it == id) {
                    player.doing = Doing::PickUp(id);
                }
                self.attacked = None;
                Ok(())
            }
            Command::GoToObject(id) => {
                let unit = self.find(id).ok_or("there is no such agent")?;
                let can_be_used = matches!(
                    self.units[unit].role,
                    Role::Chest { .. } | Role::Object(_) | Role::Brazier { .. } | Role::Web(_)
                );
                if !can_be_used {
                    return Err("it cannot be used");
                }
                self.living_player()?.doing = Doing::GoTo(id);
                self.attacked = None;
                Ok(())
            }
            Command::OpenChest => self.open_chest(),
            Command::DropItem { item, count } => {
                self.living_player()?;
                let slot = self.slot_of(item)?;
                let mut stuff = take(slot, count).ok_or("there are not that many")?;
                stuff.item.id = self.new_item();
                self.drop_stuff(self.units[0].agent.position, stuff, None);
                Ok(())
            }
            Command::MoveItem { item, bag, slot } => {
                let to = self
                    .bags
                    .iter()
                    .position(|(index, _)| bag_id(*index) == bag);
                let to = to.ok_or("there is no such bag")?;
                let slot = usize::from(slot).wrapping_sub(1);
                if slot >= self.bags[to].1.len() {
                    return Err("there is no such slot");
                }
                self.move_item(item, to, slot)
            }
            Command::EquipItem(item) => {
                self.living_player()?;
                let bit = 1 << (self.weapon_set.map_or(1, |set| set.number()) - 1);
                let new = self.place_of(item)?;
                // One weapon for each set, and one item for the other hand
                let kind = self.bags[new.0].1[new.1]
                    .as_ref()
                    .map_or(0, |new| new.item.kind);
                if ARMOR.contains(&kind) {
                    // What was worn there takes its place
                    let worn = self.armor.iter().position(|old| old.item.kind == kind);
                    let old = worn.map(|worn| self.armor.swap_remove(worn));
                    let new = std::mem::replace(&mut self.bags[new.0].1[new.1], old);
                    self.armor.extend(new);
                    return Ok(());
                }
                let all = self.bags.iter_mut().filter(|(bag, _)| bag.number() <= 5);
                for stuff in all.flat_map(|(_, slots)| slots.iter_mut().flatten()) {
                    if OTHER_HAND.contains(&stuff.item.kind) != OTHER_HAND.contains(&kind) {
                        continue;
                    }
                    stuff.item.equipped &= !bit;
                }
                if let Some(stuff) = &mut self.bags[new.0].1[new.1] {
                    stuff.item.equipped |= bit;
                }
                Ok(())
            }
            Command::ChangeGold(gold) => {
                if self.map.instance != Instance::Outpost {
                    return Err("only possible in outposts");
                }
                if gold.carried + gold.stored != self.gold.carried + self.gold.stored {
                    return Err("there would be more or less gold than before");
                }
                if gold.carried > Gold::MOST_CARRIED || gold.stored > Gold::MOST_STORED {
                    return Err("there would be too much gold in one place");
                }
                self.gold = gold;
                Ok(())
            }
            Command::DonateFaction(faction) => self.take_donation(faction),
            Command::DropBundle => {
                self.living_player()?;
                match self.drop_item(0) || self.lay_down(0) {
                    true => Ok(()),
                    false => Err("the player carries nothing"),
                }
            }
            _ => Err("it is not about items"),
        }
    }

    /// Stacks of the same go together as far as they can. All else changes places.
    fn move_item(&mut self, item: ItemId, to: usize, slot: usize) -> Result<(), &'static str> {
        let is_for_materials = self.bags[to].0 == BagIndex::MATERIALS;
        let there = self.bags[to].1[slot].clone();
        let from = self.place_of(item)?;
        let Some(mut stuff) = self.bags[from.0].1[from.1].take() else {
            return Err("there is no such item in the bags");
        };
        let is_same = |other: &Stuff| {
            let (a, b) = (&other.item, &stuff.item);
            a.id != b.id && a.is_stackable() && (a.model, a.dye) == (b.model, b.dye)
        };
        let left = match there {
            Some(mut other) if is_same(&other) => {
                // The game splits a number of materials in two
                let count = 256 * other.item.equipped + other.item.quantity;
                let moved = stuff.item.quantity.min(BIGGEST_STACK.saturating_sub(count));
                stuff.item.quantity -= moved;
                other.item.quantity += moved;
                self.bags[to].1[slot] = Some(other);
                (stuff.item.quantity > 0).then_some(stuff)
            }
            Some(_) if is_for_materials => Some(stuff),
            other => {
                self.bags[to].1[slot] = Some(stuff);
                other.filter(|other| other.item.id != item)
            }
        };
        if (to, slot) != from {
            self.bags[from.0].1[from.1] = left;
        }
        Ok(())
    }

    fn use_item(&mut self, item: ItemId) -> Result<(), &'static str> {
        self.living_player()?;
        let summons = self
            .slot_of(item)?
            .as_ref()
            .and_then(|it| it.summons.clone());
        if let Some(summons) = &summons {
            self.may_summon(summons)?;
        }
        let captures = self.slot_of(item)?.as_ref();
        let captures = captures.and_then(|it| it.captures.clone());
        let captured = match captures {
            Some(captured) => Some((self.may_capture()?, captured)),
            None => None,
        };
        let slot = self.slot_of(item)?;
        let used = match slot {
            Some(stuff) if stuff.is_lasting => stuff.clone(),
            slot => take(slot, 1).ok_or("there is nothing left of it")?,
        };
        if let Some(summons) = &summons {
            self.call_allies(summons);
        }
        if let Some((skeleton, captured)) = captured {
            self.capture(skeleton, *captured);
        }
        let party = self.party_size();
        for (skill, time) in &used.effects {
            for index in 0..party {
                self.affect(index, *skill, *time);
            }
        }
        for (skill, time) in &used.own_effects {
            self.affect(0, *skill, *time);
            if let Some(player) = self.units.first_mut()
                && !player.ends_with_death.contains(skill)
            {
                player.ends_with_death.push(*skill);
            }
        }
        if used.alcohol > 0 {
            // https://wiki.guildwars.com/wiki/Drunk: one level less after each minute, and 5 levels at most
            let level = |points: u32| Duration::from_secs(60) * points;
            let now = self.now;
            let drunk = &mut self.units[0].drunk_until;
            *drunk = ((*drunk).max(now) + level(used.alcohol)).min(now + level(5));
        }
        if let Some(morale) = used.morale {
            let members = if morale.for_party { party } else { 1 };
            for unit in self.units.iter_mut().take(members) {
                unit.set_morale(unit.toll.morale + morale.percent);
            }
        }
        Ok(())
    }

    pub(super) fn affect(&mut self, index: usize, skill: SkillId, time: Duration) {
        let began = self.now - self.arrived_at;
        if let Some(unit) = self.units.get_mut(index) {
            unit.effects.retain(|effect| effect.skill != skill);
            unit.effects.push(ActiveEffect {
                skill,
                duration: Some(time),
                began,
            });
        }
    }

    /// Someone begins to keep up an enchantment. The same one on the same target takes the place of the old one.
    pub(super) fn maintain(&mut self, by: usize, skill: SkillId, target: usize) {
        let (caster, target_id) = (self.units[by].id(), self.units[target].id());
        self.end_maintained(|by, buff| {
            by == caster && buff.skill == skill && buff.target == target_id
        });
        let id = BuffId(self.next_buff);
        self.next_buff += 1;
        self.units[by].maintained.push(Maintained {
            id,
            skill,
            target: target_id,
        });
        let began = self.now - self.arrived_at;
        self.units[target].effects.push(ActiveEffect {
            skill,
            duration: None,
            began,
        });
    }

    /// Ends the enchantments chosen by who maintains them and by what they are. False if there was none.
    pub(super) fn end_maintained(&mut self, which: impl Fn(AgentId, &Maintained) -> bool) -> bool {
        let mut ended = Vec::new();
        for index in 0..self.units.len() {
            let unit = self.units.quietly(index);
            let by = unit.id();
            ended.extend(unit.maintained.extract_if(.., |buff| which(by, buff)));
        }
        for buff in &ended {
            let Some(target) = self.find(buff.target) else {
                continue;
            };
            let effects = &mut self.units[target].effects;
            let is_it =
                |effect: &ActiveEffect| effect.skill == buff.skill && effect.duration.is_none();
            if let Some(place) = effects.iter().position(is_it) {
                effects.remove(place);
            }
        }
        !ended.is_empty()
    }

    /// The player has come to an item it was told to pick up.
    pub(super) fn pick_up(&mut self, id: AgentId) {
        let Some(index) = self.find(id) else {
            return;
        };
        let me = self.units[0].id();
        let result = match &self.units[index].role {
            Role::Item { stuff } => {
                let owner = self.units[index].agent.owner;
                let name = stuff.name.as_deref();
                if owner.is_some_and(|owner| owner != me) {
                    Err("the item belongs to someone else")
                } else if name.is_some_and(|it| self.goals.keeps(it)) {
                    Err("the mission does not let the player have it yet")
                } else {
                    Ok(stuff.clone())
                }
            }
            _ => Err("it is not an item"),
        };
        let result = result.and_then(|stuff| {
            if stuff.is_bundle {
                self.take_in_hands(stuff);
            } else if stuff.item.model == Stuff::MONEY {
                if self.gold.carried + stuff.item.quantity > Gold::MOST_CARRIED {
                    return Err("the purse is full");
                }
                self.gold.carried += stuff.item.quantity;
            } else if !self.put_away(stuff, false) {
                return Err("the bags are full");
            }
            Ok(())
        });
        match result {
            Ok(()) => {
                self.units.remove(index);
                self.units[0].rests_until = self.now + STANDS_AFTERWARDS;
                self.happened(Happened::PickedUp(id));
            }
            Err(reason) => self.happened(Happened::Refused {
                command: Command::PickUp(id),
                reason,
            }),
        }
    }

    fn open_chest(&mut self) -> Result<(), &'static str> {
        self.living_player()?;
        let index = self.in_front_of.and_then(|id| self.find(id));
        let index = index
            .filter(|&index| self.units[0].distance_to(&self.units[index]) <= TALK_RANGE)
            .ok_or("the player is not in front of a chest")?;
        match self.units[index].role {
            Role::Chest { inside: None, .. } => return Err("the chest is open already"),
            Role::Chest { .. } => {}
            _ => return Err("it is not a chest"),
        }
        let mut slots = self.bags.iter_mut().flat_map(|(_, slots)| slots);
        let picks = slots.find(|slot| {
            slot.as_ref()
                .is_some_and(|stuff| stuff.item.model == Stuff::LOCKPICK)
        });
        if picks.and_then(|slot| take(slot, 1)).is_none() {
            return Err("there is no lockpick");
        }
        self.empty_chest(index);
        Ok(())
    }

    /// Uses what is in front of the player: a chest that needs no lockpick opens.
    pub(super) fn use_in_front(&mut self) {
        let Some(index) = self.in_front_of.and_then(|id| self.find(id)) else {
            return;
        };
        if let Role::Chest {
            inside: Some(_),
            is_locked: false,
        } = self.units[index].role
        {
            self.empty_chest(index);
        } else if let Role::Object(changes) = &self.units[index].role {
            let changes = changes.clone();
            changes(self);
        } else {
            self.touch_brazier(index);
            self.burn(index);
        }
    }

    fn empty_chest(&mut self, index: usize) {
        let Role::Chest { inside, .. } = &mut self.units[index].role else {
            return;
        };
        let content = inside.take().unwrap_or_default();
        let id = self.units[index].id();
        let at = self.units[index].agent.position;
        for (number, stuff) in content.into_iter().enumerate() {
            let at = at.towards(number as f32, range::ADJACENT);
            let me = self.units[0].id();
            self.drop_stuff(at, stuff, Some(me));
        }
        self.happened(Happened::ChestOpened(id));
    }

    fn take_donation(&mut self, faction: Faction) -> Result<(), &'static str> {
        let npc = self.talking_to.and_then(|npc| self.find(npc));
        let npc = npc
            .filter(|&npc| self.units[0].distance_to(&self.units[npc]) <= TALK_RANGE)
            .ok_or("no dialog is open")?;
        if !matches!(self.units[npc].role, Role::Npc { takes, .. } if takes == Some(faction)) {
            return Err("the NPC does not take these points");
        }
        let points = match faction {
            Faction::Kurzick => &mut self.factions.kurzick,
            Faction::Luxon => &mut self.factions.luxon,
        };
        *points = points
            .checked_sub(Command::DONATION)
            .ok_or("there are not enough points")?;
        Ok(())
    }

    /// Effects whose time is over are gone.
    pub(super) fn end_old_effects(&mut self) {
        let time = self.now - self.arrived_at;
        let goes_on = |effect: &ActiveEffect| {
            let end = effect.duration.map(|duration| effect.began + duration);
            end.is_none_or(|end| end > time)
        };
        let end = self.units.len();
        let mut from = 0;
        while let Some(index) = self.units.next(Due::Fade, from, end, time) {
            from = index + 1;
            if !self.units[index].effects.iter().all(goes_on) {
                self.units[index].effects.retain(goes_on);
            }
        }
    }
}

/// Takes some pieces off a stack. `None` if there are not that many.
pub(super) fn take(slot: &mut Option<Stuff>, count: u32) -> Option<Stuff> {
    let stuff = slot.as_mut()?;
    let left = stuff.item.quantity.checked_sub(count)?;
    if left == 0 {
        return slot.take();
    }
    stuff.item.quantity = left;
    let mut taken = stuff.clone();
    taken.item.quantity = count;
    Some(taken)
}

/// What can be read.
impl World {
    pub(crate) fn read_bag(&self, index: BagIndex) -> gw_core::Result<Option<Bag>> {
        let late = self.late(Value::Bags)?;
        self.check_loaded(late)?;
        let bags = match late {
            Some(view) => view.bags.clone(),
            None => shown_bags(&self.bags),
        };
        Ok(bags.into_iter().find(|bag| bag.index == index))
    }

    pub(crate) fn read_item_on_ground(&self, agent: AgentId) -> gw_core::Result<Option<Item>> {
        self.check(Value::ItemOnGround)?;
        self.check_loaded(None)?;
        let unit = self.find(agent).map(|index| &self.units[index]);
        Ok(unit.and_then(|unit| match &unit.role {
            Role::Item { stuff } => Some(stuff.item.clone()),
            _ => None,
        }))
    }

    pub(crate) fn read_equipped_item(&self, model: ModelId) -> gw_core::Result<Option<Item>> {
        let worn = self.read_worn_items()?;
        Ok(worn.into_iter().find(|item| item.model == model))
    }

    pub(crate) fn read_worn_items(&self) -> gw_core::Result<Vec<Item>> {
        let late = self.late(Value::Bags)?;
        self.check_loaded(late)?;
        let bags = late.map_or_else(|| shown_bags(&self.bags), |view| view.bags.clone());
        // In the material storage the same number means something else
        let carried = bags.into_iter().filter(|bag| bag.index.number() <= 5);
        let items = carried.flat_map(|bag| bag.items).map(|(_, item)| item);
        let held = items.filter(|item| item.equipped > 0);
        let armor = self.armor.iter().map(|stuff| stuff.item.clone());
        Ok(held.chain(armor).collect())
    }

    pub(crate) fn read_hero_items(&self, hero: HeroIndex) -> gw_core::Result<HeroItems> {
        self.check_loaded(None)?;
        let hero = self.hero_characters.get(hero.index());
        let (_, hero) = hero.ok_or_else(|| Error::Unreadable("a hero that is not there".into()))?;
        Ok(HeroItems {
            weapon: hero.wears.first().map(|item| item.id),
            offhand: None,
            items: hero.wears.clone(),
        })
    }

    pub(crate) fn read_held_items(&self, agent: AgentId) -> gw_core::Result<HeroItems> {
        self.check_loaded(None)?;
        let items = match self.find(agent).map(|index| &self.units[index].role) {
            Some(Role::Foe { kind, .. }) => kind.holds.clone(),
            _ => Vec::new(),
        };
        Ok(HeroItems {
            weapon: items.first().map(|item| item.id),
            offhand: items.get(1).map(|item| item.id),
            items,
        })
    }

    pub(crate) fn read_gold(&self) -> gw_core::Result<Gold> {
        let late = self.late(Value::Gold)?;
        self.check_loaded(late)?;
        Ok(late.map_or(self.gold, |view| view.gold))
    }

    pub(crate) fn read_effects(&self, of: Member) -> gw_core::Result<Vec<ActiveEffect>> {
        let late = self.late(Value::Effects)?;
        self.check_loaded(late)?;
        let index = member_place(of);
        let missing = || Error::Unreadable(format!("the effects of member {index}"));
        match late {
            Some(view) => view.effects.get(index).cloned().ok_or_else(missing),
            None if index < self.commanded() => Ok(self.units[index].effects.clone()),
            None => Err(missing()),
        }
    }

    pub(crate) fn read_maintained(&self, of: Member) -> gw_core::Result<Vec<Maintained>> {
        let late = self.late(Value::Effects)?;
        self.check_loaded(late)?;
        let index = member_place(of);
        let missing = || Error::Unreadable(format!("the enchantments of member {index}"));
        match late {
            Some(view) => view.maintained.get(index).cloned().ok_or_else(missing),
            None if index < self.commanded() => Ok(self.units[index].maintained.clone()),
            None => Err(missing()),
        }
    }

    pub(crate) fn read_morale(&self, of: Member) -> gw_core::Result<i32> {
        self.check(Value::Morale)?;
        self.check_loaded(None)?;
        let index = member_place(of);
        if index >= self.commanded() {
            return Err(Error::Unreadable(format!("the morale of member {index}")));
        }
        Ok(self.units[index].toll.morale)
    }

    pub(crate) fn read_instance_time(&self) -> gw_core::Result<Duration> {
        self.check_loaded(None)?;
        Ok(self.now - self.arrived_at)
    }
}
