//! Shows the [`Hub`] and passes on what is pressed. Decides nothing itself.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use async_channel::Receiver;
use gpui::{
    AnyElement, App, Context, Div, FocusHandle, FollowMode, KeyBinding, KeyDownEvent,
    ListAlignment, ListState, Role, ScrollHandle, Stateful, Window, actions, div, list, prelude::*,
    px, rgb,
};
use gw_core::{ClientId, Level};
use gw_json::Mistake;
use gw_json::teams::Teams;

use crate::bots::{BotFile, BotState};
use crate::hub::{Client, Hub};
use crate::log::{Line, clock};
use crate::settings::{DistrictChoice, GameChoice, ModeChoice};
use crate::style::{self, Look, button, heading, pressable, row};
use crate::worker::Message;

actions!(rust4gw, [FocusNext, FocusPrevious]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrevious, None),
    ]);
}

/// How often the simulated game is looked at for clients that came or went.
const LOOK_AGAIN: Duration = Duration::from_secs(2);
/// A bot that does not stop does not keep the window open longer than this.
const LAST_WAIT: Duration = Duration::from_secs(3);

pub struct HubView {
    hub: Hub,
    focus: FocusHandle,
    left: ScrollHandle,
    /// The place of each bot in the scrolled list on the left, to show the one that has the focus.
    bot_rows: Vec<(usize, FocusHandle)>,
    bot_focus: HashMap<PathBuf, FocusHandle>,
    log: LogList,
    show_debug: bool,
    show_settings: bool,
    is_closing: bool,
}

/// What the list element knows about the log.
struct LogList {
    state: ListState,
    client: Option<ClientId>,
    /// Lines the log has had so far, and how many of them were dropped.
    seen: (usize, usize),
}

