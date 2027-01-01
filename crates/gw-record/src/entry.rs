//! The lines of a recording.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One line. Agents have numbers, which mean somebody else on the next map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Milliseconds since the recording began.
    pub t: u64,
    #[serde(flatten)]
    pub what: What,
}

/// Points are in units of the game, health and energy in percent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum What {
    /// Always the first line.
    Start {
        format: String,
        version: u32,
        /// Milliseconds since 1970: recordings of several clients can be laid next to each other.
        clock: u64,
        /// The name of the bot. `None`: played by hand.
        bot: Option<String>,
        /// Its file.
        file: Option<String>,
        /// The version of this program, see `docs/versions.md`. Not in recordings from before there were any.
        program: Option<String>,
    },
    /// All agents before it are gone.
    Map {
        id: u32,
        name: Option<String>,
        explorable: bool,
        /// Milliseconds since the player came to it. `None` in older recordings, or if it could not be read.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        since: Option<u64>,
    },
    /// The player at place 0 and the own heroes, whenever something about them has changed.
    Party {
        hard_mode: bool,
        members: Vec<Playing>,
    },
    /// Somebody came into sight for the first time on this map.
    Seen {
        agent: u32,
        side: Side,
        /// The kind of a foe or NPC.
        model: u32,
        level: u8,
        profession: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        secondary: Option<String>,
        boss: bool,
    },
    /// The numbers of somebody, when they are seen for the first time and whenever one has changed.
    Stats {
        agent: u32,
        #[serde(flatten)]
        stats: Stats,
    },
    /// Somebody who fights, or one of the party, does something else with the body, such as an attack. Numbers as the game has
    /// them.
    Moves {
        agent: u32,
        state: u32,
        animation: u32,
    },
    /// The walkable ground of the map. Only if it is not known yet, because it is long.
    Ground(Ground),
    /// The server says that health was taken or given.
    Hit {
        /// Whose health it is, and who has done it.
        agent: u32,
        by: u32,
        /// Such as `damage`, `critical` or `armor_ignoring`, which can be a heal too. `None`: not known, only `id`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        id: u32,
        /// Of the most health of the one it belongs to. Below 0 is damage.
        part: f32,
        /// The same in points, if the most health is known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        points: Option<i32>,
        /// Milliseconds between the hit and this line.
        ago: u64,
    },
    /// Another message of the server about a fight, as it came.
    Told {
        agent: u32,
        /// Whom it was done to.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<u32>,
        /// Such as `attack_started`, `interrupted` or `knocked_down`. `None`: not known, only `id`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        id: u32,
        /// Such as a skill, or seconds. What it means depends on the message.
        value: f64,
        ago: u64,
    },
    /// Something was thrown at a place: an arrow, a spear, or what a skill or a wand throws.
    Projectile {
        agent: u32,
        x: i32,
        y: i32,
        /// Four numbers as the game has them. The second holds the seconds of the flight as an
        /// `f32`, the third goes with the skill or weapon.
        kind: [u32; 4],
        /// By an attack with the weapon, and not by a skill.
        attack: bool,
        ago: u64,
    },
    /// Something is shown at a place, such as where a skill for an area lands. Numbers as the game has them.
    EffectAt {
        agent: u32,
        x: i32,
        y: i32,
        p: u32,
        effect: u32,
        more: [u32; 2],
        ago: u64,
    },
    /// So many messages about fights were lost.
    Missed {
        messages: u32,
    },
    /// What the player wears and has in the weapon sets.
    Worn {
        items: Vec<Worn>,
    },
    /// What a hero wears and holds, as far as the game tells. `weapon` and `offhand` are the numbers of the items in its hands,
    /// which can be missing in `items`.
    HeroWorn {
        member: usize,
        weapon: Option<u32>,
        offhand: Option<u32>,
        items: Vec<Worn>,
    },
    /// What a foe holds and wears, as `HeroWorn`. Only for some of each kind on a map. The first one of a kind is there even if the
    /// game knows nothing about it.
    FoeHolds {
        agent: u32,
        weapon: Option<u32>,
        offhand: Option<u32>,
        items: Vec<Worn>,
    },
    /// Points of the character in the titles that make skills or fights stronger. Without those at 0.
    Titles {
        points: BTreeMap<String, u32>,
    },
    /// Of a member of the party, in percent. Below 0 is a death penalty.
    Morale {
        member: usize,
        percent: i32,
    },
    /// Where everybody is whose place, health or energy has changed: the party, and those who fight or are close to the player,
    /// at each look. All others once in a second.
    Places {
        all: Vec<Place>,
    },
    /// Out of sight.
    Gone {
        agents: Vec<u32>,
    },
    Died {
        agent: u32,
    },
    Revived {
        agent: u32,
    },
    /// Somebody has begun to use a skill. Those without a casting time can be missing.
    Casts {
        agent: u32,
        skill: u32,
        name: Option<String>,
    },
    /// A skill of the party recharges, so it was used up to its end, or interrupted.
    Recharges {
        agent: Option<u32>,
        /// Place in the party: 0 for the player.
        member: usize,
        slot: u8,
        skill: u32,
        name: Option<String>,
    },
    /// An item lies on the ground.
    Dropped {
        agent: u32,
        model: u32,
        /// Sword, material and so on, and the colour of its name, as the game has them.
        kind: u32,
        rarity: Option<u32>,
        quantity: u32,
        x: i32,
        y: i32,
        /// Who may pick it up. `None`: everyone.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        owner: Option<u32>,
        /// Damage, armor and upgrades, as in [`Worn`].
        #[serde(default, skip_serializing_if = "String::is_empty")]
        mods: String,
    },
    /// Foes of a vanquish: dead, and still left of those that the game has met. Not of the whole map at the start.
    Vanquish {
        killed: u32,
        left: u32,
    },
    /// The planes of the ground that nobody can step on, such as closed doors: all of them, whenever that changes. Without this
    /// line, none is closed.
    Doors {
        closed: Vec<u32>,
    },
    /// Adrenaline of the eight skills of somebody of the party, as the game counts it.
    Adrenaline {
        member: usize,
        points: [u32; 8],
    },
    /// What the player aims at.
    Target {
        agent: Option<u32>,
    },
    /// An effect on somebody of the party has begun or ended.
    Effect {
        member: usize,
        skill: u32,
        name: Option<String>,
        on: bool,
        /// Milliseconds it lasts in all, if the game says so.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lasts: Option<u64>,
    },
    /// The bot begins with one of its steps.
    Step {
        number: usize,
        total: usize,
        name: String,
    },
    Message {
        level: String,
        text: String,
    },
    /// An answer was sent to an NPC.
    Dialog {
        id: u32,
    },
    /// The name of an NPC, an animal or the first foe of a kind, in the language of the game.
    Name {
        agent: u32,
        #[serde(deserialize_with = "with_single_spaces")]
        name: String,
    },
    /// An NPC has opened its dialog window, or shows another page of it.
    Talk {
        agent: u32,
        /// The answer that led here. `None`: it is the first page.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        after: Option<u32>,
        /// `None` if it is not known.
        text: Option<String>,
        offers: Vec<Offer>,
    },
    /// An NPC has opened its shop, and this is in it.
    Shop {
        agent: u32,
        /// Such as `merchant` or `trader`.
        kind: String,
        /// How many wares the game has said that there are.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        counts: Vec<u32>,
        wares: Vec<Ware>,
    },
    /// A trader has named the price of one of its wares, to the player or a bot.
    Price {
        item: u32,
        price: u32,
    },
    /// The bot has opened a chest.
    Chest,
    /// The user has taken over from the bot, or given back.
    User {
        plays: bool,
    },
    /// Always the last line. It is missing if the program was closed.
    End {
        /// Why the run has failed. `None`: it has not.
        error: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// The player.
    Me,
    /// An own hero.
    Hero,
    /// Other players, their heroes and henchmen.
    Party,
    Foe,
    /// Spirits and pets.
    Spirit,
    Minion,
    Npc,
    /// That nobody owns. It fights only if somebody attacks it. Most can be tamed.
    Animal,
}

