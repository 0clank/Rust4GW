//! Test program for gate 2: sends a few commands to a running game and says whether each took effect.
//!
//! The first command puts code into the game. `--check` sends none and only reads. Never prints a name of a character.

use std::process::ExitCode;
use std::time::Duration;

use gw_api::client::MainLoop;
use gw_api::clients::{self, GameClients};
use gw_core::{
    Agent, AgentId, AgentKind, ClientId, Clients, Command, Control, Error, Instance, MapId, Member,
    Position, Result, Session, SkillSlot, range,
};

const USAGE: &str = "first_commands [--client ID] ACTION..

  --check           only read: whether the game is as expected, and what is missing
  --step            walk a short way and back
  --move X Y        walk to a point of the map, at most 5000 away
  --target          choose the nearest agent
  --skill N         use the skill in slot N, on the target if there is one, otherwise on yourself
  --repeat MINUTES  do the actions again and again, at most 120 minutes. Without another action: --step and --target

  --client ID       process ID of the game client, needed if several are running

Everything but --check changes the running game.";

/// Time for the main loop of the game to take a command.
const TO_TAKE: Duration = Duration::from_secs(3);
/// Time for the first sign that a command took effect.
const TO_BEGIN: Duration = Duration::from_secs(3);
const LOOK_EVERY: Duration = Duration::from_millis(50);
/// Closer than this counts as being there.
const THERE: f32 = 50.0;
const STEP: f32 = 200.0;
/// Units in a second. Somewhat slower than a character runs.
const SLOW: f32 = 200.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Step,
    Move(Position),
    Target,
    Skill(SkillSlot),
}

#[derive(Debug, Default, PartialEq)]
struct Options {
    client: Option<ClientId>,
    check: bool,
    actions: Vec<Action>,
    repeat: Option<Duration>,
}

fn options(arguments: impl IntoIterator<Item = String>) -> Option<Options> {
    let mut options = Options::default();
    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        let mut next = || arguments.next();
        match argument.as_str() {
            "--client" => options.client = Some(ClientId(next()?.parse().ok()?)),
            "--check" => options.check = true,
            "--step" => options.actions.push(Action::Step),
            "--move" => {
                let point = Position::new(next()?.parse().ok()?, next()?.parse().ok()?);
                if !(point.x.is_finite() && point.y.is_finite()) {
                    return None;
                }
                options.actions.push(Action::Move(point));
            }
            "--target" => options.actions.push(Action::Target),
            "--skill" => {
                let slot = SkillSlot::new(next()?.parse().ok()?)?;
                options.actions.push(Action::Skill(slot));
            }
            "--repeat" => {
                let minutes: u64 = next()?.parse().ok()?;
                options.repeat = Some(Duration::from_secs(60 * minutes.min(120)));
            }
            _ => return None,
        }
    }
    if options.repeat.is_some() && options.actions.is_empty() {
        options.actions = vec![Action::Step, Action::Target];
    }
    // A check together with an action could be taken for one that changes nothing
    (options.check != !options.actions.is_empty()).then_some(options)
}

