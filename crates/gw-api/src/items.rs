//! Reads items, bags, gold and effects.

use std::time::Duration;

use gw_core::{
    ActiveEffect, AgentId, Bag, BagIndex, BuffId, Error, Gold, HeroIndex, HeroItems, Item, ItemId,
    Maintained, Member, ModelId, Result, SkillId,
};
use gw_memory::{Memory, MemoryError};

use crate::GameClient;
use crate::client::{MemoryResult, unreadable};
use crate::structures::{Raw, agent};
use crate::trade::batch;

// Larger numbers mean that what was read is not the number of these things
const MOST_SLOTS: u32 = 100;
const MOST_ITEMS: u32 = 0x10000;
const MOST_MODS: u32 = 1_000;
const MOST_WARES: u32 = 1_000;
// GWA2_ID_Items.au3: ID_TYPE_MATERIAL
const MATERIAL: u8 = 11;
const MOST_EFFECTS: u32 = 1_000;

// GWA2_Assembly.au3: $BAG_STRUCT_TEMPLATE
mod bag {
    pub const ID: usize = 8;
    pub const ITEM_ARRAY: usize = 24;
    pub const SLOTS: usize = 32;
    pub const SIZE: usize = 36;
}

// GWA2_Assembly.au3: $ITEM_STRUCT_TEMPLATE
mod item {
    pub const ID: usize = 0;
    pub const AGENT_ID: usize = 4;
    pub const BAG: usize = 12;
    pub const MOD_STRUCT: usize = 16;
    pub const MOD_STRUCT_SIZE: usize = 20;
    pub const CUSTOMIZED: usize = 24;
    pub const TYPE: usize = 32;
    pub const DYE_COLOR: usize = 34;
    pub const VALUE: usize = 36;
    pub const INTERACTION: usize = 40;
    pub const MODEL_ID: usize = 44;
    pub const NAME_ENC: usize = 52;
    pub const NAME_STRING: usize = 56;
    pub const IS_MATERIAL_SALVAGEABLE: usize = 74;
    pub const QUANTITY: usize = 76;
    pub const EQUIPPED: usize = 78;
    /// Up to the last field used.
    pub const SIZE_USED: usize = EQUIPPED + 1;
}

// GWA2_Assembly.au3: $EFFECT_STRUCT_TEMPLATE
mod effect {
    pub const SKILL_ID: usize = 0;
    pub const DURATION: usize = 16;
    pub const TIME_STAMP: usize = 20;
    pub const SIZE: usize = 24;
}

// GWA2_Assembly.au3: $BUFF_STRUCT_TEMPLATE
mod buff {
    pub const SKILL_ID: usize = 0;
    pub const BUFF_ID: usize = 8;
    pub const TARGET_ID: usize = 12;
    pub const SIZE: usize = 16;
}

/// The effects on one agent and the enchantments it maintains, in the list of all that have some.
// GWA2.au3: GetEffect, GetBuffCount, GetBuffByIndex
mod affected {
    pub const AGENT_ID: usize = 0;
    pub const BUFFS: usize = 0x4;
    pub const BUFF_COUNT: usize = 0xC;
    pub const EFFECTS: usize = 0x14;
    pub const COUNT: usize = 0x1C;
    pub const SIZE: usize = 0x24;
}

/// Fails if a number is larger than it can be, like any other failed read.
fn at_most(number: u32, most: u32, address: u32) -> MemoryResult<u32> {
    if number > most {
        return Err(MemoryError::Read { address, size: 4 });
    }
    Ok(number)
}

impl<M: Memory> GameClient<M> {
    fn read_raw<const SIZE: usize>(&self, address: u32) -> MemoryResult<Raw<SIZE>> {
        let mut raw = Raw([0; SIZE]);
        self.memory.read(address, &mut raw.0)?;
        Ok(raw)
    }

    // GWA2.au3: GetBag and GetItemBySlot
    pub(crate) fn read_bag(&self, index: BagIndex) -> Result<Option<Bag>> {
        self.check_loaded()?;
        let what = format!("bag {}", index.number());
        let read = || -> MemoryResult<_> {
            let place = 4 * u32::from(index.number());
            let pointer = self.read_chain(&[0, 0x18, 0x40, 0xF8, place])?;
            if pointer == 0 {
                return Ok(None);
            }
            let raw = self.read_raw::<{ bag::SIZE }>(pointer)?;
            let slots = at_most(raw.u32(bag::SLOTS), MOST_SLOTS, pointer)?;
            let mut items = vec![0; 4 * slots as usize];
            if !items.is_empty() {
                self.memory.read(raw.u32(bag::ITEM_ARRAY), &mut items)?;
            }
            Ok(Some((raw.u32(bag::ID), items)))
        };
        let Some((id, pointers)) = read().map_err(unreadable(&what))? else {
            return Ok(None);
        };
        let mut result = Bag {
            index,
            id,
            size: pointers.len() / 4,
            free: Vec::new(),
            items: Vec::new(),
        };
        for (slot, pointer) in (1..).zip(pointers.as_chunks::<4>().0) {
            match u32::from_le_bytes(*pointer) {
                0 => result.free.push(slot),
                pointer => match self.item_at(pointer) {
                    Ok(item) => result.items.push((slot, item)),
                    // One bad item is left out
                    Err(MemoryError::ProcessClosed) => return Err(Error::GameClosed),
                    Err(_) => {}
                },
            }
        }
        Ok(Some(result))
    }

    fn item_at(&self, pointer: u32) -> MemoryResult<Item> {
        let raw = self.read_raw::<{ item::SIZE_USED }>(pointer)?;
        let mut result = Item::new(ItemId(raw.u32(item::ID)), ModelId(raw.u32(item::MODEL_ID)));
        result.agent = Some(AgentId(raw.u32(item::AGENT_ID))).filter(|agent| agent.0 != 0);
        result.kind = u32::from(raw.u8(item::TYPE));
        result.dye = u32::from(raw.u16(item::DYE_COLOR));
        result.interaction = raw.u32(item::INTERACTION);
        result.quantity = u32::from(raw.u16(item::QUANTITY));
        result.value = u32::from(raw.u16(item::VALUE));
        result.equipped = u32::from(raw.u8(item::EQUIPPED));
        result.is_customised = raw.u32(item::CUSTOMIZED) != 0;
        result.has_materials = raw.u8(item::IS_MATERIAL_SALVAGEABLE) != 0;
        // GWA2.au3: GetRarity
        let name = raw.u32(item::NAME_STRING);
        if name != 0 {
            let rarity = self.read_raw::<2>(name)?;
            result.rarity = Some(u32::from(rarity.u16(0)));
        }
        // GWA2.au3: GetModStruct
        let mods = raw.u32(item::MOD_STRUCT);
        if mods != 0 {
            let count = at_most(raw.u32(item::MOD_STRUCT_SIZE), MOST_MODS, pointer)?;
            result.mods = vec![0; 4 * count as usize];
            if count > 0 {
                self.memory.read(mods, &mut result.mods)?;
            }
        }
        Ok(result)
    }

