//! The page with what the runs have brought.

use gpui::{Context, Div, div, prelude::*, px, rgb};

use crate::hub::Hub;
use crate::pages::{page, part};
use crate::stats::Group;
use crate::style::{self, Look, button, heading, small};
use crate::view::HubView;

impl HubView {
    pub fn stats_page(&self, cx: &Context<Self>) -> Div {
        let Some(stats) = self.hub.client().and_then(|client| client.stats()) else {
            return page().child(part().child(small(
                "Nothing yet. After each run this says how it went and what it has brought.",
            )));
        };
        let clear = button("clear-stats", "Start again from 0", Look::Plain, true)
            .on_click(Self::on_press(cx, Hub::clear_stats));
        page()
            .child(
                part()
                    .flex_row()
                    .items_center()
                    .gap_4()
                    .child(div().flex_1().min_w_0().child(small(
                        "Of this character, since the first run after the program was started. A run counts when it has \
                         ended. One that you stop is not counted, but what it has found is.",
                    )))
                    .child(clear),
            )
            .children(stats.groups().into_iter().map(group))
            .child(part().child(small(
                "Items are those found during the runs: what is stored, sold, salvaged or bought to clear the bags changes \
                 nothing here. Gold is what is more than before, with the storage chest, with what was sold and less what was \
                 spent.",
            )))
    }
}

fn group((name, numbers): Group) -> Div {
    // Two next to each other, as there can be many
    let numbers = numbers.into_iter().map(|(name, number)| {
        div()
            .w(px(320.))
            .py_1()
            .flex()
            .gap_3()
            .border_b_1()
            .border_color(rgb(style::LINE))
            .child(div().flex_1().min_w_0().child(name))
            .child(
                div()
                    .flex_none()
                    .text_color(rgb(style::STRONG))
                    .child(number),
            )
    });
    part()
        .child(heading(name))
        .child(div().flex().flex_wrap().gap_x_6().children(numbers))
}
