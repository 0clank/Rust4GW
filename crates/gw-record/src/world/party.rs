//! The tables about the own side of a fight: how the party walked, stood and used its skills.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::Connection;

use super::basics::{self, Basics};
use super::db::{self, Sql, all, one, put};
use super::{Point, SPIRIT_ATTACK, distance};
use crate::entry::{Place, Playing, Side, What, Worn};

/// The names of hits that take health.
const HARMS: [&str; 3] = ["damage", "critical", "armor_ignoring"];
/// Milliseconds without a hit after which a fight is over.
pub(super) const CALM: u64 = 8_000;
/// Milliseconds after a hit in which the places of the heroes are those of a fight.
const JUST_NOW: u64 = 2_000;
/// Milliseconds between the beginning of a skill and its recharge. After more, it was used another time.
const LONGEST_USE: u64 = 10_000;
/// Milliseconds. The game gives 10,000 s to effects that end with something else, such as with the spirit of Displacement.
const NO_END: u64 = 10_000_000;
/// So many times less than the most usual maximum energy, and it still counts as often.
const OFTEN: u32 = 3;

/// Whether a hit takes health. Others tell of heals, energy or casting times, and are no fight.
pub(super) fn is_harm(name: Option<&str>, part: f32) -> bool {
    part < 0.0 && name.is_some_and(|it| HARMS.contains(&it))
}

/// What a member of the party plays: whether it is a hero, its professions, and its skills.
type Bar = (bool, Option<String>, Option<String>, Vec<u32>);

/// Morale changes only what comes from the level: https://wiki.guildwars.com/wiki/Morale_Boost. In recordings 480 health grew by 10, 19,
/// 29, 38 and 48 with 2 to 10%, and 20 energy by 0, 1, 1, 2 and 2.
fn without_morale(most: u32, base: u32, percent: i32) -> u32 {
    let more = (base as f32 * percent as f32 / 100.0).round() as i32;
    (most as i32 - more).max(1) as u32
}

/// The party in one stay on a map.
#[derive(Default)]
pub(super) struct Party {
    is_hard: bool,
    /// By the place in the party.
    members: BTreeMap<usize, Member>,
    /// Those of the party by agent.
    agents: BTreeMap<u32, usize>,
    /// In percent, by the place in the party. Below 0 is a death penalty.
    morale: BTreeMap<usize, i32>,
    foes: BTreeSet<u32>,
    /// Spirits of the party that are alive.
    spirits: BTreeMap<u32, (u32, u8)>,
    last_hit: Option<u64>,
    builds: BTreeMap<Bar, Build>,
    speeds: BTreeMap<(bool, BTreeSet<u32>, u32), u32>,
    effects: BTreeMap<(u32, u64), u32>,
    seen_spirits: BTreeMap<(u32, u8), Spirit>,
    names: BTreeMap<u32, String>,
}

struct Member {
    bar: Bar,
    energy: Option<u8>,
    effects: BTreeSet<u32>,
    at: Option<Point>,
    /// When it began to use each skill last.
    began: BTreeMap<u32, u64>,
    /// Since the last hit. They belong to the fight only if it goes on.
    skills: Vec<u32>,
    attacks: u32,
    worn: Vec<Worn>,
    /// Effects that it had without an end.
    endless: BTreeSet<u32>,
}

#[derive(Default)]
struct Build {
    fight: u64,
    attacks: u32,
    /// In fights and outside.
    skills: BTreeMap<u32, (u32, u32)>,
    /// The lowest and the highest of each attribute.
    ranks: BTreeMap<String, (u32, u32)>,
    /// How often each was seen, by the most and the morale at that time.
    max_health: BTreeMap<(u32, i32), u32>,
    /// By the rank of Energy Storage in between.
    max_energy: BTreeMap<(u32, u32, i32), u32>,
    energy: BTreeMap<u32, u32>,
    from_player: BTreeMap<u32, u32>,
}

#[derive(Default)]
struct Spirit {
    max_health: u32,
    attack: Option<u32>,
    attacks: u32,
    /// Since the last hit.
    waiting: u32,
    fight: u64,
}

