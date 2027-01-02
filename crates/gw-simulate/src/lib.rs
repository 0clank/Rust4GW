//! Plays a vanquish without the game, with everything that the database knows about the map, its foes and the party. `mcp simulate` starts it
//! on the computer, and `tools/web-simulation` in the browser.

#![warn(clippy::disallowed_methods)]

mod bonuses;
mod boss_skills;
mod builds;
pub mod campaign;
mod camps;
mod caster_skills;
mod changed_skills;
mod compared_skills;
mod coverage;
mod creature_skills;
mod details;
mod eagerness;
mod effects;
mod events;
mod farms;
mod few_effects;
pub mod fight;
mod film;
mod fingerprint;
mod gear;
mod ground;
mod journey;
mod last_effects;
mod minions;
mod mission_skills;
mod missions;
mod modes;
mod more_effects;
mod patrols;
mod pets;
mod playable;
mod player_skills;
mod portals;
mod poses;
mod prepares;
mod rare_effects;
mod running;
mod shrines;
mod single_skills;
mod skills_of_healers;
mod statistics;
mod summons;
mod team;
mod ways;
mod weapon_fighters;
mod weapons;
mod words;

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::Builder;
use std::time::{Duration, SystemTime};

use gw_api::travel::Districts;
use gw_core::{
    AgentId, AttributeId, Bot as _, Control, Difficulty, Edge, Event, HeroId, MapId, ModelId,
    Position, Profession, Session, SkillId, TitleId, Trapezoid, Walkable, range,
};
use gw_data::connections::{self, Connection};
use gw_engine::tactics::RuleBook;
use gw_json::{Choices, JsonBot, read_file};
use gw_record::Worn;
use gw_record::world::{
    self, Amount, Basics, Consumable, Counts, Habits, Kind, KnownKind, Numbers, Pets, SeenArmor,
    SeenBuild, Skill,
};
use gw_sim::fight::{
    Attributes, DamageKind, Deed, Does, Fighter, Gives, MoreArmor, Piece, SkillKind, Stay, To,
    Which, While,
};
use gw_sim::mission::Mission;
use gw_sim::{
    Character, Foe, Ground, GroundEffect, Happened, Map, MapAlly, Moves, Npc, Scenario, SimSkill,
    Stuff, Summoned, Terrain, Who, skills,
};

use builds::Skills;
use camps::Camp;
use fingerprint::Fingerprint;
use gear::{Gear, Wearer};
use journey::Journey;
use team::Team;

type Answer<T> = Result<T, String>;

/// Who comes because of a skill, and of which level in hard mode.
// https://wiki.guildwars.com/wiki/Metamorphosis and https://wiki.guildwars.com/wiki/Flame_Call
const OTHERS: [(&str, &str, u8); 5] = [
    (creature_skills::METAMORPHOSIS, "Krait Devouss", 26),
    (creature_skills::METAMORPHOSIS, "Krait Necross", 26),
    (creature_skills::METAMORPHOSIS, "Krait Hypnoss", 26),
    (creature_skills::METAMORPHOSIS, "Krait Arcanoss", 26),
    (creature_skills::FLAME_CALL, "Charr Hunter Beast", 30),
];

const BOT: &str = "bots/auto/auto_vanquish.json";
/// A fight is over when nobody was hit for so long. The numbers of recordings go by the same rule.
const CALM: Duration = Duration::from_secs(8);
/// So often it is looked how far the player has gone.
const LOOK: Duration = Duration::from_millis(500);
/// Nobody walks faster than this in a second, with room to spare.
const FASTEST: f32 = 1_000.0;
/// Of simulated time.
const LONGEST: Duration = Duration::from_secs(4 * 3_600);
/// Until a command of the bot takes effect. In recordings its first skill in front of new foes came without an attack before it in 57% of
/// 140 cases, because the attack that it had sent 0.15 s earlier still found the foe out of range. With 0.05 s it was 25%. The time from an
/// attack to the skill that the bot sent one pause later had a spread of 0.022 s, no matter whether it was one pause or two.
const COMMANDS_TAKE: (Duration, Duration) = (Duration::from_millis(0), Duration::from_millis(50));
/// The bot sleeps in steps of 0.05 s, and each lasts up to this much longer. Its shortest pause, 0.1 s and the ping, took 0.153 s in the middle
/// of 1,900 recorded ones, and 30 of them on end 4.63 s instead of 4.5 s.
const SLEEPS_LONGER: Duration = Duration::from_millis(3);
/// The game shows a little late that a skill is ready. At each length from 1.9 to 4.6 s the next Channeled Strike of the player began 0.02 to
/// 0.04 s later in 1,100 recordings of two on end than without this.
const SHOWS_READY_AFTER: Duration = Duration::from_millis(30);
/// The ping is not always the same. After 4.5 s of pauses of the bot its next skill began anywhere within 0.15 s, 720 times recorded. With a
/// ping that never changes most of them began within 0.05 s.
const PING_VARIES: Duration = Duration::from_millis(5);
const HEROES: usize = 3;
/// More than anybody can use on a map: one every 10 minutes.
const STONES: u32 = 25;
/// https://wiki.guildwars.com/wiki/Empowering_Feast: "for 30 minutes"
const FEAST: &str = "EMPOWERING_FEAST";
const FEAST_LASTS: Duration = Duration::from_secs(30 * 60);
/// A full stack, more than anybody needs.
const FEASTS: u32 = 250;
const LEVEL_OF_PLAYER: u8 = 20;
/// The effects of what the party of the recordings had used. Those that are not for the whole party the player only has as long as it
/// lives, and the bot gives them back with the next feast.
// The numbers are in the table consumable
const USED: [u32; 9] = [2520, 2521, 2522, 1934, 1945, 2604, 2605, 2649, 3174];
/// With consumables. For builds from the database, which does not have it. In recordings the player had 70 to 72, and heroes 40 to 54.
const ENERGY_OF_PLAYER: u32 = 70;
const ENERGY_OF_HERO: u32 = 52;
/// Rank of an attribute of a foe in hard mode that nobody knows: https://guildwars.fandom.com/wiki/Hard_mode says 19 or 20, and most
/// of those that the other wiki lists are 20. The Divine Favor of one recorded monk fits 12 better.
const RANK_OF_FOE: u32 = 20;
/// The same below this level. The damage of skills of 17 recorded kinds at the levels 22 to 24 fits 18 to 20, and in the middle 19.
/// That of 27 kinds at level 26 mostly fits 20.
const RANK_OF_LOW_FOE: u32 = 19;
const HIGHER_RANK_FROM: u8 = 25;
/// These are 16 for most foes in hard mode: 41 of 57 ranks that the wiki has for them are, and only seven 20. All recorded heals of
/// monks and with Healing Signet fit it too. And with that rank in Energy Storage a Jade Brotherhood Mage has 131 energy, where a recorded
/// Energy Surge showed 132.
const LOWER_RANK_OF_FOE: u32 = 16;
const LOWER_RANKS: [&str; 6] = [
    bonuses::ENERGY_STORAGE,
    bonuses::DIVINE_FAVOR,
    bonuses::EXPERTISE,
    "Healing Prayers",
    "Protection Prayers",
    "Tactics",
];
/// So many of a kind have to die in the recordings before a skill that none of them used counts as one they do not use. Of
/// the 19 kinds with more in the database, 15 had shown everything that the wiki lists, apart from Turtle Shell, which is no
/// skill to use. The others keep some to themselves, such as Frenzy.
const WELL_KNOWN: u32 = 10;
/// Fewer uses for each of them that died, and only that part of its kind has the skill at all. The wiki lists it, but 67 recorded
/// Outcast Warriors used "Charge!" once and 32 Stone Scale Kirin Tainted Flesh once. Simulated ones used all ten such skills of
/// twenty maps 12 times as often as recorded, and those with more uses about as often.
const HARDLY_USED: f32 = 0.1;
/// Foes up to this level do not begin fights. In hard mode the same kinds have a higher level, and recorded ones attacked first.
// https://wiki.guildwars.com/wiki/Passive_foe
const PASSIVE_UP_TO: u8 = 2;
/// The army of the Afflicted and the Shiro'ken, who attack minions less than others. Seen in recordings of six maps.
const LEAVE_MINIONS: &str = "Shiro's army";
/// Longer than any fight. A morale boost ends it.
const NEVER: Duration = Duration::from_secs(1_000_000);
/// https://wiki.guildwars.com/wiki/Movement has no number. Recorded of players, heroes and most foes, without what makes them faster.
const SPEED: f32 = 288.0;
/// A hidden foe that came while the player was farther away than this did not wait below the ground. Others came out up to 1,601 from the
/// player, see `COMES_OUT` of the simulated game.
const COMES_FROM_AFAR: f32 = 1_601.0;
/// On these maps foes with such a name run to the place that they come for. https://wiki.guildwars.com/wiki/Song_and_Stone: Luxons
/// "rush towards" the Stone Singers in Arborstone, as most of the recorded ones did. Recorded mantids, Snow Wurms and others stood still.
const RUSH: [(MapId, &str); 1] = [(MapId(244), "Luxon ")];
/// That of foes on patrol. Three of four kinds in the database walk as fast.
const PATROL_SPEED: f32 = 100.0;
/// Foes that run have at least this speed in hard mode, and those on patrol the other. The slowest known kinds have 266 and 80.
const SLOWEST_RUN: f32 = 250.0;
const SLOWEST_PATROL: f32 = 75.0;
/// Nobody who only walks is faster in hard mode, and a group was seen running at least so often before it counts as one that always
/// runs on its patrol. Fewer looks can be foes that only catch up with the others.
const WALKING: f32 = 250.0;
const RUNS_IN_LOOKS: u32 = 5;

/// The rank of a foe that is not in the database.
fn usual_rank(attribute: &str, profession: Option<Profession>, level: u8, is_hard: bool) -> u32 {
    let is_own = profession.is_some_and(|it| bonuses::primary_of(it) == attribute);
    match attribute {
        _ if bonuses::is_primary(attribute) && !is_own => 0,
        _ if !is_hard => modes::usual_rank_in_normal_mode(level),
        _ if LOWER_RANKS.contains(&attribute) => LOWER_RANK_OF_FOE,
        _ if level < HIGHER_RANK_FROM => RANK_OF_LOW_FOE,
        _ => RANK_OF_FOE,
    }
}

/// How fast a foe casts.
fn casting(fighter: Fighter, is_strong_boss: bool, is_hard: bool) -> Fighter {
    if is_strong_boss {
        fighter.casts_in(CASTS_OF_BOSSES)
    } else if is_hard {
        fighter.long_casts_in(LONG_CAST, LONG_CASTS_IN_HARD_MODE)
    } else {
        fighter
    }
}

/// Whether this one of a kind has a skill that others of it used in the recordings. See [`HARDLY_USED`].
fn uses_it(stats: &[&Numbers], id: u32, number: usize) -> bool {
    let died: u32 = stats.iter().map(|it| it.died).sum();
    let times = stats.iter().filter_map(|it| it.skills.get(&id));
    let times: u32 = times.map(|it| it.times).sum();
    let part = times as f32 / died.max(1) as f32;
    died < WELL_KNOWN || part >= HARDLY_USED || ((number % 1_000) as f32) < part * 1_000.0
}

/// Whether bosses hit twice as hard and are faster with their skills.
// https://wiki.guildwars.com/wiki/Boss: not in Prophecies
fn are_bosses_strong(map: MapId, places: &[String]) -> bool {
    !places.iter().any(|it| it == "Prophecies") && !MAPS_OF_USUAL_BOSSES.contains(&map.0)
}

/// In hard mode. Measured: the time between two attacks is mostly multiplied with 0.67, and foes used Pain, Wanderlust, Water
/// Attunement and Vapor Blade again after about 0.67 of the time that the wiki says.
const ATTACKS_FASTER_IN_HARD_MODE: u32 = 50;
/// https://wiki.guildwars.com/wiki/Speed_boost: "33-50% faster than normal". Recorded: 383 of most kinds, whose own speed is 288, and 133
/// of 100 on patrol.
const MOVES_FASTER_IN_HARD_MODE: u32 = 33;
const RECHARGES_IN_HARD_MODE: f32 = 0.67;
/// Long skills take less time in hard mode: https://wiki.guildwars.com/wiki/Hard_mode. That says 2 seconds or more, but foes took the
/// full time for all of about 540 recorded ones of 2 seconds, as Kindle Arrows, Deathly Swarm, Spirit Rift and Blood Drinker. Those of
/// 3, 4 and 8 seconds took 2.01, 2.68 and 5.36.
const LONG_CASTS_IN_HARD_MODE: f32 = 0.67;
const LONG_CAST: Duration = Duration::from_secs(3);
/// Bosses need half the time to cast: https://wiki-en.guildwars.com/wiki/Boss. All of about 60 recorded ones did, but for those of
/// three maps.
const CASTS_OF_BOSSES: f32 = 0.5;
/// Panjiang Peninsula, Kinya Province and Sunqua Vale. Their ten recorded bosses took the full time for their skills and hit as hard as
/// other foes, such as with Oppressive Gaze for 37 instead of 74. Nobody knows why. It does not go by their level.
const MAPS_OF_USUAL_BOSSES: [u32; 3] = [235, 236, 238];
/// Also from that page, for bosses of Factions, Nightfall and Eye of the North. It does not say if this comes on top of
/// [`RECHARGES_IN_HARD_MODE`], so it replaces it. Recorded bosses took as long as other foes.
const RECHARGES_OF_BOSSES: f32 = 0.5;
/// So much more energy foes have in hard mode. https://wiki.guildwars.com/wiki/Spirit has it only for spirits: 41 instead of 31. This is what
/// makes 27 of the 20 points of a warrior, see [`energy_of_foe`].
const ENERGY_IN_HARD_MODE: f32 = 4.0 / 3.0;
/// Foes get this many arrows of energy more than characters: https://wiki.guildwars.com/wiki/Energy
const MORE_ENERGY_OF_FOES: f32 = 1.0;
/// Attacks of foes count so much of the armor less. Found by a player: https://wiki.guildwars.com/wiki/User:Praise/Hostile_NPC_Damage
/// In recordings of four maps, attacks of elementalists with wands and without Union took mostly 9 to 14 from the player. With this it
/// is 10 to 14, and without it 7 to 10. It is not so for claws, teeth and the like: each critical hit of Leviathan Mouths took 40 from
/// spirits of level 14 and 36 from those of level 15, as 28 damage at rank 20 does without it. See also [`weapons`].
const ARMOR_IGNORED_BY_FOES: u32 = 20;
/// How often a foe drops something for the party that the bot picks up, and something that it leaves.
// https://wiki.guildwars.com/wiki/Loot_scaling has no number. In ten recordings 29.6% of 812 foes dropped something for the player of
// a party of four, and 17.8% of 1,040 for one of six, which is 1.1 for the whole party in both. The bot picked up 76% of it
const DROPS_WANTED: f32 = 0.84;
const DROPS_UNWANTED: f32 = 0.26;
const GOLD_OF_FOE: u32 = 50;
/// A white staff, which the loot settings leave.
const STAFF: ModelId = ModelId(735);
const KIND_OF_STAFF: u32 = 26;
const WHITE: u32 = 2621;
/// A hero who used a skill less than once in so many seconds of fights had it switched off most of the time,
const SELDOM: f64 = 200.0;
/// but not if it does one of these. Heroes use that only for somebody who needs it, see https://wiki.guildwars.com/wiki/Shatter_Hex and
/// https://wiki.guildwars.com/wiki/%22Fall_Back!%22, and the longer the way between the fights is, the more seldom in fights.
const FOR_SOMEBODY_WHO_NEEDS_IT: [&str; 3] = ["resurrect", "remove_hex", "faster_move"];

/// What skills go by that no other skill can change.
const FIXED_RANKS: [&str; 8] = [
    effects::HALF_THE_LEVEL,
    "Allegiance rank",
    "Asura rank",
    "Deldrimor rank",
    "Ebon Vanguard rank",
    "Lightbringer rank",
    "Norn rank",
    "Sunspear rank",
];

/// No skill to use: whoever has it explodes when it dies.
const SOUL_EXPLOSION: &str = "Afflicted Soul Explosion";
const AFFLICTED: &str = "Afflicted";

pub use coverage::report;
pub use playable::maps;

pub struct Options {
    map: String,
    runs: u64,
    seed: u64,
    /// A recording whose party plays.
    team: Option<PathBuf>,
    /// A folder for a file with everything that happens, for each run.
    events: Option<PathBuf>,
    /// What the whole party has on from the start, see [`Loader::given`].
    with: Vec<String>,
    /// The JSON file of the bot, if not Auto Vanquish.
    bot: Option<PathBuf>,
    /// Without the rules of the folder `skills`, the player uses its skills from 1 to 8, as bots in Python do in a sweep.
    in_order: bool,
    /// Summoning stones that the player carries, by the names of the items.
    stones: Vec<String>,
    /// A file with a party that somebody has put together, see [`team`].
    party: Option<PathBuf>,
    /// Prints the statistics of each run as a line of JSON as soon as it is over.
    json: bool,
    /// Together with that, also a line of JSON with where everybody was, see [`film`].
    film: bool,
    /// Normal mode instead of hard mode.
    normal: bool,
    /// Foes die at the first hit and hurt nobody, to see only how the bot walks.
    harmless: bool,
    /// The bot does not know where recordings show foes, as on a map that nobody has recorded.
    is_new: bool,
    /// Tells one number for everything that happens in each run, see [`fingerprint`].
    fingerprint: bool,
}

