//! What only single steps of the campaign need: the bear form, powder kegs, and foes that weapons do not hurt.

use std::time::Duration;

use gw_api::inventory::drop_bundle;
use gw_api::npc::{NpcFilter, go_to_npc};
use gw_core::{
    Command, Error, Member, ModelId, Position, Result, Session, SkillId, SkillSlot, range,
};
use gw_data::SKILLS;

use super::{GoOptions, ItemFilter, Walker};
use crate::Ended;
use crate::combat::{FightOptions, Fighter};
use crate::talk::{APPROACH, wait_for_bundle};
use crate::watch::{self, Halt, Watch, finish};

/// A golem that is only hurt by an item which is charged first, and dropped next to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GolemBomb {
    pub golem: ModelId,
    pub item: ModelId,
    /// The object that charges the item.
    pub charger: Position,
    pub limit: Duration,
}

/// A boss whose armour is taken down with powder kegs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KegBoss {
    pub boss: ModelId,
    /// The NPC that gives the kegs.
    pub keeper: ModelId,
    /// Kegs before each fight.
    pub kegs: u32,
    /// Where the boss is, until it is seen.
    pub at: Position,
    pub limit: Duration,
}

// CampaignStory.au3: CAMPAIGN_STORY_SKILL_WAIT_MS
const SKILL_LIMIT: Duration = Duration::from_secs(5 * 60);
// CampaignStory.au3: CampaignStoryBear
const PAST_BARRICADE: f32 = 250.0;
// CampaignStory.au3: CampaignStoryBlast
const BLASTS: u32 = 4;
// CampaignStory.au3: CampaignStoryCross
const PAST_WALL: f32 = 300.0;
/// A boss that was seen is dead when it is gone for this long.
// CampaignStory.au3: CampaignStoryTrack
const GONE: Duration = Duration::from_secs(15);

/// A boss that is looked for again and again.
struct Boss {
    model: ModelId,
    at: Position,
    /// The last time it was there.
    seen: Option<Duration>,
    is_dead: bool,
}

impl Walker {
    /// Waits until one of these skills is on the skill bar. The game offers them in a window that only the user can use.
    // CampaignStory.au3: CampaignStoryWaitSkill. It beeps every 30 s
    pub fn wait_for_skill(&mut self, session: &Session, skills: &[SkillId]) -> Result<Ended> {
        finish((|| {
            let watch = self.on_map(session)?;
            if slot_of(&watch, skills)?.is_some() {
                return Ok(Ended::Done);
            }
            session.warn(
                "Please help: equip the skill that is offered in the game window, in any slot. The bot waits 5 minutes for it",
            );
            let start = session.now();
            while session.now().saturating_sub(start) < SKILL_LIMIT {
                if slot_of(&watch, skills)?.is_some() {
                    session.info("The skill is equipped, going on");
                    return Ok(Ended::Done);
                }
                session.sleep(Duration::from_millis(500))?;
            }
            Err(late("equipping the offered skill", SKILL_LIMIT))
        })())
    }

    /// Goes straight to a point and breaks the barricades on the way in bear form. Being there proves that they are open.
    // CampaignStory.au3: CampaignStoryBear
    pub fn break_through(
        &mut self,
        session: &Session,
        to: Position,
        limit: Duration,
    ) -> Result<Ended> {
        finish((|| {
            let watch = self.on_map(session)?;
            let start = session.now();
            while session.now().saturating_sub(start) < limit {
                self.wait_while_dead(&watch)?;
                if watch.me()?.position.distance_to(to) < PAST_BARRICADE {
                    return Ok(Ended::Done);
                }
                let force = bear_form(&watch)?;
                if self.fight_here(&watch)? {
                    continue;
                }
                watch.send(Command::Move(to))?;
                session.sleep(Duration::from_millis(1_500))?;
                if let Some(force) = force
                    && is_recharged(&watch, force)?
                {
                    use_skill(&watch, force)?;
                    session.sleep(Duration::from_millis(1_500))?;
                }
            }
            Err(late("breaking through the barricades", limit))
        })())
    }

    /// Blows up a wall with a powder keg, and goes past it.
    // CampaignStory.au3: CampaignStoryBlast
    pub fn blast(
        &mut self,
        session: &Session,
        keeper: ModelId,
        wall: Position,
        past: Position,
    ) -> Result<Ended> {
        finish((|| {
            let watch = self.on_map(session)?;
            // It may be open from a try before
            if self.cross(&watch, past)? {
                return Ok(Ended::Done);
            }
            for number in 1..=BLASTS {
                self.wait_while_dead(&watch)?;
                self.fight_here(&watch)?;
                if !self.take_keg(&watch, keeper)? {
                    session.warn(format!("Got no powder keg, try {number} of {BLASTS}"));
                    session.sleep(Duration::from_secs(2))?;
                    continue;
                }
                self.try_to_go(&watch, wall, false, GoOptions::default().failures)?;
                if !put_down(&watch)? {
                    continue;
                }
                session.sleep(Duration::from_millis(3_500))?;
                if self.cross(&watch, past)? {
                    return Ok(Ended::Done);
                }
            }
            Err(Error::Failed("the wall was not blown up".into()).into())
        })())
    }