impl Party {
    pub fn hears(&mut self, t: u64, what: &What) {
        match what {
            What::Party { hard_mode, members } => {
                self.is_hard = *hard_mode;
                self.has(members);
            }
            What::Seen {
                agent,
                side,
                model,
                level,
                ..
            } => {
                // Its number can have belonged to somebody else
                self.foes.remove(agent);
                self.spirits.remove(agent);
                match side {
                    Side::Foe => {
                        self.foes.insert(*agent);
                    }
                    Side::Spirit => {
                        self.spirits.insert(*agent, (*model, *level));
                        self.seen_spirits.entry((*model, *level)).or_default();
                    }
                    _ => {}
                }
            }
            What::Gone { agents } => {
                for agent in agents {
                    self.foes.remove(agent);
                    self.spirits.remove(agent);
                }
            }
            What::Died { agent } => {
                self.spirits.remove(agent);
            }
            What::Stats { agent, stats } => {
                if let Some(spirit) = self.spirit(*agent) {
                    spirit.max_health = spirit.max_health.max(stats.max_health);
                }
                let morale = self.agents.get(agent).and_then(|it| self.morale.get(it));
                let morale = morale.copied().unwrap_or(0);
                let bar = self.member(*agent).map(|it| it.bar.clone());
                if let Some(bar) = bar.filter(|_| stats.max_health > 0) {
                    let build = self.builds.entry(bar).or_default();
                    let storage = build.ranks.get("Energy Storage");
                    let storage = storage.map_or(0, |(_, rank)| *rank);
                    let health = (stats.max_health, morale);
                    *build.max_health.entry(health).or_default() += 1;
                    if stats.max_energy > 0 {
                        let energy = (stats.max_energy, storage, morale);
                        *build.max_energy.entry(energy).or_default() += 1;
                    }
                }
            }
            What::Morale { member, percent } => {
                self.morale.insert(*member, *percent);
            }
            What::Hit {
                agent,
                by,
                name,
                part,
                ..
            } if is_harm(name.as_deref(), *part)
                && self.foes.contains(agent) != self.foes.contains(by) =>
            {
                self.hears_hit(t);
            }
            What::Told { agent, name, .. } if name.as_deref() == Some("attack_started") => {
                if let Some(member) = self.member(*agent) {
                    member.attacks += 1;
                }
            }
            What::Casts { agent, skill, name } => {
                if let Some(name) = name {
                    self.names.insert(*skill, name.clone());
                }
                let is_attack = name.as_ref().is_some_and(|it| it.contains(SPIRIT_ATTACK));
                if let Some(spirit) = self.spirit(*agent).filter(|_| is_attack) {
                    spirit.attack = Some(*skill);
                    spirit.waiting += 1;
                }
                if let Some(place) = self.agents.get(agent) {
                    self.uses(*place, t, *skill);
                }
            }
            // Those without a casting time are only seen here
            What::Recharges {
                member,
                skill,
                name,
                ..
            } => {
                if let Some(name) = name {
                    self.names.insert(*skill, name.clone());
                }
                let began = self.members.get(member).and_then(|it| it.began.get(skill));
                if began.is_none_or(|began| t.saturating_sub(*began) > LONGEST_USE) {
                    self.uses(*member, t, *skill);
                }
            }
            What::Effect {
                member,
                skill,
                name,
                on,
                lasts,
            } => {
                if let Some(name) = name {
                    self.names.insert(*skill, name.clone());
                }
                if let Some(member) = self.members.get_mut(member) {
                    match on {
                        true => member.effects.insert(*skill),
                        false => member.effects.remove(skill),
                    };
                    if *on && *lasts == Some(0) {
                        member.endless.insert(*skill);
                    }
                }
                if let Some(lasts) = lasts.filter(|it| *on && (1..NO_END).contains(it)) {
                    let seconds = (lasts + 500) / 1_000;
                    *self.effects.entry((*skill, seconds)).or_default() += 1;
                }
            }
            What::Worn { items } => self.wears(0, items),
            What::HeroWorn { member, items, .. } => self.wears(*member, items),
            What::Places { all } => self.hears_places(t, all),
            _ => {}
        }
    }

