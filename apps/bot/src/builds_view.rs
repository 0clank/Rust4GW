//! The builds on the page of a bot: skill bars for the character and the heroes.
// BotsHub-Builds.au3: region Builds page

use std::time::Duration;

use gpui::{
    AnyElement, AnyView, App, ClipboardItem, Context, Div, ElementId, Stateful, Window, div, img,
    prelude::*, px, rgb,
};
use gw_core::SkillId;
use gw_data::skills;
use gw_json::format::{Player, Team};
use gw_json::template::{self, Template};

use crate::builds::{self, Builds};
use crate::pages::part;
use crate::style::{self, Look, button, choice, choices, heading, hint, small};
use crate::view::HubView;

const PLAYER_TILE: f32 = 48.;
const HERO_TILE: f32 = 34.;
/// How long a button says that the code was copied.
// BotsHub-Builds.au3: GuiBuildsCopyHandler
const COPIED: Duration = Duration::from_millis(1_200);

impl HubView {
    /// Nothing for a bot whose file has mistakes.
    pub fn builds(&self, cx: &Context<Self>) -> Option<Div> {
        let bot = self.hub.bot()?;
        let builds = self.hub.builds();
        if builds.is_none() && !bot.has_own_team {
            return None;
        }
        let player = self.shown_player();
        let misses = self.hub.misses_skills();
        let problem = self.hub.skills().problem.as_ref().filter(|_| misses);
        let problem = problem.map(|problem| {
            small(format!(
                "Some skills could not be loaded from the Guild Wars Wiki: {problem}"
            ))
        });
        let again = misses.then(|| {
            button("load-skills", "Try again", Look::Quiet, true)
                .tooltip(hint(
                    "Pictures and descriptions of skills come from the Guild Wars Wiki, wiki.guildwars.com",
                ))
                .on_click(Self::on_press(cx, |hub| hub.load_skills_again()))
        });
        let loading = (self.hub.skills().loading > 0).then(|| small("Loading skills..."));
        let title = div()
            .flex()
            .items_center()
            .gap_3()
            .child(heading("Your build"))
            .child(div().flex_1())
            .children(loading)
            .children(again);
        let all = builds.map_or(&[][..], |builds| &builds.player);
        let mine = part()
            .child(title)
            .children(problem)
            .children((all.len() > 1).then(|| self.professions(all, player, cx)))
            .child(self.player(player, cx));
        let heroes = part()
            .child(heading("Heroes"))
            .children(self.own_team(cx))
            .children(self.heroes(builds, player, cx));
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(style::GAP))
                .child(mine)
                .child(heroes),
        )
    }

    /// The build of the character that was chosen on the page, or the first one.
    pub fn shown_player(&self) -> Option<&Player> {
        let builds = self.hub.builds()?;
        let chosen = self.shown_build.get(&self.hub.bot()?.path);
        let chosen = chosen.and_then(|place| builds.player.get(*place));
        // A variant can have fewer
        chosen.or(builds.player.first())
    }

    fn professions(&self, all: &[Player], shown: Option<&Player>, cx: &Context<Self>) -> Div {
        let choice = |(place, player): (usize, &Player)| {
            let is_shown = shown.is_some_and(|shown| std::ptr::eq(shown, player));
            let color = rgb(style::profession(player.profession));
            choice(("profession", place), builds::short(player), is_shown, true)
                .text_color(color)
                .when(is_shown, |this| this.border_color(color))
                .on_click(Self::on_view(cx, move |this| {
                    if let Some(bot) = this.hub.bot() {
                        this.shown_build.insert(bot.path.clone(), place);
                    }
                }))
        };
        choices().children(all.iter().enumerate().map(choice))
    }

    fn player(&self, player: Option<&Player>, cx: &Context<Self>) -> Div {
        let Some(player) = player else {
            return muted(match self.hub.growing() {
                Some(growing) if growing.builds => {
                    "In each outpost the bot chooses the best of the skills that the character has learned."
                }
                _ => "This bot sets no build. The character plays with what it has.",
            });
        };
        let equipment = builds::equipment(player);
        let equipment = (!equipment.is_empty()).then(|| {
            div()
                .pt_1()
                .child(small("Equipment").text_color(rgb(style::STRONG)))
                .children(equipment.into_iter().map(small))
        });
        let Some(build) = &player.build else {
            let name = player.profession.map(builds::profession_name);
            let name = name.unwrap_or_else(|| "Any profession".into());
            let text = format!("{name}, with the skills that the character has.");
            return bar(player.profession.map(style_of).unwrap_or(style::LINE))
                .child(div().child(text).children(equipment));
        };
        let template = &build.template;
        let texts = div()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .text_color(rgb(style::STRONG))
                    .child(builds::professions(template)),
            )
            .child(small(builds::attributes(template)))
            .children(equipment);
        let skills = template.skills.into_iter().enumerate();
        let skills = skills.map(|(slot, skill)| {
            let is_elite = skill
                .and_then(skills::info)
                .is_some_and(|info| info.is_elite);
            let color = if is_elite { style::ELITE } else { style::TEXT };
            let name = skill.map(builds::skill_name).unwrap_or_default();
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .child(self.tile(("my-skill", slot), skill, PLAYER_TILE))
                .child(
                    div()
                        .w_full()
                        .text_center()
                        .text_xs()
                        .line_height(px(14.))
                        .text_color(rgb(color))
                        .child(name),
                )
        });
        let top =
            div()
                .flex()
                .gap_3()
                .child(texts)
                .child(self.copy("copy-mine".into(), &build.code, cx));
        bar(style::profession(Some(template.primary))).child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_2()
                .child(top)
                .child(div().flex().gap_1().children(skills)),
        )
    }

    fn heroes(
        &self,
        builds: Option<&Builds>,
        player: Option<&Player>,
        cx: &Context<Self>,
    ) -> Vec<AnyElement> {
        if self.hub.brings_own_team() {
            return self.own_teams(cx);
        }
        let Some(builds) = builds else {
            return Vec::new();
        };
        let note = match builds.party.team {
            Team::None => "None. The character goes alone.",
            Team::Keep => "Your party stays as it is.",
            Team::Bot | Team::User => "This bot sets no heroes.",
        };
        let rows = builds.heroes(player).enumerate();
        let rows = rows.map(|(place, hero)| {
            let build = hero.build.as_ref();
            let build = build.map(|build| (build.code.as_str(), &build.template));
            self.hero(place, builds::hero_name(hero), build, cx)
        });
        let rows: Vec<_> = rows.map(IntoElement::into_any_element).collect();
        match rows.is_empty() {
            true => vec![muted(note).into_any_element()],
            false => rows,
        }
    }

    /// The user's own teams that have somebody in them.
    fn own_teams(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let mut rows = Vec::new();
        let mut place = 0;
        for team in self.hub.teams().all() {
            let heroes = team.heroes().iter().filter(|hero| !hero.name.is_empty());
            let heroes: Vec<_> = heroes.collect();
            if heroes.is_empty() {
                continue;
            }
            rows.push(
                small(format!("Your team for a party of {}", team.size())).into_any_element(),
            );
            for hero in heroes {
                let code = hero.build.trim();
                let template = template::read(code).ok().filter(|_| hero.load_build);
                let build = template.as_ref().map(|template| (code, template));
                rows.push(
                    self.hero(place, hero.name.clone(), build, cx)
                        .into_any_element(),
                );
                place += 1;
            }
        }
        let label = match rows.is_empty() {
            true => {
                let text = "You have not set up a team, so the party stays as it is.";
                rows.push(muted(text).into_any_element());
                "Set up a team"
            }
            false => "Change your teams",
        };
        let link = button("to-teams", label, Look::Plain, true)
            .on_click(Self::on_view(cx, Self::show_teams));
        rows.push(div().flex().child(link).into_any_element());
        rows
    }

    /// Name, skills and attributes. The places only tell apart what is on the same page.
    pub fn hero(
        &self,
        place: usize,
        name: String,
        build: Option<(&str, &Template)>,
        cx: &Context<Self>,
    ) -> Div {
        let color = build.map(|(_, template)| style::profession(Some(template.primary)));
        let what = build.map(|(_, template)| builds::professions(template));
        let names = div()
            .flex_none()
            .w(px(140.))
            .child(div().text_color(rgb(style::STRONG)).child(name))
            .child(small(
                what.unwrap_or_else(|| "With the skills it has".into()),
            ));
        let line = bar(color.unwrap_or(style::LINE))
            .items_center()
            .child(names);
        let Some((code, template)) = build else {
            return line;
        };
        let skills = template.skills.into_iter().enumerate();
        let skills = skills
            .map(|(slot, skill)| self.tile(("hero-skill", place * 8 + slot), skill, HERO_TILE));
        line.flex_wrap()
            .child(div().flex_none().flex().gap_1().children(skills))
            .child(small(builds::attributes(template)).flex_1().min_w(px(110.)))
            .child(self.copy(("copy-hero", place).into(), code, cx))
    }

    /// The picture of a skill, or its initials as long as there is none.
    pub fn tile(
        &self,
        id: impl Into<ElementId>,
        skill: Option<SkillId>,
        size: f32,
    ) -> Stateful<Div> {
        let info = skill.and_then(skills::info);
        let is_elite = info.is_some_and(|info| info.is_elite);
        let color = rgb(style::profession(info.and_then(|info| info.profession)));
        let tile = div()
            .id(id)
            .flex_none()
            .size(px(size))
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .border_1()
            .border_color(rgb(style::LINE))
            .bg(rgb(style::PANEL));
        let Some(skill) = skill else {
            return tile.aria_label("Empty slot").tooltip(hint("Empty slot"));
        };
        let name = builds::skill_name(skill);
        let picture = self.hub.skills().picture(skill);
        let about = About {
            name: name.clone(),
            is_elite,
            text: self.hub.skills().description(skill).map(str::to_owned),
            is_loading: self.hub.skills().loading > 0,
        };
        let tile = tile
            .aria_label(name.clone())
            .when(is_elite, |tile| {
                tile.border_2().border_color(rgb(style::ELITE))
            })
            .tooltip_show_delay(Duration::from_millis(150))
            .tooltip(move |_, cx: &mut App| -> AnyView { cx.new(|_| about.clone()).into() });
        match picture {
            Some(file) => tile.child(img(file.to_owned()).size_full()),
            None => tile
                .text_color(color)
                .when(size < PLAYER_TILE, |tile| tile.text_xs())
                .child(builds::initials(&name)),
        }
    }

    fn copy(&self, id: ElementId, code: &str, cx: &Context<Self>) -> Stateful<Div> {
        let is_copied = self.copied.as_deref() == Some(code);
        let label = if is_copied { "Copied" } else { "Copy" };
        let code = code.to_owned();
        button(id, label, Look::Plain, true)
            .w(px(72.))
            .aria_description("Copies the template code, to paste it into the game")
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(code.clone()));
                this.copied = Some(code.clone());
                cx.notify();
                let code = code.clone();
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(COPIED).await;
                    let _ = this.update(cx, |this, cx| {
                        // Not if another one was copied since
                        if this.copied.as_ref() == Some(&code) {
                            this.copied = None;
                            cx.notify();
                        }
                    });
                })
                .detach();
            }))
    }
}

