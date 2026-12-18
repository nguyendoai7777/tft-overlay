//! Giao diện overlay thống kê reroll TFT (T-1) và quản lý trạng thái ứng dụng.

use std::sync::mpsc::Receiver;
use std::time::Duration;

use materiant::button::{Button, IconButton, Size};
use materiant::gpui_kit::prelude::*;
use materiant::gpui_kit::{
    Context, FontWeight, SharedString, Window, WindowControlArea, div, px, size,
};
use materiant::icon::{Icon, IconName, IconSource};
use materiant::style::{Accent, ActiveTokens};
use materiant::theme::{ActiveTheme, Neutral};
use tft_overlay_core::config::{Config, Language};
use tft_overlay_core::history::{self, MatchHistory};
use tft_overlay_core::i18n::I18n;
use tft_overlay_core::paths;
use tft_overlay_core::stats::{RollKind, RollStats};
use tft_overlay_vision::{TrackerEvent, TrackerHandle};

use crate::platform;
use crate::settings_view;

pub const OVERLAY_SIZE: (f32, f32) = (268.0, 176.0);
pub const SETTINGS_SIZE: (f32, f32) = (368.0, 448.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Overlay,
    Settings,
}

pub struct OverlayApp {
    pub stats: RollStats,
    pub config: Config,
    pub history: MatchHistory,
    pub i18n: I18n,
    pub game_active: bool,
    pub view_mode: ViewMode,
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
            view_mode: ViewMode::Overlay,
            visible: true,
            pending_window_sync: false,
            tracker,
        }
    }

    pub fn t<'a>(&'a self, key: &'a str) -> SharedString {
        SharedString::from(self.i18n.t(key).to_owned())
    }

    pub fn record_roll(&mut self, kind: RollKind, cx: &mut Context<Self>) {
        self.stats.record(kind);
        cx.notify();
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

    pub fn clear_history(&mut self, cx: &mut Context<Self>) {
        self.history.clear();
        self.persist_history();
        cx.notify();
    }

    pub fn set_view_mode(&mut self, mode: ViewMode, window: &mut Window, cx: &mut Context<Self>) {
        self.view_mode = mode;
        let (w, h) = match mode {
            ViewMode::Overlay => OVERLAY_SIZE,
            ViewMode::Settings => SETTINGS_SIZE,
        };
        window.resize(size(px(w), px(h)));
        cx.notify();
    }

    pub fn set_roll_key(&mut self, key: &str, cx: &mut Context<Self>) {
        self.config.roll_key = key.to_owned();
        self.persist_config();
        cx.notify();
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

    pub fn nudge_roi_offset(&mut self, dx: f32, dy: f32, cx: &mut Context<Self>) {
        self.config.roi_offset.x_percent += dx;
        self.config.roi_offset.y_percent += dy;
        self.config.roi_offset = self.config.roi_offset.clamp();
        self.persist_config();
        cx.notify();
    }

    fn handle_tracker_event(&mut self, event: TrackerEvent, cx: &mut Context<Self>) {
        match event {
            TrackerEvent::RollDetected(kind) => self.stats.record(kind),
            TrackerEvent::GameActive(active) => self.game_active = active,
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

impl OverlayApp {
    fn render_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors();
        let status_color = if self.game_active {
            colors.success
        } else {
            colors.muted
        };
        let status_label = if cfg!(target_os = "windows") {
            if self.game_active {
                self.t("overlay.status_active")
            } else {
                self.t("overlay.status_waiting")
            }
        } else {
            self.t("overlay.status_manual")
        };

        let mut root = div()
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .p(px(10.0))
            .gap(px(8.0))
            // Thanh trên: kéo cửa sổ + trạng thái + các nút thao tác nhanh.
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .window_control_area(WindowControlArea::Drag)
                            .child(Icon::new(IconSource::dot(status_color)).size(px(10.0)))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(colors.muted)
                                    .child(status_label),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .child(
                                IconButton::new("btn-reset", IconName::Refresh)
                                    .size(Size::Sm)
                                    .base()
                                    .accessibility_label(self.t("overlay.reset"))
                                    .on_click(cx.listener(|this, _, _, cx| this.reset_stats(cx))),
                            )
                            .child(
                                IconButton::new("btn-settings", IconName::Settings)
                                    .size(Size::Sm)
                                    .base()
                                    .accessibility_label(self.t("overlay.settings"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.set_view_mode(ViewMode::Settings, window, cx);
                                    })),
                            )
                            .child(
                                IconButton::new("btn-close", IconName::Close)
                                    .size(Size::Sm)
                                    .base_hover(Accent::Danger)
                                    .accessibility_label(self.t("overlay.close"))
                                    .on_click(|_, _, cx| cx.quit()),
                            ),
                    ),
            )
            // Khối tổng vàng đã tiêu cho reroll.
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .justify_between()
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(8.0))
                    .bg(colors.layer(Neutral::N100))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(colors.muted)
                            .child(self.t("overlay.gold_spent")),
                    )
                    .child(
                        div()
                            .text_size(px(22.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(colors.warning)
                            .child(format!("{}g", self.stats.gold_spent())),
                    ),
            )
            // Ba chỉ số: Tổng lượt / Mất tiền (2g) / Miễn phí.
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(stat_tile(
                        self.t("overlay.total_rolls"),
                        self.stats.total_rolls().to_string(),
                        colors.text,
                        colors.layer(Neutral::N100),
                        colors.muted,
                    ))
                    .child(stat_tile(
                        self.t("overlay.paid_rolls"),
                        self.stats.paid_rolls.to_string(),
                        colors.warning,
                        colors.layer(Neutral::N100),
                        colors.muted,
                    ))
                    .child(stat_tile(
                        self.t("overlay.free_rolls"),
                        self.stats.free_rolls.to_string(),
                        colors.success,
                        colors.layer(Neutral::N100),
                        colors.muted,
                    )),
            );

        // Bản debug hoặc OS chưa có capture tự động: hiện nút cộng tay để test nhanh.
        if cfg!(debug_assertions) || !cfg!(target_os = "windows") {
            root = root.child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(6.0))
                    .child(
                        Button::new("sim-paid", self.t("overlay.sim_paid"))
                            .tonal()
                            .warning()
                            .size(Size::Sm)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.record_roll(RollKind::Paid, cx);
                            })),
                    )
                    .child(
                        Button::new("sim-free", self.t("overlay.sim_free"))
                            .tonal()
                            .success()
                            .size(Size::Sm)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.record_roll(RollKind::Free, cx);
                            })),
                    ),
            );
        }

        root
    }
}

fn stat_tile(
    label: SharedString,
    value: String,
    value_color: materiant::gpui_kit::Hsla,
    bg: materiant::gpui_kit::Hsla,
    muted: materiant::gpui_kit::Hsla,
) -> impl IntoElement {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .py(px(5.0))
        .px(px(4.0))
        .rounded(px(6.0))
        .bg(bg)
        .child(
            div()
                .text_size(px(15.0))
                .font_weight(FontWeight::BOLD)
                .text_color(value_color)
                .child(value),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(muted)
                .child(label),
        )
}