    fn has(&mut self, playing: &[Playing]) {
        self.agents.clear();
        for one in playing {
            if let Some(agent) = one.agent {
                self.agents.insert(agent, one.member);
            }
            let mut professions = one.professions.iter().cloned();
            let bar = (
                one.hero.is_some(),
                professions.next(),
                professions.next(),
                one.skills.clone(),
            );
            let build = self.builds.entry(bar.clone()).or_default();
            for (attribute, rank) in &one.with_runes {
                let (lowest, highest) = build
                    .ranks
                    .entry(attribute.clone())
                    .or_insert((*rank, *rank));
                *lowest = (*lowest).min(*rank);
                *highest = (*highest).max(*rank);
            }
            match self.members.get_mut(&one.member) {
                Some(member) => member.bar = bar,
                None => {
                    self.members.insert(one.member, Member::new(bar));
                }
            }
        }
        // Nobody can be sent away in the field, but while the party leaves a map, the game already forgets some of them.
        // https://wiki.guildwars.com/wiki/Party
        if self.last_hit.is_none() {
            self.members
                .retain(|place, _| playing.iter().any(|one| one.member == *place));
        }
    }

    fn member(&mut self, agent: u32) -> Option<&mut Member> {
        self.members.get_mut(self.agents.get(&agent)?)
    }

    fn spirit(&mut self, agent: u32) -> Option<&mut Spirit> {
        self.seen_spirits.get_mut(self.spirits.get(&agent)?)
    }

    fn uses(&mut self, place: usize, t: u64, skill: u32) {
        let Some(member) = self.members.get_mut(&place) else {
            return;
        };
        member.began.insert(skill, t);
        member.skills.push(skill);
        if let Some(energy) = member.energy {
            let build = self.builds.entry(member.bar.clone()).or_default();
            *build.energy.entry(u32::from(energy) / 10 * 10).or_default() += 1;
        }
    }

    fn hears_hit(&mut self, t: u64) {
        let last = self.last_hit.replace(t);
        let time = last.map(|last| t.saturating_sub(last));
        // What was done before the first hit led to the fight, but nobody knows when it began
        self.count_uses(time.filter(|time| *time <= CALM));
    }

    /// Gives the skills and attacks since the last hit to the fight, which has gone on for so long, or to the time outside.
    fn count_uses(&mut self, fight: Option<u64>) {
        for member in self.members.values_mut() {
            let build = self.builds.entry(member.bar.clone()).or_default();
            build.fight += fight.unwrap_or_default();
            for skill in member.skills.drain(..) {
                let (inside, outside) = build.skills.entry(skill).or_default();
                match fight {
                    Some(_) => *inside += 1,
                    None => *outside += 1,
                }
            }
            let attacks = std::mem::take(&mut member.attacks);
            build.attacks += if fight.is_some() { attacks } else { 0 };
        }
        for spirit in self.seen_spirits.values_mut() {
            let attacks = std::mem::take(&mut spirit.waiting);
            spirit.attacks += if fight.is_some() { attacks } else { 0 };
        }
        for kind in self.spirits.values() {
            if let Some(spirit) = self.seen_spirits.get_mut(kind) {
                spirit.fight += fight.unwrap_or_default();
            }
        }
    }

    fn wears(&mut self, place: usize, items: &[Worn]) {
        // Which of the weapon sets of the player is in use is not recorded. Armor is in none
        let is_on = |item: &&Worn| item.sets == 0 || item.sets & 1 == 1;
        if let Some(member) = self.members.get_mut(&place) {
            member.worn = items.iter().filter(is_on).cloned().collect();
        }
    }