/// What the player can choose in a dialog.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub id: u32,
    pub text: Option<String>,
}

/// What an NPC sells or trades.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ware {
    /// Its number until the map changes.
    pub item: u32,
    pub model: u32,
    pub name: Option<String>,
    /// Sword, material and so on, as the game has it.
    pub kind: u32,
    /// What a merchant pays for one.
    pub value: u32,
    /// So many are sold at once: ten of a basic material.
    pub pieces: u32,
    /// Damage, armor and upgrades, as in [`Worn`].
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mods: String,
}

/// Somebody at one moment. Short names, because there are very many of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub a: u32,
    pub x: i32,
    pub y: i32,
    pub hp: u8,
    /// Only for the player and the own heroes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub en: Option<u8>,
    /// Hexed, enchanted, bleeding, dead and so on: bits as the game has them. Left out if there are none.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fx: u32,
    /// Knocked down. Left out if not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kd: bool,
    /// Points of health. Left out as long as the game does not know the most.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub h: u32,
    /// Way per second. Left out when standing.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub v: u32,
    /// Direction it looks in, in degrees from -180 to 180. 0 is the way of growing x, 90 that of growing y.
    #[serde(default)]
    pub r: i32,
    /// The level it stands on. Left out if it is the ground.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub p: u32,
    /// Fights, or is ready to. Left out if not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub f: bool,
}

