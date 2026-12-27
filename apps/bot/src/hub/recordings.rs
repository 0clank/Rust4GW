//! The recordings on this computer: the list, the one that is played back, and recording what the user plays without any bot.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gw_core::{ClientId, Control, Error, Result};
use gw_record::FOLDER;
use gw_record::deaths::Report;

use super::{Client, Hub};
use crate::again::{self, AgainNews, Trials, Wish};
use crate::deaths::{self, Story};
use crate::landscape::Landscape;
use crate::log::clock;
use crate::notes::Notes;
use crate::replay::{Moment, Playback, Replay, Summary};

/// Something new about the recordings.
#[derive(Debug)]
pub enum RecordingNews {
    /// One of the list.
    Found(Box<Summary>),
    /// The whole list was read.
    AllFound(Result<()>),
    Opened {
        path: PathBuf,
        result: Result<Arc<Replay>>,
    },
    /// Why somebody died in it.
    Deaths {
        path: PathBuf,
        result: Result<Arc<Report>>,
    },
    /// One of its fights is played again, the one with this place in the report.
    Again {
        path: PathBuf,
        fight: usize,
        news: AgainNews,
    },
    Ground {
        path: PathBuf,
        scene: usize,
        ground: Ground,
    },
    /// The user is recorded, to this file.
    Began(PathBuf),
    /// Something does not work, but the recording goes on.
    Warned(String),
    /// With why, if that was not the user.
    Ended(Result<()>),
}

/// The ground of one map of a recording.
#[derive(Clone, Debug)]
pub struct Ground {
    pub picture: Arc<Landscape>,
    /// When each square of it came into sight, in order.
    pub sighted: Vec<u64>,
    /// Neither the database nor the recording has it, so there is only the way.
    pub is_unknown: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Column {
    #[default]
    Day,
    Map,
    Player,
    Length,
    Killed,
    End,
    Size,
}

#[derive(Default)]
pub(super) struct Page {
    all: Vec<Summary>,
    is_reading: bool,
    problem: Option<String>,
    notes: Notes,
    search: String,
    column: Column,
    /// The other way round than usual for this column.
    is_reversed: bool,
    chosen: Option<PathBuf>,
    opened: Option<Opened>,
    now: Option<Now>,
    /// What came of the last recording, and whether that is a problem.
    said: Option<(bool, String)>,
}

struct Opened {
    path: PathBuf,
    /// `None` until it was read.
    replay: Option<Result<Arc<Replay>>>,
    playback: Playback,
    /// Only of the scene that is shown.
    ground: Option<(usize, Ground)>,
    /// The scene whose ground is being drawn.
    asked: Option<usize>,
    /// `None` until it was read.
    report: Option<Result<Arc<Report>>>,
    stories: Vec<Story>,
    /// The place of the one that is shown.
    story: usize,
    /// What came of playing its fights again, by their places in the report.
    trials: BTreeMap<usize, Trials>,
}

impl Opened {
    fn tell_stories(&mut self) {
        if let (Some(Ok(report)), Some(Ok(replay))) = (&self.report, &self.replay) {
            self.stories = deaths::stories(report, replay);
        }
    }
}

/// Nobody waits for them any more.
impl Drop for Opened {
    fn drop(&mut self) {
        self.trials.values().for_each(Trials::stop);
    }
}

struct Now {
    client: ClientId,
    control: Control,
    /// With the file, once it has begun.
    began: Option<(Instant, PathBuf)>,
}

impl Hub {
    fn recordings_folder(&self) -> PathBuf {
        self.parts.home.join(FOLDER)
    }

    /// Looks for new ones too.
    pub fn read_recordings(&mut self) {
        if self.recordings.is_reading {
            return;
        }
        let folder = self.recordings_folder();
        self.recordings.is_reading = true;
        self.recordings.notes = Notes::read(&folder);
        // Those that were deleted go away
        self.recordings.all.retain(|one| one.path.exists());
        let known = self.recordings.all.iter();
        let known = known.map(|one| (one.path.clone(), one.size)).collect();
        self.workers.find_recordings(folder, known);
    }

