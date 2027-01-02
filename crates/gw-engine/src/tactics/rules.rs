//! What the rule files say about skills.

use std::collections::{HashMap, HashSet};

use gw_core::{AttributeId, Profession, Skill, SkillId, Skillbar, Strike, range};
use gw_data::skills;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use super::swaps::Swap;

/// What sort of skill it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The three dagger attacks. Each gives its combo point when it hits.
    Lead,
    OffHand,
    Dual,
    /// Any other attack.
    Attack,
    Spell,
    Hex,
    Enchantment,
    /// Only one can be active at a time.
    Stance,
    Signet,
    Shout,
    Chant,
    Echo,
    /// Only one can be active at a time.
    Preparation,
    /// Only one can be active at a time.
    Glyph,
    /// Only one can be active at a time.
    Form,
    Trap,
    Ward,
    /// Uses up a corpse.
    Well,
    /// Binding rituals and nature rituals.
    Spirit,
    WeaponSpell,
    /// The player holds something then, and cannot attack until it is dropped. Only one can be held at a time.
    ItemSpell,
    /// Done by the pet, so nothing that happens to the player's weapon matters.
    PetAttack,
    Skill,
}

impl Kind {
    /// It is done with the weapon, so it can miss and be blocked.
    pub fn is_attack(self) -> bool {
        matches!(self, Self::Lead | Self::OffHand | Self::Dual | Self::Attack)
    }

    /// A second one ends the first.
    pub fn is_only_one(self) -> bool {
        matches!(
            self,
            Self::Stance | Self::Preparation | Self::Glyph | Self::Form | Self::ItemSpell
        )
    }

    /// What an interrupt for spells and chants stops.
    pub fn is_spell(self) -> bool {
        matches!(
            self,
            Self::Spell
                | Self::Hex
                | Self::Enchantment
                | Self::Chant
                | Self::Ward
                | Self::Well
                | Self::WeaponSpell
                | Self::ItemSpell
        )
    }

    /// Stays on the player for a while.
    fn is_lasting(self) -> bool {
        self.is_only_one()
            || matches!(
                self,
                Self::Enchantment | Self::Chant | Self::Echo | Self::ItemSpell | Self::WeaponSpell
            )
    }

    fn is_for_player(self) -> bool {
        self.is_lasting() && self != Self::WeaponSpell
            || matches!(self, Self::Trap | Self::Ward | Self::Well | Self::Spirit)
    }

    fn step(self) -> Option<Combo> {
        match self {
            Self::Lead => Some(Combo::Lead),
            Self::OffHand => Some(Combo::OffHand),
            Self::Dual => Some(Combo::Dual),
            _ => None,
        }
    }
}

/// The combo point on a foe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Combo {
    None,
    Lead,
    OffHand,
    Dual,
}

impl Combo {
    /// `None` for a number that is not known.
    pub fn of(strike: Option<Strike>) -> Option<Self> {
        match strike {
            None => Some(Self::None),
            Some(Strike::Lead) => Some(Self::Lead),
            Some(Strike::OffHand) => Some(Self::OffHand),
            Some(Strike::Dual) => Some(Self::Dual),
            Some(Strike::Other(_)) => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Lead => "lead",
            Self::OffHand => "off_hand",
            Self::Dual => "dual",
        }
    }
}

/// Whom a skill is used on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Aim {
    /// The foe that is being attacked.
    Foe,
    /// The nearest foe for which everything fits.
    AnyFoe,
    /// The foe with the most others next to it.
    MostGroupedFoe,
    #[serde(rename = "self")]
    Myself,
    /// The one of the party with the lowest health, also the player.
    Ally,
    /// The same without the player.
    OtherAlly,
    /// The one of the party that is closest to the foe that is attacked, also the player.
    FrontAlly,
    DeadAlly,
}

macro_rules! states {
    ($($(#[$doc:meta])* $state:ident $name:literal)*) => {
        /// Something that is true or not about the player or a target.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum State {
            $($(#[$doc])* $state,)*
        }

        impl State {
            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$state => $name,)*
                }
            }
        }
    };
}

