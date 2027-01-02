//! Fighting: skills in order, until the foes around are dead.

use std::cell::Cell;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use gw_core::{
    Agent, AgentId, Allegiance, Command, Error, HeroIndex, Member, ModelId, Position, Result,
    Session, Skill, SkillSlot, range,
};

use crate::Ended;
use crate::movement::approach;
use crate::survival::{call_heroes_back, is_wiped};
use crate::tactics::{Memory, RuleBook};
use crate::targets::{Leash, count_foes, enemies, is_within, nearest_enemy};
use crate::watch::{self, Around, View, Watch, finish};
use crate::worth::{Foes, MUCH_MORE};

/// How to fight.
#[derive(Clone, Debug, PartialEq)]
pub struct FightOptions {
    /// Foes this close are fought.
    pub range: f32,
    /// A fight is given up after this time, and also a whole walk with its fights.
    pub timeout: Duration,
    /// Follow foes that run away.
    pub chase: bool,
    /// Call each target once, so that the heroes attack it.
    pub call_target: bool,
    /// Spread the heroes at the start of a fight.
    pub flag_heroes: bool,
    /// Stop at the edge of the group before the heroes are spread and the fight begins.
    pub approach_first: bool,
    /// Walk away for a moment when somebody who comes along, such as an ally of a mission, loses much health beside the player, so
    /// that this one follows out of the fire. Only for a [`Walker`], who knows the ground.
    ///
    /// [`Walker`]: crate::Walker
    pub lead_out: bool,
    /// Foes of these kinds are attacked before all others, once the player's spells reach them.
    pub first: Vec<ModelId>,
    /// Rules for the skills of the player. `None`, or without a rule for a skill of the player's profession: the skills are used
    /// from 1 to 8.
    pub rules: Option<Arc<RuleBook>>,
}

impl Default for FightOptions {
    // Utils.au3: default_move_aggro_kill_options
    fn default() -> Self {
        Self {
            range: range::WIDE_PLAYER_AGGRO,
            timeout: Duration::from_secs(5 * 60),
            chase: false,
            call_target: true,
            flag_heroes: false,
            approach_first: false,
            lead_out: false,
            first: Vec::new(),
            rules: None,
        }
    }
}

/// Kills the foes around the player, first the one that it is worth most to attack, with the skills from 1 to 8 or by the rules of the
/// options. Foes outside the leash are left alone.
///
/// While the player is dead, this waits for the heroes to revive it. Fails with [`Error::PartyWiped`] if none can.
// Utils.au3: KillFoesInArea
pub fn kill_foes(session: &Session, options: &FightOptions, leash: Option<Leash>) -> Result<Ended> {
    finish((|| {
        let watch = Watch::start(session)?;
        Fighter::new(&watch, options).kill_foes(leash)
    })())
}

const COMMAND_PAUSE: Duration = Duration::from_millis(100);
/// Pause when there is nothing to do but to wait for being revived. The original has none.
const IDLE_PAUSE: Duration = Duration::from_millis(250);
const END_PAUSE: Duration = Duration::from_millis(500);
const CAST_PAUSE: Duration = Duration::from_millis(50);
/// A target that is still alive after this time, without the player getting this much nearer, may be out of reach.
const FAR_LIMIT: Duration = Duration::from_secs(20);
const NEARER: f32 = 100.0;
/// A foe that has lost so much of its health is being fought by the others.
const HURT: f32 = 0.05;

/// The weapons that an attack skill can need: axe, daggers, hammer, scythe and sword, or bow, spear and the like.
// GWA2_ID_Skills.au3: ID_SKILL_AXE and the ones after it
const BY_HAND: u32 = 1 | 8 | 16 | 32 | 128;
const FROM_AFAR: u32 = 2 | 4 | 64;

/// Says something about a foe, such as whether a way leads nearer to it than the player is.
type About<'a> = dyn Fn(&View, &Agent) -> bool + 'a;
/// How long the way on foot from the player to a foe is, if one is known.
type Way<'a> = dyn Fn(&Agent, &Agent) -> Option<f32> + 'a;

