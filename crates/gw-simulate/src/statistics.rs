//! What happened in a simulated run, in numbers, for a program that shows them. Each is one line of JSON: the map at first, how far
//! each run is, each run when it is over, and at the end what could not be simulated.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gw_core::{AgentId, SkillId, WeaponSet};
use gw_record::world;
use gw_sim::{ByArrows, Entry, Happened, Sim, Who, World};
use serde::Serialize;
use serde_json::{Value, json};

use super::details::Details;
use super::journey::{self, Journey};
use super::ways::{Step, Way};
use super::{Answer, CALM, Place, Run, VERSION};

/// Between two looks at the party.
const EVERY: Duration = Duration::from_millis(500);
/// So many looks between two lines that tell how far the run is.
const TELLS: usize = 60;
/// So many looks between two places on the way that are told.
const APART: usize = 2;
/// Whoever hit last before somebody died has killed it, if it was not longer ago.
const KILLS_WITHIN: Duration = Duration::from_secs(10);
/// So many hits before a death are told.
const LAST_HITS: usize = 6;
/// Too little energy for most skills.
const LOW_ENERGY: f32 = 5.0;

/// The skill that everything without one counts as, such as attacks with the weapon.
const NONE: SkillId = SkillId(0);

/// Somebody that was seen.
struct Seen {
    who: Who,
    model: u32,
    level: u8,
    /// For spirits and minions.
    made_by: Option<(AgentId, SkillId)>,
}

/// The party at one moment.
#[derive(Clone)]
struct Look {
    at: (i32, i32),
    members: Vec<State>,
}

/// Everything is 0 for the dead.
#[derive(Clone, Default)]
struct State {
    at: (i32, i32),
    /// From 0 to 1.
    health: f32,
    energy: f32,
    most_energy: u32,
    has_on: Vec<SkillId>,
    /// The weapon set in its hands, if it has several.
    set: Option<WeaponSet>,
}

#[derive(Default)]
pub struct Watched {
    seed: u64,
    members: u32,
    seen: BTreeMap<AgentId, Seen>,
    /// Of each foe.
    ways: BTreeMap<AgentId, Way>,
    looks: Vec<Look>,
    /// When the bot began which of its actions, counted from 1.
    actions: Vec<(Duration, usize)>,
}

type Shared = Arc<Mutex<Watched>>;

/// Looks at the party again and again, and tells now and then how far it is.
pub fn watch(sim: &Sim, seed: u64, members: u32, journey: journey::Shared) -> Shared {
    let watched = Shared::new(Mutex::new(Watched {
        seed,
        members,
        ..Watched::default()
    }));
    let own = watched.clone();
    sim.world(|world| look(world, own, journey));
    watched
}

/// The bot begins this action now.
pub fn begins(sim: &Sim, watched: &Shared, action: usize) {
    let now = sim.world(|world| world.now());
    if let Ok(mut watched) = watched.lock() {
        watched.actions.push((now, action));
    }
}

fn whole(at: gw_core::Position) -> (i32, i32) {
    (at.x.round() as i32, at.y.round() as i32)
}

fn look(world: &mut World, watched: Shared, journey: journey::Shared) {
    // On the map after the last one there is nothing to see
    if journey.lock().is_ok_and(|it| it.is_over(world)) {
        return;
    }
    if let (None, Ok(mut watched)) = (world.player(), watched.lock())
        && let Some(last) = watched.looks.last().cloned()
    {
        // While the next map loads, all stays as it was, so that the number of a look still tells when it was
        watched.looks.push(last);
    }
    if let (Some(player), Ok(mut watched)) = (world.player(), watched.lock()) {
        let mut members = vec![State::default(); watched.members as usize];
        // All foes from the start, and also those that nobody ever meets
        let foes = world.foes();
        let t = (EVERY * watched.looks.len() as u32).as_millis() as u64;
        for foe in &foes {
            let way = watched.ways.entry(foe.id).or_default();
            way.go(t, whole(foe.position));
        }
        let foes = foes.into_iter().map(|foe| (Who::Foe, foe));
        let fighting = world.fighting().into_iter();
        let fighting: Vec<_> = fighting.map(|(who, _, agent, _)| (who, agent)).collect();
        for (who, agent) in fighting.iter().cloned().chain(foes) {
            watched.seen.entry(agent.id).or_insert_with(|| Seen {
                who,
                model: agent.model.0,
                level: agent.level,
                made_by: world.made_by(agent.id),
            });
        }
        for (_, agent) in fighting {
            let member = agent.id.0.checked_sub(1).map(|it| it as usize);
            if let Some(state) = member.and_then(|it| members.get_mut(it)) {
                *state = State {
                    at: whole(agent.position),
                    health: agent.health,
                    energy: agent.energy * agent.max_energy as f32,
                    most_energy: agent.max_energy,
                    has_on: world.staying_on(agent.id),
                    set: world.worn_set().filter(|_| agent.id == player.id),
                };
            }
        }
        watched.looks.push(Look {
            at: whole(player.position),
            members,
        });
        if watched.looks.len().is_multiple_of(TELLS)
            && let Ok(journey) = journey.lock()
        {
            let count = journey.count(world);
            let line = json!({
                "is": "progress",
                "seed": watched.seed,
                "seconds": watched.looks.len() as u64 * EVERY.as_millis() as u64 / 1_000,
                "killed": count.killed,
                "left": count.left,
            });
            println!("{line}");
        }
    }
    world.after(EVERY, |world| look(world, watched, journey));
}

