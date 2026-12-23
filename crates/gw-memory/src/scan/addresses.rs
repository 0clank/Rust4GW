//! The addresses by name, and how each is made from the found places.

use super::steps;
use crate::{Memory, MemoryError};

/// An address that may not have been found, for example after a game update.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address(Result<u32, MemoryError>);

impl Address {
    /// The address, or an error that names what was not found. Never 0.
    pub fn get(&self) -> Result<u32, MemoryError> {
        self.0.clone()
    }
}

impl From<Result<u32, MemoryError>> for Address {
    fn from(result: Result<u32, MemoryError>) -> Self {
        Self(result)
    }
}

/// Something that was not found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missing {
    /// Name of the pattern in `RegisterScanPatterns`. If the pattern was found and a later step failed: name of the address
    /// in `MapScanResultsToLabels`.
    pub name: &'static str,
    /// Whether the game cannot be read without it.
    pub needed_for_reading: bool,
    pub reason: MemoryError,
}

/// What is needed to read the state of the game. Each is the address where the value lies, not the value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadingAddresses {
    /// Begin of nearly all pointer chains, for example `[0, 0x18, 0x2C, ..]`.
    pub base_pointer: u32,
    /// The ping in milliseconds.
    pub ping: u32,
    /// Pointer to the array of pointers to agents.
    pub agent_base: u32,
    /// Length of that array.
    pub max_agents: u32,
    /// Agent ID of the player.
    pub my_id: u32,
    /// Agent ID of the current target.
    pub current_target: u32,
    /// Structure of the instance. The kind of the map is at `+4`.
    pub instance_info: u32,
    /// The region of the server.
    pub region: u32,
    /// Table of all maps, 0x7C bytes for each map ID.
    pub area_info: u32,
    /// Table of all skills, 0xA4 bytes for each skill ID.
    pub skill_base: u32,
    /// Is added to the tick count of Windows to get the time that skills are measured in.
    pub skill_timer: u32,
    /// Table of all attributes, 0x14 bytes for each attribute ID.
    pub attribute_info: u32,
}

/// What is needed for commands and for later phases. Each may be missing without harm to the others.
///
/// Without another note a field is the address of a function in the game.
#[derive(Clone, Debug)]
pub struct CommandAddresses {
    pub packet_send: Address,
    /// Data: the connection that `packet_send` takes.
    pub packet_location: Address,
    pub action: Address,
    /// Data: pointer to what `action` is called on.
    pub action_base: Address,
    /// Place in the code that holds the address of the table of maps. The original does not read it here, the injected code does.
    pub environment: Address,

    /// Data.
    pub status_code: Address,
    /// Data.
    pub pre_game: Address,
    /// Data.
    pub frame_array: Address,
    /// Data.
    pub scene_context: Address,
    /// Data, inside of `scene_context`.
    pub time_on_map: Address,

    pub use_skill: Address,
    pub use_hero_skill: Address,
    pub increase_attribute: Address,
    pub decrease_attribute: Address,

    /// Data.
    pub friend_list: Address,
    pub player_status: Address,
    pub add_friend: Address,
    pub remove_friend: Address,

    pub transaction: Address,
    /// Data.
    pub buy_item_base: Address,
    pub request_quote: Address,
    pub salvage: Address,
    /// Data.
    pub salvage_global: Address,
    pub trade_cancel: Address,
    pub trade_accept: Address,
    pub trade_offer_item: Address,
    pub trade_submit_offer: Address,

    pub change_target: Address,
    pub move_to: Address,
    /// Data.
    pub world_const: Address,
    /// Data.
    pub click_coords_x: Address,
    /// Data.
    pub click_coords_y: Address,

    pub ui_message: Address,
    pub dialog: Address,
    pub open_chest: Address,
    pub enter_mission: Address,
    pub set_difficulty: Address,
    pub active_quest: Address,

    pub add_npc: Address,
    pub add_hero: Address,
    pub kick_npc: Address,
    pub kick_hero: Address,
    pub leave_group: Address,
    pub add_player: Address,
    pub kick_player: Address,
    pub kick_invited_player: Address,
    pub reject_invitation: Address,
    pub accept_invitation: Address,