    pub(super) fn hear_of_recordings(&mut self, news: RecordingNews) {
        let page = &mut self.recordings;
        match news {
            RecordingNews::Found(summary) => {
                page.all.retain(|one| one.path != summary.path);
                page.all.push(*summary);
            }
            RecordingNews::AllFound(result) => {
                page.is_reading = false;
                page.problem = result.err().map(|error| error.to_string());
            }
            RecordingNews::Opened { path, result } => {
                if let Some(opened) = page.opened.as_mut().filter(|it| it.path == path) {
                    if let Ok(replay) = &result {
                        opened.playback = Playback::new(replay.length());
                    }
                    opened.replay = Some(result);
                    opened.tell_stories();
                    self.draw_scene(Instant::now());
                }
            }
            RecordingNews::Deaths { path, result } => {
                if let Some(opened) = page.opened.as_mut().filter(|it| it.path == path) {
                    opened.report = Some(result);
                    opened.tell_stories();
                }
            }
            RecordingNews::Again { path, fight, news } => {
                if let Some(opened) = page.opened.as_mut().filter(|it| it.path == path) {
                    opened.trials.entry(fight).or_default().hear(news);
                }
            }
            RecordingNews::Ground {
                path,
                scene,
                ground,
            } => {
                if let Some(opened) = page.opened.as_mut().filter(|it| it.path == path) {
                    opened.ground = Some((scene, ground));
                }
            }
            RecordingNews::Began(path) => {
                if let Some(now) = &mut page.now {
                    now.began = Some((Instant::now(), path));
                }
            }
            RecordingNews::Warned(problem) => page.said = Some((true, problem)),
            RecordingNews::Ended(result) => {
                let path = page.now.take().and_then(|now| now.began);
                match (result, path) {
                    (Ok(()) | Err(Error::GameClosed), Some((_, path))) => {
                        page.said = None;
                        self.read_recordings();
                        self.open_recording(&path);
                    }
                    (Ok(()), None) => {}
                    (Err(error), _) => {
                        page.said = Some((true, format!("The recording has ended: {error}")));
                        self.read_recordings();
                    }
                }
            }
        }
    }

    // The list

    /// Those that fit the search, in the chosen order.
    pub fn recordings(&self) -> Vec<&Summary> {
        let page = &self.recordings;
        let words: Vec<_> = page
            .search
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        let fits = |one: &&Summary| {
            let maps = one.maps.iter().map(|(id, _)| crate::replay::name_of(*id));
            let mut text: Vec<_> = maps.collect();
            text.extend([one.player().to_owned(), one.end.label().to_owned()]);
            text.extend(page.notes.of(&one.name()).map(str::to_owned));
            let mode = if one.hard_mode { "hard" } else { "normal" };
            text.push(format!("{} mode {}", mode, one.name()));
            let text = text.join("\n").to_lowercase();
            words.iter().all(|word| text.contains(word))
        };
        let mut found: Vec<_> = page.all.iter().filter(fits).collect();
        // The newest first, also among those that are the same in the chosen column
        found.sort_by_key(|one| std::cmp::Reverse(one.clock));
        match page.column {
            Column::Day => {}
            Column::Map => found.sort_by_key(|one| one.title()),
            Column::Player => found.sort_by_key(|one| one.player().to_lowercase()),
            Column::Length => found.sort_by_key(|one| std::cmp::Reverse(one.length)),
            Column::Killed => found.sort_by_key(|one| std::cmp::Reverse(one.killed)),
            Column::End => found.sort_by_key(|one| one.end.label()),
            Column::Size => found.sort_by_key(|one| std::cmp::Reverse(one.size)),
        }
        if page.is_reversed {
            found.reverse();
        }
        found
    }

    /// How many there are in all, and their bytes.
    pub fn all_recordings(&self) -> (usize, u64) {
        let all = &self.recordings.all;
        (all.len(), all.iter().map(|one| one.size).sum())
    }

    /// The length of the longest one.
    pub fn longest_recording(&self) -> Duration {
        let all = self.recordings.all.iter();
        all.map(|one| one.length).max().unwrap_or_default()
    }

    /// Why the list is empty, or not whole yet.
    pub fn recordings_note(&self) -> Option<String> {
        let page = &self.recordings;
        match &page.problem {
            Some(problem) => Some(format!("The recordings cannot be read: {problem}")),
            None if page.is_reading => Some("Reading the recordings...".into()),
            None if page.all.is_empty() => Some(format!(
                "No recordings yet. They are kept in {} on this computer.",
                self.recordings_folder().display()
            )),
            None if self.recordings().is_empty() => Some("No recording fits this search.".into()),
            None => None,
        }
    }

    pub fn search_recordings(&mut self, text: &str) {
        text.clone_into(&mut self.recordings.search);
    }

    /// A second time turns the order round.
    pub fn sort_recordings(&mut self, column: Column) {
        let page = &mut self.recordings;
        page.is_reversed = page.column == column && !page.is_reversed;
        page.column = column;
    }

    pub fn recordings_order(&self) -> (Column, bool) {
        (self.recordings.column, self.recordings.is_reversed)
    }

    // The one that is played back