/// The ground of a map, to draw it. Each piece has y, left and right of its upper side, and then those of the lower side.
pub fn map(home: &Path, map: &Place, is_hard: bool) -> Answer<String> {
    let ground = world::ground(home, map.id.0, map.mission.is_some())?;
    let pieces = ground.iter().flat_map(|it| &it.pieces);
    let pieces: Vec<_> = pieces
        .map(|(_, [a, b, c], [d, e, f])| [a, b, c, d, e, f])
        .collect();
    let line = json!({
        "is": "map",
        "version": VERSION,
        "id": map.id.0,
        "mode": if is_hard { "hard" } else { "normal" },
        "mission": map.mission.as_ref().map(|(told, _)| told.rewards()),
        "start": whole(map.start),
        "shrines": map.shrines.iter().map(|(at, _)| whole(*at)).collect::<Vec<_>>(),
        "pieces": pieces,
    });
    Ok(line.to_string())
}

/// `missing`: by skill, what of it is not simulated.
pub fn end(missing: &BTreeMap<String, BTreeSet<String>>) -> Answer<String> {
    Ok(json!({ "is": "end", "missing": missing }).to_string())
}

fn tenths<S: serde::Serializer>(number: &f32, to: S) -> Result<S::Ok, S::Error> {
    to.serialize_f64((f64::from(*number) * 10.0).round() / 10.0)
}

/// What a skill did for one member of the party. With what its spirits and minions did, which counts for the skill that made them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
struct OfSkill {
    used: u32,
    /// Stopped, or without a target in the end.
    failed: u32,
    hits: u32,
    #[serde(serialize_with = "tenths")]
    damage: f32,
    /// By conditions and hexes, bit by bit.
    #[serde(serialize_with = "tenths")]
    worn_down: f32,
    /// Also what was more than somebody had lost.
    #[serde(serialize_with = "tenths")]
    healing: f32,
    energy_paid: u32,
    energy_got: u32,
}

