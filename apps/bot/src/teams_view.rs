//! The page with the user's own teams, and the switch for the bots that play with them.
// BotsHub-GUI.au3: CreateTeamPage

use gpui::{AnyElement, Context, Div, KeyDownEvent, Stateful, Window, div, prelude::*, px, rgb};
use gw_data::heroes::Hero;
use gw_json::OwnTeam;

use crate::hub::{Hub, MemberRow, Place};
use crate::pages::{page, part, settings};
use crate::search::Search;
use crate::style::{self, Look, button, choice, choices, setting, small, switch};
use crate::view::{HubView, Page};

const DISABLED: f32 = 0.45;

impl HubView {
    pub fn show_teams(&mut self) {
        self.page = Page::Teams;
        self.chooses_hero = None;
        self.hub.load_team_skills();
    }

    pub fn teams_page(&self, cx: &Context<Self>) -> Div {
        let shown = self.hub.team_size();
        let sizes = self.hub.teams().all().iter().map(|team| {
            let size = team.size();
            choice(
                ("team", size),
                format!("Team of {size}"),
                size == shown,
                true,
            )
            .on_click(Self::on_view(cx, move |this| {
                this.hub.show_team(size);
                this.chooses_hero = None;
            }))
        });
        let why_not = self.hub.why_not_change_teams();
        let can_change = why_not.is_none();
        let why_not = why_not.map(|why| div().text_color(rgb(style::AMBER)).child(why));
        let all = switch(
            "load-all",
            "Load the builds of everyone",
            self.hub.loads_all_builds(),
        )
        .when(!can_change, |this| this.opacity(DISABLED))
        .on_click(Self::on_press(cx, Hub::switch_load_all));
        let members = self.hub.team_rows();
        let members = members
            .into_iter()
            .map(|row| self.member(row, can_change, cx));
        let free = self.hub.free_places();
        let is_adding = self.chooses_hero == Some(None);
        let add = (free > 0 && !is_adding).then(|| {
            let label = match free {
                1 => "Add a hero (1 place left)".into(),
                _ => format!("Add a hero ({free} places left)"),
            };
            let add = button("add-hero", label, Look::Plain, can_change)
                .on_click(Self::on_choose(cx, None));
            div().flex().child(add)
        });
        page()
            .child(
                part()
                    .child(small(
                        "Make a team for each party size. A bot takes the one for the outpost it is in. If that has no \
                         heroes, it takes a larger one, and then a smaller one. How heroes behave (fight, guard, avoid) is set in the \
                         game. For a bot that has a party of its own, choose on its page \"Build\" whether yours plays.",
                    ))
                    .child(choices().children(sizes))
                    .children(why_not),
            )
            .child(part().py_1().child(self.import(shown, cx)))
            .child(
                settings("Members").child(setting(
                    "Load the builds of everyone",
                    "Without its build, a member plays with the skills it has. Copy a template code in the game, then \
                     press \"Paste\".",
                    all,
                ))
                .children(members)
                .children(add.map(|add| add.py_3()))
                .children(is_adding.then(|| self.hero_list(None, can_change, cx))),
            )
    }

