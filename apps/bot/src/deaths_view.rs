//! Why somebody of the party has died: when, by what, where everybody stood, and what the simulation says would have saved them.

use std::time::Instant;

use gpui::{
    AnyElement, Context, Div, FontWeight, PathBuilder, Role, canvas, div, point, prelude::*, px,
    relative, rgb,
};
use gw_core::SkillId;

use crate::again::{Told, Trials, Wish};
use crate::builds::skill_name;
use crate::deaths::{self, Story};
use crate::replay::Replay;
use crate::style::{
    self, GAP, Look, button, choice, choices, pane, pane_head, progress, row, small,
};
use crate::view::HubView;

/// The lists on both sides of the map.
const LEFT: f32 = 200.;
const RIGHT: f32 = 310.;
/// The map, if everything is below each other.
const MAP: f32 = 300.;
/// The line of one member.
const LINE: f32 = 22.;

impl HubView {
    /// Below the head of the recording.
    pub fn deaths_pane(&self, cx: &Context<Self>) -> Div {
        let text = |text: String| pane().flex_1().p_3().child(text);
        let replay = match self.hub.replay() {
            None => return text("Reading the recording...".into()),
            Some(Err(error)) => return text(format!("This recording cannot be read: {error}")),
            Some(Ok(replay)) => replay,
        };
        match self.hub.deaths() {
            None => return text("Looking for what hit whom...".into()),
            Some(Err(error)) => return text(format!("The deaths cannot be read: {error}")),
            Some(Ok(_)) => {}
        }
        let Some((_, story)) = self.hub.story() else {
            return text("Nobody of the party died.".into());
        };
        let parts = div().flex_1().min_w_0().min_h_0().flex().gap(px(GAP));
        if self.is_wide {
            let side = div().flex_none().w(px(RIGHT)).flex().flex_col();
            return parts
                .child(self.deaths_list(cx).flex_none().w(px(LEFT)))
                .child(self.death_shown(replay, story, cx).flex_1())
                .child(
                    side.gap(px(GAP))
                        .children(damage(story).map(Div::flex_none))
                        .child(self.what_helps(story, cx).flex_1().min_h_0()),
                );
        }
        let all = div()
            .id("deaths")
            .size_full()
            // Otherwise the longest line makes the page wider than the window
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .overflow_y_scroll()
            .child(self.deaths_choices(cx).flex_none())
            .child(self.death_shown(replay, story, cx).flex_none())
            .children(damage(story).map(Div::flex_none))
            .child(self.what_helps(story, cx).flex_none());
        parts.child(all)
    }

    fn tells(&mut self, place: usize) {
        self.hub.show_story(place);
        self.recordings.wish = None;
    }

    pub fn next_death(&mut self, is_back: bool) {
        let count = self.hub.stories().len();
        if let Some(now) = self.hub.story().map(|(now, _)| now) {
            let next = if is_back {
                now.saturating_sub(1)
            } else {
                now + 1
            };
            self.tells(next.min(count.saturating_sub(1)));
        }
    }

    fn deaths_list(&self, cx: &Context<Self>) -> Div {
        let now = self.hub.story().map(|(now, _)| now);
        let stories = self.hub.stories();
        let rows = stories.iter().enumerate().map(|(place, story)| {
            let time = div()
                .flex_none()
                .text_color(rgb(style::MUTED))
                .child(deaths::time(story.from));
            let who = div().flex_1().min_w_0().truncate();
            let who = who.child(story.who.clone());
            let by = story
                .by
                .clone()
                .unwrap_or_else(|| "Nobody knows why".into());
            let what = div()
                .flex_1()
                .min_w_0()
                .child(div().flex().gap_2().child(who).child(time))
                .child(small(by.clone()).truncate());
            row(("death", place), now == Some(place))
                .aria_label(format!("{}: {by}", story.title))
                .h(px(44.))
                .child(what)
                .on_click(Self::on_replay(cx, move |this| this.tells(place)))
        });
        let last = stories.last().map(|it| {
            let text = format!("Nobody died after {}.", deaths::time(it.to));
            small(text)
                .flex_none()
                .p_2p5()
                .border_t_1()
                .border_color(rgb(style::LINE))
        });
        let rows = div()
            .id("deaths")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .children(rows);
        pane().child(pane_head("When")).child(rows).children(last)
    }