#[derive(Clone, Debug, Default, Serialize)]
struct OfMember {
    deaths: u32,
    interrupted: u32,
    knocked_down: u32,
    /// Health that it lost by hits, and bit by bit.
    #[serde(serialize_with = "tenths")]
    taken: f32,
    #[serde(serialize_with = "tenths")]
    worn_down: f32,
    #[serde(serialize_with = "tenths")]
    was_healed: f32,
    /// In fights, and as long as it was alive.
    #[serde(serialize_with = "tenths")]
    mean_energy: f32,
    most_energy: u32,
    /// Percent of that time.
    #[serde(serialize_with = "tenths")]
    without_energy: f32,
    skills: BTreeMap<u32, OfSkill>,
    /// By skill, percent of its time in fights.
    effects: BTreeMap<u32, u32>,
    /// By number, if it has several.
    sets: BTreeMap<u8, OfSet>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
struct OfSet {
    /// How often it took it in its hands.
    taken: u32,
    /// Percent of its time in fights.
    worn: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct LastHit {
    /// Milliseconds before the death.
    before: u64,
    by: String,
    skill: u32,
    #[serde(serialize_with = "tenths")]
    points: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Death {
    /// Milliseconds since the start.
    t: u64,
    member: u32,
    /// Where it was half a second before, or less.
    at: (i32, i32),
    /// Nobody, if it was hurt too long ago.
    by: Option<String>,
    skill: u32,
    hits: Vec<LastHit>,
}

#[derive(Clone, Debug, Default, Serialize)]
struct Fight {
    /// Milliseconds since the start.
    from: u64,
    to: u64,
    at: (i32, i32),
    #[serde(serialize_with = "tenths")]
    dealt: f32,
    #[serde(serialize_with = "tenths")]
    taken: f32,
    #[serde(serialize_with = "tenths")]
    healed: f32,
    /// By name.
    killed: BTreeMap<String, u32>,
    deaths: Vec<Death>,
    /// When, which member and which skill.
    used: Vec<(u64, u32, u32)>,
}

#[derive(Debug, Serialize)]
struct OfFoe {
    /// Place in the list of kinds.
    kind: usize,
    way: Vec<Step>,
    /// Milliseconds since the start. `None` if it is still alive.
    died: Option<u64>,
    /// Whoever hit it last before that. Spirits and minions count for their master. Foes of armies that are at war kill each other.
    by: Option<Owner>,
    /// The bot leaves it alone.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    aside: bool,
}

/// All foes with the same name and level.
#[derive(Debug, Default, Serialize)]
struct OfKind {
    name: String,
    level: u8,
    /// Damage to the party, and to its spirits, minions and allies.
    #[serde(serialize_with = "tenths")]
    to_party: f32,
    #[serde(serialize_with = "tenths")]
    to_others: f32,
    /// Members of the party that died by it.
    kills: u32,
    skills: BTreeMap<u32, OfSkill>,
}

/// The skills of a member of the party, of a kind of foe, or of nobody who counts.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Owner {
    Member(usize),
    Kind(usize),
}

struct Names<'a> {
    seen: &'a BTreeMap<AgentId, Seen>,
    of_models: &'a BTreeMap<u32, String>,
    members: u32,
}

impl Names<'_> {
    /// Whom somebody belongs to, and with which skill it was made.
    fn master(&self, id: AgentId) -> (AgentId, Option<SkillId>) {
        let made_by = self.seen.get(&id).and_then(|it| it.made_by);
        made_by.map_or((id, None), |(master, skill)| (master, Some(skill)))
    }

    fn member(&self, id: AgentId) -> Option<usize> {
        (1..=self.members)
            .contains(&id.0)
            .then(|| id.0 as usize - 1)
    }

    fn of_foe(&self, id: AgentId) -> (String, u8) {
        let Some(seen) = self.seen.get(&id) else {
            return ("Somebody unknown".into(), 0);
        };
        let name = self.of_models.get(&seen.model).cloned();
        let name = name.unwrap_or_else(|| format!("Foe {}", seen.model));
        (name, seen.level)
    }
}

pub struct Ended<'a> {
    /// What a mission says about it.
    pub mission: Option<Value>,
    /// Why the bot stopped.
    pub error: Option<&'a str>,
}

/// One line about a run that is over. `names` are those of foes, by model.
pub fn tell(
    sim: &Sim,
    watched: &Shared,
    journey: &Journey,
    run: &Run,
    ended: Ended,
    names: &BTreeMap<u32, String>,
    details: &Details,
) -> Answer<String> {
    let watched = watched.lock().map_err(|error| error.to_string())?;
    let arrows: Vec<_> = sim.world(|world| world.lost_to_arrows().collect());
    let names = Names {
        seen: &watched.seen,
        of_models: names,
        members: watched.members,
    };
    let (told, kinds) = Told::read(&sim.log(), &arrows, &watched, journey, &names);
    let seen = watched.seen.iter().map(|(id, seen)| {
        json!({
            "id": id.0,
            "side": side(seen.who),
            "level": seen.level,
            "kind": kinds.get(id),
            "name": names.of_models.get(&seen.model),
            "by": seen.made_by.map(|(master, _)| master.0),
            "skill": seen.made_by.map(|(_, skill)| skill.0),
        })
    });
    let looks = || watched.looks.iter().step_by(APART);
    let part = |it: f32| (it * 100.0).round() as u32;
    let line = json!({
        "is": "run",
        "seed": watched.seed,
        "error": ended.error,
        "mission": ended.mission,
        "is_farm": journey.is_farm(),
        // From when on it was on which map, in milliseconds
        "maps": journey.stays().map(|(came, map)| (came.as_millis() as u64, map.0)).collect::<Vec<_>>(),
        "seconds": run.lasted.as_secs(),
        "way": run.way,
        "killed": run.foes_died,
        "left": run.left,
        "hidden": run.hidden,
        "members": told.members,
        "fights": told.fights,
        "kinds": told.kinds,
        "foes": told.foes,
        "shrines": told.shrines,
        "actions": watched.actions.iter().map(|(at, action)| (at.as_millis() as u64, action)).collect::<Vec<_>>(),
        "looks": {
            "every": (EVERY * APART as u32).as_millis() as u64,
            "at": looks().map(|it| it.at).collect::<Vec<_>>(),
            "health": looks().map(|it| {
                it.members.iter().map(|it| part(it.health)).collect::<Vec<_>>()
            }).collect::<Vec<_>>(),
            "energy": looks().map(|it| {
                it.members.iter().map(|it| it.energy.round() as i32).collect::<Vec<_>>()
            }).collect::<Vec<_>>(),
        },
        "seen": seen.collect::<Vec<_>>(),
        "details": details,
    });
    Ok(line.to_string())
}

