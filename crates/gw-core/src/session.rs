//! A game client while a bot plays on it.

use std::cell::Cell;
use std::ops::Deref;
use std::time::Duration;

use crate::{Agent, Command, Control, Error, Event, Game, Instance, Level, Result};

/// Longest time until stop or the end of a take over is noticed.
const STEP: Duration = Duration::from_millis(50);

/// Everything a bot does goes through here. Reads are those of [`Game`]; commands and waiting are handled by the session, so
/// that stop, take over and messages work the same everywhere.
pub struct Session<'a> {
    // Private, so that nothing sends or sleeps past the session
    game: Reads<'a>,
    control: Control,
    report: Box<dyn Fn(Event) + 'a>,
    random: Cell<u64>,
    take_overs: Cell<u32>,
    unsettled: Cell<Option<Duration>>,
}

/// The reads of a [`Game`].
pub struct Reads<'a>(&'a dyn Game);

macro_rules! reads {
    ($($name:ident($($argument:ident: $type:ty),*) -> $result:ty;)*) => {
        impl Reads<'_> {
            $(
                #[doc = concat!("See [`Game::", stringify!($name), "`].")]
                pub fn $name(&self, $($argument: $type),*) -> $result {
                    self.0.$name($($argument),*)
                }
            )*
        }
    };
}

reads! {
    now() -> Duration;
    ping() -> Result<Duration>;
    map() -> Result<crate::MapState>;
    player_id() -> Result<crate::AgentId>;
    agent(id: crate::AgentId) -> Result<Option<Agent>>;
    agents() -> Result<Vec<Agent>>;
    target() -> Result<Option<crate::AgentId>>;
    party() -> Result<crate::Party>;
    henchmen() -> Result<Vec<crate::AgentId>>;
    party_id() -> Result<u32>;
    district() -> Result<crate::ExactDistrict>;
    skillbar(of: crate::Member) -> Result<crate::Skillbar>;
    skill(id: crate::SkillId) -> Result<crate::Skill>;
    vanquish() -> Result<crate::Vanquish>;
    factions() -> Result<crate::Factions>;
    title_points(title: crate::TitleId) -> Result<u32>;
    experience() -> Result<u32>;
    title_is_maxed(title: crate::TitleId) -> Result<bool>;
    area(map: crate::MapId) -> Result<crate::AreaInfo>;
    completion(what: crate::Completion) -> Result<crate::MapSet>;
    explored() -> Result<crate::Explored>;
    map_edges() -> Result<crate::MapEdges>;
    walkable() -> Result<crate::Walkable>;
    walkable_mark() -> Result<crate::WalkableMark>;
    closed_planes() -> Result<Vec<u32>>;
    build(of: crate::Member) -> Result<crate::Build>;
    skill_book() -> Result<crate::SkillBook>;
    own_heroes() -> Result<Vec<crate::HeroId>>;
    taught_skills() -> Result<Vec<crate::SkillId>>;
    full_ranks(of: crate::Member) -> Result<Vec<(crate::AttributeId, u32)>>;
    party_limit(map: crate::MapId) -> Result<Option<u32>>;
    cinematic() -> Result<bool>;
    quest_log() -> Result<Vec<crate::Quest>>;
    quests() -> Result<Vec<crate::QuestId>>;
    active_quest() -> Result<Option<crate::QuestId>>;
    dialog() -> Result<Option<crate::DialogWindow>>;
    bag(index: crate::BagIndex) -> Result<Option<crate::Bag>>;
    item_on_ground(agent: crate::AgentId) -> Result<Option<crate::Item>>;
    equipped_item(model: crate::ModelId) -> Result<Option<crate::Item>>;
    worn_items() -> Result<Vec<crate::Item>>;
    hero_items(hero: crate::HeroIndex) -> Result<crate::HeroItems>;
    held_items(agent: crate::AgentId) -> Result<crate::HeroItems>;
    gold() -> Result<crate::Gold>;
    name(of: crate::Named) -> Result<Option<String>>;
    shop_news(after: u32) -> Result<Option<crate::ShopNews>>;
    wares() -> Result<Vec<crate::Item>>;
    merchant_ware(model: crate::ModelId) -> Result<Option<crate::Item>>;
    trader_ware(model: crate::ModelId) -> Result<Option<crate::Item>>;
    quote() -> Result<Option<crate::Quote>>;
    effects(of: crate::Member) -> Result<Vec<crate::ActiveEffect>>;
    maintained(of: crate::Member) -> Result<Vec<crate::Maintained>>;
    morale(of: crate::Member) -> Result<i32>;
    instance_time() -> Result<Duration>;
    weapon_set() -> Result<Option<crate::WeaponSet>>;
    whispers() -> Result<Option<u32>>;
    fight_news(after: Option<u32>) -> Result<Option<crate::FightNews>>;
}

impl<'a> Deref for Session<'a> {
    type Target = Reads<'a>;

    fn deref(&self) -> &Self::Target {
        &self.game
    }
}

impl<'a> Session<'a> {
    /// `report` gets every event. `seed` makes the random numbers: tests use the same one each time.
    pub fn new(
        game: &'a dyn Game,
        control: Control,
        seed: u64,
        report: impl Fn(Event) + 'a,
    ) -> Self {
        Self {
            game: Reads(game),
            control,
            report: Box::new(report),
            random: Cell::new(seed),
            take_overs: Cell::new(0),
            unsettled: Cell::new(None),
        }
    }

