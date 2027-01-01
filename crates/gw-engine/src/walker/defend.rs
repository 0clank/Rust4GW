//! Keeping others alive who stay in one place, while foes come from several sides.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::Duration;

use gw_core::{Agent, AgentId, Command, HeroIndex, ModelId, Position, Result, Session, range};

use super::{Walked, Walker};
use crate::Ended;
use crate::combat::is_living_foe;
use crate::survival::call_heroes_back;
use crate::watch::{self, Around, Halt, View, Watch, finish};

/// How to keep others alive.
#[derive(Clone, Debug, PartialEq)]
pub struct Defend {
    /// Who has to live.
    pub who: Vec<ModelId>,
    /// Where the player waits while nobody comes.
    pub at: Position,
    /// Foes this close to one of those are gone to.
    pub radius: f32,
    /// Heroes who guard other places. The player leaves the foes there to them while it has something else to do.
    pub guards: Vec<Guard>,
    /// Foes who strike from afar. The player goes to them wherever it has seen them, to the one first that came first. If that leads it to the
    /// place of a guard, they change places until then.
    pub hunt: Vec<ModelId>,
    /// Done as soon as a foe of these kinds is in sight, for example because others come after those.
    pub until: Vec<ModelId>,
    pub limit: Duration,
}

/// Heroes at a flag.
#[derive(Clone, Debug, PartialEq)]
pub struct Guard {
    pub at: Position,
    pub heroes: Vec<HeroIndex>,
}

/// Further away from its place, the player goes back to it.
const AWAY: f32 = 300.0;
const PAUSE: Duration = Duration::from_millis(500);
/// So often it looks whether it is needed elsewhere while it walks or fights.
const LOOK_PAUSE: Duration = Duration::from_secs(1);
/// Somebody who was seen this far away may still be there when the compass does not show it any more.
const OUT_OF_SIGHT: f32 = range::COMPASS - 300.0;
/// Once nobody has come for so long, the player goes to those who have stood still as long, further away. They would stay there for ever.
const QUIET: Duration = Duration::from_secs(20);
/// So long the heroes beside the dead player have to revive it. Then the guards come too.
const HELP_PAUSE: Duration = Duration::from_secs(10);
/// The game does not tell whether a flag was set. So often the guards who are this far from their place get it again.
const REMIND_PAUSE: Duration = Duration::from_secs(10);
const LOST: f32 = 1_300.0;
/// Who has moved less than this stands still.
const STILL: f32 = 100.0;

/// Why the player goes to a foe, the most urgent first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Why {
    /// It is near those who have to live, on the side of the player.
    Near,
    Hunt,
    /// It is near them on the side of others.
    Help,
    /// It stands still further away.
    Stands,
}

#[derive(Clone, Copy, Debug)]
struct Task {
    why: Why,
    foe: AgentId,
    /// Where that one is, or was seen last.
    at: Position,
}

/// Places, that of the player first and then those of the guards.
type Posts = Vec<Position>;

/// The hunted ones in the order in which they came, and where they were last.
type Hunted = Vec<(AgentId, Position)>;

/// Where each foe stands, and since when.
#[derive(Default)]
struct Stands(HashMap<AgentId, (Position, Duration)>);

impl Stands {
    fn look(&mut self, view: &View, now: Duration) {
        let foes = || view.agents.iter().filter(|it| is_living_foe(it));
        self.0.retain(|id, _| foes().any(|it| it.id == *id));
        for foe in foes() {
            let known = self.0.entry(foe.id).or_insert((foe.position, now));
            if known.0.distance_to(foe.position) > STILL {
                *known = (foe.position, now);
            }
        }
    }

    fn is_still(&self, foe: &Agent, now: Duration) -> bool {
        let since = self.0.get(&foe.id).map(|it| it.1);
        since.is_some_and(|it| now.saturating_sub(it) > QUIET)
    }
}

impl Guard {
    /// `None` is back to the player.
    fn go_to(&self, watch: &Watch, at: Option<Position>) -> watch::Result<()> {
        for &hero in &self.heroes {
            watch.send(Command::FlagHero { hero, at })?;
        }
        Ok(())
    }
}

impl Defend {
    fn posts(&self) -> Posts {
        let of_guards = self.guards.iter().map(|it| it.at);
        std::iter::once(self.at).chain(of_guards).collect()
    }

    /// Once more the flags of those guards who are not where they should be.
    fn remind(&self, watch: &Watch, view: &View, posts: &Posts) -> watch::Result<()> {
        let party = watch.read(|| watch.session.party())?;
        for (guard, &at) in self.guards.iter().zip(posts.iter().skip(1)) {
            for &hero in &guard.heroes {
                let place = usize::from(hero.number()).saturating_sub(1);
                let id = party.heroes.get(place).and_then(|it| it.agent);
                let agent = view.agents.iter().find(|it| Some(it.id) == id);
                if agent.is_some_and(|it| !it.is_dead() && it.position.distance_to(at) > LOST) {
                    let at = Some(at);
                    watch.send(Command::FlagHero { hero, at })?;
                }
            }
        }
        Ok(())
    }

