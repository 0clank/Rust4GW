//! The page with the recordings on this computer: the list of them, playing one back on the map, and the button to record what
//! the user plays.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Div, Entity, FontWeight, KeyDownEvent,
    ListAlignment, ListOffset, ListState, MouseButton, MouseDownEvent, MouseMoveEvent, PathBuilder,
    Pixels, Role, SharedString, Stateful, UniformListScrollHandle, Window, canvas, div, list,
    point, prelude::*, px, relative, rgb, rgba, uniform_list,
};
use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::hub::{Column, Hub};
use crate::log::{Line, clock};
use crate::replay::{End, MemberNow, Replay, SPEEDS, Summary, is_skill};
use crate::search::Search;
use crate::style::{
    self, GAP, Look, button, choice, choices, hint, named_switch, number, pane, pane_head,
    pressable, row, small, tab,
};
use crate::view::{HubView, log_line};

/// The panes beside a large map.
const SIDE: f32 = 300.;
/// So many lines of the log stand above the one of this moment.
const ABOVE: usize = 4;
/// The keys and buttons that go back and forth.
pub const SKIP: Duration = Duration::from_secs(10);

/// What is only about this page.
pub struct RecordingsPage {
    pub search: Entity<Search>,
    note: Entity<Search>,
    edits_note: bool,
    rows: UniformListScrollHandle,
    /// The map has the place of the list too.
    pub is_large: bool,
    /// Why somebody died, instead of the playback.
    pub shows_deaths: bool,
    /// Whose skill the user wants to change, and its place on the bar. `None` if that is closed.
    pub wish: Option<(usize, usize)>,
    /// Without room for both, the recording is shown and not the list.
    pub shows_replay: bool,
    tab: Tab,
    lines: ListState,
    /// The recording that the lines belong to, and the one that was reached last.
    reached: (Option<PathBuf>, Option<usize>),
    shows_skills: bool,
    /// Where the time bar is on the screen.
    bar: Rc<Cell<Bounds<Pixels>>>,
}

/// Below the map, if there is no room beside it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Log,
    Party,
    Note,
}

impl RecordingsPage {
    pub fn new(cx: &mut Context<HubView>) -> Self {
        let search = cx.new(|cx| Search::new("search-recordings", "Map, bot or note", cx));
        cx.observe(&search, |this, search, cx| {
            this.hub.search_recordings(search.read(cx).text());
            cx.notify();
        })
        .detach();
        let note = cx.new(|cx| Search::new("note", "What was special about this run", cx));
        cx.observe(&note, |_, _, cx| cx.notify()).detach();
        Self {
            search,
            note,
            edits_note: false,
            rows: UniformListScrollHandle::new(),
            is_large: false,
            shows_deaths: false,
            wish: None,
            shows_replay: false,
            tab: Tab::Log,
            lines: ListState::new(0, ListAlignment::Top, px(200.)),
            reached: (None, None),
            shows_skills: false,
            bar: Rc::default(),
        }
    }
}

/// `26 Dec, 22:34`, in the time zone of this computer.
fn day_and_time(clock: u64, format: &str) -> String {
    let time = i64::try_from(clock).ok().map(Timestamp::from_millisecond);
    let Some(Ok(time)) = time else {
        return String::new();
    };
    time.to_zoned(TimeZone::system())
        .strftime(format)
        .to_string()
}

fn bytes(size: u64) -> String {
    match size {
        0..1_000_000 => format!("{} KB", size.div_ceil(1_000)),
        _ => format!("{:.1} MB", size as f64 / 1e6),
    }
}

fn end_color(end: &End) -> u32 {
    match end {
        End::Done => style::GREEN,
        End::Stopped => style::MUTED,
        End::Failed(_) => style::RED,
        End::CutOff => style::AMBER,
    }
}

