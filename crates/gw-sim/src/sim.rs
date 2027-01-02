//! The simulated game as a game client.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use gw_core::{
    ActiveEffect, Agent, AgentId, AreaInfo, AttributeId, Bag, BagIndex, Build, Command, Completion,
    DialogAnswers, DialogWindow, ExactDistrict, Explored, Factions, FightNews, Game, Gold, HeroId,
    HeroIndex, HeroItems, Item, Maintained, MapEdges, MapId, MapSet, MapState, Member, ModelId,
    Named, Party, Quest, QuestId, Quote, Result, ShopNews, Skill, SkillBook, SkillId, Skillbar,
    TitleId, Vanquish, Walkable, WalkableMark, WeaponSet,
};

use crate::world::{Entry, Happened, World};

/// A running simulated game. Clones are the same game.
#[derive(Clone)]
pub struct Sim {
    world: Arc<Mutex<World>>,
    /// When it was started, if its clock follows real time.
    started: Option<Instant>,
}

impl Sim {
    pub(crate) fn new(world: World, real_time: bool) -> Self {
        Self {
            world: Arc::new(Mutex::new(world)),
            started: real_time.then(Instant::now),
        }
    }

    /// Looks at the game or changes something in it, at any time. Do not use the [`Sim`] itself in there, it would wait forever.
    pub fn world<T>(&self, change: impl FnOnce(&mut World) -> T) -> T {
        change(&mut self.lock())
    }

    /// All that happened so far.
    pub fn log(&self) -> Vec<Entry> {
        self.lock().log().to_vec()
    }

    /// All commands received so far and when, with the lost ones.
    pub fn commands(&self) -> Vec<(Duration, Command)> {
        let world = self.lock();
        let received = world.log().iter().filter_map(|entry| match &entry.what {
            Happened::Received { command, .. } => Some((entry.at, command.clone())),
            _ => None,
        });
        received.collect()
    }

    fn lock(&self) -> MutexGuard<'_, World> {
        // A test that failed while it held the world leaves it usable
        let mut world = self.world.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(started) = self.started {
            world.pass_time_to(started.elapsed());
        }
        world
    }
}

impl Game for Sim {
    fn now(&self) -> Duration {
        self.lock().now()
    }

    fn sleep(&self, time: Duration) {
        if self.started.is_some() {
            std::thread::sleep(time);
        } else {
            let mut world = self.lock();
            let end = world.now() + world.length_of_sleep(time);
            world.pass_time_to(end);
        }
    }

    fn ping(&self) -> Result<Duration> {
        self.lock().read_ping()
    }

    fn map(&self) -> Result<MapState> {
        self.lock().read_map()
    }

    fn player_id(&self) -> Result<AgentId> {
        self.lock().read_player_id()
    }

    fn agent(&self, id: AgentId) -> Result<Option<Agent>> {
        self.lock().read_agent(id)
    }

    fn agents(&self) -> Result<Vec<Agent>> {
        self.lock().read_agents()
    }

    fn target(&self) -> Result<Option<AgentId>> {
        self.lock().read_target()
    }

    fn party(&self) -> Result<Party> {
        self.lock().read_party()
    }

    fn henchmen(&self) -> Result<Vec<AgentId>> {
        self.lock().read_henchmen()
    }

    fn skill_book(&self) -> Result<SkillBook> {
        self.lock().read_skill_book()
    }

    fn taught_skills(&self) -> Result<Vec<SkillId>> {
        self.lock().read_taught_skills()
    }

    fn own_heroes(&self) -> Result<Vec<HeroId>> {
        self.lock().read_own_heroes()
    }

    fn party_id(&self) -> Result<u32> {
        self.lock().read_party_id()
    }

    fn district(&self) -> Result<ExactDistrict> {
        self.lock().read_district()
    }

    fn skillbar(&self, of: Member) -> Result<Skillbar> {
        self.lock().read_skillbar(match of {
            Member::Player => 0,
            Member::Hero(index) => usize::from(index.number()),
        })
    }

    fn skill(&self, id: SkillId) -> Result<Skill> {
        self.lock().read_skill(id)
    }

    fn vanquish(&self) -> Result<Vanquish> {
        self.lock().read_vanquish()
    }

    fn factions(&self) -> Result<Factions> {
        self.lock().read_factions()
    }

    fn experience(&self) -> Result<u32> {
        self.lock().read_experience()
    }

    fn title_points(&self, title: TitleId) -> Result<u32> {
        self.lock().read_title_points(title)
    }

    fn title_is_maxed(&self, title: TitleId) -> Result<bool> {
        self.lock().read_title_is_maxed(title)
    }

