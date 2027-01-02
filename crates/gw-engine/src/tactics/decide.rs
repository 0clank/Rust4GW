//! Chooses the next skill. Nothing is read or sent here.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::time::Duration;

use gw_core::{
    Agent, AgentId, AgentKind, Allegiance, AttributeId, Profession, Skill, SkillId, SkillSlot,
    range,
};

use super::losses::Losses;
use super::rules::{
    Aim, Allies, Cheaper, Combo, Conditions, Kind, OwnSpirits, Primes, RuleBook, SkillRule, State,
};
use super::spirits::Made;

/// Energy that comes back in a second, as most professions have it. Only for guessing when a skill can be paid.
const ENERGY_PER_SECOND: f32 = 4.0 / 3.0;
/// An effect that ends sooner is renewed, on top of the time that the skill takes.
const RENEW_BEFORE: Duration = Duration::from_millis(500);
/// How much less an attack counts on a foe that blocks.
const BLOCKED_LESS: i32 = 25;

/// How much more a skill counts that the player has made better with another one.
const PRIMED_MORE: i32 = 40;
/// Others do not use up what is for a skill that is ready this soon.
const PRIMED_WAITS: Duration = Duration::from_millis(1_500);
/// The end of a skill has to be this much sooner than that of the foe.
const DONE_BEFORE: Duration = Duration::from_millis(250);

/// Whatever takes this long to use is wasted on a foe that is about to die.
const SLOW: Duration = Duration::from_millis(1_500);
/// Below this part of its health, a foe that the party attacks is about to die. In eight recorded vanquishes, 52% of those with
/// 20 to 30% health were dead 1.8 s later, and 9% of those with 40 to 50%.
const DYING: f32 = 0.3;
/// A hex that is not given again for so many seconds needs about that long to do its work.
const LASTING: f32 = 8.0;
/// Spirits with less health are replaced as if they were dead.
const WORN_OUT: f32 = 0.4;
/// Spirits that are too far away are not made again if the skill that calls them is ready this soon.
const CALLED_SOON: Duration = Duration::from_secs(6);

// GWA2_ID.au3: region Conditions
pub(super) const BLIND: SkillId = SkillId(479);
const BURNING: SkillId = SkillId(480);
pub(super) const CRIPPLED: SkillId = SkillId(481);
const DISEASE: SkillId = SkillId(483);
const DAZED: SkillId = SkillId(485);
const WEAKNESS: SkillId = SkillId(486);

/// One skill of the bar, with everything about it that matters now.
pub(super) struct Place<'a> {
    pub slot: SkillSlot,
    pub name: &'a str,
    pub rule: &'a SkillRule,
    pub skill: &'a Skill,
    /// Points of energy that it costs the player at the moment.
    pub costs: f32,
    /// How long it takes to use it, as it was the last times.
    pub takes: Duration,
    pub recharged: bool,
    pub adrenaline: u32,
    /// If it recharges: about how long still. `None` if that is not known.
    pub ready_in: Option<Duration>,
    /// It did not work a moment ago, so others have their turn.
    pub is_resting: bool,
    /// The foe is out of reach for it, and the player has another weapon set for that.
    pub is_too_far: bool,
    pub used_at: Option<Duration>,
    /// The game was just told to use it, and has not shown yet that it did.
    pub is_sent: bool,
}

/// Done at once, also while the player uses another skill.
// https://wiki.guildwars.com/wiki/Shout: "they can be used during the activation of another skill"
pub(super) fn is_instant(rule: &SkillRule, skill: &Skill) -> bool {
    matches!(rule.kind, Kind::Shout | Kind::Stance | Kind::PetAttack)
        && skill.activation.is_zero()
        && skill.aftercast.is_zero()
}

