//! Màn hình Cài đặt và Lịch sử trận (mở từ nút bánh răng trên overlay).

use materiant::button::segmented::SegmentedButtons;
use materiant::button::{Button, IconButton, Size};
use materiant::gpui_kit::prelude::*;
use materiant::gpui_kit::{Context, FontWeight, Window, WindowControlArea, div, px};
use materiant::icon::IconName;
use materiant::scroll::ScrollArea;
use materiant::style::Accent;
use materiant::switch::Switch;
use materiant::theme::{ActiveTheme, Neutral};
use tft_overlay_core::config::Language;
use tft_overlay_core::stats::MatchRecord;

use crate::assets::trash_icon;
use crate::overlay_view::{OverlayApp, ViewMode, gold};

/// Đệm ngang của mọi khối; danh sách cuộn đặt đệm này bên trong để thanh cuộn sát mép cửa sổ (D-16).
const PADDING_X: f32 = 12.0;
const LANGUAGES: [Language; 2] = [Language::Vi, Language::En];

pub fn render_settings(app: &OverlayApp, _window: &mut Window, cx: &mut Context<OverlayApp>) -> impl IntoElement {
    let border = cx.theme().colors().border;
    div()
        .size_full()
        .flex()
        .flex_col()
        .py(px(12.0))
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .px(px(PADDING_X))
                .child(title_bar(app, cx))
                .child(roll_key_row(app, cx))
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
                .child(language_row(app, cx))
                .child(div().h(px(1.0)).w_full().bg(border))
                .child(history_header(app)),
        )
        .child(history_list(app, cx))
        .child(history_actions(app, cx))
}

fn title_bar(app: &OverlayApp, cx: &mut Context<OverlayApp>) -> impl IntoElement {
    // Nút Quay lại đặt ngoài vùng Drag để Windows không chặn click thành kéo cửa sổ.
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(
            IconButton::new("btn-back", IconName::ChevronLeft)
                .size(Size::Sm)
                .base()
                .accessibility_label(app.t("settings.back"))
                .on_click(cx.listener(|this, _, window, cx| this.set_view_mode(ViewMode::Overlay, window, cx))),
        )
        .child(
            div().flex_1().h(px(28.0)).flex().items_center().window_control_area(WindowControlArea::Drag).child(
                div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child(app.t("settings.title")),
            ),
        )
}

/// Phím roll hiện tại là một nút: bấm vào rồi bấm phím mới.
fn roll_key_row(app: &OverlayApp, cx: &mut Context<OverlayApp>) -> impl IntoElement {
    let colors = cx.theme().colors();
    let (muted, danger) = (colors.muted, colors.danger);
    let button = Button::new("btn-roll-key", match app.key_capture {
        Some(_) => app.t("settings.roll_key_press"),
        None => app.config.normalized_roll_key().into(),
    })
    .size(Size::Sm)
    .icon(IconName::Keyboard)
    .accessibility_label(app.t("settings.roll_key_change"))
    .on_click(cx.listener(|this, _, window, cx| this.toggle_key_capture(window, cx)));
    let button = if app.key_capture.is_some() { button.filled().primary() } else { button.outlined().base() };

    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(setting_row(app, "settings.roll_key").child(button))
        .children(app.key_capture.as_ref().map(|capture| {
            div()
                .text_size(px(12.0))
                .text_color(if capture.rejected { danger } else { muted })
                .child(app.t("settings.roll_key_hint"))
        }))
}

fn language_row(app: &OverlayApp, cx: &mut Context<OverlayApp>) -> impl IntoElement {
    setting_row(app, "settings.language").child(
        SegmentedButtons::new("language")
            .compact()
            .items([app.t("settings.lang_vi"), app.t("settings.lang_en")])
            .selected(LANGUAGES.iter().position(|l| *l == app.config.language))
            .on_change(cx.listener(|this, ix: &usize, _, cx| this.set_language(LANGUAGES[*ix], cx))),
    )
}

fn setting_row(app: &OverlayApp, label: &str) -> materiant::gpui_kit::Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .child(div().text_size(px(13.0)).child(app.t(label)))
}

fn history_header(app: &OverlayApp) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child(app.t("settings.history_title")))
        .child(div().text_size(px(12.0)).text_color(gold()).child(format!(
            "{}: {:.1}g",
            app.t("settings.history_avg_gold"),
            app.history.average_gold_spent()
        )))
}

fn history_list(app: &OverlayApp, cx: &mut Context<OverlayApp>) -> impl IntoElement {
    let muted = cx.theme().colors().muted;
    let mut rows = div().flex().flex_col().gap(px(4.0));
    if app.history.records.is_empty() {
        rows = rows.child(div().text_size(px(12.0)).text_color(muted).child(app.t("settings.history_empty")));
    }
    for (index, record) in app.history.records.iter().enumerate() {
        rows = rows.child(history_row(app, index, record, cx));
    }
    ScrollArea::new("history").vertical().padding_x(px(PADDING_X)).flex_1().min_h_0().w_full().child(rows)
}

fn history_row(
    app: &OverlayApp,
    index: usize,
    record: &MatchRecord,
    cx: &mut Context<OverlayApp>,
) -> impl IntoElement {
    let colors = cx.theme().colors();
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.0))
        .pl(px(8.0))
        .pr(px(4.0))
        .py(px(3.0))
        .rounded(px(6.0))
        .bg(colors.layer(Neutral::N100))
        .text_size(px(12.0))
        .child(div().w(px(28.0)).text_color(colors.muted).child(format!("#{}", index + 1)))
        .child(
            div()
                .flex_1()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(gold())
                .child(format!("{}g", record.gold_spent())),
        )
        .child(div().text_color(colors.muted).child(format!(
            "{} {}",
            app.t("overlay.total_short"),
            record.total_rolls()
        )))
        .child(div().text_color(colors.success).child(format!(
            "{} {}",
            app.t("overlay.free_short"),
            record.free_rolls
        )))
        .child(
            IconButton::new(("btn-delete-match", index), trash_icon())
                .size(Size::Sm)
                .base_hover(Accent::Danger)
                .accessibility_label(app.t("settings.history_delete"))
                .on_click(cx.listener(move |this, _, _, cx| this.delete_match(index, cx))),
        )
}

fn history_actions(app: &OverlayApp, cx: &mut Context<OverlayApp>) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .px(px(PADDING_X))
        .child(
            Button::new("btn-save-match", app.t("settings.save_match"))
                .size(Size::Sm)
                .tonal()
                .primary()
                .on_click(cx.listener(|this, _, _, cx| this.save_current_match(cx))),
        )
        .children((!app.history.records.is_empty()).then(|| {
            Button::new("btn-clear-history", app.t("settings.history_clear"))
                .size(Size::Sm)
                .text()
                .danger()
                .on_click(cx.listener(|this, _, _, cx| this.clear_history(cx)))
        }))
}
