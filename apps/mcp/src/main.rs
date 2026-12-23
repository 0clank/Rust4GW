//! Will be the MCP server that lets an AI look at runs and builds. So far it records what happens in a running game while the
//! user plays, and saves its skills. It only reads and changes nothing in the game.

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gw_api::clients::{self, GameClients};
use gw_core::{ClientId, ClientInfo, Clients, Error, Game, Result};
use gw_record::{EVERY, FOLDER, Recorder, skills};

const USAGE: &str = "mcp record [CLIENT] [--minutes N]
mcp skills [CLIENT]

  record       records until you press Ctrl+C, or for N minutes. 120 if you do not say
  skills       saves all skills of the game to data/skills.json
  CLIENT       process ID of the game client, needed if several are running";

struct Options {
    skills: bool,
    client: Option<ClientId>,
    minutes: u64,
}

fn options(mut arguments: impl Iterator<Item = String>) -> Option<Options> {
    let mut options = Options {
        skills: match arguments.next()?.as_str() {
            "record" => false,
            "skills" => true,
            _ => return None,
        },
        client: None,
        minutes: 120,
    };
    while let Some(argument) = arguments.next() {
        if argument == "--minutes" && !options.skills {
            options.minutes = u64::min(arguments.next()?.parse().ok()?, 24 * 60);
        } else {
            options.client = Some(ClientId(argument.parse().ok()?));
        }
    }
    Some(options)
}

fn main() -> ExitCode {
    let Some(options) = options(std::env::args().skip(1)) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    let result = match options.skills {
        true => save_skills(&options),
        false => record(&options),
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
    )?;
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
