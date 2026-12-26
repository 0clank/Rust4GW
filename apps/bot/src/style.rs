//! Colours and the few kinds of elements the window is made from.

use gpui::{
    AnyView, App, Div, ElementId, PathBuilder, Role, SharedString, Stateful, Toggled, Window,
    canvas, div, point, prelude::*, px, relative, rgb,
};
use gw_core::{Level, Profession};

use crate::bots::BotState;
use crate::hub::Status;
use crate::log::Kind;

// Slate blue with the brass of the title tracks in the game. Brass is for what is chosen or pressed next, nothing else
pub const BACK: u32 = 0x1a1e29;
pub const PANEL: u32 = 0x222736;
pub const RAISED: u32 = 0x30374a;
pub const LINE: u32 = 0x3a4259;
pub const TEXT: u32 = 0xd9deea;
pub const STRONG: u32 = 0xf6f8fc;
pub const MUTED: u32 = 0xa0a9c0;
pub const BRASS: u32 = 0xe0bd74;
/// Behind something chosen.
const BRASS_DARK: u32 = 0x453d2d;
const ON_BRASS: u32 = 0x231c0d;
/// The border of an elite skill, as in the game.
// BotsHub-Builds.au3: BUILDS_ELITE_COLOUR
pub const ELITE: u32 = 0xf2c94c;
const DISABLED: u32 = 0x757e95;
pub const FOCUS: u32 = 0x8fbcff;

pub const BLUE: u32 = 0x8fbcff;
const VIOLET: u32 = 0xc3a6ee;
pub const GREEN: u32 = 0x7fd19b;
pub const AMBER: u32 = 0xf5a867;
pub const RED: u32 = 0xf5918c;

/// Always shown together with [`Status::label`].
pub fn status_color(status: &Status) -> u32 {
    match status {
        Status::Free | Status::Stopped | Status::Closed => MUTED,
        Status::Starting | Status::Finished => BLUE,
        Status::Running => GREEN,
        Status::TakingOver | Status::YourTurn | Status::Stopping => AMBER,
        Status::Failed => RED,
    }
}

/// What is said about a bot in the list. Nothing if it can be played.
pub fn bot_label(state: BotState) -> Option<(&'static str, u32)> {
    match state {
        BotState::Ready => None,
        BotState::NotBuiltYet => Some(("Not built yet", MUTED)),
        BotState::Planned => Some(("No bot yet", MUTED)),
        BotState::InCampaign => Some(("In Campaign", MUTED)),
        BotState::Python => Some(("Needs Python", MUTED)),
        BotState::Mistakes => Some(("Mistakes", RED)),
    }
}

/// The word in front of a log line, so that the colour is not needed to notice a problem.
pub fn log_kind(kind: Kind) -> (&'static str, u32) {
    match kind {
        Kind::Message(Level::Debug) => ("", DISABLED),
        Kind::Message(Level::Info) => ("", TEXT),
        Kind::Message(Level::Warning) => ("Warning", AMBER),
        Kind::Message(Level::Error) => ("Error", RED),
        Kind::Begin => ("", STRONG),
        Kind::Step => ("", BLUE),
        Kind::Answer => ("", VIOLET),
        Kind::Turn | Kind::Stopped => ("", AMBER),
        Kind::Finished => ("", GREEN),
    }
}

/// Can be reached with the Tab key and shows it, and is pressed with Enter or space.
pub fn pressable(id: impl Into<ElementId>, role: Role) -> Stateful<Div> {
    div()
        .id(id)
        .role(role)
        .tab_index(0)
        .border_1()
        .border_color(rgb(LINE))
        .rounded_md()
        .focus_visible(|style| style.border_color(rgb(FOCUS)).border_2())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Plain,
    /// Seldom needed: only words.
    Quiet,
    /// What is most likely pressed next.
    Main,
}

/// A disabled one stays reachable with the Tab key: otherwise the focus would be lost when it is pressed.
pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    look: Look,
    enabled: bool,
) -> Stateful<Div> {
    let (back, line, text) = match look {
        Look::Quiet => (None, None, if enabled { MUTED } else { DISABLED }),
        _ if !enabled => (None, Some(LINE), DISABLED),
        Look::Plain => (Some(RAISED), Some(LINE), TEXT),
        Look::Main => (Some(BRASS), Some(BRASS), ON_BRASS),
    };
    let label = label.into();
    pressable(id, Role::Button)
        .aria_label(label.clone())
        .flex_none()
        .h(px(30.))
        .px_3()
        .flex()
        .items_center()
        .justify_center()
        .border_color(gpui::transparent_black())
        .when_some(line, |this, line| this.border_color(rgb(line)))
        .when_some(back, |this, back| this.bg(rgb(back)))
        .text_color(rgb(text))
        .when(enabled, |this| {
            this.cursor_pointer().hover(|style| match look {
                Look::Quiet => style.bg(rgb(RAISED)).text_color(rgb(STRONG)),
                _ => style.opacity(0.85),
            })
        })
        .child(label)
}

