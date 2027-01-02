//! The MCP server that lets an AI look at runs, bots and builds, and two programs that prepare files for it: one records what
//! happens in a running game while the user plays, the other saves its skills. The server never touches the game, and the others
//! only read.

mod bots;
mod builds;
#[cfg(test)]
mod mission_ways;
mod points;
mod runs;
mod server;
mod way;
mod ways;

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gw_api::clients::{self, GameClients};
use gw_core::{ClientId, ClientInfo, Clients, Error, Game, Result};
use gw_record::{
    EVERY, FOLDER, GROUND_FOLDER, Recorder, landscape, skills,
    world::{self, Question},
};

const USAGE: &str = "mcp serve [FOLDER]
mcp record [CLIENT] [--minutes N]
mcp skills [CLIENT]
mcp world [RECORDING... [--spots] | --all | --again] [--save] [FOLDER]
mcp ground GW_DAT [--save] [FOLDER]
mcp ground-maps [FOLDER]
mcp find-ground GW_DAT ROUTES
mcp way FROM TO
mcp ways ROUTES [FOLDER]
mcp arrivals GW_DAT MAP
mcp props GW_DAT [FOLDER]
mcp facts [--map MAP] [--foe FOE] [--hard | --normal] [FOLDER]
mcp facts --npc NAME [--map MAP]
mcp facts --gear NAME
mcp facts --skill NAME
mcp facts --against WORD
mcp sql TEXT [--change] [FOLDER]
mcp simulate MAP [--runs N] [--seed N] [--team RECORDING] [--events FOLDER] [--with NAME]
             [--bot FILE] [--skills-in-order] [--stone NAME] [--party FILE] [--normal]
             [--harmless] [--new-map] [--json] [--film] [--fingerprint]
mcp campaign NAME [--profession PROFESSION] [--side kurzick | luxon] [--from STEP] [--last STEP] [--seed N] [--json] [--talks]
             [--teams FILE] [--no-quick-heroes] [--side-quests]
