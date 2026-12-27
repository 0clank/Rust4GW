//! Why somebody of the party has died: each fight of a recording in which that happened, with who was in it and what hit whom.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::Path;

use gw_core::{FightMessage, range};
use serde::Deserialize;

use crate::entry::{Entry, Place, Side, What};

type Point = (i32, i32);

/// A fight is over when nobody was hit for so long. The simulation goes by the same.
const CALM: u64 = 8_000;
/// So long before the first hit it is looked where everybody stands: the foes have not noticed the party yet.
const BEFORE: u64 = 4_000;
/// Those who die so shortly after another one have died together.
const TOGETHER: u64 = 2_000;
/// What came this long before a death counts at most.
const LONGEST: u64 = 15_000;
/// Somebody with less than this many percent has begun to die.
const WELL: u8 = 80;
/// A skill hits at most so long after it was told that it is used up.
const AT_ONCE: u64 = 60;
/// An attack takes at most so long until it hits.
const ATTACK: u64 = 4_000;
/// Foes that somebody was hit by with a skill for an area mostly go on with it for as long.
const GOES_ON: u64 = 12_000;
/// The game gives the number of somebody who has died to another one, but not at once.
const NEW_ONE: u64 = 30_000;
/// A point of a way is this far from the one before.
const STEP: f32 = 300.0;
/// Neighbours in a group stand this close together, as for the groups of the database.
const NEIGHBOURS: f32 = 600.0;