/// One of several to choose from. They belong into [`choices`].
pub fn choice(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    is_chosen: bool,
    enabled: bool,
) -> Stateful<Div> {
    let label = label.into();
    pressable(id, Role::RadioButton)
        .aria_label(label.clone())
        .aria_toggled(toggled(is_chosen))
        .flex_none()
        .h(px(28.))
        .px_3()
        .flex()
        .items_center()
        .justify_center()
        .border_color(rgb(if is_chosen { BRASS } else { LINE }))
        .text_color(rgb(match (is_chosen, enabled) {
            (true, _) => BRASS,
            (false, true) => TEXT,
            (false, false) => DISABLED,
        }))
        .when(is_chosen, |this| this.bg(rgb(BRASS_DARK)))
        .when(enabled && !is_chosen, |this| {
            this.cursor_pointer().hover(|style| style.bg(rgb(RAISED)))
        })
        .child(label)
}

/// The colour of a profession, for its builds.
// BotsHub-Builds.au3: BUILDS_PROFESSION_COLOURS
pub fn profession(profession: Option<Profession>) -> u32 {
    match profession {
        None => 0x8a909a,
        Some(Profession::Warrior) => 0xe3b341,
        Some(Profession::Ranger) => 0x8bc34a,
        Some(Profession::Monk) => 0x7fa8e8,
        Some(Profession::Necromancer) => 0x3fa77a,
        Some(Profession::Mesmer) => 0xb56fd0,
        Some(Profession::Elementalist) => 0xe0605a,
        Some(Profession::Assassin) => 0xd9518b,
        Some(Profession::Ritualist) => 0x3fb8b0,
        Some(Profession::Paragon) => 0xd08a3c,
        Some(Profession::Dervish) => 0x8c86d9,
    }
}

pub fn choices() -> Div {
    div().flex().flex_wrap().gap_1()
}

fn toggled(is_on: bool) -> Toggled {
    if is_on { Toggled::True } else { Toggled::False }
}

/// For something that is on or off. Says it in words too, as a colour is easy to miss.
pub fn switch(id: impl Into<ElementId>, name: &'static str, is_on: bool) -> Stateful<Div> {
    let knob = div().size(px(14.)).rounded_full();
    let track = div()
        .flex_none()
        .w(px(34.))
        .h(px(18.))
        .p(px(2.))
        .flex()
        .rounded_full();
    let track = match is_on {
        true => track
            .justify_end()
            .bg(rgb(BRASS))
            .child(knob.bg(rgb(ON_BRASS))),
        false => track.bg(rgb(LINE)).child(knob.bg(rgb(MUTED))),
    };
    pressable(id, Role::Switch)
        .aria_label(name)
        .aria_toggled(toggled(is_on))
        .flex_none()
        .h(px(30.))
        .px_1p5()
        .flex()
        .items_center()
        .gap_2()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .hover(|style| style.bg(rgb(RAISED)))
        .child(track)
        .child(
            div()
                .w(px(22.))
                .text_color(rgb(if is_on { BRASS } else { MUTED }))
                .child(if is_on { "On" } else { "Off" }),
        )
}

