//! The pages with the selected bot and the settings.

use std::path::Path;

use gpui::{Context, Div, PathPromptOptions, div, prelude::*, px, rgb};
use gw_core::Profession;
use gw_json::{Allowed, FactionPoints, ItemChoices, Mistake, Status as GeneralStatus};

use crate::bots::{BotFile, BotState};
use crate::hub::{GameState, Hub, Status, StepRow};
use crate::log::clock;
use crate::settings::{DistrictChoice, GameChoice, Growing, LoginChoice, ModeChoice, Side};
use crate::steps::{self, State};
use crate::style::{
    self, GAP, Look, button, choice, choices, heading, pane, row, setting, small, switch,
};
use crate::view::{HubView, Page};

/// Those that a headmaster in Shing Jea Monastery teaches.
const SECOND_PROFESSIONS: [(&str, Profession); 8] = [
    ("Assassin", Profession::Assassin),
    ("Elementalist", Profession::Elementalist),
    ("Mesmer", Profession::Mesmer),
    ("Monk", Profession::Monk),
    ("Necromancer", Profession::Necromancer),
    ("Ranger", Profession::Ranger),
    ("Ritualist", Profession::Ritualist),
    ("Warrior", Profession::Warrior),
];

const GEAR_GOLD: [(&str, u32); 3] = [("10,000", 10_000), ("30,000", 30_000), ("100,000", 100_000)];

impl HubView {
    // The selected bot

    pub fn bot_page(&mut self, cx: &mut Context<Self>) -> Div {
        let route = self.route_map();
        let Some(bot) = self.hub.bot() else {
            return self.first_steps();
        };
        let side = self.hub.side().map(|side| Self::side_choice(side, cx));
        let growing = self.hub.growing().map(|now| Self::growing(now, cx));
        let then = self.after_the_first_part(cx);
        let has_choices = side.is_some() || growing.is_some();
        let campaign = has_choices.then(|| {
            settings("How it is played")
                .children(side)
                .children(growing.into_iter().flatten())
        });
        let delete = self.delete_bot(cx).map(|line| part().child(line));
        page()
            .child(about(bot))
            .children(then)
            .children(campaign)
            .children(self.variants(bot, cx))
            .children(route.map(|map| map.flex_none().h(px(260.))))
            .children(self.builds(cx))
            .child(self.options_choice(cx))
            .children(delete)
    }

    pub fn build_page(&self, cx: &Context<Self>) -> Div {
        let Some(bot) = self.hub.bot() else {
            return page().child(small("Choose a bot in the list to see its builds."));
        };
        let builds = self.builds(cx);
        let none = builds
            .is_none()
            .then(|| small("No builds are known for this bot."));
        page()
            .children(self.variants(bot, cx))
            .children(builds)
            .children(none)
    }

    /// Shown until a bot is chosen.
    fn first_steps(&self) -> Div {
        let game = match self.hub.game_choice() {
            GameChoice::Simulated => {
                "The simulated game is only for trying out this window. To play for real, choose \"Guild Wars\" at the top \
                 left."
            }
            GameChoice::Real => {
                "Start Guild Wars and enter it with a character. It shows up at the top left after a few seconds."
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
                        .text_color(rgb(style::ACCENT))
                        .child((place + 1).to_string()),
                )
                .child(div().flex_1().min_w_0().child(step))
        });
        page().child(part().child(heading("How to start a bot")).children(steps))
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

    fn side_choice(chosen: Side, cx: &Context<Self>) -> Div {
        let sides = [
            ("luxon", "Luxon", Side::Luxon),
            ("kurzick", "Kurzick", Side::Kurzick),
        ];
        let sides = sides.map(|(id, label, side)| {
            choice(id, label, chosen == side, true)
                .on_click(Self::on_press(cx, move |hub| hub.choose_side(side)))
        });
        setting(
            "Side",
            "The story goes one of two ways after Sunjiang District.",
            choices().flex_none().children(sides),
        )
    }