    /// The same without room beside the map.
    fn deaths_choices(&self, cx: &Context<Self>) -> Div {
        let now = self.hub.story().map(|(now, _)| now);
        let all = self.hub.stories().iter().enumerate().map(|(place, story)| {
            let label = format!("{} {}", deaths::time(story.from), story.who);
            choice(("death", place), label, now == Some(place), true)
                .px_2()
                .on_click(Self::on_replay(cx, move |this| this.tells(place)))
        });
        pane().p_2().child(choices().children(all))
    }

    /// What happened, the map of that moment, and everybody's health.
    fn death_shown(&self, replay: &Replay, story: &Story, cx: &Context<Self>) -> Div {
        let title = div()
            .text_size(px(17.))
            .line_height(px(24.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(story.title.clone());
        let head = div()
            .flex_none()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(rgb(style::LINE))
            .child(title)
            .child(
                div()
                    .text_color(rgb(style::MUTED))
                    .child(story.about.clone()),
            );
        let map = self.death_map(replay, story);
        let map = match self.is_wide {
            true => map.flex_1().min_h_0(),
            false => map.flex_none().h(px(MAP)),
        };
        let (from, to) = story.shown;
        let party = replay.party(story.to);
        let lines = party.iter().map(|member| {
            let name = deaths::short(&crate::replay::name_of_member(member));
            let has_died = story.dead.contains(&member.member);
            let line = replay.health(member.member, from, to);
            health(name, &line, has_died, story)
        });
        let time = |t| deaths::time(t);
        let text = format!("Health from {} to {}", time(from), time(to));
        let play = button("play-fight", "Play this fight", Look::Plain, true).on_click(
            Self::on_replay(cx, |this| {
                this.hub.play_story();
                this.recordings.shows_deaths = false;
            }),
        );
        let below = div()
            .flex_none()
            .px_3()
            .py_2()
            .flex()
            .flex_col()
            .gap_1p5()
            .border_t_1()
            .border_color(rgb(style::LINE))
            .child(div().flex().flex_wrap().gap_x_5().gap_y_1().children(lines))
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(small(text).flex_1())
                    .child(play),
            );
        pane().child(head).child(map).child(below)
    }

    fn what_helps(&self, story: &Story, cx: &Context<Self>) -> Div {
        let shown = pane().child(pane_head("What would have saved you?"));
        let text = |text: String| div().flex_none().px_2p5().py_2().child(text);
        let Some(fight) = story.fight else {
            let why = "Only a fight can be played again, and here nobody knows who fought.";
            return shown.child(text(why.into()));
        };
        let nothing = Trials::default();
        let trials = self.hub.trials().unwrap_or(&nothing);
        let is_free = !trials.is_going_on();
        let mut parts: Vec<AnyElement> = Vec::new();
        if let Some(problem) = &trials.problem {
            let problem = format!("This fight cannot be played: {problem}");
            parts.push(text(problem).text_color(rgb(style::RED)).into_any_element());
        }
        let has_any = trials.found.is_some() || !trials.own.is_empty();
        if !has_any && is_free {
            let about = "The simulation plays this fight again, many times with each change: other skills, other heroes, or \
                heroes that stand further apart. That takes a minute or two and most of your processor.";
            parts.push(text(about.into()).into_any_element());
        }
        if trials.is_going_on() {
            let (done, of) = trials.played;
            let label = match of {
                0 => "Loading the fight...".to_owned(),
                _ => format!("Played {done} of {of} times"),
            };
            let stop = button("stop-again", "Stop", Look::Plain, true)
                .on_click(Self::on_press(cx, |hub| hub.stop_playing_again()));
            let line = div()
                .flex()
                .items_center()
                .child(small(label).flex_1())
                .child(stop);
            let bar = progress(done as f32 / of.max(1) as f32);
            let going = div().flex_none().px_2p5().py_2().flex().flex_col().gap_2();
            parts.push(going.child(line).child(bar).into_any_element());
        }
        let as_it_was = trials.as_it_was.as_ref();
        let found = trials.found.as_ref();
        let own = trials.own.iter();
        let own = own.chain(found.iter().flat_map(|(found, _)| found));
        parts.extend(own.map(|it| told(it, as_it_was, None).into_any_element()));
        if let Some((found, tried)) = found {
            let note = match found.len() {
                0 => format!("None of {tried} changes surely helps in the simulation."),
                count => format!(
                    "The best {count} of {tried} changes. The simulation is not the game, so take them as hints."
                ),
            };
            parts.push(small(note).flex_none().px_2p5().py_2().into_any_element());
        }
        if let Some(one) = as_it_was {
            let report = self.hub.deaths().and_then(|it| it.as_ref().ok());
            let fight = report.and_then(|it| it.fights.get(fight));
            let died = fight.map(|it| it.deaths.iter().map(|it| it.dead.len()).sum());
            parts.push(told(one, as_it_was, died).into_any_element());
        }
        if self.recordings.wish.is_some() {
            parts.push(self.own_change(trials, cx).into_any_element());
        }
        let search = (trials.found.is_none()).then(|| {
            button("search-changes", "Find out", Look::Main, is_free)
                .on_click(Self::on_press(cx, |hub| hub.play_again(Wish::Search)))
        });
        let label = match self.recordings.wish {
            Some(_) => "Close",
            None => "Try another change",
        };
        let own =
            button("own-change", label, Look::Plain, true).on_click(Self::on_view(cx, |this| {
                this.recordings.wish = match this.recordings.wish {
                    Some(_) => None,
                    None => Some((0, 0)),
                };
                this.hub.play_again(Wish::Choices);
            }));
        let buttons = div()
            .flex_none()
            .p_2p5()
            .flex()
            .flex_wrap()
            .gap_2()
            .border_t_1()
            .border_color(rgb(style::LINE))
            .children(search)
            .child(own);
        let parts = div()
            .id("what-helps")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .children(parts);
        shown.child(parts).child(buttons)
    }

    /// Whose skill, which one, and what instead. Whoever presses that plays it.
    fn own_change(&self, trials: &Trials, cx: &Context<Self>) -> Div {
        let shown = div()
            .flex_none()
            .px_2p5()
            .py_2()
            .flex()
            .flex_col()
            .gap_2()
            .border_t_1()
            .border_color(rgb(style::LINE));
        let (Some((member, slot)), Some(bars)) = (self.recordings.wish, &trials.choices) else {
            return shown.child(small("Looking for what everybody can take..."));
        };
        let who = bars.iter().enumerate().map(|(place, bar)| {
            choice(("who", place), bar.name.clone(), place == member, true)
                .px_2()
                .on_click(Self::on_view(cx, move |this| {
                    this.recordings.wish = Some((place, 0));
                }))
        });
        let shown = shown.child(small("Who")).child(choices().children(who));
        let Some(bar) = bars.get(member) else {
            return shown;
        };
        let name = |id: u32| match id {
            0 => "Empty".to_owned(),
            id => skill_name(SkillId(id)),
        };
        let old = bar.skills.iter().enumerate().map(|(place, id)| {
            choice(("old", place), name(*id), place == slot, true)
                .px_2()
                .on_click(Self::on_view(cx, move |this| {
                    this.recordings.wish = Some((member, place));
                }))
        });
        let is_free = !trials.is_going_on();
        let new = bar.others.iter().map(|id| {
            let skill = *id;
            button(("new", u64::from(skill)), name(skill), Look::Plain, is_free)
                .px_2()
                .on_click(Self::on_press(cx, move |hub| {
                    hub.play_again(Wish::Skill {
                        member,
                        slot,
                        skill,
                    });
                }))
        });
        shown
            .child(small("Without this skill"))
            .child(choices().children(old))
            .child(small("With this one: press it, and it is played 30 times"))
            .child(choices().children(new))
    }
}

/// How often the party survived with a change, or how many died if it always did. `died` is what the recording has.
fn told(one: &Told, as_it_was: Option<&Told>, died: Option<usize>) -> Div {
    let runs = one.runs.max(1) as f32;
    let was = as_it_was.filter(|it| it.survived == it.runs && one.survived == one.runs);
    let (count, about, part, is_good) = match was {
        Some(was) => {
            let most = was.deaths.max(one.deaths).max(0.1);
            let part = one.deaths / most;
            (format!("{:.1}", one.deaths), "deaths", part, 1. - part)
        }
        None => {
            let part = one.survived as f32 / runs;
            let count = format!("{} of {}", one.survived, one.runs);
            (count, "survive", part, part)
        }
    };
    let color = match is_good {
        good if good >= 0.66 => style::GREEN,
        good if good >= 0.33 => style::AMBER,
        _ => style::RED,
    };
    let deaths = match died {
        Some(died) => format!(
            "{}: {:.1} deaths on average, {died} in the recording",
            one.about, one.deaths
        ),
        None => format!("{}. {:.1} deaths on average", one.about, one.deaths),
    };
    let line = div()
        .flex()
        .gap_3()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(one.title.clone())
                .child(small(deaths)),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .items_end()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(color))
                        .child(count),
                )
                .child(small(about)),
        );
    div()
        .flex_none()
        .px_2p5()
        .py_2()
        .flex()
        .flex_col()
        .gap_1p5()
        .border_b_1()
        .border_color(rgb(style::LINE))
        .child(line)
        .child(bar(part, color))
}

