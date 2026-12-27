//! What insignias, runes and the parts of weapons do, from the words of the database.
//!
//! Health, energy and the ranks of runes are not here: a recording has them as the game counts them, with everything worn.

use std::collections::{BTreeMap, BTreeSet};

use gw_data::{AttributeId, skills};
use gw_record::Worn;
use gw_record::world::{GivenByUpgrade, Upgrade};
use gw_sim::SimSkill;
use gw_sim::fight::{
    DamageKind, Fighter, LessDamage, MoreArmor, Piece, SkillKind, WeaponUpgrades, While,
};

use super::effects::damage_kind;
use super::words::condition;

/// The numbers of the game for pieces of armor, and what the database calls that part of the body.
// Constants of item types in the original: TYPE_CHEST_ARMOR and so on
pub const PIECES: [(u32, &str, Piece); 5] = [
    (4, "feet", Piece::Feet),
    (7, "chest", Piece::Chest),
    (13, "hands", Piece::Hands),
    (16, "head", Piece::Head),
    (19, "legs", Piece::Legs),
];

/// Of insignias.
const BONUS_ATTRIBUTES: [&str; 5] = [
    "Air Magic",
    "Earth Magic",
    "Fire Magic",
    "Strength",
    "Water Magic",
];

/// So many percent more damage does a customised weapon: https://wiki.guildwars.com/wiki/Customize
const CUSTOMISED: i32 = 20;
/// In the words of the database.
const CORPSES_FASTER: &str = "spells that use corpses are cast 25% faster";
/// The kind of an item that is a staff, and the mod of inscriptions and wrappings for a chance of 10%.
const STAFF: u32 = 26;
const NAMED_FASTER_RECHARGE: &str = "000AA823";
const LONGER_KNOCK_DOWNS: &str = "foes stay knocked down 1 second longer, up to 3 seconds";

/// What everything that somebody wears and holds does together.
#[derive(Default)]
pub struct Gear {
    more_armor: Vec<MoreArmor>,
    less_from: Vec<LessDamage>,
    shorter_conditions: BTreeSet<String>,
    shorter_hexes: u32,
    /// In percent of what it does.
    less_dealt: i32,
    more_at_most: Vec<(While, i32, i32)>,
    corpses_faster: bool,
    longer_knock_downs: bool,
    /// One rank more for skills of an attribute, so many percent of the times.
    lucky: Vec<(String, u32)>,
    weapon: WeaponUpgrades,
    weapon_kind: Option<DamageKind>,
    health_pips: f32,
    energy_pips: f32,
    longer_enchantments: u32,
    /// For skills of an attribute or of all, in percent.
    halves_casting: Vec<(Option<String>, u32)>,
    halves_recharge: Vec<(Option<String>, u32)>,
    /// The upgrades of which something is not simulated, and what.
    pub missing: BTreeSet<(String, String)>,
}

/// What is needed to know about whoever wears it.
pub struct Wearer<'a> {
    pub ranks: &'a BTreeMap<String, u32>,
    /// On the skill bar.
    pub signets: usize,
}

impl Gear {
    pub fn read(worn: &[Worn], upgrades: &BTreeMap<String, Upgrade>, wearer: &Wearer) -> Self {
        let mut gear = Self::default();
        let mut best: Option<&GivenByUpgrade> = None;
        for item in worn {
            // What is held in the hands protects everywhere
            let part = PIECES.iter().find(|(kind, _, _)| *kind == item.kind);
            let piece = part.map(|(_, _, piece)| *piece);
            // Shields and focus items gain nothing from it, and have no damage
            if item.customised && item.damage.is_some() {
                gear.weapon.more_base = CUSTOMISED;
            }
            let mut seen = BTreeSet::new();
            for name in &item.upgrades {
                let Some(upgrade) = upgrades.get(name) else {
                    continue;
                };
                // Several names can stand for the same mods, which are there as often as the item has them
                if !seen.insert(&upgrade.digits) {
                    continue;
                }
                for given in &upgrade.gives {
                    let is_less = given.what == "less_physical_damage" && given.once;
                    if given.what == "armor" {
                        // https://wiki.guildwars.com/wiki/Armor_calculation: of what is held, only inscriptions belong to the core
                        let is_bonus = piece.is_none() && !name.starts_with("INSCRIPTION");
                        let count = times(&item.mods, &upgrade.digits);
                        match more_armor(given, piece, is_bonus, wearer) {
                            Some(more) => {
                                gear.more_armor.extend(std::iter::repeat_n(more, count));
                            }
                            None => gear.misses(name, given),
                        }
                    } else if is_less && name.contains("ABSORPTION") {
                        // Runes protect everywhere, and only the best of a kind counts
                        if best.is_none_or(|it| given.amount > it.amount) {
                            best = Some(given);
                        }
                    } else if is_less {
                        // https://wiki.guildwars.com/wiki/Effect_stacking: insignias only where they are
                        gear.absorb(given, piece, wearer);
                    } else {
                        for _ in 0..times(&item.mods, &upgrade.digits) {
                            gear.add(name, given, item, part, wearer);
                        }
                    }
                }
            }
            let by_staff = faster_recharge_of_staff(item);
            gear.halves_recharge
                .extend(by_staff.map(|chance| (None, chance)));
        }
        if let Some(given) = best {
            gear.absorb(given, None, wearer);
        }
        gear
    }

