//! The selected bot or its run at a glance: the head with the buttons, the map and the log, and the panes on the right.

use gpui::{AnyElement, ClipboardItem, Context, Div, Stateful, Window, div, prelude::*, px, rgb};
use gw_data::maps;

use crate::builds;
use crate::hub::{Client, Hub, StepRow};
use crate::log::clock;
use crate::settings::ModeChoice;
use crate::steps::State;
use crate::style::{
    self, GAP, Look, button, check, hint, named_switch, number, pane, pane_head, small,
};
use crate::view::{HubView, Page};

/// The panes on the right.
const SIDE: f32 = 272.;
/// Lower windows show less of the map.
const LOW: f32 = 640.;

impl HubView {
    /// The run of the selected client is shown, and not the bot that was selected in the list.
    pub fn shows_run(&self) -> bool {
        let client = self.hub.client();
        let has_run = client.is_some_and(|client| client.is_running() || client.has_played());
        has_run && !self.looks_at_bot
    }

    // The head

    pub fn head(&self, cx: &Context<Self>) -> Div {
        let client = self.hub.client();
        let shows_run = self.shows_run();
        let (title, about) = match client.filter(|_| shows_run) {
            Some(client) => {
                let map = client.map.seen.as_ref().map(|seen| seen.map);
                (client.played_bot(), map.and_then(maps::display_name))
            }
            None => match self.hub.bot() {
                Some(bot) => (bot.name.clone(), None),
                None => ("Choose a bot in the list".into(), None),
            },
        };
        let to_run = client
            .filter(|client| client.is_running() && !shows_run)
            .map(|client| {
                let label = format!("Show {}", client.played_bot());
                button("show-run", label, Look::Quiet, true)
                    .on_click(Self::on_view(cx, |this| this.looks_at_bot = false))
            });
        let status = client.map(|client| {
            div()
                .flex_none()
                .max_w(px(280.))
                .flex()
                .items_center()
                .gap_2()
                .child(small(client.name()).min_w_0().truncate())
                .child(style::status(&client.status()))
        });
        let name = div()
            .min_w_0()
            .truncate()
            .text_size(px(19.))
            .line_height(px(26.))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .child(title);
        let line = div()
            .px_3()
            .pt_2()
            .pb_1p5()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x_3()
            .child(name)
            .children(about.map(small))
            .child(div().flex_1())
            .children(to_run)
            .children(status);
        let progress = client
            .filter(|_| shows_run)
            .and_then(Client::progress)
            .unwrap_or(0.);
        pane()
            .flex_none()
            .child(line)
            .children(self.numbers(shows_run))
            .child(style::progress(progress))
            .child(self.buttons(cx))
    }

    /// What is asked for most often, in large numbers.
    fn numbers(&self, shows_run: bool) -> Option<Div> {
        let mut all = Vec::new();
        if let Some(client) = self.hub.client().filter(|_| shows_run) {
            if let Some(seen) = &client.map.seen {
                all.push((seen.killed().to_string(), "killed".to_owned()));
                all.extend(
                    seen.vanquish
                        .map(|it| (it.left.to_string(), "left".to_owned())),
                );
                let share = seen.explored.map(|part| format!("{:.0}%", part * 100.));
                all.extend(share.map(|share| (share, "map on compass".to_owned())));
            }
            let time = client.time().map(clock);
            all.extend(time.map(|time| (time, "this run".to_owned())));
        } else {
            let bot = self.hub.bot()?;
            let time = bot.duration.map(|time| (clock(time), "a run".to_owned()));
            all.extend(time);
            let steps = self.hub.walk().map(|walk| walk.rows().len());
            let steps = steps.or(bot.campaign.as_ref().map(|_| self.hub.steps().len()));
            let steps = steps.filter(|steps| *steps > 0);
            all.extend(steps.map(|steps| (steps.to_string(), "steps".to_owned())));
            if let Some(start) = &bot.start {
                all.push((start.clone(), "starts here".to_owned()));
            }
        }
        let line = div().flex().border_t_1().border_color(rgb(style::LINE));
        (!all.is_empty()).then(|| line.children(all.into_iter().map(|(a, b)| number(a, b))))
    }