pub fn side(who: Who) -> &'static str {
    match who {
        Who::Party => "party",
        Who::Spirit => "spirit",
        Who::Minion => "minion",
        Who::Summoned => "summoned",
        Who::Foe => "foe",
        Who::SpiritOfFoe => "spirit_of_foe",
        Who::MinionOfFoe => "minion_of_foe",
    }
}

#[derive(Debug, Default)]
struct Told {
    members: Vec<OfMember>,
    kinds: Vec<OfKind>,
    foes: Vec<OfFoe>,
    fights: Vec<Fight>,
    /// When and where all were dead and came back.
    shrines: Vec<(u64, (i32, i32))>,
}

impl Told {
    /// Also of which kind each foe is.
    fn read(
        log: &[Entry],
        arrows: &[ByArrows],
        watched: &Watched,
        journey: &Journey,
        names: &Names,
    ) -> (Self, BTreeMap<AgentId, usize>) {
        let mut told = Self {
            members: vec![OfMember::default(); names.members as usize],
            ..Self::default()
        };
        let mut kinds: BTreeMap<(String, u8), usize> = BTreeMap::new();
        let mut kind_of = BTreeMap::new();
        let mut died = BTreeMap::new();
        for (id, _) in watched.seen.iter().filter(|(_, it)| it.who == Who::Foe) {
            let own = names.of_foe(*id);
            let next = kinds.len();
            let kind = *kinds.entry(own.clone()).or_insert(next);
            if kind == next {
                told.kinds.push(OfKind {
                    name: own.0,
                    level: own.1,
                    ..OfKind::default()
                });
            }
            kind_of.insert(*id, kind);
        }
        told.read_fights(log, watched);
        let owner = |by: AgentId| {
            let (master, made_with) = names.master(by);
            let member = names.member(master).map(Owner::Member);
            let owner = member.or(kind_of.get(&master).copied().map(Owner::Kind));
            (owner, made_with)
        };
        let mut last: BTreeMap<AgentId, VecDeque<(Duration, AgentId, SkillId, f32)>> =
            BTreeMap::new();
        for entry in log {
            let t = entry.at.as_millis() as u64;
            match &entry.what {
                Happened::Hurt {
                    target,
                    who,
                    by,
                    points,
                    skill,
                    ..
                } => {
                    let (owner, made_with) = owner(*by);
                    let skill = made_with.unwrap_or(*skill);
                    let is_ours = !matches!(who, Who::Foe | Who::SpiritOfFoe | Who::MinionOfFoe);
                    let fight = told.fight_at(t);
                    let hits = last.entry(*target).or_default();
                    hits.push_back((entry.at, *by, skill, *points));
                    if hits.len() > LAST_HITS {
                        hits.pop_front();
                    }
                    if let Some(member) = names.member(*target) {
                        told.members[member].taken += points;
                        if let Some(fight) = fight {
                            told.fights[fight].taken += points;
                        }
                    }
                    match (owner, is_ours) {
                        (Some(Owner::Member(_)), false) => {
                            if let (Some(fight), Who::Foe) = (fight, who) {
                                told.fights[fight].dealt += points;
                            }
                        }
                        (Some(Owner::Kind(kind)), true) => {
                            let kind = &mut told.kinds[kind];
                            match who {
                                Who::Party => kind.to_party += points,
                                _ => kind.to_others += points,
                            }
                        }
                        // What it costs a spirit to heal, and foes that fight each other
                        _ => continue,
                    }
                    // Only damage to foes counts for a skill, and not that to their spirits, as in the text
                    if is_ours || *who == Who::Foe {
                        told.of_skill(owner, skill, |it| {
                            it.hits += 1;
                            it.damage += points;
                        });
                    }
                }
                Happened::Healed {
                    target,
                    by,
                    skill,
                    points,
                    ..
                } => {
                    let (owner, made_with) = owner(*by);
                    let skill = if *skill == NONE {
                        made_with.unwrap_or(NONE)
                    } else {
                        *skill
                    };
                    told.of_skill(owner, skill, |it| it.healing += points);
                    if let Some(member) = names.member(*target) {
                        told.members[member].was_healed += points;
                        if let Some(fight) = told.fight_at(t) {
                            told.fights[fight].healed += points;
                        }
                    }
                }
                Happened::Energised {
                    target,
                    skill,
                    points,
                } => told.of_skill(owner(*target).0, *skill, |it| it.energy_got += points),
                Happened::Paid { by, skill, energy } => {
                    told.of_skill(owner(*by).0, *skill, |it| it.energy_paid += energy);
                }
                Happened::SkillUsed { by, skill, .. } => {
                    // Those of spirits are their attacks
                    let (owner, None) = owner(*by) else {
                        continue;
                    };
                    told.of_skill(owner, *skill, |it| it.used += 1);
                    if let (Some(Owner::Member(member)), Some(fight)) = (owner, told.fight_at(t)) {
                        told.fights[fight].used.push((t, member as u32, skill.0));
                    }
                }
                Happened::SkillFailed { by, skill, .. } => {
                    if let (owner, None) = owner(*by) {
                        told.of_skill(owner, *skill, |it| it.failed += 1);
                    }
                }
                Happened::Interrupted { target, .. } => {
                    if let Some(member) = names.member(*target) {
                        told.members[member].interrupted += 1;
                    }
                }
                Happened::KnockedDown { target, .. } => {
                    if let Some(member) = names.member(*target) {
                        told.members[member].knocked_down += 1;
                    }
                }
                Happened::Died(id) => {
                    let hits = last.remove(id).unwrap_or_default();
                    if let Some(member) = names.member(*id) {
                        told.members[member].deaths += 1;
                        let at = place_of(member, t, &watched.looks);
                        let death = death(entry.at, member, at, &hits, names);
                        let killer = hits.back().filter(|_| death.by.is_some());
                        if let Some(Owner::Kind(kind)) = killer.and_then(|it| owner(it.1).0) {
                            told.kinds[kind].kills += 1;
                        }
                        if let Some(fight) = told.fight_at(t) {
                            told.fights[fight].deaths.push(death);
                        }
                    } else if let Some(kind) = kind_of.get(id) {
                        // What it paid with its own health did not kill it
                        let mut others = hits.iter().rev().filter(|it| it.1 != *id);
                        let killer = others.next();
                        let killer = killer.filter(|it| entry.at - it.0 <= KILLS_WITHIN);
                        let by = killer.and_then(|it| owner(it.1).0);
                        died.insert(*id, (t, by));
                        // Nor did the party in this fight if other foes killed it, maybe far away
                        let is_ours = !matches!(by, Some(Owner::Kind(_)));
                        if let (Some(fight), true) = (told.fight_at(t), is_ours) {
                            let name = told.kinds[*kind].name.clone();
                            *told.fights[fight].killed.entry(name).or_default() += 1;
                        }
                    }
                }
                Happened::Revived(id) => {
                    died.remove(id);
                }
                Happened::TookWeaponSet(set) => {
                    if let Some(player) = told.members.first_mut() {
                        player.sets.entry(set.number()).or_default().taken += 1;
                    }
                }
                Happened::BackAtShrine(at) => told.shrines.push((t, whole(*at))),
                _ => {}
            }
        }
        for it in arrows {
            let (owner, made_with) = owner(it.by);
            let skill = made_with.unwrap_or(it.skill);
            match (owner, it.who) {
                (Some(Owner::Member(_)), Who::Foe)
                | (Some(Owner::Kind(_)), Who::Party | Who::Spirit | Who::Minion) => {
                    told.of_skill(owner, skill, |of| of.worn_down += it.points);
                }
                _ => {}
            }
        }
        told.foes = kind_of
            .iter()
            .map(|(id, kind)| OfFoe {
                kind: *kind,
                way: watched.ways.get(id).map(Way::short).unwrap_or_default(),
                died: died.get(id).map(|it| it.0),
                by: died.get(id).and_then(|it| it.1),
                aside: !journey.wants(*id),
            })
            .collect();
        told.read_looks(&watched.looks);
        (told, kind_of)
    }

