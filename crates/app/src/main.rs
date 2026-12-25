//! Điểm vào của `tft-overlay` (GPUI + materiant + devtool).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod overlay_view;
mod platform;
#[cfg(target_os = "windows")]
mod rights;
mod settings_view;

use materiant::gpui_kit::{
    self, App, AppContext, Bounds, WindowBackgroundAppearance, WindowBounds, WindowDecorations,
    WindowKind, WindowOptions, point, px, size,
};
use materiant::theme::{MateriantTheme, ThemeMode, set_theme};
use overlay_view::{OverlayApp, overlay_size};
use tft_overlay_core::{config, history, paths};

pub const APP_ID: &str = if cfg!(debug_assertions) {
    "tft-overlay.dev"
} else {
    "tft-overlay"
};

/// Tên trên thanh tác vụ và Task Manager.
const APP_TITLE: &str = if cfg!(debug_assertions) {
    "TFT Overlay (dev)"
} else {
    "TFT Overlay"
};

fn main() {
    // Exe bị gắn nhãn Low ⇒ xin UAC, tự sửa rồi mở lại; người dùng từ chối thì vẫn chạy, đếm theo hình.
    #[cfg(target_os = "windows")]
    if rights::repair() {
        return;
    }

    let config = paths::config_file()
        .and_then(|p| config::load(&p))
        .unwrap_or_default();
    let history = paths::history_file()
        .and_then(|p| history::load(&p))
        .unwrap_or_default();

    gpui_kit::application()
        .with_assets(assets::Assets)
        .run(move |cx: &mut App| {
            materiant::init(cx);
            set_theme(
                &MateriantTheme {
                    mode: Some(ThemeMode::Dark),
                    font_family: Some(materiant::font::MONA_SANS.into()),
                    ..Default::default()
                },
                cx,
            );
            devtool::init(cx);

            let origin = point(
                px(config.window_x.unwrap_or(24.0)),
                px(config.window_y.unwrap_or(24.0)),
            );
            let (width, height) = overlay_size(config.collapsed);
            let bounds = WindowBounds::Windowed(Bounds::new(origin, size(px(width), px(height))));
            let options = WindowOptions {
                window_bounds: Some(bounds),
                titlebar: None,
                kind: WindowKind::PopUp,
                is_resizable: false,
                is_minimizable: false,
                window_decorations: Some(WindowDecorations::Client),
                window_background: WindowBackgroundAppearance::Transparent,
                app_id: Some(APP_ID.into()),
                ..materiant::window::window_options()
            };

            let opened = gpui_kit::open_window(options, cx, |window, cx| {
                platform::remove_system_frame(window);
                window.set_window_title(APP_TITLE);
                platform::show_as_app(window);
                let (cfg, hist) = (config.clone(), history.clone());
                cx.new(|cx| OverlayApp::new(cfg, hist, window, cx))
            });
            if let Err(err) = opened {
                log::error!("cannot open overlay window: {err:#}");
                cx.quit();
            }
        });
}