    fn import(&self, size: usize, cx: &Context<Self>) -> Div {
        let why_not = self.hub.why_not_import();
        let can_import = why_not.is_none();
        let name = self.hub.client().map(|client| client.name());
        let help = match (why_not, name) {
            (Some(why), _) if !why.is_empty() => why.to_owned(),
            (_, Some(name)) => {
                format!("Takes the heroes and all builds that {name} has in the game now.")
            }
            _ => "Takes the heroes and all builds that are in the game now.".into(),
        };
        let line = match self.hub.asks_to_replace() && can_import {
            true => {
                let replace = button("replace-team", "Replace it", Look::Main, true).on_click(
                    Self::on_view(cx, |this| {
                        this.chooses_hero = None;
                        this.hub.import_party();
                    }),
                );
                let keep = button("keep-team", "Keep it", Look::Plain, true)
                    // Where Import was, so that a double click replaces nothing
                    .min_w(px(172.))
                    .on_click(Self::on_press(cx, Hub::keep_team));
                setting(
                    "Replace this team?",
                    format!("The team of {size} is not empty. Importing the party overwrites it."),
                    div().flex_none().flex().gap_2().child(replace).child(keep),
                )
            }
            false => {
                let label = format!("Import as team of {size}");
                let import = button("import-party", label, Look::Plain, can_import).on_click(
                    Self::on_view(cx, |this| {
                        this.chooses_hero = None;
                        this.hub.import_party();
                    }),
                );
                setting("Import current party", help, import)
            }
        };
        let said = self.hub.said_about_team().map(|(is_problem, text)| {
            let color = if is_problem { style::RED } else { style::GREEN };
            div().pt_2().text_color(rgb(color)).child(text.to_owned())
        });
        div().flex_none().child(line).children(said)
    }

