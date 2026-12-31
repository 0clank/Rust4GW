//! A run to look at in 3D: where everybody was all the time, on which plane, with how much health, which doors were open, and what flew
//! through the air. What happened is in `details.rs`. It is only made with `--film`, because it takes as much room as all the rest.
//!
//! All times are in milliseconds since the start.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gw_core::{AgentId, SkillId};
use gw_sim::{Entry, Figure, Happened, Sim, Who, World};
use serde::Serialize;

use super::Answer;
use super::journey;
use super::statistics::side;
use super::ways::Way;

/// Between two looks. Whoever runs goes 70 in that time.
const EVERY: Duration = Duration::from_millis(250);
/// Somebody may have been so far from where the film shows it. That is less than the width of a person.
const OFF_BY: f64 = 15.0;
/// Smaller changes of the health, in percent, are not told on their own.
const LITTLE: u32 = 2;

/// Everything that was seen of somebody.
struct Seen {
    first: Figure,
    made_by: Option<(AgentId, SkillId)>,
    /// One for each stay on a plane.
    ways: Vec<(u32, Way)>,
    health: Vec<(u64, u32)>,
    last: u64,
}

#[derive(Default)]
pub struct Watched {
    seen: BTreeMap<AgentId, Seen>,
    /// How many maps the party has left.
    left: usize,
    closed: BTreeSet<u32>,
    doors: Vec<Door>,
    last: u64,
}

pub type Shared = Arc<Mutex<Watched>>;

/// When which plane was closed or opened. All that are closed when the party comes to a map are told at that time.
type Door = (u64, u32, bool);

/// When, by whom, at whom, to which place, and how long it flew.
type Shot = (u64, u32, u32, i32, i32, u64);

/// When, where, and on which plane.
type Place = (u64, i32, i32, u32);

#[derive(Debug, Serialize)]
struct Somebody {
    id: u32,
    side: &'static str,
    name: Option<String>,
    model: u32,
    level: u8,
    /// Its number in the game, 0 if nobody knows it.
    profession: u8,
    boss: bool,
    /// Who has called or raised it, and with which skill.
    by: Option<u32>,
    skill: Option<u32>,
    way: Vec<Place>,
    /// Percent, from this time on.
    health: Vec<(u64, u32)>,
    /// It was not there any more, for one whose body is gone or who went away.
    gone: Option<u64>,
}

#[derive(Debug, Serialize)]
struct Film {
    is: &'static str,
    seed: u64,
    who: Vec<Somebody>,
    doors: Vec<Door>,
    shots: Vec<Shot>,
}

pub fn watch(sim: &Sim, journey: journey::Shared) -> Shared {
    let watched = Shared::default();
    let own = watched.clone();
    sim.world(|world| look(world, own, journey));
    watched
}

fn look(world: &mut World, watched: Shared, journey: journey::Shared) {
    if journey.lock().is_ok_and(|it| it.is_over(world)) {
        return;
    }
    if let (Ok(mut watched), Some(_)) = (watched.lock(), world.player()) {
        watched.look(world);
    }
    world.after(EVERY, |world| look(world, watched, journey));
}

fn millis(time: Duration) -> u64 {
    time.as_millis() as u64
}

impl Watched {
    fn look(&mut self, world: &World) {
        let at = millis(world.now());
        self.last = at;
        let left = world.left_behind().len();
        if left != self.left {
            self.left = left;
            self.closed.clear();
        }
        let closed: BTreeSet<_> = world.closed_doors().into_iter().collect();
        let changed = closed.symmetric_difference(&self.closed);
        let changed = changed.map(|plane| (at, *plane, closed.contains(plane)));
        self.doors.extend(changed);
        self.closed = closed;
        for figure in world.figures() {
            let agent = &figure.agent;
            let place = (
                agent.position.x.round() as i32,
                agent.position.y.round() as i32,
            );
            let (id, plane) = (agent.id, agent.plane);
            let health = percent(agent.health);
            let seen = self.seen.entry(id).or_insert_with(|| Seen {
                first: figure,
                made_by: world.made_by(id),
                ways: Vec::new(),
                health: Vec::new(),
                last: at,
            });
            seen.last = at;
            match seen.ways.last_mut() {
                Some((last, way)) if *last == plane => way.go(at, place),
                _ => {
                    let mut way = Way::default();
                    way.go(at, place);
                    seen.ways.push((plane, way));
                }
            }
            let known = seen.health.last().map(|(_, known)| *known);
            let is_new = known.is_none_or(|known| {
                known.abs_diff(health) >= LITTLE || (known != health && health.is_multiple_of(100))
            });
            if is_new {
                seen.health.push((at, health));
            }
        }
    }
}

