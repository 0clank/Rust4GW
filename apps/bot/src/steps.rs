//! The steps of a bot: which ones it has, and how far a run is.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use gw_core::{MapId, Position};
use gw_json::format::{ActionKind, Bot, Play};

/// What is known about the steps before a bot plays.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// By number, counted from 1. Some can be missing.
    names: BTreeMap<usize, String>,
    /// `None` if only the running bot can say it.
    total: Option<usize>,
}

/// The way of a bot on the map where it does the most, as far as its file says it.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub map: MapId,
    pub points: Vec<Position>,
}

impl Route {
    /// `None` for a script, which only knows it while it runs, and for a bot that looks for its way itself.
    pub fn of(bot: &Bot) -> Option<Self> {
        let Play::Actions(actions) = &bot.play else {
            return None;
        };
        let mut routes = Vec::new();
        let mut here = Self {
            map: bot.start?,
            points: Vec::new(),
        };
        for action in actions {
            let next = match &action.kind {
                ActionKind::Route { points, .. } | ActionKind::Run { points, .. } => {
                    here.points.extend(points);
                    None
                }
                ActionKind::Clear { at }
                | ActionKind::Blessing { at, .. }
                | ActionKind::Hold { at, .. }
                | ActionKind::Talk { at: Some(at), .. } => {
                    here.points.push(*at);
                    None
                }
                ActionKind::Exit { at, map, .. } => {
                    here.points.push(*at);
                    Some(*map)
                }
                ActionKind::WaitMap { map, .. }
                | ActionKind::Travel { map }
                | ActionKind::WalkTo { map }
                | ActionKind::EnterMission { map, .. } => Some(*map),
                _ => None,
            };
            if let Some(map) = next {
                let points = Vec::new();
                routes.push(std::mem::replace(&mut here, Self { map, points }));
            }
        }
        routes.push(here);
        let longest = routes.into_iter().max_by_key(|route| route.points.len());
        longest.filter(|route| route.points.len() > 1)
    }
}

/// The steps of one run, filled while the bot reports them.
#[derive(Clone, Debug, Default)]
pub struct Walk {
    plan: Plan,
    /// When each step began, and when the next one did.
    times: BTreeMap<usize, (Duration, Option<Duration>)>,
    now: Option<usize>,
}

/// A step as shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub number: usize,
    pub name: String,
    pub state: State,
    /// How long it took, if it is over.
    pub took: Option<Duration>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Open,
    /// The bot is here, or the run ended here.
    Now,
    Done,
    /// The bot began behind it or went past it.
    LeftOut,
}

impl Plan {
    /// `folder` has the script of the bot in it.
    pub fn of(bot: &Bot, folder: &Path) -> Self {
        match &bot.play {
            Play::Actions(actions) => {
                let names = actions.iter().map(gw_json::step_name);
                Self {
                    names: (1..).zip(names).collect(),
                    total: Some(actions.len()),
                }
            }
            Play::Script(script) => {
                let text = std::fs::read_to_string(folder.join(script));
                Self::in_script(&text.unwrap_or_default())
            }
            Play::Planned | Play::CampaignStep { .. } => Self::default(),
        }
    }

    /// Finds `gw.step(2, 4, "Killing them")`. What a script works out while it runs is not known here.
    fn in_script(text: &str) -> Self {
        let mut plan = Self::default();
        let mut totals = Vec::new();
        let lines = text.lines().map(str::trim_start);
        for line in lines.filter(|line| !line.starts_with('#')) {
            let Some((_, call)) = line.split_once("gw.step(") else {
                continue;
            };
            let mut parts = call.splitn(3, ',').map(str::trim);
            let (number, total) = (parts.next(), parts.next());
            let number = number.and_then(|number| number.parse().ok());
            totals.push(total.and_then(|total| total.parse().ok()));
            if let (Some(number), Some(name)) = (number, parts.next().and_then(quoted)) {
                plan.names.entry(number).or_insert_with(|| name.to_owned());
            }
        }
        let first = totals.first().copied().flatten();
        plan.total = first.filter(|_| totals.iter().all(|total| *total == first));
        plan
    }

    fn rows(&self, state: impl Fn(usize) -> (State, Option<Duration>)) -> Vec<Row> {
        let last = self.names.keys().next_back().copied();
        let row = |number| {
            let (state, took) = state(number);
            Row {
                number,
                name: match self.names.get(&number) {
                    Some(name) => readable(name),
                    None => format!("Step {number}"),
                },
                state,
                took,
            }
        };
        (1..=self.total.or(last).unwrap_or(0)).map(row).collect()
    }
}

impl Walk {
    pub fn new(plan: Plan) -> Self {
        Self {
            plan,
            ..Self::default()
        }
    }