    /// Whoever is nearest to the hunted one goes there, and the player takes that place.
    fn posts_for(&self, task: Option<Task>) -> Posts {
        let mut posts = self.posts();
        if let Some(task) = task.filter(|it| it.why == Why::Hunt) {
            let far = |it: &usize| posts[*it].distance_to(task.at);
            let nearest = (0..posts.len()).min_by(|a, b| far(a).total_cmp(&far(b)));
            posts.swap(0, nearest.unwrap_or(0));
        }
        posts
    }

    /// What to do next, `None` while nobody comes. `left` are those to whom no way leads.
    fn next(
        &self,
        view: &View,
        posts: &Posts,
        hunted: &mut Hunted,
        left: &[AgentId],
    ) -> Option<Task> {
        let living = view.agents.iter().filter(|it| !it.is_dead());
        let living: Vec<_> = living.filter(|it| self.who.contains(&it.model)).collect();
        let foes = view.agents.iter().filter(|it| is_living_foe(it));
        let foes: Vec<_> = foes.filter(|it| !left.contains(&it.id)).collect();

        hunted.retain(|(id, at)| {
            let is_there = foes.iter().any(|it| it.id == *id);
            let is_out_of_sight = at.distance_to(view.me.position) > OUT_OF_SIGHT;
            is_there || is_out_of_sight && !left.contains(id)
        });
        for foe in foes.iter().filter(|it| self.hunt.contains(&it.model)) {
            match hunted.iter_mut().find(|it| it.0 == foe.id) {
                Some(known) => known.1 = foe.position,
                None => hunted.push((foe.id, foe.position)),
            }
        }

        let is_ours = |foe: &Agent| {
            let far = |at: &Position| at.distance_to(foe.position);
            let own = posts.first().map_or(0.0, far);
            posts.iter().all(|it| far(it) >= own)
        };
        let nearest = |ours: bool, why: Why| {
            let far = |foe: &Agent| {
                let all = living.iter().map(|it| it.distance_to(foe));
                all.fold(f32::MAX, f32::min)
            };
            let near = foes.iter().filter(|it| is_ours(it) == ours);
            let near = near.map(|it| (it, far(it)));
            let near = near.filter(|it| it.1 < self.radius);
            let (foe, _) = near.min_by(|a, b| a.1.total_cmp(&b.1))?;
            let (foe, at) = (foe.id, foe.position);
            Some(Task { why, foe, at })
        };
        let hunt = || {
            let &(foe, at) = hunted.first()?;
            let why = Why::Hunt;
            Some(Task { why, foe, at })
        };
        nearest(true, Why::Near)
            .or_else(hunt)
            .or_else(|| nearest(false, Why::Help))
    }
}

impl Walker {
    /// Stays at a place, goes from there to the foes who come near those who have to live, and hunts those who strike from afar. Done when
    /// its time is over, or as soon as [`Defend::until`] says.
    pub fn defend(&mut self, session: &Session, defend: &Defend) -> Result<Ended> {
        finish((|| {
            let watch = self.on_map(session)?;
            for guard in &defend.guards {
                guard.go_to(&watch, Some(guard.at))?;
            }
            let first = std::mem::replace(&mut self.fights.first, defend.hunt.clone());
            let ended = self.defend_until_over(&watch, defend);
            self.fights.first = first;
            ended?;
            if !defend.guards.is_empty() {
                call_heroes_back(&watch)?;
            }
            Ok(Ended::Done)
        })())
    }

