//! The window.

// No console window next to it on Windows
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use gpui::{App, Context, Window, WindowOptions, div, prelude::*, rgb};

struct Hub;

impl Render for Hub {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(0x1e1e1e))
            .text_color(rgb(0xe0e0e0))
            .child("Rust4GW: nothing to play yet.")
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        let window = cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Hub));
        cx.spawn(async move |cx| {
            if let Err(error) = window.await {
                eprintln!("The window could not be opened: {error}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
    });
}