impl Options {
    pub fn read(mut arguments: impl Iterator<Item = String>) -> Option<Self> {
        let mut options = Self {
            map: arguments.next()?,
            runs: 1,
            seed: 0,
            team: None,
            events: None,
            with: Vec::new(),
            bot: None,
            in_order: false,
            stones: Vec::new(),
            party: None,
            json: false,
            film: false,
            normal: false,
            harmless: false,
            is_new: false,
            fingerprint: false,
        };
        while let Some(argument) = arguments.next() {
            if argument == "--team" {
                options.team = Some(arguments.next()?.into());
                continue;
            }
            if argument == "--events" {
                options.events = Some(arguments.next()?.into());
                continue;
            }
            if argument == "--bot" {
                options.bot = Some(arguments.next()?.into());
                continue;
            }
            if argument == "--skills-in-order" {
                options.in_order = true;
                continue;
            }
            if argument == "--party" {
                options.party = Some(arguments.next()?.into());
                continue;
            }
            if argument == "--json" {
                options.json = true;
                continue;
            }
            if argument == "--film" {
                options.film = true;
                continue;
            }
            if argument == "--normal" {
                options.normal = true;
                continue;
            }
            if argument == "--harmless" {
                options.harmless = true;
                continue;
            }
            if argument == "--new-map" {
                options.is_new = true;
                continue;
            }
            if argument == "--fingerprint" {
                options.fingerprint = true;
                continue;
            }
            if argument == "--with" {
                options.with.push(arguments.next()?);
                continue;
            }
            if argument == "--stone" {
                options.stones.push(arguments.next()?);
                continue;
            }
            let number = arguments.next()?.parse().ok()?;
            match argument.as_str() {
                "--runs" if number > 0 => options.runs = number,
                "--seed" => options.seed = number,
                _ => return None,
            }
        }
        Some(options)
    }
}

const UNTIL_DEAD: Duration = Duration::from_secs(2);

/// Runs of different versions cannot be compared, see `docs/versions.md`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn run(home: &Path, options: &Options) -> Answer<String> {
    let farm = farms::named(home, &options.map)?;
    let id = match (&farm, missions::named(home, &options.map)?) {
        (Some(farm), _) => farm.way.legs[0].map,
        (None, Some(mission)) => mission,
        (None, None) => gw_data::maps::by_text(&options.map, SystemTime::now())
            .ok_or_else(|| format!("there is no map {:?}", options.map))?,
    };
    let chosen = options.party.as_deref().map(Team::read).transpose()?;
    if let Some(team) = &chosen {
        team.check_size(id)?;
    }
    let chosen_bot = options.bot.as_ref().or(farm.as_ref().map(|it| &it.file));
    let bot_file = |usual: &str| {
        let bot = home.join(chosen_bot.map_or(Path::new(usual), PathBuf::as_path));
        read_file(&bot, SystemTime::now()).map_err(|it| format!("{it:?}"))
    };
    let database = world::keep_open(home)?;
    let mut loader = Loader::new(home)?;
    loader.is_hard = !options.normal;
    let mode = match options.normal {
        true => Difficulty::Normal,
        false => Difficulty::Hard,
    };
    let came_in = match &options.team {
        Some(recording) => world::came_in_at(recording, id.0)?,
        None => None,
    };
    let chosen_file = chosen_bot.map(|_| bot_file(BOT)).transpose()?;
    let way = chosen_file.as_ref().and_then(farms::Way::of);
    let way = way.filter(|way| way.legs[0].map == id);
    loader.comes_from = way.as_ref().map(|way| way.from);
    let map = loader.map(id, came_in)?;
    let mut maps = vec![map];
    let legs = way.iter().flat_map(|way| way.legs.windows(2));
    for (from, to) in legs.map(|pair| (pair[0].map, pair[1].map)) {
        if connections::exits(from).all(|exit| exit.to != to) {
            let [from, to] = [from, to].map(map_name);
            return Err(format!("no exit of {from} leads to {to}"));
        }
        if maps.iter().any(|map| map.id == to) {
            continue;
        }
        loader.comes_from = Some(from);
        let next = loader.map(to, None)?;
        if let Some((told, _)) = &next.mission {
            return Err(format!("nobody can walk into the mission {}", told.name));
        }
        maps.push(next);
    }
    connect(&mut maps);
    if options.harmless {
        for map in &mut maps {
            let foes = std::mem::take(&mut map.foes);
            map.foes = foes.into_iter().map(Foe::harmless).collect();
        }
    }
    let map = &maps[0];
    let mut party = match &chosen {
        Some(team) => loader.chosen_party(team)?,
        None => loader.party(options.team.as_deref())?,
    };
    let table = Table::of(&loader)?;
    let given = options.with.iter().map(|name| loader.given(name));
    let given = given.collect::<Answer<Vec<_>>>()?;
    let stones = options.stones.iter();
    let stones = stones.chain(chosen.iter().flat_map(|team| &team.stones));
    let stones = stones.map(|name| loader.stones(name, STONES, LEVEL_OF_PLAYER));
    let stones = stones.collect::<Answer<Vec<_>>>()?;
    let ghost = match loader.needs_ghosts {
        true => Some(loader.given(mission_skills::GHOST)?),
        false => None,
    };
    drop(database);
    let size = 1 + party.1.len() as u32;
    let usual = map.mission.as_ref().map_or(BOT, |(told, _)| &told.bot);
    let file = chosen_file.map_or_else(|| bot_file(usual), Ok)?;
    if way.is_some() {
        farms::switch_off(&file, &mut party.1);
    }
    // As in the window. Without them, the skills would be used from 1 to 8
    let mut choices = Choices::new(Districts::Europe, mode);
    let problems = choices.read_skill_rules(&home.join("skills"));
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    let rules = choices.skill_rules.filter(|_| !options.in_order);
    let swaps = chosen.as_ref().map(Team::swaps).unwrap_or_default();
    let rules = rules.map(|it| Arc::new(RuleBook::clone(&it).with_swaps(swaps)));
    let names = loader.names_of_foes();
    if options.json {
        for map in &maps {
            println!("{}", statistics::map(home, map, loader.is_hard)?);
        }
    }
    let known_foes = match options.is_new {
        true => Arc::default(),
        false => Arc::new(world::places_of_foes(home)?),
    };

    let play = |seed: u64| -> Answer<(Run, Option<String>)> {
        let mut choices = Choices::new(Districts::Europe, mode);
        choices.skill_rules = rules.clone();
        choices.known_foes = known_foes.clone();
        choices.allowed.summoning_stone = !stones.is_empty();
        choices.allowed.feast = table.has_food();
        let bot = match &way {
            Some(_) => JsonBot::on_its_map(&file, choices),
            None => JsonBot::new(&file, choices),
        };
        let bot = bot.map_err(|it| format!("{it:?}"))?;
        let mut scenario = table.scenario(&maps, &party, !options.normal);
        if let Some((told, _)) = &map.mission {
            scenario = scenario.map(Map::outpost(told.leads_to, Position::default()));
        }
        for skill in &given {
            scenario = scenario.party_begins_with(skill.clone());
        }
        for stone in &stones {
            scenario = scenario.carries(stone.clone());
        }
        if let Some(ghost) = &ghost {
            scenario = scenario.ghost(ghost.clone());
        }
        let sim = scenario.seed(seed).start();
        sim.world(|world| world.after(LONGEST, |world| world.close_client()));
        let journey = Arc::new(Mutex::new(Journey::new(way.as_ref(), &maps)));
        let own = journey.clone();
        sim.world(|world| journey::follow(world, own));
        let seen = options.events.as_ref().map(|_| events::watch(&sim));
        let watched = options.json.then(|| {
            let sums = statistics::watch(&sim, seed, size, journey.clone());
            (sums, details::watch(&sim, size, journey.clone()))
        });
        let filmed = options.film.then(|| film::watch(&sim, journey.clone()));
        let stuck = Cell::new(0);
        let fingerprint = options.fingerprint.then(|| Fingerprint::watch(&sim));
        let session = Session::new(&sim, Control::new(), 1, |event| {
            if let Event::Message { text, .. } = &event
                && text.starts_with("Stuck at")
            {
                stuck.set(stuck.get() + 1);
            }
            if let (Event::Message { text, .. }, Some(fingerprint)) = (&event, &fingerprint) {
                fingerprint.says(text);
            }
            match (&event, &watched, &seen) {
                (Event::Step { number, .. }, Some((sums, _)), _) => {
                    statistics::begins(&sim, sums, *number);
                }
                (Event::Message { text, .. }, _, Some(seen)) => {
                    events::says(seen, sim.world(|world| world.now()), text);
                }
                _ => {}
            }
        });
        let ended = bot.run(&session);
        // Some bots stop as soon as the player has no health, a moment before it is dead
        if session
            .player()
            .is_ok_and(|me| me.has_no_health() && !me.is_dead())
        {
            let _ = session.sleep(UNTIL_DEAD);
        }
        let mut run = Run::read(&sim.log(), size);
        let journey = journey.lock().map_err(|error| error.to_string())?;
        (run.way, run.lasted) = journey.walked();
        run.stuck = stuck.get();
        if let (Some(folder), Some(seen)) = (&options.events, &seen) {
            events::write(&folder.join(format!("{seed}.jsonl")), seen, &sim.log())?;
        }
        let count = sim.world(|world| journey.count(world));
        (run.left, run.hidden) = (count.left as u32, count.hidden as u32);
        run.fingerprint = fingerprint.as_ref().map(|it| it.read(&sim));
        let error = ended.err().map(|error| error.to_string());
        if let Some((sums, all)) = &watched {
            let effects = maps.iter().flat_map(|map| &map.effects);
            let all = details::read(&sim, all, effects)?;
            let mission = map.mission.as_ref();
            let ended = statistics::Ended {
                mission: mission.map(|(told, _)| told.numbers(&run)),
                error: error.as_deref(),
            };
            println!(
                "{}",
                statistics::tell(&sim, sums, &journey, &run, ended, &names, &all)?
            );
        }
        if let (true, Some(filmed)) = (options.json, &filmed) {
            println!("{}", film::tell(&sim, filmed, seed, &names)?);
        }
        Ok((run, error))
    };
    let mut out = format!("Played by the bot of version {VERSION}\n");
    let mut runs = Vec::new();
    let seeds: Vec<u64> = (0..options.runs).map(|it| options.seed + it).collect();
    for result in all_at_once(&seeds, |seed| play(*seed)) {
        let (run, error) = result.ok_or("a run stopped with an error in the program")??;
        let _ = writeln!(out, "Run {}: {run}", runs.len() + 1);
        if let Some((told, _)) = &map.mission {
            let _ = writeln!(out, "  {}", told.result(&run));
        }
        if let Some(error) = error {
            let _ = writeln!(out, "  It ended with: {error}");
        }
        if let Some(fingerprint) = run.fingerprint {
            let _ = writeln!(out, "  Fingerprint: {fingerprint:016x}");
        }
        runs.push(run);
    }
    if options.json {
        return statistics::end(&loader.missing);
    }
    if runs.len() > 1 {
        let _ = writeln!(out, "On average: {}", Run::average(&runs));
        if let Some((told, _)) = &map.mission {
            let _ = writeln!(out, "{}", told.all(&runs));
        }
    }
    if let Some(last) = runs.last() {
        for (by, points) in &last.dealt {
            let who = match by {
                0 => "spirits, minions and allies".to_owned(),
                1 => "the player".to_owned(),
                hero => format!("hero {}", hero - 1),
            };
            let _ = writeln!(out, "Damage in the last run by {who}: {points:.0}");
        }
        out.push_str("Skills used in the last run:\n");
        for ((who, skill), times) in &last.skills {
            let name = skill_name(*skill);
            let of_people = map
                .mission
                .as_ref()
                .is_some_and(|(it, _)| it.is_of_people(name));
            let who = if of_people { "people" } else { *who };
            let _ = writeln!(out, "  {who}: {name} {times}");
        }
    }
    if !loader.missing.is_empty() {
        out.push_str("Not simulated:\n");
        for (skill, missing) in &loader.missing {
            let missing: Vec<_> = missing.iter().map(String::as_str).collect();
            let _ = writeln!(out, "  {skill}: {}", missing.join("; "));
        }
    }
    Ok(out.trim_end().to_owned())
}

/// Does something with each of them, with as many at the same time as the computer can. Whoever is done takes the next one, because
/// some take much longer than others. The results are in the order of the list, `None` where the program has failed.
fn all_at_once<T: Sync, R: Send>(all: &[T], each: impl Fn(&T) -> R + Sync) -> Vec<Option<R>> {
    let at_once = std::thread::available_parallelism().map_or(1, usize::from);
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        let work = || {
            loop {
                let place = next.fetch_add(1, Ordering::Relaxed);
                let Some(one) = all.get(place) else {
                    break;
                };
                let result = each(one);
                if let Ok(mut done) = done.lock() {
                    done.push((place, result));
                }
            }
        };
        let threads: Vec<_> = (0..at_once.min(all.len()))
            .map_while(|_| Builder::new().spawn_scoped(scope, work).ok())
            .collect();
        // In the browser there are no threads: the page starts the program several times instead
        if threads.is_empty() {
            work();
        }
        // One that has failed is missing among the results, and all others go on
        for thread in threads {
            let _ = thread.join();
        }
    });
    let mut results: Vec<Option<R>> = all.iter().map(|_| None).collect();
    for (place, result) in done.into_inner().unwrap_or_default() {
        results[place] = Some(result);
    }
    results
}

/// In small letters, and without what tells it from the skill of players with the same name.
fn plain_name(skill: u32) -> String {
    let name = skill_name(SkillId(skill));
    let name = name.strip_suffix(" (monster skill)").unwrap_or(name);
    name.to_lowercase()
}

fn id_of(skill: &Skill) -> Option<u32> {
    skill.ids.first().or(skill.maybe_ids.first()).copied()
}

fn skill_name(skill: SkillId) -> &'static str {
    skills::numbers(skill).map_or("?", |numbers| numbers.name)
}

/// What came of one run.
#[derive(Clone, Default)]
struct Run {
    fights: u32,
    in_fights: Duration,
    party_lost: f32,
    spirits_lost: f32,
    minions_lost: f32,
    /// By allies from summoning stones.
    summoned_lost: f32,
    party_died: f32,
    foes_died: u32,
    /// How often all were dead and came back at a shrine.
    came_back: u32,
    left: u32,
    /// Foes that never came out, because nobody was near.
    hidden: u32,
    lasted: Duration,
    /// How far the player has walked.
    way: f32,
    /// How often it got stuck on the way.
    stuck: u32,
    /// The goals of a mission, and when they were reached.
    goals: Vec<(String, Option<Duration>)>,
    /// What else has happened in it, and when.
    steps: Vec<(String, Duration)>,
    won: Option<Duration>,
    /// Those whom the mission counts that lived last.
    still_alive: Option<usize>,
    /// When it was lost, and why.
    lost: Option<(Duration, String)>,
    /// Damage to foes: by the player, by each hero, and by spirits.
    dealt: BTreeMap<u32, f32>,
    /// By the party, by foes or by allies.
    skills: BTreeMap<(&'static str, SkillId), u32>,
    /// See [`fingerprint`].
    fingerprint: Option<u64>,
}

impl Run {
    /// The party has the first numbers, up to `size`.
    fn read(log: &[gw_sim::Entry], size: u32) -> Self {
        let is_of_party = |id: AgentId| id.0 <= size;
        let mut run = Self::default();
        let mut summoned = BTreeSet::new();
        let (mut party, mut foes) = (BTreeSet::new(), BTreeSet::new());
        let mut fight: Option<(Duration, Duration)> = None;
        // Whoever dies was hurt before, and the party is hurt by foes
        for entry in log {
            if let Happened::Hurt { target, who, .. } = &entry.what {
                match who {
                    Who::Party => party.insert(*target),
                    Who::Foe => foes.insert(*target),
                    _ => false,
                };
            }
        }
        for entry in log {
            match &entry.what {
                Happened::Hurt {
                    who, points, by, ..
                } => {
                    match who {
                        Who::Party => run.party_lost += points,
                        Who::Spirit => run.spirits_lost += points,
                        Who::Minion => run.minions_lost += points,
                        Who::Summoned => run.summoned_lost += points,
                        Who::Foe => {
                            let by = if is_of_party(*by) { by.0 } else { 0 };
                            *run.dealt.entry(by).or_default() += points;
                        }
                        Who::SpiritOfFoe | Who::MinionOfFoe => {}
                    }
                    match &mut fight {
                        Some((_, last)) if entry.at.saturating_sub(*last) <= CALM => {
                            *last = entry.at;
                        }
                        _ => {
                            run.end_fight(fight.take());
                            fight = Some((entry.at, entry.at));
                        }
                    }
                }
                Happened::Died(id) if party.contains(id) => run.party_died += 1.0,
                Happened::Died(id) if foes.contains(id) => run.foes_died += 1,
                Happened::Summoned(ally) | Happened::JoinedByAlly(ally) => {
                    summoned.insert(*ally);
                }
                Happened::BackAtShrine(_) => run.came_back += 1,
                Happened::Step(step) => run.steps.push((step.clone(), entry.at)),
                Happened::GoalAdded(goal) => run.goals.push((goal.clone(), None)),
                Happened::GoalReached(goal) => {
                    let mut goals = run.goals.iter_mut();
                    if let Some((_, reached)) = goals.find(|(it, _)| it == goal) {
                        *reached = Some(entry.at);
                    }
                }
                Happened::Won => run.won = Some(entry.at),
                // Whoever falls later does not count any more
                Happened::StillAlive(count) if run.won.is_none() => run.still_alive = Some(*count),
                Happened::LostByDeathOf(name) => {
                    run.lost = Some((entry.at, format!("{name} died")));
                }
                Happened::Defeated => {
                    let step = run.steps.last().filter(|(_, at)| *at == entry.at);
                    let why = match step {
                        Some((step, _)) => step.clone(),
                        None => "the whole party died".to_owned(),
                    };
                    run.lost.get_or_insert((entry.at, why));
                }
                Happened::SkillUsed { by, skill, .. } => {
                    let who = match by {
                        by if is_of_party(*by) => "party",
                        by if summoned.contains(by) => "allies",
                        _ => "foes",
                    };
                    *run.skills.entry((who, *skill)).or_default() += 1;
                }
                _ => {}
            }
        }
        run.end_fight(fight);
        run
    }