    /// Charges the item and drops it next to the golem, again until the golem is dead.
    // CampaignStory.au3: CampaignStoryGolemBomb
    pub fn bomb_golem(&mut self, session: &Session, bomb: &GolemBomb) -> Result<Ended> {
        finish((|| {
            let watch = self.on_map(session)?;
            let mut golem = Boss::new(bomb.golem, bomb.charger);
            let without_fight = GoOptions {
                fight: false,
                ..GoOptions::default()
            };
            let start = session.now();
            while session.now().saturating_sub(start) < bomb.limit {
                self.wait_while_dead(&watch)?;
                golem.look(&watch)?;
                if golem.is_dead {
                    return Ok(Ended::Done);
                }
                if watch.me()?.weapon_type != 0 {
                    let limit = Duration::from_secs(5);
                    match self.pick_up_here(
                        &watch,
                        &ItemFilter::of(bomb.item),
                        limit,
                        &without_fight,
                    ) {
                        Err(Halt::Error(Error::Timeout { .. } | Error::PartyWiped)) => continue,
                        result => result?,
                    }
                }
                match self.use_here(&watch, bomb.charger, false, 1) {
                    Err(Halt::Error(Error::Failed(why))) => session.warn(why),
                    result => result?,
                }
                golem.look(&watch)?;
                if golem.seen.is_some() {
                    self.try_to_go(&watch, golem.at, false, 2)?;
                }
                put_down(&watch)?;
                session.sleep(Duration::from_millis(2_500))?;
            }
            Err(late("destroying the golem", bomb.limit))
        })())
    }

    /// Drops powder kegs next to a boss and fights it, again until it is dead.
    // CampaignStory.au3: CampaignStoryKegBoss
    pub fn kill_with_kegs(&mut self, session: &Session, plan: &KegBoss) -> Result<Ended> {
        finish((|| {
            let watch = self.on_map(session)?;
            let mut boss = Boss::new(plan.boss, plan.at);
            let fight = FightOptions {
                range: self.fights.range,
                timeout: Duration::from_secs(45),
                ..FightOptions::default()
            };
            let mut kegs = 0;
            let start = session.now();
            while session.now().saturating_sub(start) < plan.limit {
                self.wait_while_dead(&watch)?;
                boss.look(&watch)?;
                if boss.is_dead {
                    session.info("The boss is dead");
                    return Ok(Ended::Done);
                }
                if kegs < plan.kegs && self.take_keg(&watch, plan.keeper)? {
                    boss.look(&watch)?;
                    self.try_to_go(&watch, boss.at, false, 2)?;
                    if put_down(&watch)? {
                        kegs += 1;
                        session.info(format!("Dropped powder keg {kegs} of {}", plan.kegs));
                        session.sleep(Duration::from_millis(1_500))?;
                    }
                    continue;
                }
                kegs = 0;
                if watch.me()?.position.distance_to(boss.at) > range::EARSHOT {
                    self.try_to_go(&watch, boss.at, false, 2)?;
                }
                match Fighter::new(&watch, &fight).kill_foes(None) {
                    // Is counted while waiting to be revived
                    Err(Halt::Error(Error::PartyWiped)) => self.is_wiped = true,
                    result => result.map(|_| ())?,
                }
                session.sleep(Duration::from_millis(250))?;
            }
            Err(late("killing the boss", plan.limit))
        })())
    }

    /// Goes as near as it can: the caller looks whether that was enough.
    fn try_to_go(
        &mut self,
        watch: &Watch,
        to: Position,
        fight: bool,
        failures: u32,
    ) -> watch::Result<()> {
        let options = GoOptions {
            fight,
            failures,
            ..GoOptions::default()
        };
        match self.go(watch, to, &options) {
            Ok(_) | Err(Halt::Error(Error::Failed(_))) => Ok(()),
            Err(halt) => Err(halt),
        }
    }

    /// Whether there is a way to a point behind a wall now.
    // CampaignStory.au3: CampaignStoryCross
    fn cross(&mut self, watch: &Watch, past: Position) -> watch::Result<bool> {
        self.unblock_all();
        self.try_to_go(watch, past, true, 2)?;
        self.unblock_all();
        Ok(watch.me()?.position.distance_to(past) < PAST_WALL)
    }