impl HubView {
    pub fn new(
        hub: Hub,
        messages: Receiver<Message>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.spawn(async move |this, cx| {
            while let Ok(message) = messages.recv().await {
                let shown = this.update(cx, |this, cx| {
                    this.hub.receive(message);
                    // All that is there already, to draw only once
                    while let Ok(message) = messages.try_recv() {
                        this.hub.receive(message);
                    }
                    cx.notify();
                });
                if shown.is_err() {
                    return;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK_AGAIN).await;
                if this.update(cx, |this, _| this.hub.tick()).is_err() {
                    return;
                }
            }
        })
        .detach();

        let view = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            view.update(cx, |this, cx| this.should_close(cx))
                .unwrap_or(true)
        });

        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            hub,
            focus,
            left: ScrollHandle::new(),
            bot_rows: Vec::new(),
            bot_focus: HashMap::new(),
            log: LogList {
                state: ListState::new(0, ListAlignment::Top, px(200.)),
                client: None,
                seen: (0, 0),
            },
            show_debug: false,
            show_settings: false,
            is_closing: false,
        }
    }

    /// Stops the bots first, so that none ends in the middle of a command. A second try closes at once.
    fn should_close(&mut self, cx: &mut Context<Self>) -> bool {
        if self.is_closing || !self.hub.is_anything_running() {
            return true;
        }
        self.is_closing = true;
        self.hub.stop_all();
        cx.notify();
        cx.spawn(async move |this, cx| {
            const STEP: Duration = Duration::from_millis(50);
            let mut waited = Duration::ZERO;
            while waited < LAST_WAIT
                && this
                    .read_with(cx, |this, _| this.hub.is_anything_running())
                    .unwrap_or(false)
            {
                cx.background_executor().timer(STEP).await;
                waited += STEP;
            }
            cx.update(|cx| cx.quit());
        })
        .detach();
        false
    }

    fn move_focus(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if forward {
            window.focus_next(cx);
        } else {
            window.focus_prev(cx);
        }
        let focused = |(_, handle): &&(usize, FocusHandle)| handle.is_focused(window);
        if let Some((index, _)) = self.bot_rows.iter().find(focused) {
            self.left.scroll_to_item(*index);
        }
        cx.notify();
    }

    /// Something that is pressed and changes the hub.
    fn on_press(
        cx: &Context<Self>,
        press: impl Fn(&mut Hub) + 'static,
    ) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |this, _, _, cx| {
            press(&mut this.hub);
            cx.notify();
        })
    }

    // The left side: which game, its clients, and the bots

    fn left_side(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let game = self.hub.game_choice();
        let game_button = |id, label, choice| {
            let look = if game == choice {
                Look::On
            } else {
                Look::Plain
            };
            let enabled = game == choice || self.hub.can_choose_game();
            button(id, label, look, enabled)
                .flex_1()
                .aria_selected(game == choice)
                .on_click(Self::on_press(cx, move |hub| hub.choose_game(choice)))
        };
        let games = div()
            .flex_none()
            .p_2()
            .flex()
            .gap_1()
            .border_b_1()
            .border_color(rgb(style::LINE))
            .child(game_button(
                "simulated",
                "Simulated game",
                GameChoice::Simulated,
            ))
            .child(game_button("real", "Guild Wars", GameChoice::Real));

        let mut rows: Vec<AnyElement> = Vec::new();
        let look = button("look", "Look", Look::Plain, true)
            .on_click(Self::on_press(cx, Hub::look_for_clients));
        rows.push(section("Game clients", look).into_any_element());
        let selected = self.hub.client().map(|client| client.id);
        for client in self.hub.clients() {
            let id = client.id;
            rows.push(
                row(("client", u64::from(id.0)), selected == Some(id))
                    .child(div().flex_1().min_w_0().truncate().child(client.name()))
                    .child(style::status(&client.status()))
                    .on_click(Self::on_press(cx, move |hub| hub.select_client(id)))
                    .into_any_element(),
            );
        }
        rows.extend(self.hub.clients_note().map(note));

        let read = button("read", "Read again", Look::Plain, true)
            .on_click(Self::on_press(cx, Hub::read_bots));
        rows.push(section("Bots", read).into_any_element());
        self.bot_rows.clear();
        let mut category = None;
        let selected = self.hub.bot().map(|bot| &bot.path);
        for (index, bot) in self.hub.bots().iter().enumerate() {
            if category != Some(&bot.category) {
                category = Some(&bot.category);
                rows.push(
                    heading(bot.category.clone())
                        .px_4()
                        .pt_2()
                        .pb_1()
                        .into_any_element(),
                );
            }
            let focus = self.bot_focus.entry(bot.path.clone());
            let focus = focus.or_insert_with(|| cx.focus_handle().tab_index(0).tab_stop(true));
            self.bot_rows.push((rows.len(), focus.clone()));
            let path = bot.path.clone();
            rows.push(
                row(("bot", index), selected == Some(&bot.path))
                    .track_focus(focus)
                    .child(div().flex_1().min_w_0().truncate().child(bot.name.clone()))
                    .children(style::bot_label(bot.state).map(|(label, color)| {
                        div()
                            .flex_none()
                            .text_xs()
                            .text_color(rgb(color))
                            .child(label)
                    }))
                    .on_click(Self::on_press(cx, move |hub| hub.select_bot(&path)))
                    .into_any_element(),
            );
        }
        rows.extend(self.hub.bots_note().map(note));

        div()
            .flex_none()
            .w(px(290.))
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(style::PANEL))
            .border_r_1()
            .border_color(rgb(style::LINE))
            .child(games)
            .child(
                div()
                    .id("left")
                    .flex_1()
                    .min_h_0()
                    .pb_2()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .track_scroll(&self.left)
                    .children(rows),
            )
    }

    // The right side: the selected client, the selected bot, and the log

    fn client_header(&self, cx: &Context<Self>) -> Div {
        let client = self.hub.client();
        let can = |ask: fn(&Client) -> bool| client.is_some_and(ask);
        let why_not = self.hub.why_not_start();
        // While a bot runs, the status says it already
        let reason = why_not.filter(|_| !can(Client::is_running));

        let start = button("start", "Start", Look::Main, why_not.is_none())
            .on_click(Self::on_press(cx, Hub::start));
        let take_over = match can(Client::can_release) {
            true => button("take-over", "Continue bot", Look::Main, true)
                .on_click(Self::on_press(cx, |hub| hub.release())),
            false => {
                let enabled = can(Client::can_take_over);
                button("take-over", "Take over", Look::Plain, enabled)
                    .on_click(Self::on_press(cx, |hub| hub.take_over()))
            }
        };
        let stop = button("stop", "Stop", Look::Plain, can(Client::can_stop))
            .on_click(Self::on_press(cx, |hub| hub.stop()));
        let remove = self.hub.can_remove().then(|| {
            button("remove", "Remove from list", Look::Plain, true)
                .on_click(Self::on_press(cx, Hub::remove_client))
        });

        // Said in words too, as the colour of a button that is on is easy to miss
        let repeats = self.hub.repeats();
        let label = if repeats { "Repeat: on" } else { "Repeat: off" };
        let repeat =
            switch("repeat", label, repeats).on_click(Self::on_press(cx, Hub::switch_repeat));
        let last = self.hub.can_end_after_run().then(|| {
            let is_last = can(Client::is_last_run);
            let label = match is_last {
                true => "Stops after this run",
                false => "Stop after this run",
            };
            switch("last", label, is_last).on_click(Self::on_press(cx, Hub::switch_last_run))
        });
        let settings = switch("settings", "Settings", self.show_settings).on_click(cx.listener(
            |this, _, _, cx| {
                this.show_settings = !this.show_settings;
                cx.notify();
            },
        ));

        let name = client.map_or_else(|| "No game client".into(), Client::name);
        let details = client.map(Client::details);
        panel()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_lg()
                            .text_color(rgb(style::STRONG))
                            .child(name),
                    )
                    .children(client.map(|client| style::status(&client.status()))),
            )
            .children(details.map(|details| div().text_color(rgb(style::MUTED)).child(details)))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(start)
                    .child(take_over)
                    .child(stop)
                    .child(repeat)
                    .child(settings)
                    // At the end, so that the others stay where they are
                    .children(last)
                    .children(remove)
                    .children(reason.map(|why| div().text_color(rgb(style::MUTED)).child(why))),
            )
    }

    fn settings_panel(&self, cx: &Context<Self>) -> Div {
        let modes = [(ModeChoice::Normal, "Normal"), (ModeChoice::Hard, "Hard")];
        let modes = modes.into_iter().map(|(mode, label)| {
            switch(label, label, self.hub.mode() == mode)
                .on_click(Self::on_press(cx, move |hub| hub.choose_mode(mode)))
        });
        let districts = DistrictChoice::ALL.into_iter().map(|(district, label)| {
            switch(label, label, self.hub.district() == district)
                .on_click(Self::on_press(cx, move |hub| hub.choose_district(district)))
        });
        let allowed = self.hub.allowed();
        let uses = [
            switch("conset", "Consets, in hard mode", allowed.conset)
                .on_click(Self::on_press(cx, |hub| {
                    hub.change_allowed(|allowed| allowed.conset = !allowed.conset)
                })),
            switch("stone", "Summoning stones", allowed.summoning_stone).on_click(Self::on_press(
                cx,
                |hub| {
                    hub.change_allowed(|allowed| allowed.summoning_stone = !allowed.summoning_stone)
                },
            )),
            switch("other", "Food and others", allowed.other).on_click(Self::on_press(cx, |hub| {
                hub.change_allowed(|allowed| allowed.other = !allowed.other)
            })),
        ];
        let choices = || div().flex().flex_wrap().gap_1();
        panel()
            .flex()
            .flex_col()
            .gap_2()
            .child(heading("For the next run"))
            .child("Mode, if the bot leaves it open")
            .child(choices().children(modes))
            .child("District")
            .child(choices().children(districts))
            .child("Bots may use")
            .child(choices().children(uses))
    }

    /// Steps of the selected campaign, and the user's team for a bot that brings it.
    fn bot_extras(&self, bot: &BotFile, cx: &Context<Self>) -> Option<impl IntoElement> {
        if !bot.has_own_team && bot.campaign.is_none() {
            return None;
        }
        let mut lines: Vec<AnyElement> = Vec::new();
        if bot.has_own_team {
            lines.push(heading("Your teams, from conf/teams.json").into_any_element());
            let teams = team_lines(self.hub.teams());
            lines.extend(
                teams
                    .into_iter()
                    .map(|line| div().child(line).into_any_element()),
            );
        }
        if bot.campaign.is_some() {
            let can_change = self.hub.can_change_progress();
            let label = match self.hub.asks_to_clear() {
                true => "Press again to clear",
                false => "Clear checkmarks",
            };
            let clear = button("clear", label, Look::Plain, can_change)
                .on_click(Self::on_press(cx, Hub::clear_checkmarks));
            let title = heading("Steps. Press one to go on with it").flex_1();
            let title = div().mt_1().flex().items_center().child(title).child(clear);
            lines.push(title.into_any_element());
            let problem = self.hub.progress_problem();
            lines.extend(problem.map(|problem| {
                let problem = div().text_color(rgb(style::RED)).child(problem.to_owned());
                problem.into_any_element()
            }));
        }
        let steps = self.hub.steps().into_iter().enumerate();
        lines.extend(steps.map(|(place, step)| {
            let state = match (step.is_next, step.is_done) {
                (true, true) => "Done, next",
                (true, false) => "Next",
                (false, true) => "Done",
                (false, false) => "",
            };
            let index = step.index;
            row(("step", place), step.is_next)
                .child(div().flex_1().min_w_0().truncate().child(step.label))
                .child(div().flex_none().text_xs().child(state))
                .on_click(Self::on_press(cx, move |hub| hub.go_on_with(index)))
                .into_any_element()
        }));
        let extras = panel()
            .id("bot-extras")
            .max_h(px(260.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1()
            .children(lines);
        Some(extras)
    }

    fn log_panel(&mut self, cx: &mut Context<Self>) -> Div {
        self.log.follow(self.hub.client());
        let label = match self.show_debug {
            true => "Hide details",
            false => "Show details",
        };
        let debug =
            button("debug", label, Look::Plain, true).on_click(cx.listener(|this, _, _, cx| {
                this.show_debug = !this.show_debug;
                this.log.state.remeasure();
                cx.notify();
            }));
        let is_empty = self.hub.client().is_none_or(|client| client.log.is_empty());
        let lines = list(
            self.log.state.clone(),
            cx.processor(|this, index, _, _| {
                let line = this.hub.client().and_then(|client| client.log.get(index));
                // Left out ones have no height
                line.filter(|line| this.show_debug || line.level > Level::Debug)
                    .map_or_else(div, log_line)
                    .into_any_element()
            }),
        );
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                section("Log", debug)
                    .border_t_0()
                    .border_b_1()
                    .mt_0()
                    .py_1(),
            )
            .child(
                pressable("log", Role::Log)
                    .aria_label("Log")
                    .border_color(rgb(style::BACK))
                    .flex_1()
                    .min_h_0()
                    .py_1()
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                        let state = &this.log.state;
                        let page = state.viewport_bounds().size.height * 0.9;
                        match event.keystroke.key.as_str() {
                            "up" => state.scroll_by(px(-40.)),
                            "down" => state.scroll_by(px(40.)),
                            "pageup" => state.scroll_by(-page),
                            "pagedown" => state.scroll_by(page),
                            "home" => state.scroll_to(Default::default()),
                            "end" => state.set_follow_mode(FollowMode::Tail),
                            _ => return,
                        }
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .child(match is_empty {
                        true => note("Nothing yet.".into()),
                        false => lines.size_full().into_any_element(),
                    }),
            )
    }
}

