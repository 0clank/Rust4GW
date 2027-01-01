//! Test program for gate 1: shows what can be read from a running game. It only reads and changes nothing.
//!
//! `cargo run -p gw-api --example read_game -- [CLIENT] [--repeat SECONDS]`

use std::collections::BTreeMap;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use gw_api::clients::{self, GameClients};
use gw_core::{
    Agent, AgentId, Anchor, ClientId, Clients, Completion, Error, Game, HeroIndex, Instance,
    Member, Result, SkillSlot, Square, TitleId, range,
};

const USAGE: &str = "read_game [CLIENT] [--repeat SECONDS]

  CLIENT            process ID of the game client, needed if several are running
  --repeat SECONDS  read again every second for this long, at most an hour";

struct Options {
    client: Option<ClientId>,
    repeat: Duration,
}

fn options() -> Option<Options> {
    let mut options = Options {
        client: None,
        repeat: Duration::ZERO,
    };
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        if argument == "--repeat" {
            let seconds = arguments.next()?.parse().ok()?;
            options.repeat = Duration::from_secs(u64::min(seconds, 3600));
        } else {
            options.client = Some(ClientId(argument.parse().ok()?));
        }
    }
    Some(options)
}

fn main() -> ExitCode {
    let Some(options) = options() else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    match run(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(options: &Options) -> Result<()> {
    let clients = GameClients.list()?;
    println!("Game clients: {}", clients.len());
    for client in &clients {
        let name = client.character.as_deref().unwrap_or("(no character)");
        println!("  {}  {name}", client.id.0);
    }
    let id = match (options.client, clients.as_slice()) {
        (Some(id), _) => id,
        (None, [only]) => only.id,
        (None, []) => return Err(Error::Failed("no game client is running".to_owned())),
        (None, _) => {
            return Err(Error::Failed(
                "several are running: name one by its number".to_owned(),
            ));
        }
    };

    let opened = clients::open(id)?;
    println!("Missing patterns: {}", opened.missing.len());
    for missing in &opened.missing {
        let needed = if missing.needed_for_reading {
            "needed for reading"
        } else {
            "only for commands"
        };
        println!("  {} ({needed}): {}", missing.name, missing.reason);
    }
    let game = opened.client?;
    // The name from the list, which was read a moment ago
    let character = clients.iter().find(|client| client.id == id);
    let character = character.and_then(|client| client.character.as_deref());
    println!("Character: {}", character.unwrap_or("(could not be read)"));

    let mut errors = Errors::default();
    let start = Instant::now();
    let mut round = 0;
    let ended = loop {
        round += 1;
        println!(
            "\n=== {round}, after {:.1} s",
            start.elapsed().as_secs_f32()
        );
        if let Err(error) = show(&game, game.each_agent(), &mut errors) {
            break Err(error);
        }
        if start.elapsed() + Duration::from_secs(1) > options.repeat {
            break Ok(());
        }
        game.sleep(Duration::from_secs(1));
    };

    println!("\nRead errors in {round} rounds: {}", errors.count());
    for (error, count) in &errors.counts {
        println!("  {count} x {error}");
    }
    ended
}

#[derive(Default)]
struct Errors {
    counts: BTreeMap<String, u32>,
}

impl Errors {
    fn count(&self) -> u32 {
        self.counts.values().sum()
    }

    /// Prints and counts a failed read. Only a closed game ends the program.
    fn check<T>(&mut self, what: &str, result: Result<T>) -> Result<Option<T>> {
        match result {
            Ok(value) => Ok(Some(value)),
            Err(Error::GameClosed) => Err(Error::GameClosed),
            Err(error) => {
                println!("{what}: {error}");
                *self.counts.entry(format!("{what}: {error}")).or_default() += 1;
                Ok(None)
            }
        }
    }
}

type EachAgent = Vec<(AgentId, Result<Option<Agent>>)>;

fn show(game: &dyn Game, agents: Result<EachAgent>, errors: &mut Errors) -> Result<()> {
    if let Some(map) = errors.check("Map", game.map())? {
        let name = gw_data::maps::display_name(map.id).unwrap_or("(no name)");
        let instance = match map.instance {
            Instance::Outpost => "0 outpost",
            Instance::Explorable => "1 explorable",
            Instance::Loading => "2 loading",
        };
        println!("Map: {} {name}", map.id);
        println!("Instance type: {instance}, loaded: {}", map.loaded);
    }
    show_world_map(game, errors)?;
    show_party(game, errors)?;
    show_skills(game, errors)?;
    if let Some(factions) = errors.check("Factions", game.factions())? {
        println!("Kurzick: {} of {}", factions.kurzick, factions.kurzick_max);
        println!("Luxon: {} of {}", factions.luxon, factions.luxon_max);
    }
    if let Some(vanquish) = errors.check("Vanquish", game.vanquish())? {
        println!(
            "Vanquish: {} killed, {} left",
            vanquish.killed, vanquish.left
        );
    }
    if let Some(ping) = errors.check("Ping", game.ping())? {
        println!("Ping: {} ms", ping.as_millis());
    }
    if let Some(target) = errors.check("Target", game.target())? {
        println!("Target: {}", target.map_or(0, |target| target.0));
    }
    show_agents(game, agents, errors)
}

fn show_world_map(game: &dyn Game, errors: &mut Errors) -> Result<()> {
    println!("World map:");
    let Some(map) = errors.check("Map", game.map())? else {
        return Ok(());
    };
    let area = errors.check("Description of the map", game.area(map.id))?;
    println!("  {area:?}");
    let edges = errors.check("Edges of the map", game.map_edges())?;
    let player = errors.check("Player", game.player_id().and_then(|id| game.agent(id)))?;
    if let (Some(rectangle), Some(edges), Some(player)) = (
        area.and_then(|area| area.rectangle),
        edges,
        player.flatten(),
    ) {
        let at = Anchor::new(rectangle, edges).world(player.position);
        println!(
            "  The player is at {:.1}, {:.1}, {:?}",
            at.x,
            at.y,
            Square::at(at)
        );
    }
    if let Some(explored) = errors.check("Uncovered squares", game.explored())? {
        println!("  Uncovered: {explored:?}");
    }
    let missions = |hard, bonus| Completion::Missions { hard, bonus };
    for (name, what) in [
        ("Vanquished", Completion::Vanquished),
        ("Unlocked", Completion::Unlocked),
        ("Missions", missions(false, false)),
        ("Missions with bonus", missions(false, true)),
        ("Missions in hard mode", missions(true, false)),
        ("Missions in hard mode with bonus", missions(true, true)),
    ] {
        if let Some(maps) = errors.check(name, game.completion(what))? {
            let names = maps.iter().map(|map| {
                gw_data::maps::display_name(map).map_or_else(|| map.to_string(), str::to_owned)
            });
            println!("  {name}: {}", names.collect::<Vec<_>>().join(", "));
        }
    }
    // TitleTour.au3: TITLE_TOUR_CONTINENTS
    for (name, title) in [("Prophecies", 1), ("Factions", 2), ("Nightfall", 18)] {
        if let Some(is_maxed) = errors.check(name, game.title_is_maxed(TitleId(title)))? {
            println!(
                "  Cartographer of {name}: {}",
                if is_maxed { "done" } else { "not done" }
            );
        }
    }
    Ok(())
}

fn show_party(game: &dyn Game, errors: &mut Errors) -> Result<()> {
    let Some(party) = errors.check("Party", game.party())? else {
        return Ok(());
    };
    println!(
        "Party: size {}, players {}, henchmen {}, hard mode {}, defeated {}",
        party.size(),
        party.players,
        party.henchmen.len(),
        party.hard_mode,
        party.defeated
    );
    for (index, hero) in party.heroes.iter().enumerate() {
        let name = gw_data::heroes::by_id(hero.hero).map_or("(unknown)", |hero| hero.display_name);
        let agent = match hero.agent {
            Some(agent) => format!("agent {agent}"),
            None => "not on the map".to_owned(),
        };
        println!("  {}  hero {} {name}, {agent}", index + 1, hero.hero);
    }
    show_builds(game, party.heroes.len(), errors)
}

fn show_builds(game: &dyn Game, heroes: usize, errors: &mut Errors) -> Result<()> {
    if let Some(map) = errors.check("Map", game.map())?
        && let Some(limit) = errors.check("Party limit", game.party_limit(map.id))?
    {
        println!("Party limit: {limit:?}");
    }
    let heroes = (1..=heroes)
        .filter_map(|number| HeroIndex::new(number as u8))
        .map(Member::Hero);
    println!("Builds, with ranks without runes:");
    for member in std::iter::once(Member::Player).chain(heroes) {
        if let Some(build) = errors.check("Build", game.build(member))? {
            let ranks = build.attributes.iter().map(|(attribute, rank)| {
                let mut names = gw_data::ATTRIBUTES.names(gw_data::AttributeId(attribute.0));
                format!("{} {rank}", names.next().unwrap_or("(unknown)"))
            });
            let ranks: Vec<_> = ranks.collect();
            let second = build
                .secondary
                .map_or("none", |profession| profession.name());
            println!(
                "  {member:?}  {}, {second}: {}",
                build.primary.name(),
                ranks.join(", ")
            );
        }
    }
    Ok(())
}

fn show_skills(game: &dyn Game, errors: &mut Errors) -> Result<()> {
    let Some(bar) = errors.check("Skill bar", game.skillbar(Member::Player))? else {
        return Ok(());
    };
    println!("Skill bar:");
    for slot in SkillSlot::all() {
        let number = slot.number();
        let slot = bar.slot(slot);
        let Some(id) = slot.skill else {
            println!("  {number}  empty");
            continue;
        };
        let name = gw_data::SKILLS.names(id).next().unwrap_or("(unknown)");
        let state = if slot.recharged {
            "recharged"
        } else {
            "recharging"
        };
        println!(
            "  {number}  {id} {name}, {state}, adrenaline {}",
            slot.adrenaline
        );
        if let Some(skill) = errors.check("Skill", game.skill(id))? {
            println!(
                "       energy {}, adrenaline {}, activation {} s, aftercast {} s, recharge {} s",
                skill.energy,
                skill.adrenaline,
                skill.activation.as_secs_f32(),
                skill.aftercast.as_secs_f32(),
                skill.recharge.as_secs()
            );
        }
    }
    Ok(())
}

fn show_agents(game: &dyn Game, agents: Result<EachAgent>, errors: &mut Errors) -> Result<()> {
    let player = errors.check("Player", game.player_id())?;
    let mut read = Vec::new();
    for (_, agent) in errors.check("Agents", agents)?.unwrap_or_default() {
        read.extend(errors.check("Agent", agent)?.flatten());
    }
    let total = read.len();
    let Some(me) = read.iter().find(|agent| Some(agent.id) == player).cloned() else {
        println!("Agents: {total}, the player is not among them");
        return Ok(());
    };
    println!(
        "Player: agent {}, energy {:.1} of {}, health {:.1} of {}",
        me.id,
        me.energy_points(),
        me.max_energy,
        me.health * me.max_health as f32,
        me.max_health
    );

    let mut near: Vec<_> = read
        .iter()
        .map(|agent| (me.distance_to(agent), agent))
        .filter(|(distance, _)| *distance <= range::SPIRIT)
        .collect();
    near.sort_by(|(one, _), (other, _)| one.total_cmp(other));
    println!(
        "Agents: {total}, {} of them within {}",
        near.len(),
        range::SPIRIT
    );
    println!(
        "  {:>5} {:<10} {:>6} {:<10} {:>5} {:>7} {:>10} {:>10} {:>8}",
        "ID", "Kind", "Model", "Allegiance", "Level", "Health", "X", "Y", "Distance"
    );
    for (distance, agent) in near {
        println!(
            "  {:>5} {:<10} {:>6} {:<10} {:>5} {:>7.3} {:>10.1} {:>10.1} {:>8.1}",
            agent.id.0,
            format!("{:?}", agent.kind),
            agent.model.0,
            format!("{:?}", agent.allegiance),
            agent.level,
            agent.health,
            agent.position.x,
            agent.position.y,
            distance
        );
    }
    Ok(())
}
