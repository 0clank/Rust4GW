//! What somebody holds: https://wiki.guildwars.com/wiki/Weapon. The numbers of each weapon are in the table `weapon`.

use std::collections::BTreeMap;
use std::time::Duration;

use gw_core::{Profession, math, range};
use gw_data::{ITEM_TYPES, skills};
use gw_record::Worn;
use gw_record::world::{self, Held, Numbers, SeenBuild, Skill, WeaponNumbers};
use gw_sim::Flight;
use gw_sim::fight::{DamageKind, Fighter, Unmet};

use super::effects::damage_kind;
use super::gear::attribute_of;

/// So much more damage do the weapons of foes in hard mode: https://wiki.guildwars.com/wiki/User:Praise/Hostile_NPC_Damage and
/// https://guildwars.fandom.com/wiki/Hard_mode, but critical hits do not have it: those of recorded swords, axes and bows on minions
/// did the most of the normal damage. Wands and staves of 12 kinds of foes had it too, and creatures without a weapon.
const HARDER_IN_HARD_MODE: u32 = 5;
/// Foes do not hold the best weapons. The wiki has nothing about it. In percent of the damage of the best one of its type: 19 weapons
/// of foes in recordings had 88 to 97, and the greatest hits of others fit 79 to 100 with the ranks that the wiki lists for them.
const DAMAGE_OF_HELD: (u32, u32) = (82, 98);
/// How good the weapons of a level are, in percent of the best ones. Those of a new character, and those of the crafters of Shing Jea
/// Monastery, Tsumei Village, Seitung Harbor and Kaineng Center at the level that henchmen have there. Foes of low levels do not leave
/// the best ones either.
// https://wiki.guildwars.com/wiki/Starter_Sword, https://wiki.guildwars.com/wiki/List_of_Factions_weaponsmiths,
// https://wiki.guildwars.com/wiki/Guild_Wars_Wiki_talk:Projects/Drop_research
const WEAPONS_OF_LEVELS: [(u32, u32); 5] = [(1, 13), (3, 43), (6, 62), (13, 82), (20, 100)];
/// Creatures that fight without a weapon can have a rank with it or not. Those that have one hit critically in 16 to 83% of their
/// recorded attacks, and the others in 0 to 12%.
const CRITICALS_OF_FIGHTERS: f32 = 0.14;
/// So many hits have to be recorded to tell that.
const ENOUGH_HITS: u32 = 12;

/// Way per second of what necromancers without a weapon shoot, in all 386 recorded shots of nine kinds. All 3,000 of other creatures
/// were as fast as those of wands.
const SHOTS_OF_OWN_WEAPON_OF_NECROMANCERS: f32 = 1_200.0;
/// How far necromancers of that kind attack from, as Mantid Drones and Red Yetis. Of 285 recorded attacks of seven kinds on three maps
/// 97% came from at most 717 to 838 away.
const REACH_OF_OWN_WEAPON_OF_NECROMANCERS: f32 = 740.0;
/// How far all other creatures shoot without a weapon. Of 1,608 recorded attacks on even land 19% came from farther away than the 1,248
/// that no wand or staff ever reached, and the farthest from 1,498.
const REACH_OF_OWN_WEAPON: f32 = range::exact::LONGBOW;
/// The attribute of claws, teeth and so on, which has no name in the game.
pub const OWN_WEAPON: &str = "Own weapon";

pub type Weapons = BTreeMap<String, WeaponNumbers>;

/// How a weapon is used.
#[derive(Clone, Debug, PartialEq)]
pub struct Weapon {
    pub name: &'static str,
    pub damage: (u32, u32),
    /// What the best weapon of its type does.
    best: (u32, u32),
    /// Instead of weak hits: [`Fighter::weapon_harder`].
    harder: Option<(u32, u32)>,
    /// [`Fighter::criticals_vary`].
    criticals_vary: bool,
    pub kind: DamageKind,
    /// Seconds.
    pub time: f32,
    pub reach: f32,
    /// Nothing for wands and staves.
    pub attribute: Option<String>,
    /// Not claws, teeth and the like.
    pub is_held: bool,
    /// It is like those that players have, and not one that only foes have, whose numbers grow with the level by themselves.
    is_usual: bool,
    /// Some creatures have no rank with their claws, and hit as if they had learned nothing.
    pub is_weak: bool,
    /// Way per second of what it shoots.
    shot_speed: Option<f32>,
    /// Its shots fly farther from above, and less far from below.
    goes_by_height: bool,
    pierces: u32,
    more_targets: usize,
    /// The chance of a double strike for each rank, and once more.
    strikes_twice: u32,
    /// The usual attribute of its type, if it is made for another one. Double strikes still go by it.
    usual: Option<String>,
    /// What else it can need, with its kind of damage then.
    others: BTreeMap<String, Option<String>>,
}

impl Weapon {
    fn new(name: &'static str, all: &Weapons) -> Option<Self> {
        let numbers = all.get(name)?;
        Some(Self {
            name,
            damage: numbers.damage,
            best: numbers.damage,
            harder: None,
            criticals_vary: false,
            kind: kind_of(name),
            time: numbers.attack_time,
            reach: reach_of(name),
            attribute: numbers.attribute.clone(),
            is_held: true,
            is_usual: false,
            is_weak: false,
            shot_speed: shot_speed(name),
            // https://wiki.guildwars.com/wiki/Z-axis
            goes_by_height: !matches!(name, "wand" | "staff"),
            pierces: numbers.armor_penetration,
            more_targets: numbers.more_targets as usize,
            strikes_twice: numbers.double_strike,
            usual: None,
            others: numbers.other_attributes.clone(),
        })
    }