/// Only the dead have 0, and only those who are not hurt have 100.
fn percent(health: f32) -> u32 {
    match health {
        it if it <= 0.0 => 0,
        it if it >= 1.0 => 100,
        it => ((it * 100.0).round() as u32).clamp(1, 99),
    }
}

fn shots(log: &[Entry]) -> Vec<Shot> {
    let shots = log.iter().filter_map(|entry| match &entry.what {
        Happened::Shot {
            by,
            target,
            to,
            flies,
            ..
        } => Some((
            millis(entry.at),
            by.0,
            target.0,
            to.x.round() as i32,
            to.y.round() as i32,
            millis(*flies),
        )),
        _ => None,
    });
    shots.collect()
}

/// One line about a run that is over. `names` are those of foes, by model.
pub fn tell(
    sim: &Sim,
    watched: &Shared,
    seed: u64,
    names: &BTreeMap<u32, String>,
) -> Answer<String> {
    let watched = watched.lock().map_err(|error| error.to_string())?;
    let who = watched.seen.iter().map(|(id, seen)| {
        let Figure {
            agent,
            side: own,
            name,
        } = &seen.first;
        let known = names.get(&agent.model.0).cloned();
        // What a mission calls its foes is not always their name
        let name = match own {
            Some(Who::Foe) => known.or_else(|| name.clone()),
            _ => name.clone().or(known),
        };
        let ways = seen.ways.iter().flat_map(|(plane, way)| {
            let steps = way.within(OFF_BY).into_iter();
            steps.map(|step| (step.0, step.1, step.2, *plane))
        });
        Somebody {
            id: id.0,
            side: own.map_or("people", side),
            name,
            model: agent.model.0,
            level: agent.level,
            profession: agent.primary.map_or(0, |it| it as u8),
            boss: agent.is_boss(),
            by: seen.made_by.map(|(by, _)| by.0),
            skill: seen.made_by.map(|(_, skill)| skill.0),
            way: ways.collect(),
            health: seen.health.clone(),
            gone: (seen.last < watched.last).then(|| seen.last + millis(EVERY)),
        }
    });
    let film = Film {
        is: "film",
        seed,
        who: who.collect(),
        doors: watched.doors.clone(),
        shots: shots(&sim.log()),
    };
    serde_json::to_string(&film).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use gw_core::{Command, Control, MapId, Position, Session, SkillSlot};
    use gw_sim::fight::{Aim, DamageKind, Deed, Does, Fighter, SkillKind, To};
    use gw_sim::mission::{Do, If, Mission, Step};
    use gw_sim::{Character, Effect, Foe, Ground, Map, Scenario, SimSkill};
    use serde_json::{Value, json};

    fn seconds(count: u64) -> Duration {
        Duration::from_secs(count)
    }

    /// The player walks through a gate that opens after 3 s and throws a spell at the only foe, which dies of it.
    fn played() -> Value {
        let ground = Ground::drawn(&["######...######"])
            .plane(&["......###......"])
            .joined(
                (0, Position::new(1_190.0, 100.0)),
                (1, Position::new(1_210.0, 100.0)),
            )
            .joined(
                (1, Position::new(1_790.0, 100.0)),
                (0, Position::new(1_810.0, 100.0)),
            )
            .door(1);
        let opens = Step::new("opens")
            .needs(If::Passed(seconds(3)))
            .does(Do::Open(1));
        let hurts = Deed::new(Does::Damage(500, None), To::Target);
        let spell = SimSkill::new(7, Effect::Nothing)
            .range(1_000.0)
            .does(SkillKind::Spell, Aim::Foe, [hurts])
            .flies();
        let fighter = || Fighter::new(20).weapon((0, 0), DamageKind::Physical, seconds(2));
        let foe = Foe::at(2_900.0, 100.0).health(100).notices(0.0);
        let map = Map::explorable(MapId(1), Position::new(500.0, 100.0))
            .ground(ground)
            .mission(Mission::new().step(opens))
            .foe(foe.fighter(fighter()).named("the first one"));
        let player = Character::new().health(500).fighter(fighter()).skill(spell);
        let sim = Scenario::new(map).player(player).start();
        let journey = Arc::new(Mutex::new(journey::Journey::new(None, &[])));
        let watched = watch(&sim, journey);
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        session.sleep(seconds(4)).unwrap();
        let to = Position::new(2_100.0, 100.0);
        session.send(Command::Move(to)).unwrap();
        session.sleep(seconds(8)).unwrap();
        let target = sim.world(|world| world.foes()[0].id);
        let use_it = Command::UseSkill {
            slot: SkillSlot::new(1).unwrap(),
            target: Some(target),
        };
        session.send(use_it).unwrap();
        // The body lies there for 45 s
        session.sleep(seconds(60)).unwrap();
        let model = sim.world(|world| world.player()).unwrap().model.0;
        assert_eq!(model, 0);
        let names = BTreeMap::from([(0, "Am Fah Healer".to_owned())]);
        let film = tell(&sim, &watched, 5, &names).unwrap();
        serde_json::from_str(&film).unwrap()
    }

    #[test]
    fn a_film_tells_where_everybody_was_and_what_was_open() {
        let film = played();
        assert_eq!((&film["is"], &film["seed"]), (&json!("film"), &json!(5)));
        assert_eq!(film["doors"][0], json!([0, 1, true]));
        let opened = film["doors"][1].as_array().unwrap();
        assert_eq!(opened[1..], [json!(1), json!(false)]);
        assert!((3_000..=3_500).contains(&opened[0].as_u64().unwrap()));

        let who = film["who"].as_array().unwrap();
        let sides: Vec<_> = who.iter().map(|it| &it["side"]).collect();
        assert_eq!(sides, ["party", "foe"]);
        // It stands, walks over the plane of the gate, and stands again
        let way = who[0]["way"].as_array().unwrap();
        let mut planes: Vec<_> = way.iter().map(|it| it[3].as_u64().unwrap()).collect();
        planes.dedup();
        assert_eq!(planes, [0, 1, 0]);
        assert_eq!(way[0], json!([0, 500, 100, 0]));
        assert_eq!(way.last().unwrap()[1], json!(2_100));
        // Two for standing, two for each stretch on one of the planes, and where it stopped: not all 48 looks
        assert!(way.len() <= 9, "{way:?}");
        assert_eq!(who[0]["health"], json!([[0, 100]]));
    }

    #[test]
    fn whoever_dies_has_no_health_and_is_gone_with_its_body() {
        let film = played();
        let foe = &film["who"][1];
        assert_eq!(foe["name"], "Am Fah Healer");
        let health = foe["health"].as_array().unwrap();
        assert_eq!(health.len(), 2);
        assert_eq!((&health[0][1], &health[1][1]), (&json!(100), &json!(0)));
        let died = health[1][0].as_u64().unwrap();
        let gone = foe["gone"].as_u64().unwrap() - died;
        assert!((44_000..=47_000).contains(&gone), "{gone}");
        assert_eq!(film["who"][0]["gone"], Value::Null);
        // The spell flew to it before that
        let shots = film["shots"].as_array().unwrap();
        assert_eq!(shots.len(), 1);
        assert_eq!(
            (&shots[0][1], &shots[0][2]),
            (&film["who"][0]["id"], &foe["id"])
        );
        assert_eq!(shots[0][3], json!(2_900));
        assert!(shots[0][0].as_u64().unwrap() <= died);
    }
}