    /// Gets a powder keg, unless the player carries something already. False if there was none to get.
    // CampaignStory.au3: CampaignStoryTakeKeg
    fn take_keg(&mut self, watch: &Watch, keeper: ModelId) -> watch::Result<bool> {
        let session = watch.session;
        if watch.me()?.weapon_type == 0 {
            return Ok(true);
        }
        let filter = NpcFilter {
            at: None,
            model: Some(keeper),
        };
        let limit = Duration::from_secs(20);
        let Some(npc) = self.wait_for_npc(watch, &filter, limit, |_| true)? else {
            return Ok(false);
        };
        let Some(agent) = watch.read(|| session.agent(npc))? else {
            return Ok(false);
        };
        if watch.me()?.distance_to(&agent) > APPROACH {
            let failures = GoOptions::default().failures;
            self.try_to_go(watch, agent.position, false, failures)?;
        }
        if watch.me()?.is_dead() {
            return Ok(false);
        }
        let result = go_to_npc(session, npc);
        watch.check_map_only()?;
        match result {
            Err(Error::Failed(why)) => session.debug(why),
            result => result?,
        }
        wait_for_bundle(watch, Duration::from_secs(5))
    }
}

impl Boss {
    fn new(model: ModelId, at: Position) -> Self {
        Self {
            model,
            at,
            seen: None,
            is_dead: false,
        }
    }

    // CampaignStory.au3: CampaignStoryTrack
    fn look(&mut self, watch: &Watch) -> watch::Result<()> {
        let view = watch.look()?;
        let now = watch.session.now();
        if let Some(boss) = view.agents.iter().find(|agent| agent.model == self.model) {
            self.at = boss.position;
            self.seen = Some(now);
            self.is_dead = boss.is_dead();
            return Ok(());
        }
        let is_gone = self
            .seen
            .is_some_and(|seen| now.saturating_sub(seen) > GONE);
        // It may only be out of sight
        let is_near = view.me.position.distance_to(self.at) < range::SPIRIT;
        self.is_dead |= is_gone && is_near && !view.me.is_dead();
        Ok(())
    }
}

/// The skill that breaks barricades, if the player is a bear. If not, it becomes one.
// CampaignStory.au3: CampaignStoryBearForm
fn bear_form(watch: &Watch) -> watch::Result<Option<SkillSlot>> {
    let bar = watch.read(|| watch.session.skillbar(Member::Player))?;
    let force = ids(["URSAN_FORCE_BLOOD_WASHES_BLOOD", "URSAN_FORCE"]);
    let fourth = SkillSlot::new(4);
    if let Some(slot) = fourth
        && bar
            .slot(slot)
            .skill
            .is_some_and(|skill| force.contains(&skill))
    {
        return Ok(Some(slot));
    }
    let forms = ids(["URSAN_AURA", "URSAN_BLESSING"]);
    if let Some(slot) = slot_of(watch, &forms)?
        && bar.slot(slot).recharged
    {
        use_skill(watch, slot)?;
        watch.session.sleep_about(Duration::from_secs(2))?;
    }
    Ok(None)
}

fn ids(names: [&str; 2]) -> Vec<SkillId> {
    names.iter().filter_map(|name| SKILLS.id(name)).collect()
}

/// The first of these skills that is on the skill bar.
// CampaignStory.au3: CampaignStorySkillSlot
fn slot_of(watch: &Watch, skills: &[SkillId]) -> watch::Result<Option<SkillSlot>> {
    let bar = watch.read(|| watch.session.skillbar(Member::Player))?;
    let find = |skill: &SkillId| {
        let mut slots = (1..=8).filter_map(SkillSlot::new);
        slots.find(|slot| bar.slot(*slot).skill == Some(*skill))
    };
    Ok(skills.iter().find_map(find))
}

fn is_recharged(watch: &Watch, slot: SkillSlot) -> watch::Result<bool> {
    let bar = watch.read(|| watch.session.skillbar(Member::Player))?;
    Ok(bar.slot(slot).recharged)
}

fn use_skill(watch: &Watch, slot: SkillSlot) -> watch::Result<()> {
    watch.send(Command::UseSkill { slot, target: None })
}

/// False if the player carried nothing, or still does.
pub(super) fn put_down(watch: &Watch) -> watch::Result<bool> {
    if watch.me()?.weapon_type != 0 {
        return Ok(false);
    }
    let result = drop_bundle(watch.session);
    watch.check_map_only()?;
    match result {
        Err(Error::CommandLost(_) | Error::Timeout { .. } | Error::Failed(_)) => Ok(false),
        result => Ok(result.map(|()| true)?),
    }
}

fn late(what: &str, limit: Duration) -> Halt {
    let what = what.into();
    Error::Timeout { what, limit }.into()
}