fn bar(part: f32, color: u32) -> Div {
    let done = div()
        .h_full()
        .w(relative(part.clamp(0., 1.)))
        .bg(rgb(color));
    div().w_full().h(px(5.)).bg(rgb(style::RAISED)).child(done)
}

fn damage(story: &Story) -> Option<Div> {
    let most = story.damage.first()?.1.max(1);
    let rows = story.damage.iter().map(|(name, points)| {
        let line = div()
            .flex()
            .gap_2()
            .child(div().flex_1().min_w_0().truncate().child(name.clone()))
            .child(deaths::number(*points));
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(line)
            .child(bar(*points as f32 / most as f32, style::RED))
    });
    let until = small(format!("until {}", deaths::time(story.to)));
    let rows = div().p_2p5().flex().flex_col().gap_2().children(rows);
    let rows = rows.children(story.foes.clone().map(small));
    Some(
        pane()
            .child(pane_head("Who did the damage").child(until))
            .child(rows),
    )
}

/// Its name, and the line of its health with the moment of the death.
fn health(name: String, told: &[(u64, u8)], has_died: bool, story: &Story) -> Div {
    let (from, to) = story.shown;
    let length = to.saturating_sub(from).max(1) as f32;
    let x = move |t: u64| t.saturating_sub(from) as f32 / length;
    let line: Vec<_> = told
        .iter()
        .map(|(t, health)| (x(*t), f32::from((*health).min(100)) / 100.))
        .collect();
    let moment = x(story.from);
    let color = if has_died { style::RED } else { style::GREEN };
    let said = format!(
        "Health of {name}, {}",
        if has_died { "died" } else { "lived" }
    );
    let drawn = canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let at = |x: f32, y: f32| {
                bounds.origin + point(bounds.size.width * x, bounds.size.height * (1. - y))
            };
            let mut draw = |points: &[(f32, f32)], wide: f32, color: u32| {
                let mut path = PathBuilder::stroke(px(wide));
                for (place, (x, y)) in points.iter().enumerate() {
                    match place {
                        0 => path.move_to(at(*x, *y)),
                        _ => path.line_to(at(*x, *y)),
                    }
                }
                if points.len() > 1
                    && let Ok(path) = path.build()
                {
                    window.paint_path(path, rgb(color));
                }
            };
            draw(&[(0., 0.), (1., 0.)], 1., style::LINE);
            draw(&line, 1.5, color);
            draw(&[(moment, 0.), (moment, 1.)], 1., style::TEXT);
        },
    );
    div()
        .flex_1()
        .min_w(px(220.))
        .h(px(LINE))
        .flex()
        .items_center()
        .gap_2()
        .child(small(name.clone()).flex_none().w(px(64.)).truncate())
        .child(
            div()
                .id(gpui::SharedString::from(format!("health {name}")))
                .role(Role::Image)
                .aria_label(said)
                .flex_1()
                .h(px(LINE - 5.))
                .child(drawn.size_full()),
        )
}