mcp playable
mcp simulated [N]

  serve        the MCP server, for an AI program to start. FOLDER is that of Rust4GW, with bots, data and logs in it.
               The current one if you do not say
  record       records until you press Ctrl+C, or for N minutes. 120 if you do not say
  skills       saves all skills of the game to data/skills.json
  world        shows what these recordings from logs/recordings would add to the database world/world.db, and with --save
               adds it. --all takes all that are not in yet. --again forgets what it knew from recordings and reads all of
               them again, for after an update. --spots takes only where the party fought and died and where loot lay, for
               the heatmaps, also from recordings whose foes do not belong into it. Without any of them it shows what is known and what is missing.
               Nothing else ever writes recordings to the database. The game is not needed. FOLDER as above
  ground       reads all ground and its heights from the file Gw.dat of the game, and shows how it fits to what was
               recorded. With --save it writes them to world/ground.db, with the places of the maps. Recorded
               ground stays. For the first time, and after the game has changed. FOLDER as above
  ground-maps  writes to world/ground.db anew which map has which ground, by the list
               crates/gw-record/src/landscape/maps.txt. After that has changed. Gw.dat is not needed. FOLDER as above
  find-ground  looks in the file Gw.dat for the ground of maps whose file nobody knows: that on which all points are where our bots
               walk. ROUTES is the file with them, tools/website/src/community/bots.json. It also lists all files with the
               maps that they name. Nothing is saved: what it finds belongs into
               crates/gw-record/src/landscape/maps.txt, and then `ground-maps` takes it from there
  way          shows the exits to go through on foot from one map to another. FROM and TO are numbers of maps, or names such as
               LIONS_ARCH or \"Bukdek Byway\". The game is not needed
  ways         finds the way around all walls between the places of our bots, as the walker goes it, and prints it for the
               pictures of the website. ROUTES as for find-ground, whose script runs this too. FOLDER as above
  props        reads the walls, bridges, rocks and so on that block the view on all maps from the file Gw.dat, and writes them to
               world/props.db. `simulate` lets them stop projectiles.  FOLDER as above
  arrivals     shows the points at which the player can come into a map, from the file Gw.dat of the game. Nothing is saved.
               Not while the game runs, which keeps the file for itself
  facts        shows only what is asked for from the database: a map or a foe, by a part of the name or by the number.
               Without any of them, an overview. With --npc, NPCs with this name, or who do, sell or give a quest with it. With --gear, what armor, a weapon, a mod, a rune or an insignia gives.
               With --skill, what a skill does. With --against, the skills that are strong against something, such as fire or burning.
               The game is not needed
  sql          asks the database world/world.db anything, in the SQL of SQLite. TEXT can be \".schema\" for all tables with
               their notes, or \".schema foe\" for one. Only with --change it can change something, and then all of TEXT or
               nothing is done
  simulate     lets Auto Vanquish clear a map in hard mode without the game, with the foes, skills and builds of the database,
               and shows how long the fights took and who was hurt. A mission with a file in world/missions is played by its own bot.
               The name of a farm that is written in JSON, such as Mantids, plays that bot on its map. Its party has to come with --party.
               --harmless lets foes die at the first hit and hurt nobody, to compare only how the bot walks, and --new-map does not tell it where
               recordings show foes. --normal plays in normal mode, with the levels that the wiki has for the foes there. --runs plays it several times with other luck, and
               --seed begins with other luck. --team takes the party of a recording instead of the builds that were seen
               most. --events writes a file for each run into a folder that is there, with everything that happens. --with gives the
               whole party something from the start, by its name: a disguise or mount such as \"Desert Wurm\", or what a place
               or a mission does, such as \"Domain of Slow\". It can be there several times. --bot plays
               another JSON bot, and --skills-in-order uses the skills of the player from 1 to 8 and not by the rules in
               skills, as sweeps of Python bots do. --stone gives the player summoning stones of a kind, such as
               LEGIONNAIRE_SUMMONING_CRYSTAL. --party takes a party with everything it wears and has eaten from a JSON file,
               as the build editor in tools/website writes them. --json prints statistics of each run, one line each, for
               a program, and with --film also where everybody was all the time, to show the run in 3D.
               --fingerprint tells a number for each run that is only the same if everything that happened is. MAP as for way
  campaign     plays a story without the game, from a new character to its end, and shows how each step went. Only Factions so far.
               --from and --last play a part of it, by the numbers of the steps in bots/campaign. --talks shows everything that the bot says,
               and --json prints one line for each step, for a program. See docs/campaigns.md
  playable     shows which maps, missions and farms can be simulated, with their foes in both modes: one line of JSON each, for a program
  simulated    shows how much of what the skills of foes do can be simulated, for all areas that can be vanquished, and what
               is missing of the N skills that most foes have. 30 if you do not say
  CLIENT       process ID of the game client, needed if several are running";

/// What to do.
enum Task {
    Serve(PathBuf),
    Record(Options),
    Skills(Options),
    World(PathBuf, Which, bool),
    /// From this file, and whether it is saved.
    Ground(PathBuf, PathBuf, bool),
    GroundMaps(PathBuf),
    /// From this file, by the points of our bots in the other one.
    FindGround(PathBuf, PathBuf),
    Way(String, String),
    /// Of the bots in this file.
    Ways(PathBuf, PathBuf),
    /// From this file.
    Arrivals(PathBuf, String),
    Props(PathBuf, PathBuf),
    Facts(PathBuf, Question),
    /// Whether it may change something.
    Sql(PathBuf, String, bool),
    Simulate(gw_simulate::Options),
    Campaign(gw_simulate::campaign::Options),
    Playable,
    /// With so many skills of which something is missing.
    Simulated(usize),
}

/// Recordings for the database.
enum Which {
    None,
    These(Vec<PathBuf>),
    /// Only where the party fought and died in them, and where loot lay.
    Spots(Vec<PathBuf>),
    /// All that are not in yet.
    New,
    /// All, and what they told before is forgotten.
    Again,
}

