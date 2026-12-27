//! Reads the recordings of runs, for the list of them and to play them back. No GPUI in here, and no game: only the files that
//! `gw-record` has written on this computer.

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gw_core::{Error, Level, MapId, Position, Vanquish, range};
use gw_data::maps;
use gw_record::{Entry, Place, Playing, Side, What};
use serde::Deserialize;

use crate::landscape::Landscape;
use crate::log::{Kind, Line};
use crate::lookout::{Foe, STEP, SURELY_SEEN, Seen};

/// Places are written only when somebody has moved. So who stands for long and then walks has begun at most this long before the
/// next place.
const LAST_LOOK: u64 = 1_000;
/// The game gives the number of somebody who has died to another one, but not at once.
const NEW_ONE: u64 = 30_000;
/// Nobody walks so far between two places: the game has put them there.
const JUMP: f32 = 2_000.;

/// What the list says about a recording.
#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    pub path: PathBuf,
    /// In bytes.
    pub size: u64,
    /// When it began, in milliseconds since 1970.
    pub clock: u64,
    /// `None` if somebody played by hand.
    pub bot: Option<String>,
    /// Each map once, with the time spent there: areas and missions first, and of those the longest one.
    pub maps: Vec<(MapId, Duration)>,
    pub hard_mode: bool,
    pub length: Duration,
    pub killed: usize,
    /// How often somebody of the party died.
    pub deaths: usize,
    pub end: End,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    Done,
    Stopped,
    Failed(String),
    /// The program was closed, so nobody wrote how it ended.
    CutOff,
}

impl End {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Done => "Done",
            Self::Stopped => "Stopped",
            Self::Failed(_) => "Failed",
            Self::CutOff => "Cut off",
        }
    }
}

impl Summary {
    /// Reads only the lines that are needed, because most are about where everybody is.
    pub fn read(path: &Path) -> io::Result<Self> {
        let mut told = Told::default();
        for_each_line(path, |t, kind, line| {
            told.last = t;
            if !matches!(kind, "places" | "stats" | "hit" | "told" | "moves") {
                told.hears(t, kind, line);
            }
        })?;
        let size = std::fs::metadata(path)?.len();
        told.summary(path, size)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "this is no recording"))
    }

    /// The map that it is about.
    pub fn title(&self) -> String {
        self.maps
            .first()
            .map_or("No map".into(), |(id, _)| name_of(*id))
    }

    pub fn player(&self) -> &str {
        self.bot.as_deref().unwrap_or("Played by hand")
    }

    /// Such as `2026-12-24_23-39-13.585_Auto Vanquish_13212`.
    pub fn name(&self) -> String {
        let name = self.path.file_stem().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }
}

pub fn name_of(map: MapId) -> String {
    maps::display_name(map).map_or_else(|| format!("Map {}", map.0), str::to_owned)
}

pub fn name_of_member(member: &Playing) -> String {
    member.hero.clone().unwrap_or_else(|| "You".into())
}

/// Calls it with the time, the kind and the text of each line. What cannot be understood is left out, such as the last line if
/// the computer was switched off.
fn for_each_line(path: &Path, mut each: impl FnMut(u64, &str, &str)) -> io::Result<()> {
    let mut file = BufReader::with_capacity(1 << 20, File::open(path)?);
    let mut line = Vec::new();
    while file.read_until(b'\n', &mut line)? > 0 {
        if let Ok(text) = std::str::from_utf8(&line)
            && let Some((t, kind)) = head(text)
        {
            each(t, kind, text);
        }
        line.clear();
    }
    Ok(())
}

