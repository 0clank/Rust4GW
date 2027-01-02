//! Shared interfaces and types. The bottom of the workspace: this crate uses no other.
//!
//! - [`Game`] is one game client, real or simulated: it reads values and takes a [`Command`]. It never waits.
//! - [`Session`] is what everything above uses. It wraps a [`Game`] and handles stop, take over, waiting and messages in one
//!   place. Functions of `gw-api`, `gw-engine` and `gw-json` take a `&Session`.
//! - [`Control`] is the other end, held by the window: stop, take over, release.
//! - [`Clients`] lists the game clients and opens one, and [`Bot`] is something that can be played on it.

#![warn(clippy::disallowed_methods)]

pub mod agent;
pub mod build;
pub mod command;
pub mod control;
pub mod dialog;
pub mod error;
pub mod event;
pub mod fight;
pub mod game;
pub mod ids;
pub mod item;
pub mod math;
pub mod party;
pub mod position;
pub mod quest;
pub mod quick;
pub mod range;
pub mod session;
pub mod skill;
pub mod skill_details;
pub mod walkable;
pub mod world_map;

pub use agent::{Agent, AgentKind, Allegiance, Strike};
pub use build::{Build, HeroBehaviour, SkillBook, WeaponSet};
pub use command::{
    Command, Deal, Difficulty, District, ExactDistrict, Language, OnlineStatus, Region,
};
pub use control::Control;
pub use dialog::{
    Answer, DialogAnswers, DialogOffer, DialogWindow, Named, ShopEvent, ShopKind, ShopNews,
};
pub use error::{Error, Result};
pub use event::{Event, Level};
pub use fight::{FightMessage, FightNews, Told};
pub use game::{
    Bot, ClientId, ClientInfo, Clients, Faction, Factions, Game, Instance, Login, MapState,
    Vanquish,
};
pub use ids::{
    AgentId, AttributeId, BuffId, DialogId, HeroId, HeroIndex, ItemId, MapId, ModelId, Profession,
    QuestId, SkillId, SkillSlot, TitleId,
};
pub use item::{ActiveEffect, Bag, BagIndex, Gold, HeroItems, Item, Quote};
pub use party::{Member, Party, PartyHenchman, PartyHero};
pub use position::Position;
pub use quest::Quest;
pub use session::Session;
pub use skill::{Maintained, Skill, Skillbar, SkillbarSlot};
pub use skill_details::{SkillDetails, SkillScaling};
pub use walkable::{Edge, MOST_HEIGHTS, Trapezoid, Walkable, WalkableMark};
pub use world_map::{
    Anchor, AreaFlags, AreaInfo, AreaKind, Campaign, Completion, Continent, Explored, MAP_COUNT,
    MapEdges, MapSet, Square, WorldPoint, WorldRectangle,
};