/// What a skill costs the player with these ranks and effects.
pub(super) fn cost_of(
    rule: &SkillRule,
    skill: &Skill,
    ranks: &[(AttributeId, u32)],
    effects: &[(SkillId, Option<Duration>)],
    book: &RuleBook,
) -> f32 {
    let has = |id: &SkillId| effects.iter().any(|(effect, _)| effect == id);
    if rule.free_with.iter().any(has) {
        return 0.0;
    }
    let rank = |id| rank_of(ranks, id);
    let is_touch = || {
        rule.range
            .is_some_and(|range| range <= range::exact::ADJACENT)
    };
    // https://wiki.guildwars.com/wiki/Expertise and https://wiki.guildwars.com/wiki/Mysticism: 4% less for each rank
    let by_expertise = skill.profession == Some(Profession::Ranger)
        || rule.kind.is_attack()
        || rule.kind == Kind::Spirit
        || is_touch();
    let by_mysticism =
        skill.profession == Some(Profession::Dervish) && rule.kind == Kind::Enchantment;
    let expertise = if by_expertise {
        rank(Profession::Ranger.primary_attribute())
    } else {
        0
    };
    let mysticism = if by_mysticism {
        rank(Profession::Dervish.primary_attribute())
    } else {
        0
    };
    let part = 1.0 - 0.04 * expertise.max(mysticism).min(25) as f32;
    let usual = (skill.energy as f32 * part).round();
    let cheaper = effects
        .iter()
        .filter_map(|(id, _)| book.rule(*id, None)?.cheaper.as_ref());
    cheaper.fold(usual, |cost, it| it.cost(rule.kind, skill, cost, rank))
}

fn rank_of(ranks: &[(AttributeId, u32)], id: AttributeId) -> u32 {
    let rank = ranks.iter().find(|(attribute, _)| *attribute == id);
    rank.map_or(0, |(_, rank)| *rank)
}

impl Cheaper {
    /// What a skill costs as soon as this one is on the player too.
    fn cost_of(&self, place: &Place, ranks: &[(AttributeId, u32)]) -> f32 {
        let rank = |id| rank_of(ranks, id);
        self.cost(place.rule.kind, place.skill, place.costs, rank)
    }
}

impl Place<'_> {
    pub fn is_instant(&self) -> bool {
        is_instant(self.rule, self.skill)
    }
}

/// What the player sees.
pub(super) struct Scene<'a> {
    pub me: &'a Agent,
    /// The foe that is attacked.
    pub foe: &'a Agent,
    pub agents: &'a [Agent],
    /// Effects on the player, and how long they still last. `None`: not known, or without an end.
    pub effects: Vec<(SkillId, Option<Duration>)>,
    /// Foes that have just blocked something.
    pub blocking: Vec<AgentId>,
    /// When a skill was last used on somebody, and what time it is now.
    pub used_on: &'a HashMap<(SkillId, AgentId), Duration>,
    pub now: Duration,
    /// The spirits that the player has made, by the skill.
    pub made: &'a HashMap<SkillId, Made>,
    /// Tells what sort of skill others use.
    pub book: &'a RuleBook,
    pub losses: &'a Losses,
    /// Skills of the player that are not ready.
    pub recharging: &'a [SkillId],
    /// Those of the player, with runes.
    pub ranks: &'a [(AttributeId, u32)],
    /// The bar of the player has attack skills, so it fights with its weapon, whatever its profession.
    pub has_attacks: bool,
    /// The player is still on its way to the foe, and may spend so many points of energy to get ready.
    pub before_fight: Option<f32>,
}

#[derive(Debug, PartialEq)]
pub(super) struct Choice {
    /// Of the place.
    pub index: usize,
    pub target: AgentId,
    pub priority: i32,
}

#[derive(Debug, PartialEq)]
pub(super) struct Decision {
    pub choice: Option<Choice>,
    /// Why the others cannot be used, by their index.
    pub others: Vec<(usize, String)>,
}

fn is_caster(profession: Profession) -> bool {
    matches!(
        profession,
        Profession::Monk
            | Profession::Necromancer
            | Profession::Mesmer
            | Profession::Elementalist
            | Profession::Ritualist
    )
}

fn is_up(agent: &Agent) -> bool {
    !agent.is_dead() && !agent.has_no_health()
}