    /// What the user can choose for the time when the first part of a campaign is over.
    fn after_the_first_part(&self, cx: &Context<Self>) -> Option<Div> {
        let part = self.hub.first_part()?;
        let stories = self.hub.other_campaigns().into_iter().map(|story| {
            let help = match story.is_complete {
                true => "This character has played it to its end.",
                false if story.name == "EotN" => {
                    "From level 10 on. It gives six heroes, and it can be played by every character."
                }
                false => "From the place where characters of other campaigns get off the ship.",
            };
            let (name, label) = (story.name, story.label);
            let press = Self::on_press(cx, move |hub: &mut Hub| hub.switch_story(&name));
            setting(label, help, switch(label, label, story.is_chosen).on_click(press))
        });
        let rest = switch("rest", "The rest of this campaign", self.hub.wants_rest())
            .on_click(Self::on_press(cx, Hub::switch_rest));
        let rest = setting(
            "The rest of this campaign",
            "It comes last. Without it, the bot stops when everything else is done.",
            rest,
        );
        Some(
            settings("After the first part")
                .child(small(format!(
                    "The first part of this campaign is called \"{part}\". What you switch on here comes after it, one after \
                     the other."
                )))
                .children(stories)
                .child(rest),
        )
    }

    /// What becomes of a new character.
    fn growing(now: Growing, cx: &Context<Self>) -> Vec<Div> {
        let change = |change: fn(&mut Growing)| {
            Self::on_press(cx, move |hub: &mut Hub| hub.change_growing(change))
        };
        let on_or_off = |id, name, help: &'static str, is_on, press| {
            setting(name, help, switch(id, name, is_on).on_click(change(press)))
        };
        let best = choice("second-best", "Best fit", now.second.is_none(), true)
            .on_click(change(|growing| growing.second = None));
        let seconds = SECOND_PROFESSIONS.map(|(label, profession)| {
            choice(label, label, now.second == Some(profession), true)
                .on_click(Self::on_press(cx, move |hub| {
                    hub.change_growing(|growing| growing.second = Some(profession))
                }))
        });
        let limits = GEAR_GOLD.map(|(label, gold)| {
            choice(label, label, now.gear_gold == gold, true)
                .on_click(Self::on_press(cx, move |hub| {
                    hub.change_growing(|growing| growing.gear_gold = gold)
                }))
        });
        vec![
            setting(
                "Second profession",
                "The campaign does the quests of its headmaster. It changes nothing for a character that has one.",
                choices().child(best).children(seconds),
            ),
            on_or_off(
                "builds",
                "Builds for its level",
                "In each outpost the best of the skills that it has learned. A build of your own team comes first, once it knows \
                 all skills of it.",
                now.builds,
                |growing| growing.builds ^= true,
            ),
            on_or_off(
                "skills",
                "Buy skills",
                "From trainers on the way, with the gold that the character carries.",
                now.skills,
                |growing| growing.skills ^= true,
            ),
            on_or_off(
                "armor",
                "Craft armor",
                "In Shing Jea Monastery and Kaineng Center, if it is better than what the character wears.",
                now.armor,
                |growing| growing.armor ^= true,
            ),
            on_or_off(
                "weapons",
                "Craft weapons",
                "In the same towns.",
                now.weapons,
                |growing| growing.weapons ^= true,
            ),
            setting(
                "Gold for armor and weapons",
                "The most for one town, materials included. It is taken out of the storage chest, and what is left goes back.",
                choices().flex_none().children(limits),
            ),
            on_or_off(
                "mercenaries",
                "Mercenary heroes",
                "Those in your own team come along from Kaineng Center on.",
                now.mercenaries,
                |growing| growing.mercenaries ^= true,
            ),
            on_or_off(
                "quick-heroes",
                "Get Ogden, Vekk, Gwen and M.O.X.",
                "A trip from Kaineng Center to the Eye of the North once the character has level 10. They fill your team before \
                 henchmen do, and so do the heroes of the Eye of the North story.",
                now.quick_heroes,
                |growing| growing.quick_heroes ^= true,
            ),
            on_or_off(
                "side-quests",
                "Side quests",
                "Six on Shing Jea Island. Without them the character gets to Kaineng Center sooner.",
                now.side_quests,
                |growing| growing.side_quests ^= true,
            ),
        ]
    }

    // The steps

    pub fn steps_page(&self, cx: &Context<Self>) -> Div {
        let Some(bot) = self.hub.stepping() else {
            return page().child(small("Choose a bot in the list to see its steps."));
        };
        let page = page();
        let Some(walk) = self.hub.walk() else {
            return page.child(self.campaign(cx));
        };
        let rows = walk.rows();
        if bot.state == BotState::Planned {
            return page.child(small(
                "Nothing plays this mission here, so it has no steps.",
            ));
        }
        let note = match (walk.is_complete(), rows.is_empty()) {
            (true, _) => None,
            (false, true) => Some("The steps show up here as soon as the bot reports them."),
            (false, false) => Some("More steps show up here while the bot runs."),
        };
        let status = self.hub.client().map(|client| client.status());
        let rows = rows.into_iter().map(|step| bot_step(step, status.as_ref()));
        let note = note.map(|note| small(note).px_3().py_2());
        page.child(pane().py_1().children(rows).children(note))
    }

    fn campaign(&self, cx: &Context<Self>) -> Div {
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
        let rows = rows.flat_map(|(place, mut step)| {
            let part = step.part.take();
            let part = part.map(|name| div().pt_3().pb_1().child(heading(name)));
            part.into_iter().chain([Self::step(place, step, cx)])
        });
        part()
            .child(title)
            .child(small(
                "Press a step to go on with it. The campaign stops by itself after a step marked with \"Stop after\".",
            ))
            .children(problem)
            .child(div().flex().flex_col().children(rows))
    }

    fn step(place: usize, step: StepRow, cx: &Context<Self>) -> Div {
        let (word, color) = match (step.is_next, step.is_done) {
            (true, true) => ("Done, next", style::ACCENT),
            (true, false) => ("Next", style::ACCENT),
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
        let allow = |id, name, help: &'static str, is_on, change: fn(&mut Allowed)| {
            let switch = switch(id, name, is_on)
                .on_click(Self::on_press(cx, move |hub| hub.change_allowed(change)));
            setting(name, help, switch)
        };
        let always = [
            allow(
                "trifecta",
                "Heroes' Trifecta",
                "Also in bots that do not ask for it. If consets are on too, bots use them once no Trifecta is left.",
                allowed.trifecta,
                |allowed| allowed.trifecta ^= true,
            ),
            allow(
                "feast",
                "Empowering Feast",
                "Also in bots that do not ask for it.",
                allowed.feast,
                |allowed| allowed.feast ^= true,
            ),
            allow(
                "scouting",
                "Bird's Eye Compass and Stalker's Ration",
                "Also in bots that do not ask for them. Those that are never used up go first.",
                allowed.scouting_items,
                |allowed| allowed.scouting_items ^= true,
            ),
        ];

        let general = self.hub.general();
        let weapons = [None, Some(1), Some(2), Some(3), Some(4)].map(|set: Option<u8>| {
            let label = set.map_or("As it is".to_owned(), |set| set.to_string());
            let place = u64::from(set.unwrap_or(0));
            choice(("weapons", place), label, general.weapon_set == set, true).on_click(
                Self::on_press(cx, move |hub| {
                    hub.change_general(|general| general.weapon_set = set);
                }),
            )
        });
        let points = [
            (FactionPoints::Donate, "Donate"),
            (FactionPoints::Materials, "Amber or jade"),
            (FactionPoints::Scrolls, "Scrolls"),
        ];
        let points = points.map(|(points, label)| {
            choice(label, label, general.faction_points == points, true)
                .on_click(Self::on_press(cx, move |hub| {
                    hub.change_general(|general| general.faction_points = points)
                }))
        });
        let statuses = [
            (0u64, None, "As it is"),
            (1, Some(GeneralStatus::Offline), "Offline"),
            (2, Some(GeneralStatus::Online), "Online"),
        ];
        let statuses = statuses.map(|(place, status, label)| {
            choice(("status", place), label, general.status == status, true).on_click(
                Self::on_press(cx, move |hub| {
                    hub.change_general(|general| general.status = status);
                }),
            )
        });
        let flash = switch("flash", "Blink on a whisper", general.flash_whispers).on_click(
            Self::on_press(cx, |hub| {
                hub.change_general(|general| general.flash_whispers ^= true);
            }),
        );

        let storage = button(
            "open-storage",
            "Open",
            Look::Plain,
            self.hub.can_open_storage(),
        )
        .on_click(Self::on_press(cx, |hub| hub.open_storage()));
        let client = settings("The selected client");
        let client = match self.hub.draws() {
            None => client.child(small("Choose a game client on the left.")),
            Some(draws) => client
                .child(setting(
                    "Storage chest",
                    "Opens its window, if no bot is running. In explorable areas you can only look.",
                    storage,
                ))
                .child(setting(
                    "Draw the game",
                    "Turned off, the game goes on and needs less of your computer, but its picture stands still. Turned on again \
                     when a bot ends and when you close this window.",
                    switch("draw", "Draw the game", draws)
                        .on_click(Self::on_press(cx, Hub::switch_drawing)),
                )),
        };

        let run_log = switch(
            "run-log",
            "Write each run to a file",
            self.hub.writes_runs(),
        )
        .on_click(Self::on_press(cx, Hub::switch_run_log));

        let recording = switch("recording", "Record each run", self.hub.records_runs())
            .on_click(Self::on_press(cx, Hub::switch_recording));

        let all_bots = settings("For all bots, also those with options of their own")
                    .child(setting(
                        "Status for friends",
                        "Changed when you start a bot. It stays like that afterwards.",
                        choices().flex_none().children(statuses),
                    ))
                    .child(setting(
                        "Blink on a whisper",
                        "The taskbar button of the game blinks while a bot runs and you look at something else. What it says and who \
                         sent it is not read.",
                        flash,
                    ));
        let files = settings("Files")
            .child(setting(
                "Write each run to a file",
                "In the folder logs/runs, for looking up later what a bot did.",
                run_log,
            ))
            .child(setting(
                "Record each run",
                "Where everybody was and the skills they used, in the folder logs/recordings.",
                recording,
            ));

        let travelling = settings("Travelling")
            .child(setting(
                "Mode",
                "For bots that do not choose it themselves.",
                choices().flex_none().children(modes),
            ))
            .child(setting("District", "Where bots travel to.", districts))
            .children(all_districts.map(|all| all.py_2()));
        let use_up = settings("Bots may use up")
            .child(setting("Consets", "Only in hard mode.", conset))
            .child(setting("Summoning stones", "If you carry some.", stone))
            .child(setting(
                "Food and others",
                "Those that a bot asks for.",
                other,
            ))
            .children(always);
        let weapons = settings("Weapons and faction points")
            .child(setting(
                "Weapon set",
                "Taken in hand before each run. A bot that asks for another one still gets it.",
                choices().flex_none().children(weapons),
            ))
            .child(setting(
                "Faction points",
                "What bots do with them when there is no room for more: donate them to your alliance, or buy amber or jade, or \
                 passage scrolls.",
                choices().flex_none().children(points),
            ));
        let (left, right) = match self.hub.changes_own_options() {
            true => (vec![travelling, weapons], vec![use_up]),
            false => (
                vec![travelling, use_up, self.reset(cx)],
                vec![weapons, all_bots, client, files],
            ),
        };
        columns(self.is_wide, left, right)
    }

    fn reset(&self, cx: &Context<Self>) -> Div {
        let reset = |id, label, look, is_on| {
            button(id, label, look, is_on).on_click(Self::on_press(cx, Hub::reset_settings))
        };
        let line = match self.hub.asks_to_reset() {
            true => {
                // Where Reset was, so that a double click resets nothing
                let keep = button("keep-settings", "Keep them", Look::Plain, true)
                    .min_w(px(RESET))
                    .on_click(Self::on_press(cx, Hub::keep_settings));
                let reset = reset("confirm-reset", "Reset them", Look::Main, true);
                setting(
                    "Reset all settings?",
                    // Not longer, or the page grows below its end
                    "Also those of single bots. A copy is kept in conf.",
                    div().flex_none().flex().gap_2().child(reset).child(keep),
                )
            }
            false => {
                let why_not = self.hub.why_not_reset();
                setting(
                    "All settings to default",
                    why_not.unwrap_or(
                        "For all bots. Your teams, presets, loot files, recorded bots and the list of games stay.",
                    ),
                    reset("reset", "Reset", Look::Plain, why_not.is_none()).min_w(px(RESET)),
                )
            }
        };
        settings("Reset").child(line)
    }

    // Starting the game, and several clients at once

    pub fn games_page(&self, cx: &Context<Self>) -> Div {
        let games = self.hub.games().iter().enumerate().map(|(place, program)| {
            let folder = program.parent().unwrap_or(program).display().to_string();
            let label = match self.hub.game_state(program) {
                GameState::Closed => "Start",
                GameState::Starting => "Starting",
                GameState::Open => "Open",
            };
            let can_start = self.hub.can_start_game(program);
            let (to_start, to_remove) = (program.clone(), program.clone());
            let start = button(("start-game", place), label, Look::Main, can_start)
                .on_click(Self::on_press(cx, move |hub| hub.start_game(&to_start)));
            let remove = button(("remove-game", place), "Remove", Look::Quiet, true)
                .on_click(Self::on_press(cx, move |hub| hub.remove_game(&to_remove)));
            let logins = [
                (0, "Normal", LoginChoice::Normal),
                (1, "Portal", LoginChoice::Portal),
                (2, "Steam", LoginChoice::Steam),
            ];
            let chosen = self.hub.login(program);
            let logins = logins.into_iter().map(|(number, label, login)| {
                let program = program.clone();
                choice(("login", place * 3 + number), label, chosen == login, true)
                    .aria_label(format!("Login: {label}"))
                    .on_click(Self::on_press(cx, move |hub| {
                        hub.choose_login(&program, login);
                    }))
            });
            div()
                .py_2()
                .flex()
                .items_center()
                .gap_2()
                .child(div().flex_1().min_w_0().truncate().child(folder))
                .child(choices().flex_none().children(logins))
                .child(start)
                .child(remove)
        });
        let add = button("add-game", "Add Gw.exe", Look::Plain, true)
            .on_click(cx.listener(|_, _, _, cx| Self::ask_for_game(cx)));
        let problem = self
            .hub
            .start_problem()
            .map(|problem| div().text_color(rgb(style::RED)).child(problem.to_owned()));
        let hide = switch("hide", "Do not draw followers", self.hub.hides_followers())
            .on_click(Self::on_press(cx, Hub::switch_hide_followers));

        page()
            .child(
                settings("Start Guild Wars")
                    .child(small(
                        "Each client that runs at the same time needs its own copy of the whole game folder. You log in \
                         yourself: nothing is stored here.",
                    ))
                    .child(small(
                        "Login: \"Portal\" starts the game with \"-provider Portal\", for an ArenaNet account in a copy from \
                         Steam. \"Steam\" uses the account that is signed in to Steam, which has to run.",
                    ))
                    .children(games)
                    .children(problem)
                    .child(div().py_2().flex().child(add)),
            )
            .child(settings("Followers").child(setting(
                "Do not draw them",
                "Their game goes on, but its picture stands still until you stop them. For those who follow from now on.",
                hide,
            )))
    }

    fn ask_for_game(cx: &Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            // Nothing was chosen, or the window is gone
            let Ok(Ok(Some(chosen))) = chosen.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                chosen
                    .into_iter()
                    .for_each(|program| this.hub.add_game(program));
                cx.notify();
            });
        })
        .detach();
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
                this.hub.change_own_options(false);
                this.page = Page::Log;
            }
        }));
        let change = button("change-loot", "Change them", Look::Plain, true)
            .on_click(Self::on_view(cx, |this| this.open_page(Page::Loot)));
        let full = settings("When the bags are too full, bots may").children(uses);
        let loot = settings("Loot settings")
            .child(
                small("They say what is picked up, and what is done with each kind of item. The files are in conf/loot.")
                    .pt_2(),
            )
            .child(choices().py_2().children(files))
            .child(setting(
                "What is on in this file",
                "All kinds of items, to pick up, salvage, sell, buy and store.",
                change,
            ))
            .child(setting(
                "Try it first",
                "Says what would happen to each item in your bags, without changing anything.",
                show,
            ));
        let more = settings("More").children(more).child(setting(
            "Bags that may be cleared",
            "Counted from the first one. The others are not touched.",
            choices().flex_none().children(bags),
        ));
        columns(self.is_wide, vec![full, more], vec![loot])
    }
}