    fn of_skill(&mut self, owner: Option<Owner>, skill: SkillId, does: impl FnOnce(&mut OfSkill)) {
        let skills = match owner {
            Some(Owner::Member(member)) => &mut self.members[member].skills,
            Some(Owner::Kind(kind)) => &mut self.kinds[kind].skills,
            None => return,
        };
        does(skills.entry(skill.0).or_default());
    }

    /// By the same rule as [`Run::read`].
    fn read_fights(&mut self, log: &[Entry], watched: &Watched) {
        let calm = CALM.as_millis() as u64;
        for entry in log {
            if !matches!(entry.what, Happened::Hurt { .. }) {
                continue;
            }
            let t = entry.at.as_millis() as u64;
            match self.fights.last_mut() {
                Some(fight) if t.saturating_sub(fight.to) <= calm => fight.to = t,
                _ => {
                    let look = (t / EVERY.as_millis() as u64) as usize;
                    let look = watched.looks.get(look).or(watched.looks.last());
                    self.fights.push(Fight {
                        from: t,
                        to: t,
                        at: look.map_or((0, 0), |it| it.at),
                        ..Fight::default()
                    });
                }
            }
        }
    }

    /// The fight at this time, also a little before it and after it.
    fn fight_at(&self, t: u64) -> Option<usize> {
        let calm = CALM.as_millis() as u64;
        let next = self.fights.partition_point(|it| it.to < t);
        let last = next
            .checked_sub(1)
            .filter(|&it| self.fights[it].to + calm >= t);
        let inside = self.fights.get(next).filter(|it| it.from <= t);
        inside.map(|_| next).or(last).or_else(|| {
            let comes = self.fights.get(next)?;
            (comes.from <= t + calm).then_some(next)
        })
    }