impl HubView {
    /// The buttons that change between playing a recording and why somebody died in it.
    pub fn replay_choices(&self, deaths: usize, cx: &Context<Self>) -> Div {
        let shows_deaths = self.recordings.shows_deaths;
        let playback =
            choice("show-playback", "Playback", !shows_deaths, true)
                .on_click(Self::on_replay(cx, |this| {
                    this.recordings.shows_deaths = false
                }));
        let label = format!("Deaths, {deaths}");
        let deaths = choice("show-deaths", label, shows_deaths, true).on_click(Self::on_replay(
            cx,
            |this| {
                this.recordings.shows_deaths = true;
                // It needs all the room
                this.recordings.is_large = this.is_wide;
                let now = this.hub.story().map_or(0, |(now, _)| now);
                this.tells(now);
            },
        ));
        choices().flex_none().child(playback).child(deaths)
    }

    pub fn open_team_button(&self, cx: &Context<Self>) -> Option<gpui::Stateful<Div>> {
        let link = self.hub.team_link(Instant::now())?;
        let label = match self.is_narrow {
            true => "Open the team",
            false => "Open the team in the build editor",
        };
        let open = button("open-team", label, Look::Plain, true)
            .tooltip(style::hint(
                "Opens your browser. Runes and weapons are not in the link",
            ))
            .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&link)));
        Some(open)
    }
}
