//! Makes the steps of a bot out of what was played.

use std::time::Duration;

use gw_api::quests::{QuestStep, quest_of};
use gw_core::{Answer, MapId, ModelId, Position, QuestId, range};
use gw_data::{maps, quests};

use super::path::thinned;
use super::{Happening, Leaving, MISSING, Npc, Route};

/// Foes that die this shortly one after the other belong to one fight.
const ONE_FIGHT: Duration = Duration::from_secs(15);
/// What was walked this close to a fight belongs to it.
const FIGHT_RANGE: f32 = range::EARSHOT;
/// An answer this shortly before the map changed led there, if the player has not gone away since.
const LED_AWAY: Duration = Duration::from_secs(20);
const STAYED: f32 = 500.0;
/// The bot walks straight out through an exit, so the last point must not be right in front of it.
const EXIT_RUN_UP: f32 = 300.0;
/// The last place that was seen can be a little before the exit.
const BEHIND: f32 = 100.0;
/// Closer than this to the last point is no way worth a step.
const NO_WAY: f32 = 100.0;
/// Whoever is revived further away than this came back at a shrine.
const AT_SHRINE: f32 = 500.0;
/// The player is back where they were.
const BACK: f32 = 400.0;

/// One step of the bot.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub kind: StepKind,
    /// Begins with [`MISSING`] if a person has to do something about it.
    pub note: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StepKind {
    /// Fighting on the way.
    Route(Vec<Position>),
    /// Without fighting.
    Run(Vec<Position>),
    Clear(Position),
    Exit {
        at: Position,
        map: MapId,
        /// Into another part of the same map.
        is_part: bool,
    },
    WaitMap {
        map: MapId,
        is_mission: bool,
    },
    /// With the button of the outpost.
    EnterMission(MapId),
    Travel(MapId),
    Talk {
        at: Position,
        model: Option<ModelId>,
        /// Quests always by their number, others by their text if it was seen.
        dialogs: Vec<Answer>,
    },
    Use(Position),
    Abandon(QuestId),
    /// Stands where a person has to put something else.
    Gap,
    CheckVanquished,
    Resign,
}

impl Step {
    fn new(kind: StepKind) -> Self {
        Self { kind, note: None }
    }

    /// A person has to do something about it.
    pub fn is_incomplete(&self) -> bool {
        let note = self.note.as_deref();
        note.is_some_and(|note| note.starts_with(MISSING))
    }

    /// For the user.
    pub fn words(&self) -> String {
        let place = |at: &Position| format!("{:.0}, {:.0}", at.x, at.y);
        let way = |points: &[Position]| match points {
            [only] => place(only),
            [.., last] => format!("{} over {} points", place(last), points.len()),
            [] => String::new(),
        };
        let text = match &self.kind {
            StepKind::Route(points) => format!("Go to {}, fighting", way(points)),
            StepKind::Run(points) => format!("Go to {}", way(points)),
            StepKind::Clear(at) => format!("Fight at {}", place(at)),
            StepKind::Exit { map, is_part, .. } if *is_part => {
                format!("Go through to another part of {}", name(*map))
            }
            StepKind::Exit { map, .. } => format!("Go through the exit to {}", name(*map)),
            StepKind::WaitMap { map, .. } => format!("Wait for {}", name(*map)),
            StepKind::EnterMission(map) => format!("Enter the mission {}", name(*map)),
            StepKind::Travel(map) => format!("Travel to {}", name(*map)),
            StepKind::Talk { at, dialogs, .. } => {
                let answers: Vec<_> = dialogs.iter().map(answer).collect();
                format!("Talk at {}: {}", place(at), answers.join(", "))
            }
            StepKind::Use(at) => format!("Use what stands at {}", place(at)),
            StepKind::Abandon(quest) => format!("Abandon the quest {}", quest_name(*quest)),
            StepKind::Gap => "Something is left out".into(),
            StepKind::CheckVanquished => "Check that the area is vanquished".into(),
            StepKind::Resign => "Resign and return to the outpost".into(),
        };
        match &self.note {
            Some(note) if self.is_incomplete() => format!("{text}. {note}"),
            _ => text,
        }
    }
}

