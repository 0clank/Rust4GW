//! Behaviour shared by all bots. Uses the game only through `gw-core`, and does not know whether it is real.
//!
//! - [`move_to`] goes to a point without fighting, [`walk_and_fight`] kills the foes on the way, and [`kill_foes`] those around
//!   the player. [`FightOptions`] says how, with the defaults of the original.
//! - [`tactics`] chooses the skills in a fight by rules, if [`FightOptions::rules`] has some for the player.
//! - [`Walker`] goes to far points around walls and over bridges. It finds the way on a [`pathing::WalkMap`].
//!   [`Walker::sweep`] searches the whole map for foes, without a list of points.
//! - [`Looter`] does the same as these, and also picks up what [`LootRules`] want and opens chests.
//! - [`manage_before_run`] and [`manage_mid_run`] identify, salvage, sell, buy and store what [`InventoryRules`] say, and
//!   [`plan`] only tells what would happen.
//! - [`follow`] plays a client at the side of another one of the user, and [`gather`] invites them into one party.
//! - [`RunLimit`] and [`WipeTracker`] are asked by the caller between two walks.
//!
//! What the original counts as a failure is an [`Error`](gw_core::Error). Everything else is an [`Ended`]: it says how it really
//! went. Values that cannot be read for a moment and lost commands end nothing, a map change always does.

#![warn(clippy::disallowed_methods)]

pub mod buying;
pub mod cinematics;
pub mod combat;
pub mod crafting;
pub mod farm;
pub mod inventory_rules;
pub mod inventory_run;
pub mod loot;
pub mod loot_rules;
pub mod movement;
pub mod pathing;
pub mod sorting;
pub mod stuck;
pub mod survival;
pub mod tactics;
pub mod talk;
pub mod targets;
pub mod together;
pub mod trade_town;
pub mod upgrades;
pub mod walker;
mod watch;
mod worth;

pub use buying::{Purchase, buy_material, take_from_storage};
pub use combat::{FightOptions, kill_foes, spread_heroes};
pub use crafting::{Crafted, Offer, Order, Recipe, craft_cheapest};
pub use inventory_rules::{InventoryRules, Permitted};
pub use inventory_run::{
    Clearing, InventoryOptions, manage_before_run, manage_mid_run, needs_kits, plan,
};
pub use loot::{Exceptions, Looter};
pub use loot_rules::LootRules;
pub use movement::{MoveOptions, move_to, walk_and_fight};
pub use sorting::sort_bags;
pub use stuck::RunLimit;
pub use survival::{WipeTracker, is_defeated_alive, is_party_wiped};
pub use talk::{Expect, Talk, Talked};
pub use targets::Leash;
pub use together::{Following, follow, gather};
pub use trade_town::TradeTown;
pub use walker::{
    Defend, Follow, GoOptions, GolemBomb, Guard, Hold, ItemFilter, Journey, KegBoss, MissionFoe,
    MissionGoal, MissionOpener, Sweep, Walker,
};

/// How a walk or a fight ended without failing.
///
/// The original calls all of these a success and goes on. A caller that wants to do the same can ignore the difference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use = "only `Done` means that the point was reached or the foes are dead"]
pub enum Ended {
    /// The point was reached, or no foe is left.
    Done,
    /// Given up after the time limit. The player is somewhere on the way, and foes may be left.
    TimeLimit,
    /// The player is on another map, or one is loading.
    MapChanged,
    /// The party was wiped in a fight on the way. Outside a fight this is [`gw_core::Error::PartyWiped`].
    PartyWiped,
}