    /// If it is known from how far somebody attacks with it. What creatures shoot from no farther than necromancers is as slow: so
    /// it was with 109 shots of one kind of Kappa and of Mantid Parasites.
    pub fn reaching(mut self, reach: f32) -> Self {
        self.reach = reach;
        if !self.is_held && reach <= REACH_OF_OWN_WEAPON_OF_NECROMANCERS {
            self.shot_speed = Some(SHOTS_OF_OWN_WEAPON_OF_NECROMANCERS);
        }
        self
    }

    pub fn in_hard_mode(mut self) -> Self {
        if !self.is_weak {
            let (least, most) = self.best;
            self.harder = Some((least + HARDER_IN_HARD_MODE, most + HARDER_IN_HARD_MODE));
        }
        self
    }

    /// `percent` of the damage.
    pub fn stronger(mut self, percent: u32) -> Self {
        self.damage = part_of(self.damage, percent);
        self.harder = self.harder.map(|it| part_of(it, percent));
        self
    }

    /// What somebody of this level holds instead of it.
    pub fn of_level(self, level: u8) -> Self {
        match self.is_usual {
            true => self.stronger(part_at_level(level)),
            false => self,
        }
    }

    /// Wands and staves do the kind of damage of the attribute that they are for. The rank in it decides how hard any other weapon
    /// hits.
    pub fn with_attribute(mut self, attribute: &str) -> Self {
        if let Some(damage) = self.others.get(attribute) {
            self.kind = damage.as_deref().map_or(self.kind, damage_kind);
        }
        if self.attribute.as_deref().is_some_and(|it| it != attribute) {
            self.usual = self.attribute.replace(attribute.to_owned());
        }
        self
    }

    pub fn of_fighter(&self, fighter: Fighter, rank: impl Fn(&str) -> u32) -> Fighter {
        let time = Duration::from_secs_f32(self.time);
        let fighter = fighter
            .weapon(self.damage, self.kind, time)
            .weapon_pierces(self.pierces)
            .strikes_more(self.more_targets);
        let fighter = match self.harder {
            Some((least, most)) => fighter.weapon_harder(least, most),
            None => fighter,
        };
        let fighter = match self.criticals_vary {
            true => fighter.criticals_vary(),
            false => fighter,
        };
        let fighter = match self.shot_speed {
            Some(speed) => fighter.shot_speed(speed),
            None => fighter,
        };
        let fighter = match self.goes_by_height {
            true => fighter.shoots_farther_from_above(),
            false => fighter,
        };
        // https://wiki.guildwars.com/wiki/Critical_hit
        let fighter = match self.name {
            "scythe" => fighter.critical_factor(1.09),
            _ => fighter,
        };
        let Some(attribute) = self.attribute.as_deref() else {
            return fighter;
        };
        // https://wiki.guildwars.com/wiki/Double_strike: by Dagger Mastery, and 2% without any rank
        let usual = rank(self.usual.as_deref().unwrap_or(attribute));
        let fighter = fighter.strikes_twice(self.strikes_twice * (usual + 1));
        fighter.weapon_rank(attribute, rank(attribute))
    }
}

/// See [`WEAPONS_OF_LEVELS`].
pub fn part_at_level(level: u8) -> u32 {
    let level = u32::from(level).max(1);
    let after = WEAPONS_OF_LEVELS.iter().position(|(at, _)| *at > level);
    let Some(after) = after.filter(|after| *after > 0) else {
        return 100;
    };
    let ((from, worse), (to, better)) = (WEAPONS_OF_LEVELS[after - 1], WEAPONS_OF_LEVELS[after]);
    worse + (better - worse) * (level - from) / (to - from)
}

pub fn part_of((least, most): (u32, u32), percent: u32) -> (u32, u32) {
    let part = |it: u32| (it * percent + 50) / 100;
    (part(least), part(most))
}

/// https://wiki.guildwars.com/wiki/Weapon. Wands and staves have it from their attribute.
fn kind_of(name: &str) -> DamageKind {
    match name {
        "hammer" => DamageKind::Blunt,
        "axe" | "scythe" | "sword" => DamageKind::Slashing,
        "wand" | "staff" => DamageKind::Physical,
        // Bows, daggers and spears
        _ => DamageKind::Piercing,
    }
}

pub fn by_name(name: &'static str, all: &Weapons) -> Option<Weapon> {
    Weapon::new(name, all)
}

/// By name, and not from the table, so that it is the same range as everywhere.
fn reach_of(name: &str) -> f32 {
    use range::exact;
    match name {
        "shortbow" | "spear" => exact::SPEAR,
        "hornbow" | "recurve bow" => exact::RECURVE_BOW,
        "flatbow" | "longbow" => exact::LONGBOW,
        "wand" | "staff" => exact::SPELL,
        _ => exact::TOUCH,
    }
}

/// The wiki has times of flight, and this fits those of all bows and spears, which were recorded too. Nothing for wands and staves,
/// which have the usual speed.
fn shot_speed(name: &str) -> Option<f32> {
    Some(match name {
        "flatbow" => 1_200.0,
        "hornbow" | "longbow" | "shortbow" | "spear" => 1_800.0,
        "recurve bow" => 2_800.0,
        _ => return None,
    })
}

/// How fast the projectile of a skill is.
// Those with a number were recorded, 10 to 410 times each. The wiki says "three times as fast" for Called Shot, which was the same
// with every bow
pub fn flight(skill: &Skill) -> Flight {
    let by_name = match skill.name.as_str() {
        "Ice Spear" | "Lava Arrows" | "Spear of Light" => Some(1_200.0),
        "Flare" | "Lightning Orb" => Some(1_800.0),
        "Crippling Dagger" => Some(2_400.0),
        "Broad Head Arrow" => Some(800.0),
        // 2.3 s for 2,700 in a recording of The Eternal Grove
        "Siege Turtle Attack" => Some(1_200.0),
        _ => None,
    };
    if let Some(speed) = by_name {
        return Flight::Exactly(speed);
    }
    let mut texts = skill.does.iter().filter_map(|it| it.text.as_deref());
    let found = texts.find_map(|text| {
        Some(match text {
            "arrow flies three times as fast"
            | "arrow moves three times faster"
            | "thrown spear flies three times faster" => Flight::Exactly(4_800.0),
            // The wiki has no number for "faster than normal"
            "arrow flies twice as fast"
            | "arrow moves faster than normal"
            | "thrown spear flies twice as fast" => Flight::Times(2.0),
            "arrow moves 50% slower" => Flight::Times(0.5),
            _ => return None,
        })
    });
    found.unwrap_or_default()
}

