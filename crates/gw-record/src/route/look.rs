//! Notes what the player does, by reading alone.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use gw_api::quests::{QuestStep, quest_of};
use gw_core::{
    Agent, AgentId, AgentKind, Answer, DialogId, DialogWindow, Game, Instance, MapState, Position,
    QuestId, Result, range,
};
use gw_data::{CHESTS, GadgetId};

use super::{Happening, Leaving, Npc, Route};
use crate::recorder::read;

/// The path has a point after this distance, and where the player stops.
// ActionRecorder.au3: ACTION_RECORDER_PATH_STEP, ACTION_RECORDER_PATH_STOP_STEP
const PATH_STEP: f32 = 150.0;
const STOP_STEP: f32 = 25.0;
/// Close enough to have a dialog or to use something. Some are large.
const NEXT_TO: f32 = 400.0;
/// An answer belongs to the NPC that was seen last, if that is not longer ago.
const NPC_KEPT: Duration = Duration::from_secs(5);
/// Whoever has moved this shortly before the map changed went through an exit.
const JUST_WALKED: Duration = Duration::from_secs(1);
/// The quest log can be empty for some moments after a map has loaded.
const LOG_SETTLES: Duration = Duration::from_secs(5);
const LOOK_AT_LOG: Duration = Duration::from_secs(1);
/// Standing around longer than this is a pause.
const PAUSE: Duration = Duration::from_secs(30);

/// Somebody who plays by hand. Whoever owns it calls [`RouteRecorder::look`] every [`EVERY`](crate::EVERY).
///
/// The choices in dialogs are only seen after somebody has sent [`gw_core::Command::WatchDialogs`]. Without that, those that take
/// a quest or its reward are worked out from the quest log.
#[derive(Default)]
pub struct RouteRecorder {
    route: Route,
    map: Option<MapState>,
    /// On the clock of the game.
    arrived: Duration,
    /// How long the player has been on the map, as the game says.
    stayed: Duration,
    looked: Option<Duration>,
    active: Duration,
    me: Option<Agent>,
    moved: Duration,
    /// The last point of the path.
    noted: Option<Position>,
    is_defeated: bool,
    foes: BTreeSet<AgentId>,
    has_met_foes: bool,
    is_vanquished: bool,
    /// The mode of the first area counts, and it is over.
    is_mode_known: bool,
    /// Things and chests that were used on this map.
    used: BTreeSet<AgentId>,
    npc: Option<(Duration, Npc)>,
    /// Answers so far. `None` before the first look.
    answers: Option<u32>,
    /// What the dialog window offered at the last look.
    offered: DialogWindow,
    log: Option<BTreeMap<QuestId, bool>>,
    looked_at_log: Duration,
    /// Quests that were handed in with an answer that was seen.
    handed_in: BTreeSet<QuestId>,
}