    fn hears_places(&mut self, t: u64, places: &[Place]) {
        for place in places {
            let Some(member) = self.member(place.a) else {
                continue;
            };
            member.energy = place.en.or(member.energy);
            member.at = Some((place.x, place.y));
            if place.v > 0 {
                let key = (member.bar.0, member.effects.clone(), place.v);
                *self.speeds.entry(key).or_default() += 1;
            }
        }
        if self
            .last_hit
            .is_none_or(|last| t.saturating_sub(last) > JUST_NOW)
        {
            return;
        }
        let Some(me) = self.members.get(&0).and_then(|me| me.at) else {
            return;
        };
        for member in self.members.values().filter(|it| it.bar.0) {
            if let Some(at) = member.at {
                let build = self.builds.entry(member.bar.clone()).or_default();
                let away = distance(at, me) as u32 / 50 * 50;
                *build.from_player.entry(away).or_default() += 1;
            }
        }
    }

    /// Whether a line of this kind says anything that is needed for [`Party::team`].
    pub fn team_hears(kind: &str) -> bool {
        let others = [
            "ground",
            "told",
            "moves",
            "projectile",
            "effect_at",
            "places",
        ];
        !others.contains(&kind)
    }

    /// What everybody played last, the player first and the heroes in their order, and how many seconds they fought.
    pub fn team(mut self, basics: &Basics) -> (f64, Vec<SeenBuild>) {
        self.count_uses(None);
        let mut longest: f64 = 0.0;
        let team = self.members.values().map(|member| {
            let (is_hero, profession, secondary, skills) = member.bar.clone();
            let empty = Build::default();
            let build = self.builds.get(&member.bar).unwrap_or(&empty);
            longest = longest.max(seconds(build.fight));
            let ranks = build.ranks.iter();
            let health = build.health_at_rest(basics).into_iter();
            let most = health.max_by_key(|(_, count)| *count);
            let mut energy: Vec<_> = build.energy_at_rest(basics).into_iter().collect();
            energy.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
            let mut other = energy.iter().skip(1);
            let other = other.find(|(_, count)| count * OFTEN >= energy[0].1);
            SeenBuild {
                is_hero,
                profession,
                secondary,
                skills,
                fight_seconds: seconds(build.fight),
                ranks: ranks
                    .map(|(name, (_, highest))| (name.clone(), *highest))
                    .collect(),
                max_health: most.map(|(health, _)| health),
                max_energy: energy.first().map(|(energy, _)| *energy),
                other_energy: other.map(|(energy, _)| *energy),
                used: build.skills.iter().map(|(id, it)| (*id, it.0)).collect(),
                worn: member.worn.clone(),
                bow: None,
                endless: member.endless.clone(),
                pet: None,
                level: None,
                armor: None,
            }
        });
        let team = team.collect();
        (longest, team)
    }

    /// Whether something is new. A stay that is in already is not added again.
    pub fn add(mut self, db: &Connection, map: u32, name: Option<&str>, visit: &str) -> Sql<bool> {
        self.count_uses(None);
        let sql = "SELECT 1 FROM party_visit WHERE recording = ?";
        if self.members.is_empty() || one::<i64>(db, sql, [visit])?.is_some() {
            return Ok(false);
        }
        db::map(db, map, name)?;
        put(db, "INSERT INTO party_visit VALUES (?, ?)", (visit, map))?;
        for (skill, name) in &self.names {
            let sql = "INSERT INTO game_skill VALUES (?, ?) ON CONFLICT (id) DO NOTHING";
            put(db, sql, (skill, name))?;
        }
        let basics = basics::read(db)?;
        for (bar, build) in self.builds {
            // Without a fight it says nothing, as in towns
            if build.fight > 0 {
                add_build(db, &basics, bar, build)?;
            }
        }
        self.effects
            .retain(|(skill, _), _| self.names.contains_key(skill));
        for ((skill, seconds), begun) in self.effects {
            let sql = "INSERT INTO seen_party_effect VALUES (?, ?, ?, ?, ?) \
                       ON CONFLICT DO UPDATE SET begun = begun + excluded.begun";
            put(db, sql, (map, self.is_hard, skill, seconds, begun))?;
        }
        let walks = changes_speed(db)?;
        for ((is_hero, effects, speed), count) in self.speeds {
            let names = effects.iter().filter(|it| walks.contains(it));
            let names = names.filter_map(|it| self.names.get(it).map(String::as_str));
            let names: BTreeSet<_> = names.collect();
            let names = names.into_iter().collect::<Vec<_>>().join(", ");
            let sql = "INSERT INTO seen_party_speed VALUES (?, ?, ?, ?) \
                       ON CONFLICT DO UPDATE SET count = count + excluded.count";
            put(db, sql, (is_hero, names, speed, count))?;
        }
        for ((model, level), spirit) in self.seen_spirits {
            if spirit.fight == 0 {
                continue;
            }
            let sql = "INSERT INTO seen_spirit VALUES (?, ?, nullif(?, 0), ?, ?, ?) ON CONFLICT DO UPDATE SET \
                       max_health = nullif(max(coalesce(max_health, 0), coalesce(excluded.max_health, 0)), 0), \
                       attack = coalesce(attack, excluded.attack), attacks = attacks + excluded.attacks, \
                       fight_seconds = fight_seconds + excluded.fight_seconds";
            let attack = spirit.attack.filter(|it| self.names.contains_key(it));
            let values = (
                model,
                level,
                spirit.max_health,
                attack,
                spirit.attacks,
                seconds(spirit.fight),
            );
            put(db, sql, values)?;
        }
        Ok(true)
    }
}