    fn buttons(&self, cx: &Context<Self>) -> Div {
        let client = self.hub.client();
        let can = |ask: fn(&Client) -> bool| client.is_some_and(ask);
        let why_not = self.hub.why_not_start();

        // All three stay where they are, so that a second click never hits another one
        let start = button("start", "Start", Look::Main, why_not.is_none())
            .min_w(px(84.))
            .on_click(Self::on_view(cx, Self::start));
        let take_over = match can(Client::can_release) {
            true => button("take-over", "Continue bot", Look::Main, true)
                .on_click(Self::on_press(cx, |hub| hub.release())),
            false => {
                let enabled = can(Client::can_take_over);
                button("take-over", "Take over", Look::Plain, enabled)
                    .tooltip(hint(
                        "The bot waits while you play yourself, until you let it continue",
                    ))
                    .on_click(Self::on_press(cx, |hub| hub.take_over()))
            }
        }
        .min_w(px(104.));
        let can_stop = can(Client::can_stop);
        let stop = button("stop", "Stop", Look::Plain, can_stop)
            .min_w(px(64.))
            .when(can_stop, |this| this.text_color(rgb(style::RED)))
            .on_click(Self::on_press(cx, |hub| hub.stop()));
        let last = self.hub.can_end_after_run().then(|| {
            let is_last = can(Client::is_last_run);
            let label = match is_last {
                true => "Stops after this run",
                false => "Stop after this run",
            };
            button("last", label, Look::Plain, true)
                .aria_selected(is_last)
                .when(is_last, |this| this.text_color(rgb(style::ACCENT)))
                .on_click(Self::on_press(cx, Hub::switch_last_run))
        });
        let remove = self.hub.can_remove().then(|| {
            button("remove", "Remove from list", Look::Plain, true)
                .on_click(Self::on_press(cx, Hub::remove_client))
        });
        let repeat = named_switch("repeat", "Repeat", self.hub.repeats())
            .tooltip(hint("Starts the next run when one has ended"))
            .on_click(Self::on_press(cx, Hub::switch_repeat));
        let record = named_switch("record", "Record", self.hub.records_runs())
            .tooltip(hint(
                "Records each run from the next one on: places and numbers of the foes, your build and the skills used",
            ))
            .on_click(Self::on_press(cx, Hub::switch_recording));
        let line = || div().flex().flex_wrap().items_center().gap_1p5();
        div()
            .px_2p5()
            .py_2()
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                line()
                    .child(start)
                    .child(take_over)
                    .child(stop)
                    .children(last)
                    .children(remove)
                    .child(div().flex_1())
                    .child(line().child(repeat).child(record)),
            )
            .child(
                line()
                    .child(div().flex_1().min_w(px(200.)).children(self.said()))
                    .children(self.party_line(cx)),
            )
    }

    /// What was played, and then what can be done next.
    fn said(&self) -> Vec<Div> {
        let client = self.hub.client();
        let can = |ask: fn(&Client) -> bool| client.is_some_and(ask);
        let failed = can(Client::has_failed);
        let was_played = client.filter(|client| client.is_running() || client.has_played());
        let details = was_played.map(|client| {
            let color = if failed { style::RED } else { style::TEXT };
            let details = match client.is_running() {
                true => client.details(),
                false => format!("Last run: {}", client.details()),
            };
            div().text_color(rgb(color)).child(details)
        });
        let next = match (self.hub.why_not_start(), self.hub.bot()) {
            // The status says it already
            _ if can(Client::is_running) => None,
            (Some(why), _) => Some(why.to_owned()),
            (None, Some(bot)) => Some(match self.hub.has_own_options() {
                true => format!("Start plays {} with its own options", bot.name),
                false => format!("Start plays {}", bot.name),
            }),
            (None, None) => None,
        };
        let next = next.map(|next| div().text_color(rgb(style::MUTED)).child(next));
        details.into_iter().chain(next).collect()
    }

    pub fn start(&mut self) {
        self.hub.start();
        if self.hub.client().is_some_and(Client::is_running) {
            self.show_run();
        }
    }

    pub fn show_run(&mut self) {
        self.looks_at_bot = false;
        self.page = Page::Bot;
    }

    /// Following another client, or inviting those who follow this one. `None` if there is nothing to choose.
    fn party_line(&self, cx: &Context<Self>) -> Option<Div> {
        let leaders = self.hub.leaders().into_iter().map(|(id, name)| {
            let label = format!("Follow {name}");
            button(("follow", u64::from(id.0)), label, Look::Plain, true)
                .tooltip(hint(
                    "Joins the party of this character, goes along and fights at its side, until you press Stop",
                ))
                .on_click(Self::on_view(cx, move |this| {
                    this.hub.follow(id);
                    this.show_run();
                }))
        });
        let leaders: Vec<_> = leaders.collect();
        let followers = self.hub.followers();
        if leaders.is_empty() && followers.is_empty() {
            return None;
        }
        let invite = (!followers.is_empty()).then(|| {
            button(
                "invite",
                "Invite followers",
                Look::Plain,
                self.hub.can_invite(),
            )
            .tooltip(hint("Only in outposts. JSON bots do it by themselves"))
            .on_click(Self::on_view(cx, |this| {
                this.hub.invite();
                this.show_run();
            }))
        });
        let names =
            (!followers.is_empty()).then(|| small(format!("Followed by {}", followers.join(", "))));
        let line = div().flex().flex_wrap().items_center().gap_1p5();
        Some(line.children(leaders).children(invite).children(names))
    }

    // The middle

    /// The map and the log of a run. They share the height that is left.
    pub fn run_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let is_low = window.viewport_size().height < px(LOW);
        let map = self.run_map(cx);
        let map = match is_low {
            true => map.flex_none().h(px(170.)),
            false => map.flex_1().min_h_0(),
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(map)
            .child(self.log_pane(cx).flex_1().min_h_0())
            .into_any_element()
    }

    /// Copies all lines of the log.
    pub fn copy_log(&self, cx: &Context<Self>) -> Stateful<Div> {
        let has_lines = self.hub.client().is_some_and(|it| !it.log.is_empty());
        button("copy-log", "Copy", Look::Quiet, has_lines).on_click(cx.listener(
            |this, _, _, cx| {
                if let Some(client) = this.hub.client() {
                    cx.write_to_clipboard(ClipboardItem::new_string(client.log.to_text()));
                }
            },
        ))
    }

    // The right side

    pub fn side(&self, cx: &Context<Self>) -> Div {
        let shows_run = self.shows_run();
        // What the page in the middle does not show already
        let beside = |page| self.page != page;
        div()
            .flex_none()
            .w(px(SIDE))
            .h_full()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .children(beside(Page::Steps).then(|| self.steps_pane(cx)).flatten())
            .children(beside(Page::Statistics).then(|| self.stats_pane(cx)))
            .children(
                (shows_run && beside(Page::Build))
                    .then(|| self.build_pane(cx))
                    .flatten(),
            )
            .child(self.options_pane(cx))
    }

    fn open(&self, id: &'static str, page: Page, cx: &Context<Self>) -> Stateful<Div> {
        button(id, "Open", Look::Quiet, true)
            .on_click(Self::on_view(cx, move |this| this.open_page(page)))
    }

    fn steps_pane(&self, cx: &Context<Self>) -> Option<Div> {
        let mut rows: Vec<(String, State, Option<String>)> = Vec::new();
        match self.hub.walk() {
            Some(walk) => rows.extend(walk.rows().into_iter().map(|row| {
                let took = row.took.map(clock);
                (row.name, row.state, took)
            })),
            None => rows.extend(self.hub.steps().into_iter().map(|step: StepRow| {
                let state = match (step.is_next, step.is_done) {
                    (true, _) => State::Now,
                    (_, true) => State::Done,
                    _ => State::Open,
                };
                (step.label, state, None)
            })),
        }
        if rows.is_empty() {
            return None;
        }
        let now = rows.iter().position(|(_, state, _)| *state == State::Now);
        let count = match now {
            Some(now) => format!("{} of {}", now + 1, rows.len()),
            None => rows.len().to_string(),
        };
        // The step the bot is at stays in sight without scrolling
        let first = now.map_or(0, |now| now.saturating_sub(4));
        let lines = rows.into_iter().enumerate().skip(first);
        let lines = lines.take(40).map(|(place, (name, state, took))| {
            let is_now = state == State::Now;
            let color = match state {
                State::Open | State::LeftOut => style::MUTED,
                State::Now | State::Done => style::TEXT,
            };
            let mark = match state {
                State::Done => check(true).into_any_element(),
                State::Now => style::arrow_of(false, style::ACCENT).into_any_element(),
                _ => small((place + 1).to_string()).into_any_element(),
            };
            div()
                .flex_none()
                .min_h(px(24.))
                .px_2p5()
                .flex()
                .items_center()
                .gap_2()
                .text_color(rgb(color))
                .when(is_now, |line| line.bg(rgb(style::CHOSEN)))
                .child(div().flex_none().w(px(18.)).flex().child(mark))
                .child(div().flex_1().min_w_0().truncate().child(name))
                .children(took.map(|took| small(took).flex_none()))
        });
        let head = pane_head("Steps")
            .child(small(count).flex_1())
            .child(self.open("open-steps", Page::Steps, cx));
        let lines = div()
            .id("side-steps")
            .flex_1()
            .min_h_0()
            .py_1()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .children(lines);
        Some(pane().flex_1().min_h(px(110.)).child(head).child(lines))
    }

    fn stats_pane(&self, cx: &Context<Self>) -> Div {
        let head = pane_head("Statistics")
            .child(div().flex_1())
            .child(self.open("open-stats", Page::Statistics, cx));
        let stats = self.hub.client().and_then(|client| client.stats());
        let Some(stats) = stats else {
            let text = "Counts the runs of this character, from the first one that ends.";
            return pane()
                .flex_none()
                .child(head)
                .child(small(text).px_2p5().py_2());
        };
        let all = stats.groups().into_iter().flat_map(|(_, rows)| rows);
        let left_out = ["Failures", "Successes", "Time"];
        let rows = all.filter(|(name, _)| !left_out.contains(name)).take(6);
        let rows = rows.map(|(name, number)| line(name, div().child(number)));
        pane().flex_none().pb_1().child(head).children(rows)
    }

    /// The bar of the character, small. Pictures have to be loaded only once.
    fn build_pane(&self, cx: &Context<Self>) -> Option<Div> {
        let player = self.shown_player()?;
        let template = &player.build.as_ref()?.template;
        let head = pane_head("Build")
            .child(small(builds::professions(template)).flex_1().truncate())
            .child(self.open("open-build", Page::Build, cx));
        let tiles = template.skills.into_iter().enumerate();
        let tiles = tiles.map(|(slot, skill)| self.tile(("side-skill", slot), skill, 28.));
        let body = div()
            .p_2p5()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().flex().justify_between().children(tiles))
            .child(small(builds::attributes(template)));
        Some(pane().flex_none().child(head).child(body))
    }

    fn options_pane(&self, cx: &Context<Self>) -> Div {
        let has_own = self.hub.has_own_options();
        let change = button("change-side-options", "Change", Look::Quiet, true)
            .on_click(Self::on_view(cx, move |this| this.open_options(has_own)));
        let about = if has_own { "of this bot" } else { "shared" };
        let head = pane_head("Options")
            .child(small(about).flex_1())
            .child(change);
        let options = self.hub.used_options();
        let on = |is_on| div().child(check(is_on));
        let permitted = options.items.permitted;
        let mode = match options.mode {
            ModeChoice::Hard => "Hard",
            ModeChoice::Normal => "Normal",
        };
        let weapons = options.weapon_set;
        let weapons = weapons.map_or("As it is".to_owned(), |set| set.to_string());
        let loot = div()
            .min_w_0()
            .truncate()
            .child(options.loot_file().to_owned());
        let rows = [
            line("Mode", div().child(mode)),
            line("Consets", on(options.allowed.conset)),
            line("Food and others", on(options.allowed.other)),
            line("Weapon set", div().child(weapons)),
            line("Salvage", on(permitted.salvage)),
            line("Sell and buy", on(permitted.sell)),
            line("Store", on(permitted.store)),
            line("Loot", loot),
        ];
        pane().flex_none().pb_1().child(head).children(rows)
    }

    /// The keys that work without the mouse.
    pub fn footer(&self) -> Div {
        let keys: &[_] = match self.page {
            Page::Recordings if self.shows_deaths() => &[
                ("Space", "Play this fight"),
                ("Up, down", "Another death"),
                ("Esc", "Back to the playback"),
            ],
            Page::Recordings => &[
                ("Space", "Play, pause"),
                ("Left, right", "10 seconds"),
                ("Up, down", "Choose a run"),
                ("Esc", "Back to the list"),
                ("Ctrl F", "Search"),
            ],
            _ => &[
                ("F5", "Start"),
                ("F6", "Stop after this run"),
                ("F7", "Stop"),
                ("F8", "Take over, continue"),
                ("Ctrl F", "Find a bot"),
            ],
        };
        let keys = keys.iter().map(|&(key, does)| {
            let key = div()
                .px_1p5()
                .rounded(px(2.))
                .bg(rgb(style::RAISED))
                .text_xs()
                .child(key);
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .child(key)
                .child(small(does))
        });
        div()
            .flex_none()
            .h(px(26.))
            .px_3()
            .flex()
            .items_center()
            .gap_5()
            .overflow_hidden()
            .children(keys)
    }
}

/// A line in one of the small panes.
fn line(name: &'static str, value: Div) -> Div {
    div()
        .flex_none()
        .min_h(px(24.))
        .px_2p5()
        .flex()
        .items_center()
        .gap_2()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(rgb(style::MUTED))
                .child(name),
        )
        .child(value.max_w(px(150.)))
}
