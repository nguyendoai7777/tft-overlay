//! Giao diện overlay thống kê reroll TFT (T-1) và quản lý trạng thái ứng dụng.

mod render;

use std::sync::mpsc::Receiver;
use std::time::Duration;

use materiant::gpui_kit::prelude::*;
use materiant::gpui_kit::{
    Context, Hsla, Keystroke, SharedString, Subscription, Window, div, px, rgb, size,
};
use materiant::style::ActiveTokens;
use materiant::theme::ActiveTheme;
use tft_overlay_core::config::{Config, Language};
use tft_overlay_core::history::{self, MatchHistory};
use tft_overlay_core::i18n::I18n;
use tft_overlay_core::paths;
use tft_overlay_core::stats::RollStats;
use tft_overlay_vision::{TrackerEvent, TrackerHandle};

use crate::platform;
#[cfg(target_os = "windows")]
use crate::rights;
use crate::settings_view;

const OVERLAY_WIDTH: f32 = 280.0;
const EXPANDED_HEIGHT: f32 = 166.0;
/// Vừa đúng một hàng nút cộng đệm, để nút thu gọn / mở ra nằm yên một chỗ.
const COLLAPSED_HEIGHT: f32 = 46.0;
pub const SETTINGS_SIZE: (f32, f32) = (368.0, 448.0);

pub const fn overlay_size(collapsed: bool) -> (f32, f32) {
    (OVERLAY_WIDTH, if collapsed { COLLAPSED_HEIGHT } else { EXPANDED_HEIGHT })
}

/// Màu vàng gold của lượt roll mất tiền và số vàng đã tiêu.
pub fn gold() -> Hsla {
    rgb(0xF5C542).into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Overlay,
    Settings,
}

pub struct KeyCapture {
    /// Phím vừa bấm không dùng được.
    pub rejected: bool,
    /// Bộ chặn phím của cửa sổ, rơi ⇒ thôi chặn.
    _intercept: Subscription,
}

pub struct OverlayApp {
    pub stats: RollStats,
    pub config: Config,
    pub history: MatchHistory,
    pub i18n: I18n,
    pub game_active: bool,
    /// Hệ thống không giao phím / chuột cho ta khi game đang mở (game chạy quyền cao hơn).
    pub input_blocked: bool,
    /// Exe chạy ở mức toàn vẹn Low: không đọc được phím, không lưu được cấu hình.
    low_integrity: bool,
    /// Đã có quyền quản trị: xin thêm cũng không được gì.
    #[cfg(target_os = "windows")]
    elevated: bool,
    pub view_mode: ViewMode,
    /// Đang chờ người dùng bấm phím roll mới.
    pub key_capture: Option<KeyCapture>,
    visible: bool,
    pending_window_sync: bool,
    tracker: TrackerHandle,
}

impl OverlayApp {
    pub fn new(
        config: Config,
        history: MatchHistory,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let i18n = I18n::new(config.language);
        let (tracker, rx) = TrackerHandle::start(config.clone());
        platform::set_click_through(window, config.click_through);
        spawn_event_poller(rx, cx);

        Self {
            stats: RollStats::default(),
            config,
            history,
            i18n,
            game_active: false,
            input_blocked: false,
            #[cfg(target_os = "windows")]
            low_integrity: rights::is_low_integrity(),
            #[cfg(not(target_os = "windows"))]
            low_integrity: false,
            #[cfg(target_os = "windows")]
            elevated: rights::is_elevated(),
            view_mode: ViewMode::Overlay,
            key_capture: None,
            visible: true,
            pending_window_sync: false,
            tracker,
        }
    }