/// Each line begins with `{"t":12092,"is":"died"`. Reading all of a line takes much longer.
fn head(line: &str) -> Option<(u64, &str)> {
    let (t, rest) = line.strip_prefix(r#"{"t":"#)?.split_once(',')?;
    let (kind, _) = rest.strip_prefix(r#""is":""#)?.split_once('"')?;
    Some((t.parse().ok()?, kind))
}

fn entry(line: &str) -> Option<What> {
    let entry: Entry = serde_json::from_str(line).ok()?;
    Some(entry.what)
}

/// What both the list and the playback have to know.
#[derive(Default)]
struct Told {
    /// Clock and bot.
    start: Option<(u64, Option<String>)>,
    visits: Vec<Visit>,
    hard_mode: bool,
    deaths: usize,
    end: Option<End>,
    last: u64,
}

/// From one loading screen to the next.
struct Visit {
    map: MapId,
    is_out: bool,
    from: u64,
    known: HashMap<u32, Known>,
    /// Foes that were killed, and those whose numbers others have by now.
    killed: BTreeMap<u32, u64>,
    killed_before: usize,
    /// What the game says, which also counts those that nobody saw dying.
    vanquish: Option<Vanquish>,
}

struct Known {
    side: Side,
    model: u32,
    /// When it came into sight last.
    seen: u64,
}

impl Visit {
    fn killed(&self) -> usize {
        let counted = self.vanquish.map_or(0, |it| it.killed as usize);
        counted.max(self.killed_before + self.killed.len())
    }

    fn sees(&mut self, t: u64, agent: u32, side: Side, model: u32) {
        let died = self.killed.get(&agent).copied();
        let last = self.known.insert(
            agent,
            Known {
                side,
                model,
                seen: t,
            },
        );
        if last.is_some_and(|it| is_another(it.side, it.model, died, model, t)) {
            self.killed_before += usize::from(self.killed.remove(&agent).is_some());
        }
    }
}

/// Whether the number of an agent belongs to somebody else now. Nobody gets that of somebody of the party.
fn is_another(side: Side, old: u32, died: Option<u64>, new: u32, t: u64) -> bool {
    let is_long_dead = died.is_some_and(|died| t > died + NEW_ONE);
    !matches!(side, Side::Me | Side::Hero | Side::Party) && (old != new || is_long_dead)
}

/// Who has died.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Death {
    Foe,
    Party,
    /// Or somebody who was dead when they came into sight.
    Other,
}

impl Told {
    fn hears(&mut self, t: u64, kind: &str, line: &str) {
        let needed = ["start", "map", "party", "seen", "died", "vanquish", "end"];
        if needed.contains(&kind)
            && let Some(what) = entry(line)
        {
            self.notes(t, &what);
        }
    }

    fn notes(&mut self, t: u64, what: &What) {
        match what {
            What::Start { clock, bot, .. } => self.start = Some((*clock, bot.clone())),
            What::Map { id, explorable, .. } => self.visits.push(Visit {
                map: MapId(*id as _),
                is_out: *explorable,
                from: t,
                known: HashMap::new(),
                killed: BTreeMap::new(),
                killed_before: 0,
                vanquish: None,
            }),
            What::Party { hard_mode, .. } => self.hard_mode = *hard_mode,
            What::Seen {
                agent, side, model, ..
            } => {
                if let Some(visit) = self.visits.last_mut() {
                    visit.sees(t, *agent, *side, *model);
                }
            }
            What::Died { agent } => {
                self.dies(t, *agent);
            }
            What::Vanquish { killed, left } => {
                if let Some(visit) = self.visits.last_mut() {
                    let (killed, left) = (*killed, *left);
                    visit.vanquish = Some(Vanquish { killed, left });
                }
            }
            What::End { error } => {
                self.end = Some(match error {
                    None => End::Done,
                    Some(error) if *error == Error::Stopped.to_string() => End::Stopped,
                    Some(error) => End::Failed(error.clone()),
                });
            }
            _ => {}
        }
    }

    fn dies(&mut self, t: u64, agent: u32) -> Death {
        let Some(visit) = self.visits.last_mut() else {
            return Death::Other;
        };
        let known = visit.known.get(&agent);
        match known.map(|it| (it.side, it.seen)) {
            // docs/recordings.md: it was dead before, and is no kill
            Some((_, seen)) if seen == t => Death::Other,
            Some((Side::Foe, _)) => {
                visit.killed.insert(agent, t);
                Death::Foe
            }
            Some((Side::Me | Side::Hero | Side::Party, _)) => {
                self.deaths += 1;
                Death::Party
            }
            _ => Death::Other,
        }
    }

    /// `None` without a first line.
    fn summary(&self, path: &Path, size: u64) -> Option<Summary> {
        let (clock, bot) = self.start.clone()?;
        let mut maps: Vec<(MapId, Duration, bool)> = Vec::new();
        for (place, visit) in self.visits.iter().enumerate() {
            let to = self.visits.get(place + 1).map_or(self.last, |it| it.from);
            let time = Duration::from_millis(to.saturating_sub(visit.from));
            match maps.iter_mut().find(|(id, ..)| *id == visit.map) {
                Some((_, all, is_out)) => {
                    *all += time;
                    *is_out |= visit.is_out;
                }
                None => maps.push((visit.map, time, visit.is_out)),
            }
        }
        maps.sort_by_key(|&(_, time, is_out)| std::cmp::Reverse((is_out, time)));
        Some(Summary {
            path: path.to_owned(),
            size,
            clock,
            bot,
            maps: maps.into_iter().map(|(id, time, _)| (id, time)).collect(),
            hard_mode: self.hard_mode,
            length: Duration::from_millis(self.last),
            killed: self.visits.iter().map(Visit::killed).sum(),
            deaths: self.deaths,
            end: self.end.clone().unwrap_or(End::CutOff),
        })
    }
}

/// A recording that can be played back.
#[derive(Debug)]
pub struct Replay {
    pub summary: Summary,
    pub scenes: Vec<Scene>,
    /// What happened, in order.
    pub lines: Vec<Line>,
    /// When a foe was killed.
    pub kills: Vec<u64>,
    /// When somebody of the party died.
    pub deaths: Vec<u64>,
}

/// One visit of a map.
#[derive(Debug)]
pub struct Scene {
    pub map: MapId,
    pub from: u64,
    pub to: u64,
    actors: BTreeMap<u32, Actor>,
    /// Those whose numbers others have by now.
    former: Vec<Actor>,
    player: Option<u32>,
    /// Where the player went, with a point after each [`STEP`].
    way: Vec<(u64, Position)>,
    vanquish: Vec<(u64, Vanquish)>,
    /// The party from this time on.
    party: Vec<(u64, Vec<Playing>)>,
    targets: Vec<(u64, Option<u32>)>,
}

#[derive(Debug)]
struct Actor {
    agent: u32,
    model: u32,
    side: Side,
    is_boss: bool,
    spots: Vec<Spot>,
    /// Out of sight from each of these times on, until its next place.
    gone: Vec<u64>,
    /// Dead or alive again.
    deaths: Vec<(u64, bool)>,
}

#[derive(Clone, Copy, Debug)]
struct Spot {
    t: u64,
    at: Position,
    /// In degrees.
    looks: f32,
    health: u8,
    energy: Option<u8>,
}

/// How everything was at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    pub seen: Seen,
    pub members: Vec<MemberNow>,
    /// Those who are neither foes nor of the party.
    pub others: Vec<(Position, Side)>,
    /// Living foes that have lost health, with what they have left in percent.
    pub wounded: Vec<(Position, u8)>,
    /// Where the one stands that the player aims at.
    pub target: Option<Position>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MemberNow {
    pub name: String,
    /// 0 for the player, and then the place of the hero.
    pub number: usize,
    /// `None` as long as it was not seen.
    pub at: Option<Position>,
    /// In percent.
    pub health: u8,
    pub energy: Option<u8>,
    pub is_dead: bool,
}

/// Only the places of a line. The reader for all kinds takes much longer.
#[derive(Deserialize)]
struct Places {
    all: Vec<Place>,
}

/// Somebody has begun to use a skill. There are so many of them that they are hidden at first.
pub fn is_skill(line: &Line) -> bool {
    line.kind == Kind::Message(Level::Debug)
}

impl Replay {
    pub fn read(path: &Path) -> io::Result<Self> {
        let mut reader = Reader::default();
        for_each_line(path, |t, kind, line| {
            reader.told.last = t;
            match kind {
                "places" => {
                    if let Ok(places) = serde_json::from_str::<Places>(line) {
                        reader.places(t, places.all);
                    }
                }
                "stats" | "hit" | "told" | "moves" | "projectile" | "effect_at" | "adrenaline"
                | "recharges" | "effect" | "worn" | "hero_worn" | "foe_holds" | "ground" => {}
                _ => {
                    if let Some(what) = entry(line) {
                        reader.hears(t, what);
                    }
                }
            }
        })?;
        let size = std::fs::metadata(path)?.len();
        reader
            .end(path, size)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "this is no recording"))
    }

    pub fn length(&self) -> u64 {
        self.summary.length.as_millis() as u64
    }

    /// The place of the scene in the list. While a map loads, it is still the last one.
    pub fn scene_at(&self, t: u64) -> usize {
        let after = self.scenes.partition_point(|scene| scene.from <= t);
        after.saturating_sub(1)
    }

    /// The last line that has happened by then. Skills count only if they are shown.
    pub fn line_at(&self, t: u64, with_skills: bool) -> Option<usize> {
        let after = self
            .lines
            .partition_point(|line| line.at.as_millis() as u64 <= t);
        self.shown_before(after, with_skills).next()
    }

    /// The first of the `most` shown lines above this one, or this one if there are none.
    pub fn line_above(&self, line: usize, most: usize, with_skills: bool) -> usize {
        let above = self.shown_before(line, with_skills).take(most);
        above.last().unwrap_or(line)
    }

    /// Backwards.
    fn shown_before(&self, end: usize, with_skills: bool) -> impl Iterator<Item = usize> {
        let lines = self.lines.get(..end).unwrap_or_default();
        let is_shown = move |line: &Line| with_skills || !is_skill(line);
        (0..lines.len())
            .rev()
            .filter(move |&at| is_shown(&lines[at]))
    }

    /// What everybody played then, the player first.
    pub fn party(&self, t: u64) -> &[Playing] {
        let scene = self.scenes.get(self.scene_at(t));
        scene.map(|scene| scene.party(t)).unwrap_or_default()
    }

    /// The health in percent of somebody who is in the party at the end of this time, each time that it was told.
    pub fn health(&self, member: usize, from: u64, to: u64) -> Vec<(u64, u8)> {
        let agent = self.party(to).iter().find(|it| it.member == member);
        let scene = self.scenes.get(self.scene_at(to));
        let actor = agent.and_then(|it| scene?.actors.get(&it.agent?));
        let Some(actor) = actor else {
            return Vec::new();
        };
        let now = |t| {
            actor
                .at(t)
                .map(|it| (t, if actor.is_dead(t) { 0 } else { it.health }))
        };
        let told = actor.spots.iter().map(|spot| spot.t);
        let told = told.chain(actor.deaths.iter().map(|(t, _)| *t));
        let mut times: Vec<_> = told
            .filter(|t| (from..to).contains(t))
            .chain([from, to])
            .collect();
        times.sort_unstable();
        times.into_iter().filter_map(now).collect()
    }

    /// `None` as long as nobody has seen the player.
    pub fn at(&self, t: u64) -> Option<Moment> {
        self.scenes.get(self.scene_at(t))?.at(t)
    }
}

