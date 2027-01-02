//! A game client that bots can play: the `Game` trait on the real game.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use gw_core::{
    ActiveEffect, Agent, AgentId, AreaInfo, AttributeId, Bag, BagIndex, Build, Command, Completion,
    DialogAnswers, DialogWindow, Error, ExactDistrict, Explored, Factions, FightMessage, FightNews,
    Game, Gold, HeroId, HeroIndex, HeroItems, Item, ItemId, Maintained, MapEdges, MapId, MapSet,
    MapState, Member, ModelId, Named, Party, Position, Quest, QuestId, Quote, Result, ShopEvent,
    ShopKind, ShopNews, Skill, SkillBook, SkillId, Skillbar, TitleId, Told, Vanquish, Walkable,
    WalkableMark,
};
use gw_memory::inject::{
    AskedName, ClickedAnswers, CodeMemory, DialogHook, DialogMessages, DialogText, EncodedName,
    Entry, FightHook, FightPacket, HeightAsker, Hook, HookAddresses, InjectError, ShopMessage,
    WhisperHook,
};
use gw_memory::scan::ReadingAddresses;
use gw_memory::{Memory, MemoryError};

use crate::quests::without_tags;

/// Somebody uses a skill on somebody, and an attack that did nothing.
// Py4GW_Reforged_Native, include/GW/common/stoc.h: effect_on_target. The other one was seen in a recorded run
const TARGET_FIRST: [u32; 2] = [20, FightMessage::ATTACK_FAILED];

/// One game client. What it reads is in the files `agents`, `map`, `party` and `skills`.
///
/// The first command puts code into the game. Until then nothing in it changes. Several can send
/// commands to the same game.
pub struct GameClient<M> {
    pub(crate) memory: M,
    pub(crate) addresses: ReadingAddresses,
    /// `GetTickCount` of Windows: milliseconds since the computer was started, from 0 again after 2^32.
    pub(crate) tick_count: fn() -> u32,
    started: Instant,
    module_base: u32,
    for_commands: HookAddresses,
    hook: RefCell<HookState>,
    /// `None` until somebody asks for the dialogs.
    dialogs: RefCell<Option<Result<DialogHook>>>,
    /// `None` until somebody asks for the first height.
    heights: RefCell<Option<std::result::Result<HeightAsker, InjectError>>>,
    /// What the game was asked for, and what it has said.
    names: RefCell<BTreeMap<EncodedName, NameState>>,
}

enum NameState {
    Asked(AskedName),
    Known(String),
}

/// The way for commands into the game.
enum HookState {
    /// No command was sent yet.
    Unused,
    Ready(Box<Hook>),
    /// Not tried again: each try could leave memory in the game, and what is wrong does not pass by itself.
    Failed(Error),
}

/// What stands where the hook belongs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainLoop {
    /// The code of the game, as it is expected before the first command.
    Unchanged,
    /// This program has been here before and can go on.
    HasOurCode,
}

impl<M: Memory> GameClient<M> {
    /// `tick_count` has to be `GetTickCount` of Windows for the real game, which measures the recharge of skills with it.
    ///
    /// `module_base` is where the program of the game was loaded.
    pub fn new(
        memory: M,
        module_base: u32,
        addresses: ReadingAddresses,
        for_commands: HookAddresses,
        tick_count: fn() -> u32,
    ) -> Self {
        Self {
            memory,
            addresses,
            tick_count,
            started: Instant::now(),
            module_base,
            for_commands,
            hook: RefCell::new(HookState::Unused),
            dialogs: RefCell::new(None),
            heights: RefCell::new(None),
            names: RefCell::default(),
        }
    }

    /// Whether the main loop of the game is as expected. Only reads. Any other code there is an error, and so would be the
    /// first command.
    pub fn main_loop(&self) -> Result<MainLoop> {
        match Hook::find(&self.memory, &self.for_commands)? {
            None => Ok(MainLoop::Unchanged),
            Some(_) => Ok(MainLoop::HasOurCode),
        }
    }

    /// What commands need and was not found. Each error names it.
    pub fn missing_for_commands(&self) -> Vec<Error> {
        let missing = self.for_commands.missing();
        missing.into_iter().map(Error::from).collect()
    }

    /// How many commands the game has not taken yet. 0 before the first one.
    pub fn waiting_commands(&self) -> Result<usize> {
        match &*self.hook.borrow() {
            HookState::Ready(hook) => Ok(hook.waiting(&self.memory)?),
            HookState::Unused | HookState::Failed(_) => Ok(0),
        }
    }

    /// The player for a command. There has to be an agent, not only its ID.
    // GWA2.au3: Move, with GetAgentExists of GetMyID
    fn acting_player(&self) -> Result<AgentId> {
        let player = self.read_player_id()?;
        let agent = self.agent_pointer(player);
        match agent.map_err(unreadable("the player"))? {
            Some(_) => Ok(player),
            None => Err(Error::NotLoaded),
        }
    }

