//! What is needed to fight by the rules of the game: armor, energy, hexes, conditions, interrupts and spirits.
//!
//! Whoever has a [`Fighter`] does, and its skills do what their [`Deed`]s say. All others fight in the simple way of the rest of
//! this crate, so that tests stay easy to follow. The numbers come from outside, such as from the database of the wiki.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use gw_core::{ModelId, Position, math, range};

use crate::ms;
use crate::summons::CalledAlly;

/// How somebody fights. What it starts with is that of a creature without anything special.
#[derive(Clone, Debug)]
pub struct Fighter {
    pub(crate) level: u32,
    pub(crate) armor: i32,
    pub(crate) armor_against: Vec<(DamageKind, i32)>,
    pub(crate) weapon: (u32, u32),
    pub(crate) weapon_harder: Option<(u32, u32)>,
    pub(crate) criticals_vary: bool,
    /// The kind of weapon that it holds, by the numbers that skills have for the one they need. 0 for one that no attack skill needs, and
    /// `None` if it may use all of them.
    pub(crate) holds: Option<u32>,
    pub(crate) weapon_kind: DamageKind,
    pub(crate) attack_time: Duration,
    pub(crate) speed: f32,
    pub(crate) energy: Option<u32>,
    pub(crate) energy_pips: f32,
    pub(crate) energy_of_weapon: i32,
    pub(crate) health_pips: f32,
    pub(crate) less_damage: u32,
    pub(crate) shell: u32,
    pub(crate) explodes: Option<(u32, f32)>,
    pub(crate) attacks_faster: u32,
    pub(crate) moves_faster: u32,
    pub(crate) casts_in: f32,
    pub(crate) faster_casts: f32,
    pub(crate) recharges_in: f32,
    pub(crate) deals: f32,
    pub(crate) spirits_stronger: u32,
    pub(crate) strike_level: Option<u32>,
    pub(crate) pierces: u32,
    pub(crate) ignores: u32,
    /// That of the weapon it holds. Wands and staves have none.
    pub(crate) weapon_attribute: Option<String>,
    pub(crate) criticals: u32,
    pub(crate) beast_mastery: Option<u32>,
    pub(crate) slow_attack: Option<SlowAttack>,
    pub(crate) critical_factor: f32,
    pub(crate) avoids_criticals: u32,
    pub(crate) weapon_pierces: u32,
    pub(crate) shot_speed: Option<f32>,
    pub(crate) reach_goes_by_height: bool,
    pub(crate) strikes_twice: u32,
    pub(crate) strikes_more: usize,
    pub(crate) critical_energy: u32,
    pub(crate) energy_of_dead: u32,
    pub(crate) more_armor: Vec<MoreArmor>,
    pub(crate) lent_armor: i32,
    pub(crate) stored_energy: u32,
    pub(crate) less_from: Vec<LessDamage>,
    pub(crate) creature: Option<String>,
    pub(crate) more_health: Vec<(While, u32)>,
    pub(crate) more_energy: Vec<(While, u32)>,
    pub(crate) shorter_conditions: Vec<Condition>,
    pub(crate) shorter_hexes: u32,
    pub(crate) longer_knock_downs: bool,
    pub(crate) upgrades: WeaponUpgrades,
    pub(crate) pet: Option<Box<Minion>>,
    pub(crate) always: Vec<(gw_core::SkillId, Stay)>,
    pub(crate) ranks: BTreeMap<String, u32>,
    pub(crate) fixed_ranks: BTreeMap<String, u32>,
    pub(crate) long_casts_in: Option<(Duration, f32)>,
    pub(crate) infused: u32,
    pub(crate) needs: Vec<Needs>,
    pub(crate) needs_rest: bool,
    pub(crate) name: Option<String>,
}

/// Something that it holds, and the rank that this needs. Whoever has fewer can hold it all the same.
// https://wiki.guildwars.com/wiki/Requirement
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Needs {
    pub attribute: String,
    pub rank: u32,
    pub unmet: Unmet,
}

/// What it is worth without that rank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unmet {
    /// The damage of the weapon divided by this. Whatever is added to a hit stays.
    WeakerWeapon(u32),
    /// So many points less than the armor that it is set to.
    LessArmor(u32),
    /// So many points less energy. `is_counted`: they are left out already in the energy that it is set to.
    LessEnergy { points: u32, is_counted: bool },
}

/// A piece of armor. Each hit strikes one, and only what is on that one counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Head,
    Chest,
    Hands,
    Legs,
    Feet,
}

impl Piece {
    /// For a `roll` from 0 to 1. The chest is struck three times of eight, the legs twice, and the others once each.
    // https://wiki.guildwars.com/wiki/Damage_calculation#Hit_locations and body_part in world.db
    pub(crate) fn struck(roll: f32) -> Self {
        match roll * 8.0 {
            ..3.0 => Self::Chest,
            ..5.0 => Self::Legs,
            ..6.0 => Self::Feet,
            ..7.0 => Self::Hands,
            _ => Self::Head,
        }
    }
}

/// Armor that only counts at times, as that of most insignias.
#[derive(Clone, Debug, PartialEq)]
pub struct MoreArmor {
    pub when: While,
    /// Only against these kinds of damage. Empty: against all.
    pub against: Vec<DamageKind>,
    /// Only against such creatures, for example `Charr`. Empty: against all.
    pub from: Vec<String>,
    /// Only for hits that strike this one. `None`: for all.
    pub piece: Option<Piece>,
    pub points: i32,
    /// It counts together with what skills and consumables give, and all of that has a limit.
    pub is_bonus: bool,
}

/// What is added to somebody's own armor.
// https://wiki.guildwars.com/wiki/Armor_calculation
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct AddedArmor {
    pub core: i32,
    /// All together, and the most that one of them gives.
    pub bonus: i32,
    pub most: i32,
}

/// Takes something off each hit, as runes of absorption do.
#[derive(Clone, Debug, PartialEq)]
pub struct LessDamage {
    pub when: While,
    /// Only from this kind of damage.
    pub from: DamageKind,
    /// Only for hits that strike this one. `None`: for all.
    pub piece: Option<Piece>,
    /// Below 0 it is more damage instead.
    pub points: i32,
    /// In percent, how often it works.
    pub chance: u32,
}

/// What upgrades of a weapon add to its attacks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WeaponUpgrades {
    /// So many percent more base damage, because it is customised. The rest is on top of it.
    pub more_base: i32,
    /// So many percent more damage while something is so.
    pub stronger: Vec<(While, i32)>,
    /// The same against such creatures.
    pub slays: Vec<(Vec<String>, i32)>,
    /// And against somebody with a hex.
    pub against_hexed: i32,
    pub steals_health: u32,
    pub gains_energy: u32,
    /// So many percent of the attacks count so many percent of the armor less.
    pub pierces: (u32, u32),
    /// So many percent of the hits give twice the adrenaline.
    pub doubles_adrenaline: u32,
    /// These last 33% longer on others. Twice is no better than once.
    pub longer_conditions: Vec<Condition>,
}

/// With a number, it has to be at least so many.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum While {
    Always,
    Never,
    Enchanted(usize),
    NotEnchanted,
    Hexed,
    /// It has any condition.
    Suffering,
    /// It has a stance, weapon spell, preparation, or a shout or chant on it.
    Has(SkillKind),
    /// It has a shout, echo or chant on it.
    HasHeard,
    Attacking,
    UsingSkill,
    /// Of its own.
    Spirits(usize),
    Minions(usize),
    /// It has a pet, and that is alive.
    Pet,
    /// So many of its skills are recharging.
    Recharging(usize),
    /// Less than so many percent of its health are left.
    HealthBelow(u32),
    HealthAbove(u32),
    Moving,
    Standing,
    Overcast,
    /// It has no stance, weapon spell and so on.
    Without(SkillKind),
    NotOvercast,
    HexedOrSuffering,
    Suffers(Condition),
    NeitherHexedNorEnchanted,
    EnergyBelow(u32),
    /// Fewer than so many own ones.
    MinionsBelow(usize),
    Down,
    /// At least so many hexes,
    Hexes(usize),
    /// or fewer.
    HexesBelow(usize),
    /// It has drunk alcohol, and that still shows.
    Drunk,
    Sober,
    /// It has killed so many.
    HasKilled(u32),
}

// https://wiki.guildwars.com/wiki/Damage_type
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamageKind {
    /// Of an attack: nobody knows which of the next three. Of what is for a kind of damage: for all three.
    Physical,
    Blunt,
    Piercing,
    Slashing,
    Cold,
    Earth,
    Fire,
    Lightning,
    Holy,
    /// Such as chaos and dark damage. Armor protects from it all the same.
    Other,
}

/// An attack skill that a pet uses by itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SlowAttack {
    pub after: u32,
    pub skill: gw_core::SkillId,
    pub time: Duration,
}

impl DamageKind {
    pub const ELEMENTS: [Self; 4] = [Self::Cold, Self::Earth, Self::Fire, Self::Lightning];

    pub fn is_physical(self) -> bool {
        matches!(
            self,
            Self::Physical | Self::Blunt | Self::Piercing | Self::Slashing
        )
    }

    /// Whether what is for this kind is for the other too.
    pub fn covers(self, other: Self) -> bool {
        self == other || (self == Self::Physical && other.is_physical())
    }
}

impl Fighter {
    pub fn new(level: u32) -> Self {
        Self {
            level,
            armor: 3 * level as i32,
            armor_against: Vec::new(),
            weapon: (11, 22),
            weapon_harder: None,
            criticals_vary: false,
            holds: None,
            weapon_kind: DamageKind::Physical,
            attack_time: ms(1_750),
            speed: 288.0,
            energy: None,
            energy_pips: 4.0,
            energy_of_weapon: 0,
            health_pips: 0.0,
            less_damage: 0,
            shell: 0,
            explodes: None,
            attacks_faster: 0,
            moves_faster: 0,
            casts_in: 1.0,
            faster_casts: 1.0,
            recharges_in: 1.0,
            deals: 1.0,
            spirits_stronger: 0,
            strike_level: None,
            pierces: 0,
            ignores: 0,
            weapon_attribute: None,
            criticals: 0,
            beast_mastery: None,
            slow_attack: None,
            critical_factor: std::f32::consts::SQRT_2,
            avoids_criticals: 0,
            weapon_pierces: 0,
            shot_speed: None,
            reach_goes_by_height: false,
            strikes_twice: 0,
            strikes_more: 0,
            critical_energy: 0,
            energy_of_dead: 0,
            more_armor: Vec::new(),
            less_from: Vec::new(),
            creature: None,
            more_health: Vec::new(),
            more_energy: Vec::new(),
            lent_armor: 0,
            stored_energy: 0,
            shorter_conditions: Vec::new(),
            shorter_hexes: 0,
            longer_knock_downs: false,
            upgrades: WeaponUpgrades::default(),
            pet: None,
            always: Vec::new(),
            ranks: BTreeMap::new(),
            fixed_ranks: BTreeMap::new(),
            long_casts_in: None,
            infused: 0,
            needs: Vec::new(),
            needs_rest: false,
            name: None,
        }
    }

    /// This skill is always in effect. Nobody uses it, and nobody can remove it.
    pub fn always(mut self, skill: gw_core::SkillId, stay: Stay) -> Self {
        self.always.push((skill, stay));
        self
    }

    /// It fights beside this one from the start.
    pub fn pet(mut self, pet: Minion) -> Self {
        self.pet = Some(Box::new(pet));
        self
    }

