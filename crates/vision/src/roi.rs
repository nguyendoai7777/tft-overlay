//! Chuẩn hoá toạ độ các vùng HUD cố định của TFT theo tỉ lệ cửa sổ game.

use tft_overlay_core::config::RoiOffset;

use crate::Rect;

/// Tỉ lệ khung chữ nhật trong hệ toạ độ chuẩn hoá `[0.0 .. 1.0]` so với vùng hiển thị 16:9 của HUD.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalizedRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Bộ vùng ROI cần chụp để phát hiện reroll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HudRois {
    /// Vùng nút Đổi lại / Refresh (góc dưới trái thanh shop).
    pub refresh_button: Rect,
    /// Vùng tổng bao quanh 5 ô thẻ tướng trong shop.
    pub shop_strip: Rect,
}

/// Vị trí chuẩn hoá của nút Refresh trên HUD TFT 16:9 (1920x1080 ≈ x: 274..468, y: 992..1054).
pub const REFRESH_BUTTON_NORM: NormalizedRect = NormalizedRect {
    x: 0.143,
    y: 0.918,
    w: 0.101,
    h: 0.058,
};

/// Vị trí chuẩn hoá của dải 5 ô tướng trong Shop trên HUD TFT 16:9 (1920x1080 ≈ x: 478..1480, y: 926..1068).
pub const SHOP_STRIP_NORM: NormalizedRect = NormalizedRect {
    x: 0.249,
    y: 0.857,
    w: 0.522,
    h: 0.131,
};

/// Tính toạ độ pixel thật của các vùng ROI từ khung cửa sổ game và độ lệch tinh chỉnh của người dùng.
///
/// Với màn ultrawide (> 16:9), HUD TFT vẫn căn giữa theo vùng 16:9 cùng chiều cao cửa sổ.
pub fn compute_rois(window: Rect, offset: RoiOffset) -> HudRois {
    let offset = offset.clamp();
    let (hud_x, hud_w) = centered_16_9_span(window.x, window.width, window.height);
    let hud_y = window.y;
    let hud_h = window.height.max(1);

    let dx = (hud_w as f32) * (offset.x_percent / 100.0);
    let dy = (hud_h as f32) * (offset.y_percent / 100.0);

    HudRois {
        refresh_button: resolve_rect(hud_x, hud_y, hud_w, hud_h, REFRESH_BUTTON_NORM, dx, dy),
        shop_strip: resolve_rect(hud_x, hud_y, hud_w, hud_h, SHOP_STRIP_NORM, dx, dy),
    }
}

fn centered_16_9_span(win_x: i32, win_w: u32, win_h: u32) -> (i32, u32) {
    let expected_w = ((win_h as f64) * 16.0 / 9.0).round() as u32;
    if win_w > expected_w + 4 {
        let pad = ((win_w - expected_w) / 2) as i32;
        (win_x + pad, expected_w)
    } else {
        (win_x, win_w.max(1))
    }
}

fn resolve_rect(
    hud_x: i32,
    hud_y: i32,
    hud_w: u32,
    hud_h: u32,
    norm: NormalizedRect,
    dx: f32,
    dy: f32,
) -> Rect {
    let x = hud_x + ((hud_w as f32) * norm.x + dx).round() as i32;
    let y = hud_y + ((hud_h as f32) * norm.y + dy).round() as i32;
    let width = ((hud_w as f32) * norm.w).round().max(1.0) as u32;
    let height = ((hud_h as f32) * norm.h).round().max(1.0) as u32;
    Rect { x, y, width, height }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rois_1080p_are_within_window_bounds() {
        let win = Rect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let rois = compute_rois(win, RoiOffset::default());
        assert!(rois.refresh_button.x > 250 && rois.refresh_button.x < 300);
        assert!(rois.refresh_button.y > 970 && rois.refresh_button.y < 1010);
        assert!(rois.shop_strip.x > rois.refresh_button.x);
        assert!(rois.shop_strip.width > 900);
    }

    #[test]
    fn rois_ultrawide_centers_16_9_hud() {
        let win = Rect {
            x: 0,
            y: 0,
            width: 3440,
            height: 1440,
        };
        let rois = compute_rois(win, RoiOffset::default());
        // 1440 * 16/9 = 2560 => pad trái = (3440 - 2560)/2 = 440.
        assert!(rois.refresh_button.x > 440 + 300);
        assert!(rois.shop_strip.x + rois.shop_strip.width as i32 <= 3440 - 440);
    }
}