    fn end_fight(&mut self, fight: Option<(Duration, Duration)>) {
        if let Some((first, last)) = fight {
            self.fights += 1;
            self.in_fights += last - first;
        }
    }

    fn average(runs: &[Self]) -> Self {
        let count = runs.len().max(1) as u32;
        let mean = |of: fn(&Self) -> u32| {
            (runs.iter().map(of).sum::<u32>() as f32 / count as f32).round() as u32
        };
        Self {
            fights: mean(|run| run.fights),
            in_fights: runs.iter().map(|run| run.in_fights).sum::<Duration>() / count,
            party_lost: runs.iter().map(|run| run.party_lost).sum::<f32>() / count as f32,
            spirits_lost: runs.iter().map(|run| run.spirits_lost).sum::<f32>() / count as f32,
            minions_lost: runs.iter().map(|run| run.minions_lost).sum::<f32>() / count as f32,
            summoned_lost: runs.iter().map(|run| run.summoned_lost).sum::<f32>() / count as f32,
            party_died: runs.iter().map(|run| run.party_died).sum::<f32>() / count as f32,
            foes_died: mean(|run| run.foes_died),
            came_back: runs.iter().map(|run| run.came_back).sum(),
            lasted: runs.iter().map(|run| run.lasted).sum::<Duration>() / count,
            way: runs.iter().map(|run| run.way).sum::<f32>() / count as f32,
            stuck: runs.iter().map(|run| run.stuck).sum(),
            left: mean(|run| run.left),
            hidden: mean(|run| run.hidden),
            goals: Vec::new(),
            steps: Vec::new(),
            won: None,
            still_alive: None,
            lost: None,
            dealt: BTreeMap::new(),
            skills: BTreeMap::new(),
            fingerprint: None,
        }
    }
}

impl std::fmt::Display for Run {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            out,
            "{} foes killed, {} left, {} never came out, {} fights in {} s, the party lost {:.0} health, its spirits {:.0}, its minions {:.0}, {} of the party died. They came back at a shrine {} times. It took {}:{:02} min and a way of {:.0}, and the player got stuck {} times",
            self.foes_died,
            self.left,
            self.hidden,
            self.fights,
            self.in_fights.as_secs(),
            self.party_lost,
            self.spirits_lost,
            self.minions_lost,
            self.party_died,
            self.came_back,
            self.lasted.as_secs() / 60,
            self.lasted.as_secs() % 60,
            self.way,
            self.stuck
        )?;
        match self.summoned_lost {
            0.0 => Ok(()),
            lost => write!(
                out,
                ". Allies who are not in the party lost {lost:.0} health"
            ),
        }
    }
}

/// A map before a run.
struct Place {
    id: MapId,
    start: Position,
    ground: Ground,
    effects: Vec<GroundEffect>,
    foes: Vec<Foe>,
    allies: Vec<MapAlly>,
    shrines: Vec<shrines::Shrine>,
    portals: Vec<portals::Portal>,
    /// The exits, each with the place where a party stands that comes in through it.
    ways_in: Vec<(Position, Position)>,
    /// What the titles that count here give.
    titles: Vec<(TitleId, SkillId, Stay)>,
    /// How close the party has to come to a shrine before it is active.
    shrines_wake: f32,
    mission: Option<(missions::Told, Mission)>,
    /// With the team of the mission that each calls.
    bells: Vec<missions::Bell>,
    people: Vec<Npc>,
}

impl Place {
    fn build(&self) -> Map {
        let map = Map::explorable(self.id, self.start).ground(self.ground.clone());
        let map = portals::put(&self.portals, map);
        let map = match &self.mission {
            Some((_, mission)) => map.mission(mission.clone()),
            None => map,
        };
        let map = self.effects.iter().cloned().fold(map, Map::ground_effect);
        let map = self.foes.iter().cloned().fold(map, Map::foe);
        let titles = self.titles.iter().cloned();
        let map = titles.fold(map, |map, (title, skill, stay)| {
            map.title_gives(title, skill, stay)
        });
        let map = self.allies.iter().cloned().fold(map, Map::ally);
        let map = self.bells.iter().cloned().fold(map, |map, bell| {
            let (to, plane) = bell.comes_to();
            map.object(bell.place(), move |world| {
                world.call_team(&bell.calls, to, plane);
            })
        });
        let map = self.people.iter().cloned().fold(map, Map::npc);
        let shrines = self.shrines.iter();
        shrines.fold(map, |map, (at, is_active)| match is_active {
            true => map.shrine(*at),
            false => map.sleeping_shrine(*at, self.shrines_wake),
        })
    }
}

fn map_name(id: MapId) -> String {
    gw_data::maps::display_name(id).map_or_else(|| format!("map {id}"), str::to_owned)
}

/// Whoever goes from one of the maps to another comes in there where a party does.
fn connect(maps: &mut [Place]) {
    let ways_in: Vec<_> = maps
        .iter()
        .map(|map| (map.id, map.ways_in.clone()))
        .collect();
    for map in maps {
        for (to, ways_in) in &ways_in {
            portals::arrive_at(&mut map.portals, *to, ways_in);
        }
    }
}

/// The player and the heroes.
type Party = (Character, Vec<(HeroId, Character)>);

/// What everybody begins with, on any map.
struct Table {
    food: Vec<(SkillId, Stay)>,
    feast: Stuff,
}

impl Table {
    fn of(loader: &Loader) -> Answer<Self> {
        let food = loader.food()?;
        let feast = gw_data::ITEMS.id(FEAST).ok_or("there is no feast")?;
        let feast = food.iter().fold(Stuff::new(feast), |feast, (effect, _)| {
            feast.own_effect(*effect, FEAST_LASTS)
        });
        Ok(Self { food, feast })
    }

    fn has_food(&self) -> bool {
        !self.food.is_empty()
    }

    /// The party begins on the first of the maps, and there has to be one.
    fn scenario(&self, maps: &[Place], party: &Party, is_hard: bool) -> Scenario {
        let scenario = Scenario::new(maps[0].build()).player(party.0.clone());
        let others = maps.iter().skip(1).map(Place::build);
        let scenario = others.fold(scenario, Scenario::map);
        let scenario = scenario
            .party_keeps_ids()
            .commands_take(COMMANDS_TAKE.0, COMMANDS_TAKE.1)
            .sleeps_longer(SLEEPS_LONGER)
            .ping_varies(PING_VARIES)
            .shows_ready_after(SHOWS_READY_AFTER);
        let ids: Vec<_> = maps.iter().map(|map| map.id).collect();
        let behind = |scenario, map: &Place| portals::behind(&map.portals, &ids, scenario);
        let mut scenario = maps.iter().fold(scenario, behind);
        for (hero, character) in &party.1 {
            scenario = scenario.hero(*hero, character.clone());
        }
        for (effect, stay) in &self.food {
            scenario = scenario.food_gives(*effect, stay.clone());
        }
        let scenario = scenario.carries(self.feast.clone().stack(FEASTS));
        match is_hard {
            true => scenario.hard_mode(),
            false => scenario,
        }
    }
}

type Ranks<'a> = &'a dyn Fn(&str) -> u32;

/// Everything but the ranks that decides what a skill does for somebody.
#[derive(Clone)]
struct Bearer {
    id: u32,
    skill: Arc<Skill>,
    /// How far its weapon reaches.
    reach: f32,
    gear: Arc<Gear>,
    /// For skills that give one of them.
    weapon_spells: Arc<Vec<(u32, Skill)>>,
    /// What it has instead of its own skills after this one.
    of_form: Vec<Bearer>,
    /// Whom the skill calls, by their level.
    allies: Arc<BTreeMap<u32, Arc<Summoned>>>,
}

impl Bearer {
    /// At these ranks, and what of it is not simulated. It is made anew when the ranks change in a fight.
    fn skill(&self, rank: Ranks) -> Option<(SimSkill, Vec<String>)> {
        let read = |rank: Ranks| {
            let read = effects::read(self.id, &self.skill, rank, self.reach)?;
            let made = match self.skill.name.as_str() {
                creature_skills::THREE_FORGES => creature_skills::with_weapons(
                    read.skill,
                    &self.skill,
                    &self.weapon_spells,
                    rank,
                ),
                name if !self.of_form.is_empty() => {
                    let skills = self.of_form.iter();
                    let skills = skills.filter_map(|it| Some(it.skill(rank)?.0));
                    let skills: Vec<_> = skills.collect();
                    let feast = single_skills::feast(name, skills.clone());
                    let mut forms = mission_skills::FORMS.iter();
                    let form = Does::TakeForm {
                        skills,
                        // https://wiki.guildwars.com/wiki/Volfen_Blessing: "You lose all effects"
                        loses_effects: name.ends_with(" Blessing"),
                        fists: forms.find(|it| it.name == name).and_then(|it| it.fists),
                    };
                    read.skill.first(feast.unwrap_or(Deed::new(form, To::Own)))
                }
                _ => read.skill,
            };
            let made = summons::calls(made, &self.skill, &self.allies, &rank);
            let made = bonuses::of_skill(self.id, made, &self.skill, rank);
            Some((made, read.missing))
        };
        let (mut made, missing) = read(rank)?;
        let of = self.skill.attribute.as_deref();
        let luck = self.gear.luck(of.unwrap_or_default());
        if luck > 0 {
            let more = |name: &str| rank(name) + u32::from(Some(name) == of);
            if let Some((other, _)) = read(&more) {
                made = made.sometimes(luck, other);
            }
        }
        let does = &self.skill.does;
        let uses_corpse = does
            .iter()
            .any(|it| it.text.as_deref() == Some("exploits a fresh corpse"));
        let kind = effects::kind_of(&self.skill.skill_type);
        let made = self.gear.of_skill(made, kind, of, uses_corpse);
        let made = match effects::needs_morale(&self.skill) {
            true => made.recharge(NEVER),
            false => made,
        };
        let (early, left) = prepares::RENEWED_EARLY;
        let made = match self.skill.name.as_str() {
            prepares::RENEWED => made.renewed(),
            name if name == early => made.renewed_before_end(Duration::from_secs(left)),
            _ if prepares::is_kept_up(&self.skill) => made.kept_up(),
            _ => made,
        };
        let made = made.eager(eagerness::of(self.id));
        let made = made.poses(poses::of(self.id, kind));
        let made = made.begins_fights(eagerness::first(self.id, &self.skill.skill_type));
        let bearer = self.clone();
        let made = made.at_ranks(move |rank| Some(bearer.skill(rank)?.0));
        Some((made, missing))
    }
}

/// Makes a scenario from the database.
struct Loader<'a> {
    home: &'a Path,
    skills: BTreeMap<u32, Arc<Skill>>,
    weapon_spells: Arc<Vec<(u32, Skill)>>,
    /// What the map is part of.
    places: Vec<String>,
    kinds: BTreeMap<u32, Kind>,
    weapons: weapons::Weapons,
    basics: Arc<Basics>,
    pets: Arc<Pets>,
    ranks: BTreeMap<(u32, u8, String), u32>,
    /// By model and level, in percent.
    strengths: BTreeMap<(u32, u8), u32>,
    /// How far some kinds of foes attack, where it is not as far as their weapon should reach.
    reaches: BTreeMap<u32, u32>,
    /// By skill, what of it cannot be simulated.
    missing: BTreeMap<String, BTreeSet<String>>,
    /// Somebody on the map has to be put to rest.
    needs_ghosts: bool,
    /// The effects of all consumables that the party uses.
    used: Vec<u32>,
    /// The party is not from a recording, and has no more ranks than its armor and consumables give.
    is_chosen: bool,
    /// Whether the run is in hard mode.
    is_hard: bool,
    /// Whether the map is a mission.
    is_mission: bool,
    /// A map of which no recording has any foes is taken as it is, and not refused.
    may_be_empty: bool,
    /// Recorded allies who are not there, by their names, because a story says where they are and what they do.
    in_a_story: BTreeSet<String>,
    /// The party comes in from this map next to it, and not where it gets to most of the foes.
    comes_from: Option<MapId>,
}

/// The ground without its exits, as [`portals`] adds them.
pub fn walkable(ground: &gw_record::Ground) -> Walkable {
    let edge = |[y, left, right]: [i32; 3]| Edge {
        y: y as f32,
        left: left as f32,
        right: right as f32,
    };
    let trapezoids = ground.pieces.iter().map(|(plane, top, bottom)| Trapezoid {
        plane: *plane,
        top: edge(*top),
        bottom: edge(*bottom),
    });
    Walkable {
        trapezoids: trapezoids.collect(),
        links: ground.links.clone(),
        exits: Some(Vec::new()),
        complete: true,
    }
}

impl<'a> Loader<'a> {
    fn new(home: &'a Path) -> Answer<Self> {
        let _open = world::keep_open(home)?;
        let kinds = world::kinds(home)?.into_iter().map(|it| (it.model, it));
        let ranks = world::foe_ranks(home)?.into_iter();
        let strengths = world::foe_weapons(home)?.into_iter();
        let spells = world::weapon_spells(home)?.into_iter();
        let spells = spells.filter_map(|it| Some((id_of(&it)?, it)));
        Ok(Self {
            home,
            skills: BTreeMap::new(),
            weapon_spells: Arc::new(spells.collect()),
            places: Vec::new(),
            kinds: kinds.collect(),
            weapons: world::weapons(home)?,
            basics: Arc::new(world::basics(home)?),
            pets: Arc::new(world::pets(home)?),
            strengths: strengths
                .map(|(model, level, it)| ((model, level), it))
                .collect(),
            reaches: world::foe_reaches(home)?.into_iter().collect(),
            ranks: ranks
                .map(|(model, level, attribute, rank)| ((model, level, attribute), rank))
                .collect(),
            missing: BTreeMap::new(),
            needs_ghosts: false,
            used: USED.to_vec(),
            is_chosen: false,
            is_hard: true,
            is_mission: false,
            may_be_empty: false,
            in_a_story: BTreeSet::new(),
            comes_from: None,
        })
    }

    /// By model.
    fn names_of_foes(&self) -> BTreeMap<u32, String> {
        let kinds = self.kinds.iter();
        let named = kinds.filter_map(|(model, kind)| Some((*model, kind.name.clone()?)));
        named.collect()
    }

    /// Reads what the database has about these skills of the game.
    fn learn(&mut self, ids: &[u32]) -> Answer<()> {
        for skill in world::skills_by_id(self.home, ids)? {
            let skill = Arc::new(skill);
            for id in &skill.ids {
                self.skills.insert(*id, skill.clone());
            }
        }
        Ok(())
    }

    /// With their numbers in the game, in their order.
    fn skills_of_form(&self, skill: &Skill) -> Answer<Vec<(u32, Skill)>> {
        let mut forms = mission_skills::FORMS.iter();
        let Some(form) = forms.find(|form| {
            let is_disguise = skill.skill_type == effects::FORM;
            form.name == skill.name && (form.disguise.is_none() || is_disguise)
        }) else {
            return Ok(Vec::new());
        };
        let of_kind = world::skills_of_kind(self.home, form.kind)?;
        let mut all = Vec::new();
        for id in form.bar {
            let known = world::skills_by_id(self.home, &[*id])?;
            let mut own = known
                .iter()
                .filter(|it| it.kind.as_deref() == Some(form.kind));
            // The database does not know the numbers of some, and the game says of them what they are part of
            let named = skill_name(SkillId(*id));
            let named = named.split_once(" (").map_or(named, |(name, _)| name);
            let named = of_kind.iter().find(|it| it.name == named);
            let found = own.next().or(named).or(known.first());
            all.extend(found.map(|skill| (*id, skill.clone())));
        }
        Ok(all)
    }