    fn misses(&mut self, name: &str, given: &GivenByUpgrade) {
        let what = [
            given.text.as_deref(),
            Some(given.what.as_str()),
            given.against.as_deref(),
            given.only_if.as_deref(),
        ];
        let what = what.into_iter().flatten().collect::<Vec<_>>().join(", ");
        self.missing.insert((name.to_owned(), what));
    }

    fn add(
        &mut self,
        name: &str,
        given: &GivenByUpgrade,
        item: &Worn,
        part: Option<&(u32, &str, Piece)>,
        wearer: &Wearer,
    ) {
        let amount = given.amount.unwrap_or(0);
        let chance = given.chance.unwrap_or(100);
        let when = when(given.only_if.as_deref(), wearer);
        match (given.what.as_str(), when) {
            // Recorded as the game counts them
            ("health" | "energy", Some(While::Always)) => {}
            ("health", Some(when)) => self.more_at_most.push((when, amount, 0)),
            ("energy", Some(when)) => self.more_at_most.push((when, 0, amount)),
            ("ranks", _) if given.chance.is_none() => {}
            ("ranks", _) => {
                let lucky = for_skills(given, item, chance).into_iter();
                self.lucky
                    .extend(lucky.filter_map(|(of, chance)| Some((of?, chance))));
            }
            ("less_physical_damage", _) => self.absorb(given, None, wearer),
            ("more_damage_taken", _) => self.less_from.push(LessDamage {
                when: While::Always,
                from: damage_kind(given.of.first().map_or("", String::as_str)),
                piece: part.map(|(_, _, piece)| *piece),
                points: -part.map_or(0, |(_, name, _)| {
                    given.pieces.get(*name).copied().unwrap_or(0)
                }),
                chance: 100,
            }),
            ("shorter_condition", _) => self.shorter_conditions.extend(given.of.iter().cloned()),
            ("longer_condition", _) => {
                let conditions = given.of.iter().filter_map(|it| condition(it));
                self.weapon.longer_conditions.extend(conditions);
            }
            ("shorter_hexes", _) => self.shorter_hexes = self.shorter_hexes.max(amount as u32),
            ("longer_enchantments", _) => self.longer_enchantments = amount as u32,
            ("health_regeneration", _) => self.health_pips += amount as f32,
            ("energy_regeneration", _) => self.energy_pips += amount as f32,
            ("life_stealing", _) => self.weapon.steals_health += amount as u32,
            ("energy_on_hit", _) => self.weapon.gains_energy += amount as u32,
            ("double_adrenaline", _) => self.weapon.doubles_adrenaline = chance,
            ("armor_penetration", _) => self.weapon.pierces = (chance, amount as u32),
            // Of an insignia, for all that it does, and not for each piece again
            ("damage_percent", _) if amount < 0 => self.less_dealt = -amount,
            ("damage_percent", Some(when)) => match given.against.as_deref() {
                None => self.weapon.stronger.push((when, amount)),
                Some("hexed foes") => self.weapon.against_hexed += amount,
                Some(creature) => self.weapon.slays.push((creatures(creature), amount)),
            },
            ("damage_type", _) => self.weapon_kind = given.of.first().map(|it| damage_kind(it)),
            ("faster_casting", _) => self.halves_casting.extend(for_skills(given, item, chance)),
            ("faster_recharge", _) => self.halves_recharge.extend(for_skills(given, item, chance)),
            ("other", _) => match given.text.as_deref() {
                Some(CORPSES_FASTER) => self.corpses_faster = true,
                Some(LONGER_KNOCK_DOWNS) => self.longer_knock_downs = true,
                // Nothing of a fight
                Some("easier to salvage" | "worth more at the merchant") => {}
                _ => self.misses(name, given),
            },
            _ => self.misses(name, given),
        }
    }

