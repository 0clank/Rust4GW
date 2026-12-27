//! Shows the [`Hub`] and passes on what is pressed. Decides nothing itself.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use async_channel::Receiver;
use gpui::{
    AnyElement, App, Context, Div, Entity, FocusHandle, FollowMode, FontWeight, KeyBinding,
    KeyDownEvent, ListAlignment, ListState, Pixels, Role, ScrollHandle, ScrollStrategy,
    SharedString, Stateful, UniformListScrollHandle, Window, actions, div, list, prelude::*, px,
    rgb,
};
use gw_core::{ClientId, Level};

use crate::bots::BotFile;
use crate::hub::{Client, Hub};
use crate::list::{BotList, Group};
use crate::log::{Kind, Line, clock};
use crate::map_view::Picture;
use crate::recordings_view::RecordingsPage;
use crate::search::Search;
use crate::settings::GameChoice;
use crate::style::{
    self, GAP, Look, button, choice, hint, named_switch, pane, pane_head, pressable, row, small,
};
use crate::worker::Message;

actions!(
    rust4gw,
    [
        FocusNext,
        FocusPrevious,
        FindBot,
        StartBot,
        LastRun,
        StopBot,
        TakeTurns
    ]
);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrevious, None),
        KeyBinding::new("ctrl-f", FindBot, None),
        KeyBinding::new("f5", StartBot, None),
        KeyBinding::new("f6", LastRun, None),
        KeyBinding::new("f7", StopBot, None),
        KeyBinding::new("f8", TakeTurns, None),
    ]);
}

/// How often the window looks for clients that came or went.
const LOOK_AGAIN: Duration = Duration::from_secs(2);
/// A bot that does not stop does not keep the window open longer than this.
const LAST_WAIT: Duration = Duration::from_secs(3);

/// From this width on there are panes on the right too.
const WIDE: f32 = 1_100.;
/// Below it the list with the bots is a page of its own.
const NARROW: f32 = 700.;
/// The list with the characters and bots.
const LIST: f32 = 248.;