    /// A hero for a command, whether or not it is on the map.
    // GWA2.au3: CommandHero, with GetHeroID
    fn commanded_hero(&self, hero: HeroIndex) -> Result<AgentId> {
        self.check_loaded()?;
        self.read_hero_agent(hero)
    }

    pub(crate) fn dialog_messages(&self) -> Result<Option<DialogMessages>> {
        match &*self.dialogs.borrow() {
            Some(Ok(hook)) => {
                let messages = hook.read(&self.memory);
                messages.map(Some).map_err(unreadable("the dialog"))
            }
            Some(Err(_)) | None => Ok(None),
        }
    }

    pub(crate) fn clicked_answers(&self) -> Result<Option<ClickedAnswers>> {
        match &*self.dialogs.borrow() {
            Some(Ok(hook)) => {
                let answers = hook.answers(&self.memory);
                answers.map(Some).map_err(unreadable("the answers"))
            }
            Some(Err(_)) | None => Ok(None),
        }
    }

    /// `None` until somebody watches the dialogs, because the same hook asks for names.
    fn read_name(&self, of: Named) -> Result<Option<String>> {
        let dialogs = self.dialogs.borrow();
        let Some(Ok(hook)) = &*dialogs else {
            return Ok(None);
        };
        self.check_loaded()?;
        let read = || -> MemoryResult<_> {
            let address = match of {
                Named::Agent(agent) => self.name_of_agent(agent)?,
                Named::Item(item) => self.name_of_item(item)?,
            };
            let Some(address) = address else {
                return Ok(None);
            };
            let Some(name) = EncodedName::read(&self.memory, address)? else {
                return Ok(None);
            };
            let mut names = self.names.borrow_mut();
            match names.get(&name) {
                Some(NameState::Known(text)) => return Ok(Some(text.clone())),
                Some(NameState::Asked(asked)) => {
                    match hook.answer(&self.memory, &name, *asked)? {
                        DialogText::Pending => return Ok(None),
                        DialogText::Known(text) => {
                            let text = without_tags(&text);
                            names.insert(name, NameState::Known(text.clone()));
                            return Ok(Some(text));
                        }
                        // Another name has its place, so it has to be asked for again
                        DialogText::Unknown => {}
                    }
                }
                None => {}
            }
            if let Some(asked) = hook.ask(&self.memory, &name)? {
                names.insert(name, NameState::Asked(asked));
            }
            Ok(None)
        };
        read().map_err(unreadable("a name"))
    }

    /// Reads the value at the end of a chain that begins at the base pointer.
    // Utils.au3: MemoryReadPtr with $base_address_ptr
    pub(crate) fn read_chain(&self, offsets: &[u32]) -> MemoryResult<u32> {
        let address = self.memory.follow(self.addresses.base_pointer, offsets)?;
        self.memory.read_u32(address)
    }
}

/// A read that has no name for the bots yet.
/// Kinds of a shop that stand for what the player can sell there.
// Py4GW_Reforged_Native: include/GW/common/constants TransactionType::MerchantSell and TraderSell
const OF_THE_PLAYER: [u32; 2] = [0xB, 0xD];

pub(crate) type MemoryResult<T> = std::result::Result<T, MemoryError>;

/// Says what could not be read. Other errors stay as they are.
pub(crate) fn unreadable(what: impl std::fmt::Display) -> impl Fn(MemoryError) -> Error {
    move |error| match Error::from(error.clone()) {
        Error::Unreadable(_) => Error::Unreadable(format!("{what}: {error}")),
        other => other,
    }
}

impl<M: CodeMemory> GameClient<M> {
    /// Puts the hook for the dialogs into the game. If it does not work, it is not tried again.
    fn watch_dialogs(&self) -> Result<()> {
        let mut dialogs = self.dialogs.borrow_mut();
        let hook = dialogs.get_or_insert_with(|| {
            DialogHook::install(&self.memory, &self.for_commands.dialogs).map_err(Error::from)
        });
        hook.as_ref().map(|_| ()).map_err(Error::clone)
    }

    /// How many wares the shop has that was opened last. `None` if the game has not said it, or more than once.
    fn ware_count(&self) -> Option<u32> {
        let dialogs = self.dialogs.borrow();
        let Some(Ok(hook)) = &*dialogs else {
            return None;
        };
        let told = hook.shops(&self.memory, 0).ok()?.last;
        let opened = |told: &[ShopMessage]| {
            let is_opened = |it: &ShopMessage| matches!(it, ShopMessage::Opened { .. });
            told.iter().rposition(is_opened)
        };
        let count = |told: &[ShopMessage]| {
            let mut counts = told.iter().filter_map(|it| match it {
                ShopMessage::Wares { count, kind } => {
                    (!OF_THE_PLAYER.contains(kind)).then_some(*count)
                }
                _ => None,
            });
            counts.next().filter(|_| counts.next().is_none())
        };
        let last = opened(&told)?;
        // It is not known which of both comes first
        let before = opened(&told[..last]).map_or(0, |place| place + 1);
        count(&told[last..]).or_else(|| count(&told[before..last]))
    }