impl Member {
    fn new(bar: Bar) -> Self {
        Self {
            bar,
            energy: None,
            effects: BTreeSet::new(),
            at: None,
            began: BTreeMap::new(),
            skills: Vec::new(),
            attacks: 0,
            worn: Vec::new(),
            endless: BTreeSet::new(),
        }
    }
}

impl Build {
    /// Without morale, which whoever plays the build gets again.
    fn health_at_rest(&self, basics: &Basics) -> BTreeMap<u32, u32> {
        let mut counts = BTreeMap::new();
        for ((most, morale), count) in &self.max_health {
            let health = without_morale(*most, basics.health, *morale);
            *counts.entry(health).or_default() += count;
        }
        counts
    }

    fn energy_at_rest(&self, basics: &Basics) -> BTreeMap<u32, u32> {
        let mut counts = BTreeMap::new();
        for ((most, storage, morale), count) in &self.max_energy {
            let base = basics.energy + storage * basics.energy_of_energy_storage;
            *counts
                .entry(without_morale(*most, base, *morale))
                .or_default() += count;
        }
        counts
    }
}

fn add_build(db: &Connection, basics: &Basics, bar: Bar, build: Build) -> Sql<()> {
    let max_health = build.health_at_rest(basics);
    let (is_hero, profession, secondary, skills) = bar;
    let skills: Vec<_> = skills.iter().map(u32::to_string).collect();
    let skills = skills.join(" ");
    let key = (is_hero, profession, secondary, skills);
    let sql = "SELECT id FROM seen_build WHERE is_hero = ? AND profession IS ? AND secondary IS ? AND skills = ?";
    let id = match one(db, sql, (&key.0, &key.1, &key.2, &key.3))? {
        Some(id) => id,
        None => {
            let sql = "INSERT INTO seen_build (is_hero, profession, secondary, skills, fight_seconds, attacks) \
                       VALUES (?, ?, ?, ?, 0, 0)";
            put(db, sql, (&key.0, &key.1, &key.2, &key.3))?
        }
    };
    let sql = "UPDATE seen_build SET fight_seconds = fight_seconds + ?, attacks = attacks + ? WHERE id = ?";
    put(db, sql, (seconds(build.fight), build.attacks, id))?;
    for (skill, (inside, outside)) in build.skills {
        put(
            db,
            "INSERT OR IGNORE INTO game_skill (id) VALUES (?)",
            [skill],
        )?;
        let sql = "INSERT INTO seen_build_skill VALUES (?, ?, ?, ?) ON CONFLICT DO UPDATE SET \
                   in_fights = in_fights + excluded.in_fights, outside = outside + excluded.outside";
        put(db, sql, (id, skill, inside, outside))?;
    }
    for (attribute, (lowest, highest)) in build.ranks {
        put(
            db,
            "INSERT OR IGNORE INTO attribute (name) VALUES (?)",
            [&attribute],
        )?;
        let sql = "INSERT INTO seen_build_rank VALUES (?, ?, ?, ?) ON CONFLICT DO UPDATE SET \
                   lowest = min(lowest, excluded.lowest), highest = max(highest, excluded.highest)";
        put(db, sql, (id, attribute, lowest, highest))?;
    }
    let values = [
        ("max_health", max_health),
        ("energy", build.energy),
        ("from_player", build.from_player),
    ];
    for (measure, counts) in values {
        for (value, count) in counts {
            let sql = "INSERT INTO seen_build_value VALUES (?, ?, ?, ?) \
                       ON CONFLICT DO UPDATE SET count = count + excluded.count";
            put(db, sql, (id, measure, value, count))?;
        }
    }
    Ok(())
}