/// What the middle shows. The first six belong to the selected character, the others are for all of them.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Bot,
    Build,
    Steps,
    Log,
    Statistics,
    Record,
    /// In place of everything below the top line.
    Recordings,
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
    pub focus: FocusHandle,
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
    /// A bot was selected in the list since the last run began, and is shown in place of the run.
    pub looks_at_bot: bool,
    /// And not only what is around the player.
    pub whole_map: bool,
    pub picture: Option<Picture>,
    /// By the width of the window: see [`WIDE`] and [`NARROW`].
    pub is_wide: bool,
    pub is_narrow: bool,
    pub recordings: RecordingsPage,
    /// In a narrow window, the list takes the place of the page.
    shows_list: bool,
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
        // When a pressed button is gone, such as one that led to another page, the keys still have to work
        cx.on_focus_lost(window, |this, window, cx| window.focus(&this.focus, cx))
            .detach();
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
            looks_at_bot: false,
            whole_map: true,
            picture: None,
            is_wide: true,
            is_narrow: false,
            recordings: RecordingsPage::new(cx),
            shows_list: false,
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
        let count = self.hub.bots().len();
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
            .p_2()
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
        let head = pane_head("Bots")
            .child(small(count.to_string()).flex_1())
            .child(if is_searching { clear } else { reload });
        let list = div()
            .id("left")
            .flex_1()
            .min_h_0()
            .pb_2()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(&self.left)
            .children(bots);
        div()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .map(|side| match self.is_narrow {
                true => side.flex_1().min_w_0(),
                false => side.flex_none().w(px(LIST)),
            })
            .child(self.characters(cx))
            .child(
                pane()
                    .flex_1()
                    .min_h_0()
                    .child(head)
                    .child(search)
                    .child(list),
            )
    }

    /// The line above everything else: which game, and what is not about the selected bot.
    fn top(&self, cx: &Context<Self>) -> Div {
        let is_apart = self.page.is_settings() || self.page == Page::Recordings;
        let has_list = self.is_narrow && self.page != Page::Recordings;
        let list = has_list.then(|| {
            let label = if self.shows_list { "Back" } else { "Bots" };
            button("show-list", label, Look::Plain, true)
                .on_click(Self::on_view(cx, |this| this.shows_list ^= true))
        });
        let settings = match is_apart {
            // Without room for more in a narrow window
            true => button(
                "settings",
                if self.is_narrow {
                    "Done"
                } else {
                    "Back to the bot"
                },
                Look::Main,
                true,
            )
            .on_click(Self::on_view(cx, |this| {
                this.leave_settings();
                this.shows_list = false;
            })),
            false => button("settings", "Settings", Look::Plain, true).on_click(Self::on_view(
                cx,
                |this| {
                    this.open_options(false);
                    this.shows_list = false;
                },
            )),
        };
        let label = if self.is_narrow {
            "Record"
        } else {
            "Record a bot"
        };
        // The recordings have a button "Record" themselves, which does something else
        let record = (self.page != Page::Recordings).then(|| {
            button("page-record", label, Look::Plain, true)
                .aria_label("Record a bot by playing")
                .when(self.page == Page::Record, |this| {
                    this.text_color(rgb(style::ACCENT))
                })
                .on_click(Self::on_view(cx, |this| {
                    this.leave_settings();
                    this.open_page(Page::Record);
                    this.shows_list = false;
                }))
        });
        // It shows from everywhere that the user is being recorded
        let time = self.hub.recorded_play_time();
        let is_recorded = time.is_some();
        let label = time.map_or("Recordings".to_owned(), |time| format!("Recording {time}"));
        let recordings = (self.page != Page::Recordings || is_recorded).then(|| {
            button("page-recordings", label, Look::Plain, true)
                .when(is_recorded, |this| this.text_color(rgb(style::RED)))
                .on_click(Self::on_view(cx, |this| {
                    this.leave_settings();
                    this.open_page(Page::Recordings);
                    this.shows_list = false;
                }))
        });
        div()
            .flex_none()
            .min_h(px(40.))
            .py(px(if self.is_narrow { GAP } else { 0. }))
            .flex_wrap()
            .px(px(GAP))
            .flex()
            .items_center()
            .gap_1p5()
            .children(list)
            .child(self.games(cx))
            .child(div().flex_1())
            .children(record)
            .children(recordings)
            .child(settings)
    }

    fn games(&self, cx: &Context<Self>) -> Div {
        let chosen = self.hub.game_choice();
        let can_choose = self.hub.can_choose_game();
        let game = |id, label, game| {
            choice(id, label, game == chosen, can_choose)
                .when(!can_choose, |this| {
                    this.tooltip(hint("Can be changed when no bot is running"))
                })
                .on_click(Self::on_press(cx, move |hub| hub.choose_game(game)))
        };
        div()
            .flex_none()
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
                    this.looks_at_bot = false;
                    this.shows_list = false;
                }))
        });
        pane().flex_none().child(pane_head("Characters")).child(
            div()
                .id("clients")
                .max_h(px(180.))
                .py_1()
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
        let mut add_bot = |rows: &mut Vec<AnyElement>, bot: &BotFile, indent: Pixels| {
            let focus = self.bot_focus.entry(bot.path.clone());
            let focus = focus.or_insert_with(|| cx.focus_handle().tab_index(0).tab_stop(true));
            self.bot_rows.push((rows.len(), focus.clone()));
            let is_selected = is_marked && selected.is_some_and(|one| one.path == bot.path);
            let row = Self::bot_row(bot, is_selected, cx).track_focus(focus);
            rows.push(row.pl(indent).into_any_element());
        };
        for group in groups {
            rows.push(Self::group_row(&group, cx).into_any_element());
            if !group.is_open {
                continue;
            }
            for campaign in &group.campaigns {
                let row = Self::group_row(campaign, cx).pl(px(24.));
                rows.push(row.into_any_element());
                for bot in campaign.bots.iter().filter(|_| campaign.is_open) {
                    add_bot(&mut rows, bot, px(42.));
                }
            }
            for bot in &group.bots {
                add_bot(&mut rows, bot, px(26.));
            }
        }
        rows.extend(self.hub.bots_note().map(note));
        rows
    }

    /// Opens and closes a category, or a campaign in it.
    fn group_row(group: &Group, cx: &Context<Self>) -> Stateful<Div> {
        let key = group.key.clone();
        let name = SharedString::from(key.name().to_owned());
        let count = group.all_bots().count();
        pressable(SharedString::from(format!("{key:?}")), Role::Button)
            .aria_label(format!("{name}, {count} bots"))
            .aria_expanded(group.is_open)
            .flex_none()
            .h(px(26.))
            .px_2p5()
            .flex()
            .items_center()
            .gap_2()
            .rounded_none()
            .border_color(gpui::transparent_black())
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(|style| style.bg(rgb(style::RAISED)))
            .child(style::arrow(group.is_open))
            .child(div().flex_1().min_w_0().truncate().child(name))
            .child(small(count.to_string()).font_weight(FontWeight::NORMAL))
            .on_click(Self::on_view(cx, move |this| {
                this.bots.open_or_close(&key, this.hub.bot());
            }))
    }

    fn bot_row(bot: &BotFile, is_selected: bool, cx: &Context<Self>) -> Stateful<Div> {
        let id = SharedString::from(format!("bot {}", bot.path.display()));
        let path = bot.path.clone();
        let label = style::bot_label(bot.state).map(|(label, color)| {
            let label = div().flex_none().text_xs().child(label);
            label.text_color(rgb(color))
        });
        // How long it takes, if nothing more important is said about it
        let time = bot.duration.filter(|_| label.is_none());
        let time = time.map(|time| small(clock(time)).flex_none());
        row(id, is_selected)
            .child(div().flex_1().min_w_0().truncate().child(bot.name.clone()))
            .children(label)
            .children(time)
            .on_click(Self::on_view(cx, move |this| {
                this.hub.select_bot(&path);
                this.show_bot();
            }))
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
            Page::Recordings => self.hub.read_recordings(),
            _ => {}
        }
    }

    /// And not the options of one bot.
    fn shows_shared_settings(&self) -> bool {
        self.page.is_settings() && !self.hub.changes_own_options()
    }

    fn leave_settings(&mut self) {
        if self.page.is_settings() || self.page == Page::Recordings {
            self.page = Page::Bot;
            self.hub.change_own_options(false);
        }
    }

    /// The builds and the steps stay open, so that those of several bots can be looked through.
    fn show_bot(&mut self) {
        self.looks_at_bot = true;
        self.shows_list = false;
        if !matches!(self.page, Page::Build | Page::Steps) {
            self.page = Page::Bot;
        }
    }

    fn select_first_hit(&mut self) {
        let groups = self.bots.groups(self.hub.bots(), self.hub.bot());
        let first = groups.first().and_then(|group| group.all_bots().next());
        if let Some(path) = first.map(|bot| bot.path.clone()) {
            self.hub.select_bot(&path);
            self.show_bot();
        }
    }

    // The middle: the selected bot or its run, and below it one of the pages

    /// The settings have the right side for themselves, as they count for all characters.
    fn settings_header(&self) -> Div {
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
        let title = div()
            .truncate()
            .text_size(px(19.))
            .line_height(px(26.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(title);
        div()
            .flex_none()
            .px_3()
            .pt_2()
            .pb_1p5()
            .child(title)
            .child(small(about))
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
                ("page-bot", "Overview", Page::Bot),
                ("page-build", "Build", Page::Build),
                ("page-steps", "Steps", Page::Steps),
                ("page-log", "Log", Page::Log),
                ("page-statistics", "Statistics", Page::Statistics),
            ],
        };
        let tabs = tabs.iter().map(|&(id, label, page)| {
            style::tab(id, label, self.page == page)
                .on_click(Self::on_view(cx, move |this| this.open_page(page)))
        });
        div().flex_none().px_1().flex().flex_wrap().children(tabs)
    }

    fn page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.page == Page::Bot && self.shows_run() {
            return self.run_page(window, cx);
        }
        let bot = self.hub.bot();
        let bot = bot.map_or(String::new(), |bot| bot.path.display().to_string());
        let bot = || bot.clone();
        let (id, page) = match self.page {
            Page::Log => {
                let log = self.log_pane(cx).flex_1().min_h_0();
                return log.into_any_element();
            }
            Page::Loot => {
                let loot = pane().flex_1().min_h_0().child(self.loot_page(cx));
                return loot.into_any_element();
            }
            Page::Bot => (format!("bot page {}", bot()), self.bot_page(window, cx)),
            Page::Build => (format!("build page {}", bot()), self.build_page(cx)),
            Page::Steps => {
                let bot = self.hub.stepping();
                let bot = bot.map_or(String::new(), |bot| bot.path.display().to_string());
                (format!("steps page {bot}"), self.steps_page(cx))
            }
            Page::Statistics => ("statistics page".into(), self.stats_page(cx)),
            Page::Record => ("record page".into(), self.record_page(cx)),
            // It has the whole window
            Page::Recordings => return div().into_any_element(),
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

    pub fn log_pane(&mut self, cx: &mut Context<Self>) -> Div {
        self.log.follow(self.hub.client());
        let debug = named_switch("debug", "Details", self.show_debug).on_click(cx.listener(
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
        let head = pane_head("Log")
            .child(div().flex_1())
            .child(debug)
            .child(self.copy_log(cx));
        pane().child(head).child(
            pressable("log", Role::Log)
                .aria_label("Log")
                .border_color(rgb(style::PANEL))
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
        let width = window.viewport_size().width;
        (self.is_wide, self.is_narrow) = (width >= px(WIDE), width < px(NARROW));
        let shows_list = !self.is_narrow || self.shows_list;
        let shows_page = !self.is_narrow || !self.shows_list;
        let is_list = self.page == Page::Recordings;
        let shows_list = shows_list && !is_list;
        let shows_page = shows_page && !is_list;
        let has_side = self.is_wide && !self.page.is_settings() && !is_list;
        let closing = self
            .is_closing
            .then_some("Stopping the bots before the window closes.");
        let problem = closing.or(self.hub.settings_problem()).map(|problem| {
            div()
                .flex_none()
                .px_3()
                .py_2()
                .rounded(px(4.))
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
                let search = match this.page {
                    Page::Recordings => &this.recordings.search,
                    _ => &this.search,
                };
                window.focus(&search.read(cx).focus.clone(), cx);
                cx.notify();
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    key if this.page == Page::Recordings => {
                        if this.replay_key(key, window) {
                            cx.notify();
                        }
                    }
                    "pageup" => this.turn_page(false, cx),
                    "pagedown" => this.turn_page(true, cx),
                    _ => {}
                }
            }))
            .on_action(cx.listener(|this, _: &StartBot, _, cx| {
                if this.takes_keys() && this.hub.why_not_start().is_none() {
                    this.start();
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &LastRun, _, cx| {
                if this.takes_keys() && this.hub.can_end_after_run() {
                    this.hub.switch_last_run();
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &StopBot, _, cx| {
                if this.takes_keys() {
                    this.hub.stop();
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &TakeTurns, _, cx| {
                if this.takes_keys() {
                    match this.hub.client().is_some_and(Client::can_release) {
                        true => this.hub.release(),
                        false => this.hub.take_over(),
                    }
                    cx.notify();
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(style::BACK))
            .text_color(rgb(style::TEXT))
            .font_family(style::FONT)
            .text_size(px(13.))
            .line_height(px(18.))
            .child(self.top(cx))
            .children(problem.map(|problem| problem.mx(px(GAP)).mb(px(GAP))))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .px(px(GAP))
                    .pb(px(if self.is_wide && (has_side || is_list) {
                        0.
                    } else {
                        GAP
                    }))
                    .flex()
                    .gap(px(GAP))
                    .children(shows_list.then(|| self.left_side(window, cx)))
                    .children(shows_page.then(|| self.middle(window, cx)))
                    .children(has_side.then(|| self.side(cx)))
                    .children(is_list.then(|| self.recordings_page(window, cx))),
            )
            .children((has_side || (is_list && self.is_wide)).then(|| self.footer()))
    }
}

impl HubView {
    fn middle(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let head = match self.page.is_settings() {
            true => pane().child(self.settings_header()),
            false => self.head(cx),
        };
        let head = head
            .flex_none()
            .child(self.tabs(cx).border_t_1().border_color(rgb(style::LINE)));
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(head)
            .child(self.page(window, cx))
    }

    /// The settings are not about the bot, so its keys do nothing there.
    fn takes_keys(&self) -> bool {
        !self.page.is_settings() && self.page != Page::Recordings
    }
}

fn note(text: String) -> AnyElement {
    div()
        .flex_none()
        .px_2p5()
        .py_1()
        .text_color(rgb(style::MUTED))
        .child(text)
        .into_any_element()
}

pub fn log_line(line: &Line) -> Div {
    let (word, color) = style::log_kind(line.kind);
    let is_problem = matches!(line.kind, Kind::Message(Level::Warning | Level::Error));
    let is_main = matches!(line.kind, Kind::Begin | Kind::Step | Kind::Finished);
    div()
        .w_full()
        .px_2p5()
        .py(px(1.5))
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
                .w(px(46.))
                .text_color(rgb(style::MUTED))
                .child(clock(line.at)),
        )
        .children((!word.is_empty()).then(|| div().flex_none().child(word)))
        .child(div().flex_1().min_w_0().child(line.text.clone()))
}
