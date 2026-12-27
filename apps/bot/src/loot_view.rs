//! The page with the tree of the loot settings.

use gpui::{
    Context, Div, KeyDownEvent, Role, SharedString, div, prelude::*, px, rgb, uniform_list,
};
use gw_json::setup::LOOT_FILE;

use crate::hub::Hub;
use crate::loot_tree::{Row, RowKind};
use crate::search::Search;
use crate::style::{self, Look, button, pressable, small};
use crate::view::HubView;

impl HubView {
    pub fn loot_page(&self, cx: &Context<Self>) -> Div {
        let loot = self.hub.loot();
        let open = button("open-loot", "Open all", Look::Quiet, true)
            .on_click(Self::on_press(cx, |hub| hub.loot_mut().open_all()));
        let close = button("close-loot", "Close all", Look::Quiet, true)
            .on_click(Self::on_press(cx, |hub| hub.loot_mut().close_all()));
        let name = self.hub.loot_file();
        let reset = button(
            "reset-loot",
            "Reset to default",
            Look::Plain,
            loot.can_reset(),
        )
        .on_click(Self::on_press(cx, Hub::reset_loot));
        let about = match loot.said() {
            Some(said) => said.to_owned(),
            None if name == LOOT_FILE => {
                "These come with the program. The first change makes a copy, \"My loot settings\", and uses it from then on.".into()
            }
            None => {
                "Each change is saved at once, and counts from the next run on for everything that uses this file. Another file \
                 can be chosen on the page Items.".into()
            }
        };
        let problem = loot
            .problem()
            .map(|problem| div().text_color(rgb(style::RED)).child(problem.to_owned()));
        let head = div()
            .flex_none()
            .max_w(px(820.))
            .px_4()
            .pt_3()
            .pb_2()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_color(rgb(style::STRONG)).child(name.to_owned()))
            // The first change is another text. The tree must not move then, or a second click hits another line
            .child(small(about).min_h(px(36.)))
            .children(problem)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(220.))
                            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                                if event.keystroke.key == "escape" {
                                    this.loot_search.update(cx, Search::clear);
                                    cx.stop_propagation();
                                }
                            }))
                            .child(self.loot_search.clone()),
                    )
                    .child(open)
                    .child(close)
                    .child(reset),
            );
        let count = loot.rows().len();
        let nothing = (count == 0 && loot.is_searching())
            .then(|| small("No setting fits this search.").px_4());
        let rows = uniform_list(
            "loot-rows",
            count,
            cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                let rows = this.hub.loot().rows();
                let rows = rows.get(range).unwrap_or_default();
                rows.iter().map(|row| this.loot_row(row, cx)).collect()
            }),
        )
        .track_scroll(&self.loot_scroll);
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(head)
            .children(nothing)
            .child(rows.flex_1().min_h_0().px_4().pb_3())
    }

    fn loot_row(&self, row: &Row, cx: &Context<Self>) -> Div {
        let id = |kind| SharedString::from(format!("{kind} {}", row.path.join(" / ")));
        let (state, count) = match row.kind {
            RowKind::Setting { is_on } => (Some(is_on), None),
            RowKind::Group { on, all, .. } => {
                let state = match on {
                    0 => Some(false),
                    on if on == all => Some(true),
                    _ => None,
                };
                (state, Some(format!("{on} of {all} on")))
            }
        };
        let to_switch = row.path.clone();
        let tick = style::tick(id("tick"), row.path.join(", "), state, row.is_final())
            .on_click(Self::on_press(cx, move |hub| hub.switch_loot(&to_switch)));
        // Only one, as there is little room. Nothing can get lost by what is not allowed
        let note = match row.is_forbidden(self.hub.items().permitted) {
            true => Some(("Not allowed, see page Items", style::MUTED)),
            false => row.warning().map(|warning| (warning, style::AMBER)),
        };
        let line = div()
            .h_full()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_none()
                    .child(SharedString::from(row.name().to_owned())),
            )
            .children(count.map(|count| small(count).flex_none()))
            .children(
                note.map(|(note, color)| small(note).min_w_0().truncate().text_color(rgb(color))),
            );
        // A group is opened by its name, and a setting is switched by it
        let path = row.path.clone();
        let line = match row.kind {
            RowKind::Setting { .. } => line
                .id(id("name"))
                .cursor_pointer()
                .on_click(Self::on_press(cx, move |hub| hub.switch_loot(&path)))
                .into_any_element(),
            RowKind::Group { is_open, .. } => pressable(id("group"), Role::Button)
                .aria_label(row.path.join(", "))
                .aria_expanded(is_open)
                .flex_1()
                .min_w_0()
                .h(px(28.))
                .px_1()
                .flex()
                .items_center()
                .gap_2()
                .border_color(gpui::transparent_black())
                .text_color(rgb(style::STRONG))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(style::RAISED)))
                .child(style::arrow(is_open))
                .child(line)
                .on_click(Self::on_press(cx, move |hub| {
                    hub.loot_mut().open_or_close(&path);
                }))
                .into_any_element(),
        };
        div()
            .h(px(30.))
            .w_full()
            .max_w(px(788.))
            .pl(px(24. * row.depth() as f32))
            .flex()
            .items_center()
            .gap_1()
            .child(tick)
            .child(line)
    }
}
