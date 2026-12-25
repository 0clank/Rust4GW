//! What somebody holds: https://wiki.guildwars.com/wiki/Weapon. The numbers of each weapon are in the table `weapon`.

use std::collections::BTreeMap;
use std::time::Duration;

use gw_core::{Profession, range};
use gw_data::{ITEM_TYPES, skills};
use gw_record::Worn;
use gw_record::world::{Numbers, Skill, WeaponNumbers};
use gw_sim::Flight;
use gw_sim::fight::{DamageKind, Fighter};

use super::gear::attribute_of;

/// So much more damage do the weapons of foes in hard mode: https://wiki.guildwars.com/wiki/User:Praise/Hostile_NPC_Damage and
/// https://guildwars.fandom.com/wiki/Hard_mode. In the recordings, wands and staves of 12 kinds of foes did it to spirits too: most
/// hits were what 16 to 27 do against 100 armor. What creatures do without a weapon does not have it, unless they fight like
/// warriors do.
const HARDER_IN_HARD_MODE: u32 = 5;
/// Rank of a foe in hard mode with its weapon, if nobody knows it. Of 10,050 recorded attacks so many were critical that warriors,
/// rangers and other fighters have 13 to 15 by the formula of the game. The wiki has 19 or 20 for other attributes.
pub const RANK_OF_FOE: u32 = 14;
/// Creatures that fight without a weapon can have a rank with it or not. Those that have one hit critically in 6 to 40% of their
/// recorded attacks, and the others in 0 to 3%.
const CRITICALS_OF_FIGHTERS: f32 = 0.045;
/// So many hits have to be recorded to tell that.
const ENOUGH_HITS: u32 = 20;

/// Way per second of what creatures without a weapon shoot.
const SHOTS_OF_CREATURES: f32 = 1_200.0;
/// How far necromancers of that kind attack from, as Mantid Drones and Red Yetis. Of 285 recorded attacks of seven kinds on three maps
/// 97% came from at most 717 to 838 away, while others with their own weapon attacked from up to 1,200 and more.
const REACH_OF_OWN_WEAPON_OF_NECROMANCERS: f32 = 740.0;
/// The attribute of claws, teeth and so on, which has no name in the game.
pub const OWN_WEAPON: &str = "Own weapon";

pub type Weapons = BTreeMap<String, WeaponNumbers>;

/// How a weapon is used.
#[derive(Clone, Debug, PartialEq)]
pub struct Weapon {
    pub name: &'static str,
    pub damage: (u32, u32),
    pub kind: DamageKind,
    /// Seconds.
    pub time: f32,
    pub reach: f32,
    /// Nothing for wands and staves.
    pub attribute: Option<String>,
    /// Not claws, teeth and the like.
    is_held: bool,
    /// Way per second of what it shoots.
    shot_speed: Option<f32>,
    pierces: u32,
    more_targets: usize,
    /// The chance of a double strike for each rank, and once more.
    strikes_twice: u32,
}

impl Weapon {
    fn new(name: &'static str, all: &Weapons) -> Option<Self> {
        let numbers = all.get(name)?;
        Some(Self {
            name,
            damage: numbers.damage,
            kind: DamageKind::Physical,
            time: numbers.attack_time,
            reach: reach_of(name),
            attribute: numbers.attribute.clone(),
            is_held: true,
            shot_speed: shot_speed(name),
            pierces: numbers.armor_penetration,
            more_targets: numbers.more_targets as usize,
            strikes_twice: numbers.double_strike,
        })
    }

    pub fn in_hard_mode(mut self) -> Self {
        if self.attribute.is_some() || self.is_held {
            self.damage.0 += HARDER_IN_HARD_MODE;
            self.damage.1 += HARDER_IN_HARD_MODE;
        }
        self
    }

    /// `percent` of the damage.
    pub fn stronger(mut self, percent: u32) -> Self {
        let part = |it: u32| (it * percent + 50) / 100;
        self.damage = (part(self.damage.0), part(self.damage.1));
        self
    }

    /// Wands and staves do the kind of damage of the attribute that they are for.
    pub fn with_attribute(mut self, attribute: &str) -> Self {
        if self.attribute.is_none() {
            self.kind = kind_of_wand(attribute).unwrap_or(self.kind);
        }
        self
    }