impl Scene {
    /// Who had this number then.
    fn who(&self, agent: u32, t: u64) -> Option<&Actor> {
        let former = self.former.iter().filter(|it| it.agent == agent);
        let mut all = self.actors.get(&agent).into_iter().chain(former.rev());
        all.find(|actor| actor.at(t).is_some())
    }

    fn party(&self, t: u64) -> &[Playing] {
        let place = self.party.partition_point(|(at, _)| *at <= t).max(1) - 1;
        let party = self.party.get(place);
        party.map(|(_, all)| all.as_slice()).unwrap_or_default()
    }

    /// The whole way of the player on this map.
    pub fn way(&self) -> impl Iterator<Item = Position> {
        self.way.iter().map(|(_, at)| *at)
    }

    fn at(&self, t: u64) -> Option<Moment> {
        let me = self.actors.get(&self.player?)?;
        let here = me.at(t).or(me.spots.first().copied())?;
        let mut foes = Vec::new();
        let mut wounded = Vec::new();
        let mut others = Vec::new();
        let mut party = Vec::new();
        for actor in self.former.iter().chain(self.actors.values()) {
            let is_player = Some(actor.agent) == self.player;
            let Some(spot) = actor.at(t).filter(|_| !is_player) else {
                continue;
            };
            let (is_dead, is_gone) = (actor.is_dead(t), actor.is_gone(t));
            match actor.side {
                Side::Foe => {
                    // As on the map of a run: who was seen last from close by has gone away, and others are only too far away
                    if is_gone && !is_dead && spot.at.distance_to(here.at) < SURELY_SEEN {
                        continue;
                    }
                    if !is_dead && !is_gone && spot.health < 100 {
                        wounded.push((spot.at, spot.health));
                    }
                    let is_boss = actor.is_boss;
                    let at = spot.at;
                    foes.push(Foe {
                        at,
                        is_dead,
                        is_boss,
                    });
                }
                _ if is_gone => {}
                Side::Hero | Side::Party => party.push(spot.at),
                // Spirits and minions stay there for a while when they are dead
                side if !is_dead => others.push((spot.at, side)),
                _ => {}
            }
        }
        let before = |list: &[(u64, Vanquish)]| {
            let after = list.partition_point(|(at, _)| *at <= t);
            after.checked_sub(1).map(|place| list[place].1)
        };
        let walked = self.way.partition_point(|(at, _)| *at <= t);
        let members = self.party(t).iter().filter_map(|member| {
            let actor = self.actors.get(&member.agent?);
            let spot = actor.and_then(|actor| actor.at(t).or(actor.spots.first().copied()));
            Some(MemberNow {
                name: name_of_member(member),
                number: member.member,
                at: spot.map(|spot| spot.at),
                health: spot.map_or(0, |spot| spot.health),
                energy: spot.and_then(|spot| spot.energy),
                is_dead: actor.is_some_and(|actor| actor.is_dead(t)),
            })
        });
        let aims = self.targets.partition_point(|(at, _)| *at <= t);
        let target = aims.checked_sub(1).and_then(|place| self.targets[place].1);
        let target = target.and_then(|id| self.who(id, t));
        let target = target.filter(|actor| !actor.is_dead(t) && !actor.is_gone(t));
        let looks = here.looks.to_radians();
        Some(Moment {
            members: members.collect(),
            others,
            wounded,
            target: target.and_then(|actor| actor.at(t)).map(|spot| spot.at),
            seen: Seen {
                map: self.map,
                player: here.at,
                looks: (looks.cos(), looks.sin()),
                party,
                foes,
                way: self.way[..walked].iter().map(|(_, at)| *at).collect(),
                vanquish: before(&self.vanquish).filter(|it| it.killed + it.left > 0),
                explored: None,
            },
        })
    }