/// The effects that make somebody faster or slower.
fn changes_speed(db: &Connection) -> Sql<BTreeSet<u32>> {
    let sql = "SELECT game_skill FROM consumable_effect WHERE what = 'faster_move' UNION \
               SELECT game_skill FROM skill_game_id JOIN skill_effect USING (skill) \
               WHERE what IN ('faster_move', 'slower_move') UNION SELECT id FROM game_skill WHERE name = 'Crippled'";
    Ok(all(db, sql, [], |row| row.get(0))?.into_iter().collect())
}

fn seconds(milliseconds: u64) -> f64 {
    milliseconds as f64 / 1_000.0
}

/// What somebody of a party played.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SeenBuild {
    pub is_hero: bool,
    pub profession: Option<String>,
    pub secondary: Option<String>,
    /// Numbers of the game in the order of the bar, 0 for an empty place.
    pub skills: Vec<u32>,
    pub fight_seconds: f64,
    /// With runes and consumables.
    pub ranks: BTreeMap<String, u32>,
    pub max_health: Option<u32>,
    /// Only from a recording, not from the database.
    pub max_energy: Option<u32>,
    /// Another one that it had often too. That is so for whoever holds the ashes of a spirit now and then.
    pub other_energy: Option<u32>,
    /// How often it used each skill in fights.
    pub used: BTreeMap<u32, u32>,
    /// Armor and what is in its hands. Only from a recording, not from the database.
    pub worn: Vec<Worn>,
    /// Which kind of bow it holds. The game does not tell, so no recording has it.
    pub bow: Option<String>,
    /// Effects that it had without an end, such as Hard mode and the blessings of priests. Only from a recording, not from the
    /// database.
    pub endless: BTreeSet<u32>,
    /// The kind of its pet, and what that has become. No recording has it.
    pub pet: Option<(String, String)>,
    /// `None`: 20, as everybody in the recordings.
    pub level: Option<u8>,
    /// Of each piece, without insignias and runes, in the order chest, legs, feet, hands and head. `None`: the best that there is.
    pub armor: Option<[i32; 5]>,
}

/// An insignia, a rune or a part of a weapon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Upgrade {
    /// How the mods of an item show that it has this one. Several can look the same, and then do the same.
    pub digits: String,
    pub gives: Vec<GivenByUpgrade>,
}

/// In the words of the wiki.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GivenByUpgrade {
    pub what: String,
    pub amount: Option<i32>,
    /// A kind of damage or of creature, or against all.
    pub against: Option<String>,
    pub only_if: Option<String>,
    /// In percent.
    pub chance: Option<u32>,
    /// Several of the same do not add up.
    pub once: bool,
    /// Where it is not the same on all of them, the amount on each part of the body.
    pub pieces: BTreeMap<String, i32>,
    /// What the other fields cannot say.
    pub text: Option<String>,
    /// Attributes, conditions or kinds of damage that it is for.
    pub of: Vec<String>,
}

