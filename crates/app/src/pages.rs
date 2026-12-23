//! The pages with the selected bot and the settings.

use std::path::Path;

use gpui::{Context, Div, div, prelude::*, px, rgb};
use gw_json::teams::Teams;
use gw_json::{ItemChoices, Mistake};

use crate::bots::{BotFile, BotState};
use crate::hub::{Hub, StepRow};
use crate::settings::{DistrictChoice, GameChoice, ModeChoice, Side};
use crate::style::{self, Look, button, choice, choices, heading, row, setting, small, switch};
use crate::view::{HubView, Page};

impl HubView {
    // The selected bot

    pub fn bot_page(&self, cx: &Context<Self>) -> Div {
        let Some(bot) = self.hub.bot() else {
            return self.first_steps();
        };
        page()
            .child(about(bot))
            .children(self.variants(bot, cx))
            .children(bot.has_own_team.then(|| teams(self.hub.teams())))
            .when(bot.campaign.is_some(), |page| page.child(self.campaign(cx)))
    }

    /// Shown until a bot is chosen.
    fn first_steps(&self) -> Div {
        let game = match self.hub.game_choice() {
            GameChoice::Simulated => {
                "The simulated game is only for trying out this window. To play for real, choose \"Guild Wars\" at the top \
                 left."
            }
            GameChoice::Real => {
                "Start Guild Wars and enter it with a character. Then press \"Refresh\" at the top left."
            }
        };
        let steps = [
            game,
            "Choose the character that the bot should play.",
            "Choose a bot in the list. Read here what it does and what it needs, and press \"Start\".",
        ];
        let steps = steps.into_iter().enumerate().map(|(place, step)| {
            div()
                .flex()
                .gap_3()
                .child(
                    div()
                        .flex_none()
                        .w(px(16.))
                        .text_color(rgb(style::BRASS))
                        .child((place + 1).to_string()),
                )
                .child(div().flex_1().min_w_0().child(step))
        });
        page()
            .child(title("How to start a bot"))
            .child(div().flex().flex_col().gap_2().children(steps))
    }

    fn variants(&self, bot: &BotFile, cx: &Context<Self>) -> Option<Div> {
        if bot.variants.is_empty() {
            return None;
        }
        let chosen = self.hub.variant();
        let as_it_is = choice("no-variant", "Standard", chosen.is_none(), true)
            .on_click(Self::on_press(cx, |hub| hub.choose_variant(None)));
        let variants = bot.variants.iter().enumerate().map(|(place, name)| {
            let is_chosen = chosen == Some(name);
            let name = name.clone();
            choice(("variant", place), name.clone(), is_chosen, true).on_click(Self::on_press(
                cx,
                move |hub| {
                    hub.choose_variant(Some(&name));
                },
            ))
        });
        let choices = choices().child(as_it_is).children(variants);
        Some(part().child(heading("Variant")).child(choices))
    }

    fn campaign(&self, cx: &Context<Self>) -> Div {
        let sides = [
            ("no-side", "None", None),
            ("luxon", "Luxon", Some(Side::Luxon)),
            ("kurzick", "Kurzick", Some(Side::Kurzick)),
        ];
        let sides = sides.into_iter().map(|(id, label, side)| {
            choice(id, label, self.hub.side() == side, true)
                .on_click(Self::on_press(cx, move |hub| hub.choose_side(side)))
        });
        let sides = setting(
            "Side in Factions",
            "Steps for only one side are left out unless it is chosen here.",
            choices().flex_none().children(sides),
        );

        let label = match self.hub.asks_to_clear() {
            true => "Press again to clear",
            false => "Clear checkmarks",
        };
        let clear = button("clear", label, Look::Plain, self.hub.can_change_progress())
            .on_click(Self::on_press(cx, Hub::clear_checkmarks));
        let steps = self.hub.steps();
        let done = steps.iter().filter(|step| step.is_done).count();
        let count = small(format!("{done} of {} done", steps.len()));
        let title = div()
            .flex()
            .items_center()
            .gap_3()
            .child(heading("Steps"))
            .child(count)
            .child(div().flex_1())
            .child(clear);
        let problem = self
            .hub
            .progress_problem()
            .map(|problem| div().text_color(rgb(style::RED)).child(problem.to_owned()));
        let rows = steps.into_iter().enumerate();
        let rows = rows.map(|(place, step)| Self::step(place, step, cx));
        part()
            .child(sides)
            .child(title)
            .child(small(
                "Press a step to go on with it. The campaign stops by itself after a step marked with \"Stop after\".",
            ))
            .children(problem)
            .child(div().flex().flex_col().children(rows))
    }

