//! Plays a fight of a recording again with something changed, on a thread of its own, and what came of it, in words.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gw_core::{Control, Error, Result, SkillId};
use gw_data::skills;
use gw_record::deaths::{Fight, Report};
use gw_record::world::{self, SeenBuild};
use gw_simulate::fight::{Again, Change, News, Tried};

use crate::builds::skill_name;
use crate::deaths::short;
use crate::hub::RecordingNews;
use crate::recordings::caught;
use crate::worker::{Message, Workers};

/// So often a change is played that the user wants to try, as often as a search plays the best ones.
const TIMES: u64 = 30;

/// What to play.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wish {
    /// Whatever could have saved somebody.
    Search,
    /// Nothing yet: only what there is to choose from.
    Choices,
    /// Somebody has another skill at this place of the bar, which begins with 0.
    Skill {
        member: usize,
        slot: usize,
        skill: u32,
    },
}

pub struct Job {
    pub home: PathBuf,
    pub path: PathBuf,
    pub report: Arc<Report>,
    /// Its place in the report.
    pub fight: usize,
    /// It is known already how the fight goes without any change.
    pub has_as_it_was: bool,
    pub control: Control,
}

/// All runs of one change.
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    pub title: String,
    pub about: String,
    pub survived: usize,
    pub runs: usize,
    /// On average.
    pub deaths: f32,
}

/// What somebody of the party plays, and which other skills it can take.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub name: String,
    pub skills: Vec<u32>,
    /// By their names.
    pub others: Vec<u32>,
}

#[derive(Clone, Debug)]
pub enum AgainNews {
    /// Runs that were played, of so many.
    Played(usize, usize),
    Choices(Vec<Bar>),
    AsItWas(Told),
    /// Everything that surely helped, the best first, and how many changes were tried.
    Found(Vec<Told>, usize),
    /// What the user wanted to try.
    Own(Told),
    Ended(Result<()>),
}

/// What is known about one fight.
#[derive(Default)]
pub struct Trials {
    /// While something is played.
    now: Option<Control>,
    pub played: (usize, usize),
    pub as_it_was: Option<Told>,
    pub found: Option<(Vec<Told>, usize)>,
    /// The last one first.
    pub own: Vec<Told>,
    pub choices: Option<Vec<Bar>>,
    pub problem: Option<String>,
}

impl Trials {
    pub fn is_going_on(&self) -> bool {
        self.now.is_some()
    }

    pub fn stop(&self) {
        if let Some(control) = &self.now {
            control.stop();
        }
    }

    /// `None` if it has to wait, or if it is known already.
    pub fn begin(&mut self, wish: &Wish) -> Option<Control> {
        let is_known = match wish {
            Wish::Search => self.found.is_some(),
            Wish::Choices => self.choices.is_some(),
            Wish::Skill { .. } => false,
        };
        if self.now.is_some() || is_known {
            return None;
        }
        let control = Control::new();
        self.now = Some(control.clone());
        self.played = (0, 0);
        self.problem = None;
        Some(control)
    }

    pub fn hear(&mut self, news: AgainNews) {
        match news {
            // They come from several threads
            AgainNews::Played(done, of) => self.played = (done.max(self.played.0), of),
            AgainNews::Choices(choices) => self.choices = Some(choices),
            AgainNews::AsItWas(told) => self.as_it_was = Some(told),
            AgainNews::Found(found, tried) => self.found = Some((found, tried)),
            AgainNews::Own(told) => {
                self.own
                    .retain(|it| it.title != told.title || it.about != told.about);
                self.own.insert(0, told);
            }
            AgainNews::Ended(result) => {
                self.now = None;
                self.problem = result.err().map(|error| error.to_string());
            }
        }
    }
}

impl Workers {
    /// [`AgainNews::Ended`] comes in any case.
    pub fn play_again(&self, job: Job, wish: Wish) {
        let messages = self.messages.clone();
        self.work("fight again", move || {
            let (path, fight) = (job.path.clone(), job.fight);
            let message = |news| {
                Message::Recordings(RecordingNews::Again {
                    path: path.clone(),
                    fight,
                    news,
                })
            };
            let tell = |news| {
                let _ = messages.send_blocking(message(news));
            };
            let played = caught(|| play(&job, &wish, &tell).map_err(Error::Failed));
            message(AgainNews::Ended(played))
        });
    }
}

/// What went wrong is told in words.
type Answer = std::result::Result<(), String>;