/// How wide the button on the right is, for the reset of all settings.
const RESET: f32 = 96.;

pub fn page() -> Div {
    // Longer lines are hard to read
    div().max_w(px(900.)).flex().flex_col().gap(px(GAP))
}

/// Of a page.
pub fn part() -> Div {
    pane().flex_none().px_3().py_2p5().gap_2()
}

/// Settings that belong together.
pub fn settings(name: &'static str) -> Div {
    let head = div().min_h(px(32.)).flex().items_center();
    let head = head.border_b_1().border_color(rgb(style::LINE));
    pane()
        .flex_none()
        .px_3()
        .pb_1()
        .child(head.child(heading(name)))
}

/// Two next to each other if there is room, or else one below the other.
fn columns(is_wide: bool, left: Vec<Div>, right: Vec<Div>) -> Div {
    let column = |parts| {
        let column = div().flex().flex_col().gap(px(GAP)).children(parts);
        column.when(is_wide, |column| column.flex_1().min_w_0())
    };
    div()
        .flex()
        .when(!is_wide, |both| both.flex_col())
        .items_stretch()
        .gap(px(GAP))
        .child(column(left))
        .child(column(right))
}

/// A step of a bot. Unlike those of a campaign, a run cannot begin with it.
fn bot_step(step: steps::Row, status: Option<&Status>) -> Div {
    let (word, color) = match (step.state, status) {
        (State::Open, _) => ("", style::MUTED),
        (State::Done, _) => ("Done", style::GREEN),
        (State::LeftOut, _) => ("Left out", style::MUTED),
        (State::Now, Some(Status::Failed | Status::Closed)) => ("Failed here", style::RED),
        (State::Now, Some(Status::Stopped)) => ("Stopped here", style::AMBER),
        (State::Now, _) => ("Now", style::BLUE),
    };
    let is_now = step.state == State::Now;
    let text = match step.state {
        State::Now => style::STRONG,
        State::Done => style::TEXT,
        State::Open | State::LeftOut => style::MUTED,
    };
    div()
        .flex_none()
        .min_h(px(30.))
        .px_2()
        .flex()
        .items_center()
        .gap_3()
        .border_l_2()
        .border_color(gpui::transparent_black())
        .when(is_now, |this| {
            this.border_color(rgb(color)).bg(rgb(style::RAISED))
        })
        .child(
            div()
                .flex_none()
                .w(px(20.))
                .text_color(rgb(style::MUTED))
                .child(step.number.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(rgb(text))
                .child(step.name),
        )
        .children(step.took.map(|took| small(clock(took)).flex_none()))
        .child(
            div()
                .flex_none()
                .w(px(80.))
                .text_xs()
                .text_color(rgb(color))
                .child(word),
        )
}

/// `Farms (weapons, gifts for Nicholas)`
fn category_of(bot: &BotFile) -> String {
    let names = bot.gives.iter().map(|it| it.name());
    let others = names.filter(|name| *name != bot.category);
    // For the middle of a sentence
    let small = |name: &str| format!("{}{}", name[..1].to_lowercase(), &name[1..]);
    let others: Vec<_> = others.map(small).collect();
    match others.is_empty() {
        true => bot.category.clone(),
        false => format!("{} ({})", bot.category, others.join(", ")),
    }
}

/// What the bot does, and why it cannot be started.
fn about(bot: &BotFile) -> Div {
    let mut facts = vec![category_of(bot)];
    facts.extend(bot.start.as_ref().map(|start| format!("starts in {start}")));
    facts.extend(bot.duration.map(|duration| match duration.as_secs() / 60 {
        0 => "less than a minute per run".into(),
        minutes => format!("about {minutes} min per run"),
    }));
    let is_file_wrong = matches!(bot.state, BotState::Mistakes | BotState::NotBuiltYet);
    let reason = match bot.state {
        BotState::Ready => None,
        BotState::NotBuiltYet => Some(("Not built yet, so it cannot be started:", style::AMBER)),
        BotState::Planned => Some((
            "No bot plays this mission yet, so it cannot be started.",
            style::AMBER,
        )),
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
        .child(small(facts.join(", ")))
        .children(
            bot.description
                .clone()
                .map(|text| div().mt_1().line_height(px(22.)).child(text)),
        )
        .children(reason.map(|(reason, color)| div().mt_1().text_color(rgb(color)).child(reason)))
        .children(problems)
        .when(is_file_wrong, |this| {
            this.child(small(bot.path.display().to_string()))
        })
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