    pub fn open_recording(&mut self, path: &Path) {
        if self
            .recordings
            .opened
            .as_ref()
            .is_some_and(|it| it.path == path)
        {
            return;
        }
        self.recordings.chosen = Some(path.to_owned());
        self.recordings.opened = Some(Opened {
            path: path.to_owned(),
            replay: None,
            playback: Playback::new(0),
            ground: None,
            asked: None,
            report: None,
            stories: Vec::new(),
            story: 0,
            trials: BTreeMap::new(),
        });
        self.workers.open_recording(path.to_owned());
        let home = self.parts.home.clone();
        self.workers.find_deaths(home, path.to_owned());
    }

    // Why somebody died in it

    /// What was found out about it. `None` until it was read.
    pub fn deaths(&self) -> Option<&Result<Arc<Report>>> {
        self.recordings.opened.as_ref()?.report.as_ref()
    }

    pub fn stories(&self) -> &[Story] {
        let opened = self.recordings.opened.as_ref();
        opened.map(|it| it.stories.as_slice()).unwrap_or_default()
    }

    /// The one that is shown, with its place.
    pub fn story(&self) -> Option<(usize, &Story)> {
        let opened = self.recordings.opened.as_ref()?;
        Some((opened.story, opened.stories.get(opened.story)?))
    }

    /// The playback goes there too, so that it shows the same map.
    pub fn show_story(&mut self, place: usize) {
        let Some(opened) = &mut self.recordings.opened else {
            return;
        };
        let Some(story) = opened.stories.get(place) else {
            return;
        };
        opened.story = place;
        let (to, length) = (story.to, opened.playback.length());
        opened.playback = Playback::new(length);
        self.change_playback(|it, now| it.go_to(to, now));
    }

    /// Plays the recording from where this fight began.
    pub fn play_story(&mut self) {
        if let Some((from, _)) = self.story().map(|(_, story)| story.shown) {
            self.change_playback(|it, now| {
                it.go_to(from, now);
                if !it.is_playing(now) {
                    it.play_or_pause(now);
                }
            });
        }
    }

    /// What came of playing this fight again.
    pub fn trials(&self) -> Option<&Trials> {
        let fight = self.story()?.1.fight?;
        self.recordings.opened.as_ref()?.trials.get(&fight)
    }

    /// Plays the fight of the shown death again. Only one thing at a time.
    pub fn play_again(&mut self, wish: Wish) {
        let Some(fight) = self.story().and_then(|(_, story)| story.fight) else {
            return;
        };
        let Some(opened) = &mut self.recordings.opened else {
            return;
        };
        let Some(Ok(report)) = &opened.report else {
            return;
        };
        let trials = opened.trials.entry(fight).or_default();
        if let Some(control) = trials.begin(&wish) {
            let job = again::Job {
                home: self.parts.home.clone(),
                path: opened.path.clone(),
                report: Arc::clone(report),
                fight,
                has_as_it_was: trials.as_it_was.is_some(),
                control,
            };
            self.workers.play_again(job, wish);
        }
    }

    pub fn stop_playing_again(&self) {
        if let Some(trials) = self.trials() {
            trials.stop();
        }
    }

    /// An address that opens the party of this moment in the build editor.
    pub fn team_link(&self, now: Instant) -> Option<String> {
        let opened = self.recordings.opened.as_ref()?;
        let replay = opened.replay.as_ref()?.as_ref().ok()?;
        let at = opened.playback.at(now);
        let map = replay.scenes.get(replay.scene_at(at))?.map;
        let name = format!("From {}", crate::replay::name_of(map));
        deaths::link(replay.party(at), map.0, replay.summary.hard_mode, &name)
    }

    /// The next one in the list, or the one before.
    pub fn open_next_recording(&mut self, is_back: bool) {
        let all = self.recordings();
        let now = self.recordings.chosen.as_ref();
        let now = now.and_then(|path| all.iter().position(|one| one.path == *path));
        let next = match (now, is_back) {
            (None, _) => 0,
            (Some(now), true) => now.saturating_sub(1),
            (Some(now), false) => now + 1,
        };
        if let Some(path) = all.get(next).map(|one| one.path.clone()) {
            self.open_recording(&path);
        }
    }

    pub fn close_recording_shown(&mut self) {
        self.recordings.opened = None;
        self.recordings.chosen = None;
    }

    /// The one that is selected in the list.
    pub fn recording(&self) -> Option<&Summary> {
        let path = self.recordings.chosen.as_ref()?;
        self.recordings.all.iter().find(|one| one.path == *path)
    }

    pub fn replay(&self) -> Option<&Result<Arc<Replay>>> {
        self.recordings.opened.as_ref()?.replay.as_ref()
    }

    pub fn playback(&self) -> Option<&Playback> {
        let opened = self.recordings.opened.as_ref()?;
        opened.replay.as_ref()?.as_ref().ok()?;
        Some(&opened.playback)
    }

