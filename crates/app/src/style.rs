//! Colours and the few kinds of elements the window is made from.

use gpui::{Div, ElementId, Rgba, Role, SharedString, Stateful, div, prelude::*, px, rgb};
use gw_core::Level;

use crate::bots::BotState;
use crate::hub::Status;

pub const BACK: u32 = 0x16181d;
pub const PANEL: u32 = 0x1c1f26;
pub const RAISED: u32 = 0x272b34;
pub const SELECTED: u32 = 0x2c3544;
pub const LINE: u32 = 0x30343e;
pub const TEXT: u32 = 0xd8dce4;
pub const STRONG: u32 = 0xf4f6fa;
pub const MUTED: u32 = 0x969eac;
const FOCUS: u32 = 0x7cb2ff;

const BLUE: u32 = 0x7cb2ff;
const GREEN: u32 = 0x74c990;
pub const AMBER: u32 = 0xe5b567;
pub const RED: u32 = 0xf08a86;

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
        BotState::Python => Some(("Python", MUTED)),
        BotState::Mistakes => Some(("Mistakes", RED)),
    }
}

/// The word in front of a log line, so that the colour is not needed to notice a problem.
pub fn level(level: Level) -> (&'static str, u32) {
    match level {
        Level::Debug => ("", MUTED),
        Level::Info => ("", TEXT),
        Level::Warning => ("Warning", AMBER),
        Level::Error => ("Error", RED),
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
        .rounded_sm()
        .focus_visible(|style| style.border_color(rgb(FOCUS)).border_2())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Plain,
    /// What is most likely pressed next.
    Main,
    /// On, for something that can be on or off.
    On,
}

/// A disabled one stays reachable with the Tab key: otherwise the focus would be lost when it is pressed.
pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    look: Look,
    enabled: bool,
) -> Stateful<Div> {
    let (back, text): (Rgba, Rgba) = match look {
        _ if !enabled => (rgb(PANEL), rgb(0x6d7482)),
        Look::Plain => (rgb(RAISED), rgb(TEXT)),
        Look::Main => (rgb(0x2f6bc4), rgb(0xffffff)),
        Look::On => (rgb(SELECTED), rgb(STRONG)),
    };
    let label = label.into();
    pressable(id, Role::Button)
        .aria_label(label.clone())
        .flex_none()
        .h(px(26.))
        .px_3()
        .flex()
        .items_center()
        .justify_center()
        .bg(back)
        .text_color(text)
        .when(enabled, |this| {
            this.cursor_pointer().hover(|style| style.opacity(0.85))
        })
        .child(label)
}

/// A row in one of the lists on the left.
pub fn row(id: impl Into<ElementId>, selected: bool) -> Stateful<Div> {
    pressable(id, Role::Button)
        .aria_selected(selected)
        .flex_none()
        .min_h(px(26.))
        .mx_2()
        .px_2()
        .flex()
        .items_center()
        .gap_2()
        .cursor_pointer()
        .border_color(rgb(PANEL))
        .hover(|style| style.bg(rgb(RAISED)))
        .when(selected, |this| {
            this.bg(rgb(SELECTED))
                .border_color(rgb(SELECTED))
                .text_color(rgb(STRONG))
        })
}

pub fn heading(text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .text_xs()
        .text_color(rgb(MUTED))
        .child(text.into())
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