    /// For the next run of the same bot, which knows the names from this one.
    pub fn again(self) -> Self {
        Self::new(self.plan)
    }

    pub fn begin(&mut self, number: usize, total: usize, name: &str, at: Duration) {
        self.end(at);
        // A bot can go back, and then does the later ones again
        self.times.retain(|step, _| *step < number);
        self.times.insert(number, (at, None));
        self.plan.names.insert(number, name.to_owned());
        self.plan.total = Some(total);
        self.now = Some(number);
    }

    fn end(&mut self, at: Duration) {
        if let Some((_, end)) = self.now.and_then(|now| self.times.get_mut(&now)) {
            *end = Some(at);
        }
    }

    /// The run went well.
    pub fn finish(&mut self, at: Duration) {
        self.end(at);
        self.now = None;
    }

    /// Number, how many there are, and the name of the step the bot is at.
    pub fn now(&self) -> Option<(usize, usize, String)> {
        let now = self.now?;
        let name = self.plan.names.get(&now)?;
        Some((now, self.plan.total?, readable(name)))
    }

    pub fn is_complete(&self) -> bool {
        self.plan.total.is_some()
    }

    pub fn rows(&self) -> Vec<Row> {
        let furthest = self.times.keys().next_back().copied().unwrap_or(0);
        self.plan.rows(|number| match self.times.get(&number) {
            _ if self.now == Some(number) => (State::Now, None),
            Some((from, to)) => (State::Done, to.map(|to| to.saturating_sub(*from))),
            None if number < furthest => (State::LeftOut, None),
            None => (State::Open, None),
        })
    }
}

/// The text in quotes at the beginning. `None` for one that is put together while the script runs.
fn quoted(text: &str) -> Option<&str> {
    let quote = text.chars().next().filter(|first| "\"'".contains(*first))?;
    text[1..].split_once(quote).map(|(name, _)| name)
}

/// Actions without a note have their name from the file, such as `leave_outpost`.
fn readable(name: &str) -> String {
    let name = name.replace('_', " ");
    let mut letters = name.chars();
    let first = letters.next().map(|first| first.to_uppercase());
    first
        .into_iter()
        .flatten()
        .chain(letters)
        .collect::<String>()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    fn names(plan: &Plan) -> Vec<String> {
        let rows = plan.rows(|_| (State::Open, None));
        rows.into_iter().map(|row| row.name).collect()
    }

    fn states(walk: &Walk) -> Vec<State> {
        walk.rows().into_iter().map(|row| row.state).collect()
    }

    #[test]
    fn reads_the_steps_of_a_script() {
        let plan = Plan::in_script(
            "def run(gw):\n    gw.step(1, 3, \"Running there, fast\")\n    # gw.step(2, 3, \"Old\")\n    \
             gw.step(3, 3, 'Loot')\n",
        );
        assert_eq!(names(&plan), ["Running there, fast", "Step 2", "Loot"]);
    }

    #[test]
    fn a_script_that_counts_its_steps_itself_says_them_while_it_runs() {
        let plan = Plan::in_script(
            "gw.step(1, ROUNDS + 1, \"Running there\")\ngw.step(number + 1, ROUNDS + 1, f\"Round {number}\")",
        );
        assert_eq!(names(&plan), ["Running there"]);
        let mut walk = Walk::new(plan);
        assert!(!walk.is_complete());
        walk.begin(1, 3, "Running there", seconds(0));
        walk.begin(2, 3, "Round 1", seconds(5));
        assert!(walk.is_complete());
        let names =
            |walk: &Walk| -> Vec<_> { walk.rows().into_iter().map(|row| row.name).collect() };
        assert_eq!(names(&walk), ["Running there", "Round 1", "Step 3"]);
        // The next run knows them from the beginning
        let next = walk.again();
        assert_eq!(names(&next), ["Running there", "Round 1", "Step 3"]);
        assert_eq!(states(&next), [State::Open; 3]);
    }

    #[test]
    fn follows_a_run_that_leaves_steps_out_and_goes_back() {
        let mut walk = Walk::default();
        walk.begin(1, 4, "a", seconds(0));
        walk.begin(3, 4, "c", seconds(7));
        use State::*;
        assert_eq!(states(&walk), [Done, LeftOut, Now, Open]);
        assert_eq!(walk.rows()[0].took, Some(seconds(7)));
        walk.begin(2, 4, "b", seconds(9));
        assert_eq!(states(&walk), [Done, Now, Open, Open]);
        walk.begin(3, 4, "c", seconds(10));
        walk.begin(4, 4, "d", seconds(11));
        walk.finish(seconds(15));
        assert_eq!(states(&walk), [Done; 4]);
        assert_eq!(walk.rows()[3].took, Some(seconds(4)));
    }
}