/// The fights of one walk.
pub(crate) struct Fighter<'a> {
    pub(crate) watch: &'a Watch<'a>,
    pub(crate) options: &'a FightOptions,
    /// The last target shown to the heroes.
    // GWA2.au3: CallTargetOnce
    called: Option<AgentId>,
    /// The last target that the fighter has chosen. Any other one is that of the user.
    chosen: Option<AgentId>,
    /// The player has to stand next to its target.
    fights_by_hand: bool,
    pub(crate) around: Around,
    /// For fighting by rules.
    pub(crate) memory: Memory,
    /// The dead that nobody could revive in time. They are not waited for again, until they were alive in between.
    pub(crate) left_dead: HashSet<AgentId>,
    /// Ends the fight early, although there are foes left.
    is_over: Option<&'a dyn Fn(&View) -> bool>,
    /// The same, and nothing is picked up after it either.
    is_cut_short: Option<&'a dyn Fn() -> bool>,
    was_cut_short: Cell<bool>,
    /// Whether the player would have to go nearer to a foe that it does not get at. Without it, a fight goes on from where it is.
    is_far: Option<&'a About<'a>>,
    /// See [`Fighter::lets_come`].
    lets_come: Option<&'a About<'a>>,
    way: Option<&'a Way<'a>>,
    /// The target, the shortest distance to it so far, its health then, and since when neither has become less. Its health only
    /// counts while the player waits for it.
    nearest: Cell<Option<(AgentId, f32, f32, Duration)>>,
    out_of_reach: Cell<Option<AgentId>>,
    /// Notices who has to be led out of the fire.
    is_needed: Option<&'a dyn Fn(&View) -> bool>,
}

impl<'a> Fighter<'a> {
    pub fn new(watch: &'a Watch<'a>, options: &'a FightOptions) -> Self {
        Self {
            watch,
            options,
            called: None,
            chosen: None,
            fights_by_hand: false,
            around: Around::new(watch.session),
            memory: Memory::default(),
            left_dead: HashSet::new(),
            is_over: None,
            is_cut_short: None,
            was_cut_short: Cell::new(false),
            is_far: None,
            lets_come: None,
            way: None,
            nearest: Cell::new(None),
            out_of_reach: Cell::new(None),
            is_needed: None,
        }
    }

    /// Breaks the fight off too once `is_needed` says that the player has to go to somebody, such as out of the fire with it.
    pub(crate) fn unless_needed(mut self, is_needed: &'a dyn Fn(&View) -> bool) -> Self {
        self.is_needed = Some(is_needed);
        self
    }

    /// Also ends the fight, as done, once this is true. Asked after each skill.
    // Utils.au3: abortCondition of KillFoesInArea and UseSkillSequentially
    pub fn until(mut self, is_over: &'a dyn Fn(&View) -> bool) -> Self {
        self.is_over = Some(is_over);
        self
    }

    /// Breaks the fight off at once, as done, once this is true. Asked after each skill and while one
    /// is being used.
    // Utils.au3: abortCondition, after which KillFoesInArea does not pick up anything
    pub fn cut_short(mut self, until: Option<&'a dyn Fn() -> bool>) -> Self {
        self.is_cut_short = until;
        self
    }

    /// Breaks the fight off too when the player has not come nearer to its target for a while, and `is_far` says that it could.
    /// [`Fighter::out_of_reach`] then tells which foe that was.
    pub fn unless_far(mut self, is_far: &'a About<'a>) -> Self {
        self.is_far = Some(is_far);
        self
    }

    /// A player who fights hand to hand does not go up to a foe as long as this is true. Only for skills that are used by rules.
    pub(crate) fn unless_it_comes(mut self, lets_come: &'a About<'a>) -> Self {
        self.lets_come = Some(lets_come);
        self
    }

    /// Whether the player waits for this foe where it is, and leaves the fight to the others until then.
    pub(crate) fn lets_come(&self, view: &View, foe: &Agent) -> bool {
        self.fights_by_hand && self.lets_come.is_some_and(|it| it(view, foe))
    }

    /// From now on, foes behind a wall count as far away as the way around it is long.
    pub fn with_ways(mut self, way: &'a Way<'a>) -> Self {
        self.way = Some(way);
        self
    }

    fn way_to(&self, me: &Agent, foe: &Agent) -> f32 {
        let known = self.way.and_then(|way| way(me, foe));
        known.unwrap_or_else(|| foe.distance_to(me))
    }

    pub fn out_of_reach(&self) -> Option<AgentId> {
        self.out_of_reach.get()
    }