fn name(map: MapId) -> String {
    maps::display_name(map).map_or_else(|| format!("map {map}"), str::to_owned)
}

fn quest_name(quest: QuestId) -> String {
    let known = quests::display_name(gw_data::QuestId(quest.0));
    known.map_or_else(|| quest.0.to_string(), str::to_owned)
}

fn answer(answer: &Answer) -> String {
    let dialog = match answer {
        Answer::Text(text) => return format!("answer {text:?}"),
        Answer::Id(dialog) => *dialog,
    };
    match quest_of(dialog) {
        Some((quest, QuestStep::Take)) => format!("take the quest {}", quest_name(quest)),
        Some((quest, QuestStep::TakeReward)) => {
            format!("take the reward of {}", quest_name(quest))
        }
        _ => format!("answer 0x{:X}", dialog.0),
    }
}

/// Whether it takes a quest or its reward.
pub(super) fn changes_log(answer: &Answer) -> bool {
    let Answer::Id(dialog) = answer else {
        return false;
    };
    matches!(
        quest_of(*dialog),
        Some((_, QuestStep::Take | QuestStep::TakeReward))
    )
}

/// A map, from coming there to leaving.
struct Visit<'a> {
    map: MapId,
    is_explorable: bool,
    happened: Vec<&'a (Duration, Happening)>,
    left: Option<(Duration, Leaving)>,
}

impl Route {
    /// The map where it begins, and whether that is an explorable area.
    pub(super) fn start(&self) -> Option<(MapId, bool)> {
        let visits = self.visits();
        visits.first().map(|visit| (visit.map, visit.is_explorable))
    }

    pub(super) fn is_vanquish(&self) -> bool {
        let mut moments = self.moments.iter();
        moments.any(|(_, what)| *what == Happening::Vanquished)
    }

    /// What a bot has to do to play it again. Can be called at any time, also in the middle.
    pub fn steps(&self) -> Vec<Step> {
        let visits = self.visits();
        let begins_outside = visits.first().is_some_and(|visit| visit.is_explorable);
        let mut steps = Vec::new();
        for (index, visit) in visits.iter().enumerate() {
            let next = visits.get(index + 1);
            let before = index.checked_sub(1).and_then(|index| visits.get(index));
            Steps::on(visit, before, begins_outside, &mut steps).all(next);
        }
        steps
    }

    fn visits(&self) -> Vec<Visit<'_>> {
        let mut visits: Vec<Visit> = Vec::new();
        for moment in &self.moments {
            match (&moment.1, visits.last_mut()) {
                (Happening::Came { map, is_explorable }, _) => visits.push(Visit {
                    map: *map,
                    is_explorable: *is_explorable,
                    happened: Vec::new(),
                    left: None,
                }),
                (Happening::Left(how), Some(visit)) => visit.left = Some((moment.0, *how)),
                (_, Some(visit)) => visit.happened.push(moment),
                (_, None) => {}
            }
        }
        visits
    }
}

/// A fight that may still go on.
struct Fight {
    step: usize,
    at: Position,
    last: Duration,
    foes: usize,
}

/// The way back from a shrine, as long as nobody knows whether it leads back.
struct Return {
    died: Position,
    way: Vec<Position>,
    /// The player is where they died. The route goes on once they leave it.
    is_back: bool,
}

/// Makes the steps of one map.
struct Steps<'a> {
    visit: &'a Visit<'a>,
    /// The outpost of the mission that this is.
    mission_of: Option<MapId>,
    steps: &'a mut Vec<Step>,
    begins_outside: bool,
    fights: bool,
    /// Walked since the last step.
    way: Vec<Position>,
    /// Where the last step ends.
    last: Option<Position>,
    fight: Option<Fight>,
    died: Option<Position>,
    returns: Option<Return>,
    answered: Option<Duration>,
    /// Said with the next way.
    note: Option<String>,
}

