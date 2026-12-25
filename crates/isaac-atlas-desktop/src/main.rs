#![windows_subsystem = "windows"]

mod app_state;
mod design;
mod finder;
mod game_lore;
mod gamepad;
mod motion;
mod platform;
mod recap_card;
mod run_summary_card;
mod style;
mod theme_art;
mod ui;
mod views;

use gpui_kit::{prelude::*, *};
use ui::AtlasApp;

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            design::register_bundled_fonts(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let mut initial = size(px(1440.), px(880.));
            if let Some(display) = cx.primary_display() {
                let screen = display.bounds().size;
                initial.width = initial.width.min(screen.width * 0.94);
                initial.height = initial.height.min(screen.height * 0.90);
            }
            if let Ok(w) = std::env::var("ISAAC_ATLAS_TEST_WIDTH") {
                if let Ok(w) = w.parse::<f32>() {
                    initial.width = px(w.max(900.));
                }
            }
            if let Ok(h) = std::env::var("ISAAC_ATLAS_TEST_HEIGHT") {
                if let Ok(h) = h.parse::<f32>() {
                    initial.height = px(h.max(620.));
                }
            }

            let options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("IsaacAtlas · 存档工坊与百科全书".into()),
                    ..Default::default()
                }),
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, initial, cx))),
                window_min_size: Some(size(px(900.), px(620.))),
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, move |window, cx| {
                let view = cx.new(|cx| AtlasApp::new(window, cx));
                let weak = view.downgrade();
                window.on_window_should_close(cx, move |_, cx| {
                    weak.update(cx, |this, cx| this.can_close(cx))
                        .unwrap_or(true)
                });
                window.activate_window();
                view
            })
            .detach_and_log_err(cx);
        });
}