    /// What the titles that count on this map give while they are shown.
    fn title_stays(&self) -> Answer<Vec<(TitleId, SkillId, Stay)>> {
        let mut all = Vec::new();
        for (title, skill, region) in mission_skills::TITLES {
            let is_here = region.is_none_or(|it| self.places.iter().any(|place| place == it));
            let title = gw_data::TITLES.id(title);
            let (true, Some(title)) = (is_here, title) else {
                continue;
            };
            let rank = |name: &str| self.basics.rank_of_title(name);
            let known = world::skills_by_id(self.home, &[skill])?;
            let read = known.first();
            let read = read.and_then(|it| effects::read(skill, it, rank, 0.0));
            let stays = read.iter().flat_map(|it| it.skill.left_on_user());
            all.extend(stays.map(|stay| (TitleId(title.0), SkillId(skill), stay.clone())));
        }
        Ok(all)
    }

    /// What the player has eaten in the recordings, and what it gives.
    fn food(&self) -> Answer<Vec<(SkillId, Stay)>> {
        let eaten = self.used()?.into_iter().filter(|it| !it.whole_party);
        let gives = |(what, amount): (&String, &i32)| {
            let points = amount.unsigned_abs();
            Ok(match what.as_str() {
                "armor" => Gives::Armor(*amount),
                "health_regeneration" => Gives::HealthPips(*amount as f32),
                "max_health" => Gives::Health(*amount),
                "max_energy" => Gives::Energy(*amount),
                "ranks" => Gives::MoreRanks(Attributes::All, *amount),
                "faster_move" => Gives::FasterMove(points),
                "faster_attack" => Gives::FasterAttack(points),
                "faster_casting" => Gives::FasterCast(Which::All, points),
                "faster_recharge" => Gives::FasterRecharge(Which::All, points),
                _ => return Err(format!("the simulation has no food with {what}")),
            })
        };
        let stays = eaten.map(|it| {
            let all = it.gives.iter().map(gives).collect::<Answer<Vec<_>>>()?;
            let stay = all.into_iter().fold(Stay::new(FEAST_LASTS), Stay::gives);
            Ok((SkillId(it.effect), stay))
        });
        stays.collect()
    }

    fn used(&self) -> Answer<Vec<Consumable>> {
        let mut all = world::consumables(self.home)?;
        all.retain(|it| self.used.contains(&it.effect));
        Ok(all)
    }

    /// `None` if nobody knows what it does.
    fn skill(&mut self, id: u32, reach: f32, gear: &Arc<Gear>, rank: Ranks) -> Option<SimSkill> {
        let Some(skill) = self.skills.get(&id) else {
            let name = skill_name(SkillId(id)).to_owned();
            let missing = self.missing.entry(name).or_default();
            missing.insert("the database does not know what it does".into());
            return None;
        };
        let skill = skill.clone();
        let allies = Arc::new(self.allies_of(&skill).ok()?);
        let bearer = |id, skill, of_form| Bearer {
            id,
            skill,
            reach,
            gear: gear.clone(),
            weapon_spells: self.weapon_spells.clone(),
            of_form,
            allies: allies.clone(),
        };
        let name = skill.name.clone();
        let mut of_form = Vec::new();
        for (id, skill) in self.skills_of_form(&skill).ok()? {
            // One of them can give others in turn, as Junundu Feast does
            let others = self.skills_of_form(&skill).ok()?.into_iter();
            let others = others.map(|(id, skill)| bearer(id, Arc::new(skill), Vec::new()));
            of_form.push(bearer(id, Arc::new(skill), others.collect()));
        }
        let bearer = bearer(id, skill, of_form);
        let (made, missing) = bearer.skill(rank)?;
        if !missing.is_empty() {
            self.missing.entry(name).or_default().extend(missing);
        }
        Some(made)
    }

    /// Something that the party has on from the start, by its name: a disguise, or what a place or a mission does to everybody.
    fn given(&mut self, name: &str) -> Answer<SimSkill> {
        let mut forms = mission_skills::FORMS.iter();
        let form = forms.find(|it| it.name.eq_ignore_ascii_case(name));
        let id = if let Some((form, id)) = form.and_then(|it| Some((it, it.disguise?))) {
            let skill = Skill {
                name: form.name.to_owned(),
                skill_type: effects::FORM.to_owned(),
                ..Skill::default()
            };
            self.skills.insert(id, Arc::new(skill));
            id
        } else {
            let known = world::skills_by_name(self.home, name)?.into_iter();
            let mut known = known.filter_map(|it| Some((id_of(&it)?, it)));
            let known = known.next();
            let (id, skill) =
                known.ok_or_else(|| format!("the database does not know what {name} does"))?;
            self.skills.insert(id, Arc::new(skill));
            id
        };
        let basics = self.basics.clone();
        let rank = |name: &str| basics.rank_of_title(name);
        let skill = self.skill(id, range::exact::ADJACENT, &Arc::default(), &rank);
        skill.ok_or_else(|| format!("{name} cannot be simulated"))
    }

    /// `came_in` is where a recorded party began. From another entrance the bot would meet the same foes in another order. Without
    /// it, the party comes in from [`Loader::comes_from`], or else where it gets to most of the foes.
    fn map(&mut self, id: MapId, came_in: Option<(i32, i32)>) -> Answer<Place> {
        let _open = world::keep_open(self.home)?;
        let mission = missions::of_map(self.home, id, self.is_hard)?;
        self.is_mission = mission.is_some();
        let seen = world::map(self.home, id.0)?;
        let seen = seen.or_else(|| self.may_be_empty.then(Default::default));
        let seen = seen.ok_or_else(|| format!("nobody has recorded map {} yet", id.0))?;
        let ground = world::ground(self.home, id.0, self.is_mission)?;
        let ground = ground.ok_or_else(|| format!("the ground of map {} is not known", id.0))?;
        let walkable = walkable(&ground);
        let portals = portals::of_map(id, &ground.exits);
        let known = world::shrines(self.home, id.0, self.is_mission)?.into_iter();
        let known = known.map(|[x, y]| Position::new(x as f32, y as f32));
        let ways_in = connections::exits(id);
        let comes_in = |exit: &Connection| {
            let recorded = connections::recorded_way_in(id, exit.at);
            recorded.unwrap_or_else(|| portals::comes_in(exit.begins(), &walkable))
        };
        let ways_in = ways_in.map(|it| (it.at, comes_in(it)));
        let ways_in: Vec<_> = ways_in.collect();
        let entrances: Vec<_> = ways_in.iter().map(|(_, place)| *place).collect();
        // Of the 18 doors that 8 vanquishes met, none was ever open, although the client only knows of one while it is near
        let doors = world::doors(self.home, id.0)?;
        let doors = match &mission {
            Some(mission) => mission.closed(doors),
            None => doors,
        };
        let mode = modes::to_play(&seen, self.is_hard);
        let groups = seen.groups.iter().filter(|group| group.hard == mode);
        let foes = groups.flat_map(|it| &it.foes);
        let foes = foes.map(|it| Position::new(it.x as f32, it.y as f32));
        let foes: Vec<_> = foes.collect();
        let arrive = came_in.map(|(x, y)| Position::new(x as f32, y as f32));
        let arrive = arrive.or(mission.as_ref().map(|it| it.start().0));
        let from = |map: MapId| connections::exits(id).find(|exit| exit.to == map);
        let from = self.comes_from.and_then(from);
        let arrive = arrive.or(from.map(comes_in));
        let mut reach = portals::Reach::new(&walkable, &portals, &doors);
        let arrive = arrive.or_else(|| portals::best_way_in(&entrances, &foes, &mut reach));
        let arrive = arrive.or(self.may_be_empty.then(Position::default));
        let start = arrive.ok_or_else(|| format!("no way into map {} is known", id.0))?;
        let known: Vec<_> = known.collect();
        let shrines = shrines::of_map(&known, &entrances, start, &walkable, &mut reach);
        let campaign = world::campaign(self.home, id.0)?;
        let mut ground = Ground::real(walkable);
        if let Some(it) = world::heights(self.home, id.0, self.is_mission)? {
            ground = ground.terrain(Terrain {
                west: it.west,
                north: it.north,
                apart: it.apart,
                columns: it.columns,
                heights: it.points,
            });
        }
        match world::props(self.home, id.0, self.is_mission)? {
            Some(blocks) => ground = ground.props(blocks),
            None => {
                let what = "walls and other props that stop projectiles, see mcp props".to_owned();
                let missing = self.missing.entry("The map".into()).or_default();
                missing.insert(what);
            }
        }
        ground = doors.into_iter().fold(ground, Ground::door);
        let mut foes = Vec::new();
        self.places = world::places_of(self.home, id.0)?;

        let known = || seen.groups.iter().filter(|group| group.hard == mode);
        if known().next().is_none() && !self.may_be_empty {
            return Err(format!("no foes of map {} are known", id.0));
        }
        let used = self.kinds.values().flat_map(|kind| &kind.stats);
        let used: BTreeSet<u32> = used.flat_map(|it| it.skills.keys().copied()).collect();
        self.learn(&used.into_iter().collect::<Vec<_>>())?;
        let spawns = known().flat_map(|group| &group.foes);
        let models = spawns.map(|spawn| spawn.model);
        let others = running::of_only_visit(&seen, mode).into_iter();
        let others = others.map(|foe| foe.model);
        let models: BTreeSet<u32> = models.chain(others).collect();
        let camps = self.camps(id, &models)?;
        let mut groups = running::groups(&seen, &camps, mode);
        if mission
            .as_ref()
            .is_some_and(missions::Known::has_only_teams)
        {
            groups.clear();
        }
        for group in groups {
            let hides = group.foes.iter().any(|it| it.appeared && !it.walking);
            let stops = if hides || patrols::stands(&group) {
                Vec::new()
            } else {
                patrols::stops(&group)
            };
            for spawn in &group.foes {
                let at = Position::new(spawn.x as f32, spawn.y as f32);
                let known = mission.as_ref();
                if known.is_some_and(|it| it.comes_later(spawn.model, at)) {
                    continue;
                }
                let foe = self.foe(id, spawn.model, (spawn.level, mode), at)?;
                let team = known.and_then(|it| it.group_of(at));
                let foe = team.into_iter().fold(foe, Foe::of_team);
                let foe = foe.plane(spawn.plane).in_group(group.number);
                // One that walks came into sight, and did not hide, unless others came at the same moment
                let stood =
                    |it: &world::Spawn| it.appeared && !it.walking && it.player == spawn.player;
                let hides = spawn.appeared && spawn.wave == 0 && group.foes.iter().any(stood);
                let comes_for = spawn.player.filter(|_| hides);
                let comes_for = comes_for.map(|(x, y)| Position::new(x as f32, y as f32));
                let comes_for = comes_for.filter(|it| it.distance_to(at) > COMES_FROM_AFAR);
                let foe = match comes_for {
                    Some(place) => foe.hides_until_near(place),
                    None if hides => foe.hides(),
                    None => foe,
                };
                let foe = foe.wave(spawn.wave);
                let foe = match camps.get(&spawn.model) {
                    Some(camp) => foe.camp(camp.number, camp.fights.iter().copied()),
                    None => foe,
                };
                let rushes = comes_for.filter(|_| {
                    let name = spawn.name.as_deref().unwrap_or_default();
                    let mut all = RUSH.iter();
                    all.any(|(map, army)| *map == id && name.starts_with(army))
                });
                let runs = rushes.is_some() || runs_on_patrol(&group.speeds);
                let speed = self.speed_on_patrol(spawn.model, runs);
                let foe = match rushes {
                    Some(_) => foe,
                    None => foe.waits(patrols::waits(group.number)),
                };
                let name = mission.as_ref().and_then(|it| it.name_of(spawn.model, at));
                let known = mission.as_ref().zip(name.as_deref());
                let foe = match (known.and_then(|(it, name)| it.patrol(name)), rushes) {
                    (Some((number, stops)), _) => {
                        let stops = patrols::beside(&stops, at);
                        foe.in_group(number).patrols(speed, stops)
                    }
                    (None, Some(place)) => {
                        foe.patrols(speed, patrols::places(&group, &[place], at))
                    }
                    (None, None) => {
                        let stops = patrols::places(&group, &stops, at);
                        foe.patrols(speed, stops).begins_in_sight()
                    }
                };
                foes.push((name.or_else(|| self.name_of(spawn.model)), foe));
            }
        }
        let mut allies = self.allies(id)?;
        allies.retain(|(name, _)| !self.in_a_story.contains(name));
        let bells = mission.as_ref().map(|it| it.bells()).unwrap_or_default();
        let (foes, allies, people, mission) = match mission {
            Some(known) => {
                let all = self.mission(&known, foes, allies)?;
                let mission = Some((known.told, all.mission));
                (all.foes, all.allies, all.people, mission)
            }
            None => (
                foes.into_iter().map(|(_, foe)| foe).collect(),
                allies.into_iter().map(|(_, ally)| ally).collect(),
                Vec::new(),
                None,
            ),
        };
        Ok(Place {
            id,
            start,
            ground,
            effects: self.ground_effects(id)?,
            foes,
            allies,
            shrines,
            mission,
            bells,
            people,
            portals,
            ways_in,
            titles: self.title_stays()?,
            shrines_wake: shrines::wakes_within(campaign.as_deref()),
        })
    }

    fn name_of(&self, model: u32) -> Option<String> {
        self.kinds.get(&model).and_then(|kind| kind.name.clone())
    }

    /// By model, which foes of a map fight each other.
    fn camps(&self, map: MapId, models: &BTreeSet<u32>) -> Answer<BTreeMap<u32, Camp>> {
        let mut foes = Vec::new();
        for model in models {
            let kind = self.kinds.get(model);
            let known = match kind.and_then(|kind| kind.foe) {
                Some(foe) => world::known_foe(self.home, foe)?,
                None => None,
            };
            let name = kind.and_then(|kind| kind.name.clone());
            foes.push((name.unwrap_or_default(), known));
        }
        let camps = camps::camps(&foes, &world::rivals(self.home, map.0)?);
        Ok(models.iter().copied().zip(camps).collect())
    }

    /// Without what makes it faster in hard mode.
    fn speed_on_patrol(&self, model: u32, runs: bool) -> f32 {
        let kind = self.kinds.get(&model).into_iter();
        let stats: Vec<_> = kind.flat_map(|kind| self.numbers_of(kind)).collect();
        if runs {
            return own_speed(&stats, |it| &it.speed, SLOWEST_RUN).unwrap_or(SPEED);
        }
        own_speed(&stats, |it| &it.patrol_speed, SLOWEST_PATROL).unwrap_or(PATROL_SPEED)
    }

    /// `level` is the recorded one, with `true` for one in hard mode.
    fn foe(&mut self, map: MapId, model: u32, level: (u8, bool), at: Position) -> Answer<Foe> {
        let kind = self.kinds.get(&model).cloned();
        let known = match kind.as_ref().and_then(|kind| kind.foe) {
            Some(foe) => world::known_foe(self.home, foe)?,
            None => None,
        };
        self.creature(map, (model, level), at, kind, known)
    }

    /// One that comes only because of a skill of another. Mostly nobody has recorded it.
    fn other(
        &mut self,
        map: MapId,
        name: &str,
        level: (u8, bool),
        at: Position,
    ) -> Answer<Option<Foe>> {
        let known = world::known_foes(self.home, name)?.into_iter().next();
        let Some(known) = known else {
            return Ok(None);
        };
        let mut kinds = self.kinds.values();
        let kind = kinds.find(|kind| kind.foe == Some(known.id)).cloned();
        let model = kind.as_ref().map(|it| it.model).or(known.model);
        let model = model.unwrap_or_default();
        let foe = self.creature(map, (model, level), at, kind, Some(known))?;
        Ok(Some(foe))
    }