    /// When each square of the ground came into sight, in order. Those nobody has seen are left out.
    pub fn sighted(&self, ground: &Landscape) -> Vec<u64> {
        let mut left: Vec<Position> = ground.squares().to_vec();
        let mut times = Vec::new();
        for (t, at) in &self.way {
            left.retain(|square| {
                let is_seen = square.distance_to(*at) < range::COMPASS;
                if is_seen {
                    times.push(*t);
                }
                !is_seen
            });
        }
        times
    }
}

impl Actor {
    /// Between two places it walks straight. `None` as long as it was not seen.
    fn at(&self, t: u64) -> Option<Spot> {
        let next = self.spots.partition_point(|spot| spot.t <= t);
        let last = self.spots[next.checked_sub(1)?];
        let Some(next) = self.spots.get(next) else {
            return Some(last);
        };
        let left = last.t.max(next.t.saturating_sub(LAST_LOOK));
        if t <= left || last.at.distance_to(next.at) > JUMP || self.is_gone(t) {
            return Some(last);
        }
        let done = (t - left) as f32 / (next.t - left) as f32;
        let at = Position::new(
            last.at.x + (next.at.x - last.at.x) * done,
            last.at.y + (next.at.y - last.at.y) * done,
        );
        Some(Spot {
            at,
            looks: next.looks,
            ..last
        })
    }