    /// Against everything, if there is nothing else for a kind of damage.
    pub fn armor(mut self, points: i32) -> Self {
        self.armor = points;
        self
    }

    pub fn armor_against(mut self, kind: DamageKind, points: i32) -> Self {
        self.armor_against.push((kind, points));
        self
    }

    /// Lowest and highest damage of its attacks, and how long one takes.
    pub fn weapon(mut self, damage: (u32, u32), kind: DamageKind, time: Duration) -> Self {
        (self.weapon, self.weapon_kind, self.attack_time) = (damage, kind, time);
        self
    }

    /// Weapons of foes in hard mode: whatever is less than `least` becomes any whole number from `least` to `most`. Critical hits stay
    /// as they are. Both are 5 more than the best weapon of the type does, even if this one does less.
    // https://wiki.guildwars.com/wiki/User:Praise/Hostile_NPC_Damage
    pub fn weapon_harder(mut self, least: u32, most: u32) -> Self {
        self.weapon_harder = Some((least, most));
        self
    }

    /// It can only use the attack skills for this kind of weapon.
    // https://wiki.guildwars.com/wiki/Attack_skill: they "require the attacker to be wielding a specific kind of weapon". "Many monsters can
    // ignore the weapon restrictions"
    pub fn holds(mut self, weapon: u32) -> Self {
        self.holds = Some(weapon);
        self
    }

    /// Critical hits do more than any other hit with the same luck would, instead of more than the highest damage.
    pub fn criticals_vary(mut self) -> Self {
        self.criticals_vary = true;
        self
    }

    /// Base damage of a hit, before a critical one is made stronger.
    pub(crate) fn rolls(&self, dice: &mut Dice) -> f32 {
        let first = dice.between(self.weapon);
        match self.weapon_harder {
            // Both ends are as likely as the numbers between them
            Some((least, most)) if first < least as f32 => {
                dice.between((least, most + 1)).floor().min(most as f32)
            }
            _ => first,
        }
    }

    /// Way per second.
    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }

    /// The most energy of a foe. That of a character is in [`crate::Character::energy`].
    pub fn energy(mut self, points: u32) -> Self {
        self.energy = Some(points);
        self
    }

    /// So much of its maximum energy comes from what is in its hands. It is gone while it holds something else, such as ashes. Some
    /// weapons take energy instead.
    pub fn energy_of_weapon(mut self, points: i32) -> Self {
        self.energy_of_weapon = points;
        self
    }

    /// Arrows of energy, a third of a point per second each.
    pub fn energy_pips(mut self, pips: f32) -> Self {
        self.energy_pips = pips;
        self
    }

    /// Arrows of health that it always has, 2 points per second each.
    pub fn health_pips(mut self, pips: f32) -> Self {
        self.health_pips = pips;
        self
    }

    /// Takes so much less from all damage, but not from what is stolen or lost.
    pub fn less_damage(mut self, points: u32) -> Self {
        self.less_damage = points;
        self
    }

    /// Takes so much less from each hit, but at least 1. Only stolen and lost health is not made less.
    pub fn shell(mut self, points: u32) -> Self {
        self.shell = points;
        self
    }

    /// When it dies, everybody on the other side who is this close to it takes so much damage, whatever their armor.
    pub fn explodes(mut self, points: u32, range: f32) -> Self {
        self.explodes = Some((points, range));
        self
    }

    /// In percent.
    pub fn attacks_faster(mut self, percent: u32) -> Self {
        self.attacks_faster = percent;
        self
    }

    /// In percent. It counts with the skills that make faster, so that together they do not get beyond the limit.
    pub fn moves_faster(mut self, percent: u32) -> Self {
        self.moves_faster = percent;
        self
    }

    /// The rank of an attribute. Skills with [`crate::SimSkill::at_ranks`] go by it when it changes.
    pub fn rank(mut self, attribute: &str, rank: u32) -> Self {
        self.ranks.insert(attribute.to_owned(), rank);
        self
    }

    /// That of a title, or whatever else no skill can change.
    pub fn fixed_rank(mut self, name: &str, rank: u32) -> Self {
        self.fixed_ranks.insert(name.to_owned(), rank);
        self
    }

    /// It holds something that needs this rank, which can change during a fight.
    pub fn needs(mut self, attribute: &str, rank: u32, unmet: Unmet) -> Self {
        self.needs.push(Needs {
            attribute: attribute.to_owned(),
            rank,
            unmet,
        });
        self
    }

    /// So many of its five pieces of armor are infused.
    pub fn infused(mut self, pieces: u32) -> Self {
        self.infused = pieces;
        self
    }

    /// Some skills are for a single one, which they name like a kind of creature.
    pub fn name(mut self, name: &str) -> Self {
        self.name = Some(name.to_owned());
        self
    }

    /// Nothing kills it before it was put to rest, see [`Does::PutToRest`], as Dhuum.
    pub fn needs_rest(mut self) -> Self {
        self.needs_rest = true;
        self
    }

    /// Skills that take at least so long take this part of it, instead of that of all others.
    pub fn long_casts_in(mut self, from: Duration, part: f32) -> Self {
        self.long_casts_in = Some((from, part));
        self
    }

    /// The part of the usual time that casting takes for what it wears and has eaten. Together with its skills that is not less than
    /// 75%: https://wiki.guildwars.com/wiki/Activation_time
    pub fn faster_casts(mut self, part: f32) -> Self {
        self.faster_casts = part;
        self
    }

    /// The part of the usual time that casting takes, which has no limit.
    pub fn casts_in(mut self, part: f32) -> Self {
        self.casts_in = part;
        self
    }

    pub fn recharges_in(mut self, part: f32) -> Self {
        self.recharges_in = part;
        self
    }

    /// All its damage is multiplied with this. Bosses hit harder than others.
    pub fn deals(mut self, times: f32) -> Self {
        self.deals = times;
        self
    }

    /// Its spirits have so many percent more health.
    pub fn spirits_stronger(mut self, percent: u32) -> Self {
        self.spirits_stronger = percent;
        self
    }

    /// How strong its attacks are against armor, whatever its rank and its level.
    pub fn strike_level(mut self, points: u32) -> Self {
        self.strike_level = Some(points);
        self
    }

    /// Its attack skills count so many percent of the armor less.
    pub fn pierces(mut self, percent: u32) -> Self {
        self.pierces = percent;
        self
    }

    /// All its attacks count so many points of the armor less, but its spells do not.
    pub fn ignores_armor(mut self, points: u32) -> Self {
        self.ignores = points;
        self
    }

    /// Its rank with the weapon it holds, and not for wands and staves. It makes attacks stronger against armor and more often
    /// critical, and heroes take whoever has it for somebody who fights with weapons.
    pub fn weapon_rank(mut self, attribute: &str, rank: u32) -> Self {
        self.weapon_attribute = Some(attribute.to_owned());
        self.rank(attribute, rank)
    }

    /// So many percent of its attacks are critical besides those for its level and its weapon, as with Critical Strikes. Each
    /// critical hit gives it this much energy.
    pub fn criticals(mut self, percent: u32, energy: u32) -> Self {
        (self.criticals, self.critical_energy) = (percent, energy);
        self
    }

    /// It is a pet, and its master has this rank of Beast Mastery. It makes attacks stronger against armor as the rank of a weapon does,
    /// and so many percent of them are critical, whatever the levels are.
    // https://wiki.guildwars.com/wiki/Critical_hit: "For animal companions, the owner's Beast Mastery rank is the only factor"
    // https://wiki.guildwars.com/wiki/User:Praise/Pet_Damage measured the damage for all ranks. Of that with 12, it was 36% with none, 50%
    // with 4 and 107% with 14, as 5 and 2 points of a strike level for each rank make it. With 16 it was 110%, and not 115%
    pub fn beast_mastery(mut self, rank: u32) -> Self {
        self.beast_mastery = Some(rank);
        self
    }

    /// Each time after so many attacks, this skill takes the place of the next one.
    pub fn slow_attack(mut self, after: u32, skill: gw_core::SkillId, time: Duration) -> Self {
        self.slow_attack = Some(SlowAttack { after, skill, time });
        self
    }

    /// What the highest damage of its weapon is multiplied with in a critical hit.
    pub fn critical_factor(mut self, times: f32) -> Self {
        self.critical_factor = times;
        self
    }

    /// All attacks with its weapon count so many percent of the armor less, as those of a hornbow.
    pub fn weapon_pierces(mut self, percent: u32) -> Self {
        self.weapon_pierces = percent;
        self
    }

    /// Way per second of what its weapon shoots. That of wands and staves if not set.
    pub fn shot_speed(mut self, speed: f32) -> Self {
        self.shot_speed = Some(speed);
        self
    }

    /// Its shots fly farther from above, and less far from below, as with everything but wands and staves.
    pub fn shoots_farther_from_above(mut self) -> Self {
        self.reach_goes_by_height = true;
        self
    }

    /// So many percent of its attacks without a skill strike twice, as with daggers.
    pub fn strikes_twice(mut self, percent: u32) -> Self {
        self.strikes_twice = percent;
        self
    }

    /// Each attack strikes so many others in front of it too, as with a scythe.
    pub fn strikes_more(mut self, others: usize) -> Self {
        self.strikes_more = others;
        self
    }

    /// So many percent of the critical hits on it are normal ones instead.
    pub fn avoids_criticals(mut self, percent: u32) -> Self {
        self.avoids_criticals = percent;
        self
    }

    /// Energy when somebody nearby dies, but only for three in 15 seconds.
    pub fn energy_of_dead(mut self, points: u32) -> Self {
        self.energy_of_dead = points;
        self
    }

    /// Can be called several times. All of it is added.
    pub fn more_armor(mut self, more: MoreArmor) -> Self {
        self.more_armor.push(more);
        self
    }

    /// Armor from something it does not wear, such as consumables. It counts together with that of skills, which has a limit.
    // https://wiki.guildwars.com/wiki/Armor_calculation
    pub fn lent_armor(mut self, points: i32) -> Self {
        self.lent_armor = points;
        self
    }

    /// Energy from Energy Storage. That is already in its own energy, but it changes with morale, unlike that of equipment.
    // https://wiki.guildwars.com/wiki/Talk:Morale_Boost
    pub fn stored_energy(mut self, points: u32) -> Self {
        self.stored_energy = points;
        self
    }

    /// What it is, for example `Charr`.
    pub fn creature(mut self, creature: &str) -> Self {
        self.creature = Some(creature.to_owned());
        self
    }

    /// More health and energy at most, as long as something is so. Can be called several times.
    pub fn more_at_most(mut self, when: While, health: u32, energy: u32) -> Self {
        self.more_health.push((when, health));
        self.more_energy.push((when, energy));
        self
    }

    /// Can be called several times.
    pub fn less_from(mut self, less: LessDamage) -> Self {
        self.less_from.push(less);
        self
    }

    /// This condition stays on it 20% shorter. Twice is no better than once.
    pub fn shorter_condition(mut self, condition: Condition) -> Self {
        self.shorter_conditions.push(condition);
        self
    }

    /// In percent.
    pub fn shorter_hexes(mut self, percent: u32) -> Self {
        self.shorter_hexes = percent.min(100);
        self
    }

    /// Whoever it knocks down lies there for a second longer, but not for more than three because of that.
    // https://wiki.guildwars.com/wiki/Stonefist_Insignia
    pub fn longer_knock_downs(mut self) -> Self {
        self.longer_knock_downs = true;
        self
    }

    /// Of its attacks.
    pub fn weapon_damage_kind(mut self, kind: DamageKind) -> Self {
        self.weapon_kind = kind;
        self
    }

    /// Arrows of health and of energy besides those that it has.
    pub fn more_pips(mut self, health: f32, energy: f32) -> Self {
        self.health_pips += health;
        self.energy_pips += energy;
        self
    }

    pub fn weapon_upgrades(mut self, upgrades: WeaponUpgrades) -> Self {
        self.upgrades = upgrades;
        self
    }

    /// 5 for each rank up to a limit, and 2 for each above. The limit is half of the level and 2, so 12 at level 20. Wands, staves
    /// and skills have 3 for each level.
    // https://wiki.guildwars.com/wiki/Damage_calculation
    pub(crate) fn strength(&self, rank: Option<u32>) -> f32 {
        if let Some(strength) = self.strike_level {
            return strength as f32;
        }
        let Some(rank) = rank.map(|rank| rank as f32) else {
            return 3.0 * self.level as f32;
        };
        let limit = (self.level as f32 + 4.0) / 2.0;
        5.0 * rank.min(limit) + 2.0 * (rank - limit).max(0.0)
    }

    /// The part of its attacks on somebody of this level that are critical, without what skills add. `more` is that of Critical
    /// Strikes, in percent.
    // https://wiki.guildwars.com/wiki/Critical_hit has no numbers but a link to the talk page of the developer Isaiah Cartwright, who
    // gave this formula there. 10,050 recorded attacks agree: with wands and staves 0 to 1% at levels 20 to 23, and 29% of a warrior
    // of level 24 with about 15 ranks.
    pub(crate) fn part_critical(&self, rank: Option<u32>, level: u32, more: u32) -> f32 {
        let rank = rank.unwrap_or(0) as f32;
        if self.beast_mastery.is_some() {
            return rank / 100.0;
        }
        let own = self.level as f32;
        let power =
            8.0 * own - 15.0 * level as f32 + 4.0 * rank + 6.0 * rank.min((own + 4.0) / 2.0)
                - 100.0;
        let misses = (1.0 - rank / 100.0) * (1.0 - 1.0 / (1.0 + math::powf(2.0, -power / 30.0)));
        1.0 - misses * (1.0 - more.min(100) as f32 / 100.0)
    }

    /// Its own armor against this kind of damage, without skills.
    pub fn armor_of(&self, kind: DamageKind) -> i32 {
        let all = &self.armor_against;
        let against = all.iter().find(|(it, _)| *it == kind);
        let against = against.or(all.iter().find(|(it, _)| it.covers(kind)));
        against.map_or(self.armor, |(_, points)| *points)
    }
}