/// Bows have no name in the game, but take different times. Two and two take the same, and only their arrows tell them apart: of 120
/// recorded foes with one of 2 s, 17 shot the slow ones of flatbows, and of 46 with one of 2.4 s, 34 those of longbows.
fn bow(time: Option<f32>, number: usize) -> &'static str {
    let is_rare = |percent| number % 100 < percent;
    match time {
        Some(time) if time < 2.2 && is_rare(14) => "flatbow",
        Some(time) if time < 2.2 => "shortbow",
        Some(time) if time > 2.6 => "hornbow",
        _ if is_rare(26) => "recurve bow",
        _ => "longbow",
    }
}

/// One of the values, as often as it was seen.
fn one_of(counts: &BTreeMap<String, u32>, number: usize) -> Option<f32> {
    let all: u32 = counts.values().sum();
    let mut left = number as u32 % all.max(1);
    let chosen = counts.iter().find(|(_, count)| {
        let is_it = left < **count;
        left = left.saturating_sub(**count);
        is_it
    });
    chosen.and_then(|(value, _)| value.parse().ok())
}

/// A kind of weapon and of damage, from the lowest byte of what the game tells about whoever fights with it. `None` for creatures
/// without a weapon. The table `weapon_code` has the same.
// 97 foes of a recording showed their weapon and this number, and it was the kind of damage of every wand and staff
fn by_code(code: u32) -> Option<(&'static str, &'static str)> {
    Some(match code & 0xff {
        1 => ("bow", "piercing"),
        2 => ("axe", "slashing"),
        3 => ("hammer", "blunt"),
        4 => ("daggers", "piercing"),
        5 => ("scythe", "slashing"),
        6 => ("spear", "piercing"),
        7 => ("sword", "slashing"),
        8 => ("wand", "chaos"),
        9 => ("wand", "cold"),
        10 => ("wand", "dark"),
        11 => ("wand", "earth"),
        12 => ("wand", "lightning"),
        13 => ("wand", "fire"),
        14 => ("wand", "holy"),
        _ => return None,
    })
}

fn recorded(own: Option<&Numbers>, number: usize) -> Option<(&'static str, &'static str)> {
    let code = own.and_then(|it| one_of(&it.weapon, number / 10))?;
    by_code(code as u32)
}

/// What one of a kind holds, as often as recordings show it. Only what goes with the weapon that it fights with. Nothing if no
/// recording shows it.
pub fn items_of_foe<'a>(stats: &[&'a Numbers], own: Option<&Numbers>, number: usize) -> &'a [Held] {
    let weapon = recorded(own, number);
    let is_it = |item: &Held| match (weapon, item.kind()) {
        (Some(("wand", damage)), Some("wand" | "staff")) => item.damage_type() == Some(damage),
        (Some((name, _)), kind) => kind == Some(name),
        (None, _) => true,
    };
    let seen = stats.iter().flat_map(|it| &it.holds);
    let seen: Vec<_> = seen
        .filter(|(items, _)| items.iter().any(is_it))
        .flat_map(|(items, count)| vec![items; *count as usize])
        .collect();
    match seen.len() {
        0 => &[],
        all => seen[number / 7 % all],
    }
}

/// Armor of the shield, which protects everywhere. `without_rank` is the most of somebody who has fewer ranks than it needs.
pub fn shield_of_foe(items: &[Held], rank: impl Fn(&str) -> u32, without_rank: u8) -> i32 {
    let shield = items.iter().find_map(|it| Some((it, it.armor?)));
    let Some((item, armor)) = shield else {
        return 0;
    };
    let is_enough = |of| rank(of) >= item.requirement.into();
    if item.attribute().is_none_or(is_enough) {
        armor.into()
    } else {
        armor.min(without_rank).into()
    }
}

/// If creatures have a rank with their own weapon, as critical hits show it. `None` if there are too few hits to tell.
pub fn has_rank(stats: &[&Numbers]) -> Option<bool> {
    let ended = |how| stats.iter().filter_map(move |it| it.attacks.get(how));
    let (hits, criticals) = (ended("hit").sum::<u32>(), ended("critical").sum::<u32>());
    let all = hits + criticals;
    (all >= ENOUGH_HITS).then_some(criticals as f32 / all as f32 > CRITICALS_OF_FIGHTERS)
}

/// Whether creatures without a rank hit by their level, as wands and staves do, and not as if they had rank 0. That makes 3 for each
/// level or nothing, so they are told apart in the middle. Their claws do `least` to `most` damage.
// The wiki only has that wands and staves go by the level. Recorded on 60 armor: Frozen Elementals did 36 points, Stonewolves 28 and foes
// of the same level with wands 14 to 35, but Mantid Monitors 4 and three kinds of Shiro'ken 2 to 4
fn goes_by_level(stats: &[&Numbers], (least, most): (u32, u32)) -> bool {
    let (mut points, mut in_the_middle) = (0.0, 0.0);
    for numbers in stats {
        let harder = if numbers.hard { HARDER_IN_HARD_MODE } else { 0 };
        let usual = (least + most) as f32 / 2.0 + harder as f32;
        let strength = 1.5 * f32::from(numbers.level);
        for (on_usual_armor, count) in &numbers.plain_damage {
            points += on_usual_armor.parse().unwrap_or(0.0) * *count as f32;
            in_the_middle += usual * math::powf(2.0, (strength - 60.0) / 40.0) * *count as f32;
        }
    }
    points > in_the_middle
}