impl Place {
    /// The game gives numbers far outside for somebody who has no place yet.
    pub(crate) fn is_on_map(&self) -> bool {
        const FAR_OUTSIDE: u32 = 1_000_000;
        self.x.unsigned_abs().max(self.y.unsigned_abs()) <= FAR_OUTSIDE
    }
}

fn is_zero(bits: &u32) -> bool {
    *bits == 0
}

fn is_no_rank(rank: &u8) -> bool {
    *rank == 0
}

/// Numbers of somebody that change seldom. 0 is what the game does not know (yet).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stats {
    pub max_health: u32,
    /// Only for the player and the own heroes, as is `energy_regeneration`.
    pub max_energy: u32,
    /// Seconds between two attacks, without anything that makes them faster.
    pub attack_time: f32,
    /// What the attack time is multiplied with.
    pub attack_factor: f32,
    /// Kind of the weapon, as the game has it.
    pub weapon: u32,
    /// As the game has it.
    pub health_regeneration: f32,
    pub energy_regeneration: f32,
    pub overcast: f32,
}

/// Walkable ground, as the game has it: pieces with walls on their left and right.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ground {
    /// Plane, then y, left and right of the upper side, then those of the lower side.
    pub pieces: Vec<(u32, [i32; 3], [i32; 3])>,
    /// Pieces between which one can walk, by their place in the list.
    pub links: Vec<(usize, usize)>,
    /// Ways to other maps.
    pub exits: Vec<(i32, i32)>,
    /// Of each piece. Empty if the game was not asked, or has not answered.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub heights: Vec<Heights>,
}

/// How high the ground of a piece is, at points in rows with the same distances: the first row is its upper side, the last one
/// its lower side, and each goes from the left wall to the right one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Heights {
    /// Points in each row.
    pub columns: usize,
    /// Row by row. More is higher. `null` where the game knows no ground.
    pub all: Vec<Option<i32>>,
}

/// An item that the player wears.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Worn {
    pub model: u32,
    /// Sword, shield, boots and so on, as the game has it.
    pub kind: u32,
    /// A bit for each weapon set it is in.
    pub sets: u32,
    /// Lowest and highest, for weapons.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage: Option<(u8, u8)>,
    /// Of a shield.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shield: Option<u8>,
    /// Rank of its attribute that it needs, 0 for none.
    #[serde(default, skip_serializing_if = "is_no_rank")]
    pub needs: u8,
    /// For this character, which makes weapons stronger. Recordings from before 2026-12-25 do not have it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub customised: bool,
    /// Runes, insignias, inscriptions and weapon upgrades that are known, by their names in the original.
    #[serde(default)]
    pub upgrades: Vec<String>,
    /// Damage, armor and upgrades: 4 bytes each, as the game has them.
    pub mods: String,
}

/// What a member of the party plays.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playing {
    /// 0 for the player, 1 to 7 for the heroes.
    pub member: usize,
    pub agent: Option<u32>,
    /// `None` for the player.
    pub hero: Option<String>,
    pub professions: Vec<String>,
    /// Ranks without runes.
    pub attributes: BTreeMap<String, u32>,
    /// Ranks with runes, headgear and whatever else raises them just now.
    #[serde(default)]
    pub with_runes: BTreeMap<String, u32>,
    /// IDs, 0 for an empty slot.
    pub skills: Vec<u32>,
    pub skill_names: Vec<Option<String>>,
}

/// The game has two spaces in some names, such as `Whyk  Steelshell`, and the wiki only one.
fn with_single_spaces<'de, D: serde::Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    let name = String::deserialize(from)?;
    Ok(name.split_whitespace().collect::<Vec<_>>().join(" "))
}