    /// Where the name of an item is, in the code of the game.
    pub(crate) fn name_of_item(&self, id: ItemId) -> MemoryResult<Option<u32>> {
        if id.0 == 0 || id.0 > MOST_ITEMS {
            return Ok(None);
        }
        let pointer = self.read_chain(&[0, 0x18, 0x40, 0xB8, 4 * id.0])?;
        if pointer == 0 {
            return Ok(None);
        }
        let raw = self.read_raw::<{ item::SIZE_USED }>(pointer)?;
        let name = raw.u32(item::NAME_ENC);
        Ok((name != 0 && raw.u32(item::ID) == id.0).then_some(name))
    }

    /// The first of all items that fits.
    fn find_item(
        &self,
        fits: impl Fn(&Raw<{ item::SIZE_USED }>) -> bool,
    ) -> MemoryResult<Option<Item>> {
        let mut found = None;
        self.each_item(|pointer, raw| {
            if fits(raw) {
                found = Some(self.item_at(pointer)?);
            }
            Ok(found.is_none())
        })?;
        Ok(found)
    }

    /// Looks at all items until `look` says false, whether in a bag, on the ground or at a trader. What cannot be read is passed
    /// over.
    // GWA2.au3: GetItemByFilter
    fn each_item(
        &self,
        mut look: impl FnMut(u32, &Raw<{ item::SIZE_USED }>) -> MemoryResult<bool>,
    ) -> MemoryResult<()> {
        let count = self.read_chain(&[0, 0x18, 0x40, 0xC0])?;
        let array = self.read_chain(&[0, 0x18, 0x40, 0xB8])?;
        if count == 0 || array == 0 {
            return Ok(());
        }
        let count = at_most(count, MOST_ITEMS, array)?;
        // The place of ID 0 is never used
        let mut pointers = vec![0; 4 * count as usize];
        self.memory.read(array.wrapping_add(4), &mut pointers)?;
        for pointer in pointers.as_chunks::<4>().0 {
            let pointer = u32::from_le_bytes(*pointer);
            if pointer == 0 {
                continue;
            }
            match self.read_raw(pointer) {
                Ok(raw) => {
                    if !look(pointer, &raw)? {
                        break;
                    }
                }
                Err(MemoryError::ProcessClosed) => return Err(MemoryError::ProcessClosed),
                Err(_) => {}
            }
        }
        Ok(())
    }

    // GWA2.au3: GetItemByAgentID
    pub(crate) fn read_item_on_ground(&self, agent: AgentId) -> Result<Option<Item>> {
        self.check_loaded()?;
        // Items that are not on the ground have no agent either
        if agent.0 == 0 {
            return Ok(None);
        }
        self.find_item(|raw| raw.u32(item::AGENT_ID) == agent.0)
            .map_err(unreadable(format!("the item of agent {agent}")))
    }

    // GWA2.au3: IsItemEquippedInWeaponSlot, which only looks at the first item of the model
    pub(crate) fn read_equipped_item(&self, model: ModelId) -> Result<Option<Item>> {
        self.check_loaded()?;
        self.find_item(|raw| raw.u32(item::MODEL_ID) == model.0 && raw.u8(item::EQUIPPED) != 0)
            .map_err(unreadable(format!("the equipped item {}", model.0)))
    }

    pub(crate) fn read_worn_items(&self) -> Result<Vec<Item>> {
        self.check_loaded()?;
        let read = || -> MemoryResult<_> {
            let mut known_bags = Vec::new();
            for index in 1..=21 {
                known_bags.push(self.read_chain(&[0, 0x18, 0x40, 0xF8, 4 * index])?);
            }
            // Of each: where it is, its bag, and whether it is in a weapon set
            let mut all = Vec::new();
            self.each_item(|pointer, raw| {
                // In the material storage the same field counts pieces
                let in_set = raw.u8(item::EQUIPPED) != 0 && raw.u8(item::TYPE) != MATERIAL;
                all.push((pointer, raw.u32(item::BAG), in_set));
                Ok(true)
            })?;
            // Armor is in no weapon set. It lies with the weapon in use, in a bag that is not one of those to look into
            let is_body = |bag: u32| bag != 0 && !known_bags.contains(&bag);
            let body: Vec<_> = all
                .iter()
                .filter(|(_, bag, in_set)| *in_set && is_body(*bag))
                .map(|(_, bag, _)| *bag)
                .collect();
            let mut worn = Vec::new();
            for (pointer, bag, in_set) in all {
                if in_set || body.contains(&bag) {
                    match self.item_at(pointer) {
                        Err(MemoryError::ProcessClosed) => return Err(MemoryError::ProcessClosed),
                        item => worn.extend(item.ok()),
                    }
                }
            }
            Ok(worn)
        };
        read().map_err(unreadable("the items that are worn"))
    }

    pub(crate) fn read_hero_items(&self, hero: HeroIndex) -> Result<HeroItems> {
        self.check_loaded()?;
        self.read_held_items(self.read_hero_agent(hero)?)
    }