/// What their hits took from spirits and minions in the middle, as if those had 60 armor.
pub fn plain_damage(stats: &[&Numbers]) -> u32 {
    let hits = stats.iter().flat_map(|it| &it.plain_damage);
    let (points, count) = hits.fold((0.0, 0), |(points, count), (each, times)| {
        let each = each.parse().unwrap_or(0.0);
        (points + each * *times as f32, count + times)
    });
    (points / count.max(1) as f32).round() as u32
}

/// What claws, teeth and the like do: numbers as those of [`Held::own_damage`], and what the best weapon of the type does. `is_item`:
/// the game has an item for it. The first is that of seven kinds of foes, and the other fits the hits of those without an item.
fn own_damage(is_item: bool) -> (((u8, u8), u8), (u32, u32)) {
    match is_item {
        true => (((4, 17), 30), (4, 17)),
        false => (((5, 20), 25), (15, 28)),
    }
}

/// As recordings show it, or else what its profession mostly holds. Foes of the same kind hold different weapons and bows, such as
/// Sickened Guards with an axe or a sword: `number` decides between them. `items` are those that this one has. `level` is that of
/// normal mode.
pub fn of_foe(
    stats: &[&Numbers],
    own: Option<&Numbers>,
    profession: Option<Profession>,
    items: &[Held],
    (level, number): (u8, usize),
    all: &Weapons,
) -> Option<Weapon> {
    let usual = |counts: &BTreeMap<String, u32>| {
        let most = counts.iter().max_by_key(|(_, count)| **count);
        most.and_then(|(value, _)| value.parse::<f32>().ok())
    };
    let time = own.and_then(|it| usual(&it.attack_time));
    let has_bow = recorded(own, number).is_some_and(|(name, _)| name == "bow");
    let varied = own
        .filter(|_| has_bow)
        .and_then(|it| one_of(&it.attack_time, number / 100));
    let time = varied.or(time).filter(|time| *time > 0.5);
    let item = items.iter().find(|it| it.damage_type().is_some());
    let held = item.and_then(Held::kind);
    let held = held.or(recorded(own, number).map(|(name, _)| name));
    let name = match held {
        Some("bow") => bow(time, number),
        Some(name) => name,
        None => match profession {
            Some(Profession::Warrior) => "sword",
            Some(Profession::Assassin) => "daggers",
            Some(Profession::Dervish) => "scythe",
            Some(Profession::Ranger) => bow(time, number),
            Some(Profession::Paragon) => "spear",
            _ => "wand",
        },
    };
    let mut weapon = Weapon::new(name, all)?;
    weapon.time = time.unwrap_or(weapon.time);
    // What creatures shoot without a weapon is physical if nothing is known: the hits of Mantid Monitors on minions are not doubled
    let damage = item.and_then(Held::damage_type);
    let damage = damage.or(recorded(own, number).map(|(_, damage)| damage));
    weapon.kind = damage.map_or(weapon.kind, damage_kind);
    // They have the rank for it: none of the recorded ones needs more than 12
    let mut own_numbers = item.and_then(Held::own_damage);
    // Whoever attacked in a recording without a weapon has none. The others hold what their profession does
    let has_attacked = own.is_some_and(|it| !it.attack_time.is_empty());
    let is_armed = held.is_some() || !has_attacked;
    if !is_armed {
        let is_item = own.is_some_and(|it| !it.weapon.is_empty());
        let (usual, best) = own_damage(is_item);
        weapon.best = best;
        own_numbers = own_numbers.or(Some(usual));
    }
    if let Some((least, most)) = item.and_then(|it| it.damage) {
        weapon.damage = (least.into(), most.into());
        weapon.is_usual = true;
    } else if let Some(((least, most), grows)) = own_numbers {
        // The numbers of the hits fit the level of normal mode
        let more = (u32::from(grows) * u32::from(level) + 50) / 100;
        weapon.damage = (least.into(), u32::from(most) + more);
        // Those of ten kinds with such a weapon were all different, and those of others the same for each foe, also of Mantid
        // Monitors and Leviathan Mouths, whose claws nobody has looked at
        let is_known = is_armed || item.is_some_and(|it| it.own_damage().is_some());
        let has_item = own.is_some_and(|it| !it.weapon.is_empty());
        weapon.criticals_vary = grows > 0 && (is_known || !has_item);
    } else if is_armed {
        let (worst, best) = DAMAGE_OF_HELD;
        let percent = worst + (number / 13) as u32 % (best - worst + 1);
        weapon.damage = part_of(weapon.damage, percent);
        weapon.is_usual = true;
    }
    if !is_armed {
        weapon.is_held = false;
        if weapon.reach > range::NEARBY {
            weapon.reach = REACH_OF_OWN_WEAPON;
            weapon.goes_by_height = true;
        }
        let has_rank = has_rank(stats);
        let has_none = has_rank == Some(false);
        let attribute = weapon.attribute.take();
        if !(has_none && goes_by_level(stats, weapon.damage)) {
            weapon.is_weak = has_none;
            weapon.attribute = attribute.or_else(|| Some(OWN_WEAPON.to_owned()));
        }
        if has_rank.is_some() {
            weapon.shot_speed = shot_speed("wand");
            if has_rank == Some(true) && profession == Some(Profession::Necromancer) {
                weapon.reach = REACH_OF_OWN_WEAPON_OF_NECROMANCERS;
                weapon.shot_speed = Some(SHOTS_OF_OWN_WEAPON_OF_NECROMANCERS);
            }
        }
    }
    Some(weapon)
}