impl LogList {
    /// Adds the new lines and takes out the dropped ones. The list stays at its end, unless the user has scrolled up.
    fn follow(&mut self, client: Option<&Client>) {
        let id = client.map(|client| client.id);
        let (len, dropped) =
            client.map_or((0, 0), |client| (client.log.len(), client.log.dropped()));
        let seen = (len + dropped, dropped);
        if id != self.client {
            self.state.reset(len);
            self.state.set_follow_mode(FollowMode::Tail);
        } else if seen != self.seen {
            let gone = (dropped - self.seen.1).min(self.state.item_count());
            self.state.splice(0..gone, 0);
            let end = self.state.item_count();
            self.state.splice(end..end, len - end);
        }
        self.client = id;
        self.seen = seen;
    }
}

impl Render for HubView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let closing = self
            .is_closing
            .then_some("Stopping the bots before the window closes.");
        let problem = closing.or(self.hub.settings_problem()).map(|problem| {
            panel()
                .text_color(rgb(style::AMBER))
                .child(problem.to_owned())
        });
        div()
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &FocusNext, window, cx| {
                this.move_focus(true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &FocusPrevious, window, cx| {
                this.move_focus(false, window, cx);
            }))
            .size_full()
            .flex()
            .bg(rgb(style::BACK))
            .text_color(rgb(style::TEXT))
            .text_sm()
            .child(self.left_side(cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .children(problem)
                    .child(self.client_header(cx))
                    .children(self.show_settings.then(|| self.settings_panel(cx)))
                    .children(self.hub.bot().map(bot_panel))
                    .children(self.hub.bot().and_then(|bot| self.bot_extras(bot, cx)))
                    .child(self.log_panel(cx)),
            )
    }
}