    fn step(place: usize, step: StepRow, cx: &Context<Self>) -> Div {
        let (word, color) = match (step.is_next, step.is_done) {
            (true, true) => ("Done, next", style::BRASS),
            (true, false) => ("Next", style::BRASS),
            (false, true) => ("Done", style::GREEN),
            (false, false) => ("", style::MUTED),
        };
        let index = step.index;
        let label = match step.is_last {
            true => "Stops after",
            false => "Stop after",
        };
        let look = if step.is_last {
            Look::Plain
        } else {
            Look::Quiet
        };
        let last = button(("last-step", place), label, look, true)
            .w(px(96.))
            .text_xs()
            .aria_selected(step.is_last)
            .on_click(Self::on_press(cx, move |hub| hub.switch_last_step(index)));
        let step = row(("step", place), step.is_next)
            .flex_1()
            .min_w_0()
            .child(div().flex_1().min_w_0().truncate().child(step.label))
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(rgb(color))
                    .child(word),
            )
            .on_click(Self::on_press(cx, move |hub| hub.go_on_with(index)));
        div().flex().items_center().gap_1().child(step).child(last)
    }

    // The settings

    pub fn settings_page(&self, cx: &Context<Self>) -> Div {
        let modes = [(ModeChoice::Normal, "Normal"), (ModeChoice::Hard, "Hard")];
        let modes = modes.into_iter().map(|(mode, label)| {
            choice(label, label, self.hub.mode() == mode, true)
                .on_click(Self::on_press(cx, move |hub| hub.choose_mode(mode)))
        });

        let chosen = self.hub.district();
        let mut names = DistrictChoice::ALL.into_iter();
        let name = names.find(|(district, _)| *district == chosen);
        let name = name.map_or("", |(_, name)| name);
        let districts = button("districts", name, Look::Plain, true)
            .aria_label(format!("District: {name}. Change it"))
            .aria_expanded(self.show_districts)
            .gap_2()
            .child(style::arrow(self.show_districts))
            .on_click(Self::on_view(cx, |this| this.show_districts ^= true));
        let all_districts = self.show_districts.then(|| {
            let all = DistrictChoice::ALL.into_iter().enumerate();
            choices().children(all.map(|(place, (district, label))| {
                choice(("district", place), label, district == chosen, true)
                    .on_click(Self::on_press(cx, move |hub| hub.choose_district(district)))
            }))
        });

        let allowed = self.hub.allowed();
        let conset =
            switch("conset", "Consets", allowed.conset).on_click(Self::on_press(cx, |hub| {
                hub.change_allowed(|allowed| allowed.conset ^= true);
            }));
        let stone = switch("stone", "Summoning stones", allowed.summoning_stone).on_click(
            Self::on_press(cx, |hub| {
                hub.change_allowed(|allowed| allowed.summoning_stone ^= true);
            }),
        );
        let other =
            switch("other", "Food and others", allowed.other).on_click(Self::on_press(cx, |hub| {
                hub.change_allowed(|allowed| allowed.other ^= true);
            }));
        let run_log = switch(
            "run-log",
            "Write each run to a file",
            self.hub.writes_runs(),
        )
        .on_click(Self::on_press(cx, Hub::switch_run_log));

        page()
            .child(small("Changes count from the next run on."))
            .child(
                settings("Travelling")
                    .child(setting(
                        "Mode",
                        "For bots that do not choose it themselves.",
                        choices().flex_none().children(modes),
                    ))
                    .child(setting("District", "Where bots travel to.", districts))
                    .children(all_districts.map(|all| all.py_2())),
            )
            .child(
                settings("Bots may use up")
                    .child(setting("Consets", "Only in hard mode.", conset))
                    .child(setting("Summoning stones", "If you carry some.", stone))
                    .child(setting(
                        "Food and others",
                        "Those that a bot asks for.",
                        other,
                    )),
            )
            .child(settings("Files").child(setting(
                "Write each run to a file",
                "In the folder logs/runs, for looking up later what a bot did.",
                run_log,
            )))
    }

    // What may be done with the items in the bags

    pub fn items_page(&self, cx: &Context<Self>) -> Div {
        let items = self.hub.items();
        let permitted = items.permitted;
        let item_switch = |id, name, help: &'static str, is_on, change: fn(&mut ItemChoices)| {
            let switch = switch(id, name, is_on)
                .on_click(Self::on_press(cx, move |hub| hub.change_items(change)));
            setting(name, help, switch)
        };
        let uses = [
            item_switch(
                "identify",
                "Identify",
                "Buys identification kits if none is left.",
                permitted.identify,
                |items| items.permitted.identify ^= true,
            ),
            item_switch(
                "salvage",
                "Salvage",
                "Salvaged items are gone for good. Buys salvage kits if none is left.",
                permitted.salvage,
                |items| items.permitted.salvage ^= true,
            ),
            item_switch(
                "sell",
                "Sell and buy",
                "Sold items are gone for good. Also buys what the loot settings want.",
                permitted.sell,
                |items| items.permitted.sell ^= true,
            ),
            item_switch(
                "store",
                "Store",
                "Puts items and gold into your storage chest.",
                permitted.store,
                |items| items.permitted.store ^= true,
            ),
        ];
        let more = [
            item_switch(
                "every-run",
                "Before every run",
                "Identifies and salvages each time, not only when the bags are too full. Both only if allowed above.",
                items.every_run,
                |items| items.every_run ^= true,
            ),
            item_switch(
                "sort",
                "Sort the bags",
                "When the bags are cleared.",
                items.sort,
                |items| items.sort ^= true,
            ),
        ];
        let bags = (1..=5u8).map(|bags| {
            choice(
                ("bags", u64::from(bags)),
                bags.to_string(),
                items.bags == bags,
                true,
            )
            .on_click(Self::on_press(cx, move |hub| {
                hub.change_items(|items| items.bags = bags)
            }))
        });
        let files = self.hub.loot_files().into_iter().enumerate();
        let files = files.map(|(place, (name, is_chosen))| {
            choice(("loot-file", place), name.clone(), is_chosen, true)
                .on_click(Self::on_press(cx, move |hub| hub.choose_loot_file(&name)))
        });
        let show = button(
            "show-items",
            "Show in the log",
            Look::Plain,
            self.hub.can_show_items(),
        )
        .on_click(Self::on_view(cx, |this| {
            if this.hub.can_show_items() {
                this.hub.show_items();
                this.page = Page::Log;
            }
        }));
        page()
            .child(small("Changes count from the next run on."))
            .child(
                settings("When the bags are too full, bots may").children(uses),
            )
            .child(
                settings("Loot settings")
                    .child(small(
                        "They say what is picked up, and what is done with each kind of item. The files are in conf/loot.",
                    ))
                    .child(choices().py_2().children(files))
                    .child(setting(
                        "Try it first",
                        "Says what would happen to each item in your bags, without changing anything.",
                        show,
                    )),
            )
            .child(
                settings("More")
                    .children(more)
                    .child(setting(
                        "Bags that may be cleared",
                        "Counted from the first one. The others are not touched.",
                        choices().flex_none().children(bags),
                    )),
            )
    }
}