    fn absorb(&mut self, given: &GivenByUpgrade, piece: Option<Piece>, wearer: &Wearer) {
        if let Some(when) = when(given.only_if.as_deref(), wearer) {
            self.less_from.push(LessDamage {
                when,
                from: DamageKind::Physical,
                piece,
                points: given.amount.unwrap_or(0),
                chance: given.chance.unwrap_or(100),
            });
        }
    }

    pub fn of_fighter(&self, mut fighter: Fighter) -> Fighter {
        for more in &self.more_armor {
            fighter = fighter.more_armor(more.clone());
        }
        for less in &self.less_from {
            fighter = fighter.less_from(less.clone());
        }
        for condition in self
            .shorter_conditions
            .iter()
            .filter_map(|it| condition(it))
        {
            fighter = fighter.shorter_condition(condition);
        }
        for (when, health, energy) in &self.more_at_most {
            fighter = fighter.more_at_most(*when, *health as u32, *energy as u32);
        }
        if let Some(kind) = self.weapon_kind {
            fighter = fighter.weapon_damage_kind(kind);
        }
        if self.longer_knock_downs {
            fighter = fighter.longer_knock_downs();
        }
        fighter
            .shorter_hexes(self.shorter_hexes)
            .deals(1.0 - self.less_dealt as f32 / 100.0)
            .weapon_upgrades(self.weapon.clone())
            .more_pips(self.health_pips, self.energy_pips)
    }

    /// How often a skill of this attribute works as with one rank more, in percent.
    pub fn luck(&self, attribute: &str) -> u32 {
        let own = self.lucky.iter().filter(|(of, _)| of == attribute);
        own.map(|(_, percent)| percent).sum::<u32>().min(100)
    }

    /// `attribute` is that of the skill.
    pub fn of_skill(
        &self,
        skill: SimSkill,
        kind: SkillKind,
        attribute: Option<&str>,
        uses_corpse: bool,
    ) -> SimSkill {
        // Only spells. https://wiki.guildwars.com/wiki/Halves_casting_time and Halves_skill_recharge
        if !kind.is_spell() {
            return skill;
        }
        let skill = if uses_corpse && self.corpses_faster {
            skill.worn_faster(25)
        } else {
            skill
        };
        let chance = |all: &[(Option<String>, u32)]| {
            let those = all
                .iter()
                .filter(|(of, _)| of.is_none() || of.as_deref() == attribute);
            // Once is enough: more than one at the same time do not make it even shorter
            let fails: f32 = those
                .map(|(_, percent)| 1.0 - *percent as f32 / 100.0)
                .product();
            (100.0 * (1.0 - fails)).round() as u32
        };
        let skill = skill.halves(chance(&self.halves_casting), chance(&self.halves_recharge));
        if kind == SkillKind::Enchantment && self.longer_enchantments > 0 {
            return skill.leaves_longer(self.longer_enchantments);
        }
        skill
    }
}

/// How often an item has these mods. Each has 8 digits.
fn times(mods: &str, digits: &str) -> usize {
    let starts = (0..mods.len()).step_by(8);
    starts
        .filter_map(|start| mods.get(start..))
        .filter(|it| it.starts_with(digits))
        .count()
        .max(1)
}

/// The attribute that has to be that of the skill. `None` in the pair: any skill does.
fn for_skills(given: &GivenByUpgrade, item: &Worn, chance: u32) -> Vec<(Option<String>, u32)> {
    match given.of.first().map(String::as_str) {
        None => vec![(None, chance)],
        Some("attribute of the item") => {
            let of = attribute_of(&item.mods).and_then(skills::attribute_name);
            of.map(|of| (Some(of.to_owned()), chance))
                .into_iter()
                .collect()
        }
        Some(of) => vec![(Some(of.to_owned()), chance)],
    }
}