/// One in which somebody of the party has died. All times are milliseconds of the recording.
#[derive(Clone, Debug, PartialEq)]
pub struct Fight {
    pub map: u32,
    pub hard_mode: bool,
    /// The first and the last hit.
    pub from: u64,
    pub to: u64,
    /// The player first. Where they were shortly before the first hit.
    pub party: Vec<Member>,
    pub foes: Vec<FoeInFight>,
    /// The effects that somebody of the party had when it began, such as those of consumables, as numbers of skills.
    pub effects: BTreeSet<u32>,
    /// On the party, by foes.
    pub hits: Vec<Hit>,
    pub deaths: Vec<Deaths>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    pub agent: u32,
    /// 0 for the player, and then the place of the hero.
    pub number: usize,
    /// `None` for the player.
    pub hero: Option<String>,
    pub at: Point,
    pub plane: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FoeInFight {
    pub agent: u32,
    pub model: u32,
    pub level: u8,
    pub profession: Option<String>,
    /// In the language of the game.
    pub name: Option<String>,
    /// Where it was shortly before the first hit, or where it came into sight.
    pub at: Point,
    pub plane: u32,
    /// Where it walked before it was in the fight, and how fast. 0 if it stood.
    pub way: Vec<Point>,
    pub speed: f32,
    /// The first time that it was hit, or that it hit somebody.
    pub joined: u64,
    pub died: Option<u64>,
    /// Those that stood together have the same number.
    pub group: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum With {
    /// With the number of the game.
    Skill(u32),
    /// Without any skill.
    Attack,
    /// The game has not told.
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub t: u64,
    /// The number of the member.
    pub on: usize,
    /// The agent of the foe.
    pub by: u32,
    pub with: With,
    /// 0 if the game had not told how much health the member has.
    pub points: u32,
}

/// Those who died at almost the same time.
#[derive(Clone, Debug, PartialEq)]
pub struct Deaths {
    /// The first one of them.
    pub t: u64,
    pub dead: Vec<Dead>,
    /// The strongest hit that all of them had shortly before, if there are several. It can have hit others too.
    pub strike: Option<Strike>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Dead {
    /// The number of the member.
    pub member: usize,
    pub t: u64,
    pub at: Point,
    /// How long it took from when it was well.
    pub fell_in: u64,
    /// What hit it in that time, the worst first.
    pub causes: Vec<Cause>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cause {
    /// The kind of the foes, and how many of them did it.
    pub model: u32,
    pub foes: u32,
    pub with: With,
    pub hits: u32,
    pub points: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Strike {
    pub t: u64,
    pub by: u32,
    pub with: With,
    /// The numbers of the members, and where they stood.
    pub on: Vec<(usize, Point)>,
    pub points: u32,
}

impl Fight {
    pub fn member(&self, number: usize) -> Option<&Member> {
        self.party.iter().find(|it| it.number == number)
    }

    pub fn foe(&self, agent: u32) -> Option<&FoeInFight> {
        self.foes.iter().find(|it| it.agent == agent)
    }

    /// The foes that had joined and still lived at this moment.
    pub fn fighting(&self, t: u64) -> impl Iterator<Item = &FoeInFight> {
        let lives = move |foe: &&FoeInFight| foe.died.is_none_or(|died| died > t);
        self.foes
            .iter()
            .filter(move |it| it.joined <= t)
            .filter(lives)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub fights: Vec<Fight>,
    /// When somebody died outside of any fight, and the number of the member.
    pub others: Vec<(u64, usize)>,
    /// Older recordings do not tell who was hit by whom, so nobody knows why somebody died.
    pub has_hits: bool,
}

pub fn read(path: &Path) -> io::Result<Report> {
    let mut reader = Reader::default();
    let mut file = BufReader::with_capacity(1 << 20, File::open(path)?);
    let mut line = Vec::new();
    while file.read_until(b'\n', &mut line)? > 0 {
        if let Ok(text) = std::str::from_utf8(&line)
            && let Some((t, kind)) = head(text)
        {
            reader.hears(t, kind, text);
        }
        line.clear();
    }
    reader.leaves();
    let mut report = reader.report;
    let is_in_fight = |t: u64| {
        let mut deaths = report.fights.iter().flat_map(|it| &it.deaths);
        deaths.any(|it| it.dead.iter().any(|dead| dead.t == t))
    };
    let mut others = reader.died;
    others.retain(|(t, _)| !is_in_fight(*t));
    report.others = others;
    Ok(report)
}

/// Each line begins with `{"t":12092,"is":"died"`. Reading all of a line takes much longer.
fn head(line: &str) -> Option<(u64, &str)> {
    let (t, rest) = line.strip_prefix(r#"{"t":"#)?.split_once(',')?;
    let (kind, _) = rest.strip_prefix(r#""is":""#)?.split_once('"')?;
    Some((t.parse().ok()?, kind))
}

/// Only the places of a line. The reader for all kinds takes much longer.
#[derive(Deserialize)]
struct Places {
    all: Vec<Place>,
}

struct Somebody {
    side: Side,
    model: u32,
    level: u8,
    profession: Option<String>,
    spots: Vec<(u64, Place)>,
    died: Vec<u64>,
}

/// One that the game has told of, before it is known what it was.
struct RawHit {
    t: u64,
    on: u32,
    by: u32,
    is_weapon: bool,
    skill: Option<u32>,
    points: u32,
}

/// What a foe does, to find out what its hits are.
#[derive(Default)]
struct Doing {
    /// When it began to attack, with the skill.
    attacks: Vec<(u64, With)>,
    /// When a skill was used up.
    finished: Vec<(u64, u32)>,
    /// The last one that it has begun.
    begun: Option<u32>,
    /// Skills that the game has named with a hit.
    told: Vec<(u64, u32)>,
}

#[derive(Default)]
struct Reader {
    report: Report,
    /// Of the party.
    died: Vec<(u64, usize)>,
    map: u32,
    hard_mode: bool,
    /// Of kinds of foes.
    names: HashMap<u32, String>,
    // From here on only of this map
    who: BTreeMap<u32, Somebody>,
    /// By agent, the number and the name of the hero.
    members: BTreeMap<u32, (usize, Option<String>)>,
    /// That somebody of the party has now, and those of the moment when the fight began.
    effects: BTreeSet<(usize, u32)>,
    at_first: BTreeSet<u32>,
    hits: Vec<RawHit>,
    /// When a foe hit somebody of the party or their creatures, or was hit by one of them.
    blows: Vec<(u64, u32)>,
    doing: HashMap<u32, Doing>,
    /// The game names the skill of the hits that come next, if they are of the same moment.
    named: Option<(u64, u32, Option<u32>)>,
}

impl Reader {
    fn hears(&mut self, t: u64, kind: &str, line: &str) {
        // Not at the end of the map: until then other foes can have the numbers of these
        if self.blows.last().is_some_and(|(last, _)| t > last + CALM) {
            self.ends_fight();
        }
        match kind {
            "places" => {
                if let Ok(places) = serde_json::from_str::<Places>(line) {
                    for place in places.all.into_iter().filter(Place::is_on_map) {
                        if let Some(it) = self.who.get_mut(&place.a) {
                            it.spots.push((t, place));
                        }
                    }
                }
            }
            "map" | "party" | "seen" | "name" | "died" | "hit" | "told" | "casts" | "effect" => {
                if let Ok(Entry { what, .. }) = serde_json::from_str(line) {
                    self.notes(t, what);
                }
            }
            _ => {}
        }
    }

    fn notes(&mut self, t: u64, what: What) {
        match what {
            What::Map { id, .. } => {
                self.leaves();
                self.map = id;
            }
            What::Party { hard_mode, members } => {
                self.hard_mode = hard_mode;
                for member in members {
                    if let Some(agent) = member.agent {
                        self.members.insert(agent, (member.member, member.hero));
                    }
                }
            }
            What::Seen {
                agent,
                side,
                model,
                level,
                profession,
                ..
            } => {
                let is_same = self.who.get(&agent).is_some_and(|it| {
                    let died = it.died.last();
                    let is_long_dead = died.is_some_and(|died| t > died + NEW_ONE);
                    it.model == model && it.side == side && !(side == Side::Foe && is_long_dead)
                });
                if !is_same {
                    let somebody = Somebody {
                        side,
                        model,
                        level,
                        profession,
                        spots: Vec::new(),
                        died: Vec::new(),
                    };
                    self.who.insert(agent, somebody);
                }
            }
            What::Name { agent, name } => {
                if let Some(it) = self.who.get(&agent) {
                    self.names.insert(it.model, name);
                }
            }
            What::Died { agent } => {
                let member = self.members.get(&agent).map(|(number, _)| (t, *number));
                self.died.extend(member);
                if let Some(it) = self.who.get_mut(&agent) {
                    it.died.push(t);
                }
            }
            What::Effect {
                member, skill, on, ..
            } => {
                if on {
                    self.effects.insert((member, skill));
                } else {
                    self.effects.remove(&(member, skill));
                }
            }
            What::Casts { agent, skill, .. } => {
                self.doing.entry(agent).or_default().begun = Some(skill);
            }
            What::Told {
                agent,
                name,
                value,
                ago,
                ..
            } => self.is_told(t.saturating_sub(ago), agent, name.as_deref(), value as u32),
            What::Hit {
                agent,
                by,
                id,
                part,
                points,
                ago,
                ..
            } => self.is_hit(t.saturating_sub(ago), agent, by, id, part, points),
            _ => {}
        }
    }

    fn is_told(&mut self, t: u64, agent: u32, name: Option<&str>, value: u32) {
        let doing = self.doing.entry(agent).or_default();
        match name {
            Some("attack_started") => doing.attacks.push((t, With::Attack)),
            Some("attack_skill_started") => doing.attacks.push((t, With::Skill(value))),
            Some("skill_finished") => doing.finished.extend(doing.begun.map(|it| (t, it))),
            Some("instant_skill") => doing.finished.push((t, value)),
            // Only of the player: with the first hit after it, the one whose skill it is becomes known
            Some("skill_of_hit") => self.named = Some((t, value, None)),
            _ => {}
        }
    }

    fn is_hit(&mut self, t: u64, on: u32, by: u32, id: u32, part: f32, points: Option<i32>) {
        let is_weapon = matches!(id, FightMessage::DAMAGE | FightMessage::CRITICAL);
        if part >= 0.0 || !(is_weapon || id == FightMessage::ARMOR_IGNORING) {
            return;
        }
        let is_foe = |agent: u32| self.who.get(&agent).is_some_and(|it| it.side == Side::Foe);
        let of_us = |agent: u32| {
            let side = self.who.get(&agent).map(|it| it.side);
            matches!(
                side,
                Some(Side::Me | Side::Hero | Side::Party | Side::Spirit | Side::Minion)
            )
        };
        if self.blows.is_empty() {
            self.at_first = self.effects.iter().map(|(_, skill)| *skill).collect();
        }
        match (is_foe(on), is_foe(by)) {
            (true, false) if of_us(by) => self.blows.push((t, on)),
            (false, true) if of_us(on) => self.blows.push((t, by)),
            _ => return,
        }
        self.report.has_hits = true;
        if !self.members.contains_key(&on) || !is_foe(by) {
            return;
        }
        let skill = match &mut self.named {
            Some((at, skill, whose)) if *at == t && whose.is_none_or(|it| it == by) => {
                *whose = Some(by);
                self.doing.entry(by).or_default().told.push((t, *skill));
                Some(*skill)
            }
            _ => None,
        };
        self.hits.push(RawHit {
            t,
            on,
            by,
            is_weapon,
            skill,
            points: points.unwrap_or(0).unsigned_abs(),
        });
    }

    /// The party leaves the map, or the recording ends.
    fn leaves(&mut self) {
        self.ends_fight();
        self.who.clear();
        self.members.clear();
        self.effects.clear();
    }

    fn ends_fight(&mut self) {
        self.blows.sort_unstable();
        if let (Some((from, _)), Some((to, _))) = (self.blows.first(), self.blows.last()) {
            let fight = self.fight(*from, *to, self.known_hits());
            self.report.fights.extend(fight);
        }
        self.hits.clear();
        self.blows.clear();
        self.doing.clear();
        self.named = None;
    }

    /// With what each of them was.
    fn known_hits(&self) -> Vec<Hit> {
        // All that somebody hits at the same moment is one skill, and the game names it only if the player is among those who are hit
        let mut together: BTreeMap<(u64, u32), (BTreeSet<u32>, Option<u32>)> = BTreeMap::new();
        for hit in &self.hits {
            let (on, skill) = together.entry((hit.t, hit.by)).or_default();
            on.insert(hit.on);
            *skill = skill.or(hit.skill);
        }
        let hits = self.hits.iter().filter_map(|hit| {
            let (on, skill) = together.get(&(hit.t, hit.by))?;
            let with = match skill {
                Some(skill) => With::Skill(*skill),
                None => self.what_it_was(hit, on.len()),
            };
            Some(Hit {
                t: hit.t,
                on: self.members.get(&hit.on)?.0,
                by: hit.by,
                with,
                points: hit.points,
            })
        });
        hits.collect()
    }

    /// `many` are hit at the same moment.
    fn what_it_was(&self, hit: &RawHit, many: usize) -> With {
        let Some(doing) = self.doing.get(&hit.by) else {
            return With::Unknown;
        };
        let last = |of: &[(u64, u32)], within: u64| {
            let mut before = of.iter().rev().skip_while(|(t, _)| *t > hit.t);
            before
                .next()
                .filter(|(t, _)| hit.t - t <= within)
                .map(|it| it.1)
        };
        if let Some(skill) = last(&doing.finished, AT_ONCE) {
            return With::Skill(skill);
        }
        let mut attacks = doing.attacks.iter().rev().skip_while(|(t, _)| *t > hit.t);
        let attack = attacks.next().filter(|(t, _)| hit.t - t <= ATTACK);
        if let Some((_, with)) = attack.filter(|_| hit.is_weapon && many == 1) {
            return *with;
        }
        match last(&doing.told, GOES_ON) {
            Some(skill) => With::Skill(skill),
            None => With::Unknown,
        }
    }

    fn fight(&self, from: u64, to: u64, hits: Vec<Hit>) -> Option<Fight> {
        let begin = from.saturating_sub(BEFORE);
        let died = self.members.iter().filter_map(|(agent, (number, _))| {
            let died = self.who.get(agent)?.died.iter();
            // Bleeding and the like go on after the last hit
            let died = died.filter(|t| (from..=to + CALM).contains(t));
            Some(died.map(|t| (*t, *agent, *number)))
        });
        let mut died: Vec<_> = died.flatten().collect();
        died.sort_unstable();
        if died.is_empty() {
            return None;
        }
        let place = |agent: &u32| {
            let spots = &self.who.get(agent)?.spots;
            let after = spots.partition_point(|(t, _)| *t <= begin);
            spots.get(after.saturating_sub(1)).map(|(_, place)| *place)
        };
        let party = self.members.iter().filter_map(|(agent, (number, hero))| {
            let place = place(agent)?;
            Some(Member {
                agent: *agent,
                number: *number,
                hero: hero.clone(),
                at: (place.x, place.y),
                plane: place.p,
            })
        });
        let mut party: Vec<_> = party.collect();
        party.sort_by_key(|it| it.number);
        let deaths = self.deaths(&died, &hits);
        let mut joined: BTreeMap<u32, u64> = BTreeMap::new();
        for (t, foe) in &self.blows {
            joined.entry(*foe).or_insert(*t);
        }
        let foes = joined.into_iter().filter_map(|(agent, joined)| {
            let (it, first) = (self.who.get(&agent)?, place(&agent)?);
            let spots = it.spots.iter().filter(|(t, _)| (begin..joined).contains(t));
            let mut last = (first.x, first.y);
            let (mut way, mut length, mut time) = (Vec::new(), 0.0, 0);
            for (t, spot) in spots.take_while(|(_, spot)| !spot.f && spot.hp == 100) {
                let at = (spot.x, spot.y);
                if distance(last, at) >= STEP {
                    length += distance(last, at);
                    time = t - begin;
                    way.push(at);
                    last = at;
                }
            }
            Some(FoeInFight {
                agent,
                model: it.model,
                level: it.level,
                profession: it.profession.clone(),
                name: self.names.get(&it.model).cloned(),
                at: (first.x, first.y),
                plane: first.p,
                way,
                speed: length * 1_000.0 / time.max(1) as f32,
                joined,
                died: it.died.iter().copied().find(|t| *t >= joined),
                group: 0,
            })
        });
        let mut foes: Vec<_> = foes.collect();
        number_groups(&mut foes);
        Some(Fight {
            map: self.map,
            hard_mode: self.hard_mode,
            from,
            to,
            party,
            foes,
            effects: self.at_first.clone(),
            hits,
            deaths,
        })
    }

    fn deaths(&self, died: &[(u64, u32, usize)], hits: &[Hit]) -> Vec<Deaths> {
        let mut all: Vec<Deaths> = Vec::new();
        for (t, agent, number) in died {
            let spots = self
                .who
                .get(agent)
                .map(|it| it.spots.as_slice())
                .unwrap_or_default();
            let after = spots.partition_point(|(at, _)| at <= t);
            let before = &spots[..after];
            let at = before
                .last()
                .map_or((0, 0), |(_, place)| (place.x, place.y));
            let well = before.iter().rev().find(|(_, place)| place.hp >= WELL);
            let since = well.map_or(0, |(t, _)| *t).max(t.saturating_sub(LONGEST));
            let dead = Dead {
                member: *number,
                t: *t,
                at,
                fell_in: t - since,
                causes: self.causes(
                    hits.iter()
                        .filter(|it| it.on == *number && (since..=*t).contains(&it.t)),
                ),
            };
            match all.last_mut() {
                Some(last) if last.dead.last().is_some_and(|it| t - it.t <= TOGETHER) => {
                    last.dead.push(dead);
                }
                _ => all.push(Deaths {
                    t: *t,
                    dead: vec![dead],
                    strike: None,
                }),
            }
        }
        for deaths in &mut all {
            deaths.strike = self.strike(deaths, hits);
        }
        all
    }

    /// The worst first.
    fn causes<'a>(&self, hits: impl Iterator<Item = &'a Hit>) -> Vec<Cause> {
        let mut all: BTreeMap<(u32, With), Vec<&Hit>> = BTreeMap::new();
        for hit in hits {
            if let Some(foe) = self.who.get(&hit.by) {
                all.entry((foe.model, hit.with)).or_default().push(hit);
            }
        }
        let all = all.into_iter().map(|((model, with), hits)| Cause {
            model,
            foes: hits.iter().map(|it| it.by).collect::<BTreeSet<_>>().len() as u32,
            with,
            hits: hits.len() as u32,
            points: hits.iter().map(|it| it.points).sum(),
        });
        let mut all: Vec<_> = all.collect();
        all.sort_by_key(|it| std::cmp::Reverse((it.points, it.hits)));
        all
    }

    fn strike(&self, deaths: &Deaths, hits: &[Hit]) -> Option<Strike> {
        if deaths.dead.len() < 2 {
            return None;
        }
        let since = deaths
            .dead
            .iter()
            .map(|it| it.t - it.fell_in)
            .min()
            .unwrap_or(0);
        let mut all: BTreeMap<(u64, u32), Vec<&Hit>> = BTreeMap::new();
        for hit in hits.iter().filter(|it| (since..=deaths.t).contains(&it.t)) {
            all.entry((hit.t, hit.by)).or_default().push(hit);
        }
        let has_all = |hits: &[&Hit]| {
            let mut dead = deaths.dead.iter();
            dead.all(|dead| hits.iter().any(|hit| hit.on == dead.member))
        };
        let sum = |hits: &[&Hit]| hits.iter().map(|it| it.points).sum::<u32>();
        let all = all.into_iter().filter(|(_, hits)| has_all(hits));
        let ((t, by), hits) = all.max_by_key(|(_, hits)| sum(hits))?;
        let place = |number: usize| {
            let (agent, _) = self.members.iter().find(|(_, it)| it.0 == number)?;
            let spots = &self.who.get(agent)?.spots;
            let after = spots.partition_point(|(at, _)| *at <= t);
            spots
                .get(after.checked_sub(1)?)
                .map(|(_, place)| (place.x, place.y))
        };
        Some(Strike {
            t,
            by,
            with: hits.first()?.with,
            on: hits
                .iter()
                .filter_map(|it| Some((it.on, place(it.on)?)))
                .collect(),
            points: sum(&hits),
        })
    }
}

fn distance((x, y): Point, (to_x, to_y): Point) -> f32 {
    ((to_x - x) as f32).hypot((to_y - y) as f32)
}

/// Whoever stands beside one of a group belongs to it too.
fn number_groups(foes: &mut [FoeInFight]) {
    let near = NEIGHBOURS.min(range::EARSHOT);
    let mut last = 0;
    for first in 0..foes.len() {
        if foes[first].group != 0 {
            continue;
        }
        last += 1;
        foes[first].group = last;
        let mut open = vec![first];
        while let Some(one) = open.pop() {
            for other in 0..foes.len() {
                if foes[other].group == 0 && distance(foes[one].at, foes[other].at) <= near {
                    foes[other].group = last;
                    open.push(other);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KNIGHT: u32 = 3_000;
    const MAGE: u32 = 3_001;
    const RAGE: u32 = 1_246;
    const CHOP: u32 = 992;

    /// The player is agent 1 and the hero 2. The foes 11 and 12 are knights, and 13 is a mage far behind them.
    fn recording(name: &str, lines: &[&str]) -> Report {
        let mut all: Vec<String> = [
            r#"{"t":0,"is":"map","id":239,"name":null,"explorable":true}"#,
            r#"{"t":0,"is":"seen","agent":1,"side":"me","model":0,"level":20,"profession":"ritualist","boss":false}"#,
            r#"{"t":0,"is":"seen","agent":2,"side":"hero","model":0,"level":20,"profession":"mesmer","boss":false}"#,
        ]
        .map(str::to_owned)
        .to_vec();
        let bar = r#""professions":[],"attributes":{},"skills":[],"skill_names":[]"#;
        all.push(format!(
            r#"{{"t":0,"is":"party","hard_mode":true,"members":[{{"member":0,"agent":1,"hero":null,{bar}}},{{"member":1,"agent":2,"hero":"Gwen",{bar}}}]}}"#
        ));
        for (agent, model) in [(11, KNIGHT), (12, KNIGHT), (13, MAGE)] {
            all.push(format!(
                r#"{{"t":0,"is":"seen","agent":{agent},"side":"foe","model":{model},"level":26,"profession":"warrior","boss":false}}"#
            ));
        }
        all.push(r#"{"t":100,"is":"places","all":[{"a":1,"x":0,"y":0,"hp":100},{"a":2,"x":100,"y":0,"hp":100},{"a":11,"x":2000,"y":0,"hp":100},{"a":12,"x":2300,"y":0,"hp":100},{"a":13,"x":4000,"y":0,"hp":100}]}"#.into());
        all.extend(lines.iter().map(|line| (*line).to_owned()));
        let folder = std::env::temp_dir().join(format!("deaths-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(format!("{name}.jsonl"));
        std::fs::write(&path, all.join("\n")).unwrap();
        let report = read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        report
    }

    #[test]
    fn a_skill_that_kills_two_at_once_is_the_one_that_the_game_names() {
        let report = recording(
            "strike",
            &[
                r#"{"t":10000,"is":"hit","agent":2,"by":11,"name":"damage","id":16,"part":-0.1,"points":-40,"ago":0}"#,
                r#"{"t":11000,"is":"told","agent":1,"name":"skill_of_hit","id":10,"value":1246,"ago":20}"#,
                r#"{"t":11000,"is":"hit","agent":1,"by":13,"name":"damage","id":16,"part":-0.4,"points":-150,"ago":20}"#,
                r#"{"t":11000,"is":"hit","agent":2,"by":13,"name":"damage","id":16,"part":-0.5,"points":-160,"ago":20}"#,
                r#"{"t":11200,"is":"died","agent":2}"#,
                r#"{"t":12900,"is":"died","agent":1}"#,
            ],
        );
        let [fight] = report.fights.as_slice() else {
            panic!("{report:?}");
        };
        assert_eq!((fight.map, fight.from, fight.to), (239, 10_000, 10_980));
        let [deaths] = fight.deaths.as_slice() else {
            panic!("{fight:?}");
        };
        let who: Vec<_> = deaths.dead.iter().map(|it| it.member).collect();
        assert_eq!(who, [1, 0]);
        let strike = deaths.strike.as_ref().unwrap();
        assert_eq!(
            (strike.by, strike.with, strike.points),
            (13, With::Skill(RAGE), 310)
        );
        assert_eq!(strike.on, [(0, (0, 0)), (1, (100, 0))]);
        // The knight has no skill that anybody knows of
        let causes: Vec<_> = deaths.dead[0]
            .causes
            .iter()
            .map(|it| (it.model, it.with, it.points))
            .collect();
        assert_eq!(
            causes,
            [(MAGE, With::Skill(RAGE), 160), (KNIGHT, With::Unknown, 40)]
        );
        assert_eq!(report.others, []);
    }

    #[test]
    fn attacks_are_told_from_skills_and_foes_of_a_kind_count_together() {
        let report = recording(
            "attacks",
            &[
                r#"{"t":9000,"is":"places","all":[{"a":2,"x":100,"y":0,"hp":90}]}"#,
                r#"{"t":9500,"is":"told","agent":11,"target":2,"name":"attack_started","id":4,"value":0,"ago":0}"#,
                r#"{"t":10000,"is":"hit","agent":2,"by":11,"name":"damage","id":16,"part":-0.1,"points":-40,"ago":0}"#,
                r#"{"t":10100,"is":"told","agent":12,"target":2,"name":"attack_started","id":4,"value":0,"ago":0}"#,
                r#"{"t":10500,"is":"hit","agent":2,"by":12,"name":"critical","id":17,"part":-0.2,"points":-80,"ago":0}"#,
                r#"{"t":10600,"is":"told","agent":11,"target":2,"name":"attack_skill_started","id":50,"value":992,"ago":0}"#,
                r#"{"t":11000,"is":"hit","agent":2,"by":11,"name":"damage","id":16,"part":-0.2,"points":-90,"ago":0}"#,
                // A heal is no reason to die
                r#"{"t":11100,"is":"hit","agent":2,"by":1,"name":"armor_ignoring","id":55,"part":0.3,"points":120,"ago":0}"#,
                r#"{"t":11500,"is":"died","agent":2}"#,
            ],
        );
        let dead = &report.fights[0].deaths[0].dead[0];
        assert_eq!(dead.fell_in, 2_500);
        let causes: Vec<_> = dead
            .causes
            .iter()
            .map(|it| (it.with, it.foes, it.hits, it.points))
            .collect();
        assert_eq!(
            causes,
            [(With::Attack, 2, 2, 120), (With::Skill(CHOP), 1, 1, 90)]
        );
        assert_eq!(report.fights[0].deaths[0].strike, None);
    }

    #[test]
    fn a_group_that_comes_later_is_known_with_its_way() {
        let report = recording(
            "groups",
            &[
                r#"{"t":3000,"is":"places","all":[{"a":13,"x":3600,"y":0,"hp":100}]}"#,
                r#"{"t":10000,"is":"hit","agent":2,"by":11,"name":"damage","id":16,"part":-0.1,"points":-40,"ago":0}"#,
                r#"{"t":11000,"is":"hit","agent":12,"by":1,"name":"damage","id":16,"part":-0.1,"ago":0}"#,
                r#"{"t":12000,"is":"places","all":[{"a":13,"x":3100,"y":0,"hp":100}]}"#,
                r#"{"t":13000,"is":"places","all":[{"a":13,"x":1000,"y":0,"hp":100,"f":true}]}"#,
                r#"{"t":14000,"is":"hit","agent":2,"by":13,"name":"damage","id":16,"part":-0.1,"points":-40,"ago":0}"#,
                r#"{"t":14500,"is":"died","agent":12}"#,
                r#"{"t":15000,"is":"died","agent":2}"#,
            ],
        );
        let fight = &report.fights[0];
        let foes: Vec<_> = fight
            .foes
            .iter()
            .map(|it| (it.agent, it.group, it.joined, it.at.0))
            .collect();
        assert_eq!(
            foes,
            [
                (11, 1, 10_000, 2_000),
                (12, 1, 11_000, 2_300),
                (13, 2, 14_000, 3_600)
            ]
        );
        // It ran to the fight after that, which is no way that it walks by itself
        assert_eq!(fight.foes[2].way, [(3_100, 0)]);
        assert_eq!(fight.fighting(12_000).count(), 2);
        assert_eq!(fight.fighting(14_800).count(), 2);
    }

    #[test]
    fn only_fights_with_deaths_are_there_and_deaths_without_a_fight_are_told() {
        let report = recording(
            "none",
            &[
                r#"{"t":10000,"is":"hit","agent":2,"by":11,"name":"damage","id":16,"part":-0.1,"points":-40,"ago":0}"#,
                r#"{"t":60000,"is":"died","agent":2}"#,
            ],
        );
        assert_eq!(
            (report.fights.len(), report.others, report.has_hits),
            (0, vec![(60_000, 1)], true)
        );
        let old = recording("old", &[r#"{"t":5000,"is":"died","agent":1}"#]);
        assert_eq!(
            (old.fights.len(), old.others, old.has_hits),
            (0, vec![(5_000, 0)], false)
        );
    }

    #[test]
    fn another_foe_with_the_number_of_a_dead_one_is_somebody_else() {
        let report = recording(
            "again",
            &[
                r#"{"t":10000,"is":"hit","agent":11,"by":1,"name":"damage","id":16,"part":-1,"ago":0}"#,
                r#"{"t":10100,"is":"died","agent":11}"#,
                r#"{"t":60000,"is":"seen","agent":11,"side":"foe","model":3001,"level":26,"profession":"mesmer","boss":false}"#,
                r#"{"t":60100,"is":"places","all":[{"a":11,"x":500,"y":0,"hp":100}]}"#,
                r#"{"t":70000,"is":"hit","agent":2,"by":11,"name":"damage","id":16,"part":-1,"points":-400,"ago":0}"#,
                r#"{"t":70100,"is":"died","agent":2}"#,
            ],
        );
        let [fight] = report.fights.as_slice() else {
            panic!("{report:?}");
        };
        let foe = fight.foe(11).unwrap();
        assert_eq!((foe.model, foe.at, foe.died), (MAGE, (500, 0), None));
    }
}
