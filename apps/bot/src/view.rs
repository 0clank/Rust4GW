//! Shows the [`Hub`] and passes on what is pressed. Decides nothing itself.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use async_channel::Receiver;
use gpui::{
    AnyElement, App, Context, Div, Entity, FocusHandle, FollowMode, KeyBinding, KeyDownEvent,
    ListAlignment, ListState, Role, ScrollHandle, ScrollStrategy, SharedString,
    UniformListScrollHandle, Window, actions, div, list, prelude::*, px, rgb,
};
use gw_core::{ClientId, Level};

use crate::hub::{Client, Hub};
use crate::list::BotList;
use crate::log::{Kind, Line, clock};
use crate::search::Search;
use crate::settings::GameChoice;
use crate::style::{self, Look, button, choice, heading, hint, pressable, row, small, switch};
use crate::worker::Message;

actions!(rust4gw, [FocusNext, FocusPrevious, FindBot]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrevious, None),
        KeyBinding::new("ctrl-f", FindBot, None),
    ]);
}

/// How often the window looks for clients that came or went.
const LOOK_AGAIN: Duration = Duration::from_secs(2);
/// A bot that does not stop does not keep the window open longer than this.
const LAST_WAIT: Duration = Duration::from_secs(3);

/// What the right side shows. The first six belong to the selected character, the others are for all of them.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Bot,
    Build,
    Steps,
    Log,
    Statistics,
    Record,
    Settings,
    Teams,
    Items,
    Loot,
    Presets,
    Games,
}

impl Page {
    fn is_settings(self) -> bool {
        matches!(
            self,
            Self::Settings | Self::Teams | Self::Items | Self::Loot | Self::Presets | Self::Games
        )
    }
}

pub struct HubView {
    pub hub: Hub,
    pub page: Page,
    focus: FocusHandle,
    left: ScrollHandle,
    /// Of the page that is shown, and which one that is.
    right: ScrollHandle,
    shown: String,
    /// The place of each bot in the scrolled list on the left, to show the one that has the focus.
    bot_rows: Vec<(usize, FocusHandle)>,
    bot_focus: HashMap<PathBuf, FocusHandle>,
    bots: BotList,
    search: Entity<Search>,
    pub loot_search: Entity<Search>,
    pub loot_scroll: UniformListScrollHandle,
    log: LogList,
    show_debug: bool,
    /// All districts, and not only the chosen one.
    pub show_districts: bool,
    /// Which of its builds is shown for each bot, if not the first.
    pub shown_build: HashMap<PathBuf, usize>,
    /// The template code that was just copied.
    pub copied: Option<String>,
    /// A hero is being chosen: in place of this one, or for the next free place.
    pub chooses_hero: Option<Option<usize>>,
    pub hero_search: Entity<Search>,
    pub preset_name: Entity<Search>,
    /// The name for what was recorded.
    pub bot_name: Entity<Search>,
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

        let search = cx.new(|cx| Search::new("search", "Search bots", cx));
        let hero_search = cx.new(|cx| Search::new("search-heroes", "Search heroes", cx));
        cx.observe(&hero_search, |_, _, cx| cx.notify()).detach();
        let preset_name = cx.new(|cx| Search::new("preset-name", "Name of the new preset", cx));
        let bot_name = cx.new(|cx| Search::new("bot-name", "Name of the bot", cx));
        cx.observe(&bot_name, |this, _, cx| {
            // The question was about another name
            this.hub.answer_no();
            cx.notify();
        })
        .detach();
        let loot_search = cx.new(|cx| Search::new("search-loot", "Search loot settings", cx));
        cx.observe(&loot_search, |this, search, cx| {
            this.hub.loot_mut().search_for(search.read(cx).text());
            this.loot_scroll.scroll_to_item(0, ScrollStrategy::Top);
            cx.notify();
        })
        .detach();