impl RouteRecorder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn route(&self) -> &Route {
        &self.route
    }

    /// What was played, up to where the player is now.
    pub fn end(mut self) -> Route {
        if let (Some(now), Some(me)) = (self.looked, self.me.take())
            && Some(me.position) != self.noted
            && !me.is_dead()
        {
            self.note(now, Happening::Went(me.position));
        }
        self.route
    }

    /// Notes what is new. What cannot be read just now is left out until the next look. Fails only if the game was closed.
    pub fn look(&mut self, game: &dyn Game) -> Result<()> {
        let now = game.now();
        // Also while a map loads, as the last answer can be what led there
        self.look_at_answers(game, now)?;
        let Some(map) = read(game.map())? else {
            return Ok(());
        };
        if !map.loaded || map.instance == Instance::Loading {
            return Ok(());
        }
        let stayed = read(game.instance_time())?;
        self.look_at_map(map, stayed, now);
        let party = read(game.party())?;
        if let Some(party) = &party {
            self.is_defeated = party.defeated;
            if !self.is_mode_known {
                self.route.is_hard = party.hard_mode;
            }
        }
        let player = read(game.player_id())?;
        let agents = read(game.agents())?.unwrap_or_default();
        let target = read(game.target())?.flatten();
        let me = agents.iter().find(|agent| Some(agent.id) == player);
        if let Some(me) = me.cloned() {
            self.look_at_me(&me, now);
            self.look_at_foes(&me, &agents, now);
            self.look_at_things(&me, &agents, target, now);
            self.me = Some(me);
        }
        if map.instance == Instance::Explorable
            && !self.is_vanquished
            && party.is_some_and(|party| party.hard_mode)
            && let Some(foes) = read(game.vanquish())?
            && foes.left == 0
            && foes.killed > 0
        {
            // ActionRecorder.au3: ActionRecorderStop
            self.is_vanquished = true;
            self.note(now, Happening::Vanquished);
        }
        if now >= self.looked_at_log + LOOK_AT_LOG && now >= self.arrived + LOG_SETTLES {
            self.looked_at_log = now;
            self.look_at_log(game, now)?;
        }
        self.count_time(now);
        Ok(())
    }

    fn note(&mut self, now: Duration, what: Happening) {
        self.route.moments.push((now, what));
    }

    fn count_time(&mut self, now: Duration) {
        let last = self.looked.replace(now).unwrap_or(now);
        if now.saturating_sub(self.active) <= PAUSE {
            self.route.played += now.saturating_sub(last);
        }
    }

    // ActionRecorder.au3: ActionRecorderTick, which only compares the ID
    fn look_at_map(&mut self, map: MapState, stayed: Option<Duration>, now: Duration) {
        let is_same = self.map.is_some_and(|last| {
            (last.id, last.instance) == (map.id, map.instance)
                // The same map can come again, as in a dungeon
                && stayed.is_none_or(|stayed| stayed >= self.stayed)
        });
        self.stayed = stayed.unwrap_or(self.stayed);
        if is_same {
            return;
        }
        if let Some(last) = self.map {
            self.is_mode_known |= last.instance == Instance::Explorable;
            let me = self.me.take();
            let is_dead = me.as_ref().is_some_and(Agent::is_dead);
            // The clock stands still for the recorder while the map loads
            let last_look = self.looked.unwrap_or(now);
            let leaving = if self.is_defeated || (is_dead && map.instance == Instance::Outpost) {
                Leaving::Defeated
            } else if last_look.saturating_sub(self.moved) <= JUST_WALKED {
                Leaving::Walking
            } else {
                Leaving::Standing
            };
            if let Some(me) = me.filter(|me| Some(me.position) != self.noted) {
                self.note(last_look, Happening::Went(me.position));
            }
            self.note(last_look, Happening::Left(leaving));
        }
        self.note(
            now,
            Happening::Came {
                map: map.id,
                is_explorable: map.instance == Instance::Explorable,
            },
        );
        self.map = Some(map);
        self.stayed = stayed.unwrap_or_default();
        self.arrived = now;
        self.active = now;
        self.me = None;
        self.noted = None;
        // Nobody has walked here yet
        self.moved = now.saturating_sub(2 * JUST_WALKED);
        self.is_defeated = false;
        self.foes.clear();
        self.has_met_foes = false;
        self.is_vanquished = false;
        self.used.clear();
        self.npc = None;
    }

    fn look_at_me(&mut self, me: &Agent, now: Duration) {
        let at = me.position;
        if let Some(last) = &self.me {
            if last.position != at {
                self.moved = now;
                self.active = now;
            }
            // CampaignStory.au3: CampaignStoryHasBundle
            let has_taken = last.weapon_type != 0 && me.weapon_type == 0;
            match (last.is_dead(), me.is_dead()) {
                (false, true) => self.note(now, Happening::Died(at)),
                (true, false) => {
                    self.note(now, Happening::Revived(at));
                    self.noted = Some(at);
                }
                (false, false) if has_taken => self.note(now, Happening::Carries),
                _ => {}
            }
        }
        if me.is_dead() {
            return;
        }
        // ActionRecorder.au3: ActionRecorderPath
        let far = self
            .noted
            .map_or(f32::INFINITY, |last| last.distance_to(at));
        if far >= PATH_STEP || (far >= STOP_STEP && !me.is_moving()) {
            self.noted = Some(at);
            self.note(now, Happening::Went(at));
        }
    }

    fn look_at_foes(&mut self, me: &Agent, agents: &[Agent], now: Duration) {
        for agent in agents {
            if agent.is_enemy() {
                self.foes.insert(agent.id);
                let distance = agent.distance_to(me);
                if distance <= range::MOB_AGGRO && !self.has_met_foes {
                    self.has_met_foes = true;
                    self.note(now, Happening::MetFoes);
                }
                if distance <= range::WIDE_PLAYER_AGGRO && agent.is_fighting() {
                    self.active = now;
                }
            } else if self.foes.remove(&agent.id)
                && (agent.is_dead() || agent.has_no_health())
                // The bot fights foes this close too
                && agent.distance_to(me) <= range::WIDE_PLAYER_AGGRO
            {
                self.active = now;
                self.note(now, Happening::Killed(me.position));
            }
        }
    }

    /// Whom the player stands in front of, and what they use.
    fn look_at_things(
        &mut self,
        me: &Agent,
        agents: &[Agent],
        target: Option<AgentId>,
        now: Duration,
    ) {
        let is_near = |agent: &&Agent| agent.distance_to(me) <= NEXT_TO;
        let target = agents
            .iter()
            .find(|agent| Some(agent.id) == target)
            .filter(is_near);
        let nearest = || {
            let npcs = agents.iter().filter(|agent| agent.is_npc());
            let distance = |agent: &Agent| agent.distance_to(me);
            npcs.filter(is_near)
                .min_by(|a, b| distance(a).total_cmp(&distance(b)))
        };
        let npc = target.filter(|agent| agent.is_npc()).or_else(nearest);
        if let Some(npc) = npc {
            let npc = Npc {
                at: npc.position,
                model: npc.model,
            };
            self.npc = Some((now, npc));
        }
        let object = target.filter(|agent| agent.kind == AgentKind::Static);
        if let Some(object) = object
            && !me.is_moving()
            && !me.is_dead()
            && self.used.insert(object.id)
        {
            self.active = now;
            match CHESTS.names(GadgetId(object.gadget)).next() {
                Some(_) => self.route.chests += 1,
                None => self.note(now, Happening::Used(object.position)),
            }
        }
    }

    // ActionRecorder.au3: ActionRecorderPacket, `dialog`
    fn look_at_answers(&mut self, game: &dyn Game, now: Duration) -> Result<()> {
        // Before the answers, so that one given in between is not looked for in the page after it
        let window = read(game.dialog())?.flatten().unwrap_or_default();
        let Some(answers) = read(game.answers())?.flatten() else {
            return Ok(());
        };
        self.route.sees_answers = true;
        // Those from before the recording do not count
        let known = self.answers.replace(answers.count).unwrap_or(answers.count);
        let new = answers.count.saturating_sub(known) as usize;
        let first = answers.last.len().saturating_sub(new);
        // The next window is there already. Of several answers since the last look, only the first one is for the old one
        let mut offered = std::mem::replace(&mut self.offered, window);
        for dialog in &answers.last[first..] {
            let text = text_of(&offered, *dialog);
            offered.offers.clear();
            if let Some((quest, QuestStep::TakeReward)) = quest_of(*dialog) {
                self.handed_in.insert(quest);
            }
            self.answered(now, *dialog, text, true);
        }
        Ok(())
    }

    fn answered(&mut self, now: Duration, dialog: DialogId, text: Option<String>, was_seen: bool) {
        // Nobody has come to a map yet, or the player cannot be read
        let Some(at) = self.me.as_ref().map(|me| me.position) else {
            return;
        };
        let is_fresh = |(seen, _): &(Duration, Npc)| now.saturating_sub(*seen) <= NPC_KEPT;
        self.active = now;
        let npc = self.npc.filter(is_fresh).map(|(_, npc)| npc);
        self.note(
            now,
            Happening::Answered {
                npc,
                at,
                dialog,
                text,
                was_seen,
            },
        );
    }

    fn look_at_log(&mut self, game: &dyn Game, now: Duration) -> Result<()> {
        let Some(quests) = read(game.quest_log())? else {
            return Ok(());
        };
        let new: BTreeMap<_, _> = quests
            .iter()
            .map(|quest| (quest.id, quest.has_reward()))
            .collect();
        let Some(old) = self.log.replace(new.clone()) else {
            return Ok(());
        };
        let sees_answers = self.route.sees_answers;
        for quest in new.keys().filter(|quest| !old.contains_key(quest)) {
            self.handed_in.remove(quest);
            // With all answers known, it came by itself
            if !sees_answers {
                self.answered(now, about(*quest, 0x01), None, false);
            }
        }
        for (quest, had_reward) in old.iter().filter(|(quest, _)| !new.contains_key(quest)) {
            if *had_reward && !sees_answers {
                self.answered(now, about(*quest, 0x07), None, false);
            } else if !had_reward && !self.handed_in.contains(quest) {
                self.note(now, Happening::Abandoned(*quest));
            }
        }
        Ok(())
    }
}

/// The answer that takes a quest, or its reward.
// GWA2.au3: AcceptQuest, QuestReward
fn about(quest: QuestId, what: u32) -> DialogId {
    DialogId(0x80_0000 | quest.0 << 8 | what)
}

/// The text of an answer, if a bot can find the answer by it.
fn text_of(window: &DialogWindow, dialog: DialogId) -> Option<String> {
    let offer = window.offers.iter().find(|offer| offer.id == dialog)?;
    let text = offer.text.clone()?;
    let is_only = window.offers_with(&text).len() == 1;
    let is_text = matches!(Answer::read(&text), Some(Answer::Text(_)));
    (is_only && is_text).then_some(text)
}
