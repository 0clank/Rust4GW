//! What each action does. All of it is done by `gw-api` and `gw-engine`.
//!
//! To add one: a branch in [`Run::act`], and the action in `built.rs`. Return errors as they are: [`Run`] adds which action it
//! was, and handles `optional`, deaths and map changes.

use std::time::Duration;

use gw_api::npc::{Faction, take_blessing};
use gw_api::orders::{change_weapon_set, use_hero_skill};
use gw_api::teams::set_behaviour;
use gw_api::travel::{exit_to, resign_and_return, travel_to};
use gw_api::vanquish::check_vanquished;
use gw_core::{Error, HeroIndex, Instance, Position, Result, WeaponSet};
use gw_engine::{Ended, FightOptions, MoveOptions, kill_foes, move_to, walk_and_fight};

use super::{LOOK_AGAIN, Run};
use crate::format::{self, Action, ActionKind, Fight, HeroTarget};

impl Run<'_> {
    pub(super) fn act(&self, action: &Action) -> Result<Ended> {
        let session = self.session;
        match &action.kind {
            // `flag` is not built yet
            ActionKind::Run { points, .. } => return self.run_to(points),
            ActionKind::Clear { at } => {
                return walk_and_fight(session, *at, &self.fight_options(&action.fight));
            }
            ActionKind::Wait { time } => return self.wait(*time, &action.fight),
            ActionKind::Exit { at, map } => exit_to(session, *at, *map)?,
            ActionKind::Travel { map } => travel_to(session, *map, self.bot.districts)?,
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
            ActionKind::HeroSkill { hero, slot, target } => {
                let missing = || Error::Failed(format!("hero {} is not there", hero.number()));
                let target = match target {
                    HeroTarget::Hero => None,
                    HeroTarget::Player => Some(self.read("the player", || session.player_id())?),
                };
                let hero = self.places.find(session, *hero)?.ok_or_else(missing)?;
                use_hero_skill(session, hero, *slot, target)?;
            }
            // Found before the run, see `built.rs`
            other => {
                return Err(Error::Failed(format!(
                    "the action {:?} is not built yet",
                    other.name()
                )));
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

    // CampaignStory.au3: CampaignStoryRun. A failed MoveTo is ignored in LuxonMountQinkai.au3: GoToMountQinkai
    fn run_to(&self, points: &[Position]) -> Result<Ended> {
        for point in points {
            let options = MoveOptions::default();
            let options = MoveOptions {
                timeout: options.timeout.min(self.time_left()),
                ..options
            };
            match move_to(self.session, *point, &options)? {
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
    fn wait(&self, time: Duration, fight: &Fight) -> Result<Ended> {
        let session = self.session;
        let time = time.min(self.time_left());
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
                match kill_foes(session, &self.fight_options(fight), None)? {
                    Ended::Done | Ended::TimeLimit => {}
                    ended => return Ok(ended),
                }
            } else if self.is_dead()? {
                return Err(Error::Failed("the player died while waiting".into()));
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
    fn fight_options(&self, fight: &Fight) -> FightOptions {
        FightOptions {
            range: fight.range,
            timeout: fight.timeout.min(self.time_left()),
            chase: fight.chase,
            call_target: fight.call_target,
            flag_heroes: fight.flag_heroes,
            approach_first: fight.approach_first,
        }
    }
}
