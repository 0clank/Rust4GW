//! Single skills at the right moment, for bots that do not simply use them from 1 to 8.

use std::time::Duration;

use gw_core::{
    AgentId, Allegiance, Command, Error, HeroIndex, Member, Result, Session, Skill, SkillSlot,
    SkillbarSlot,
};

use super::here;
use crate::watch::{self, Watch};

const LOOK_AGAIN: Duration = Duration::from_millis(50);

/// Uses a skill of the player and waits until it is done. `None` as the target is the player. `limit` is the longest time to
/// wait, or as long as the skill needs if left out.
///
/// False if it is empty or not recharged, if the player is dead or dies, or if it was not seen to be used in time. A skill
/// that needs no time to recharge was used once the player has stopped using it, or its adrenaline is gone.
///
/// The energy is not looked at: the original does, but in the wrong place, so its check never stops a skill.
// Utils.au3: UseSkillEx without a limit, UseSkillExNew with one. They do not see that an adrenaline skill was used
pub fn use_skill(
    session: &Session,
    slot: SkillSlot,
    target: Option<AgentId>,
    limit: Option<Duration>,
) -> Result<bool> {
    here(session, |watch| use_here(watch, slot, target, limit, None))
}

/// [`use_skill`], and tells the player to use another skill this long after the command, while the first one is still being
/// cast. The other one has to be one without casting time, and is left out if it is not recharged then. It is not looked at
/// whether it was used.
// Kappa.au3: KappaCastDefensiveSkills uses Deadly Paradox late in the casting of Shadow Form, by a timer
pub fn use_skill_with(
    session: &Session,
    slot: SkillSlot,
    target: Option<AgentId>,
    other: SkillSlot,
    delay: Duration,
) -> Result<bool> {
    let other = Some((other, delay));
    here(session, |watch| use_here(watch, slot, target, None, other))
}

/// Tells the player to use a skill and does not wait, for bots that have to look after something else while it is cast.
///
/// False if nothing was sent: the place is empty, the skill is not recharged, there is not enough energy or the player is dead.
/// Adrenaline is not looked at. Whether the skill was used shows only later, by its recharge or its effect.
// Warden.au3: WardenUseSkillInstant
pub fn start_skill(session: &Session, slot: SkillSlot, target: Option<AgentId>) -> Result<bool> {
    here(session, |watch| {
        let place = place(watch, Member::Player, slot)?;
        let Some(id) = place.skill.filter(|_| place.recharged) else {
            return Ok(false);
        };
        let me = watch.me()?;
        let skill = watch.read(|| session.skill(id))?;
        if me.is_dead() || me.energy_points() < skill.energy as f32 {
            return Ok(false);
        }
        watch.send(Command::UseSkill { slot, target })?;
        Ok(true)
    })
}

/// Waits until a skill is recharged and uses it at once, as for an enchantment that must not end.
///
/// False if it is empty or was not seen to be used. Fails if the player dies, and after `limit` if it does not recharge.
// Vaettirs.au3: VaettirsCheckShadowForm, which has no limit
pub fn use_when_recharged(
    session: &Session,
    slot: SkillSlot,
    target: Option<AgentId>,
    limit: Duration,
) -> Result<bool> {
    here(session, |watch| {
        let start = session.now();
        loop {
            if watch.me()?.is_dead() {
                return Err(Error::Failed("the player died".into()).into());
            }
            let now = place(watch, Member::Player, slot)?;
            if now.skill.is_none() || now.recharged {
                return use_here(watch, slot, target, None, None);
            }
            if session.now().saturating_sub(start) > limit {
                let what = format!("the recharge of skill {}", slot.number());
                return Err(Error::Timeout { what, limit }.into());
            }
            session.sleep(LOOK_AGAIN)?;
        }
    })
}

fn use_here(
    watch: &Watch,
    slot: SkillSlot,
    target: Option<AgentId>,
    limit: Option<Duration>,
    mut also: Option<(SkillSlot, Duration)>,
) -> watch::Result<bool> {
    let session = watch.session;
    let before = place(watch, Member::Player, slot)?;
    let Some(id) = before.skill.filter(|_| before.recharged) else {
        return Ok(false);
    };
    if watch.me()?.is_dead() {
        return Ok(false);
    }
    let skill = watch.read(|| session.skill(id))?;
    let ping = session.ping().unwrap_or_default();
    let limit = limit.unwrap_or_else(|| cast_time(session, &skill) + skill.aftercast + 2 * ping);

    watch.send(Command::UseSkill { slot, target })?;
    let start = session.now();
    let mut has_begun = false;
    loop {
        let me = watch.me()?;
        has_begun |= me.skill == Some(id);
        if !me.is_casting() {
            let now = place(watch, Member::Player, slot)?;
            let is_used = !now.recharged
                || now.adrenaline < before.adrenaline
                || has_begun && skill.recharge.is_zero();
            if is_used {
                return Ok(true);
            }
        }
        if let Some((other, delay)) = also
            && session.now().saturating_sub(start) >= delay
        {
            also = None;
            if place(watch, Member::Player, other)?.recharged {
                watch.send(Command::UseSkill {
                    slot: other,
                    target: None,
                })?;
            }
        }
        // The original waits on for a dead player
        if me.is_dead() || session.now().saturating_sub(start) > limit {
            return Ok(false);
        }
        session.sleep(LOOK_AGAIN)?;
    }
}

