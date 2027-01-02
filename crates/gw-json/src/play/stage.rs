//! What the actions need to know of the run they are part of. Bots and campaign steps share it.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use gw_api::consumables::Consumables;
use gw_api::travel::Districts;
use gw_core::{Answer, Error, Instance, MapId, MapState, ModelId, Result, Session};
use gw_engine::cinematics::wait_loaded;
use gw_engine::tactics::RuleBook;
use gw_engine::{Ended, Journey, Looter, MissionGoal, Sweep, Walker};

use super::farm::Later;
use super::party::{PartyPlan, Places};
use super::{READ_LIMIT, read};
use crate::format::{Action, Fight};
use crate::setup::{KnownFoes, keep_up, keep_up_always};

/// From then on a character only gets skill points.
// https://wiki.guildwars.com/wiki/Level
const HIGHEST_LEVEL: u8 = 20;

/// Whether the character is still below the highest level, and so most likely its party too.
pub(crate) fn is_growing(session: &Session) -> Result<bool> {
    let level = || Ok(session.player()?.level);
    let level = read(session, "the level of the player", READ_LIMIT, level)?;
    Ok((1..HIGHEST_LEVEL).contains(&level))
}

pub(crate) fn has_left() -> Error {
    let why =
        "the player was not on the map any more, or came to it again, before the search was over";
    Error::Failed(why.into())
}

/// Where a run is, and what it has found out about the map.
pub(crate) struct Stage<'a> {
    pub session: &'a Session<'a>,
    pub districts: Districts,
    /// The last outpost the player was in: resigning leads there.
    pub outpost: MapId,
    pub places: Places,
    /// The action before this one. A map that does not come may need another talk.
    pub previous: Option<Action>,
    /// The time a run began and may take. `None`: only its actions have limits.
    pub limit: Option<(Duration, Duration)>,
    /// Pieces that the bot has bought. `None` if it did not try to.
    pub bought: Option<u32>,
    /// Set by leaving the outpost on foot: after resigning, the next run begins at the exit.
    pub resigns: bool,
    /// Skills of heroes for later.
    pub later: Vec<Later>,
    /// The bot plays a mission of the story. What leads to one, such as the way out of a town or the answer of an NPC, is played
    /// as in a campaign step.
    pub is_story: bool,
    /// `None` for a bot.
    pub step: Option<StepStage>,
    walker: Option<(MapState, Walker)>,
    /// Here while there is no walker, which has it otherwise.
    looter: Option<Looter>,
    pub consumables: Consumables,
    pub skill_rules: Option<Arc<RuleBook>>,
    pub known_foes: Arc<KnownFoes>,
}

/// What picks up and uses items in a run.
pub(crate) struct Supplies {
    pub looter: Looter,
    pub consumables: Consumables,
    pub skill_rules: Option<Arc<RuleBook>>,
    pub known_foes: Arc<KnownFoes>,
}

/// What is only there in a campaign step.
pub(crate) struct StepStage {
    /// Set up in every outpost.
    pub team: PartyPlan,
    /// Talks that have worked: a step that starts over finds them done.
    pub talked: HashSet<TalkKey>,
    /// Nothing came of a talk that the quest needs: no use in starting over.
    pub is_cancelled: bool,
    /// A quest does not go on here any more, for example because somebody has died for it: no use in going on in this area.
    pub is_stuck: bool,
}

/// A talk, wherever it is in a file.
// CampaignStory.au3: CampaignStoryTalkKey
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct TalkKey {
    pub map: MapId,
    pub model: Option<ModelId>,
    pub at: Option<(u32, u32)>,
    pub name: Option<String>,
    pub dialogs: Vec<Answer>,
}

impl<'a> Stage<'a> {
    pub fn new(
        session: &'a Session<'a>,
        districts: Districts,
        outpost: MapId,
        supplies: Supplies,
    ) -> Self {
        Self {
            session,
            districts,
            outpost,
            places: Places::default(),
            previous: None,
            limit: None,
            bought: None,
            resigns: false,
            later: Vec::new(),
            is_story: false,
            step: None,
            walker: None,
            looter: Some(supplies.looter),
            consumables: supplies.consumables,
            skill_rules: supplies.skill_rules,
            known_foes: supplies.known_foes,
        }
    }

    /// The walker of this map. Reads the ground when it is another map than before.
    // CampaignStory.au3: CampaignStoryEnterMap
    pub fn walker(&mut self) -> Result<&mut Walker> {
        let map = self.loaded_map()?;
        if !self.walker.as_ref().is_some_and(|(of, _)| *of == map) {
            self.forget_map();
            let mut walker = Walker::start(self.session)?;
            walker.set_rules(self.skill_rules.clone());
            if let Some(places) = self.known_foes.get(&map.id) {
                walker.set_known_foes(places.clone());
                // The story goes on without them
                if self.step.is_some() {
                    walker.go_around_known_foes();
                }
            }
            if (self.step.is_some() || self.is_story) && is_growing(self.session)? {
                walker.be_careful();
            }
            if let Some(looter) = self.looter.take() {
                walker.set_looter(looter);
            }
            self.walker = Some((map, walker));
            // Once on each map. A bot looks at its consumables before each action
            // CampaignStory.au3: CampaignStoryEnterMap
            if self.step.is_some() {
                self.keep_up()?;
            }
        }
        let walker = self.walker.as_mut().map(|(_, walker)| walker);
        walker.ok_or(Error::NotLoaded)
    }