states! {
    Enchanted "enchanted"
    Hexed "hexed"
    /// Has any condition.
    Conditioned "conditioned"
    Bleeding "bleeding"
    Poisoned "poisoned"
    DeepWound "deep_wound"
    KnockedDown "knocked_down"
    Moving "moving"
    /// Uses a skill.
    Casting "casting"
    /// Uses a spell or a chant. Skills without a rule, such as those of monsters, count as spells.
    CastingSpell "casting_spell"
    /// Strikes or shoots with its weapon, so its target is in reach.
    Attacking "attacking"
    /// Only seen on the player.
    Blind "blind"
    /// Only seen on the player.
    Crippled "crippled"
    /// Only seen on the player.
    Dazed "dazed"
    /// Only seen on the player.
    Weakness "weakness"
    /// Only seen on the player.
    Burning "burning"
    /// Only seen on the player.
    Disease "disease"
    /// Only for targets.
    Boss "boss"
    /// Only for targets. Its first profession is one that casts spells.
    Caster "caster"
    /// Only for targets. Its first profession is one that fights with weapons.
    Martial "martial"
    /// Only seen on the player: something that is not a weapon, such as the ashes of an item spell.
    Holding "holding"
    /// Only for targets. The game does not show it: an attack skill has just failed to hit, though the player was not blind.
    Blocking "blocking"
}

impl State {
    fn is_for_self(self) -> bool {
        !matches!(
            self,
            Self::Boss | Self::Blocking | Self::Caster | Self::Martial
        )
    }

    /// Something that others can take away.
    fn is_harm(self) -> bool {
        matches!(
            self,
            Self::Hexed | Self::Conditioned | Self::Bleeding | Self::Poisoned | Self::DeepWound
        )
    }

    fn is_for_target(self) -> bool {
        !matches!(
            self,
            Self::Blind
                | Self::Crippled
                | Self::Dazed
                | Self::Weakness
                | Self::Burning
                | Self::Disease
                | Self::Holding
        )
    }
}

/// One or several of them.
fn one_or_many<'de, D, T>(from: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    let value = Value::deserialize(from)?;
    let values = match value {
        Value::Array(values) => values,
        value => vec![value],
    };
    let read = |value| T::deserialize(value).map_err(D::Error::custom);
    values.into_iter().map(read).collect()
}

/// The skills with these names.
fn skill_names<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<SkillId>, D::Error> {
    let names: Vec<String> = one_or_many(from)?;
    let mut ids = Vec::new();
    for name in names {
        let before = ids.len();
        ids.extend(skills::by_name(&name));
        if ids.len() == before {
            return Err(D::Error::custom(format!(
                "there is no skill named \"{name}\""
            )));
        }
    }
    Ok(ids)
}

fn profession<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Profession>, D::Error> {
    let name = String::deserialize(from)?;
    let found = Profession::ALL
        .into_iter()
        .find(|it| it.name().eq_ignore_ascii_case(&name));
    let missing = || D::Error::custom(format!("there is no profession named \"{name}\""));
    found.ok_or_else(missing).map(Some)
}

fn attribute<'de, D: Deserializer<'de>>(from: D) -> Result<Option<AttributeId>, D::Error> {
    let name = String::deserialize(from)?;
    let missing = || D::Error::custom(format!("there is no attribute named \"{name}\""));
    let found = skills::attribute(&name).ok_or_else(missing)?;
    Ok(Some(AttributeId(found.0)))
}

/// A number, or a name such as `"earshot"`. `"half"` is that of half range spells.
fn distance<'de, D: Deserializer<'de>>(from: D) -> Result<Option<f32>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Distance {
        Number(f32),
        Name(String),
    }
    match Distance::deserialize(from)? {
        Distance::Number(number) if number > 0.0 => Ok(Some(number)),
        Distance::Number(_) => Err(D::Error::custom("a distance has to be more than 0")),
        Distance::Name(name) if name == "half" => Ok(Some(range::exact::SPELL / 2.0)),
        Distance::Name(name) => match range::by_name(&name) {
            Some(range) => Ok(Some(range)),
            None => Err(D::Error::custom(format!(
                "there is no range named \"{name}\""
            ))),
        },
    }
}

