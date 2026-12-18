//! Điểm vào của `tft-overlay` (GPUI + materiant + devtool).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod overlay_view;
mod platform;
mod settings_view;

use materiant::gpui_kit::{
    self, App, AppContext, Bounds, WindowBackgroundAppearance, WindowBounds, WindowDecorations,
    WindowOptions, point, px, size,
};
use materiant::theme::{MateriantTheme, ThemeMode, set_theme};
use overlay_view::{OVERLAY_SIZE, OverlayApp};
use tft_overlay_core::{config, history, paths};

pub const APP_ID: &str = if cfg!(debug_assertions) {
    "tft-overlay.dev"
} else {
    "tft-overlay"
};

fn main() {
    let config = paths::config_file()
        .and_then(|p| config::load(&p))
        .unwrap_or_default();
    let history = paths::history_file()
        .and_then(|p| history::load(&p))
        .unwrap_or_default();

    gpui_kit::application()
        .with_assets(materiant::icon::Assets)
        .run(move |cx: &mut App| {
            materiant::init(cx);
            set_theme(
                &MateriantTheme {
                    mode: Some(ThemeMode::Dark),
                    font_family: Some("Be Vietnam Pro".to_owned()),
                    ..Default::default()
                },
                cx,
            );
            devtool::init(cx);

            let origin = point(
                px(config.window_x.unwrap_or(24.0)),
                px(config.window_y.unwrap_or(24.0)),
            );
            let bounds = WindowBounds::Windowed(Bounds::new(
                origin,
                size(px(OVERLAY_SIZE.0), px(OVERLAY_SIZE.1)),
            ));
            let options = WindowOptions {
                window_bounds: Some(bounds),
                titlebar: None,
                window_decorations: Some(WindowDecorations::Client),
                window_background: WindowBackgroundAppearance::Transparent,
                app_id: Some(APP_ID.into()),
                ..materiant::window::window_options()
            };

            let opened = gpui_kit::open_window(options, cx, |window, cx| {
                let (cfg, hist) = (config.clone(), history.clone());
                cx.new(|cx| OverlayApp::new(cfg, hist, window, cx))
            });
            if let Err(err) = opened {
                log::error!("cannot open overlay window: {err:#}");
                cx.quit();
            }
        });
}