    fn defend_until_over(&mut self, watch: &Watch, defend: &Defend) -> watch::Result<()> {
        let session = watch.session;
        let start = session.now();
        let mut around = Around::new(session);
        let hunted = RefCell::new(Hunted::new());
        let mut posts = defend.posts();
        let mut stands = Stands::default();
        let mut quiet_since = start;
        let mut last = None;
        let reminded_at = Cell::new(start);
        let remind = |view: &View, posts: &Posts| {
            let now = session.now();
            if now.saturating_sub(reminded_at.get()) < REMIND_PAUSE {
                return Ok(());
            }
            reminded_at.set(now);
            defend.remind(watch, view, posts)
        };
        while session.now().saturating_sub(start) < defend.limit {
            self.wait_for_help(watch, defend, &posts)?;
            let view = watch.look()?;
            let ends = |it: &Agent| is_living_foe(it) && defend.until.contains(&it.model);
            if view.agents.iter().any(ends) {
                return Ok(());
            }
            self.forget_numbers_of_others(&view);
            let left = view.agents.iter().filter(|it| self.is_given_up(it));
            let left: Vec<_> = left.map(|it| it.id).collect();

            let now = session.now();
            stands.look(&view, now);
            let mut task = defend.next(&view, &posts, &mut hunted.borrow_mut(), &left);
            if task.is_some() {
                quiet_since = now;
            } else if now.saturating_sub(quiet_since) > QUIET {
                let far = |it: &Agent| it.distance_to(&view.me);
                let foes = view.agents.iter().filter(|it| !left.contains(&it.id));
                let foes = foes.filter(|it| stands.is_still(it, now));
                let foe = foes.min_by(|a, b| far(a).total_cmp(&far(b)));
                task = foe.map(|it| Task {
                    why: Why::Stands,
                    foe: it.id,
                    at: it.position,
                });
            }
            let wanted = defend.posts_for(task);
            let of_guards = wanted.iter().zip(&posts).skip(1);
            for (guard, (to, _)) in defend
                .guards
                .iter()
                .zip(of_guards)
                .filter(|it| it.1.0 != it.1.1)
            {
                guard.go_to(watch, Some(*to))?;
            }
            posts = wanted;
            remind(&view, &posts)?;
            let what = task.map(|it| (it.why, it.foe));
            if last != Some(what) {
                last = Some(what);
                session.info(match what {
                    Some((Why::Near, foe)) => format!("Going to foe {foe}"),
                    Some((Why::Hunt, foe)) => format!("Hunting foe {foe}"),
                    Some((Why::Help, foe)) => format!("Helping the guards with foe {foe}"),
                    Some((Why::Stands, foe)) => format!("Going to foe {foe}, who stands still"),
                    None => "Nobody comes, waiting".to_owned(),
                });
            }

            let looked_at = Cell::new(now);
            let is_more_urgent = || {
                let now = session.now();
                if now.saturating_sub(looked_at.get()) < LOOK_PAUSE {
                    return false;
                }
                looked_at.set(now);
                // What cannot be read for a moment is read again a second later
                let Ok(view) = View::read(session) else {
                    return false;
                };
                // What keeps it from being sent ends the walk or the fight as well
                remind(&view, &posts).ok();
                let other = defend.next(&view, &posts, &mut hunted.borrow_mut(), &left);
                other.is_some_and(|other| task.is_none_or(|task| other.why < task.why))
            };
            let mut inner = self.on_map(session)?;
            inner.until = Some(&is_more_urgent);
            match self.see_to(&inner, defend.at, task, &mut around) {
                Ok(()) | Err(Halt::CutShort) => {}
                Err(halt) => return Err(halt),
            }
        }
        Ok(())
    }

    /// While the player is dead. The guards would stay at their flags and let it lie.
    fn wait_for_help(
        &mut self,
        watch: &Watch,
        defend: &Defend,
        posts: &Posts,
    ) -> watch::Result<()> {
        let session = watch.session;
        let start = session.now();
        while watch.me()?.is_dead() && session.now().saturating_sub(start) < HELP_PAUSE {
            session.sleep(PAUSE)?;
        }
        if !watch.me()?.is_dead() {
            return Ok(());
        }
        for guard in &defend.guards {
            guard.go_to(watch, None)?;
        }
        self.wait_while_dead(watch)?;
        for (guard, at) in defend.guards.iter().zip(posts.iter().skip(1)) {
            guard.go_to(watch, Some(*at))?;
        }
        Ok(())
    }

    /// One step: a fight, or a way that ends at the first foe.
    fn see_to(
        &mut self,
        watch: &Watch,
        place: Position,
        task: Option<Task>,
        around: &mut Around,
    ) -> watch::Result<()> {
        if self.fight_here(watch)? {
            return Ok(());
        }
        let session = watch.session;
        let Some(task) = task else {
            if watch.me()?.position.distance_to(place) > AWAY {
                self.walk_once(watch, place, around)?;
            }
            return Ok(session.sleep(PAUSE)?);
        };
        let walked = self.walk_once(watch, task.at, around)?;
        // As near as it gets, and still no fight
        let is_out_of_reach = walked == Walked::Arrived && !self.fight_here(watch)? && {
            let view = watch.look()?;
            let mut foes = view.agents.iter().filter(|it| is_living_foe(it));
            foes.any(|it| it.id == task.foe && it.position.distance_to(task.at) < STILL)
        };
        if walked == Walked::Stuck || is_out_of_reach {
            session.info(format!("Giving up foe {}: no way to it", task.foe));
            self.given_up.insert(task.foe, task.at);
        }
        Ok(())
    }
}