fn page() -> Div {
    // Longer lines are hard to read
    div().max_w(px(720.)).p_4().flex().flex_col().gap_5()
}

/// Of a page.
fn part() -> Div {
    div().flex_none().flex().flex_col().gap_2()
}

/// Settings that belong together.
fn settings(name: &'static str) -> Div {
    div().flex_none().flex().flex_col().child(heading(name))
}

fn title(text: impl Into<gpui::SharedString>) -> Div {
    div()
        .text_xl()
        .text_color(rgb(style::STRONG))
        .child(text.into())
}

/// What the bot does, and why it cannot be started.
fn about(bot: &BotFile) -> Div {
    let mut facts = vec![bot.category.clone()];
    facts.extend(bot.start.as_ref().map(|start| format!("starts in {start}")));
    let steps = bot.campaign.as_ref().map(|campaign| campaign.steps.len());
    facts.extend(steps.map(|steps| format!("{steps} steps")));
    facts.extend(bot.duration.map(|duration| match duration.as_secs() / 60 {
        0 => "less than a minute per run".into(),
        minutes => format!("about {minutes} min per run"),
    }));
    let reason = match bot.state {
        BotState::Ready => None,
        BotState::NotBuiltYet => Some(("Not built yet, so it cannot be started:", style::AMBER)),
        BotState::Python => Some((
            "This bot needs Python: the program gw-python has to be in the same folder as this one.",
            style::AMBER,
        )),
        BotState::Mistakes => Some(("Mistakes in the file, to be corrected first:", style::RED)),
    };
    let problems = bot.problems.iter().map(|one| {
        let file = one.file.file_name().filter(|_| bot.campaign.is_some());
        problem(one, file.map(Path::new))
    });
    part()
        .child(title(bot.name.clone()))
        .child(small(facts.join(", ")))
        .children(
            bot.description
                .clone()
                .map(|text| div().mt_1().line_height(px(22.)).child(text)),
        )
        .children(reason.map(|(reason, color)| div().mt_1().text_color(rgb(color)).child(reason)))
        .children(problems)
        .when(bot.state != BotState::Ready, |this| {
            this.child(small(bot.path.display().to_string()))
        })
}

/// The user's own teams: one line for each that has somebody in it.
fn teams(teams: &Teams) -> Div {
    let lines = [4, 6, 8].into_iter().filter_map(|size| {
        let team = teams.team(size)?;
        let names = team.heroes().iter().map(|hero| hero.name.as_str());
        let names: Vec<_> = names.filter(|name| !name.is_empty()).collect();
        (!names.is_empty()).then(|| format!("Party of {size}: {}", names.join(", ")))
    });
    let mut lines: Vec<_> = lines.collect();
    if lines.is_empty() {
        lines.push(
            "You have not set up a team, so the party stays as it is. Teams are in conf/teams.json."
                .into(),
        );
    }
    let lines = lines.into_iter().map(|line| div().child(line));
    part().child(heading("Your team")).children(lines)
}

/// The file is named where there are several.
fn problem(problem: &Mistake, file: Option<&Path>) -> Div {
    let line = problem.line.map(|line| format!("Line {line}"));
    let text = match problem.place.as_str() {
        "" => problem.reason.clone(),
        place => format!("{place}: {}", problem.reason),
    };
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
        .children(file.map(|file| div().flex_none().child(file.display().to_string())))
        .child(div().flex_1().min_w_0().child(text))
}