    // What the values are: Py4GW_Reforged_Native, include/GW/common/stoc.h GenericValue, GenericValueTarget, GenericFloat,
    // GenericModifier
    fn read_fight_news(&self, after: Option<u32>) -> Result<Option<FightNews>> {
        let Some(hook) = FightHook::find(&self.memory, &self.for_commands.server)? else {
            return Ok(None);
        };
        let found = hook.read(&self.memory, after)?;
        let message = |packet: &FightPacket| {
            let [id, one, two, three, ..] = packet.values;
            let at = |x, y| Position::new(f32::from_bits(x), f32::from_bits(y));
            let mut id = id;
            let what = match packet.header {
                FightPacket::HIT => Told::Hit {
                    target: AgentId(one),
                    by: AgentId(two),
                    part: f32::from_bits(three),
                },
                FightPacket::VALUE => Told::Did {
                    agent: AgentId(one),
                    value: two,
                },
                // src/listeners/agent_events_listener.cpp: only in these the target comes first
                FightPacket::VALUE_WITH_TARGET if TARGET_FIRST.contains(&id) => Told::DidTo {
                    agent: AgentId(two),
                    target: AgentId(one),
                    value: three,
                },
                FightPacket::VALUE_WITH_TARGET => Told::DidTo {
                    agent: AgentId(one),
                    target: AgentId(two),
                    value: three,
                },
                FightPacket::NUMBER => Told::Number {
                    agent: AgentId(one),
                    value: f32::from_bits(two),
                },
                // include/GW/common/stoc.h: AgentProjectileLaunched, PlayEffect
                FightPacket::PROJECTILE => {
                    let [agent, x, y, kind @ .., is_attack] = packet.values;
                    id = 0;
                    Told::Projectile {
                        agent: AgentId(agent),
                        to: at(x, y),
                        kind,
                        is_attack: is_attack != 0,
                    }
                }
                FightPacket::EFFECT_AT => {
                    let [x, y, plane, agent, effect, more @ .., _] = packet.values;
                    id = 0;
                    Told::EffectAt {
                        agent: AgentId(agent),
                        at: at(x, y),
                        plane,
                        effect,
                        more,
                    }
                }
                _ => return None,
            };
            let ago = Duration::from_millis(packet.ago.into());
            Some(FightMessage { ago, id, what })
        };
        Ok(Some(FightNews {
            count: found.count,
            missed: found.missed,
            all: found.packets.iter().filter_map(message).collect(),
        }))
    }

    /// Puts the code into the game on the first call.
    fn with_hook(
        &self,
        send: impl FnOnce(&mut Hook) -> std::result::Result<(), InjectError>,
    ) -> Result<()> {
        let mut state = self.hook.borrow_mut();
        if let HookState::Unused = *state {
            let hook = Hook::install(&self.memory, self.module_base, &self.for_commands);
            *state = match hook {
                Ok(hook) => HookState::Ready(Box::new(hook)),
                Err(error) => HookState::Failed(match Error::from(error) {
                    Error::GameClosed => Error::GameClosed,
                    // Whatever it was, it must not look as if it could pass
                    error => Error::Failed(format!(
                        "the game could not be made ready for commands: {error}"
                    )),
                }),
            };
        }
        match &mut *state {
            HookState::Ready(hook) => Ok(send(hook)?),
            HookState::Failed(error) => Err(error.clone()),
            // Was just replaced
            HookState::Unused => Err(Error::Failed("no way for commands".to_owned())),
        }
    }
}

impl<M: CodeMemory> Game for GameClient<M> {
    fn now(&self) -> Duration {
        self.started.elapsed()
    }

    fn sleep(&self, time: Duration) {
        std::thread::sleep(time);
    }

    // GWA2.au3: GetPing
    fn ping(&self) -> Result<Duration> {
        let ping = self.memory.read_u32(self.addresses.ping);
        let ping = ping.map_err(unreadable("the ping"))?;
        Ok(Duration::from_millis(u64::from(ping.max(10))))
    }

    fn map(&self) -> Result<MapState> {
        self.read_map()
    }

    fn player_id(&self) -> Result<AgentId> {
        self.read_player_id()
    }

    fn agent(&self, id: AgentId) -> Result<Option<Agent>> {
        self.read_agent(id)
    }

    fn agents(&self) -> Result<Vec<Agent>> {
        self.read_agents()
    }

    fn target(&self) -> Result<Option<AgentId>> {
        self.read_target()
    }

    fn party(&self) -> Result<Party> {
        self.read_party()
    }

    fn henchmen(&self) -> Result<Vec<AgentId>> {
        self.read_henchmen()
    }

    fn skill_book(&self) -> Result<SkillBook> {
        self.read_skill_book()
    }

    fn taught_skills(&self) -> Result<Vec<SkillId>> {
        self.read_taught_skills()
    }