/// A box to tick. `None`: only a part of what is in the group is on. What cannot be undone has another colour.
pub fn tick(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    state: Option<bool>,
    is_final: bool,
) -> Stateful<Div> {
    let color = if is_final { AMBER } else { BRASS };
    let mark = match state {
        Some(true) => div().size(px(10.)).rounded_xs().bg(rgb(color)),
        Some(false) => div(),
        None => div().w(px(10.)).h(px(3.)).bg(rgb(color)),
    };
    let is_off = state == Some(false);
    let field = div()
        .size(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_xs()
        .border_1()
        .border_color(rgb(if is_off { MUTED } else { color }))
        .child(mark);
    pressable(id, Role::CheckBox)
        .aria_label(name)
        .aria_toggled(state.map_or(Toggled::Mixed, toggled))
        .flex_none()
        .size(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .hover(|style| style.bg(rgb(RAISED)))
        .child(field)
}

/// One of the pages.
pub fn tab(id: &'static str, label: &'static str, is_open: bool) -> Stateful<Div> {
    let color = if is_open { STRONG } else { MUTED };
    let mark = div().absolute().bottom_0().left_2().right_2().h(px(2.));
    pressable(id, Role::Tab)
        .aria_label(label)
        .aria_selected(is_open)
        .relative()
        .flex_none()
        .h(px(36.))
        .px_3()
        .flex()
        .items_center()
        .border_color(gpui::transparent_black())
        .text_color(rgb(color))
        .cursor_pointer()
        .hover(|style| style.text_color(rgb(STRONG)))
        .child(label)
        .when(is_open, |this| this.child(mark.bg(rgb(BRASS))))
}

/// A row in one of the lists.
pub fn row(id: impl Into<ElementId>, selected: bool) -> Stateful<Div> {
    pressable(id, Role::Button)
        .aria_selected(selected)
        .flex_none()
        .min_h(px(30.))
        .px_2()
        .flex()
        .items_center()
        .gap_2()
        .cursor_pointer()
        .border_color(gpui::transparent_black())
        .when(!selected, |this| this.hover(|style| style.bg(rgb(RAISED))))
        .when(selected, |this| {
            this.bg(rgb(BRASS_DARK)).text_color(rgb(BRASS))
        })
}

/// The name of a part of a page.
pub fn heading(text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .text_base()
        .text_color(rgb(STRONG))
        .child(text.into())
}

pub fn small(text: impl Into<SharedString>) -> Div {
    div().text_xs().text_color(rgb(MUTED)).child(text.into())
}

/// A setting in its line: what it is and what it does on the left, how to change it on the right.
pub fn setting(
    name: &'static str,
    help: impl Into<SharedString>,
    control: impl IntoElement,
) -> Div {
    div()
        .flex_none()
        .py_2()
        .flex()
        // In a narrow window, a wide control goes below the text instead of squeezing it
        .flex_wrap()
        .items_center()
        .gap_x_4()
        .gap_y_2()
        .border_b_1()
        .border_color(rgb(LINE))
        .child(
            div()
                .flex_1()
                .min_w(px(220.))
                .child(div().text_color(rgb(STRONG)).child(name))
                .child(small(help)),
        )
        .child(control)
}

/// The state in a word, with a dot in its colour.
pub fn status(status: &Status) -> Div {
    let color = rgb(status_color(status));
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap_1p5()
        .text_xs()
        .text_color(color)
        .child(div().size(px(7.)).rounded_full().bg(color))
        .child(status.label())
}

/// How much is done, from 0 to 1.
pub fn progress(done: f32) -> Stateful<Div> {
    let done = done.clamp(0.0, 1.0);
    div()
        .id("progress")
        .role(Role::ProgressIndicator)
        .aria_label("Progress of the run")
        .aria_numeric_value(f64::from(done) * 100.0)
        .w_full()
        .h(px(6.))
        .rounded_full()
        .overflow_hidden()
        .bg(rgb(RAISED))
        .child(
            div()
                .h_full()
                .w(relative(done))
                .rounded_full()
                .bg(rgb(BRASS)),
        )
}

/// A triangle that points down if something is open and to the right if not. Drawn, as not every font has one.
pub fn arrow(is_open: bool) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let corners = match is_open {
                true => [(0.0, 2.0), (8.0, 2.0), (4.0, 7.0)],
                false => [(2.0, 0.0), (7.0, 4.0), (2.0, 8.0)],
            };
            let corner = |(x, y)| bounds.origin + point(px(x), px(y));
            let mut path = PathBuilder::fill();
            path.move_to(corner(corners[0]));
            path.line_to(corner(corners[1]));
            path.line_to(corner(corners[2]));
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, rgb(MUTED));
            }
        },
    )
    .flex_none()
    .size(px(8.))
}

/// An explanation that appears next to the mouse.
struct Hint(&'static str);

impl Render for Hint {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(300.))
            .px_2()
            .py_1()
            .rounded_md()
            .border_1()
            .border_color(rgb(LINE))
            .bg(rgb(RAISED))
            .text_xs()
            .text_color(rgb(TEXT))
            .child(self.0)
    }
}

/// For [`StatefulInteractiveElement::tooltip`].
pub fn hint(text: &'static str) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |_, cx| cx.new(|_| Hint(text)).into()
}