fn main() -> ExitCode {
    let Some(options) = options(std::env::args().skip(1)) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    match run(&options) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("Error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Whether everything worked.
fn run(options: &Options) -> Result<bool> {
    let id = match options.client {
        Some(id) => id,
        None => only_client()?,
    };
    println!("Game client {}", id.0);
    let opened = clients::open(id)?;
    println!("Not found in the game: {}", opened.missing.len());
    for missing in &opened.missing {
        println!("  {}: {}", missing.name, missing.reason);
    }
    let game = opened.client?;
    let missing = game.missing_for_commands();
    println!("Of these, needed by commands: {}", missing.len());
    for error in &missing {
        println!("  {error}");
    }
    match game.main_loop()? {
        MainLoop::Unchanged => println!("Main loop: as expected, not changed yet"),
        MainLoop::HasOurCode => println!("Main loop: has the code of this program already"),
    }
    if options.check {
        println!("Only checked. Nothing was changed.");
        return Ok(missing.is_empty());
    }

    let waiting = || game.waiting_commands();
    let session = Session::new(&game, Control::new(), 1, |_| {});
    let test = Test {
        session: &session,
        waiting: &waiting,
    };
    match options.repeat {
        Some(time) => test.repeat(&options.actions, time),
        None => {
            for action in &options.actions {
                println!("{}", test.perform(*action)?);
            }
            Ok(true)
        }
    }
}

fn only_client() -> Result<ClientId> {
    let clients = GameClients.list()?;
    match clients.as_slice() {
        [only] => Ok(only.id),
        [] => Err(Error::Failed("no game client is running".to_owned())),
        several => {
            let ids: Vec<_> = several.iter().map(|c| c.id.0.to_string()).collect();
            let ids = ids.join(", ");
            Err(Error::Failed(format!(
                "several are running, choose one with --client: {ids}"
            )))
        }
    }
}

struct Test<'a> {
    session: &'a Session<'a>,
    /// How many commands the game has not taken yet.
    waiting: &'a dyn Fn() -> Result<usize>,
}

impl Test<'_> {
    /// Says what happened, or fails if the command had no effect.
    fn perform(&self, action: Action) -> Result<String> {
        match action {
            Action::Step => self.step(),
            Action::Move(to) => self.walk(self.session.map()?.id, to),
            Action::Target => self.target(),
            Action::Skill(slot) => self.skill(slot),
        }
    }

    /// Sends one command and waits until the main loop of the game has taken it.
    fn send(&self, command: Command) -> Result<()> {
        println!("Sending {command:?}");
        self.session.send(command)?;
        let taken = || Ok((self.waiting)()? == 0);
        self.wait("until the main loop took the command", TO_TAKE, taken)
    }

    fn wait(&self, what: &str, limit: Duration, done: impl FnMut() -> Result<bool>) -> Result<()> {
        self.session.wait_until(what, limit, LOOK_EVERY, done)
    }

    fn player(&self) -> Result<Agent> {
        let player = self.session.player()?;
        if player.is_dead() {
            return Err(Error::Unreadable("the player: it is dead".to_owned()));
        }
        Ok(player)
    }

    /// Where the player is, as long as it is still on this map: a point means something else on another one.
    fn position_on(&self, map: MapId) -> Result<Position> {
        let position = self.player()?.position;
        if self.session.map()?.id == map {
            Ok(position)
        } else {
            Err(Error::Interrupted)
        }
    }

    fn step(&self) -> Result<String> {
        let map = self.session.map()?.id;
        let start = self.position_on(map)?;
        let mut blocked = None;
        // Something can be in the way, so all directions are tried
        for direction in 0..8 {
            let angle = direction as f32 * std::f32::consts::FRAC_PI_4;
            match self.walk(map, start.towards(angle, STEP)) {
                Ok(there) => {
                    println!("{there}");
                    return self.walk(map, start);
                }
                Err(error @ Error::Timeout { .. }) => {
                    println!("  {error}. Trying another direction");
                    blocked = Some(error);
                }
                Err(error) => return Err(error),
            }
        }
        Err(blocked.unwrap_or(Error::NotLoaded))
    }

    fn walk(&self, map: MapId, to: Position) -> Result<String> {
        let from = self.position_on(map)?;
        let distance = from.distance_to(to);
        if distance > range::COMPASS {
            return Err(Error::Failed(format!("{distance:.0} is too far to walk")));
        }
        if distance <= THERE {
            return Ok("Walk: already there".to_owned());
        }
        self.send(Command::Move(to))?;
        let moved = || Ok(self.position_on(map)?.distance_to(from) > 10.0);
        self.wait("the first step", TO_BEGIN, moved)?;
        let limit = TO_BEGIN + Duration::from_secs_f32(distance / SLOW);
        let there = || Ok(self.position_on(map)?.distance_to(to) <= THERE);
        self.wait("the whole way", limit, there)?;
        Ok(format!("Walk: worked, {distance:.0} units"))
    }

    fn target(&self) -> Result<String> {
        let me = self.player()?;
        let now = self.session.target()?;
        let agents = self.session.agents()?;
        // The one that is the target already would show nothing
        let nearest = agents
            .iter()
            .filter(|agent| agent.kind == AgentKind::Living && !agent.is_dead())
            .filter(|agent| agent.id != me.id && Some(agent.id) != now)
            .min_by(|one, other| me.distance_to(one).total_cmp(&me.distance_to(other)));
        let Some(agent) = nearest else {
            return Err(Error::Unreadable(
                "an agent to target: go near one".to_owned(),
            ));
        };
        self.send(Command::ChangeTarget(agent.id))?;
        let chosen = || Ok(self.session.target()? == Some(agent.id));
        self.wait("the change of the target", TO_BEGIN, chosen)?;
        Ok(format!(
            "Target: worked, agent {}, {:?}, {:.0} away",
            agent.id,
            agent.allegiance,
            me.distance_to(agent)
        ))
    }

    fn skill(&self, slot: SkillSlot) -> Result<String> {
        let refuse = |why: &str| {
            let number = slot.number();
            Err(Error::Unreadable(format!("skill {number} as ready: {why}")))
        };
        if self.session.map()?.instance != Instance::Explorable {
            return refuse("skills only work in explorable areas");
        }
        let before = *self.session.skillbar(Member::Player)?.slot(slot);
        let Some(id) = before.skill else {
            return refuse("the slot is empty");
        };
        let skill = self.session.skill(id)?;
        let me = self.player()?;
        if !before.recharged {
            return refuse("it recharges");
        }
        if me.energy_points() < skill.energy as f32 {
            return refuse("not enough energy");
        }
        if before.adrenaline < skill.adrenaline {
            return refuse("not enough adrenaline");
        }
        let target: Option<AgentId> = self.session.target()?;
        self.send(Command::UseSkill { slot, target })?;
        let used = || {
            let now = *self.session.skillbar(Member::Player)?.slot(slot);
            Ok(!now.recharged
                || now.adrenaline < before.adrenaline
                || self.player()?.skill == Some(id))
        };
        // The player may have to walk to the target first
        let limit = skill.activation + Duration::from_secs(10);
        self.wait("the use of the skill", limit, used)?;
        // Done before the next command, which would end it
        self.session
            .sleep_with_ping(skill.activation + skill.aftercast)?;
        Ok(format!("Skill {}: worked, skill ID {id}", slot.number()))
    }

    /// Whether nothing failed. Goes on after a failure, and while a map loads.
    fn repeat(&self, actions: &[Action], time: Duration) -> Result<bool> {
        let start = self.session.now();
        let passed = || self.session.now().saturating_sub(start);
        let (mut worked, mut not_possible, mut failed) = (0, 0, 0);
        let mut maps = Vec::new();
        let result = 'all: loop {
            for action in actions {
                if passed() >= time {
                    break 'all Ok(());
                }
                if let Ok(map) = self.session.map()
                    && map.loaded
                    && maps.last() != Some(&map.id)
                {
                    println!("Map {}", map.id);
                    maps.push(map.id);
                }
                match self.perform(*action) {
                    Ok(what) => {
                        worked += 1;
                        println!("{what}");
                    }
                    Err(error) if error.is_passing() || error == Error::Interrupted => {
                        not_possible += 1;
                        let why = match error {
                            Error::Interrupted => "the map has changed".to_owned(),
                            error => error.to_string(),
                        };
                        println!("Not possible now: {why}");
                    }
                    Err(error @ (Error::Timeout { .. } | Error::CommandLost(_))) => {
                        failed += 1;
                        println!("FAILED: {error}");
                    }
                    Err(error) => break 'all Err(error),
                }
                self.session.sleep(Duration::from_secs(1))?;
            }
        };
        println!(
            "\nAfter {:.1} minutes: {worked} worked, {failed} failed, {not_possible} not possible, {} map changes",
            passed().as_secs_f32() / 60.0,
            maps.len().saturating_sub(1)
        );
        result.map(|()| failed == 0 && worked > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gw_core::Game;
    use gw_sim::{Character, Foe, Map, Scenario, Sim, SimSkill, World};

    fn parse(line: &str) -> Option<Options> {
        options(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn nothing_happens_without_a_clear_action() {
        for line in [
            "",
            "--client 7",
            "--check --step",
            "--skill 9",
            "--move 1",
            "--move NaN 0",
            "--stop",
        ] {
            assert_eq!(parse(line), None, "{line}");
        }
        assert_eq!(parse("--check").unwrap().actions, []);
        let repeat = parse("--repeat 30").unwrap();
        assert_eq!(repeat.actions, [Action::Step, Action::Target]);
        assert_eq!(repeat.repeat, Some(Duration::from_secs(1800)));
    }

    fn sim() -> Sim {
        let field = Map::explorable(MapId(2), Position::new(0.0, 0.0)).foe(Foe::at(4_000.0, 0.0));
        Scenario::new(field)
            .map(Map::outpost(MapId(3), Position::new(0.0, 0.0)))
            .player(Character::new().skill(SimSkill::heal(100, 80)))
            .at(Duration::from_secs(36_000), World::close_client)
            .start()
    }

    fn with<T>(sim: &Sim, act: impl FnOnce(&Test) -> T) -> T {
        let session = Session::new(sim, Control::new(), 1, |_| {});
        act(&Test {
            session: &session,
            waiting: &|| Ok(0),
        })
    }

    #[test]
    fn each_action_sees_that_it_worked() {
        let slot = SkillSlot::new(1).unwrap();
        for action in [
            Action::Step,
            Action::Move(Position::new(1_000.0, 0.0)),
            Action::Target,
            Action::Skill(slot),
        ] {
            let result = with(&sim(), |test| test.perform(action));
            assert!(result.is_ok(), "{action:?}: {result:?}");
        }
    }

    #[test]
    fn a_lost_command_is_not_called_a_success() {
        let slot = SkillSlot::new(1).unwrap();
        for action in [
            Action::Step,
            Action::Move(Position::new(1_000.0, 0.0)),
            Action::Target,
            Action::Skill(slot),
        ] {
            let sim = sim();
            sim.world(|world| world.lose_next(100));
            let result = with(&sim, |test| test.perform(action));
            assert!(matches!(result, Err(Error::Timeout { .. })), "{result:?}");
        }
    }

    #[test]
    fn a_command_that_the_main_loop_never_takes_is_an_error() {
        let sim = sim();
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let test = Test {
            session: &session,
            waiting: &|| Ok(1),
        };
        let result = test.perform(Action::Target);
        assert!(matches!(result, Err(Error::Timeout { .. })), "{result:?}");
    }

    #[test]
    fn repeating_goes_on_after_a_map_change_and_ends_in_time() {
        let sim = sim();
        // In the middle of a step
        sim.world(|world| {
            world.after(Duration::from_millis(60_300), |world| {
                // Far away from where the new map begins
                world.put_player(Position::new(9_000.0, 0.0));
                world.change_map(MapId(3));
            });
        });
        let minutes = Duration::from_secs(300);
        let worked = with(&sim, |test| test.repeat(&[Action::Step], minutes));
        assert_eq!(worked, Ok(true));
        assert_eq!(sim.map().unwrap().id, MapId(3));
        // The last action may take a moment longer
        assert!(sim.now() >= minutes && sim.now() < minutes + Duration::from_secs(60));

        sim.world(World::close_client);
        let closed = with(&sim, |test| test.repeat(&[Action::Step], minutes));
        assert!(closed.is_err());
    }
}