    /// `rank` is that of its attribute.
    pub fn of_fighter(&self, fighter: Fighter, rank: Option<u32>) -> Fighter {
        let time = Duration::from_secs_f32(self.time);
        let fighter = fighter
            .weapon(self.damage, self.kind, time)
            .weapon_pierces(self.pierces)
            .strikes_more(self.more_targets);
        let fighter = match self.shot_speed {
            Some(speed) => fighter.shot_speed(speed),
            None => fighter,
        };
        // https://wiki.guildwars.com/wiki/Critical_hit
        let fighter = match self.name {
            "scythe" => fighter.critical_factor(1.09),
            _ => fighter,
        };
        let Some(rank) = rank else {
            return fighter;
        };
        // https://wiki.guildwars.com/wiki/Double_strike: 2% without any rank
        let fighter = fighter.strikes_twice(self.strikes_twice * (rank + 1));
        let attribute = self.attribute.as_deref().unwrap_or(OWN_WEAPON);
        fighter.weapon_rank(attribute, rank)
    }
}

/// https://wiki.guildwars.com/wiki/Holy_damage, https://wiki.guildwars.com/wiki/Dark_damage, https://wiki.guildwars.com/wiki/Chaos_damage
/// and https://wiki.guildwars.com/wiki/Lightning_damage say it for each attribute. The others are elemental.
fn kind_of_wand(attribute: &str) -> Option<DamageKind> {
    Some(match attribute {
        "Healing Prayers" | "Protection Prayers" | "Smiting Prayers" | "Divine Favor" => {
            DamageKind::Holy
        }
        "Air Magic" | "Channeling Magic" | "Spawning Power" => DamageKind::Lightning,
        "Fire Magic" => DamageKind::Fire,
        "Water Magic" => DamageKind::Cold,
        "Earth Magic" => DamageKind::Earth,
        // Chaos and dark damage
        "Fast Casting" | "Domination Magic" | "Illusion Magic" | "Inspiration Magic"
        | "Energy Storage" | "Blood Magic" | "Soul Reaping" | "Curses" | "Death Magic"
        | "Communing" | "Restoration Magic" => DamageKind::Other,
        _ => return None,
    })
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

/// The wiki has times of flight, and this fits those of all bows and spears. Recorded were all bows, and wands and staves with
/// more than 9,000 shots.
fn shot_speed(name: &str) -> Option<f32> {
    Some(match name {
        "flatbow" => 1_200.0,
        "hornbow" | "longbow" | "shortbow" | "spear" => 1_800.0,
        "recurve bow" => 2_800.0,
        "wand" | "staff" => 1_600.0,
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

/// Bows have no name in the game, but take different times. Two and two take the same: of 102 recorded foes with one of 2 s, 70% shot
/// first from as near as a shortbow reaches, and of 110 with one of 2.4 s, 10% from further than a recurve bow does.
fn bow(time: Option<f32>, number: usize) -> &'static str {
    let is_rare = |percent| number % 100 < percent;
    match time {
        Some(time) if time < 2.2 && is_rare(30) => "flatbow",
        Some(time) if time < 2.2 => "shortbow",
        Some(time) if time > 2.6 => "hornbow",
        _ if is_rare(12) => "longbow",
        _ => "recurve bow",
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

/// As recordings show it, or else what its profession mostly holds. `attribute` is the one that most of its skills have. Foes of the
/// same kind hold different weapons and bows, such as Sickened Guards with an axe or a sword: `number` decides between them.
pub fn of_foe(
    stats: &[&Numbers],
    own: Option<&Numbers>,
    profession: Option<Profession>,
    attribute: Option<&str>,
    number: usize,
    all: &Weapons,
) -> Option<Weapon> {
    let usual = |counts: &BTreeMap<String, u32>| {
        let most = counts.iter().max_by_key(|(_, count)| **count);
        most.and_then(|(value, _)| value.parse::<f32>().ok())
    };
    let time = own.and_then(|it| usual(&it.attack_time));
    let has_bow = own
        .and_then(|it| one_of(&it.weapon, number / 10))
        .is_some_and(|it| it as u32 & 0xff == 1);
    let varied = own
        .filter(|_| has_bow)
        .and_then(|it| one_of(&it.attack_time, number / 100));
    let time = varied.or(time).filter(|time| *time > 0.5);
    // The game adds other bits for what is in the other hand
    let kind = own
        .and_then(|it| one_of(&it.weapon, number / 10))
        .map(|it| it as u32 & 0xff);
    let name = match kind {
        Some(1) => bow(time, number),
        Some(2) => "axe",
        Some(3) => "hammer",
        Some(4) => "daggers",
        Some(5) => "scythe",
        Some(6) => "spear",
        Some(7) => "sword",
        Some(8..=14) => "wand",
        _ => match profession {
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
    // What creatures shoot without a weapon is physical: the hits of Mantid Monitors on minions are not doubled
    if kind.is_some_and(|it| it > 0)
        && let Some(attribute) = attribute
    {
        weapon = weapon.with_attribute(attribute);
    }
    // Without anything in its hands it is 0, and that is often not recorded
    if kind.unwrap_or(0) == 0 {
        weapon.is_held = false;
        let ended = |how| stats.iter().filter_map(move |it| it.attacks.get(how));
        let (hits, criticals) = (ended("hit").sum::<u32>(), ended("critical").sum::<u32>());
        if hits + criticals >= ENOUGH_HITS {
            let is_fighter = criticals as f32 / (hits + criticals) as f32 > CRITICALS_OF_FIGHTERS;
            let attribute = weapon.attribute.take();
            let attribute = attribute.unwrap_or_else(|| OWN_WEAPON.to_owned());
            weapon.attribute = is_fighter.then_some(attribute);
            // So it was with nearly all of 470 recorded shots of such fighters, and the others were as fast as those of wands
            weapon.shot_speed = is_fighter.then_some(SHOTS_OF_CREATURES);
            if is_fighter && profession == Some(Profession::Necromancer) {
                weapon.reach = REACH_OF_OWN_WEAPON_OF_NECROMANCERS;
            }
        }
    }
    Some(weapon)
}

/// What a character holds in its first weapon set. `None` if it is not recorded.
pub fn of_character(worn: &[Worn], ranks: &BTreeMap<String, u32>, all: &Weapons) -> Option<Weapon> {
    let names = [
        ("TYPE_AXE", "axe"),
        ("TYPE_BOW", "recurve bow"),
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
        if !can_use(item, ranks) {
            // https://wiki.guildwars.com/wiki/Requirement: "reduced by approximately two-thirds"
            weapon.damage = (weapon.damage.0 / 3, weapon.damage.1 / 3);
        }
        let of = attribute_of(&item.mods).and_then(skills::attribute_name);
        Some(match of {
            Some(of) => weapon.with_attribute(of),
            None => weapon,
        })
    })
}

/// Armor of the shield, which protects everywhere.
pub fn shield(worn: &[Worn], ranks: &BTreeMap<String, u32>) -> i32 {
    let shield = worn.iter().find(|item| is(item, "TYPE_SHIELD"));
    let Some((item, armor)) = shield.and_then(|it| Some((it, it.shield?))) else {
        return 0;
    };
    // https://wiki.guildwars.com/wiki/Requirement
    if can_use(item, ranks) {
        armor.into()
    } else {
        armor.min(8).into()
    }
}

fn is(item: &Worn, kind: &str) -> bool {
    ITEM_TYPES.id(kind).is_some_and(|it| it.0 == item.kind)
}

fn can_use(item: &Worn, ranks: &BTreeMap<String, u32>) -> bool {
    let of = attribute_of(&item.mods).and_then(skills::attribute_name);
    let rank = of.and_then(|of| ranks.get(of)).copied().unwrap_or(0);
    of.is_none() || rank >= item.needs.into()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::path::Path;

    use super::*;

    fn weapons() -> Weapons {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        gw_record::world::weapons(&home).unwrap()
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
            None,
            50,
            &weapons(),
        )
        .unwrap()
    }

    /// Swords do 15 to 22 and wands 11 to 22: https://wiki.guildwars.com/wiki/Weapon
    #[test]
    fn weapons_do_more_damage_in_hard_mode_but_not_what_creatures_shoot_without_one() {
        let damage = |weapon: Weapon| weapon.in_hard_mode().damage;
        assert_eq!(
            damage(foe(&seen("7", "1.33", (0, 0)), Profession::Warrior)),
            (20, 27)
        );
        let caster = |kind| foe(&seen(kind, "1.75", (60, 1)), Profession::Elementalist);
        assert_eq!(damage(caster("13")), (16, 27));
        assert_eq!(damage(caster("0")), (11, 22));
    }

    #[test]
    fn a_stronger_weapon_does_more_of_both_ends_of_its_damage() {
        let sword = of_foe(&[], None, Some(Profession::Warrior), None, 0, &weapons()).unwrap();
        // 1.5 times 15 to 22
        assert_eq!(sword.stronger(150).damage, (23, 33));
    }

    #[test]
    fn foes_of_a_kind_have_bows_as_often_as_recorded() {
        let mut both = seen("1", "2.025", (0, 0));
        both.attack_time.insert("2.7".to_owned(), 15);
        let ranger = Some(Profession::Ranger);
        let bows = (0..2_000).map(|number| {
            let weapon = of_foe(&[&both], Some(&both), ranger, None, number, &weapons());
            weapon.unwrap().name
        });
        let mut count = BTreeMap::new();
        bows.for_each(|bow| *count.entry(bow).or_insert(0) += 1);
        assert_eq!(
            count,
            [("flatbow", 150), ("shortbow", 350), ("hornbow", 1_500)].into()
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
                None,
                *number,
                &weapons(),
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
        let wand = range::exact::SPELL;
        assert_eq!(reach((60, 1), Profession::Necromancer), wand);
        assert_eq!(reach((21, 14), Profession::Elementalist), wand);
    }

    /// https://wiki.guildwars.com/wiki/Holy_damage
    #[test]
    fn wands_do_the_damage_of_their_attribute() {
        let held = |kind, attribute| {
            let seen = seen(kind, "1.75", (0, 0));
            let monk = Some(Profession::Monk);
            let weapon = of_foe(&[&seen], Some(&seen), monk, Some(attribute), 0, &weapons());
            weapon.unwrap().kind
        };
        assert_eq!(held("10", "Healing Prayers"), DamageKind::Holy);
        assert_eq!(held("10", "Channeling Magic"), DamageKind::Lightning);
        assert_eq!(held("2", "Healing Prayers"), DamageKind::Physical);
        // Without a weapon
        assert_eq!(held("0", "Healing Prayers"), DamageKind::Physical);
    }

    #[test]
    fn a_foe_has_the_weapon_of_the_recordings_and_not_that_of_its_profession() {
        let hammer = foe(&seen("3", "1.75", (0, 0)), Profession::Warrior);
        assert_eq!((hammer.name, hammer.damage), ("hammer", (19, 35)));
        let bow = |time| foe(&seen("513", time, (0, 0)), Profession::Ranger).name;
        assert_eq!(
            [bow("2.025"), bow("2.475"), bow("2.7")],
            ["shortbow", "recurve bow", "hornbow"]
        );
    }

    /// The hits of Kappas and of Mantid Monitors, which both have no weapon.
    #[test]
    fn critical_hits_tell_which_creatures_have_a_rank_with_their_own_weapon() {
        let kappa = foe(&seen("512", "1.75", (406, 43)), Profession::Elementalist);
        assert!(kappa.attribute.is_some());
        let monitor = foe(&seen("512", "1.75", (278, 1)), Profession::Monk);
        assert!(monitor.attribute.is_none());
    }

    /// A shield that needs 9 Tactics, and a spear that needs 8 Spear Mastery. The end of the first mod has the attribute.
    #[test]
    fn weapons_and_shields_are_weak_without_the_ranks_that_they_need() {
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
        let worn = [item(36, 8, "08259827"), item(24, 9, "09269827")];
        let with = |spear, command| {
            let ranks = [("Spear Mastery", spear), ("Command", command)];
            let ranks = ranks.map(|(name, rank)| (name.to_owned(), rank)).into();
            let weapon = of_character(&worn, &ranks, &weapons()).unwrap();
            (weapon.damage, shield(&worn, &ranks))
        };
        assert_eq!(with(8, 9), ((14, 25), 16));
        assert_eq!(with(7, 8), ((4, 8), 8));
    }
}
