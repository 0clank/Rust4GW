//! Which foes stand together. A group is the same in each visit, but its foes walk about, and which of them are of which kind
//! can be another each time. So a group is found again as a whole, and the database has each of its foes once.

use std::collections::BTreeMap;

use super::{Counts, MapSeen, PATROL, Point, Spawn, add_counts, distance};
use crate::visits::FoeLog;

/// Neighbours in a group stand this close together. In ten visits of the mantids of Wajjun Bazaar it was up to 560.
const NEIGHBOURS: f32 = 600.0;
/// The middle of a group, or its patrol, is this close to the middle of another visit. Seen with the same mantids: 200 to 550.
const SAME_GROUP: f32 = 800.0;
/// So many times the most foes that a group ever had are rather another group near it. In a recording of The Eternal Grove 52 foes stood near
/// the way of 5 others, and 510 from where 51 had been before.
const TOO_MANY: usize = 2;
/// The ways of a patrol in two visits come this close to each other. A guess.
const SAME_WAY: f32 = 300.0;
/// A group this close to the way of the player was in sight.
const IN_SIGHT: f32 = 4_000.0;

/// A group that is not at its place, or not whole, has walked on to foes of its kinds that are this close to it. In three visits of
/// Jaya Bluffs groups of Sensali were met up to 3,800 from where they had been before.
const WALKED_ON: f32 = 5_000.0;

/// On its place for so many seconds a foe stays there, and does not only rest on its patrol: groups that wander wait for 20 s at most.
const KEEPS_ITS_PLACE: u32 = 30;
/// One that goes so far away from it meanwhile only came by. An Afflicted Ritualist that strolled away from its group got 1,129 away. A
/// patrol in Raisu Palace that goes in a circle around the first boss and his three guards, who stand there all the time, got 1,640 away.
const CAME_BY: f32 = 1_500.0;

/// Whether one of them keeps its place while the other is on a patrol, so that they are not of one group though they met.
fn only_met(one: &FoeLog, other: &FoeLog) -> bool {
    let keeps_its_place = |foe: &FoeLog| foe.way.is_empty() && foe.watched >= KEEPS_ITS_PLACE;
    let came_by = |foe: &FoeLog| {
        let first = (foe.first.x, foe.first.y);
        foe.way.iter().any(|&it| distance(first, it) >= CAME_BY)
    };
    keeps_its_place(one) && came_by(other) || keeps_its_place(other) && came_by(one)
}

/// Whether at least half of the others were nearer to the end of its way than to its beginning when it got there. Otherwise it only
/// strolled, as in 56 of 404 groups that had a way of more than 1,000. Those that were out of sight then say nothing.
fn others_went_along(one: usize, foes: &[FoeLog]) -> bool {
    let log = &foes[one];
    let away = |point: Point| distance((log.first.x, log.first.y), point);
    let way = log.way.iter().copied().zip(log.times.iter().copied());
    let Some((end, then)) = way.max_by(|a, b| away(a.0).total_cmp(&away(b.0))) else {
        return true;
    };
    let was_in_sight = |foe: &FoeLog| (foe.since..=foe.since + foe.watched).contains(&then);
    let others = foes.iter().enumerate().filter(|(index, _)| *index != one);
    let others: Vec<_> = others.filter(|(_, foe)| was_in_sight(foe)).collect();
    let went = |foe: &FoeLog| {
        let before = foe.way.iter().zip(&foe.times);
        let last = before.take_while(|(_, time)| **time <= then).last();
        let place = last.map_or((foe.first.x, foe.first.y), |(point, _)| *point);
        distance(place, end) <= away(end) / 2.0
    };
    others.iter().filter(|(_, foe)| went(foe)).count() * 2 >= others.len()
}