/// How often a staff halves the recharge of a spell of any attribute, in percent. Staves have it by themselves, with 10 to 20%:
/// https://wiki.guildwars.com/wiki/Staff. The table of upgrades does not know it. The second pair of digits is the chance, as in
/// `STRUCT_MOD_HSR_10` of `gw-data`, which the table knows.
fn faster_recharge_of_staff(item: &Worn) -> Option<u32> {
    let mut starts = (0..item.mods.len()).step_by(8);
    let chance = starts.find_map(|start| {
        let one = item.mods.get(start..start + 8)?;
        let is_own = item.kind == STAFF && one != NAMED_FASTER_RECHARGE;
        one.strip_suffix("A823").filter(|_| is_own)?.get(2..4)
    })?;
    u32::from_str_radix(chance, 16).ok()
}

/// The attribute that an item needs.
// GWA2.au3: GetItemReq, GetItemAttribute
pub fn attribute_of(mods: &str) -> Option<AttributeId> {
    let mut starts = (0..mods.len()).step_by(8);
    let found = starts.find_map(|start| {
        let one = mods.get(start..start + 8)?;
        one.ends_with("9827").then_some(one)
    })?;
    u32::from_str_radix(&found[2..4], 16).ok().map(AttributeId)
}

/// The creatures of the database that a mod means.
fn creatures(of: &str) -> Vec<String> {
    let all: &[&str] = match of {
        // https://wiki.guildwars.com/wiki/Talk:Undead: of ghosts it is only some, and not known which
        "Undead" => &["Skeleton", "Zombie", "Mummy", "Skeleton Zombie"],
        "Dwarves" => &["Dwarf", "Dolyak Dwarf"],
        _ => &[of.strip_suffix('s').unwrap_or(of)],
    };
    all.iter().map(|it| (*it).to_owned()).collect()
}

/// `None` if it never counts here, as with items that are held, which are not simulated.
fn more_armor(
    given: &GivenByUpgrade,
    piece: Option<Piece>,
    is_bonus: bool,
    wearer: &Wearer,
) -> Option<MoreArmor> {
    let elemental = [
        DamageKind::Cold,
        DamageKind::Earth,
        DamageKind::Fire,
        DamageKind::Lightning,
    ];
    let mut from = Vec::new();
    let against = match given.against.as_deref() {
        None => Vec::new(),
        Some("elemental") => elemental.to_vec(),
        Some("physical") => vec![DamageKind::Physical],
        Some(
            kind @ ("cold" | "earth" | "fire" | "lightning" | "blunt" | "piercing" | "slashing"),
        ) => vec![damage_kind(kind)],
        Some(creature) => {
            from = creatures(creature);
            Vec::new()
        }
    };
    let mut points = given.amount?;
    let when = if given.only_if.as_deref() == Some("for each signet on the skill bar") {
        points *= wearer.signets as i32;
        While::Always
    } else {
        when(given.only_if.as_deref(), wearer)?
    };
    Some(MoreArmor {
        when,
        against,
        from,
        piece,
        points,
        is_bonus,
    })
}