    fn is_dead(&self, t: u64) -> bool {
        let after = self.deaths.partition_point(|(at, _)| *at <= t);
        after.checked_sub(1).is_some_and(|it| self.deaths[it].1)
    }

    fn is_gone(&self, t: u64) -> bool {
        let after = self.gone.partition_point(|at| *at <= t);
        after.checked_sub(1).is_some_and(|it| {
            let seen = self.spots.partition_point(|spot| spot.t <= t);
            let seen = seen.checked_sub(1).map(|it| self.spots[it].t);
            seen.is_none_or(|seen| seen <= self.gone[it])
        })
    }
}

#[derive(Default)]
struct Reader {
    told: Told,
    scenes: Vec<Scene>,
    lines: Vec<Line>,
    kills: Vec<u64>,
    deaths: Vec<u64>,
    /// Of kinds of foes and NPCs, for all that look the same.
    names: HashMap<u32, String>,
    /// Kind, and what to say as long as there is no name.
    kinds: HashMap<u32, (u32, String)>,
    /// Lines about somebody whose name can still come, with the kind and what comes after the name.
    unnamed: Vec<(usize, u32, String)>,
    members: HashMap<u32, String>,
}

impl Reader {
    fn places(&mut self, t: u64, all: Vec<Place>) {
        let Some(scene) = self.scenes.last_mut() else {
            return;
        };
        for place in all {
            let Some(actor) = scene.actors.get_mut(&place.a) else {
                continue;
            };
            let at = Position::new(place.x as f32, place.y as f32);
            actor.spots.push(Spot {
                t,
                at,
                looks: place.r as f32,
                health: place.hp,
                energy: place.en,
            });
            let last = scene.way.last();
            if scene.player == Some(place.a)
                && last.is_none_or(|(_, last)| last.distance_to(at) >= STEP)
            {
                scene.way.push((t, at));
            }
        }
    }