/// Numbers of the best weapon of a kind.
#[derive(Clone, Debug, PartialEq)]
pub struct WeaponNumbers {
    /// Lowest and highest.
    pub damage: (u32, u32),
    /// Seconds.
    pub attack_time: f32,
    /// Nothing for wands and staves, where it depends on the item.
    pub attribute: Option<String>,
    /// Seconds to the end of its reach. Nothing for those that are swung.
    pub flight_time: Option<f32>,
    /// Percent.
    pub armor_penetration: u32,
    /// So many besides the target are struck too.
    pub more_targets: u32,
    /// Percent for each rank.
    pub double_strike: u32,
    /// Those that a weapon of this kind can need instead or, if it depends on the item, at all. With the kind of damage that it does
    /// then, if it is not the usual one.
    pub other_attributes: BTreeMap<String, Option<String>>,
}

/// Something that makes stronger for a while.
#[derive(Clone, Debug, PartialEq)]
pub struct Consumable {
    /// The effect, as a skill of the game.
    pub effect: u32,
    pub item: String,
    /// Not only the character who uses it, but also the heroes.
    pub whole_party: bool,
    /// Such as `faster_move`, with the amount.
    pub gives: BTreeMap<String, i32>,
}

/// The builds that fought longest first.
pub(super) fn builds(db: &Connection) -> Sql<Vec<SeenBuild>> {
    let sql = "SELECT id, is_hero, profession, secondary, skills, fight_seconds FROM seen_build \
               ORDER BY fight_seconds DESC, id";
    let mut builds = all(db, sql, [], |row| {
        let skills: String = row.get(4)?;
        let build = SeenBuild {
            is_hero: row.get(1)?,
            profession: row.get(2)?,
            secondary: row.get(3)?,
            skills: skills.split(' ').flat_map(str::parse).collect(),
            fight_seconds: row.get(5)?,
            ..SeenBuild::default()
        };
        Ok((row.get::<_, i64>(0)?, build))
    })?;
    for (id, build) in &mut builds {
        let sql = "SELECT attribute, highest FROM seen_build_rank WHERE build = ?";
        let ranks = all(db, sql, [*id], |row| Ok((row.get(0)?, row.get(1)?)))?;
        build.ranks = ranks.into_iter().collect();
        let sql = "SELECT value FROM seen_build_value WHERE build = ? AND measure = 'max_health' \
                   ORDER BY count DESC, value DESC LIMIT 1";
        build.max_health = one(db, sql, [*id])?;
        let sql = "SELECT game_skill, in_fights FROM seen_build_skill WHERE build = ?";
        let used = all(db, sql, [*id], |row| Ok((row.get(0)?, row.get(1)?)))?;
        build.used = used.into_iter().collect();
    }
    Ok(builds.into_iter().map(|(_, build)| build).collect())
}

/// All of them, by their names in the original.
pub(super) fn upgrades(db: &Connection) -> Sql<BTreeMap<String, Upgrade>> {
    let mut found: BTreeMap<i64, (String, Upgrade)> = BTreeMap::new();
    for (id, name, digits) in all(db, "SELECT id, mod, digits FROM upgrade", [], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })? {
        let gives = Vec::new();
        found.insert(id, (name, Upgrade { digits, gives }));
    }
    let sql = "SELECT upgrade, what, amount, against, only_if, chance, \
               (SELECT group_concat(of, '|') FROM upgrade_effect_of WHERE effect = upgrade_effect.id), \
               once, text, id \
               FROM upgrade_effect ORDER BY upgrade, place";
    let effects = all(db, sql, [], |row| {
        let of: Option<String> = row.get(6)?;
        let of = of.iter().flat_map(|of| of.split('|')).map(str::to_owned);
        let given = GivenByUpgrade {
            what: row.get(1)?,
            amount: row.get(2)?,
            against: row.get(3)?,
            only_if: row.get(4)?,
            chance: row.get(5)?,
            of: of.collect(),
            once: row.get(7)?,
            text: row.get(8)?,
            pieces: BTreeMap::new(),
        };
        Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(9)?, given))
    })?;
    let sql = "SELECT effect, body_part, amount FROM upgrade_effect_piece";
    let mut pieces: BTreeMap<i64, BTreeMap<String, i32>> = BTreeMap::new();
    for (effect, part, amount) in all(db, sql, [], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })? {
        pieces.entry(effect).or_default().insert(part, amount);
    }
    for (id, effect, mut given) in effects {
        given.pieces = pieces.remove(&effect).unwrap_or_default();
        if let Some((_, upgrade)) = found.get_mut(&id) {
            upgrade.gives.push(given);
        }
    }
    Ok(found.into_values().collect())
}