    /// Notices a target that lives on although the player does not get nearer to it: something may be in between.
    fn notice_far(&self, view: &View) {
        let Some(is_far) = self.is_far else {
            return;
        };
        let session = self.watch.session;
        // Unreadable for a moment is no other target
        let Ok(target) = session.target() else {
            return;
        };
        let foe = view.agents.iter().find(|agent| Some(agent.id) == target);
        let Some(foe) = foe.filter(|foe| is_living_foe(foe) && !view.me.is_dead()) else {
            self.nearest.set(None);
            return;
        };
        let (now, distance) = (session.now(), foe.distance_to(&view.me));
        let is_hurt = |before: f32| self.lets_come(view, foe) && foe.health < before - HURT;
        match self.nearest.get() {
            Some((id, nearest, health, since))
                if id == foe.id && distance > nearest - NEARER && !is_hurt(health) =>
            {
                if now.saturating_sub(since) >= FAR_LIMIT && is_far(view, foe) {
                    self.out_of_reach.set(Some(foe.id));
                    self.was_cut_short.set(true);
                }
            }
            _ => (self.nearest).set(Some((foe.id, distance, foe.health, now))),
        }
    }

    /// The last fight was broken off.
    pub fn was_cut_short(&self) -> bool {
        self.was_cut_short.get()
    }

    /// Asks whether to break off, but not again after a yes.
    pub(crate) fn is_to_cut_short(&self) -> bool {
        if !self.was_cut_short.get() && self.is_cut_short.is_some_and(|until| until()) {
            self.was_cut_short.set(true);
        }
        self.was_cut_short.get()
    }

    /// Whether the player has to go to somebody, see [`Fighter::unless_needed`]. Then the fight is broken off.
    pub(crate) fn is_needed(&self, view: &View) -> bool {
        let is_needed = self.is_needed.is_some_and(|is_needed| is_needed(view));
        if is_needed {
            self.was_cut_short.set(true);
        }
        is_needed
    }

    pub(crate) fn ends_early(&self, view: &View) -> bool {
        self.notice_far(view);
        self.is_needed(view);
        self.is_to_cut_short() || self.is_over.is_some_and(|is_over| is_over(view))
    }

    /// Whether there are foes to fight, as the caller of the fight sees it.
    pub(crate) fn has_foes(&self, view: &View, leash: Option<Leash>) -> bool {
        match self.is_over {
            Some(is_over) => !is_over(view),
            None => count_foes(&view.agents, &view.me, self.options.range, leash) > 0,
        }
    }