impl Scene<'_> {
    /// The same for a player who is a little different.
    pub fn seen_by<'b>(&'b self, me: &'b Agent) -> Scene<'b> {
        Scene {
            me,
            foe: if self.foe.id == me.id { me } else { self.foe },
            agents: self.agents,
            effects: self.effects.clone(),
            blocking: self.blocking.clone(),
            used_on: self.used_on,
            now: self.now,
            made: self.made,
            book: self.book,
            losses: self.losses,
            recharging: self.recharging,
            ranks: self.ranks,
            has_attacks: self.has_attacks,
            before_fight: self.before_fight,
        }
    }

    pub fn has(&self, id: SkillId) -> bool {
        self.effects.iter().any(|(effect, _)| *effect == id)
    }

    pub fn is_blind(&self) -> bool {
        self.has(BLIND)
    }

    fn is(&self, of: &Agent, state: State) -> bool {
        let is_me = of.id == self.me.id;
        match state {
            State::Enchanted => of.has_effect(Agent::EFFECT_ENCHANTED),
            State::Hexed => of.has_effect(Agent::EFFECT_HEX),
            State::Conditioned => of.has_effect(Agent::EFFECT_CONDITION),
            State::Bleeding => of.has_effect(Agent::EFFECT_BLEEDING),
            State::Poisoned => of.has_effect(Agent::EFFECT_POISONED),
            State::DeepWound => of.has_effect(Agent::EFFECT_DEEP_WOUND),
            State::KnockedDown => of.is_knocked_down(),
            State::Moving => of.is_moving(),
            State::Casting => of.is_casting(),
            State::CastingSpell => {
                let rule = of.skill.and_then(|id| self.book.rule(id, None));
                of.is_casting() && rule.is_none_or(|rule| rule.kind.is_spell())
            }
            State::Attacking => of.is_attacking(),
            State::Boss => of.is_boss(),
            State::Caster => of.primary.is_some_and(is_caster),
            State::Martial => {
                is_me && self.has_attacks || of.primary.is_some_and(|it| !is_caster(it))
            }
            // CampaignStory.au3: CampaignStoryHasBundle
            State::Holding => is_me && of.weapon_type == 0,
            State::Blocking => self.blocking.contains(&of.id),
            State::Blind => is_me && self.has(BLIND),
            State::Crippled => is_me && self.has(CRIPPLED),
            State::Dazed => is_me && self.has(DAZED),
            State::Weakness => is_me && self.has(WEAKNESS),
            State::Burning => is_me && self.has(BURNING),
            State::Disease => is_me && self.has(DISEASE),
        }
    }

    fn foes_near(&self, center: &Agent) -> usize {
        self.foes()
            .filter(|foe| foe.distance_to(center) <= range::exact::NEARBY)
            .count()
    }

    fn foes(&self) -> impl Iterator<Item = &Agent> {
        let living = |agent: &&Agent| agent.kind == AgentKind::Living && agent.is_enemy();
        self.agents.iter().filter(living)
    }

    fn foes_by_distance(&self, reach: f32) -> Vec<&Agent> {
        let away = |foe: &Agent| foe.distance_to(self.me);
        let mut foes: Vec<_> = self.foes().filter(|foe| away(foe) <= reach).collect();
        foes.sort_by(|a, b| away(a).total_cmp(&away(b)));
        foes
    }

    fn allies(&self) -> impl Iterator<Item = &Agent> {
        self.agents
            .iter()
            .filter(|agent| agent.kind == AgentKind::Living && agent.allegiance == Allegiance::Team)
    }

    fn allies_in_need(&self, wanted: &Allies) -> usize {
        let reach = wanted.range.unwrap_or(range::exact::SPELL);
        let is_wanted = |ally: &&Agent| {
            is_up(ally)
                && ally.distance_to(self.me) <= reach
                && wanted.health_below.is_none_or(|limit| ally.health < limit)
                && wanted.is.is_none_or(|state| self.is(ally, state))
        };
        self.allies().filter(is_wanted).count()
    }

    fn is_heard(&self, agent: &Agent) -> bool {
        agent.kind == AgentKind::Living && agent.distance_to(self.me) <= range::exact::EARSHOT
    }

    fn corpses(&self) -> impl Iterator<Item = &Agent> {
        // Spirits and minions leave none
        let leaves_one = |agent: &Agent| {
            !agent.is_spirit()
                && !matches!(agent.allegiance, Allegiance::Spirit | Allegiance::Minion)
        };
        let corpses = self.agents.iter().filter(|agent| agent.is_dead());
        corpses.filter(move |agent| self.is_heard(agent) && leaves_one(agent))
    }

    /// Around the corpse that the skill would use, which is the nearest one to the target.
    fn foes_near_corpse(&self, target: &Agent) -> usize {
        let away = |corpse: &Agent| corpse.distance_to(target);
        let corpse = self.corpses().min_by(|a, b| away(a).total_cmp(&away(b)));
        corpse.map_or(0, |corpse| self.foes_near(corpse))
    }

    /// Pets count too, because nothing is known that tells them apart. Not [`Agent::is_spirit`]: spirits that fight have other
    /// types (GWA2_ID.au3: ID_TYPEMAP_AGGROED_MINION).
    fn spirits(&self) -> usize {
        let is_one = |agent: &&Agent| agent.allegiance == Allegiance::Spirit && !agent.is_dead();
        let spirits = self.agents.iter().filter(is_one);
        spirits.filter(|agent| self.is_heard(agent)).count()
    }

    /// So far away that no skill brings it back. `Summon Spirits` reaches as far as the compass.
    fn is_lost(&self, spirit: &Agent) -> bool {
        spirit.distance_to(self.me) > range::exact::PARTY
    }

    /// It is too far away from all foes, and would not be where the player stands, to which it can be brought. Spirits choose their
    /// targets themselves, so it does not have to be the foe of the player.
    fn is_left_behind(&self, spirit: &Agent, reach: f32) -> bool {
        let is_fight = self.foe.id != self.me.id;
        !self.is_lost(spirit)
            && self.me.distance_to(self.foe) <= reach
            && spirit.distance_to(self.me) > range::exact::AREA
            && !(is_fight && self.foes().any(|foe| spirit.distance_to(foe) <= reach))
    }

    /// A skill that brings spirits to the player will be ready soon.
    fn can_call(&self, places: &[Place]) -> bool {
        places.iter().any(|place| {
            let is_soon = place.ready_in.is_some_and(|time| time <= CALLED_SOON);
            place.rule.is_used
                && place.rule.calls_spirits()
                && !place.is_resting
                && (place.recharged || is_soon)
        })
    }

    fn own_spirits(&self, wanted: &OwnSpirits) -> usize {
        let own = (self.made.values()).flat_map(|made| made.ids.iter().map(|id| (*id, made.reach)));
        let own = own.filter_map(|(id, reach)| {
            let spirit = self.agents.iter().find(|agent| agent.id == id)?;
            Some((spirit, reach))
        });
        own.filter(|(spirit, reach)| {
            is_up(spirit)
                && wanted
                    .health_below
                    .is_none_or(|limit| spirit.health < limit)
                && (!wanted.out_of_reach || self.is_left_behind(spirit, *reach))
        })
        .count()
    }

    /// All spirits that the skill has made are still of use, so making them again would only replace them. Those left behind are if
    /// they can be called.
    fn still_stand(&self, skill: SkillId, places: &[Place]) -> bool {
        let can_call = self.can_call(places);
        self.made.get(&skill).is_some_and(|made| {
            !made.ids.is_empty()
                && made.ids.iter().all(|id| {
                    let spirit = self.agents.iter().find(|agent| agent.id == *id);
                    spirit.is_some_and(|spirit| {
                        is_up(spirit)
                            && spirit.health >= WORN_OUT
                            && !self.is_lost(spirit)
                            && (can_call || !self.is_left_behind(spirit, made.reach))
                    })
                })
        })
    }

    fn dies_in(&self, target: &Agent) -> Option<Duration> {
        (self.losses).dies_in(target, target.id == self.foe.id, self.now)
    }

    /// It would hardly be done, or a hex hardly do anything, before the foe is dead. Rules that name a health for the target have decided that themselves.
    fn is_too_slow(&self, place: &Place, target: &Agent) -> bool {
        let needs = &place.rule.requires;
        let is_cast = !place.skill.activation.is_zero() && !place.rule.kind.is_attack();
        let time = place.takes + DONE_BEFORE;
        if is_cast && place.rule.is_for_foe() && self.dies_in(target).is_some_and(|it| it < time) {
            return true;
        }
        let is_lasting_hex =
            place.rule.kind == Kind::Hex && place.rule.again_after >= LASTING && !target.is_boss();
        (place.takes >= SLOW || is_lasting_hex)
            && place.rule.is_for_foe()
            && needs.target_health_below.is_none()
            && needs.target_health_above.is_none()
            && target.health < DYING
    }

    /// Those that the skill could be used on, the best first.
    fn targets<'b>(&'b self, place: &Place) -> Vec<&'b Agent> {
        let me = self.me;
        let rule = place.rule;
        let reach = rule.range.unwrap_or(range::exact::SPELL);
        let is_in_reach = |agent: &&Agent| agent.distance_to(me) <= reach;
        let by_health = |a: &&Agent, b: &&Agent| a.health.total_cmp(&b.health);
        match rule.aim() {
            Aim::Myself => vec![me],
            Aim::Foe => {
                let is_reached = rule.range.is_none() || is_in_reach(&self.foe);
                let mut foes = Vec::from_iter(is_reached.then_some(self.foe));
                if self.is_too_slow(place, self.foe) {
                    foes.extend(self.foes_by_distance(reach));
                }
                foes
            }
            Aim::AnyFoe => {
                let mut foes = self.foes_by_distance(reach);
                // The heroes attack the same one, so a stable sort puts it first
                foes.sort_by_key(|foe| foe.id != self.foe.id);
                foes
            }
            Aim::MostGroupedFoe => {
                let mut foes: Vec<_> = self.foes().filter(is_in_reach).collect();
                // The one that is attacked, if others are not better
                foes.sort_by_key(|foe| (Reverse(self.foes_near(foe)), foe.id != self.foe.id));
                foes
            }
            Aim::Ally | Aim::OtherAlly => {
                let allies = self.allies().filter(|ally| is_up(ally)).filter(is_in_reach);
                let mut allies: Vec<_> = allies
                    .filter(|ally| rule.aim() == Aim::Ally || ally.id != me.id)
                    .collect();
                allies.sort_by(by_health);
                allies
            }
            Aim::FrontAlly => {
                let allies = self.allies().filter(|ally| is_up(ally));
                let mut allies: Vec<_> = allies.filter(is_in_reach).collect();
                let away = |ally: &Agent| ally.distance_to(self.foe);
                allies.sort_by(|a, b| away(a).total_cmp(&away(b)));
                allies
            }
            Aim::DeadAlly => {
                // The game walks up to them for skills with a short range
                let dead = self.allies().filter(|ally| ally.is_dead());
                let is_near =
                    |ally: &&Agent| ally.distance_to(me) <= reach.max(range::exact::SPELL);
                let mut dead: Vec<_> = dead.filter(is_near).collect();
                dead.sort_by(|a, b| a.distance_to(me).total_cmp(&b.distance_to(me)));
                dead
            }
        }
    }

    /// Everything that the conditions name, and whether it is true. What they say about the target is about the foe that is attacked if
    /// the skill is for the player.
    fn facts(
        &self,
        rule: &SkillRule,
        conditions: &Conditions,
        aimed_at: &Agent,
    ) -> Vec<(String, bool)> {
        let target = match rule.aim() {
            Aim::Myself => self.foe,
            _ => aimed_at,
        };
        let mut facts = Vec::new();
        let mut add = |what: String, is_true: bool| facts.push((what, is_true));
        if !conditions.combo.is_empty() {
            let names: Vec<_> = conditions.combo.iter().map(|combo| combo.name()).collect();
            let combo = Combo::of(target.last_strike);
            let is_there = combo.is_some_and(|combo| conditions.combo.contains(&combo));
            add(format!("combo {}", names.join(" or ")), is_there);
        }
        for state in &conditions.myself {
            add(format!("self {}", state.name()), self.is(self.me, *state));
        }
        for state in &conditions.target {
            add(format!("target {}", state.name()), self.is(target, *state));
        }
        for id in &conditions.self_has {
            let name = gw_data::skills::info(*id).map_or("an effect", |skill| skill.name);
            add(format!("self has {name}"), self.has(*id));
        }
        let energy = self.me.energy_points();
        let away = target.distance_to(self.me);
        let below = |value: f32, limit: f32| value < limit;
        let above = |value: f32, limit: f32| value > limit;
        type Compare = fn(f32, f32) -> bool;
        let numbers: [(&str, Option<f32>, f32, Compare); 8] = [
            (
                "self_health_below",
                conditions.self_health_below,
                self.me.health,
                below,
            ),
            (
                "self_health_above",
                conditions.self_health_above,
                self.me.health,
                above,
            ),
            (
                "self_energy_below",
                conditions.self_energy_below,
                energy,
                below,
            ),
            (
                "self_energy_above",
                conditions.self_energy_above,
                energy,
                above,
            ),
            (
                "target_health_below",
                conditions.target_health_below,
                target.health,
                below,
            ),
            (
                "target_health_above",
                conditions.target_health_above,
                target.health,
                above,
            ),
            (
                "target_farther_than",
                conditions.target_farther_than,
                away,
                above,
            ),
            (
                "target_closer_than",
                conditions.target_closer_than,
                away,
                below,
            ),
        ];
        for (name, limit, value, compare) in numbers {
            if let Some(limit) = limit {
                add(format!("{name} {limit}"), compare(value, limit));
            }
        }
        if let Some(seconds) = conditions.target_dies_within {
            let time = self.dies_in(target).map(|it| it.as_secs_f32());
            let is_true = time.is_some_and(|time| time <= seconds);
            add(format!("target_dies_within {seconds}"), is_true);
        }
        if let Some(seconds) = conditions.target_lives_for {
            let time = self.dies_in(target).map(|it| it.as_secs_f32());
            let is_true = time.is_none_or(|time| time >= seconds);
            add(format!("target_lives_for {seconds}"), is_true);
        }
        if let Some(count) = conditions.foes_near_self {
            let is_true = self.foes_near(self.me) >= count;
            add(format!("foes_near_self {count}"), is_true);
        }
        if let Some(count) = conditions.foes_near_target {
            let is_true = self.foes_near(target) >= count;
            add(format!("foes_near_target {count}"), is_true);
        }
        if let Some(allies) = conditions.allies {
            let is_true = self.allies_in_need(&allies) >= allies.count;
            add(format!("{} allies in need", allies.count), is_true);
        }
        if let Some(count) = conditions.dead_allies {
            let dead = self.allies().filter(|ally| ally.is_dead()).count();
            add(format!("dead_allies {count}"), dead >= count);
        }
        if let Some(count) = conditions.corpses_near {
            add(
                format!("corpses_near {count}"),
                self.corpses().count() >= count,
            );
        }
        if let Some(count) = conditions.foes_near_corpse {
            let is_true = self.foes_near_corpse(aimed_at) >= count;
            add(format!("foes_near_corpse {count}"), is_true);
        }
        if let Some(count) = conditions.spirits_near {
            add(format!("spirits_near {count}"), self.spirits() >= count);
        }
        if let Some(spirits) = conditions.own_spirits {
            let is_true = self.own_spirits(&spirits) >= spirits.count;
            add(format!("{} own spirits in need", spirits.count), is_true);
        }
        let recharges = |id: &&SkillId| self.recharging.contains(id);
        if let Some(id) = conditions
            .ready
            .iter()
            .find(recharges)
            .or(conditions.ready.first())
        {
            let name = gw_data::skills::info(*id).map_or("a skill", |skill| skill.name);
            add(format!("{name} ready"), !recharges(&id));
        }
        if let Some(wanted) = &conditions.recharging {
            let is_true = wanted.skills.iter().filter(recharges).count() >= wanted.count;
            add(format!("{} skills recharging", wanted.count), is_true);
        }
        facts
    }

    /// What keeps the rule from being used on this target.
    fn obstacle(&self, rule: &SkillRule, target: &Agent) -> Option<String> {
        let mut missing = self.facts(rule, &rule.requires, target).into_iter();
        if let Some((what, _)) = missing.find(|(_, is_true)| !is_true) {
            return Some(format!("needs {what}"));
        }
        let holds = |conditions: &Conditions| {
            let facts = self.facts(rule, conditions, target);
            facts.iter().all(|(_, is_true)| *is_true)
        };
        if !rule.requires_any.is_empty() && !rule.requires_any.iter().any(holds) {
            return Some("needs one of several things".into());
        }
        let mut unwanted = self.facts(rule, &rule.forbids, target).into_iter();
        let (what, _) = unwanted.find(|(_, is_true)| *is_true)?;
        Some(format!("not while {what}"))
    }

    /// The player holds the ashes of this item spell, and it is time to drop them.
    pub(super) fn is_to_drop(&self, id: SkillId, rule: &SkillRule) -> bool {
        let holds = |conditions: &Conditions| {
            let facts = self.facts(rule, conditions, self.foe);
            facts.iter().all(|(_, is_true)| *is_true)
        };
        self.has(id) && rule.drop_when.iter().any(holds)
    }

    fn priority(&self, rule: &SkillRule, target: &Agent) -> i32 {
        let mut priority = rule.priority;
        let is_preferred = !rule.prefer_when.is_empty()
            && self
                .facts(rule, &rule.prefer_when, target)
                .iter()
                .all(|(_, is_true)| *is_true);
        if is_preferred {
            priority += rule.prefer_by;
        }
        if rule.kind.is_attack() && !rule.unblockable && self.blocking.contains(&target.id) {
            priority -= BLOCKED_LESS;
        }
        priority
    }

    /// Points of energy that are missing for a skill.
    fn missing_energy(&self, place: &Place) -> f32 {
        (place.costs - self.me.energy_points()).max(0.0)
    }

    /// Why it cannot be used at the moment, whatever the target.
    fn not_ready(&self, place: &Place, places: &[Place]) -> Option<String> {
        let rule = place.rule;
        if !rule.is_used {
            return Some("switched off in its rule".into());
        }
        match self.before_fight {
            None if rule.is_only_for_before_fights() => {
                return Some("only used before a fight".into());
            }
            Some(_) if !rule.is_for_before_fights() => {
                return Some("only used in a fight".into());
            }
            Some(most) if place.costs > most => {
                return Some("the energy is for the fight".into());
            }
            _ => {}
        }
        if !place.recharged {
            return Some("recharging".into());
        }
        if place.is_sent {
            return Some("just used".into());
        }
        if place.adrenaline < place.skill.adrenaline {
            return Some("not enough adrenaline".into());
        }
        if self.missing_energy(place) > 0.0 {
            return Some("not enough energy".into());
        }
        if place.is_resting {
            return Some("did not work a moment ago".into());
        }
        if place.is_too_far {
            return Some("the foe is out of reach".into());
        }
        if rule.makes_spirits() {
            if self.still_stand(place.skill.id, places) {
                return Some("its spirits still stand".into());
            }
            if self.before_fight.is_none() && self.me.distance_to(self.foe) > rule.spirits_reach() {
                return Some("the foe is out of reach of its spirits".into());
            }
        }
        if rule.is_kept_up() {
            let soon = place.takes + RENEW_BEFORE;
            let is_there = self.effects.iter().any(|(effect, left)| {
                *effect == place.skill.id && left.is_none_or(|left| left > soon)
            });
            if is_there {
                return Some("still active".into());
            }
        }
        if rule.kind.is_only_one() {
            // A second one would end it. One that saves the player may do so
            let saves = |rule: &SkillRule| rule.requires.self_health_below.is_some();
            let mut others = places.iter().filter(|other| {
                other.rule.kind == rule.kind
                    && (!saves(rule) || saves(other.rule))
                    && other.skill.id != place.skill.id
                    && (self.has(other.skill.id) || other.is_sent)
            });
            if let Some(other) = others.next() {
                return Some(format!("{} is active", other.name));
            }
        }
        if let Some(primes) = &rule.primes {
            let mut others = places.iter();
            let costs = |other: &Place| match &rule.cheaper {
                Some(cheaper) => place.costs + cheaper.cost_of(other, self.ranks),
                None => place.costs + other.costs,
            };
            if !others.any(|other| self.is_ready_for(primes, other, costs(other), Duration::ZERO)) {
                return Some("nothing to use it for".into());
            }
        }
        if let Some((by, primes)) = self.primed(places)
            && primes.is_for(rule.kind)
            && !primes.is_worth_it(rule, place.skill)
        {
            let mut others = places.iter();
            // One that matters more does not wait for it, such as the hex that has to be on a foe before it dies
            let better = others.find(|other| {
                other.rule.priority >= rule.priority
                    && self.is_ready_for(primes, other, other.costs, PRIMED_WAITS)
            });
            if let Some(better) = better {
                return Some(format!("keeps {by} for {}", better.name));
            }
        }
        None
    }

    /// What the player has made its next skill better with.
    fn primed<'b>(&self, places: &'b [Place]) -> Option<(&'b str, &'b Primes)> {
        let mut places = places.iter();
        places.find_map(|place| {
            let primes = place.rule.primes.as_ref()?;
            self.has(place.skill.id).then_some((place.name, primes))
        })
    }

    /// The skill is worth it, and can be used within this time if it takes so much energy.
    fn is_ready_for(&self, primes: &Primes, place: &Place, energy: f32, within: Duration) -> bool {
        let recharge = match place.recharged {
            true => Some(Duration::ZERO),
            false => place.ready_in,
        };
        let has_energy = energy <= self.me.energy_points() || !within.is_zero();
        let is_its_time = self.before_fight.is_some() || !place.rule.is_only_for_before_fights();
        primes.is_worth_it(place.rule, place.skill)
            && place.rule.is_used
            && is_its_time
            && !place.is_resting
            && recharge.is_some_and(|it| it <= within)
            && has_energy
            && (self.targets(place).into_iter()).any(|target| {
                self.obstacle(place.rule, target).is_none()
                    && !self.is_too_slow(place, target)
                    && !self.is_too_soon(place, target)
            })
    }

    /// It was used on the target a short time ago, and its effect cannot be seen there.
    fn is_too_soon(&self, place: &Place, target: &Agent) -> bool {
        let used = self.used_on.get(&(place.skill.id, target.id));
        used.is_some_and(|at| {
            let ago = self.now.saturating_sub(*at);
            ago.as_secs_f32() < place.rule.again_after
        })
    }

    /// Another weapon spell of the player that the ally still has, and that this one would end. One for somebody who is hurt does.
    fn weapon_spell_on<'b>(
        &self,
        place: &Place,
        places: &'b [Place],
        target: &Agent,
    ) -> Option<&'b str> {
        let is_one = |place: &Place| place.rule.kind == Kind::WeaponSpell;
        if !is_one(place) || place.rule.requires.target_health_below.is_some() {
            return None;
        }
        let mut others = places.iter().filter(|other| {
            is_one(other) && other.skill.id != place.skill.id && self.is_too_soon(other, target)
        });
        others.next().map(|other| other.name)
    }

    /// Somebody is in need of one of the skills that help, whether it can be used at the moment or not.
    pub fn is_help_needed(&self, places: &[Place]) -> bool {
        let mut helping = places.iter().filter(|place| {
            // Such a signet works only once
            let is_used_up = !place.recharged && place.skill.recharge.is_zero();
            place.rule.is_used
                && place.rule.helps_after_fights()
                && !place.is_resting
                && !is_used_up
        });
        helping.any(|place| {
            let mut targets = self.targets(place).into_iter();
            targets.any(|target| {
                self.obstacle(place.rule, target).is_none() && !self.is_too_soon(place, target)
            })
        })
    }

    /// The skill that needs the combo point on the foe, if this one would replace it and that one is ready soon.
    fn holds_combo<'b>(&self, place: &Place, places: &'b [Place]) -> Option<&'b str> {
        let limit = place.rule.waits_for_combo;
        let combo = Combo::of(self.foe.last_strike)?;
        let gives = place.rule.step()?;
        let builds_on_it = |rule: &SkillRule| rule.requires.combo.contains(&combo);
        if limit <= 0.0 || combo == Combo::None || gives == combo {
            return None;
        }
        if builds_on_it(place.rule) {
            return None;
        }
        let mut waiting = places.iter().filter(|other| {
            let recharge = match other.recharged {
                true => Some(0.0),
                false => other.ready_in.map(|time| time.as_secs_f32()),
            };
            let energy = self.missing_energy(other) / ENERGY_PER_SECOND;
            other.rule.is_used
                && !other.is_resting
                && builds_on_it(other.rule)
                && other.rule.step().is_some()
                && recharge.is_some_and(|recharge| recharge.max(energy) <= limit)
                && self.obstacle(other.rule, self.foe).is_none()
        });
        waiting.next().map(|other| other.name)
    }
}

