//! What each action does. All of it is done by `gw-api` and `gw-engine`.
//!
//! To add one: a branch in [`Stage::act`]. Return errors as they are: the run adds which action it
//! was, and handles `optional`, deaths and map changes.

use std::time::Duration;

use gw_api::inventory::drop_bundle;
use gw_api::npc::{Faction, NpcFilter, take_blessing};
use gw_api::orders::{call_all_back, change_weapon_set, flag_hero, flag_party, use_hero_skill};
use gw_api::quests::abandon_quest;
use gw_api::teams::set_behaviour;
use gw_api::travel::{enter_challenge, exit_to, exit_to_part, resign_and_return, travel_to};
use gw_api::vanquish::check_vanquished;
use gw_core::{
    Command, Error, HeroIndex, Instance, MapId, MapState, ModelId, Position, Result, WeaponSet,
};
use gw_engine::{
    Defend, Ended, FightOptions, Follow, GoOptions, GolemBomb, Hold, ItemFilter, KegBoss,
    MoveOptions, Purchase, Sweep, Talked, buy_material, is_defeated_alive, kill_foes, move_to,
    walk_and_fight,
};

use super::farm::Later;
use super::stage::Stage;
use super::{LOOK_AGAIN, ends_run, map_name};
use crate::format::{self, Action, ActionKind, Fight, HeroTarget, Heroes};

// CampaignStory.au3: CampaignStoryWaitMap, CAMPAIGN_STORY_TALKS
const TALK_AGAIN: Duration = Duration::from_secs(25);
const TALKS: u32 = 3;
/// A way takes up to so many items of the kind it looks for at each of its points.
const MOST_AT_A_POINT: usize = 10;

/// The map that `wait_map` waits for.
struct MapAhead {
    map: MapId,
    /// The outpost with the same ID is not it.
    is_mission: bool,
}

impl MapAhead {
    fn is(&self, now: &MapState) -> bool {
        now.id == self.map && (!self.is_mission || now.instance == Instance::Explorable)
    }
}