impl<'a> Steps<'a> {
    fn on(
        visit: &'a Visit<'a>,
        before: Option<&Visit>,
        begins_outside: bool,
        steps: &'a mut Vec<Step>,
    ) -> Self {
        let has = |wanted: fn(&Happening) -> bool| {
            let mut happened = visit.happened.iter();
            happened.any(|(_, what)| wanted(what))
        };
        let has_killed = has(|what| matches!(what, Happening::Killed(_)));
        let has_met_foes = has(|what| *what == Happening::MetFoes);
        let begins = visit.happened.iter().find_map(|(_, what)| match what {
            Happening::Went(at) => Some(*at),
            _ => None,
        });
        // A bot comes to the same place, except in the outpost where it begins
        let comes_here = before.is_some() || visit.is_explorable;
        let is_mission = matches!(
            steps.last().map(|step| &step.kind),
            Some(
                StepKind::EnterMission(_)
                    | StepKind::WaitMap {
                        is_mission: true,
                        ..
                    }
            )
        );
        Self {
            visit,
            mission_of: before.filter(|_| is_mission).map(|before| before.map),
            steps,
            begins_outside,
            // Whoever has passed foes and killed none was running
            fights: visit.is_explorable && (has_killed || !has_met_foes),
            way: Vec::new(),
            last: begins.filter(|_| comes_here),
            fight: None,
            died: None,
            returns: None,
            answered: None,
            note: None,
        }
    }

    fn all(mut self, next: Option<&Visit>) {
        for (time, what) in &self.visit.happened {
            self.one(*time, what);
        }
        self.give_up_return();
        let mut happened = self.visit.happened.iter();
        let is_vanquished = happened.any(|(_, what)| *what == Happening::Vanquished);
        let Some(((time, how), next)) = self.visit.left.zip(next) else {
            self.go();
            if is_vanquished {
                self.add(StepKind::CheckVanquished);
            }
            return;
        };
        self.leave(time, how, next);
        if is_vanquished {
            // Before the step that leads away: the exit, or a talk and the wait after it
            let is_wait = |step: &Step| matches!(step.kind, StepKind::WaitMap { .. });
            let is_talk = |step: &Step| matches!(step.kind, StepKind::Talk { .. });
            let leads_away = match self.steps.as_slice() {
                [.., talk, wait] if is_talk(talk) && is_wait(wait) => 2,
                _ => 1,
            };
            let place = self.steps.len().saturating_sub(leads_away);
            self.steps
                .insert(place, Step::new(StepKind::CheckVanquished));
        }
    }

    fn one(&mut self, time: Duration, what: &Happening) {
        match what {
            Happening::Went(at) => self.went(*at),
            Happening::Killed(at) => self.killed(time, *at),
            Happening::Answered {
                npc,
                at,
                dialog,
                text,
                was_seen,
            } => {
                self.give_up_return();
                self.answered = Some(time);
                // The number of a quest says more than its text
                let text = text.clone().filter(|_| quest_of(*dialog).is_none());
                let answer = text.map_or(Answer::Id(*dialog), Answer::Text);
                self.talk(*npc, *at, answer, *was_seen);
            }
            Happening::Used(at) => {
                self.give_up_return();
                self.go();
                self.add(StepKind::Use(*at));
            }
            Happening::Abandoned(quest) => {
                self.go();
                self.add(StepKind::Abandon(*quest));
            }
            Happening::Carries => {
                self.give_up_return();
                self.go();
                self.gap("you took something in your hands here. A \"loot\" or a \"talk\" with \"expect\" does that");
            }
            Happening::Died(at) => {
                self.give_up_return();
                self.died = Some(*at);
            }
            Happening::Revived(at) => {
                if let Some(died) = self.died.take()
                    && died.distance_to(*at) > AT_SHRINE
                {
                    let way = vec![*at];
                    self.returns = Some(Return {
                        died,
                        way,
                        is_back: false,
                    });
                }
            }
            Happening::MetFoes | Happening::Vanquished => {}
            // These divide the visits
            Happening::Came { .. } | Happening::Left(_) => {}
        }
    }