    fn creature(
        &mut self,
        map: MapId,
        (model, recorded): (u32, (u8, bool)),
        at: Position,
        kind: Option<Kind>,
        known: Option<KnownKind>,
    ) -> Answer<Foe> {
        let is_hard = self.is_hard;
        let number = (at.x as i64 * 31 + at.y as i64).unsigned_abs() as usize;
        let levels = self.levels(map, known.as_ref(), recorded, number)?;
        let level = levels.of(is_hard);
        let stats = kind.iter().flat_map(|kind| self.numbers_of(kind));
        let stats: Vec<_> = stats.collect();
        let here = |it: &&&Numbers| it.map == map.0 && it.level == levels.of(it.hard);
        let own = stats.iter().find(here).or(stats.first()).copied();

        let profession = kind.as_ref().and_then(|it| it.profession.clone());
        let profession = profession.or(known.as_ref().and_then(|it| it.profession.clone()));
        let profession = profession.as_deref().and_then(profession_of);
        let is_boss = kind.as_ref().is_some_and(|it| it.boss);
        let mut items = weapons::items_of_foe(&stats, own, number);
        // The same kind has another number on other levels, and nobody looked at what each of them holds
        if items.is_empty() {
            let own_kind = kind.as_ref().filter(|it| it.name.is_some());
            let others = self.kinds.values().filter(|it| {
                own_kind.is_some_and(|own| own.name == it.name && own.profession == it.profession)
            });
            for other in others {
                let theirs = self.numbers_of(other);
                // Mantid Monitors of level 1 have weak claws and no rank with them, and those of level 17 have one
                let is_alike = weapons::has_rank(&theirs) == weapons::has_rank(&stats);
                let found = weapons::items_of_foe(&theirs, own, number);
                if !found.is_empty() && (is_alike || found.iter().all(|it| it.kind().is_some())) {
                    items = found;
                    break;
                }
            }
        }
        let choice = (levels.normal, number);
        let weapon = weapons::of_foe(&stats, own, profession, items, choice, &self.weapons);
        let strength = self.strengths.get(&(model, levels.hard)).copied();
        let weapon = weapon.ok_or("the database has no wands")?;
        let weapon = match is_hard {
            true => weapon.in_hard_mode(),
            // Recorded in this mode, it is that of its level already
            false if own.is_some_and(|it| !it.hard) => weapon,
            false => weapon.of_level(level),
        };
        let mut weapon = weapon.stronger(strength.unwrap_or(100));
        if let Some(reach) = self.reaches.get(&model) {
            weapon = weapon.reaching(*reach as f32);
        }
        let health = self.health(own, level)?;
        let speed = own_speed(&stats, |it| &it.speed, SLOWEST_RUN);
        // Those by hand are only for hard mode
        let by_hand = self
            .ranks
            .iter()
            .filter(|((of, at, _), _)| is_hard && *of == model && *at == level);
        let by_hand = by_hand.map(|((_, _, name), rank)| (name.clone(), *rank));
        let ranks = known.iter().flat_map(|it| match is_hard {
            true => it.hard_attributes.clone(),
            false => it.attributes.clone(),
        });
        let ranks: BTreeMap<String, u32> = ranks.chain(by_hand).collect();
        let rank = |name: &str| {
            if name == effects::HALF_THE_LEVEL {
                return u32::from(level) / 2;
            }
            let known = ranks.get(name).copied();
            known.unwrap_or_else(|| usual_rank(name, profession, level, is_hard))
        };
        // https://wiki.guildwars.com/wiki/Primary_attribute
        let stored = self.basics.energy_of_energy_storage * rank(bonuses::ENERGY_STORAGE);
        let mut fighter = Fighter::new(level.into())
            .speed(speed.unwrap_or(SPEED))
            .energy(energy_of_foe(profession, stored, is_hard))
            .energy_pips(energy_of(profession).1 + MORE_ENERGY_OF_FOES);
        if is_hard {
            fighter = fighter
                .moves_faster(MOVES_FASTER_IN_HARD_MODE)
                .attacks_faster(ATTACKS_FASTER_IN_HARD_MODE)
                .recharges_in(RECHARGES_IN_HARD_MODE);
        }
        if is_boss {
            fighter = fighter.health_pips(3.0);
        }
        let is_strong = is_boss && are_bosses_strong(map, &self.places);
        if is_strong {
            fighter = fighter.deals(2.0).recharges_in(RECHARGES_OF_BOSSES);
        }
        fighter = casting(fighter, is_strong, is_hard);
        for attribute in words::ATTRIBUTES {
            fighter = fighter.rank(attribute, rank(attribute));
        }
        for fixed in FIXED_RANKS {
            fighter = fighter.fixed_rank(fixed, rank(fixed));
        }
        // The rank of its weapon is that of its attack skills: the greatest hits of 13 recorded kinds on spirits fit 19 or 20
        let rank_with_it = |name: &str| if weapon.is_weak { 0 } else { rank(name) };
        fighter = weapon.of_fighter(fighter, rank_with_it);
        if weapon.is_held {
            fighter = fighter.ignores_armor(ARMOR_IGNORED_BY_FOES);
        }
        fighter = bonuses::of_fighter(fighter, rank);
        let seen = world::armor(self.home, known.as_ref().map(|it| it.id), model)?;
        let shield = weapons::shield_of_foe(items, rank, self.basics.unmet.armor_of_shield);
        let (seen, shield) = match is_hard {
            true => (seen, shield),
            false => modes::armor_in_normal_mode(level, known.as_ref(), seen, shield),
        };
        let level_of = (level, is_boss);
        fighter = armor_of_foe(fighter, level_of, profession, known.as_ref(), seen, shield);
        if let Some(creature) = known.as_ref().and_then(|it| it.creature.as_deref()) {
            fighter = fighter.creature(creature);
        }
        if let Some(foe) = &known {
            fighter = fighter.name(&foe.name);
            // https://wiki.guildwars.com/wiki/The_Nightman_Cometh
            if foe.name == "Dhuum" {
                fighter = fighter.needs_rest();
                self.needs_ghosts = true;
            }
            // https://wiki.guildwars.com/wiki/Harbinger: only the Light of Seborhin and stolen health hurt it
            if foe.name == "Harbinger" {
                let stay =
                    Stay::new(single_skills::FOR_GOOD).gives(gw_sim::fight::Gives::Invulnerable);
                fighter = fighter.always(SkillId(0), stay);
            }
        }
        if let Some(foe) = &known
            && self.has_shell(foe)?
        {
            fighter = fighter.shell(level.into());
        }
        if known.as_ref().is_some_and(explodes_at_death) {
            fighter = effects::explodes(fighter, level);
        }
        let used = stats.iter().flat_map(|it| it.skills.keys());
        let mut used: BTreeSet<u32> = used.copied().collect();
        used.retain(|id| uses_it(&stats, *id, number));
        let mut build = Skills::default();
        if let Some(foe) = &known {
            let seen = used.iter().map(|id| plain_name(*id)).collect();
            let all = world::skills_of_foe(self.home, foe.id)?;
            let level = (level, is_hard);
            build = builds::choose(foe, &all, level, &self.places, &seen, number);
            used.retain(|id| !build.others.contains(&plain_name(*id)));
            if !is_hard {
                modes::keep_those_of_normal_mode(&mut used, &stats, foe, &build);
            }
            fighter = self.always(fighter, &all, &build.has, rank)?;
        }

        let mut foe = Foe::at(at.x, at.y)
            .model(ModelId(model))
            .health(health)
            .reach(weapon.reach);
        let staff = Stuff::new(STAFF).kind(KIND_OF_STAFF).rarity(WHITE);
        foe = foe
            .may_drop(DROPS_WANTED, Stuff::gold(GOLD_OF_FOE))
            .may_drop(DROPS_UNWANTED, staff);
        if is_boss {
            foe = foe.boss();
        }
        if let Some(far) = known.as_ref().and_then(|it| notices_within(&it.name)) {
            foe = foe.notices(far);
        }
        if used.contains(&creature_skills::TURTLES_OF_THE_GROVE) {
            foe = foe.notices(creature_skills::REACH_OF_TURTLES);
        }
        let habits = match &known {
            Some(foe) => world::habits(self.home, foe.id)?,
            None => Habits::default(),
        };
        if habits.is_passive || level <= PASSIVE_UP_TO {
            foe = foe.passive();
        }
        if habits.never_moves {
            foe = foe.moves(Moves::Never);
        } else if habits.only_flees {
            foe = foe.moves(Moves::OnlyFlees);
        }
        if known.as_ref().is_some_and(|it| it.fleshy == Some(false)) {
            foe = foe.no_corpse();
        }
        let creature = known.as_ref().and_then(|it| it.creature.as_deref());
        if creature == Some("Spirit") && habits.never_moves {
            foe = foe.spirit(weapons::plain_damage(&stats));
        }
        let is_army = |army: &String| army == LEAVE_MINIONS;
        if known
            .as_ref()
            .is_some_and(|it| it.armies.iter().any(is_army))
        {
            foe = foe.leaves_minions();
        }
        if let Some(profession) = profession {
            foe = foe.profession(profession);
        }
        let died: u32 = stats.iter().map(|it| it.died).sum();
        if let Some(foe) = &known
            && died < WELL_KNOWN
        {
            used.extend(self.unseen_skills(foe, &build.has, &used)?);
        }
        let mut forms = Vec::new();
        for (is_for, names) in &build.forms {
            let foe = known.as_ref().ok_or("nothing is known about it")?;
            let bar = self.unseen_skills(foe, names, &BTreeSet::new())?;
            // Those of a form are not there in the others
            used.retain(|id| {
                !names.contains(&plain_name(*id)) || build.has.contains(&plain_name(*id))
            });
            forms.push((*is_for, bar));
        }
        let bar: Vec<u32> = used.into_iter().collect();
        let all = forms.iter().flat_map(|(_, bar)| bar).chain(&bar);
        let all: Vec<u32> = all.copied().collect();
        self.learn(&all)?;
        if self.has_pet(&all) {
            let beast_mastery = rank(pets::BEAST_MASTERY);
            fighter = fighter.pet(pets::pet(&self.pets, None, level.into(), beast_mastery)?);
        }
        let mut read = |bar: &[u32]| -> Vec<SimSkill> {
            // Spirits of foes use skills too, such as "Pain (attack)"
            let own = bar
                .iter()
                .filter(|id| !skill_name(SkillId(**id)).contains("(attack)"));
            let own = own.filter(|id| {
                let skill = self.skills.get(id);
                !skill.is_some_and(|it| effects::is_not_used_by_foes(it, is_hard))
            });
            let own: Vec<u32> = own.copied().collect();
            let made = own.into_iter();
            made.filter_map(|id| {
                let made = self.skill(id, weapon.reach, &Arc::default(), &rank)?;
                Some(
                    match prepares::is_kept_up_by_foes(skill_name(SkillId(id))) {
                        true => made.kept_up(),
                        false => made,
                    },
                )
            })
            .collect()
        };
        for skill in read(&bar) {
            foe = foe.skill(skill);
        }
        for (is_for, form) in forms {
            foe = foe.form(is_for, read(&form));
        }
        if build.in_first_form {
            foe = foe.in_first_form();
        }
        for (caller, name, level) in OTHERS {
            let comes = all.iter().any(|id| skill_name(SkillId(*id)) == caller);
            if comes && let Some(other) = self.other(map, name, (level, true), at)? {
                foe = foe.other(other);
            }
        }
        Ok(foe.fighter(fighter))
    }

    /// Those of these skills that no recording shows. A foe that was hardly met has them all
    /// the same.
    fn unseen_skills(
        &mut self,
        foe: &KnownKind,
        names: &BTreeSet<String>,
        seen: &BTreeSet<u32>,
    ) -> Answer<Vec<u32>> {
        let mut unseen = Vec::new();
        for skill in world::skills_of_foe(self.home, foe.id)? {
            let name = skill.name.to_lowercase();
            let has = names.contains(&name);
            // The game can have several with this name, and another one was seen
            let was_seen = seen.iter().any(|id| {
                let seen = plain_name(*id);
                // Some say in brackets for which map they are, such as those of Siege Turtles
                seen.split(" (").next() == Some(&name)
            });
            let id = id_of(&skill);
            if let Some(id) = id
                && has
                && !was_seen
                && skill.name != SOUL_EXPLOSION
                && !last_effects::ALWAYS.contains(&skill.name.as_str())
            {
                self.skills.entry(id).or_insert(Arc::new(skill));
                unseen.push(id);
            }
        }
        Ok(unseen)
    }

    /// Skills that are always in effect. No recording can show them, but the wiki says who has them.
    fn always(
        &self,
        mut fighter: Fighter,
        skills: &[Skill],
        names: &BTreeSet<String>,
        rank: impl Fn(&str) -> u32,
    ) -> Answer<Fighter> {
        for skill in skills {
            let has = names.contains(&skill.name.to_lowercase());
            if !has || !last_effects::ALWAYS.contains(&skill.name.as_str()) {
                continue;
            }
            if let Some(id) = id_of(skill)
                && let Some(read) = effects::read(id, skill, &rank, 0.0)
            {
                for stay in read.skill.left_on_user() {
                    fighter = fighter.always(SkillId(id), stay.clone());
                }
            }
        }
        Ok(fighter)
    }

    /// Takes the points of its level off each hit, as Kappas do.
    fn has_shell(&self, foe: &KnownKind) -> Answer<bool> {
        let skills = world::skills_of_foe(self.home, foe.id)?;
        Ok(skills.iter().flat_map(|skill| &skill.does).any(|effect| {
            effect.what == "less_damage_taken"
                && effect
                    .only_if
                    .as_deref()
                    .is_some_and(|text| text.contains("creature's level"))
        }))
    }

    /// The player and the heroes of a recording, or without one those with the builds that were seen most in all recordings.
    fn party(&mut self, team: Option<&Path>) -> Answer<Party> {
        let _open = world::keep_open(self.home)?;
        match team {
            Some(recording) => self.party_of(&world::team(self.home, recording)?, usize::MAX),
            None => self.party_of(&world::builds(self.home)?, HEROES),
        }
    }

    /// The first player among them, and so many of the heroes.
    fn party_of(&mut self, builds: &[SeenBuild], heroes: usize) -> Answer<Party> {
        let _open = world::keep_open(self.home)?;
        let consumables = self.used()?;
        let player = builds.iter().find(|build| !build.is_hero);
        let player = player.ok_or("no party was recorded yet")?;
        let heroes = builds.iter().filter(|build| build.is_hero).take(heroes);
        let mut party = Vec::new();
        for (number, build) in heroes.enumerate() {
            let hero = self.character(build, &consumables)?;
            // Any heroes do: they only have to differ
            party.push((HeroId(1 + number as u32), hero));
        }
        Ok((self.character(player, &consumables)?, party))
    }

    /// What it wears and holds. Without a recording of that, it is the insignias that its profession wore in all of them.
    fn gear(&mut self, build: &SeenBuild) -> Answer<Gear> {
        let usual = match build.profession.as_deref() {
            Some("ritualist") => "RITUALIST_INSIGNIAS_SHAMANS",
            Some("mesmer") => "MESMER_INSIGNIAS_PRODIGYS",
            Some("necromancer") => "NECROMANCER_INSIGNIAS_MINION_MASTERS",
            _ => "",
        };
        let pieces = gear::PIECES.iter().map(|(kind, _, _)| Worn {
            kind: *kind,
            model: 0,
            sets: 0,
            damage: None,
            shield: None,
            needs: 0,
            customised: false,
            upgrades: vec![usual.to_owned()],
            mods: String::new(),
        });
        let usual: Vec<_> = pieces.collect();
        let worn = if build.worn.is_empty() {
            &usual
        } else {
            &build.worn
        };
        let on_bar = build.skills.iter().filter_map(|id| self.skills.get(id));
        let signets = on_bar.filter(|it| effects::kind_of(&it.skill_type) == SkillKind::Signet);
        let wearer = Wearer {
            ranks: &build.ranks,
            signets: signets.count(),
        };
        let upgrades = world::upgrades(self.home)?;
        let gear = Gear::read(worn, &upgrades, &wearer);
        for (name, what) in &gear.missing {
            let missing = self.missing.entry(name.clone()).or_default();
            missing.insert(what.clone());
        }
        Ok(gear)
    }

    /// The ranks of a recording have those in them that some enchantments add, such as Masochism, because heroes always keep them up.
    /// Here they come from the enchantment itself.
    fn without_own_ranks(&self, build: &SeenBuild) -> SeenBuild {
        let mut build = build.clone();
        if self.is_chosen {
            return build;
        }
        let used = build.skills.iter().filter(|id| !is_seldom(&build, id));
        let used: Vec<_> = used.filter_map(|id| self.skills.get(id)).collect();
        for skill in used {
            let kept_up = skill.does.iter().filter(|it| {
                it.what == "ranks"
                    && !it.less
                    && it.lasts.is_some()
                    && it.only_if.is_none()
                    && it.to.as_deref() == Some("self")
            });
            for effect in kept_up {
                let Some(Amount::Number(more)) = effect.amount else {
                    continue;
                };
                for name in effect.of.iter().flat_map(|of| words::attributes(of)) {
                    if let Some(rank) = build.ranks.get_mut(name) {
                        *rank = rank.saturating_sub(more as u32);
                    }
                }
            }
        }
        build
    }

    /// Whoever has a skill for a pet has one. Which animal it is, nobody has recorded.
    fn has_pet(&self, bar: &[u32]) -> bool {
        let mut skills = bar.iter().filter_map(|id| self.skills.get(id));
        skills.any(|it| pets::needs_pet(it))
    }

