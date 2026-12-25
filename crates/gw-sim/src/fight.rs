//! What is needed to fight by the rules of the game: armor, energy, hexes, conditions, interrupts and spirits.
//!
//! Whoever has a [`Fighter`] does, and its skills do what their [`Deed`]s say. All others fight in the simple way of the rest of
//! this crate, so that tests stay easy to follow. The numbers come from outside, such as from the database of the wiki.

use std::time::Duration;

use gw_core::Position;

use crate::ms;

/// How somebody fights. What it starts with is that of a creature without anything special.
#[derive(Clone, Debug)]
pub struct Fighter {
    pub(crate) level: u32,
    pub(crate) armor: i32,
    pub(crate) armor_against: Vec<(DamageKind, i32)>,
    pub(crate) weapon: (u32, u32),
    pub(crate) weapon_kind: DamageKind,
    pub(crate) attack_time: Duration,
    pub(crate) speed: f32,
    pub(crate) energy: Option<u32>,
    pub(crate) energy_pips: f32,
    pub(crate) health_pips: f32,
    pub(crate) less_damage: u32,
    pub(crate) shell: u32,
    pub(crate) explodes: Option<(u32, f32)>,
    pub(crate) attacks_faster: u32,
    pub(crate) casts_in: f32,
    pub(crate) recharges_in: f32,
    pub(crate) deals: f32,
    pub(crate) spirits_stronger: u32,
    pub(crate) strike_level: Option<u32>,
    pub(crate) pierces: u32,
    pub(crate) ignores: u32,
    pub(crate) criticals: u32,
    pub(crate) critical_energy: u32,
    pub(crate) energy_of_dead: u32,
    pub(crate) more_armor: Vec<MoreArmor>,
    pub(crate) lent_armor: i32,
    pub(crate) lent_health: u32,
    pub(crate) less_from: Vec<LessDamage>,
    pub(crate) creature: Option<String>,
    pub(crate) more_health: Vec<(While, u32)>,
    pub(crate) more_energy: Vec<(While, u32)>,
    pub(crate) shorter_conditions: Vec<Condition>,
    pub(crate) shorter_hexes: u32,
    pub(crate) upgrades: WeaponUpgrades,
}

/// Armor that only counts at times, as that of most insignias.
#[derive(Clone, Debug, PartialEq)]
pub struct MoreArmor {
    pub when: While,
    /// Only against these kinds of damage. Empty: against all.
    pub against: Vec<DamageKind>,
    /// Only against such creatures, for example `Charr`. Empty: against all.
    pub from: Vec<String>,
    pub points: i32,
}

/// Takes something off each hit, as runes of absorption do.
#[derive(Clone, Debug, PartialEq)]
pub struct LessDamage {
    pub when: While,
    /// Only from this kind of damage.
    pub from: DamageKind,
    /// Below 0 it is more damage instead.
    pub points: i32,
    /// In percent, how often it works.
    pub chance: u32,
}

/// What upgrades of a weapon add to its attacks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WeaponUpgrades {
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
    /// It has a stance, weapon spell, preparation, or a shout, echo or chant on it.
    Has(SkillKind),
    Attacking,
    UsingSkill,
    /// Of its own.
    Spirits(usize),
    Minions(usize),
    /// So many of its skills are recharging.
    Recharging(usize),
    /// Less than so many percent of its health are left.
    HealthBelow(u32),
    HealthAbove(u32),
}

/// `Physical` is blunt, piercing or slashing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamageKind {
    Physical,
    Cold,
    Earth,
    Fire,
    Lightning,
    Holy,
    /// Such as chaos and shadow damage. Armor protects from it all the same.
    Other,
}