    /// The player's own agent.
    pub fn player(&self) -> Result<Agent> {
        self.agent(self.player_id()?)?.ok_or(Error::NotLoaded)
    }

    /// Hands a command to the game. `Ok` is no proof that it happened.
    ///
    /// While the user plays, this waits, with no time limit. If the map has changed by then, the command is left out and the
    /// result is [`Error::Interrupted`].
    // GWA2_Assembly.au3: Enqueue and SendPacket, Utils-TakeOver.au3: TakeOverHold
    pub fn send(&self, command: Command) -> Result<()> {
        self.wait_for_user()?;
        if let Command::Dialog(id) = command {
            (self.report)(Event::DialogSent(id));
        }
        if command.unsettles_party() {
            self.unsettled.set(Some(self.now()));
        }
        self.game.0.send(&command)
    }

    fn wait_for_user(&self) -> Result<()> {
        self.check_stop()?;
        if !self.control.is_taken_over() {
            return Ok(());
        }
        self.take_overs.set(self.take_overs.get() + 1);
        let before = self.map().ok();
        (self.report)(Event::Waiting);
        while self.control.is_taken_over() {
            self.game.0.sleep(STEP);
            self.check_stop()?;
        }
        (self.report)(Event::GoingOn);
        let after = self.map().ok();
        match (before, after) {
            (Some(before), Some(after))
                if before.id == after.id && after.instance != Instance::Loading =>
            {
                Ok(())
            }
            _ => Err(Error::Interrupted),
        }
    }

    /// How often a command had to wait because the user played. What failed meanwhile may have failed because of that.
    // Utils-TakeOver.au3: $take_over_count
    pub fn take_overs(&self) -> u32 {
        self.take_overs.get()
    }

    /// When this session last sent a command that [unsettles the party](Command::unsettles_party).
    pub fn unsettled(&self) -> Option<Duration> {
        self.unsettled.get()
    }

    /// [`Error::Stopped`] once the user has pressed stop. Sending and sleeping check this by themselves.
    pub fn check_stop(&self) -> Result<()> {
        if self.control.is_stopped() {
            Err(Error::Stopped)
        } else {
            Ok(())
        }
    }

    /// Waits this long, or until the user presses stop.
    pub fn sleep(&self, time: Duration) -> Result<()> {
        let mut left = time;
        loop {
            self.check_stop()?;
            if left.is_zero() {
                return Ok(());
            }
            let step = left.min(STEP);
            self.game.0.sleep(step);
            left -= step;
        }
    }

    /// Waits this long and for the delay to the server, so that a command can have an effect.
    // Utils.au3: PingSleep
    pub fn sleep_with_ping(&self, time: Duration) -> Result<()> {
        // Without a ping to read, the smallest one
        let ping = self.ping().unwrap_or(Duration::from_millis(10));
        self.sleep(time + ping)
    }

    /// Waits about this long: up to 20 % more or less, and closer to it for long times.
    // Utils.au3: RandomSleep
    pub fn sleep_about(&self, time: Duration) -> Result<()> {
        let spread = match time.as_millis() {
            15_000.. => time.mul_f32(0.025),
            6_000.. => time.mul_f32(0.05),
            3_000.. => time.mul_f32(0.1),
            10.. => time.mul_f32(0.2),
            _ => Duration::from_millis(1),
        };
        let shortest = time.saturating_sub(spread);
        self.sleep(shortest + (time + spread - shortest).mul_f32(self.random()))
    }

    /// Asks again every `interval` until `done` says yes. [`Error::Timeout`] naming `what` after `limit`.
    ///
    /// Values that cannot be read at the moment count as no. Other errors end the wait.
    pub fn wait_until(
        &self,
        what: &str,
        limit: Duration,
        interval: Duration,
        mut done: impl FnMut() -> Result<bool>,
    ) -> Result<()> {
        // At least a little time has to pass, or the limit would never be reached
        let interval = interval.max(Duration::from_millis(1));
        let start = self.now();
        loop {
            self.check_stop()?;
            match done() {
                Ok(true) => return Ok(()),
                Ok(false) => {}
                Err(error) if error.is_passing() => {}
                Err(error) => return Err(error),
            }
            let waited = self.now().saturating_sub(start);
            if waited >= limit {
                return Err(Error::Timeout {
                    what: what.to_owned(),
                    limit,
                });
            }
            self.sleep(interval.min(limit - waited))?;
        }
    }

    /// A number from 0 up to, but not including, 1.
    pub fn random(&self) -> f32 {
        // SplitMix64: small, and good enough for waiting times and directions
        let state = self.random.get().wrapping_add(0x9E37_79B9_7F4A_7C15);
        self.random.set(state);
        let mut bits = state;
        bits = (bits ^ (bits >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        bits = (bits ^ (bits >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        bits ^= bits >> 31;
        // The 24 bits an f32 can hold exactly
        (bits >> 40) as f32 / (1u32 << 24) as f32
    }

    pub fn report(&self, event: Event) {
        (self.report)(event);
    }

    pub fn message(&self, level: Level, text: impl Into<String>) {
        self.report(Event::Message {
            level,
            text: text.into(),
        });
    }

    pub fn debug(&self, text: impl Into<String>) {
        self.message(Level::Debug, text);
    }

    pub fn info(&self, text: impl Into<String>) {
        self.message(Level::Info, text);
    }

    pub fn warn(&self, text: impl Into<String>) {
        self.message(Level::Warning, text);
    }

    pub fn error(&self, text: impl Into<String>) {
        self.message(Level::Error, text);
    }
}