    fn character(&mut self, build: &SeenBuild, consumables: &[Consumable]) -> Answer<Character> {
        self.learn(&build.skills)?;
        let build = &self.without_own_ranks(build);
        let own = |what: &str| {
            let used = consumables.iter().filter(|it| it.whole_party);
            let found: Vec<i32> = used.filter_map(|it| it.gives.get(what).copied()).collect();
            found
        };
        // The recording has the numbers of the player with what it ate, and here that comes on top
        let eaten = |what: &str| {
            let eaten = consumables
                .iter()
                .filter(|it| !it.whole_party && !build.is_hero);
            let points = eaten.filter_map(|it| it.gives.get(what));
            points.sum::<i32>().unsigned_abs()
        };
        let most = |what: &str| own(what).into_iter().max().unwrap_or(0);
        // Each makes what is left shorter
        let part = |what: &str| {
            own(what)
                .iter()
                .map(|it| 1.0 - *it as f32 / 100.0)
                .product()
        };
        let sum = |what: &str| own(what).iter().sum::<i32>();

        let level = build.level.unwrap_or(LEVEL_OF_PLAYER);
        let profession = build.profession.as_deref().and_then(profession_of);
        let secondary = build.secondary.as_deref().and_then(profession_of);
        let more_ranks = eaten("ranks");
        let basics = self.basics.clone();
        let rank = |name: &str| match build.ranks.get(name) {
            // Recorded: a ritualist had 5 of Soul Reaping with and without food, because it is not of its professions
            Some(rank) if bonuses::can_have(profession, secondary, name) => {
                rank.saturating_sub(more_ranks)
            }
            Some(rank) => *rank,
            None if name == effects::HALF_THE_LEVEL => u32::from(level) / 2,
            None => basics.rank_of_title(name),
        };
        // One of each side counts. The health that they give too is in the health of the build already
        let blessings = basics.blessings.iter();
        let blessings = blessings.filter(|it| build.endless.contains(&it.effect));
        let blessings: BTreeMap<_, _> = blessings
            .map(|it| (&it.side, it.health_regeneration))
            .collect();
        let blessed: i32 = blessings.values().sum();
        let (casts, recharges): (f32, f32) = (part("faster_casting"), part("faster_recharge"));
        // Each multiplies: a player with Essence of Celerity, 20%, and a Birthday Cupcake, 25%, was recorded with 216 of 288 while
        // Crippled. The simulated game has the limit, because it is for skills too
        let faster = own("faster_move").into_iter();
        let faster: f32 = faster.map(|it| 1.0 + it as f32 / 100.0).product();
        // https://wiki.guildwars.com/wiki/Attack_speed: 33% at most, which take a third of the time
        let attacks = sum("faster_attack").max(most("faster_attack")).clamp(0, 33) as u32;
        let attacks = 100 * attacks / (100 - attacks);
        // https://wiki.guildwars.com/wiki/Infusion: heroes always are. For the player it is taken for granted, because recordings do
        // not have it
        // Each piece counts where it is hit
        let pieces = build.armor.unwrap_or([armor_of_character(profession); 5]);
        let least = pieces.into_iter().min().unwrap_or_default();
        let armor = least + weapons::shield(&build.worn);
        let kinds = [
            DamageKind::Physical,
            DamageKind::Cold,
            DamageKind::Earth,
            DamageKind::Fire,
            DamageKind::Lightning,
        ];
        let kinds = kinds.map(|kind| (kind, more_against(profession, kind)));
        let more = kinds.into_iter().filter(|(_, more)| *more > 0);
        let fighter = more.fold(Fighter::new(level.into()), |fighter, (kind, more)| {
            fighter.armor_against(kind, armor + more)
        });
        let fighter = fighter
            .infused(5)
            .armor(armor)
            .avoids_criticals(most("immune").clamp(0, 100) as u32)
            .lent_armor(sum("armor"))
            .stored_energy(basics.energy_of_energy_storage * rank(bonuses::ENERGY_STORAGE))
            .energy_pips(energy_of(profession).1)
            .less_damage(sum("less_damage_taken").max(0) as u32)
            .health_pips((sum("health_regeneration") + blessed) as f32)
            .attacks_faster(attacks)
            .faster_casts(casts)
            .recharges_in(recharges)
            .speed(SPEED)
            .moves_faster((faster * 100.0 - 100.0).round() as u32);
        let fighter = bonuses::of_fighter(fighter, rank);
        let places = [
            Piece::Chest,
            Piece::Legs,
            Piece::Feet,
            Piece::Hands,
            Piece::Head,
        ];
        let better = places.into_iter().zip(pieces);
        let better = better.filter(|(_, armor)| *armor > least);
        let fighter = better.fold(fighter, |fighter, (piece, armor)| {
            fighter.more_armor(MoreArmor {
                when: While::Always,
                against: Vec::new(),
                from: Vec::new(),
                piece: Some(piece),
                points: armor - least,
                is_bonus: false,
            })
        });
        let held = weapons::of_character(build, &self.weapons);
        let mut fighter = match &held {
            Some(held) => held
                .of_fighter(fighter, rank)
                .holds(weapons::number_in_skills(held.name)),
            None => fighter,
        };
        let reach = held.map_or(range::exact::SPELL, |it| it.reach);
        let mut ranks = Vec::new();
        for attribute in words::ATTRIBUTES {
            if bonuses::can_have(profession, secondary, attribute) {
                fighter = fighter.rank(attribute, rank(attribute));
                // The bot reads them
                let id = gw_data::skills::attribute(attribute);
                ranks.extend(id.map(|id| (AttributeId(id.0), rank(attribute))));
            }
        }
        for fixed in FIXED_RANKS {
            fighter = fighter.fixed_rank(fixed, rank(fixed));
        }
        for (attribute, needed, unmet) in weapons::needs(&build.worn, &build.ranks, basics.unmet) {
            fighter = fighter
                .fixed_rank(attribute, rank(attribute))
                .needs(attribute, needed, unmet);
        }
        let gear = Arc::new(self.gear(build)?);
        let mut fighter = gear.of_fighter(fighter);
        if self.has_pet(&build.skills) {
            let beast_mastery = rank(pets::BEAST_MASTERY);
            fighter = fighter.pet(pets::pet(
                &self.pets,
                build.pet.as_ref(),
                level.into(),
                beast_mastery,
            )?);
        }
        let usual_energy = if build.is_hero {
            ENERGY_OF_HERO
        } else {
            ENERGY_OF_PLAYER
        };
        // Whoever has ashes in its hands instead of a weapon has less, and is seen with both numbers
        let energy = build.max_energy.unwrap_or(usual_energy);
        let on_bar = build.skills.iter().filter_map(|id| self.skills.get(id));
        let mut kinds = on_bar.map(|it| effects::kind_of(&it.skill_type));
        let other = build
            .other_energy
            .filter(|_| kinds.any(|it| it == SkillKind::Item));
        let other = other.unwrap_or(energy);
        // A recording does not tell which of the two is with the weapon, and few weapons take energy
        let (energy, other) = match self.is_chosen {
            true => (energy, other),
            false => (energy.max(other), energy.min(other)),
        };
        fighter = fighter.energy_of_weapon(energy as i32 - other as i32);
        let health = build.max_health.unwrap_or(basics.health);
        let mut character = Character::new()
            .health(health.saturating_sub(eaten("max_health")))
            .energy(energy.saturating_sub(eaten("max_energy")))
            .reach(reach)
            .fighter(fighter);
        if let Some(profession) = profession {
            character = character.professions(profession, secondary);
        }
        for (attribute, rank) in ranks.into_iter().filter(|(_, rank)| *rank > 0) {
            character = character.attribute(attribute, rank);
        }
        for id in build.skills.iter().filter(|id| **id != 0) {
            let Some(skill) = self.skill(*id, reach, &gear, &rank) else {
                continue;
            };
            let mut does = self.skills[id].does.iter();
            let waits = does.any(|it| FOR_SOMEBODY_WHO_NEEDS_IT.contains(&it.what.as_str()));
            // Out of the bar, and not only switched off: the bot switches skills on
            if !(build.is_hero && is_seldom(build, id) && !waits) {
                character = character.skill(skill);
            }
        }
        Ok(character)
    }
}

/// https://wiki.guildwars.com/wiki/Afflicted: all of them do, also those whose own page does not list the skill.
fn explodes_at_death(foe: &world::KnownKind) -> bool {
    foe.creature.as_deref() == Some(AFFLICTED)
        || foe.skills.iter().any(|it| it.name == SOUL_EXPLOSION)
}

fn is_seldom(build: &SeenBuild, skill: &u32) -> bool {
    let used = build.used.get(skill).copied().unwrap_or(0);
    f64::from(used) * SELDOM < build.fight_seconds
}

/// Whether a group runs on its patrol, from how often it was seen with which speed in hard mode.
fn runs_on_patrol(speeds: &Counts) -> bool {
    let looks = |is_run: bool| -> u32 {
        let fits = |speed: &str| speed.parse().is_ok_and(|it: f32| (it > WALKING) == is_run);
        let looks = speeds.iter().filter(|(speed, _)| fits(speed));
        looks.map(|(_, count)| count).sum()
    };
    looks(true) >= RUNS_IN_LOOKS.max(looks(false) + 1)
}

/// The speed that a kind has without hard mode, from the most frequent one of those that were counted in steps of 10. Without hard mode
/// all that are known are tens too, 60 to 150 on patrol and 200 to 360 running, apart from [`SPEED`]. The mode of the first numbers
/// decides, and the other one only if nobody moved in it. `at_least` is for hard mode.
fn own_speed(
    seen: &[&Numbers],
    counts: impl Fn(&Numbers) -> &Counts,
    at_least: f32,
) -> Option<f32> {
    let first = seen.first()?.hard;
    [first, !first].into_iter().find_map(|is_hard| {
        let faster = match is_hard {
            true => (100 + MOVES_FASTER_IN_HARD_MODE) as f32 / 100.0,
            false => 1.0,
        };
        let at_least = match is_hard {
            true => at_least,
            false => at_least * 100.0 / (100 + MOVES_FASTER_IN_HARD_MODE) as f32,
        };
        let mut times = BTreeMap::new();
        let seen = seen.iter().filter(|it| it.hard == is_hard);
        for (speed, count) in seen.flat_map(|it| counts(it)) {
            let speed: f32 = speed.parse().ok()?;
            if speed >= at_least {
                *times.entry(speed as u32).or_default() += *count;
            }
        }
        let most = times.into_iter();
        let (speed, _) = most.max_by_key(|(_, count): &(u32, u32)| *count)?;
        let tens = (speed as f32 / 10.0 / faster).round();
        Some(if tens == 29.0 { SPEED } else { tens * 10.0 })
    })
}

/// Foes that notice the party from further away than all others, by their pages in the wiki. How far it is for the River Skale Brood it
/// does not say.
fn notices_within(name: &str) -> Option<f32> {
    match name {
        // "about spirit range"
        "Siege Turtle" | "Siege Wurm" => Some(range::SPIRIT),
        // "two to three times the normal aggro range", and "much like Kournan Spotters"
        "Kournan Spotter" | "Molotov Rocktail" | "River Skale Brood" => {
            Some(2.5 * range::MOB_AGGRO)
        }
        _ => None,
    }
}

/// To the end of the way and back. The database has the way of only one foe, and the others walk beside it as they stood at first.
fn patrol(way: &[(i32, i32)], at: Position) -> Vec<Position> {
    let Some(&(x, y)) = way.first() else {
        return Vec::new();
    };
    let beside = |(to_x, to_y): &(i32, i32)| {
        Position::new(at.x + (to_x - x) as f32, at.y + (to_y - y) as f32)
    };
    let there = way.iter().skip(1).map(beside);
    let back = way.iter().rev().skip(1).map(beside);
    there.chain(back).collect()
}

fn profession_of(name: &str) -> Option<Profession> {
    let mut all = Profession::ALL.into_iter();
    all.find(|it| format!("{it:?}").eq_ignore_ascii_case(name))
}

/// Points of energy of a foe. The wiki does not say how many. In hard mode it is a third more, see [`ENERGY_IN_HARD_MODE`]. In recordings each point that Energy Surge took did 7 damage, so
/// those with less than 77 tell what the foe had left, and with what it had used and lost before, what it had at first: 26 to 27 in 19 of
/// 34 cases with warriors, 40 to 48 in 4 of 5 with assassins, who get some back, and 65 to 73 in 9 of 13 with monks, ritualists and
/// mesmers. Rangers used up to 43.
fn energy_of_foe(profession: Option<Profession>, stored: u32, is_hard: bool) -> u32 {
    let usual = match profession {
        Some(Profession::Warrior) => 20,
        Some(Profession::Ranger | Profession::Assassin) => 30,
        // None was recorded
        Some(Profession::Dervish | Profession::Paragon) => 30,
        _ => 50,
    };
    let more = if is_hard { ENERGY_IN_HARD_MODE } else { 1.0 };
    ((usual + stored) as f32 * more).round() as u32
}

/// Points and arrows of energy that a character of the profession has without anything else.
fn energy_of(profession: Option<Profession>) -> (u32, f32) {
    // https://wiki.guildwars.com/wiki/Energy
    match profession {
        Some(Profession::Warrior) => (20, 2.0),
        Some(Profession::Paragon) => (30, 2.0),
        Some(Profession::Ranger) => (25, 3.0),
        Some(Profession::Assassin | Profession::Dervish) => (25, 4.0),
        _ => (30, 4.0),
    }
}

/// Of the best armor, without insignias. https://wiki.guildwars.com/wiki/Armor_rating
fn armor_of_character(profession: Option<Profession>) -> i32 {
    match profession {
        Some(Profession::Warrior | Profession::Paragon) => 80,
        Some(Profession::Ranger | Profession::Assassin | Profession::Dervish) => 70,
        _ => 60,
    }
}

/// What the armor of a profession has more against a kind of damage. https://wiki.guildwars.com/wiki/Armor_rating
fn more_against(profession: Option<Profession>, kind: DamageKind) -> i32 {
    match (profession, kind) {
        (Some(Profession::Warrior), kind) if kind.is_physical() => 20,
        (
            Some(Profession::Ranger),
            DamageKind::Cold | DamageKind::Earth | DamageKind::Fire | DamageKind::Lightning,
        ) => 30,
        _ => 0,
    }
}

/// From this level on, more levels do not give more armor.
const MOST_LEVELS_OF_ARMOR: u8 = 20;
/// The best shield. All recorded fighters with one had it in hard mode, whatever they have in normal mode.
const ARMOR_OF_SHIELD: i32 = 16;
/// Ten kinds of bosses of level 27 and 28, of five professions, had exactly this much more than other foes in recordings. The wiki
/// has nothing about it.
const MORE_ARMOR_OF_BOSSES: i32 = 12;

/// What a foe has against a kind of damage that the wiki does not list, such as chaos: the most frequent of the listed ones without what
/// its profession has more. Warriors took 6.8 to 8.2 from wands with chaos damage in recordings, and 9.8 to 11.8 without their shields.
fn usual_armor(
    armor: &BTreeMap<String, i32>,
    more_against: impl Fn(DamageKind) -> i32,
) -> Option<i32> {
    let listed = armor.iter().filter_map(|(name, points)| {
        let (_, kind) = KINDS_OF_ARMOR.iter().find(|(other, _)| other == name)?;
        Some(points - more_against(*kind))
    });
    let mut counts = BTreeMap::new();
    for points in listed {
        *counts.entry(points).or_insert(0) += 1;
    }
    let most = counts.iter().rev().max_by_key(|(_, count)| **count);
    most.map(|(points, _)| *points)
}

/// Against which kinds of damage the wiki lists the armor of foes.
const KINDS_OF_ARMOR: [(&str, DamageKind); 7] = [
    ("cold", DamageKind::Cold),
    ("earth", DamageKind::Earth),
    ("fire", DamageKind::Fire),
    ("lightning", DamageKind::Lightning),
    ("blunt", DamageKind::Blunt),
    ("piercing", DamageKind::Piercing),
    ("slashing", DamageKind::Slashing),
];