impl Stage<'_> {
    pub fn act(&mut self, action: &Action) -> Result<Ended> {
        let session = self.session;
        let at_marker = self.at_marker(action)?;
        let action = at_marker.as_ref().unwrap_or(action);
        self.set_looting(&action.fight);
        match &action.kind {
            ActionKind::Route {
                points,
                clear,
                loot,
            } => return self.route(points, *clear, *loot, &action.fight),
            // The ways of a bot are straight. Heroes are sent ahead where the way is long and full of foes
            ActionKind::Run { points, flag } if *flag || self.step.is_some() => {
                return self.run_around(points, *flag);
            }
            ActionKind::Run { points, .. } => return self.run_to(points),
            ActionKind::WaitMap {
                map,
                timeout,
                mission,
            } => {
                let to = MapAhead {
                    map: *map,
                    is_mission: *mission,
                };
                return self.wait_for_map(&to, *timeout, &action.fight);
            }
            ActionKind::Talk { .. } => return self.talk(action),
            ActionKind::Hold {
                at,
                radius,
                timeout,
                quiet,
                until,
            } => {
                let hold = Hold {
                    at: *at,
                    radius: *radius,
                    quiet: *quiet,
                    until: *until,
                    limit: self.at_most(*timeout),
                };
                return self.walker_for(&action.fight)?.hold(session, &hold);
            }
            ActionKind::Defend(defend) => {
                let mut defend = Defend {
                    limit: self.at_most(defend.limit),
                    ..defend.clone()
                };
                for guard in &mut defend.guards {
                    guard.heroes = self.heroes_there(&guard.heroes)?;
                }
                return self.walker_for(&action.fight)?.defend(session, &defend);
            }
            ActionKind::Follow {
                model,
                at,
                until,
                radius,
                range,
                timeout,
            } => {
                let npc = NpcFilter {
                    at: *at,
                    model: Some(*model),
                };
                let follow = Follow {
                    npc,
                    until: *until,
                    radius: *radius,
                    range: *range,
                    limit: self.at_most(*timeout),
                };
                return self.walker_for(&action.fight)?.follow(session, &follow);
            }
            ActionKind::Use { at, run, times } => {
                let walker = self.walker_for(&action.fight)?;
                return walker.use_object(session, *at, !*run, *times);
            }
            ActionKind::Loot { item, timeout } => {
                let limit = self.at_most(*timeout);
                let options = GoOptions::default();
                let walker = self.walker_for(&action.fight)?;
                return walker.pick_up_item(session, item, limit, &options);
            }
            ActionKind::LootAll { rounds } => return self.loot_all(*rounds),
            ActionKind::Quest {
                quest,
                until,
                radius,
                timeout,
            } => {
                let limit = self.at_most(*timeout);
                return self.go_on_with_quest(*quest, *until, *radius, limit, &action.fight);
            }
            ActionKind::SecondProfession { at, quest, answers } => {
                return self.choose_second_profession(action, *at, *quest, answers);
            }
            ActionKind::Learn { at } => self.learn(*at)?,
            ActionKind::Craft => self.craft()?,
            ActionKind::Drop => {
                drop_bundle(session)?;
                session.sleep_about(Duration::from_secs(1))?;
            }
            ActionKind::Flag { at, heroes } => self.flag(heroes, Some(*at))?,
            ActionKind::Unflag { heroes } => self.flag(heroes, None)?,
            ActionKind::Kneel => {
                // Whoever still walks does not kneel
                session.send(Command::CancelAction)?;
                session.sleep_about(Duration::from_millis(500))?;
                session.send(Command::Kneel)?;
                session.sleep_about(Duration::from_secs(2))?;
            }
            ActionKind::Clear { at } => {
                let options = self.fight_options(&action.fight);
                return match self.looter() {
                    Some(looter) => looter.walk_and_fight(session, *at, &options),
                    None => walk_and_fight(session, *at, &options),
                };
            }
            ActionKind::Sweep { hunt, whole_map } => {
                let sweep = match (hunt, whole_map) {
                    (true, true) => Sweep::HUNT_ALL,
                    (true, false) => Sweep::HUNT,
                    (false, _) => Sweep::EXPLORE,
                };
                return self.sweep(sweep, &action.fight, None);
            }
            ActionKind::Hunt { quest, boss, at } => {
                return self.hunt(*quest, boss.as_deref(), at, &action.fight);
            }
            ActionKind::EnterMission { map, timeout } => {
                enter_challenge(session, *map, self.at_most(*timeout))?;
                self.forget_map();
            }
            ActionKind::Mission {
                goals,
                map,
                timeout,
            } => {
                return self.mission(goals, map.is_some(), *timeout, &action.fight);
            }
            ActionKind::Wait { time } if self.step.is_some() => {
                return self.walker()?.wait(session, *time);
            }
            ActionKind::Wait { time } => return self.wait(*time, &action.fight),
            ActionKind::Exit { at, part: true, .. } => {
                exit_to_part(session, *at)?;
                // The ID of the map does not tell
                self.forget_map();
            }
            ActionKind::Exit { at, map, .. } if self.step.is_some() || self.is_story => {
                if self.loaded_map()?.id != *map {
                    return self.walker_for(&action.fight)?.exit(session, *at, *map);
                }
            }
            ActionKind::Exit { at, map, .. } => exit_to(session, *at, *map)?,
            ActionKind::WalkTo { map } => return self.walk_to(*map, &action.fight),
            ActionKind::Travel { map } if self.step.is_some() => self.arrive_at(*map)?,
            ActionKind::Travel { map } => travel_to(session, *map, self.districts)?,
            ActionKind::Resign => resign_and_return(session, self.outpost)?,
            ActionKind::Blessing { at, faction } => {
                let faction = match faction {
                    format::Faction::Luxon => Faction::Luxon,
                    format::Faction::Kurzick => Faction::Kurzick,
                };
                take_blessing(session, *at, faction)?;
            }
            ActionKind::CheckVanquished => check_vanquished(session)?,
            ActionKind::Weapon { set } => {
                let wrong = || Error::Failed(format!("there is no weapon set {set}"));
                change_weapon_set(session, WeaponSet::new(*set).ok_or_else(wrong)?)?;
            }
            ActionKind::Behaviour { heroes, behaviour } => {
                for hero in self.heroes_there(heroes)? {
                    set_behaviour(session, hero, (*behaviour).into())?;
                }
            }
            ActionKind::Abandon { quest } => {
                abandon_quest(session, *quest)?;
            }
            ActionKind::Buy {
                material,
                amount,
                gold,
            } => {
                let purchase = Purchase {
                    material: *material,
                    amount: *amount,
                    gold: *gold,
                };
                let bought = buy_material(session, &purchase)?;
                self.bought = Some(self.bought.unwrap_or(0) + bought);
            }
            ActionKind::HeroSkill {
                hero,
                slot,
                target,
                after,
            } => {
                let missing = || Error::Failed(format!("hero {} is not there", hero.number()));
                let target = match target {
                    HeroTarget::Hero => None,
                    HeroTarget::Player => Some(self.read("the player", || session.player_id())?),
                };
                if let Some(after) = after {
                    self.later.push(Later {
                        due: session.now() + *after,
                        hero: *hero,
                        slot: *slot,
                        target,
                    });
                    return self.do_what_is_due().map(|()| Ended::Done);
                }
                let hero = self.places.find(session, *hero)?.ok_or_else(missing)?;
                use_hero_skill(session, hero, *slot, target)?;
            }
            ActionKind::UseSkill {
                slot,
                target,
                wait,
                force,
            } => self.use_skill(*slot, *target, *wait, *force)?,
            ActionKind::LeaveOutpost { way, map, back } => self.leave_outpost(way, *map, back)?,
            ActionKind::RunPast {
                points,
                precision,
                heal,
            } => self.run_past(points, *precision, *heal)?,
            ActionKind::RunAmong { at, range } => self.run_among(*at, *range)?,
            ActionKind::Pull { at, range } => self.pull(*at, *range)?,
            ActionKind::Pause {
                time,
                while_foes,
                until_foes,
            } => self.pause(*time, *while_foes, *until_foes)?,
            ActionKind::OpenChests { range } => self.open_chests(*range)?,
            ActionKind::Skill { skills } => {
                let walker = self.walker_for(&action.fight)?;
                return walker.wait_for_skill(session, skills);
            }
            ActionKind::Bear { at, timeout } => {
                let limit = self.at_most(*timeout);
                let walker = self.walker_for(&action.fight)?;
                return walker.break_through(session, *at, limit);
            }
            ActionKind::Blast { keeper, at, past } => {
                let walker = self.walker_for(&action.fight)?;
                return walker.blast(session, *keeper, *at, *past);
            }
            // The golem has to be seen in any case
            ActionKind::GolemBomb {
                golem,
                item,
                charger,
                at: _,
                timeout,
            } => {
                let bomb = GolemBomb {
                    golem: *golem,
                    item: *item,
                    charger: *charger,
                    limit: self.at_most(*timeout),
                };
                return self.walker_for(&action.fight)?.bomb_golem(session, &bomb);
            }
            ActionKind::KegBoss {
                boss,
                keeper,
                kegs,
                at,
                timeout,
            } => {
                let plan = KegBoss {
                    boss: *boss,
                    keeper: *keeper,
                    kegs: *kegs,
                    // CampaignStory.au3: CampaignStoryNewBoss
                    at: at.unwrap_or(Position::new(0.0, 0.0)),
                    limit: self.at_most(*timeout),
                };
                let walker = self.walker_for(&action.fight)?;
                return walker.kill_with_kegs(session, &plan);
            }
        }
        Ok(Ended::Done)
    }

    /// Where these heroes really are. Those that are missing are left out.
    // CampaignStory.au3: CampaignStoryFlag
    fn heroes_there(&self, named: &[HeroIndex]) -> Result<Vec<HeroIndex>> {
        let mut there = Vec::new();
        for hero in named {
            match self.places.find(self.session, *hero)? {
                Some(hero) => there.push(hero),
                None => {
                    let number = hero.number();
                    self.session
                        .warn(format!("Hero {number} is not there and is left out"));
                }
            }
        }
        Ok(there)
    }

    /// Goes to the points around walls, and fights on the way.
    // CampaignStory.au3: CampaignStoryRoute
    fn route(
        &mut self,
        points: &[Position],
        clear: Option<f32>,
        loot: Option<ModelId>,
        fight: &Fight,
    ) -> Result<Ended> {
        let session = self.session;
        let mut has_reached = false;
        for point in points {
            self.keep_up_always()?;
            let options = GoOptions::default();
            let options = GoOptions {
                timeout: self.at_most(options.timeout),
                ..options
            };
            let to_clear = clear.map(|radius| Hold {
                at: *point,
                radius,
                quiet: Some(Duration::from_secs(1)),
                until: None,
                limit: self.at_most(Duration::from_secs(5 * 60)),
            });
            let walker = self.walker_for(fight)?;
            match walker.go_to(session, *point, &options) {
                Ok(Ended::Done) => has_reached = true,
                Ok(Ended::TimeLimit) | Err(Error::Failed(_)) => {
                    let (x, y) = (point.x, point.y);
                    session.warn(format!("No way to {x}, {y}, leaving that point out"));
                }
                // On another map, there is nothing more to do here
                result => return result,
            }
            if let Some(hold) = to_clear {
                match walker.hold(session, &hold)? {
                    Ended::Done | Ended::TimeLimit => {}
                    ended => return Ok(ended),
                }
            }
            if let Some(model) = loot {
                let wanted = ItemFilter::of(model);
                // Quests ask for several of the same, and each foe of a group can leave one. The original takes one at each point
                for _ in 0..MOST_AT_A_POINT {
                    match walker.pick_up_item(session, &wanted, Duration::ZERO, &options) {
                        Ok(Ended::Done) => {}
                        // It lies at one of the points only
                        Ok(Ended::TimeLimit) | Err(Error::Timeout { .. }) => break,
                        ended => return ended,
                    }
                }
            }
        }
        if has_reached {
            Ok(Ended::Done)
        } else {
            Err(Error::Failed("no point could be reached".into()))
        }
    }

    /// Waits to be in a map. If the action before was a talk that seems to have done nothing, it is had again.
    // CampaignStory.au3: CampaignStoryWaitMap
    fn wait_for_map(&mut self, to: &MapAhead, limit: Duration, fight: &Fight) -> Result<Ended> {
        let session = self.session;
        let talk = self.previous.clone();
        let talk = talk.filter(|action| matches!(action.kind, ActionKind::Talk { .. }));
        let began = session.now();
        let mut talks = 1;
        let mut has_looked = false;
        while !to.is(&self.loaded_map()?) {
            let left = limit.saturating_sub(session.now().saturating_sub(began));
            let left = self.at_most(left);
            if left.is_zero() {
                return Err(Error::Timeout {
                    what: format!("getting to {}", map_name(to.map)),
                    limit,
                });
            }
            let time = talk.as_ref().map_or(left, |_| left.min(TALK_AGAIN));
            match self.walker_for(fight)?.wait(session, time)? {
                Ended::Done if left > time => {}
                Ended::Done => continue,
                ended => return Ok(ended),
            }
            let Some(talk) = &talk else { continue };
            if talks < TALKS {
                talks += 1;
                session.info("Nothing happened, talking again");
                match self.talk(talk) {
                    Ok(Ended::MapChanged) => return Ok(Ended::MapChanged),
                    Err(error) if ends_run(&error) || self.is_cancelled() => return Err(error),
                    Err(error) => session.warn(error.to_string()),
                    Ok(_) => {}
                }
            } else if !has_looked && (self.step.is_some() || self.is_story) {
                has_looked = true;
                if let Talked::MapChanged = self.look_for_quest(talk)? {
                    return Ok(Ended::MapChanged);
                }
            } else if self.step.is_some() {
                return Err(self.cancel(talk));
            }
        }
        Ok(Ended::Done)
    }

    /// Goes to the points around walls without fighting back.
    // CampaignStory.au3: CampaignStoryRun
    fn run_around(&mut self, points: &[Position], with_flag: bool) -> Result<Ended> {
        let session = self.session;
        for point in points {
            self.keep_up_always()?;
            if with_flag {
                flag_party(session, *point)?;
            }
            let options = GoOptions {
                fight: false,
                ..GoOptions::default()
            };
            let options = GoOptions {
                timeout: self.at_most(options.timeout),
                ..options
            };
            match self.walker()?.go_to(session, *point, &options)? {
                Ended::Done => {}
                Ended::TimeLimit => {
                    return Err(Error::Timeout {
                        what: format!("walking to {}, {}", point.x, point.y),
                        limit: options.timeout,
                    });
                }
                ended => return Ok(ended),
            }
        }
        if with_flag {
            call_all_back(session)?;
        }
        Ok(Ended::Done)
    }

    /// Sends heroes to a point, or calls them back.
    // CampaignStory.au3: CampaignStoryFlag. `unflag` always calls all back there
    fn flag(&self, heroes: &Heroes, at: Option<Position>) -> Result<()> {
        let session = self.session;
        match (heroes, at) {
            (Heroes::All, Some(at)) => flag_party(session, at)?,
            (Heroes::All, None) => call_all_back(session)?,
            (Heroes::Some(heroes), at) => {
                for hero in self.heroes_there(heroes)? {
                    flag_hero(session, hero, at)?;
                }
            }
        }
        session.sleep_about(Duration::from_millis(300))
    }

    /// Goes to the points in straight lines, as the original does. Where the player gets stuck, it goes around.
    // CampaignStory.au3: CampaignStoryRun. A failed MoveTo is ignored in LuxonMountQinkai.au3: GoToMountQinkai, which begins
    // again until the player is outside
    fn run_to(&mut self, points: &[Position]) -> Result<Ended> {
        for point in points {
            self.keep_up_always()?;
            let options = MoveOptions::default();
            let options = MoveOptions {
                timeout: self.at_most(options.timeout),
                ..options
            };
            let moved = match move_to(self.session, *point, &options) {
                // Seen in House zu Heltzer, where the way depends on where the player arrives
                Err(Error::Failed(reason)) if !self.is_dead()? => {
                    self.session
                        .info(format!("{reason}. Looking for a way around"));
                    self.run_around(&[*point], false)?
                }
                moved => moved?,
            };
            match moved {
                Ended::Done => {}
                Ended::TimeLimit => {
                    return Err(Error::Timeout {
                        what: format!("walking to {}, {}", point.x, point.y),
                        limit: options.timeout,
                    });
                }
                ended => return Ok(ended),
            }
        }
        Ok(Ended::Done)
    }

    // CampaignStory.au3: CampaignStoryWait
    fn wait(&mut self, time: Duration, fight: &Fight) -> Result<Ended> {
        let session = self.session;
        let time = self.at_most(time);
        let start = session.now();
        let map = self.loaded_map()?;
        loop {
            let left = time.saturating_sub(session.now().saturating_sub(start));
            if left.is_zero() {
                return Ok(Ended::Done);
            }
            match session.map() {
                Ok(now) if now != map => return Ok(Ended::MapChanged),
                Err(error) if !error.is_passing() => return Err(error),
                _ => {}
            }
            if map.instance == Instance::Explorable && self.has_foe_within(fight.range)? {
                let options = self.fight_options(fight);
                let ended = match self.looter() {
                    Some(looter) => looter.kill_foes(session, &options, None),
                    None => kill_foes(session, &options, None),
                };
                match ended? {
                    Ended::Done | Ended::TimeLimit => {}
                    ended => return Ok(ended),
                }
            } else if self.is_dead()? {
                return Err(Error::Failed("the player died while waiting".into()));
            }
            match is_defeated_alive(session) {
                Ok(true) => return Err(Error::Defeated),
                Err(error) if !error.is_passing() => return Err(error),
                _ => {}
            }
            session.sleep(LOOK_AGAIN.min(left))?;
        }
    }

    /// No if it cannot be read: the next look comes soon.
    fn has_foe_within(&self, range: f32) -> Result<bool> {
        let session = self.session;
        let look = || -> Result<bool> {
            let me = session.player()?;
            let agents = session.agents()?;
            Ok(agents
                .iter()
                .any(|agent| agent.is_enemy() && agent.distance_to(&me) <= range))
        };
        match look() {
            Err(error) if error.is_passing() => Ok(false),
            result => result,
        }
    }

    /// The limits of the action, and never longer than the run may still take.
    pub(super) fn fight_options(&self, fight: &Fight) -> FightOptions {
        FightOptions {
            range: fight.range,
            timeout: self.at_most(fight.timeout),
            chase: fight.chase,
            call_target: fight.call_target,
            flag_heroes: fight.flag_heroes,
            approach_first: fight.approach_first,
            lead_out: fight.lead_out,
            first: Vec::new(),
            rules: self.skill_rules.clone(),
        }
    }
}