    /// The same, with the fights of an action. Those of campaign steps are always the same.
    pub fn walker_for(&mut self, fight: &Fight) -> Result<&mut Walker> {
        let options = self.step.is_none().then(|| self.fight_options(fight));
        let walker = self.walker()?;
        if let Some(options) = options {
            walker.set_fight(options);
        }
        Ok(walker)
    }

    /// Searches the whole map, or until `until` says yes, and uses consumables on the way.
    pub fn sweep(
        &mut self,
        sweep: Sweep,
        fight: &Fight,
        until: Option<&dyn Fn() -> bool>,
    ) -> Result<Ended> {
        let session = self.session;
        let sweep = Sweep {
            timeout: self.at_most(sweep.timeout),
            ..sweep
        };
        self.walker_for(fight)?;
        let Some((_, walker)) = &mut self.walker else {
            return Err(Error::NotLoaded);
        };
        let consumables = &mut self.consumables;
        let between = &mut || keep_up(consumables, session);
        let ended = walker.sweep_until(session, &sweep, &[], between, until)?;
        // A step of the campaign can end the map itself
        if ended == Ended::MapChanged && self.step.is_none() {
            return Err(has_left());
        }
        Ok(ended)
    }

    /// Plays a mission until it leads to another map, or else until its last goal is reached, and uses consumables on the way.
    pub fn mission(
        &mut self,
        goals: &[MissionGoal],
        until_it_ends: bool,
        limit: Duration,
        fight: &Fight,
    ) -> Result<Ended> {
        let session = self.session;
        let limit = self.at_most(limit);
        self.walker_for(fight)?;
        let Some((_, walker)) = &mut self.walker else {
            return Err(Error::NotLoaded);
        };
        let consumables = &mut self.consumables;
        let between = &mut || keep_up(consumables, session);
        let ended = if until_it_ends {
            walker.mission(session, goals, limit, between)?
        } else {
            walker.reach_goals(session, goals, limit, between)?
        };
        if ended == Ended::MapChanged && walker.was_wiped() {
            return Err(Error::PartyWiped);
        }
        Ok(ended)
    }

    /// Walks to another map, and uses consumables on each one on the way.
    pub fn walk_to(&mut self, to: MapId, fight: &Fight) -> Result<Ended> {
        let session = self.session;
        let journey = Journey {
            to,
            limit: self.at_most(Journey::LIMIT),
        };
        self.walker_for(fight)?;
        let Some((of, walker)) = &mut self.walker else {
            return Err(Error::NotLoaded);
        };
        let (consumables, outpost) = (&mut self.consumables, &mut self.outpost);
        walker.walk_to(session, &journey, &mut |map| {
            *of = *map;
            if map.instance == Instance::Outpost {
                *outpost = map.id;
            }
            keep_up(consumables, session)
        })
    }

    /// The player has left the map. Exits and doors may be open when it comes back.
    pub fn forget_map(&mut self) {
        if let Some((_, mut walker)) = self.walker.take() {
            self.looter = walker.take_looter();
        }
    }

    /// Uses the consumables that are due.
    pub fn keep_up(&mut self) -> Result<()> {
        keep_up(&mut self.consumables, self.session)
    }

    /// The same, but only what the user wants in every bot. For places where the original walks on, and campaign steps, in
    /// which the others are used once on each map.
    pub fn keep_up_always(&mut self) -> Result<()> {
        keep_up_always(&mut self.consumables, self.session)
    }

    /// The one of the run, wherever it is.
    pub fn looter(&mut self) -> Option<&mut Looter> {
        match &mut self.walker {
            Some((_, walker)) => walker.looter(),
            None => self.looter.as_mut(),
        }
    }

    /// From now on, items and chests are treated as an action wants it.
    pub fn set_looting(&mut self, fight: &Fight) {
        // CampaignStory.au3: CampaignStoryGoTo picks up items, but leaves chests closed
        let has_chests = fight.chests && self.step.is_none();
        if let Some(looter) = self.looter() {
            looter.loot = fight.loot;
            looter.chests = has_chests;
        }
    }

    /// The party was wiped, and the player was not seen alive any more.
    pub fn was_wiped(&self) -> bool {
        self.walker
            .as_ref()
            .is_some_and(|(_, walker)| walker.was_wiped())
    }

    pub fn is_cancelled(&self) -> bool {
        self.step.as_ref().is_some_and(|step| step.is_cancelled)
    }

    /// No longer than the run may still take.
    pub fn at_most(&self, time: Duration) -> Duration {
        match self.limit {
            Some((began, limit)) => {
                let passed = self.session.now().saturating_sub(began);
                time.min(limit.saturating_sub(passed))
            }
            None => time,
        }
    }

    pub fn remember_outpost(&mut self) -> Result<()> {
        let map = self.loaded_map()?;
        if map.instance == Instance::Outpost {
            self.outpost = map.id;
        }
        Ok(())
    }

    /// False while a map loads.
    pub fn is_dead(&self) -> Result<bool> {
        match self.session.player() {
            Ok(me) => Ok(me.is_dead() || me.has_no_health()),
            Err(error) if error.is_passing() => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// The map, once it has loaded. Skips cinematics.
    pub fn loaded_map(&self) -> Result<MapState> {
        wait_loaded(self.session)
    }

    pub fn read<T>(&self, what: &str, look: impl Fn() -> Result<T>) -> Result<T> {
        read(self.session, what, READ_LIMIT, look)
    }
}
