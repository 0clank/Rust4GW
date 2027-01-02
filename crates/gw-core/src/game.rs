//! The interface to a game client.

use std::path::Path;
use std::time::Duration;

use crate::{
    ActiveEffect, Agent, AgentId, AreaInfo, AttributeId, Bag, BagIndex, Build, Command, Completion,
    DialogAnswers, DialogWindow, ExactDistrict, Explored, FightNews, Gold, HeroId, HeroIndex,
    HeroItems, Item, Maintained, MapEdges, MapId, MapSet, Member, ModelId, Named, Party, Position,
    Quest, QuestId, Quote, Result, Session, ShopNews, Skill, SkillBook, SkillId, Skillbar, TitleId,
    Walkable, WalkableMark, WeaponSet,
};

/// One game client, real or simulated.
///
/// Reads give the value as it is now, or an error: never a made-up 0. A caller that expects a value to change reads it again.
/// Nothing here waits, except [`Game::sleep`]. Use it through a [`Session`], which handles stop and take over.
pub trait Game: Send {
    /// Time since any fixed moment. Never goes back. The simulated game has a clock of its own.
    fn now(&self) -> Duration;

    /// Lets time pass.
    fn sleep(&self, time: Duration);

    /// Delay to the server. At least 10 ms.
    // GWA2.au3: GetPing
    fn ping(&self) -> Result<Duration>;

    fn map(&self) -> Result<MapState>;

    /// The player's agent, or [`crate::Error::NotLoaded`] while a map loads.
    fn player_id(&self) -> Result<AgentId>;

    /// `None` if there is no such agent (any more).
    fn agent(&self, id: AgentId) -> Result<Option<Agent>>;

    /// All agents that could be read, of every kind and with the player. Empty while a map loads.
    fn agents(&self) -> Result<Vec<Agent>>;

    /// The player's target.
    fn target(&self) -> Result<Option<AgentId>>;

    fn party(&self) -> Result<Party>;

    /// The henchmen that wait in this outpost for somebody to take them along, also those in the party. In the order of the game, which
    /// does not say who they are before they have joined.
    fn henchmen(&self) -> Result<Vec<AgentId>> {
        Ok(Vec::new())
    }

    /// The same for everyone in a party, and different for each party of an outpost.
    fn party_id(&self) -> Result<u32>;

    /// Only means something in outposts.
    fn district(&self) -> Result<ExactDistrict>;

    /// Heroes of other players have none that can be read.
    fn skillbar(&self, of: Member) -> Result<Skillbar>;

    fn skill(&self, id: SkillId) -> Result<Skill>;

    /// Foes of the current area. Only means something in explorable areas in hard mode.
    fn vanquish(&self) -> Result<Vanquish>;

    fn factions(&self) -> Result<Factions>;

    /// Points of the character in a title, whether or not it is shown.
    fn title_points(&self, title: TitleId) -> Result<u32>;

    /// All experience of the character, also from after the last level.
    fn experience(&self) -> Result<u32>;

    /// Whether the character has the last tier of a title.
    fn title_is_maxed(&self, title: TitleId) -> Result<bool>;

    /// What the game knows about a map, whether or not the player is there.
    fn area(&self, map: MapId) -> Result<AreaInfo>;

    /// The maps with which the character has done something. Those the game does not know are not in it.
    fn completion(&self, what: Completion) -> Result<MapSet>;

    /// The uncovered part of the world map of the continent the player is on. The game holds no other one.
    fn explored(&self) -> Result<Explored>;

    /// With the rectangle of [`Game::area`], this tells where the player is on the world map. See [`crate::Anchor`].
    fn map_edges(&self) -> Result<MapEdges>;

    /// All the walkable ground of the current map. Takes a while, so read it once and compare [`Game::walkable_mark`].
    ///
    /// For a moment after a map has loaded, this can still be the ground of the map before, or half of it.
    fn walkable(&self) -> Result<Walkable>;

    /// Another one means that the walkable ground has changed: another map, or a door that opened.
    fn walkable_mark(&self) -> Result<WalkableMark>;

    /// Planes of the walkable ground that nobody can step on just now, such as the one in a closed door. In order.
    fn closed_planes(&self) -> Result<Vec<u32>>;