fn play(job: &Job, wish: &Wish, tell: &(dyn Fn(AgainNews) + Sync)) -> Answer {
    let fight = job
        .report
        .fights
        .get(job.fight)
        .ok_or("there is no such fight")?;
    let party = world::team(&job.home, &job.path)?;
    let mut again = Again::new(&job.home, party, fight)?;
    let names = Names::new(fight, &again);
    tell(AgainNews::Choices(names.bars(&again)));
    let is_stopped = || job.control.is_stopped();
    match wish {
        Wish::Choices => {}
        Wish::Search => {
            let tried = again.changes().len();
            let hear = |news| match news {
                News::Played(done, of) => tell(AgainNews::Played(done, of)),
                News::AsItWas(it) => tell(AgainNews::AsItWas(names.tell(&it))),
            };
            let found = again.search(&hear, &is_stopped)?;
            if !is_stopped() {
                let found = found.iter().map(|it| names.tell(it)).collect();
                tell(AgainNews::Found(found, tried));
            }
        }
        Wish::Skill {
            member,
            slot,
            skill,
        } => {
            let change = Change::Skill {
                member: *member,
                slot: *slot,
                skill: *skill,
            };
            let mut changes = vec![change];
            if !job.has_as_it_was {
                changes.insert(0, Change::Nothing);
            }
            let of = changes.len() * TIMES as usize;
            let done = AtomicUsize::new(1);
            let has_played = || {
                let done = done.fetch_add(1, Ordering::Relaxed);
                tell(AgainNews::Played(done, of));
            };
            let tried = again.play(&changes, 0..TIMES, &has_played, &is_stopped)?;
            if !is_stopped() {
                for one in &tried {
                    let told = names.tell(one);
                    tell(match one.change {
                        Change::Nothing => AgainNews::AsItWas(told),
                        _ => AgainNews::Own(told),
                    });
                }
            }
        }
    }
    Ok(())
}

/// Of the party and of what it could have had.
struct Names {
    members: Vec<String>,
    bars: Vec<Vec<u32>>,
    builds: Vec<String>,
}

impl Names {
    fn new(fight: &Fight, again: &Again) -> Self {
        let members = (0..again.party().len()).map(|number| {
            let hero = fight.member(number).and_then(|it| it.hero.as_deref());
            match (number, hero) {
                (0, _) => "You".to_owned(),
                (_, Some(hero)) => short(hero),
                (number, None) => format!("Hero {number}"),
            }
        });
        Self {
            members: members.collect(),
            bars: again.party().iter().map(|it| it.skills.clone()).collect(),
            builds: again.builds().iter().map(name_of).collect(),
        }
    }

    fn bars(&self, again: &Again) -> Vec<Bar> {
        let bars = self.members.iter().zip(&self.bars).enumerate();
        let bars = bars.map(|(number, (name, skills))| {
            let mut others = again.skills_for(number);
            others.sort_by_key(|id| skill_name(SkillId(*id)).trim_start_matches('"').to_owned());
            // Some skills have several numbers in the game
            let mut seen = HashSet::new();
            others.retain(|id| seen.insert(skill_name(SkillId(*id))));
            Bar {
                name: name.clone(),
                skills: skills.clone(),
                others,
            }
        });
        bars.collect()
    }

    fn tell(&self, tried: &Tried) -> Told {
        let member = |number: usize| match number {
            0 => "you",
            _ => self.members.get(number).map_or("a hero", String::as_str),
        };
        let (title, about) = match &tried.change {
            Change::Nothing => ("Nothing changed".into(), "The fight as it was".into()),
            Change::Apart => (
                "The heroes stand further apart".into(),
                "Two groups with flags, on both sides of you".into(),
            ),
            Change::Skill {
                member: who,
                slot,
                skill,
            } => {
                let old = self.bars.get(*who).and_then(|bar| bar.get(*slot));
                let old = old.filter(|id| **id != 0);
                let about = old.map(|id| format!("Instead of {}", skill_name(SkillId(*id))));
                (
                    format!("{} for {}", skill_name(SkillId(*skill)), member(*who)),
                    about.unwrap_or_else(|| "In an empty place".into()),
                )
            }
            Change::Build { member: who, build } => {
                let name = self.builds.get(*build).cloned();
                (
                    name.unwrap_or_else(|| "Another hero".into()),
                    format!("Instead of {}", member(*who)),
                )
            }
        };
        Told {
            title,
            about,
            survived: tried.survived(),
            runs: tried.runs.len(),
            deaths: tried.deaths(),
        }
    }
}

/// `Necromancer with Blood is Power`
fn name_of(build: &SeenBuild) -> String {
    let profession = build.profession.as_deref().unwrap_or("hero");
    let (first, rest) = profession.split_at(profession.len().min(1));
    let ids = build.skills.iter().filter(|id| **id != 0);
    let mut ids = ids.map(|id| SkillId(*id));
    let is_elite = |id: &SkillId| skills::info(*id).is_some_and(|it| it.is_elite);
    let best = ids.clone().find(is_elite).or_else(|| ids.next());
    let best = best.map(|id| format!(" with {}", skill_name(id)));
    format!("{}{rest}{}", first.to_uppercase(), best.unwrap_or_default())
}