    /// Changes where the playback is or how it runs.
    pub fn change_playback(&mut self, change: impl FnOnce(&mut Playback, Instant)) {
        let now = Instant::now();
        if let Some(opened) = &mut self.recordings.opened {
            change(&mut opened.playback, now);
        }
        self.draw_scene(now);
    }

    /// Asks for the ground of the map that the playback shows, if it is another one now.
    pub fn draw_scene(&mut self, now: Instant) {
        let Some(opened) = &mut self.recordings.opened else {
            return;
        };
        let Some(Ok(replay)) = &opened.replay else {
            return;
        };
        let scene = replay.scene_at(opened.playback.at(now));
        if opened.asked == Some(scene) || replay.scenes.is_empty() {
            return;
        }
        opened.asked = Some(scene);
        let home = self.parts.home.clone();
        let (path, replay) = (opened.path.clone(), Arc::clone(replay));
        self.workers.draw_scene(home, path, replay, scene);
    }

    /// How everything was then, and the ground, once it is drawn.
    pub fn moment(&self, now: Instant) -> Option<(Moment, Option<&Ground>)> {
        let opened = self.recordings.opened.as_ref()?;
        let replay = opened.replay.as_ref()?.as_ref().ok()?;
        let at = opened.playback.at(now);
        let mut moment = replay.at(at)?;
        let scene = replay.scene_at(at);
        let ground = opened.ground.as_ref();
        let ground = ground.filter(|(place, _)| *place == scene);
        let ground = ground.map(|(_, ground)| ground);
        moment.seen.explored = ground.filter(|ground| !ground.is_unknown).map(|ground| {
            let seen = ground.sighted.partition_point(|t| *t <= at);
            seen as f32 / ground.picture.squares().len().max(1) as f32
        });
        Some((moment, ground))
    }

    // Notes

    pub fn note(&self) -> Option<&str> {
        self.recordings.notes.of(&self.recording()?.name())
    }

    /// Of the selected recording. An empty one is taken away.
    pub fn write_note(&mut self, text: &str) {
        let Some(name) = self.recording().map(Summary::name) else {
            return;
        };
        let folder = self.recordings_folder();
        if let Err(error) = self.recordings.notes.write(&folder, &name, text.trim()) {
            self.recordings.said = Some((true, format!("The note cannot be saved: {error}")));
        }
    }

    // Recording without a bot

    pub fn said_about_recordings(&self) -> Option<(bool, &str)> {
        let said = self.recordings.said.as_ref();
        said.map(|(is_problem, text)| (*is_problem, text.as_str()))
    }

    pub fn why_not_record_play(&self) -> Option<&'static str> {
        match self.client() {
            _ if self.recordings.now.is_some() => Some("You are being recorded already."),
            None => Some("Choose a game client."),
            Some(client) if client.is_closed => Some("This game client was closed."),
            Some(client) if client.character.is_none() => Some("No character is in the game."),
            Some(client) if client.is_running() => {
                Some("A bot is running on this client. Switch on \"Record\" at the bot instead.")
            }
            Some(_) => None,
        }
    }

    /// Records the selected client until the user stops it, with everything that a recording of a bot has.
    pub fn record_play(&mut self) {
        let Some(id) = self.client.filter(|_| self.why_not_record_play().is_none()) else {
            return;
        };
        let character = self.client().and_then(|client| client.character.clone());
        let control = Control::new();
        self.recordings.said = None;
        self.recordings.now = Some(Now {
            client: id,
            control: control.clone(),
            began: None,
        });
        let home = self.parts.home.clone();
        self.workers
            .record_play(id, self.game(), character, home, control);
    }

    pub fn stop_recording_play(&self) {
        if let Some(now) = &self.recordings.now {
            now.control.stop();
        }
    }

    /// The name of the character that is recorded, and for how long already. `None` for the time until it has begun.
    pub fn recorded_play(&self) -> Option<(String, Option<Duration>)> {
        let now = self.recordings.now.as_ref()?;
        let mut clients = self.clients.iter();
        let client = clients.find(|client| client.id == now.client);
        let since = now.began.as_ref().map(|(since, _)| since.elapsed());
        Some((client.map(Client::name).unwrap_or_default(), since))
    }

    /// For the button that leads there.
    pub fn recorded_play_time(&self) -> Option<String> {
        let (_, since) = self.recorded_play()?;
        Some(clock(since.unwrap_or_default()))
    }

    pub(super) fn is_recording_play_of(&self, client: ClientId) -> bool {
        let now = self.recordings.now.as_ref();
        now.is_some_and(|now| now.client == client)
    }

    pub(super) fn is_recording_play(&self) -> bool {
        self.recordings.now.is_some()
    }
}