    /// The nearest first.
    fn near<'b>(&self, view: &'b View, leash: Option<Leash>) -> Vec<&'b Agent> {
        let is_near = |foe: &&Agent| foe.distance_to(&view.me) < self.options.range;
        let near = enemies(&view.agents, &view.me, leash);
        near.into_iter().take_while(is_near).collect()
    }

    /// The nearest of those who come first, or else the one that it is worth most to attack, but not one that would lead the player away
    /// from those that the fight is about, such as a spirit behind it. That would end the fight, and the next one would begin in the same
    /// way, without end.
    fn next_target<'b>(
        &self,
        near: &[&'b Agent],
        me: &Agent,
        leash: Option<Leash>,
    ) -> Option<&'b Agent> {
        let is_wanted = |foe: &&&Agent| {
            let alone = View {
                me: me.clone(),
                agents: vec![(**foe).clone()],
            };
            self.has_foes(&alone, leash)
        };
        let wanted: Vec<_> = near.iter().filter(is_wanted).collect();
        let stays = |foe: &&&Agent| {
            let mut wanted = wanted.iter();
            wanted.any(|other| other.distance_to(foe) < self.options.range)
        };
        if let Some(first) = wanted.iter().find(|foe| self.comes_first(foe, me)) {
            return Some(first);
        }
        let way = |foe: &Agent| self.way_to(me, foe);
        let foes = Foes::new(near, &way, self.fights_by_hand);
        // Of several that are worth the same, the nearest
        let all = near.iter().filter(stays).map(|foe| (foes.worth(foe), *foe));
        let best = all.reduce(|best, other| if other.0 > best.0 { other } else { best });
        best.map(|(_, foe)| foe).or(near.first().copied())
    }

    fn comes_first(&self, foe: &Agent, me: &Agent) -> bool {
        self.options.first.contains(&foe.model) && foe.distance_to(me) <= range::SPELLCAST
    }

    /// Another foe that is worth so much more than the one that the party attacks that it is better to turn to it at once, such as a healer
    /// that has just come into reach. Never instead of a target that the user has chosen.
    pub(crate) fn better_target(
        &self,
        view: &View,
        foe: &Agent,
        leash: Option<Leash>,
    ) -> Option<AgentId> {
        if self.chosen != Some(foe.id) || self.comes_first(foe, &view.me) {
            return None;
        }
        let near = self.near(view, leash);
        let next = self.next_target(&near, &view.me, leash)?;
        let way = |foe: &Agent| self.way_to(&view.me, foe);
        let foes = Foes::new(&near, &way, self.fights_by_hand);
        let is_better = foes.worth(next) > foes.worth(foe) + MUCH_MORE;
        (next.id != foe.id && is_better).then_some(next.id)
    }

    /// Takes it as the target, and shows it to the heroes.
    pub(crate) fn turns_to(&mut self, foe: AgentId) -> watch::Result<()> {
        self.chosen = Some(foe);
        self.watch.send(Command::ChangeTarget(foe))?;
        if self.options.call_target && self.called != Some(foe) {
            self.watch.send(Command::CallTarget(foe))?;
            self.called = Some(foe);
        }
        Ok(())
    }

    pub fn kill_foes(&mut self, leash: Option<Leash>) -> watch::Result<Ended> {
        let (watch, options) = (self.watch, self.options);
        let session = watch.session;
        self.fights_by_hand = watch.read(|| fights_by_hand(session))?;
        let mut view = watch.look()?;
        if options.flag_heroes {
            send_around(watch, &view, SPREAD)?;
        }

        let end = session.now() + options.timeout;
        let mut ended = Ended::Done;
        while count_foes(&view.agents, &view.me, options.range, leash) > 0 {
            if session.now() > end {
                session.warn("Gave up the fight: the time is over");
                ended = Ended::TimeLimit;
                break;
            }
            let near = self.near(&view, leash);
            let target = self.next_target(&near, &view.me, leash);
            match target {
                Some(target) if !view.me.is_dead() => {
                    self.turns_to(target.id)?;
                    session.sleep_with_ping(COMMAND_PAUSE)?;
                    let has_rules = match &options.rules {
                        Some(rules) => self.use_rules(rules, target, leash, end)?,
                        None => false,
                    };
                    if !has_rules {
                        self.use_skills(target, leash, end)?;
                    }
                }
                _ => session.sleep(IDLE_PAUSE)?,
            }

            view = watch.look()?;
            if view.me.is_dead() && options.flag_heroes {
                // At their flags they would never come to revive the player
                call_heroes_back(watch)?;
            }
            if watch.read(|| is_wiped(session, &view))? {
                return Err(Error::PartyWiped.into());
            }
            if self.ends_early(&view) {
                break;
            }
        }

        if !self.was_cut_short.get() {
            session.sleep_about(END_PAUSE)?;
        }
        if options.flag_heroes {
            // Before helping, because at their flags they would not come to revive somebody
            call_heroes_back(watch)?;
        }
        if ended == Ended::Done {
            self.help_party(leash)?;
        }
        self.takes_first_set()?;
        // While a map loads there are no foes either
        watch.check_map()?;
        Ok(ended)
    }

    /// Goes towards the target until the fight begins. From then on the player attacks it instead: this way is a straight line to a point,
    /// and where a ramp leads over other ground, the game takes the player below it, in Tahnnakai Temple around the whole building.
    pub(crate) fn go_near(&mut self, target: &Agent, end: Duration) -> watch::Result<()> {
        let left = end.saturating_sub(self.watch.session.now());
        let has_begun = |view: &View| {
            let mut near = self.near(view, None).into_iter();
            near.any(Agent::is_fighting)
        };
        let mut around = self.around;
        approach(self.watch, target, left, &mut around, &|view| {
            self.ends_early(view) || has_begun(view)
        })?;
        self.around = around;
        Ok(())
    }

    /// Attacks and uses the skills in order until the target or the player is dead, or the target has run away.
    ///
    /// Goes on with whatever the game has as target, so a target chosen by the user counts.
    // Utils.au3: UseSkillSequentially
    fn use_skills(
        &mut self,
        target: &Agent,
        leash: Option<Leash>,
        end: Duration,
    ) -> watch::Result<()> {
        let watch = self.watch;
        let session = watch.session;
        self.go_near(target, end)?;

        let mut target = self.agent(target.id)?;
        // False until the game has shown its target: the command to change it may still be on its way
        let mut is_chosen = false;
        for slot in SkillSlot::all().collect::<Vec<_>>().into_iter().cycle() {
            let Some(foe) = target.filter(is_living_foe) else {
                return Ok(());
            };
            if session.now() > end {
                return Ok(());
            }
            watch.send(Command::Attack(foe.id))?;
            session.sleep_with_ping(COMMAND_PAUSE)?;

            // It may have died, or the target may have changed in the meantime
            let is_same = !is_chosen
                || self
                    .current_target()?
                    .is_some_and(|current| current.id == foe.id);
            if is_same
                && self.agent(foe.id)?.as_ref().is_some_and(is_living_foe)
                && self.use_skill(slot, foe.id)?
            {
                session.sleep_with_ping(COMMAND_PAUSE)?;
            }

            target = self.current_target()?;
            is_chosen = true;
            if watch.me()?.is_dead() {
                return Ok(());
            }
            if (self.is_over.is_some() || self.is_cut_short.is_some())
                && self.ends_early(&watch.look()?)
            {
                return Ok(());
            }
            if let Some(foe) = &target
                && !foe.is_dead()
                && !is_within(leash, foe)
            {
                session.info("A foe ran away, not chasing it");
                watch.send(Command::CancelAction)?;
                return Ok(());
            }
        }
        Ok(())
    }

    /// Uses a skill and waits until it is done. False if it is empty or not recharged.
    ///
    /// The energy is not looked at: the original does, but in the wrong place, so its check never stops a skill.
    // Utils.au3: UseSkillEx
    fn use_skill(&self, slot: SkillSlot, target: AgentId) -> watch::Result<bool> {
        let watch = self.watch;
        let session = watch.session;
        let read_slot = || session.skillbar(Member::Player).map(|bar| *bar.slot(slot));
        let place = watch.read(read_slot)?;
        let Some(id) = place.skill.filter(|_| place.recharged) else {
            return Ok(false);
        };
        let skill = match session.skill(id) {
            Ok(skill) => skill,
            // Its turn comes again
            Err(error) if error.is_passing() => return Ok(false),
            Err(error) => return Err(error.into()),
        };
        if watch.me()?.is_dead() {
            return Ok(false);
        }
        let ping = session.ping().unwrap_or_default();
        let limit = cast_time(session, &skill) + skill.aftercast + 2 * ping;

        watch.send(Command::UseSkill {
            slot,
            target: Some(target),
        })?;
        let start = session.now();
        // Done when it is no longer being used and has begun to recharge
        while watch.me()?.is_casting() || watch.read(read_slot)?.recharged {
            session.sleep(CAST_PAUSE)?;
            if self.is_to_cut_short() || session.now().saturating_sub(start) > limit {
                break;
            }
        }
        Ok(true)
    }

    pub(crate) fn agent(&self, id: AgentId) -> watch::Result<Option<Agent>> {
        self.watch.read(|| self.watch.session.agent(id))
    }

    // GWA2.au3: GetCurrentTarget
    pub(crate) fn current_target(&self) -> watch::Result<Option<Agent>> {
        match self.watch.read(|| self.watch.session.target())? {
            Some(id) => self.agent(id),
            None => Ok(None),
        }
    }
}