/// The number that attack skills have for the kind of weapon they need, and 0 for a wand or a staff, which none needs.
// GWA2_ID_Skills.au3: ID_SKILL_AXE and the ones after it
pub fn number_in_skills(name: &str) -> u32 {
    match name {
        "axe" => 1,
        "flatbow" | "hornbow" | "longbow" | "recurve bow" | "shortbow" => 2,
        "daggers" => 8,
        "hammer" => 16,
        "scythe" => 32,
        "spear" => 64,
        "sword" => 128,
        _ => 0,
    }
}

/// What a character holds in its first weapon set. `None` if it is not recorded.
pub fn of_character(build: &SeenBuild, all: &Weapons) -> Option<Weapon> {
    let worn = &build.worn;
    let mut bows = ["flatbow", "hornbow", "longbow", "shortbow"].into_iter();
    let bow = bows.find(|it| build.bow.as_deref() == Some(*it));
    let names = [
        ("TYPE_AXE", "axe"),
        ("TYPE_BOW", bow.unwrap_or("recurve bow")),
        ("TYPE_DAGGER", "daggers"),
        ("TYPE_HAMMER", "hammer"),
        ("TYPE_SCYTHE", "scythe"),
        ("TYPE_SPEAR", "spear"),
        ("TYPE_STAFF", "staff"),
        ("TYPE_SWORD", "sword"),
        ("TYPE_WAND", "wand"),
    ];
    worn.iter().find_map(|item| {
        let (_, name) = names.iter().find(|(of, _)| is(item, of))?;
        let mut weapon = Weapon::new(name, all)?;
        let (least, most) = item.damage?;
        weapon.damage = (least.into(), most.into());
        let of = attribute_of(&item.mods).and_then(skills::attribute_name);
        Some(match of {
            Some(of) => weapon.with_attribute(of),
            None => weapon,
        })
    })
}

/// Armor of the shield, which protects everywhere.
pub fn shield(worn: &[Worn]) -> i32 {
    let shield = worn.iter().find(|item| is(item, "TYPE_SHIELD"));
    shield.and_then(|it| it.shield).map_or(0, i32::from)
}

/// The attribute and the rank that each thing needs which somebody holds, and what it is worth without that rank. That can change
/// during a fight, as with Weakness and Seven Weapons Stance. `ranks` are those with which its energy was counted.
pub fn needs(
    worn: &[Worn],
    ranks: &BTreeMap<String, u32>,
    unmet: world::Unmet,
) -> Vec<(&'static str, u32, Unmet)> {
    let needs = worn.iter().filter_map(|item| {
        let attribute = attribute_of(&item.mods).and_then(skills::attribute_name)?;
        let rank = u32::from(item.needs);
        let without = if item.damage.is_some() {
            Unmet::WeakerWeapon(unmet.damage_divided_by)
        } else if let Some(armor) = item.shield {
            Unmet::LessArmor(armor.saturating_sub(unmet.armor_of_shield).into())
        } else if is(item, "TYPE_OFFHAND") {
            Unmet::LessEnergy {
                points: unmet.less_energy_of_focus,
                is_counted: ranks.get(attribute).copied().unwrap_or(0) < rank,
            }
        } else {
            return None;
        };
        Some((attribute, rank, without))
    });
    needs.collect()
}