/// Those that are held to attack, by their names.
pub(super) fn weapons(db: &Connection) -> Sql<BTreeMap<String, WeaponNumbers>> {
    let sql = "SELECT name, least_damage, most_damage, attack_time, attribute, flight_time, armor_penetration, \
               more_targets, double_strike_percent_per_rank FROM weapon WHERE least_damage IS NOT NULL";
    let found = all(db, sql, [], |row| {
        let numbers = WeaponNumbers {
            damage: (row.get(1)?, row.get(2)?),
            attack_time: row.get(3)?,
            attribute: row.get(4)?,
            flight_time: row.get(5)?,
            armor_penetration: row.get::<_, Option<u32>>(6)?.unwrap_or(0),
            more_targets: row.get::<_, Option<u32>>(7)?.unwrap_or(0),
            double_strike: row.get::<_, Option<u32>>(8)?.unwrap_or(0),
            other_attributes: BTreeMap::new(),
        };
        Ok((row.get(0)?, numbers))
    })?;
    let mut found: BTreeMap<String, WeaponNumbers> = found.into_iter().collect();
    let sql = "SELECT weapon, attribute, damage_type FROM weapon_attribute";
    let attributes = all(db, sql, [], |row| {
        Ok((row.get::<_, String>(0)?, row.get(1)?, row.get(2)?))
    })?;
    for (weapon, attribute, damage) in attributes {
        if let Some(weapon) = found.get_mut(&weapon)
            && weapon.attribute.as_ref() != Some(&attribute)
        {
            weapon.other_attributes.insert(attribute, damage);
        }
    }
    Ok(found)
}

pub(super) fn consumables(db: &Connection) -> Sql<Vec<Consumable>> {
    let sql = "SELECT game_skill, item, whole_party FROM consumable ORDER BY game_skill";
    let mut found = all(db, sql, [], |row| {
        Ok(Consumable {
            effect: row.get(0)?,
            item: row.get(1)?,
            whole_party: row.get(2)?,
            gives: BTreeMap::new(),
        })
    })?;
    for consumable in &mut found {
        let sql = "SELECT what, amount FROM consumable_effect WHERE game_skill = ?";
        let gives = all(db, sql, [consumable.effect], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;
        consumable.gives = gives.into_iter().collect();
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// As the database in this repository has them, from recordings and the wiki.
    #[test]
    fn builds_and_consumables_come_with_their_numbers() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let db = db::read(&home).unwrap();
        let builds = builds(&db).unwrap();
        assert!(builds.is_sorted_by(|a, b| a.fight_seconds >= b.fight_seconds));
        for build in &builds {
            assert!(build.skills.len() <= 8 && !build.skills.is_empty());
        }
        assert!(builds[0].max_health.is_some() && !builds[0].ranks.is_empty());

        // Essence of Celerity: 20% faster in everything, for all
        let found = consumables(&db).unwrap();
        let essence = found.iter().find(|it| it.effect == 2522).unwrap();
        assert!(essence.whole_party);
        assert_eq!(essence.gives["faster_move"], 20);
    }

    /// https://wiki.guildwars.com/wiki/Wand and https://wiki.guildwars.com/wiki/Divine_Tribute
    #[test]
    fn weapons_come_with_what_they_can_need() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let weapons = weapons(&db::read(&home).unwrap()).unwrap();
        let wand = &weapons["wand"].other_attributes;
        assert_eq!(wand["Death Magic"].as_deref(), Some("cold"));
        assert!(!wand.contains_key("Mysticism"));
        let hammer = &weapons["hammer"];
        assert_eq!(hammer.attribute.as_deref(), Some("Hammer Mastery"));
        assert_eq!(hammer.other_attributes.len(), 1);
    }
}