/// With a line on the left in the colour of the profession.
fn bar(color: u32) -> Div {
    div()
        .flex_none()
        .flex()
        .gap_3()
        .pl_3()
        .border_l_4()
        .border_color(rgb(color))
}

fn style_of(profession: gw_core::Profession) -> u32 {
    style::profession(Some(profession))
}

fn muted(text: &'static str) -> Div {
    div().text_color(rgb(style::MUTED)).child(text)
}

/// What appears next to the mouse on a skill.
#[derive(Clone)]
struct About {
    name: String,
    is_elite: bool,
    /// Costs in the first line, then the description.
    text: Option<String>,
    is_loading: bool,
}

impl Render for About {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let elite = self.is_elite.then(|| {
            div()
                .text_xs()
                .text_color(rgb(style::ELITE))
                .child("Elite skill")
        });
        let (costs, text) = match self.text.as_deref() {
            Some("") => ("", "The wiki has no description."),
            Some(text) => text.split_once('\n').unwrap_or(("", text)),
            None if self.is_loading => ("", "Loading the description..."),
            None => ("", "The description could not be loaded from the wiki."),
        };
        let costs = (!costs.is_empty()).then(|| small(costs.to_owned()));
        div()
            .w(px(340.))
            .p_3()
            .flex()
            .flex_col()
            .gap_1()
            .rounded_md()
            .border_1()
            .border_color(rgb(style::LINE))
            .bg(rgb(style::RAISED))
            .text_sm()
            .text_color(rgb(style::TEXT))
            .child(
                div()
                    .text_color(rgb(style::STRONG))
                    .child(self.name.clone()),
            )
            .children(elite)
            .children(costs)
            .child(div().mt_1().child(text.to_owned()))
    }
}
