//! Which options the selected bot uses, on its page.

use gpui::{Context, Div, div, prelude::*};

use crate::pages::part;
use crate::style::{Look, button, choice, choices, heading, small};
use crate::view::{HubView, Page};

impl HubView {
    /// Shared or its own, for the page of the bot.
    pub fn options_choice(&self, cx: &Context<Self>) -> Div {
        let has_own = self.hub.has_own_options();
        let options = [
            ("shared-options", "Shared", false),
            ("own-options", "Its own", true),
        ];
        let options = options.map(|(id, label, own)| {
            choice(id, label, has_own == own, true)
                .on_click(Self::on_press(cx, move |hub| hub.choose_own_options(own)))
        });
        let help = match has_own {
            true => {
                "This bot has options of its own. Changing the shared ones does not change them."
            }
            false => {
                "This bot uses the shared options, which are in the settings on the pages Runs and Items."
            }
        };
        let label = match has_own {
            true => "Change its options",
            false => "Change the shared options",
        };
        let change = button("change-options", label, Look::Plain, true)
            .on_click(Self::on_view(cx, move |this| this.open_options(has_own)));
        part()
            .child(heading("Options"))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(choices().flex_none().children(options))
                    .child(change),
            )
            .child(small(help))
            .child(div().child(self.hub.options_in_words()))
    }

    /// The pages Runs, Items, Loot and Presets, for the selected bot alone or for all.
    pub fn open_options(&mut self, own: bool) {
        self.hub.change_own_options(own);
        self.open_page(Page::Settings);
    }
}