    fn went(&mut self, at: Position) {
        if let Some(back) = &mut self.returns {
            back.way.push(at);
            let is_there = at.distance_to(back.died) <= BACK;
            // The bot is revived too if it dies, so the way back is no part of the route
            back.is_back |= is_there;
            if is_there || !back.is_back {
                return;
            }
            self.returns = None;
        }
        self.way.push(at);
    }

    /// The player did not go back to where they died. That way has to be in the bot.
    fn give_up_return(&mut self) {
        let Some(back) = self.returns.take() else {
            return;
        };
        if back.is_back || back.way.len() < 2 {
            return;
        }
        self.go();
        self.way = back.way;
        self.last = None;
        self.note = Some(format!(
            "{MISSING}: you died before this and went on from the shrine. The bot comes from where you died, so check the way"
        ));
    }

    fn killed(&mut self, time: Duration, at: Position) {
        if let Some(back) = &self.returns {
            if at.distance_to(back.died) > range::WIDE_PLAYER_AGGRO {
                // The way is known already, and the bot fights on it
                return;
            }
            // Close to where the player died, so this is what is left of that fight
            self.returns = None;
        }
        let goes_on = self.fight.as_ref().is_some_and(|fight| {
            time.saturating_sub(fight.last) <= ONE_FIGHT
                && at.distance_to(fight.at) <= range::WIDE_PLAYER_AGGRO
                && fight.step + 1 == self.steps.len()
        });
        if !goes_on {
            self.cut(at, NO_WAY);
            self.go();
            self.add(StepKind::Clear(at));
            self.fight = Some(Fight {
                step: self.steps.len() - 1,
                at,
                last: time,
                foes: 0,
            });
            self.last = Some(at);
        }
        if let Some(fight) = &mut self.fight {
            fight.last = time;
            fight.foes += 1;
            let center = fight.at;
            // Steps to the side while fighting. The bot fights in its own way
            if self
                .way
                .iter()
                .all(|at| at.distance_to(center) <= FIGHT_RANGE)
            {
                self.way.clear();
            }
            let foes = match fight.foes {
                1 => "1 foe".into(),
                foes => format!("{foes} foes"),
            };
            if let Some(step) = self.steps.get_mut(fight.step) {
                step.note = Some(foes);
            }
        }
    }

    fn talk(&mut self, npc: Option<Npc>, me: Position, answer: Answer, was_seen: bool) {
        let at = npc.map_or(me, |npc| npc.at);
        let model = npc.map(|npc| npc.model).filter(|model| model.0 > 0);
        let is_near = self.way.iter().all(|way| way.distance_to(at) <= STAYED);
        if is_near
            && was_seen
            && let Some(Step {
                kind:
                    StepKind::Talk {
                        at: last_at,
                        model: last_model,
                        dialogs,
                    },
                ..
            }) = self.steps.last_mut()
            && *last_model == model
            && last_at.distance_to(at) <= STAYED
            // Then the bot can leave out each quest by itself
            && !dialogs.iter().any(changes_log)
        {
            dialogs.push(answer);
            self.way.clear();
            return;
        }
        self.go();
        self.add(StepKind::Talk {
            at,
            model,
            dialogs: vec![answer],
        });
        self.last = Some(me);
        let note = match (npc, was_seen) {
            (None, _) => Some("nobody was seen here to talk to. Check \"at\""),
            (_, false) => {
                Some("only the quest log told of this talk. Check \"dialogs\" for other answers")
            }
            _ => None,
        };
        if let (Some(note), Some(step)) = (note, self.steps.last_mut()) {
            step.note = Some(format!("{MISSING}: {note}"));
        }
    }

