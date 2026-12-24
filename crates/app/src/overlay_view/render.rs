//! Phần vẽ overlay: dạng đầy đủ, dạng thu gọn và các nút trên thanh đầu.

#[cfg(target_os = "windows")]
use materiant::button::Button;
use materiant::button::{IconButton, Size};
use materiant::gpui_kit::prelude::*;
use materiant::gpui_kit::{Context, FontWeight, Hsla, SharedString, WindowControlArea, div, px};
use materiant::icon::{Icon, IconName, IconSource};
use materiant::style::Accent;
use materiant::theme::{ActiveTheme, Neutral};

use super::{OverlayApp, ViewMode, gold};
#[cfg(target_os = "windows")]
use crate::rights;

impl OverlayApp {
    /// Nút xin quyền, chỉ hiện khi đang bị chặn phím / chuột mà xin thêm quyền có ích.
    #[cfg(target_os = "windows")]
    fn grant_access_button(&self) -> Option<Button> {
        let low = self.low_integrity;
        (low || (self.input_blocked && !self.elevated)).then(|| {
            Button::new("btn-grant-access", self.t("overlay.grant_access")).size(Size::Sm).tonal().warning().on_click(
                move |_, _, cx| {
                    if if low { rights::repair() } else { rights::relaunch_elevated() } {
                        cx.quit();
                    }
                },
            )
        })
    }

    #[cfg(not(target_os = "windows"))]
    fn grant_access_button(&self) -> Option<IconButton> {
        None
    }

    /// Nút góc phải trên: thu gọn khi đang mở, mở ra khi đang thu gọn.
    fn collapse_button(&self, cx: &mut Context<Self>) -> IconButton {
        let collapsed = self.config.collapsed;
        let (icon, label) = if collapsed {
            (IconName::ChevronDown, "overlay.expand")
        } else {
            (IconName::ChevronUp, "overlay.collapse")
        };
        IconButton::new("btn-collapse", icon)
            .size(Size::Sm)
            .base()
            .accessibility_label(self.t(label))
            .on_click(cx.listener(move |this, _, window, cx| this.set_collapsed(!collapsed, window, cx)))
    }

    /// Dạng thu gọn: ba con số trên một hàng (kéo được cửa sổ) và nút mở ra.
    pub(super) fn render_collapsed(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors();
        let stat = |label: &str, value: u32, color: Hsla| {
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(div().text_size(px(11.0)).text_color(colors.muted).child(self.t(label)))
                .child(
                    div().text_size(px(14.0)).font_weight(FontWeight::BOLD).text_color(color).child(value.to_string()),
                )
        };
        div()
            .size_full()
            .flex()
            .items_center()
            .gap(px(8.0))
            .p(px(10.0))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_between()
                    .window_control_area(WindowControlArea::Drag)
                    .child(stat("overlay.total_short", self.stats.total_rolls(), colors.text))
                    .child(stat("overlay.paid_short", self.stats.paid_rolls, gold()))
                    .child(stat("overlay.free_short", self.stats.free_rolls, colors.success)),
            )
            .child(self.collapse_button(cx))
    }

    pub(super) fn render_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let collapse = self.collapse_button(cx);
        let colors = cx.theme().colors();
        let status_color = if self.low_integrity || self.input_blocked {
            colors.warning
        } else if self.game_active {
            colors.success
        } else {
            colors.muted
        };
        let status_label = if cfg!(target_os = "windows") {
            if self.low_integrity {
                self.t("overlay.status_low_integrity")
            } else if self.input_blocked {
                self.t("overlay.status_image_only")
            } else if self.game_active {
                self.t("overlay.status_active")
            } else {
                self.t("overlay.status_waiting")
            }
        } else {
            self.t("overlay.status_manual")
        };

        div()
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
                            .children(self.grant_access_button())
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
                            )
                            .child(collapse),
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
                            .text_color(gold())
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
                        gold(),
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
            )
    }
}

fn stat_tile(
    label: SharedString,
    value: String,
    value_color: Hsla,
    bg: Hsla,
    muted: Hsla,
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