/// From the wiki if it has it, or else what a foe of its level and profession has. `shield` is the armor of the one that it holds,
/// which counts if the armor was not recorded, and the wiki does not have it in its number yet.
///
/// The wiki has the armor of normal mode, where the same foe can have 20 levels less. What Channeled Strike did to 47 kinds of
/// foes in recordings comes before it: 100 for a Crimson Skull Raider at level 22, with 49 against lightning at level 3 in the wiki.
fn armor_of_foe(
    fighter: Fighter,
    (level, is_boss): (u8, bool),
    profession: Option<Profession>,
    known: Option<&KnownKind>,
    seen: SeenArmor,
    shield: i32,
) -> Fighter {
    // Tables profession and armor_against of world.db
    let is_fighter = matches!(profession, Some(Profession::Warrior | Profession::Paragon));
    let more = match profession {
        _ if is_fighter => 20,
        Some(Profession::Ranger | Profession::Assassin | Profession::Dervish) => 10,
        _ => 0,
    };
    let more_against = |kind: DamageKind| more_against(profession, kind);
    let of_levels = |level: u8| 3 * i32::from(level.min(MOST_LEVELS_OF_ARMOR));
    let given = known
        .map(|known| &known.armor)
        .filter(|armor| !armor.is_empty());
    let levels = known
        .map(|known| known.levels.as_slice())
        .unwrap_or_default();
    let normal = levels.iter().find(|(_, hard)| *hard == Some(level));
    let normal = normal
        .or(levels.first())
        .map_or(level, |(normal, _)| *normal);
    let normal = seen.level.unwrap_or(normal);
    // Not known which physical kind. Most foes have the same armor against all three
    let kinds = KINDS_OF_ARMOR
        .into_iter()
        .chain([("blunt", DamageKind::Physical)]);
    let points = |(name, kind): (&str, DamageKind)| {
        let Some(armor) = given else {
            let of_boss = if is_boss { MORE_ARMOR_OF_BOSSES } else { 0 };
            return of_levels(level) + more + more_against(kind) + of_boss + shield;
        };
        let own = armor.get(name).or(armor.get("all")).copied();
        let own = own.or(usual_armor(armor, more_against));
        let own = own.unwrap_or(of_levels(normal) + more);
        // A fighter with a shield gets a better one with its levels
        let usual = of_levels(normal) + more + more_against(kind);
        let has_shield = is_fighter && own > usual + 3;
        if has_shield && normal < MOST_LEVELS_OF_ARMOR && level >= MOST_LEVELS_OF_ARMOR {
            return of_levels(level) + more + more_against(kind) + ARMOR_OF_SHIELD;
        }
        let shield = if has_shield { 0 } else { shield };
        own + of_levels(level) - of_levels(normal) + shield
    };
    let other = seen.lightning.map_or(0, |seen| {
        seen - points(("lightning", DamageKind::Lightning))
    });
    let fighter = fighter.armor(points(("all", DamageKind::Other)) + other);
    kinds.fold(fighter, |fighter, (name, kind)| {
        fighter.armor_against(kind, points((name, kind)) + other)
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn runs_keep_their_order_and_one_that_fails_stops_no_other() {
        let all: Vec<u64> = (0..50).collect();
        let twice = all_at_once(&all, |it| {
            // The first ones take longest
            std::thread::sleep(Duration::from_micros(500 - 10 * it));
            assert_ne!(*it, 7, "this one fails");
            2 * it
        });
        let expected = all.iter().map(|it| (*it != 7).then_some(2 * it));
        assert_eq!(twice, expected.collect::<Vec<_>>());
        assert!(all_at_once(&[], |it: &u64| *it).is_empty());
    }

    /// Sunqua Vale and the party, as the database in this repository has them.
    #[test]
    fn a_recorded_map_can_be_loaded_with_the_party() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut loader = Loader::new(&home).unwrap();
        let place = loader.map(MapId(238), None).unwrap();
        assert!(place.foes.len() >= 130, "{}", place.foes.len());
        let (_, heroes) = loader.party(None).unwrap();
        assert_eq!(heroes.len(), HEROES);
        assert!(loader.map(MapId(9_999), None).is_err());
    }

    /// In the recording of Arborstone three groups of Luxons came at once when the player was at -11784, 2942 near Stone Singer Oswalt. The
    /// closest stood 2,000 away, and the others 3,000. All ran there.
    #[test]
    fn luxons_come_for_a_stone_singer_from_afar() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let place = Loader::new(&home).unwrap().map(MapId(244), None).unwrap();
        // They cannot kill it, and so they have no reason to go away again
        let player = Character::new().health(1_000_000);
        let sim = Scenario::new(place.build()).player(player).seed(1).start();
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let singer = Position::new(-11_784.0, 2_942.0);
        let come = || -> BTreeMap<u32, f32> {
            let foes = sim.world(|world| world.foes());
            let luxons = foes
                .iter()
                .filter(|it| (3_620..3_628).contains(&it.model.0));
            let away = luxons.map(|it| (it.id.0, it.position.distance_to(singer)));
            away.filter(|(_, away)| *away < 4_000.0).collect()
        };
        // Where one of the groups comes from
        sim.world(|world| world.put_player(Position::new(-9_701.0, 5_658.0)));
        session.sleep(Duration::from_secs(4)).unwrap();
        assert!(come().is_empty());
        sim.world(|world| world.put_player(singer));
        session.sleep(Duration::from_secs(3)).unwrap();
        let first = come();
        assert_eq!(first.len(), 8);
        session.sleep(Duration::from_secs(3)).unwrap();
        let later = come();
        let runs = |(id, away): (&u32, &f32)| later[id] < 1_300.0 || later[id] < away - 500.0;
        assert!(first.iter().all(runs), "{first:?}, {later:?}");
    }

    /// What happens on a map with the party of the database in this time, and twice in a second where everybody is.
    fn happens(map: MapId, time: Duration, leaves_nobody_out: bool) -> Vec<String> {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut loader = Loader::new(&home).unwrap();
        let (player, heroes) = loader.party(None).unwrap();
        let scenario = Scenario::new(loader.map(map, None).unwrap().build()).player(player);
        let heroes = heroes.into_iter();
        let scenario = heroes.fold(scenario, |all, (id, hero)| all.hero(id, hero));
        let sim = scenario.hard_mode().seed(1).start();
        sim.world(|world| {
            world.after(time, |world| world.close_client());
            if leaves_nobody_out {
                world.leave_nobody_out();
            }
        });
        let places = events::watch(&sim);
        let file = read_file(&home.join(BOT), SystemTime::now()).unwrap();
        let mut choices = Choices::new(Districts::Europe, Difficulty::Hard);
        assert!(choices.read_skill_rules(&home.join("skills")).is_empty());
        let bot = JsonBot::new(&file, choices).unwrap();
        let _ = bot.run(&Session::new(&sim, Control::new(), 1, |_| {}));
        let places = places.lock().unwrap();
        let places = places.iter().map(|(_, line)| line.clone());
        let log = sim.log();
        let log = log.iter().map(|entry| format!("{entry:?}"));
        places.chain(log).collect()
    }

    /// Most of the time is saved by not looking at those to whom nothing can happen. Whoever forgets somebody there changes what happens,
    /// and seldom so much that anybody sees it.
    #[test]
    fn nobody_is_left_out_to_whom_something_happens() {
        // Saoshang Trail and Kinya Province. The longer it goes the more it finds
        let maps = [(313, 150), (236, 50)];
        let all = maps.map(|(map, seconds)| [false, true].map(|slow| (map, seconds, slow)));
        let runs = all_at_once(&all.concat(), |(map, seconds, slow)| {
            happens(MapId(*map), Duration::from_secs(*seconds), *slow)
        });
        for (both, (map, _)) in runs.chunks(2).zip(maps) {
            let [Some(fast), Some(slow)] = both else {
                panic!("a run of map {map} has failed");
            };
            let other = std::iter::zip(fast, slow).find(|(fast, slow)| fast != slow);
            assert_eq!(other, None, "map {map}");
            assert_eq!(fast.len(), slow.len(), "map {map}");
        }
        // Without a fight the test would say nothing
        let lines = || runs.iter().flatten().flatten();
        for what in ["Hurt", "Healed", "EffectBegun", "Shot"] {
            let count = lines().filter(|it| it.contains(what)).count();
            assert!(count >= 40, "{what} {count}");
        }
    }

    /// Drazach Thicket has one.
    #[test]
    fn doors_that_were_closed_in_a_recording_are_closed() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let place = Loader::new(&home).unwrap().map(MapId(195), None).unwrap();
        let sim = Scenario::new(place.build()).start();
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        assert_eq!(session.closed_planes().unwrap(), [23]);
    }

    /// Drazach Thicket has nine in the files of the game, and four of them are in connections.txt.
    #[test]
    fn a_simulated_map_has_all_its_exits_and_the_party_begins_outside_of_them() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let place = Loader::new(&home).unwrap().map(MapId(195), None).unwrap();
        let scenario = Scenario::new(place.build());
        let sim = portals::behind(&place.portals, &[place.id], scenario).start();
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let exits = session.walkable().unwrap().exits.unwrap();
        assert_eq!(exits.len(), 9);
        let away = |at: Position| exits.iter().map(move |exit| exit.distance_to(at));
        assert!(away(place.start).all(|away| away > 500.0));
        let mut shrines = place.shrines.iter();
        assert!(shrines.all(|(shrine, _)| away(*shrine).all(|away| away > 100.0)));
    }

    /// The one from Bukdek Byway to The Marketplace takes the party 2,904 before the place that the client has for it.
    #[test]
    fn an_exit_that_begins_early_takes_the_party_there() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let place = Loader::new(&home).unwrap().map(MapId(240), None).unwrap();
        let begins = Position::new(-13_837.0, -11_274.0);
        // Nobody comes in or is revived on the ground between the two
        let mut stands = place.shrines.iter().map(|(shrine, _)| *shrine);
        let is_between = |at: Position| (-14_600.0..-13_300.0).contains(&at.x) && at.y < begins.y;
        assert!(!is_between(place.start) && !stands.any(is_between));

        let sim =
            portals::behind(&place.portals, &[place.id], Scenario::new(place.build())).start();
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let exits = session.walkable().unwrap().exits.unwrap();
        assert!(exits.contains(&Position::new(-14_071.0, -14_169.0)));
        assert!(!exits.contains(&begins));
        let id = || session.map().unwrap().id;
        sim.world(|world| world.put_player(Position::new(begins.x, begins.y + 300.0)));
        session.send(gw_core::Command::Move(begins)).unwrap();
        session.sleep(Duration::from_millis(100)).unwrap();
        assert_eq!(id(), MapId(240));
        session.sleep(Duration::from_secs(4)).unwrap();
        assert_eq!(id(), MapId(303));
    }

    /// Recorded looks at Sickened Lynxes and most other kinds. Speeds below 250 are those of foes that walk or that something slows.
    #[test]
    fn the_own_speed_of_a_kind_is_the_usual_one_without_hard_mode() {
        let own_in = |is_hard, seen: &[(&str, u32)], at_least| {
            let seen: Counts = seen
                .iter()
                .map(|(at, times)| (at.to_string(), *times))
                .collect();
            let numbers = |hard| Numbers {
                hard,
                speed: seen.clone(),
                ..Numbers::default()
            };
            own_speed(&[&numbers(is_hard)], |it| &it.speed, at_least)
        };
        let own = |seen: &[(&str, u32)], at_least| own_in(true, seen, at_least);
        let lynx = [("130", 20), ("200", 295), ("480", 126), ("390", 4)];
        assert_eq!(own(&lynx, SLOWEST_RUN), Some(360.0));
        assert_eq!(own(&lynx, SLOWEST_PATROL), Some(150.0));
        assert_eq!(own(&[("190", 90), ("380", 40)], SLOWEST_RUN), Some(288.0));
        assert_eq!(own(&[("130", 9)], SLOWEST_RUN), None);
        // As recorded in normal mode on 2026-12-26. 120 on patrol is what 160 is in hard mode
        let seen = [("120", 40), ("290", 30), ("400", 5)];
        assert_eq!(own_in(false, &seen, SLOWEST_RUN), Some(SPEED));
        assert_eq!(own_in(false, &[("120", 40)], SLOWEST_PATROL), Some(120.0));
    }

    #[test]
    fn only_a_group_that_was_mostly_seen_running_runs_on_its_patrol() {
        let runs = |seen: &[(&str, u32)]| {
            let seen = seen.iter().map(|(at, times)| (at.to_string(), *times));
            runs_on_patrol(&seen.collect())
        };
        // Groups of Rhea's Crater, one of them with foes that catch up with the others
        assert!(runs(&[("380", 58)]));
        assert!(runs(&[("130", 3), ("290", 4), ("380", 10)]));
        assert!(!runs(&[("130", 40), ("380", 9)]));
        assert!(!runs(&[("380", 2)]));
        assert!(!runs(&[]));
    }

    /// The wiki lists the armor of a Jade Brotherhood Knight and of an Am Fah Marksman against seven kinds of damage, without chaos. The
    /// shield of the knight counts against it, and what armor of rangers has more against the elements does not.
    #[test]
    fn a_foe_has_its_armor_against_kinds_of_damage_that_the_wiki_does_not_list() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let armored = |name, profession| {
            let known = world::known_foes(&home, name).unwrap();
            let known = known.iter().find(|it| it.levels.contains(&(20, Some(26))));
            let fighter = Fighter::new(26);
            let unseen = SeenArmor::default();
            armor_of_foe(fighter, (26, false), Some(profession), known, unseen, 0)
        };
        let knight = armored("Jade Brotherhood Knight", Profession::Warrior);
        assert_eq!(knight.armor_of(DamageKind::Other), 95);
        assert_eq!(knight.armor_of(DamageKind::Slashing), 115);
        let marksman = armored("Am Fah Marksman", Profession::Ranger);
        assert_eq!(marksman.armor_of(DamageKind::Other), 70);
        assert_eq!(marksman.armor_of(DamageKind::Fire), 100);
    }

    /// https://wiki.guildwars.com/wiki/Energy#Energy_regeneration, without what armor adds.
    #[test]
    fn everybody_of_the_party_has_the_energy_arrows_of_the_profession() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut loader = Loader::new(&home).unwrap();
        let arrows = [
            ("warrior", 2),
            ("paragon", 2),
            ("ranger", 3),
            ("dervish", 4),
            ("monk", 4),
        ];
        for (profession, arrows) in arrows {
            let build = SeenBuild {
                profession: Some(profession.to_owned()),
                ..SeenBuild::default()
            };
            let made = format!("{:?}", loader.character(&build, &[]).unwrap());
            let part = format!("energy_pips: {arrows}.0");
            assert!(made.contains(&part), "{profession}: {made}");
        }
    }

    /// Armor of Salvation is for the whole party, and War Supplies are for the player. All recordings show both, and 1 and 2 arrows.
    #[test]
    fn the_player_has_what_a_feast_gives_on_top_of_its_own() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut loader = Loader::new(&home).unwrap();
        let build = SeenBuild {
            profession: Some("ritualist".to_owned()),
            max_health: Some(775),
            max_energy: Some(72),
            ranks: BTreeMap::from([
                ("Channeling Magic".to_owned(), 19),
                ("Soul Reaping".to_owned(), 5),
            ]),
            ..SeenBuild::default()
        };
        let used = loader.used().unwrap();
        let player = format!("{:?}", loader.character(&build, &used).unwrap());
        let own = [
            " health: 575,",
            " energy: 52,",
            " health_pips: 1.0,",
            "\"Channeling Magic\": 17",
            " energy_of_dead: 5,",
        ];
        for part in own {
            assert!(player.contains(part), "{part}: {player}");
        }
        let food = loader.food().unwrap();
        let food = food.iter().map(|(_, stay)| format!("{stay:?}"));
        let food: String = food.collect();
        for (gives, times) in [
            ("Health(100)", 2),
            ("Energy(10)", 2),
            ("MoreRanks(All, 1)", 2),
            ("HealthPips(1.0)", 1),
            ("Armor(5)", 1),
            ("FasterMove(25)", 1),
            ("FasterAttack(25)", 1),
            ("FasterCast(All, 15)", 1),
        ] {
            assert_eq!(food.matches(gives).count(), times, "{gives}: {food}");
        }
    }

    /// https://wiki.guildwars.com/wiki/Blessing_of_the_Luxons: 3 of health, and both together give 6. Armor of Salvation gives 1.
    #[test]
    fn the_blessing_of_a_priest_heals_whoever_was_recorded_with_it() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut loader = Loader::new(&home).unwrap();
        let used = loader.used().unwrap();
        // Hard mode, and then with the blessings
        for (endless, pips) in [
            (vec![1912], "1.0"),
            (vec![1912, 1946], "4.0"),
            (vec![1946, 1947], "4.0"),
            (vec![1946, 912], "7.0"),
        ] {
            let build = SeenBuild {
                profession: Some("ritualist".to_owned()),
                endless: endless.iter().copied().collect(),
                ..SeenBuild::default()
            };
            let made = format!("{:?}", loader.character(&build, &used).unwrap());
            let part = format!(" health_pips: {pips},");
            assert!(made.contains(&part), "{endless:?}: {part}: {made}");
        }
    }

    /// Only those with an item spell are seen with two numbers because of it.
    #[test]
    fn the_energy_of_a_weapon_is_known_from_those_who_hold_ashes() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut loader = Loader::new(&home).unwrap();
        // Protective Was Kaolai and Mend Body and Soul
        for (skill, of_weapon, most) in [(1219, 10, 50), (1234, 0, 40)] {
            loader.learn(&[skill]).unwrap();
            let build = SeenBuild {
                profession: Some("ritualist".to_owned()),
                skills: vec![skill],
                max_energy: Some(40),
                other_energy: Some(50),
                ..SeenBuild::default()
            };
            let made = format!("{:?}", loader.character(&build, &[]).unwrap());
            for part in [
                format!("energy_of_weapon: {of_weapon}"),
                format!(" energy: {most},"),
            ] {
                assert!(made.contains(&part), "{part}: {made}");
            }
        }
    }

    /// Bloodsong was switched off for a hero that used it 7 times in 2,565 s. On eight maps "Fall Back!" was as seldom, because hardly anybody
    /// walked hurt in fights, and heroes had it all the same.
    #[test]
    fn a_hero_keeps_what_is_only_for_somebody_who_needs_it() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut loader = Loader::new(&home).unwrap();
        // Bloodsong, "Fall Back!" and Shatter Hex
        let skills = [1253, 1595, 67];
        loader.learn(&skills).unwrap();
        let build = SeenBuild {
            is_hero: true,
            profession: Some("ritualist".to_owned()),
            skills: skills.to_vec(),
            fight_seconds: 2_565.0,
            used: skills.iter().map(|id| (*id, 7)).collect(),
            ..SeenBuild::default()
        };
        let made = format!("{:?}", loader.character(&build, &[]).unwrap());
        let has = |id: u32| made.contains(&format!("id: SkillId({id})"));
        assert_eq!(skills.map(has), [false, true, true]);
    }

    /// https://wiki.guildwars.com/wiki/Volfen_Blessing: the attacks of the wolf, and the totem that ends the form.
    #[test]
    fn a_form_brings_its_own_skills() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut loader = Loader::new(&home).unwrap();
        loader.learn(&[2379]).unwrap();
        let rank = |_: &str| 5;
        let gear = Arc::new(Gear::default());
        let made = loader.skill(2379, 0.0, &gear, &rank).unwrap();
        let text = format!("{made:?}");
        let place = |id: u32| text.find(&format!("id: SkillId({id})")).unwrap();
        let places = [2379, 2380, 2381, 2382, 2383, 2389].map(place);
        assert!(places.is_sorted(), "{places:?}");
        assert!(loader.missing.is_empty(), "{:?}", loader.missing);
    }

    /// The bot waits until the player does not look like casting any more. In recordings that was 0.22 s after a Bloodsong and 0.52 s after
    /// Summon Spirits. Pain is a ritual that nobody has looked at.
    #[test]
    fn skills_look_like_casting_for_as_long_as_recorded() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut loader = Loader::new(&home).unwrap();
        loader.learn(&[1253, 2100, 1247]).unwrap();
        let gear = Arc::new(Gear::default());
        for (id, looks) in [(1253, 220), (2100, 520), (1247, 240)] {
            let made = loader.skill(id, 0.0, &gear, &|_| 12).unwrap();
            let text = format!("{made:?}");
            assert!(text.contains(&format!("poses: {looks}ms")), "{id}: {text}");
        }
    }

    /// Each disguise and mount brings all its skills, and all of them can be simulated.
    #[test]
    fn a_disguise_brings_its_whole_bar() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut loader = Loader::new(&home).unwrap();
        for form in &mission_skills::FORMS {
            if form.name.ends_with(" Blessing") || form.name == "Ursan Aura" {
                continue;
            }
            let made = loader.given(&form.name.to_lowercase()).unwrap();
            let text = format!("{made:?}");
            for id in form.bar {
                let part = format!("id: SkillId({id})");
                assert!(text.contains(&part), "{}: {part}", form.name);
            }
        }
        assert!(loader.missing.is_empty(), "{:?}", loader.missing);
        // What a place does to everybody can be given too
        let slow = format!("{:?}", loader.given("Domain of Slow").unwrap());
        assert!(slow.contains("SlowerMove(30)"), "{slow}");
        let everywhere = format!("{:?}", loader.given("the way of one").unwrap());
        assert!(everywhere.contains("HealedMoreAlone"), "{everywhere}");
        assert!(loader.given("No Such Thing").is_err());
    }

    /// https://wiki.guildwars.com/wiki/Jaya_Bluffs: the yetis and the Sensali fight each other.
    #[test]
    fn foes_of_a_map_have_the_rivals_that_the_wiki_names() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let loader = Loader::new(&home).unwrap();
        let named = |start: &str| {
            let of = |kind: &&Kind| kind.name.as_ref().is_some_and(|it| it.starts_with(start));
            loader.kinds.values().find(of).unwrap().model
        };
        let fight = |map: u32, one: &str, other: &str| {
            let (one, other) = (named(one), named(other));
            let camps = loader.camps(MapId(map), &[one, other].into()).unwrap();
            camps[&one].fights.contains(&camps[&other].number)
        };
        assert!(fight(196, "Mountain Yeti", "Sensali Claw"));
        // https://wiki.guildwars.com/wiki/Boreas_Seabed_(explorable_area), and an Outcast by its affiliation
        assert!(fight(247, "Naga Warrior", "Outcast Assassin"));
        assert!(fight(247, "Naga Warrior", "Geoffer Pain Bringer"));
        assert!(!fight(247, "Outcast Assassin", "Geoffer Pain Bringer"));
        // https://wiki.guildwars.com/wiki/Rhea's_Crater
        assert!(fight(202, "Lorelle Jade Cutter", "Oni"));
        assert!(!fight(202, "Lorelle Jade Cutter", "Outcast Assassin"));
        // Recorded in Gyala Hatchery, where the wiki has fish and Leviathans as rivals too
        assert!(fight(144, "Creeping Carp", "Outcast Assassin"));
        assert!(!fight(144, "Creeping Carp", "Leviathan Claw"));
        // Recorded in Mourning Veil Falls, where the wiki has Wardens as the rivals of all others
        assert!(fight(209, "Mantis Hunter", "Stone Scale Kirin"));
        assert!(fight(209, "Mantis Hunter", "Warden of Earth"));
        assert!(!fight(209, "Warden of Earth", "Stone Scale Kirin"));
        // Recorded in Mount Qinkai, also for the bosses of the Yetis
        assert!(fight(200, "Yeti", "Rot Wallow"));
        assert!(fight(200, "Tomton Spiriteater", "Rot Wallow"));
        assert!(!fight(200, "Yeti", "Tomton Spiriteater"));
        // Recorded in Sunjiang District and Maishang Hills
        assert!(!fight(256, "Warrior's Construct", "Afflicted Monk"));
        assert!(fight(199, "Naga Warrior", "Rot Wallow"));
    }

    #[test]
    fn every_afflicted_explodes_at_death_even_if_its_page_does_not_list_it() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let explodes = |name: &str| explodes_at_death(&world::known_foes(&home, name).unwrap()[0]);
        assert!(explodes("Afflicted Ravager") && explodes("Afflicted Monk"));
        assert!(!explodes("Sensali Claw"));
    }

    #[test]
    fn a_foe_gets_skills_that_no_recording_shows() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut loader = Loader::new(&home).unwrap();
        let claw = world::known_foes(&home, "Sensali Claw").unwrap().remove(0);
        let names = |ids: Vec<u32>| -> BTreeSet<_> {
            ids.into_iter().map(|id| skill_name(SkillId(id))).collect()
        };
        // https://wiki.guildwars.com/wiki/Sensali_Claw
        let all = [
            "Crippling Dagger",
            "Desperate Strike",
            "Fox Fangs",
            "Locust's Fury",
            "Repeating Strike",
        ];
        let own: BTreeSet<_> = all.iter().map(|it| it.to_lowercase()).collect();
        let unseen = loader.unseen_skills(&claw, &own, &BTreeSet::new()).unwrap();
        assert_eq!(names(unseen.clone()), BTreeSet::from(all));
        let seen = BTreeSet::from([unseen[0]]);
        let left = loader.unseen_skills(&claw, &own, &seen).unwrap();
        assert_eq!(left, unseen[1..]);
    }

    /// https://wiki.guildwars.com/wiki/Boss
    #[test]
    fn bosses_of_prophecies_are_not_twice_as_strong() {
        // The campaign is one of the places of a map
        let is_strong = |map: u32, campaign: &str| {
            let places = ["The Northlands".to_owned(), campaign.to_owned()];
            are_bosses_strong(MapId(map), &places)
        };
        let (haiju, sunqua) = (237, 238);
        assert!(is_strong(haiju, "Factions"));
        assert!(!is_strong(haiju, "Prophecies"));
        // Yingko the Skull Claw did 37 to spirits with Oppressive Gaze in Sunqua Vale, as others with 20 in Channeling Magic
        assert!(!is_strong(sunqua, "Factions"));
    }

    /// https://wiki.guildwars.com/wiki/Aloe_Husk
    #[test]
    fn plants_are_weak_to_slashing_but_not_to_blunt_damage() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let husk = world::known_foes(&home, "Aloe Husk").unwrap().remove(0);
        let level = husk.levels[0].0;
        let fighter = Fighter::new(level.into());
        let seen = SeenArmor::default();
        let fighter = armor_of_foe(fighter, (level, false), None, Some(&husk), seen, 0);
        assert_eq!(fighter.armor_of(DamageKind::Blunt), 3);
        assert_eq!(fighter.armor_of(DamageKind::Slashing), -37);
    }

    /// Healing Burst heals for 51 with 16 in Divine Favor, as recorded, and for 64 with 20.
    /// As much as recorded Energy Surges left them.
    #[test]
    fn foes_have_the_energy_of_hard_mode() {
        let energy = |profession| energy_of_foe(Some(profession), 0, true);
        assert_eq!(energy(Profession::Warrior), 27);
        assert_eq!(energy(Profession::Assassin), 40);
        assert_eq!(energy(Profession::Ritualist), 67);
        let rank = usual_rank(
            bonuses::ENERGY_STORAGE,
            Some(Profession::Elementalist),
            26,
            true,
        );
        assert_eq!(
            energy_of_foe(Some(Profession::Elementalist), 3 * rank, true),
            131
        );
        // Without the third more of hard mode
        assert_eq!(energy_of_foe(Some(Profession::Warrior), 0, false), 20);
    }

    #[test]
    fn foes_have_a_lower_rank_in_what_protects_and_heals() {
        let monk = Some(Profession::Monk);
        assert_eq!(usual_rank("Healing Prayers", monk, 26, true), 16);
        assert_eq!(usual_rank("Divine Favor", monk, 24, true), 16);
        assert_eq!(usual_rank("Smiting Prayers", monk, 26, true), 20);
        assert_eq!(usual_rank("Smiting Prayers", monk, 24, true), 19);
        assert_eq!(
            usual_rank("Divine Favor", Some(Profession::Mesmer), 26, true),
            0
        );
        assert_eq!(
            usual_rank("Divine Favor", Some(Profession::Mesmer), 24, false),
            0
        );
        assert_eq!(usual_rank("Healing Prayers", monk, 24, false), 15);
    }

    /// Recorded skills of 2 s took 2 s and those of 4 s took 2.68. Most bosses of Factions took half the time for all.
    #[test]
    fn long_skills_and_strong_bosses_are_faster_in_hard_mode() {
        let casts =
            |is_strong_boss| format!("{:?}", casting(Fighter::new(28), is_strong_boss, true));
        assert!(casts(true).contains(" casts_in: 0.5,"));
        let foe = casts(false);
        assert!(foe.contains(" casts_in: 1.0,"), "{foe}");
        assert!(foe.contains("long_casts_in: Some((3s, 0.67))"), "{foe}");
        let foe = format!("{:?}", casting(Fighter::new(24), false, false));
        assert!(foe.contains(" casts_in: 1.0,") && foe.contains("long_casts_in: None"));
    }

    #[test]
    fn foes_have_the_armor_of_hard_mode_but_only_of_20_levels() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let named = |name: &str, level| {
            let mut kinds = world::known_foes(&home, name).unwrap().into_iter();
            kinds.find(|it| it.levels.contains(&level))
        };
        let armor = |fighter: Fighter| {
            [DamageKind::Physical, DamageKind::Lightning].map(|kind| fighter.armor_of(kind))
        };
        // Level 3 in normal mode, with 19, and 49 against lightning
        let raider = named("Crimson Skull Raider", (3, Some(22))).unwrap();
        let of = |level: u8, profession, known: Option<&KnownKind>, seen| {
            let fighter = Fighter::new(level.into());
            armor(armor_of_foe(
                fighter,
                (level, false),
                Some(profession),
                known,
                seen,
                0,
            ))
        };
        let unseen = SeenArmor::default();
        assert_eq!(of(22, Profession::Ranger, Some(&raider), unseen), [70, 100]);
        // Nothing is known about it
        assert_eq!(of(28, Profession::Warrior, None, unseen), [100, 80]);
        assert_eq!(of(24, Profession::Ranger, None, unseen), [70, 100]);
        let boss = armor_of_foe(Fighter::new(28), (28, true), None, None, unseen, 0);
        assert_eq!(armor(boss), [72, 72]);
        // Its page has 70 and 100 for level 20, and not for level 14, which it has first
        let ranger = named("Afflicted Ranger", (14, Some(24))).unwrap();
        let of_level = world::armor(&home, Some(ranger.id), 0).unwrap();
        assert_eq!(of_level.level, Some(20));
        assert_eq!(
            of(24, Profession::Ranger, Some(&ranger), of_level),
            [70, 100]
        );
        // 59 at level 10 is 9 more than a warrior has without a shield, and in hard mode a shield has 16
        let naga = named("Naga Warrior", (10, Some(24))).unwrap();
        assert_eq!(of(24, Profession::Warrior, Some(&naga), unseen), [116, 96]);
        // So a recorded shield counts only for one without that, and not if its armor was recorded
        let with_shield = |level: u8, profession, known, seen| {
            let fighter = Fighter::new(level.into());
            let level = (level, false);
            armor(armor_of_foe(
                fighter,
                level,
                Some(profession),
                known,
                seen,
                16,
            ))
        };
        let warrior = Profession::Warrior;
        assert_eq!(with_shield(24, warrior, Some(&naga), unseen), [116, 96]);
        assert_eq!(with_shield(28, warrior, None, unseen), [116, 96]);
        // The wiki has 30 at level 10. In recordings it was 72 in hard mode, and what counts against one kind counts against all
        let seen = SeenArmor {
            lightning: Some(72),
            ..unseen
        };
        assert_eq!(of(24, Profession::Elementalist, None, seen), [72, 72]);
        assert_eq!(
            with_shield(24, Profession::Elementalist, None, seen),
            [72, 72]
        );
    }

    /// 67 recorded Outcast Warriors used "Charge!" once, Axe Rake 11 times and Dismember 33 times.
    #[test]
    fn few_of_a_kind_have_a_skill_that_hardly_any_recorded_one_used() {
        let used = |times| gw_record::world::Used {
            name: None,
            times,
            again_after: None,
        };
        let have = |died, id| {
            let skills = [(364, used(1)), (334, used(11)), (337, used(33))];
            let numbers = Numbers {
                died,
                skills: skills.into(),
                ..Numbers::default()
            };
            let those = (0..6_700).filter(|number| uses_it(&[&numbers], id, *number));
            those.count()
        };
        // 1 of 67 is 14.9 of 1,000 numbers, so 0 to 14 have it
        assert_eq!(have(67, 364), 7 * 15);
        assert_eq!((have(67, 334), have(67, 337)), (6_700, 6_700));
        // Five are too few to know
        assert_eq!(have(5, 364), 6_700);
    }

    #[test]
    fn a_fight_ends_after_8_seconds_without_a_hit() {
        let hurt = |seconds, id, who| gw_sim::Entry {
            at: Duration::from_secs(seconds),
            what: Happened::Hurt {
                target: AgentId(id),
                who,
                by: AgentId(if id == 9 { 2 } else { 9 }),
                points: 10.0,
                dealt: 10.0,
                by_armor: true,
                critical: false,
                skill: SkillId(0),
            },
        };
        let log = [
            hurt(10, 9, Who::Foe),
            hurt(18, 1, Who::Party),
            hurt(27, 9, Who::Foe),
            gw_sim::Entry {
                at: Duration::from_secs(30),
                what: Happened::Died(AgentId(9)),
            },
            hurt(30, 7, Who::Spirit),
        ];
        let run = Run::read(&log, 4);
        assert_eq!((run.fights, run.in_fights.as_secs()), (2, 8 + 3));
        assert_eq!((run.party_lost, run.spirits_lost), (10.0, 10.0));
        assert_eq!((run.foes_died, run.party_died), (1, 0.0));
        assert_eq!(run.dealt[&2], 20.0);
    }

    #[test]
    fn options_are_read_and_wrong_ones_are_refused() {
        let read = |text: &str| Options::read(text.split(' ').map(str::to_owned));
        let options = read("238 --runs 5 --seed 7").unwrap();
        assert_eq!((options.runs, options.seed), (5, 7));
        let options = read("196 --team logs/a.jsonl --runs 2").unwrap();
        assert_eq!(options.team, Some(PathBuf::from("logs/a.jsonl")));
        assert_eq!(options.runs, 2);
        let options = read("196 --events out").unwrap();
        assert_eq!(options.events, Some(PathBuf::from("out")));
        assert!(options.bot.is_none() && !options.in_order);
        let options = read("235 --bot sweep.json --skills-in-order --runs 2").unwrap();
        assert_eq!(options.bot, Some(PathBuf::from("sweep.json")));
        assert!(options.in_order);
        assert_eq!(options.runs, 2);
        let options = read("235 --party team.json --json").unwrap();
        assert_eq!(options.party, Some(PathBuf::from("team.json")));
        assert!(options.json);
        assert!(!options.harmless && !options.is_new);
        let options = read("235 --harmless --new-map --runs 3").unwrap();
        assert!(options.harmless && options.is_new);
        assert_eq!(options.runs, 3);
        assert!(read("238 --party").is_none());
        assert!(read("238 --team").is_none());
        assert!(read("238 --runs 0").is_none());
        assert!(read("238 --run 5").is_none());
        assert!(read("238 --runs").is_none());
    }
}