/// What can remove, interrupt or change a skill.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SkillKind {
    #[default]
    Other,
    Spell,
    Hex,
    Enchantment,
    Weapon,
    /// Lasts as long as its user holds the item that it makes.
    Item,
    Signet,
    Attack,
    /// Waits on the pet for its next attack. A second one takes the place of the first.
    PetAttack,
    Ritual,
    Stance,
    Preparation,
    Glyph,
    /// Or a chant.
    Shout,
    /// It is neither a shout nor a chant: https://wiki.guildwars.com/wiki/Echo_(skill_type). The recorded Enduring Harmony of a hero under
    /// Vocal Was Sogolon lasted its usual 23 s.
    Echo,
    Trap,
    Well,
    Ward,
}

impl SkillKind {
    /// Shouts, chants and echoes.
    pub fn is_heard(self) -> bool {
        matches!(self, Self::Shout | Self::Echo)
    }

    /// Nobody has two of them at the same time.
    // https://wiki.guildwars.com/wiki/Effect_stacking
    pub fn is_only_one(self) -> bool {
        matches!(
            self,
            Self::Weapon
                | Self::Item
                | Self::Stance
                | Self::Preparation
                | Self::PetAttack
                | Self::Glyph
        )
    }

    /// Hexes, enchantments and weapon spells are spells too.
    pub fn is_spell(self) -> bool {
        matches!(
            self,
            Self::Spell
                | Self::Hex
                | Self::Enchantment
                | Self::Weapon
                | Self::Item
                | Self::Well
                | Self::Ward
        )
    }
}