/// How many of the party are in need. The player counts too.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Allies {
    /// At least so many.
    pub count: usize,
    /// Only those with less health. A part of 1.
    #[serde(default)]
    pub health_below: Option<f32>,
    /// Only those that are, for example, conditioned.
    #[serde(default)]
    pub is: Option<State>,
    /// Only those this close to the player. Left out: as far as a spell reaches.
    #[serde(default, deserialize_with = "distance")]
    pub range: Option<f32>,
}

/// How many of the spirits that the player has made itself are in need. Those of heroes do not count.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnSpirits {
    /// At least so many.
    pub count: usize,
    /// Only those with less health. A part of 1.
    #[serde(default)]
    pub health_below: Option<f32>,
    /// Only those too far away from the foe to attack it, if they could do so from where the player stands.
    #[serde(default)]
    pub out_of_reach: bool,
}

/// How many skills of the player recharge.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recharging {
    /// At least so many.
    pub count: usize,
    #[serde(deserialize_with = "skill_names")]
    pub skills: Vec<SkillId>,
}

/// Which skill the next one should be, for one that makes the next one better, such as a glyph.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Primes {
    /// The next skill of this sort uses it up. `spell` stands for all spells, and `attack` for all attacks.
    pub next: Kind,
    /// Only these are worth it. Left out: all for which the rest fits.
    #[serde(default, deserialize_with = "skill_names")]
    pub skills: Vec<SkillId>,
    #[serde(default, deserialize_with = "skill_names")]
    pub not: Vec<SkillId>,
    /// They are for foes.
    #[serde(default)]
    pub on_foe: bool,
    /// They cost at least so much energy, recharge for so many seconds, or take so many to use.
    #[serde(default)]
    pub energy: u32,
    #[serde(default)]
    pub recharge: f32,
    #[serde(default)]
    pub activation: f32,
}

impl Primes {
    /// Whether this skill would use it up.
    pub(super) fn is_for(&self, kind: Kind) -> bool {
        match self.next {
            Kind::Spell => kind.is_spell(),
            Kind::Attack => kind.is_attack(),
            next => next == kind,
        }
    }

    /// Whether it is for this skill.
    pub(super) fn is_worth_it(&self, rule: &SkillRule, skill: &Skill) -> bool {
        self.is_for(rule.kind)
            && (self.skills.is_empty() || self.skills.contains(&skill.id))
            && !self.not.contains(&skill.id)
            && (!self.on_foe || rule.is_for_foe())
            && skill.energy >= self.energy
            && skill.recharge.as_secs_f32() >= self.recharge
            && skill.activation.as_secs_f32() >= self.activation
    }
}

/// What other skills cost less while the effect of this one is on the player.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cheaper {
    /// Only skills of one of these sorts. `spell` stands for all spells, and `attack` for all attacks.
    #[serde(deserialize_with = "one_or_many")]
    pub of: Vec<Kind>,
    /// Only skills of this profession.
    #[serde(default, deserialize_with = "profession")]
    pub profession: Option<Profession>,
    /// So many points of energy less, with rank 0 and with rank 15 in the attribute.
    #[serde(default)]
    pub energy: [f32; 2],
    /// The same as percent of what they cost.
    #[serde(default)]
    pub percent: [f32; 2],
    /// Left out: the ranks make no difference, and the first number counts.
    #[serde(default, deserialize_with = "attribute")]
    pub attribute: Option<AttributeId>,
    /// It is never less than that.
    #[serde(default)]
    pub at_least: u32,
}

impl Cheaper {
    /// What a skill costs then.
    pub(super) fn cost(
        &self,
        kind: Kind,
        skill: &Skill,
        usual: f32,
        rank: impl Fn(AttributeId) -> u32,
    ) -> f32 {
        let is_of = |of: &Kind| match of {
            Kind::Spell => kind.is_spell(),
            Kind::Attack => kind.is_attack(),
            of => *of == kind,
        };
        let is_its = self.profession.is_none() || self.profession == skill.profession;
        if !is_its || !self.of.iter().any(is_of) {
            return usual;
        }
        let part = self.attribute.map_or(0.0, |id| rank(id) as f32 / 15.0);
        let now = |[from, to]: [f32; 2]| (from + (to - from) * part).floor();
        let less = now(self.energy) + (usual * now(self.percent) / 100.0).floor();
        (usual - less).max(usual.min(self.at_least as f32))
    }
}

