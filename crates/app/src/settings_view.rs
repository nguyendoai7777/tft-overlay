//! Màn hình Cài đặt và Lịch sử trận (mở từ nút bánh răng trên overlay).

use materiant::button::{Button, IconButton, Size};
use materiant::gpui_kit::prelude::*;
use materiant::gpui_kit::{Context, FontWeight, Window, WindowControlArea, div, px};
use materiant::icon::IconName;
use materiant::switch::Switch;
use materiant::theme::{ActiveTheme, Neutral};
use tft_overlay_core::config::Language;

use crate::overlay_view::{OverlayApp, ViewMode};

const ROLL_KEYS: [&str; 4] = ["D", "F", "R", "SPACE"];

pub fn render_settings(
    app: &OverlayApp,
    _window: &mut Window,
    cx: &mut Context<OverlayApp>,
) -> impl IntoElement {
    let colors = cx.theme().colors();
    let current_key = app.config.normalized_roll_key();

    let mut key_row = div().flex().items_center().gap(px(4.0));
    for key in ROLL_KEYS {
        let selected = current_key == key;
        let btn = Button::new(format!("key-{key}"), key)
            .size(Size::Sm)
            .outlined()
            .selected(selected)
            .on_click(cx.listener(move |this, _, _, cx| this.set_roll_key(key, cx)));
        key_row = key_row.child(if selected { btn.filled().primary() } else { btn.base() });
    }

    let mut history_list = div().flex().flex_col().gap(px(4.0));
    if app.history.records.is_empty() {
        history_list = history_list.child(
            div()
                .text_size(px(12.0))
                .text_color(colors.muted)
                .py(px(6.0))
                .child(app.t("settings.history_empty")),
        );
    } else {
        for (idx, rec) in app.history.records.iter().take(6).enumerate() {
            history_list = history_list.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(8.0))
                    .py(px(5.0))
                    .rounded(px(6.0))
                    .bg(colors.layer(Neutral::N100))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(colors.muted)
                            .child(format!("#{}", idx + 1)),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.warning)
                            .child(format!("{}g", rec.gold_spent())),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(colors.text)
                            .child(format!("{} / {} free", rec.total_rolls(), rec.free_rolls)),
                    ),
            );
        }
    }

    div()
        .size_full()
        .flex()
        .flex_col()
        .p(px(12.0))
        .gap(px(10.0))
        // Thanh tiêu đề
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .flex_1()
                        .window_control_area(WindowControlArea::Drag)
                        .child(
                            IconButton::new("btn-back", IconName::ChevronLeft)
                                .size(Size::Sm)
                                .base()
                                .accessibility_label(app.t("settings.back"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.set_view_mode(ViewMode::Overlay, window, cx);
                                })),
                        )
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(app.t("settings.title")),
                        ),
                ),
        )
        // Phím tắt roll
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_size(px(13.0)).child(app.t("settings.roll_key")))
                .child(key_row),
        )
        // Công tắc nền trong suốt & tự đặt lại
        .child(
            Switch::new("sw-translucent")
                .on(app.config.translucent)
                .label(app.t("settings.translucent"))
                .on_change(cx.listener(|this, on: &bool, _, cx| this.set_translucent(*on, cx))),
        )
        .child(
            Switch::new("sw-auto-reset")
                .on(app.config.auto_reset_on_match)
                .label(app.t("settings.auto_reset"))
                .on_change(cx.listener(|this, on: &bool, _, cx| this.set_auto_reset(*on, cx))),
        )
        // Tinh chỉnh độ lệch ROI X/Y
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(colors.muted)
                        .child(format!(
                            "ROI X: {:+.1}% · Y: {:+.1}%",
                            app.config.roi_offset.x_percent, app.config.roi_offset.y_percent
                        )),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(4.0))
                        .child(
                            Button::new("roi-xm", "X-")
                                .size(Size::Sm)
                                .outlined()
                                .base()
                                .on_click(cx.listener(|this, _, _, cx| this.nudge_roi_offset(-0.5, 0.0, cx))),
                        )
                        .child(
                            Button::new("roi-xp", "X+")
                                .size(Size::Sm)
                                .outlined()
                                .base()
                                .on_click(cx.listener(|this, _, _, cx| this.nudge_roi_offset(0.5, 0.0, cx))),
                        )
                        .child(
                            Button::new("roi-ym", "Y-")
                                .size(Size::Sm)
                                .outlined()
                                .base()
                                .on_click(cx.listener(|this, _, _, cx| this.nudge_roi_offset(0.0, -0.5, cx))),
                        )
                        .child(
                            Button::new("roi-yp", "Y+")
                                .size(Size::Sm)
                                .outlined()
                                .base()
                                .on_click(cx.listener(|this, _, _, cx| this.nudge_roi_offset(0.0, 0.5, cx))),
                        ),
                ),
        )
        // Ngôn ngữ
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_size(px(13.0)).child(app.t("settings.language")))
                .child(
                    div()
                        .flex()
                        .gap(px(4.0))
                        .child(
                            Button::new("lang-vi", app.t("settings.lang_vi"))
                                .size(Size::Sm)
                                .outlined()
                                .selected(app.config.language == Language::Vi)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.set_language(Language::Vi, cx);
                                })),
                        )
                        .child(
                            Button::new("lang-en", app.t("settings.lang_en"))
                                .size(Size::Sm)
                                .outlined()
                                .selected(app.config.language == Language::En)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.set_language(Language::En, cx);
                                })),
                        ),
                ),
        )
        // Lịch sử trận
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .pt(px(6.0))
                .border_t_1()
                .border_color(colors.border)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(app.t("settings.history_title")),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(colors.warning)
                                .child(format!(
                                    "{}: {:.1}g",
                                    app.t("settings.history_avg_gold"),
                                    app.history.average_gold_spent()
                                )),
                        ),
                )
                .child(history_list)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pt(px(4.0))
                        .child(
                            Button::new("btn-save-match", app.t("settings.save_match"))
                                .size(Size::Sm)
                                .tonal()
                                .primary()
                                .on_click(cx.listener(|this, _, _, cx| this.save_current_match(cx))),
                        )
                        .child(
                            Button::new("btn-clear-history", app.t("settings.history_clear"))
                                .size(Size::Sm)
                                .text()
                                .danger()
                                .on_click(cx.listener(|this, _, _, cx| this.clear_history(cx))),
                        ),
                ),
        )
}