/// Foes that stand together.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    /// Begins with 1 on each map. Never changes, unless all is read again.
    pub number: u32,
    pub hard: bool,
    /// The middle, on average.
    pub x: f32,
    pub y: f32,
    /// How far the middle of a visit is from there, on average.
    pub varies: f32,
    /// In so many visits it was there.
    pub seen: u32,
    /// Of so many visits in this mode that came close enough.
    pub of: u32,
    /// How many foes were seen of it, and in how many visits so many. Less can mean that not all came into sight in peace.
    pub sizes: BTreeMap<u32, u32>,
    /// By model and level.
    pub kinds: BTreeMap<(u32, u8), GroupKind>,
    /// Where one of its foes went until a fight began, together with at least half of the others in sight, so the patrol or a part of
    /// it. The longest of all visits. Empty if they stayed.
    pub way: Vec<Point>,
    /// How fast they went there, in tens, and in how many looks of all visits together.
    pub speeds: Counts,
    /// For so many seconds one of them was seen in peace, the most of all visits. Without a speed it stood all the time.
    pub watched: u32,
    /// Each foe once, as they stood in one of the visits with the usual number of them.
    pub foes: Vec<Spawn>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupKind {
    pub name: Option<String>,
    /// Of all visits together.
    pub count: u32,
}

impl Group {
    fn new(number: u32, hard: bool, foes: Vec<FoeLog>) -> Self {
        let mut group = Self {
            number,
            hard,
            x: 0.0,
            y: 0.0,
            varies: 0.0,
            seen: 0,
            of: 0,
            sizes: BTreeMap::new(),
            kinds: BTreeMap::new(),
            way: Vec::new(),
            speeds: Counts::new(),
            watched: 0,
            foes: Vec::new(),
        };
        (group.x, group.y) = middle(&foes);
        group.add(foes);
        group
    }

    /// How many it mostly has. The higher one if it is not clear.
    pub fn usual_size(&self) -> u32 {
        let sizes = self.sizes.iter();
        let usual = sizes.max_by_key(|&(size, visits)| (*visits, *size));
        usual.map_or(0, |(size, _)| *size)
    }

    fn most(&self) -> usize {
        self.sizes.keys().max().map_or(0, |most| *most as usize)
    }

    fn add(&mut self, foes: Vec<FoeLog>) {
        self.seen += 1;
        self.of += 1;
        let count = self.seen as f32;
        let (x, y) = middle(&foes);
        let away = (x - self.x).hypot(y - self.y);
        self.varies += (away - self.varies) / count;
        self.x += (x - self.x) / count;
        self.y += (y - self.y) / count;
        let size = foes.len() as u32;
        *self.sizes.entry(size).or_default() += 1;
        for (index, log) in foes.iter().enumerate() {
            let FoeLog { first, way, .. } = log;
            add_counts(&mut self.speeds, &log.speeds);
            self.watched = self.watched.max(log.watched);
            let kind = self.kinds.entry((first.model, first.level)).or_default();
            kind.count += 1;
            kind.name = kind.name.take().or_else(|| first.name.clone());
            let place = (first.x, first.y);
            let is_patrol = way.iter().any(|&point| distance(place, point) >= PATROL);
            if is_patrol && way.len() + 1 > self.way.len() && others_went_along(index, &foes) {
                self.way = [&[place], &way[..]].concat();
            }
        }
        // If another number is the usual one now, then because of this visit
        let usual = self.usual_size();
        if self.foes.len() != usual as usize && size == usual {
            self.foes = foes.into_iter().map(|foe| foe.first).collect();
            let place = |foe: &Spawn| (foe.x, foe.y, foe.model);
            self.foes.sort_by_key(place);
        }
    }

    /// Both are one, which was not clear in the visits before.
    fn take(&mut self, other: Self) {
        let size = self.usual_size() + other.usual_size();
        self.seen = self.seen.max(other.seen);
        self.of = self.of.max(other.of);
        self.sizes = BTreeMap::from([(size, self.seen)]);
        for (kind, new) in other.kinds {
            let old = self.kinds.entry(kind).or_default();
            old.count += new.count;
            old.name = old.name.take().or(new.name);
        }
        self.x = f32::midpoint(self.x, other.x);
        self.y = f32::midpoint(self.y, other.y);
        if other.way.len() > self.way.len() {
            self.way = other.way;
        }
        add_counts(&mut self.speeds, &other.speeds);
        self.watched = self.watched.max(other.watched);
        self.foes.extend(other.foes);
    }

    /// How far these foes are from it. `None` if they cannot be the same.
    fn away(&self, hard: bool, foes: &[FoeLog]) -> Option<f32> {
        let is_known = |foe: &FoeLog| {
            let kind = (foe.first.model, foe.first.level);
            self.kinds.contains_key(&kind)
        };
        if self.hard != hard || !foes.iter().any(is_known) {
            return None;
        }
        // A patrol can be met anywhere on its way, also where nobody was in the other visits
        if self.has_same_kinds(foes) && self.crosses(foes) {
            return Some(SAME_WAY);
        }
        let (x, y) = middle(foes);
        let way = self.way.iter().map(|&(x, y)| (x as f32, y as f32));
        let places = way.chain([(self.x, self.y)]);
        let away = places.map(|(at_x, at_y)| (at_x - x).hypot(at_y - y));
        away.min_by(f32::total_cmp)
            .filter(|away| *away <= SAME_GROUP)
    }