    fn own_heroes(&self) -> Result<Vec<HeroId>> {
        self.read_own_heroes()
    }

    fn party_id(&self) -> Result<u32> {
        self.read_party_id()
    }

    fn district(&self) -> Result<ExactDistrict> {
        self.read_district()
    }

    fn skillbar(&self, of: Member) -> Result<Skillbar> {
        self.read_skillbar(of)
    }

    fn skill(&self, id: SkillId) -> Result<Skill> {
        self.read_skill(id)
    }

    fn vanquish(&self) -> Result<Vanquish> {
        self.read_vanquish()
    }

    fn factions(&self) -> Result<Factions> {
        self.read_factions()
    }

    fn experience(&self) -> Result<u32> {
        self.read_experience()
    }

    fn title_points(&self, title: TitleId) -> Result<u32> {
        self.read_title_points(title)
    }

    fn title_is_maxed(&self, title: TitleId) -> Result<bool> {
        self.read_title_is_maxed(title)
    }

    fn area(&self, map: MapId) -> Result<AreaInfo> {
        self.read_area(map)
    }

    fn completion(&self, what: Completion) -> Result<MapSet> {
        self.read_completion(what)
    }

    fn explored(&self) -> Result<Explored> {
        self.read_explored()
    }

    fn map_edges(&self) -> Result<MapEdges> {
        self.read_map_edges()
    }

    fn walkable(&self) -> Result<Walkable> {
        self.read_walkable()
    }

    fn walkable_mark(&self) -> Result<WalkableMark> {
        self.read_walkable_mark()
    }

    fn closed_planes(&self) -> Result<Vec<u32>> {
        self.read_closed_planes()
    }

    fn ask_heights(&self, points: &[(Position, u32)]) -> Result<()> {
        // There the game has no ground to ask for
        self.check_loaded()?;
        let points: Vec<_> = points
            .iter()
            .map(|(at, plane)| (at.x, at.y, *plane))
            .collect();
        self.with_hook(|hook| {
            let mut heights = self.heights.borrow_mut();
            // Not tried again: each try could leave memory in the game
            let asker = heights.get_or_insert_with(|| {
                HeightAsker::install(&self.memory, hook, &self.for_commands.height)
            });
            match asker {
                Ok(asker) => asker.ask(&self.memory, hook, &points),
                Err(error) => Err(error.clone()),
            }
        })
    }

    fn heights(&self) -> Result<Option<Vec<Option<f32>>>> {
        match &*self.heights.borrow() {
            Some(Ok(asker)) => {
                let heights = asker.answer(&self.memory);
                heights.map_err(unreadable("the heights of the ground"))
            }
            _ => Ok(None),
        }
    }

    fn build(&self, of: Member) -> Result<Build> {
        self.read_build(of)
    }

    fn full_ranks(&self, of: Member) -> Result<Vec<(AttributeId, u32)>> {
        self.read_full_ranks(of)
    }

    fn party_limit(&self, map: MapId) -> Result<Option<u32>> {
        self.read_party_limit(map)
    }

    fn cinematic(&self) -> Result<bool> {
        self.read_cinematic()
    }

    fn quest_log(&self) -> Result<Vec<Quest>> {
        self.read_quests()
    }

    fn active_quest(&self) -> Result<Option<QuestId>> {
        self.read_active_quest()
    }

    fn dialog(&self) -> Result<Option<DialogWindow>> {
        self.read_dialog()
    }

    fn answers(&self) -> Result<Option<DialogAnswers>> {
        self.read_answers()
    }

    fn bag(&self, index: BagIndex) -> Result<Option<Bag>> {
        self.read_bag(index)
    }

    fn item_on_ground(&self, agent: AgentId) -> Result<Option<Item>> {
        self.read_item_on_ground(agent)
    }

    fn equipped_item(&self, model: ModelId) -> Result<Option<Item>> {
        self.read_equipped_item(model)
    }

    fn worn_items(&self) -> Result<Vec<Item>> {
        self.read_worn_items()
    }

    fn hero_items(&self, hero: HeroIndex) -> Result<HeroItems> {
        self.read_hero_items(hero)
    }

    fn held_items(&self, agent: AgentId) -> Result<HeroItems> {
        self.read_held_items(agent)
    }

    fn gold(&self) -> Result<Gold> {
        self.read_gold()
    }

    fn wares(&self) -> Result<Vec<Item>> {
        self.read_wares(self.ware_count())
    }

    fn merchant_ware(&self, model: ModelId) -> Result<Option<Item>> {
        self.read_merchant_ware(model, self.ware_count())
    }

    fn trader_ware(&self, model: ModelId) -> Result<Option<Item>> {
        self.read_trader_ware(model)
    }

    fn quote(&self) -> Result<Option<Quote>> {
        match &*self.hook.borrow() {
            HookState::Ready(hook) => hook.quote(&self.memory).map_err(unreadable("the price")),
            HookState::Unused | HookState::Failed(_) => Ok(None),
        }
    }