/// What has to be true. Everything that is left out does not matter.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Conditions {
    /// The combo point on the target is one of these.
    #[serde(deserialize_with = "one_or_many")]
    pub combo: Vec<Combo>,
    /// About the player.
    #[serde(rename = "self", deserialize_with = "one_or_many")]
    pub myself: Vec<State>,
    #[serde(deserialize_with = "one_or_many")]
    pub target: Vec<State>,
    /// An effect of these skills is on the player.
    #[serde(deserialize_with = "skill_names")]
    pub self_has: Vec<SkillId>,
    /// Parts of 1.
    pub self_health_below: Option<f32>,
    pub self_health_above: Option<f32>,
    /// Points.
    pub self_energy_below: Option<f32>,
    pub self_energy_above: Option<f32>,
    /// Parts of 1.
    pub target_health_below: Option<f32>,
    pub target_health_above: Option<f32>,
    /// Seconds. By what it has lost lately, the target will be dead by then, or not before.
    pub target_dies_within: Option<f32>,
    pub target_lives_for: Option<f32>,
    #[serde(deserialize_with = "distance")]
    pub target_farther_than: Option<f32>,
    #[serde(deserialize_with = "distance")]
    pub target_closer_than: Option<f32>,
    /// At least so many foes are nearby.
    pub foes_near_self: Option<usize>,
    /// The same around the target, which counts too.
    pub foes_near_target: Option<usize>,
    /// At least so many of the party are in need.
    pub allies: Option<Allies>,
    /// At least so many of the party are dead.
    pub dead_allies: Option<usize>,
    /// At least so many corpses are in earshot. It cannot be seen whether one was used already.
    pub corpses_near: Option<usize>,
    /// At least so many foes are nearby the corpse that is the nearest one to the target.
    pub foes_near_corpse: Option<usize>,
    /// At least so many spirits of the party are in earshot.
    pub spirits_near: Option<usize>,
    /// At least so many of the spirits that the player has made are in need.
    pub own_spirits: Option<OwnSpirits>,
    /// None of these skills recharges. Those that are not on the bar do not matter.
    #[serde(deserialize_with = "skill_names")]
    pub ready: Vec<SkillId>,
    /// At least so many of these skills recharge.
    pub recharging: Option<Recharging>,
}