/// Uses a skill again and again until it worked, as for one on which everything depends. It waits for energy too.
///
/// False if there is nothing to do: the skill was not recharged when this began, or the foe it is for is dead or gone. Fails if
/// the player dies, and with [`Error::CommandLost`] after `limit`.
// DrakeFlesh.au3, DragonMoss.au3, SkaleFins.au3 and others: While IsRecharged(...) UseSkillEx(...), which has no limit
pub fn force_skill(
    session: &Session,
    slot: SkillSlot,
    target: Option<AgentId>,
    limit: Duration,
) -> Result<bool> {
    here(session, |watch| {
        let start = session.now();
        let is_ready = || -> watch::Result<bool> {
            let place = place(watch, Member::Player, slot)?;
            Ok(place.skill.is_some() && place.recharged)
        };
        if !is_ready()? {
            return Ok(false);
        }
        loop {
            if use_here(watch, slot, target, None, None)? {
                return Ok(true);
            }
            if watch.me()?.is_dead() {
                return Err(Error::Failed("the player died".into()).into());
            }
            // It was used after all, but later than expected
            if !is_ready()? {
                return Ok(true);
            }
            if let Some(target) = target {
                let agent = watch.read(|| session.agent(target))?;
                if agent.is_none_or(|agent| {
                    agent.allegiance == Allegiance::Foe
                        && (agent.is_dead() || agent.has_no_health())
                }) {
                    return Ok(false);
                }
            }
            if session.now().saturating_sub(start) > limit {
                let what = format!("using skill {}", slot.number());
                return Err(Error::CommandLost(what).into());
            }
            session.sleep_about(LOOK_AGAIN)?;
        }
    })
}

/// Makes a hero use a skill, and waits until it recharges. `None` as the target is the hero itself.
///
/// False if the hero is dead or not there, if the skill is empty or not recharged, or if it was not seen to be used in the
/// time that it needs. The original says yes then.
// Utils.au3: UseHeroSkillEx. While waiting, it looks at the skill of the player in that place, not at that of the hero
pub fn use_hero_skill(
    session: &Session,
    hero: HeroIndex,
    slot: SkillSlot,
    target: Option<AgentId>,
) -> Result<bool> {
    here(session, |watch| {
        let party = watch.read(|| session.party())?;
        let Some(agent) = party.hero(hero).and_then(|hero| hero.agent) else {
            return Ok(false);
        };
        let agent = watch.read(|| session.agent(agent))?;
        if agent.is_none_or(|agent| agent.is_dead()) {
            return Ok(false);
        }
        let of = Member::Hero(hero);
        let before = place(watch, of, slot)?;
        let Some(id) = before.skill.filter(|_| before.recharged) else {
            return Ok(false);
        };
        let skill = watch.read(|| session.skill(id))?;
        let ping = session.ping().unwrap_or_default();
        let limit = skill.activation + skill.aftercast + ping;

        watch.send(Command::UseHeroSkill { hero, slot, target })?;
        let start = session.now();
        loop {
            session.sleep_with_ping(LOOK_AGAIN)?;
            if !place(watch, of, slot)?.recharged {
                return Ok(true);
            }
            if session.now().saturating_sub(start) > limit {
                return Ok(false);
            }
        }
    })
}

fn place(watch: &Watch, of: Member, slot: SkillSlot) -> watch::Result<SkillbarSlot> {
    watch.read(|| Ok(*watch.session.skillbar(of)?.slot(slot)))
}

/// Time to use a skill. For attacks that of the weapon.
// Utils.au3: UseSkillEx and GetWeaponAttackTime
fn cast_time(session: &Session, skill: &Skill) -> Duration {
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
            let id = skill.id;
            session.warn(format!("Skill {id} needs an unknown weapon: {other}"));
            0
        }
    })
}