struct Options {
    client: Option<ClientId>,
    minutes: u64,
}

fn task(mut arguments: impl Iterator<Item = String>) -> Option<Task> {
    let name = arguments.next()?;
    if name == "world" {
        return world_task(arguments);
    }
    if name == "ground" {
        return ground_task(arguments);
    }
    if name == "ground-maps" {
        let folder = PathBuf::from(arguments.next().unwrap_or(".".into()));
        return arguments
            .next()
            .is_none()
            .then_some(Task::GroundMaps(folder));
    }
    if name == "find-ground" {
        let task = Task::FindGround(arguments.next()?.into(), arguments.next()?.into());
        return arguments.next().is_none().then_some(task);
    }
    if name == "way" || name == "arrivals" {
        let (first, second) = (arguments.next()?, arguments.next()?);
        let task = match name.as_str() {
            "way" => Task::Way(first, second),
            _ => Task::Arrivals(first.into(), second),
        };
        return arguments.next().is_none().then_some(task);
    }
    if name == "ways" {
        let routes = PathBuf::from(arguments.next()?);
        let folder = PathBuf::from(arguments.next().unwrap_or(".".into()));
        return arguments
            .next()
            .is_none()
            .then_some(Task::Ways(folder, routes));
    }
    if name == "props" {
        let archive = PathBuf::from(arguments.next()?);
        let folder = PathBuf::from(arguments.next().unwrap_or(".".into()));
        let task = Task::Props(folder, archive);
        return arguments.next().is_none().then_some(task);
    }
    if name == "simulate" {
        return gw_simulate::Options::read(arguments).map(Task::Simulate);
    }
    if name == "campaign" {
        return gw_simulate::campaign::Options::read(arguments).map(Task::Campaign);
    }
    if name == "playable" {
        return arguments.next().is_none().then_some(Task::Playable);
    }
    if name == "simulated" {
        let most = arguments.next().map_or(Some(30), |it| it.parse().ok())?;
        return arguments.next().is_none().then_some(Task::Simulated(most));
    }
    if name == "facts" {
        return facts_task(arguments);
    }
    if name == "sql" {
        let mut arguments: Vec<_> = arguments.collect();
        let change = arguments.iter().position(|argument| argument == "--change");
        let is_change = change.map(|place| arguments.remove(place)).is_some();
        let mut arguments = arguments.into_iter();
        let text = arguments.next()?;
        let folder = PathBuf::from(arguments.next().unwrap_or(".".into()));
        return arguments
            .next()
            .is_none()
            .then_some(Task::Sql(folder, text, is_change));
    }
    if name == "serve" {
        let folder = PathBuf::from(arguments.next().unwrap_or(".".into()));
        return arguments.next().is_none().then_some(Task::Serve(folder));
    }
    let mut options = Options {
        client: None,
        minutes: 120,
    };
    while let Some(argument) = arguments.next() {
        if argument == "--minutes" && name == "record" {
            options.minutes = u64::min(arguments.next()?.parse().ok()?, 24 * 60);
        } else {
            options.client = Some(ClientId(argument.parse().ok()?));
        }
    }
    match name.as_str() {
        "record" => Some(Task::Record(options)),
        "skills" => Some(Task::Skills(options)),
        _ => None,
    }
}

fn world_task(arguments: impl Iterator<Item = String>) -> Option<Task> {
    let (mut files, mut folder, mut is_saved) = (Vec::new(), None, false);
    let (mut all, mut only_spots) = (None, false);
    for argument in arguments {
        match argument.as_str() {
            "--save" => is_saved = true,
            "--all" if all.is_none() => all = Some(Which::New),
            "--again" if all.is_none() => all = Some(Which::Again),
            "--spots" => only_spots = true,
            text if text.ends_with(".jsonl") => files.push(PathBuf::from(text)),
            text if text.starts_with("--") || folder.is_some() => return None,
            text => folder = Some(PathBuf::from(text)),
        }
    }
    let which = match (all, files.is_empty()) {
        (None, false) if only_spots => Which::Spots(files),
        _ if only_spots => return None,
        (Some(all), true) => all,
        (None, false) => Which::These(files),
        (None, true) if !is_saved => Which::None,
        _ => return None,
    };
    Some(Task::World(folder.unwrap_or(".".into()), which, is_saved))
}