    /// The items in the hands of somebody, those that say they are its own, and what lies in one bag with them, like the armor of
    /// the player lies with the weapon in use. In a real run, heroes had all they wear. Whether foes have any was not known when
    /// this was written.
    pub(crate) fn read_held_items(&self, owner: AgentId) -> Result<HeroItems> {
        self.check_loaded()?;
        let player = self.read_player_id()?;
        let read = || -> MemoryResult<_> {
            // GWA2_Assembly.au3: $AGENT_STRUCT_TEMPLATE
            let in_hand = |agent: AgentId| -> MemoryResult<[Option<ItemId>; 2]> {
                let Some(pointer) = self.agent_pointer(agent)? else {
                    return Ok([None; 2]);
                };
                // The end of the structure can reach into memory that cannot be read
                let ids = self.read_raw::<4>(pointer.wrapping_add(agent::WEAPON_ITEM_ID as u32));
                let ids = match ids {
                    Err(MemoryError::ProcessClosed) => return Err(MemoryError::ProcessClosed),
                    ids => ids.unwrap_or(Raw([0; 4])),
                };
                let id = |place| Some(ItemId(u32::from(ids.u16(place)))).filter(|it| it.0 != 0);
                Ok([id(0), id(agent::OFFHAND_ITEM_ID - agent::WEAPON_ITEM_ID)])
            };
            let [weapon, offhand] = in_hand(owner)?;
            let of_player = in_hand(player)?;
            let mut not_its_own = vec![0];
            for index in 1..=21 {
                not_its_own.push(self.read_chain(&[0, 0x18, 0x40, 0xF8, 4 * index])?);
            }
            let mut all = Vec::new();
            self.each_item(|pointer, raw| {
                let id = Some(ItemId(raw.u32(item::ID)));
                let bag = raw.u32(item::BAG);
                if of_player.contains(&id) {
                    not_its_own.push(bag);
                }
                let is_its_own =
                    raw.u32(item::AGENT_ID) == owner.0 || [weapon, offhand].contains(&id);
                all.push((pointer, bag, is_its_own));
                Ok(true)
            })?;
            let own = all.iter().filter(|(_, _, is_its_own)| *is_its_own);
            let bags: Vec<_> = own.map(|(_, bag, _)| *bag).collect();
            let mut items = Vec::new();
            for (pointer, bag, is_its_own) in all {
                if is_its_own || (bags.contains(&bag) && !not_its_own.contains(&bag)) {
                    match self.item_at(pointer) {
                        Err(MemoryError::ProcessClosed) => return Err(MemoryError::ProcessClosed),
                        item => items.extend(item.ok()),
                    }
                }
            }
            Ok(HeroItems {
                weapon,
                offhand,
                items,
            })
        };
        read().map_err(unreadable(format!("the items of agent {}", owner.0)))
    }

    /// The items a trader has are in no bag and not on the ground.
    // GWA2.au3: TraderRequest
    pub(crate) fn read_trader_ware(&self, model: ModelId) -> Result<Option<Item>> {
        self.check_loaded()?;
        self.find_item(|raw| {
            raw.u32(item::MODEL_ID) == model.0
                && raw.u32(item::BAG) == 0
                && raw.u32(item::AGENT_ID) == 0
        })
        .map_err(unreadable("the wares of the trader"))
    }

    /// The numbers in the list of the shop, and whether these are only its own wares. They are if `count` fits, which is how many
    /// the game has said that there are. Otherwise it is all that the list has room for, with wares of the shop before at the end.
    // GWA2.au3: GetMerchantItemsBase, GetMerchantItemsSize. What the original takes for the size is the room of the list. The
    // place of the size, behind it, has 0 while a shop is open: seen in a recorded run
    fn ware_ids(&self, count: Option<u32>) -> MemoryResult<(Vec<u32>, bool)> {
        let base = self.read_chain(&[0, 0x18, 0x2C, 0x24])?;
        let room = self.read_chain(&[0, 0x18, 0x2C, 0x28])?;
        if base == 0 || room == 0 {
            return Ok((Vec::new(), false));
        }
        let room = at_most(room, MOST_WARES, base)?;
        let count = count.filter(|count| (1..=room).contains(count));
        let mut ids = vec![0; 4 * count.unwrap_or(room) as usize];
        self.memory.read(base, &mut ids)?;
        let ids = ids.as_chunks::<4>().0.iter();
        let ids = ids.map(|id| u32::from_le_bytes(*id));
        // Behind the wares there can be anything
        let ids = ids.filter(|id| (1..=MOST_ITEMS).contains(id)).collect();
        Ok((ids, count.is_some()))
    }

    /// An item, and whether nobody has it: it is in no bag.
    fn ware(&self, id: u32) -> MemoryResult<(bool, Item)> {
        let pointer = self.read_chain(&[0, 0x18, 0x40, 0xB8, 4 * id])?;
        let bag = self
            .memory
            .read_u32(pointer.wrapping_add(item::BAG as u32))?;
        Ok((bag == 0, self.item_at(pointer)?))
    }

    /// The first of this model in the list of the shop, with all that is in it. The wares of the shop that is open come before
    /// those of the shop before.
    // GWA2.au3: GetMerchantItemPtrByModelID
    pub(crate) fn read_merchant_ware(
        &self,
        model: ModelId,
        count: Option<u32>,
    ) -> Result<Option<Item>> {
        self.check_loaded()?;
        let read = || -> MemoryResult<_> {
            for id in self.ware_ids(count)?.0 {
                match self.ware(id) {
                    Ok((true, item)) if item.model == model => return Ok(Some(item)),
                    Err(MemoryError::ProcessClosed) => return Err(MemoryError::ProcessClosed),
                    // One bad item is left out
                    _ => {}
                }
            }
            Ok(None)
        };
        read().map_err(unreadable("the wares of the merchant"))
    }

    /// `count` is how many the game has said that there are. Without it, the wares end where the numbers fall, because those of
    /// the shop before mostly have lower ones. That is too early if the game gives old numbers again, as in a recorded run. So
    /// whoever wants a certain ware asks for it with [`Self::read_merchant_ware`].
    ///
    /// A trader's list begins with what the player could sell there, in place of as many of its wares: seen in a recorded run.
    /// Those wares are looked for among the other items.
    pub(crate) fn read_wares(&self, count: Option<u32>) -> Result<Vec<Item>> {
        self.check_loaded()?;
        let read = || -> MemoryResult<_> {
            let (ids, are_all_its_own) = self.ware_ids(count)?;
            let mut wares: Vec<Item> = Vec::new();
            let mut covered = 0;
            for id in ids {
                if !are_all_its_own && wares.last().is_some_and(|last| id < last.id.0) {
                    break;
                }
                match self.ware(id) {
                    Ok((true, item)) => wares.push(item),
                    Ok(_) => covered += 1,
                    Err(MemoryError::ProcessClosed) => return Err(MemoryError::ProcessClosed),
                    // One bad item is left out
                    Err(_) => {}
                }
            }
            if covered > 0 && are_all_its_own {
                let mut found = self.covered_wares(&wares)?;
                // With another number, others are among them
                if found.len() == covered {
                    found.append(&mut wares);
                    wares = found;
                }
            }
            Ok(wares)
        };
        read().map_err(unreadable("the wares of the merchant"))
    }