/// A button for something that is on or off.
fn switch(id: &'static str, label: &'static str, is_on: bool) -> Stateful<Div> {
    let look = if is_on { Look::On } else { Look::Plain };
    button(id, label, look, true).aria_selected(is_on)
}

fn panel() -> Div {
    div()
        .flex_none()
        .px_4()
        .py_3()
        .border_b_1()
        .border_color(rgb(style::LINE))
}

/// The line above a list, with a button.
fn section(title: &'static str, button: impl IntoElement) -> Div {
    div()
        .flex_none()
        .mt_2()
        .px_4()
        .py_1()
        .flex()
        .items_center()
        .justify_between()
        .border_color(rgb(style::LINE))
        .child(div().text_color(rgb(style::STRONG)).child(title))
        .child(button)
}

fn note(text: String) -> AnyElement {
    div()
        .flex_none()
        .px_4()
        .py_1()
        .text_color(rgb(style::MUTED))
        .child(text)
        .into_any_element()
}

fn bot_panel(bot: &BotFile) -> impl IntoElement {
    let mut facts = vec![bot.category.clone()];
    facts.extend(bot.start.as_ref().map(|start| format!("starts in {start}")));
    let minutes = bot.duration.map(|duration| duration.as_secs() / 60);
    let steps = bot.campaign.as_ref().map(|campaign| campaign.steps.len());
    facts.extend(steps.map(|steps| format!("{steps} steps")));
    facts.extend(minutes.map(|minutes| format!("about {minutes} min")));
    let reason = match bot.state {
        BotState::Ready => None,
        BotState::NotBuiltYet => Some("Not built yet, so it cannot be started:"),
        BotState::Python => Some("Python bots need the program gw-python next to this one"),
        BotState::Mistakes => Some("Mistakes in the file, to be corrected first:"),
    };
    panel()
        .id("bot-details")
        .max_h(px(260.))
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .flex()
                .items_baseline()
                .gap_3()
                .child(div().text_color(rgb(style::STRONG)).child(bot.name.clone()))
                .child(heading(facts.join("  |  "))),
        )
        .children(bot.description.clone())
        .children(reason.map(|reason| {
            let color = match bot.state {
                BotState::Mistakes => style::RED,
                _ => style::AMBER,
            };
            div().mt_1().text_color(rgb(color)).child(reason)
        }))
        .children(bot.problems.iter().map(|one| {
            let file = one.file.file_name().filter(|_| bot.campaign.is_some());
            problem(one, file.map(|name| name.to_string_lossy().into_owned()))
        }))
        .when(bot.state != BotState::Ready, |this| {
            this.child(heading(bot.path.display().to_string()).mt_1())
        })
}

