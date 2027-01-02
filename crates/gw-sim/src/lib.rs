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
//! - **Commands** take effect one ping after they were sent, or after [`Scenario::commands_take`], and only if they are possible
//!   then. If not, the [`Sim::log`] says why: the sender is not told, as in the game.
//! - **Walking** in a straight line at a fixed speed. Obstacles are circles that only stop the player: it stands still at the
//!   edge until told to go elsewhere.
//! - **Walls:** a map can have a [`Ground`]. Then the player walks only on it and stands still at its walls, as at an obstacle.
//!   It changes planes at portals. Off the ground, as after a bad [`World::put_player`], it can walk anywhere until it is back.
//!   Without a `Ground`, all is open and there is nothing to read.
//! - **Fighting:** attacks and skills walk up to their target, then hit. Skills have activation, aftercast, recharge, energy
//!   and adrenaline.
//!   Moving or cancelling ends a skill that is being used; the energy is gone. Skills do damage, heal or revive.
//!   They can hit all foes around, leave a hex or an effect, and bring the player to the target.
//! - **Foes** notice the party within their range, or when hit, and wake their group. They attack whoever is nearest, and give
//!   up when everyone is far away. They can heal themselves and run away. Foes of different camps can fight each other too.
//! - **Heroes** follow, attack the called target, then that of the player, then the nearest foe that is awake. They heal and
//!   revive if they have a skill for it. Flagged heroes stay at their flag, even when the player is dead.
//! - **Summoning stones** call allies that fight along with their own skills, see [`Summons`]. They do not belong to the party.
//!   There can be only one summoning at a time, and Summoning Sickness keeps the player from the next one.
//! - **Fire:** a [`Stuff::torch`] burns for 30 s after [`Map::fire`] and lights [`Map::braziers`]. Only a [`Stuff::flame_staff`]
//!   burns a [`Map::web`], for spider webs and eggs.
//! - **Dying:** health is 0 a moment before the dead bit is set. Dead foes lie there for a while, then they are gone.
//! - **Defeat:** a while after everyone is dead or the player has resigned. Only then does going back to the outpost work.
//!   On a map with an active [`Map::shrine`], the party comes back to life at the nearest one instead, once all players are dead
//!   and no living hero could resurrect them. In hard mode not if everybody has the highest death penalty.
//! - **Map changes**, by travel and by walking into an exit. The map ID, the kind of map and the agents change one after
//!   another. Until all is there, the player, party, target, skill bars and vanquish cannot be read, and there are no agents.
//!   Agents get new IDs, foes are all back.
//! - **Challenges:** an outpost can have one, see [`Map::challenge`]. Entering it is a map change. It costs nothing.
//!   If the party or the mode has changed just before, the game cannot begin it: after a long loading screen the party is in the
//!   outpost again, in normal mode.
//! - **Missions** have goals, gates that open, foes that come later or again and again, and end when they are won or lost: see
//!   [`mission::Mission`].
//! - **Quests** are offered by whoever has something to say about them, have things to do and a marker, and give a reward, see
//!   [`quest::Task`].
//! - **NPCs** open a dialog when the player has walked up to them. Answers only count while it is open.
//! - **Teams and builds:** in outposts, unlocked heroes can be added up to the party limit of the map, and builds changed.
//!   Ranks cost attribute points, and a new second profession clears the attributes of the old one. Heroes do not use skills
//!   by themselves that are switched off. A skill that nobody had at the start does nothing.
//! - **Henchmen** can be hired where a map has them, see [`Map::henchman`]. They fight as heroes do, but take no orders other than
//!   the flag of the whole party, and nobody can read their skills.
//! - **Ground:** ice, water, gas and the like do something to those who are on it, see [`Map::ground_effect`].
//! - **Cinematics** stop everyone on the map until they end or are skipped. They cannot be skipped at once.
//! - **Items** lie on the ground, or in the slots of bags. Picking one up walks to it, and works only if it belongs to nobody
//!   else and there is room. Stacks go together. Using an item takes one piece away, and can give effects and morale.
//! - **Chests** need a lockpick, which is always used up. What falls out belongs to the player. The storage chest is open in
//!   every outpost.
//! - **Gold** can be moved in outposts, up to the most that the character and the storage chest hold.
//! - **Merchants and traders** trade while the player stands in front of them, and only at the right price. Kits wear out, and
//!   salvaging takes one piece.
//! - **Skill trainers** teach for a skill point and gold, if the scenario has a [`Scenario::skill_book`]. What is not in it stays
//!   off the bar of the player.
//! - **Effects** end after their time and on another map.
//! - **Morale:** each death costs 15%, apart from those soon after a resurrection. It changes the maximum health and energy of those
//!   with a [`fight::Fighter`], but not what comes from equipment. Dead foes give experience, split between the members who
//!   are near, and 75 take off 1% of a death penalty. An outpost takes off all.
//! - **Levels** come from experience, with their skill point, attribute points and health, if the scenario has a [`Scenario::grows`].
//!   That also works out how the party fights with what it has learned and wears since the last map.
//! - **Maintained enchantments** stay until they are ended, or until one of the two dies. They change nothing and cost no energy.
//! - **World map:** walking on a map with [`Map::on_world_map`] uncovers the squares around the player. An area counts as vanquished
//!   once its last foe is dead in hard mode, and an outpost as unlocked from the start, or from the first visit if it is
//!   [`Scenario::locked`].
//! - **Faction points** are taken by an NPC with [`Npc::takes`], 5000 at a time.
//! - **Sight:** foes and NPCs further away than the compass shows are not in the list of agents.
//! - **Fights by the rules of the game**, for those who have a [`fight::Fighter`] and skills with [`fight::Deed`]s: armor, energy,
//!   conditions, hexes, enchantments, interrupts, blocking, and spirits that attack and protect, and minions of the party. Foes use skills and choose
//!   whom to attack as often as in recordings. Chance is the same for the same [`Scenario::seed`].
//!
//! # What is not
//!
//! - The real numbers. Damage, health and all times except the speed of walking are made up and can be set. Skills made with
//!   [`SimSkill::real`] have the costs and times of the game, see [`skills`], but only do what they are told here.
//! - Finding a way, hills, and heroes or foes getting stuck: they walk through walls. Sliding along an obstacle.
//! - Without a [`fight::Fighter`]: what hexes and enchantments do, conditions, interrupts and what spirits do. With one:
//!   how long arrows and spells fly, except what spirits shoot, and minions of foes or without a master.
//! - Knock-downs, weapon ranges by type.
//! - Pets and other players. What effects change without a `Fighter`.
//! - What items can be equipped, and which bag takes them.
//! - Without a [`fight::Fighter`]: what a death penalty and morale do to health and energy. They are counted, and stop shrines.
//! - What a title, a weapon set and the behaviour of a hero change. [`World`] only tells what was chosen.
//! - Which skills and second professions are unlocked: all are.
//! - Districts: travelling to the outpost one is in loads it again.

#![warn(clippy::disallowed_methods)]

mod clients;
pub mod demo;
pub mod fight;
mod generated;
mod ground;
pub mod mission;
mod noted;
pub mod quest;
mod scenario;
mod sides;
mod sim;
pub mod skills;
mod stuff;
mod summons;
mod unit;
mod world;

pub use clients::SimClients;
pub use ground::{Ground, Terrain};
pub use scenario::{
    Character, Craft, Effect, Flight, Foe, FormFor, Map, MapAlly, Moves, Npc, Scenario, SimSkill,
};
pub use sim::Sim;
pub use stuff::Stuff;
pub use summons::{CalledAlly, Summoned, Summons};
pub use world::{
    ByArrows, Entry, Figure, GroundEffect, GroundFor, Happened, HasOn, LeftBehind, Lost, OnBar,
    Sheet, TICK, Value, Who, World,
};

use std::time::Duration;

/// Milliseconds, short to write in scenarios.
pub const fn ms(time: u64) -> Duration {
    Duration::from_millis(time)
}
