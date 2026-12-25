//! Writes down everything that happens in a simulated run, to compare it with a recording.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gw_core::AgentId;
use gw_sim::{Entry, Happened, Sim, World};

use super::{Answer, skill_name};

/// Between two looks at where everybody stands.
const EVERY: Duration = Duration::from_millis(500);
/// Others are too far from the player to matter.
const NEAR: f32 = 3_000.0;

/// Lines with the time in front, in milliseconds.
pub type Lines = Arc<Mutex<Vec<(Duration, String)>>>;

/// Notes again and again who is there, where, and with how much health.
pub fn watch(sim: &Sim) -> Lines {
    let lines = Lines::default();
    let own = lines.clone();
    sim.world(|world| look(world, own, BTreeSet::new()));
    lines
}

fn look(world: &mut World, lines: Lines, mut known: BTreeSet<AgentId>) {
    let now = world.now();
    if let (Some(player), Ok(mut lines)) = (world.player(), lines.lock()) {
        let mut all = String::new();
        for (who, is_awake, agent, health) in world.fighting() {
            if known.insert(agent.id) {
                let made_with = world.made_with(agent.id).map_or(0, |skill| skill.0);
                let line = format!(
                    r#""is":"seen","agent":{},"side":"{who:?}","model":{},"level":{},"profession":"{:?}","max":{},"made_with":{made_with}"#,
                    agent.id.0, agent.model.0, agent.level, agent.primary, agent.max_health
                );
                lines.push((now, line));
            }
            let at = agent.position;
            if at.distance_to(player.position) <= NEAR {
                let comma = if all.is_empty() { "" } else { "," };
                let _ = write!(
                    all,
                    r#"{comma}{{"a":{},"x":{:.0},"y":{:.0},"h":{health:.0},"en":{:.2},"m":{},"f":{is_awake}}}"#,
                    agent.id.0,
                    at.x,
                    at.y,
                    agent.energy,
                    agent.is_moving()
                );
            }
        }
        lines.push((now, format!(r#""is":"places","all":[{all}]"#)));
    }
    world.after(EVERY, |world| look(world, lines, known));
}

pub fn write(path: &Path, lines: &Lines, log: &[Entry]) -> Answer<()> {
    let mut all = lines.lock().map_err(|error| error.to_string())?.clone();
    all.extend(log.iter().filter_map(|entry| {
        let line = match &entry.what {
            Happened::SkillBegun { by, skill, target } => format!(
                r#""is":"begins","by":{},"skill":{},"name":{:?},"target":{}"#,
                by.0,
                skill.0,
                skill_name(*skill),
                target.0
            ),
            Happened::SkillUsed { by, skill, target } => format!(
                r#""is":"skill","by":{},"skill":{},"name":{:?},"target":{}"#,
                by.0,
                skill.0,
                skill_name(*skill),
                target.0
            ),
            Happened::Hurt {
                target,
                by,
                points,
                dealt,
                by_armor,
                critical,
                ..
            } => format!(
                r#""is":"hurt","target":{},"by":{},"points":{points:.1},"dealt":{dealt:.1},"by_armor":{by_armor},"critical":{critical}"#,
                target.0, by.0
            ),
            Happened::Attacks { by, target } => format!(
                r#""is":"attack","by":{},"target":{}"#,
                by.0,
                target.map_or(0, |it| it.0)
            ),
            Happened::Died(id) => format!(r#""is":"died","agent":{}"#, id.0),
            _ => return None,
        };
        Some((entry.at, line))
    }));
    all.sort_by_key(|(at, _)| *at);
    let mut out = String::new();
    for (at, line) in all {
        let _ = writeln!(out, r#"{{"t":{},{line}}}"#, at.as_millis());
    }
    std::fs::write(path, out).map_err(|error| format!("{}: {error}", path.display()))
}