    /// How far these are from its place, if they can be some of its foes that have walked on.
    fn walked(&self, foes: &[FoeLog]) -> Option<f32> {
        let is_known = |foe: &FoeLog| {
            let kind = (foe.first.model, foe.first.level);
            self.kinds.contains_key(&kind)
        };
        let (x, y) = middle(foes);
        let away = (self.x - x).hypot(self.y - y);
        (foes.iter().all(is_known) && away <= WALKED_ON).then_some(away)
    }

    fn has_same_kinds(&self, foes: &[FoeLog]) -> bool {
        let sorted = |mut kinds: Vec<(u32, u8)>| {
            kinds.sort_unstable();
            kinds
        };
        let old = self.foes.iter().map(|foe| (foe.model, foe.level));
        let new = foes.iter().map(|foe| (foe.first.model, foe.first.level));
        sorted(old.collect()) == sorted(new.collect())
    }

    fn crosses(&self, foes: &[FoeLog]) -> bool {
        let mut points = foes.iter().flat_map(|foe| &foe.way);
        points.any(|&point| self.way.iter().any(|&it| distance(it, point) <= SAME_WAY))
    }

    /// Whether these can be some of its foes that stand further away than the others.
    fn has_part(&self, foes: &[FoeLog]) -> bool {
        let is_near = |foe: &FoeLog| {
            let place = (foe.first.x, foe.first.y);
            let mut old = self.foes.iter();
            old.any(|old| distance((old.x, old.y), place) <= NEIGHBOURS)
        };
        foes.iter().any(is_near)
    }

    fn was_in_sight(&self, way: &[Point]) -> bool {
        let is_near = |&(x, y): &Point| (x as f32 - self.x).hypot(y as f32 - self.y) <= IN_SIGHT;
        way.iter().any(is_near)
    }
}