    fn member(&self, row: MemberRow, can_change: bool, cx: &Context<Self>) -> Div {
        let place = row.place;
        // For what is there once for everyone
        let number = match place {
            Place::Player => 0,
            Place::Hero(place) => place + 1,
        };
        let loads = switch(("load", number), "Load the build", row.loads_build)
            .when(!can_change, |this| this.opacity(DISABLED))
            .on_click(Self::on_press(cx, move |hub| hub.switch_load_build(place)));
        let paste = button(("paste", number), "Paste", Look::Plain, can_change)
            .aria_description("Takes the template code that was copied")
            .on_click(cx.listener(move |this, _, _, cx| {
                let copied = cx.read_from_clipboard().and_then(|item| item.text());
                if this.hub.can_change_teams() {
                    this.hub.paste_build(place, &copied.unwrap_or_default());
                }
                cx.notify();
            }));
        let forget = (!row.code.is_empty()).then(|| {
            button(("forget", number), "Remove build", Look::Quiet, can_change)
                .on_click(Self::on_press(cx, move |hub| hub.forget_build(place)))
        });
        let build = div()
            .flex()
            .items_center()
            .gap_1()
            .child(small("Load the build"))
            .child(loads)
            .child(paste)
            .children(forget);
        let hero = match place {
            Place::Player => None,
            Place::Hero(place) => Some(self.hero_buttons(place, can_change, cx)),
        };
        let lists = matches!(place, Place::Hero(place) if self.chooses_hero == Some(Some(place)));
        let list = match place {
            Place::Hero(place) if lists => Some(self.hero_list(Some(place), can_change, cx)),
            _ => None,
        };
        let template = row.template.as_ref();
        let shown = self.hero(
            number,
            row.name.clone(),
            template.map(|template| (&*row.code, template)),
            cx,
        );
        let problem = row
            .problem
            .map(|problem| div().text_color(rgb(style::RED)).child(problem));
        div()
            .flex_none()
            .py_3()
            .flex()
            .flex_col()
            .gap_2()
            .border_b_1()
            .border_color(rgb(style::LINE))
            .child(shown)
            .children(problem)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_1()
                    .child(build)
                    .children(hero),
            )
            .children(list)
    }

    fn hero_buttons(&self, place: usize, can_change: bool, cx: &Context<Self>) -> Div {
        let move_to = |id: &'static str, label: &'static str, up: bool| {
            let can_move = self.hub.can_move_hero(place, up);
            button((id, place), label, Look::Quiet, can_move).on_click(Self::on_view(
                cx,
                move |this| {
                    this.chooses_hero = None;
                    this.hub.move_hero(place, up);
                },
            ))
        };
        let change = button(
            ("change-hero", place),
            "Change hero",
            Look::Quiet,
            can_change,
        )
        .on_click(Self::on_choose(cx, Some(place)));
        let remove = button(("remove-hero", place), "Remove", Look::Quiet, can_change).on_click(
            Self::on_view(cx, move |this| {
                this.chooses_hero = None;
                this.hub.remove_hero(place);
            }),
        );
        div()
            .flex()
            .items_center()
            .child(move_to("hero-up", "Up", true))
            .child(move_to("hero-down", "Down", false))
            .child(change)
            .child(remove)
    }

    /// Opens the list of heroes for this place, or closes it.
    fn on_choose(
        cx: &Context<Self>,
        place: Option<usize>,
    ) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static {
        cx.listener(move |this, _, window, cx| {
            if !this.hub.can_change_teams() {
                return;
            }
            this.hero_search.update(cx, Search::clear);
            this.chooses_hero = match this.chooses_hero {
                Some(open) if open == place => None,
                _ => Some(place),
            };
            if this.chooses_hero.is_some() {
                window.focus(&this.hero_search.read(cx).focus.clone(), cx);
            }
            cx.notify();
        })
    }

    fn choose_hero(&mut self, place: Option<usize>, hero: &Hero) {
        self.hub.choose_hero(place, hero);
        self.chooses_hero = None;
    }

    fn hero_list(&self, place: Option<usize>, can_change: bool, cx: &Context<Self>) -> Div {
        let heroes = self.hub.heroes_to_choose(self.hero_search.read(cx).text());
        let none = heroes
            .is_empty()
            .then(|| small("No other hero fits this search."));
        let rows = heroes.into_iter().map(|hero| {
            let color = rgb(style::profession(hero.profession));
            choice(("hero", hero.id.0), hero.display_name, false, can_change)
                .border_l_2()
                .border_color(color)
                .on_click(Self::on_view(cx, move |this| this.choose_hero(place, hero)))
        });
        let close = button("close-heroes", "Cancel", Look::Quiet, true)
            .on_click(Self::on_view(cx, |this| this.chooses_hero = None));
        let search = div()
            .flex()
            .gap_2()
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                match event.keystroke.key.as_str() {
                    "escape" => this.chooses_hero = None,
                    "enter" => {
                        let text = this.hero_search.read(cx).text().to_owned();
                        let first = this.hub.heroes_to_choose(&text).into_iter().next();
                        if let Some(hero) = first.filter(|_| !text.trim().is_empty()) {
                            this.choose_hero(place, hero);
                        }
                    }
                    _ => return,
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .child(self.hero_search.clone())
            .child(close);
        div()
            .mt_2()
            .p_3()
            .flex()
            .flex_col()
            .gap_2()
            .rounded_md()
            .bg(rgb(style::PANEL))
            .child(search)
            .child(small(
                "Name or profession. Heroes that are in the team are left out.",
            ))
            .child(choices().children(rows))
            .children(none)
    }

    /// Whether the user's own team plays the selected bot, or why it does not.
    pub fn own_team(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let text = match self.hub.own_team()? {
            OwnTeam::Always => "This bot plays with your team.",
            OwnTeam::NeedsItsOwn => {
                "This bot only works with its own heroes, as it gives them orders or needs their skills. Your teams cannot play \
                 it."
            }
            OwnTeam::Alone => return None,
            OwnTeam::NotAtStart => {
                "This bot begins where the character is, and takes the party that is there. If it gets ready in other towns \
                 on its way, it takes your teams."
            }
            OwnTeam::Possible => return Some(self.own_team_switch(cx).into_any_element()),
        };
        Some(small(text).into_any_element())
    }

    fn own_team_switch(&self, cx: &Context<Self>) -> Div {
        let can_switch = self.hub.can_switch_own_team();
        let help = match can_switch {
            true => {
                "In place of the party this bot would have, by the party size of the outpost. Orders of the bot to one hero go \
                 to yours in the same place. Only for this bot."
            }
            false => "Can be changed when this bot is not running.",
        };
        let switch: Stateful<Div> =
            switch("own-team", "Play with your team", self.hub.is_own_team_on())
                .when(!can_switch, |this| this.opacity(DISABLED))
                .on_click(Self::on_press(cx, Hub::switch_own_team));
        setting("Play with your team", help, switch)
    }
}