    fn effects(&self, of: Member) -> Result<Vec<ActiveEffect>> {
        self.read_effects(of)
    }

    fn maintained(&self, of: Member) -> Result<Vec<Maintained>> {
        self.read_maintained(of)
    }

    fn morale(&self, of: Member) -> Result<i32> {
        self.read_morale(of)
    }

    fn instance_time(&self) -> Result<Duration> {
        self.read_instance_time()
    }

    fn name(&self, of: Named) -> Result<Option<String>> {
        self.read_name(of)
    }

    fn shop_news(&self, after: u32) -> Result<Option<ShopNews>> {
        let dialogs = self.dialogs.borrow();
        let Some(Ok(hook)) = &*dialogs else {
            return Ok(None);
        };
        let news = hook.shops(&self.memory, after);
        let news = news.map_err(unreadable("the shops"))?;
        let events = news.last.into_iter().filter(|message| {
            !matches!(message, ShopMessage::Wares { kind, .. } if OF_THE_PLAYER.contains(kind))
        });
        let events = events.map(|message| match message {
            ShopMessage::Opened { agent, kind } => ShopEvent::Opened {
                // In recorded runs it was always 0
                npc: Some(AgentId(agent)).filter(|agent| agent.0 != 0),
                kind: ShopKind::from_id(kind),
            },
            ShopMessage::Wares { count, .. } => ShopEvent::Wares { count },
            ShopMessage::Price { item, price } => ShopEvent::Price {
                item: ItemId(item),
                price,
            },
        });
        Ok(Some(ShopNews {
            count: news.count,
            all: events.collect(),
        }))
    }

    fn whispers(&self) -> Result<Option<u32>> {
        let count = WhisperHook::find(&self.memory, &self.for_commands.chat_log)
            .and_then(|hook| Ok(hook.map(|hook| hook.count(&self.memory)).transpose()?));
        Ok(count?)
    }

    fn fight_news(&self, after: Option<u32>) -> Result<Option<FightNews>> {
        self.read_fight_news(after)
    }