    fn say(&mut self, t: u64, kind: Kind, text: impl Into<String>) {
        let (at, text) = (Duration::from_millis(t), text.into());
        self.lines.push(Line { at, kind, text });
    }

    /// `text` comes after the name.
    fn say_of(&mut self, t: u64, kind: Kind, agent: u32, text: String) {
        if let Some(name) = self.members.get(&agent) {
            let text = format!("{name}{text}");
            return self.say(t, kind, text);
        }
        let Some((model, about)) = self.kinds.get(&agent).cloned() else {
            return self.say(t, kind, format!("Somebody{text}"));
        };
        match self.names.get(&model) {
            Some(name) => {
                let text = format!("{name}{text}");
                self.say(t, kind, text);
            }
            None => {
                self.unnamed.push((self.lines.len(), model, text.clone()));
                self.say(t, kind, format!("{about}{text}"));
            }
        }
    }

    fn hears(&mut self, t: u64, what: What) {
        if let What::Died { agent } = what {
            match self.told.dies(t, agent) {
                Death::Foe => {
                    self.kills.push(t);
                    self.say_of(t, Kind::Message(Level::Info), agent, " was killed".into());
                }
                Death::Party => {
                    self.deaths.push(t);
                    self.say_of(t, Kind::Message(Level::Warning), agent, " died".into());
                }
                Death::Other => {}
            }
        } else {
            self.told.notes(t, &what);
        }
        match what {
            What::Map { id, explorable, .. } => {
                if let Some(last) = self.scenes.last_mut() {
                    last.to = t;
                }
                self.kinds.clear();
                self.members.clear();
                let map = MapId(id as _);
                let kind = if explorable { "" } else { ", outpost" };
                self.say(t, Kind::Begin, format!("{}{kind}", name_of(map)));
                self.scenes.push(Scene {
                    map,
                    from: t,
                    to: t,
                    actors: BTreeMap::new(),
                    former: Vec::new(),
                    player: None,
                    way: Vec::new(),
                    vanquish: Vec::new(),
                    party: Vec::new(),
                    targets: Vec::new(),
                });
            }
            What::Message { level, text } => {
                let level = match level.as_str() {
                    "debug" => Level::Debug,
                    "warning" => Level::Warning,
                    "error" => Level::Error,
                    _ => Level::Info,
                };
                self.say(t, Kind::Message(level), text);
            }
            What::Step {
                number,
                total,
                name,
            } => self.say(t, Kind::Step, format!("Step {number} of {total}: {name}")),
            What::Dialog { id } => self.say(t, Kind::Answer, format!("Answered 0x{id:X}")),
            What::Chest => self.say(t, Kind::Message(Level::Info), "Opened a chest"),
            What::User { plays: true } => self.say(t, Kind::Turn, "The user plays"),
            What::User { plays: false } => self.say(t, Kind::Turn, "The bot goes on"),
            What::Casts { agent, skill, name } => {
                let skill = name.unwrap_or_else(|| format!("skill {skill}"));
                let kind = Kind::Message(Level::Debug);
                self.say_of(t, kind, agent, format!(" uses {skill}"));
            }
            What::Name { agent, name } => {
                if let Some((model, _)) = self.kinds.get(&agent) {
                    self.names.entry(*model).or_insert(name);
                }
            }
            What::End { error } => match (&self.told.end, error) {
                (Some(End::Stopped), _) => self.say(t, Kind::Stopped, "Stopped"),
                (_, Some(error)) => self.say(t, Kind::Message(Level::Error), error),
                (_, None) => self.say(t, Kind::Finished, "Finished"),
            },
            _ => self.scene_hears(t, what),
        }
    }