    /// Items like the wares, with lower numbers, that nobody has.
    fn covered_wares(&self, wares: &[Item]) -> MemoryResult<Vec<Item>> {
        let mut found = Vec::new();
        let Some(first) = wares.first() else {
            return Ok(found);
        };
        self.each_item(|pointer, raw| {
            let is_free = raw.u32(item::BAG) == 0 && raw.u32(item::AGENT_ID) == 0;
            if raw.u32(item::ID) < first.id.0
                && is_free
                && u32::from(raw.u8(item::TYPE)) == first.kind
            {
                match self.item_at(pointer) {
                    Ok(item) if batch(&item) == batch(first) => found.push(item),
                    Err(MemoryError::ProcessClosed) => return Err(MemoryError::ProcessClosed),
                    _ => {}
                }
            }
            Ok(true)
        })?;
        found.retain(|item| {
            wares
                .iter()
                .all(|ware| (ware.model, &ware.mods) != (item.model, &item.mods))
        });
        Ok(found)
    }

    // GWA2.au3: StartSalvageWithKit
    pub(crate) fn read_salvage_session(&self) -> Result<u32> {
        self.check_loaded()?;
        let session = self.read_chain(&[0, 0x18, 0x2C, 0x690]);
        session.map_err(unreadable("the number for the salvage"))
    }

    // GWA2.au3: GetGoldCharacter, GetGoldStorage
    pub(crate) fn read_gold(&self) -> Result<Gold> {
        self.check_loaded()?;
        let read = || -> MemoryResult<_> {
            Ok(Gold {
                carried: self.read_chain(&[0, 0x18, 0x40, 0xF8, 0x90])?,
                stored: self.read_chain(&[0, 0x18, 0x40, 0xF8, 0x94])?,
            })
        };
        read().map_err(unreadable("the gold"))
    }

    fn member_agent(&self, of: Member) -> Result<AgentId> {
        let player = self.read_player_id()?;
        match of {
            Member::Player => Ok(player),
            Member::Hero(hero) => self.read_hero_agent(hero),
        }
    }

    /// The entry of the player or a hero in the list of all who have or maintain an effect, and where it is. `None` if there is
    /// none.
    // GWA2.au3: GetEffect, GetBuffCount
    fn affected(&self, agent: AgentId) -> MemoryResult<Option<(Raw<{ affected::SIZE }>, u32)>> {
        let count = self.read_chain(&[0, 0x18, 0x2C, 0x510])?;
        if count == 0 {
            return Ok(None);
        }
        let first = self.read_chain(&[0, 0x18, 0x2C, 0x508])?;
        let count = at_most(count, MOST_EFFECTS, first)?;
        for index in 0..count {
            let address = first.wrapping_add(index * affected::SIZE as u32);
            let entry = self.read_raw::<{ affected::SIZE }>(address)?;
            if entry.u32(affected::AGENT_ID) == agent.0 {
                return Ok(Some((entry, address)));
            }
        }
        Ok(None)
    }

    /// The structures of one agent, given by where the entry has their address and their number.
    fn read_affected<const SIZE: usize>(
        &self,
        agent: AgentId,
        list: usize,
        number: usize,
    ) -> MemoryResult<Vec<Raw<SIZE>>> {
        let Some((entry, address)) = self.affected(agent)? else {
            return Ok(Vec::new());
        };
        let first = entry.u32(list);
        let count = at_most(entry.u32(number), MOST_EFFECTS, address)?;
        (0..count)
            .map(|index| self.read_raw(first.wrapping_add(index * SIZE as u32)))
            .collect()
    }

    // GWA2.au3: GetEffect without a skill
    pub(crate) fn read_effects(&self, of: Member) -> Result<Vec<ActiveEffect>> {
        let agent = self.member_agent(of)?;
        let effects = self
            .read_affected::<{ effect::SIZE }>(agent, affected::EFFECTS, affected::COUNT)
            .map_err(unreadable("the effects"))?;
        Ok(effects.iter().map(Raw::effect).collect())
    }

    // GWA2.au3: GetBuffCount and GetBuffByIndex
    pub(crate) fn read_maintained(&self, of: Member) -> Result<Vec<Maintained>> {
        let agent = self.member_agent(of)?;
        let buffs = self
            .read_affected::<{ buff::SIZE }>(agent, affected::BUFFS, affected::BUFF_COUNT)
            .map_err(unreadable("the maintained enchantments"))?;
        Ok(buffs.iter().map(Raw::maintained).collect())
    }

    // GWA2.au3: GetMorale
    pub(crate) fn read_morale(&self, of: Member) -> Result<i32> {
        let agent = self.member_agent(of)?;
        let read = || -> MemoryResult<_> {
            let mask = self.read_chain(&[0, 0x18, 0x2C, 0x638])?;
            let place = 8 + 0xC * (agent.0 & mask);
            let address = self.memory.follow(
                self.addresses.base_pointer,
                &[0, 0x18, 0x2C, 0x62C, place, 0x18],
            )?;
            // 40 to 110 in the game
            at_most(self.memory.read_u32(address)?, 200, address)
        };
        let percent = read().map_err(unreadable("the morale"))?;
        Ok(percent.cast_signed() - 100)
    }

    // GWA2.au3: GetInstanceUpTime
    pub(crate) fn read_instance_time(&self) -> Result<Duration> {
        self.check_loaded()?;
        let time = self.read_chain(&[0, 0x18, 0x8, 0x1AC]);
        let time = time.map_err(unreadable("the time on this map"))?;
        Ok(Duration::from_millis(u64::from(time)))
    }
}

impl Raw<{ effect::SIZE }> {
    fn effect(&self) -> ActiveEffect {
        ActiveEffect {
            skill: SkillId(self.u32(effect::SKILL_ID)),
            duration: Duration::try_from_secs_f32(self.f32(effect::DURATION)).ok(),
            began: Duration::from_millis(u64::from(self.u32(effect::TIME_STAMP))),
        }
    }
}