impl HubView {
    /// Something that is pressed about the playback. The space bar still plays and pauses after a click.
    pub fn on_replay(
        cx: &Context<Self>,
        press: impl Fn(&mut Self) + 'static,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |this, event: &ClickEvent, window, cx| {
            press(this);
            if !event.is_keyboard() {
                window.focus(&this.focus, cx);
            }
            cx.notify();
        })
    }

    pub fn recordings_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        self.hub.draw_scene(Instant::now());
        let is_open = self.hub.recording().is_some();
        let is_recorded = self.hub.recorded_play().is_some();
        let both = self.is_wide && !(is_open && self.recordings.is_large);
        let shows_list = both || !is_open || !(self.is_wide || self.recordings.shows_replay);
        let shows_replay = is_open && (both || !shows_list);
        let has_live = is_recorded && !shows_replay;
        let beside = match (shows_replay, has_live) {
            (true, _) => Some(self.replay_pane(!both && self.is_wide, window, cx)),
            // What is recorded just now
            (false, true) => Some(self.run_map(cx)),
            (false, false) => None,
        };
        let list = shows_list.then(|| self.recordings_list(cx));
        let parts = div().flex_1().min_h_0().flex().gap(px(GAP));
        let parts = match (both, has_live) {
            (true, _) => parts
                .children(list.map(|list| list.flex_1()))
                .children(beside.map(|it| it.h_full().flex_none().w(relative(0.46)))),
            (false, true) => parts
                .flex_col()
                .children(beside.map(|it| it.flex_1().min_h_0()))
                .children(list.map(|list| list.flex_1().min_h_0())),
            _ => parts
                .children(list.map(|list| list.flex_1()))
                .children(beside.map(|it| it.flex_1().h_full())),
        };
        // A small window needs the room for the map
        let shows_head = shows_list || self.is_wide && !self.shows_deaths();
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .children(shows_head.then(|| self.recordings_head(cx)))
            .child(parts)
    }

    /// The search, and recording without a bot.
    fn recordings_head(&self, cx: &Context<Self>) -> Div {
        let (count, size) = self.hub.all_recordings();
        let title = div()
            .flex_none()
            .text_size(px(19.))
            .line_height(px(26.))
            .font_weight(FontWeight::SEMIBOLD)
            .child("Recordings");
        let runs = if count == 1 { "run" } else { "runs" };
        let search = div()
            .flex_1()
            .min_w(px(160.))
            .max_w(px(300.))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => this.recordings.search.update(cx, Search::clear),
                    "enter" => {
                        this.hub.close_recording_shown();
                        this.hub.open_next_recording(false);
                        this.show_replay();
                        window.focus(&this.focus, cx);
                    }
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .child(self.recordings.search.clone());
        let reload = button("read-recordings", "Reload", Look::Quiet, true)
            .tooltip(hint("Looks for recordings that were made since"))
            .on_click(Self::on_press(cx, Hub::read_recordings));
        let line = || {
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x_3()
                .gap_y_1p5()
        };
        let said = self.hub.said_about_recordings().map(|(is_problem, text)| {
            let color = if is_problem { style::RED } else { style::GREEN };
            div().w_full().text_color(rgb(color)).child(text.to_owned())
        });
        pane()
            .flex_none()
            .px_3()
            .py_2()
            .gap_2()
            .child(
                line()
                    .child(title)
                    .child(small(format!("{count} {runs}, {}", bytes(size))))
                    .child(div().flex_1())
                    .child(search)
                    .child(reload),
            )
            .child(line().children(self.record_play_line(cx)).children(said))
    }

    fn record_play_line(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        if let Some((name, time)) = self.hub.recorded_play() {
            let stop = button("stop-play", "Stop recording", Look::Main, time.is_some())
                .on_click(Self::on_press(cx, |hub| hub.stop_recording_play()));
            let text = match time {
                Some(time) => format!("Recording {name}, {}", clock(time)),
                None => format!("The recording of {name} begins..."),
            };
            let dot = div().size(px(9.)).rounded_full().bg(rgb(style::RED));
            let text = div().flex_1().min_w(px(180.)).child(text);
            let line = div().flex_none().child(dot);
            return vec![
                stop.into_any_element(),
                line.into_any_element(),
                text.into_any_element(),
            ];
        }
        let why_not = self.hub.why_not_record_play();
        let record = button("record-play", "Record", Look::Main, why_not.is_none())
            .aria_label("Record what I play, without a bot")
            .min_w(px(84.))
            .on_click(Self::on_press(cx, Hub::record_play));
        let mut all = vec![record.into_any_element()];
        let clients = self.hub.clients();
        if clients.len() > 1 {
            let selected = self.hub.client().map(|client| client.id);
            let clients = clients.iter().map(|client| {
                let id = client.id;
                let is_chosen = selected == Some(id);
                choice(
                    ("record-client", u64::from(id.0)),
                    client.name(),
                    is_chosen,
                    true,
                )
                .on_click(Self::on_press(cx, move |hub| hub.select_client(id)))
            });
            all.push(choices().children(clients).into_any_element());
        }
        let name = self.hub.client().map(|client| client.name());
        let text = match (why_not, name) {
            (Some(why), _) => why.to_owned(),
            (None, name) => format!(
                "Play {} yourself, without any bot. The file gets everything that is also recorded of a bot: places, foes, hits and skills.",
                name.unwrap_or_default()
            ),
        };
        all.push(small(text).flex_1().min_w(px(180.)).into_any_element());
        all
    }

    // The list

    fn recordings_list(&self, cx: &Context<Self>) -> Div {
        let count = self.hub.recordings().len();
        let rows = uniform_list(
            "recordings",
            count,
            cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                let all = this.hub.recordings();
                let shown = all.get(range).unwrap_or_default();
                let rows = shown.iter().map(|one| this.recording_row(one, cx));
                rows.collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.recordings.rows);
        let note = self.hub.recordings_note();
        pane()
            .h_full()
            .children((!self.is_narrow).then(|| self.columns_head(cx)))
            .children(note.map(|note| small(note).flex_none().px_2p5().py_2()))
            .child(rows.flex_1().min_h_0())
    }

    fn columns_head(&self, cx: &Context<Self>) -> Div {
        let (now, is_reversed) = self.hub.recordings_order();
        let names = [
            ("Day", Column::Day),
            ("Map", Column::Map),
            ("Bot", Column::Player),
            ("Length", Column::Length),
            ("Killed", Column::Killed),
            ("End", Column::End),
            ("Size", Column::Size),
        ];
        let heads = names.into_iter().filter(|(_, it)| self.has_column(*it));
        let heads = heads.map(|(name, column)| {
            let mark = match (now == column, is_reversed) {
                (false, _) => "",
                (true, false) => " ▾",
                (true, true) => " ▴",
            };
            let color = if now == column {
                style::TEXT
            } else {
                style::MUTED
            };
            let head = pressable(name, Role::Button)
                .aria_label(format!("Sort by {name}"))
                .h_full()
                .px_0()
                .flex()
                .items_center()
                .rounded_none()
                .border_color(gpui::transparent_black())
                .cursor_pointer()
                .text_color(rgb(color))
                .hover(|style| style.text_color(rgb(style::STRONG)))
                .child(format!("{name}{mark}"))
                .on_click(Self::on_press(cx, move |hub| hub.sort_recordings(column)));
            cell(column).h_full().child(head)
        });
        div()
            .flex_none()
            .h(px(32.))
            .px_2p5()
            .flex()
            .items_center()
            .gap_3()
            .border_b_1()
            .border_color(rgb(style::LINE))
            .children(heads)
    }

    /// Beside a recording there is no room for the least important one.
    fn has_column(&self, column: Column) -> bool {
        column != Column::Size || !self.is_wide || self.hub.recording().is_none()
    }

    fn recording_row(&self, one: &Summary, cx: &Context<Self>) -> Stateful<Div> {
        let is_selected = self.hub.recording().is_some_and(|it| it.path == one.path);
        let path = one.path.clone();
        let id = SharedString::from(format!("recording {}", one.name()));
        let map = match one.maps.len() {
            0 | 1 => one.title(),
            count => format!("{} and {} more", one.title(), count - 1),
        };
        let end = div()
            .truncate()
            .text_color(rgb(end_color(&one.end)))
            .child(one.end.label());
        let shown = row(id, is_selected)
            .aria_label(format!(
                "{map}, {}, {}",
                day_and_time(one.clock, "%-d %B %H:%M"),
                one.player()
            ))
            .w_full()
            .px_2p5()
            .on_click(Self::on_replay(cx, move |this| {
                this.hub.open_recording(&path);
                this.show_replay();
            }));
        let muted = |text: String| div().truncate().text_color(rgb(style::MUTED)).child(text);
        let day = day_and_time(one.clock, "%-d %b, %H:%M");
        let length = clock(one.length);
        if self.is_narrow {
            let line = || div().flex().gap_3();
            return shown.h(px(48.)).child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        line()
                            .child(div().flex_1().min_w_0().truncate().child(map))
                            .child(length),
                    )
                    .child(
                        line()
                            .child(muted(format!("{day}, {}", one.player())).flex_1().min_w_0())
                            .child(end),
                    ),
            );
        }
        let longest = self.hub.longest_recording().as_secs_f32().max(1.);
        let share = one.length.as_secs_f32() / longest;
        let bar = div().flex_1().h(px(6.)).child(
            div()
                .h_full()
                .min_w(px(2.))
                .w(relative(share))
                .bg(rgb(style::FIELD)),
        );
        let time = div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().flex_none().w(px(50.)).text_right().child(length))
            .child(bar);
        let cells = [
            (Column::Day, muted(day)),
            (Column::Map, div().truncate().child(map)),
            (Column::Player, muted(one.player().to_owned())),
            (Column::Length, time),
            (Column::Killed, div().child(one.killed.to_string())),
            (Column::End, end),
            (Column::Size, muted(bytes(one.size))),
        ];
        let cells = cells.into_iter().filter(|(it, _)| self.has_column(*it));
        shown
            .h(px(28.))
            .gap_3()
            .children(cells.map(|(column, content)| cell(column).child(content)))
    }

    /// Of what was just selected.
    fn show_replay(&mut self) {
        self.recordings.shows_replay = true;
        self.recordings.shows_deaths = false;
        self.recordings.wish = None;
        self.recordings.edits_note = false;
    }

    // Playing one back

    fn replay_pane(&mut self, is_large: bool, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let now = Instant::now();
        let is_playing = self.hub.playback().is_some_and(|it| it.is_playing(now));
        if is_playing {
            window.request_animation_frame();
        }
        let at = self.hub.playback().map_or(0, |it| it.at(now));
        let head = self.replay_head(now, cx);
        if self.shows_deaths() {
            let deaths = self.deaths_pane(cx);
            return div()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(GAP))
                .child(head)
                .child(deaths);
        }
        let replay = match self.hub.replay() {
            None => None,
            Some(Ok(replay)) => Some(replay.clone()),
            Some(Err(error)) => {
                let text = format!("This recording cannot be read: {error}");
                let text = div().p_3().text_color(rgb(style::RED)).child(text);
                return pane().gap(px(GAP)).child(head).child(text);
            }
        };
        self.follow_lines(replay.as_deref(), at);
        let map = self.replay_map(replay.as_deref(), now, cx);
        let controls = replay
            .as_deref()
            .map(|replay| self.controls(replay, now, cx));
        let middle = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(head)
            .child(
                pane()
                    .flex_1()
                    .min_h_0()
                    .child(map.flex_1().min_h_0())
                    .children(controls),
            );
        let column = || div().flex().gap(px(GAP));
        if is_large {
            let log = pane()
                .flex_1()
                .min_h_0()
                .child(
                    pane_head("Log")
                        .child(div().flex_1())
                        .child(self.skills_switch(cx)),
                )
                .child(self.replay_lines(cx));
            let side = column()
                .flex_col()
                .flex_none()
                .w(px(SIDE))
                .h_full()
                .child(
                    pane()
                        .flex_none()
                        .child(pane_head("Party"))
                        .child(self.party(now)),
                )
                .child(
                    pane()
                        .flex_none()
                        .child(pane_head("Note"))
                        .child(self.note(cx)),
                )
                .child(log);
            return column().child(middle).child(side);
        }
        let tabs = [
            ("replay-log", "Log", Tab::Log),
            ("replay-party", "Party", Tab::Party),
            ("replay-note", "Note", Tab::Note),
        ];
        let tabs = tabs.map(|(id, label, which)| {
            tab(id, label, self.recordings.tab == which)
                .on_click(Self::on_replay(cx, move |this| this.recordings.tab = which))
        });
        let shown = match self.recordings.tab {
            Tab::Log => self.replay_lines(cx),
            Tab::Party => self.party(now).into_any_element(),
            Tab::Note => self.note(cx).into_any_element(),
        };
        let is_log = self.recordings.tab == Tab::Log;
        let head = div()
            .flex_none()
            .px_1()
            .flex()
            .items_center()
            .border_b_1()
            .border_color(rgb(style::LINE))
            .children(tabs)
            .child(div().flex_1())
            .children(is_log.then(|| self.skills_switch(cx)));
        let below = pane().flex_none().h(relative(0.3)).child(head).child(shown);
        column().flex_col().child(middle).child(below)
    }

    fn replay_head(&self, now: Instant, cx: &Context<Self>) -> Div {
        let Some(one) = self.hub.recording() else {
            return pane();
        };
        let moment = self.hub.moment(now);
        let map = moment.as_ref().map(|(moment, _)| moment.seen.map);
        let title = map.map_or_else(|| one.title(), crate::replay::name_of);
        let title = div()
            .truncate()
            .text_size(px(19.))
            .line_height(px(26.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(title);
        let day = day_and_time(one.clock, "%A, %-d %B at %H:%M");
        let mode = if one.hard_mode {
            "hard mode"
        } else {
            "normal mode"
        };
        let about = small(format!("{day}, {}, {mode}", one.player()));
        let failed = match &one.end {
            End::Failed(why) => Some(why.clone()),
            End::CutOff => Some("The program was closed before the run had ended.".into()),
            End::Done | End::Stopped => None,
        };
        let failed = failed.map(|why| {
            let color = rgb(end_color(&one.end));
            div().text_xs().text_color(color).child(why)
        });
        let is_beside = self.is_wide && !self.recordings.is_large;
        let label = if is_beside {
            "Larger"
        } else {
            "Back to the list"
        };
        let size =
            button("replay-size", label, Look::Plain, true).on_click(Self::on_replay(cx, |this| {
                if this.is_wide {
                    this.recordings.is_large ^= true;
                }
                this.recordings.shows_replay = false;
                this.recordings.shows_deaths = false;
            }));
        let shows_deaths = self.shows_deaths();
        let which = (one.deaths > 0).then(|| self.replay_choices(one.deaths, cx));
        let team = shows_deaths.then(|| self.open_team_button(cx)).flatten();
        let path = one.path.clone();
        let file = button("show-file", "Show file", Look::Plain, true)
            .tooltip(hint("Opens the folder with this recording"))
            .on_click(move |_, _, cx| cx.reveal_path(&path));
        let line = div()
            .px_3()
            .pt_2()
            .pb_1p5()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w(px(200.))
                    .child(title)
                    .child(about)
                    .children(failed),
            )
            .children(which)
            .children(team)
            .children((!shows_deaths).then_some(file))
            .child(size);
        if shows_deaths {
            return pane().flex_none().child(line);
        }
        let mut numbers = Vec::new();
        match moment {
            Some((moment, _)) => {
                let seen = moment.seen;
                numbers.push((seen.killed().to_string(), "killed"));
                if let Some(vanquish) = seen.vanquish {
                    numbers.push((vanquish.left.to_string(), "left"));
                }
                if let Some(part) = seen.explored {
                    numbers.push((format!("{:.0}%", part * 100.), "map on compass"));
                }
            }
            None => numbers.push((one.killed.to_string(), "killed")),
        }
        numbers.push((one.deaths.to_string(), "deaths in all"));
        let numbers = numbers
            .into_iter()
            .map(|(count, about)| number(count, about));
        pane().flex_none().child(line).child(
            div()
                .flex()
                .border_t_1()
                .border_color(rgb(style::LINE))
                .children(numbers),
        )
    }

    /// The time bar, and the buttons below it.
    fn controls(&self, replay: &Replay, now: Instant, cx: &Context<Self>) -> Div {
        let Some(playback) = self.hub.playback() else {
            return div();
        };
        let (at, is_playing) = (playback.at(now), playback.is_playing(now));
        let label = if is_playing { "Pause" } else { "Play" };
        let play = button("play", label, Look::Main, true)
            .min_w(px(68.))
            .on_click(Self::on_replay(cx, |this| {
                this.hub.change_playback(|it, now| it.play_or_pause(now));
            }));
        let skip = |id, label: &'static str, is_back| {
            button(id, label, Look::Plain, true).on_click(Self::on_replay(cx, move |this| {
                this.hub
                    .change_playback(|it, now| it.skip(SKIP, is_back, now));
            }))
        };
        let speeds = SPEEDS.into_iter().map(|speed| {
            let is_chosen = playback.speed() == speed;
            choice(("speed", speed), format!("{speed}×"), is_chosen, true)
                .aria_label(format!("{speed} times as fast"))
                .px_2()
                .on_click(Self::on_replay(cx, move |this| {
                    this.hub.change_playback(|it, now| it.set_speed(speed, now));
                }))
        });
        let time = |t| clock(Duration::from_millis(t));
        let time = format!("{} of {}", time(at), time(replay.length()));
        div()
            .flex_none()
            .border_t_1()
            .border_color(rgb(style::LINE))
            .px_2p5()
            .py_2()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.time_bar(replay, at, cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1p5()
                    .child(play)
                    .child(skip("back", "−10 s", true))
                    .child(skip("ahead", "+10 s", false))
                    .child(div().flex_none().px_1().child(time))
                    .child(div().flex_1())
                    .child(choices().children(speeds)),
            )
    }

    /// Behind the time, how many foes were killed by then. Red lines are deaths in the party.
    fn time_bar(&self, replay: &Replay, at: u64, cx: &Context<Self>) -> Stateful<Div> {
        let length = replay.length().max(1);
        let part = move |t: u64| t as f32 / length as f32;
        let kills: Vec<f32> = replay.kills.iter().map(|t| part(*t)).collect();
        let deaths: Vec<f32> = replay.deaths.iter().map(|t| part(*t)).collect();
        let maps: Vec<f32> = replay
            .scenes
            .iter()
            .skip(1)
            .map(|it| part(it.from))
            .collect();
        let done = part(at);
        let bar = self.recordings.bar.clone();
        let drawn = canvas(
            move |bounds, _, _| bar.set(bounds),
            move |bounds, (), window, _| {
                let (wide, high) = (bounds.size.width, bounds.size.height);
                let at = |x: f32, y: f32| bounds.origin + point(wide * x, high * (1. - y));
                let count = kills.len().max(1) as f32;
                let steps = |to: f32| {
                    let mut path = PathBuilder::fill();
                    path.move_to(at(0., 0.));
                    let mut height = 0.;
                    for (place, x) in kills.iter().take_while(|x| **x <= to).enumerate() {
                        path.line_to(at(*x, height));
                        height = (place + 1) as f32 / count * 0.92;
                        path.line_to(at(*x, height));
                    }
                    path.line_to(at(to, height));
                    path.line_to(at(to, 0.));
                    path.close();
                    path.build().ok()
                };
                if let Some(path) = steps(1.) {
                    window.paint_path(path, rgba(style::MUTED << 8 | 0x38));
                }
                if let Some(path) = steps(done).filter(|_| done > 0.) {
                    window.paint_path(path, rgba(style::ACCENT << 8 | 0x70));
                }
                let mut line = |x: f32, from: f32, to: f32, color: u32, thick: f32| {
                    let mut path = PathBuilder::stroke(px(thick));
                    path.move_to(at(x, from));
                    path.line_to(at(x, to));
                    if let Ok(path) = path.build() {
                        window.paint_path(path, rgb(color));
                    }
                };
                maps.iter().for_each(|x| line(*x, 0., 1., style::FIELD, 1.));
                deaths
                    .iter()
                    .for_each(|x| line(*x, 0., 0.35, style::RED, 1.5));
                line(done, 0., 1., style::STRONG, 2.);
            },
        );
        let go = move |this: &mut Self, x: Pixels| {
            let bar = this.recordings.bar.get();
            let part = (x - bar.origin.x) / bar.size.width.max(px(1.));
            this.hub.change_playback(|it, now| {
                it.go_to((f64::from(part.clamp(0., 1.)) * length as f64) as u64, now);
            });
        };
        let seconds = at as f64 / 1_000.;
        div()
            .id("time")
            .role(Role::Slider)
            .aria_label("Time of the recording in seconds")
            .aria_numeric_value(seconds)
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(length as f64 / 1_000.)
            .w_full()
            .h(px(34.))
            .rounded(px(2.))
            .bg(rgb(style::MAP))
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    go(this, event.position.x);
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                if event.dragging() {
                    go(this, event.position.x);
                    cx.notify();
                }
            }))
            .child(drawn.size_full())
    }

    fn party(&self, now: Instant) -> Stateful<Div> {
        let members = self.hub.moment(now).map(|(moment, _)| moment.members);
        let members = members.unwrap_or_default();
        let none = members.is_empty().then(|| small("Nobody yet."));
        div()
            .id("party")
            .min_h_0()
            .p_2p5()
            .flex()
            .flex_wrap()
            .gap_x_4()
            .gap_y_1p5()
            .overflow_y_scroll()
            .children(none)
            .children(members.iter().map(member))
    }

    fn note(&self, cx: &Context<Self>) -> Div {
        let field = &self.recordings.note;
        let written = match self.recordings.edits_note {
            true => Some(field.read(cx).text().to_owned()),
            false => self.hub.note().map(str::to_owned),
        };
        let written = written.filter(|text| !text.is_empty());
        let has_note = written.is_some();
        let text = match written {
            Some(text) => div().child(text),
            None => small("No note yet."),
        };
        let edit =
            match self.recordings.edits_note {
                true => {
                    let line = div().flex().items_center().gap_1p5();
                    let save = button("save-note", "Save", Look::Main, true)
                        .on_click(cx.listener(|this, _, window, cx| this.save_note(window, cx)));
                    let cancel = button("cancel-note", "Cancel", Look::Plain, true).on_click(
                        Self::on_replay(cx, |this| this.recordings.edits_note = false),
                    );
                    let field = div()
                        .flex_1()
                        .min_w_0()
                        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                            match event.keystroke.key.as_str() {
                                "enter" => this.save_note(window, cx),
                                "escape" => {
                                    this.recordings.edits_note = false;
                                    window.focus(&this.focus, cx);
                                }
                                _ => return,
                            }
                            cx.stop_propagation();
                            cx.notify();
                        }))
                        .child(field.clone());
                    line.child(field).child(save).child(cancel)
                }
                false => {
                    let label = if has_note { "Change" } else { "Write a note" };
                    let change = button("change-note", label, Look::Plain, true).on_click(
                        cx.listener(|this, _, window, cx| {
                            let text = this.hub.note().unwrap_or_default().to_owned();
                            let field = this.recordings.note.clone();
                            field.update(cx, |field, cx| field.set(&text, cx));
                            this.recordings.edits_note = true;
                            window.focus(&field.read(cx).focus.clone(), cx);
                            cx.notify();
                        }),
                    );
                    div().flex().child(change)
                }
            };
        div()
            .p_2p5()
            .flex()
            .flex_col()
            .gap_2()
            .child(text)
            .child(edit)
    }

    fn save_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.recordings.note.read(cx).text().to_owned();
        self.hub.write_note(&text);
        self.recordings.edits_note = false;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn skills_switch(&self, cx: &Context<Self>) -> Stateful<Div> {
        named_switch("replay-skills", "Skills", self.recordings.shows_skills).on_click(
            Self::on_replay(cx, |this| {
                this.recordings.shows_skills ^= true;
                this.recordings.lines.remeasure();
                this.recordings.reached.1 = None;
            }),
        )
    }

    /// Keeps the line of this moment in sight.
    fn follow_lines(&mut self, replay: Option<&Replay>, at: u64) {
        let page = &mut self.recordings;
        let path = replay.map(|it| it.summary.path.clone());
        if page.reached.0 != path {
            page.lines.reset(replay.map_or(0, |it| it.lines.len()));
            page.reached = (path, None);
        }
        let Some(replay) = replay else { return };
        let line = replay.line_at(at, page.shows_skills);
        if line != page.reached.1 {
            page.reached.1 = line;
            // How high the lines in between are is not known if they were never on the screen, so it counts them
            let item_ix = line.map_or(0, |it| replay.line_above(it, ABOVE, page.shows_skills));
            page.lines.scroll_to(ListOffset {
                item_ix,
                offset_in_item: px(0.),
            });
        }
    }

    fn replay_lines(&self, cx: &Context<Self>) -> AnyElement {
        let lines = list(
            self.recordings.lines.clone(),
            cx.processor(|this, place: usize, _, cx| {
                let Some(Ok(replay)) = this.hub.replay() else {
                    return div().into_any_element();
                };
                let is_shown = |line: &&Line| this.recordings.shows_skills || !is_skill(line);
                let Some(line) = replay.lines.get(place).filter(is_shown) else {
                    return div().into_any_element();
                };
                let t = line.at.as_millis() as u64;
                let is_now = this.recordings.reached.1 == Some(place);
                div()
                    .id(("line", place))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(style::RAISED)))
                    .when(is_now, |line| line.bg(rgb(style::CHOSEN)))
                    .child(log_line(line))
                    .on_click(Self::on_replay(cx, move |this| {
                        this.hub.change_playback(|it, now| it.go_to(t, now));
                    }))
                    .into_any_element()
            }),
        );
        div()
            .flex_1()
            .min_h_0()
            .py_1()
            .child(lines.size_full())
            .into_any_element()
    }

    /// Not for one in which nobody died.
    pub fn shows_deaths(&self) -> bool {
        let has_any = self.hub.recording().is_some_and(|one| one.deaths > 0);
        self.recordings.shows_deaths && has_any
    }

    /// Only if no field and no button has the focus: those have the keys for themselves.
    pub fn replay_key(&mut self, key: &str, window: &Window) -> bool {
        let is_free = self.focus.is_focused(window);
        match key {
            "space" if is_free && self.shows_deaths() => {
                self.hub.play_story();
                self.recordings.shows_deaths = false;
            }
            "left" | "right" | "up" | "down" if is_free && self.shows_deaths() => {
                self.next_death(matches!(key, "left" | "up"));
            }
            "escape" if self.shows_deaths() => self.recordings.shows_deaths = false,
            "space" if is_free => self.hub.change_playback(|it, now| it.play_or_pause(now)),
            "left" | "right" if is_free => {
                let is_back = key == "left";
                self.hub
                    .change_playback(|it, now| it.skip(SKIP, is_back, now));
            }
            "up" | "down" if is_free => {
                self.hub.open_next_recording(key == "up");
                self.recordings.edits_note = false;
                let path = self.hub.recording().map(|one| one.path.clone());
                let all = self.hub.recordings();
                if let Some(place) = all.iter().position(|one| Some(&one.path) == path.as_ref()) {
                    let strategy = gpui::ScrollStrategy::Nearest;
                    self.recordings.rows.scroll_to_item(place, strategy);
                }
            }
            "escape" if self.recordings.is_large || self.recordings.shows_replay => {
                self.recordings.is_large = false;
                self.recordings.shows_replay = false;
            }
            _ => return false,
        }
        true
    }
}