    fn scene_hears(&mut self, t: u64, what: What) {
        let Some(scene) = self.scenes.last_mut() else {
            return;
        };
        match what {
            What::Party { members, .. } => {
                let names = members.iter().filter_map(|member| {
                    let name = name_of_member(member);
                    Some((member.agent?, name))
                });
                self.members.extend(names);
                scene.party.push((t, members));
            }
            What::Seen {
                agent,
                side,
                model,
                level,
                profession,
                boss,
                ..
            } => {
                if side == Side::Me {
                    scene.player = Some(agent);
                }
                let what = match side {
                    Side::Me => "You".to_owned(),
                    Side::Hero => "A hero".into(),
                    Side::Party => "Somebody of the party".into(),
                    Side::Spirit => "A spirit or pet".into(),
                    Side::Minion => "A minion".into(),
                    Side::Npc => "An NPC".into(),
                    Side::Animal => "An animal".into(),
                    Side::Foe => {
                        let kind = profession.unwrap_or_else(|| "foe".into());
                        format!("A level {level} {kind}")
                    }
                };
                self.kinds.insert(agent, (model, what));
                let is_new = scene.actors.get(&agent).is_none_or(|it| {
                    let died = it.deaths.last().filter(|(_, is_dead)| *is_dead);
                    is_another(it.side, it.model, died.map(|(t, _)| *t), model, t)
                });
                if !is_new {
                    return;
                }
                let actor = Actor {
                    agent,
                    model,
                    side,
                    is_boss: boss,
                    spots: Vec::new(),
                    gone: Vec::new(),
                    deaths: Vec::new(),
                };
                if let Some(mut last) = scene.actors.insert(agent, actor) {
                    last.gone.push(t);
                    scene.former.push(last);
                }
            }
            What::Gone { agents } => {
                for agent in agents {
                    if let Some(actor) = scene.actors.get_mut(&agent) {
                        actor.gone.push(t);
                    }
                }
            }
            What::Died { agent } | What::Revived { agent } => {
                let is_dead = matches!(what, What::Died { .. });
                if let Some(actor) = scene.actors.get_mut(&agent) {
                    actor.deaths.push((t, is_dead));
                }
            }
            What::Vanquish { killed, left } => {
                scene.vanquish.push((t, Vanquish { killed, left }));
            }
            What::Target { agent } => scene.targets.push((t, agent)),
            _ => {}
        }
    }