    pub fn t<'a>(&'a self, key: &'a str) -> SharedString {
        SharedString::from(self.i18n.t(key).to_owned())
    }

    pub fn reset_stats(&mut self, cx: &mut Context<Self>) {
        self.stats.reset();
        cx.notify();
    }

    pub fn save_current_match(&mut self, cx: &mut Context<Self>) {
        if self.history.push_stats(self.stats) {
            self.persist_history();
            self.stats.reset();
            cx.notify();
        }
    }

    pub fn delete_match(&mut self, index: usize, cx: &mut Context<Self>) {
        self.history.remove(index);
        self.persist_history();
        cx.notify();
    }

    pub fn clear_history(&mut self, cx: &mut Context<Self>) {
        self.history.clear();
        self.persist_history();
        cx.notify();
    }

    pub fn set_view_mode(&mut self, mode: ViewMode, window: &mut Window, cx: &mut Context<Self>) {
        self.view_mode = mode;
        self.key_capture = None;
        let (w, h) = match mode {
            ViewMode::Overlay => overlay_size(self.config.collapsed),
            ViewMode::Settings => SETTINGS_SIZE,
        };
        window.resize(size(px(w), px(h)));
        cx.notify();
    }

    fn set_collapsed(&mut self, collapsed: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.config.collapsed = collapsed;
        self.persist_config();
        self.set_view_mode(ViewMode::Overlay, window, cx);
    }

    /// Bấm nút đổi phím: phím kế tiếp trong cửa sổ này thành phím roll. Bấm lại khi đang chờ ⇒ thôi.
    pub fn toggle_key_capture(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        if self.key_capture.take().is_some() {
            return;
        }
        // Bỏ focus khỏi nút, không thì gán Space / Tab sẽ bấm lại nút hoặc chuyển focus.
        window.blur(cx);
        let view = cx.entity().downgrade();
        let intercept = cx.intercept_keystrokes(move |event, _, cx| {
            let keystroke = event.keystroke.clone();
            if view.update(cx, |app, cx| app.capture_key(&keystroke, cx)).unwrap_or(false) {
                cx.stop_propagation();
            }
        });
        self.key_capture = Some(KeyCapture { rejected: false, _intercept: intercept });
    }

    /// `true` ⇒ phím đã dùng cho việc gán, không chuyển tiếp cho giao diện.
    fn capture_key(&mut self, keystroke: &Keystroke, cx: &mut Context<Self>) -> bool {
        let Some(capture) = self.key_capture.as_mut() else { return false };
        let m = keystroke.modifiers;
        let plain = !(m.control || m.alt || m.platform);
        if keystroke.key == "escape" {
            self.key_capture = None;
        } else if let Some(key) = self.config.roll_key_from(&keystroke.key).filter(|_| plain) {
            self.config.roll_key = key;
            self.key_capture = None;
            self.persist_config();
        } else {
            capture.rejected = true;
        }
        cx.notify();
        true
    }

    pub fn set_translucent(&mut self, value: bool, cx: &mut Context<Self>) {
        self.config.translucent = value;
        self.persist_config();
        cx.notify();
    }

    pub fn set_auto_reset(&mut self, value: bool, cx: &mut Context<Self>) {
        self.config.auto_reset_on_match = value;
        self.persist_config();
        cx.notify();
    }

    pub fn set_language(&mut self, lang: Language, cx: &mut Context<Self>) {
        self.config.language = lang;
        self.i18n = I18n::new(lang);
        self.persist_config();
        cx.notify();
    }

    fn handle_tracker_event(&mut self, event: TrackerEvent, cx: &mut Context<Self>) {
        match event {
            TrackerEvent::RollDetected(kind) => self.stats.record(kind),
            TrackerEvent::GameActive(active) => self.game_active = active,
            TrackerEvent::InputBlocked(blocked) => self.input_blocked = blocked,
            TrackerEvent::MatchStarted => {
                if self.config.auto_reset_on_match {
                    self.stats.reset();
                }
            }
            TrackerEvent::MatchEnded => {
                if self.history.push_stats(self.stats) {
                    self.persist_history();
                }
                if self.config.auto_reset_on_match {
                    self.stats.reset();
                }
            }
            TrackerEvent::ToggleClickThrough => {
                self.config.click_through = !self.config.click_through;
                self.pending_window_sync = true;
                self.persist_config();
            }
            TrackerEvent::ToggleVisibility => {
                self.visible = !self.visible;
                self.pending_window_sync = true;
            }
        }
        cx.notify();
    }

    fn persist_config(&self) {
        self.tracker.update_config(self.config.clone());
        if let Ok(path) = paths::config_file()
            && let Err(err) = tft_overlay_core::config::save(&path, &self.config)
        {
            log::warn!("save config failed: {err}");
        }
    }

    fn persist_history(&self) {
        if let Ok(path) = paths::history_file()
            && let Err(err) = history::save(&path, &self.history)
        {
            log::warn!("save history failed: {err}");
        }
    }
}

fn spawn_event_poller(rx: Receiver<TrackerEvent>, cx: &mut Context<OverlayApp>) {
    cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(40))
                .await;
            let mut batch = Vec::new();
            while let Ok(ev) = rx.try_recv() {
                batch.push(ev);
            }
            if batch.is_empty() {
                continue;
            }
            let updated = this.update(cx, |app, cx| {
                for ev in batch {
                    app.handle_tracker_event(ev, cx);
                }
            });
            if updated.is_err() {
                break;
            }
        }
    })
    .detach();
}

impl Render for OverlayApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.pending_window_sync {
            self.pending_window_sync = false;
            platform::set_click_through(window, self.config.click_through);
            platform::set_window_visible(window, self.visible);
        }

        let body = match self.view_mode {
            ViewMode::Overlay if self.config.collapsed => self.render_collapsed(cx).into_any_element(),
            ViewMode::Overlay => self.render_overlay(cx).into_any_element(),
            ViewMode::Settings => settings_view::render_settings(self, window, cx).into_any_element(),
        };

        let colors = cx.theme().colors();
        let bg = if self.config.translucent {
            cx.floating_surface()
        } else {
            colors.surface
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(bg)
            .text_color(colors.text)
            .font_family(cx.theme().font_family())
            .border_1()
            .border_color(colors.border)
            .rounded(px(10.0))
            .overflow_hidden()
            .child(body)
    }
}