    fn leave(&mut self, time: Duration, how: Leaving, next: &Visit) {
        let is_same = next.map == self.visit.map;
        let to_outpost = !next.is_explorable;
        let was_answered = self
            .answered
            .is_some_and(|answered| time.saturating_sub(answered) <= LED_AWAY)
            && matches!(
                self.steps.last(),
                Some(Step {
                    kind: StepKind::Talk { .. },
                    ..
                })
            )
            && self.last.is_some_and(|last| {
                let mut way = self.way.iter();
                way.all(|at| at.distance_to(last) <= STAYED)
            });
        let wait = StepKind::WaitMap {
            map: next.map,
            is_mission: is_same && next.is_explorable,
        };
        match how {
            Leaving::Defeated if to_outpost => {
                self.go();
                // Nobody can resign in a bot that begins outside: it has no outpost
                self.add(match self.begins_outside {
                    true => StepKind::Travel(next.map),
                    false => StepKind::Resign,
                });
            }
            _ if was_answered => {
                self.way.clear();
                self.add(wait);
            }
            // Won, wherever the player was going then
            _ if self.mission_of.is_some_and(|from| from != next.map) && !is_same => {
                self.go();
                self.add(wait);
            }
            // The game counts down to it, and the player can walk around meanwhile: the button works everywhere in the outpost.
            // No exit leads to a map with the ID of the outpost
            _ if is_same && next.is_explorable && !self.visit.is_explorable => {
                self.way.clear();
                self.add(StepKind::EnterMission(next.map));
            }
            // The character has been there, so there is no need to walk
            _ if to_outpost && !self.visit.is_explorable => {
                self.way.clear();
                self.add(StepKind::Travel(next.map));
            }
            Leaving::Walking => self.walk_out(next.map, is_same),
            _ if to_outpost => {
                self.go();
                self.add(StepKind::Travel(next.map));
            }
            _ if !self.visit.is_explorable => {
                self.way.clear();
                self.add(StepKind::EnterMission(next.map));
            }
            _ => {
                self.go();
                self.add(wait);
                if let Some(step) = self.steps.last_mut() {
                    step.note = Some(format!("{MISSING}: what led to this map was not seen"));
                }
            }
        }
    }

    fn walk_out(&mut self, map: MapId, is_part: bool) {
        let Some(end) = self.way.last().copied().or(self.last) else {
            self.gap("the way out was not seen");
            return;
        };
        let before = self.way.iter().rev().chain(&self.last);
        let before = before.copied().find(|at| at.distance_to(end) >= NO_WAY);
        let at = before.map_or(end, |before| {
            let part = BEHIND / before.distance_to(end);
            let (x, y) = (end.x - before.x, end.y - before.y);
            Position::new(end.x + part * x, end.y + part * y)
        });
        self.cut(at, EXIT_RUN_UP);
        self.go();
        self.add(StepKind::Exit { at, map, is_part });
    }

    /// Leaves out the end of the way that is this close to the next step.
    fn cut(&mut self, to: Position, range: f32) {
        let is_close = |last: &Position| last.distance_to(to) <= range;
        while self.way.last().is_some_and(is_close) {
            self.way.pop();
        }
    }

    /// Goes where the player went since the last step.
    fn go(&mut self) {
        let mut way = std::mem::take(&mut self.way);
        if let Some(last) = self.last {
            if way.iter().all(|at| at.distance_to(last) <= NO_WAY) {
                return;
            }
            way.insert(0, last);
        }
        let mut points = thinned(&way);
        if self.last.is_some() {
            points.remove(0);
        }
        let Some(end) = points.last() else {
            return;
        };
        self.last = Some(*end);
        self.add(match self.fights {
            true => StepKind::Route(points),
            false => StepKind::Run(points),
        });
        if let Some(step) = self.steps.last_mut() {
            step.note = self.note.take();
        }
    }

    fn add(&mut self, kind: StepKind) {
        self.steps.push(Step::new(kind));
    }

    fn gap(&mut self, what: &str) {
        self.steps.push(Step {
            kind: StepKind::Gap,
            note: Some(format!("{MISSING}: {what}")),
        });
    }
}
