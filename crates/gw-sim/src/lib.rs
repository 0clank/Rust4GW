//! A simulated game, for tests and for running the window without Guild Wars. It tests decisions and does not copy the game.
//!
//! A [`Scenario`] says what there is, [`Sim`] is the running game. Tests put it into a [`gw_core::Session`] and keep their own
//! handle to it, to look at the [`Sim::log`] or to make something happen:
//!
//! ```
//! use gw_core::{Command, Control, HeroId, MapId, Position, Session};
//! use gw_sim::{Character, Foe, Happened, Map, Scenario, SimSkill, ms};
//!
//! let field = Map::explorable(MapId(2), Position::new(0.0, 0.0)).foe(Foe::at(1_500.0, 0.0));
//! let sim = Scenario::new(field)
//!     .player(Character::new().skill(SimSkill::damage(100, 80)))
//!     .hero(HeroId(25), Character::new().skill(SimSkill::revive(791)))
//!     .at(ms(2_000), |world| world.kill_player())
//!     .start();
//! sim.world(|world| world.lose_next(1));
//!
//! let session = Session::new(&sim, Control::new(), 1, |_| {});
//! session.send(Command::Move(Position::new(1_000.0, 0.0)))?; // Lost
//! session.sleep(ms(20_000))?;
//! let player = session.player_id()?;
//! assert!(sim.log().iter().any(|entry| entry.what == Happened::Revived(player)));
//! # Ok::<(), gw_core::Error>(())
//! ```
//!
//! # Time
//!
//! Time only passes in [`gw_core::Game::sleep`], in steps of [`TICK`], so the same scenario always plays the same way. The
//! exception is [`Scenario::start_in_real_time`], for the window. A loop that never ends can be ended with
//! `.at(ms(600_000), |world| world.close_client())`; one that never sleeps cannot.
//!
//! # What is simulated
//!
//! - **Commands** take effect one ping after they were sent, and only if they are possible then. If not, the [`Sim::log`] says
//!   why: the sender is not told, as in the game.
//! - **Walking** in a straight line at a fixed speed. Obstacles are circles that only stop the player: it stands still at the
//!   edge until told to go elsewhere.
//! - **Fighting:** attacks and skills walk up to their target, then hit. Skills have activation, aftercast, recharge and energy.
//!   Moving or cancelling ends a skill that is being used; the energy is gone. Skills do damage, heal or revive.
//! - **Foes** notice the party within their range, or when hit, and wake their group. They attack whoever is nearest, and give
//!   up when everyone is far away. They can heal themselves and run away.
//! - **Heroes** follow, attack the called target, then that of the player, then the nearest foe that is awake. They heal and
//!   revive if they have a skill for it. Flagged heroes stay at their flag, even when the player is dead.
//! - **Dying:** health is 0 a moment before the dead bit is set. Dead foes lie there for a while, then they are gone.
//! - **Defeat:** a while after everyone is dead or the player has resigned. Only then does going back to the outpost work.
//! - **Map changes**, by travel and by walking into an exit. The map ID, the kind of map and the agents change one after
//!   another. Until all is there, the player, party, target, skill bars and vanquish cannot be read, and there are no agents.
//!   Agents get new IDs, foes are all back.
//! - **NPCs** open a dialog when the player has walked up to them. Answers only count while it is open.
//! - **Teams and builds:** in outposts, unlocked heroes can be added up to the party limit of the map, and builds changed.
//!   Ranks cost attribute points, and a new second profession clears the attributes of the old one. Heroes do not use skills
//!   by themselves that are switched off. A skill that nobody had at the start does nothing.
//! - **Sight:** foes and NPCs further away than the compass shows are not in the list of agents.
//!
//! # What is not
//!
//! - The real numbers. Damage, health and all times except the speed of walking are made up and can be set.
//! - Finding a way, hills, and heroes or foes getting stuck. Sliding along an obstacle.
//! - Conditions, hexes, enchantments, knock-downs, interrupts, adrenaline, morale, weapon ranges by type, skills that hit
//!   several.
//! - Spirits, minions, pets, henchmen, other players, items, chests, gold, quests.
//! - What a title, a weapon set and the behaviour of a hero change. [`World`] only tells what was chosen.
//! - Which skills and second professions are unlocked: all are.
//! - Resurrection shrines: a dead party is always defeated, in normal mode too.
//! - Districts: travelling to the outpost one is in loads it again.

mod clients;
pub mod demo;
mod scenario;
mod sim;
mod unit;
mod world;

pub use clients::SimClients;
pub use scenario::{Character, Effect, Foe, Map, Npc, Scenario, SimSkill};
pub use sim::Sim;
pub use world::{Entry, Happened, TICK, Value, World};

use std::time::Duration;

/// Milliseconds, short to write in scenarios.
pub const fn ms(time: u64) -> Duration {
    Duration::from_millis(time)
}