impl Fighter {
    pub fn new(level: u32) -> Self {
        Self {
            level,
            armor: 3 * level as i32,
            armor_against: Vec::new(),
            weapon: (11, 22),
            weapon_kind: DamageKind::Physical,
            attack_time: ms(1_750),
            speed: 288.0,
            energy: None,
            energy_pips: 4.0,
            health_pips: 0.0,
            less_damage: 0,
            shell: 0,
            explodes: None,
            attacks_faster: 0,
            casts_in: 1.0,
            recharges_in: 1.0,
            deals: 1.0,
            spirits_stronger: 0,
            strike_level: None,
            pierces: 0,
            ignores: 0,
            criticals: 0,
            critical_energy: 0,
            energy_of_dead: 0,
            more_armor: Vec::new(),
            less_from: Vec::new(),
            creature: None,
            more_health: Vec::new(),
            more_energy: Vec::new(),
            lent_armor: 0,
            lent_health: 0,
            shorter_conditions: Vec::new(),
            shorter_hexes: 0,
            upgrades: WeaponUpgrades::default(),
        }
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

    /// Takes so much less from all damage that armor protects from.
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

    /// The part of the usual time that casting takes.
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

    /// How strong its attacks are against armor. Three times its level if not set, as with wands and staves. Heroes take whoever
    /// has it for somebody who fights with weapons.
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

    /// So many percent of its attacks are critical, and each of them gives it this much energy.
    pub fn criticals(mut self, percent: u32, energy: u32) -> Self {
        (self.criticals, self.critical_energy) = (percent, energy);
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

    /// Health that consumables give the minions of this one. That of itself is already in its own health.
    pub fn lent_health(mut self, points: u32) -> Self {
        self.lent_health = points;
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

    /// Its own armor against this kind of damage, without skills.
    pub fn armor_of(&self, kind: DamageKind) -> i32 {
        let against = self.armor_against.iter().find(|(it, _)| *it == kind);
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
    Signet,
    Attack,
    Ritual,
    Stance,
    Preparation,
    /// Or an echo or a chant.
    Shout,
}

impl SkillKind {
    /// Hexes, enchantments and weapon spells are spells too.
    pub fn is_spell(self) -> bool {
        matches!(
            self,
            Self::Spell | Self::Hex | Self::Enchantment | Self::Weapon
        )
    }
}

/// Whom a skill can be used on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aim {
    Own,
    Foe,
    Ally,
    DeadAlly,
}

/// One thing that a skill does. They happen in their order, all to those that are there at that moment.
#[derive(Clone, Debug)]
pub struct Deed {
    pub what: Does,
    pub to: To,
    pub only_if: OnlyIf,
    /// Only for those who are one of these when the skill arrives. What whoever does it gets goes by the target instead.
    pub against: Vec<Against>,
}

impl Deed {
    pub fn new(what: Does, to: To) -> Self {
        Self {
            what,
            to,
            only_if: OnlyIf::Always,
            against: Vec::new(),
        }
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Against {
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
}

#[derive(Clone, Debug)]
pub enum Does {
    /// Armor does not protect from damage without a kind.
    Damage(u32, Option<DamageKind>),
    /// Whoever does it gets the health.
    StealHealth(u32),
    LoseHealth(u32),
    Heal(u32),
    GainEnergy(u32),
    LoseEnergy(u32),
    /// For whoever does it: so much for each ally in earshot, itself too, but not more than `most`.
    GainEnergyPerAlly {
        each: u32,
        most: u32,
    },
    /// Stops a skill being used. If only spells, others go on.
    Interrupt {
        only_spells: bool,
    },
    RemoveHex,
    RemoveEnchantment,
    RemoveConditions,
    /// More damage of the attack that this skill is.
    StrikeHarder(u32),
    /// Something that stays.
    Leaves(Stay),
    /// This happens at the same place, later.
    Later(Duration, Vec<Deed>),
    Summon(Spirit),
    /// Takes the nearest corpse of a foe for it. Only the party can.
    Raise(Minion),
    /// Whoever does it: all own minions get the health.
    HealMinions(u32),
    /// All own spirits come here.
    CallSpirits,
    /// Comes back with this health of whoever does it, and with this percent of its energy.
    Revive {
        energy: u32,
    },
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
    /// The player and the heroes, or the foes among foes, this close to whoever does it, itself too.
    Party(f32),
    /// The spirits of whoever does it, this close to it.
    Spirits(f32),
    /// The own side's spirit that is nearest to whoever does it.
    NearestSpirit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnlyIf {
    Always,
    /// This skill has interrupted something before.
    Interrupted,
    InterruptedSpell,
    /// This skill has removed something before.
    Removed,
    HexOrEnchantment,
    /// So many hexes are on the target.
    Hexes(usize),
    /// Whoever does it has less than this percent of its health.
    HealthBelow(u32),
    SpiritNear,
    /// Whoever does it is Overcast.
    Overcast,
    /// Whoever does it has more energy than the target.
    MoreEnergy,
    Enchanted,
    NotEnchanted,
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
}

impl Stay {
    /// Stays this many times as long.
    pub fn longer(mut self, times: f32) -> Self {
        self.lasts = self.lasts.mul_f32(times);
        self
    }

    pub fn new(lasts: Duration) -> Self {
        Self {
            lasts,
            condition: None,
            gives: Vec::new(),
            on: Vec::new(),
            times: None,
        }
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

    pub fn lasts(&self) -> Duration {
        self.lasts
    }

    pub fn gives(mut self, gives: Gives) -> Self {
        self.gives.push(gives);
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

/// What it changes as long as it stays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gives {
    /// Arrows, below 0 for losing health.
    HealthPips(f32),
    SlowerMove(u32),
    SlowerAttack(u32),
    Armor(i32),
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
    /// Binding rituals cost 15 less but at least 5, and can be used again at once.
    EasyRituals,
    /// Its next spell on somebody of the other side fails.
    SpellFails,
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
    /// It has made a spirit or a minion.
    Creates,
    /// It has used a skill, and nothing stopped it.
    UsesSkill,
    /// Its spell failed because of this.
    SpellFailed,
    Ends,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
}

impl Condition {
    pub(crate) fn pips(self) -> f32 {
        // https://wiki.guildwars.com/wiki/Health_degeneration
        match self {
            Self::Bleeding => -3.0,
            Self::Poison => -4.0,
            Self::Burning => -7.0,
            _ => 0.0,
        }
    }
}

/// Stays where it was made, and attacks foes that are near or protects its side.
#[derive(Clone, Debug)]
pub struct Spirit {
    pub(crate) model: u32,
    pub(crate) level: u32,
    pub(crate) lasts: Duration,
    pub(crate) count: u32,
    pub(crate) attacks: Vec<Does>,
    pub(crate) heals_master: u32,
    pub(crate) guards: Option<Guard>,
}

impl Spirit {
    pub fn new(level: u32, lasts: Duration) -> Self {
        Self {
            model: 0,
            level,
            lasts,
            count: 1,
            attacks: Vec::new(),
            heals_master: 0,
            guards: None,
        }
    }

    /// Its number in the game.
    pub fn model(mut self, model: u32) -> Self {
        self.model = model;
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

    /// With each of its attacks.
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
        !self.attacks.is_empty() || self.guards.is_some()
    }

    // Worked out from three kinds in recordings: 492 at level 15 with Spawning Power 16, 459 at 14 with 16, 395 at 13 with 13
    pub(crate) fn health(&self, more_percent: u32) -> u32 {
        20 * self.level * (100 + more_percent) / 100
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
        }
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
    pub until: Duration,
    pub times: Option<u32>,
    pub stay: Stay,
}

/// A deed that happens later at a place.
#[derive(Clone, Debug)]
pub(crate) struct Pending {
    pub at: Duration,
    pub place: Position,
    pub by: gw_core::AgentId,
    pub cause: (gw_core::SkillId, SkillKind),
    pub deeds: Vec<Deed>,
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