/// The skill to use now: that with the highest priority, and of several the one that was not used for the longest time.
pub(super) fn decide(places: &[Place], scene: &Scene) -> Decision {
    decide_among(places, scene, |_| true)
}

/// The same, but only one of these.
pub(super) fn decide_among(
    places: &[Place],
    scene: &Scene,
    which: impl Fn(&Place) -> bool,
) -> Decision {
    let mut others = Vec::new();
    let mut choices = Vec::new();
    let primed = scene.primed(places);
    for (index, place) in places.iter().enumerate() {
        if !which(place) {
            continue;
        }
        if let Some(why) = scene.not_ready(place, places) {
            others.push((index, why));
            continue;
        }
        if let Some(other) = scene.holds_combo(place, places) {
            others.push((index, format!("keeps the combo point for {other}")));
            continue;
        }
        let mut why = None;
        let mut fitting = scene.targets(place).into_iter().filter(|target| {
            let obstacle = match scene.is_too_soon(place, target) {
                true => Some("used on the same target a short time ago".into()),
                false if scene.is_too_slow(place, target) => {
                    Some("the foe will be dead before it is done".into())
                }
                false => match scene.weapon_spell_on(place, places, target) {
                    Some(other) => Some(format!("would end {other} on the ally")),
                    None => scene.obstacle(place.rule, target),
                },
            };
            let fits = obstacle.is_none();
            why = why.take().or(obstacle);
            fits
        });
        let target = match place.rule.takes_first_target() {
            true => fitting.next(),
            // Of several that are equally good, the first
            false => fitting.min_by_key(|target| Reverse(scene.priority(place.rule, target))),
        };
        match target {
            Some(target) => {
                let is_primed =
                    primed.is_some_and(|(_, it)| it.is_worth_it(place.rule, place.skill));
                choices.push(Choice {
                    index,
                    target: target.id,
                    priority: scene.priority(place.rule, target)
                        + if is_primed { PRIMED_MORE } else { 0 },
                });
            }
            None => others.push((index, why.unwrap_or_else(|| "nobody in range".into()))),
        }
    }
    let choice = choices.into_iter().min_by_key(|choice| {
        let used_at = places[choice.index].used_at;
        (Reverse(choice.priority), used_at, choice.index)
    });
    Decision { choice, others }
}