impl Raw<{ buff::SIZE }> {
    fn maintained(&self) -> Maintained {
        Maintained {
            id: BuffId(self.u32(buff::BUFF_ID)),
            skill: SkillId(self.u32(buff::SKILL_ID)),
            target: AgentId(self.u32(buff::TARGET_ID)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::structures::tests::{check, end};
    use crate::testing::{FakeGame, put};
    use gw_core::{Game, HeroId, HeroIndex};

    // Copied from GWA2_Assembly.au3
    const BAG: &str = "long TypeBag;long index;long ID;\
        ptr containerItem;long ItemsCount;ptr bagArray;\
        ptr itemArray;long fakeSlots;long slots;";
    const ITEM: &str = "long ID;long AgentID;\
        ptr BagEquiped;ptr Bag;\
        ptr ModStruct;long ModStructSize;\
        ptr Customized;long ModelFileID;byte Type;\
        byte DyeTint;short DyeColor;\
        short Value;byte unknown38[2];long Interaction;long ModelID;\
        ptr ModString;ptr NameEnc;ptr NameString;ptr SingleItemName;\
        byte unknown64[8];short ItemFormula;byte IsMaterialSalvageable;byte unknown75;\
        short Quantity;byte Equipped;byte Profession;byte Slot;";
    const EFFECT: &str = "long SkillID;long AttributeLevel;long EffectID;long AgentID;\
        float Duration;long TimeStamp;";
    const BUFF: &str = "long SkillID;long unknown1;long BuffID;long TargetID;";

    #[test]
    fn fields_are_where_the_original_has_them() {
        check(
            BAG,
            &[
                ("ID", bag::ID),
                ("itemArray", bag::ITEM_ARRAY),
                ("slots", bag::SLOTS),
            ],
        );
        assert_eq!(end(BAG), bag::SIZE);
        check(
            ITEM,
            &[
                ("ID", item::ID),
                ("AgentID", item::AGENT_ID),
                ("ModStruct", item::MOD_STRUCT),
                ("ModStructSize", item::MOD_STRUCT_SIZE),
                ("Bag", item::BAG),
                ("Customized", item::CUSTOMIZED),
                ("Value", item::VALUE),
                ("IsMaterialSalvageable", item::IS_MATERIAL_SALVAGEABLE),
                ("Equipped", item::EQUIPPED),
                ("Type", item::TYPE),
                ("DyeColor", item::DYE_COLOR),
                ("Interaction", item::INTERACTION),
                ("ModelID", item::MODEL_ID),
                ("NameString", item::NAME_STRING),
                ("Quantity", item::QUANTITY),
            ],
        );
        check(
            EFFECT,
            &[
                ("SkillID", effect::SKILL_ID),
                ("Duration", effect::DURATION),
                ("TimeStamp", effect::TIME_STAMP),
            ],
        );
        assert_eq!(end(EFFECT), effect::SIZE);
        check(
            BUFF,
            &[
                ("SkillID", buff::SKILL_ID),
                ("BuffID", buff::BUFF_ID),
                ("TargetID", buff::TARGET_ID),
            ],
        );
        assert_eq!(end(BUFF), buff::SIZE);
    }

    const INVENTORY: u32 = 0x30_0000;
    const BAGS: u32 = 0x31_0000;
    const SLOTS: u32 = 0x32_0000;
    const ITEMS: u32 = 0x33_0000;
    const TEXTS: u32 = 0x34_0000;

    fn number(bytes: &mut [u8], offset: usize, value: u32) {
        put(bytes, offset, value.to_le_bytes());
    }

    fn with_inventory() -> FakeGame {
        let game = FakeGame::new();
        // GWA2.au3: GetBagPtr. The context of the items is at 0x40, the bags at 0xF8, the item array at 0xB8
        game.add(INVENTORY, &[0; 0x100]);
        game.add(BAGS, &[0; 0x100]);
        game.set(FakeGame::GAME_CONTEXT + 0x40, INVENTORY);
        game.set(INVENTORY + 0xF8, BAGS);
        game
    }

    fn a_dye() -> Vec<u8> {
        // Offsets counted by hand in $ITEM_STRUCT_TEMPLATE. All other fields say something else
        let mut dye = vec![0xEE; 81];
        number(&mut dye, 0, 0x123);
        number(&mut dye, 4, 0);
        number(&mut dye, 16, TEXTS + 0x10);
        number(&mut dye, 20, 2);
        number(&mut dye, 24, 0);
        put(&mut dye, 32, [10, 0xEE, 12, 0]);
        number(&mut dye, 40, 0x80001);
        number(&mut dye, 44, 146);
        number(&mut dye, 56, TEXTS);
        put(&mut dye, 36, 40u16.to_le_bytes());
        put(&mut dye, 74, [1]);
        put(&mut dye, 76, 250u16.to_le_bytes());
        put(&mut dye, 78, [3]);
        dye
    }

    fn fill_texts(game: &FakeGame) {
        let mut texts = vec![0; 0x100];
        put(&mut texts, 0, 2624u16.to_le_bytes());
        put(&mut texts, 0x10, [9, 1, 0x98, 0x27, 1, 2, 3, 4]);
        game.add(TEXTS, &texts);
    }

    #[test]
    fn a_bag_with_an_item_free_slots_and_one_that_cannot_be_read() {
        let game = with_inventory();
        fill_texts(&game);
        let mut bag = vec![0xEE; 36];
        number(&mut bag, 8, 77);
        number(&mut bag, 24, SLOTS);
        number(&mut bag, 32, 4);
        game.add(BAGS + 0x1000, &bag);
        game.set(BAGS + 4 * 2, BAGS + 0x1000);
        // Empty, the dye, nowhere, empty
        let mut slots = vec![0; 16];
        number(&mut slots, 4, ITEMS);
        number(&mut slots, 8, 0x6666_0000);
        game.add(SLOTS, &slots);
        game.add(ITEMS, &a_dye());

        let index = BagIndex::new(2).unwrap();
        let read = game.client().bag(index).unwrap().unwrap();
        let dye = Item {
            id: ItemId(0x123),
            agent: None,
            model: ModelId(146),
            kind: 10,
            rarity: Some(2624),
            dye: 12,
            interaction: 0x80001,
            quantity: 250,
            mods: vec![9, 1, 0x98, 0x27, 1, 2, 3, 4],
            value: 40,
            equipped: 3,
            is_customised: false,
            has_materials: true,
        };
        assert_eq!((read.index, read.id), (index, 77));
        assert_eq!(read.free, [1, 4]);
        assert!(!read.is_complete());
        assert_eq!(read.items, [(2, dye)]);

        let missing = BagIndex::new(3).unwrap();
        assert_eq!(game.client().bag(missing), Ok(None));
    }

    #[test]
    fn an_inventory_that_is_not_there_is_an_error_and_not_empty() {
        let game = FakeGame::new();
        let client = game.client();
        let pack = BagIndex::new(1).unwrap();
        assert!(client.bag(pack).unwrap_err().is_passing());
        assert!(client.gold().unwrap_err().is_passing());
        assert!(client.item_on_ground(AgentId(6)).unwrap_err().is_passing());

        // While a map loads, the old one may still be there
        let game = with_inventory();
        assert_eq!(game.client().bag(pack), Ok(None));
        game.set(FakeGame::INSTANCE_INFO + 4, 2);
        assert_eq!(game.client().bag(pack), Err(Error::NotLoaded));
        assert_eq!(game.client().gold(), Err(Error::NotLoaded));

        // The number of slots makes no sense
        let game = with_inventory();
        game.add(BAGS + 0x1000, &[0xEE; 36]);
        game.set(BAGS + 4, BAGS + 0x1000);
        assert!(game.client().bag(pack).unwrap_err().is_passing());
    }

    #[test]
    fn an_item_on_the_ground_is_found_by_its_agent() {
        let game = with_inventory();
        fill_texts(&game);
        // IDs 0 to 3. The place of 1 is empty, 2 cannot be read, and the last one counts too
        let mut list = vec![0; 16];
        number(&mut list, 8, 0x6666_0000);
        number(&mut list, 12, ITEMS);
        game.add(SLOTS, &list);
        game.set(INVENTORY + 0xB8, SLOTS);
        game.set(INVENTORY + 0xC0, 3);
        let mut dye = a_dye();
        number(&mut dye, 4, 6);
        // Without a name and modifiers
        number(&mut dye, 16, 0);
        number(&mut dye, 56, 0);
        game.add(ITEMS, &dye);

        let client = game.client();
        let item = client.item_on_ground(AgentId(6)).unwrap().unwrap();
        assert_eq!((item.agent, item.model), (Some(AgentId(6)), ModelId(146)));
        assert_eq!((item.rarity, item.mods), (None, vec![]));
        assert_eq!(client.item_on_ground(AgentId(7)), Ok(None));
        assert_eq!(client.item_on_ground(AgentId(0)), Ok(None));
    }

    #[test]
    fn wares_are_found_by_their_ids_and_not_mixed_up_with_items_in_bags() {
        const WARES: u32 = 0x38_0000;
        let game = with_inventory();
        let client = game.client();
        assert_eq!(client.wares(), Ok(vec![]));
        assert_eq!(client.trader_ware(ModelId(146)), Ok(None));

        // GWA2_Assembly.au3: $ITEM_STRUCT_TEMPLATE. Four items of one model: in a bag, on the ground, customised at the
        // merchant, and one that cannot be read
        let mut list = vec![0; 20];
        for (id, bag, agent) in [(1, 0x99, 0), (2, 0, 5), (3, 0, 0)] {
            let mut item = vec![0; 81];
            number(&mut item, 0, id);
            number(&mut item, 4, agent);
            number(&mut item, 12, bag);
            number(&mut item, 24, u32::from(id == 3));
            number(&mut item, 44, 146);
            game.add(ITEMS + 0x100 * id, &item);
            number(&mut list, 4 * id as usize, ITEMS + 0x100 * id);
        }
        number(&mut list, 16, 0x6666_0000);
        game.add(SLOTS, &list);
        game.set(INVENTORY + 0xB8, SLOTS);
        game.set(INVENTORY + 0xC0, 4);
        let ware = client.trader_ware(ModelId(146)).unwrap().unwrap();
        assert_eq!((ware.id, ware.is_customised), (ItemId(3), true));

        // GWA2.au3: GetMerchantItemsBase, GetMerchantItemsSize. The list of a merchant: 3, nothing, 4, and 1 of the player. It
        // has room for two more, with something old and with no number of an item
        let mut wares = vec![0; 24];
        for (place, id) in [(0, 3), (2, 4), (3, 1), (4, 2), (5, 0x7777_7777)] {
            number(&mut wares, 4 * place, id);
        }
        game.add(WARES, &wares);
        game.set(FakeGame::WORLD + 0x24, WARES);
        game.set(FakeGame::WORLD + 0x28, 6);
        // As in the game: the size behind it is 0
        game.set(FakeGame::WORLD + 0x2C, 0);
        let ids = |count| {
            let wares = client.read_wares(count).unwrap();
            wares.iter().map(|ware| ware.id.0).collect::<Vec<_>>()
        };
        assert_eq!(ids(Some(4)), [3]);
        // Nobody has said how many, but the old one has a lower number
        assert_eq!(ids(None), [3]);
        // This cannot be meant for the list
        assert_eq!(ids(Some(0)), [3]);
        assert_eq!(ids(Some(7)), [3]);

        game.set(FakeGame::INSTANCE_INFO + 4, 2);
        assert_eq!(client.wares(), Err(Error::NotLoaded));
        assert_eq!(client.trader_ware(ModelId(146)), Err(Error::NotLoaded));
    }

    /// As in a recorded run: the numbers of the merchant's wares fall behind the third one, because the game gives old numbers
    /// again. The merchant of the Eye of the North was said to have no identification kit.
    #[test]
    fn a_ware_is_found_behind_one_with_a_higher_number() {
        const WARES: u32 = 0x38_0000;
        let game = with_inventory();
        // Number, model, bag: the wares in their order, a kit of the player, and a kit of the shop before
        let all = [
            (5, 146, 0),
            (6, 2992, 0),
            (7, 2991, 0),
            (1, 5899, 0x99),
            (3, 5899, 0),
            (2, 5899, 0),
        ];
        let mut list = vec![0; 32];
        let mut wares = vec![0; 24];
        for (place, (id, model, bag)) in all.into_iter().enumerate() {
            let mut item = vec![0; 81];
            number(&mut item, 0, id);
            number(&mut item, 12, bag);
            number(&mut item, 44, model);
            game.add(ITEMS + 0x100 * id, &item);
            number(&mut list, 4 * id as usize, ITEMS + 0x100 * id);
            number(&mut wares, 4 * place, id);
        }
        game.add(SLOTS, &list);
        game.set(INVENTORY + 0xB8, SLOTS);
        game.set(INVENTORY + 0xC0, 7);
        game.add(WARES, &wares);
        let client = game.client();
        let kit = || {
            client
                .merchant_ware(ModelId(5899))
                .map(|kit| kit.map(|kit| kit.id))
        };
        // Nobody's window is open
        assert_eq!(kit(), Ok(None));
        game.set(FakeGame::WORLD + 0x24, WARES);
        game.set(FakeGame::WORLD + 0x28, 6);
        assert_eq!(kit(), Ok(Some(ItemId(3))));
        assert_eq!(client.merchant_ware(ModelId(2989)), Ok(None));
    }

    /// As in a recorded run: the player had two rare materials, which stood in the list where the first two wares belong.
    #[test]
    fn wares_of_a_trader_that_are_covered_by_items_of_the_player_are_found() {
        const WARES: u32 = 0x38_0000;
        let game = with_inventory();
        // Number, model, bag, whether it is sold in tens: the basic one is of a trader before
        let all = [
            (1, 921, 0, true),
            (2, 926, 0, false),
            (3, 941, 0, false),
            (4, 927, 0, false),
            (5, 6532, 0, false),
            (6, 6532, 0x99, false),
            (7, 931, 0x99, false),
        ];
        let mut list = vec![0; 32];
        for (id, model, bag, is_basic) in all {
            let mut item = vec![0; 81];
            number(&mut item, 0, id);
            number(&mut item, 12, bag);
            item[32] = 11;
            number(
                &mut item,
                40,
                if is_basic { Item::BASIC_MATERIAL } else { 0 },
            );
            number(&mut item, 44, model);
            game.add(ITEMS + 0x100 * id, &item);
            number(&mut list, 4 * id as usize, ITEMS + 0x100 * id);
        }
        game.add(SLOTS, &list);
        game.set(INVENTORY + 0xB8, SLOTS);
        game.set(INVENTORY + 0xC0, 7);
        let mut wares = vec![0; 16];
        for (place, id) in [6, 7, 4, 5].into_iter().enumerate() {
            number(&mut wares, 4 * place, id);
        }
        game.add(WARES, &wares);
        game.set(FakeGame::WORLD + 0x24, WARES);
        game.set(FakeGame::WORLD + 0x28, 4);
        let client = game.client();
        let models = |count| {
            let wares = client.read_wares(count).unwrap();
            wares.iter().map(|ware| ware.model.0).collect::<Vec<_>>()
        };
        assert_eq!(models(Some(4)), [926, 941, 927, 6532]);
        // Not of a trader
        assert_eq!(models(None), [927, 6532]);
    }

    // GWA2.au3: IsItemEquippedInWeaponSlot: a bit for each weapon set
    #[test]
    fn a_weapon_is_found_among_others_of_its_model_if_it_is_equipped() {
        const BOW: ModelId = ModelId(35829);
        let game = with_inventory();
        let mut list = vec![0; 16];
        // The last is a material: 512 pieces in the storage
        for (id, equipped, kind) in [(1, 0, 5), (2, 0b1000, 5), (3, 2, 11)] {
            let mut item = vec![0; 81];
            number(&mut item, 0, id);
            item[32] = kind;
            number(&mut item, 44, BOW.0);
            item[78] = equipped;
            game.add(ITEMS + 0x100 * id, &item);
            number(&mut list, 4 * id as usize, ITEMS + 0x100 * id);
        }
        game.add(SLOTS, &list);
        game.set(INVENTORY + 0xB8, SLOTS);
        game.set(INVENTORY + 0xC0, 3);
        let client = game.client();
        let bow = client.equipped_item(BOW).unwrap().unwrap();
        assert_eq!((bow.id, bow.equipped), (ItemId(2), 8));
        assert_eq!(client.equipped_item(ModelId(146)), Ok(None));
        assert_eq!(client.worn_items(), Ok(vec![bow]));
    }

    #[test]
    fn armor_is_worn_if_it_lies_with_the_weapon_in_use() {
        const BACKPACK: u32 = 0x1000;
        const BODY: u32 = 0x2000;
        const HERO: u32 = 0x3000;
        let game = with_inventory();
        game.set(BAGS + 4, BACKPACK);
        let mut list = vec![0; 28];
        // The weapon in use, one of another set, armor on the body, in the backpack, and of a hero
        let items = [
            (1, 1, BODY),
            (2, 2, BACKPACK),
            (3, 0, BODY),
            (4, 0, BACKPACK),
            (5, 0, HERO),
            (6, 0, 0),
        ];
        for (id, equipped, bag) in items {
            let mut item = vec![0; 81];
            number(&mut item, 0, id);
            number(&mut item, 12, bag);
            item[78] = equipped;
            game.add(ITEMS + 0x100 * id, &item);
            number(&mut list, 4 * id as usize, ITEMS + 0x100 * id);
        }
        game.add(SLOTS, &list);
        game.set(INVENTORY + 0xB8, SLOTS);
        game.set(INVENTORY + 0xC0, 6);
        let worn = game.client().worn_items().unwrap();
        let ids: Vec<_> = worn.iter().map(|item| item.id.0).collect();
        assert_eq!(ids, [1, 2, 3]);
    }

    #[test]
    fn a_hero_has_what_is_in_its_hands_and_what_lies_with_it() {
        const BACKPACK: u32 = 0x1000;
        const BODY: u32 = 0x2000;
        const HERO: u32 = 0x3000;
        const OTHER_HERO: u32 = 0x4000;
        const AGENT: u32 = 0x3A_0000;
        let game = with_inventory();
        game.set(BAGS + 4, BACKPACK);
        game.set_heroes(&[(AgentId(3), HeroId(4)), (AgentId(4), HeroId(11))]);
        // GWA2_Assembly.au3: $AGENT_STRUCT_TEMPLATE. The first hero holds item 5 and nothing in the other hand
        let mut hero = vec![0; 450];
        hero[446] = 5;
        game.add(AGENT, &hero);
        game.set(FakeGame::AGENTS + 4 * 3, AGENT);
        let mut list = vec![0; 36];
        // Of the player on the body and in a bag, of the hero in the hand, on the body and lying about, of another hero
        let items = [
            (1, 0, BODY),
            (2, 0, BACKPACK),
            (5, 0, HERO),
            (6, 0, HERO),
            (7, 3, 0),
            (8, 0, OTHER_HERO),
        ];
        for (id, agent, bag) in items {
            let mut item = vec![0; 81];
            number(&mut item, 0, id);
            number(&mut item, 4, agent);
            number(&mut item, 12, bag);
            game.add(ITEMS + 0x100 * id, &item);
            number(&mut list, 4 * id as usize, ITEMS + 0x100 * id);
        }
        game.add(SLOTS, &list);
        game.set(INVENTORY + 0xB8, SLOTS);
        game.set(INVENTORY + 0xC0, 8);
        let hero = game.client().hero_items(HeroIndex::new(1).unwrap());
        let hero = hero.unwrap();
        assert_eq!((hero.weapon, hero.offhand), (Some(ItemId(5)), None));
        let ids: Vec<_> = hero.items.iter().map(|item| item.id.0).collect();
        assert_eq!(ids, [5, 6, 7]);
    }

    #[test]
    fn gold_of_the_character_and_in_the_chest() {
        let game = with_inventory();
        game.set(BAGS + 0x90, 1_500);
        game.set(BAGS + 0x94, 250_000);
        let gold = Gold {
            carried: 1_500,
            stored: 250_000,
        };
        assert_eq!(game.client().gold(), Ok(gold));
    }

    #[test]
    fn effects_are_those_of_the_right_agent() {
        const LIST: u32 = 0x35_0000;
        let game = FakeGame::new();
        let client = game.client();
        game.set_heroes(&[(AgentId(3), HeroId(4)), (AgentId(4), HeroId(11))]);
        assert_eq!(client.effects(Member::Player), Ok(vec![]));

        let mut list = vec![0; 2 * 0x24 + 2 * 24];
        for (index, agent, first, count) in [(0, 3, 24, 1), (1, 2, 0, 1)] {
            number(&mut list, index * 0x24, agent);
            number(&mut list, index * 0x24 + 0x14, LIST + 0x48 + first);
            number(&mut list, index * 0x24 + 0x1C, count);
        }
        for (index, skill, seconds, began) in [(0, 2520, 1800f32, 5_000), (1, 1934, 60f32, 7_000)] {
            let start = 0x48 + 24 * index;
            number(&mut list, start, skill);
            put(&mut list, start + 16, seconds.to_le_bytes());
            number(&mut list, start + 20, began);
        }
        game.add(LIST, &list);
        game.set(FakeGame::WORLD + 0x508, LIST);
        game.set(FakeGame::WORLD + 0x510, 2);

        let effect = |skill, seconds, began| ActiveEffect {
            skill: SkillId(skill),
            duration: Some(Duration::from_secs(seconds)),
            began: Duration::from_secs(began),
        };
        let hero = |index| Member::Hero(HeroIndex::new(index).unwrap());
        assert_eq!(
            client.effects(Member::Player),
            Ok(vec![effect(2520, 1800, 5)])
        );
        assert_eq!(client.effects(hero(1)), Ok(vec![effect(1934, 60, 7)]));
        // In the party, but without effects
        assert_eq!(client.effects(hero(2)), Ok(vec![]));
        // Not there is something else than none
        game.set(FakeGame::GAME_CONTEXT + 0x2C, 0);
        assert!(client.effects(Member::Player).unwrap_err().is_passing());
    }

    // GWA2.au3: GetBuffByIndex
    #[test]
    fn maintained_enchantments_are_those_of_who_keeps_them_up() {
        const LIST: u32 = 0x35_0000;
        let game = FakeGame::new();
        let client = game.client();
        game.set_heroes(&[(AgentId(3), HeroId(4)), (AgentId(4), HeroId(11))]);
        assert_eq!(client.maintained(Member::Player), Ok(vec![]));

        let mut list = vec![0; 2 * 0x24 + 3 * 16];
        // The hero maintains one, the player two. The effects on the player are another list
        for (index, agent, first, count) in [(0, 3, 0, 1), (1, 2, 16, 2)] {
            number(&mut list, index * 0x24, agent);
            number(&mut list, index * 0x24 + 0x4, LIST + 0x48 + first);
            number(&mut list, index * 0x24 + 0xC, count);
            number(&mut list, index * 0x24 + 0x1C, 7);
        }
        for (index, skill, id, target) in [(0, 241, 11, 2), (1, 242, 12, 2), (2, 242, 13, 4)] {
            let start = 0x48 + 16 * index;
            for (offset, value) in [(0, skill), (4, 0xEE), (8, id), (12, target)] {
                number(&mut list, start + offset, value);
            }
        }
        game.add(LIST, &list);
        game.set(FakeGame::WORLD + 0x508, LIST);
        game.set(FakeGame::WORLD + 0x510, 2);

        let one = |skill, id, target| Maintained {
            id: BuffId(id),
            skill: SkillId(skill),
            target: AgentId(target),
        };
        let hero = |index| Member::Hero(HeroIndex::new(index).unwrap());
        let own = vec![one(242, 12, 2), one(242, 13, 4)];
        assert_eq!(client.maintained(Member::Player), Ok(own));
        assert_eq!(client.maintained(hero(1)), Ok(vec![one(241, 11, 2)]));
        assert_eq!(client.maintained(hero(2)), Ok(vec![]));

        // Too many to be a number of enchantments
        game.set(LIST + 0x24 + 0xC, 0x1000_0000);
        assert!(client.maintained(Member::Player).unwrap_err().is_passing());
    }

    #[test]
    fn morale_is_looked_up_by_the_last_bits_of_the_agent() {
        const LIST: u32 = 0x36_0000;
        let game = FakeGame::new();
        // Agent 9 and a mask of 7: place 1
        game.set_heroes(&[(AgentId(9), HeroId(4))]);
        let mut list = vec![0; 0x100];
        // The player is agent 2
        for (place, percent) in [(2, 85), (1, 110)] {
            let entry = 0x80 + 0x20 * place;
            number(&mut list, 0xC * place + 8, LIST + entry as u32);
            number(&mut list, entry + 0x18, percent);
        }
        game.add(LIST, &list);
        game.set(FakeGame::WORLD + 0x62C, LIST);
        game.set(FakeGame::WORLD + 0x638, 7);
        let client = game.client();
        assert_eq!(client.morale(Member::Player), Ok(-15));
        let hero = Member::Hero(HeroIndex::new(1).unwrap());
        assert_eq!(client.morale(hero), Ok(10));

        // Nothing is there yet, or something else
        game.set(LIST + 0xC * 2 + 8, 0);
        assert!(client.morale(Member::Player).unwrap_err().is_passing());
    }

    #[test]
    fn the_time_on_a_map_is_in_milliseconds() {
        let game = FakeGame::new();
        game.add(0x37_0000, &[0; 0x200]);
        game.set(FakeGame::GAME_CONTEXT + 0x8, 0x37_0000);
        game.set(0x37_0000 + 0x1AC, 61_500);
        let time = Ok(Duration::from_millis(61_500));
        assert_eq!(game.client().instance_time(), time);
    }
}