fn ground_task(arguments: impl Iterator<Item = String>) -> Option<Task> {
    let (options, paths): (Vec<_>, Vec<_>) = arguments.partition(|it| it.starts_with("--"));
    let mut paths = paths.into_iter().map(PathBuf::from);
    let archive = paths.next()?;
    let folder = paths.next().unwrap_or(".".into());
    let is_right = paths.next().is_none() && options.iter().all(|it| it == "--save");
    is_right.then_some(Task::Ground(folder, archive, !options.is_empty()))
}

fn facts_task(mut arguments: impl Iterator<Item = String>) -> Option<Task> {
    let mut question = Question::default();
    let mut folder = None;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--map" => question.map = Some(arguments.next()?),
            "--npc" => question.npc = Some(arguments.next()?),
            "--foe" => question.foe = Some(arguments.next()?),
            "--gear" => question.gear = Some(arguments.next()?),
            "--skill" => question.skill = Some(arguments.next()?),
            "--against" => question.against = Some(arguments.next()?),
            "--hard" => question.hard = Some(true),
            "--normal" => question.hard = Some(false),
            text if text.starts_with("--") || folder.is_some() => return None,
            text => folder = Some(PathBuf::from(text)),
        }
    }
    Some(Task::Facts(folder.unwrap_or(".".into()), question))
}