/// Sends the heroes to places around the player, and leaves them there. The first ones stand `distance` away.
// Utils.au3: FanFlagHeroes, which adds 10 to its $range
pub fn spread_heroes(session: &Session, distance: f32) -> Result<()> {
    let sent = Watch::start(session).and_then(|watch| {
        let view = watch.look()?;
        send_around(&watch, &view, distance)
    });
    sent.map_err(|halt| match halt {
        // Only a walker is cut short
        watch::Halt::MapChanged | watch::Halt::CutShort => Error::NotLoaded,
        watch::Halt::Error(error) => error,
    })
}

/// Turned towards the nearest foe.
fn send_around(watch: &Watch, view: &View, spread: f32) -> watch::Result<()> {
    let party = watch.read(|| watch.session.party())?;
    let me = &view.me;
    let mut facing = me.rotation;
    if let Some(foe) = nearest_enemy(&view.agents, me, None) {
        let distance = foe.distance_to(me);
        if distance > 0.0 {
            facing = (
                (foe.position.x - me.position.x) / distance,
                (foe.position.y - me.position.y) / distance,
            );
        }
    }
    for (hero, at) in formation(me.position, facing, party.heroes.len(), spread) {
        watch.send(Command::FlagHero { hero, at: Some(at) })?;
    }
    Ok(())
}