    /// Asks how high the ground is at some points, each on its plane: at most [`crate::MOST_HEIGHTS`]. For recording. The answer
    /// comes a moment later, see [`Game::heights`], and not at all if a map loads meanwhile.
    fn ask_heights(&self, points: &[(Position, u32)]) -> Result<()>;

    /// The answer to the last [`Game::ask_heights`], in the order of the points. More is higher. `None` if it has not come yet.
    /// Where the plane has no ground, there is no height.
    fn heights(&self) -> Result<Option<Vec<Option<f32>>>>;

    /// Professions, attribute points and skills. Heroes of other players have none that can be read.
    fn build(&self, of: Member) -> Result<Build>;

    /// Attributes of the player or an own hero and their ranks with runes, headgear and whatever else raises them just now. One that
    /// is not in here has rank 0.
    fn full_ranks(&self, of: Member) -> Result<Vec<(AttributeId, u32)>>;

    /// Which skills the character has learned. Only what it has learned can be put on its bar.
    fn skill_book(&self) -> Result<SkillBook> {
        Err(crate::Error::Unreadable("the learned skills".to_owned()))
    }

    /// What the skill trainer teaches to whom the player talks. Empty without one.
    fn taught_skills(&self) -> Result<Vec<SkillId>> {
        Ok(Vec::new())
    }

    /// The heroes that the character has, also those that are not in the party.
    fn own_heroes(&self) -> Result<Vec<HeroId>> {
        Err(crate::Error::Unreadable(
            "the heroes of the character".to_owned(),
        ))
    }

    /// How many can be in a party on this map. `None` if the game does not say.
    fn party_limit(&self, map: MapId) -> Result<Option<u32>>;

    /// A cinematic plays on the map. The maps that exist only for one do not always say so.
    fn cinematic(&self) -> Result<bool>;

    /// The quests in the log.
    fn quest_log(&self) -> Result<Vec<Quest>>;

    /// The IDs of the quests in the log.
    fn quests(&self) -> Result<Vec<QuestId>> {
        Ok(self.quest_log()?.iter().map(|quest| quest.id).collect())
    }

    /// The one whose marker is shown on the map.
    fn active_quest(&self) -> Result<Option<QuestId>>;

    /// What NPCs offer. `None` until [`Command::WatchDialogs`] was sent.
    fn dialog(&self) -> Result<Option<DialogWindow>>;

    /// What the user has answered. `None` until [`Command::WatchDialogs`] was sent. Those of a [`Command::Dialog`] do not count,
    /// except in the simulated game, which has no user.
    fn answers(&self) -> Result<Option<DialogAnswers>> {
        Ok(None)
    }

    /// A name in the language of the game. The game is asked for it at the first call and gives it a moment later, so `None` can
    /// mean "not yet" or "it has none". Always `None` until [`Command::WatchDialogs`] was sent.
    fn name(&self, _of: Named) -> Result<Option<String>> {
        Ok(None)
    }

    /// The shops that were opened and the prices that traders have named, behind the first `after`. `None` until
    /// [`Command::WatchDialogs`] was sent.
    fn shop_news(&self, _after: u32) -> Result<Option<ShopNews>> {
        Ok(None)
    }

    /// What is in a bag. `None` if the character has no such bag.
    ///
    /// The original looks into the storage chest only in outposts.
    fn bag(&self, index: BagIndex) -> Result<Option<Bag>>;

    /// The item that an agent on the ground stands for. `None` if there is none (any more).
    fn item_on_ground(&self, agent: AgentId) -> Result<Option<Item>>;

    /// An item of this model that is in a weapon set or worn. [`Item::equipped`] tells which sets. It may be in none of the bags
    /// that can be read.
    fn equipped_item(&self, model: ModelId) -> Result<Option<Item>>;

    /// All that is in a weapon set or worn. [`Item::mods`] has the damage and the armor.
    fn worn_items(&self) -> Result<Vec<Item>>;

    /// What an own hero wears and holds. The original never reads this, so it can be less than all.
    fn hero_items(&self, hero: HeroIndex) -> Result<HeroItems>;

    /// The same of anybody, such as a foe. Whether the game knows the items of others is not known.
    fn held_items(&self, agent: AgentId) -> Result<HeroItems>;

    fn gold(&self) -> Result<Gold>;

    /// What the merchant offers whose window is open, in its order. Empty without one.
    fn wares(&self) -> Result<Vec<Item>>;