fn cell(column: Column) -> Div {
    let cell = div().flex_none().overflow_hidden();
    match column {
        Column::Day => cell.w(px(98.)),
        Column::Map => cell
            .flex_grow(3.)
            .flex_shrink(1.)
            .flex_basis(px(80.))
            .min_w_0(),
        Column::Player => cell
            .flex_grow(2.)
            .flex_shrink(1.)
            .flex_basis(px(70.))
            .min_w_0(),
        Column::Length => cell.w(px(112.)),
        Column::Killed => cell.w(px(44.)).flex().justify_end(),
        Column::End => cell.w(px(56.)),
        Column::Size => cell.w(px(66.)).flex().justify_end(),
    }
}

/// Health above energy, as in the game.
fn member(member: &MemberNow) -> Div {
    let bar = |percent: u8, color: u32| {
        let part = f32::from(percent.min(100)) / 100.;
        div()
            .h(px(5.))
            .w_full()
            .bg(rgb(style::MAP))
            .child(div().h_full().w(relative(part)).bg(rgb(color)))
    };
    let health = if member.is_dead { 0 } else { member.health };
    let text = match member.is_dead {
        true => "dead".to_owned(),
        false => format!("{health}%"),
    };
    let color = if member.is_dead {
        style::RED
    } else {
        style::MUTED
    };
    div()
        .flex_1()
        .min_w(px(120.))
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(member.name.clone()),
                )
                .child(div().text_color(rgb(color)).child(text)),
        )
        .child(bar(health, style::GREEN))
        .children(member.energy.map(|energy| bar(energy, style::BLUE)))
}
