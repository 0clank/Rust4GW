//! The window.

// No console window next to it on Windows
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod again;
mod bots;
mod builds;
mod builds_view;
mod by_hand;
mod deaths;
mod deaths_view;
mod hub;
mod import;
mod landscape;
mod list;
mod log;
mod lookout;
mod loot_tree;
mod loot_view;
mod map_view;
mod notes;
mod options;
mod options_view;
mod overview;
mod pages;
mod player;
mod presets;
mod presets_view;
mod record_view;
mod recording;
mod recordings;
mod recordings_view;
mod replay;
mod runlog;
mod search;
mod settings;
mod stats;
mod stats_view;
mod steps;
mod style;
mod teams_view;
#[cfg(test)]
mod tests;
mod together;
mod view;
mod whispers;
mod wiki;
mod worker;

use std::borrow::Cow;
use std::sync::Arc;

use gpui::{App, Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size};
use gw_api::GameClients;

use crate::hub::{Hub, Parts};
use crate::view::HubView;

fn main() {
    let (hub, messages) = Hub::new(Parts {
        home: bots::home(),
        simulated: Arc::new(gw_sim::demo::clients()),
        real: Arc::new(GameClients),
        player: player::with_python(),
        fetch: wiki::internet(),
    });
    gpui_platform::application().run(|cx: &mut App| {
        view::bind_keys(cx);
        let fonts = [style::REGULAR, style::SEMIBOLD].map(Cow::Borrowed);
        if let Err(error) = cx.text_system().add_fonts(fonts.into()) {
            eprintln!("The font of the window cannot be used: {error}");
        }
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1240.), px(800.)),
                cx,
            ))),
            window_min_size: Some(size(px(380.), px(480.))),
            titlebar: Some(TitlebarOptions {
                title: Some(concat!("Rust4GW ", env!("CARGO_PKG_VERSION")).into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let window = cx.open_window(options, |window, cx| {
            cx.new(|cx| HubView::new(hub, messages, window, cx))
        });
        cx.spawn(async move |cx| {
            if let Err(error) = window.await {
                eprintln!("The window could not be opened: {error}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
    });
}