/// Some of the skills of somebody.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    All,
    Spells,
    Kind(SkillKind),
    NotKind(SkillKind),
    /// Of this attribute.
    Of(&'static str),
    /// Costs no adrenaline.
    NotAdrenal,
    Adrenal,
    /// Of this attribute, and a spell.
    SpellsOf(&'static str),
    /// Of the elements of elementalists, whichever.
    Elemental,
    ElementalSpells,
    Elite,
    /// The one that does this, or that has left it.
    This,
    AllButThis,
    /// Of this kind, but not the one that does this.
    OthersOf(SkillKind),
    /// Attacks with anything but a bow or a spear.
    MeleeAttacks,
    /// The one that this skill has interrupted.
    Interrupted,
    /// The one that somebody has used last.
    LastUsed,
    OfProfession(gw_core::Profession),
    NotOfProfession(gw_core::Profession),
    /// Of this profession, and no hex.
    NoHexOf(gw_core::Profession),
    /// An attack that is not of this attribute.
    AttacksNotOf(&'static str),
    /// A spell of one of the two attributes.
    SpellsOfEither(&'static str, &'static str),
    /// Such as the enchantments of dervishes,
    KindOf(SkillKind, gw_core::Profession),
    /// or the hexes of an attribute.
    KindOfAttribute(SkillKind, &'static str),
    HexesOfElements,
    /// Brings somebody back to life.
    Revives,
    /// An attack with daggers: 1 is a lead attack, 2 an off-hand attack and 3 a dual attack.
    Combo(u32),
    /// A spell that reaches only half as far as others.
    HalfRange,
    /// A spell that is not of this attribute.
    SpellsNotOf(&'static str),
    /// The one of somebody that was interrupted last.
    Stopped,
    /// The same skill as the one that this skill has interrupted, whoever has it.
    LikeInterrupted,
    /// With this name,
    Named(&'static str),
    /// or any other.
    NotNamed(&'static str),
}

impl Which {
    /// Whether the time for which these are disabled comes on top of their recharge. For others the longer time counts.
    // https://wiki.guildwars.com/wiki/Disable: they do not add together, unless it says "additional", as those that interrupt do
    pub(crate) fn is_disabled_longer(&self) -> bool {
        matches!(
            self,
            Self::This | Self::Interrupted | Self::LikeInterrupted | Self::LastUsed
        )
    }
}

/// The attributes with the elements of elementalists.
pub(crate) const ELEMENTS: [&str; 4] = ["Air Magic", "Earth Magic", "Fire Magic", "Water Magic"];

/// Whom a skill can be used on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aim {
    Own,
    Foe,
    Ally,
    /// An ally, but not oneself.
    OtherAlly,
    /// A spirit of the own side.
    Spirit,
    DeadAlly,
    /// A minion of the other side.
    FoeMinion,
    /// A minion or spirit of whomever, but not an own one.
    Summoned,
}

impl Aim {
    pub(crate) fn is_ally(self) -> bool {
        matches!(self, Self::Ally | Self::OtherAlly)
    }
}

/// One thing that a skill does. They happen in their order, all to those that are there at that moment.
#[derive(Clone, Debug)]
pub struct Deed {
    pub what: Does,
    pub to: To,
    pub only_if: OnlyIf,
    /// Only for those who are one of these when the skill arrives. What whoever does it gets goes by the target instead.
    pub against: Vec<Against>,
    /// It is done with this many times its points.
    pub count: Option<Count>,
    /// In percent.
    pub chance: u32,
    /// Its points and those of the deed before it are one hit or one heal.
    pub joins: bool,
}

/// So many points for each of something, but not more than `most`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Count {
    pub each: Each,
    pub of: Per,
    pub most: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Each {
    Points(u32),
    /// A part of a point.
    Percent(u32),
    /// The same, but rounded instead of rounded down.
    Rounded(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Per {
    /// Point of energy that this skill has taken so far.
    EnergyLost,
    /// Hex, enchantment or condition that this skill has removed so far.
    Removed,
    /// Of the target.
    HexOn,
    EnchantmentOn,
    ConditionOn,
    AdrenalineSkillOn,
    /// Of whoever does it.
    OwnEnchantment,
    OwnCondition,
    /// Of either side, in earshot.
    SpiritNear,
    /// In earshot.
    AllyNear,
    FoeAround(u32),
    DeadAlly,
    /// Point of damage that made this happen.
    Damage,
    /// Point of damage of the last hit of whoever has the thing on that made this happen.
    DamageDealt,
    /// Point of damage that something has kept off just before.
    DamageKeptOff,
    /// Point of energy that the skill costs which made this happen.
    Cost,
    /// Point of energy that this skill costs by itself, whatever makes it cheaper.
    BaseCost,
    /// Point of health that whoever does it has now.
    OwnHealth,
    /// Point of health that whoever does it can have.
    MostHealth,
    /// Enchantment that whoever does it keeps up.
    Maintained,
    /// Like [`Self::Removed`], but only what comes from skills of this profession.
    RemovedOf(gw_core::Profession),
    /// Second since the thing that this comes from was put on somebody.
    SecondOn,
    /// The same, but the one that has only begun counts too.
    BegunSecondOn,
    /// Point of damage of the hardest hit that somebody took since then.
    HardestHit,
    /// Point of energy that whoever does it has now.
    OwnEnergy,
    /// Spirit or minion of whoever does it, in earshot.
    OwnSummoned,
    /// One of these skills of whoever does it that is recharging,
    Recharging(Which),
    /// or of the others that it has besides the one that does this.
    OtherSkill(Which),
    /// Somebody of the other side this close to the target, itself too.
    FoeAtTarget(u32),
    /// Point of energy that the target has less than it can have.
    EnergyMissing,
    /// Point of Overcast of whoever does it.
    OwnOvercast,
    /// Somebody that this skill has knocked down.
    KnockedDown,
    /// Point of health that others have lost by this skill so far, without damage.
    HealthLost,
    /// Second that the spirit has lived which does it.
    SecondAlive,
    /// Spirit of the own side this close to whoever does it.
    SpiritAround(u32),
    /// Somebody of the other side this close to the target who has a condition or a hex.
    SufferingAtTarget(u32),
    /// Point of damage that whoever has the thing on took within the last second, above so many.
    HurtAbove(u32),
    /// Somebody of the other side who lies dead in earshot.
    DeadFoe,
    /// Minion of the own side, whoever made it.
    AlliedMinion,
}

impl Does {
    /// Both together, if one hit or heal can be both.
    pub(crate) fn and(&self, other: &Self) -> Self {
        match (self, other) {
            (Self::Damage(own, kind), Self::Damage(more, _)) => Self::Damage(own + more, *kind),
            (Self::Heal(own), Self::Heal(more)) => Self::Heal(own + more),
            _ => self.clone(),
        }
    }

    /// The same, but whatever would heal gives health that is no healing.
    // https://wiki.guildwars.com/wiki/Health_gain
    pub fn without_healing(self) -> Self {
        let all = |deeds: Vec<Deed>| deeds.into_iter().map(Deed::without_healing).collect();
        let of_stay = |mut stay: Stay| {
            let on = stay.on.into_iter();
            stay.on = on
                .map(|(when, deed)| (when, deed.without_healing()))
                .collect();
            stay
        };
        match self {
            Self::Heal(points) => Self::GainHealth(points),
            Self::Leaves(stay) => Self::Leaves(of_stay(stay)),
            Self::LeavesFor(stay) => Self::LeavesFor(of_stay(stay)),
            Self::OneOf(deeds) => Self::OneOf(all(deeds)),
            Self::All(deeds) => Self::All(all(deeds)),
            Self::Later(time, deeds) => Self::Later(time, all(deeds)),
            other => other,
        }
    }

    /// Whether it gives health at once, as healing or not.
    pub(crate) fn gives_health(&self) -> bool {
        matches!(self, Self::Heal(_) | Self::GainHealth(_))
    }

    /// The same with so many points instead of its own.
    pub(crate) fn with_points(&self, points: u32) -> Self {
        match self {
            Self::Damage(_, kind) => Self::Damage(points, *kind),
            Self::StealHealth(_) => Self::StealHealth(points),
            Self::LoseHealth(_) => Self::LoseHealth(points),
            Self::Sacrifice(_) => Self::Sacrifice(points),
            Self::Heal(_) => Self::Heal(points),
            Self::GainHealth(_) => Self::GainHealth(points),
            Self::GainEnergy(_) => Self::GainEnergy(points),
            Self::LoseEnergy(_) => Self::LoseEnergy(points),
            Self::GainAdrenaline(_) => Self::GainAdrenaline(points),
            Self::StrikeHarder(_) => Self::StrikeHarder(points),
            Self::RemoveCondition(_, only) => Self::RemoveCondition(points, *only),
            Self::RemoveKind(kind, _) => Self::RemoveKind(*kind, points),
            Self::Disable(which, time) => Self::Disable(*which, *time * points),
            Self::RechargeBy(which, time) => Self::RechargeBy(*which, *time * points),
            Self::Leaves(stay) => {
                let mut stay = stay.clone();
                for gives in &mut stay.gives {
                    match gives {
                        Gives::HealthPips(pips) => *pips = points as f32 * pips.signum(),
                        Gives::EnergyPips(pips) => *pips = points as f32 * pips.signum(),
                        Gives::Armor(armor) => *armor = points as i32 * armor.signum(),
                        _ => {}
                    }
                }
                Self::Leaves(stay)
            }
            Self::LeavesFor(stay) => Self::Leaves(stay.clone().lasting(stay.lasts * points)),
            other => other.clone(),
        }
    }
}

impl Deed {
    pub fn new(what: Does, to: To) -> Self {
        Self {
            what,
            to,
            only_if: OnlyIf::Always,
            against: Vec::new(),
            count: None,
            chance: 100,
            joins: false,
        }
    }

    pub fn joins(mut self) -> Self {
        self.joins = true;
        self
    }

    /// See [`Does::without_healing`].
    pub fn without_healing(mut self) -> Self {
        self.what = self.what.without_healing();
        self
    }

    /// Whether whoever it is used on gets health at once.
    pub(crate) fn heals_target(&self) -> bool {
        match self.what {
            Does::Heal(_) => true,
            Does::GainHealth(_) => self.to == To::Target,
            _ => false,
        }
    }

    pub fn for_each(mut self, each: Each, of: Per, most: Option<u32>) -> Self {
        self.count = Some(Count { each, of, most });
        self
    }

    /// Happens only in so many percent of all cases.
    pub fn chance(mut self, percent: u32) -> Self {
        self.chance = percent;
        self
    }

    pub fn only_if(mut self, only_if: OnlyIf) -> Self {
        self.only_if = only_if;
        self
    }

    pub fn against(mut self, against: impl IntoIterator<Item = Against>) -> Self {
        self.against.extend(against);
        self
    }
}

/// What somebody has to be or do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Against {
    /// Uses a skill that takes time.
    Casting,
    Attacking,
    Moving,
    Hexed,
    Enchanted,
    AnyCondition,
    Condition(Condition),
    /// A spirit or a minion.
    Summoned,
    /// Percent of its health.
    HealthBelow(u32),
    HealthAbove(u32),
    /// Than whoever does it.
    MoreHealth,
    LessHealth,
    KnockedDown,
    Standing,
    /// Fights with weapons.
    Mastery,
    /// None of these creatures.
    NoCreature(&'static str),
    /// One of these creatures, by the name the wiki has for them.
    Creature(&'static str),
    /// This foe, by its number in the game.
    Model(ModelId),
    /// Everybody but this foe.
    OtherThan(ModelId),
    Has(SkillKind),
    /// Somebody of the other side is this close.
    NearEnemy(f32),
    /// Nobody else of its own side is this close.
    Alone(f32),
    /// It has a condition, and also a hex or an enchantment.
    SufferingAndMore,
    /// It uses a skill of this kind now.
    Using(SkillKind),
    NotUsingSkill,
    /// It uses a spell now.
    CastingSpell,
    /// It uses any skill now, and has a hex.
    HexedCasting,
    /// Than whoever does it.
    LessEnergy,
    /// It neither attacks, with a skill or without one, nor casts a spell.
    Idle,
    /// A spirit of its own side is in earshot.
    NearSpirit,
    /// Something makes it run faster than usual.
    Faster,
    /// It has at least two conditions.
    TwoConditions,
    /// It uses a skill, but not an attack.
    UsingNoAttack,
    /// This close to whoever does it.
    Within(f32),
    /// A corpse that nobody has used is this close.
    NearCorpse(f32),
    /// The same with a spirit of any side.
    NearAnySpirit(f32),
    NotHexed,
    /// An undead minion, and no pet.
    Minion,
    NoSpirit,
    Spirit,
    DeadPet,
    /// A character with this first or second profession, but no other ally.
    Character(gw_core::Profession),
}

#[derive(Clone, Debug)]
pub enum Does {
    /// Armor does not protect from damage without a kind, nor from holy damage: https://wiki.guildwars.com/wiki/Holy_damage
    Damage(u32, Option<DamageKind>),
    /// Whoever does it gets the health.
    StealHealth(u32),
    LoseHealth(u32),
    Heal(u32),
    /// Health that is no healing: nothing makes it more or less, and spirits get it too.
    // https://wiki.guildwars.com/wiki/Health_gain
    GainHealth(u32),
    GainEnergy(u32),
    LoseEnergy(u32),
    /// The nearest spirit of any side loses all energy, and whoever does it gains this percent of it.
    DrainSpirit(u32),
    /// For whoever does it: so much for each ally in earshot, itself too, but not more than `most`.
    GainEnergyPerAlly {
        each: u32,
        most: u32,
    },
    /// Stops a skill being used. If only spells, others go on.
    Interrupt {
        only_spells: bool,
    },
    /// Stops whatever it does, also if something keeps that off from others.
    InterruptSurely,
    RemoveHex,
    RemoveEnchantment,
    RemoveConditions,
    /// So many conditions, only of this kind if there is one.
    RemoveCondition(u32, Option<Condition>),
    /// So many conditions go from whoever does it to the target.
    GiveConditions(u32),
    /// And the other way.
    TakeConditions(u32),
    /// So many stances, preparations, enchantments and so on.
    RemoveKind(SkillKind, u32),
    KnockDown(Duration),
    /// The same, also for those who cannot be knocked down.
    Topple(Duration),
    GainAdrenaline(u32),
    LoseAdrenaline(u32),
    /// These cannot be used for a time. It counts from when they would have been ready.
    Disable(Which, Duration),
    /// Takes this percent off the time until these are ready again.
    Recharge(Which, u32),
    /// Goes to where the target is, at once.
    StepToTarget,
    /// Everybody of these who is this close, for this time, gets what stays, and loses it on the way out. For [`To::Own`] it is
    /// around whoever does it, and otherwise around the target or the corpse that the skill needs.
    Place(Zone),
    /// The first foe who comes close sets it off.
    Lay(Vec<Deed>),
    /// All of these are for the attack that this skill is: more damage,
    StrikeHarder(u32),
    /// percent more or less of it,
    StrikePercent(i32),
    /// percent of the armor that does not count, also for damage of a spell,
    Pierce(u32),
    /// nobody can block it,
    Unblockable,
    /// always a critical hit,
    Critical,
    /// two hits instead of one,
    Twice,
    /// everybody this close to whoever strikes is hit too,
    StrikeAll(f32),
    /// and another kind of damage.
    StrikeAs(DamageKind),
    /// Something that stays.
    Leaves(Stay),
    /// The same, but its time is for each thing that the deed counts.
    LeavesFor(Stay),
    /// What this skill has left stays for this time from now on.
    Renew(Duration),
    /// One of these, by chance.
    OneOf(Vec<Deed>),
    /// All of these, for something that can hold only one deed.
    All(Vec<Deed>),
    /// Whoever has more health than the other gives half of the difference to it.
    ShareHealth,
    Overcast(u32),
    /// All conditions of whoever does it go to the target, for this percent of the time that they have left.
    GiveConditionsFor(u32),
    /// The last hex that comes from a skill of this profession.
    RemoveHexOf(gw_core::Profession),
    /// This happens at the same place, later.
    Later(Duration, Vec<Deed>),
    /// These happen to everybody whom the deed is for now, but to one after the other: to the first one after a time, and then to one
    /// more every so often. Chance says in which order.
    InTurn {
        deeds: Vec<Deed>,
        after: Duration,
        every: Duration,
    },
    Summon(Spirit),
    /// An ally that fights with its own skills appears beside the target, and is gone when its time is over.
    CallAlly(CalledAlly),
    /// Takes the nearest corpse of a foe for it.
    Raise(Minion),
    /// Another one appears where the one that this happens to is, without a corpse.
    Spawn(Minion),
    /// Whoever does it: all own minions get the health.
    HealMinions(u32),
    /// The same for all minions of its side, whoever made them.
    HealUndead(u32),
    /// Percent of its most health, as the price of a skill.
    Sacrifice(u32),
    /// These happen to the target, and so much later each time to one more, until there were so many more. Each is the nearest one
    /// this close to the one before that has not been struck yet.
    PassOn {
        deeds: Vec<Deed>,
        more: usize,
        range: f32,
        after: Duration,
        goes: Goes,
        /// Who was struck already.
        struck: Vec<gw_core::AgentId>,
    },
    /// All own spirits come here.
    CallSpirits,
    /// Comes back with this percent of its health, or with as much as whoever does it has, and with this percent of its energy.
    Revive {
        health: Option<u32>,
        energy: u32,
    },
    /// The pet of whoever does it comes back with this percent of its health, if it is dead.
    RevivePet(u32),
    /// Percent of the health that it has now.
    LosePart(u32),
    /// Everybody on its side this close to the target gets its conditions too, for the time that they have left.
    SpreadConditions(f32),
    /// The same for this percent more time, but not for more than 30 seconds.
    SpreadConditionsFor(f32, u32),
    /// The target gets all conditions of whoever does it, who keeps them.
    CopyConditions,
    /// It dies at once.
    Destroy,
    /// Goes so far away from the target, at once.
    StepAway(f32),
    /// Goes to the corpse that the skill uses, at once.
    StepToCorpse,
    /// So much sooner are these ready again.
    RechargeBy(Which, Duration),
    /// So many conditions go from whoever does it to all on the other side who are this close.
    HandOutConditions(u32, f32),
    /// Loses the enchantment that this skill has removed from another one.
    RemoveSame,
    /// So many enchantments or the like that come from a skill of this profession.
    RemoveKindOf(SkillKind, u32, gw_core::Profession),
    /// The skill that does this becomes the one that was interrupted.
    CopyStopped(Duration),
    /// The elite skill of the target.
    CopyElite(Duration),
    /// One that somebody within this distance is using.
    CopyInUse {
        range: f32,
        lasts: Duration,
    },
    /// What this skill has left on somebody ends.
    EndThis,
    /// Is at once beside whoever does it, also when dead,
    Come,
    /// or beside the target.
    GoToTarget,
    /// Changes places with whoever does it.
    SwapPlaces,
    /// Whoever does it goes back to where it was before it went somewhere at once.
    StepBack,
    /// A strike is 25 of these.
    GainAdrenalinePoints(u32),
    /// As many as this skill has removed something so far, and who are this close to the target, lose an enchantment each.
    DrainAsMany(f32),
    /// Like [`Self::Raise`], but one for each corpse in earshot, and one more without a corpse.
    RaiseAll(Minion),
    /// Comes back with these percents of its health and energy for each ally in earshot.
    ReviveByAllies {
        health: u32,
        energy: u32,
    },
    /// A dead one of the party, by chance, comes back beside whoever does it, with these percents of its health and energy.
    ReviveOneHere {
        health: u32,
        energy: u32,
    },
    /// This spirit belongs to whoever does it from now on.
    TakeOver,
    /// It gets the skills of one of its other forms.
    ChangeForm,
    /// One of the others that a foe has takes its place.
    BecomeOther,
    /// Or stands beside it.
    CallOther,
    /// Another one like it stands beside it.
    Duplicate,
    /// One of these stays, by how many pieces of armor are infused, none first.
    LeavesByInfusion(Vec<Stay>),
    /// One of these stays, chosen anew for each that gets one.
    LeavesOneOf(Vec<Stay>),
    /// As damage, but from somebody of level 0.
    SiegeDamage(u32, DamageKind),
    /// The minions of somebody lose their master.
    FreeMinions,
    /// Whoever does it can come back to where it is now with [`Self::StepBack`].
    NotePlace,
    /// Whoever does it gets the stance that the target has on, at the rank of the target.
    ShareStance,
    /// One spell of the target, by chance. It cannot use it for this time, and the skill that does this becomes it.
    StealSpell(Duration),
    /// The skill that does this becomes the one that had left what it has just removed.
    CopyRemoved(Duration),
    /// The attack that this skill is hits three times,
    Thrice,
    /// or up to so many others too that are this close to the target.
    StrikeMore {
        most: usize,
        range: f32,
    },
    /// Whoever does it has these skills instead of its own, as long as [`Gives::InForm`] is on it, which has to follow. If it
    /// loses its effects, that is everything but what is always there.
    TakeForm {
        skills: Vec<crate::scenario::SimSkill>,
        loses_effects: bool,
        /// It attacks hand to hand, and takes so long for it, whatever it holds.
        fists: Option<Duration>,
    },
    /// Its form ends.
    LeaveForm,
    /// So many percent less death penalty.
    WorkOff(u32),
    /// The experience for the last dead foe once more.
    EarnAgain,
    /// Like [`Self::Revive`], and then something stays.
    ReviveWith {
        health: u32,
        energy: u32,
        stay: Stay,
    },
    /// Like [`Self::SpreadConditions`], on both sides, but only to those who have a condition already.
    SpreadToSick(f32),
    /// A minion loses its master, or belongs to the one that does this if it has none, and gets health.
    FreeOrTakeOver {
        heals: u32,
    },
    /// So many percent more morale, or a death penalty if below 0.
    ChangeMorale(i32),
    /// Heals so many percent of its maximum health, and less for each other member of its side in earshot.
    HealPart {
        percent: u32,
        less_for_each: u32,
    },
    /// So many of 1,000 points until it is at rest, see [`Fighter::needs_rest`]. Then it dies as soon as it has less than a quarter
    /// of its health.
    PutToRest(u32),
    /// Everything that the skill with this name has left on it is gone.
    RemoveNamed(&'static str),
    /// The traps of the other side that are this close to whoever does it are gone.
    RemoveTraps(f32),
    /// The first of these stays, or the one after the one that is there already.
    LeavesNext(Vec<Stay>),
    /// The skill that does this becomes one of these, by chance.
    Becomes {
        skills: Vec<crate::scenario::SimSkill>,
        lasts: Duration,
    },
    /// The skill that does this becomes the elite skill of a dead boss of the same profession, for good.
    CaptureElite,
    /// Energy for somebody who is knocked out, see [`Gives::KnocksOut`]. With all of it, it stands up again.
    StandUp(u32),
    /// Strikes the target with its weapon at once, whatever else it does, and then this happens if that hits.
    Strike(Vec<Deed>),
    /// Those who are meant take off so much damage together, each the same part of it.
    ShareShield {
        points: u32,
        lasts: Duration,
    },
    /// Whoever goes with the party comes to where the one is who does it.
    FallBack,
    /// It is thrown to the nearest place in earshot where the ground does one of these.
    ThrowInto(&'static [u32]),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum To {
    /// Of the skill.
    Target,
    Own,
    /// Those on the other side who are this close to the target, with the target or without, and at most so many.
    FoesAround {
        range: f32,
        with_target: bool,
        most: Option<usize>,
    },
    /// Those on the own side who are this close to the target, without it and without spirits.
    AlliesAround(f32),
    /// The same, but at most so many of them.
    SomeAlliesAround {
        range: f32,
        most: usize,
    },
    /// The player and the heroes, or the group of a foe, this close to whoever does it, itself too.
    Party(f32),
    /// Everybody on the own side but spirits who is this close to whoever does it, itself too.
    // https://wiki.guildwars.com/wiki/Shout: "affect allies, animal companions, party members"
    Allies(f32),
    /// The spirits of whoever does it, this close to it.
    Spirits(f32),
    /// The own side's spirit that is nearest to whoever does it.
    NearestSpirit,
    /// The nearest spirit of either side, as far as spells go.
    NearestAnySpirit,
    /// Whoever on the other side is nearest to whoever does it, up to this far.
    NearestFoe(f32),
    /// Those on the other side who are this close to whoever does it, and at most so many: those who came to the map first.
    FoesNear {
        range: f32,
        most: Option<usize>,
    },
    /// All own minions this close.
    Minions(f32),
    /// The own pet, wherever it is.
    Pet,
    NearestMinion,
    /// Those on the other side who stand between whoever does it and the target.
    FoesBetween,
    /// Those on the other side who are this close to whoever does it, without the target.
    OthersNear(f32),
    /// Whoever has the thing on that made this happen.
    Holder,
    /// The others on the side of whoever has made the thing who are this close to the one that has it on, spirits too.
    AlliesAroundHolder(f32),
    /// The others who have the same thing on and are of the same kind of creature as the one that has it on, on whatever side.
    LikeHolder,
    /// Those on the other side of whoever has made the thing who are this close to the one that has it on.
    FoesAroundHolder {
        range: f32,
        with_holder: bool,
    },
    /// At most so many of them, without the one that has it on.
    SomeAroundHolder {
        range: f32,
        most: usize,
    },
    /// Those on the other side who are this close to the own side's spirit that is nearest to whoever does it,
    FoesAroundSpirit(f32),
    /// or to its nearest minion.
    FoesAroundMinion(f32),
    /// The other side's spirit that is nearest to whoever does it.
    NearestFoeSpirit,
    /// The others of the party of the target, but nothing that somebody has made.
    PartyOfTarget(f32),
    /// At most so many of [`Self::Party`], and only those with a hex. The first ones in the party go first.
    HexedOfParty {
        range: f32,
        most: usize,
    },
    /// Dead ones of the party who are this close to whoever does it.
    Dead(f32),
    /// Like [`Self::Party`], but not itself.
    Others(f32),
    /// All spirits of the own side this close to whoever does it, whoever has made them.
    AllySpirits(f32),
    /// Those on the other side who are this close to another one of the party, by the second number, if that one is this close to
    /// whoever does it, by the first. Somebody beside two of them is there twice.
    FoesAroundAllies(f32, f32),
    /// Those who go with the party without being a hero or a henchman, this close to whoever does it.
    Companions(f32),
    /// Those on the other side who are further from the target than the first number, and not further than the second.
    FoesInRing {
        from: f32,
        to: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnlyIf {
    Always,
    /// This skill has interrupted something before.
    Interrupted,
    /// The target was using a skill when this skill arrived, whether that was interrupted or not.
    UsedSkill,
    /// Something is not so with whoever does it.
    OwnNot(While),
    InterruptedSpell,
    /// This skill has removed something before.
    Removed,
    NothingRemoved,
    /// The target has a hex of this attribute,
    HexOf(&'static str),
    /// or none.
    NoHexOf(&'static str),
    InterruptedAttack,
    /// Whoever does it has less health than the target.
    LessHealth,
    HexOrEnchantment,
    /// So many hexes are on the target.
    Hexes(usize),
    /// Whoever does it has less than this percent of its health.
    HealthBelow(u32),
    /// A spirit of either side is in earshot of whoever does it.
    SpiritNear,
    /// The same, or a corpse.
    SpiritOrCorpseNear,
    /// The same, or whoever does it holds an item.
    SpiritNearOrItem,
    /// Whoever does it is Overcast.
    Overcast,
    /// Whoever does it has more energy than the target.
    MoreEnergy,
    Enchanted,
    NotEnchanted,
    /// This attack was blocked.
    Blocked,
    /// It was blocked, or it missed.
    Fails,
    /// Something is so with whoever does it.
    Own(While),
    /// Whoever does it has more health than the target.
    MoreHealth,
    /// This attack was a critical hit.
    Critical,
    /// The hit that made this happen took more than this.
    HitForMore(u32),
    /// The target has no other hex of this profession.
    LastHexOf(gw_core::Profession),
    /// The target has at least as many enchantments as whoever does it.
    NoFewerEnchantments,
    /// The target is dead now.
    Killed,
    /// The target has the highest death penalty.
    WorstMorale,
    /// The target attacks.
    TargetAttacks,
    /// Whoever has the thing on that made this happen has more health than the target.
    HolderHealthier,
    /// The target is not whoever does it.
    OtherTarget,
    /// This skill has left something on the target.
    TargetHas(gw_core::SkillId),
    /// Somebody of the other side this close to whoever does it or to the target has a hex of this attribute.
    HexNear(&'static str, u32),
    /// This skill has removed something that came from a skill of this profession.
    RemovedOf(gw_core::Profession),
    /// This attack has hit more than one.
    StruckSeveral,
    NoBoss,
    /// The target has a hex of this profession.
    HexOfProfession(gw_core::Profession),
    /// The pet of whoever does it has more health,
    PetHealthier,
    /// or less.
    HealthierThanPet,
    /// Somebody of its side lies dead in earshot.
    DeadAllyNear,
    /// Whoever has the thing on has less health than the target,
    HolderWeaker,
    /// or has no other one of these on.
    HolderHasNoOther(Which),
    /// Such a creature of the other side is this close to whoever does it.
    CreatureNear(&'static str, u32),
    /// Nobody of the other side is this close to whoever does it.
    NoFoeNear(u32),
    /// Something is so with whoever has the thing on.
    HolderIs(While),
}

/// A hex, an enchantment, a condition or anything else that stays for a time.
#[derive(Clone, Debug)]
pub struct Stay {
    pub(crate) lasts: Duration,
    pub(crate) condition: Option<Condition>,
    pub(crate) gives: Vec<Gives>,
    pub(crate) on: Vec<(When, Deed)>,
    /// Gone after something was done so often because of it.
    pub(crate) times: Option<u32>,
    /// What counts for `times`, and otherwise hits that do something.
    pub(crate) counts: Option<When>,
    /// These it gives only while something is so with whoever has it on.
    pub(crate) gives_while: Vec<(While, Gives)>,
    /// Pips of energy that whoever has made it pays as long as it stays.
    pub(crate) upkeep: u32,
    /// If this is so when its time is over, it begins anew.
    pub(crate) again_if: Option<While>,
    /// See [`Stay::spreads`].
    pub(crate) spreads: bool,
    pub(crate) only_while: Option<While>,
    /// See [`Stay::never_anew`].
    pub(crate) never_anew: bool,
    /// How long it would last without what makes such things longer. It tells which of two has the higher rank.
    pub(crate) unchanged: Duration,
}

/// A place where something stays on all that are in it.
#[derive(Clone, Debug)]
pub struct Zone {
    pub range: f32,
    pub lasts: Duration,
    pub is_for: ZoneFor,
    pub stay: Stay,
}

/// The way of what goes from one foe to the next, see [`Does::PassOn`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goes {
    /// To the one that came to the map first of those in range of the one before.
    FromOneToNext,
    /// To the nearest one of those in range of the place of the first. Its damage gets this much less each time.
    AroundFirst {
        fades: u32,
        first: Option<gw_core::Position>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneFor {
    Allies,
    Foes,
    /// But no spirits.
    All,
}

/// So many percent of a time, to the nearest second. The game changes how long something stays only by whole seconds.
// https://wiki.guildwars.com/wiki/Rune: 1.6 s count as 2 s, and 1.4 s as 1 s. https://wiki.guildwars.com/wiki/Energy says that 0.5
// is rounded up. All 1,715 conditions in recordings had whole seconds
pub(crate) fn whole_seconds_of(time: Duration, percent: u32) -> Duration {
    let seconds = (time.as_millis() * u128::from(percent) + 50_000) / 100_000;
    Duration::from_secs(u64::try_from(seconds).unwrap_or(u64::MAX))
}

impl Stay {
    /// How far the healing reaches that ashes bring when they are dropped, and `None` if they bring none.
    pub(crate) fn heals_when_dropped(&self) -> Option<f32> {
        let heals = |(when, deed): &(When, Deed)| {
            let is_healing = *when == When::Dropped && deed.what.gives_health();
            is_healing.then_some(match deed.to {
                To::Party(range) => range,
                _ => range::exact::EARSHOT,
            })
        };
        self.on.iter().find_map(heals)
    }

    /// Whether nothing comes of it before it ends, besides another kind of damage.
    pub(crate) fn is_only_for_its_end(&self) -> bool {
        let is_kind = |it: &Gives| matches!(it, Gives::StrikeAs(_));
        let at_end = |(when, _): &(When, Deed)| *when == When::Ends;
        self.condition.is_none()
            && self.gives_while.is_empty()
            && self.gives.iter().all(is_kind)
            && self.on.iter().all(at_end)
    }

    /// Whether it does something each second, or once in so many.
    pub(crate) fn works_each_second(&self) -> bool {
        let mut on = self.on.iter();
        on.any(|(on, _)| matches!(on, When::EachSecond | When::Every(_)))
    }

    /// Stays so many percent longer.
    pub fn longer(mut self, percent: u32) -> Self {
        self.lasts += whole_seconds_of(self.lasts, percent);
        self
    }

    pub fn new(lasts: Duration) -> Self {
        Self {
            lasts,
            condition: None,
            gives: Vec::new(),
            on: Vec::new(),
            times: None,
            counts: None,
            gives_while: Vec::new(),
            upkeep: 0,
            again_if: None,
            spreads: false,
            only_while: None,
            never_anew: false,
            unchanged: lasts,
        }
    }

    /// It goes to all of the same kind that come close, as Disease always does.
    pub fn spreads(mut self) -> Self {
        self.spreads = true;
        self
    }

    pub fn again_if(mut self, again_if: While) -> Self {
        self.again_if = Some(again_if);
        self
    }

    /// Gone as soon as this is not so any more.
    pub fn only_while(mut self, only_while: While) -> Self {
        self.only_while = Some(only_while);
        self
    }

    /// The same skill does nothing to somebody who has this on already.
    pub fn never_anew(mut self) -> Self {
        self.never_anew = true;
        self
    }

    pub fn gives_while(mut self, when: While, gives: Gives) -> Self {
        self.gives_while.push((when, gives));
        self
    }

    /// Gone after this has happened so often.
    pub fn counted(mut self, times: u32, when: When) -> Self {
        (self.times, self.counts) = (Some(times), Some(when));
        self
    }

    pub fn upkeep(mut self, pips: u32) -> Self {
        self.upkeep = pips;
        self
    }

    pub fn condition(condition: Condition, lasts: Duration) -> Self {
        let mut stay = Self::new(lasts);
        stay.condition = Some(condition);
        stay
    }

    pub fn lasting(mut self, lasts: Duration) -> Self {
        self.lasts = lasts;
        self
    }

    /// One thing that does what both do. The first end counts, except for something that only says what happens at the end: that
    /// knows the time of what comes then, and not its own.
    pub(crate) fn and(mut self, other: Self) -> Self {
        let is_only_end = |stay: &Self| {
            stay.gives.is_empty()
                && stay.gives_while.is_empty()
                && stay.on.iter().all(|(when, _)| *when == When::Ends)
        };
        self.lasts = match (is_only_end(&self), is_only_end(&other)) {
            (true, false) => other.lasts,
            (false, true) => self.lasts,
            _ => self.lasts.min(other.lasts),
        };
        for gives in other.gives {
            if !self.gives.contains(&gives) {
                self.gives.push(gives);
            }
        }
        self.on.extend(other.on);
        self.gives_while.extend(other.gives_while);
        self.times = self.times.or(other.times);
        self.counts = self.counts.or(other.counts);
        self.upkeep = self.upkeep.max(other.upkeep);
        self.again_if = self.again_if.or(other.again_if);
        self.spreads |= other.spreads;
        self.only_while = self.only_while.or(other.only_while);
        self.never_anew |= other.never_anew;
        self
    }

    pub fn lasts(&self) -> Duration {
        self.lasts
    }

    /// The same thing once more is not twice as much.
    pub fn gives(mut self, gives: Gives) -> Self {
        if !self.gives.contains(&gives) {
            self.gives.push(gives);
        }
        self
    }

    /// The target of the deed is whoever has it on, or for [`When::Struck`] the attacker and for [`When::Hits`] the one hit.
    pub fn on(mut self, when: When, deed: Deed) -> Self {
        self.on.push((when, deed));
        self
    }

    pub fn times(mut self, times: u32) -> Self {
        self.times = Some(times);
        self
    }
}

/// Those that something is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attributes {
    All,
    One(&'static str),
    These(&'static [&'static str]),
}

impl Attributes {
    pub fn has(self, attribute: &str) -> bool {
        match self {
            Self::All => true,
            Self::One(name) => name == attribute,
            Self::These(names) => names.contains(&attribute),
        }
    }
}

/// What it changes as long as it stays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gives {
    /// Arrows, below 0 for losing health.
    HealthPips(f32),
    /// The same for whoever has made this, for each one that has it on.
    MakerPips(f32),
    SlowerMove(u32),
    /// Percent of the own speed, and nothing else makes faster or slower.
    MovesAt(u32),
    SlowerAttack(u32),
    Armor(i32),
    /// Armor that no limit and no penetration makes less: https://wiki.guildwars.com/wiki/Armor_calculation#Step_4:_Special_armor
    SpecialArmor(i32),
    /// Armor as long as it does not move.
    ArmorStanding(i32),
    /// Chance in percent to block an attack.
    Block(u32),
    /// Percent of the damage.
    LessDamage(u32),
    /// Points with each attack that hits. Below 0 for less.
    StrikeHarder(i32),
    /// Chance in percent that an attack that hits does so twice.
    StrikeTwice(u32),
    /// Percent more of the chance that daggers have for that. Nothing with another weapon.
    DaggersStrikeTwice(u32),
    /// The arrows of its bow fly so many percent faster,
    ArrowsFaster(u32),
    /// or the projectiles of its spells.
    SpellShotsFaster(u32),
    /// Attacks strike up to so many others too that are this close to the target.
    StrikesMore {
        most: usize,
        range: f32,
    },
    /// Attacks strike everybody on the other side who is this close to whoever has it on, and the target once more.
    StrikesAround(f32),
    /// Binding rituals cost 15 less but at least 5, and can be used again at once.
    EasyRituals,
    /// Its next spell on somebody of the other side fails.
    SpellFails,
    /// And its next one on its own side.
    SpellOnAllyFails,
    EnergyPips(f32),
    /// Of the most health.
    Health(i32),
    FasterMove(u32),
    FasterAttack(u32),
    /// Percent of the time.
    FasterCast(Which, u32),
    SlowerCast(Which, u32),
    /// Spells of the other side on it take this percent less time.
    FasterSpellsOnIt(u32),
    FasterRecharge(Which, u32),
    SlowerRecharge(Which, u32),
    /// Chance in percent that these recharge in half the time.
    HalfRecharge(Which, u32),
    /// Points of energy. Below 0 it costs more.
    Cheaper(Which, i32),
    CheaperPercent(Which, i32),
    /// So many ranks more in these attributes, or less. See [`crate::SimSkill::at_ranks`].
    MoreRanks(Attributes, i32),
    /// Only for their skills, and not for what they do besides that.
    MoreRanksOfSkills(Attributes, i32),
    /// They have this rank, whatever they had before.
    SetRanks(Attributes, u32),
    /// These skills of it go by the rank of this attribute.
    GoesBy(Which, &'static str),
    /// Its next skill takes the place of the one that did this for so long, if it is one of these.
    CopiesNext(Which, Duration),
    /// It stays where it is.
    Rooted,
    /// It uses shouts and chants too that it hears.
    RepeatsHeard,
    /// Percent more healing by its skills of this attribute.
    HealsMore(&'static str, i32),
    /// The same for everything that it heals.
    HealsPercent(i32),
    /// The next hit that would kill does nothing, and heals this much instead.
    Survives(u32),
    /// It can use none of these.
    Cannot(Which),
    NoAttacks,
    ArmorAgainst(DamageKind, i32),
    ArmorAgainstElements(i32),
    Immune(Immune),
    /// Points less from each hit.
    LessPoints(u32),
    /// The same, and also from what somebody steals.
    LessPointsAndStolen(u32),
    /// No hit takes more than this percent of its health.
    Limit(u32),
    /// Percent more damage that it takes.
    MoreDamage(u32),
    LessDamageOf(DamageKind, u32),
    /// Heals so much of the next hit instead, and at most this.
    TurnsToHealth(u32),
    /// Heals so much of each hit instead, and at most this.
    AllToHealth(u32),
    /// So many points less from the first hit, twice as many from the second, and so on.
    LessEachTime(u32),
    /// Whoever made it takes this percent of the damage of attacks instead, less so many points.
    MakerTakes(u32, u32),
    /// Its nearest minion takes this percent of the damage instead.
    MinionTakes(u32),
    NoBlock,
    NoCritical,
    /// Chance in percent that its attacks miss.
    Miss(u32),
    Unblockable,
    /// Only its attacks on characters of this profession.
    UnblockableFor(gw_core::Profession),
    Pierce(u32),
    Critical(u32),
    /// Percent more damage of its attacks, below 0 for less.
    StrikePercent(i32),
    /// Percent more damage of everything it does.
    DealsPercent(i32),
    StrikeAs(DamageKind),
    /// Percent more adrenaline.
    MoreAdrenaline(i32),
    /// Percent more healing that it gets, below 0 for less.
    MoreHealing(i32),
    /// Percent that conditions, hexes or enchantments that come now stay longer, below 0 for shorter.
    ConditionsLonger(i32),
    HexesLonger(i32),
    EnchantmentsLonger(i32),
    /// Percent that what it puts on somebody with these skills stays longer,
    Longer(Which, i32),
    /// or what somebody puts on it, below 0 for shorter.
    LongerOnIt(Which, i32),
    /// Nothing makes it run faster than usual.
    NoFasterMove,
    /// Whoever it knocks down, or whoever has this on, lies at least so long.
    LiesFor(Duration),
    /// Arrows for each condition and hex on it.
    PipsForSuffering {
        health: f32,
        energy: f32,
    },
    /// Points of health for each enchantment on it.
    HealthForEnchantments(u32),
    /// Points less from each hit for each enchantment of this profession on it.
    LessForEnchantments(u32, gw_core::Profession),
    /// These take so much longer until they are ready again,
    RechargeLonger(Which, Duration),
    /// or so much less time to use.
    CastSooner(Which, Duration),
    /// Its attack skills of this sort take so many points more.
    StrikeHarderWith(Which, i32),
    /// Points less with everything that does damage.
    DealsLess(u32),
    /// Its skills and attacks do at most so much damage, each time and to each foe.
    DealsAtMost(u32),
    /// Everybody of its side who is this close has so many percent to block, itself too.
    BlockAround {
        percent: u32,
        range: f32,
    },
    /// So many percent more attacks of whoever made this are critical against it.
    CriticalByMaker(u32),
    /// Percent less damage from those who have this condition.
    LessDamageFrom(Condition, u32),
    /// Points of health for each point of energy that it can have,
    HealthForEnergy(u32),
    /// and points of the most energy.
    Energy(i32),
    /// Like [`Self::Block`], but only against attacks from further away than beside it.
    BlockShots(u32),
    /// Skills of the other side that need a touch do nothing to it.
    TouchFails,
    /// Spells that cause Overcast cause so much more.
    MoreOvercast(u32),
    NoOvercast(Which),
    /// What it keeps up costs twice as much energy,
    DoubleUpkeep,
    /// and what it pays with health is so many percent more.
    MoreSacrifice(u32),
    /// Whoever made it cannot be blocked when attacking it, and perhaps cannot miss it either.
    SureHitByMaker {
        never_misses: bool,
    },
    /// Damage of weapons and of the elements that it does or takes is of this kind instead.
    AllDamageAs(DamageKind),
    /// Chance in percent that its attack does its damage to itself instead, and at most this much.
    HitsItself {
        percent: u32,
        most: u32,
    },
    /// Like [`Self::Miss`], but only for attacks from further away than beside the target.
    MissShots(u32),
    /// It has the skills of [`Does::TakeForm`]. Its armor and its maximum health are just these, if there are any.
    InForm {
        armor: Option<i32>,
        health: Option<u32>,
    },
    /// Damage that it takes off hits altogether. Then it is gone.
    Absorbs(u32),
    /// Percent more damage to these creatures,
    DealsPercentAgainst(&'static str, i32),
    /// points less from each hit of them,
    LessFromCreature(&'static str, u32),
    /// percent more adrenaline for hitting them,
    MoreAdrenalineFrom(&'static str, i32),
    /// and armor against them.
    ArmorAgainstCreature(&'static str, i32),
    /// Points more with each attack that hits one of these.
    StrikeHarderAgainst(&'static str, i32),
    /// Its maximum energy is just this, and so are its arrows of energy if there are any. For a form.
    FormEnergy {
        most: u32,
        pips: Option<f32>,
    },
    /// Its attacks take as much as those of a mount, whatever the armor is. It goes by what the rider holds.
    StrikesAsMount,
    /// The other side does not see it.
    Unseen,
    /// The last point of health stays.
    CannotDie,
    /// No damage hurts it, but health can be stolen,
    Invulnerable,
    /// unless this is on it too.
    Vulnerable,
    /// It fights for whoever made this.
    Capitulates,
    /// Without health it does not die, but has some time to stand up, see [`Does::StandUp`].
    KnocksOut,
    /// Heroes with this look for foes around themselves, and not around the player.
    OnOwnInitiative,
    /// So many percent of its damage of the elements goes through any armor.
    ElementsPierce(u32),
    /// Percent more healing for it, and less for each other member of its side in earshot.
    HealedMoreAlone {
        percent: i32,
        less_for_each: i32,
    },
    /// Takes off so many points of damage each second for each other member of its side who is this close.
    SpareEachSecond {
        points: u32,
        range: u32,
    },
}

/// What cannot happen to somebody.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Immune {
    KnockDown,
    Interrupt,
    Condition(Condition),
    Conditions,
    Hexes,
    Critical,
    Damage,
    /// Spells of the other side do nothing to it.
    Spells,
    Enchantments,
    /// It does not lose health in any other way than by damage.
    HealthLoss,
    /// Ground that kills, see [`crate::GroundEffect::deadly`].
    DeadlyGround,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// Whoever has it begins to attack.
    Attacks,
    /// Its attack hits somebody.
    Hits,
    /// An attack hits it, and neither misses nor is blocked.
    Struck,
    StruckBySpirit,
    /// The same, but the other one is the spirit.
    HitBySpirit,
    /// It has made a spirit or a minion.
    Creates,
    /// It has used a skill, and nothing stopped it.
    UsesSkill,
    /// Its spell failed because of this.
    SpellFailed,
    Ends,
    /// It uses one of these, also if it does nothing.
    Uses(Which),
    Blocks,
    /// Its attack missed or was blocked.
    Fails,
    /// Its attack skill hits.
    HitsWithSkill,
    HitsCritically,
    Dies,
    /// It drops what it holds, such as the ashes of a spirit: for another item, when the time is over, or when it dies.
    Dropped,
    Kills,
    /// Something takes health from it.
    Hurt,
    HurtBy(DamageKind),
    /// A hit would do more damage than this before anything makes it less. The hit comes afterwards.
    WouldTake(u32),
    /// Damage or stolen health of somebody of the other side is about to come. If that is a minion, it is about its master.
    WouldLoseToFoe,
    /// Points were taken off a hit, see [`Gives::LessPoints`].
    Lessened,
    HitByAttack,
    KnockedDown,
    /// It gets a condition that it did not have. The same one once more is none.
    // https://wiki.guildwars.com/wiki/Fragility and https://wiki.guildwars.com/wiki/Fevered_Dreams
    GetsCondition,
    /// One of its conditions is over or was taken from it.
    LosesCondition,
    LosesEnchantment,
    GetsHexOrEnchantment,
    /// It is immune to a hex that somebody has just used on it.
    KeepsOffHex,
    /// It uses such a skill on somebody of the other side,
    UsesOnFoe(Which),
    /// or of its own, itself too.
    UsesOnAlly(Which),
    /// What waits is taken away or used up before its time is over,
    EndsEarly,
    /// or stays until then.
    RunsOut,
    /// It has less than half of its health now, and had more before.
    BelowHalf,
    /// The same with a quarter.
    BelowQuarter,
    /// It has no energy left.
    Drained,
    /// Whoever made this uses such a skill on it.
    GetsFromMaker(Which),
    /// Such an attack skill of whoever made this hits it.
    HitByMaker(Which),
    /// Somebody of the other side attacks it or uses a spell on it.
    Targeted,
    /// A shout, chant or echo on it is over.
    ShoutEnds,
    /// An enchantment on it is over.
    EnchantmentEnds,
    /// It would have been knocked down, but something kept that off.
    KeepsUp,
    /// Like [`Self::Struck`] and [`Self::Blocks`], but only by attacks from beside it.
    StruckInMelee,
    BlocksMelee,
    /// Its attack was blocked.
    IsBlocked,
    /// It begins an attack or has used a skill.
    Acts,
    Sacrifices,
    /// Each second while this is on it, counted from its begin.
    EachSecond,
    /// A skill heals it.
    Healed,
    /// [`Gives::Survives`] has just kept it alive.
    Survives,
    /// It gets a hex of this attribute.
    GetsHexOf(&'static str),
    /// Something let it lose less than a hit would have taken, see [`Gives::Limit`].
    Limited,
    /// A spell that it was casting was interrupted,
    SpellStopped,
    /// or something kept that off.
    KeepsCasting,
    /// Something interrupts its attack,
    AttackInterrupted,
    /// or its skill, also if something keeps that off.
    SkillInterrupted,
    /// It is further away from whoever has made this.
    Apart(u32),
    /// Such a skill of the other side has failed because of [`Gives::TouchFails`].
    Untouched,
    /// It has used one of these, and the skill has done all that it does.
    Did(Which),
    /// Such an attack skill of it hits.
    HitsWith(Which),
    /// Its attack arrives, whatever comes of it.
    Strikes,
    /// Any damage of it takes health from somebody.
    Deals,
    /// The same with a spell, and damage of one of the elements.
    DealsElement,
    /// Its attack hits, and does physical damage.
    HitsPhysically,
    /// It gets an enchantment.
    GetsEnchantment,
    /// It gets experience for a dead foe.
    Earns,
    /// It takes a step.
    Moves,
    /// So many seconds have passed once more since it began.
    Every(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Condition {
    Bleeding,
    Blind,
    Burning,
    CrackedArmor,
    Crippled,
    Dazed,
    DeepWound,
    Poison,
    Weakness,
    Disease,
}

impl Condition {
    pub(crate) fn pips(self) -> f32 {
        // https://wiki.guildwars.com/wiki/Health_degeneration
        match self {
            Self::Bleeding => -3.0,
            // https://wiki.guildwars.com/wiki/Disease
            Self::Poison | Self::Disease => -4.0,
            Self::Burning => -7.0,
            _ => 0.0,
        }
    }
}

/// Stays where it was made, and attacks foes that are near or protects its side.
#[derive(Clone, Debug)]
pub struct Spirit {
    pub(crate) model: u32,
    /// Of each of them, if they are not all the same.
    pub(crate) kinds: Vec<u32>,
    pub(crate) level: u32,
    pub(crate) lasts: Duration,
    pub(crate) count: u32,
    pub(crate) attacks: Vec<Does>,
    pub(crate) heals_master: u32,
    pub(crate) guards: Option<Guard>,
    /// Shared, because all in its range are looked at again and again.
    pub(crate) zones: Vec<(ZoneFor, Arc<Stay>)>,
    pub(crate) when_dies: Vec<Deed>,
    pub(crate) heals_ally: Option<(u32, Duration)>,
    pub(crate) heals_party: Option<u32>,
    pub(crate) hurts_foes: Option<u32>,
    pub(crate) health: Option<u32>,
    pub(crate) reaches: f32,
    /// Around the target of the skill, up to this far away. Otherwise it appears at its user.
    pub(crate) around_target: Option<f32>,
}

impl Spirit {
    pub fn new(level: u32, lasts: Duration) -> Self {
        Self {
            model: 0,
            kinds: Vec::new(),
            level,
            lasts,
            count: 1,
            attacks: Vec::new(),
            heals_master: 0,
            guards: None,
            zones: Vec::new(),
            when_dies: Vec::new(),
            heals_ally: None,
            heals_party: None,
            hurts_foes: None,
            health: None,
            reaches: range::exact::SPIRIT,
            around_target: None,
        }
    }

    /// https://wiki.guildwars.com/wiki/Nature_ritual: it does something to everybody around, whichever side they are on.
    pub(crate) fn is_for_both_sides(&self) -> bool {
        let mut zones = self.zones.iter();
        zones.any(|(whom, _)| *whom == ZoneFor::All)
    }

    /// Instead of what others of its level have.
    pub fn with_health(mut self, points: u32) -> Self {
        self.health = Some(points);
        self
    }

    /// How far what it does to everybody around goes, if not as far as that of others.
    pub fn reaches(mut self, range: f32) -> Self {
        self.reaches = range;
        self
    }

    /// It appears somewhere up to this far away from the target of the skill, and not at its user.
    pub fn around_target(mut self, range: f32) -> Self {
        self.around_target = Some(range);
        self
    }

    /// Heals all of the party in earshot who need it each second, and loses as much for each of them.
    pub fn heals_party(mut self, points: u32) -> Self {
        self.heals_party = Some(points);
        self
    }

    /// Takes health from all foes in earshot each second, and loses as much for each of them.
    pub fn hurts_foes(mut self, points: u32) -> Self {
        self.hurts_foes = Some(points);
        self
    }

    /// Heals the ally in its area who needs it most, once in this time.
    pub fn heals_ally(mut self, points: u32, every: Duration) -> Self {
        self.heals_ally = Some((points, every));
        self
    }

    /// Everybody of these in its range has this on.
    pub fn zone(mut self, is_for: ZoneFor, stay: Stay) -> Self {
        match self.zones.iter_mut().find(|(it, _)| *it == is_for) {
            Some((_, known)) => {
                let known = Arc::make_mut(known);
                known.gives.extend(stay.gives);
                known.on.extend(stay.on);
                known.gives_while.extend(stay.gives_while);
            }
            None => self.zones.push((is_for, Arc::new(stay))),
        }
        self
    }

    pub fn when_dies(mut self, deed: Deed) -> Self {
        self.when_dies.push(deed);
        self
    }

    /// Its number in the game.
    pub fn model(mut self, model: u32) -> Self {
        self.model = model;
        self
    }

    /// The numbers in the game, one after the other, if the skill makes several kinds.
    pub fn kinds(mut self, kinds: impl IntoIterator<Item = u32>) -> Self {
        self.kinds = kinds.into_iter().collect();
        self
    }

    /// So many at once.
    pub fn count(mut self, count: u32) -> Self {
        self.count = count;
        self
    }

    /// What one attack does to its target.
    pub fn attacks(mut self, does: Does) -> Self {
        self.attacks.push(does);
        self
    }

    /// With each of its attacks, however much that took.
    pub fn heals_master(mut self, points: u32) -> Self {
        self.heals_master = points;
        self
    }

    pub fn guards(mut self, guard: Guard) -> Self {
        self.guards = Some(guard);
        self
    }

    /// The health that it loses each time it protects somebody.
    pub fn pays(mut self, points: u32) -> Self {
        match &mut self.guards {
            Some(Guard::Limit { costs, .. } | Guard::Block { costs, .. }) => *costs = points,
            // It loses what it takes off
            Some(Guard::Less(_)) | None => {}
        }
        self
    }

    /// Attacks, or protects somebody.
    pub fn does_something(&self) -> bool {
        !self.attacks.is_empty()
            || self.guards.is_some()
            || !self.zones.is_empty()
            || !self.when_dies.is_empty()
            || self.heals_ally.is_some()
            || self.heals_party.is_some()
            || self.hurts_foes.is_some()
    }

    // Worked out from three kinds in recordings: 492 at level 15 with Spawning Power 16, 459 at 14 with 16, 395 at 13 with 13
    pub(crate) fn health(&self, more_percent: u32) -> u32 {
        let usual = || 20 * self.level * (100 + more_percent) / 100;
        self.health.unwrap_or_else(usual)
    }
}

/// Follows whoever made it, attacks foes that come near, and loses health faster and faster.
// https://wiki.guildwars.com/wiki/Minion
#[derive(Clone, Debug)]
pub struct Minion {
    pub(crate) model: u32,
    pub(crate) fighter: Box<Fighter>,
    pub(crate) health: u32,
    pub(crate) reach: f32,
    pub(crate) most: usize,
    pub(crate) count: usize,
    pub(crate) is_only_one: bool,
    pub(crate) stay: Option<Stay>,
    pub(crate) is_pet: bool,
    pub(crate) hurts_for: Duration,
    pub(crate) corpses: u32,
    pub(crate) is_free: bool,
}

impl Minion {
    /// With a health to which Spawning Power still adds, and how far its attacks reach.
    pub fn new(fighter: Fighter, health: u32, reach: f32) -> Self {
        Self {
            model: 0,
            fighter: Box::new(fighter),
            health,
            reach,
            most: 2,
            count: 1,
            is_only_one: false,
            stay: None,
            is_pet: false,
            hurts_for: Duration::ZERO,
            corpses: 0,
            is_free: false,
        }
    }

    /// It leaves so many corpses that can be used.
    pub fn corpses(mut self, count: u32) -> Self {
        self.corpses = count;
        self
    }

    /// Its number in the game.
    pub fn model(mut self, model: u32) -> Self {
        self.model = model;
        self
    }

    /// So many can be there at once. The oldest one dies for another one.
    pub fn most(mut self, count: usize) -> Self {
        self.most = count;
        self
    }

    /// So many come from one corpse.
    pub fn count(mut self, count: usize) -> Self {
        self.count = count;
        self
    }

    /// It never has a master, and fights everybody.
    // https://wiki.guildwars.com/wiki/Masterless_minion
    pub fn free(mut self) -> Self {
        self.is_free = true;
        self
    }

    /// Its master can have only one like it.
    pub fn only_one(mut self) -> Self {
        self.is_only_one = true;
        self
    }

    /// A pet comes without a skill and lives until somebody kills it. Then its master can use no skill for this time.
    pub fn as_pet(mut self, hurts_for: Duration) -> Self {
        self.is_pet = true;
        self.hurts_for = hurts_for;
        self
    }

    /// Something that it always has on, and that its master has made.
    pub fn stays(mut self, stay: Stay) -> Self {
        self.stay = Some(stay);
        self
    }
}

/// How a spirit protects allies, but no spirits, in its range. It pays with its own health.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guard {
    /// No hit takes more than this percent of the health.
    Limit { percent: u32, costs: u32 },
    /// Each hit takes this much less, and the spirit loses it instead.
    Less(u32),
    /// Chance in percent to block an attack.
    Block { percent: u32, costs: u32 },
}

/// Something that stays on somebody now.
#[derive(Clone, Debug)]
pub(crate) struct Staying {
    pub skill: gw_core::SkillId,
    pub kind: SkillKind,
    pub by: gw_core::AgentId,
    pub since: Duration,
    pub until: Duration,
    pub times: Option<u32>,
    /// How often it has made a hit weaker.
    pub used: u32,
    /// Damage of the hardest hit since it is on.
    pub hardest_hit: f32,
    /// Which of those that spread it is. `None` as long as nobody has looked.
    pub outbreak: Option<u32>,
    pub stay: Stay,
}

/// A trap, well or ward that lies somewhere.
#[derive(Clone, Debug)]
pub(crate) struct Laid {
    pub until: Duration,
    pub place: Position,
    pub by: gw_core::AgentId,
    pub cause: (gw_core::SkillId, SkillKind),
    pub what: LaidWhat,
}

#[derive(Clone, Debug)]
pub(crate) enum LaidWhat {
    Trap(Trap),
    Zone(LaidZone),
}

/// See [`Zone`].
#[derive(Clone, Debug)]
pub(crate) struct LaidZone {
    pub range: f32,
    pub is_for: ZoneFor,
    pub stay: Arc<Stay>,
}

#[derive(Clone, Debug)]
pub(crate) struct Trap {
    pub deeds: Vec<Deed>,
    /// Those near enough to set it off, a moment ago.
    pub near: Vec<gw_core::AgentId>,
    pub goes_off: Option<Duration>,
}

/// A deed that happens later at a place.
#[derive(Clone, Debug)]
pub(crate) struct Pending {
    pub at: Duration,
    pub place: Position,
    pub target: Option<gw_core::AgentId>,
    pub by: gw_core::AgentId,
    pub cause: (gw_core::SkillId, SkillKind),
    pub deeds: Vec<Deed>,
}

/// The second hit of two daggers, on its way.
#[derive(Clone, Debug)]
pub(crate) struct SecondStrike {
    pub at: Duration,
    pub by: gw_core::AgentId,
    pub target: gw_core::AgentId,
    /// Not for an attack without a skill.
    pub skill: Option<crate::scenario::SimSkill>,
}

/// Always the same numbers for the same start, so that a run can be repeated.
#[derive(Clone, Debug)]
pub(crate) struct Dice(pub u64);

impl Dice {
    /// From 0 to just below 1.
    pub fn roll(&mut self) -> f32 {
        // SplitMix64, https://prng.di.unimi.it/splitmix64.c (public domain)
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut next = self.0;
        next = (next ^ (next >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        next = (next ^ (next >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((next ^ (next >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn between(&mut self, (low, high): (u32, u32)) -> f32 {
        low as f32 + (high.saturating_sub(low)) as f32 * self.roll()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The example of the wiki: 64 with 14 Hammer Mastery.
    #[test]
    fn ranks_above_12_make_attacks_less_stronger() {
        assert_eq!(Fighter::new(20).strength(Some(14)), 64.0);
        assert_eq!(Fighter::new(20).strength(Some(12)), 60.0);
        // 14 ranks count fully at level 24: 5 x 14 + 2 x 4
        assert_eq!(Fighter::new(24).strength(Some(18)), 78.0);
        assert_eq!(Fighter::new(24).strength(None), 72.0);
        // And 13.5 at level 23
        assert_eq!(Fighter::new(23).strength(Some(14)), 68.5);
    }

    /// Of a sword with 15 to 22, 2 of 7 hits are 20 or more by themselves. The others become one of the eight numbers from 20 to 27,
    /// of which five are above 22: 5 / 7 x 5 / 8 = 45%.
    #[test]
    fn weak_hits_of_weapons_in_hard_mode_are_thrown_again() {
        let sword = Fighter::new(24).weapon((15, 22), DamageKind::Slashing, ms(1_330));
        let sword = sword.weapon_harder(20, 27);
        let mut dice = Dice(1);
        let all: Vec<_> = (0..4_000).map(|_| sword.rolls(&mut dice)).collect();
        assert!(all.iter().all(|it| (20.0..=27.0).contains(it)));
        let above: Vec<_> = all.iter().filter(|it| **it > 22.0).collect();
        assert!(above.iter().all(|it| it.fract() == 0.0));
        let part = above.len() as f32 / 4_000.0;
        assert!((part - 0.446).abs() < 0.03, "{part}");
    }

    /// In percent. Measured by players and in recordings: about the rank between two of level 20, nearly always against level 1,
    /// and nearly never with a wand.
    #[test]
    fn levels_and_the_rank_with_the_weapon_decide_how_many_attacks_are_critical() {
        let part = |own, rank, level, more| {
            let part = Fighter::new(own).part_critical(rank, level, more);
            (part * 1_000.0).round() / 10.0
        };
        // 160 - 300 + 48 + 72 - 100 = -120, so 1 of 17. Of the other 16, 12 in 100: 1 - 0.88 x 16 / 17
        assert_eq!(part(20, Some(12), 20, 0), 17.2);
        assert_eq!(part(20, Some(12), 1, 0), 98.1);
        assert_eq!(part(20, None, 20, 0), 0.4);
        // 20 in 100 of the rest by Critical Strikes: 1 - 0.8282 x 0.8
        assert_eq!(part(20, Some(12), 20, 20), 33.7);
    }
}