    fn end(mut self, path: &Path, size: u64) -> Option<Replay> {
        let summary = self.told.summary(path, size)?;
        if let Some(last) = self.scenes.last_mut() {
            last.to = self.told.last;
        }
        for (place, model, text) in self.unnamed {
            if let Some(name) = self.names.get(&model) {
                self.lines[place].text = format!("{name}{text}");
            }
        }
        Some(Replay {
            summary,
            scenes: self.scenes,
            lines: self.lines,
            kills: self.kills,
            deaths: self.deaths,
        })
    }
}

/// Where the playback is. The time is given each time, so that nothing has to run in between.
#[derive(Clone, Copy, Debug)]
pub struct Playback {
    /// In milliseconds of the recording, at the moment in `since`.
    at: u64,
    /// `None` while it is paused.
    since: Option<Instant>,
    speed: u32,
    length: u64,
}

/// How many times faster than it was.
pub const SPEEDS: [u32; 5] = [1, 2, 5, 10, 30];

impl Playback {
    pub fn new(length: u64) -> Self {
        Self {
            at: 0,
            since: None,
            speed: 1,
            length,
        }
    }

    pub fn length(&self) -> u64 {
        self.length
    }

    pub fn at(&self, now: Instant) -> u64 {
        let played = self.since.map_or(0, |since| {
            let passed = now.saturating_duration_since(since).as_millis() as u64;
            passed * u64::from(self.speed)
        });
        (self.at + played).min(self.length)
    }

    pub fn is_playing(&self, now: Instant) -> bool {
        self.since.is_some() && self.at(now) < self.length
    }

    /// At the end, it begins again.
    pub fn play_or_pause(&mut self, now: Instant) {
        if self.is_playing(now) {
            self.at = self.at(now);
            self.since = None;
        } else {
            let at = self.at(now);
            self.at = if at < self.length { at } else { 0 };
            self.since = Some(now);
        }
    }

    pub fn go_to(&mut self, t: u64, now: Instant) {
        let was_playing = self.is_playing(now);
        self.at = t.min(self.length);
        self.since = was_playing.then_some(now);
    }

    /// Below 0 it goes back.
    pub fn skip(&mut self, by: Duration, is_back: bool, now: Instant) {
        let (at, by) = (self.at(now), by.as_millis() as u64);
        let to = if is_back {
            at.saturating_sub(by)
        } else {
            at + by
        };
        self.go_to(to, now);
    }

    pub fn speed(&self) -> u32 {
        self.speed
    }

    pub fn set_speed(&mut self, speed: u32, now: Instant) {
        self.go_to(self.at(now), now);
        self.speed = speed;
    }
}

/// All recordings in this folder, the newest first. Those that still go on are left out.
pub fn files(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let paths = entries.filter_map(|entry| Some(entry.ok()?.path()));
    let mut files: Vec<_> = paths
        .filter(|path| path.extension().is_some_and(|it| it == "jsonl"))
        .collect();
    files.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    Ok(files)
}

/// Whether somebody seems to write it just now: it has no end, and was changed only a moment ago.
pub fn is_going_on(summary: &Summary) -> bool {
    const LATELY: Duration = Duration::from_secs(15);
    let changed = std::fs::metadata(&summary.path).and_then(|it| it.modified());
    let ago = changed.ok().and_then(|changed| changed.elapsed().ok());
    summary.end == End::CutOff && ago.is_none_or(|ago| ago < LATELY)
}