        cx.observe(&search, |this, search, cx| {
            this.bots.search_for(search.read(cx).text());
            this.left.scroll_to_item(0);
            cx.notify();
        })
        .detach();

        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            hub,
            page: Page::Bot,
            focus,
            left: ScrollHandle::new(),
            right: ScrollHandle::new(),
            shown: String::new(),
            bot_rows: Vec::new(),
            bot_focus: HashMap::new(),
            bots: BotList::default(),
            search,
            loot_search,
            loot_scroll: UniformListScrollHandle::new(),
            log: LogList {
                state: ListState::new(0, ListAlignment::Top, px(200.)),
                client: None,
                seen: (0, 0),
            },
            show_debug: false,
            show_districts: false,
            shown_build: HashMap::new(),
            copied: None,
            chooses_hero: None,
            hero_search,
            preset_name,
            bot_name,
            is_closing: false,
        }
    }

    /// Stops the bots first, so that none ends in the middle of a command, and shows the games again. A second try closes at once.
    fn should_close(&mut self, cx: &mut Context<Self>) -> bool {
        if self.is_closing || !self.hub.is_busy() {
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
                    .read_with(cx, |this, _| this.hub.is_busy())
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
    pub fn on_press(
        cx: &Context<Self>,
        press: impl Fn(&mut Hub) + 'static,
    ) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
        Self::on_view(cx, move |this| press(&mut this.hub))
    }

    /// Something that is pressed and changes what is shown.
    pub fn on_view(
        cx: &Context<Self>,
        press: impl Fn(&mut Self) + 'static,
    ) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |this, _, _, cx| {
            press(this);
            cx.notify();
        })
    }

    // The left side: which game, its characters, and the bots

    fn left_side(&mut self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bots = self.bot_list(cx);
        let is_searching =
            self.bots.is_searching() || self.search.read(cx).focus.is_focused(window);
        let reload = button("read", "Reload", Look::Quiet, true)
            .tooltip(hint(
                "Reads the bot files again, after you have changed some",
            ))
            .on_click(Self::on_press(cx, Hub::read_bots));
        let clear = button("clear-search", "Clear", Look::Quiet, true)
            .on_click(cx.listener(|this, _, _, cx| this.search.update(cx, Search::clear)));
        let search = div()
            .flex_none()
            .px_3()
            .pb_2()
            // Of the search
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => this.search.update(cx, Search::clear),
                    "enter" if this.bots.is_searching() => this.select_first_hit(),
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .child(self.search.clone());
        div()
            .flex_none()
            .w(px(280.))
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(style::PANEL))
            .border_r_1()
            .border_color(rgb(style::LINE))
            .child(self.games(cx))
            .child(self.characters(cx))
            .child(section("Bots", if is_searching { clear } else { reload }).mt_3())
            .child(search)
            .child(
                div()
                    .id("left")
                    .flex_1()
                    .min_h_0()
                    .px_2()
                    .pb_2()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .track_scroll(&self.left)
                    .children(bots),
            )
            .child(
                div()
                    .flex_none()
                    .p_2()
                    .border_t_1()
                    .border_color(rgb(style::LINE))
                    .child(
                        row("settings", self.shows_shared_settings())
                            .child("Settings")
                            .on_click(Self::on_view(cx, |this| {
                                if !this.shows_shared_settings() {
                                    this.open_options(false);
                                }
                            })),
                    ),
            )
    }

    fn games(&self, cx: &Context<Self>) -> Div {
        let chosen = self.hub.game_choice();
        let can_choose = self.hub.can_choose_game();
        let game = |id, label, game| {
            choice(id, label, game == chosen, can_choose)
                .flex_1()
                .when(!can_choose, |this| {
                    this.tooltip(hint("Can be changed when no bot is running"))
                })
                .on_click(Self::on_press(cx, move |hub| hub.choose_game(game)))
        };
        div()
            .flex_none()
            .p_3()
            .flex()
            .gap_1()
            .child(game("real", "Guild Wars", GameChoice::Real))
            .child(game("simulated", "Simulated", GameChoice::Simulated))
    }

    fn characters(&self, cx: &Context<Self>) -> Div {
        // Only one place on the left is marked: the one that the right side shows
        let selected = self.hub.client().filter(|_| !self.page.is_settings());
        let selected = selected.map(|client| client.id);
        let rows = self.hub.clients().iter().map(|client| {
            let id = client.id;
            let name = div().truncate().child(client.name());
            // What is played, to see it for all characters at once
            let played = client
                .is_running()
                .then(|| small(client.details()).truncate());
            row(("client", u64::from(id.0)), selected == Some(id))
                .py_1()
                .child(div().flex_1().min_w_0().child(name).children(played))
                .child(style::status(&client.status()))
                .on_click(Self::on_view(cx, move |this| {
                    this.hub.select_client(id);
                    this.leave_settings();
                }))
        });
        div()
            .flex_none()
            .child(section("Characters", gpui::Empty))
            .child(
                div()
                    .id("clients")
                    .max_h(px(180.))
                    .px_2()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .children(rows)
                    .children(self.hub.clients_note().map(note)),
            )
    }

    fn bot_list(&mut self, cx: &Context<Self>) -> Vec<AnyElement> {
        let selected = self.hub.bot();
        let is_marked = !self.shows_shared_settings();
        let groups = self.bots.groups(self.hub.bots(), selected);
        let mut rows: Vec<AnyElement> = Vec::new();
        self.bot_rows.clear();
        if groups.is_empty() && self.bots.is_searching() {
            rows.push(note("No bot fits this search.".into()));
        }
        for group in groups {
            let category = group.category.to_owned();
            rows.push(
                pressable(
                    SharedString::from(format!("category {category}")),
                    Role::Button,
                )
                .aria_label(format!("{category}, {} bots", group.bots.len()))
                .aria_expanded(group.is_open)
                .flex_none()
                .h(px(30.))
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .border_color(gpui::transparent_black())
                .text_color(rgb(style::STRONG))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(style::RAISED)))
                .child(style::arrow(group.is_open))
                .child(div().flex_1().min_w_0().truncate().child(category.clone()))
                .child(small(group.bots.len().to_string()))
                .on_click(Self::on_view(cx, move |this| {
                    this.bots.open_or_close(&category, this.hub.bot());
                }))
                .into_any_element(),
            );
            let mut campaign = None;
            for bot in group.bots.into_iter().filter(|_| group.is_open) {
                let own = bot.story.map(|story| story.campaign);
                if campaign != own {
                    campaign = own;
                    let name = own.map(|own| own.name()).unwrap_or_default();
                    rows.push(
                        small(name)
                            .flex_none()
                            .pl_6()
                            .pt_3()
                            .pb_1()
                            .into_any_element(),
                    );
                }
                let focus = self.bot_focus.entry(bot.path.clone());
                let focus = focus.or_insert_with(|| cx.focus_handle().tab_index(0).tab_stop(true));
                self.bot_rows.push((rows.len(), focus.clone()));
                let id = SharedString::from(format!("bot {}", bot.path.display()));
                let path = bot.path.clone();
                let label = style::bot_label(bot.state).map(|(label, color)| {
                    let label = div().flex_none().text_xs().child(label);
                    label.text_color(rgb(color))
                });
                rows.push(
                    row(
                        id,
                        is_marked && selected.is_some_and(|one| one.path == bot.path),
                    )
                    .pl_6()
                    .track_focus(focus)
                    .child(div().flex_1().min_w_0().truncate().child(bot.name.clone()))
                    .children(label)
                    .on_click(Self::on_view(cx, move |this| {
                        this.hub.select_bot(&path);
                        this.show_bot();
                    }))
                    .into_any_element(),
                );
            }
        }
        rows.extend(self.hub.bots_note().map(note));
        rows
    }

    /// The log does this itself.
    fn turn_page(&self, down: bool, cx: &mut Context<Self>) {
        let page = match self.page {
            Page::Loot => self.loot_scroll.0.borrow().base_handle.clone(),
            _ => self.right.clone(),
        };
        let step = page.bounds().size.height * if down { -0.9 } else { 0.9 };
        let mut offset = page.offset();
        offset.y = (offset.y + step).clamp(-page.max_offset().y, px(0.));
        page.set_offset(offset);
        cx.notify();
    }

    pub fn open_page(&mut self, page: Page) {
        self.page = page;
        self.hub.keep_settings();
        match page {
            Page::Loot => self.hub.read_loot(),
            Page::Teams => self.show_teams(),
            Page::Presets => self.hub.read_presets(),
            _ => {}
        }
    }

    /// And not the options of one bot.
    fn shows_shared_settings(&self) -> bool {
        self.page.is_settings() && !self.hub.changes_own_options()
    }

    fn leave_settings(&mut self) {
        if self.page.is_settings() {
            self.page = Page::Bot;
            self.hub.change_own_options(false);
        }
    }

    /// The builds and the steps stay open, so that those of several bots can be looked through.
    fn show_bot(&mut self) {
        if !matches!(self.page, Page::Build | Page::Steps) {
            self.page = Page::Bot;
        }
    }

    fn select_first_hit(&mut self) {
        let groups = self.bots.groups(self.hub.bots(), self.hub.bot());
        let first = groups.first().and_then(|group| group.bots.first());
        if let Some(path) = first.map(|bot| bot.path.clone()) {
            self.hub.select_bot(&path);
            self.show_bot();
        }
    }

    // The right side: the selected character, and below it one of the pages

    fn client_header(&self, cx: &Context<Self>) -> Div {
        let client = self.hub.client();
        let can = |ask: fn(&Client) -> bool| client.is_some_and(ask);
        let why_not = self.hub.why_not_start();

        // All three stay where they are, so that a second click never hits another one
        let start = button("start", "Start", Look::Main, why_not.is_none())
            .min_w(px(84.))
            .on_click(Self::on_view(cx, |this| {
                this.hub.start();
                if this.hub.client().is_some_and(Client::is_running) {
                    this.page = Page::Log;
                }
            }));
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
        .min_w(px(112.));
        let stop = button("stop", "Stop", Look::Plain, can(Client::can_stop))
            .on_click(Self::on_press(cx, |hub| hub.stop()));

        let repeat = div()
            .flex_none()
            .flex()
            .items_center()
            .child("Repeat")
            .child(
                switch("repeat", "Repeat", self.hub.repeats())
                    .tooltip(hint("Starts the next run when one has ended"))
                    .on_click(Self::on_press(cx, Hub::switch_repeat)),
            );
        let record = div()
            .flex_none()
            .flex()
            .items_center()
            .child("Record")
            .child(
                switch("record", "Record", self.hub.records_runs())
                    .tooltip(hint(
                        "Records each run from the next one on: places and numbers of the foes, your build and the skills used",
                    ))
                    .on_click(Self::on_press(cx, Hub::switch_recording)),
            );
        let last = self.hub.can_end_after_run().then(|| {
            let is_last = can(Client::is_last_run);
            let label = match is_last {
                true => "Stops after this run",
                false => "Stop after this run",
            };
            button("last", label, Look::Plain, true)
                .aria_selected(is_last)
                .when(is_last, |this| this.text_color(rgb(style::BRASS)))
                .on_click(Self::on_press(cx, Hub::switch_last_run))
        });
        let remove = self.hub.can_remove().then(|| {
            button("remove", "Remove from list", Look::Plain, true)
                .on_click(Self::on_press(cx, Hub::remove_client))
        });

        let name = client.map_or_else(|| "No character".into(), Client::name);
        // What was played, and then what can be done next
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
        let next = match (why_not, self.hub.bot()) {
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
        let progress = client.and_then(Client::progress);
        // The place is kept, so that the pages do not jump when a run begins
        let progress = match progress {
            Some(done) => style::progress(done).into_any_element(),
            None => div().h(px(6.)).into_any_element(),
        };

        let title = div()
            .flex_1()
            .min_w(px(260.))
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_xl()
                    .text_color(rgb(style::STRONG))
                    .child(name),
            )
            .children(client.map(|client| style::status(&client.status())));
        let buttons = div().flex_none().flex().gap_2();
        let line = || div().flex().flex_wrap().items_center().gap_x_4().gap_y_2();
        div()
            .flex_none()
            .px_4()
            .pt_3()
            .pb_2()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                line()
                    .child(title)
                    .child(buttons.child(start).child(take_over).child(stop)),
            )
            .child(
                line()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(200.))
                            .children(details)
                            .children(next),
                    )
                    .children(last)
                    .children(remove)
                    .child(record)
                    .child(repeat),
            )
            .children(self.party_line(cx))
            .child(progress)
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
                    this.page = Page::Log;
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
                this.page = Page::Log;
            }))
        });
        let names =
            (!followers.is_empty()).then(|| small(format!("Followed by {}", followers.join(", "))));
        let line = div().flex().flex_wrap().items_center().gap_2();
        Some(line.children(leaders).children(invite).children(names))
    }

    /// The settings have the right side for themselves, as they count for all characters.
    fn settings_header(&self, cx: &Context<Self>) -> Div {
        let bot = self.hub.bot().filter(|_| self.hub.changes_own_options());
        let (title, about) = match (bot, self.hub.bots_with_own_options()) {
            (Some(bot), _) => (
                format!("Options of {}", bot.name),
                "Only for this bot, from the next run on.".to_owned(),
            ),
            (None, 0) => (
                "Settings".into(),
                "For all characters and bots, from the next run on.".into(),
            ),
            (None, count) => (
                "Settings".into(),
                format!(
                    "For all characters and bots, from the next run on. Bots with options of their own: {count}."
                ),
            ),
        };
        let back = button("back", "Back to the bot", Look::Plain, true)
            .on_click(Self::on_view(cx, Self::leave_settings));
        div()
            .flex_none()
            .px_4()
            .pt_3()
            .pb_2()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_xl()
                            .text_color(rgb(style::STRONG))
                            .child(title),
                    )
                    .child(small(about)),
            )
            .child(back)
    }

    fn tabs(&self, cx: &Context<Self>) -> Div {
        let tabs: &[_] = match self.page.is_settings() {
            true if self.hub.changes_own_options() => &[
                ("page-settings", "Runs", Page::Settings),
                ("page-items", "Items", Page::Items),
                ("page-loot", "Loot", Page::Loot),
                ("page-presets", "Presets", Page::Presets),
            ],
            true => &[
                ("page-settings", "Runs", Page::Settings),
                ("page-teams", "Teams", Page::Teams),
                ("page-items", "Items", Page::Items),
                ("page-loot", "Loot", Page::Loot),
                ("page-presets", "Presets", Page::Presets),
                ("page-games", "Games", Page::Games),
            ],
            false => &[
                ("page-bot", "Bot", Page::Bot),
                ("page-build", "Build", Page::Build),
                ("page-steps", "Steps", Page::Steps),
                ("page-log", "Log", Page::Log),
                ("page-statistics", "Statistics", Page::Statistics),
                ("page-record", "Record", Page::Record),
            ],
        };
        let tabs = tabs.iter().map(|&(id, label, page)| {
            style::tab(id, label, self.page == page)
                .on_click(Self::on_view(cx, move |this| this.open_page(page)))
        });
        div()
            .flex_none()
            .px_2()
            .flex()
            .flex_wrap()
            .border_b_1()
            .border_color(rgb(style::LINE))
            .children(tabs)
    }

    fn page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let bot = || {
            let bot = self.hub.bot();
            bot.map_or(String::new(), |bot| bot.path.display().to_string())
        };
        let (id, page) = match self.page {
            Page::Log => return self.log_page(cx).into_any_element(),
            Page::Loot => return self.loot_page(cx).into_any_element(),
            Page::Bot => (format!("bot page {}", bot()), self.bot_page(cx)),
            Page::Build => (format!("build page {}", bot()), self.build_page(cx)),
            Page::Steps => {
                let bot = self.hub.stepping();
                let bot = bot.map_or(String::new(), |bot| bot.path.display().to_string());
                (format!("steps page {bot}"), self.steps_page(cx))
            }
            Page::Statistics => ("statistics page".into(), self.stats_page(cx)),
            Page::Record => ("record page".into(), self.record_page(cx)),
            Page::Settings => ("settings page".into(), self.settings_page(cx)),
            Page::Teams => ("teams page".into(), self.teams_page(cx)),
            Page::Items => ("items page".into(), self.items_page(cx)),
            Page::Presets => ("presets page".into(), self.presets_page(cx)),
            Page::Games => ("games page".into(), self.games_page(cx)),
        };
        // Another page or bot is shown from its beginning
        if id != self.shown {
            self.right.set_offset(Default::default());
            self.shown = id;
        }
        div()
            .id("page")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.right)
            .child(page)
            .into_any_element()
    }

    fn log_page(&mut self, cx: &mut Context<Self>) -> Div {
        self.log.follow(self.hub.client());
        let debug = switch("debug", "Show details", self.show_debug).on_click(cx.listener(
            |this, _, _, cx| {
                this.show_debug = !this.show_debug;
                this.log.state.remeasure();
                cx.notify();
            },
        ));
        let is_empty = self.hub.client().is_none_or(|client| client.log.is_empty());
        let lines = list(
            self.log.state.clone(),
            cx.processor(|this, index, _, _| {
                let line = this.hub.client().and_then(|client| client.log.get(index));
                // Left out ones have no height
                line.filter(|line| this.show_debug || line.kind != Kind::Message(Level::Debug))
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
                div()
                    .flex_none()
                    .px_4()
                    .py_1()
                    .flex()
                    .items_center()
                    .justify_end()
                    .text_color(rgb(style::MUTED))
                    .child("Show details")
                    .child(debug),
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
                        true => note("Nothing yet. What the bot does will be written here.".into()),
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let closing = self
            .is_closing
            .then_some("Stopping the bots before the window closes.");
        let problem = closing.or(self.hub.settings_problem()).map(|problem| {
            div()
                .flex_none()
                .px_4()
                .py_2()
                .bg(rgb(style::RAISED))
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
            .on_action(cx.listener(|this, _: &FindBot, window, cx| {
                window.focus(&this.search.read(cx).focus.clone(), cx);
                cx.notify();
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                match event.keystroke.key.as_str() {
                    "pageup" => this.turn_page(false, cx),
                    "pagedown" => this.turn_page(true, cx),
                    _ => {}
                }
            }))
            .size_full()
            .flex()
            .bg(rgb(style::BACK))
            .text_color(rgb(style::TEXT))
            .text_sm()
            .child(self.left_side(window, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .children(problem)
                    .child(match self.page.is_settings() {
                        true => self.settings_header(cx),
                        false => self.client_header(cx),
                    })
                    .child(self.tabs(cx))
                    .child(self.page(cx)),
            )
    }
}

/// The line above a list, with a button.
fn section(title: &'static str, button: impl IntoElement) -> Div {
    div()
        .flex_none()
        .pl_4()
        .pr_2()
        .pb_1()
        .flex()
        .items_center()
        .justify_between()
        .child(heading(title))
        .child(button)
}

fn note(text: String) -> AnyElement {
    div()
        .flex_none()
        .px_2()
        .py_1()
        .text_color(rgb(style::MUTED))
        .child(text)
        .into_any_element()
}

fn log_line(line: &Line) -> Div {
    let (word, color) = style::log_kind(line.kind);
    let is_problem = matches!(line.kind, Kind::Message(Level::Warning | Level::Error));
    let is_main = matches!(line.kind, Kind::Begin | Kind::Step | Kind::Finished);
    div()
        .w_full()
        .px_4()
        .py_0p5()
        .border_l_2()
        .border_color(gpui::transparent_black())
        .when(is_problem || is_main, |this| this.border_color(rgb(color)))
        .when(is_problem, |this| this.bg(gpui::rgba(color << 8 | 0x1c)))
        .when(line.kind == Kind::Begin, |this| this.pt_2())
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