    fn area(&self, map: MapId) -> Result<AreaInfo> {
        self.lock().read_area(map)
    }

    fn completion(&self, what: Completion) -> Result<MapSet> {
        self.lock().read_completion(what)
    }

    fn explored(&self) -> Result<Explored> {
        self.lock().read_explored()
    }

    fn map_edges(&self) -> Result<MapEdges> {
        self.lock().read_map_edges()
    }

    fn walkable(&self) -> Result<Walkable> {
        self.lock().read_walkable()
    }

    fn walkable_mark(&self) -> Result<WalkableMark> {
        self.lock().read_walkable_mark()
    }

    fn closed_planes(&self) -> Result<Vec<u32>> {
        self.lock().read_closed_planes()
    }

    fn ask_heights(&self, points: &[(gw_core::Position, u32)]) -> Result<()> {
        self.lock().note_heights(points)
    }

    fn heights(&self) -> Result<Option<Vec<Option<f32>>>> {
        self.lock().read_heights()
    }

    /// Nothing raises an attribute here.
    fn full_ranks(&self, of: Member) -> Result<Vec<(AttributeId, u32)>> {
        Ok(self.build(of)?.attributes)
    }

    fn build(&self, of: Member) -> Result<Build> {
        self.lock().read_build(match of {
            Member::Player => 0,
            Member::Hero(index) => usize::from(index.number()),
        })
    }

    fn party_limit(&self, map: MapId) -> Result<Option<u32>> {
        self.lock().read_party_limit(map)
    }

    fn cinematic(&self) -> Result<bool> {
        self.lock().read_cinematic()
    }

    fn quest_log(&self) -> Result<Vec<Quest>> {
        self.lock().read_quests()
    }

    fn active_quest(&self) -> Result<Option<QuestId>> {
        self.lock().read_active_quest()
    }

    fn dialog(&self) -> Result<Option<DialogWindow>> {
        self.lock().read_dialog()
    }

    fn answers(&self) -> Result<Option<DialogAnswers>> {
        self.lock().read_answers()
    }

    fn name(&self, of: Named) -> Result<Option<String>> {
        self.lock().read_name(of)
    }

    fn shop_news(&self, after: u32) -> Result<Option<ShopNews>> {
        self.lock().read_shop_news(after)
    }

    fn bag(&self, index: BagIndex) -> Result<Option<Bag>> {
        self.lock().read_bag(index)
    }

    fn item_on_ground(&self, agent: AgentId) -> Result<Option<Item>> {
        self.lock().read_item_on_ground(agent)
    }

    fn equipped_item(&self, model: ModelId) -> Result<Option<Item>> {
        self.lock().read_equipped_item(model)
    }

    fn worn_items(&self) -> Result<Vec<Item>> {
        self.lock().read_worn_items()
    }

    fn hero_items(&self, hero: HeroIndex) -> Result<HeroItems> {
        self.lock().read_hero_items(hero)
    }

    fn held_items(&self, agent: AgentId) -> Result<HeroItems> {
        self.lock().read_held_items(agent)
    }

    fn gold(&self) -> Result<Gold> {
        self.lock().read_gold()
    }

    fn wares(&self) -> Result<Vec<Item>> {
        self.lock().read_wares()
    }

    fn merchant_ware(&self, model: ModelId) -> Result<Option<Item>> {
        self.lock().read_merchant_ware(model)
    }

    fn trader_ware(&self, model: ModelId) -> Result<Option<Item>> {
        self.lock().read_trader_ware(model)
    }

    fn quote(&self) -> Result<Option<Quote>> {
        self.lock().read_quote()
    }

    fn effects(&self, of: Member) -> Result<Vec<ActiveEffect>> {
        self.lock().read_effects(of)
    }

    fn maintained(&self, of: Member) -> Result<Vec<Maintained>> {
        self.lock().read_maintained(of)
    }

    fn morale(&self, of: Member) -> Result<i32> {
        self.lock().read_morale(of)
    }

    fn instance_time(&self) -> Result<Duration> {
        self.lock().read_instance_time()
    }

    fn weapon_set(&self) -> Result<Option<WeaponSet>> {
        self.lock().read_weapon_set()
    }

    fn whispers(&self) -> Result<Option<u32>> {
        self.lock().read_whispers()
    }

    fn fight_news(&self, after: Option<u32>) -> Result<Option<FightNews>> {
        self.lock().read_fight_news(after)
    }

    fn send(&self, command: &Command) -> Result<()> {
        self.lock().receive(command)
    }
}