fn is(item: &Worn, kind: &str) -> bool {
    ITEM_TYPES.id(kind).is_some_and(|it| it.0 == item.kind)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::path::Path;
    use std::sync::LazyLock;

    use super::*;

    fn weapons() -> &'static Weapons {
        static WEAPONS: LazyLock<Weapons> = LazyLock::new(|| {
            let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            gw_record::world::weapons(&home).unwrap()
        });
        &WEAPONS
    }

    fn seen(weapon: &str, time: &str, (hits, criticals): (u32, u32)) -> Numbers {
        Numbers {
            weapon: [(weapon.to_owned(), 5)].into(),
            attack_time: [(time.to_owned(), 5)].into(),
            attacks: [("hit".to_owned(), hits), ("critical".to_owned(), criticals)].into(),
            ..Numbers::default()
        }
    }

    fn foe(numbers: &Numbers, profession: Profession) -> Weapon {
        of_foe(
            &[numbers],
            Some(numbers),
            Some(profession),
            &[],
            (20, 50),
            weapons(),
        )
        .unwrap()
    }

    /// https://wiki.guildwars.com/wiki/User:Praise/Hostile_NPC_Damage
    #[test]
    fn weapons_do_more_damage_in_hard_mode_but_not_what_creatures_shoot_without_one() {
        let harder = |weapon: Weapon| weapon.in_hard_mode().harder;
        let sword = foe(&seen("7", "1.33", (0, 0)), Profession::Warrior);
        // Of 15 to 22
        assert_eq!(harder(sword), Some((20, 27)));
        let caster = |kind| foe(&seen(kind, "1.75", (60, 1)), Profession::Elementalist);
        assert_eq!(harder(caster("13")), Some((16, 27)));
        assert_eq!(harder(caster("0")), None);
    }

    #[test]
    fn a_stronger_weapon_does_more_of_both_ends_of_its_damage() {
        let sword = of_foe(
            &[],
            None,
            Some(Profession::Warrior),
            &[],
            (20, 0),
            weapons(),
        )
        .unwrap();
        // 1.5 times 12 to 18, which is 82% of 15 to 22
        assert_eq!(sword.stronger(150).damage, (18, 27));
    }

    #[test]
    fn foes_of_a_kind_have_bows_as_often_as_recorded() {
        let mut both = seen("1", "2.025", (0, 0));
        both.attack_time.insert("2.7".to_owned(), 15);
        let ranger = Some(Profession::Ranger);
        let bows = (0..2_000).map(|number| {
            let weapon = of_foe(&[&both], Some(&both), ranger, &[], (20, number), weapons());
            weapon.unwrap().name
        });
        let mut count = BTreeMap::new();
        bows.for_each(|bow| *count.entry(bow).or_insert(0) += 1);
        assert_eq!(
            count,
            [("flatbow", 70), ("shortbow", 430), ("hornbow", 1_500)].into()
        );
    }

    /// 44 with a sword and 36 with an axe.
    #[test]
    fn foes_of_a_kind_hold_different_weapons_as_often_as_recorded() {
        let mut guards = seen("7", "1.33", (0, 0));
        guards.weapon = [("7".to_owned(), 44), ("2".to_owned(), 36)].into();
        let warrior = Some(Profession::Warrior);
        let is_sword = |number: &usize| {
            let weapon = of_foe(
                &[&guards],
                Some(&guards),
                warrior,
                &[],
                (20, *number),
                weapons(),
            );
            weapon.unwrap().name == "sword"
        };
        assert_eq!((0..8_000).filter(is_sword).count(), 4_400);
    }

    /// Red Yetis, with 14 critical hits of 35, and Afflicted Necromancers, who shoot like wands.
    #[test]
    fn necromancers_with_their_own_weapon_come_closer() {
        let reach = |hits, profession| foe(&seen("0", "1.75", hits), profession).reach;
        assert_eq!(reach((21, 14), Profession::Necromancer), 740.0);
        let mut unknown = seen("0", "1.75", (33, 8));
        unknown.weapon.clear();
        assert_eq!(foe(&unknown, Profession::Necromancer).reach, 740.0);
        assert_ne!(reach((60, 1), Profession::Necromancer), 740.0);
        assert_ne!(reach((21, 14), Profession::Elementalist), 740.0);
    }

    /// Kappas and Leviathan Mouths attacked from up to 1,496 and 1,474 away, and nobody with a wand or a staff from more than 1,248.
    #[test]
    fn creatures_without_a_weapon_shoot_farther_than_wands() {
        let of = |code, profession| foe(&seen(code, "1.75", (203, 56)), profession);
        let kappa = of("512", Profession::Elementalist);
        assert_eq!((kappa.reach, kappa.goes_by_height), (1_498.0, true));
        let mouth = of("512", Profession::Ranger);
        assert_eq!((mouth.reach, mouth.goes_by_height), (1_498.0, true));
        let staff = of("10", Profession::Elementalist);
        assert_eq!((staff.reach, staff.goes_by_height), (1_248.0, false));
        assert_eq!(of("512", Profession::Warrior).reach, range::exact::TOUCH);
    }

    /// https://wiki.guildwars.com/wiki/Wand and https://wiki.guildwars.com/wiki/Staff
    #[test]
    fn wands_do_the_damage_of_their_attribute() {
        let held = |name, attribute| {
            let weapon = by_name(name, weapons()).unwrap();
            weapon.with_attribute(attribute).kind
        };
        assert_eq!(held("wand", "Healing Prayers"), DamageKind::Holy);
        assert_eq!(held("wand", "Divine Favor"), DamageKind::Fire);
        assert_eq!(held("wand", "Death Magic"), DamageKind::Cold);
        assert_eq!(held("wand", "Channeling Magic"), DamageKind::Lightning);
        assert_eq!(held("staff", "Mysticism"), DamageKind::Holy);
        assert_eq!(held("axe", "Healing Prayers"), DamageKind::Slashing);
    }

    /// An anniversary scythe that needs 9 Soul Reaping, anniversary daggers that need 9 Leadership, and usual daggers.
    /// https://wiki.guildwars.com/wiki/Anniversary_scythe and https://wiki.guildwars.com/wiki/Double_strike
    #[test]
    fn anniversary_weapons_go_by_the_attribute_that_they_need() {
        let ranks = |name: &str| match name {
            "Soul Reaping" => 16,
            "Leadership" => 15,
            "Dagger Mastery" => 12,
            _ => 0,
        };
        let held = |name, attribute| {
            let weapon = by_name(name, weapons()).unwrap().with_attribute(attribute);
            (
                weapon.kind,
                format!("{:?}", weapon.of_fighter(Fighter::new(20), ranks)),
            )
        };
        let (kind, scythe) = held("scythe", "Soul Reaping");
        assert_eq!(kind, DamageKind::Other);
        assert!(
            scythe.contains(r#"weapon_attribute: Some("Soul Reaping")"#),
            "{scythe}"
        );
        assert!(scythe.contains(r#""Soul Reaping": 16"#), "{scythe}");
        for (attribute, rank) in [("Leadership", 15), ("Dagger Mastery", 12)] {
            let (kind, daggers) = held("daggers", attribute);
            assert_eq!(kind, DamageKind::Piercing);
            assert!(
                daggers.contains(&format!("{attribute:?}: {rank}")),
                "{daggers}"
            );
            // 2% for each of 12 ranks in Dagger Mastery, and 2% more
            assert!(daggers.contains("strikes_twice: 26"), "{daggers}");
        }
    }

    /// Codes that were recorded together with a wand for Smiting Prayers, an icy staff and a sword. The bits above only show how
    /// somebody stands.
    #[test]
    fn the_wand_of_a_foe_does_the_recorded_kind_of_damage() {
        let kind = |code| foe(&seen(code, "1.75", (0, 0)), Profession::Monk).kind;
        assert_eq!(kind("14"), DamageKind::Holy);
        assert_eq!(kind("9"), DamageKind::Cold);
        assert_eq!(kind("4105"), DamageKind::Cold);
        assert_eq!(kind("7"), DamageKind::Slashing);
        // Without a weapon
        assert_eq!(kind("512"), DamageKind::Physical);
    }

    fn item(item_type: u32, damage: Option<(u8, u8)>, mods: &str) -> Held {
        Held {
            model: 0,
            item_type,
            damage,
            armor: (item_type == 24).then_some(16),
            requirement: 10,
            upgrades: Vec::new(),
            mods: mods.to_owned(),
        }
    }

    /// A fiery staff, and an icy wand with a focus, as Afflicted in Rhea's Crater had them. Of ten that were seen fighting, seven did
    /// it with fire.
    #[test]
    fn a_foe_has_items_as_recorded_that_go_with_its_weapon() {
        let staff = vec![item(26, Some((10, 20)), "090A98270005B824")];
        let wand = vec![
            item(22, Some((11, 20)), "0B0B98270003B824"),
            item(12, None, "090A9827060CC867"),
        ];
        let mut afflicted = seen("13", "1.75", (0, 0));
        afflicted.weapon = [("13".to_owned(), 7), ("9".to_owned(), 3)].into();
        afflicted.holds = [(staff.clone(), 1), (wand.clone(), 5)].into();
        let mut count = 0;
        for number in 0..1_000 {
            let (stats, own) = ([&afflicted], Some(&afflicted));
            let items = items_of_foe(&stats, own, number);
            let elementalist = Some(Profession::Elementalist);
            let held = of_foe(&stats, own, elementalist, items, (20, number), weapons()).unwrap();
            let is_staff = held.kind == DamageKind::Fire;
            assert_eq!(items, if is_staff { &staff } else { &wand });
            assert_eq!(held.damage, if is_staff { (10, 20) } else { (11, 20) });
            count += usize::from(is_staff);
        }
        assert_eq!(count, 700);
    }

    /// The item of Scuttle Fish, which are monks and hold nothing.
    #[test]
    fn creatures_do_the_kind_of_damage_of_their_own_item() {
        let mut fish = seen("512", "1.75", (60, 1));
        let own = item(28, None, "000118260008B82405009826");
        fish.holds = [(vec![own], 4)].into();
        let items = items_of_foe(&[&fish], Some(&fish), 3);
        let monk = Some(Profession::Monk);
        let weapon = of_foe(&[&fish], Some(&fish), monk, items, (20, 3), weapons()).unwrap();
        assert_eq!(weapon.kind, DamageKind::Holy);
        // Without the 5 more of what is held
        assert_eq!(weapon.in_hard_mode().harder, None);
    }

    /// The axe of Outcast Warriors, which are level 22 in normal mode: 4 to 14, and half a point more for each level. The staff of an
    /// Afflicted Mesmer is like those of players.
    #[test]
    fn weapons_that_only_foes_have_grow_with_the_level_and_their_critical_hits_vary() {
        let holding = |code, items: &[Held]| {
            let numbers = seen(code, "1.33", (0, 0));
            let stats = [&numbers];
            of_foe(&stats, Some(&numbers), None, items, (22, 0), weapons()).unwrap()
        };
        let axe = holding("2", &[item(2, None, "0002B824040EA8A40032C8A4000000C0")]);
        assert_eq!((axe.damage, axe.criticals_vary), ((4, 25), true));
        // The best axe does 6 to 28
        assert_eq!(axe.in_hard_mode().harder, Some((11, 33)));
        let sword = holding("7", &[item(27, None, "0002B8240E1688A4000000C0")]);
        assert_eq!((sword.damage, sword.criticals_vary), ((14, 22), false));
        let staff = [item(26, Some((10, 20)), "0111A823090198270006B8240A14A8A7")];
        let staff = holding("8", &staff);
        assert_eq!((staff.damage, staff.criticals_vary), ((10, 20), false));
    }

    /// Hiroyuki makes a Katana of 7 to 9 in Shing Jea Monastery, Teipao Tahliwaj one of 10 to 13 in Tsumei Village and Hai Jeling one of
    /// 13 to 17 in Seitung Harbor. The best one does 15 to 22.
    // https://wiki.guildwars.com/wiki/List_of_Factions_weaponsmiths
    #[test]
    fn the_weapons_of_low_levels_are_worse() {
        let usual = foe(&seen("7", "1.33", (0, 0)), Profession::Warrior);
        let katana = |level| {
            let mut sword = usual.clone();
            sword.damage = (15, 22);
            sword.of_level(level).damage
        };
        for (level, made) in [(3, (7, 9)), (6, (10, 13)), (13, (13, 17)), (20, (15, 22))] {
            let (least, most) = katana(level);
            let is_near = least.abs_diff(made.0) <= 1 && most.abs_diff(made.1) <= 1;
            assert!(is_near, "{least} to {most} at level {level}");
        }
        // The numbers of weapons that only foes have are those of the level already
        let axe = [item(2, None, "0002B824040EA8A40032C8A4000000C0")];
        let numbers = seen("2", "1.33", (0, 0));
        let axe = of_foe(&[&numbers], Some(&numbers), None, &axe, (6, 0), weapons()).unwrap();
        assert_eq!(axe.of_level(6).damage, (4, 17));
    }

    /// Leviathan Mouths have an item that nobody has looked at. Critical hits of theirs on spirits of level 14 took 40 each time, and
    /// those of Mountain Yetis, which have none, took 40 to 56.
    #[test]
    fn claws_that_nobody_has_looked_at_still_grow_with_the_level() {
        let mouth = foe(&seen("512", "1.75", (21, 14)), Profession::Ranger);
        assert_eq!((mouth.damage, mouth.criticals_vary), ((4, 23), false));
        assert_eq!(mouth.in_hard_mode().harder, Some((9, 22)));
        let mut yeti = seen("0", "1.25", (145, 58));
        yeti.weapon.clear();
        let yeti = foe(&yeti, Profession::Warrior);
        assert_eq!((yeti.damage, yeti.criticals_vary), ((5, 25), true));
        assert_eq!(yeti.in_hard_mode().harder, Some((20, 33)));
    }

    /// The shield of an Outcast Deathhand, which needs 10 ranks of Tactics.
    #[test]
    fn a_shield_of_a_foe_protects_less_without_the_rank_that_it_needs() {
        let items = [item(24, None, "0A1598270810B8A7")];
        assert_eq!(shield_of_foe(&items, |_| 14, 8), 16);
        assert_eq!(shield_of_foe(&items, |_| 9, 8), 8);
        assert_eq!(shield_of_foe(&[], |_| 14, 8), 0);
    }

    #[test]
    fn a_foe_has_the_weapon_of_the_recordings_and_not_that_of_its_profession() {
        let hammer = foe(&seen("3", "1.75", (0, 0)), Profession::Warrior);
        // 85% of 19 to 35: foes do not have the best ones
        assert_eq!((hammer.name, hammer.damage), ("hammer", (16, 30)));
        let bow = |time| foe(&seen("513", time, (0, 0)), Profession::Ranger).name;
        assert_eq!(
            [bow("2.025"), bow("2.475"), bow("2.7")],
            ["shortbow", "longbow", "hornbow"]
        );
    }

    /// The hits of Kappas and of Mantid Monitors, which both have no weapon.
    #[test]
    fn critical_hits_tell_which_creatures_have_a_rank_with_their_own_weapon() {
        let kappa = foe(&seen("512", "1.75", (203, 56)), Profession::Elementalist);
        assert!(!kappa.is_weak && kappa.attribute.is_some());
        let monitor = foe(&seen("512", "1.75", (307, 2)), Profession::Monk);
        assert!(monitor.is_weak);
    }

    /// Recorded in hard mode: what Frozen Elementals and the necromancers of the Shiro'ken did to spirits and minions. Neither had a
    /// critical hit in 25 or more.
    #[test]
    fn creatures_without_a_rank_hit_by_their_level_if_they_hit_hard() {
        let of = |level, points: &[(&str, u32)]| {
            let numbers = Numbers {
                hard: true,
                level,
                plain_damage: points
                    .iter()
                    .map(|(points, count)| ((*points).to_owned(), *count))
                    .collect(),
                ..seen("512", "1.75", (25, 0))
            };
            foe(&numbers, Profession::Elementalist)
        };
        let frozen = of(26, &[("23", 6), ("35", 8), ("51", 4)]);
        assert_eq!((frozen.is_weak, frozen.attribute.clone()), (false, None));
        // So they do more in hard mode, as wands do
        assert!(frozen.in_hard_mode().harder.is_some());
        let shiroken = of(30, &[("0", 11), ("4", 3), ("6", 4)]);
        assert!(shiroken.is_weak && shiroken.attribute.is_some());
        assert_eq!(shiroken.in_hard_mode().harder, None);
    }

    /// Recorded: 386 shots of Mantid Drones, Red Yetis and other necromancers without a weapon, and 989 of elementalists.
    #[test]
    fn who_has_no_weapon_and_comes_closer_shoots_slower_than_wands() {
        /// The usual speed of the simulated game, 1,600.
        const OF_WANDS: Option<f32> = None;
        let speed = |code, profession| foe(&seen(code, "1.75", (203, 56)), profession).shot_speed;
        assert_eq!(speed("512", Profession::Necromancer), Some(1_200.0));
        assert_eq!(speed("512", Profession::Elementalist), OF_WANDS);
        assert_eq!(speed("10", Profession::Necromancer), OF_WANDS);
        let kappa = foe(&seen("512", "1.75", (203, 56)), Profession::Elementalist);
        assert_eq!(kappa.reaching(740.0).shot_speed, Some(1_200.0));
        let staff = foe(&seen("10", "1.75", (203, 56)), Profession::Elementalist);
        assert_eq!(staff.reaching(740.0).shot_speed, OF_WANDS);
    }

    /// A spear that needs 8 Spear Mastery, a shield that needs 9 Command, and a focus that needs 9 Fire Magic. The end of the first
    /// mod has the attribute. Of 12 energy, a focus gives 6 without the rank.
    #[test]
    fn what_is_held_needs_ranks_and_is_worth_less_without_them() {
        let item = |kind, needs, mods: &str| Worn {
            model: 0,
            kind,
            sets: 0,
            damage: (kind == 36).then_some((14, 25)),
            shield: (kind == 24).then_some(16),
            needs,
            customised: false,
            upgrades: Vec::new(),
            mods: mods.to_owned(),
        };
        let worn = [
            item(36, 8, "08259827"),
            item(24, 9, "09269827"),
            item(12, 9, "090A9827"),
        ];
        let unmet = world::Unmet {
            damage_divided_by: 3,
            armor_of_shield: 8,
            less_energy_of_focus: 6,
        };
        let less_energy = |is_counted| Unmet::LessEnergy {
            points: 6,
            is_counted,
        };
        let with = |fire| needs(&worn, &[("Fire Magic".to_owned(), fire)].into(), unmet);
        let held = [
            ("Spear Mastery", 8, Unmet::WeakerWeapon(3)),
            ("Command", 9, Unmet::LessArmor(8)),
        ];
        let [spear, shield] = held;
        assert_eq!(
            with(9),
            [spear, shield, ("Fire Magic", 9, less_energy(false))]
        );
        assert_eq!(
            with(8),
            [spear, shield, ("Fire Magic", 9, less_energy(true))]
        );
    }

    /// https://wiki.guildwars.com/wiki/Bow
    #[test]
    fn a_bow_is_the_one_that_was_chosen() {
        let held = |bow: Option<&str>| {
            let build = SeenBuild {
                worn: vec![Worn {
                    model: 0,
                    kind: 5,
                    sets: 0,
                    damage: Some((15, 28)),
                    shield: None,
                    needs: 0,
                    customised: false,
                    upgrades: Vec::new(),
                    mods: String::new(),
                }],
                bow: bow.map(str::to_owned),
                ..SeenBuild::default()
            };
            let weapon = of_character(&build, weapons()).unwrap();
            (weapon.name, weapon.time, weapon.reach)
        };
        assert_eq!(
            held(Some("flatbow")),
            ("flatbow", 2.0, range::exact::LONGBOW)
        );
        let recurve = ("recurve bow", 2.4, range::exact::RECURVE_BOW);
        assert_eq!(held(None), recurve);
    }
}