    fn read_looks(&mut self, looks: &[Look]) {
        let mut times = vec![0_u32; self.members.len()];
        let mut effects = vec![BTreeMap::<u32, u32>::new(); self.members.len()];
        let mut low = vec![0_u32; self.members.len()];
        let mut sets = BTreeMap::<u8, u32>::new();
        for (number, look) in looks.iter().enumerate() {
            let t = number as u64 * EVERY.as_millis() as u64;
            let next = self.fights.partition_point(|it| it.to < t);
            if self.fights.get(next).is_none_or(|it| it.from > t) {
                continue;
            }
            let alive = look.members.iter().enumerate();
            for (member, state) in alive.filter(|(_, it)| it.health > 0.0) {
                times[member] += 1;
                low[member] += u32::from(state.energy < LOW_ENERGY);
                self.members[member].mean_energy += state.energy;
                let most = &mut self.members[member].most_energy;
                *most = state.most_energy.max(*most);
                if let Some(set) = state.set {
                    *sets.entry(set.number()).or_default() += 1;
                }
                for skill in &state.has_on {
                    *effects[member].entry(skill.0).or_default() += 1;
                }
            }
        }
        let percent = |times: u32, all: f32| (100.0 * times as f32 / all).round() as u32;
        if let (Some(player), Some(all)) = (self.members.first_mut(), times.first()) {
            for (set, times) in sets {
                player.sets.entry(set).or_default().worn = percent(times, (*all).max(1) as f32);
            }
        }
        for (member, of) in self.members.iter_mut().enumerate() {
            let all = times[member].max(1) as f32;
            of.mean_energy /= all;
            of.without_energy = 100.0 * low[member] as f32 / all;
            let effects = std::mem::take(&mut effects[member]).into_iter();
            of.effects = effects
                .map(|(skill, times)| (skill, percent(times, all)))
                .collect();
        }
    }
}

/// Where a member of the party was last seen alive until this time.
fn place_of(member: usize, t: u64, looks: &[Look]) -> (i32, i32) {
    let until = (t / EVERY.as_millis() as u64) as usize + 1;
    let looks = &looks[..until.min(looks.len())];
    let mut alive = looks.iter().rev().filter_map(|it| it.members.get(member));
    let last = alive.find(|it| it.health > 0.0).map(|it| it.at);
    // Nobody saw it alive, so it is where the player was
    let player = || looks.last().map(|it| it.at);
    last.or_else(player).unwrap_or_default()
}

