//! Writes down everything that happens in a simulated run, to compare it with a recording.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gw_core::AgentId;
use gw_sim::{Entry, Happened, Sim, Who, World};
use serde_json::json;

use super::{Answer, skill_name};

/// Between two looks at where everybody stands.
const EVERY: Duration = Duration::from_millis(500);
/// Between two looks at what the party has on it. A recording has the time of each effect to about a tenth of a second.
const EFFECTS_EVERY: Duration = Duration::from_millis(100);
/// Others are too far from the player to matter.
const NEAR: f32 = 3_000.0;

/// How a line begins that says where everybody is.
const PLACES_BEGIN: &str = r#""is":"places","all":["#;

/// Lines with the time in front, in milliseconds.
pub type Lines = Arc<Mutex<Vec<(Duration, String)>>>;

/// Notes what the bot says about itself.
pub fn says(lines: &Lines, now: Duration, text: &str) {
    if let Ok(mut lines) = lines.lock() {
        lines.push((now, format!(r#""is":"message","text":{}"#, json!(text))));
    }
}

/// Notes again and again who is there, where, and with how much health.
pub fn watch(sim: &Sim) -> Lines {
    let lines = Lines::default();
    let own = lines.clone();
    sim.world(|world| look(world, own, Vec::new()));
    let own = lines.clone();
    sim.world(|world| look_at_effects(world, own, BTreeMap::new()));
    lines
}

/// Notes what begins and ends on the members of the party.
fn look_at_effects(world: &mut World, lines: Lines, mut on: BTreeMap<AgentId, BTreeSet<u32>>) {
    let now = world.now();
    let party = world.who_fights().filter(|(who, _)| *who == Who::Party);
    let party: Vec<_> = party.map(|(_, id)| id).collect();
    if let Ok(mut lines) = lines.lock() {
        for id in party {
            let has: BTreeSet<_> = world.staying_on(id).iter().map(|skill| skill.0).collect();
            let had = on.insert(id, has.clone()).unwrap_or_default();
            for skill in has.symmetric_difference(&had) {
                let begins = has.contains(skill);
                let line = format!(
                    r#""is":"on","agent":{},"skill":{skill},"on":{begins}"#,
                    id.0
                );
                lines.push((now, line));
            }
        }
    }
    world.after(EFFECTS_EVERY, |world| look_at_effects(world, lines, on));
}

/// `known` are those who were seen already, by their numbers.
fn look(world: &mut World, lines: Lines, mut known: Vec<bool>) {
    let now = world.now();
    if let (Some(player), Ok(mut lines)) = (world.player(), lines.lock()) {
        let is_new = |id: AgentId| !known.get(id.0 as usize).is_some_and(|is_known| *is_known);
        if world.who_fights().any(|(_, id)| is_new(id)) {
            for (who, _, agent, _) in world.fighting() {
                let number = agent.id.0 as usize;
                known.resize(known.len().max(number + 1), false);
                if std::mem::replace(&mut known[number], true) {
                    continue;
                }
                let made_with = world.made_with(agent.id).map_or(0, |skill| skill.0);
                let most = world.most_health(agent.id).unwrap_or(0);
                let master = world.master_of_spirit(agent.id).map_or(0, |it| it.0);
                let line = format!(
                    r#""is":"seen","agent":{},"side":"{who:?}","model":{},"level":{},"profession":"{:?}","max":{most},"made_with":{made_with},"master":{master}"#,
                    agent.id.0, agent.model.0, agent.level, agent.primary
                );
                lines.push((now, line));
            }
        }
        let near = world.fighting_near(player.position, NEAR);
        let mut all = String::with_capacity(PLACES_BEGIN.len() + near.len() * 130 + 1);
        all.push_str(PLACES_BEGIN);
        for (number, (who, is_awake, agent, health)) in near.into_iter().enumerate() {
            all.push_str(if number > 0 { r#",{"a":"# } else { r#"{"a":"# });
            push_whole(&mut all, agent.id.0.into());
            all.push_str(r#","x":"#);
            push_rounded(&mut all, agent.position.x, 0);
            all.push_str(r#","y":"#);
            push_rounded(&mut all, agent.position.y, 0);
            all.push_str(r#","p":"#);
            push_whole(&mut all, agent.plane.into());
            all.push_str(r#","v":"#);
            push_rounded(&mut all, agent.speed(), 0);
            all.push_str(r#","h":"#);
            push_rounded(&mut all, health, 0);
            all.push_str(r#","mh":"#);
            push_whole(&mut all, agent.max_health.into());
            all.push_str(r#","en":"#);
            push_rounded(&mut all, agent.energy, 2);
            all.push_str(r#","me":"#);
            push_whole(&mut all, agent.max_energy.into());
            let (health_arrows, energy_arrows, conditions) =
                world.arrows(agent.id).unwrap_or_default();
            all.push_str(r#","ha":"#);
            push_rounded(&mut all, health_arrows, 0);
            all.push_str(r#","ea":"#);
            push_rounded(&mut all, energy_arrows, 0);
            all.push_str(r#","c":["#);
            for (number, condition) in conditions.iter().enumerate() {
                let comma = if number > 0 { ", " } else { "" };
                let _ = write!(all, r#"{comma}"{condition:?}""#);
            }
            all.push(']');
            all.push_str(r#","m":"#);
            all.push_str(word(agent.is_moving()));
            all.push_str(r#","f":"#);
            all.push_str(word(is_awake));
            all.push_str(r#","on":["#);
            let on = match who {
                Who::Party => world.staying_on(agent.id),
                _ => Vec::new(),
            };
            for (number, skill) in on.iter().enumerate() {
                if number > 0 {
                    all.push(',');
                }
                push_whole(&mut all, skill.0.into());
            }
            all.push_str("]}");
        }
        all.push(']');
        lines.push((now, all));
    }
    world.after(EVERY, |world| look(world, lines, known));
}

fn word(is_so: bool) -> &'static str {
    if is_so { "true" } else { "false" }
}

/// The same as `{:.0}` or `{:.2}`, but much faster: there are a million numbers in a run.
fn push_rounded(out: &mut String, value: f32, digits: u32) {
    let one = 10_u64.pow(digits);
    // A double has room for all digits of the product, so that is what is rounded
    let parts = (f64::from(value) * one as f64).round_ties_even();
    if parts.is_nan() || parts.abs() > 1e15 {
        let _ = write!(out, "{value:.*}", digits as usize);
        return;
    }
    if parts.is_sign_negative() {
        out.push('-');
    }
    let parts = parts.abs() as u64;
    push_whole(out, parts / one);
    if digits > 0 {
        out.push('.');
        let mut digit = one / 10;
        while digit > 0 {
            out.push(char::from(b'0' + (parts / digit % 10) as u8));
            digit /= 10;
        }
    }
}

fn push_whole(out: &mut String, number: u64) {
    if number >= 10 {
        push_whole(out, number / 10);
    }
    out.push(char::from(b'0' + (number % 10) as u8));
}

/// The lines are gone after that.
pub fn write(path: &Path, lines: &Lines, log: &[Entry]) -> Answer<()> {
    let mut all = std::mem::take(&mut *lines.lock().map_err(|error| error.to_string())?);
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
            Happened::SkillFailed { by, skill, target } => format!(
                r#""is":"failed","by":{},"skill":{},"name":{:?},"target":{}"#,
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
            Happened::Healed {
                target,
                by,
                skill,
                points,
                ..
            } => format!(
                r#""is":"healed","target":{},"by":{},"skill":{},"name":{:?},"points":{points:.1}"#,
                target.0,
                by.0,
                skill.0,
                skill_name(*skill)
            ),
            Happened::Energised {
                target,
                skill,
                points,
            } => format!(
                r#""is":"energy","target":{},"skill":{},"name":{:?},"points":{points}"#,
                target.0,
                skill.0,
                skill_name(*skill)
            ),
            Happened::Paid { by, skill, energy } => format!(
                r#""is":"paid","by":{},"skill":{},"name":{:?},"energy":{energy}"#,
                by.0,
                skill.0,
                skill_name(*skill)
            ),
            Happened::Revived(id) => format!(r#""is":"revived","agent":{}"#, id.0),
            Happened::Attacks { by, target } => format!(
                r#""is":"attack","by":{},"target":{}"#,
                by.0,
                target.map_or(0, |it| it.0)
            ),
            Happened::Shot {
                by,
                target,
                to,
                flies,
                is_attack,
            } => format!(
                r#""is":"shot","by":{},"target":{},"x":{:.0},"y":{:.0},"ms":{},"attack":{is_attack}"#,
                by.0,
                target.0,
                to.x,
                to.y,
                flies.as_millis()
            ),
            Happened::ShotLost { by, target, why } => format!(
                r#""is":"shot_ends","by":{},"target":{},"how":"{why:?}""#,
                by.0, target.0
            ),
            Happened::EffectBegun {
                on,
                by,
                skill,
                condition,
                lasts,
            } => {
                let name = match condition {
                    // As the game writes them, such as Deep Wound
                    Some(gw_sim::fight::Condition::DeepWound) => "Deep Wound".to_owned(),
                    Some(gw_sim::fight::Condition::CrackedArmor) => "Cracked Armor".to_owned(),
                    Some(condition) => format!("{condition:?}"),
                    None => skill_name(*skill).to_string(),
                };
                format!(
                    r#""is":"effect","agent":{},"by":{},"skill":{},"name":{name:?},"lasts":{}"#,
                    on.0,
                    by.0,
                    skill.0,
                    lasts.as_millis()
                )
            }
            Happened::Interrupted { target, .. } => {
                format!(r#""is":"interrupted","agent":{}"#, target.0)
            }
            Happened::KnockedDown { target, by, lasts } => format!(
                r#""is":"knocked_down","agent":{},"by":{},"lasts":{}"#,
                target.0,
                by.0,
                lasts.as_millis()
            ),
            Happened::Died(id) => format!(r#""is":"died","agent":{}"#, id.0),
            Happened::Step(name) => format!(r#""is":"step","name":{}"#, json!(name)),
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use gw_core::{Control, MapId, ModelId, Position, Session};
    use gw_sim::fight::{Aim, Deed, Does, Fighter, Gives, SkillKind, Stay, To};
    use gw_sim::{Character, Effect, Foe, Map, Scenario, SimSkill};

    #[test]
    fn numbers_are_rounded_as_the_standard_library_does_it() {
        let halves = (-40..40).map(|it| it as f32 / 8.0);
        let others = [
            0.0,
            -0.0,
            0.005,
            0.995,
            0.125,
            99.995,
            12_345.5,
            8_388_607.5,
        ];
        let far = [1e20, -3.4e38, f32::INFINITY, f32::NAN];
        for value in halves.chain(others).chain(far) {
            for digits in [0, 2] {
                let mut own = String::new();
                push_rounded(&mut own, value, digits);
                assert_eq!(own, format!("{value:.*}", digits as usize), "{value}");
            }
        }
    }

    /// The game does not tell the health of a foe that nobody has targeted yet, and whoever reads the file needs it.
    #[test]
    fn everybody_is_written_with_the_most_health() {
        let at = Position::new(0.0, 0.0);
        let foe = Foe::at(2_000.0, 0.0).model(ModelId(7)).health(640);
        let foe = foe.fighter(Fighter::new(24));
        let map = Map::explorable(MapId(1), at).foe(foe);
        let player = Character::new().health(785);
        let sim = Scenario::new(map).player(player).start();
        let lines = watch(&sim);
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        session.sleep(EVERY).unwrap();
        let lines = lines.lock().unwrap();
        let seen = |model: &str, most: &str| {
            let mut texts = lines.iter().map(|(_, line)| line);
            texts.any(|it| it.contains(r#""is":"seen""#) && it.contains(model) && it.contains(most))
        };
        assert!(seen(r#""model":7,"#, r#""max":640,"#), "{lines:?}");
        assert!(seen(r#""side":"Party""#, r#""max":785,"#), "{lines:?}");
    }

    /// Who is hit in the half of a second before the next look at the places has a Shelter that began since the last one.
    #[test]
    fn effects_on_the_party_are_written_at_the_time_they_begin_and_end() {
        let at = Position::new(0.0, 0.0);
        let stay = Stay::new(Duration::from_millis(1_300)).gives(Gives::Health(20));
        let deed = Deed::new(Does::Leaves(stay), To::Own);
        let short = SimSkill::new(9, Effect::Nothing).does(SkillKind::Other, Aim::Own, [deed]);
        let map = Map::explorable(MapId(1), at);
        let sim = Scenario::new(map).party_begins_with(short).start();
        let lines = watch(&sim);
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        session.sleep(Duration::from_secs(3)).unwrap();
        let lines = lines.lock().unwrap();
        let when = |on: bool| {
            let text = format!(r#""skill":9,"on":{on}"#);
            let line = lines.iter().find(|(_, line)| line.contains(&text));
            line.map(|(time, _)| *time)
        };
        let lasted = when(false).unwrap() - when(true).unwrap();
        assert!((1_200..=1_400).contains(&lasted.as_millis()), "{lines:?}");
    }
}