impl Conditions {
    fn check(&self) -> Result<(), String> {
        if let Some(state) = self.myself.iter().find(|state| !state.is_for_self()) {
            return Err(format!("\"{}\" is only known of targets", state.name()));
        }
        if let Some(state) = self.target.iter().find(|state| !state.is_for_target()) {
            return Err(format!(
                "\"{}\" cannot be seen on others, only on the player",
                state.name()
            ));
        }
        let parts = [
            self.self_health_below,
            self.self_health_above,
            self.target_health_below,
            self.target_health_above,
            self.allies.and_then(|allies| allies.health_below),
            self.own_spirits.and_then(|spirits| spirits.health_below),
        ];
        if let Some(state) = self.allies.and_then(|allies| allies.is)
            && !state.is_for_target()
        {
            return Err(format!(
                "\"{}\" cannot be seen on others, only on the player",
                state.name()
            ));
        }
        if parts
            .into_iter()
            .flatten()
            .any(|part| !(0.0..=1.0).contains(&part))
        {
            return Err("health is a part of 1, such as 0.5".into());
        }
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Whether a skill is used as soon as foes are near, on the way to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BeforeFight {
    No,
    Also,
    /// Not in the fight, because it takes too long for that.
    Only,
}

/// All that is known about using one skill.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillRule {
    #[serde(rename = "type")]
    pub kind: Kind,
    /// False: the engine never uses it.
    #[serde(rename = "use", default = "yes")]
    pub is_used: bool,
    /// Left out: the player for what stays on or around it, the ally in front for weapon spells, otherwise the foe that is
    /// attacked.
    #[serde(default)]
    target: Option<Aim>,
    /// Of all skills that can be used now, the one with the highest priority is.
    #[serde(default = "default_priority")]
    pub priority: i32,
    /// All of it has to be true.
    #[serde(default)]
    pub requires: Conditions,
    /// All of at least one of these has to be true, on top of `requires`.
    #[serde(default)]
    pub requires_any: Vec<Conditions>,
    /// None of it may be true.
    #[serde(default)]
    pub forbids: Conditions,
    /// If all of it is true, the priority is higher by `prefer_by`.
    #[serde(default)]
    pub prefer_when: Conditions,
    #[serde(default = "default_prefer_by")]
    pub prefer_by: i32,
    /// Only used on targets this close. Left out: the player walks up to the target.
    #[serde(default, deserialize_with = "distance")]
    pub range: Option<f32>,
    /// An attack that a foe cannot block.
    #[serde(default)]
    pub unblockable: bool,
    /// The combo point it gives without being such an attack.
    #[serde(default)]
    counts_as: Option<Combo>,
    /// Not used while its effect is still on the player. Left out: yes for what stays on the player.
    #[serde(default)]
    keep_up: Option<bool>,
    /// Not used again on the same target for so many seconds. For effects on others, which cannot be seen.
    #[serde(default)]
    pub again_after: f32,
    /// It reaches foes this close to the target too, so `again_after` counts for them as well.
    #[serde(default, deserialize_with = "distance")]
    pub spreads: Option<f32>,
    /// It makes spirits, and is not used again while they stand. Left out: yes for rituals.
    #[serde(default)]
    makes_spirits: Option<bool>,
    /// How far the spirits that it makes reach. Left out: as far as spirits attack. Those further away from
    /// all foes are of no use.
    #[serde(default, deserialize_with = "distance")]
    pub spirit_reach: Option<f32>,
    /// It is held back as long as a skill that needs the combo point which is there now is ready within so many seconds.
    #[serde(default)]
    pub waits_for_combo: f32,
    /// Left out: `also` for enchantments, forms, preparations and glyphs that stay on the player.
    #[serde(default)]
    before_fight: Option<BeforeFight>,
    /// It makes the next skill better, so it is only used if there is one for it.
    #[serde(default)]
    pub primes: Option<Primes>,
    /// It does something only to foes next to the player. Not needed for touch skills, and for spells that require `foes_near_self`.
    #[serde(default, rename = "close")]
    is_close: bool,
    /// Costs no energy while an effect of these skills is on the player.
    #[serde(default, deserialize_with = "skill_names")]
    pub free_with: Vec<SkillId>,
    /// While its effect is on the player, other skills cost less.
    #[serde(default)]
    pub cheaper: Option<Cheaper>,
    /// The ashes that the player holds since then are dropped as soon as all of one of these is true. Left out: they are held until
    /// their time is over.
    #[serde(default, deserialize_with = "one_or_many")]
    pub drop_when: Vec<Conditions>,
    /// For whoever reads the file.
    #[serde(default)]
    pub note: Option<String>,
}

fn yes() -> bool {
    true
}

fn default_priority() -> i32 {
    50
}

fn default_prefer_by() -> i32 {
    25
}

/// Below all skills with rules.
const WITHOUT_RULE: i32 = 20;

impl SkillRule {
    /// For a skill that no file says anything about: on the foe, whenever it is ready, as without rules.
    pub(super) fn without_file() -> Self {
        Self {
            kind: Kind::Skill,
            is_used: true,
            target: None,
            priority: WITHOUT_RULE,
            requires: Conditions::default(),
            requires_any: Vec::new(),
            forbids: Conditions::default(),
            prefer_when: Conditions::default(),
            prefer_by: 0,
            range: None,
            unblockable: false,
            counts_as: None,
            keep_up: Some(false),
            again_after: 0.0,
            spreads: None,
            makes_spirits: None,
            spirit_reach: None,
            waits_for_combo: 0.0,
            before_fight: Some(BeforeFight::No),
            primes: None,
            is_close: false,
            free_with: Vec::new(),
            cheaper: None,
            drop_when: Vec::new(),
            note: None,
        }
    }