fn when(only_if: Option<&str>, wearer: &Wearer) -> Option<While> {
    Some(match only_if {
        None => While::Always,
        Some("while the pet is alive") => While::Pet,
        Some("while enchanted") => While::Enchanted(1),
        Some("while not enchanted") => While::NotEnchanted,
        Some("while hexed") => While::Hexed,
        Some("while attacking") => While::Attacking,
        Some("while using a skill" | "while casting") => While::UsingSkill,
        Some("in a stance") => While::Has(SkillKind::Stance),
        Some("with a preparation") => While::Has(SkillKind::Preparation),
        Some("with a weapon spell") => While::Has(SkillKind::Weapon),
        Some("with a shout, echo or chant") => While::Has(SkillKind::Shout),
        Some("with a condition") => While::Suffering,
        Some("while holding an item") => While::Has(SkillKind::Item),
        Some(other) => {
            let percent = |start: &str| {
                let rest = other.strip_prefix(start)?.strip_suffix("% health")?;
                rest.parse::<u32>().ok()
            };
            if let Some(percent) = percent("below ") {
                return Some(While::HealthBelow(percent));
            }
            if let Some(percent) = percent("above ") {
                return Some(While::HealthAbove(percent));
            }
            let (count, what) = other.strip_prefix("with ")?.split_once(' ')?;
            let count: usize = count.parse().ok()?;
            match what {
                "spirit" | "spirits" => While::Spirits(count),
                "minion" | "minions" => While::Minions(count),
                "enchantment" | "enchantments" => While::Enchanted(count),
                "skill recharging" | "skills recharging" => While::Recharging(count),
                attribute => {
                    let rank = wearer.ranks.get(attribute).copied().unwrap_or(0);
                    // Without that attribute it can never be so
                    if !BONUS_ATTRIBUTES.contains(&attribute) {
                        return None;
                    }
                    if rank as usize >= count {
                        While::Always
                    } else {
                        While::Never
                    }
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn given(what: &str, amount: i32) -> GivenByUpgrade {
        GivenByUpgrade {
            what: what.into(),
            amount: Some(amount),
            ..GivenByUpgrade::default()
        }
    }

    /// Reads items, each with its kind, its mods and one upgrade.
    fn read(items: &[(u32, &str, Vec<GivenByUpgrade>)]) -> Gear {
        let mut upgrades = BTreeMap::new();
        let mut worn = Vec::new();
        for (kind, mods, gives) in items {
            // The same upgrade on several pieces has one name
            let name = format!("{gives:?}");
            let digits = mods.get(..8).unwrap_or_default().to_owned();
            let gives = gives.clone();
            upgrades.insert(name.clone(), Upgrade { digits, gives });
            worn.push(Worn {
                model: 0,
                kind: *kind,
                sets: 0,
                damage: None,
                shield: None,
                needs: 0,
                customised: false,
                upgrades: vec![name],
                mods: (*mods).into(),
            });
        }
        let ranks = BTreeMap::from([("Strength".to_owned(), 13)]);
        let wearer = Wearer {
            ranks: &ranks,
            signets: 3,
        };
        Gear::read(&worn, &upgrades, &wearer)
    }

    fn armor(points: i32, only_if: &str) -> Vec<GivenByUpgrade> {
        let only_if = (!only_if.is_empty()).then(|| only_if.to_owned());
        vec![GivenByUpgrade {
            only_if,
            ..given("armor", points)
        }]
    }

    #[test]
    fn insignias_protect_the_piece_that_they_are_on() {
        let armor = |kind| {
            let gear = read(&[(kind, "0A080821", armor(16, "with 1 spirit"))]);
            let more = &gear.more_armor[0];
            (more.piece, more.points)
        };
        assert_eq!(armor(7), (Some(Piece::Chest), 16));
        assert_eq!(armor(4), (Some(Piece::Feet), 16));
        // A shield or staff protects everywhere
        assert_eq!(armor(24), (None, 16));
    }

    /// https://wiki.guildwars.com/wiki/Armor_calculation. A staff can have both "Defensive" and "of Defense", which are the same mod.
    #[test]
    fn parts_of_weapons_count_with_the_skills_and_inscriptions_do_not() {
        let named = |name: &str, kind, mods: &str| {
            let digits = mods.get(..8).unwrap_or_default().to_owned();
            let gives = armor(5, "");
            let upgrades = BTreeMap::from([(name.to_owned(), Upgrade { digits, gives })]);
            let worn = Worn {
                model: 0,
                kind,
                sets: 0,
                damage: None,
                shield: None,
                needs: 0,
                customised: false,
                upgrades: vec![name.to_owned()],
                mods: mods.to_owned(),
            };
            let wearer = Wearer {
                ranks: &BTreeMap::new(),
                signets: 0,
            };
            let gear = Gear::read(&[worn], &upgrades, &wearer);
            let all = gear.more_armor.iter();
            all.map(|it| it.is_bonus).collect::<Vec<_>>()
        };
        assert_eq!(named("MOD_OF_DEFENSE", 26, "05000821"), [true]);
        assert_eq!(
            named("MOD_OF_DEFENSE", 26, "0500082105000821"),
            [true, true]
        );
        assert_eq!(
            named("INSCRIPTION_FAITH_IS_MY_SHIELD", 24, "05009821"),
            [false]
        );
        assert_eq!(named("INSIGNIA_SURVIVOR", 7, "05000821"), [false]);
    }

    #[test]
    fn insignias_count_only_when_the_words_of_the_wiki_say_so() {
        let all = |only_if| {
            let gear = read(&[(24, "0A080821", armor(5, only_if))]);
            gear.more_armor.first().map(|it| (it.when, it.points))
        };
        assert_eq!(all(""), Some((While::Always, 5)));
        assert_eq!(
            all("with 5 skills recharging"),
            Some((While::Recharging(5), 5))
        );
        assert_eq!(all("with 3 spirits"), Some((While::Spirits(3), 5)));
        assert_eq!(all("below 40% health"), Some((While::HealthBelow(40), 5)));
        assert_eq!(all("above 50% health"), Some((While::HealthAbove(50), 5)));
        assert_eq!(all("in a stance"), Some((While::Has(SkillKind::Stance), 5)));
        assert_eq!(
            all("for each signet on the skill bar"),
            Some((While::Always, 15))
        );
        // Of a warrior with rank 13
        assert_eq!(all("with 13 Strength"), Some((While::Always, 5)));
        assert_eq!(all("with 14 Strength"), Some((While::Never, 5)));
    }

    /// All conditions that the database has for armor are known, except those that say who attacks.
    #[test]
    fn every_insignia_of_the_database_is_simulated() {
        let home = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let upgrades = gw_record::world::upgrades(&home).unwrap_or_default();
        assert!(upgrades.len() > 300, "{}", upgrades.len());
        let ranks = BTreeMap::from([("Strength".to_owned(), 16)]);
        let wearer = Wearer {
            ranks: &ranks,
            signets: 1,
        };
        let given = upgrades.values().flat_map(|it| &it.gives);
        let armor = given.filter(|it| it.what == "armor" && it.amount.is_some());
        let unknown: BTreeSet<_> = armor
            .filter_map(|it| it.only_if.as_deref())
            .filter(|it| when(Some(it), &wearer).is_none())
            .filter(|it| *it != "for each signet on the skill bar")
            .collect();
        assert_eq!(unknown, BTreeSet::new());
    }

    #[test]
    fn slaying_mods_go_by_the_creature_and_not_for_its_neighbours() {
        assert_eq!(creatures("Demons"), ["Demon"]);
        assert_eq!(creatures("Dwarves"), ["Dwarf", "Dolyak Dwarf"]);
        assert_eq!(creatures("Tengu"), ["Tengu"]);
        assert!(creatures("Undead").contains(&"Zombie".to_owned()));
    }

    #[test]
    fn insignias_that_do_not_add_up_count_once() {
        let once = |what, amount| GivenByUpgrade {
            once: true,
            ..given(what, amount)
        };
        let knights = |kind| (kind, "0A080821", vec![once("less_physical_damage", 3)]);
        let gear = read(&[knights(7), knights(19), knights(4)]);
        let points: Vec<_> = gear
            .less_from
            .iter()
            .map(|it| (it.piece, it.points))
            .collect();
        // Each hit strikes only one of them
        let pieces = [Piece::Chest, Piece::Legs, Piece::Feet];
        assert_eq!(points, pieces.map(|it| (Some(it), 3)));
        // Lieutenant's
        let both = || vec![given("damage_percent", -5), given("shorter_hexes", 20)];
        let gear = read(&[(7, "0A080821", both()), (19, "0A080821", both())]);
        assert_eq!((gear.less_dealt, gear.shorter_hexes), (5, 20));
    }

    /// https://wiki.guildwars.com/wiki/Customize: 20% for weapons, and nothing for shields or armor
    #[test]
    fn only_customised_weapons_do_more_damage() {
        let more = |kind, damage, customised| {
            let item = Worn {
                model: 0,
                kind,
                sets: 0,
                damage,
                shield: None,
                needs: 0,
                customised,
                upgrades: Vec::new(),
                mods: String::new(),
            };
            let wearer = Wearer {
                ranks: &BTreeMap::new(),
                signets: 0,
            };
            let gear = Gear::read(&[item], &BTreeMap::new(), &wearer);
            gear.weapon.more_base
        };
        assert_eq!(more(27, Some((15, 22)), true), 20);
        assert_eq!(more(27, Some((15, 22)), false), 0);
        assert_eq!(more(24, None, true), 0);
    }

    /// Tormentor's: 6 more on the chest, and 4 on the legs.
    #[test]
    fn insignias_can_be_different_on_each_piece() {
        let more = GivenByUpgrade {
            amount: None,
            of: vec!["holy".into()],
            pieces: [("chest", 6), ("legs", 4)]
                .map(|(part, it)| (part.to_owned(), it))
                .into(),
            ..given("more_damage_taken", 0)
        };
        let gear = read(&[
            (7, "0A080821", vec![more.clone()]),
            (19, "0A080821", vec![more]),
        ]);
        let taken: Vec<_> = gear
            .less_from
            .iter()
            .map(|it| (it.from, it.points, it.piece))
            .collect();
        assert_eq!(
            taken,
            [
                (DamageKind::Holy, -6, Some(Piece::Chest)),
                (DamageKind::Holy, -4, Some(Piece::Legs))
            ]
        );
    }

    #[test]
    fn all_upgrades_of_the_database_do_something() {
        let home = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let upgrades = gw_record::world::upgrades(&home).unwrap_or_default();
        let mut left = BTreeSet::new();
        for (name, upgrade) in &upgrades {
            for given in &upgrade.gives {
                let gear = read(&[(24, "0C029827", vec![given.clone()])]);
                let whats = gear
                    .missing
                    .into_iter()
                    .map(|(_, what)| (name.clone(), what));
                left.extend(whats.map(|(_, what)| what));
            }
        }
        assert_eq!(left, BTreeSet::new());
    }

    /// The staff of a hero: Domination Magic, twice a chance of 20% for half the casting time.
    #[test]
    fn faster_casting_counts_for_each_time_that_it_is_on_an_item_and_only_for_its_attribute() {
        let faster = GivenByUpgrade {
            chance: Some(20),
            of: vec!["attribute of the item".into()],
            ..given("faster_casting", 0)
        };
        let gear = read(&[(
            26,
            "0014082800140828 0C029827".replace(' ', "").as_str(),
            vec![faster],
        )]);
        let of = Some("Domination Magic".to_owned());
        assert_eq!(gear.halves_casting, [(of.clone(), 20), (of, 20)]);
    }

    /// The staff of the player in the recordings, and one of an Afflicted Mesmer. What the table knows does not count twice.
    #[test]
    fn a_staff_halves_the_recharge_of_all_spells_by_itself() {
        let halves = |kind, mods: &str| read(&[(kind, mods, vec![])]).halves_recharge;
        let staff = "0114A8230A229827000BB82406009826";
        assert_eq!(halves(26, staff), [(None, 20)]);
        assert_eq!(halves(26, "0111A823090198270006B824"), [(None, 17)]);
        assert_eq!(halves(26, "0A229827000BB82406009826"), []);
        let named = GivenByUpgrade {
            chance: Some(10),
            ..given("faster_recharge", 0)
        };
        let gear = read(&[(26, "000AA8230114A823", vec![named])]);
        assert_eq!(gear.halves_recharge, [(None, 10), (None, 20)]);
    }

    /// Rune of Clarity
    #[test]
    fn runes_that_shorten_conditions_do_not_add_up() {
        let clarity = GivenByUpgrade {
            of: vec!["Blind".into(), "Weakness".into()],
            ..given("shorter_condition", 20)
        };
        let gear = read(&[
            (4, "11111111", vec![clarity.clone()]),
            (7, "11111111", vec![clarity]),
        ]);
        assert_eq!(gear.shorter_conditions.len(), 2);
    }

    #[test]
    fn what_is_not_simulated_is_named() {
        let slaying = GivenByUpgrade {
            text: Some("foes stay knocked down longer".into()),
            ..given("other", 0)
        };
        let gear = read(&[(26, "11111111", vec![slaying, given("health", 30)])]);
        let missing: Vec<_> = gear.missing.iter().map(|(_, what)| what.as_str()).collect();
        assert_eq!(missing, ["foes stay knocked down longer, other"]);
    }
}