fn death(
    at: Duration,
    member: usize,
    place: (i32, i32),
    hits: &VecDeque<(Duration, AgentId, SkillId, f32)>,
    names: &Names,
) -> Death {
    let recent = hits.iter().filter(|it| at - it.0 <= KILLS_WITHIN);
    let hits = recent.map(|(when, by, skill, points)| LastHit {
        before: (at - *when).as_millis() as u64,
        by: match names.member(names.master(*by).0) {
            Some(_) => "The party itself".into(),
            None => names.of_foe(names.master(*by).0).0,
        },
        skill: skill.0,
        points: *points,
    });
    let hits: Vec<_> = hits.collect();
    let last = hits.last();
    Death {
        t: at.as_millis() as u64,
        member: member as u32,
        at: place,
        by: last.map(|it| it.by.clone()),
        skill: last.map_or(0, |it| it.skill),
        hits,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAYER: AgentId = AgentId(1);
    const HERO: AgentId = AgentId(2);
    const YETI: AgentId = AgentId(10);
    const OTHER_YETI: AgentId = AgentId(11);
    const SPIRIT: AgentId = AgentId(20);
    const BLOODSONG: SkillId = SkillId(1253);
    const STRIKE: SkillId = SkillId(1225);

    fn hurt(by: AgentId, target: AgentId, who: Who, points: f32, skill: SkillId) -> Happened {
        Happened::Hurt {
            target,
            who,
            by,
            points,
            dealt: points,
            by_armor: true,
            critical: false,
            skill,
        }
    }

    fn told(log: &[(u64, Happened)], arrows: &[ByArrows], looks: Vec<Look>) -> Told {
        let seen = |who, made_by| Seen {
            who,
            model: 7,
            level: 26,
            made_by,
        };
        let watched = Watched {
            seed: 0,
            members: 2,
            seen: BTreeMap::from([
                (PLAYER, seen(Who::Party, None)),
                (HERO, seen(Who::Party, None)),
                (YETI, seen(Who::Foe, None)),
                (OTHER_YETI, seen(Who::Foe, None)),
                (SPIRIT, seen(Who::Spirit, Some((HERO, BLOODSONG)))),
            ]),
            looks,
            ..Watched::default()
        };
        let names = Names {
            seen: &watched.seen,
            of_models: &BTreeMap::from([(7, "Red Yeti".to_owned())]),
            members: 2,
        };
        let log = log.iter().map(|(t, what)| Entry {
            at: Duration::from_millis(*t),
            what: what.clone(),
        });
        let journey = Journey::new(None, &[]);
        Told::read(&log.collect::<Vec<_>>(), arrows, &watched, &journey, &names).0
    }

    #[test]
    fn what_a_spirit_does_counts_for_the_skill_that_made_it() {
        let used = |by, skill| Happened::SkillUsed {
            by,
            skill,
            target: YETI,
        };
        let log = [
            (1_000, used(HERO, BLOODSONG)),
            (5_000, hurt(SPIRIT, YETI, Who::Foe, 25.0, BLOODSONG)),
            (6_000, hurt(SPIRIT, YETI, Who::Foe, 25.0, BLOODSONG)),
            (6_500, hurt(PLAYER, YETI, Who::Foe, 90.0, STRIKE)),
            (7_000, hurt(PLAYER, YETI, Who::Foe, 11.0, NONE)),
            // Not foes
            (7_100, hurt(PLAYER, SPIRIT, Who::SpiritOfFoe, 40.0, STRIKE)),
        ];
        let arrows = [ByArrows {
            target: YETI,
            who: Who::Foe,
            by: PLAYER,
            skill: STRIKE,
            points: 30.0,
        }];
        let told = told(&log, &arrows, Vec::new());
        let of_hero = told.members[1].skills[&BLOODSONG.0];
        assert_eq!(
            (of_hero.used, of_hero.hits, of_hero.damage),
            (1, 2, 50.0),
            "{told:?}"
        );
        let of_player = &told.members[0].skills;
        let strike = of_player[&STRIKE.0];
        assert_eq!((strike.damage, strike.worn_down), (90.0, 30.0));
        assert_eq!(of_player[&0].damage, 11.0);
        assert_eq!(told.fights[0].dealt, 151.0);
        // It was used a little before the first hit
        assert_eq!(told.fights[0].used, [(1_000, 1, BLOODSONG.0)]);
    }

    #[test]
    fn a_death_tells_who_did_it_and_how() {
        let log = [
            (1_000, hurt(YETI, PLAYER, Who::Party, 5.0, NONE)),
            (20_000, hurt(YETI, PLAYER, Who::Party, 300.0, STRIKE)),
            (21_000, hurt(OTHER_YETI, PLAYER, Who::Party, 280.0, NONE)),
            (21_000, Happened::Died(PLAYER)),
            (24_000, hurt(HERO, YETI, Who::Foe, 500.0, STRIKE)),
            (24_000, Happened::Died(YETI)),
            (60_000, Happened::Died(HERO)),
        ];
        let told = told(&log, &[], Vec::new());
        assert_eq!(told.fights.len(), 2);
        let fight = &told.fights[1];
        assert_eq!((fight.from, fight.to), (20_000, 24_000));
        assert_eq!(fight.killed, BTreeMap::from([("Red Yeti".to_owned(), 1)]));
        let death = &fight.deaths[0];
        assert_eq!((death.member, death.by.as_deref()), (0, Some("Red Yeti")));
        // The one 20 s before has nothing to do with it
        let hits: Vec<_> = death.hits.iter().map(|it| (it.before, it.skill)).collect();
        assert_eq!(hits, [(1_000, STRIKE.0), (0, 0)]);
        assert_eq!((told.kinds.len(), told.kinds[0].kills), (1, 1));
        let died: Vec<_> = told.foes.iter().map(|it| it.died).collect();
        assert_eq!(died, [Some(24_000), None]);
        // Somebody who dies outside of a fight still died
        assert_eq!(told.members[1].deaths, 1);
    }

    #[test]
    fn a_death_is_where_the_member_was_and_not_the_player() {
        let look = |x: i32, health: f32| Look {
            at: (0, 0),
            members: vec![
                State {
                    health: 1.0,
                    ..State::default()
                },
                State {
                    at: (x, 40),
                    health,
                    ..State::default()
                },
            ],
        };
        // One look each half second. It dies after 1.2 s, and is somewhere else once somebody has brought it back
        let looks = vec![look(100, 1.0), look(200, 0.5), look(300, 0.1)];
        let after = [look(0, 0.0), look(900, 0.5)];
        let looks = looks.into_iter().chain(after).collect();
        let log = [
            (1_000, hurt(YETI, HERO, Who::Party, 300.0, STRIKE)),
            (1_200, Happened::Died(HERO)),
        ];
        assert_eq!(told(&log, &[], looks).fights[0].deaths[0].at, (300, 40));
        assert_eq!(told(&log, &[], Vec::new()).fights[0].deaths[0].at, (0, 0));
    }

    #[test]
    fn a_dead_foe_tells_who_killed_it() {
        let log = [
            (1_000, hurt(PLAYER, YETI, Who::Foe, 30.0, STRIKE)),
            (2_000, hurt(OTHER_YETI, YETI, Who::Foe, 400.0, STRIKE)),
            // It pays for a skill with its health
            (2_500, hurt(YETI, YETI, Who::Foe, 50.0, NONE)),
            (3_000, Happened::Died(YETI)),
            (9_000, hurt(SPIRIT, OTHER_YETI, Who::Foe, 25.0, BLOODSONG)),
            (9_000, Happened::Died(OTHER_YETI)),
        ];
        let by = |told: &Told| told.foes.iter().map(|it| it.by).collect::<Vec<_>>();
        let killers = [Some(Owner::Kind(0)), Some(Owner::Member(1))];
        let of_both = told(&log, &[], Vec::new());
        assert_eq!(by(&of_both), killers);
        // The other one is no success of the party
        let killed = &of_both.fights[0].killed;
        assert_eq!(killed, &BTreeMap::from([("Red Yeti".to_owned(), 1)]));
        // Long after the last hit nobody did it, and whoever is brought back was not killed
        let log = [
            (1_000, hurt(PLAYER, YETI, Who::Foe, 30.0, STRIKE)),
            (20_000, Happened::Died(YETI)),
            (21_000, hurt(PLAYER, OTHER_YETI, Who::Foe, 30.0, STRIKE)),
            (21_000, Happened::Died(OTHER_YETI)),
            (22_000, Happened::Revived(OTHER_YETI)),
        ];
        let told = told(&log, &[], Vec::new());
        assert_eq!(by(&told), [None, None]);
        let died: Vec<_> = told.foes.iter().map(|it| it.died).collect();
        assert_eq!(died, [Some(20_000), None]);
    }

    #[test]
    fn energy_and_effects_are_only_counted_in_fights_and_for_the_living() {
        let state = |energy, has_on: &[SkillId]| State {
            at: (0, 0),
            set: None,
            health: 1.0,
            energy,
            most_energy: 50,
            has_on: has_on.to_vec(),
        };
        let look = |player: State| Look {
            at: (0, 0),
            members: vec![player, State::default()],
        };
        // One look each half second, and the fight goes from 1 to 2 s
        let looks = vec![
            look(state(50.0, &[])),
            look(state(50.0, &[])),
            look(state(30.0, &[STRIKE])),
            look(state(6.0, &[STRIKE])),
            look(state(3.0, &[])),
            look(state(50.0, &[])),
        ];
        let log = [
            (1_000, hurt(YETI, PLAYER, Who::Party, 5.0, NONE)),
            (2_000, hurt(YETI, PLAYER, Who::Party, 5.0, NONE)),
        ];
        let told = told(&log, &[], looks);
        let player = &told.members[0];
        assert_eq!(player.mean_energy, 13.0);
        assert_eq!(player.without_energy.round(), 33.0);
        assert_eq!(player.effects, BTreeMap::from([(STRIKE.0, 67)]));
        assert_eq!(told.members[1].mean_energy, 0.0);
    }
}