    /// The ware of a model in the window of a merchant, also behind the place where [`Game::wares`] ends. `None` if the merchant
    /// does not have it. It can also be one of a shop before, which cannot be bought any more.
    fn merchant_ware(&self, model: ModelId) -> Result<Option<Item>>;

    /// The item that stands for a model in the window of a trader. `None` if the trader has none, or without a trader.
    fn trader_ware(&self, model: ModelId) -> Result<Option<Item>>;

    /// The last answer of a trader. `None` if none was asked yet, or if it has not answered.
    fn quote(&self) -> Result<Option<Quote>>;

    /// Effects on the player or an own hero.
    fn effects(&self, of: Member) -> Result<Vec<ActiveEffect>>;

    /// Enchantments that the player or an own hero maintains, on whomever.
    fn maintained(&self, of: Member) -> Result<Vec<Maintained>>;

    /// In percent: 0 is normal, below that is a death penalty. Can only be read for the player and the own heroes.
    fn morale(&self, of: Member) -> Result<i32>;

    /// Time since the player came to this map. Begins again with each one, also with the same.
    fn instance_time(&self) -> Result<Duration>;

    /// The weapon set that the player has in its hands. `None` where that cannot be read, as in the real game.
    fn weapon_set(&self) -> Result<Option<WeaponSet>> {
        Ok(None)
    }

    /// How many whispers have come since somebody has sent [`Command::WatchWhispers`] to this client, which may have been
    /// another program. `None` if nobody has. From whom they are and what they say is not kept anywhere.
    fn whispers(&self) -> Result<Option<u32>> {
        Ok(None)
    }

    /// What the server has said about fights behind the first `after` messages. Without a number only how many there were, to
    /// begin with. `None` if nobody has sent [`Command::WatchFights`] to this client, or another program has undone it.
    fn fight_news(&self, _after: Option<u32>) -> Result<Option<FightNews>> {
        Ok(None)
    }

    /// Hands a command to the game. `Ok` means that it was handed over, not that it happened.
    fn send(&self, command: &Command) -> Result<()>;
}

/// The kind of place the player is in.
// GWA2_ID_Maps.au3: ID_OUTPOST, ID_EXPLORABLE, ID_LOADING
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instance {
    Outpost,
    Explorable,
    Loading,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapState {
    pub id: MapId,
    pub instance: Instance,
    /// The player and the agents are there. Not all values change at the same time: this can be false for a moment after
    /// `instance` says that loading is over.
    // GWA2.au3: WaitMapLoading
    pub loaded: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Vanquish {
    pub killed: u32,
    pub left: u32,
}

/// Faction points of the character, and how many it can hold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Factions {
    pub kurzick: u32,
    pub kurzick_max: u32,
    pub luxon: u32,
    pub luxon_max: u32,
}

/// Side in the war of Cantha.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faction {
    Luxon,
    Kurzick,
}

/// Number of a game client: the process ID of a real one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClientId(pub u32);

/// A game client that is running.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientInfo {
    pub id: ClientId,
    /// `None` when nobody is logged in, or it could not be read.
    pub character: Option<String>,
}

/// How the user logs in to a game that is started from here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Login {
    /// As the game does it by itself.
    Normal,
    /// With an ArenaNet account, also in a copy of the game from Steam.
    Portal,
    /// With the account that is signed in to Steam, which has to run.
    Steam,
}

/// Finds and opens game clients. The window uses this for the real and for the simulated game.
pub trait Clients: Send {
    fn list(&self) -> Result<Vec<ClientInfo>>;

    /// Fails for a client that the AutoIt version has modified.
    fn open(&self, id: ClientId) -> Result<Box<dyn Game>>;

    /// Starts the game with this program, next to the clients that run. Takes a few seconds. Nobody is logged in then.
    fn start(&self, _program: &Path, _login: Login) -> Result<ClientId> {
        Err(crate::Error::Refused(
            "only the real game can be started".into(),
        ))
    }

    /// Lets the button of the client in the taskbar blink until the user looks at the client. Nothing if that is so already, or if
    /// there is no such button.
    fn flash(&self, _id: ClientId) -> Result<()> {
        Ok(())
    }
}

/// Something that can be played. It gets a client in any state, and brings the character to where it starts itself.
pub trait Bot: Send {
    /// One run. Ends with [`crate::Error::Stopped`] soon after the user pressed stop.
    fn run(&self, session: &Session) -> Result<()>;
}