/// One line for each team of the user that has somebody in it.
fn team_lines(teams: &Teams) -> Vec<String> {
    let lines = [4, 6, 8].into_iter().filter_map(|size| {
        let team = teams.team(size)?;
        let names = team.heroes().iter().map(|hero| hero.name.as_str());
        let names: Vec<_> = names.filter(|name| !name.is_empty()).collect();
        (!names.is_empty()).then(|| format!("For {size}: {}", names.join(", ")))
    });
    let lines: Vec<_> = lines.collect();
    match lines.is_empty() {
        true => vec!["None yet: the party stays as it is".into()],
        false => lines,
    }
}

/// The file is named where there are several.
fn problem(problem: &Mistake, file: Option<String>) -> Div {
    let line = problem.line.map(|line| format!("Line {line}"));
    div()
        .flex()
        .gap_2()
        .child(
            div()
                .flex_none()
                .w(px(56.))
                .text_color(rgb(style::MUTED))
                .children(line),
        )
        .children(file.map(|file| div().flex_none().child(file)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(match problem.place.as_str() {
                    "" => problem.reason.clone(),
                    place => format!("{place}: {}", problem.reason),
                }),
        )
}

fn log_line(line: &Line) -> Div {
    let (word, color) = style::level(line.level);
    div()
        .w_full()
        .px_4()
        .py_0p5()
        .flex()
        .gap_2()
        .text_color(rgb(color))
        .child(
            div()
                .flex_none()
                .w(px(56.))
                .text_color(rgb(style::MUTED))
                .child(clock(line.at)),
        )
        .children((!word.is_empty()).then(|| div().flex_none().child(word)))
        .child(div().flex_1().min_w_0().child(line.text.clone()))
}
