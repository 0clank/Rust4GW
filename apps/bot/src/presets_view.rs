//! The page with the presets.

use gpui::{Context, Div, KeyDownEvent, Window, div, prelude::*, px, rgb};

use crate::hub::{Ask, Hub};
use crate::pages::{page, part, settings};
use crate::presets::Preset;
use crate::search::Search;
use crate::style::{self, Look, button, heading, setting, small};
use crate::view::HubView;

impl HubView {
    pub fn presets_page(&self, cx: &Context<Self>) -> Div {
        let is_own = self.hub.changes_own_options();
        let save = button("save-preset", "Save", Look::Plain, true)
            .on_click(cx.listener(|this, _, _, cx| this.save_preset(cx)));
        let name = div()
            .flex()
            .gap_2()
            .on_key_down(
                cx.listener(|this, event: &KeyDownEvent, _: &mut Window, cx| {
                    match event.keystroke.key.as_str() {
                        "escape" => this.preset_name.update(cx, Search::clear),
                        "enter" => this.save_preset(cx),
                        _ => return,
                    }
                    cx.stop_propagation();
                }),
            )
            .child(div().flex_1().min_w_0().child(self.preset_name.clone()))
            .child(save);
        let replace = match self.hub.asks_about_preset() {
            Some(Ask::Replace(name)) => {
                let to_save = name.clone();
                let replace = button("replace-preset", "Replace it", Look::Main, true).on_click(
                    cx.listener(move |this, _, _, cx| {
                        if this.hub.save_preset(&to_save) {
                            this.preset_name.update(cx, Search::clear);
                        }
                        cx.notify();
                    }),
                );
                Some(question(
                    format!("There is a preset \"{name}\" already. Replace it?"),
                    replace,
                    cx,
                ))
            }
            _ => None,
        };
        let said = self.hub.said_about_presets().map(|(is_problem, text)| {
            let color = if is_problem { style::RED } else { style::GREEN };
            div().text_color(rgb(color)).child(text.to_owned())
        });
        let (what, copied) = match is_own {
            true => (
                "Keeps the options of this bot under a name.",
                "\"Use\" copies a preset into the options of this bot. Changing them later does not change the preset.",
            ),
            false => (
                "Keeps the shared options under a name.",
                "\"Use\" copies a preset into the shared options. Changing them later does not change the preset. For one bot \
                 alone, choose \"Its own\" on its page first.",
            ),
        };
        let shared = is_own.then(|| {
            let copy = button("use-shared", "Use", Look::Plain, true)
                .on_click(Self::on_press(cx, Hub::use_shared_options));
            setting("The shared options", "As they are now.", copy)
        });
        let presets = self.hub.presets();
        let none = presets
            .is_empty()
            .then(|| small("There are no presets yet.").py_2());
        let presets = presets.iter().enumerate();
        let presets = presets.map(|(place, preset)| self.preset(place, preset, cx));
        page()
            .child(
                part()
                    .child(heading("Save as a preset"))
                    .child(small(format!(
                        "{what} That is mode, district, what may be used up, weapon set, faction points and the page Items, with the \
                         name of the loot settings. The files are in conf/presets."
                    )))
                    .child(name)
                    // The presets below must not move, or a second click hits another one
                    .child(
                        div()
                            .min_h(px(40.))
                            .children(replace)
                            .children(said),
                    ),
            )
            .child(
                settings("Presets")
                    .child(small(copied))
                    .children(shared)
                    .children(none)
                    .children(presets),
            )
    }

    fn preset(&self, place: usize, preset: &Preset, cx: &Context<Self>) -> Div {
        let asks = Ask::Delete(preset.name.clone());
        let (to_use, to_delete) = (preset.name.clone(), preset.name.clone());
        if self.hub.asks_about_preset() == Some(&asks) {
            let delete = button(("delete-preset", place), "Delete it", Look::Main, true)
                .on_click(Self::on_press(cx, move |hub| hub.delete_preset(&to_delete)));
            let text = format!("Delete the preset \"{}\" for good?", preset.name);
            return question(text, delete, cx)
                .py_2()
                .border_b_1()
                .border_color(rgb(style::LINE));
        }
        let (about, color) = match &preset.options {
            Ok(options) => (options.summary(), style::MUTED),
            Err(problem) => (format!("Cannot be used: {problem}"), style::RED),
        };
        let use_it = button(
            ("use-preset", place),
            "Use",
            Look::Plain,
            preset.options.is_ok(),
        )
        .on_click(Self::on_press(cx, move |hub| hub.use_preset(&to_use)));
        let delete = button(("ask-to-delete", place), "Delete", Look::Quiet, true)
            .min_w(px(KEEP))
            .on_click(Self::on_press(cx, move |hub| hub.delete_preset(&to_delete)));
        div()
            .flex_none()
            .py_2()
            .flex()
            .items_center()
            .gap_2()
            .border_b_1()
            .border_color(rgb(style::LINE))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_color(rgb(style::STRONG))
                            .child(preset.name.clone()),
                    )
                    .child(small(about).text_color(rgb(color))),
            )
            .child(use_it)
            .child(delete)
    }

    fn save_preset(&mut self, cx: &mut Context<Self>) {
        let name = self.preset_name.read(cx).text().to_owned();
        // The name stays if something is wrong with it
        if self.hub.save_preset(&name) {
            self.preset_name.update(cx, Search::clear);
        }
        cx.notify();
    }
}

/// Of the button on the right.
const KEEP: f32 = 78.;

/// The button that changes nothing is where the one was that asked, so that a double click does no harm.
fn question(text: String, yes: impl IntoElement, cx: &Context<HubView>) -> Div {
    let keep = button("keep-preset", "Keep it", Look::Plain, true)
        .min_w(px(KEEP))
        .on_click(HubView::on_press(cx, Hub::keep_preset));
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap_2()
        .child(div().flex_1().min_w_0().child(text))
        .child(yes)
        .child(keep)
}