    /// What a file says that makes no sense.
    pub fn check(&self) -> Result<(), String> {
        for (name, conditions) in [
            ("requires", &self.requires),
            ("forbids", &self.forbids),
            ("prefer_when", &self.prefer_when),
        ] {
            conditions.check().map_err(|why| format!("{name}: {why}"))?;
        }
        if let Some(primes) = &self.primes
            && !(primes.recharge >= 0.0 && primes.activation >= 0.0)
        {
            return Err("primes: seconds cannot be less than 0".into());
        }
        for conditions in &self.requires_any {
            let checked = conditions.check();
            checked.map_err(|why| format!("requires_any: {why}"))?;
        }
        for conditions in &self.drop_when {
            let checked = conditions.check();
            checked.map_err(|why| format!("drop_when: {why}"))?;
        }
        if !self.drop_when.is_empty() && self.kind != Kind::ItemSpell {
            return Err("drop_when is only for an item_spell".into());
        }
        let is_for_foe = matches!(self.aim(), Aim::Foe | Aim::AnyFoe | Aim::MostGroupedFoe);
        if self.kind.is_attack() && !is_for_foe {
            return Err("an attack is for a foe".into());
        }
        if self.kind.step().is_some() && self.aim() != Aim::Foe {
            return Err("this attack always goes to \"foe\", or the combo would be lost".into());
        }
        if !(0.0..=600.0).contains(&self.again_after) {
            return Err("again_after is a number of seconds from 0 to 600".into());
        }
        if !(0.0..=15.0).contains(&self.waits_for_combo) {
            // The game forgets the combo point after about that time
            return Err("waits_for_combo is a number of seconds from 0 to 15".into());
        }
        Ok(())
    }

    pub fn aim(&self) -> Aim {
        self.target.unwrap_or(match self.kind {
            Kind::WeaponSpell => Aim::FrontAlly,
            kind if kind.is_for_player() => Aim::Myself,
            _ => Aim::Foe,
        })
    }

    /// It takes the first target that fits, and not the one for which its priority is the highest. Heals do, as the first one has the
    /// least health, and so does what is for the attacked foe.
    pub(super) fn takes_first_target(&self) -> bool {
        self.requires.target_health_below.is_some() || self.aim() == Aim::Foe
    }

    /// The combo point that is there after it has hit.
    pub fn step(&self) -> Option<Combo> {
        self.counts_as.or(self.kind.step())
    }

    pub fn is_kept_up(&self) -> bool {
        self.keep_up
            .unwrap_or(self.kind.is_lasting() && self.aim() == Aim::Myself)
    }

    pub(super) fn is_for_foe(&self) -> bool {
        matches!(self.aim(), Aim::Foe | Aim::AnyFoe | Aim::MostGroupedFoe)
    }

    /// It is for foes right next to the player.
    pub(super) fn is_for_close(&self) -> bool {
        let is_touch =
            self.is_for_foe() && self.range.is_some_and(|it| it <= range::exact::ADJACENT);
        let is_around = matches!(self.kind, Kind::Spell | Kind::Signet | Kind::Skill)
            && self.requires.foes_near_self.is_some();
        self.is_close || is_touch || is_around
    }

    /// Better used just before a fight than in it.
    pub fn is_for_before_fights(&self) -> bool {
        let is_usual = matches!(
            self.kind,
            Kind::Enchantment | Kind::Form | Kind::Preparation | Kind::Glyph
        );
        match self.before_fight {
            Some(when) => when != BeforeFight::No,
            None => is_usual && self.is_kept_up(),
        }
    }

    pub fn is_only_for_before_fights(&self) -> bool {
        self.before_fight == Some(BeforeFight::Only)
    }

    /// It is for spirits of the player that are too far away.
    pub fn calls_spirits(&self) -> bool {
        let conditions = std::iter::once(&self.requires).chain(&self.requires_any);
        let mut wanted = conditions.filter_map(|conditions| conditions.own_spirits);
        wanted.any(|spirits| spirits.out_of_reach)
    }

    pub fn makes_spirits(&self) -> bool {
        self.makes_spirits.unwrap_or(self.kind == Kind::Spirit)
    }

    /// How far its spirits help or attack.
    // https://wiki.guildwars.com/wiki/Attack_spirit: "attacks at longbow range"
    pub fn spirits_reach(&self) -> f32 {
        self.spirit_reach.unwrap_or(range::exact::LONGBOW)
    }

