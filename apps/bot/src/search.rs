//! The field to search in. Text comes from the system, so that every keyboard and input method works. The cursor is always at
//! the end: a search is short.

use std::ops::Range;

use gpui::{
    Bounds, Context, ElementInputHandler, EntityInputHandler, FocusHandle, KeyDownEvent, Pixels,
    Point, Role, UTF16Selection, Window, canvas, div, prelude::*, px, rgb,
};

use crate::style;

pub struct Search {
    id: &'static str,
    /// Shown as long as it is empty.
    hint: &'static str,
    text: Text,
    pub focus: FocusHandle,
}

#[derive(Debug, Default)]
struct Text {
    all: String,
    /// What an input method has not finished yet, in bytes.
    unfinished: Option<Range<usize>>,
}

impl Search {
    pub fn new(id: &'static str, hint: &'static str, cx: &mut Context<Self>) -> Self {
        Self {
            id,
            hint,
            text: Text::default(),
            focus: cx.focus_handle().tab_index(0).tab_stop(true),
        }
    }

    pub fn text(&self) -> &str {
        &self.text.all
    }

    pub fn set(&mut self, text: &str, cx: &mut Context<Self>) {
        self.clear(cx);
        self.text.put(None, text);
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.text = Text::default();
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        match keys.key.as_str() {
            "backspace" if keys.modifiers.control => self.clear(cx),
            "backspace" => {
                self.text.remove_last();
                cx.notify();
            }
            "v" if keys.modifiers.control => {
                let pasted = cx.read_from_clipboard().and_then(|item| item.text());
                self.text.put(None, &pasted.unwrap_or_default());
                cx.notify();
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}

impl Text {
    fn remove_last(&mut self) {
        self.all.pop();
        self.unfinished = None;
    }

    /// Replaces this part, or what is unfinished, or adds to the end. Returns the place of the new text.
    fn put(&mut self, part: Option<Range<usize>>, new: &str) -> Range<usize> {
        let end = self.all.len();
        let part = part.or(self.unfinished.take()).unwrap_or(end..end);
        self.unfinished = None;
        let new = new.replace(['\r', '\n'], " ");
        self.all.replace_range(part.clone(), &new);
        part.start..part.start + new.len()
    }

    /// The system counts in UTF-16.
    fn to_bytes(&self, range: Range<usize>) -> Range<usize> {
        let byte = |wanted| {
            let mut units = 0;
            let mut letters = self.all.char_indices();
            let found = letters.find(|(_, letter)| {
                let is_there = units >= wanted;
                units += letter.len_utf16();
                is_there
            });
            found.map_or(self.all.len(), |(place, _)| place)
        };
        let start = byte(range.start);
        start..byte(range.end).max(start)
    }

    fn units(&self, bytes: usize) -> usize {
        self.all[..bytes].encode_utf16().count()
    }
}

impl EntityInputHandler for Search {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let bytes = self.text.to_bytes(range);
        *actual = Some(self.text.units(bytes.start)..self.text.units(bytes.end));
        Some(self.text.all[bytes].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let end = self.text.units(self.text.all.len());
        Some(UTF16Selection {
            range: end..end,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let part = self.text.unfinished.clone()?;
        Some(self.text.units(part.start)..self.text.units(part.end))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.text.unfinished = None;
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let part = range.map(|range| self.text.to_bytes(range));
        self.text.put(part, text);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let part = range.map(|range| self.text.to_bytes(range));
        let new = self.text.put(part, text);
        self.text.unfinished = (!new.is_empty()).then_some(new);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        field: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(field)
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

impl Render for Search {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_focused = self.focus.is_focused(window);
        let (focus, this) = (self.focus.clone(), cx.entity());
        let listens = canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                window.handle_input(&focus, ElementInputHandler::new(bounds, this), cx);
            },
        );
        let cursor = || {
            div()
                .flex_none()
                .w(px(1.))
                .h(px(16.))
                .bg(rgb(style::STRONG))
        };
        let hint = self.hint;
        div()
            .id(self.id)
            .role(Role::SearchInput)
            .aria_label(hint)
            .aria_value(self.text.all.clone())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_click(cx.listener(|this, _, window, cx| window.focus(&this.focus, cx)))
            .relative()
            .w_full()
            .h(px(28.))
            .px_2()
            .flex()
            .items_center()
            .overflow_hidden()
            .cursor_text()
            .rounded(px(3.))
            .border_1()
            .border_color(rgb(match is_focused {
                true => style::FOCUS,
                false => style::FIELD,
            }))
            .bg(rgb(style::BACK))
            .child(listens.absolute().size_full())
            .when(!self.text.all.is_empty(), |field| {
                field.child(div().flex_none().child(self.text.all.clone()))
            })
            .when(is_focused, |field| field.child(cursor()))
            .when(self.text.all.is_empty(), |field| {
                field.child(div().text_color(rgb(style::MUTED)).child(hint))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unfinished_letters_are_replaced_by_the_finished_ones() {
        let mut text = Text::default();
        text.put(None, "Rä😀");
        text.unfinished = Some(text.put(None, "ka"));
        text.put(None, "か");
        assert_eq!(text.all, "Rä😀か");
        // The system counts the smiley as two
        let smiley = text.to_bytes(2..4);
        text.put(Some(smiley), "\n");
        assert_eq!(text.all, "Rä か");
        text.remove_last();
        assert_eq!(text.all, "Rä ");
    }
}