pub(crate) fn is_living_foe(agent: &Agent) -> bool {
    agent.allegiance == Allegiance::Foe && !agent.is_dead() && agent.health > 0.0
}

/// The player has attack skills for a weapon that only reaches whoever stands beside it.
fn fights_by_hand(session: &Session) -> Result<bool> {
    let bar = session.skillbar(Member::Player)?;
    for id in bar.slots.iter().filter_map(|slot| slot.skill) {
        let weapon = session.skill(id)?.weapon;
        if weapon & BY_HAND != 0 && weapon & FROM_AFAR == 0 {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Time to use a skill. For attacks that of the weapon.
// Utils.au3: UseSkillEx and GetWeaponAttackTime
pub(crate) fn cast_time(session: &Session, skill: &Skill) -> Duration {
    if !skill.activation.is_zero() {
        return skill.activation;
    }
    // GWA2_ID_Skills.au3: ID_SKILL_AXE and the ones after it
    Duration::from_millis(match skill.weapon {
        // Axe, daggers, sword, any melee weapon
        1 | 8 | 128 | 185 => 1_330,
        // Bow
        2 => 2_025,
        // Hammer, any ranged weapon
        16 | 70 => 1_750,
        // Scythe, spear
        32 | 64 => 1_500,
        0 => 0,
        other => {
            session.warn(format!(
                "Skill {} needs an unknown weapon: {other}",
                skill.id
            ));
            0
        }
    })
}

/// Distance of the first places from the player. Outside `NEARBY`, so that no spell hits several.
// Utils.au3: KillFoesInArea calls FanFlagHeroes with 260
const SPREAD: f32 = 260.0 + 10.0;

/// Places of the heroes: how far ahead of the player and how far to its right.
const PLACES: [(f32, f32); 7] = [
    (0.0, 1.0),
    (0.0, -1.0),
    (-1.0, 0.0),
    (-1.0, 1.0),
    (-1.0, -1.0),
    (-2.0, 0.5),
    (-2.0, -0.5),
];

/// Who gets which place. Nobody is sent anywhere with more than 7 heroes, as they are not all the player's.
// Utils.au3: FanFlagHeroes
fn formation(
    me: Position,
    (cos, sin): (f32, f32),
    heroes: usize,
    spread: f32,
) -> impl Iterator<Item = (HeroIndex, Position)> {
    let order: &[u8] = match heroes {
        1..=5 => &[1, 2, 3, 4, 5],
        6..=7 => &[1, 2, 6, 3, 4, 5, 7],
        _ => &[],
    };
    order
        .iter()
        .zip(PLACES)
        .take(heroes)
        .filter_map(move |(hero, (ahead, right))| {
            let at = Position::new(
                me.x + (ahead * cos + right * sin) * spread,
                me.y + (ahead * sin - right * cos) * spread,
            );
            Some((HeroIndex::new(*hero)?, at))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places(heroes: usize) -> Vec<(u8, f32, f32)> {
        // Looking along x, so the right side is where y is negative
        formation(Position::new(100.0, 0.0), (1.0, 0.0), heroes, SPREAD)
            .map(|(hero, at)| (hero.number(), at.x, at.y))
            .collect()
    }

    #[test]
    fn heroes_stand_beside_and_behind_the_player() {
        assert_eq!(
            places(7),
            [
                (1, 100.0, -270.0),
                (2, 100.0, 270.0),
                (6, -170.0, 0.0),
                (3, -170.0, -270.0),
                (4, -170.0, 270.0),
                (5, -440.0, -135.0),
                (7, -440.0, 135.0),
            ]
        );
    }

    #[test]
    fn a_small_party_takes_the_first_places() {
        assert_eq!(
            places(3),
            [(1, 100.0, -270.0), (2, 100.0, 270.0), (3, -170.0, 0.0)]
        );
        assert!(places(0).is_empty());
        assert!(places(8).is_empty());
    }
}