fn main() -> ExitCode {
    let Some(task) = task(std::env::args().skip(1)) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let result = match task {
        Task::Serve(folder) if !folder.join("bots").is_dir() => Err(Error::Failed(format!(
            "there is no folder bots in {}",
            folder.display()
        ))),
        Task::Serve(folder) => server::serve(&folder),
        Task::Record(options) => record(&options),
        Task::Skills(options) => save_skills(&options),
        Task::Facts(folder, question) => world::facts(&folder, &question)
            .map(|text| println!("{text}"))
            .map_err(Error::Failed),
        Task::Ground(folder, archive, is_saved) => landscape::load(&folder, &archive, is_saved)
            .map(|text| print!("{text}"))
            .map_err(Error::Failed),
        Task::GroundMaps(folder) => landscape::place(&folder)
            .map(|text| print!("{text}"))
            .map_err(Error::Failed),
        Task::FindGround(archive, routes) => points::of_routes(&routes)
            .and_then(|points| landscape::find(&archive, &points))
            .map(|text| print!("{text}"))
            .map_err(Error::Failed),
        Task::Way(from, to) => way::describe(&from, &to)
            .map(|text| print!("{text}"))
            .map_err(Error::Failed),
        Task::Ways(folder, routes) => ways::of_routes(&folder, &routes)
            .map(|text| print!("{text}"))
            .map_err(Error::Failed),
        Task::Props(folder, archive) => landscape::load_props(&folder, &archive)
            .map(|text| print!("{text}"))
            .map_err(Error::Failed),
        Task::Arrivals(archive, map) => way::map(&map)
            .and_then(|map| landscape::arrivals(&archive, map))
            .map(|text| print!("{text}"))
            .map_err(Error::Failed),
        Task::Sql(folder, text, is_change) => world::sql(&folder, &text, is_change)
            .map(|text| println!("{text}"))
            .map_err(Error::Failed),
        Task::Simulated(most) => gw_simulate::report(Path::new("."), most)
            .map(|text| println!("{text}"))
            .map_err(Error::Failed),
        Task::Playable => gw_simulate::maps(Path::new("."))
            .map(|text| println!("{text}"))
            .map_err(Error::Failed),
        Task::Simulate(options) => gw_simulate::run(Path::new("."), &options)
            .map(|text| println!("{text}"))
            .map_err(Error::Failed),
        Task::Campaign(options) => gw_simulate::campaign::run(Path::new("."), &options)
            .map(|text| println!("{text}"))
            .map_err(Error::Failed),
        Task::World(folder, which, is_saved) => {
            gather(&folder, which, is_saved).map_err(Error::Failed)
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn choose(wanted: Option<ClientId>) -> Result<ClientInfo> {
    let clients = GameClients.list()?;
    let failed = |text: &str| Err(Error::Failed(text.to_owned()));
    if let Some(id) = wanted {
        let client = clients.into_iter().find(|client| client.id == id);
        return client.map_or_else(|| failed("there is no such game client"), Ok);
    }
    match <[ClientInfo; 1]>::try_from(clients) {
        Ok([only]) => Ok(only),
        Err(clients) if clients.is_empty() => failed("no game client is running"),
        Err(clients) => {
            for client in clients {
                let name = client.character.as_deref().unwrap_or("(no character)");
                println!("  {}  {name}", client.id.0);
            }
            failed("several clients are running: name one by its number")
        }
    }
}

fn create(path: &Path) -> Result<File> {
    let create = || {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        File::create(path)
    };
    create().map_err(|error| Error::Failed(format!("{}: {error}", path.display())))
}

fn gather(home: &Path, which: Which, is_saved: bool) -> std::result::Result<(), String> {
    let added = match which {
        Which::None => {
            println!("{}", world::report(home)?);
            return Ok(());
        }
        Which::These(files) => world::add(home, &files, is_saved)?,
        Which::Spots(files) => world::add_spots(home, &files, is_saved)?,
        Which::New => world::add(home, &world::recordings(home)?, is_saved)?,
        Which::Again => world::add_again(home, is_saved)?,
    };
    match is_saved {
        true => println!("Added to world/world.db: {added}"),
        false => {
            println!("Would be added: {added}\nNothing is saved yet. Do the same with --save.")
        }
    }
    Ok(())
}

fn save_skills(options: &Options) -> Result<()> {
    let game = clients::open(choose(options.client)?.id)?.client?;
    let table = game.skill_table(skills::known())?;
    let path = Path::new(skills::FILE);
    skills::write(&table, BufWriter::new(create(path)?))?;
    println!("{} skills are in {}", table.len(), path.display());
    if table.iter().all(|skill| skill.scaling.is_none()) {
        println!(
            "Their scaling is not where it was expected, so it is left out. Please report this."
        );
    }
    Ok(())
}

fn record(options: &Options) -> Result<()> {
    let client = choose(options.client)?;
    let game = clients::open(client.id)?.client?;
    let day = jiff::Zoned::now().strftime("%Y-%m-%d_%H-%M-%S");
    // Several clients can be recorded at once
    let path = Path::new(FOLDER).join(format!("{day}_by hand_{}.jsonl", client.id.0));
    let clock = SystemTime::now().duration_since(UNIX_EPOCH);
    let mut recorder = Recorder::start(
        create(&path)?,
        game.now(),
        clock.unwrap_or_default(),
        None,
        client.character.as_deref(),
    )?
    .with_ground_in(PathBuf::from(GROUND_FOLDER));
    println!("Recording to {}. Ctrl+C ends it.", path.display());

    let start = Instant::now();
    let limit = Duration::from_secs(options.minutes * 60);
    let mut looks = 0u32;
    let mut slowest = Duration::ZERO;
    let result = loop {
        let look = Instant::now();
        if let Err(error) = recorder.look(&game) {
            break Err(error);
        }
        looks += 1;
        if look.elapsed() > slowest {
            slowest = look.elapsed();
            // Tells at the first try in the game whether looking this often is too much
            println!(
                "Look {looks} took {} ms, the longest so far",
                slowest.as_millis()
            );
        }
        if start.elapsed() >= limit {
            break Ok(());
        }
        game.sleep(EVERY.saturating_sub(look.elapsed()));
    };
    println!("Ended after {looks} looks");
    recorder.end(game.now(), &result)?;
    match result {
        Err(Error::GameClosed) => Ok(()),
        result => result,
    }
}