    fn send(&self, command: &Command) -> Result<()> {
        // Nothing the game does itself
        if *command == Command::WatchDialogs {
            return self.watch_dialogs();
        }
        if *command == Command::WatchWhispers {
            // GWA2_Assembly_Chatlog.au3: ChatLogSetEventCallback
            return self.with_hook(|_| {
                WhisperHook::install(&self.memory, &self.for_commands.chat_log).map(|_| ())
            });
        }
        if *command == Command::WatchFights {
            // Does not need the main loop
            FightHook::install(&self.memory, &self.for_commands.server)?;
            return Ok(());
        }
        if let Command::SetRendering(draws) = *command {
            return self.with_hook(|hook| hook.draw(&self.memory, draws));
        }
        // What the command itself lacks comes first, so that nothing is put into the game for one that cannot be sent
        let entry = match *command {
            Command::StartSalvage { item, kit } => {
                Entry::start_salvage(item, kit, self.read_salvage_session()?)
            }
            _ => Entry::new(
                command,
                || self.acting_player(),
                |hero| self.commanded_hero(hero),
            )?,
        };
        self.for_commands.check(&entry)?;
        self.with_hook(|hook| {
            if entry.needs_trader() {
                hook.watch_trader(&self.memory)?;
            }
            hook.send(&self.memory, &entry)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::FakeGame;
    use gw_core::{
        BuffId, Deal, DialogId, Difficulty, District, HeroId, ItemId, OnlineStatus, Position,
        SkillSlot,
    };

    #[test]
    fn a_ping_is_at_least_10_ms() {
        let game = FakeGame::new();
        assert_eq!(game.client().ping(), Ok(Duration::from_millis(10)));
        game.set(FakeGame::PING, 85);
        assert_eq!(game.client().ping(), Ok(Duration::from_millis(85)));
    }

    fn target(id: u32) -> Command {
        Command::ChangeTarget(AgentId(id))
    }

    fn hero(number: u8) -> HeroIndex {
        HeroIndex::new(number).unwrap()
    }

    #[test]
    fn reading_never_changes_the_game() {
        let game = FakeGame::new();
        let client = game.client();
        assert!(client.player_id().is_ok());
        assert!(client.map().is_ok());
        assert!(client.agents().is_ok());
        assert!(client.party().is_ok());
        assert_eq!(client.main_loop(), Ok(MainLoop::Unchanged));
        assert_eq!(client.missing_for_commands(), []);
        assert_eq!(client.waiting_commands(), Ok(0));
        assert_eq!(game.writes(), 0);
        assert_eq!(game.installed(), 0);
    }

    #[test]
    fn the_first_command_installs_the_hook_and_the_next_ones_use_it() {
        let game = FakeGame::new();
        let client = game.client();
        for id in 1..=3 {
            client.send(&target(id)).unwrap();
        }
        assert_eq!(game.installed(), 1);
        assert_eq!(client.main_loop(), Ok(MainLoop::HasOurCode));
        assert_eq!(client.waiting_commands(), Ok(3));
        for number in 0..3 {
            // GWA2.au3: ChangeTarget
            assert_eq!(game.slot(number)[1], number + 1);
        }

        // As after a restart of the program
        game.client().send(&target(4)).unwrap();
        assert_eq!(game.installed(), 1);
        assert_eq!(game.slot(3)[1], 4);
    }

    #[test]
    fn every_command_reaches_the_queue() {
        let game = FakeGame::new();
        game.set_heroes(&[(AgentId(3), HeroId(4)), (AgentId(4), HeroId(11))]);
        let client = game.client();
        let at = Position::new(1.0, -2.0);
        let (one, minus_two) = (0x3F80_0000, 0xC000_0000);
        let slot = SkillSlot::new(8).unwrap();
        // GWA2.au3 and Utils.au3: the values behind the handler, without the zeros after them. The player is agent 2
        let commands: [(Command, &[u32]); 18] = [
            (Command::Move(at), &[one, minus_two]),
            (Command::CancelAction, &[0x4, 0x28]),
            (target(7), &[7]),
            (Command::CallTarget(AgentId(7)), &[0xC, 0x23, 0xA, 7]),
            (Command::Attack(AgentId(7)), &[0xC, 0x26, 7]),
            (Command::UseSkill { slot, target: None }, &[2, 7, 2]),
            (Command::TalkTo(AgentId(7)), &[0xC, 0x39, 7]),
            (Command::Dialog(DialogId(0x84)), &[0x8, 0x3B, 0x84]),
            (
                Command::FlagHero {
                    hero: hero(2),
                    at: Some(at),
                },
                &[0x14, 0x1A, 4, one, minus_two],
            ),
            (
                Command::FlagHero {
                    hero: hero(1),
                    at: None,
                },
                &[0x14, 0x1A, 3, 0x7F80_0000, 0x7F80_0000],
            ),
            (Command::SetDifficulty(Difficulty::Hard), &[0x8, 0x9B, 1]),
            (
                Command::Travel {
                    map: MapId(449),
                    region: District::German.region(),
                    number: 0,
                    language: District::German.language(),
                },
                &[0x18, 0xB1, 449, 2, 0, 3],
            ),
            (Command::ReturnToOutpost, &[0x4, 0xA7]),
            (Command::EnterChallenge, &[]),
            (Command::DropBuff(BuffId(9)), &[0x8, 0x29, 9]),
            (Command::SetStatus(OnlineStatus::Online), &[1]),
            (Command::OpenStorage, &[0x1000_0040, 0, 0x0101]),
            // Header, 4 bytes that are never set, then "/resign" in UTF-16
            (
                Command::Resign,
                &[0x64, 0, 0x0072_002F, 0x0073_0065, 0x0067_0069, 0x006E],
            ),
        ];
        for (number, (command, values)) in (0..).zip(commands) {
            assert_eq!(client.send(&command), Ok(()), "{command:?}");
            let slot = game.slot(number);
            assert_ne!(slot[0], 0, "{command:?}");
            assert_eq!(slot[1..=values.len()], *values, "{command:?}");
            assert!(slot[values.len() + 1..].iter().all(|value| *value == 0));
        }
        assert_eq!(client.waiting_commands(), Ok(18));
    }

    #[test]
    fn whispers_are_counted_from_the_request_on_and_every_program_can_ask() {
        let game = FakeGame::new();
        let bot = game.client();
        assert_eq!(bot.whispers(), Ok(None));
        assert_eq!(game.writes(), 0);
        bot.send(&Command::WatchWhispers).unwrap();
        assert_eq!(bot.whispers(), Ok(Some(0)));
        let window = game.client();
        assert_eq!(window.whispers(), Ok(Some(0)));
        // Nothing twice
        let writes = game.writes();
        window.send(&Command::WatchWhispers).unwrap();
        assert_eq!(game.writes(), writes);
    }

    #[test]
    fn messages_about_fights_tell_who_did_what_to_whom() {
        let game = FakeGame::new();
        let client = game.client();
        // Nothing is asked for yet
        assert_eq!(client.fight_news(None), Ok(None));
        assert_eq!(game.writes(), 0);
        client.send(&Command::WatchFights).unwrap();
        // Not needed for it
        assert_eq!(client.main_loop(), Ok(MainLoop::Unchanged));
        let begin = client.fight_news(None).unwrap().unwrap();
        assert_eq!((begin.count, begin.all.len()), (0, 0));

        let two = 2.0_f32.to_bits();
        // Kind of the message, its values, and its time
        for (number, slot) in [
            // The target comes first in hits
            &[0xA3, 17, 5, 2, (-0.25_f32).to_bits()][..],
            // The one who attacks comes first here
            &[0xA0, 4, 5, 2, 0][..],
            // And last here
            &[0xA0, 20, 5, 2, 77][..],
            // An attack of the player on the foe that did nothing
            &[0xA0, 38, 5, 2, 1][..],
            &[0x9F, 35, 5, 0, 0][..],
            &[0xA2, 63, 5, two, 0][..],
            &[
                0xA4,
                5,
                3.0_f32.to_bits(),
                4.0_f32.to_bits(),
                0,
                9,
                143,
                1,
                1,
            ][..],
            &[0xA1, 3.0_f32.to_bits(), 4.0_f32.to_bits(), 1, 5, 77, 6, 7][..],
        ]
        .into_iter()
        .enumerate()
        {
            game.get_fight_message(number as u32, slot);
        }
        // 50 ms
        game.set(FakeGame::CLOCK, 500_000);
        let news = client.fight_news(Some(0)).unwrap().unwrap();
        assert_eq!((news.count, news.missed), (8, 0));
        let (foe, player) = (AgentId(5), AgentId(2));
        let message = |id, what| FightMessage {
            ago: Duration::from_millis(50),
            id,
            what,
        };
        let expected = [
            message(
                FightMessage::CRITICAL,
                Told::Hit {
                    target: foe,
                    by: player,
                    part: -0.25,
                },
            ),
            message(
                4,
                Told::DidTo {
                    agent: foe,
                    target: player,
                    value: 0,
                },
            ),
            message(
                20,
                Told::DidTo {
                    agent: player,
                    target: foe,
                    value: 77,
                },
            ),
            message(
                FightMessage::ATTACK_FAILED,
                Told::DidTo {
                    agent: player,
                    target: foe,
                    value: 1,
                },
            ),
            message(
                35,
                Told::Did {
                    agent: foe,
                    value: 0,
                },
            ),
            message(
                63,
                Told::Number {
                    agent: foe,
                    value: 2.0,
                },
            ),
            message(
                0,
                Told::Projectile {
                    agent: foe,
                    to: Position::new(3.0, 4.0),
                    kind: [0, 9, 143, 1],
                    is_attack: true,
                },
            ),
            message(
                0,
                Told::EffectAt {
                    agent: foe,
                    at: Position::new(3.0, 4.0),
                    plane: 1,
                    effect: 77,
                    more: [6, 7],
                },
            ),
        ];
        assert_eq!(news.all, expected);
    }

    #[test]
    fn a_trader_is_only_watched_from_the_first_question_on() {
        let game = FakeGame::new();
        let client = game.client();
        let begin = || client.memory.read_u32(FakeGame::TRADER_START).unwrap();
        let item = ItemId(0x77);
        let unchanged = begin();
        let sell = Command::SellItem {
            item,
            count: 2,
            price: 30,
        };
        assert_eq!(client.quote(), Ok(None));
        client.send(&sell).unwrap();
        // GWA2.au3: SellItem
        assert_eq!(game.slot(0)[1..=3], [2, 0x77, 30]);
        assert_eq!(begin(), unchanged);

        let deal = Deal::Sell;
        client.send(&Command::AskPrice { item, deal }).unwrap();
        assert_eq!(game.slot(1)[1], 0x77);
        assert_ne!(begin(), unchanged);
        assert_eq!(client.quote(), Ok(None));
        for (place, value) in [(0, 1), (4, 0x77), (8, 250)] {
            game.set(FakeGame::QUOTE + place, value);
        }
        let price = 250;
        let number = 1;
        let quote = Quote {
            number,
            item,
            price,
        };
        assert_eq!(client.quote(), Ok(Some(quote)));
    }

    #[test]
    fn the_drawing_is_only_touched_when_it_is_stopped() {
        let game = FakeGame::new();
        let client = game.client();
        let begin = || client.memory.read_u32(FakeGame::DRAWING_START).unwrap();
        let unchanged = begin();
        client.send(&Command::SetRendering(true)).unwrap();
        assert_eq!(begin(), unchanged);
        client.send(&Command::SetRendering(false)).unwrap();
        assert_ne!(begin(), unchanged);
        // Nothing goes through the queue
        assert_eq!(client.waiting_commands(), Ok(0));
    }

    #[test]
    fn a_salvage_names_the_session_of_the_game() {
        let game = FakeGame::new();
        let client = game.client();
        // GWA2.au3: StartSalvageWithKit
        game.set(FakeGame::WORLD + 0x690, 0x1234);
        let (item, kit) = (ItemId(7), ItemId(8));
        client.send(&Command::StartSalvage { item, kit }).unwrap();
        assert_eq!(game.slot(0)[1..=3], [7, 8, 0x1234]);

        game.set(FakeGame::INSTANCE_INFO + 4, 2);
        let sent = client.send(&Command::StartSalvage { item, kit });
        assert_eq!(sent, Err(Error::NotLoaded));
    }

    #[test]
    fn a_full_queue_is_a_lost_command_until_the_game_goes_on() {
        let game = FakeGame::new();
        let client = game.client();
        for id in 1..=64 {
            client.send(&target(id)).unwrap();
        }
        let sent = client.send(&target(65));
        assert!(matches!(sent, Err(Error::CommandLost(_))), "{sent:?}");
        assert_eq!(game.slot(0)[1], 1);

        game.take_command(0);
        client.send(&target(66)).unwrap();
        assert_eq!(game.slot(0)[1], 66);
    }

    #[test]
    fn a_command_without_its_player_or_hero_does_not_touch_the_game() {
        let game = FakeGame::new();
        game.set_heroes(&[(AgentId(0), HeroId(4))]);
        let client = game.client();
        let slot = SkillSlot::new(1).unwrap();
        let skill = Command::UseSkill { slot, target: None };
        let walk = Command::Move(Position::default());

        // The second hero is not in the party, and the first has no agent
        for number in [1, 2] {
            let flag = Command::FlagHero {
                hero: hero(number),
                at: None,
            };
            let sent = client.send(&flag);
            assert!(matches!(sent, Err(Error::Unreadable(_))), "{sent:?}");
        }
        // The ID of the player is there, but not yet its agent
        game.set(FakeGame::agent_slot(FakeGame::PLAYER), 0);
        assert_eq!(client.send(&walk), Err(Error::NotLoaded));
        assert_eq!(client.send(&skill), Err(Error::NotLoaded));
        // A map loads
        game.set(FakeGame::INSTANCE_INFO + 4, 2);
        assert_eq!(client.send(&walk), Err(Error::NotLoaded));
        let flag = Command::FlagHero {
            hero: hero(1),
            at: None,
        };
        assert_eq!(client.send(&flag), Err(Error::NotLoaded));

        assert_eq!(game.installed(), 0);
        assert_eq!(game.writes(), 0);
    }

    #[test]
    fn a_missing_pattern_is_named_and_stops_only_what_needs_it() {
        let game = FakeGame::new();
        let missing = |name: &str| Err(MemoryError::PatternNotFound(name.to_owned())).into();
        let names = |sent: Result<()>, name: &str| {
            let error = sent.unwrap_err();
            assert!(error.to_string().contains(name), "{error}");
        };

        let client = game.client_with(|addresses| addresses.main_start = missing("Engine"));
        names(client.send(&target(1)), "Engine");
        names(client.main_loop().map(|_| ()), "Engine");
        assert!(client.player_id().is_ok());

        let client =
            game.client_with(|addresses| addresses.packet_location = missing("PacketLocation"));
        names(client.send(&Command::Resign), "PacketLocation");
        assert_eq!(client.missing_for_commands().len(), 1);
        assert_eq!(game.installed(), 0);
        assert_eq!(client.send(&target(1)), Ok(()));
    }

    #[test]
    fn a_client_that_someone_else_has_changed_is_left_alone() {
        // The marker of the AutoIt version, put there after this program had opened the client
        let game = FakeGame::new();
        let client = game.client();
        game.add(0x6000_0000, b"GWA2RAPI");
        let autoit = client.send(&target(1)).unwrap_err();
        assert!(autoit.to_string().contains("AutoIt"), "{autoit}");

        // Other code in the main loop
        let other = FakeGame::new();
        let changed = other.client();
        other.set(FakeGame::MAIN_START, 0x9090_9090);
        let unknown = changed.send(&target(1)).unwrap_err();
        assert!(changed.main_loop().is_err());

        for (game, client, error) in [(game, client, autoit), (other, changed, unknown)] {
            assert!(!error.is_passing());
            let writes = game.writes();
            assert_eq!(client.send(&target(1)), Err(error));
            assert_eq!(game.writes(), writes);
            assert_eq!(game.installed(), 0);
            // Reading goes on
            assert!(client.player_id().is_ok());
        }
    }

    #[test]
    fn a_game_with_the_code_of_an_older_version_has_to_be_restarted() {
        let game = FakeGame::new();
        game.client().send(&target(1)).unwrap();
        // The version before challenges could be entered
        game.set(FakeGame::VERSION, 4);
        let writes = game.writes();
        let client = game.client();
        for command in [Command::EnterChallenge, target(2)] {
            let error = client.send(&command).unwrap_err();
            assert!(matches!(error, Error::Failed(_)), "{error:?}");
            assert!(error.to_string().contains("restart Guild Wars"), "{error}");
        }
        assert_eq!(game.writes(), writes);
        assert!(client.player_id().is_ok());
    }

    #[test]
    fn a_failed_installation_is_not_tried_again() {
        let game = FakeGame::new();
        let client = game.client();
        game.no_room(true);
        let error = client.send(&target(1)).unwrap_err();
        assert!(matches!(error, Error::Failed(_)), "{error:?}");
        game.no_room(false);
        assert_eq!(client.send(&target(1)), Err(error));
        assert_eq!(game.installed(), 0);
        // Opening the client again is a new try
        assert_eq!(game.client().send(&target(1)), Ok(()));
    }

    #[test]
    fn a_client_that_ended_is_not_taken_for_an_unreadable_value() {
        let error = unreadable("the ping")(MemoryError::ProcessClosed);
        assert_eq!(error, Error::GameClosed);
    }
}