    /// It is for somebody who is in need, so it can also be used when no foe is left. What only protects is not used then.
    pub fn helps_after_fights(&self) -> bool {
        if !matches!(
            self.kind,
            Kind::Spell | Kind::Signet | Kind::Shout | Kind::Skill
        ) && self.aim() != Aim::DeadAlly
        {
            return false;
        }
        let mut needs = std::iter::once(&self.requires).chain(&self.requires_any);
        match self.aim() {
            Aim::DeadAlly => true,
            Aim::Ally | Aim::OtherAlly | Aim::FrontAlly => needs.any(|needs| {
                let is_harm = |state: &State| state.is_harm();
                needs.target_health_below.is_some() || needs.target.iter().any(is_harm)
            }),
            Aim::Myself => {
                let are_hurt = |allies: Allies| {
                    allies.health_below.is_some() || allies.is.is_some_and(State::is_harm)
                };
                needs.any(|needs| {
                    needs.self_health_below.is_some() || needs.allies.is_some_and(are_hurt)
                })
            }
            Aim::Foe | Aim::AnyFoe | Aim::MostGroupedFoe => false,
        }
    }
}

/// Other rules for a skill bar with certain skills.
#[derive(Clone, Debug, PartialEq)]
pub struct BuildRules {
    pub name: String,
    /// Used when all of these are on the bar. A name can stand for several skills: one of each group is enough.
    pub needs: Vec<Vec<SkillId>>,
    pub rules: HashMap<SkillId, SkillRule>,
}

impl BuildRules {
    fn fits(&self, bar: &Skillbar) -> bool {
        self.needs
            .iter()
            .all(|ids| ids.iter().any(|id| has(bar, *id)))
    }
}

fn has(bar: &Skillbar, id: SkillId) -> bool {
    bar.slots.iter().any(|slot| slot.skill == Some(id))
}

/// The rules of all skills.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RuleBook {
    rules: HashMap<SkillId, SkillRule>,
    /// Those that belong to a profession.
    of_classes: HashSet<SkillId>,
    builds: Vec<BuildRules>,
    swaps: Vec<Swap>,
}

impl RuleBook {
    /// `common` are the rules of skills without a profession.
    pub fn new(
        common: HashMap<SkillId, SkillRule>,
        classes: HashMap<SkillId, SkillRule>,
        builds: Vec<BuildRules>,
    ) -> Self {
        let of_classes = classes.keys().copied().collect();
        let mut rules = common;
        rules.extend(classes);
        Self {
            rules,
            of_classes,
            builds,
            swaps: Vec::new(),
        }
    }

    /// The player has other weapon sets besides the first one. It always goes back to that.
    pub fn with_swaps(mut self, swaps: Vec<Swap>) -> Self {
        self.swaps = swaps;
        self
    }

    pub(super) fn swaps(&self) -> &[Swap] {
        &self.swaps
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    pub fn has_rule(&self, id: SkillId) -> bool {
        self.rules.contains_key(&id)
    }

    /// Whether to fight by rules with this bar: only if there are some for a skill of a profession on it, or for every skill on
    /// it, like on the bar that Ursan Blessing gives. Otherwise its skills are used from 1 to 8, so that a profession without a
    /// file fights as before.
    pub fn is_for(&self, bar: &Skillbar) -> bool {
        let mut on_bar = bar.slots.iter().filter_map(|slot| slot.skill).peekable();
        let is_known = on_bar.peek().is_some() && on_bar.all(|id| self.has_rule(id));
        is_known || self.of_classes.iter().any(|id| has(bar, *id))
    }

    pub fn build_for(&self, bar: &Skillbar) -> Option<&BuildRules> {
        // The one that says most about the bar
        let fitting = self.builds.iter().filter(|build| build.fits(bar));
        fitting.max_by_key(|build| build.needs.len())
    }

    /// `None` without a rule.
    pub fn rule<'a>(&'a self, id: SkillId, build: Option<&'a BuildRules>) -> Option<&'a SkillRule> {
        build
            .and_then(|build| build.rules.get(&id))
            .or_else(|| self.rules.get(&id))
    }
}