impl MapSeen {
    /// `way` is where the player went, and `before` the same for the other visits in this mode, as far as it is still known.
    /// Returns how many groups are new.
    pub(super) fn add_foes(
        &mut self,
        hard: bool,
        way: &[Point],
        before: &[Vec<Point>],
        foes: Vec<FoeLog>,
    ) -> usize {
        let met: Vec<_> = split(foes).into_iter().map(Some).collect();
        let mut met: Vec<Option<Vec<FoeLog>>> = met;
        let mut pairs = Vec::new();
        for (new, foes) in met.iter().enumerate() {
            for (old, group) in self.groups.iter().enumerate() {
                let away = foes.as_ref().and_then(|foes| group.away(hard, foes));
                pairs.extend(away.map(|away| (away, new, old)));
            }
        }
        let too_many = |&(_, new, old): &(f32, usize, usize)| {
            let count = met[new].as_ref().map_or(0, Vec::len);
            count > TOO_MANY * self.groups[old].most()
        };
        // The nearest first, and each group only once. Those that had far fewer foes come last
        pairs.sort_by(|one, other| {
            let is_later = too_many(one).cmp(&too_many(other));
            is_later.then(one.0.total_cmp(&other.0))
        });
        let mut found: BTreeMap<usize, Vec<FoeLog>> = BTreeMap::new();
        for &(_, new, old) in &pairs {
            if !found.contains_key(&old)
                && let Some(foes) = met[new].take()
            {
                found.insert(old, foes);
            }
        }
        // A part of a group can stand further away from the others than usual
        for part in &mut met {
            for (&old, foes) in &mut found {
                let group = &self.groups[old];
                let fits = |part: &mut Vec<FoeLog>| {
                    foes.len() + part.len() <= group.most() && group.has_part(part)
                };
                foes.extend(part.take_if(fits).unwrap_or_default());
            }
        }
        // Or two that were taken for two groups are one
        let mut gone = Vec::new();
        for (&old, foes) in &found {
            for other in 0..self.groups.len() {
                let size = self.groups[old].usual_size() + self.groups[other].usual_size();
                if !found.contains_key(&other)
                    && !gone.contains(&other)
                    && foes.len() >= size as usize
                    && self.groups[other].hard == hard
                    && self.groups[other].has_part(foes)
                {
                    gone.push(other);
                    let part = self.groups[other].clone();
                    self.groups[old].take(part);
                }
            }
        }
        // Or foes of a known group that have walked away from its place. They are not new, and tell nothing about the place
        let mut missing: BTreeMap<usize, usize> = BTreeMap::new();
        for (index, group) in self.groups.iter().enumerate() {
            let there = found.get(&index).map_or(0, Vec::len);
            if group.hard == hard && !gone.contains(&index) && group.was_in_sight(way) {
                missing.insert(index, group.most().saturating_sub(there));
            }
        }
        let mut walked = Vec::new();
        for foes in &mut met {
            let Some(part) = foes else {
                continue;
            };
            let fitting = missing.iter().filter(|(_, count)| **count >= part.len());
            let fitting = fitting.filter_map(|(&old, _)| {
                let away = self.groups[old].walked(part)?;
                Some((old, away))
            });
            if let Some((old, _)) = fitting.min_by(|one, other| one.1.total_cmp(&other.1)) {
                missing.entry(old).and_modify(|count| *count -= part.len());
                walked.push(old);
                *foes = None;
            }
        }
        for (index, group) in self.groups.iter_mut().enumerate() {
            match found.remove(&index) {
                Some(foes) => group.add(foes),
                None if walked.contains(&index) => {}
                None if group.hard == hard && group.was_in_sight(way) => group.of += 1,
                None => {}
            }
        }
        let mut index = 0;
        self.groups.retain(|_| {
            index += 1;
            !gone.contains(&(index - 1))
        });
        let mut count = 0;
        for foes in met.into_iter().flatten() {
            let last = self.groups.iter().map(|group| group.number).max();
            let mut group = Group::new(last.unwrap_or_default() + 1, hard, foes);
            let missed = before.iter().filter(|way| group.was_in_sight(way)).count();
            group.of += missed as u32;
            self.groups.push(group);
            count += 1;
        }
        count
    }
}

fn middle(foes: &[FoeLog]) -> (f32, f32) {
    let count = foes.len().max(1) as f32;
    let sum = |read: fn(&Spawn) -> i32| foes.iter().map(|foe| read(&foe.first) as f32).sum::<f32>();
    (sum(|it| it.x) / count, sum(|it| it.y) / count)
}

/// Those that stand together in one visit. Those nearest to each other come together first, so that somebody between a patrol and those
/// that it only met is with whom it stands closest to.
fn split(mut foes: Vec<FoeLog>) -> Vec<Vec<FoeLog>> {
    foes.sort_by_key(|foe| (foe.first.x, foe.first.y, foe.first.model));
    let away = |one: usize, other: usize| {
        let place = |at: usize| (foes[at].first.x, foes[at].first.y);
        distance(place(one), place(other))
    };
    let all = 0..foes.len();
    let pairs = all
        .clone()
        .flat_map(|one| (0..one).map(move |other| (other, one)));
    let mut pairs: Vec<_> = pairs
        .map(|(one, other)| (away(one, other), one, other))
        .filter(|(away, ..)| *away <= NEIGHBOURS)
        .collect();
    pairs.sort_by(|one, other| one.0.total_cmp(&other.0));
    // The groups by their first foe, and in which one each foe is
    let mut groups: Vec<Vec<usize>> = all.clone().map(|it| vec![it]).collect();
    let mut is_in: Vec<usize> = all.collect();
    for (_, one, other) in pairs {
        let (one, other) = (is_in[one], is_in[other]);
        let (one, other) = (one.min(other), one.max(other));
        let mut others = groups[other].iter();
        let have_only_met =
            others.any(|&it| groups[one].iter().any(|&at| only_met(&foes[at], &foes[it])));
        if one == other || have_only_met {
            continue;
        }
        let others = std::mem::take(&mut groups[other]);
        for &it in &others {
            is_in[it] = one;
        }
        groups[one].extend(others);
    }
    let mut split: BTreeMap<usize, Vec<FoeLog>> = BTreeMap::new();
    for (group, foe) in is_in.into_iter().zip(foes) {
        split.entry(group).or_default().push(foe);
    }
    split.into_values().collect()
}