    pub flag_hero: Address,
    pub flag_all: Address,
    pub set_hero_behavior: Address,
    pub drop_hero_bundle: Address,
    pub lock_hero_target: Address,
    pub toggle_hero_skill_state: Address,
    pub cancel_hero_skill: Address,

    pub validate_async_decode_str: Address,

    /// Place in the main loop for a hook, and where the game goes on after it. The same for the pairs below.
    pub main_start: Address,
    pub main_return: Address,
    pub rendering_mod: Address,
    pub rendering_mod_return: Address,
    pub load_finished_start: Address,
    pub load_finished_return: Address,
    pub trader_start: Address,
    pub trader_return: Address,
    pub trade_partner_start: Address,
    pub trade_partner_return: Address,
    pub chat_log_start: Address,
    pub chat_log_return: Address,

    /// The variable that leads to the functions for the messages of the server.
    pub server: Address,
    /// Tells how high the ground is at a point.
    pub height: Address,
}

/// Turns found places into addresses and notes what is missing.
pub(super) struct Resolver<'a> {
    memory: &'a dyn Memory,
    /// Result of each pattern, with its offset.
    places: Vec<(&'static str, Result<u32, MemoryError>)>,
    needed_for_reading: bool,
    missing: Vec<Missing>,
}

impl<'a> Resolver<'a> {
    pub fn new(
        memory: &'a dyn Memory,
        places: Vec<(&'static str, Result<u32, MemoryError>)>,
    ) -> Self {
        Self {
            memory,
            places,
            needed_for_reading: false,
            missing: Vec::new(),
        }
    }

    pub fn into_missing(self) -> Vec<Missing> {
        self.missing
    }

    fn note(&mut self, name: &'static str, reason: &MemoryError) {
        if self.missing.iter().all(|missing| missing.name != name) {
            self.missing.push(Missing {
                name,
                needed_for_reading: self.needed_for_reading,
                reason: reason.clone(),
            });
        }
    }

    /// Applies a step to the result of a pattern.
    fn step(
        &mut self,
        name: &'static str,
        pattern: &'static str,
        step: impl FnOnce(&dyn Memory, u32) -> Result<u32, MemoryError>,
    ) -> Address {
        let place = self
            .places
            .iter()
            .find(|(known, _)| *known == pattern)
            .map_or_else(
                || Err(MemoryError::PatternNotFound(pattern.to_owned())),
                |(_, place)| place.clone(),
            );
        let place = match place {
            Ok(place) => place,
            Err(error) => {
                self.note(pattern, &error);
                return Address(Err(error));
            }
        };
        let result = match step(self.memory, place) {
            Err(MemoryError::ProcessClosed) => Err(MemoryError::ProcessClosed),
            Err(error) => Err(MemoryError::Other(format!("{name} not found: {error}"))),
            Ok(address) => Ok(address),
        };
        if let Err(error) = &result {
            self.note(name, error);
        }
        Address(result)
    }

    /// The place itself, moved by `offset`.
    fn place(&mut self, name: &'static str, pattern: &'static str, offset: i32) -> Address {
        self.step(name, pattern, |_, place| {
            Ok(place.wrapping_add_signed(offset))
        })
    }

    /// The pointer that is part of the code there.
    fn pointer(&mut self, name: &'static str, pattern: &'static str, offset: i32) -> Address {
        self.step(name, pattern, |memory, place| {
            steps::pointer(memory, place.wrapping_add_signed(offset))
        })
    }

    /// The function that is called there.
    fn call(&mut self, name: &'static str, pattern: &'static str, offset: i32) -> Address {
        self.step(name, pattern, |memory, place| {
            steps::call_target(memory, place.wrapping_add_signed(offset))
        })
    }

    /// All or nothing. The error names everything that is missing.
    // GWA2_Assembly.au3: MapScanResultsToLabels
    pub fn reading(&mut self) -> Result<ReadingAddresses, MemoryError> {
        self.needed_for_reading = true;
        let base_pointer = self.pointer("BasePointer", "BasePointer", 0);
        let ping = self.pointer("Ping", "Ping", 0);
        let agent_base = self.pointer("AgentBase", "AgentBase", 0);
        let my_id = self.pointer("MyID", "MyID", 0);
        let current_target = self.pointer("CurrentTarget", "CurrentTarget", 0);
        let instance_info = self.pointer("InstanceInfo", "InstanceInfo", 0);
        let region = self.pointer("Region", "Region", 0);
        let area_info = self.pointer("AreaInfo", "AreaInfo", 0);
        let skill_base = self.pointer("SkillBase", "SkillBase", 0);
        let skill_timer = self.pointer("SkillTimer", "SkillTimer", 0);
        let attribute_info = self.pointer("AttributeInfo", "AttributeInfo", 0);
        self.needed_for_reading = false;

        let all = || {
            let agent_base = agent_base.get()?;
            Ok(ReadingAddresses {
                base_pointer: base_pointer.get()?,
                ping: ping.get()?,
                agent_base,
                max_agents: agent_base.wrapping_add(8),
                my_id: my_id.get()?,
                current_target: current_target.get()?,
                instance_info: instance_info.get()?,
                region: region.get()?,
                area_info: area_info.get()?,
                skill_base: skill_base.get()?,
                skill_timer: skill_timer.get()?,
                attribute_info: attribute_info.get()?,
            })
        };
        all().map_err(|_: MemoryError| {
            let names: Vec<_> = self
                .missing
                .iter()
                .filter(|missing| missing.needed_for_reading)
                .map(|missing| missing.name)
                .collect();
            MemoryError::PatternNotFound(names.join(", "))
        })
    }

    // GWA2_Assembly.au3: MapScanResultsToLabels, GWA2_Assembly_Chatlog.au3: ExtendScannerWithChatLog
    pub fn commands(&mut self) -> CommandAddresses {
        CommandAddresses {
            packet_send: self.place("PacketSend", "PacketSend", 0),
            packet_location: self.pointer("PacketLocation", "PacketLocation", 0),
            action: self.place("Action", "Action", 0),
            action_base: self.pointer("ActionBase", "ActionBase", 0),
            environment: self.place("Environment", "Environment", 0),

            status_code: self.pointer("StatusCode", "StatusCode", 0),
            pre_game: self.pointer("PreGame", "PreGame", 0x35),
            frame_array: self.pointer("FrameArray", "FrameArray", -0x13),
            scene_context: self.pointer("SceneContext", "SceneContext", 0x1B),
            time_on_map: self.step("TimeOnMap", "SceneContext", |memory, place| {
                let context = steps::pointer(memory, place.wrapping_add(0x1B))?;
                Ok(context.wrapping_add(0xC))
            }),

            use_skill: self.place("UseSkill", "UseSkill", 0),
            use_hero_skill: self.place("UseHeroSkill", "UseHeroSkill", 0),
            increase_attribute: self.place("IncreaseAttribute", "IncreaseAttribute", 0),
            decrease_attribute: self.place("DecreaseAttribute", "DecreaseAttribute", 0),

            friend_list: self.step("FriendList", "FriendList", |memory, place| {
                let load = steps::find_after(memory, place, 0xFF, &[0x57, 0xB9])?;
                steps::pointer(memory, load.wrapping_add(2))
            }),
            player_status: self.place("PlayerStatus", "PlayerStatus", 0),
            add_friend: self.place("AddFriend", "AddFriend", 0),
            remove_friend: self.step("RemoveFriend", "RemoveFriend", |memory, place| {
                let push = steps::find_after(memory, place, 0x32, &[0x50, 0xE8])?;
                steps::branch_target(memory, push.wrapping_add(1))
            }),

            transaction: self.place("Transaction", "Transaction", 0),
            buy_item_base: self.pointer("BuyItemBase", "BuyItemBase", 0),
            request_quote: self.place("RequestQuote", "RequestQuote", 0),
            salvage: self.place("Salvage", "Salvage", 0),
            salvage_global: self.pointer("SalvageGlobal", "SalvageGlobal", -0x4),
            trade_cancel: self.place("TradeCancel", "TradeCancel", 0),
            trade_accept: self.place("TradeAccept", "TradeCancel", 0x60),
            trade_offer_item: self.place("TradeOfferItem", "TradeCancel", 0x90),
            trade_submit_offer: self.place("TradeSubmitOffer", "TradeCancel", 0x190),

            change_target: self.place("ChangeTarget", "ChangeTarget", 1),
            move_to: self.place("Move", "Move", 0),
            world_const: self.pointer("WorldConst", "WorldConst", 0),
            click_coords_x: self.pointer("ClickCoordsX", "ClickCoords", 0),
            click_coords_y: self.pointer("ClickCoordsY", "ClickCoords", 9),

            ui_message: self.place("UIMessage", "UIMessage", 0),
            dialog: self.call("Dialog", "Dialog", 0),
            open_chest: self.call("OpenChest", "OpenChest", 0),
            enter_mission: self.call("EnterMission", "EnterMission", 0),
            set_difficulty: self.call("SetDifficulty", "SetDifficulty", 0),
            active_quest: self.call("ActiveQuest", "ActiveQuest", 0xF),

            add_npc: self.call("AddNPC", "PartySearchButtonCallback", 0xB0),
            add_hero: self.call("AddHero", "PartySearchButtonCallback", 0x100),
            kick_npc: self.call("KickNPC", "PartySearchButtonCallback", 0x229),
            kick_hero: self.call("KickHero", "PartySearchButtonCallback", 0x23A),
            leave_group: self.call("LeaveGroup", "PartyWindowButtonCallback", 0x58),
            add_player: self.call("AddPlayer", "PlayerAdd", 0x13),
            kick_player: self.call("KickPlayer", "PlayerKick", 0x63),
            kick_invited_player: self.call("KickInvitedPlayer", "PlayerKick", 0x90),
            reject_invitation: self.call("RejectInvitation", "PartyInvitations", 0x34),
            accept_invitation: self.call("AcceptInvitation", "PartyInvitations", 0x4D),

            flag_hero: self.call("FlagHero", "CompassFlag", 0x4B),
            flag_all: self.call("FlagAll", "CompassFlag", 0x83),
            set_hero_behavior: self.call("SetHeroBehavior", "AiMode", 0x83),
            drop_hero_bundle: self.call("DropHeroBundle", "HeroCommand", 0xF6),
            lock_hero_target: self.call("LockHeroTarget", "HeroCommand", 0x13E),
            toggle_hero_skill_state: self.call("ToggleHeroSkillState", "HeroSkills", -0xB1),
            cancel_hero_skill: self.call("CancelHeroSkill", "HeroSkills", 0x1B),

            validate_async_decode_str: self.step(
                "ValidateAsyncDecodeStr",
                "ValidateAsyncDecodeStr",
                steps::function_start,
            ),

            main_start: self.place("MainStart", "Engine", 0),
            main_return: self.place("MainReturn", "Engine", 0x5),
            rendering_mod: self.place("RenderingMod", "Render", 0),
            rendering_mod_return: self.place("RenderingModReturn", "Render", 0xA),
            load_finished_start: self.place("LoadFinishedStart", "LoadFinished", 0),
            load_finished_return: self.place("LoadFinishedReturn", "LoadFinished", 0x5),
            trader_start: self.place("TraderStart", "Trader", 0),
            trader_return: self.place("TraderReturn", "Trader", 0x5),
            trade_partner_start: self.place("TradePartnerStart", "TradePartner", 0),
            trade_partner_return: self.place("TradePartnerReturn", "TradePartner", 0x5),
            chat_log_start: self.place("ChatLogStart", "ChatLog", 0),
            chat_log_return: self.place("ChatLogReturn", "ChatLog", 0x5),

            server: self.pointer("ServerMessages", "ServerMessages", 0),
            height: self.call("Height", "Height", 0),
        }
    }
}
